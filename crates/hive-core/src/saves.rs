use crate::paths::{StationRoots, is_reparse_point, path_has_link_component, sanitize_slug};
use crate::security::sha256_file;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncSummary {
    pub copied_to_vault: usize,
    pub copied_to_port: usize,
    pub backed_up_files: usize,
    pub conflicts: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveFolderStats {
    pub files: usize,
    pub bytes: u64,
    pub latest_modified_unix: Option<u64>,
}

/// Merges a port's saves with `%LOCALAPPDATA%\HiVE Station\saves\vault`.
/// Never deletes a file, backs up every destination before overwriting, and keeps equal-time conflicts.
pub fn sync_port_with_vault(
    roots: &StationRoots,
    port_save_dir: &Path,
    port_slug: &str,
) -> io::Result<SyncSummary> {
    sync_two_way(
        port_save_dir,
        &roots.saves_vault(),
        &roots.saves_backups(),
        port_slug,
    )
}

/// Non-destructive, read-only import from a legacy save directory (e.g. `%LOCALAPPDATA%\HiveQueen\SharedSaves`
/// or `C:\GTA 6 ORIGIN\SharedSaves`) into `%LOCALAPPDATA%\HiVE Station\saves\vault`.
/// Never modifies or deletes anything in the legacy folder.
pub fn import_legacy_saves_readonly(
    roots: &StationRoots,
    legacy_save_dir: &Path,
) -> io::Result<SyncSummary> {
    if !legacy_save_dir.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "legacy save folder not found",
        ));
    }
    let vault_dir = roots.saves_vault();
    let backup_root = roots.saves_backups();
    fs::create_dir_all(&vault_dir)?;
    fs::create_dir_all(&backup_root)?;

    let legacy_files = list_files(legacy_save_dir)?;
    let vault_files = list_files(&vault_dir)?;
    let mut summary = SyncSummary::default();
    let mut backup_dir: Option<PathBuf> = None;

    for (relative, source) in legacy_files {
        let dest = safe_join(&vault_dir, &relative)?;
        match vault_files.get(&relative) {
            None => {
                copy_safe(&source, &dest)?;
                summary.copied_to_vault += 1;
            }
            Some(existing) => {
                if sha256_file(&source)? == sha256_file(existing)? {
                    continue;
                }
                let src_time = fs::metadata(&source)?.modified().ok();
                let dst_time = fs::metadata(existing)?.modified().ok();
                if matches!((src_time, dst_time), (Some(a), Some(b)) if a > b) {
                    let bdir = match &backup_dir {
                        Some(d) => d.clone(),
                        None => {
                            let created = unique_backup_directory(&backup_root, "legacy-import")?;
                            backup_dir = Some(created.clone());
                            created
                        }
                    };
                    backup_file(existing, &bdir, &relative)?;
                    copy_safe(&source, &dest)?;
                    summary.copied_to_vault += 1;
                    summary.backed_up_files += 1;
                }
            }
        }
    }
    Ok(summary)
}

pub fn sync_two_way(
    port_save_dir: &Path,
    vault_dir: &Path,
    backup_root: &Path,
    port_slug: &str,
) -> io::Result<SyncSummary> {
    let slug = sanitize_slug(port_slug)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid port slug"))?;
    fs::create_dir_all(port_save_dir)?;
    fs::create_dir_all(vault_dir)?;
    fs::create_dir_all(backup_root)?;

    let port_files = list_files(port_save_dir)?;
    let vault_files = list_files(vault_dir)?;
    let relative_paths: BTreeSet<PathBuf> = port_files
        .keys()
        .chain(vault_files.keys())
        .cloned()
        .collect();
    let mut result = SyncSummary::default();
    let mut backup_dir: Option<PathBuf> = None;

    for relative in relative_paths {
        let port = port_files.get(&relative);
        let vault = vault_files.get(&relative);
        match (port, vault) {
            (Some(source), None) => {
                copy_safe(source, &safe_join(vault_dir, &relative)?)?;
                result.copied_to_vault += 1;
            }
            (None, Some(source)) => {
                copy_safe(source, &safe_join(port_save_dir, &relative)?)?;
                result.copied_to_port += 1;
            }
            (Some(port_path), Some(vault_path)) => {
                let port_hash = sha256_file(port_path)?;
                let vault_hash = sha256_file(vault_path)?;
                if port_hash == vault_hash {
                    continue;
                }
                let port_time = fs::metadata(port_path)?.modified().ok();
                let vault_time = fs::metadata(vault_path)?.modified().ok();
                let port_newer = matches!((port_time, vault_time), (Some(a), Some(b)) if a > b);
                let vault_newer = matches!((port_time, vault_time), (Some(a), Some(b)) if b > a);
                if port_newer {
                    let bdir = ensure_backup_dir(&mut backup_dir, backup_root, &slug)?;
                    backup_file(vault_path, &bdir, &relative)?;
                    copy_safe(port_path, &safe_join(vault_dir, &relative)?)?;
                    result.copied_to_vault += 1;
                    result.backed_up_files += 1;
                } else if vault_newer {
                    let bdir = ensure_backup_dir(&mut backup_dir, backup_root, &slug)?;
                    backup_file(port_path, &bdir, &relative)?;
                    copy_safe(vault_path, &safe_join(port_save_dir, &relative)?)?;
                    result.copied_to_port += 1;
                    result.backed_up_files += 1;
                } else {
                    let conflict = conflict_path(port_save_dir, &relative)?;
                    copy_safe(port_path, &conflict)?;
                    result.conflicts += 1;
                }
            }
            (None, None) => unreachable!("path came from the union of both maps"),
        }
    }
    Ok(result)
}

fn ensure_backup_dir(
    slot: &mut Option<PathBuf>,
    backup_root: &Path,
    slug: &str,
) -> io::Result<PathBuf> {
    if let Some(existing) = slot {
        return Ok(existing.clone());
    }
    let created = unique_backup_directory(backup_root, slug)?;
    *slot = Some(created.clone());
    Ok(created)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveBackupEntry {
    pub name: String,
    pub path: PathBuf,
    pub files: usize,
    pub bytes: u64,
}

/// Lists timestamped save backups inside `%LOCALAPPDATA%\HiVE Station\saves\backups` (newest first).
pub fn list_save_backups(roots: &StationRoots) -> io::Result<Vec<SaveBackupEntry>> {
    let backup_root = roots.saves_backups();
    if !backup_root.is_dir() {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    for item in fs::read_dir(&backup_root)? {
        let item = item?;
        let path = item.path();
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() || is_reparse_point(&metadata) || !metadata.is_dir() {
            continue;
        }
        let stats = inspect_save_dir(&path).unwrap_or_default();
        entries.push(SaveBackupEntry {
            name: item.file_name().to_string_lossy().to_string(),
            path,
            files: stats.files,
            bytes: stats.bytes,
        });
    }
    entries.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(entries)
}

pub fn restore_directory_backup(
    backup_dir: &Path,
    target_dir: &Path,
    backup_root: &Path,
) -> io::Result<usize> {
    if !backup_dir.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "backup folder not found",
        ));
    }
    fs::create_dir_all(target_dir)?;
    let before = unique_backup_directory(backup_root, "before-restore")?;
    let mut count = 0;
    for (relative, source) in list_files(backup_dir)? {
        let destination = safe_join(target_dir, &relative)?;
        if destination.exists() {
            backup_file(&destination, &before, &relative)?;
        }
        copy_safe(&source, &destination)?;
        count += 1;
    }
    Ok(count)
}

pub fn inspect_save_dir(path: &Path) -> io::Result<SaveFolderStats> {
    let mut stats = SaveFolderStats::default();
    for file in list_files(path)?.values() {
        let metadata = fs::metadata(file)?;
        stats.files += 1;
        stats.bytes = stats.bytes.saturating_add(metadata.len());
        if let Ok(modified) = metadata.modified() {
            let secs = modified
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            if stats
                .latest_modified_unix
                .is_none_or(|current| secs > current)
            {
                stats.latest_modified_unix = Some(secs);
            }
        }
    }
    Ok(stats)
}

pub fn discover_title_save_dir(port_install_dir: &Path) -> Option<PathBuf> {
    let data = port_install_dir.join("data");
    let entries = fs::read_dir(data).ok()?;
    let mut candidates = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).ok()?;
        if metadata.file_type().is_symlink() || is_reparse_point(&metadata) || !metadata.is_dir() {
            continue;
        }
        let saves = path.join("saves");
        if saves.is_dir() {
            candidates.push(saves);
        }
    }
    candidates.sort();
    candidates.into_iter().next()
}

fn list_files(root: &Path) -> io::Result<BTreeMap<PathBuf, PathBuf>> {
    let mut result = BTreeMap::new();
    if root.exists() {
        collect_files(root, root, &mut result)?;
    }
    Ok(result)
}

fn collect_files(
    root: &Path,
    current: &Path,
    result: &mut BTreeMap<PathBuf, PathBuf>,
) -> io::Result<()> {
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() || is_reparse_point(&metadata) {
            continue;
        }
        if metadata.is_dir() {
            collect_files(root, &path, result)?;
        } else if metadata.is_file() {
            let relative = path
                .strip_prefix(root)
                .map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidInput, "save path escaped its root")
                })?
                .to_path_buf();
            result.insert(relative, path);
        }
    }
    Ok(())
}

fn safe_join(root: &Path, relative: &Path) -> io::Result<PathBuf> {
    if relative.is_absolute()
        || relative.components().any(|component| {
            matches!(
                component,
                std::path::Component::ParentDir | std::path::Component::Prefix(_)
            )
        })
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "unsafe relative save path",
        ));
    }
    Ok(root.join(relative))
}

fn copy_safe(source: &Path, destination: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(source)?;
    if metadata.file_type().is_symlink() || is_reparse_point(&metadata) || !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "refusing to copy a link or non-file",
        ));
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
        if path_has_link_component(parent)? {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "refusing to write through a directory link",
            ));
        }
    }
    if destination.exists() {
        let destination_metadata = fs::symlink_metadata(destination)?;
        if destination_metadata.file_type().is_symlink() || is_reparse_point(&destination_metadata)
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "refusing to replace a linked save file",
            ));
        }
    }
    let temporary = destination.with_extension("hive-save-tmp");
    fs::copy(source, &temporary)?;
    if destination.exists() {
        fs::remove_file(destination)?;
    }
    fs::rename(temporary, destination)
}

fn backup_file(source: &Path, backup_root: &Path, relative: &Path) -> io::Result<()> {
    let destination = safe_join(backup_root, relative)?;
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    copy_safe(source, &destination)
}

fn unique_backup_directory(root: &Path, slug: &str) -> io::Result<PathBuf> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    for index in 0..1000 {
        let suffix = if index == 0 {
            String::new()
        } else {
            format!("-{index}")
        };
        let candidate = root.join(format!("{slug}-{stamp}{suffix}"));
        if !candidate.exists() {
            fs::create_dir(&candidate)?;
            return Ok(candidate);
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not choose a unique backup folder",
    ))
}

fn conflict_path(root: &Path, relative: &Path) -> io::Result<PathBuf> {
    let parent = relative
        .parent()
        .map(|path| root.join(path))
        .unwrap_or_else(|| root.to_path_buf());
    fs::create_dir_all(&parent)?;
    let stem = relative
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("save");
    let extension = relative
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    for index in 1..1000 {
        let name = if extension.is_empty() {
            format!("{stem}.hive-conflict-{index}")
        } else {
            format!("{stem}.hive-conflict-{index}.{extension}")
        };
        let candidate = parent.join(name);
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not create conflict copy",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_way_sync_and_readonly_legacy_import_work() {
        let dir = std::env::temp_dir().join(format!("hive-core-saves-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let roots = StationRoots::from_root(dir.join("HiVE Station"));
        roots.ensure_layout().unwrap();

        let legacy = dir.join("legacy-saves");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("slot01.sav"), b"legacy-progress").unwrap();

        let imported = import_legacy_saves_readonly(&roots, &legacy).unwrap();
        assert_eq!(imported.copied_to_vault, 1);
        assert!(legacy.join("slot01.sav").is_file());
        assert!(roots.saves_vault().join("slot01.sav").is_file());

        let port_saves = dir.join("port-saves");
        let synced = sync_port_with_vault(&roots, &port_saves, "hivequeen-victory").unwrap();
        assert_eq!(synced.copied_to_port, 1);
        assert!(port_saves.join("slot01.sav").is_file());

        let _ = fs::remove_dir_all(&dir);
    }
}
