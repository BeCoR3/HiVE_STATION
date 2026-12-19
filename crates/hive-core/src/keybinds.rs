use crate::paths::path_has_link_component;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

const MAX_KEYBINDS_FILE_BYTES: u64 = 256 * 1024;

/// A single keybinding display row for the UI Controls & Keybinds panel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeybindRow {
    pub action: String,
    pub keys: Vec<String>,
}

/// Loads keybindings from `settings_dir/controls.ini` (falling back to `bindings.ini`
/// if present, or to the documented in-game defaults if neither file exists yet).
pub fn load_keybinds(settings_dir: &Path) -> Result<Vec<KeybindRow>, String> {
    let controls_path = settings_dir.join("controls.ini");
    let bindings_path = settings_dir.join("bindings.ini");

    let target = if controls_path.is_file() {
        controls_path
    } else if bindings_path.is_file() {
        bindings_path
    } else {
        return Ok(default_keybinds());
    };

    if path_has_link_component(&target).map_err(|e| format!("Path check failed: {e}"))? {
        return Err("Refusing to read keybinds through a symlink or reparse point.".into());
    }

    let meta = fs::metadata(&target).map_err(|e| format!("Could not stat keybinds file: {e}"))?;
    if meta.len() > MAX_KEYBINDS_FILE_BYTES {
        return Err("Keybinds file exceeds maximum safe size (256 KB).".into());
    }

    let content =
        fs::read_to_string(&target).map_err(|e| format!("Could not read keybinds file: {e}"))?;
    let rows = parse_controls_ini(&content);
    if rows.is_empty() {
        Ok(default_keybinds())
    } else {
        Ok(rows)
    }
}

/// Parses `key = value[, value2 ...]` lines from a `controls.ini` / `bindings.ini` string.
pub fn parse_controls_ini(contents: &str) -> Vec<KeybindRow> {
    let mut rows = Vec::new();
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            continue;
        }
        let Some((raw_action, raw_keys)) = line.split_once('=') else {
            continue;
        };
        let action = raw_action.trim();
        if action.is_empty() || action.len() > 120 {
            continue;
        }
        let keys: Vec<String> = raw_keys
            .split(',')
            .map(str::trim)
            .filter(|k| !k.is_empty() && k.len() <= 64)
            .map(ToOwned::to_owned)
            .collect();
        if keys.is_empty() {
            continue;
        }
        rows.push(KeybindRow {
            action: action.to_string(),
            keys,
        });
    }
    rows
}

/// Default in-game keybindings shown when a port has not written `controls.ini` yet.
pub fn default_keybinds() -> Vec<KeybindRow> {
    vec![
        KeybindRow {
            action: "Toggle FPS & VRAM Panel".into(),
            keys: vec!["F9".into()],
        },
        KeybindRow {
            action: "Open In-Game Graphics Menu".into(),
            keys: vec!["F10".into()],
        },
        KeybindRow {
            action: "Toggle Borderless / Fullscreen".into(),
            keys: vec!["Alt + Enter".into()],
        },
        KeybindRow {
            action: "In-Game Settings & Key Bindings".into(),
            keys: vec!["F1".into()],
        },
        KeybindRow {
            action: "Toggle FPS Advisor".into(),
            keys: vec!["F2".into()],
        },
        KeybindRow {
            action: "Toggle Stats Panel".into(),
            keys: vec!["F3".into()],
        },
        KeybindRow {
            action: "Move (Up / Down / Left / Right)".into(),
            keys: vec!["W".into(), "S".into(), "A".into(), "D".into()],
        },
        KeybindRow {
            action: "Right Trigger (RT) / Left Trigger (LT)".into(),
            keys: vec!["Mouse1".into(), "Mouse2".into()],
        },
        KeybindRow {
            action: "Gamepad A".into(),
            keys: vec!["Shift".into(), "Enter".into()],
        },
        KeybindRow {
            action: "Gamepad B".into(),
            keys: vec!["R".into(), "Backspace".into()],
        },
        KeybindRow {
            action: "Gamepad X".into(),
            keys: vec!["Space".into()],
        },
        KeybindRow {
            action: "Gamepad Y".into(),
            keys: vec!["F".into()],
        },
        KeybindRow {
            action: "Left Bumper (LB) / Right Bumper (RB)".into(),
            keys: vec!["Tab".into(), "Q".into()],
        },
        KeybindRow {
            action: "Left Stick (LS) / Right Stick (RS)".into(),
            keys: vec!["Ctrl".into(), "Mouse3".into()],
        },
        KeybindRow {
            action: "Menu / View".into(),
            keys: vec!["Esc".into(), "V".into()],
        },
        KeybindRow {
            action: "D-pad (Up / Down / Left / Right)".into(),
            keys: vec!["Up".into(), "Down".into(), "Left".into(), "Right".into()],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_controls_ini_ignoring_comments_and_sections() {
        let sample = "\
; In-game bindings
# Comment line
[controls]
move = W, S, A, D
jump = Space
empty_key =
overlay = F10
";
        let rows = parse_controls_ini(sample);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].action, "move");
        assert_eq!(rows[0].keys, vec!["W", "S", "A", "D"]);
        assert_eq!(rows[1].action, "jump");
        assert_eq!(rows[1].keys, vec!["Space"]);
        assert_eq!(rows[2].action, "overlay");
        assert_eq!(rows[2].keys, vec!["F10"]);
    }

    #[test]
    fn load_keybinds_reads_controls_ini_and_falls_back_when_missing() {
        let dir = std::env::temp_dir().join(format!("hive-core-keybinds-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let fallback = load_keybinds(&dir).unwrap();
        assert!(!fallback.is_empty());

        fs::write(dir.join("controls.ini"), "graphics_menu = F10\n").unwrap();
        let parsed = load_keybinds(&dir).unwrap();
        assert_eq!(
            parsed,
            vec![KeybindRow {
                action: "graphics_menu".into(),
                keys: vec!["F10".into()],
            }]
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
