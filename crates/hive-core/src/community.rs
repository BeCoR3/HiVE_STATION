use crate::ports::is_permanently_quarantined;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

pub const FPS_WEIGHT: f64 = 0.30;
pub const STABILITY_WEIGHT: f64 = 0.30;
pub const VISUAL_WEIGHT: f64 = 0.25;
pub const INPUT_WEIGHT: f64 = 0.15;
pub const BAYES_PRIOR_COUNT: f64 = 3.0;
pub const BAYES_PRIOR_SCORE: f64 = 3.80;

const MAX_COMMUNITY_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rating {
    pub fps: u8,
    pub stability: u8,
    pub visual: u8,
    pub input: u8,
}

impl Rating {
    pub fn is_complete(self) -> bool {
        [self.fps, self.stability, self.visual, self.input]
            .into_iter()
            .all(|value| (1..=5).contains(&value))
    }

    pub fn weighted_score(self) -> Option<f64> {
        self.is_complete().then(|| {
            FPS_WEIGHT * f64::from(self.fps)
                + STABILITY_WEIGHT * f64::from(self.stability)
                + VISUAL_WEIGHT * f64::from(self.visual)
                + INPUT_WEIGHT * f64::from(self.input)
        })
    }
}

pub fn bayesian_score(votes: u64, average: f64) -> Option<f64> {
    if votes == 0 || !average.is_finite() || !(1.0..=5.0).contains(&average) {
        return None;
    }
    let v = votes as f64;
    Some((v * average + BAYES_PRIOR_COUNT * BAYES_PRIOR_SCORE) / (v + BAYES_PRIOR_COUNT))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HardwareRig {
    pub cpu: String,
    pub gpu: String,
    pub gpu_vendor: String,
    pub vram_gb: u32,
    pub ram_gb: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HardwarePreset {
    pub id: String,
    pub port_slug: String,
    pub port_display_name: String,
    pub title: String,
    pub cpu_model: String,
    pub gpu_model: String,
    pub gpu_vendor: String,
    pub vram_gb: u32,
    pub ram_gb: u32,
    pub console_mode: String,
    pub resolution: String,
    pub fps_native: u32,
    pub fps_upscaled: u32,
    pub upscaler_summary: String,
    pub star_score: f64,
    pub vote_count: u64,
    pub used_count: u64,
    pub creator_mode: String,
    pub creator_handle: String,
    pub notes: String,
    pub is_verified_baseline: bool,
    pub updated_at_utc: String,
    pub ini_settings: BTreeMap<String, String>,
}

impl HardwarePreset {
    pub fn rig(&self) -> HardwareRig {
        HardwareRig {
            cpu: self.cpu_model.clone(),
            gpu: self.gpu_model.clone(),
            gpu_vendor: self.gpu_vendor.clone(),
            vram_gb: self.vram_gb,
            ram_gb: self.ram_gb,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CommunityRatingSummary {
    pub port_slug: String,
    pub vote_count: u64,
    pub avg_fps: f64,
    pub avg_stability: f64,
    pub avg_visual: f64,
    pub avg_input: f64,
    pub raw_average: f64,
    pub bayesian_score: f64,
    pub has_user_local_vote: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CommunitySnapshot {
    pub schema_version: u32,
    pub updated_at_utc: String,
    pub ratings: Vec<CommunityRatingSummary>,
    pub presets: Vec<HardwarePreset>,
}

fn clean_remote_text(value: &str, max_chars: usize) -> String {
    value
        .chars()
        .filter(|character| !character.is_control() && !matches!(character, '<' | '>'))
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_string()
}

fn valid_slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn valid_average(value: f64) -> bool {
    value.is_finite() && (0.0..=5.0).contains(&value)
}

/// Validates and bounds community snapshot entries, rejecting quarantined builds and
/// filtering `ini_settings` strictly against the allowlist.
pub fn sanitize_snapshot(
    mut snapshot: CommunitySnapshot,
    allowlist: &HashSet<String>,
) -> Result<CommunitySnapshot, String> {
    if snapshot.schema_version != 1 {
        return Err("Unsupported community data schema.".into());
    }
    if snapshot.ratings.len() > 2_000 || snapshot.presets.len() > 2_000 {
        return Err("Community data contains too many entries.".into());
    }
    snapshot.updated_at_utc = clean_remote_text(&snapshot.updated_at_utc, 40);
    snapshot.ratings.retain_mut(|rating| {
        if !valid_slug(&rating.port_slug)
            || is_permanently_quarantined(&rating.port_slug)
            || rating.vote_count > 10_000_000
            || !valid_average(rating.avg_fps)
            || !valid_average(rating.avg_stability)
            || !valid_average(rating.avg_visual)
            || !valid_average(rating.avg_input)
            || !valid_average(rating.raw_average)
        {
            return false;
        }
        rating.port_slug = rating.port_slug.to_ascii_lowercase();
        rating.bayesian_score = if rating.vote_count == 0 {
            0.0
        } else {
            bayesian_score(rating.vote_count, rating.raw_average).unwrap_or_default()
        };
        true
    });
    snapshot.presets.retain_mut(|preset| {
        if !valid_slug(&preset.port_slug)
            || is_permanently_quarantined(&preset.port_slug)
            || preset.vram_gb > 128
            || preset.ram_gb > 512
            || preset.fps_native > 500
            || preset.fps_upscaled > 500
            || !valid_average(preset.star_score)
            || !matches!(preset.console_mode.as_str(), "series-x" | "series-s")
            || !matches!(
                preset.resolution.as_str(),
                "3840x2160" | "2560x1440" | "1920x1080" | "1664x936" | "1280x720"
            )
        {
            return false;
        }
        preset.id = clean_remote_text(&preset.id, 48);
        preset.port_slug = preset.port_slug.to_ascii_lowercase();
        preset.port_display_name = clean_remote_text(&preset.port_display_name, 48);
        preset.title = clean_remote_text(&preset.title, 80);
        preset.cpu_model = clean_remote_text(&preset.cpu_model, 64);
        preset.gpu_model = clean_remote_text(&preset.gpu_model, 64);
        preset.gpu_vendor = clean_remote_text(&preset.gpu_vendor, 16);
        preset.upscaler_summary = clean_remote_text(&preset.upscaler_summary, 64);
        preset.creator_mode = clean_remote_text(&preset.creator_mode, 16);
        preset.creator_handle = clean_remote_text(&preset.creator_handle, 32);
        preset.notes = clean_remote_text(&preset.notes, 240);
        preset.updated_at_utc = clean_remote_text(&preset.updated_at_utc, 40);
        preset.ini_settings.retain(|_, value| {
            value.len() <= 64
                && !value.contains(['\r', '\n', '\0', '=', '[', ']', ';', '#', '<', '>'])
                && !value.contains("${")
                && !value.contains("%TEMP%")
                && !value.contains("http://")
                && !value.contains("https://")
        });
        preset.ini_settings = sanitize_ini(&preset.ini_settings, allowlist);
        true
    });
    Ok(snapshot)
}

pub fn load_cached_snapshot(
    cache_path: &Path,
    allowlist: &HashSet<String>,
) -> Result<Option<CommunitySnapshot>, String> {
    let bytes = match fs::read(cache_path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Could not read community cache: {error}")),
    };
    if bytes.len() as u64 > MAX_COMMUNITY_BYTES {
        return Err("Community cache exceeds the 2 MB limit.".into());
    }
    let snapshot: CommunitySnapshot = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Community cache is not valid JSON: {error}"))?;
    sanitize_snapshot(snapshot, allowlist).map(Some)
}

pub fn sanitize_ini(
    raw: &BTreeMap<String, String>,
    allowlist: &HashSet<String>,
) -> BTreeMap<String, String> {
    raw.iter()
        .filter_map(|(key, value)| {
            let normalized = key.trim().to_ascii_lowercase();
            let safe_key = !normalized.is_empty()
                && normalized
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
            let safe_value = value.len() <= 256
                && !value.contains(['\r', '\n', '\0'])
                && !value.contains("${")
                && !value.contains("%TEMP%");
            (safe_key && safe_value && allowlist.contains(&normalized))
                .then(|| (normalized, value.trim().to_string()))
        })
        .collect()
}

pub fn preset_match_score(user: &HardwareRig, preset: &HardwareRig) -> u8 {
    let mut score = 0_u32;
    let mut possible = 0_u32;
    score += compare_text(&user.gpu_vendor, &preset.gpu_vendor, 15, &mut possible);
    score += compare_text(&user.gpu, &preset.gpu, 30, &mut possible);
    score += compare_text(&user.cpu, &preset.cpu, 20, &mut possible);
    score += compare_memory(user.vram_gb, preset.vram_gb, 20, &mut possible);
    score += compare_memory(user.ram_gb, preset.ram_gb, 15, &mut possible);
    (score * 100)
        .checked_div(possible)
        .map_or(0, |value| value.min(100) as u8)
}

fn compare_text(user: &str, preset: &str, weight: u32, possible: &mut u32) -> u32 {
    if user.trim().is_empty() || preset.trim().is_empty() {
        return 0;
    }
    *possible += weight;
    let a = normalize_words(user);
    let b = normalize_words(preset);
    if a == b || a.contains(&b) || b.contains(&a) {
        weight
    } else if a
        .split_whitespace()
        .any(|token| b.contains(token) && token.len() > 2)
    {
        weight / 2
    } else {
        0
    }
}

fn compare_memory(user: u32, preset: u32, weight: u32, possible: &mut u32) -> u32 {
    if user == 0 || preset == 0 {
        return 0;
    }
    *possible += weight;
    if user >= preset {
        weight
    } else if user.saturating_mul(4) >= preset.saturating_mul(3) {
        weight * 3 / 4
    } else if user.saturating_mul(2) >= preset {
        weight / 2
    } else {
        0
    }
}

fn normalize_words(value: &str) -> String {
    value
        .to_ascii_lowercase()
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || character.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_snapshot_allows_unblocked_vodka_and_strips_unknown_ini_keys() {
        let mut ini = BTreeMap::new();
        ini.insert("upscaler".into(), "dlss".into());
        ini.insert("evil_key".into(), "cmd.exe".into());

        let snapshot = CommunitySnapshot {
            schema_version: 1,
            updated_at_utc: "2026-12-17T00:00:00Z".into(),
            ratings: vec![
                CommunityRatingSummary {
                    port_slug: "vodka".into(),
                    vote_count: 50,
                    avg_fps: 5.0,
                    avg_stability: 5.0,
                    avg_visual: 5.0,
                    avg_input: 5.0,
                    raw_average: 5.0,
                    ..Default::default()
                },
                CommunityRatingSummary {
                    port_slug: "../evil".into(),
                    vote_count: 5,
                    avg_fps: 1.0,
                    avg_stability: 1.0,
                    avg_visual: 1.0,
                    avg_input: 1.0,
                    raw_average: 1.0,
                    ..Default::default()
                },
                CommunityRatingSummary {
                    port_slug: "hivequeen-victory".into(),
                    vote_count: 10,
                    avg_fps: 4.8,
                    avg_stability: 4.9,
                    avg_visual: 4.7,
                    avg_input: 4.8,
                    raw_average: 4.8,
                    ..Default::default()
                },
            ],
            presets: vec![HardwarePreset {
                id: "p1".into(),
                port_slug: "hivequeen-victory".into(),
                console_mode: "series-x".into(),
                resolution: "1920x1080".into(),
                star_score: 4.9,
                ini_settings: ini,
                ..Default::default()
            }],
        };

        let clean = sanitize_snapshot(snapshot, &crate::config::larp_allowlist()).unwrap();
        assert_eq!(clean.ratings.len(), 2);
        assert_eq!(clean.ratings[0].port_slug, "vodka");
        assert_eq!(clean.ratings[1].port_slug, "hivequeen-victory");
        assert_eq!(clean.presets[0].ini_settings.len(), 1);
        assert!(clean.presets[0].ini_settings.contains_key("upscaler"));
    }
}
