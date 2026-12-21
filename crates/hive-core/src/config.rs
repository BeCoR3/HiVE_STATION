use crate::launch_options::PortLaunchOptions;
use crate::paths::{StationRoots, is_reparse_point, path_has_link_component};
use crate::ports::{self, is_permanently_quarantined};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub schema_version: u32,
    /// Security policy: permanently locked to `false` (zero silent auto-update).
    pub auto_update: bool,
    /// `"pt-BR"` or `"en"`.
    pub language: String,
    /// User-selected folder containing `game_scarlett_master.exe` (never assumed on `C:\`).
    pub game_folder: Option<PathBuf>,
    /// Optional trusted SHA-256 reference for `game_scarlett_master.exe`.
    pub trusted_game_sha256: Option<String>,
    /// `"auto-sync"` (default) or `"isolated"`.
    pub shared_save_mode: String,
    /// Visual theme style: `"cyber-hive"` (default) or `"liquid-glass"`.
    pub theme_style: String,
    /// Accent palette: `"gold"` | `"cyan"` | `"amethyst"` | `"emerald"` | `"silver"`.
    pub theme_accent: String,
    /// Preferred Xbox Scarlett console profile: `"series-x"` | `"series-s"`.
    pub console_mode: String,
    /// Whether the user has completed the first-run setup wizard.
    #[serde(default)]
    pub first_run_completed: bool,
    /// Per-port launch customization (extra args, env vars, HDR10, turbo shader precompile).
    #[serde(default)]
    pub launch_options: BTreeMap<String, PortLaunchOptions>,
    /// Custom source overrides for non-official ports only.
    pub port_source_overrides: BTreeMap<String, String>,
    pub port_installed_revisions: BTreeMap<String, String>,
    pub port_save_modes: BTreeMap<String, String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            auto_update: false,
            language: "pt-BR".into(),
            game_folder: None,
            trusted_game_sha256: None,
            shared_save_mode: "auto-sync".into(),
            theme_style: "cyber-hive".into(),
            theme_accent: "gold".into(),
            console_mode: "series-x".into(),
            first_run_completed: false,
            launch_options: BTreeMap::new(),
            port_source_overrides: BTreeMap::new(),
            port_installed_revisions: BTreeMap::new(),
            port_save_modes: BTreeMap::new(),
        }
    }
}

impl AppSettings {
    pub fn normalize(mut self) -> Self {
        // Security invariant: silent auto-update is permanently disabled.
        self.auto_update = false;
        self.language = normalize_language(&self.language).into();
        if self.shared_save_mode.trim().is_empty() {
            self.shared_save_mode = "auto-sync".into();
        }
        if !matches!(self.theme_style.as_str(), "cyber-hive" | "liquid-glass") {
            self.theme_style = "cyber-hive".into();
        }
        if !matches!(
            self.theme_accent.as_str(),
            "gold" | "cyan" | "amethyst" | "emerald" | "silver"
        ) {
            self.theme_accent = "gold".into();
        }
        if !matches!(self.console_mode.as_str(), "series-x" | "series-s") {
            self.console_mode = "series-x".into();
        }
        // Strip overrides on quarantined or official-locked ports.
        self.port_source_overrides.retain(|slug, _| {
            !is_permanently_quarantined(slug)
                && !ports::find_by_slug(slug).is_some_and(|p| p.official_locked)
        });
        self
    }

    pub fn load(roots: &StationRoots) -> io::Result<Self> {
        let path = roots.app_settings_file();
        match fs::read(&path) {
            Ok(bytes) => {
                let parsed: Self = serde_json::from_slice(&bytes)
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
                Ok(parsed.normalize())
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    pub fn save(&self, roots: &StationRoots) -> io::Result<()> {
        let normalized = self.clone().normalize();
        let path = roots.app_settings_file();
        if path_has_link_component(&path)? {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "refusing to write settings through a link or reparse point",
            ));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        let bytes = serde_json::to_vec_pretty(&normalized)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        fs::write(&tmp, bytes)?;
        if path.exists() {
            fs::remove_file(&path)?;
        }
        fs::rename(&tmp, &path)
    }
}

pub fn normalize_language(raw: &str) -> &'static str {
    if raw.trim().to_ascii_lowercase().starts_with("en") {
        "en"
    } else {
        "pt-BR"
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SettingValue {
    pub value: String,
    pub label: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PortSetting {
    pub key: String,
    pub label: String,
    pub section: String,
    pub values: Vec<SettingValue>,
}

static LARP_SETTINGS: OnceLock<Vec<PortSetting>> = OnceLock::new();

pub fn larp_settings() -> &'static [PortSetting] {
    LARP_SETTINGS
        .get_or_init(|| {
            serde_json::from_str(include_str!("../assets/larp-settings.json"))
                .expect("embedded port setting catalog must be valid JSON")
        })
        .as_slice()
}

pub fn larp_allowlist() -> HashSet<String> {
    larp_settings()
        .iter()
        .map(|setting| setting.key.to_ascii_lowercase())
        .collect()
}

/// Finds the per-title `settings.ini` inside `<install_dir>\data\<TITLE_ID>\settings.ini`.
/// Returns `None` if no title directory exists yet (first run has not occurred) or if a link is detected.
pub fn find_port_settings_file(install_dir: &Path) -> Option<PathBuf> {
    let data_dir = install_dir.join("data");
    let entries = fs::read_dir(&data_dir).ok()?;
    let mut title_dirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).ok()?;
        if metadata.file_type().is_symlink() || is_reparse_point(&metadata) || !metadata.is_dir() {
            continue;
        }
        title_dirs.push(path);
    }
    title_dirs.sort_by_key(|path| {
        let has_settings = path.join("settings.ini").is_file();
        let has_saves = path.join("saves").is_dir();
        let is_id = path
            .file_name()
            .is_some_and(|name| is_title_id(&name.to_string_lossy()));
        (!has_settings, !has_saves, !is_id)
    });
    let title_dir = title_dirs.into_iter().next()?;
    let settings_path = title_dir.join("settings.ini");
    if path_has_link_component(&settings_path).ok()? {
        return None;
    }
    Some(settings_path)
}

/// Returns true if the port already has an existing `settings.ini` created by the game/F10 menu.
/// When true, the launcher must NOT override user F10 settings via environment variables.
pub fn has_existing_settings_ini(install_dir: &Path) -> bool {
    find_port_settings_file(install_dir).is_some_and(|path| path.is_file())
}

fn is_title_id(value: &str) -> bool {
    value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn read_ini_value(path: &Path, section: &str, key: &str) -> io::Result<Option<String>> {
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    Ok(IniDocument::parse(&contents)
        .get(section, key)
        .map(str::to_string))
}

pub fn read_all_ini_values(path: &Path) -> io::Result<BTreeMap<String, String>> {
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(error),
    };
    let doc = IniDocument::parse(&contents);
    let mut flat = BTreeMap::new();
    for ((_, key), value) in doc.values {
        flat.insert(key, value);
    }
    Ok(flat)
}

#[derive(Clone, Debug, Default)]
pub struct IniDocument {
    pub values: BTreeMap<(String, String), String>,
}

impl IniDocument {
    pub fn parse(contents: &str) -> Self {
        let mut values = BTreeMap::new();
        let mut section = String::new();
        for line in contents.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
                continue;
            }
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                section = trimmed[1..trimmed.len() - 1].trim().to_ascii_lowercase();
            } else if let Some((key, value)) = trimmed.split_once('=') {
                let key = key.trim();
                if valid_ini_key(key) {
                    values.insert(
                        (section.clone(), key.to_ascii_lowercase()),
                        value.trim().to_string(),
                    );
                }
            }
        }
        Self { values }
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.values
            .get(&(
                section.trim().to_ascii_lowercase(),
                key.trim().to_ascii_lowercase(),
            ))
            .map(String::as_str)
    }
}

pub fn valid_ini_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 96
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub fn safe_value(value: &str) -> bool {
    value.len() <= 256 && !value.contains(['\r', '\n', '\0']) && !value.trim().starts_with('[')
}

/// Writes one allowlisted setting while preserving unrelated lines and taking a dated backup.
pub fn set_ini_value(
    path: &Path,
    section: &str,
    key: &str,
    value: &str,
    allowlist: &HashSet<String>,
) -> io::Result<Option<PathBuf>> {
    set_ini_values(
        path,
        &[(section.to_string(), key.to_string(), value.to_string())],
        allowlist,
    )
}

/// Bidirectional F10 sync: applies an allowlisted batch of settings in one atomic write + backup.
pub fn set_ini_values(
    path: &Path,
    updates: &[(String, String, String)],
    allowlist: &HashSet<String>,
) -> io::Result<Option<PathBuf>> {
    if updates.is_empty() {
        return Ok(None);
    }
    for (_, key, value) in updates {
        let normalized_key = key.trim().to_ascii_lowercase();
        if !valid_ini_key(key) || !allowlist.contains(&normalized_key) || !safe_value(value) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "setting is not allowlisted or has an invalid value",
            ));
        }
    }
    if path_has_link_component(path)? {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "refusing to write through a link or reparse point",
        ));
    }
    let original = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let mut new_contents = original;
    for (section, key, value) in updates {
        new_contents = set_ini_text(&new_contents, section, key, value);
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let backup = if path.exists() {
        let backup = unique_backup_path(path);
        fs::copy(path, &backup)?;
        Some(backup)
    } else {
        None
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let temporary = path.with_extension(format!("hq-{stamp}-{}.tmp", std::process::id()));
    let mut temporary_file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    if let Err(error) = std::io::Write::write_all(&mut temporary_file, new_contents.as_bytes()) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    drop(temporary_file);
    if path.exists()
        && let Err(error) = fs::remove_file(path)
    {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        if let Some(backup) = &backup {
            let _ = fs::copy(backup, path);
        }
        return Err(error);
    }
    Ok(backup)
}

fn set_ini_text(original: &str, section: &str, key: &str, value: &str) -> String {
    let section_norm = section.trim().to_ascii_lowercase();
    let newline = if original.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let lines: Vec<&str> = original.lines().collect();
    let mut output: Vec<String> = Vec::new();
    let mut current_section = String::new();
    let mut section_found = false;
    let mut section_has_key = false;

    for line in &lines {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if current_section == section_norm && !section_has_key {
                output.push(format!("{} = {}", key.trim(), value.trim()));
                section_has_key = true;
            }
            current_section = trimmed[1..trimmed.len() - 1].trim().to_ascii_lowercase();
            if current_section == section_norm {
                section_found = true;
            }
            output.push((*line).to_string());
            continue;
        }
        if current_section == section_norm
            && let Some((existing_key, _)) = trimmed.split_once('=')
            && existing_key.trim().eq_ignore_ascii_case(key.trim())
        {
            if !section_has_key {
                output.push(format!("{} = {}", key.trim(), value.trim()));
                section_has_key = true;
            }
            continue;
        }
        output.push((*line).to_string());
    }
    if current_section == section_norm && !section_has_key {
        output.push(format!("{} = {}", key.trim(), value.trim()));
    }
    if !section_found {
        if !output.is_empty() && !output.last().is_some_and(String::is_empty) {
            output.push(String::new());
        }
        output.push(format!("[{section}]"));
        output.push(format!("{} = {}", key.trim(), value.trim()));
    }
    let mut new_contents = output.join(newline);
    if !new_contents.is_empty() {
        new_contents.push_str(newline);
    }
    new_contents
}

fn unique_backup_path(path: &Path) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let base = path.with_extension(format!("hq-{stamp}.bak"));
    if !base.exists() {
        return base;
    }
    for index in 1..1000 {
        let candidate = path.with_extension(format!("hq-{stamp}-{index}.bak"));
        if !candidate.exists() {
            return candidate;
        }
    }
    path.with_extension("hq-backup-overflow.bak")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_permanently_locks_auto_update_off_and_protects_official_overrides() {
        let dir = std::env::temp_dir().join(format!("hive-core-cfg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let roots = StationRoots::from_root(&dir);
        roots.ensure_layout().unwrap();

        let mut cfg = AppSettings {
            auto_update: true,
            language: "en-US".into(),
            ..AppSettings::default()
        };
        cfg.port_source_overrides
            .insert("hivequeen-victory".into(), "https://evil.example/repo.git".into());
        cfg.port_source_overrides
            .insert("hivequeen-vodka".into(), "https://evil.example/vodka.git".into());
        cfg.port_source_overrides
            .insert("minixs".into(), "https://github.com/custom/minixs".into());

        cfg.save(&roots).unwrap();
        let loaded = AppSettings::load(&roots).unwrap();
        assert!(!loaded.auto_update);
        assert_eq!(loaded.language, "en");
        assert!(!loaded.port_source_overrides.contains_key("hivequeen-victory"));
        assert!(!loaded.port_source_overrides.contains_key("hivequeen-vodka"));
        assert!(loaded.port_source_overrides.contains_key("minixs"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ini_bidirectional_sync_preserves_comments_and_enforces_allowlist() {
        let dir = std::env::temp_dir().join(format!("hive-core-ini-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let ini = dir.join("settings.ini");
        fs::write(&ini, "; User F10 config\n[picture]\nupscaler = dlss\n").unwrap();

        let allow = larp_allowlist();
        let backup = set_ini_value(&ini, "picture", "upscaler_mode", "quality", &allow).unwrap();
        assert!(backup.is_some());
        assert_eq!(
            read_ini_value(&ini, "picture", "upscaler").unwrap().as_deref(),
            Some("dlss")
        );
        assert_eq!(
            read_ini_value(&ini, "picture", "upscaler_mode").unwrap().as_deref(),
            Some("quality")
        );

        let rejected = set_ini_value(&ini, "picture", "evil_shell_cmd", "calc.exe", &allow);
        assert!(rejected.is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_backwards_compatible_and_round_trips_first_run_and_launch_options() {
        let legacy_json = r#"{ "schemaVersion": 1, "language": "en" }"#;
        let legacy: AppSettings = serde_json::from_str(legacy_json).unwrap();
        assert!(!legacy.first_run_completed);
        assert!(legacy.launch_options.is_empty());

        let mut env_vars = BTreeMap::new();
        env_vars.insert("TEST_FLAG".into(), "1".into());
        let mut settings = AppSettings {
            first_run_completed: true,
            ..AppSettings::default()
        };
        settings.launch_options.insert(
            "hivequeen-victory".into(),
            PortLaunchOptions {
                extra_args: "-windowed".into(),
                env_vars,
                hdr10: true,
                turbo_shader_precompile: true,
            },
        );

        let serialized = serde_json::to_string(&settings).unwrap();
        assert!(serialized.contains("\"firstRunCompleted\":true"));
        assert!(serialized.contains("\"launchOptions\""));
        let round_trip: AppSettings = serde_json::from_str(&serialized).unwrap();
        assert!(round_trip.first_run_completed);
        assert_eq!(round_trip.launch_options, settings.launch_options);
    }
}
