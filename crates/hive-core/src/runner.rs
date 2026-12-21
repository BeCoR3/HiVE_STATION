use crate::config;
use crate::launch_options::{self, PortLaunchOptions};
use crate::paths::{StationRoots, is_reparse_point, path_has_link_component, sanitize_slug};
use crate::ports::{self, PortEntry};
use crate::sdk;
use crate::security::{self, BinaryVerifyOutcome, ScanReport};
use crate::toolchain;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Mutex, OnceLock};
#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const GITHUB_RELEASE_API_URL: &str =
    "https://api.github.com/repos/BeCoR3/HiVE_STATION/releases/latest";
const BOGDY_RELEASE_ZIP_PREFIX: &str = "HiVE-EDITION-Bogdy-";
const VODKA_RELEASE_ZIP_PREFIX: &str = "HiVE-EDITION-Vodka-";
const CNF_RELEASE_ZIP_PREFIX: &str = "HiVE-EDITION-CNF-";
const EXPLICIT_MP_MARKER: &[u8] = b"HIVE_EXPLICIT_MP_DLL";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunnerError {
    pub message: String,
    pub log: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunnerOutput<T> {
    pub value: T,
    pub log: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildArtifact {
    pub source: PathBuf,
    pub executable: PathBuf,
    pub revision: Option<String>,
    pub sha256: String,
    pub breach_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchPlan {
    pub executable: PathBuf,
    pub working_dir: PathBuf,
    pub args: Vec<String>,
    pub env_vars: BTreeMap<String, String>,
    pub has_existing_settings_ini: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrecompileResult {
    pub ok: bool,
    pub cache_dir: PathBuf,
    pub threads: usize,
    pub log: Vec<String>,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrecompileProgress {
    pub slug: String,
    pub current: Option<u64>,
    pub total: Option<u64>,
    pub percent: Option<u8>,
    pub line: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReleaseAssetMatch {
    pub tag: String,
    pub zip_name: String,
    pub zip_url: String,
    pub sums_url: String,
}

pub struct RunningPort {
    pub child: Child,
    pub executable: PathBuf,
    pub log_file: PathBuf,
    pub verification: BinaryVerifyOutcome,
}

fn failure(message: impl Into<String>, log: Vec<String>) -> RunnerError {
    RunnerError {
        message: message.into(),
        log,
    }
}

fn append_output(log: &mut Vec<String>, output: &Output) {
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        log.push(line.to_string());
    }
    for line in String::from_utf8_lossy(&output.stderr).lines() {
        log.push(line.to_string());
    }
    if log.len() > 200 {
        let drop_count = log.len() - 200;
        log.drain(..drop_count);
    }
}

fn apply_no_window(command: &mut Command) {
    #[cfg(windows)]
    {
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = command;
    }
}

fn build_git_command(
    git_exe: &Path,
    ssl_override: Option<&str>,
    args: &[&str],
    cwd: Option<&Path>,
) -> Command {
    let mut command = Command::new(git_exe);
    apply_no_window(&mut command);
    // Clear inherited credential helpers via CLI `-c` (NEVER via GIT_CONFIG_VALUE_0="",
    // because Windows deletes empty env vars and causes `git` to abort with exit code 128).
    command
        .args(["-c", "credential.helper="])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env_remove("GIT_CONFIG_COUNT")
        .env_remove("GIT_CONFIG_KEY_0")
        .env_remove("GIT_CONFIG_VALUE_0")
        .env_remove("GIT_ASKPASS")
        .env_remove("SSH_ASKPASS");
    if let Some(ssl_opt) = ssl_override {
        command.args(["-c", ssl_opt]);
    }
    command.args(args);
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    command
}

fn extract_git_error_detail(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let fatal_line = stderr
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| {
            line.starts_with("fatal:")
                || line.starts_with("error:")
                || line.starts_with("remote:")
        })
        .or_else(|| stderr.lines().rev().map(str::trim).find(|line| !line.is_empty()));

    let detail = fatal_line.unwrap_or("sem detalhes no stderr");
    let lower = stderr.to_ascii_lowercase();
    if lower.contains("could not read username")
        || lower.contains("authentication failed")
        || lower.contains("repository not found")
        || lower.contains("not found")
    {
        return format!(
            "Repositório privado ou não encontrado (verifique se está público no Codeberg/GitHub): {detail}"
        );
    }
    if lower.contains("schannel")
        || lower.contains("revocation")
        || lower.contains("ssl")
        || lower.contains("certificate")
    {
        return format!("Erro TLS/SSL ao conectar ao servidor Git: {detail}");
    }
    detail.to_string()
}

fn is_tls_or_schannel_failure(output: &Output) -> bool {
    let stderr = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
    stderr.contains("schannel")
        || stderr.contains("crypt_e_no_revocation_check")
        || stderr.contains("revocation")
        || stderr.contains("sec_e_")
        || stderr.contains("ssl certificate")
        || stderr.contains("unable to get local issuer")
}

fn run_git_with_tls_fallback(
    args: &[&str],
    cwd: Option<&Path>,
    cleanup_dir_on_retry: Option<&Path>,
    log: &mut Vec<String>,
) -> Result<String, RunnerError> {
    let attempts: [Option<&str>; 3] = [
        None,
        Some("http.sslBackend=openssl"),
        Some("http.schannelCheckRevoke=false"),
    ];

    let Some(git_exe) = toolchain::resolve_git_exe() else {
        return Err(failure(
            "[HIVE-MISSING-GIT] Git não encontrado neste PC. Use 'Instalar MinGit' (portátil, sem Admin) para clonar e atualizar repositórios.",
            log.clone(),
        ));
    };

    let mut last_output: Option<Output> = None;
    for (idx, ssl_opt) in attempts.iter().enumerate() {
        if idx > 0 {
            if let Some(dir) = cleanup_dir_on_retry
                && dir.exists()
            {
                let _ = fs::remove_dir_all(dir);
            }
            if let Some(opt) = ssl_opt {
                log.push(format!("[HIVE-NET] Retrying Git with -c {opt}..."));
            }
        }
        let mut command = build_git_command(&git_exe, *ssl_opt, args, cwd);
        let output = command.output().map_err(|error| {
            failure(
                format!(
                    "[HIVE-MISSING-GIT] Git não pôde ser iniciado: {error}. Use 'Instalar MinGit' (portátil, sem Admin) e tente novamente."
                ),
                log.clone(),
            )
        })?;
        append_output(log, &output);
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
        }
        let retry_tls = is_tls_or_schannel_failure(&output);
        last_output = Some(output);
        if !retry_tls {
            break;
        }
    }

    let detail = last_output
        .as_ref()
        .map(extract_git_error_detail)
        .unwrap_or_else(|| "erro desconhecido".to_string());
    let status_text = last_output
        .as_ref()
        .map(|o| o.status.to_string())
        .unwrap_or_else(|| "exit 1".to_string());
    Err(failure(
        format!("Falha no Git ({status_text}): {detail}"),
        log.clone(),
    ))
}

fn run_git(
    args: &[&str],
    cwd: Option<&Path>,
    log: &mut Vec<String>,
) -> Result<String, RunnerError> {
    let Some(git_exe) = toolchain::resolve_git_exe() else {
        return Err(failure(
            "[HIVE-MISSING-GIT] Git não encontrado neste PC. Use 'Instalar MinGit' (portátil, sem Admin) e tente novamente.",
            log.clone(),
        ));
    };
    let mut command = build_git_command(&git_exe, None, args, cwd);
    let output = command.output().map_err(|error| {
        failure(
            format!(
                "[HIVE-MISSING-GIT] Git não pôde ser iniciado: {error}. Use 'Instalar MinGit' (portátil, sem Admin) e tente novamente."
            ),
            log.clone(),
        )
    })?;
    append_output(log, &output);
    if !output.status.success() {
        let detail = extract_git_error_detail(&output);
        return Err(failure(
            format!("Falha no Git ({}): {detail}", output.status),
            log.clone(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn ensure_port_allowed(port: &PortEntry) -> Result<(), RunnerError> {
    if port.quarantined || ports::is_permanently_quarantined(&port.slug) {
        return Err(failure(
            port.quarantine_reason(false)
                .unwrap_or("Esta build está em quarentena de segurança.")
                .to_string(),
            Vec::new(),
        ));
    }
    Ok(())
}

fn ensure_no_links(path: &Path) -> Result<(), RunnerError> {
    match path_has_link_component(path) {
        Ok(false) => Ok(()),
        Ok(true) => Err(failure(
            format!(
                "Managed path traverses a symbolic link or Windows reparse point: {}",
                path.display()
            ),
            Vec::new(),
        )),
        Err(error) => Err(failure(
            format!("Could not verify path safety for {}: {error}", path.display()),
            Vec::new(),
        )),
    }
}

pub fn has_cargo_toolchain() -> bool {
    toolchain::resolve_cargo_exe().is_some()
}

fn apply_portable_rust_env(command: &mut Command) {
    for (key, value) in toolchain::portable_rust_env() {
        command.env(key, value);
    }
}

fn archive_zip_urls_for_git(git_url: &str) -> Vec<String> {
    let clean = git_url.trim().trim_end_matches('/').trim_end_matches(".git");
    if clean.starts_with("https://codeberg.org/") {
        vec![
            format!("{clean}/archive/main.zip"),
            format!("{clean}/archive/master.zip"),
        ]
    } else if clean.starts_with("https://github.com/") {
        vec![
            format!("{clean}/archive/refs/heads/main.zip"),
            format!("{clean}/archive/refs/heads/master.zip"),
        ]
    } else {
        vec![
            format!("{clean}/archive/main.zip"),
            format!("{clean}/archive/master.zip"),
        ]
    }
}

#[cfg(windows)]
fn winhttp_download_https(url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    const WINHTTP_ACCESS_TYPE_DEFAULT_PROXY: u32 = 0;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const WINHTTP_OPTION_REDIRECT_POLICY: u32 = 88;
    const WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP: u32 = 1;
    const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
    const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;

    #[link(name = "winhttp")]
    unsafe extern "system" {
        fn WinHttpOpen(
            agent: *const u16,
            access_type: u32,
            proxy: *const u16,
            bypass: *const u16,
            flags: u32,
        ) -> *mut c_void;
        fn WinHttpSetTimeouts(
            handle: *mut c_void,
            resolve: i32,
            connect: i32,
            send: i32,
            receive: i32,
        ) -> i32;
        fn WinHttpSetOption(
            handle: *mut c_void,
            option: u32,
            buffer: *const c_void,
            buffer_len: u32,
        ) -> i32;
        fn WinHttpConnect(
            session: *mut c_void,
            server: *const u16,
            port: u16,
            reserved: u32,
        ) -> *mut c_void;
        fn WinHttpOpenRequest(
            connect: *mut c_void,
            verb: *const u16,
            object_name: *const u16,
            version: *const u16,
            referrer: *const u16,
            accept_types: *const *const u16,
            flags: u32,
        ) -> *mut c_void;
        fn WinHttpSendRequest(
            request: *mut c_void,
            headers: *const u16,
            headers_len: u32,
            optional: *mut c_void,
            optional_len: u32,
            total_len: u32,
            context: usize,
        ) -> i32;
        fn WinHttpReceiveResponse(request: *mut c_void, reserved: *mut c_void) -> i32;
        fn WinHttpQueryHeaders(
            request: *mut c_void,
            info_level: u32,
            name: *const u16,
            buffer: *mut c_void,
            buffer_len: *mut u32,
            index: *mut u32,
        ) -> i32;
        fn WinHttpReadData(
            request: *mut c_void,
            buffer: *mut c_void,
            to_read: u32,
            read: *mut u32,
        ) -> i32;
        fn WinHttpCloseHandle(handle: *mut c_void) -> i32;
    }

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    let stripped = url
        .trim()
        .strip_prefix("https://")
        .ok_or_else(|| "URL deve usar HTTPS.".to_string())?;
    let (host, path) = match stripped.find('/') {
        Some(idx) => (&stripped[..idx], &stripped[idx..]),
        None => (stripped, "/"),
    };
    if host.is_empty() || host.contains(['\r', '\n', ' ']) {
        return Err("Host HTTPS inválido.".into());
    }

    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let agent = wide("HiVE-Station/0.2");
    let host_w = wide(host);
    let verb_w = wide("GET");
    let path_w = wide(path);

    unsafe {
        let session = Handle(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            null(),
            null(),
            0,
        ));
        if session.0.is_null() {
            return Err("WinHttpOpen falhou.".into());
        }
        let _ = WinHttpSetTimeouts(session.0, 8000, 15000, 15000, 60000);
        let connect = Handle(WinHttpConnect(session.0, host_w.as_ptr(), 443, 0));
        if connect.0.is_null() {
            return Err(format!("Falha ao conectar em {host}."));
        }
        let req = Handle(WinHttpOpenRequest(
            connect.0,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ));
        if req.0.is_null() {
            return Err("Falha ao abrir requisição HTTPS.".into());
        }
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        let _ = WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&raw const policy).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        if WinHttpSendRequest(req.0, null(), 0, null_mut(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err(format!("Sem resposta HTTPS de {url}."));
        }
        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status_code).cast(),
            &raw mut status_len,
            null_mut(),
        ) == 0
            || status_code != 200
        {
            return Err(format!("HTTP {status_code} em {url}."));
        }
        let mut buf = Vec::new();
        let mut chunk = [0u8; 32768];
        loop {
            let mut read: u32 = 0;
            if WinHttpReadData(
                req.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &raw mut read,
            ) == 0
            {
                return Err("Erro durante download HTTPS.".into());
            }
            if read == 0 {
                break;
            }
            if buf.len() + read as usize > max_bytes {
                return Err("Download excedeu o limite seguro de tamanho.".into());
            }
            buf.extend_from_slice(&chunk[..read as usize]);
        }
        Ok(buf)
    }
}

#[cfg(not(windows))]
fn winhttp_download_https(_url: &str, _max_bytes: usize) -> Result<Vec<u8>, String> {
    Err("Download WinHTTP disponível apenas no Windows.".into())
}

fn extract_zip_native_tar(zip_path: &Path, dest_dir: &Path, strip_top: bool) -> Result<(), String> {
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Não foi possível criar pasta de extração: {e}"))?;
    let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let tar_exe = PathBuf::from(sys_root).join("System32").join("tar.exe");
    sdk::validate_archive_entries(&tar_exe, zip_path, CREATE_NO_WINDOW)?;
    let mut cmd = Command::new(&tar_exe);
    apply_no_window(&mut cmd);
    cmd.arg("-xf").arg(zip_path).arg("-C").arg(dest_dir);
    if strip_top {
        cmd.arg("--strip-components=1");
    }
    let out = cmd
        .output()
        .map_err(|e| format!("Falha ao iniciar tar.exe do Windows: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "Falha ao extrair arquivo ZIP ({}): {}",
            out.status,
            stderr.trim()
        ));
    }
    sdk::verify_extracted_tree(dest_dir)?;
    Ok(())
}

fn sync_source_via_https_zip(
    port: &PortEntry,
    source: &Path,
    log: &mut Vec<String>,
) -> Result<String, RunnerError> {
    let parent = source
        .parent()
        .ok_or_else(|| failure("Isolated source path has no parent directory.", log.clone()))?;
    fs::create_dir_all(parent)
        .map_err(|e| failure(format!("Could not create source parent dir: {e}"), log.clone()))?;

    let urls = archive_zip_urls_for_git(&port.git_url);
    let mut downloaded: Option<(String, Vec<u8>)> = None;
    let mut last_err = String::new();
    for url in &urls {
        log.push(format!("[HIVE-DL] Baixando código sem Git via HTTPS: {url}"));
        match winhttp_download_https(url, 150 * 1024 * 1024) {
            Ok(bytes) if bytes.len() > 256 => {
                downloaded = Some((url.clone(), bytes));
                break;
            }
            Ok(_) => last_err = format!("Arquivo ZIP vazio em {url}."),
            Err(err) => last_err = err,
        }
    }
    let Some((used_url, bytes)) = downloaded else {
        return Err(failure(
            format!("Não foi possível baixar o código-fonte sem Git: {last_err}"),
            log.clone(),
        ));
    };

    let tmp_zip = parent.join(format!("{}.archive.zip", port.slug));
    let staging = parent.join(format!("{}.staging", port.slug));
    let _ = fs::remove_file(&tmp_zip);
    let _ = fs::remove_dir_all(&staging);

    fs::write(&tmp_zip, &bytes)
        .map_err(|e| failure(format!("Falha ao gravar ZIP temporário: {e}"), log.clone()))?;
    let extract_res = extract_zip_native_tar(&tmp_zip, &staging, true);
    let _ = fs::remove_file(&tmp_zip);
    if let Err(err) = extract_res {
        let _ = fs::remove_dir_all(&staging);
        return Err(failure(err, log.clone()));
    }

    if source.exists() {
        let _ = fs::remove_dir_all(source);
    }
    if let Err(err) = fs::rename(&staging, source) {
        let _ = fs::remove_dir_all(&staging);
        return Err(failure(
            format!("Falha ao mover código extraído para {}: {err}", source.display()),
            log.clone(),
        ));
    }
    log.push(format!("[HIVE-DL] Código baixado com sucesso (sem Git) de {used_url}."));
    Ok("zip-main".to_string())
}

/// Maps a port slug / executable name to its shared persistent shader & pipeline cache family
/// so updating, rebuilding, or reinstalling a port never discards compiled PSO blobs.
pub fn cache_family_for_slug(slug: &str, exe_name: &str) -> String {
    let s = slug.to_ascii_lowercase();
    let e = exe_name.to_ascii_lowercase();
    if s.contains("bogdy") || s.contains("victory") || e.contains("bogdy") || e.contains("victory") {
        "bogdy".to_string()
    } else if s.contains("vodka") || e.contains("vodka") {
        "vodka".to_string()
    } else if s.contains("larp") || s.contains("cnf") || e.contains("larp") {
        "larp".to_string()
    } else if s.contains("darner") || e.contains("darner") {
        "darner".to_string()
    } else {
        sanitize_slug(&s).unwrap_or_else(|| "shared".to_string())
    }
}

fn turbo_thread_count() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(8)
        .clamp(4, 24)
}

fn apply_pipeline_turbo_env(env_vars: &mut BTreeMap<String, String>) -> usize {
    let threads = turbo_thread_count();
    let threads_s = threads.to_string();
    env_vars.insert("BOGDY_PIPELINE_HOLD_PRIORITY".into(), "normal".into());
    env_vars.insert("BOGDY_PRELOAD_THREADS".into(), threads_s.clone());
    env_vars.insert("LARP_PIPELINE_HOLD_PRIORITY".into(), "normal".into());
    env_vars.insert("LARP_PRELOAD_THREADS".into(), threads_s);
    threads
}

fn dir_is_empty_or_missing(dir: &Path) -> bool {
    match fs::read_dir(dir) {
        Ok(mut entries) => entries.next().is_none(),
        Err(_) => true,
    }
}

fn copy_dir_recursive_skip_links(src: &Path, dst: &Path) -> io::Result<usize> {
    fs::create_dir_all(dst)?;
    let mut copied = 0usize;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let s_path = entry.path();
        let meta = fs::symlink_metadata(&s_path)?;
        if meta.file_type().is_symlink() || is_reparse_point(&meta) {
            continue;
        }
        let d_path = dst.join(entry.file_name());
        if meta.is_dir() {
            copied += copy_dir_recursive_skip_links(&s_path, &d_path)?;
        } else if meta.is_file() {
            fs::copy(&s_path, &d_path)?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// Best-effort migration of legacy per-port `<install_dir>/cache` into the persistent
/// shared cache directory when the shared cache is empty or missing.
/// Never fails a launch or deletes the legacy directory.
fn migrate_legacy_cache_if_needed(install_dir: &Path, shared_cache_dir: &Path) {
    let legacy_cache = install_dir.join("cache");
    if !legacy_cache.is_dir() || path_has_link_component(&legacy_cache).unwrap_or(true) {
        return;
    }
    if dir_is_empty_or_missing(&legacy_cache) || !dir_is_empty_or_missing(shared_cache_dir) {
        return;
    }
    if path_has_link_component(shared_cache_dir).unwrap_or(true) {
        return;
    }
    let _ = copy_dir_recursive_skip_links(&legacy_cache, shared_cache_dir);
}

/// Copies compiled replacement shader folders (`shader-replace`, `shader-replace-amd`, including
/// nested subdirectories such as `nvidia-od/`) from `target_dir` or `source_dir` into `install_dir`.
fn deploy_built_shaders(
    target_dir: &Path,
    source_dir: &Path,
    install_dir: &Path,
    log: &mut Vec<String>,
) -> usize {
    let mut total_copied = 0usize;
    for dir_name in ["shader-replace", "shader-replace-amd"] {
        let candidates = [
            target_dir.join("release").join(dir_name),
            target_dir.join(dir_name),
            source_dir.join("target").join("release").join(dir_name),
            source_dir.join("target").join(dir_name),
        ];
        for cand in candidates {
            if cand.is_dir()
                && !dir_is_empty_or_missing(&cand)
                && !path_has_link_component(&cand).unwrap_or(true)
            {
                let dst = install_dir.join(dir_name);
                if let Ok(count) = copy_dir_recursive_skip_links(&cand, &dst)
                    && count > 0
                {
                    log.push(format!(
                        "[HIVE-SHADERS] {count} shader(s) instalados em {}.",
                        dst.display()
                    ));
                    total_copied += count;
                    break;
                }
            }
        }
    }

    if !install_dir.join("shader-replace").is_dir()
        && !install_dir.join("shaders").join("replace").is_dir()
    {
        let fallback_src = source_dir.join("shaders").join("replace");
        if fallback_src.is_dir()
            && !dir_is_empty_or_missing(&fallback_src)
            && !path_has_link_component(&fallback_src).unwrap_or(true)
        {
            let dst = install_dir.join("shaders").join("replace");
            if let Ok(count) = copy_dir_recursive_skip_links(&fallback_src, &dst)
                && count > 0
            {
                log.push(format!(
                    "[HIVE-SHADERS] {count} arquivo(s) de shader copiados para {}.",
                    dst.display()
                ));
                total_copied += count;
            }
        }
    }
    total_copied
}

/// Self-heals an existing port installation whose `shader-replace` folder was not copied during an
/// earlier local compilation, pulling compiled DXIL shaders from `cargo-target/<slug>` or `sources/<slug>`.
pub fn heal_missing_port_shaders(roots: &StationRoots, slug: &str, install_dir: &Path) -> bool {
    let main_shaders = install_dir.join("shader-replace");
    let alt_shaders = install_dir.join("shaders").join("replace");
    if (!dir_is_empty_or_missing(&main_shaders)) || (!dir_is_empty_or_missing(&alt_shaders)) {
        return false;
    }
    let Some(target_dir) = roots.cargo_target(slug) else {
        return false;
    };
    let Some(source_dir) = roots.port_source(slug) else {
        return false;
    };
    let mut log = Vec::new();
    deploy_built_shaders(&target_dir, &source_dir, install_dir, &mut log) > 0
}

fn is_pure_amd_system() -> bool {
    #[cfg(windows)]
    {
        let sys_root = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let sys32 = sys_root.join("System32");
        sys32.join("amdxc64.dll").is_file() && !sys32.join("nvapi64.dll").is_file()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn apply_port_sdk_and_shader_env(install_dir: &Path, env_vars: &mut BTreeMap<String, String>) {
    let shader_dir = install_dir.join("shader-replace");
    let shader_amd_dir = install_dir.join("shader-replace-amd");
    let alt_shader_dir = install_dir.join("shaders").join("replace");

    let base_shader_dir = if !dir_is_empty_or_missing(&shader_dir) {
        Some(shader_dir)
    } else if !dir_is_empty_or_missing(&alt_shader_dir) {
        Some(alt_shader_dir)
    } else {
        None
    };

    if let Some(sd) = base_shader_dir {
        let s = sd.to_string_lossy().to_string();
        let bogdy_s = if is_pure_amd_system() && !dir_is_empty_or_missing(&shader_amd_dir) {
            shader_amd_dir.to_string_lossy().to_string()
        } else {
            s.clone()
        };
        env_vars.insert("BOGDY_SHADER_REPLACE".into(), bogdy_s);
        env_vars.insert("LARP_SHADER_REPLACE".into(), s.clone());
        env_vars.insert("DARNER_SHADER_REPLACE".into(), s);
    }

    let dlss_dir = install_dir.join("dlss");
    if dlss_dir.join("nvngx_dlss.dll").is_file() {
        let p = dlss_dir.to_string_lossy().to_string();
        env_vars.insert("BOGDY_DLSS_PATH".into(), p.clone());
        env_vars.insert("LARP_DLSS_PATH".into(), p);
    }
    let sl_dir = install_dir.join("streamline");
    if sl_dir.join("sl.interposer.dll").is_file() {
        let p = sl_dir.to_string_lossy().to_string();
        env_vars.insert("BOGDY_STREAMLINE_DIR".into(), p.clone());
        env_vars.insert("LARP_STREAMLINE_DIR".into(), p);
    }
    let fsr_dir = install_dir.join("fsr");
    if !dir_is_empty_or_missing(&fsr_dir) {
        let p = fsr_dir.to_string_lossy().to_string();
        env_vars.insert("BOGDY_FSR_PATH".into(), p.clone());
        env_vars.insert("LARP_FSR_PATH".into(), p);
    }
}

/// Appends structured operation log lines (`sync`, `build`, `release`, `precompile`, `sdk`) to
/// `%LOCALAPPDATA%\HiVE Station\logs\<slug>-ops.log` (capped to last 400 lines).
pub fn write_port_ops_log(roots: &StationRoots, slug: &str, title: &str, lines: &[String]) {
    let Some(norm) = ports::normalize_slug(slug) else {
        return;
    };
    let logs_dir = roots.logs();
    if fs::create_dir_all(&logs_dir).is_err() {
        return;
    }
    let file_path = logs_dir.join(format!("{norm}-ops.log"));
    let mut combined: Vec<String> = fs::read_to_string(&file_path)
        .ok()
        .map(|s| s.lines().map(ToOwned::to_owned).collect())
        .unwrap_or_default();
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    combined.push(format!("=== [{title}] (ts={ts}) ==="));
    for line in lines {
        combined.push(strip_ansi_codes(line));
    }
    if combined.len() > 400 {
        let drop_n = combined.len() - 400;
        combined.drain(..drop_n);
    }
    let mut out = combined.join("\n");
    out.push('\n');
    let _ = fs::write(file_path, out);
}

/// Reads the tail (up to `max_lines`) of `%LOCALAPPDATA%\HiVE Station\logs\<slug>-ops.log`.
pub fn read_port_ops_log_tail(
    roots: &StationRoots,
    slug: &str,
    max_lines: usize,
) -> io::Result<Vec<String>> {
    let Some(norm) = ports::normalize_slug(slug) else {
        return Ok(Vec::new());
    };
    let log_file = roots.logs().join(format!("{norm}-ops.log"));
    let text = match fs::read_to_string(&log_file) {
        Ok(content) => content,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let lines: Vec<String> = text.lines().map(strip_ansi_codes).collect();
    let keep = max_lines.min(1_000);
    if lines.len() > keep {
        Ok(lines[lines.len() - keep..].to_vec())
    } else {
        Ok(lines)
    }
}

/// Safely scans an executable on disk for the `HIVE_EXPLICIT_MP_DLL` capability marker
/// without loading the entire file into memory. Returns `false` on any error or link.
pub fn binary_supports_explicit_mp(exe_path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(exe_path) else {
        return false;
    };
    if !meta.is_file() || meta.file_type().is_symlink() || is_reparse_point(&meta) {
        return false;
    }
    let Ok(mut file) = fs::File::open(exe_path) else {
        return false;
    };
    let overlap = EXPLICIT_MP_MARKER.len() - 1;
    let mut buf = vec![0u8; 64 * 1024 + overlap];
    let mut carry = 0usize;
    loop {
        let read = match file.read(&mut buf[carry..]) {
            Ok(0) => return false,
            Ok(n) => n,
            Err(_) => return false,
        };
        let total = carry + read;
        if buf[..total]
            .windows(EXPLICIT_MP_MARKER.len())
            .any(|w| w == EXPLICIT_MP_MARKER)
        {
            return true;
        }
        if total >= overlap {
            buf.copy_within(total - overlap..total, 0);
            carry = overlap;
        } else {
            carry = total;
        }
    }
}

pub(crate) fn pick_release_assets(
    release: &Value,
    allowed_url_prefix: &str,
    zip_prefix: Option<&str>,
) -> Result<ReleaseAssetMatch, String> {
    let tag = release
        .get("tag_name")
        .and_then(Value::as_str)
        .unwrap_or("release")
        .to_string();
    let assets = release
        .get("assets")
        .and_then(Value::as_array)
        .ok_or_else(|| "Release não contém arquivos anexados.".to_string())?;

    let prefix_lower = zip_prefix.map(str::to_ascii_lowercase);
    let mut zip_asset: Option<(String, String)> = None;
    let mut sums_url: Option<String> = None;

    for asset in assets {
        let name = asset.get("name").and_then(Value::as_str).unwrap_or("");
        let url = asset
            .get("browser_download_url")
            .and_then(Value::as_str)
            .unwrap_or("");
        if !url.starts_with(allowed_url_prefix) {
            continue;
        }
        if name.eq_ignore_ascii_case("SHA256SUMS.txt") {
            sums_url = Some(url.to_string());
            continue;
        }
        let lower = name.to_ascii_lowercase();
        let matches_zip = lower.ends_with(".zip")
            && match &prefix_lower {
                Some(p) => lower.starts_with(p.as_str()),
                None => true,
            };
        if matches_zip {
            zip_asset = Some((name.to_string(), url.to_string()));
        }
    }

    let Some((zip_name, zip_url)) = zip_asset else {
        return Err(format!(
            "Release {tag} não possui pacote .zip compatível."
        ));
    };
    let Some(sums_url) = sums_url else {
        return Err(format!(
            "BLOQUEIO DE SEGURANÇA: Release {tag} não possui SHA256SUMS.txt para validação."
        ));
    };

    Ok(ReleaseAssetMatch {
        tag,
        zip_name,
        zip_url,
        sums_url,
    })
}

pub(crate) fn find_sha256_in_sums(sums_text: &str, file_name: &str) -> Option<String> {
    sums_text.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let fname = parts.next()?.trim_start_matches('*');
        if hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && fname.eq_ignore_ascii_case(file_name)
        {
            Some(hash.to_ascii_lowercase())
        } else {
            None
        }
    })
}

struct ReleaseSourceSpec<'a> {
    api_url: &'a str,
    allowed_url_prefix: &'a str,
    zip_prefix: Option<&'a str>,
    use_github_api_headers: bool,
}

fn install_verified_release_from_api(
    port: &PortEntry,
    roots: &StationRoots,
    install_dir: &Path,
    spec: &ReleaseSourceSpec<'_>,
    log: &mut Vec<String>,
) -> Result<RunnerOutput<BuildArtifact>, RunnerError> {
    let accept = spec.use_github_api_headers.then_some("application/vnd.github+json");
    let raw_json = sdk::winhttp_download_https(spec.api_url, 2 * 1024 * 1024, accept)
        .map_err(|e| failure(format!("Sem Release disponível em {}: {e}", spec.api_url), log.clone()))?;
    let release: Value = serde_json::from_slice(&raw_json)
        .map_err(|e| failure(format!("JSON da Release inválido: {e}"), log.clone()))?;

    let asset = pick_release_assets(&release, spec.allowed_url_prefix, spec.zip_prefix)
        .map_err(|e| failure(e, log.clone()))?;

    log.push(format!(
        "[HIVE-RELEASE] Baixando checksums oficiais (SHA256SUMS.txt · release HiVE Station {})...",
        asset.tag
    ));
    let sums_bytes = sdk::winhttp_download_https(&asset.sums_url, 256 * 1024, None)
        .map_err(|e| failure(format!("Falha ao baixar SHA256SUMS.txt: {e}"), log.clone()))?;
    let sums_text = String::from_utf8_lossy(&sums_bytes);
    let expected_sha = find_sha256_in_sums(&sums_text, &asset.zip_name).ok_or_else(|| {
        failure(
            format!(
                "BLOQUEIO DE SEGURANÇA: hash SHA-256 de '{}' não encontrado em SHA256SUMS.txt.",
                asset.zip_name
            ),
            log.clone(),
        )
    })?;

    let tmp_guard = sdk::TempDirGuard::new("hive-port-release")
        .map_err(|e| failure(e, log.clone()))?;
    let tmp_zip = tmp_guard.path.join(&asset.zip_name);

    log.push(format!(
        "[HIVE-RELEASE] Baixando pacote oficial {}...",
        asset.zip_name
    ));
    sdk::winhttp_download_https_to_file(&asset.zip_url, &tmp_zip, 200 * 1024 * 1024, None)
        .map_err(|e| failure(format!("Falha ao baixar {}: {e}", asset.zip_name), log.clone()))?;

    let actual_zip_sha = security::sha256_file(&tmp_zip)
        .map_err(|e| failure(format!("Falha ao calcular SHA-256 do pacote: {e}"), log.clone()))?;
    if !actual_zip_sha.eq_ignore_ascii_case(&expected_sha) {
        return Err(failure(
            format!(
                "BLOQUEIO DE SEGURANÇA: SHA-256 de {} não confere! Esperado {expected_sha}, obtido {actual_zip_sha}.",
                asset.zip_name
            ),
            log.clone(),
        ));
    }
    log.push(format!(
        "[HIVE-SHIELD] SHA-256 verificado com sucesso ({actual_zip_sha})."
    ));

    fs::create_dir_all(install_dir)
        .map_err(|e| failure(format!("Falha ao criar pasta da build: {e}"), log.clone()))?;
    let staging = tmp_guard.path.join("extracted");
    sdk::extract_zip_native_tar(&tmp_zip, &staging, false)
        .map_err(|e| failure(e, log.clone()))?;

    // Copy extracted files into install_dir without ever touching user's data/ or data-mp/ saves
    let copy_root = flatten_single_subdir(&staging);
    copy_release_tree_preserving_data(&copy_root, install_dir)
        .map_err(|e| failure(format!("Falha ao instalar arquivos da Release: {e}"), log.clone()))?;
    let _ = security::neutralize_unsafe_scripts(install_dir);
    let _ = security::clean_legacy_hardening_artifacts(install_dir, &roots.quarantine());
    let _ = sdk::ensure_port_sdks_from_shared_pool(roots, install_dir);

    let Some(installed_exe) = ports::find_installed_executable(install_dir, &port.slug) else {
        return Err(failure(
            "Pacote extraído, mas nenhum executável da build foi encontrado.",
            log.clone(),
        ));
    };

    let shader_dir = install_dir.join("shader-replace");
    let alt_shader_dir = install_dir.join("shaders").join("replace");
    let shader_opt = if shader_dir.is_dir() {
        Some(shader_dir.as_path())
    } else if alt_shader_dir.is_dir() {
        Some(alt_shader_dir.as_path())
    } else {
        None
    };
    let pinned = security::pin_compiled_binary(
        &installed_exe,
        &format!("port:{}", port.slug),
        &asset.zip_url,
        shader_opt,
        Some(asset.tag.clone()),
        0,
        &roots.security_manifest(),
    )
    .map_err(|e| failure(format!("Falha ao pinar binário no manifesto: {e}"), log.clone()))?;

    log.push(format!(
        "[HIVE-RELEASE] Pacote oficial {} ({}) pronto em {}!",
        asset.zip_name,
        port.name,
        installed_exe.display()
    ));

    Ok(RunnerOutput {
        value: BuildArtifact {
            source: install_dir.to_path_buf(),
            executable: installed_exe,
            revision: Some(asset.tag),
            sha256: pinned.sha256,
            breach_count: 0,
        },
        log: log.clone(),
    })
}

/// Downloads and SHA-256 verifies the official pre-compiled Release of any HiVE EDITION port
/// (`Bogdy`, `Vodka`, or `CNF`). Checks the official `BeCoR3/HiVE_STATION` GitHub Release mirror
/// first (with mandatory `SHA256SUMS.txt` check) and falls back to Codeberg Releases if unavailable.
/// Works on standard Windows accounts with ZERO Git, ZERO Rust, and ZERO Admin.
pub fn install_prebuilt_official_release(
    port: &PortEntry,
    roots: &StationRoots,
) -> Result<RunnerOutput<BuildArtifact>, RunnerError> {
    ensure_port_allowed(port)?;
    let (owner, repo, github_zip_prefix) = match port.slug.as_str() {
        ports::HIVE_VICTORY_SLUG => ("HiveQueen27", "HiVE_EDITION", BOGDY_RELEASE_ZIP_PREFIX),
        ports::HIVE_VODKA_SLUG => ("HiveQueen27", "Vodka_HiVE_EDITION", VODKA_RELEASE_ZIP_PREFIX),
        ports::HIVE_CNF_SLUG => ("HiveQueen27", "HiVE_CNF_CLEAN", CNF_RELEASE_ZIP_PREFIX),
        _ => {
            return Err(failure(
                "Instalação pré-compilada 1-clique só está disponível para builds oficiais HiVE EDITION.",
                Vec::new(),
            ));
        }
    };

    let Some(install_dir) = roots.port_install(&port.slug) else {
        return Err(failure("Invalid port identifier.", Vec::new()));
    };
    ensure_no_links(&install_dir)?;

    let mut log = Vec::new();
    log.push(format!(
        "[HIVE-RELEASE] Consultando espelho oficial HiVE Station (BeCoR3/HiVE_STATION) para pacote blindado '{}' (fonte: {})...",
        port.name, port.git_url
    ));
    let github_spec = ReleaseSourceSpec {
        api_url: GITHUB_RELEASE_API_URL,
        allowed_url_prefix: "https://github.com/",
        zip_prefix: Some(github_zip_prefix),
        use_github_api_headers: true,
    };
    match install_verified_release_from_api(port, roots, &install_dir, &github_spec, &mut log) {
        Ok(out) => {
            write_port_ops_log(roots, &port.slug, "Instalação 1-Clique (GitHub)", &out.log);
            return Ok(out);
        }
        Err(err) if err.message.contains("SHA-256 de ") && err.message.contains("não confere") => {
            write_port_ops_log(roots, &port.slug, "Bloqueio SHA-256 (GitHub)", &err.log);
            return Err(err);
        }
        Err(err) => {
            log.push(format!(
                "[HIVE-RELEASE] Espelho GitHub indisponível ({}); tentando Codeberg ({owner}/{repo})...",
                err.message
            ));
        }
    }

    log.push(format!(
        "[HIVE-RELEASE] Consultando Release oficial pré-compilada de {owner}/{repo} no Codeberg..."
    ));
    let api_url = format!("https://codeberg.org/api/v1/repos/{owner}/{repo}/releases/latest");
    let codeberg_spec = ReleaseSourceSpec {
        api_url: &api_url,
        allowed_url_prefix: "https://codeberg.org/",
        zip_prefix: None,
        use_github_api_headers: false,
    };
    let res = install_verified_release_from_api(port, roots, &install_dir, &codeberg_spec, &mut log);
    match &res {
        Ok(out) => write_port_ops_log(roots, &port.slug, "Instalação 1-Clique (Codeberg)", &out.log),
        Err(err) => write_port_ops_log(roots, &port.slug, "Erro na Instalação 1-Clique", &err.log),
    }
    res
}

fn flatten_single_subdir(dir: &Path) -> PathBuf {
    if let Ok(entries) = fs::read_dir(dir) {
        let items: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        if items.len() == 1 && items[0].is_dir() {
            return items[0].clone();
        }
    }
    dir.to_path_buf()
}

fn copy_release_tree_preserving_data(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        let lower = name.to_string_lossy().to_ascii_lowercase();
        if lower == "data" || lower == "data-mp" {
            continue;
        }
        let s_path = entry.path();
        let d_path = dst.join(&name);
        let meta = fs::symlink_metadata(&s_path)?;
        if meta.file_type().is_symlink() || is_reparse_point(&meta) {
            continue;
        }
        if meta.is_dir() {
            copy_release_tree_preserving_data(&s_path, &d_path)?;
        } else if meta.is_file() {
            fs::copy(&s_path, &d_path)?;
        }
    }
    Ok(())
}

/// Clones a port into `%LOCALAPPDATA%\HiVE Station\sources\<slug>` or fast-forwards it.
///
/// Security Policy:
/// - Third-party community builds (`!port.official_locked`) NEVER download `.zip` archives or
///   pre-compiled packages: they MUST be cloned directly from the source Git repository,
///   neutralized for unsafe scripts, audited statically by `scan_repo_for_breaches`, and compiled
///   locally from audited source.
/// - Official HiVE EDITION builds (`port.official_locked`) may fall back to native WinHTTP HTTPS
///   ZIP download when `git` is not installed on standard user accounts.
pub fn sync_source(
    port: &PortEntry,
    roots: &StationRoots,
) -> Result<RunnerOutput<PathBuf>, RunnerError> {
    ensure_port_allowed(port)?;
    if !port.git_url.starts_with("https://") {
        return Err(failure(
            "The catalog source is not an HTTPS Git URL.",
            Vec::new(),
        ));
    }
    let Some(source) = roots.port_source(&port.slug) else {
        return Err(failure("Invalid port identifier.", Vec::new()));
    };
    ensure_no_links(&source)?;
    let mut log = vec![format!("Repository: {}", port.git_url)];

    let has_git = toolchain::resolve_git_exe().is_some();
    if !port.official_locked && !has_git {
        return Err(failure(
            "[HIVE-MISSING-GIT] Política de segurança HiVE: builds de terceiros nunca baixam arquivos .zip — exigem Git para clonar o repositório direto da fonte, auditar 100% dos arquivos e compilar localmente. Use o botão 'Instalar MinGit' (portátil, sem Admin) ou jogue uma build oficial HiVE EDITION.",
            log,
        ));
    }

    let revision = if has_git && (!source.exists() || source.join(".git").exists()) {
        if source.exists() {
            let status = run_git(
                &["status", "--porcelain", "--untracked-files=normal"],
                Some(&source),
                &mut log,
            )?;
            if !status.is_empty() {
                return Err(failure(
                    "Managed source has local changes; refusing to overwrite.",
                    log,
                ));
            }
            match run_git_with_tls_fallback(
                &["fetch", "--prune", "--no-tags", "origin"],
                Some(&source),
                None,
                &mut log,
            ) {
                Ok(_) => {
                    let upstream = run_git(
                        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
                        Some(&source),
                        &mut log,
                    )
                    .or_else(|_| {
                        run_git(
                            &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
                            Some(&source),
                            &mut log,
                        )
                    })?;
                    run_git(&["merge", "--ff-only", &upstream], Some(&source), &mut log)?;
                    run_git(&["rev-parse", "--short", "HEAD"], Some(&source), &mut log)?
                }
                Err(err) if !port.official_locked => return Err(err),
                Err(_) => {
                    log.push("[HIVE-DL] Git fetch falhou na build oficial — alternando para download direto HTTPS ZIP...".into());
                    sync_source_via_https_zip(port, &source, &mut log)?
                }
            }
        } else {
            let parent = source.parent().ok_or_else(|| {
                failure("Isolated source path has no parent directory.", log.clone())
            })?;
            fs::create_dir_all(parent).map_err(|error| {
                failure(
                    format!("Could not create isolated source folder: {error}"),
                    log.clone(),
                )
            })?;
            let source_str = source.to_string_lossy().to_string();
            match run_git_with_tls_fallback(
                &["clone", "--no-tags", "--depth", "1", "--", &port.git_url, &source_str],
                None,
                Some(&source),
                &mut log,
            ) {
                Ok(_) => run_git(&["rev-parse", "--short", "HEAD"], Some(&source), &mut log)?,
                Err(err) if !port.official_locked => return Err(err),
                Err(_) => {
                    log.push("[HIVE-DL] Git clone falhou na build oficial — alternando para download direto HTTPS ZIP...".into());
                    sync_source_via_https_zip(port, &source, &mut log)?
                }
            }
        }
    } else if port.official_locked {
        if !has_git {
            log.push("[HIVE-DL] Git não encontrado neste PC — baixando código-fonte oficial HiVE via HTTPS ZIP (zero Git necessário).".into());
        }
        sync_source_via_https_zip(port, &source, &mut log)?
    } else {
        return Err(failure(
            format!(
                "A pasta de código de '{}' não é um repositório Git válido ({}). Limpe a build antes de clonar direto da fonte.",
                port.name,
                source.display()
            ),
            log,
        ));
    };

    if let Ok(removed) = security::neutralize_unsafe_scripts(&source) {
        for script in removed {
            log.push(format!(
                "[HIVE-SHIELD] Unsafe script removed automatically: {}",
                script.display()
            ));
        }
    }

    // Automatic pre-build deterministic security audit right after syncing repository source
    let scan = security::scan_repo_for_breaches(&source);
    if scan.findings.is_empty() {
        log.push(format!(
            "[HIVE-AUDIT] Auditoria estática concluída: 0 brechas em {} arquivo(s). Pronto para compilar localmente.",
            scan.files_scanned
        ));
    } else {
        log.push(format!(
            "[HIVE-AUDIT] ATENÇÃO: {} alerta(s) encontrado(s) em {} arquivo(s) — compilação bloqueada até revisão de segurança!",
            scan.findings.len(),
            scan.files_scanned
        ));
        for f in scan.findings.iter().take(10) {
            log.push(format!(
                "  [{:?}] {} ({}:{})",
                f.severity,
                f.rule,
                f.relative_path.display(),
                f.line
            ));
        }
    }

    log.push(format!("Source ready at revision {revision}."));
    Ok(RunnerOutput { value: source, log })
}

/// Runs the pre-build static breach scan before any `cargo build` is allowed.
pub fn audit_before_build(source: &Path) -> ScanReport {
    security::scan_repo_for_breaches(source)
}

/// Compiles a port in release mode into `%LOCALAPPDATA%\HiVE Station\cargo-target\<slug>`
/// and installs the binary into `%LOCALAPPDATA%\HiVE Station\ports\<slug>`.
/// Blocks compilation by default if `scan_repo_for_breaches` reports any finding unless
/// `allow_breach_override` is explicitly passed after user confirmation.
pub fn build_source(
    port: &PortEntry,
    source: &Path,
    roots: &StationRoots,
    allow_breach_override: bool,
) -> Result<RunnerOutput<BuildArtifact>, RunnerError> {
    ensure_port_allowed(port)?;
    if !source.is_dir() || !source.join("Cargo.toml").is_file() {
        return Err(failure(
            "A Cargo.toml file is required at the selected source root.",
            Vec::new(),
        ));
    }
    ensure_no_links(source)?;

    let scan = security::scan_repo_for_breaches(source);
    let breach_count = scan.findings.len();
    if breach_count > 0 && !allow_breach_override {
        return Err(failure(
            format!(
                "Pre-build security gate blocked compilation: {breach_count} breach(es) detected."
            ),
            scan.findings
                .iter()
                .take(25)
                .map(|f| format!("[{:?}] {} {}:{}", f.severity, f.rule, f.relative_path.display(), f.line))
                .collect(),
        ));
    }

    let Some(target_dir) = roots.cargo_target(&port.slug) else {
        return Err(failure("Invalid port identifier.", Vec::new()));
    };
    let Some(install_dir) = roots.port_install(&port.slug) else {
        return Err(failure("Invalid port identifier.", Vec::new()));
    };
    ensure_no_links(&target_dir)?;
    ensure_no_links(&install_dir)?;

    let mut log = vec![format!("Source: {}", source.display())];
    let Some(cargo_exe) = toolchain::resolve_cargo_exe() else {
        return Err(failure(
            "[HIVE-MISSING-CARGO] Rust/Cargo não encontrado neste PC. Use o botão 'Instalar Rust' (portátil, sem Admin) para compilar localmente.",
            log,
        ));
    };
    let mut metadata_cmd = Command::new(&cargo_exe);
    apply_no_window(&mut metadata_cmd);
    apply_portable_rust_env(&mut metadata_cmd);
    let metadata_output = metadata_cmd
        .args(["metadata", "--format-version", "1", "--no-deps", "--offline"])
        .current_dir(source)
        .output()
        .map_err(|error| {
            failure(
                format!(
                    "[HIVE-MISSING-CARGO] Cargo could not be started: {error}. Install the official Rust toolchain."
                ),
                log.clone(),
            )
        })?;
    append_output(&mut log, &metadata_output);
    if !metadata_output.status.success() {
        return Err(failure(
            format!("Cargo metadata failed with {}.", metadata_output.status),
            log,
        ));
    }
    let metadata: Value = serde_json::from_slice(&metadata_output.stdout).map_err(|error| {
        failure(
            format!("Cargo returned invalid project metadata: {error}"),
            log.clone(),
        )
    })?;
    let binary_names = cargo_binary_names(&metadata);
    if binary_names.is_empty() {
        return Err(failure(
            "The Cargo workspace does not declare an executable target.",
            log,
        ));
    }

    fs::create_dir_all(&target_dir).map_err(|error| {
        failure(
            format!("Could not create isolated Cargo target folder: {error}"),
            log.clone(),
        )
    })?;
    let mut build_cmd = Command::new(&cargo_exe);
    apply_no_window(&mut build_cmd);
    apply_portable_rust_env(&mut build_cmd);
    let output = build_cmd
        .args(["build", "--release", "--workspace"])
        .current_dir(source)
        .env("CARGO_TARGET_DIR", &target_dir)
        .env("CARGO_TERM_COLOR", "never")
        .output()
        .map_err(|error| {
            failure(
                format!("[HIVE-MISSING-CARGO] Cargo could not be started: {error}."),
                log.clone(),
            )
        })?;
    append_output(&mut log, &output);
    if !output.status.success() {
        let detail = extract_git_error_detail(&output);
        return Err(failure(
            format!(
                "cargo build --release --workspace falhou ({}): {detail}",
                output.status
            ),
            log,
        ));
    }

    let release_dir = target_dir.join("release");
    let Some(built_exe) = select_runner_exe(&release_dir, &port.slug, &binary_names) else {
        return Err(failure(
            format!("Build completed, but no executable was found in {}.", release_dir.display()),
            log,
        ));
    };

    fs::create_dir_all(&install_dir).map_err(|error| {
        failure(
            format!("Could not create isolated port folder: {error}"),
            log.clone(),
        )
    })?;
    let file_name = built_exe
        .file_name()
        .ok_or_else(|| failure("Built executable has no file name.", log.clone()))?;
    let installed_exe = install_dir.join(file_name);
    let temporary_exe = install_dir.join(format!("{}.installing", file_name.to_string_lossy()));
    fs::copy(&built_exe, &temporary_exe).map_err(|error| {
        failure(
            format!("Could not copy executable into isolated port folder: {error}"),
            log.clone(),
        )
    })?;
    rotate_install_binary(&temporary_exe, &installed_exe, &log)?;
    let _ = deploy_built_shaders(&target_dir, source, &install_dir, &mut log);
    let _ = sdk::ensure_port_sdks_from_shared_pool(roots, &install_dir);

    let _ = security::clean_legacy_hardening_artifacts(&install_dir, &roots.quarantine());

    let revision = if source.join(".git").exists() {
        let mut git_log = Vec::new();
        run_git(&["rev-parse", "--short", "HEAD"], Some(source), &mut git_log)
            .ok()
            .filter(|v| !v.is_empty())
    } else {
        None
    };

    let shader_dir = install_dir.join("shader-replace");
    let pinned = security::pin_compiled_binary(
        &installed_exe,
        &format!("port:{}", port.slug),
        "locally-built-port",
        shader_dir.is_dir().then_some(shader_dir.as_path()),
        revision.clone(),
        breach_count,
        &roots.security_manifest(),
    )
    .map_err(|error| {
        failure(
            format!("Could not record binary SHA-256 in manifest: {error}"),
            log.clone(),
        )
    })?;

    log.push(format!("Installed to {}", installed_exe.display()));
    log.push(format!("Local SHA-256: {}", pinned.sha256));

    Ok(RunnerOutput {
        value: BuildArtifact {
            source: source.to_path_buf(),
            executable: installed_exe,
            revision,
            sha256: pinned.sha256,
            breach_count,
        },
        log,
    })
}

/// Constructs a launch plan while preserving the F10 bidirectional settings rule:
/// graphics env vars are only forwarded on first run (before `settings.ini` exists) so
/// in-game F10 changes are never overwritten.
pub fn build_launch_plan(
    port: &PortEntry,
    roots: &StationRoots,
    game_folder: &Path,
    console_mode: &str,
    first_run_env_overrides: &BTreeMap<String, String>,
) -> Result<LaunchPlan, RunnerError> {
    build_launch_plan_with_options(
        port,
        roots,
        game_folder,
        console_mode,
        first_run_env_overrides,
        None,
    )
}

/// Constructs a launch plan applying optional per-port `PortLaunchOptions`
/// (HDR10, Turbo Shader Precompile, extra CLI args, and safe user env vars).
pub fn build_launch_plan_with_options(
    port: &PortEntry,
    roots: &StationRoots,
    game_folder: &Path,
    console_mode: &str,
    first_run_env_overrides: &BTreeMap<String, String>,
    launch_options: Option<&PortLaunchOptions>,
) -> Result<LaunchPlan, RunnerError> {
    ensure_port_allowed(port)?;
    let Some(install_dir) = roots.port_install(&port.slug) else {
        return Err(failure("Invalid port identifier.", Vec::new()));
    };
    let Some(executable) = ports::find_installed_executable(&install_dir, &port.slug) else {
        return Err(failure("Build this port before launching it.", Vec::new()));
    };
    ensure_no_links(&executable)?;
    let _ = heal_missing_port_shaders(roots, &port.slug, &install_dir);
    let _ = sdk::ensure_port_sdks_from_shared_pool(roots, &install_dir);

    let game_exe = game_folder.join("game_scarlett_master.exe");
    if !game_folder.is_dir() || !game_exe.is_file() {
        return Err(failure(
            "Select the game folder containing game_scarlett_master.exe before launching.",
            Vec::new(),
        ));
    }

    let data_dir = install_dir.join("data");
    let exe_name = executable
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let cache_family = cache_family_for_slug(&port.slug, &exe_name);
    let cache_dir = roots.shared_cache_dir(&cache_family);

    let console_arg = if console_mode.eq_ignore_ascii_case("series-s") {
        "series-s"
    } else {
        "series-x"
    };

    let mut args = if exe_name.contains("minixs") {
        vec![game_exe.to_string_lossy().to_string()]
    } else {
        vec![
            "run".into(),
            game_exe.to_string_lossy().to_string(),
            "--console".into(),
            console_arg.into(),
            "--execute".into(),
        ]
    };

    if let Some(opts) = launch_options {
        let extra = opts.extra_args.trim();
        if !extra.is_empty() {
            args.extend(split_extra_args(extra));
        }
    }

    let mut env_vars = BTreeMap::new();
    env_vars.insert("HIVEQUEEN_ORCHESTRATOR".into(), "1".into());
    env_vars.insert("NO_COLOR".into(), "1".into());
    env_vars.insert("BOGDY_GAME_DIR".into(), game_folder.to_string_lossy().into());
    env_vars.insert("BOGDY_DATA_DIR".into(), data_dir.to_string_lossy().into());
    env_vars.insert("BOGDY_CACHE_DIR".into(), cache_dir.to_string_lossy().into());
    env_vars.insert("LARP_GAME_DIR".into(), game_folder.to_string_lossy().into());
    env_vars.insert("LARP_DATA_DIR".into(), data_dir.to_string_lossy().into());
    env_vars.insert("LARP_CACHE_DIR".into(), cache_dir.to_string_lossy().into());
    env_vars.insert("DARNER_HOME".into(), install_dir.to_string_lossy().into());
    env_vars.insert("DARNER_GAME_DIR".into(), game_folder.to_string_lossy().into());
    env_vars.insert("DARNER_DATA_DIR".into(), data_dir.to_string_lossy().into());
    env_vars.insert("DARNER_CACHE_DIR".into(), cache_dir.to_string_lossy().into());
    env_vars.insert("DARNER_UPDATE_CHECK".into(), "0".into());
    env_vars.insert("XCL_DEVICE_TYPE".into(), "anaconda".into());

    apply_port_sdk_and_shader_env(&install_dir, &mut env_vars);

    // Always enable Turbo Pipeline Compilation defaults; explicit user env vars below may override.
    apply_pipeline_turbo_env(&mut env_vars);

    // Apply per-port launch options (HDR10, Turbo Shader Precompile, and validated user env vars).
    if let Some(opts) = launch_options {
        if opts.hdr10 {
            env_vars.insert("HIVE_HDR10".into(), "1".into());
            env_vars.insert("BOGDY_HDR10".into(), "1".into());
            env_vars.insert("LARP_HDR10".into(), "1".into());
            env_vars.insert("DARNER_HDR10".into(), "1".into());
        }
        if opts.turbo_shader_precompile {
            env_vars.insert("HIVE_TURBO_SHADER_PRECOMPILE".into(), "1".into());
            env_vars.insert("BOGDY_SHADER_PRECOMPILE_TURBO".into(), "1".into());
            env_vars.insert("LARP_SHADER_PRECOMPILE_TURBO".into(), "1".into());
            env_vars.insert("DXVK_STATE_CACHE".into(), "1".into());
        }
        for (k, v) in launch_options::safe_env_entries(Some(opts)) {
            if !v.contains(['\r', '\n', '\0']) {
                env_vars.insert(k, v);
            }
        }
    }

    let has_ini = config::has_existing_settings_ini(&install_dir);
    // Forward `resolution` from settings.ini via `LARP_RESOLUTION` / `BOGDY_RESOLUTION` because
    // Vodka/Larp ignore `resolution` inside settings.ini and otherwise default to 4K (3840x2160).
    if let Some(ini_path) = config::find_port_settings_file(&install_dir)
        && let Ok(Some(res_val)) = config::read_ini_value(&ini_path, "picture", "resolution")
    {
        let trimmed = res_val.trim();
        if !trimmed.is_empty()
            && !trimmed.eq_ignore_ascii_case("default")
            && !trimmed.contains(['\r', '\n', '\0'])
        {
            env_vars
                .entry("LARP_RESOLUTION".into())
                .or_insert_with(|| trimmed.to_string());
            env_vars
                .entry("BOGDY_RESOLUTION".into())
                .or_insert_with(|| trimmed.to_string());
        }
    }

    for (k, v) in first_run_env_overrides {
        if k.trim().is_empty() || v.contains(['\r', '\n', '\0']) {
            continue;
        }
        let is_always_applied = k.starts_with("HIVE_")
            || k.starts_with("HIVEQUEEN_")
            || k.starts_with("AMERICASM_")
            || k == "BOGDY_DATA_DIR"
            || k == "LARP_DATA_DIR"
            || k == "LARP_MOUSE_RAW_THREAD";
        if is_always_applied || !has_ini {
            env_vars.insert(k.clone(), v.clone());
        }
    }

    Ok(LaunchPlan {
        executable,
        working_dir: install_dir,
        args,
        env_vars,
        has_existing_settings_ini: has_ini,
    })
}

fn split_extra_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in input.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
            }
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            '\0' => {}
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

pub fn launch_port(
    port: &PortEntry,
    roots: &StationRoots,
    game_folder: &Path,
    console_mode: &str,
    first_run_env_overrides: &BTreeMap<String, String>,
) -> Result<RunningPort, RunnerError> {
    launch_port_with_options(
        port,
        roots,
        game_folder,
        console_mode,
        first_run_env_overrides,
        None,
    )
}

pub fn launch_port_with_options(
    port: &PortEntry,
    roots: &StationRoots,
    game_folder: &Path,
    console_mode: &str,
    first_run_env_overrides: &BTreeMap<String, String>,
    launch_options: Option<&PortLaunchOptions>,
) -> Result<RunningPort, RunnerError> {
    let plan = build_launch_plan_with_options(
        port,
        roots,
        game_folder,
        console_mode,
        first_run_env_overrides,
        launch_options,
    )?;
    let verification = security::verify_pinned_binary(
        &plan.executable,
        &format!("port:{}", port.slug),
        &roots.security_manifest(),
    )
    .map_err(|error| failure(format!("Could not verify binary hash: {error}"), Vec::new()))?;

    match &verification {
        BinaryVerifyOutcome::BinaryHashMismatch { expected, actual, .. } => {
            return Err(failure(
                format!(
                    "Launch blocked: executable SHA-256 mismatch (expected {expected}, got {actual})."
                ),
                Vec::new(),
            ));
        }
        BinaryVerifyOutcome::ShadersHashMismatch { expected, actual, .. } => {
            return Err(failure(
                format!(
                    "Launch blocked: shader-replace SHA-256 mismatch (expected {expected}, got {actual})."
                ),
                Vec::new(),
            ));
        }
        BinaryVerifyOutcome::MissingOnDisk => {
            return Err(failure("Port executable is missing on disk.", Vec::new()));
        }
        BinaryVerifyOutcome::NotPinned { .. } | BinaryVerifyOutcome::Matched { .. } => {}
    }

    let exe_name = plan
        .executable
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();

    // Auto-provision Microsoft D3D12 Agility SDK 1.620.2 if missing (mandatory for Vodka D3D12 init).
    let mut sdk_state = sdk::ensure_port_sdks_from_shared_pool(roots, &plan.working_dir);
    if !sdk_state.has_agility_d3d12
        && sdk::install_agility_d3d12_online(&plan.working_dir, Some(&roots.shared_sdks())).is_ok()
    {
        sdk::mirror_sdk_to_shared_pool("agility-d3d12", &plan.working_dir, roots);
        sdk_state = sdk::inspect_port_sdks(&plan.working_dir);
    }
    if !sdk_state.has_agility_d3d12 && exe_name.contains("vodka") {
        return Err(failure(
            "Microsoft D3D12 Agility SDK 1.620.2 (D3D12\\D3D12Core.dll) é obrigatório para iniciar a Vodka. Abra a aba 'SDKs & Performance' e clique em 'Instalar' no D3D12 Agility SDK.",
            Vec::new(),
        ));
    }
    if dir_is_empty_or_missing(&plan.working_dir.join("shader-replace"))
        && dir_is_empty_or_missing(&plan.working_dir.join("shaders").join("replace"))
        && (exe_name.contains("bogdy") || exe_name.contains("vodka") || exe_name.contains("larp"))
    {
        return Err(failure(
            "Pasta 'shader-replace' ausente nesta build. Clique em 'Instalar / Atualizar Build (1 clique)' ou recompile a build para restaurar os shaders DXIL.",
            Vec::new(),
        ));
    }

    let shared_cache_dir = roots.shared_cache_dir(&cache_family_for_slug(&port.slug, &exe_name));
    migrate_legacy_cache_if_needed(&plan.working_dir, &shared_cache_dir);

    fs::create_dir_all(plan.working_dir.join("data"))
        .map_err(|e| failure(format!("Could not create port data folder: {e}"), Vec::new()))?;
    fs::create_dir_all(&shared_cache_dir)
        .map_err(|e| failure(format!("Could not create shared cache folder: {e}"), Vec::new()))?;
    let logs_dir = roots.logs();
    fs::create_dir_all(&logs_dir)
        .map_err(|e| failure(format!("Could not create logs folder: {e}"), Vec::new()))?;

    let log_file = logs_dir.join(format!("{}-game.log", port.slug));
    let log_handle = fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&log_file)
        .map_err(|e| failure(format!("Could not open game log: {e}"), Vec::new()))?;
    let stderr_handle = log_handle
        .try_clone()
        .map_err(|e| failure(format!("Could not clone game log handle: {e}"), Vec::new()))?;

    let mut command = Command::new(&plan.executable);
    apply_no_window(&mut command);
    command
        .args(&plan.args)
        .current_dir(&plan.working_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_handle))
        .stderr(Stdio::from(stderr_handle))
        .envs(&plan.env_vars);

    let mut child = command
        .spawn()
        .map_err(|e| failure(format!("Could not start port: {e}"), Vec::new()))?;
    track_launched_pid(child.id());

    // Probe the first ~900ms so immediate startup failures (missing shaders, missing DLLs,
    // invalid GTA VI exe, driver errors) are caught and reported instead of leaving a dead PID.
    for _ in 0..9 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        match child.try_wait() {
            Ok(Some(status)) if !status.success() => {
                let tail = read_port_log_tail(roots, &port.slug, 80).unwrap_or_default();
                let detail = tail
                    .iter()
                    .rev()
                    .map(|l| l.trim())
                    .find(|l| {
                        l.contains("Error:")
                            || l.contains("ERROR")
                            || l.contains("fatal")
                            || l.contains("panicked")
                    })
                    .or_else(|| tail.iter().rev().map(|l| l.trim()).find(|l| !l.is_empty()))
                    .unwrap_or("verifique a aba Segurança & Logs para detalhes.");
                let msg = format!("A build encerrou ao iniciar ({status}): {detail}");
                write_port_ops_log(roots, &port.slug, "Falha ao Iniciar Jogo", &tail);
                return Err(failure(msg, tail));
            }
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(_) => break,
        }
    }

    Ok(RunningPort {
        child,
        executable: plan.executable,
        log_file,
        verification,
    })
}

/// Parses progress numbers (`1234/53156`, `50,727 of 53,156`, `95%`) from a precompiler log line.
pub fn parse_precompile_progress(slug: &str, raw_line: &str) -> PrecompileProgress {
    let clean = strip_ansi_codes(raw_line).trim().to_string();
    let mut current: Option<u64> = None;
    let mut total: Option<u64> = None;
    let mut percent: Option<u8> = None;

    let parse_num = |token: &str| -> Option<u64> {
        let digits: String = token
            .trim_matches(|c: char| !c.is_ascii_digit() && c != ',' && c != '.')
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        if digits.is_empty() {
            None
        } else {
            digits.parse::<u64>().ok()
        }
    };

    let tokens: Vec<&str> = clean.split_whitespace().collect();
    for (idx, tok) in tokens.iter().enumerate() {
        if let Some((a, b)) = tok.split_once('/')
            && let (Some(c), Some(t)) = (parse_num(a), parse_num(b))
            && t > 0
            && c <= t
        {
            current = Some(c);
            total = Some(t);
        }
        if tok.eq_ignore_ascii_case("of")
            && idx > 0
            && idx + 1 < tokens.len()
            && let (Some(c), Some(t)) = (parse_num(tokens[idx - 1]), parse_num(tokens[idx + 1]))
            && t > 0
            && c <= t
        {
            current = Some(c);
            total = Some(t);
        }
        if let Some(pct_raw) = tok.trim_matches(|c: char| c == '(' || c == ')' || c == ',' || c == ';').strip_suffix('%')
            && let Ok(p) = pct_raw.trim().parse::<f64>()
            && (0.0..=100.0).contains(&p)
        {
            percent = Some(p.round() as u8);
        }
    }

    if percent.is_none()
        && let (Some(c), Some(t)) = (current, total)
        && t > 0
    {
        percent = Some(((c.saturating_mul(100)) / t).min(100) as u8);
    }

    PrecompileProgress {
        slug: slug.to_string(),
        current,
        total,
        percent,
        line: clean,
    }
}

/// Runs offline Turbo shader/pipeline precompilation into the persistent shared cache directory
/// (`%LOCALAPPDATA%\HiVE Station\cache\<family>`) without opening a console window.
pub fn precompile_port_pipelines(
    port: &PortEntry,
    roots: &StationRoots,
    game_folder: &Path,
) -> Result<PrecompileResult, RunnerError> {
    precompile_port_pipelines_with_progress(port, roots, game_folder, |_| {})
}

/// Streaming variant of `precompile_port_pipelines` that reports live progress updates to `on_progress`.
pub fn precompile_port_pipelines_with_progress<F>(
    port: &PortEntry,
    roots: &StationRoots,
    game_folder: &Path,
    on_progress: F,
) -> Result<PrecompileResult, RunnerError>
where
    F: Fn(PrecompileProgress) + Send + Sync,
{
    ensure_port_allowed(port)?;
    let Some(install_dir) = roots.port_install(&port.slug) else {
        return Err(failure("Invalid port identifier.", Vec::new()));
    };
    let Some(executable) = ports::find_installed_executable(&install_dir, &port.slug) else {
        return Err(failure("Instale ou compile esta build antes de pré-compilar pipelines.", Vec::new()));
    };
    ensure_no_links(&executable)?;
    let _ = heal_missing_port_shaders(roots, &port.slug, &install_dir);
    let mut sdk_state = sdk::ensure_port_sdks_from_shared_pool(roots, &install_dir);
    if !sdk_state.has_agility_d3d12
        && sdk::install_agility_d3d12_online(&install_dir, Some(&roots.shared_sdks())).is_ok()
    {
        sdk::mirror_sdk_to_shared_pool("agility-d3d12", &install_dir, roots);
        sdk_state = sdk::inspect_port_sdks(&install_dir);
    }
    let _ = sdk_state;

    let game_exe = game_folder.join("game_scarlett_master.exe");
    if !game_folder.is_dir() || !game_exe.is_file() {
        return Err(failure(
            "Selecione a pasta do jogo contendo game_scarlett_master.exe antes de pré-compilar pipelines.",
            Vec::new(),
        ));
    }

    let exe_name = executable
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let cache_family = cache_family_for_slug(&port.slug, &exe_name);
    let cache_dir = roots.shared_cache_dir(&cache_family);
    ensure_no_links(&cache_dir)?;
    migrate_legacy_cache_if_needed(&install_dir, &cache_dir);

    let data_dir = install_dir.join("data");
    fs::create_dir_all(&data_dir)
        .map_err(|e| failure(format!("Could not create port data folder: {e}"), Vec::new()))?;
    fs::create_dir_all(&cache_dir)
        .map_err(|e| failure(format!("Could not create shared cache folder: {e}"), Vec::new()))?;

    let mut env_vars = BTreeMap::new();
    env_vars.insert("HIVEQUEEN_ORCHESTRATOR".into(), "1".into());
    env_vars.insert("NO_COLOR".into(), "1".into());
    env_vars.insert("BOGDY_GAME_DIR".into(), game_folder.to_string_lossy().into());
    env_vars.insert("BOGDY_DATA_DIR".into(), data_dir.to_string_lossy().into());
    env_vars.insert("BOGDY_CACHE_DIR".into(), cache_dir.to_string_lossy().into());
    env_vars.insert("LARP_GAME_DIR".into(), game_folder.to_string_lossy().into());
    env_vars.insert("LARP_DATA_DIR".into(), data_dir.to_string_lossy().into());
    env_vars.insert("LARP_CACHE_DIR".into(), cache_dir.to_string_lossy().into());
    env_vars.insert("DARNER_HOME".into(), install_dir.to_string_lossy().into());
    env_vars.insert("DARNER_GAME_DIR".into(), game_folder.to_string_lossy().into());
    env_vars.insert("DARNER_DATA_DIR".into(), data_dir.to_string_lossy().into());
    env_vars.insert("DARNER_CACHE_DIR".into(), cache_dir.to_string_lossy().into());
    env_vars.insert("DARNER_UPDATE_CHECK".into(), "0".into());

    apply_port_sdk_and_shader_env(&install_dir, &mut env_vars);

    let threads = apply_pipeline_turbo_env(&mut env_vars);
    let game_arg = game_folder.to_string_lossy().to_string();
    let threads_arg = threads.to_string();
    let args = if exe_name.contains("bogdy") {
        env_vars.insert("BOGDY_PREPARE_MODE".into(), "balanced".into());
        vec![
            "prepare-shaders".to_string(),
            game_arg.clone(),
            "--prepare-mode".to_string(),
            "balanced".to_string(),
            "--jobs".to_string(),
            threads_arg.clone(),
        ]
    } else if exe_name.contains("vodka") {
        vec![
            "prepare-shaders".to_string(),
            game_arg.clone(),
            "--pipelines".to_string(),
            "--jobs".to_string(),
            threads_arg.clone(),
        ]
    } else {
        vec![
            "prepare-shaders".to_string(),
            game_arg.clone(),
            "--pipelines".to_string(),
        ]
    };

    on_progress(PrecompileProgress {
        slug: port.slug.clone(),
        current: None,
        total: None,
        percent: Some(0),
        line: format!("Iniciando pré-compilação Turbo ({threads} threads)…"),
    });

    let run_streaming = |cmd_args: &[String]| -> Result<(std::process::ExitStatus, Vec<String>), RunnerError> {
        let mut command = Command::new(&executable);
        apply_no_window(&mut command);
        command
            .args(cmd_args)
            .current_dir(&install_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .envs(&env_vars);

        let mut child = command.spawn().map_err(|e| {
            failure(
                format!("Falha ao executar pré-compilação de pipelines: {e}"),
                Vec::new(),
            )
        })?;

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let collected = std::sync::Mutex::new(Vec::<String>::new());

        let pump = |mut reader: Box<dyn Read + Send>| {
            let mut buf = [0u8; 4096];
            let mut pending = Vec::<u8>::new();
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        for &b in &buf[..n] {
                            if b == b'\n' || b == b'\r' {
                                if !pending.is_empty() {
                                    let raw = String::from_utf8_lossy(&pending).to_string();
                                    pending.clear();
                                    let prog = parse_precompile_progress(&port.slug, &raw);
                                    if !prog.line.is_empty() {
                                        if let Ok(mut guard) = collected.lock() {
                                            guard.push(prog.line.clone());
                                            if guard.len() > 200 {
                                                let drop_n = guard.len() - 200;
                                                guard.drain(..drop_n);
                                            }
                                        }
                                        on_progress(prog);
                                    }
                                }
                            } else {
                                pending.push(b);
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            if !pending.is_empty() {
                let raw = String::from_utf8_lossy(&pending).to_string();
                let prog = parse_precompile_progress(&port.slug, &raw);
                if !prog.line.is_empty() {
                    if let Ok(mut guard) = collected.lock() {
                        guard.push(prog.line.clone());
                    }
                    on_progress(prog);
                }
            }
        };

        std::thread::scope(|s| {
            if let Some(out) = stdout {
                s.spawn(|| pump(Box::new(out)));
            }
            if let Some(err) = stderr {
                s.spawn(|| pump(Box::new(err)));
            }
        });

        let status = child.wait().map_err(|e| {
            failure(
                format!("Falha ao aguardar pré-compilação de pipelines: {e}"),
                Vec::new(),
            )
        })?;
        let lines = collected.into_inner().unwrap_or_default();
        Ok((status, lines))
    };

    let (mut status, mut lines) = run_streaming(&args)?;
    // Larp/CNF editions without `prepare-shaders` use `translate <game_dir> --pipelines --jobs <N>`.
    if !status.success() {
        let joined_lower = lines.join("\n").to_ascii_lowercase();
        if joined_lower.contains("unrecognized subcommand")
            || joined_lower.contains("invalid subcommand")
        {
            let fallback_args = vec![
                "translate".to_string(),
                game_arg,
                "--pipelines".to_string(),
                "--jobs".to_string(),
                threads_arg,
            ];
            let (fb_status, fb_lines) = run_streaming(&fallback_args)?;
            status = fb_status;
            lines = fb_lines;
        }
    }

    let ok = status.success();
    if ok {
        on_progress(PrecompileProgress {
            slug: port.slug.clone(),
            current: None,
            total: None,
            percent: Some(100),
            line: "Pré-compilação concluída (100%)!".into(),
        });
    }
    let last_err = lines
        .iter()
        .rev()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .unwrap_or("sem saída adicional");
    let message = if ok {
        format!(
            "Pré-compilação Turbo concluída ({threads} threads) em {}.",
            cache_dir.display()
        )
    } else {
        format!("Pré-compilação finalizou com status {status}: {last_err}")
    };
    write_port_ops_log(roots, &port.slug, "Pré-compilação de Pipelines", &lines);

    Ok(PrecompileResult {
        ok,
        cache_dir,
        threads,
        log: lines,
        message,
    })
}

/// Reads the tail (up to `max_lines`) of `%LOCALAPPDATA%\HiVE Station\logs\<slug>-game.log`.
pub fn read_port_log_tail(roots: &StationRoots, slug: &str, max_lines: usize) -> io::Result<Vec<String>> {
    let Some(norm) = ports::normalize_slug(slug) else {
        return Ok(Vec::new());
    };
    let log_file = roots.logs().join(format!("{norm}-game.log"));
    let text = match fs::read_to_string(&log_file) {
        Ok(content) => content,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let lines: Vec<String> = text.lines().map(strip_ansi_codes).collect();
    let keep = max_lines.min(1_000);
    if lines.len() > keep {
        Ok(lines[lines.len() - keep..].to_vec())
    } else {
        Ok(lines)
    }
}

fn strip_ansi_codes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn tracked_pids() -> &'static Mutex<BTreeSet<u32>> {
    static PIDS: OnceLock<Mutex<BTreeSet<u32>>> = OnceLock::new();
    PIDS.get_or_init(|| Mutex::new(BTreeSet::new()))
}

fn track_launched_pid(pid: u32) {
    if pid == 0 {
        return;
    }
    if let Ok(mut pids) = tracked_pids().lock() {
        pids.insert(pid);
    }
}

fn is_tracked_pid(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    tracked_pids()
        .lock()
        .map(|pids| pids.contains(&pid))
        .unwrap_or(false)
}

/// Fast zero-subprocess probe checking if a Windows process PID launched by this app is still alive.
/// Arbitrary system PIDs are always rejected (`false`).
pub fn is_process_running(pid: u32) -> bool {
    if !is_tracked_pid(pid) {
        return false;
    }
    if pid == 0 {
        return false;
    }
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        const STILL_ACTIVE: u32 = 259;

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn OpenProcess(
                desired_access: u32,
                inherit_handle: i32,
                process_id: u32,
            ) -> *mut c_void;
            fn GetExitCodeProcess(process: *mut c_void, exit_code: *mut u32) -> i32;
            fn CloseHandle(handle: *mut c_void) -> i32;
        }

        let alive = unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                false
            } else {
                let mut exit_code: u32 = 0;
                let ok = GetExitCodeProcess(handle, &mut exit_code);
                let _ = CloseHandle(handle);
                ok != 0 && exit_code == STILL_ACTIVE
            }
        };
        if !alive && let Ok(mut pids) = tracked_pids().lock() {
            pids.remove(&pid);
        }
        alive
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn terminate_process_tree(pid: u32) -> io::Result<()> {
    if !is_tracked_pid(pid) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "PID nao pertence a uma build lancada pelo HiVE Station.",
        ));
    }
    #[cfg(windows)]
    {
        let mut cmd = Command::new("taskkill");
        apply_no_window(&mut cmd);
        let output = cmd
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .output()?;
        if output.status.success() {
            if let Ok(mut pids) = tracked_pids().lock() {
                pids.remove(&pid);
            }
            Ok(())
        } else {
            Err(io::Error::other(
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            ))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Process-tree termination is only available on Windows.",
        ))
    }
}

fn rotate_install_binary(
    temporary_exe: &Path,
    installed_exe: &Path,
    log: &[String],
) -> Result<(), RunnerError> {
    if installed_exe.exists() {
        let backup = installed_exe.with_extension("exe.previous");
        if backup.exists() {
            fs::remove_file(&backup)
                .map_err(|e| failure(format!("Could not rotate previous backup: {e}"), log.to_vec()))?;
        }
        fs::rename(installed_exe, &backup)
            .map_err(|e| failure(format!("Could not back up previous executable: {e}"), log.to_vec()))?;
        if let Err(error) = fs::rename(temporary_exe, installed_exe) {
            let _ = fs::rename(&backup, installed_exe);
            return Err(failure(
                format!("Could not install new executable: {error}"),
                log.to_vec(),
            ));
        }
        let _ = fs::remove_file(backup);
    } else {
        fs::rename(temporary_exe, installed_exe)
            .map_err(|e| failure(format!("Could not install new executable: {e}"), log.to_vec()))?;
    }
    Ok(())
}

fn cargo_binary_names(metadata: &Value) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(packages) = metadata.get("packages").and_then(Value::as_array) {
        for package in packages {
            let Some(targets) = package.get("targets").and_then(Value::as_array) else {
                continue;
            };
            for target in targets {
                let is_bin = target
                    .get("kind")
                    .and_then(Value::as_array)
                    .is_some_and(|kinds| kinds.iter().any(|kind| kind.as_str() == Some("bin")));
                let name = target
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if is_bin
                    && !name.starts_with("build-script")
                    && !["xtask", "queue-report"].contains(&name.to_ascii_lowercase().as_str())
                    && !name.starts_with("test")
                    && !name.starts_with("bench")
                {
                    names.push(name.to_string());
                }
            }
        }
    }
    names.sort();
    names.dedup();
    names
}

fn select_runner_exe(release_dir: &Path, slug: &str, names: &[String]) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    for entry in fs::read_dir(release_dir).ok()?.flatten() {
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).ok()?;
        if metadata.file_type().is_symlink()
            || is_reparse_point(&metadata)
            || !metadata.is_file()
            || !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        {
            continue;
        }
        candidates.push(path);
    }
    let basename = |path: &Path| {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .replace('-', "")
            .to_ascii_lowercase()
    };
    let aliases = [
        slug.replace('-', "").to_ascii_lowercase(),
        "bogdy".into(),
        "vodka".into(),
        "victoryamd".into(),
        "larp".into(),
        "darner".into(),
        "minixs".into(),
        "victory".into(),
        "justcity".into(),
    ];
    for alias in aliases {
        if let Some(exact) = candidates
            .iter()
            .find(|candidate| basename(candidate) == alias)
        {
            return Some(exact.clone());
        }
    }
    for name in names {
        let normalized = name.replace('-', "").to_ascii_lowercase();
        if let Some(exact) = candidates
            .iter()
            .find(|candidate| basename(candidate) == normalized)
        {
            return Some(exact.clone());
        }
    }
    candidates.into_iter().max_by_key(|path| {
        fs::metadata(path)
            .map(|metadata| metadata.len())
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarantined_port_entry_is_blocked_from_sync_build_and_launch() {
        let roots = StationRoots::from_root(std::env::temp_dir().join("hive-core-runner-q"));
        let mut quarantined_entry = ports::find_by_slug("vodka").unwrap();
        quarantined_entry.quarantined = true;
        quarantined_entry.quarantine_reason_pt = Some("Bloqueado em teste.".into());
        assert!(sync_source(&quarantined_entry, &roots).is_err());
        assert!(build_source(&quarantined_entry, Path::new("."), &roots, true).is_err());
        assert!(
            build_launch_plan(
                &quarantined_entry,
                &roots,
                Path::new("."),
                "series-x",
                &BTreeMap::new()
            )
            .is_err()
        );
    }

    #[test]
    fn launch_plan_respects_existing_settings_ini_for_f10_control() {
        let dir = std::env::temp_dir().join(format!("hive-core-f10-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let roots = StationRoots::from_root(dir.join("HiVE Station"));
        roots.ensure_layout().unwrap();

        let port = ports::find_by_slug(ports::HIVE_VICTORY_SLUG).unwrap();
        let install = roots.port_install(&port.slug).unwrap();
        fs::create_dir_all(&install).unwrap();
        fs::write(install.join("bogdy.exe"), b"MZ").unwrap();

        let game_dir = dir.join("game");
        fs::create_dir_all(&game_dir).unwrap();
        fs::write(game_dir.join("game_scarlett_master.exe"), b"MZ").unwrap();

        let mut first_run_env = BTreeMap::new();
        first_run_env.insert("LARP_UPSCALER".into(), "dlss".into());

        // Before settings.ini exists: first-run env vars ARE passed, and bogdy receives `run`.
        let plan_first =
            build_launch_plan(&port, &roots, &game_dir, "series-x", &first_run_env).unwrap();
        assert!(!plan_first.has_existing_settings_ini);
        assert_eq!(plan_first.args.first().map(String::as_str), Some("run"));
        assert!(plan_first.args.iter().any(|a| a == "--execute"));
        assert_eq!(
            plan_first.env_vars.get("HIVEQUEEN_ORCHESTRATOR").map(String::as_str),
            Some("1")
        );
        assert_eq!(plan_first.env_vars.get("LARP_UPSCALER").map(String::as_str), Some("dlss"));

        // After F10 creates settings.ini: graphics overrides are NOT passed, but MP/orchestration overrides ARE.
        let title_dir = install.join("data").join("545408A7");
        fs::create_dir_all(&title_dir).unwrap();
        fs::write(title_dir.join("settings.ini"), "[picture]\nupscaler = fsr\n").unwrap();
        first_run_env.insert("AMERICASM_MP".into(), "1".into());

        let plan_after =
            build_launch_plan(&port, &roots, &game_dir, "series-x", &first_run_env).unwrap();
        assert!(plan_after.has_existing_settings_ini);
        assert!(!plan_after.env_vars.contains_key("LARP_UPSCALER"));
        assert_eq!(plan_after.env_vars.get("AMERICASM_MP").map(String::as_str), Some("1"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn git_command_uses_cli_credential_override_and_runs_cleanly() {
        let mut log = Vec::new();
        let version = run_git(&["--version"], None, &mut log).unwrap();
        assert!(
            version.to_ascii_lowercase().contains("git version"),
            "unexpected git version output: {version}"
        );
    }

    #[test]
    fn third_party_ports_never_allow_prebuilt_release_download() {
        let roots = StationRoots::from_root(std::env::temp_dir().join("hive-core-3p-policy"));
        let third_party = ports::find_by_slug("victory-bogdy").unwrap();
        assert!(!third_party.official_locked);
        assert!(install_prebuilt_official_release(&third_party, &roots).is_err());
    }

    #[test]
    fn shared_cache_and_turbo_defaults_apply_and_allow_user_override() {
        let dir = std::env::temp_dir().join(format!("hive-core-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let roots = StationRoots::from_root(dir.join("HiVE Station"));
        roots.ensure_layout().unwrap();

        let port = ports::find_by_slug(ports::HIVE_VICTORY_SLUG).unwrap();
        let install = roots.port_install(&port.slug).unwrap();
        fs::create_dir_all(install.join("cache").join("pso")).unwrap();
        fs::write(install.join("bogdy.exe"), b"MZ").unwrap();
        fs::write(install.join("cache").join("pso").join("blob.bin"), b"PSO1").unwrap();

        let game_dir = dir.join("game");
        fs::create_dir_all(&game_dir).unwrap();
        fs::write(game_dir.join("game_scarlett_master.exe"), b"MZ").unwrap();

        assert_eq!(cache_family_for_slug("hivequeen-victory", "bogdy.exe"), "bogdy");
        assert_eq!(cache_family_for_slug("hivequeen-larp", "larp.exe"), "larp");
        assert_eq!(cache_family_for_slug("darner-port", "darner.exe"), "darner");

        let shared = roots.shared_cache_dir("bogdy");
        migrate_legacy_cache_if_needed(&install, &shared);
        assert_eq!(fs::read(shared.join("pso").join("blob.bin")).unwrap(), b"PSO1");

        let mut opts = PortLaunchOptions::default();
        opts.env_vars.insert("BOGDY_PRELOAD_THREADS".into(), "12".into());
        let plan = build_launch_plan_with_options(
            &port,
            &roots,
            &game_dir,
            "series-x",
            &BTreeMap::new(),
            Some(&opts),
        )
        .unwrap();
        assert_eq!(
            plan.env_vars.get("BOGDY_CACHE_DIR").map(String::as_str),
            Some(shared.to_string_lossy().as_ref())
        );
        assert_eq!(
            plan.env_vars.get("BOGDY_PIPELINE_HOLD_PRIORITY").map(String::as_str),
            Some("normal")
        );
        assert_eq!(
            plan.env_vars.get("LARP_PIPELINE_HOLD_PRIORITY").map(String::as_str),
            Some("normal")
        );
        let larp_threads: usize = plan
            .env_vars
            .get("LARP_PRELOAD_THREADS")
            .unwrap()
            .parse()
            .unwrap();
        assert!((4..=24).contains(&larp_threads));
        // User override wins over default
        assert_eq!(
            plan.env_vars.get("BOGDY_PRELOAD_THREADS").map(String::as_str),
            Some("12")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn binary_explicit_mp_marker_detection_works() {
        let dir = std::env::temp_dir().join(format!("hive-core-mp-marker-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let yes = dir.join("bogdy-mp.exe");
        let no = dir.join("bogdy-old.exe");
        let missing = dir.join("does-not-exist.exe");

        let mut payload = vec![0u8; 65_530];
        payload.extend_from_slice(b"HIVE_EXPLICIT_MP_DLL");
        payload.extend_from_slice(&[0u8; 1024]);
        fs::write(&yes, payload).unwrap();
        fs::write(&no, b"MZ-no-mp-marker-here").unwrap();

        assert!(binary_supports_explicit_mp(&yes));
        assert!(!binary_supports_explicit_mp(&no));
        assert!(!binary_supports_explicit_mp(&missing));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn github_release_asset_picker_and_sha256_lookup_are_strict() {
        let sample = serde_json::json!({
            "tag_name": "v0.4.0",
            "assets": [
                {
                    "name": "HiVE-EDITION-Bogdy-v2.5.0-win64.zip",
                    "browser_download_url": "https://github.com/BeCoR3/HiVE_STATION/releases/download/v0.4.0/HiVE-EDITION-Bogdy-v2.5.0-win64.zip"
                },
                {
                    "name": "HiVE-AmericasM-client-v1.0.0-win64.zip",
                    "browser_download_url": "https://github.com/BeCoR3/HiVE_STATION/releases/download/v0.4.0/HiVE-AmericasM-client-v1.0.0-win64.zip"
                },
                {
                    "name": "SHA256SUMS.txt",
                    "browser_download_url": "https://github.com/BeCoR3/HiVE_STATION/releases/download/v0.4.0/SHA256SUMS.txt"
                },
                {
                    "name": "HiVE-EDITION-Bogdy-evil.zip",
                    "browser_download_url": "https://evil.example/HiVE-EDITION-Bogdy-evil.zip"
                }
            ]
        });

        let bogdy = pick_release_assets(&sample, "https://github.com/", Some("HiVE-EDITION-Bogdy-")).unwrap();
        assert_eq!(bogdy.zip_name, "HiVE-EDITION-Bogdy-v2.5.0-win64.zip");

        let mp = pick_release_assets(&sample, "https://github.com/", Some("HiVE-AmericasM-client-")).unwrap();
        assert_eq!(mp.zip_name, "HiVE-AmericasM-client-v1.0.0-win64.zip");

        let sums = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa *HiVE-EDITION-Bogdy-v2.5.0-win64.zip\n\
                    BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB  HiVE-AmericasM-client-v1.0.0-win64.zip\n";
        assert_eq!(
            find_sha256_in_sums(sums, "HiVE-EDITION-Bogdy-v2.5.0-win64.zip").as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
        assert_eq!(
            find_sha256_in_sums(sums, "HiVE-AmericasM-client-v1.0.0-win64.zip").as_deref(),
            Some("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
        );
        assert!(find_sha256_in_sums(sums, "missing.zip").is_none());

        // Missing SHA256SUMS.txt must fail closed
        let no_sums = serde_json::json!({
            "tag_name": "v0.4.0",
            "assets": [{
                "name": "HiVE-EDITION-Bogdy-v2.5.0-win64.zip",
                "browser_download_url": "https://github.com/BeCoR3/HiVE_STATION/releases/download/v0.4.0/HiVE-EDITION-Bogdy-v2.5.0-win64.zip"
            }]
        });
        assert!(pick_release_assets(&no_sums, "https://github.com/", Some("HiVE-EDITION-Bogdy-")).is_err());
    }
}
