use crate::paths::{StationRoots, is_reparse_point, sanitize_slug};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub const HIVE_VICTORY_SLUG: &str = "hivequeen-victory";
pub const HIVE_VICTORY_GIT_URL: &str = "https://codeberg.org/HiveQueen27/HiVE_EDITION.git";

pub const HIVE_VODKA_SLUG: &str = "hivequeen-vodka";
pub const HIVE_VODKA_GIT_URL: &str = "https://codeberg.org/HiveQueen27/Vodka_HiVE_EDITION.git";

pub const HIVE_CNF_SLUG: &str = "hivequeen-larp";
pub const HIVE_CNF_GIT_URL: &str = "https://codeberg.org/HiveQueen27/HiVE_CNF_CLEAN.git";

pub const PORTWATCH_DATA_URL: &str = "https://portwatch-vi.xyz/data/community.json";
pub const OFFLINE_SNAPSHOT_DATE: &str = "2026-12-17T16:22:26Z";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PortTier {
    /// Exclusive tier shared ONLY by official HiVE EDITION builds (#1 & #2).
    Hive,
    /// PortWatch #1 (unique — no two PortWatch builds share an Elo).
    Emerald,
    /// PortWatch #2
    Platinum,
    /// PortWatch #3
    Gold,
    /// PortWatch #4
    Silver,
    /// PortWatch #5
    Bronze,
    /// PortWatch #6 and beyond: clean numbered row only (no Elo plate).
    Unranked,
    /// Blocked due to security breaches (VODKA).
    Quarantined,
}

impl PortTier {
    /// Assigns the 5 unique competitive Elos strictly to PortWatch ranks 1..=5.
    /// Ranks 6+ receive `Unranked` (plain numbered panel).
    pub fn from_portwatch_rank(rank: u32) -> Self {
        match rank {
            1 => Self::Emerald,
            2 => Self::Platinum,
            3 => Self::Gold,
            4 => Self::Silver,
            5 => Self::Bronze,
            _ => Self::Unranked,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PortMetrics {
    pub progress_rt_off: Option<f64>,
    pub progress_rt_on: Option<f64>,
    pub fps_rt_off: Option<f64>,
    pub fps_rt_on: Option<f64>,
    pub fps_nvidia: Option<f64>,
    pub fps_amd: Option<f64>,
    pub testers: Option<u32>,
    pub works_percent: Option<u32>,
    pub crashes_per_hour: Option<f64>,
    pub vram_gb: Option<f64>,
    pub ram_gb: Option<f64>,
    pub render_scale_percent: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortEntry {
    /// For official HiVE builds: 1..=2. For PortWatch catalog: 1..=N. For quarantined: 99.
    pub rank: u32,
    pub name: String,
    pub slug: String,
    pub tier: PortTier,
    pub git_url: String,
    pub supports_nvidia: bool,
    pub supports_amd: bool,
    /// Official team-hardened editions live in their own dedicated section and lock their Git URL.
    pub official_locked: bool,
    pub quarantined: bool,
    pub quarantine_reason_pt: Option<String>,
    pub quarantine_reason_en: Option<String>,
    pub summary_pt: String,
    pub summary_en: String,
    #[serde(default)]
    pub metrics: PortMetrics,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortCatalogSnapshot {
    pub updated_at_utc: String,
    pub source_label: String,
    pub ports: Vec<PortEntry>,
}

impl PortEntry {
    pub fn quarantine_reason(&self, english: bool) -> Option<&str> {
        if english {
            self.quarantine_reason_en.as_deref()
        } else {
            self.quarantine_reason_pt.as_deref()
        }
    }
}

pub fn is_permanently_quarantined(slug: &str) -> bool {
    let _ = slug;
    false
}

pub fn quarantine_reason_for(slug: &str, english: bool) -> Option<&'static str> {
    if !is_permanently_quarantined(slug) {
        return None;
    }
    if english {
        Some("BLOCKED UNDER SECURITY REVIEW — Use HiVE EDITION instead.")
    } else {
        Some("BLOQUEADO SOB REVISÃO DE SEGURANÇA — Use uma build oficial HiVE EDITION.")
    }
}

/// Normalizes a port slug while strictly preserving isolation between official HiVE builds
/// (`hivequeen-victory`, `hivequeen-vodka`, `hivequeen-larp`) and upstream ports
/// (`victory-bogdy`, `vodka`, `larp-original`).
pub fn normalize_slug(value: &str) -> Option<String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "hivequeen-victory" | "hivequeen_victory" | "hive-edition" | "hive_edition" => {
            Some(HIVE_VICTORY_SLUG.into())
        }
        "hivequeen-vodka"
        | "hivequeen_vodka"
        | "hive-vodka"
        | "hive_vodka"
        | "vodka-hive-edition"
        | "vodka_hive_edition" => Some(HIVE_VODKA_SLUG.into()),
        "hivequeen-larp" | "hivequeen_larp" | "hive-cnf" | "hive_cnf" | "hive-cnf-clean" => {
            Some(HIVE_CNF_SLUG.into())
        }
        "skuza-vodka" => Some("vodka".into()),
        "cnf" => Some("larp-original".into()),
        other => sanitize_slug(other),
    }
}

/// Official HiVE EDITION hardened builds — kept strictly separate from unedited PortWatch builds.
pub fn official_hive_builds() -> Vec<PortEntry> {
    vec![
        PortEntry {
            rank: 1,
            name: "HiVE EDITION — Bogdy V2.5.0".into(),
            slug: HIVE_VICTORY_SLUG.into(),
            tier: PortTier::Hive,
            git_url: HIVE_VICTORY_GIT_URL.into(),
            supports_nvidia: true,
            supports_amd: true,
            official_locked: true,
            quarantined: false,
            quarantine_reason_pt: None,
            quarantine_reason_en: None,
            summary_pt: "Edição blindada oficial #1 (Codeberg · 0 brechas · W^X · System32 Lock · sem UAC/pwsh)".into(),
            summary_en: "Official hardened edition #1 (Codeberg · 0 breaches · W^X · System32 Lock · no UAC/pwsh)".into(),
            metrics: PortMetrics {
                progress_rt_off: Some(93.1),
                progress_rt_on: Some(92.5),
                fps_rt_off: Some(29.4),
                fps_rt_on: Some(28.5),
                fps_nvidia: Some(29.8),
                fps_amd: Some(28.9),
                testers: None,
                works_percent: Some(96),
                crashes_per_hour: Some(0.25),
                vram_gb: Some(10.0),
                ram_gb: Some(12.0),
                render_scale_percent: Some(86),
            },
        },
        PortEntry {
            rank: 2,
            name: "HiVE EDITION — Vodka V0.8.1".into(),
            slug: HIVE_VODKA_SLUG.into(),
            tier: PortTier::Hive,
            git_url: HIVE_VODKA_GIT_URL.into(),
            supports_nvidia: true,
            supports_amd: true,
            official_locked: true,
            quarantined: false,
            quarantine_reason_pt: None,
            quarantine_reason_en: None,
            summary_pt: "Edição blindada oficial #2 (Codeberg · 0 brechas · RTX 50 Blackwell · Multi-GPU · sem updater/pwsh)".into(),
            summary_en: "Official hardened edition #2 (Codeberg · 0 breaches · RTX 50 Blackwell · Multi-GPU · no updater/pwsh)".into(),
            metrics: PortMetrics {
                progress_rt_off: Some(92.8),
                progress_rt_on: Some(92.5),
                fps_rt_off: Some(30.2),
                fps_rt_on: Some(28.9),
                fps_nvidia: Some(30.4),
                fps_amd: Some(28.6),
                testers: None,
                works_percent: Some(97),
                crashes_per_hour: Some(0.21),
                vram_gb: Some(10.0),
                ram_gb: Some(12.0),
                render_scale_percent: Some(86),
            },
        },
        PortEntry {
            rank: 3,
            name: "HiVE EDITION — CNF".into(),
            slug: HIVE_CNF_SLUG.into(),
            tier: PortTier::Hive,
            git_url: HIVE_CNF_GIT_URL.into(),
            supports_nvidia: true,
            supports_amd: true,
            official_locked: true,
            quarantined: false,
            quarantine_reason_pt: None,
            quarantine_reason_en: None,
            summary_pt: "Edição blindada oficial #3 CNF/Larp (Codeberg · 0 brechas · isolada do upstream)".into(),
            summary_en: "Official hardened edition #3 CNF/Larp (Codeberg · 0 breaches · isolated from upstream)".into(),
            metrics: PortMetrics {
                progress_rt_off: Some(86.4),
                progress_rt_on: Some(86.4),
                fps_rt_off: Some(23.6),
                fps_rt_on: Some(23.2),
                fps_nvidia: Some(21.9),
                fps_amd: Some(24.2),
                testers: None,
                works_percent: Some(96),
                crashes_per_hour: Some(0.37),
                vram_gb: Some(12.0),
                ram_gb: Some(11.0),
                render_scale_percent: Some(86),
            },
        },
    ]
}

pub fn offline_snapshot() -> Vec<PortEntry> {
    let mut list = official_hive_builds();
    list.extend([
        portwatch_entry(
            1,
            "victory-bogdy (Upstream)",
            "victory-bogdy",
            "https://github.com/ByBogdy/victory-bogdy",
            true,
            true,
            "Upstream não blindado (prefira HiVE EDITION — Bogdy V2.5.0).",
            "Unhardened upstream (prefer HiVE EDITION — Bogdy V2.5.0).",
            PortMetrics {
                progress_rt_off: Some(92.5),
                progress_rt_on: Some(92.5),
                fps_rt_off: None,
                fps_rt_on: Some(28.5),
                fps_nvidia: Some(28.5),
                fps_amd: None,
                testers: Some(127),
                works_percent: Some(96),
                crashes_per_hour: Some(0.57),
                vram_gb: Some(12.0),
                ram_gb: Some(11.0),
                render_scale_percent: Some(88),
            },
        ),
        portwatch_entry(
            2,
            "vodka (Upstream)",
            "vodka",
            "https://github.com/skuza-oss/vodka",
            true,
            true,
            "Upstream não blindado (prefira HiVE EDITION — Vodka V0.8.1 no topo).",
            "Unhardened upstream (prefer HiVE EDITION — Vodka V0.8.1 at the top).",
            PortMetrics {
                progress_rt_off: Some(92.5),
                progress_rt_on: Some(92.5),
                fps_rt_off: None,
                fps_rt_on: Some(28.9),
                fps_nvidia: Some(28.9),
                fps_amd: None,
                testers: Some(642),
                works_percent: Some(96),
                crashes_per_hour: Some(0.24),
                vram_gb: Some(11.0),
                ram_gb: Some(12.0),
                render_scale_percent: Some(86),
            },
        ),
        portwatch_entry(
            3,
            "vodka-rdna",
            "vodka-rdna",
            "https://github.com/VGLALALA/vodka-rdna",
            true,
            true,
            "Fork comunitário focado em AMD RDNA (audite sempre antes de compilar).",
            "Community AMD RDNA fork (always audit before compiling).",
            PortMetrics {
                progress_rt_off: Some(91.7),
                progress_rt_on: Some(91.7),
                fps_rt_off: None,
                fps_rt_on: Some(30.1),
                fps_nvidia: None,
                fps_amd: Some(30.1),
                testers: Some(84),
                works_percent: Some(93),
                crashes_per_hour: Some(0.32),
                vram_gb: Some(12.0),
                ram_gb: Some(11.0),
                render_scale_percent: Some(88),
            },
        ),
        portwatch_entry(
            4,
            "DarlingLucia",
            "darlinglucia",
            "https://github.com/Praisser/DarlingLucia",
            true,
            true,
            "Port ativo no PortWatch VI (89.8% progresso · 26.6 FPS).",
            "Active PortWatch VI port (89.8% progress · 26.6 FPS).",
            PortMetrics {
                progress_rt_off: Some(89.8),
                progress_rt_on: Some(89.8),
                fps_rt_off: None,
                fps_rt_on: Some(26.6),
                fps_nvidia: Some(26.8),
                fps_amd: Some(27.7),
                testers: Some(34),
                works_percent: Some(93),
                crashes_per_hour: Some(0.21),
                vram_gb: Some(12.5),
                ram_gb: Some(9.0),
                render_scale_percent: Some(88),
            },
        ),
        portwatch_entry(
            5,
            "larp-amd",
            "larp-amd",
            "https://github.com/iceboerg00/larp-amd",
            true,
            true,
            "Fork LarpCity otimizado para AMD (89.1% · 409 testadores).",
            "AMD-tuned LarpCity fork (89.1% · 409 testers).",
            PortMetrics {
                progress_rt_off: Some(89.1),
                progress_rt_on: Some(89.1),
                fps_rt_off: None,
                fps_rt_on: Some(26.1),
                fps_nvidia: Some(25.4),
                fps_amd: Some(26.4),
                testers: Some(409),
                works_percent: Some(98),
                crashes_per_hour: Some(0.18),
                vram_gb: Some(11.0),
                ram_gb: Some(12.0),
                render_scale_percent: Some(86),
            },
        ),
        portwatch_entry(
            6,
            "clancy-larp",
            "clancy-larp",
            "https://github.com/ka1qux/clancy-larp",
            true,
            true,
            "Fork Larp ativo no PortWatch VI (88.6% · 0.14 crashes/h).",
            "Active Larp fork on PortWatch VI (88.6% · 0.14 crashes/h).",
            PortMetrics {
                progress_rt_off: Some(88.6),
                progress_rt_on: Some(88.6),
                fps_rt_off: None,
                fps_rt_on: Some(22.3),
                fps_nvidia: Some(22.3),
                fps_amd: None,
                testers: Some(38),
                works_percent: Some(91),
                crashes_per_hour: Some(0.14),
                vram_gb: Some(12.0),
                ram_gb: Some(11.0),
                render_scale_percent: Some(86),
            },
        ),
        portwatch_entry(
            7,
            "ReVive",
            "victoryx",
            "https://github.com/VictoryX-dev/Revive",
            true,
            true,
            "Port ativo ReVive (VictoryX) no PortWatch VI (87.5% · 25.6 FPS).",
            "Active ReVive (VictoryX) port on PortWatch VI (87.5% · 25.6 FPS).",
            PortMetrics {
                progress_rt_off: Some(87.5),
                progress_rt_on: Some(87.5),
                fps_rt_off: None,
                fps_rt_on: Some(25.6),
                fps_nvidia: Some(25.6),
                fps_amd: None,
                testers: Some(40),
                works_percent: Some(94),
                crashes_per_hour: Some(0.59),
                vram_gb: Some(12.0),
                ram_gb: Some(12.0),
                render_scale_percent: Some(85),
            },
        ),
        portwatch_entry(
            8,
            "Gimmzy",
            "gimmzy",
            "https://portwatch-vi.xyz/",
            true,
            true,
            "Port ativo no PortWatch VI (87.1% · 60 testadores).",
            "Active PortWatch VI port (87.1% · 60 testers).",
            PortMetrics {
                progress_rt_off: Some(87.1),
                progress_rt_on: Some(87.1),
                fps_rt_off: None,
                fps_rt_on: Some(21.9),
                fps_nvidia: Some(21.9),
                fps_amd: None,
                testers: Some(60),
                works_percent: Some(93),
                crashes_per_hour: Some(0.24),
                vram_gb: Some(12.0),
                ram_gb: Some(12.0),
                render_scale_percent: Some(86),
            },
        ),
        portwatch_entry(
            9,
            "LarpCity",
            "larp-original",
            "https://github.com/larpcity/larp",
            true,
            true,
            "Upstream LarpCity (837 testadores · isolado da HiVE EDITION — CNF).",
            "Upstream LarpCity (837 testers · isolated from HiVE EDITION — CNF).",
            PortMetrics {
                progress_rt_off: Some(86.4),
                progress_rt_on: Some(86.4),
                fps_rt_off: None,
                fps_rt_on: Some(23.2),
                fps_nvidia: Some(21.9),
                fps_amd: Some(24.2),
                testers: Some(837),
                works_percent: Some(96),
                crashes_per_hour: Some(0.37),
                vram_gb: Some(12.0),
                ram_gb: Some(11.0),
                render_scale_percent: Some(86),
            },
        ),
        portwatch_entry(
            10,
            "Kelvaroq",
            "kelvaroq",
            "https://github.com/fablinoo/kelvaroq",
            true,
            true,
            "Port ativo Kelvaroq no PortWatch VI (85.4% · 52 testadores).",
            "Active Kelvaroq port on PortWatch VI (85.4% · 52 testers).",
            PortMetrics {
                progress_rt_off: Some(85.4),
                progress_rt_on: Some(85.4),
                fps_rt_off: None,
                fps_rt_on: Some(21.3),
                fps_nvidia: Some(21.3),
                fps_amd: None,
                testers: Some(52),
                works_percent: Some(95),
                crashes_per_hour: Some(0.28),
                vram_gb: Some(12.0),
                ram_gb: Some(12.0),
                render_scale_percent: Some(85),
            },
        ),
        portwatch_entry(
            11,
            "yotikz",
            "yotikz",
            "https://github.com/Kosko4578/yotikz",
            true,
            true,
            "Port ativo yotikz no PortWatch VI (84.9% · 39 testadores).",
            "Active yotikz port on PortWatch VI (84.9% · 39 testers).",
            PortMetrics {
                progress_rt_off: Some(84.9),
                progress_rt_on: Some(84.9),
                fps_rt_off: None,
                fps_rt_on: Some(22.7),
                fps_nvidia: Some(22.7),
                fps_amd: None,
                testers: Some(39),
                works_percent: Some(83),
                crashes_per_hour: Some(0.75),
                vram_gb: Some(12.0),
                ram_gb: Some(12.0),
                render_scale_percent: Some(85),
            },
        ),
        portwatch_entry(
            12,
            "kestrel-next",
            "kestrel-next",
            "https://github.com/niansi12580/kestrel-next",
            true,
            true,
            "Port em evolução ativa no PortWatch VI (41.0% · 28 testadores).",
            "Active port on PortWatch VI (41.0% · 28 testers).",
            PortMetrics {
                progress_rt_off: Some(41.0),
                progress_rt_on: Some(41.0),
                fps_rt_off: None,
                fps_rt_on: None,
                fps_nvidia: None,
                fps_amd: None,
                testers: Some(28),
                works_percent: Some(79),
                crashes_per_hour: Some(0.26),
                vram_gb: None,
                ram_gb: None,
                render_scale_percent: None,
            },
        ),
        portwatch_entry(
            13,
            "VIctory-xmem",
            "victory-xmem",
            "https://github.com/lobomfz/VIctory-xmem",
            true,
            true,
            "Fork VIctory xmem (121 testadores · 0.03 crashes/h).",
            "VIctory xmem fork (121 testers · 0.03 crashes/h).",
            PortMetrics {
                progress_rt_off: Some(30.0),
                progress_rt_on: Some(30.0),
                fps_rt_off: None,
                fps_rt_on: None,
                fps_nvidia: None,
                fps_amd: None,
                testers: Some(121),
                works_percent: Some(98),
                crashes_per_hour: Some(0.03),
                vram_gb: Some(12.0),
                ram_gb: Some(16.0),
                render_scale_percent: None,
            },
        ),
    ]);
    list
}

#[allow(clippy::too_many_arguments)]
fn portwatch_entry(
    rank: u32,
    name: &str,
    slug: &str,
    git_url: &str,
    nvidia: bool,
    amd: bool,
    summary_pt: &str,
    summary_en: &str,
    metrics: PortMetrics,
) -> PortEntry {
    PortEntry {
        rank,
        name: name.into(),
        slug: slug.into(),
        tier: PortTier::from_portwatch_rank(rank),
        git_url: git_url.into(),
        supports_nvidia: nvidia,
        supports_amd: amd,
        official_locked: false,
        quarantined: false,
        quarantine_reason_pt: None,
        quarantine_reason_en: None,
        summary_pt: summary_pt.into(),
        summary_en: summary_en.into(),
        metrics,
    }
}

/// Loads cached live PortWatch catalog if present in `%LOCALAPPDATA%\HiVE Station\config\portwatch-cache.json`,
/// always prepending the latest official `HiVE EDITION` builds at the top so new official editions
/// appear immediately even when an older PortWatch cache file exists on disk.
pub fn load_active_catalog(roots: &StationRoots) -> PortCatalogSnapshot {
    let cache = roots.config().join("portwatch-cache.json");
    if let Ok(bytes) = fs::read(&cache)
        && let Ok(parsed) = serde_json::from_slice::<PortCatalogSnapshot>(&bytes)
        && !parsed.ports.is_empty()
    {
        let mut merged = official_hive_builds();
        let community: Vec<PortEntry> = parsed
            .ports
            .into_iter()
            .filter(|p| {
                !p.official_locked
                    && !p.quarantined
                    && p.slug != HIVE_VICTORY_SLUG
                    && p.slug != HIVE_VODKA_SLUG
                    && p.slug != HIVE_CNF_SLUG
            })
            .enumerate()
            .map(|(idx, mut p)| {
                let rank = (idx + 1) as u32;
                p.rank = rank;
                p.tier = PortTier::from_portwatch_rank(rank);
                p
            })
            .collect();
        merged.extend(community);
        return PortCatalogSnapshot {
            updated_at_utc: parsed.updated_at_utc,
            source_label: parsed.source_label,
            ports: merged,
        };
    }
    PortCatalogSnapshot {
        updated_at_utc: OFFLINE_SNAPSHOT_DATE.into(),
        source_label: "Snapshot PortWatch 19/12".into(),
        ports: offline_snapshot(),
    }
}

/// Parses live `https://portwatch-vi.xyz/data/community.json` (new `builds` map schema):
/// 1) Official HiVE EDITION builds (`Hive` tier, strictly separated: Bogdy #1, Vodka #2, CNF #3)
/// 2) Live PortWatch VI active builds sorted by score & testers (1..=5 unique Elos: Emerald,
///    Platinum, Gold, Silver, Bronze; 6+ `Unranked`)
pub fn parse_portwatch_community_json(json_bytes: &[u8]) -> Result<PortCatalogSnapshot, String> {
    let root: Value = serde_json::from_slice(json_bytes)
        .map_err(|e| format!("PortWatch JSON inválido: {e}"))?;
    let builds_map = root
        .get("builds")
        .and_then(Value::as_object)
        .ok_or_else(|| "Campo 'builds' ausente no feed PortWatch VI.".to_string())?;

    let mut raw_items: Vec<(f64, u32, PortEntry)> = Vec::new();

    for (raw_slug, item) in builds_map {
        let status = item
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !status.eq_ignore_ascii_case("testing") {
            continue;
        }

        let name = item
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(raw_slug)
            .trim();
        if name.is_empty() {
            continue;
        }
        let Some(norm_slug) = normalize_slug(raw_slug) else {
            continue;
        };
        if norm_slug == HIVE_VICTORY_SLUG
            || norm_slug == HIVE_VODKA_SLUG
            || norm_slug == HIVE_CNF_SLUG
        {
            continue;
        }

        let metrics = extract_live_metrics(item);
        let score = metrics
            .progress_rt_on
            .or(metrics.progress_rt_off)
            .or_else(|| item.get("lab").and_then(|l| l.get("score")).and_then(Value::as_f64))
            .or_else(|| item.get("siteScore").and_then(Value::as_f64))
            .unwrap_or(0.0);
        let testers = metrics.testers.unwrap_or(0);

        if is_permanently_quarantined(&norm_slug) {
            continue;
        }

        // Filter out noise/abandoned entries with 0 score and < 10 testers so the ranking matches the site.
        if score < 15.0 || testers < 10 {
            continue;
        }

        let repo_raw = item
            .get("repo")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim();
        let git_url = normalize_repo_url(repo_raw, &norm_slug);

        let (nv, amd) = extract_gpu_support(item, &norm_slug);
        let is_bogdy_up = norm_slug == "victory-bogdy";
        let is_vodka_up = norm_slug == "vodka";
        let display_name = if is_bogdy_up || is_vodka_up {
            format!("{name} (Upstream)")
        } else {
            name.to_string()
        };

        let fps_label = metrics
            .fps_rt_on
            .or(metrics.fps_rt_off)
            .map(|f| format!(" · {f:.1} FPS"))
            .unwrap_or_default();
        let summary_pt = if is_bogdy_up {
            "Upstream não blindado (prefira HiVE EDITION — Bogdy V2.5.0 no topo).".to_string()
        } else if is_vodka_up {
            "Upstream não blindado (prefira HiVE EDITION — Vodka V0.8.1 no topo).".to_string()
        } else if repo_raw.is_empty() {
            format!(
                "PortWatch VI ({score:.1}%{fps_label} · {testers} testadores · repo público DMCA/removido)."
            )
        } else {
            format!("PortWatch VI ({score:.1}%{fps_label} · {testers} testadores).")
        };
        let summary_en = if is_bogdy_up {
            "Unhardened upstream (prefer HiVE EDITION — Bogdy V2.5.0 at the top).".to_string()
        } else if is_vodka_up {
            "Unhardened upstream (prefer HiVE EDITION — Vodka V0.8.1 at the top).".to_string()
        } else if repo_raw.is_empty() {
            format!(
                "PortWatch VI ({score:.1}%{fps_label} · {testers} testers · public repo DMCA/unavailable)."
            )
        } else {
            format!("PortWatch VI ({score:.1}%{fps_label} · {testers} testers).")
        };

        raw_items.push((
            score,
            testers,
            PortEntry {
                rank: 0,
                name: display_name,
                slug: norm_slug,
                tier: PortTier::Unranked,
                git_url,
                supports_nvidia: nv,
                supports_amd: amd,
                official_locked: false,
                quarantined: false,
                quarantine_reason_pt: None,
                quarantine_reason_en: None,
                summary_pt,
                summary_en,
                metrics,
            },
        ));
    }

    if raw_items.is_empty() {
        return Err("Nenhum port ativo encontrado no feed PortWatch VI.".into());
    }

    raw_items.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.cmp(&a.1)));

    let mut ports = official_hive_builds();
    for (idx, (_, _, mut entry)) in raw_items.into_iter().take(20).enumerate() {
        let rank = (idx + 1) as u32;
        entry.rank = rank;
        entry.tier = PortTier::from_portwatch_rank(rank);
        ports.push(entry);
    }

    let updated_at_utc = root
        .get("updated")
        .or_else(|| root.get("updated_at"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| OFFLINE_SNAPSHOT_DATE.to_string());

    Ok(PortCatalogSnapshot {
        updated_at_utc,
        source_label: "PortWatch VI (Live)".into(),
        ports,
    })
}

fn normalize_repo_url(raw: &str, slug: &str) -> String {
    if raw.starts_with("https://") {
        return raw.to_string();
    }
    if !raw.is_empty() && raw.contains('/') && !raw.contains(' ') {
        return format!("https://github.com/{raw}");
    }
    match slug {
        "victory-bogdy" => "https://github.com/ByBogdy/victory-bogdy".into(),
        "vodka" => "https://github.com/skuza-oss/vodka".into(),
        "larp-amd" => "https://github.com/iceboerg00/larp-amd".into(),
        "larp-original" => "https://github.com/larpcity/larp".into(),
        _ => "https://portwatch-vi.xyz/".into(),
    }
}

fn extract_live_metrics(item: &Value) -> PortMetrics {
    let modes = item.get("modes");
    let m_on = modes.and_then(|m| m.get("on"));
    let m_off = modes.and_then(|m| m.get("off"));
    let gta = item.get("gta");
    let by_vendor = item.get("byVendor");
    let round1 = |v: f64| (v * 10.0).round() / 10.0;

    let progress_rt_on = m_on
        .and_then(|o| o.get("score"))
        .and_then(Value::as_f64)
        .or_else(|| item.get("lab").and_then(|l| l.get("score")).and_then(Value::as_f64))
        .map(round1);
    let progress_rt_off = m_off
        .and_then(|o| o.get("score"))
        .and_then(Value::as_f64)
        .map(round1)
        .or(progress_rt_on);
    let fps_rt_on = m_on
        .and_then(|o| o.get("fps"))
        .and_then(Value::as_f64)
        .or_else(|| gta.and_then(|g| g.get("fps")).and_then(Value::as_f64))
        .map(round1);
    let fps_rt_off = m_off
        .and_then(|o| o.get("fps"))
        .and_then(Value::as_f64)
        .map(round1);
    let fps_nvidia = by_vendor
        .and_then(|v| v.get("NVIDIA"))
        .and_then(|o| o.get("fps"))
        .and_then(Value::as_f64)
        .map(round1);
    let fps_amd = by_vendor
        .and_then(|v| v.get("AMD"))
        .and_then(|o| o.get("fps"))
        .and_then(Value::as_f64)
        .map(round1);
    let testers = item
        .get("testers")
        .and_then(Value::as_u64)
        .map(|n| n.min(u64::from(u32::MAX)) as u32);
    let works_percent = item
        .get("worksShare")
        .and_then(Value::as_f64)
        .map(|v| {
            let pct = if v <= 1.0 { v * 100.0 } else { v };
            pct.round().clamp(0.0, 100.0) as u32
        });
    let crashes_per_hour = item
        .get("crashesPerHour")
        .and_then(Value::as_f64)
        .map(|v| (v * 100.0).round() / 100.0);
    let vram_gb = gta
        .and_then(|g| g.get("vramGb"))
        .and_then(Value::as_f64)
        .map(round1);
    let ram_gb = gta
        .and_then(|g| g.get("ramGb"))
        .and_then(Value::as_f64)
        .map(round1);
    let render_scale_percent = gta
        .and_then(|g| g.get("render"))
        .or_else(|| m_on.and_then(|o| o.get("render")))
        .and_then(Value::as_f64)
        .map(|v| {
            let pct = if v <= 2.0 { v * 100.0 } else { v };
            pct.round().clamp(10.0, 200.0) as u32
        });

    PortMetrics {
        progress_rt_off,
        progress_rt_on,
        fps_rt_off,
        fps_rt_on,
        fps_nvidia,
        fps_amd,
        testers,
        works_percent,
        crashes_per_hour,
        vram_gb,
        ram_gb,
        render_scale_percent,
    }
}

fn extract_gpu_support(item: &Value, slug: &str) -> (bool, bool) {
    let by_vendor = item.get("byVendor");
    let nv = by_vendor
        .and_then(|v| v.get("NVIDIA"))
        .and_then(|o| o.get("reports"))
        .and_then(Value::as_u64)
        .is_some_and(|r| r > 0);
    let amd = by_vendor
        .and_then(|v| v.get("AMD"))
        .and_then(|o| o.get("reports"))
        .and_then(Value::as_u64)
        .is_some_and(|r| r > 0);
    if nv || amd {
        return (nv, amd);
    }
    if slug.contains("rx580") || slug.contains("rdna") || slug.contains("radeon") {
        (false, true)
    } else if slug.contains("justcity") {
        (true, false)
    } else {
        (true, true)
    }
}

/// Strictly MANUAL HTTPS fetch of `https://portwatch-vi.xyz/data/community.json` using native
/// Windows WinHTTP (zero external dependencies, zero background polling) and caches to
/// `%LOCALAPPDATA%\HiVE Station\config\portwatch-cache.json`.
pub fn refresh_portwatch_manual(roots: &StationRoots) -> Result<PortCatalogSnapshot, String> {
    let bytes = fetch_https_winhttp("portwatch-vi.xyz", "/data/community.json")?;
    let snapshot = parse_portwatch_community_json(&bytes)?;
    let cache = roots.config().join("portwatch-cache.json");
    if let Some(parent) = cache.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(encoded) = serde_json::to_vec_pretty(&snapshot) {
        let _ = fs::write(&cache, encoded);
    }
    Ok(snapshot)
}

#[cfg(windows)]
fn fetch_https_winhttp(host: &str, path: &str) -> Result<Vec<u8>, String> {
    use std::ffi::c_void;

    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
    const INTERNET_DEFAULT_HTTPS_PORT: u16 = 443;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const MAX_BYTES: usize = 4 * 1024 * 1024;

    #[link(name = "winhttp")]
    unsafe extern "system" {
        fn WinHttpOpen(
            agent: *const u16,
            access_type: u32,
            proxy: *const u16,
            bypass: *const u16,
            flags: u32,
        ) -> *mut c_void;
        fn WinHttpSetTimeouts(
            handle: *mut c_void,
            resolve: i32,
            connect: i32,
            send: i32,
            receive: i32,
        ) -> i32;
        fn WinHttpConnect(
            session: *mut c_void,
            server_name: *const u16,
            server_port: u16,
            reserved: u32,
        ) -> *mut c_void;
        fn WinHttpOpenRequest(
            connect: *mut c_void,
            verb: *const u16,
            object_name: *const u16,
            version: *const u16,
            referrer: *const u16,
            accept_types: *const *const u16,
            flags: u32,
        ) -> *mut c_void;
        fn WinHttpSendRequest(
            request: *mut c_void,
            headers: *const u16,
            headers_len: u32,
            optional: *mut c_void,
            optional_len: u32,
            total_len: u32,
            context: usize,
        ) -> i32;
        fn WinHttpReceiveResponse(request: *mut c_void, reserved: *mut c_void) -> i32;
        fn WinHttpQueryDataAvailable(request: *mut c_void, bytes_avail: *mut u32) -> i32;
        fn WinHttpReadData(
            request: *mut c_void,
            buffer: *mut c_void,
            to_read: u32,
            bytes_read: *mut u32,
        ) -> i32;
        fn WinHttpCloseHandle(handle: *mut c_void) -> i32;
    }

    let to_wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let agent = to_wide("HiVEStation/0.1");
    let host_w = to_wide(host);
    let verb_w = to_wide("GET");
    let path_w = to_wide(path);

    let session = unsafe {
        WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        )
    };
    if session.is_null() {
        return Err("Falha ao inicializar WinHTTP.".into());
    }
    unsafe {
        WinHttpSetTimeouts(session, 5_000, 5_000, 10_000, 12_000);
    }

    let connect =
        unsafe { WinHttpConnect(session, host_w.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0) };
    if connect.is_null() {
        unsafe { WinHttpCloseHandle(session) };
        return Err(format!("Falha ao conectar a {host}."));
    }

    let request = unsafe {
        WinHttpOpenRequest(
            connect,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    };
    if request.is_null() {
        unsafe {
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
        }
        return Err("Falha ao abrir requisição HTTPS.".into());
    }

    let sent = unsafe {
        WinHttpSendRequest(request, std::ptr::null(), 0, std::ptr::null_mut(), 0, 0, 0)
    };
    let received = if sent != 0 {
        unsafe { WinHttpReceiveResponse(request, std::ptr::null_mut()) }
    } else {
        0
    };
    if sent == 0 || received == 0 {
        unsafe {
            WinHttpCloseHandle(request);
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
        }
        return Err("Não foi possível obter resposta do PortWatch VI.".into());
    }

    let mut body = Vec::new();
    loop {
        let mut avail: u32 = 0;
        if unsafe { WinHttpQueryDataAvailable(request, &mut avail) } == 0 || avail == 0 {
            break;
        }
        if body.len().saturating_add(avail as usize) > MAX_BYTES {
            unsafe {
                WinHttpCloseHandle(request);
                WinHttpCloseHandle(connect);
                WinHttpCloseHandle(session);
            }
            return Err("Resposta do PortWatch excedeu o limite de segurança (4 MB).".into());
        }
        let mut chunk = vec![0_u8; avail as usize];
        let mut read: u32 = 0;
        if unsafe { WinHttpReadData(request, chunk.as_mut_ptr().cast(), avail, &mut read) } == 0
            || read == 0
        {
            break;
        }
        body.extend_from_slice(&chunk[..read as usize]);
    }

    unsafe {
        WinHttpCloseHandle(request);
        WinHttpCloseHandle(connect);
        WinHttpCloseHandle(session);
    }

    if body.is_empty() {
        return Err("PortWatch VI retornou resposta vazia.".into());
    }
    Ok(body)
}

#[cfg(not(windows))]
fn fetch_https_winhttp(_host: &str, _path: &str) -> Result<Vec<u8>, String> {
    Err("Manual PortWatch refresh is only available on Windows.".into())
}

pub fn find_by_slug(slug: &str) -> Option<PortEntry> {
    let norm = normalize_slug(slug)?;
    offline_snapshot().into_iter().find(|entry| entry.slug == norm)
}

pub fn find_in_catalog(roots: &StationRoots, slug: &str) -> Option<PortEntry> {
    let norm = normalize_slug(slug)?;
    load_active_catalog(roots)
        .ports
        .into_iter()
        .find(|entry| entry.slug == norm)
        .or_else(|| find_by_slug(&norm))
}

pub fn port_dirs(roots: &StationRoots, slug: &str) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let slug = normalize_slug(slug)?;
    Some((
        roots.port_install(&slug)?,
        roots.port_source(&slug)?,
        roots.cargo_target(&slug)?,
    ))
}

pub fn find_installed_executable(install_dir: &Path, slug: &str) -> Option<PathBuf> {
    let slug = normalize_slug(slug)?;
    let entries = fs::read_dir(install_dir).ok()?;
    let mut candidates = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).ok()?;
        if metadata.file_type().is_symlink() || is_reparse_point(&metadata) || !metadata.is_file() {
            continue;
        }
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        {
            candidates.push(path);
        }
    }
    let preferred = [
        format!("{slug}.exe"),
        "bogdy.exe".into(),
        "vodka.exe".into(),
        "victory-amd.exe".into(),
        "larp.exe".into(),
        "darner.exe".into(),
        "victory.exe".into(),
        "minixs.exe".into(),
        "justcity.exe".into(),
    ];
    for name in preferred {
        if let Some(found) = candidates.iter().find(|path| {
            path.file_name()
                .is_some_and(|file| file.eq_ignore_ascii_case(&name))
        }) {
            return Some(found.clone());
        }
    }
    candidates.sort();
    candidates.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn official_hive_builds_never_collide_with_upstream_slugs() {
        assert_eq!(normalize_slug("hivequeen-victory").as_deref(), Some("hivequeen-victory"));
        assert_eq!(normalize_slug("hivequeen-vodka").as_deref(), Some("hivequeen-vodka"));
        assert_eq!(normalize_slug("hivequeen-larp").as_deref(), Some("hivequeen-larp"));
        assert_ne!(normalize_slug("hivequeen-larp"), normalize_slug("larp-original"));
        assert_ne!(normalize_slug("hivequeen-victory"), normalize_slug("victory-bogdy"));
        assert_ne!(normalize_slug("hivequeen-vodka"), normalize_slug("vodka"));
    }

    #[test]
    fn portwatch_assigns_five_unique_elos_and_unranked_from_sixth() {
        let catalog = offline_snapshot();
        let official: Vec<&PortEntry> = catalog
            .iter()
            .filter(|p| p.official_locked && !p.quarantined)
            .collect();
        assert_eq!(official.len(), 3);
        assert_eq!(official[0].rank, 1);
        assert_eq!(official[1].rank, 2);
        assert_eq!(official[2].rank, 3);
        assert!(official.iter().all(|p| p.tier == PortTier::Hive));
        assert!(official.iter().all(|p| p.name.starts_with("HiVE EDITION")));

        let pw: Vec<&PortEntry> = catalog
            .iter()
            .filter(|p| !p.official_locked && !p.quarantined)
            .collect();
        assert_eq!(pw[0].tier, PortTier::Emerald);
        assert_eq!(pw[1].tier, PortTier::Platinum);
        assert_eq!(pw[2].tier, PortTier::Gold);
        assert_eq!(pw[3].tier, PortTier::Silver);
        assert_eq!(pw[4].tier, PortTier::Bronze);
        assert_eq!(pw[5].tier, PortTier::Unranked);
        assert_eq!(pw[5].rank, 6);
    }

    #[test]
    fn parses_live_builds_map_schema_from_portwatch() {
        let sample = br#"{
          "updated": "2026-12-17T16:22:26.540Z",
          "builds": {
            "vodka": { "name": "vodka", "repo": "skuza-oss/vodka", "status": "testing", "testers": 642, "modes": { "on": { "score": 92.5, "fps": 28.9 } } },
            "darlinglucia": { "name": "DarlingLucia", "repo": "Praisser/DarlingLucia", "status": "testing", "testers": 34, "worksShare": 0.93, "crashesPerHour": 0.21, "gta": { "fps": 26.6, "render": 0.88, "vramGb": 12.5, "ramGb": 9 }, "byVendor": { "NVIDIA": { "reports": 31, "fps": 26.8 }, "AMD": { "reports": 3, "fps": 27.7 } }, "modes": { "on": { "score": 89.8, "fps": 26.6 } } },
            "retired-port": { "name": "OldPort", "repo": "a/b", "status": "retired", "testers": 200, "modes": { "on": { "score": 95.0 } } }
          }
        }"#;
        let parsed = parse_portwatch_community_json(sample).unwrap();
        assert_eq!(parsed.source_label, "PortWatch VI (Live)");
        let vodka_up = parsed.ports.iter().find(|p| p.slug == "vodka").unwrap();
        assert_eq!(vodka_up.rank, 1);
        assert_eq!(vodka_up.tier, PortTier::Emerald);
        assert!(!vodka_up.quarantined);
        let dl = parsed.ports.iter().find(|p| p.slug == "darlinglucia").unwrap();
        assert_eq!(dl.rank, 2);
        assert_eq!(dl.tier, PortTier::Platinum);
        assert_eq!(dl.git_url, "https://github.com/Praisser/DarlingLucia");
        assert_eq!(dl.metrics.fps_nvidia, Some(26.8));
        assert_eq!(dl.metrics.works_percent, Some(93));
        assert!(parsed.ports.iter().all(|p| p.slug != "retired-port"));
    }

    #[test]
    fn vodka_is_unblocked_and_hive_vodka_edition_is_top_official() {
        assert!(!is_permanently_quarantined("vodka"));
        let catalog = offline_snapshot();
        let hive_vodka = catalog.iter().find(|p| p.slug == HIVE_VODKA_SLUG).unwrap();
        assert!(hive_vodka.official_locked);
        assert!(!hive_vodka.quarantined);
        assert_eq!(hive_vodka.rank, 2);
        assert_eq!(hive_vodka.tier, PortTier::Hive);
        let upstream_vodka = catalog.iter().find(|p| p.slug == "vodka").unwrap();
        assert!(!upstream_vodka.quarantined);
        assert!(!upstream_vodka.official_locked);
    }
}
