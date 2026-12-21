use hive_core::{
    APP_NAME, CORE_VERSION,
    community::HardwareRig,
    config::{self, AppSettings, PortSetting},
    diagnostics::{self, DiagnosticsReport, ToolchainReport},
    game_verify::{self, GameFileIntegrity},
    hardware,
    keybinds::{self, KeybindRow},
    launch_options::PortLaunchOptions,
    migration::{self, MigrationReport},
    mods::{self, ModScanReport},
    multiplayer::{
        self, MpClientStatus, MpPingResult, MpServerListSnapshot, MpSettings,
    },
    nvprofile::{self, NvProfileApplyResult, NvProfileStatus},
    paths::{self, LegacyLocation, StationRoots},
    ports::{self, PortEntry},
    presets::{self, SmartPresetPlan, SmartPresetProfile},
    runner::{self, BuildArtifact, PrecompileResult, RunnerOutput},
    saves::{self, SaveBackupEntry, SaveFolderStats, SyncSummary},
    sdk::{
        self, OfficialSdkStatus, OfficialSdkTransparencyInfo, SdkInstallResult,
        VendorDllVerification,
    },
    security::{self, BinaryVerifyOutcome, BuildSanitizationResult, ScanReport},
    toolchain::{self, ToolchainInstallResult, ToolchainStatus},
    updater::{self, UpdateCheckResult},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use tauri::Emitter;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortRuntimeCard {
    pub entry: PortEntry,
    pub install_dir: PathBuf,
    pub source_dir: PathBuf,
    pub source_present: bool,
    pub executable: Option<PathBuf>,
    pub has_existing_settings_ini: bool,
    pub sdks: OfficialSdkStatus,
    pub manifest_status: BinaryVerifyOutcome,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapState {
    pub app_name: String,
    pub core_version: String,
    pub runtime_root: PathBuf,
    pub saves_vault_dir: PathBuf,
    pub quarantine_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub settings: AppSettings,
    pub portwatch_updated_at: String,
    pub portwatch_source: String,
    pub ports: Vec<PortRuntimeCard>,
    pub setting_catalog: Vec<PortSetting>,
    pub sdk_catalog: Vec<OfficialSdkTransparencyInfo>,
    pub legacy_locations: Vec<LegacyLocation>,
    pub vault_stats: SaveFolderStats,
    pub last_migration: Option<MigrationReport>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MultiplayerState {
    pub settings: MpSettings,
    pub client_status: MpClientStatus,
    pub cached_servers: Option<MpServerListSnapshot>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub pid: u32,
    pub executable: PathBuf,
    pub log_file: PathBuf,
    pub verification: BinaryVerifyOutcome,
    pub save_sync: Option<SyncSummary>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyPresetResult {
    pub applied_directly: bool,
    pub backup_or_staged_path: Option<PathBuf>,
    pub message: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveIniRequest {
    pub slug: String,
    pub updates: Vec<IniUpdateItem>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IniUpdateItem {
    pub section: String,
    pub key: String,
    pub value: String,
}

fn resolve_roots() -> Result<StationRoots, String> {
    let roots = StationRoots::from_environment()
        .ok_or_else(|| "LOCALAPPDATA environment variable is unavailable.".to_string())?;
    roots
        .ensure_layout()
        .map_err(|error| format!("Could not initialize HiVE Station folder: {error}"))?;
    Ok(roots)
}

fn build_port_cards(roots: &StationRoots, entries: Vec<PortEntry>) -> Vec<PortRuntimeCard> {
    let manifest_path = roots.security_manifest();
    entries
        .into_iter()
        .filter_map(|entry| {
            let (install_dir, source_dir, _) = ports::port_dirs(roots, &entry.slug)?;
            let source_present = source_dir.join("Cargo.toml").is_file();
            let executable = ports::find_installed_executable(&install_dir, &entry.slug);
            if executable.is_some() {
                let _ = runner::heal_missing_port_shaders(roots, &entry.slug, &install_dir);
            }
            let has_existing_settings_ini = config::has_existing_settings_ini(&install_dir);
            let sdks = if executable.is_some() || install_dir.is_dir() {
                if executable.is_some() {
                    sdk::ensure_port_sdks_from_shared_pool(roots, &install_dir)
                } else {
                    let direct = sdk::inspect_port_sdks(&install_dir);
                    if direct.has_agility_d3d12 || direct.has_dlss || direct.has_streamline || direct.has_amd_fsr {
                        direct
                    } else {
                        sdk::inspect_port_sdks(&roots.shared_sdks())
                    }
                }
            } else {
                sdk::inspect_port_sdks(&roots.shared_sdks())
            };
            let manifest_status = match &executable {
                Some(exe) => security::verify_pinned_binary(
                    exe,
                    &format!("port:{}", entry.slug),
                    &manifest_path,
                )
                .unwrap_or(BinaryVerifyOutcome::MissingOnDisk),
                None => BinaryVerifyOutcome::MissingOnDisk,
            };
            Some(PortRuntimeCard {
                entry,
                install_dir,
                source_dir,
                source_present,
                executable,
                has_existing_settings_ini,
                sdks,
                manifest_status,
            })
        })
        .collect()
}

#[tauri::command]
pub fn get_bootstrap_state() -> Result<BootstrapState, String> {
    let roots = resolve_roots()?;
    let settings = AppSettings::load(&roots)
        .map_err(|error| format!("Could not load settings: {error}"))?;
    let vault_stats = saves::inspect_save_dir(&roots.saves_vault()).unwrap_or_default();
    let legacy_locations = paths::detect_legacy_locations();
    let catalog = ports::load_active_catalog(&roots);
    let last_migration = migration::load_last_migration_report(&roots);

    Ok(BootstrapState {
        app_name: APP_NAME.to_string(),
        core_version: CORE_VERSION.to_string(),
        runtime_root: roots.root.clone(),
        saves_vault_dir: roots.saves_vault(),
        quarantine_dir: roots.quarantine(),
        logs_dir: roots.logs(),
        settings,
        portwatch_updated_at: catalog.updated_at_utc,
        portwatch_source: catalog.source_label,
        ports: build_port_cards(&roots, catalog.ports),
        setting_catalog: config::larp_settings().to_vec(),
        sdk_catalog: sdk::official_sdk_catalog(),
        legacy_locations,
        vault_stats,
        last_migration,
    })
}

/// Strictly MANUAL refresh of live PortWatch VI rankings via native WinHTTP (zero background calls).
#[tauri::command]
pub async fn refresh_portwatch() -> Result<BootstrapState, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let roots = resolve_roots()?;
        let _ = ports::refresh_portwatch_manual(&roots)?;
        get_bootstrap_state()
    })
    .await
    .map_err(|err| format!("Task join failed: {err}"))?
}

#[tauri::command]
pub fn save_settings(settings: AppSettings) -> Result<AppSettings, String> {
    let roots = resolve_roots()?;
    let normalized = settings.normalize();
    normalized
        .save(&roots)
        .map_err(|error| format!("Could not save settings: {error}"))?;
    Ok(normalized)
}

#[tauri::command]
pub fn audit_port_source(slug: String) -> Result<ScanReport, String> {
    let roots = resolve_roots()?;
    let port = ports::find_in_catalog(&roots, &slug)
        .ok_or_else(|| format!("Unknown port slug: {slug}"))?;
    let (_, source_dir, _) = ports::port_dirs(&roots, &port.slug)
        .ok_or_else(|| "Invalid port identifier.".to_string())?;
    Ok(runner::audit_before_build(&source_dir))
}

#[tauri::command]
pub async fn sync_port_source(slug: String) -> Result<RunnerOutput<PathBuf>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let roots = resolve_roots()?;
        let port = ports::find_in_catalog(&roots, &slug)
            .ok_or_else(|| format!("Unknown port slug: {slug}"))?;
        match runner::sync_source(&port, &roots) {
            Ok(out) => {
                runner::write_port_ops_log(&roots, &port.slug, "Sincronização de Código", &out.log);
                Ok(out)
            }
            Err(err) => {
                runner::write_port_ops_log(&roots, &port.slug, "Erro na Sincronização", &err.log);
                Err(err.message)
            }
        }
    })
    .await
    .map_err(|err| format!("Task join failed: {err}"))?
}

/// Explicit 1-click official HiVE EDITION prebuilt installer/updater (`Bogdy`, `Vodka`, `CNF`).
/// Always downloads and SHA-256-verifies the official precompiled `.zip` (`exe` + `shader-replace`)
/// even when Git/Rust or a local source checkout is present.
#[tauri::command]
pub async fn install_official_prebuilt(slug: String) -> Result<RunnerOutput<BuildArtifact>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let roots = resolve_roots()?;
        let port = ports::find_in_catalog(&roots, &slug)
            .ok_or_else(|| format!("Unknown port slug: {slug}"))?;
        runner::install_prebuilt_official_release(&port, &roots).map_err(|err| err.message)
    })
    .await
    .map_err(|err| format!("Task join failed: {err}"))?
}

#[tauri::command]
pub async fn build_port(
    slug: String,
    allow_breach_override: bool,
) -> Result<RunnerOutput<BuildArtifact>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let roots = resolve_roots()?;
        let port = ports::find_in_catalog(&roots, &slug)
            .ok_or_else(|| format!("Unknown port slug: {slug}"))?;
        let (_, source_dir, _) = ports::port_dirs(&roots, &port.slug)
            .ok_or_else(|| "Invalid port identifier.".to_string())?;

        // If official HiVE EDITION and either source isn't cloned or Cargo isn't installed,
        // automatically install the SHA-256-verified pre-compiled Release (zero Git / zero Rust needed).
        let has_source = source_dir.join("Cargo.toml").is_file();
        let has_cargo = runner::has_cargo_toolchain();
        if port.official_locked && (!has_source || !has_cargo) {
            match runner::install_prebuilt_official_release(&port, &roots) {
                Ok(out) => return Ok(out),
                Err(prebuilt_err) if !has_source || !has_cargo => {
                    return Err(format!(
                        "{} (E o Rust/Cargo não está instalado neste PC para compilar localmente.)",
                        prebuilt_err.message
                    ));
                }
                Err(_) => {
                    // Fall through to local compilation if source and cargo are present
                }
            }
        }

        match runner::build_source(&port, &source_dir, &roots, allow_breach_override) {
            Ok(out) => {
                runner::write_port_ops_log(&roots, &port.slug, "Compilação Local", &out.log);
                Ok(out)
            }
            Err(err) => {
                runner::write_port_ops_log(&roots, &port.slug, "Erro na Compilação", &err.log);
                Err(err.message)
            }
        }
    })
    .await
    .map_err(|err| format!("Task join failed: {err}"))?
}

#[tauri::command]
pub async fn precompile_port_pipelines(
    app: tauri::AppHandle,
    slug: String,
) -> Result<PrecompileResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let roots = resolve_roots()?;
        let settings = AppSettings::load(&roots)
            .map_err(|error| format!("Could not load settings: {error}"))?;
        let game_folder = settings.game_folder.ok_or_else(|| {
            "Select your GTA VI folder (containing game_scarlett_master.exe) in Settings first."
                .to_string()
        })?;
        let port = ports::find_in_catalog(&roots, &slug)
            .ok_or_else(|| format!("Unknown port slug: {slug}"))?;
        runner::precompile_port_pipelines_with_progress(&port, &roots, &game_folder, |progress| {
            let _ = app.emit("precompile-progress", progress);
        })
        .map_err(|err| err.message)
    })
    .await
    .map_err(|err| format!("Task join failed: {err}"))?
}

#[tauri::command]
pub fn launch_port(slug: String) -> Result<LaunchResult, String> {
    let roots = resolve_roots()?;
    let settings = AppSettings::load(&roots)
        .map_err(|error| format!("Could not load settings: {error}"))?;
    let game_folder = settings.game_folder.ok_or_else(|| {
        "Select your GTA VI folder (containing game_scarlett_master.exe) in Settings first."
            .to_string()
    })?;
    let port = ports::find_in_catalog(&roots, &slug)
        .ok_or_else(|| format!("Unknown port slug: {slug}"))?;

    let mut save_sync = None;
    if settings.shared_save_mode.eq_ignore_ascii_case("auto-sync")
        && let Some(install_dir) = roots.port_install(&port.slug)
        && let Some(port_saves) = saves::discover_title_save_dir(&install_dir)
    {
        save_sync = saves::sync_port_with_vault(&roots, &port_saves, &port.slug).ok();
    }

    let launch_opts = settings.launch_options.get(&port.slug);
    let running = runner::launch_port_with_options(
        &port,
        &roots,
        &game_folder,
        &settings.console_mode,
        &BTreeMap::new(),
        launch_opts,
    )
    .map_err(|err| err.message)?;

    Ok(LaunchResult {
        pid: running.child.id(),
        executable: running.executable,
        log_file: running.log_file,
        verification: running.verification,
        save_sync,
    })
}

#[tauri::command]
pub fn check_process_running(pid: u32) -> bool {
    runner::is_process_running(pid)
}

#[tauri::command]
pub fn stop_running_port(pid: u32) -> Result<(), String> {
    runner::terminate_process_tree(pid)
        .map_err(|error| format!("Could not stop process {pid}: {error}"))
}

#[tauri::command]
pub fn read_port_log(slug: String, max_lines: Option<usize>) -> Result<Vec<String>, String> {
    let roots = resolve_roots()?;
    runner::read_port_log_tail(&roots, &slug, max_lines.unwrap_or(200))
        .map_err(|error| format!("Could not read port log: {error}"))
}

#[tauri::command]
pub fn read_port_ops_log(slug: String, max_lines: Option<usize>) -> Result<Vec<String>, String> {
    let roots = resolve_roots()?;
    runner::read_port_ops_log_tail(&roots, &slug, max_lines.unwrap_or(250))
        .map_err(|error| format!("Could not read port ops log: {error}"))
}

#[tauri::command]
pub fn sanitize_port(slug: String) -> Result<BuildSanitizationResult, String> {
    let roots = resolve_roots()?;
    security::sanitize_build(&roots, &slug)
        .map_err(|error| format!("Could not sanitize build: {error}"))
}

#[tauri::command]
pub fn read_port_settings(slug: String) -> Result<BTreeMap<String, String>, String> {
    let roots = resolve_roots()?;
    let port = ports::find_in_catalog(&roots, &slug)
        .ok_or_else(|| format!("Unknown port slug: {slug}"))?;
    if port.quarantined {
        return Ok(BTreeMap::new());
    }
    let Some(install_dir) = roots.port_install(&port.slug) else {
        return Ok(BTreeMap::new());
    };
    let Some(ini_path) = config::find_port_settings_file(&install_dir) else {
        return Ok(BTreeMap::new());
    };
    config::read_all_ini_values(&ini_path)
        .map_err(|error| format!("Could not read settings.ini: {error}"))
}

#[tauri::command]
pub fn save_port_settings(request: SaveIniRequest) -> Result<Option<PathBuf>, String> {
    let roots = resolve_roots()?;
    let port = ports::find_in_catalog(&roots, &request.slug)
        .ok_or_else(|| format!("Unknown port slug: {}", request.slug))?;
    if port.quarantined {
        return Err("Cannot edit settings of a quarantined build.".into());
    }
    let install_dir = roots
        .port_install(&port.slug)
        .ok_or_else(|| "Invalid port identifier.".to_string())?;
    let ini_path = config::find_port_settings_file(&install_dir).ok_or_else(|| {
        "settings.ini has not been generated yet. Launch the port once so F10 creates its title folder."
            .to_string()
    })?;
    let updates: Vec<(String, String, String)> = request
        .updates
        .into_iter()
        .map(|item| (item.section, item.key, item.value))
        .collect();
    config::set_ini_values(&ini_path, &updates, &config::larp_allowlist())
        .map_err(|error| format!("Could not update settings.ini: {error}"))
}

#[tauri::command]
pub fn preview_smart_preset(
    slug: String,
    profile: SmartPresetProfile,
) -> Result<SmartPresetPlan, String> {
    presets::build_recommended_preset(&slug, profile, None)
}

#[tauri::command]
pub fn apply_smart_preset(
    slug: String,
    profile: SmartPresetProfile,
) -> Result<ApplyPresetResult, String> {
    let roots = resolve_roots()?;
    let plan = presets::build_recommended_preset(&slug, profile, None)?;
    let (applied_directly, backup_or_staged_path, message) =
        presets::apply_smart_preset(&roots, &plan)?;
    Ok(ApplyPresetResult {
        applied_directly,
        backup_or_staged_path,
        message,
    })
}

#[tauri::command]
pub fn run_diagnostics(port_slug: Option<String>) -> Result<DiagnosticsReport, String> {
    let roots = resolve_roots()?;
    let settings = AppSettings::load(&roots).unwrap_or_default();
    Ok(diagnostics::run_performance_diagnostics(
        &roots,
        port_slug.as_deref(),
        settings.game_folder.as_deref(),
    ))
}

#[tauri::command]
pub fn check_toolchain() -> ToolchainReport {
    diagnostics::check_toolchain()
}

fn validate_user_directory(raw: &str, label: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 1024 || trimmed.contains('\0') {
        return Err(format!("{label}: caminho inválido."));
    }
    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err(format!("{label}: informe um caminho absoluto."));
    }
    if paths::path_has_link_component(&path).unwrap_or(true) {
        return Err(format!(
            "{label}: caminho contém link simbólico/reparse point."
        ));
    }
    let meta = std::fs::symlink_metadata(&path)
        .map_err(|e| format!("{label}: pasta inacessível ({e})."))?;
    if !meta.is_dir() || meta.file_type().is_symlink() || paths::is_reparse_point(&meta) {
        return Err(format!("{label}: informe uma pasta real."));
    }
    Ok(path)
}

/// Syncs official vendor-signed SDK DLLs into `<port_install>/<subfolder>` from a user-selected
/// folder or existing verified local installation (e.g. legacy `%LOCALAPPDATA%\HiveQueen` installs),
/// rejecting any DLL without valid Microsoft/NVIDIA/AMD Authenticode signature.
#[tauri::command]
pub fn sync_official_sdk(
    slug: String,
    sdk_id: String,
    source_root: Option<String>,
) -> Result<Vec<VendorDllVerification>, String> {
    let roots = resolve_roots()?;
    let port = ports::find_in_catalog(&roots, &slug)
        .ok_or_else(|| format!("Unknown port slug: {slug}"))?;
    if port.quarantined {
        return Err("SDK deployment is blocked for quarantined builds.".into());
    }
    let target_dir = roots
        .port_install(&port.slug)
        .ok_or_else(|| "Invalid port identifier.".to_string())?;
    std::fs::create_dir_all(&target_dir)
        .map_err(|error| format!("Could not create port runtime folder: {error}"))?;

    if let Some(explicit) = source_root.filter(|s| !s.trim().is_empty()) {
        let explicit_path = validate_user_directory(&explicit, "Pasta do SDK")?;
        let verified = sdk::sync_verified_sdk_from_local_cache(
            &sdk_id,
            &explicit_path,
            &target_dir,
        )
        .map_err(|error| format!("SDK verification/copy failed: {error}"))?;
        propagate_sdk_across_installed_ports(&roots, &sdk_id, &target_dir);
        return Ok(verified);
    }

    // Try verified local sources (shared SDK pool, other isolated ports, or legacy HiveQueen installs)
    let mut candidates = vec![roots.shared_sdks()];
    if let Ok(entries) = std::fs::read_dir(roots.ports()) {
        for item in entries.flatten() {
            if item.path() != target_dir && item.path().is_dir() {
                candidates.push(item.path());
            }
        }
    }
    if let Some(local_app) = paths::resolve_effective_local_app_data() {
        candidates.push(local_app.join("HiveQueen").join("Ports").join("hivequeen-victory"));
        candidates.push(local_app.join("HiveQueen-Larp"));
    }

    for candidate in candidates {
        if let Ok(verified) =
            sdk::sync_verified_sdk_from_local_cache(&sdk_id, &candidate, &target_dir)
        {
            propagate_sdk_across_installed_ports(&roots, &sdk_id, &target_dir);
            return Ok(verified);
        }
    }

    Err(
        "Nenhuma cópia assinada localmente encontrada para este SDK. Use 'Importar de pasta' ou instale o pacote oficial do fornecedor."
            .into(),
    )
}

#[tauri::command]
pub async fn install_official_sdk(
    slug: String,
    sdk_id: String,
) -> Result<SdkInstallResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let roots = resolve_roots()?;
        let port = ports::find_in_catalog(&roots, &slug)
            .ok_or_else(|| format!("Unknown port slug: {slug}"))?;
        if port.quarantined {
            return Err("SDK installation is blocked for quarantined builds.".into());
        }
        let target_dir = roots
            .port_install(&port.slug)
            .ok_or_else(|| "Invalid port identifier.".to_string())?;
        std::fs::create_dir_all(&target_dir)
            .map_err(|error| format!("Could not create port runtime folder: {error}"))?;

        let fallback = find_sdk_fallback_root(&roots, &target_dir);
        let result = sdk::install_official_sdk(&sdk_id, &target_dir, fallback.as_deref())?;
        propagate_sdk_across_installed_ports(&roots, &sdk_id, &target_dir);
        runner::write_port_ops_log(&roots, &port.slug, &format!("SDK {sdk_id}"), &result.log);
        Ok(result)
    })
    .await
    .map_err(|err| format!("Task join failed: {err}"))?
}

fn propagate_sdk_across_installed_ports(
    roots: &StationRoots,
    sdk_id: &str,
    source_port_dir: &std::path::Path,
) {
    sdk::mirror_sdk_to_shared_pool(sdk_id, source_port_dir, roots);
    if let Ok(entries) = std::fs::read_dir(roots.ports()) {
        for item in entries.flatten() {
            let p = item.path();
            if p != source_port_dir && p.is_dir() {
                let _ = sdk::ensure_port_sdks_from_shared_pool(roots, &p);
            }
        }
    }
}

fn find_sdk_fallback_root(roots: &StationRoots, target_dir: &std::path::Path) -> Option<PathBuf> {
    let shared = roots.shared_sdks();
    if shared.is_dir() && shared != target_dir {
        let s = sdk::inspect_port_sdks(&shared);
        if s.has_agility_d3d12 || s.has_dlss || s.has_streamline || s.has_amd_fsr {
            return Some(shared);
        }
    }
    if let Ok(entries) = std::fs::read_dir(roots.ports()) {
        for item in entries.flatten() {
            if item.path() != target_dir && item.path().is_dir() {
                return Some(item.path());
            }
        }
    }
    if let Some(local_app) = paths::resolve_effective_local_app_data() {
        let legacy_victory = local_app.join("HiveQueen").join("Ports").join("hivequeen-victory");
        if legacy_victory.is_dir() {
            return Some(legacy_victory);
        }
        let legacy_larp = local_app.join("HiveQueen-Larp");
        if legacy_larp.is_dir() {
            return Some(legacy_larp);
        }
    }
    None
}

#[tauri::command]
pub fn query_nv_profile() -> NvProfileStatus {
    nvprofile::query_status()
}

#[tauri::command]
pub async fn apply_nv_profile(megabytes: Option<u32>) -> Result<NvProfileApplyResult, String> {
    let mb = megabytes.unwrap_or(1024);
    tauri::async_runtime::spawn_blocking(move || nvprofile::apply_profile_with_uac(mb))
        .await
        .map_err(|err| format!("Task join failed: {err}"))
}

#[tauri::command]
pub async fn remove_nv_profile() -> Result<NvProfileApplyResult, String> {
    tauri::async_runtime::spawn_blocking(nvprofile::remove_all_profiles_with_uac)
        .await
        .map_err(|err| format!("Task join failed: {err}"))
}

#[tauri::command]
pub fn inspect_portable_toolchain() -> ToolchainStatus {
    toolchain::inspect_toolchain()
}

#[tauri::command]
pub async fn install_portable_mingit() -> Result<ToolchainInstallResult, String> {
    tauri::async_runtime::spawn_blocking(toolchain::install_portable_mingit)
        .await
        .map_err(|err| format!("Task join failed: {err}"))?
}

#[tauri::command]
pub async fn install_portable_rust() -> Result<ToolchainInstallResult, String> {
    tauri::async_runtime::spawn_blocking(toolchain::install_portable_rust)
        .await
        .map_err(|err| format!("Task join failed: {err}"))?
}

#[tauri::command]
pub async fn check_launcher_updates() -> Result<UpdateCheckResult, String> {
    tauri::async_runtime::spawn_blocking(updater::check_for_updates)
        .await
        .map_err(|err| format!("Task join failed: {err}"))?
}

#[tauri::command]
pub async fn download_and_launch_update() -> Result<PathBuf, String> {
    tauri::async_runtime::spawn_blocking(updater::download_and_launch_update)
        .await
        .map_err(|err| format!("Task join failed: {err}"))?
}

#[tauri::command]
pub fn get_port_launch_options(slug: String) -> Result<PortLaunchOptions, String> {
    let roots = resolve_roots()?;
    let settings = AppSettings::load(&roots)
        .map_err(|error| format!("Could not load settings: {error}"))?;
    let norm = ports::normalize_slug(&slug).unwrap_or(slug);
    Ok(settings.launch_options.get(&norm).cloned().unwrap_or_default())
}

#[tauri::command]
pub fn save_port_launch_options(
    slug: String,
    options: PortLaunchOptions,
) -> Result<PortLaunchOptions, String> {
    let roots = resolve_roots()?;
    let mut settings = AppSettings::load(&roots)
        .map_err(|error| format!("Could not load settings: {error}"))?;
    let norm = ports::normalize_slug(&slug).unwrap_or(slug);
    if options.is_empty() {
        settings.launch_options.remove(&norm);
    } else {
        settings.launch_options.insert(norm, options.clone());
    }
    settings
        .save(&roots)
        .map_err(|error| format!("Could not save launch options: {error}"))?;
    Ok(options)
}

#[tauri::command]
pub fn load_port_keybinds(slug: String) -> Result<Vec<KeybindRow>, String> {
    let roots = resolve_roots()?;
    let port = ports::find_in_catalog(&roots, &slug)
        .ok_or_else(|| format!("Unknown port slug: {slug}"))?;
    let install_dir = roots
        .port_install(&port.slug)
        .ok_or_else(|| "Invalid port identifier.".to_string())?;
    let settings_dir = config::find_port_settings_file(&install_dir)
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| install_dir.join("data"));
    keybinds::load_keybinds(&settings_dir)
}

#[tauri::command]
pub fn set_first_run_completed(completed: bool) -> Result<AppSettings, String> {
    let roots = resolve_roots()?;
    let mut settings = AppSettings::load(&roots)
        .map_err(|error| format!("Could not load settings: {error}"))?;
    settings.first_run_completed = completed;
    let normalized = settings.normalize();
    normalized
        .save(&roots)
        .map_err(|error| format!("Could not save settings: {error}"))?;
    Ok(normalized)
}

#[tauri::command]
pub fn scan_mods() -> Result<ModScanReport, String> {
    let roots = resolve_roots()?;
    let settings = AppSettings::load(&roots).unwrap_or_default();
    Ok(mods::scan_local_mods(&roots, settings.game_folder.as_deref()))
}

#[tauri::command]
pub fn sync_saves(slug: String) -> Result<SyncSummary, String> {
    let roots = resolve_roots()?;
    let port = ports::find_in_catalog(&roots, &slug)
        .ok_or_else(|| format!("Unknown port slug: {slug}"))?;
    if port.quarantined {
        return Err("Save sync is disabled for quarantined builds.".into());
    }
    let install_dir = roots
        .port_install(&port.slug)
        .ok_or_else(|| "Invalid port identifier.".to_string())?;
    let port_saves = saves::discover_title_save_dir(&install_dir)
        .ok_or_else(|| "No title save folder found for this build yet.".to_string())?;
    saves::sync_port_with_vault(&roots, &port_saves, &port.slug)
        .map_err(|error| format!("Save sync failed: {error}"))
}

#[tauri::command]
pub fn list_save_backups() -> Result<Vec<SaveBackupEntry>, String> {
    let roots = resolve_roots()?;
    saves::list_save_backups(&roots)
        .map_err(|error| format!("Could not list save backups: {error}"))
}

#[tauri::command]
pub fn restore_save_backup(backup_name: String) -> Result<usize, String> {
    let roots = resolve_roots()?;
    let Some(backup_dir) = paths::safe_child(&roots.saves_backups(), PathBuf::from(&backup_name).as_path()) else {
        return Err("Invalid backup folder name.".into());
    };
    saves::restore_directory_backup(&backup_dir, &roots.saves_vault(), &roots.saves_backups())
        .map_err(|error| format!("Could not restore save backup: {error}"))
}

#[tauri::command]
pub fn get_multiplayer_state() -> Result<MultiplayerState, String> {
    let roots = resolve_roots()?;
    Ok(MultiplayerState {
        settings: MpSettings::load(&roots),
        client_status: multiplayer::inspect_mp_client(&roots),
        cached_servers: multiplayer::load_cached_servers(&roots),
    })
}

#[tauri::command]
pub fn save_multiplayer_settings(settings: MpSettings) -> Result<MpSettings, String> {
    let roots = resolve_roots()?;
    let normalized = settings.normalize();
    normalized
        .save(&roots)
        .map_err(|e| format!("Não foi possível salvar configurações Multiplayer: {e}"))?;
    Ok(normalized)
}

#[tauri::command]
pub async fn refresh_multiplayer_servers(
    masterlist_url: Option<String>,
) -> Result<MpServerListSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let roots = resolve_roots()?;
        let settings = MpSettings::load(&roots);
        let url = masterlist_url
            .filter(|u| !u.trim().is_empty())
            .unwrap_or(settings.masterlist_url);
        multiplayer::fetch_servers_manual(&roots, &url)
    })
    .await
    .map_err(|e| format!("Task join failed: {e}"))?
}

#[tauri::command]
pub async fn ping_multiplayer_server(endpoint: String) -> Result<MpPingResult, String> {
    tauri::async_runtime::spawn_blocking(move || multiplayer::ping_server_endpoint(&endpoint))
        .await
        .map_err(|e| format!("Task join failed: {e}"))
}

#[tauri::command]
pub async fn prepare_multiplayer_client(
    source_dir: Option<String>,
) -> Result<MpClientStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let roots = resolve_roots()?;
        let override_path = match source_dir {
            Some(raw) if !raw.trim().is_empty() => {
                Some(validate_user_directory(&raw, "Pasta fonte do cliente MP")?)
            }
            _ => None,
        };
        multiplayer::build_and_install_hardened_client(&roots, override_path.as_deref())
    })
    .await
    .map_err(|e| format!("Task join failed: {e}"))?
}

#[tauri::command]
pub fn launch_multiplayer_server(
    host_slug: String,
    connect_target: String,
) -> Result<LaunchResult, String> {
    let roots = resolve_roots()?;
    let settings = AppSettings::load(&roots)
        .map_err(|error| format!("Could not load settings: {error}"))?;
    let game_folder = settings.game_folder.ok_or_else(|| {
        "Selecione sua pasta do GTA VI (contendo game_scarlett_master.exe) em Configurações primeiro."
            .to_string()
    })?;
    let port = ports::find_in_catalog(&roots, &host_slug)
        .ok_or_else(|| format!("Build host desconhecida: {host_slug}"))?;
    let mp_settings = MpSettings::load(&roots);
    let (mp_env, _data_mp) =
        multiplayer::build_mp_launch_env(&roots, &port.slug, &connect_target, &mp_settings)?;

    let launch_opts = settings.launch_options.get(&port.slug);
    let running = runner::launch_port_with_options(
        &port,
        &roots,
        &game_folder,
        &settings.console_mode,
        &mp_env,
        launch_opts,
    )
    .map_err(|err| err.message)?;

    Ok(LaunchResult {
        pid: running.child.id(),
        executable: running.executable,
        log_file: running.log_file,
        verification: running.verification,
        save_sync: None,
    })
}

#[tauri::command]
pub fn run_install_and_migration() -> Result<MigrationReport, String> {
    let roots = resolve_roots()?;
    let local_app_data = paths::resolve_effective_local_app_data()
        .ok_or_else(|| "LOCALAPPDATA environment variable is unavailable.".to_string())?;
    let current_exe = std::env::current_exe().ok();
    let seed_roots = migration::default_read_only_seed_roots();
    Ok(migration::run_startup_install_and_migration(
        &roots,
        current_exe.as_deref(),
        &local_app_data,
        &seed_roots,
        true,
    ))
}

#[tauri::command]
pub fn import_legacy_saves(legacy_dir: String) -> Result<SyncSummary, String> {
    let roots = resolve_roots()?;
    let path = validate_user_directory(&legacy_dir, "Pasta de saves antigos")?;
    saves::import_legacy_saves_readonly(&roots, &path)
        .map_err(|error| format!("Could not import legacy saves: {error}"))
}

#[tauri::command]
pub fn verify_game_integrity(
    game_folder: String,
    trusted_sha256: Option<String>,
) -> Result<GameFileIntegrity, String> {
    let folder = validate_user_directory(&game_folder, "Pasta do jogo")?;
    game_verify::inspect_game_executable(&folder, trusted_sha256.as_deref())
        .map_err(|error| format!("Could not hash game executable: {error}"))
}

#[tauri::command]
pub fn detect_hardware_opt_in() -> Result<HardwareRig, String> {
    hardware::detect_local_hardware_opt_in()
        .map_err(|error| format!("Could not read local hardware info: {error}"))
}

/// Safely opens a managed HiVE Station folder in Windows Explorer (strictly allowlisted targets).
#[tauri::command]
pub fn open_managed_folder(target: String, slug: Option<String>) -> Result<(), String> {
    let roots = resolve_roots()?;
    let dir = match target.as_str() {
        "root" => roots.root.clone(),
        "saves" => roots.saves_vault(),
        "logs" => roots.logs(),
        "quarantine" => roots.quarantine(),
        "port" => {
            let s = slug.ok_or_else(|| "Port slug is required.".to_string())?;
            roots
                .port_install(&s)
                .ok_or_else(|| "Invalid port slug.".to_string())?
        }
        "source" => {
            let s = slug.ok_or_else(|| "Port slug is required.".to_string())?;
            roots
                .port_source(&s)
                .ok_or_else(|| "Invalid port slug.".to_string())?
        }
        _ => return Err("Unsupported managed folder target.".into()),
    };
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not ensure folder exists: {error}"))?;

    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(&dir)
            .spawn()
            .map_err(|error| format!("Could not open Windows Explorer: {error}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        Err("Explorer is only available on Windows.".into())
    }
}

fn validate_external_repo_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let cleaned = trimmed.strip_suffix(".git").unwrap_or(trimmed);
    if cleaned.len() > 2048
        || cleaned
            .chars()
            .any(|c| c.is_control() || c.is_ascii_whitespace())
        || cleaned.contains(['"', '\'', '&', '|', ';', '`', '\\'])
    {
        return None;
    }
    let rest = cleaned.strip_prefix("https://")?;
    let authority_end = rest.find(|c| matches!(c, '/' | '?' | '#')).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() || authority.contains('@') || authority.contains(':') {
        return None;
    }
    let host = authority.to_ascii_lowercase();
    if !matches!(
        host.as_str(),
        "codeberg.org" | "github.com" | "portwatch-vi.xyz" | "www.portwatch-vi.xyz"
    ) {
        return None;
    }
    let suffix = &rest[authority_end..];
    if !suffix.is_empty() && !suffix.starts_with('/') {
        return None;
    }
    Some(cleaned.to_string())
}

/// Safely opens an official HTTPS repository URL (`codeberg.org`, `github.com`, `portwatch-vi.xyz`)
/// in the user's default browser without invoking cmd/PowerShell.
#[tauri::command]
pub fn open_external_repo_url(url: String) -> Result<(), String> {
    let Some(trimmed) = validate_external_repo_url(&url) else {
        return Err("URL externa não permitida pela política de segurança.".into());
    };
    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(trimmed)
            .spawn()
            .map_err(|error| format!("Não foi possível abrir o navegador: {error}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("Abertura de URL disponível apenas no Windows.".into())
    }
}
