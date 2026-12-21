use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Windows limit for a single environment variable value (in UTF-16 code units / chars).
pub const MAX_ENV_VALUE_LENGTH: usize = 32_767;

/// Maximum allowed length for a single environment variable name.
pub const MAX_ENV_NAME_LENGTH: usize = 1_024;

/// Per-port launch customization persisted in `AppSettings`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PortLaunchOptions {
    pub extra_args: String,
    pub env_vars: BTreeMap<String, String>,
    pub hdr10: bool,
    pub turbo_shader_precompile: bool,
}

impl PortLaunchOptions {
    /// Returns true when no launch customization is active.
    pub fn is_empty(&self) -> bool {
        self.extra_args.trim().is_empty()
            && self.env_vars.is_empty()
            && !self.hdr10
            && !self.turbo_shader_precompile
    }
}

/// Windows rule for an environment variable name:
/// non-empty, <= 1024 chars, no leading/trailing whitespace, no `=`, no NUL character.
pub fn is_valid_env_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_ENV_NAME_LENGTH
        && name.trim() == name
        && !name.contains(['=', '\0'])
}

/// Returns an error description if an environment variable value cannot be passed to a process.
pub fn check_env_value(value: &str) -> Option<String> {
    if value.chars().count() > MAX_ENV_VALUE_LENGTH {
        return Some(format!(
            "Value exceeds Windows limit ({MAX_ENV_VALUE_LENGTH} chars)."
        ));
    }
    if value.contains('\0') {
        return Some("Null characters are not allowed.".into());
    }
    None
}

/// Combines a runner's base launch arguments with user-supplied `extra_args`.
pub fn compose_args(launch_args: &str, options: Option<&PortLaunchOptions>) -> String {
    let extra = options.map(|o| o.extra_args.trim()).unwrap_or("");
    if extra.is_empty() {
        return launch_args.to_string();
    }
    if launch_args.trim().is_empty() {
        extra.to_string()
    } else {
        format!("{} {extra}", launch_args.trim_end())
    }
}

/// Returns validated `(name, value)` environment entries from `options`,
/// silently dropping invalid names, NUL-containing values, or oversized values.
pub fn safe_env_entries(options: Option<&PortLaunchOptions>) -> Vec<(String, String)> {
    let Some(opts) = options else {
        return Vec::new();
    };
    let mut entries = Vec::with_capacity(opts.env_vars.len());
    for (name, value) in &opts.env_vars {
        if !is_valid_env_name(name) {
            continue;
        }
        if check_env_value(value).is_some() {
            continue;
        }
        entries.push((name.clone(), value.clone()));
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_env_names_matching_windows_rules() {
        assert!(is_valid_env_name("MY_FLAG"));
        assert!(is_valid_env_name("ProgramFiles(x86)"));
        assert!(!is_valid_env_name(""));
        assert!(!is_valid_env_name(" LEADING"));
        assert!(!is_valid_env_name("TRAILING "));
        assert!(!is_valid_env_name("BAD=NAME"));
        assert!(!is_valid_env_name("BAD\0NAME"));
        assert!(!is_valid_env_name(&"A".repeat(MAX_ENV_NAME_LENGTH + 1)));
    }

    #[test]
    fn composes_launch_args_cleanly() {
        let opts = PortLaunchOptions {
            extra_args: "  -windowed -nosplash  ".into(),
            ..Default::default()
        };
        assert_eq!(compose_args("-dx12", None), "-dx12");
        assert_eq!(compose_args("-dx12  ", Some(&opts)), "-dx12 -windowed -nosplash");
        assert_eq!(compose_args("   ", Some(&opts)), "-windowed -nosplash");

        let empty_opts = PortLaunchOptions::default();
        assert_eq!(compose_args("-dx12", Some(&empty_opts)), "-dx12");
    }

    #[test]
    fn safe_env_entries_filters_invalid_names_and_values() {
        let mut env_vars = BTreeMap::new();
        env_vars.insert("GOOD_VAR".into(), "1".into());
        env_vars.insert("BAD=VAR".into(), "1".into());
        env_vars.insert(" SPACED".into(), "1".into());
        env_vars.insert("NULL_VAL".into(), "a\0b".into());
        env_vars.insert("HUGE_VAL".into(), "x".repeat(MAX_ENV_VALUE_LENGTH + 1));

        let opts = PortLaunchOptions {
            env_vars,
            ..Default::default()
        };
        let entries = safe_env_entries(Some(&opts));
        assert_eq!(entries, vec![("GOOD_VAR".to_string(), "1".to_string())]);
    }
}
