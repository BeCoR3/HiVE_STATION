use crate::config;
use crate::paths::{StationRoots, is_reparse_point, path_has_link_component};
use crate::ports::{self, PortEntry};
use crate::security::{self, BinaryVerifyOutcome, ScanReport};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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

fn build_git_command(ssl_override: Option<&str>, args: &[&str], cwd: Option<&Path>) -> Command {
    let mut command = Command::new("git");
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
        let mut command = build_git_command(*ssl_opt, args, cwd);
        let output = command.output().map_err(|error| {
            failure(
                format!("Git não pôde ser iniciado: {error}. Instale o Git for Windows e tente novamente."),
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
    let mut command = build_git_command(None, args, cwd);
    let output = command.output().map_err(|error| {
        failure(
            format!("Git não pôde ser iniciado: {error}. Instale o Git for Windows e tente novamente."),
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

/// Clones a port into `%LOCALAPPDATA%\HiVE Station\sources\<slug>` or fast-forwards it,
/// refusing dirty trees and automatically neutralizing any unsafe `.bat`/`.ps1` scripts.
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

    if source.exists() {
        if !source.join(".git").exists() {
            return Err(failure(
                format!(
                    "Isolated source folder exists without Git metadata: {}.",
                    source.display()
                ),
                log,
            ));
        }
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
        run_git_with_tls_fallback(
            &["fetch", "--prune", "--no-tags", "origin"],
            Some(&source),
            None,
            &mut log,
        )?;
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
        run_git_with_tls_fallback(
            &["clone", "--no-tags", "--depth", "1", "--", &port.git_url, &source_str],
            None,
            Some(&source),
            &mut log,
        )?;
    }

    if let Ok(removed) = security::neutralize_unsafe_scripts(&source) {
        for script in removed {
            log.push(format!(
                "[HIVE-SHIELD] Unsafe script removed automatically: {}",
                script.display()
            ));
        }
    }

    let revision = run_git(&["rev-parse", "--short", "HEAD"], Some(&source), &mut log)?;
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
    let mut metadata_cmd = Command::new("cargo");
    apply_no_window(&mut metadata_cmd);
    let metadata_output = metadata_cmd
        .args(["metadata", "--format-version", "1", "--no-deps", "--offline"])
        .current_dir(source)
        .output()
        .map_err(|error| {
            failure(
                format!("Cargo could not be started: {error}. Install the official Rust toolchain."),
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
    let mut build_cmd = Command::new("cargo");
    apply_no_window(&mut build_cmd);
    let output = build_cmd
        .args(["build", "--release", "--workspace"])
        .current_dir(source)
        .env("CARGO_TARGET_DIR", &target_dir)
        .env("CARGO_TERM_COLOR", "never")
        .output()
        .map_err(|error| {
            failure(
                format!("Cargo could not be started: {error}."),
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

/// Constructs a launch plan while preserving the v2.5.1 F10 bidirectional settings rule:
/// graphics env vars are only forwarded on first run (before `settings.ini` exists) so
/// in-game F10 changes are never overwritten.
pub fn build_launch_plan(
    port: &PortEntry,
    roots: &StationRoots,
    game_folder: &Path,
    console_mode: &str,
    first_run_env_overrides: &BTreeMap<String, String>,
) -> Result<LaunchPlan, RunnerError> {
    ensure_port_allowed(port)?;
    let Some(install_dir) = roots.port_install(&port.slug) else {
        return Err(failure("Invalid port identifier.", Vec::new()));
    };
    let Some(executable) = ports::find_installed_executable(&install_dir, &port.slug) else {
        return Err(failure("Build this port before launching it.", Vec::new()));
    };
    ensure_no_links(&executable)?;

    let game_exe = game_folder.join("game_scarlett_master.exe");
    if !game_folder.is_dir() || !game_exe.is_file() {
        return Err(failure(
            "Select the game folder containing game_scarlett_master.exe before launching.",
            Vec::new(),
        ));
    }

    let data_dir = install_dir.join("data");
    let cache_dir = install_dir.join("cache");
    let exe_name = executable
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();

    let console_arg = if console_mode.eq_ignore_ascii_case("series-s") {
        "series-s"
    } else {
        "series-x"
    };

    let args = if exe_name.contains("victory")
        || exe_name.contains("bogdy")
        || exe_name.contains("minixs")
    {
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

    let mut env_vars = BTreeMap::new();
    env_vars.insert("LARP_GAME_DIR".into(), game_folder.to_string_lossy().into());
    env_vars.insert("LARP_DATA_DIR".into(), data_dir.to_string_lossy().into());
    env_vars.insert("LARP_CACHE_DIR".into(), cache_dir.to_string_lossy().into());
    env_vars.insert("DARNER_HOME".into(), install_dir.to_string_lossy().into());
    env_vars.insert("DARNER_GAME_DIR".into(), game_folder.to_string_lossy().into());
    env_vars.insert("DARNER_DATA_DIR".into(), data_dir.to_string_lossy().into());
    env_vars.insert("DARNER_CACHE_DIR".into(), cache_dir.to_string_lossy().into());
    env_vars.insert("DARNER_UPDATE_CHECK".into(), "0".into());
    env_vars.insert("XCL_DEVICE_TYPE".into(), "anaconda".into());

    let shader_dir = install_dir.join("shader-replace");
    if shader_dir.is_dir() {
        let s = shader_dir.to_string_lossy().to_string();
        env_vars.insert("LARP_SHADER_REPLACE".into(), s.clone());
        env_vars.insert("DARNER_SHADER_REPLACE".into(), s);
    }

    let has_ini = config::has_existing_settings_ini(&install_dir);
    if !has_ini {
        for (k, v) in first_run_env_overrides {
            if !k.trim().is_empty() && !v.contains(['\r', '\n', '\0']) {
                env_vars.insert(k.clone(), v.clone());
            }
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

pub fn launch_port(
    port: &PortEntry,
    roots: &StationRoots,
    game_folder: &Path,
    console_mode: &str,
    first_run_env_overrides: &BTreeMap<String, String>,
) -> Result<RunningPort, RunnerError> {
    let plan = build_launch_plan(port, roots, game_folder, console_mode, first_run_env_overrides)?;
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

    fs::create_dir_all(plan.working_dir.join("data"))
        .map_err(|e| failure(format!("Could not create port data folder: {e}"), Vec::new()))?;
    fs::create_dir_all(plan.working_dir.join("cache"))
        .map_err(|e| failure(format!("Could not create port cache folder: {e}"), Vec::new()))?;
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
    command
        .args(&plan.args)
        .current_dir(&plan.working_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_handle))
        .stderr(Stdio::from(stderr_handle))
        .envs(&plan.env_vars);

    let child = command
        .spawn()
        .map_err(|e| failure(format!("Could not start port: {e}"), Vec::new()))?;

    Ok(RunningPort {
        child,
        executable: plan.executable,
        log_file,
        verification,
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
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    let keep = max_lines.min(1_000);
    if lines.len() > keep {
        Ok(lines[lines.len() - keep..].to_vec())
    } else {
        Ok(lines)
    }
}

pub fn terminate_process_tree(pid: u32) -> io::Result<()> {
    #[cfg(windows)]
    {
        let output = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .output()?;
        if output.status.success() {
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
    fn quarantined_vodka_is_blocked_from_sync_build_and_launch() {
        let roots = StationRoots::from_root(std::env::temp_dir().join("hive-core-runner-q"));
        let vodka = ports::find_by_slug("vodka").unwrap();
        assert!(sync_source(&vodka, &roots).is_err());
        assert!(build_source(&vodka, Path::new("."), &roots, true).is_err());
        assert!(build_launch_plan(&vodka, &roots, Path::new("."), "series-x", &BTreeMap::new()).is_err());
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

        // Before settings.ini exists: first-run env vars ARE passed.
        let plan_first =
            build_launch_plan(&port, &roots, &game_dir, "series-x", &first_run_env).unwrap();
        assert!(!plan_first.has_existing_settings_ini);
        assert_eq!(plan_first.env_vars.get("LARP_UPSCALER").map(String::as_str), Some("dlss"));

        // After F10 creates settings.ini: env overrides are NOT passed so F10 stays in control.
        let title_dir = install.join("data").join("545408A7");
        fs::create_dir_all(&title_dir).unwrap();
        fs::write(title_dir.join("settings.ini"), "[picture]\nupscaler = fsr\n").unwrap();

        let plan_after =
            build_launch_plan(&port, &roots, &game_dir, "series-x", &first_run_env).unwrap();
        assert!(plan_after.has_existing_settings_ini);
        assert!(!plan_after.env_vars.contains_key("LARP_UPSCALER"));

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
}
