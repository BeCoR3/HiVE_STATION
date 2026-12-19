use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

/// Official isolated runtime folder under `%LOCALAPPDATA%`.
/// Zero folders are ever created at the root of `C:\`.
pub const APP_DATA_DIR: &str = "HiVE Station";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationRoots {
    /// `%LOCALAPPDATA%\HiVE Station` (or a custom test root in unit tests).
    pub root: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegacyLocation {
    pub kind: LegacyKind,
    pub path: PathBuf,
    pub has_saves: bool,
    pub has_config: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LegacyKind {
    HiveQueenWpfAppData,
    HiveQueenLarpInstall,
    HiveQueenHubPrototype,
    LegacyOriginRoot,
}

impl StationRoots {
    /// Creates a `StationRoots` anchored at an explicit directory (useful for tests or portable dev).
    pub fn from_root(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Resolves `%LOCALAPPDATA%\HiVE Station` from the current Windows user's environment.
    /// Never falls back to `C:\` root so standard non-admin accounts remain fully isolated.
    pub fn from_environment() -> Option<Self> {
        let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
        if local_app_data.as_os_str().is_empty() {
            return None;
        }
        Some(Self {
            root: local_app_data.join(APP_DATA_DIR),
        })
    }

    pub fn bin(&self) -> PathBuf {
        self.root.join("bin")
    }

    pub fn config(&self) -> PathBuf {
        self.root.join("config")
    }

    pub fn app_settings_file(&self) -> PathBuf {
        self.config().join("settings.json")
    }

    pub fn profile_file(&self) -> PathBuf {
        self.config().join("profile.json")
    }

    pub fn security_manifest(&self) -> PathBuf {
        self.config().join("security-manifest.json")
    }

    pub fn staged_presets_dir(&self) -> PathBuf {
        self.config().join("staged-presets")
    }

    pub fn staged_preset_file(&self, slug: &str) -> Option<PathBuf> {
        Some(
            self.staged_presets_dir()
                .join(format!("{}.json", sanitize_slug(slug)?)),
        )
    }

    pub fn community_cache_file(&self) -> PathBuf {
        self.config().join("community-hub.json")
    }

    pub fn ports(&self) -> PathBuf {
        self.root.join("ports")
    }

    pub fn sources(&self) -> PathBuf {
        self.root.join("sources")
    }

    pub fn cargo_targets(&self) -> PathBuf {
        self.root.join("cargo-target")
    }

    pub fn mods(&self) -> PathBuf {
        self.root.join("mods")
    }

    pub fn saves(&self) -> PathBuf {
        self.root.join("saves")
    }

    pub fn saves_vault(&self) -> PathBuf {
        self.saves().join("vault")
    }

    pub fn saves_backups(&self) -> PathBuf {
        self.saves().join("backups")
    }

    pub fn quarantine(&self) -> PathBuf {
        self.root.join("quarantine")
    }

    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn mp(&self) -> PathBuf {
        self.root.join("mp")
    }

    pub fn mp_americasm_dir(&self) -> PathBuf {
        self.mp().join("americasm")
    }

    pub fn mp_americasm_dll(&self) -> PathBuf {
        self.mp_americasm_dir().join("americasm.dll")
    }

    pub fn mp_settings_file(&self) -> PathBuf {
        self.config().join("multiplayer.json")
    }

    pub fn mp_servers_cache_file(&self) -> PathBuf {
        self.config().join("mp-servers-cache.json")
    }

    pub fn port_install(&self, slug: &str) -> Option<PathBuf> {
        Some(self.ports().join(sanitize_slug(slug)?))
    }

    pub fn port_source(&self, slug: &str) -> Option<PathBuf> {
        Some(self.sources().join(sanitize_slug(slug)?))
    }

    pub fn cargo_target(&self, slug: &str) -> Option<PathBuf> {
        Some(self.cargo_targets().join(sanitize_slug(slug)?))
    }

    /// Creates the canonical `%LOCALAPPDATA%\HiVE Station\` directory tree after verifying
    /// that none of the managed paths traverse a symlink or Windows reparse point.
    pub fn ensure_layout(&self) -> io::Result<()> {
        let dirs = [
            self.root.clone(),
            self.bin(),
            self.config(),
            self.staged_presets_dir(),
            self.ports(),
            self.sources(),
            self.cargo_targets(),
            self.mods(),
            self.saves(),
            self.saves_vault(),
            self.saves_backups(),
            self.quarantine(),
            self.logs(),
            self.mp_americasm_dir(),
        ];
        for dir in dirs {
            if path_has_link_component(&dir)? {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!(
                        "Refusing to initialize HiVE Station folder through a link/reparse point: {}",
                        dir.display()
                    ),
                ));
            }
            fs::create_dir_all(&dir)?;
        }
        Ok(())
    }

    /// Returns true if deleting `candidate` would damage a protected HiVE Station root or save vault.
    pub fn is_protected_path(&self, candidate: &Path) -> bool {
        if candidate.parent().is_none() {
            return true;
        }
        let protected = [
            self.root.clone(),
            self.bin(),
            self.config(),
            self.ports(),
            self.sources(),
            self.cargo_targets(),
            self.mods(),
            self.saves(),
            self.saves_vault(),
            self.saves_backups(),
            self.quarantine(),
            self.logs(),
            self.mp_americasm_dir(),
        ];
        let norm_candidate = normalize_for_compare(candidate);
        protected
            .iter()
            .any(|p| normalize_for_compare(p) == norm_candidate)
            || is_within(&self.saves(), candidate)
            || is_within(&self.config(), candidate)
    }
}

/// Read-only discovery of legacy directories (`%LOCALAPPDATA%\HiveQueen`, `%LOCALAPPDATA%\HiveQueen-Larp`,
/// `%LOCALAPPDATA%\HiveQueenHub`, or `<SystemDrive>\GTA 6 ORIGIN`) for the optional migration assistant.
/// Never modifies or creates any legacy path.
pub fn detect_legacy_locations() -> Vec<LegacyLocation> {
    let mut found = Vec::new();
    if let Some(local_app) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let legacy_wpf = local_app.join("HiveQueen");
        if legacy_wpf.is_dir() {
            found.push(LegacyLocation {
                kind: LegacyKind::HiveQueenWpfAppData,
                has_saves: legacy_wpf.join("SharedSaves").is_dir(),
                has_config: legacy_wpf.join("config.json").is_file(),
                path: legacy_wpf,
            });
        }
        let legacy_larp = local_app.join("HiveQueen-Larp");
        if legacy_larp.is_dir() {
            found.push(LegacyLocation {
                kind: LegacyKind::HiveQueenLarpInstall,
                has_saves: legacy_larp.join("data").is_dir(),
                has_config: legacy_larp.join("data").is_dir(),
                path: legacy_larp,
            });
        }
        let legacy_hub = local_app.join("HiveQueenHub");
        if legacy_hub.is_dir() {
            found.push(LegacyLocation {
                kind: LegacyKind::HiveQueenHubPrototype,
                has_saves: legacy_hub.join("SharedSaves").is_dir(),
                has_config: legacy_hub.join("security-manifest.json").is_file(),
                path: legacy_hub,
            });
        }
    }
    if let Some(drive) = std::env::var_os("SystemDrive").map(PathBuf::from) {
        let origin = drive.join("GTA 6 ORIGIN");
        if origin.is_dir() {
            found.push(LegacyLocation {
                kind: LegacyKind::LegacyOriginRoot,
                has_saves: origin.join("SharedSaves").is_dir()
                    || origin.join("SAVES_GTA6").is_dir(),
                has_config: false,
                path: origin,
            });
        }
    }
    found
}

/// Converts a catalog slug into a path-safe identifier. Empty or traversal-like values fail.
pub fn sanitize_slug(raw: &str) -> Option<String> {
    let value = raw.trim().to_ascii_lowercase();
    if value.is_empty() || value.len() > 80 {
        return None;
    }
    if value.starts_with('.') || value.ends_with('.') || value.contains("..") {
        return None;
    }
    if !value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return None;
    }
    Some(value)
}

/// Rejects paths containing parent traversal, root components, or Windows drive prefixes.
pub fn safe_child(root: &Path, relative: &Path) -> Option<PathBuf> {
    if relative.as_os_str().is_empty()
        || relative.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return None;
    }
    Some(root.join(relative))
}

/// Returns true only for a strict descendant of `root`. Existing paths are canonicalized first.
pub fn is_within(root: &Path, candidate: &Path) -> bool {
    let normalized_root = normalize_for_compare(root);
    let normalized_candidate = normalize_for_compare(candidate);
    normalized_candidate != normalized_root && normalized_candidate.starts_with(&normalized_root)
}

pub fn normalize_for_compare(path: &Path) -> PathBuf {
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    #[cfg(windows)]
    {
        let raw = resolved.to_string_lossy();
        let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
        let trimmed = stripped.trim_end_matches(['\\', '/']);
        PathBuf::from(trimmed.to_ascii_lowercase())
    }
    #[cfg(not(windows))]
    {
        resolved
    }
}

/// Checks if a metadata entry represents a Windows reparse point (junction or symlink).
pub fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        let _ = metadata;
        false
    }
}

/// Returns true if `path` or any existing ancestor component is a symbolic link or Windows reparse point.
pub fn path_has_link_component(path: &Path) -> io::Result<bool> {
    let mut current = Some(path);
    while let Some(candidate) = current {
        match fs::symlink_metadata(candidate) {
            Ok(metadata) if metadata.file_type().is_symlink() || is_reparse_point(&metadata) => {
                return Ok(true);
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        current = candidate.parent();
    }
    Ok(false)
}

/// Tests whether the current Windows user can create and delete a probe file inside `dir`.
pub fn is_directory_writable(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let probe = dir.join(format!(".hive-write-{}-{stamp}.tmp", std::process::id()));
    let created = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe);
    match created {
        Ok(file) => {
            drop(file);
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roots_live_inside_hive_station_never_drive_root() {
        let temp = std::env::temp_dir().join(format!(
            "hive-station-paths-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&temp);
        let roots = StationRoots::from_root(temp.join(APP_DATA_DIR));
        roots.ensure_layout().expect("layout must initialize");

        assert!(roots.bin().is_dir());
        assert!(roots.config().is_dir());
        assert!(roots.ports().is_dir());
        assert!(roots.sources().is_dir());
        assert!(roots.cargo_targets().is_dir());
        assert!(roots.mods().is_dir());
        assert!(roots.saves_vault().is_dir());
        assert!(roots.saves_backups().is_dir());
        assert!(roots.quarantine().is_dir());
        assert!(roots.logs().is_dir());
        assert!(is_directory_writable(&roots.saves_vault()));

        assert!(roots.is_protected_path(&roots.root));
        assert!(roots.is_protected_path(&roots.saves_vault()));
        assert!(roots.is_protected_path(&roots.config()));
        assert!(!roots.is_protected_path(&roots.port_install("hivequeen-victory").unwrap()));

        let _ = fs::remove_dir_all(&temp);
    }

    #[test]
    fn sanitize_slug_rejects_traversal() {
        assert_eq!(sanitize_slug("HiVEQueen-Victory").as_deref(), Some("hivequeen-victory"));
        assert!(sanitize_slug("../evil").is_none());
        assert!(sanitize_slug("a/b").is_none());
        assert!(sanitize_slug("").is_none());
        assert!(sanitize_slug(".hidden").is_none());
    }

    #[test]
    fn safe_child_blocks_escape() {
        let root = Path::new("C:\\Users\\demo\\AppData\\Local\\HiVE Station");
        assert!(safe_child(root, Path::new("..\\other")).is_none());
        assert!(safe_child(root, Path::new("C:\\Windows")).is_none());
        assert!(safe_child(root, Path::new("saves/slot1.sav")).is_some());
    }
}
