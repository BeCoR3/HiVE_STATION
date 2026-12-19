use crate::config::AppSettings;
use crate::paths::{APP_DATA_DIR, StationRoots, is_reparse_point, normalize_for_compare, path_has_link_component};
use crate::ports::{HIVE_CNF_SLUG, HIVE_VICTORY_SLUG};
use crate::saves;
use crate::sdk;
use crate::security;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const INSTALLED_EXE_NAME: &str = "HiVE Station.exe";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationReport {
    pub ran_at_unix: u64,
    pub self_installed: bool,
    pub installed_exe_path: Option<PathBuf>,
    pub shortcut_created: bool,
    pub config_migrated: bool,
    pub game_folder_migrated: Option<PathBuf>,
    pub saves_discovered: usize,
    pub saves_copied_to_vault: usize,
    pub saves_copied_to_ports: usize,
    pub saves_sha256_verified: usize,
    pub safety_backup_dir: Option<PathBuf>,
    pub sdks_migrated: usize,
    pub settings_ini_migrated: usize,
    pub legacy_dirs_cleaned: Vec<PathBuf>,
    pub legacy_shortcuts_removed: Vec<PathBuf>,
    pub cleanup_skipped_for_safety: bool,
    pub notes: Vec<String>,
    pub errors: Vec<String>,
}

impl MigrationReport {
    pub fn has_activity(&self) -> bool {
        self.self_installed
            || self.config_migrated
            || self.saves_copied_to_vault > 0
            || self.saves_copied_to_ports > 0
            || self.sdks_migrated > 0
            || self.settings_ini_migrated > 0
            || !self.legacy_dirs_cleaned.is_empty()
    }
}

struct SaveSource {
    label: String,
    src_dir: PathBuf,
    port_target: Option<(String, String)>,
}

/// Runs on startup (or manually from Settings) for the current Windows user:
/// 1. Ensures `%LOCALAPPDATA%\HiVE Station\` layout exists (works on standard non-admin accounts).
/// 2. Self-installs the running executable into `%LOCALAPPDATA%\HiVE Station\bin\HiVE Station.exe`
///    and creates a per-user Start Menu / Desktop shortcut (without requiring Admin).
/// 3. Discovers ALL legacy saves (`HiveQueen\SharedSaves`, `HiveQueen\Ports\*\data\*\saves`,
///    `HiveQueen-Larp\data\*\saves`, `HiveQueenHub\SharedSaves`, and read-only `<Drive>\GTA 6 ORIGIN\SharedSaves`),
///    creates a full immutable safety backup, copies them into `%LOCALAPPDATA%\HiVE Station\saves\vault`
///    AND into the matching port's `data\<TITLE_ID>\saves\`, and verifies EVERY SINGLE FILE with SHA-256.
/// 4. Migrates legacy `config.json` (`GameFolder`, `Language`), `settings.ini` (`F10`), and
///    Authenticode-verified official SDK DLLs (`D3D12`, `dlss`, `streamline`, `fsr`).
/// 5. ONLY if 100% of save copies passed SHA-256 verification with zero errors, safely removes
///    the old launcher folders inside `%LOCALAPPDATA%` (`HiveQueen`, `HiveQueen-Larp`, `HiveQueenHub`)
///    without ever touching user game folders, external workspaces, or junction targets.
pub fn run_startup_install_and_migration(
    roots: &StationRoots,
    current_exe: Option<&Path>,
    local_app_data: &Path,
    read_only_seed_roots: &[PathBuf],
    create_shortcuts: bool,
) -> MigrationReport {
    let mut report = MigrationReport {
        ran_at_unix: unix_now(),
        ..MigrationReport::default()
    };

    if let Err(err) = roots.ensure_layout() {
        report.errors.push(format!("Layout init failed: {err}"));
        report.cleanup_skipped_for_safety = true;
        return report;
    }

    // Step 1: Self-install executable into %LOCALAPPDATA%\HiVE Station\bin\HiVE Station.exe
    if let Some(exe) = current_exe {
        match self_install_executable(roots, exe) {
            Ok((copied, target_path)) => {
                report.self_installed = copied;
                report.installed_exe_path = Some(target_path.clone());
                if copied {
                    report.notes.push(format!(
                        "HiVE Station instalado em {}",
                        target_path.display()
                    ));
                }
                if create_shortcuts {
                    let (created, removed) = sync_user_shortcuts(&target_path);
                    report.shortcut_created = created;
                    report.legacy_shortcuts_removed = removed;
                }
            }
            Err(err) => {
                report
                    .notes
                    .push(format!("Auto-instalação do executável adiada: {err}"));
            }
        }
    }

    // Legacy directories strictly inside the current user's %LOCALAPPDATA% (eligible for cleanup AFTER verified migration)
    let legacy_wpf = local_app_data.join("HiveQueen");
    let legacy_larp = local_app_data.join("HiveQueen-Larp");
    let legacy_hub = local_app_data.join("HiveQueenHub");

    let has_any_legacy_appdata =
        legacy_wpf.is_dir() || legacy_larp.is_dir() || legacy_hub.is_dir();

    // Step 2: Migrate legacy config.json (GameFolder, Language, SharedSaveMode)
    if legacy_wpf.join("config.json").is_file() {
        migrate_legacy_wpf_config(roots, &legacy_wpf.join("config.json"), &mut report);
    }

    // Step 3: Collect ALL save directories (legacy AppData + read-only seed roots like C:\GTA 6 ORIGIN\SharedSaves)
    let mut save_sources: Vec<SaveSource> = Vec::new();

    if legacy_wpf.join("SharedSaves").is_dir() {
        save_sources.push(SaveSource {
            label: "legacy-wpf-shared".into(),
            src_dir: legacy_wpf.join("SharedSaves"),
            port_target: None,
        });
    }
    if legacy_hub.join("SharedSaves").is_dir() {
        save_sources.push(SaveSource {
            label: "legacy-hub-shared".into(),
            src_dir: legacy_hub.join("SharedSaves"),
            port_target: None,
        });
    }
    // Port-specific saves inside %LOCALAPPDATA%\HiveQueen\Ports\<slug>\data\<TITLE_ID>\saves
    if let Ok(port_entries) = fs::read_dir(legacy_wpf.join("Ports")) {
        for entry in port_entries.flatten() {
            let p_dir = entry.path();
            if !is_safe_real_dir(&p_dir) {
                continue;
            }
            let slug = entry.file_name().to_string_lossy().to_ascii_lowercase();
            collect_title_data(&p_dir, &slug, roots, &mut save_sources, &mut report);
            migrate_verified_sdks_from_dir(&p_dir, &slug, roots, &mut report);
        }
    }
    // Dedicated legacy HiveQueen-Larp folder -> maps to HiVE EDITION CNF (`hivequeen-larp`)
    if is_safe_real_dir(&legacy_larp) {
        collect_title_data(
            &legacy_larp,
            HIVE_CNF_SLUG,
            roots,
            &mut save_sources,
            &mut report,
        );
        migrate_verified_sdks_from_dir(&legacy_larp, HIVE_CNF_SLUG, roots, &mut report);
    }
    // Read-only seed folders (e.g. C:\GTA 6 ORIGIN\SharedSaves) — NEVER deleted!
    for seed_root in read_only_seed_roots {
        let seed_shared = seed_root.join("SharedSaves");
        if is_safe_real_dir(&seed_shared) {
            save_sources.push(SaveSource {
                label: "seed-shared".into(),
                src_dir: seed_shared,
                port_target: None,
            });
        }
    }

    // Step 4: Copy EVERY save into Vault + immutable backup + matching port folder, verifying SHA-256
    if !save_sources.is_empty() {
        let safety_backup = roots
            .saves_backups()
            .join(format!("legacy-migration-{}", report.ran_at_unix));
        if let Err(err) = fs::create_dir_all(&safety_backup) {
            report
                .errors
                .push(format!("Could not create safety backup folder: {err}"));
            report.cleanup_skipped_for_safety = true;
        } else {
            report.safety_backup_dir = Some(safety_backup.clone());
            for source in &save_sources {
                migrate_save_tree_verified(
                    roots,
                    &source.label,
                    &source.src_dir,
                    &safety_backup,
                    source.port_target.as_ref(),
                    &mut report,
                );
            }
        }
    }

    // Also sync the unified vault into the official HiVE EDITION port title folders if any title folder was migrated
    for official_slug in [HIVE_VICTORY_SLUG, HIVE_CNF_SLUG] {
        if let Some(install_dir) = roots.port_install(official_slug)
            && let Some(port_saves) = saves::discover_title_save_dir(&install_dir)
            && let Ok(summary) = saves::sync_port_with_vault(roots, &port_saves, official_slug)
        {
            report.saves_copied_to_ports += summary.copied_to_port;
        }
    }

    // Step 5: Safety Gate before cleaning old AppData launcher installations
    let all_saves_verified =
        report.errors.is_empty() && report.saves_sha256_verified == report.saves_discovered;

    if has_any_legacy_appdata {
        if !all_saves_verified {
            report.cleanup_skipped_for_safety = true;
            report.notes.push(
                "Limpeza da instalação antiga foi adiada por segurança porque nem todos os saves puderam ser verificados."
                    .into(),
            );
        } else {
            for legacy_dir in [&legacy_wpf, &legacy_larp, &legacy_hub] {
                if !legacy_dir.exists() && fs::symlink_metadata(legacy_dir).is_err() {
                    continue;
                }
                // Extra guard: never touch anything inside %LOCALAPPDATA%\HiVE Station
                if normalize_for_compare(legacy_dir) == normalize_for_compare(&roots.root)
                    || roots.is_protected_path(legacy_dir)
                {
                    continue;
                }
                let mut unlinked = Vec::new();
                match security::delete_dir_preserving_junction_targets(legacy_dir, &mut unlinked) {
                    Ok(()) => {
                        report.legacy_dirs_cleaned.push(legacy_dir.clone());
                    }
                    Err(err) => {
                        report.notes.push(format!(
                            "Pasta antiga {} parcialmente em uso (feche o launcher antigo): {err}",
                            legacy_dir.display()
                        ));
                    }
                }
            }
        }
    }

    // Persist migration report inside %LOCALAPPDATA%\HiVE Station\config\migration-report.json
    // Preserve a previous meaningful report if this startup had zero new migration activity.
    let report_path = roots.config().join("migration-report.json");
    if (report.has_activity() || !report.errors.is_empty() || !report_path.is_file())
        && let Ok(bytes) = serde_json::to_vec_pretty(&report)
    {
        let _ = fs::write(report_path, bytes);
    }

    report
}

/// Returns read-only seed roots on the system drive (e.g. `<SystemDrive>\GTA 6 ORIGIN`)
/// that may hold shared saves to import WITHOUT ever modifying or deleting them.
pub fn default_read_only_seed_roots() -> Vec<PathBuf> {
    let mut seeds = Vec::new();
    let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    let origin = PathBuf::from(format!("{sys_drive}\\GTA 6 ORIGIN"));
    if is_safe_real_dir(&origin) {
        seeds.push(origin);
    }
    seeds
}

pub fn load_last_migration_report(roots: &StationRoots) -> Option<MigrationReport> {
    let bytes = fs::read(roots.config().join("migration-report.json")).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn self_install_executable(roots: &StationRoots, current_exe: &Path) -> io::Result<(bool, PathBuf)> {
    let target = roots.bin().join(INSTALLED_EXE_NAME);
    if normalize_for_compare(current_exe) == normalize_for_compare(&target) {
        return Ok((false, target));
    }
    if path_has_link_component(&target)? {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "refusing to self-install through a link/reparse point",
        ));
    }
    if target.is_file() {
        let cur_sha = security::sha256_file(current_exe)?;
        let dst_sha = security::sha256_file(&target)?;
        if cur_sha.eq_ignore_ascii_case(&dst_sha) {
            return Ok((false, target));
        }
    }
    fs::create_dir_all(roots.bin())?;
    let tmp = roots.bin().join(format!("{INSTALLED_EXE_NAME}.tmp"));
    fs::copy(current_exe, &tmp)?;
    let src_sha = security::sha256_file(current_exe)?;
    let tmp_sha = security::sha256_file(&tmp)?;
    if !src_sha.eq_ignore_ascii_case(&tmp_sha) {
        let _ = fs::remove_file(&tmp);
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "self-install SHA-256 verification failed",
        ));
    }
    if target.exists() {
        let prev = roots.bin().join(format!("{INSTALLED_EXE_NAME}.previous"));
        let _ = fs::remove_file(&prev);
        let _ = fs::rename(&target, &prev);
        if let Err(err) = fs::rename(&tmp, &target) {
            let _ = fs::rename(&prev, &target);
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        let _ = fs::remove_file(&prev);
    } else {
        fs::rename(&tmp, &target)?;
    }
    Ok((true, target))
}

fn migrate_legacy_wpf_config(
    roots: &StationRoots,
    legacy_config_path: &Path,
    report: &mut MigrationReport,
) {
    let Ok(bytes) = fs::read(legacy_config_path) else {
        return;
    };
    let Ok(json) = serde_json::from_slice::<Value>(&bytes) else {
        return;
    };
    let mut settings = AppSettings::load(roots).unwrap_or_default();
    let mut changed = false;

    if settings.game_folder.is_none()
        && let Some(raw_folder) = json.get("GameFolder").and_then(Value::as_str)
    {
        let candidate = PathBuf::from(raw_folder.trim());
        if candidate.join("game_scarlett_master.exe").is_file() {
            settings.game_folder = Some(candidate.clone());
            report.game_folder_migrated = Some(candidate);
            changed = true;
        }
    }

    if let Some(lang) = json.get("Language").and_then(Value::as_str) {
        let norm = crate::config::normalize_language(lang);
        if settings.language != norm {
            settings.language = norm.into();
            changed = true;
        }
    }

    if changed && settings.save(roots).is_ok() {
        report.config_migrated = true;
    }
}

fn collect_title_data(
    legacy_port_dir: &Path,
    target_slug: &str,
    roots: &StationRoots,
    save_sources: &mut Vec<SaveSource>,
    report: &mut MigrationReport,
) {
    let data_dir = legacy_port_dir.join("data");
    let Ok(entries) = fs::read_dir(&data_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let title_dir = entry.path();
        if !is_safe_real_dir(&title_dir) {
            continue;
        }
        let title_id = entry.file_name().to_string_lossy().to_string();
        // 1) Queue title saves for verified vault + port sync
        let saves_dir = title_dir.join("saves");
        if is_safe_real_dir(&saves_dir) {
            save_sources.push(SaveSource {
                label: format!("port-{target_slug}-{title_id}"),
                src_dir: saves_dir,
                port_target: Some((target_slug.to_string(), title_id.clone())),
            });
        }
        // 2) Copy user's F10 settings.ini if present and not already created in HiVE Station
        let old_ini = title_dir.join("settings.ini");
        if old_ini.is_file()
            && let Some(new_port_dir) = roots.port_install(target_slug)
        {
            let new_title_dir = new_port_dir.join("data").join(&title_id);
            let new_ini = new_title_dir.join("settings.ini");
            if !new_ini.exists()
                && fs::create_dir_all(&new_title_dir).is_ok()
                && fs::copy(&old_ini, &new_ini).is_ok()
            {
                report.settings_ini_migrated += 1;
            }
        }
    }
}

fn migrate_verified_sdks_from_dir(
    legacy_port_dir: &Path,
    target_slug: &str,
    roots: &StationRoots,
    report: &mut MigrationReport,
) {
    let Some(target_dir) = roots.port_install(target_slug) else {
        return;
    };
    if fs::create_dir_all(&target_dir).is_err() {
        return;
    }
    for sdk_id in ["agility-d3d12", "nvidia-dlss", "nvidia-streamline", "amd-fsr"] {
        if let Ok(verified) = sdk::sync_verified_sdk_from_local_cache(sdk_id, legacy_port_dir, &target_dir) {
            report.sdks_migrated += verified.iter().filter(|v| v.trusted).count();
        }
    }
}

fn migrate_save_tree_verified(
    roots: &StationRoots,
    label: &str,
    src_dir: &Path,
    safety_backup_root: &Path,
    port_target: Option<&(String, String)>,
    report: &mut MigrationReport,
) {
    let mut files = Vec::new();
    if let Err(err) = collect_regular_files(src_dir, src_dir, &mut files) {
        report
            .errors
            .push(format!("Could not read saves from {}: {err}", src_dir.display()));
        return;
    }

    let vault_dir = roots.saves_vault();
    let backup_sub = safety_backup_root.join(label);

    for (relative, src_path) in files {
        report.saves_discovered += 1;
        let src_sha = match security::sha256_file(&src_path) {
            Ok(sha) => sha,
            Err(err) => {
                report.errors.push(format!(
                    "Failed to hash legacy save {}: {err}",
                    src_path.display()
                ));
                continue;
            }
        };

        // 1) Immutable safety backup copy (verified by SHA-256)
        let backup_dest = backup_sub.join(&relative);
        if let Err(err) = copy_and_verify(&src_path, &backup_dest, &src_sha) {
            report.errors.push(format!(
                "Failed to back up save {}: {err}",
                src_path.display()
            ));
            continue;
        }

        // 2) Copy into HiVE Station Shared Save Vault (preserve newer file; back up overwritten file)
        let vault_dest = vault_dir.join(&relative);
        let should_write_vault = if vault_dest.is_file() {
            let existing_sha = security::sha256_file(&vault_dest).unwrap_or_default();
            if existing_sha.eq_ignore_ascii_case(&src_sha) {
                false
            } else {
                let src_time = fs::metadata(&src_path).and_then(|m| m.modified()).ok();
                let dst_time = fs::metadata(&vault_dest).and_then(|m| m.modified()).ok();
                matches!((src_time, dst_time), (Some(a), Some(b)) if a > b)
            }
        } else {
            true
        };

        if should_write_vault {
            if vault_dest.is_file() {
                let prev_backup = safety_backup_root
                    .join("vault-previous")
                    .join(&relative);
                if let Some(parent) = prev_backup.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::copy(&vault_dest, &prev_backup);
            }
            if let Err(err) = copy_and_verify(&src_path, &vault_dest, &src_sha) {
                report.errors.push(format!(
                    "Failed to copy save into vault {}: {err}",
                    vault_dest.display()
                ));
                continue;
            }
            report.saves_copied_to_vault += 1;
        }

        // 3) Copy directly into the matching port's data/<TITLE_ID>/saves/ folder
        if let Some((slug, title_id)) = port_target
            && let Some(new_port_dir) = roots.port_install(slug)
        {
            let port_dest = new_port_dir
                .join("data")
                .join(title_id)
                .join("saves")
                .join(&relative);
            if !port_dest.exists() {
                if let Err(err) = copy_and_verify(&src_path, &port_dest, &src_sha) {
                    report.errors.push(format!(
                        "Failed to copy save into port folder {}: {err}",
                        port_dest.display()
                    ));
                    continue;
                }
                report.saves_copied_to_ports += 1;
            }
        }

        report.saves_sha256_verified += 1;
    }
}

fn copy_and_verify(src: &Path, dst: &Path, expected_sha256: &str) -> io::Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
        if path_has_link_component(parent)? {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "refusing to write save through a link/reparse point",
            ));
        }
    }
    let file_name = dst
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("save");
    let tmp = dst.with_file_name(format!("{file_name}.hive-mig-tmp"));
    fs::copy(src, &tmp)?;
    let actual_sha = security::sha256_file(&tmp)?;
    if !actual_sha.eq_ignore_ascii_case(expected_sha256) {
        let _ = fs::remove_file(&tmp);
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "SHA-256 verification mismatch after copy",
        ));
    }
    if dst.exists() {
        fs::remove_file(dst)?;
    }
    fs::rename(&tmp, dst)
}

fn collect_regular_files(
    root: &Path,
    dir: &Path,
    out: &mut Vec<(PathBuf, PathBuf)>,
) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() || is_reparse_point(&meta) {
            continue;
        }
        if meta.is_dir() {
            collect_regular_files(root, &path, out)?;
        } else if meta.is_file() {
            let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
            out.push((rel, path));
        }
    }
    Ok(())
}

fn is_safe_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink() && !is_reparse_point(&m))
}

/// Creates a per-user Start Menu shortcut for HiVE Station using pure Windows COM (IShellLinkW)
/// or removes stale legacy `HiveQueen.lnk` shortcuts without invoking PowerShell or requesting Admin.
#[cfg(windows)]
fn sync_user_shortcuts(installed_exe: &Path) -> (bool, Vec<PathBuf>) {
    let mut removed = Vec::new();
    let mut shortcut_dirs = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
        shortcut_dirs.push(appdata.join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(profile) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        let local_desktop = profile.join("Desktop");
        if local_desktop.is_dir() {
            shortcut_dirs.push(local_desktop);
        }
        let onedrive_desktop = profile.join("OneDrive").join("Desktop");
        if onedrive_desktop.is_dir() {
            shortcut_dirs.push(onedrive_desktop);
        }
        let onedrive_area = profile.join("OneDrive").join("Área de Trabalho");
        if onedrive_area.is_dir() {
            shortcut_dirs.push(onedrive_area);
        }
    }

    // Remove ALL legacy HiveQueen shortcuts (including PT-BR "HiveQueen - Atalho.lnk" / "HiveQueen (2).lnk")
    for dir in &shortcut_dirs {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if (name.ends_with(".lnk") || name.ends_with(".url"))
                    && (name.starts_with("hivequeen") || name.starts_with("hive queen"))
                    && path.is_file()
                    && fs::remove_file(&path).is_ok()
                {
                    removed.push(path);
                }
            }
        }
    }

    // Create clean per-user .url launcher shortcuts in Start Menu AND Desktop pointing to
    // %LOCALAPPDATA%\HiVE Station\bin\HiVE Station.exe (zero COM/PowerShell/Admin required).
    let mut created = false;
    let exe_str = installed_exe.display().to_string();
    let encoded_url_path = exe_str.replace('\\', "/").replace(' ', "%20");
    let content = format!(
        "[InternetShortcut]\r\nURL=file:///{encoded_url_path}\r\nIconFile={exe_str}\r\nIconIndex=0\r\n"
    );
    for dir in &shortcut_dirs {
        if dir.is_dir() {
            let lnk = dir.join(format!("{APP_DATA_DIR}.url"));
            if fs::write(&lnk, &content).is_ok() {
                created = true;
            }
        }
    }
    (created, removed)
}

#[cfg(not(windows))]
fn sync_user_shortcuts(_installed_exe: &Path) -> (bool, Vec<PathBuf>) {
    (false, Vec::new())
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_migration_verifies_all_saves_with_sha256_before_cleaning_legacy_appdata() {
        let temp = std::env::temp_dir().join(format!(
            "hive-core-migration-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&temp);
        let fake_local = temp.join("LocalAppData");
        let fake_seed = temp.join("SeedOrigin");
        let fake_download = temp.join("Downloads").join("hive-station-desktop.exe");
        let fake_game = temp.join("GTA6");
        fs::create_dir_all(&fake_local).unwrap();
        fs::create_dir_all(fake_seed.join("SharedSaves")).unwrap();
        fs::create_dir_all(fake_download.parent().unwrap()).unwrap();
        fs::create_dir_all(&fake_game).unwrap();
        fs::write(&fake_download, b"MZ-hive-station-release-binary").unwrap();
        fs::write(fake_game.join("game_scarlett_master.exe"), b"MZ-game").unwrap();

        // Populate legacy HiveQueen WPF + HiveQueen-Larp + SeedOrigin saves
        let legacy_wpf = fake_local.join("HiveQueen");
        let legacy_larp = fake_local.join("HiveQueen-Larp");
        fs::create_dir_all(legacy_wpf.join("SharedSaves")).unwrap();
        fs::create_dir_all(
            legacy_wpf
                .join("Ports")
                .join("hivequeen-victory")
                .join("data")
                .join("545408A7")
                .join("saves"),
        )
        .unwrap();
        fs::create_dir_all(legacy_larp.join("data").join("545408A7").join("saves")).unwrap();

        fs::write(
            legacy_wpf.join("config.json"),
            serde_json::json!({
                "GameFolder": fake_game.to_string_lossy(),
                "Language": "en"
            })
            .to_string(),
        )
        .unwrap();
        fs::write(legacy_wpf.join("SharedSaves").join("slot01.sav"), b"save-slot-1").unwrap();
        fs::write(
            legacy_wpf
                .join("Ports")
                .join("hivequeen-victory")
                .join("data")
                .join("545408A7")
                .join("saves")
                .join("slot02.sav"),
            b"save-slot-2",
        )
        .unwrap();
        fs::write(
            legacy_wpf
                .join("Ports")
                .join("hivequeen-victory")
                .join("data")
                .join("545408A7")
                .join("settings.ini"),
            "[picture]\nupscaler = dlss\n",
        )
        .unwrap();
        fs::write(
            legacy_larp
                .join("data")
                .join("545408A7")
                .join("saves")
                .join("slot03.sav"),
            b"save-slot-3",
        )
        .unwrap();
        fs::write(fake_seed.join("SharedSaves").join("seed.sav"), b"seed-save").unwrap();

        let roots = StationRoots::from_root(fake_local.join(APP_DATA_DIR));
        let report = run_startup_install_and_migration(
            &roots,
            Some(&fake_download),
            &fake_local,
            std::slice::from_ref(&fake_seed),
            false,
        );

        assert!(report.errors.is_empty(), "unexpected errors: {:?}", report.errors);
        assert!(report.self_installed);
        assert!(roots.bin().join(INSTALLED_EXE_NAME).is_file());
        assert!(report.config_migrated);
        assert_eq!(report.saves_discovered, 4);
        assert_eq!(report.saves_sha256_verified, 4);
        assert!(!report.cleanup_skipped_for_safety);
        assert_eq!(report.settings_ini_migrated, 1);

        // Verify ALL 4 saves exist in the new vault with exact content
        assert_eq!(
            fs::read(roots.saves_vault().join("slot01.sav")).unwrap(),
            b"save-slot-1"
        );
        assert_eq!(
            fs::read(roots.saves_vault().join("slot02.sav")).unwrap(),
            b"save-slot-2"
        );
        assert_eq!(
            fs::read(roots.saves_vault().join("slot03.sav")).unwrap(),
            b"save-slot-3"
        );
        assert_eq!(
            fs::read(roots.saves_vault().join("seed.sav")).unwrap(),
            b"seed-save"
        );

        // Verify saves were also placed in the matching port's data folder & settings.ini migrated
        let victory_data = roots
            .port_install(HIVE_VICTORY_SLUG)
            .unwrap()
            .join("data")
            .join("545408A7");
        assert!(victory_data.join("settings.ini").is_file());
        assert!(victory_data.join("saves").join("slot02.sav").is_file());

        // Verify legacy AppData launcher folders were cleaned, while read-only seed folder remained UNTOUCHED
        assert!(!legacy_wpf.exists());
        assert!(!legacy_larp.exists());
        assert!(fake_seed.join("SharedSaves").join("seed.sav").is_file());

        // Verify config migrated GameFolder & Language
        let loaded = AppSettings::load(&roots).unwrap();
        assert_eq!(loaded.game_folder.as_deref(), Some(fake_game.as_path()));
        assert_eq!(loaded.language, "en");

        let _ = fs::remove_dir_all(&temp);
    }
}
