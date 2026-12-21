//! Local toolchain detection and zero-Admin portable provisioning (`MinGit` + `Rust/Cargo`).
//!
//! All portable tools live strictly inside `%LOCALAPPDATA%\HiVE Station\tools\` so standard
//! Windows accounts never require Administrator rights or global `PATH` edits.

use crate::paths::{StationRoots, is_reparse_point};
use crate::sdk::{TempDirGuard, extract_zip_native_tar, winhttp_download_https};
use crate::security;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// GitHub releases API endpoint for official Git for Windows (`MinGit-*-64-bit.zip`).
pub const GIT_FOR_WINDOWS_API_URL: &str =
    "https://api.github.com/repos/git-for-windows/git/releases/latest";

/// Official Rustup installer URL for `x86_64-pc-windows-msvc`.
pub const OFFICIAL_RUSTUP_INIT_URL: &str =
    "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe";

/// Official SHA-256 checksum URL for `rustup-init.exe` (`x86_64-pc-windows-msvc`).
pub const OFFICIAL_RUSTUP_SHA256_URL: &str =
    "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe.sha256";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolchainStatus {
    pub has_git: bool,
    pub git_path: Option<PathBuf>,
    pub git_is_portable: bool,
    pub has_rust: bool,
    pub cargo_path: Option<PathBuf>,
    pub rust_is_portable: bool,
    pub has_msvc: bool,
    pub msvc_path: Option<PathBuf>,
    pub has_windows_sdk: bool,
    pub all_ready: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolchainInstallResult {
    pub tool: String,
    pub installed_path: PathBuf,
    pub version_tag: Option<String>,
    pub sha256: Option<String>,
    pub log: Vec<String>,
}

/// Returns `%LOCALAPPDATA%\HiVE Station\tools`.
pub fn portable_tools_dir(roots: &StationRoots) -> PathBuf {
    roots.root.join("tools")
}

/// Returns `%LOCALAPPDATA%\HiVE Station\tools\mingit`.
pub fn portable_mingit_dir(roots: &StationRoots) -> PathBuf {
    portable_tools_dir(roots).join("mingit")
}

/// Returns `%LOCALAPPDATA%\HiVE Station\tools\cargo`.
pub fn portable_cargo_home(roots: &StationRoots) -> PathBuf {
    portable_tools_dir(roots).join("cargo")
}

/// Returns `%LOCALAPPDATA%\HiVE Station\tools\rustup`.
pub fn portable_rustup_home(roots: &StationRoots) -> PathBuf {
    portable_tools_dir(roots).join("rustup")
}

/// Inspects Git, Cargo/Rust, MSVC Linker / VS Build Tools, and Windows SDK availability.
/// Checks `PATH`, standard user/system locations, and portable `%LOCALAPPDATA%\HiVE Station\tools\`.
pub fn inspect_toolchain() -> ToolchainStatus {
    let roots = StationRoots::from_environment();

    let git_path = resolve_git_exe();
    let git_is_portable = match (&roots, &git_path) {
        (Some(r), Some(p)) => p.starts_with(portable_mingit_dir(r)),
        _ => false,
    };

    let cargo_path = resolve_cargo_exe();
    let rust_is_portable = match (&roots, &cargo_path) {
        (Some(r), Some(p)) => p.starts_with(portable_cargo_home(r)),
        _ => false,
    };

    let msvc_path = find_msvc_linker();
    let has_msvc = msvc_path.is_some();
    let has_windows_sdk = has_windows_sdk_installed();
    let has_git = git_path.is_some();
    let has_rust = cargo_path.is_some();

    ToolchainStatus {
        has_git,
        git_path,
        git_is_portable,
        has_rust,
        cargo_path,
        rust_is_portable,
        has_msvc,
        msvc_path,
        has_windows_sdk,
        all_ready: has_git && has_rust && has_msvc && has_windows_sdk,
    }
}

/// Resolves `git.exe` checking:
/// 1. `PATH`
/// 2. `%LOCALAPPDATA%\HiVE Station\tools\mingit\cmd\git.exe`
/// 3. Standard Git for Windows install directories
pub fn resolve_git_exe() -> Option<PathBuf> {
    if let Some(found) = find_on_path("git.exe").or_else(|| find_on_path("git")) {
        return Some(found);
    }
    if let Some(roots) = StationRoots::from_environment() {
        let portable = portable_mingit_dir(&roots).join("cmd").join("git.exe");
        if portable.is_file() {
            return Some(portable);
        }
    }
    #[cfg(windows)]
    {
        let mut candidates = Vec::new();
        if let Some(pf) = std::env::var_os("ProgramFiles").map(PathBuf::from) {
            candidates.push(pf.join("Git").join("cmd").join("git.exe"));
        }
        if let Some(pf86) = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from) {
            candidates.push(pf86.join("Git").join("cmd").join("git.exe"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            candidates.push(
                local
                    .join("Programs")
                    .join("Git")
                    .join("cmd")
                    .join("git.exe"),
            );
        }
        for cand in candidates {
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

/// Resolves `cargo.exe` checking:
/// 1. `PATH`
/// 2. `%USERPROFILE%\.cargo\bin\cargo.exe`
/// 3. `%LOCALAPPDATA%\HiVE Station\tools\cargo\bin\cargo.exe`
pub fn resolve_cargo_exe() -> Option<PathBuf> {
    if let Some(found) = find_on_path("cargo.exe").or_else(|| find_on_path("cargo")) {
        return Some(found);
    }
    if let Some(home) = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
    {
        let user_cargo = home.join(".cargo").join("bin").join(exe_name("cargo"));
        if user_cargo.is_file() {
            return Some(user_cargo);
        }
    }
    if let Some(roots) = StationRoots::from_environment() {
        let portable = portable_cargo_home(&roots)
            .join("bin")
            .join(exe_name("cargo"));
        if portable.is_file() {
            return Some(portable);
        }
    }
    None
}

/// Returns `CARGO_HOME` and `RUSTUP_HOME` environment overrides when `resolve_cargo_exe()`
/// resolves to the portable Rust toolchain inside `%LOCALAPPDATA%\HiVE Station\tools\`.
pub fn portable_rust_env() -> Vec<(String, String)> {
    let Some(roots) = StationRoots::from_environment() else {
        return Vec::new();
    };
    let Some(cargo_exe) = resolve_cargo_exe() else {
        return Vec::new();
    };
    let cargo_home = portable_cargo_home(&roots);
    let rustup_home = portable_rustup_home(&roots);
    if cargo_exe.starts_with(&cargo_home) {
        vec![
            (
                "CARGO_HOME".to_string(),
                cargo_home.to_string_lossy().to_string(),
            ),
            (
                "RUSTUP_HOME".to_string(),
                rustup_home.to_string_lossy().to_string(),
            ),
        ]
    } else {
        Vec::new()
    }
}

/// Downloads the latest official `MinGit-*-64-bit.zip` from `git-for-windows/git`, strictly
/// verifies its SHA-256 against the release body checksum table (fail closed if missing or
/// mismatched), and extracts it to `%LOCALAPPDATA%\HiVE Station\tools\mingit\` (zero Admin).
pub fn install_portable_mingit() -> Result<ToolchainInstallResult, String> {
    let roots = StationRoots::from_environment()
        .ok_or_else(|| "LOCALAPPDATA não está definido neste ambiente Windows.".to_string())?;
    install_portable_mingit_into(&roots)
}

pub fn install_portable_mingit_into(roots: &StationRoots) -> Result<ToolchainInstallResult, String> {
    let mut log = vec![
        "[MINGIT] Consultando última release oficial em git-for-windows/git...".to_string(),
    ];
    let json_bytes = winhttp_download_https(
        GIT_FOR_WINDOWS_API_URL,
        4 * 1024 * 1024,
        Some("application/vnd.github+json"),
    )?;
    let release: Value = serde_json::from_slice(&json_bytes)
        .map_err(|e| format!("JSON inválido da release Git for Windows: {e}"))?;

    let tag = release
        .get("tag_name")
        .and_then(Value::as_str)
        .map(str::to_string);
    let body = release
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or_default();

    let (asset_name, download_url) = pick_mingit_64bit_asset(&release).ok_or_else(|| {
        "Nenhum pacote MinGit-*-64-bit.zip encontrado na última release do Git for Windows."
            .to_string()
    })?;

    let expected_sha = parse_release_body_sha256(body, &asset_name).ok_or_else(|| {
        format!(
            "BLOQUEADO: SHA-256 oficial de '{asset_name}' não encontrado nas notas da release Git for Windows."
        )
    })?;
    log.push(format!(
        "[MINGIT] Pacote selecionado: {asset_name} (SHA-256 esperado: {}...)",
        &expected_sha[..12]
    ));

    let temp = TempDirGuard::new("hive-mingit")?;
    let zip_path = temp.path.join("mingit.zip");
    let staging = temp.path.join("staging");

    log.push(format!("[MINGIT] Baixando {asset_name}..."));
    let zip_bytes = winhttp_download_https(&download_url, 160 * 1024 * 1024, None)?;
    fs::write(&zip_path, &zip_bytes)
        .map_err(|e| format!("Falha ao gravar {asset_name} temporário: {e}"))?;

    let actual_sha = security::sha256_file(&zip_path)
        .map_err(|e| format!("Falha ao calcular SHA-256 de {asset_name}: {e}"))?;
    if !actual_sha.eq_ignore_ascii_case(&expected_sha) {
        let _ = fs::remove_file(&zip_path);
        return Err(format!(
            "BLOQUEADO: SHA-256 de {asset_name} diverge! Esperado {expected_sha}, obtido {actual_sha}."
        ));
    }
    log.push(format!(
        "[SHA-256 OK] {asset_name} verificado ({}...).",
        &actual_sha[..12]
    ));

    extract_zip_native_tar(&zip_path, &staging, false)?;
    let _ = fs::remove_file(&zip_path);

    let staged_git = staging.join("cmd").join("git.exe");
    if !staged_git.is_file() {
        return Err("MinGit extraído sem cmd\\git.exe — pacote inválido.".into());
    }

    let tools_root = portable_tools_dir(roots);
    fs::create_dir_all(&tools_root)
        .map_err(|e| format!("Falha ao criar pasta tools: {e}"))?;
    let dest = portable_mingit_dir(roots);
    let backup = tools_root.join("mingit.previous");
    let _ = fs::remove_dir_all(&backup);
    if dest.exists() {
        fs::rename(&dest, &backup)
            .map_err(|e| format!("Falha ao preparar substituição do MinGit anterior: {e}"))?;
    }

    // Move staging into dest (fallback to recursive copy if temp is on a different volume).
    let moved = if fs::rename(&staging, &dest).is_ok() {
        Ok(())
    } else {
        copy_dir_recursive(&staging, &dest)
    };
    if let Err(err) = moved {
        if backup.exists() && !dest.exists() {
            let _ = fs::rename(&backup, &dest);
        }
        return Err(format!("Falha ao instalar MinGit portátil: {err}"));
    }
    let _ = fs::remove_dir_all(&backup);

    let installed_git = dest.join("cmd").join("git.exe");
    log.push(format!(
        "[OK] MinGit portátil instalado em {} (sem Admin).",
        installed_git.display()
    ));
    Ok(ToolchainInstallResult {
        tool: "mingit".into(),
        installed_path: installed_git,
        version_tag: tag,
        sha256: Some(actual_sha),
        log,
    })
}

/// Parses the official `rustup-init.exe.sha256` payload (`<64-hex>` or `<64-hex>  rustup-init.exe`).
pub fn parse_rustup_sha256(content: &str) -> Option<String> {
    let token = content.split_whitespace().next()?;
    if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(token.to_ascii_lowercase())
    } else {
        None
    }
}

/// Downloads official `rustup-init.exe` from `static.rust-lang.org`, verifies its official
/// SHA-256 checksum (fail closed if missing or mismatched), checks Authenticode (rejecting
/// tampered/invalid/revoked signatures while permitting `NotSigned` official rustup builds),
/// and runs it silently (`CREATE_NO_WINDOW`) into `%LOCALAPPDATA%\HiVE Station\tools\{cargo,rustup}`
/// (zero Admin, zero PATH changes).
pub fn install_portable_rust() -> Result<ToolchainInstallResult, String> {
    let roots = StationRoots::from_environment()
        .ok_or_else(|| "LOCALAPPDATA não está definido neste ambiente Windows.".to_string())?;
    install_portable_rust_into(&roots)
}

pub fn install_portable_rust_into(roots: &StationRoots) -> Result<ToolchainInstallResult, String> {
    let mut log = vec![format!(
        "[RUST] Consultando SHA-256 oficial em {OFFICIAL_RUSTUP_SHA256_URL}..."
    )];

    let sha_bytes = winhttp_download_https(OFFICIAL_RUSTUP_SHA256_URL, 64 * 1024, None)?;
    let sha_text = String::from_utf8_lossy(&sha_bytes);
    let expected_sha = parse_rustup_sha256(&sha_text).ok_or_else(|| {
        "BLOQUEADO: SHA-256 oficial de rustup-init.exe ausente ou inválido.".to_string()
    })?;
    log.push(format!("[RUST] SHA-256 esperado: {expected_sha}"));
    log.push(format!(
        "[RUST] Baixando rustup-init.exe oficial de {OFFICIAL_RUSTUP_INIT_URL}..."
    ));

    let temp = TempDirGuard::new("hive-rustup")?;
    let installer = temp.path.join("rustup-init.exe");

    let bytes = winhttp_download_https(OFFICIAL_RUSTUP_INIT_URL, 64 * 1024 * 1024, None)?;
    fs::write(&installer, &bytes)
        .map_err(|e| format!("Falha ao gravar rustup-init.exe temporário: {e}"))?;

    let sha256 = security::sha256_file(&installer)
        .map_err(|e| format!("Falha ao calcular SHA-256 de rustup-init.exe: {e}"))?;
    if !sha256.eq_ignore_ascii_case(&expected_sha) {
        let _ = fs::remove_file(&installer);
        return Err(format!(
            "BLOQUEADO: SHA-256 de rustup-init.exe não confere (esperado {expected_sha}, obtido {sha256})."
        ));
    }

    let auth = security::verify_authenticode(&installer);
    log.push(format!(
        "[AUTHENTICODE] rustup-init.exe -> {:?} ({})",
        auth.status, auth.signer
    ));
    match auth.status {
        security::SignatureStatus::Valid => {
            log.push("[RUST] SHA-256 e assinatura Authenticode verificados com sucesso.".into());
        }
        security::SignatureStatus::NotSigned => {
            log.push(
                "[RUST] SHA-256 oficial verificado com sucesso (binário rustup oficial não usa Authenticode)."
                    .into(),
            );
        }
        status => {
            let _ = fs::remove_file(&installer);
            return Err(format!(
                "BLOQUEADO: assinatura Authenticode de rustup-init.exe inválida/adulterada ({status:?}, {}).",
                auth.signer
            ));
        }
    }

    let cargo_home = portable_cargo_home(roots);
    let rustup_home = portable_rustup_home(roots);
    fs::create_dir_all(&cargo_home)
        .map_err(|e| format!("Falha ao criar CARGO_HOME portátil: {e}"))?;
    fs::create_dir_all(&rustup_home)
        .map_err(|e| format!("Falha ao criar RUSTUP_HOME portátil: {e}"))?;

    log.push(format!(
        "[RUST] Instalando toolchain estável mínima em {} (sem Admin, sem alterar PATH)...",
        cargo_home.display()
    ));

    let mut cmd = Command::new(&installer);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.args([
        "-y",
        "--no-modify-path",
        "--default-toolchain",
        "stable",
        "--profile",
        "minimal",
    ])
    .env("CARGO_HOME", &cargo_home)
    .env("RUSTUP_HOME", &rustup_home)
    .current_dir(&temp.path)
    .stdin(Stdio::null());

    let output = cmd
        .output()
        .map_err(|e| format!("Falha ao executar rustup-init.exe: {e}"))?;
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

    let _ = fs::remove_file(&installer);

    if !output.status.success() {
        return Err(format!(
            "rustup-init.exe terminou com erro ({}).",
            output.status
        ));
    }

    let cargo_exe = cargo_home.join("bin").join(exe_name("cargo"));
    if !cargo_exe.is_file() {
        return Err("rustup-init.exe concluiu, mas cargo.exe não foi encontrado.".into());
    }

    log.push(format!(
        "[OK] Rust/Cargo portátil instalado em {} (sem Admin).",
        cargo_exe.display()
    ));
    Ok(ToolchainInstallResult {
        tool: "rust".into(),
        installed_path: cargo_exe,
        version_tag: Some("stable-minimal".into()),
        sha256: Some(sha256),
        log,
    })
}

fn pick_mingit_64bit_asset(release: &Value) -> Option<(String, String)> {
    let assets = release.get("assets")?.as_array()?;
    for asset in assets {
        let name = asset.get("name").and_then(Value::as_str).unwrap_or("");
        let lower = name.to_ascii_lowercase();
        if lower.starts_with("mingit-")
            && lower.ends_with("-64-bit.zip")
            && !lower.contains("busybox")
        {
            let url = asset
                .get("browser_download_url")
                .and_then(Value::as_str)?;
            if url.starts_with("https://") {
                return Some((name.to_string(), url.to_string()));
            }
        }
    }
    None
}

/// Parses a Git for Windows release body checksum table (or `sha256sum` lines) and extracts
/// the exact 64-hex SHA-256 digest for `filename`.
pub fn parse_release_body_sha256(body: &str, filename: &str) -> Option<String> {
    let target_lower = filename.trim().to_ascii_lowercase();
    for raw_line in body.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        // Markdown table: `MinGit-2.47.1-64-bit.zip | <64-hex>` (with optional backticks/outer pipes)
        if line.contains('|') {
            let cols: Vec<&str> = line
                .split('|')
                .map(|c| c.trim().trim_matches('`').trim())
                .filter(|c| !c.is_empty())
                .collect();
            if cols.len() >= 2
                && cols[0].to_ascii_lowercase() == target_lower
                && let Some(hash) = extract_sha256_token(cols[1])
            {
                return Some(hash);
            }
            if cols.len() >= 2
                && cols[1].trim_start_matches('*').to_ascii_lowercase() == target_lower
                && let Some(hash) = extract_sha256_token(cols[0])
            {
                return Some(hash);
            }
        }
        // Fallback: `<64-hex>  *MinGit-2.47.1-64-bit.zip`
        let mut parts = line.split_whitespace();
        if let (Some(first), Some(second)) = (parts.next(), parts.next()) {
            let cleaned_name = second
                .trim_matches('`')
                .trim_start_matches('*')
                .to_ascii_lowercase();
            if cleaned_name == target_lower
                && let Some(hash) = extract_sha256_token(first.trim_matches('`'))
            {
                return Some(hash);
            }
        }
    }
    None
}

fn extract_sha256_token(raw: &str) -> Option<String> {
    let candidate = raw.trim().trim_matches('`');
    if candidate.len() == 64 && candidate.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(candidate.to_ascii_lowercase())
    } else {
        None
    }
}

fn exe_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    }
}

fn find_on_path(binary: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let candidate = dir.join(binary);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn find_msvc_linker() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        // 1. Check PATH, skipping Git/Unix coreutils `link.exe`.
        if let Some(path_var) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path_var) {
                let lower = dir.to_string_lossy().to_ascii_lowercase();
                if lower.contains("\\git\\") || lower.contains("\\mingit\\") || lower.ends_with("usr\\bin") {
                    continue;
                }
                let cand = dir.join("link.exe");
                if cand.is_file() && lower.contains("msvc") {
                    return Some(cand);
                }
            }
        }

        // 2. Query vswhere.exe if Visual Studio Installer is present.
        if let Some(pf86) = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from) {
            let vswhere = pf86
                .join("Microsoft Visual Studio")
                .join("Installer")
                .join("vswhere.exe");
            if vswhere.is_file() {
                let mut cmd = Command::new(&vswhere);
                cmd.creation_flags(CREATE_NO_WINDOW).args([
                    "-latest",
                    "-products",
                    "*",
                    "-requires",
                    "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
                    "-property",
                    "installationPath",
                ]);
                if let Ok(out) = cmd.output()
                    && out.status.success()
                {
                    let install_dir = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !install_dir.is_empty()
                        && let Some(link) = find_msvc_linker_in_vs_root(Path::new(&install_dir))
                    {
                        return Some(link);
                    }
                }
            }
        }

        // 3. Fallback scan common VS Build Tools / Community / Pro / Enterprise paths.
        for env_key in ["ProgramFiles", "ProgramFiles(x86)"] {
            let Some(base) = std::env::var_os(env_key).map(PathBuf::from) else {
                continue;
            };
            let vs_base = base.join("Microsoft Visual Studio");
            for year in ["2022", "2019"] {
                for edition in ["BuildTools", "Community", "Professional", "Enterprise"] {
                    let root = vs_base.join(year).join(edition);
                    if let Some(link) = find_msvc_linker_in_vs_root(&root) {
                        return Some(link);
                    }
                }
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
fn find_msvc_linker_in_vs_root(vs_root: &Path) -> Option<PathBuf> {
    let msvc_dir = vs_root.join("VC").join("Tools").join("MSVC");
    let entries = fs::read_dir(&msvc_dir).ok()?;
    let mut versions: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort_by(|a, b| b.cmp(a));
    for ver in versions {
        let link = ver
            .join("bin")
            .join("Hostx64")
            .join("x64")
            .join("link.exe");
        if link.is_file() {
            return Some(link);
        }
    }
    None
}

fn has_windows_sdk_installed() -> bool {
    #[cfg(windows)]
    {
        let Some(pf86) = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from) else {
            return false;
        };
        let kits_lib = pf86.join("Windows Kits").join("10").join("Lib");
        let Ok(entries) = fs::read_dir(&kits_lib) else {
            return false;
        };
        entries.flatten().any(|e| {
            let p = e.path();
            p.is_dir() && p.join("um").join("x64").join("kernel32.lib").is_file()
        })
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let s_path = entry.path();
        let d_path = dst.join(entry.file_name());
        let meta = fs::symlink_metadata(&s_path)?;
        if meta.file_type().is_symlink() || is_reparse_point(&meta) {
            continue;
        }
        if meta.is_dir() {
            copy_dir_recursive(&s_path, &d_path)?;
        } else if meta.is_file() {
            fs::copy(&s_path, &d_path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_standard_mingit_64bit_and_skips_busybox() {
        let release = serde_json::json!({
            "tag_name": "v2.47.1.windows.1",
            "assets": [
                {
                    "name": "MinGit-2.47.1-busybox-64-bit.zip",
                    "browser_download_url": "https://github.com/git-for-windows/git/releases/download/v2.47.1.windows.1/MinGit-2.47.1-busybox-64-bit.zip"
                },
                {
                    "name": "MinGit-2.47.1-64-bit.zip",
                    "browser_download_url": "https://github.com/git-for-windows/git/releases/download/v2.47.1.windows.1/MinGit-2.47.1-64-bit.zip"
                }
            ]
        });
        let (name, url) = pick_mingit_64bit_asset(&release).unwrap();
        assert_eq!(name, "MinGit-2.47.1-64-bit.zip");
        assert!(url.starts_with("https://github.com/git-for-windows/git/"));
    }

    #[test]
    fn parses_git_for_windows_sha256_markdown_table_and_fails_closed() {
        let body = r#"
The following files are included in this release:

Filename | SHA-256
-------- | -------
Git-2.47.1-64-bit.exe | 1111111111111111111111111111111111111111111111111111111111111111
`MinGit-2.47.1-64-bit.zip` | `AABBCCDDEEFF00112233445566778899AABBCCDDEEFF00112233445566778899`
"#;
        let parsed = parse_release_body_sha256(body, "MinGit-2.47.1-64-bit.zip").unwrap();
        assert_eq!(
            parsed,
            "aabbccddeeff00112233445566778899aabbccddeeff00112233445566778899"
        );
        assert!(parse_release_body_sha256(body, "Missing-File.zip").is_none());
    }

    #[test]
    fn parses_sha256sum_format_fallback() {
        let body = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  *MinGit-2.47.1-64-bit.zip\n";
        let parsed = parse_release_body_sha256(body, "MinGit-2.47.1-64-bit.zip").unwrap();
        assert_eq!(
            parsed,
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        );
    }

    #[test]
    fn parses_rustup_sha256_formats() {
        let bare = "0dc87b5146cae6cc2f7dd73ba0c44d5937cdbb50b3937d6a5bb3b9a8f303876b\n";
        assert_eq!(
            parse_rustup_sha256(bare).as_deref(),
            Some("0dc87b5146cae6cc2f7dd73ba0c44d5937cdbb50b3937d6a5bb3b9a8f303876b")
        );
        let with_name =
            "0DC87B5146CAE6CC2F7DD73BA0C44D5937CDBB50B3937D6A5BB3B9A8F303876B  rustup-init.exe\n";
        assert_eq!(
            parse_rustup_sha256(with_name).as_deref(),
            Some("0dc87b5146cae6cc2f7dd73ba0c44d5937cdbb50b3937d6a5bb3b9a8f303876b")
        );
        assert!(parse_rustup_sha256("invalid").is_none());
        assert!(parse_rustup_sha256("").is_none());
    }

    #[test]
    fn inspect_toolchain_runs_without_panic() {
        let status = inspect_toolchain();
        assert_eq!(
            status.all_ready,
            status.has_git && status.has_rust && status.has_msvc && status.has_windows_sdk
        );
    }
}
