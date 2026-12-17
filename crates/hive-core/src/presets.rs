use crate::community::HardwareRig;
use crate::config;
use crate::hardware;
use crate::paths::StationRoots;
use crate::ports::{self, is_permanently_quarantined};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SmartPresetProfile {
    Performance,
    Balanced,
    Quality,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartPresetPlan {
    pub rig: HardwareRig,
    pub port_slug: String,
    pub engine_family: String,
    pub profile: SmartPresetProfile,
    pub gpu_tier_label: String,
    pub console_mode: String,
    pub resolution: String,
    pub upscaler_summary: String,
    pub summary_pt: String,
    pub summary_en: String,
    pub ini_settings: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GpuClass {
    NvidiaRtx50,
    NvidiaRtx40,
    NvidiaRtx2030,
    NvidiaGtx,
    AmdRdna4,
    AmdModern,
    AmdLegacy,
    IntelOrOther,
}

/// Builds a 100% local, hardware-aware 1-click graphics preset (Performance / Balanced / Quality)
/// matching `SmartPresetEngineService.cs` (`v2.5.1`).
pub fn build_recommended_preset(
    port_slug: &str,
    profile: SmartPresetProfile,
    pre_detected: Option<HardwareRig>,
) -> Result<SmartPresetPlan, String> {
    let norm_slug = ports::normalize_slug(port_slug)
        .ok_or_else(|| format!("Invalid port slug: {port_slug}"))?;
    if is_permanently_quarantined(&norm_slug) {
        return Err("Smart presets are blocked for quarantined builds.".into());
    }

    let rig = pre_detected.unwrap_or_else(|| {
        hardware::detect_local_hardware_opt_in().unwrap_or(HardwareRig {
            cpu: "Unknown CPU".into(),
            gpu: "Generic GPU".into(),
            gpu_vendor: "Unknown".into(),
            vram_gb: 8,
            ram_gb: 16,
        })
    });

    let gpu_class = classify_gpu(&rig.gpu, &rig.gpu_vendor);
    let vram = rig.vram_gb.max(4);
    let engine = resolve_engine_family(&norm_slug);

    // VRAM tier: 1 (<=6GB), 2 (7-9GB), 3 (10-14GB), 4 (>=15GB)
    let vram_tier: u8 = if vram <= 6 {
        1
    } else if vram <= 9 {
        2
    } else if vram <= 14 {
        3
    } else {
        4
    };

    let gpu_lower = rig.gpu.to_ascii_lowercase();
    let is_high_end = matches!(
        gpu_class,
        GpuClass::NvidiaRtx50 | GpuClass::NvidiaRtx40 | GpuClass::AmdRdna4
    ) || ["3080", "3090", "6800", "6900", "6950", "7800", "7900"]
        .iter()
        .any(|model| gpu_lower.contains(model));

    let force_fsr = norm_slug.contains("amd");
    let can_dlss = !force_fsr
        && matches!(
            gpu_class,
            GpuClass::NvidiaRtx50 | GpuClass::NvidiaRtx40 | GpuClass::NvidiaRtx2030
        );
    let can_dlss_fg =
        !force_fsr && matches!(gpu_class, GpuClass::NvidiaRtx50 | GpuClass::NvidiaRtx40);

    let upscaler = if can_dlss { "dlss" } else { "fsr" };
    let frame_generator = if can_dlss_fg { "dlss" } else { "fsr" };
    let reflex = if rig.gpu_vendor.eq_ignore_ascii_case("nvidia") {
        if profile == SmartPresetProfile::Performance {
            "boost"
        } else {
            "on"
        }
    } else {
        "off"
    };

    let (console_mode, resolution, upscaler_mode, frame_gen, texture_detail, quality_preset) =
        match profile {
            SmartPresetProfile::Performance => (
                if vram_tier == 1 { "series-s" } else { "series-x" },
                match vram_tier {
                    1 => "1280x720",
                    2 | 3 => "1920x1080",
                    _ => "2560x1440",
                },
                if vram_tier <= 2 {
                    "performance"
                } else {
                    "balanced"
                },
                if gpu_class == GpuClass::AmdLegacy && vram_tier == 1 {
                    "off"
                } else {
                    "2x"
                },
                match vram_tier {
                    1 => "2 levels down",
                    2 => "1 level down",
                    _ => "full",
                },
                "low",
            ),
            SmartPresetProfile::Balanced => (
                "series-x",
                match vram_tier {
                    1 => "1664x936",
                    2 => "1920x1080",
                    3 => "1920x1080",
                    _ => "2560x1440",
                },
                if vram_tier <= 2 {
                    "balanced"
                } else {
                    "quality"
                },
                if vram_tier >= 2 { "2x" } else { "off" },
                if vram_tier == 1 {
                    "1 level down"
                } else {
                    "full"
                },
                "medium",
            ),
            SmartPresetProfile::Quality => (
                "series-x",
                match vram_tier {
                    1 => "1920x1080",
                    2 => {
                        if is_high_end {
                            "2560x1440"
                        } else {
                            "1920x1080"
                        }
                    }
                    3 => "2560x1440",
                    _ => {
                        if is_high_end {
                            "3840x2160"
                        } else {
                            "2560x1440"
                        }
                    }
                },
                "quality",
                if vram_tier >= 2 { "2x" } else { "off" },
                match vram_tier {
                    1 => "2 levels down",
                    2 if is_high_end => "1 level down",
                    _ => "full",
                },
                if is_high_end && vram_tier >= 3 {
                    "ultra"
                } else {
                    "high"
                },
            ),
        };

    let mut ini = BTreeMap::new();
    ini.insert("resolution".into(), resolution.into());
    ini.insert("upscaler".into(), upscaler.into());
    ini.insert("upscaler_mode".into(), upscaler_mode.into());
    ini.insert("frame_generation".into(), frame_gen.into());
    ini.insert("frame_generator".into(), frame_generator.into());
    ini.insert("reflex".into(), reflex.into());
    ini.insert("texture_detail".into(), texture_detail.into());
    ini.insert("graphics_quality_preset".into(), quality_preset.into());
    ini.insert("frame_rate".into(), "60".into());

    let gpu_tier_label = match gpu_class {
        GpuClass::NvidiaRtx50 => "NVIDIA RTX 50 Series",
        GpuClass::NvidiaRtx40 => "NVIDIA RTX 40 Series",
        GpuClass::NvidiaRtx2030 => "NVIDIA RTX 20/30 Series",
        GpuClass::NvidiaGtx => "NVIDIA GTX",
        GpuClass::AmdRdna4 => "AMD Radeon RX 9000 (RDNA 4)",
        GpuClass::AmdModern => "AMD Radeon RX 6000/7000",
        GpuClass::AmdLegacy => "AMD Radeon Legacy",
        GpuClass::IntelOrOther => "GPU Genérica / Intel",
    };

    let upscaler_summary = format!(
        "{} {} · FG {} · Reflex {}",
        upscaler.to_ascii_uppercase(),
        upscaler_mode,
        frame_gen,
        reflex
    );

    let profile_pt = match profile {
        SmartPresetProfile::Performance => "Desempenho",
        SmartPresetProfile::Balanced => "Balanceado",
        SmartPresetProfile::Quality => "Qualidade",
    };
    let profile_en = match profile {
        SmartPresetProfile::Performance => "Performance",
        SmartPresetProfile::Balanced => "Balanced",
        SmartPresetProfile::Quality => "Quality",
    };

    Ok(SmartPresetPlan {
        summary_pt: format!(
            "Perfil {profile_pt} para {gpu_tier_label} ({vram} GB VRAM): {resolution}, {upscaler_summary}, texturas '{texture_detail}'."
        ),
        summary_en: format!(
            "{profile_en} profile for {gpu_tier_label} ({vram} GB VRAM): {resolution}, {upscaler_summary}, textures '{texture_detail}'."
        ),
        rig,
        port_slug: norm_slug,
        engine_family: engine.into(),
        profile,
        gpu_tier_label: gpu_tier_label.into(),
        console_mode: console_mode.into(),
        resolution: resolution.into(),
        upscaler_summary,
        ini_settings: ini,
    })
}

/// Applies a Smart Preset directly to the port's `settings.ini` (with automatic `.bak` backup)
/// or stages it in `%LOCALAPPDATA%\HiVE Station\config\staged-presets\<slug>.json` if the port
/// has not generated its `settings.ini` yet.
pub fn apply_smart_preset(
    roots: &StationRoots,
    plan: &SmartPresetPlan,
) -> Result<(bool, Option<PathBuf>, String), String> {
    if is_permanently_quarantined(&plan.port_slug) {
        return Err("Blocked: cannot apply presets to a quarantined build.".into());
    }
    let install_dir = roots
        .port_install(&plan.port_slug)
        .ok_or_else(|| "Invalid port slug.".to_string())?;
    let allowlist = config::larp_allowlist();
    let catalog = config::larp_settings();

    if let Some(ini_path) = config::find_port_settings_file(&install_dir)
        && ini_path.is_file()
    {
        let mut updates = Vec::new();
        for (key, value) in &plan.ini_settings {
            if !allowlist.contains(&key.to_ascii_lowercase()) {
                continue;
            }
            let section = catalog
                .iter()
                .find(|s| s.key.eq_ignore_ascii_case(key))
                .map_or("picture", |s| s.section.as_str());
            updates.push((section.to_string(), key.clone(), value.clone()));
        }
        let backup = config::set_ini_values(&ini_path, &updates, &allowlist)
            .map_err(|e| format!("Could not update settings.ini: {e}"))?;
        return Ok((
            true,
            backup,
            format!(
                "Preset aplicado direto em {} (backup criado).",
                ini_path.display()
            ),
        ));
    }

    // First-run not completed yet: stage preset safely inside %LOCALAPPDATA%\HiVE Station\config\staged-presets\
    let staged_path = roots
        .staged_preset_file(&plan.port_slug)
        .ok_or_else(|| "Invalid staged preset path.".to_string())?;
    if let Some(parent) = staged_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create staged presets folder: {e}"))?;
    }
    let bytes = serde_json::to_vec_pretty(plan)
        .map_err(|e| format!("Could not serialize staged preset: {e}"))?;
    std::fs::write(&staged_path, bytes)
        .map_err(|e| format!("Could not write staged preset: {e}"))?;
    Ok((
        false,
        Some(staged_path),
        "Preset salvo em espera (staged). Será aplicado assim que o settings.ini existir."
            .into(),
    ))
}

fn classify_gpu(model: &str, vendor: &str) -> GpuClass {
    let m = model.to_ascii_lowercase();
    let v = vendor.to_ascii_lowercase();
    if v.contains("nvidia") || m.contains("nvidia") || m.contains("rtx") || m.contains("gtx") {
        if m.contains("rtx 50") {
            return GpuClass::NvidiaRtx50;
        }
        if m.contains("rtx 40") {
            return GpuClass::NvidiaRtx40;
        }
        if m.contains("rtx 30") || m.contains("rtx 20") {
            return GpuClass::NvidiaRtx2030;
        }
        return GpuClass::NvidiaGtx;
    }
    if v.contains("amd") || m.contains("radeon") || m.contains("amd") {
        if m.contains("9070") || m.contains("9060") || m.contains("rdna 4") {
            return GpuClass::AmdRdna4;
        }
        if ["rx 7", "rx 6", "6600", "6700", "6800", "6900", "7600", "7700", "7800", "7900"]
            .iter()
            .any(|k| m.contains(k))
        {
            return GpuClass::AmdModern;
        }
        return GpuClass::AmdLegacy;
    }
    GpuClass::IntelOrOther
}

fn resolve_engine_family(slug: &str) -> &'static str {
    if slug.contains("darner") {
        "Darner (F1)"
    } else if slug.contains("victory") || slug.contains("bogdy") {
        "HiVE / VIctory (F10)"
    } else {
        "CNF / Larp (F10)"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smart_preset_picks_dlss_for_rtx40_and_fsr_for_amd() {
        let nv_rig = HardwareRig {
            cpu: "Ryzen 7 7800X3D".into(),
            gpu: "NVIDIA GeForce RTX 4070 Ti".into(),
            gpu_vendor: "NVIDIA".into(),
            vram_gb: 12,
            ram_gb: 32,
        };
        let plan = build_recommended_preset(
            "hivequeen-victory",
            SmartPresetProfile::Balanced,
            Some(nv_rig),
        )
        .unwrap();
        assert_eq!(plan.ini_settings.get("upscaler").map(String::as_str), Some("dlss"));
        assert_eq!(plan.ini_settings.get("frame_generator").map(String::as_str), Some("dlss"));

        let amd_rig = HardwareRig {
            cpu: "Ryzen 5 5600X".into(),
            gpu: "AMD Radeon RX 6700 XT".into(),
            gpu_vendor: "AMD".into(),
            vram_gb: 12,
            ram_gb: 16,
        };
        let amd_plan = build_recommended_preset(
            "hivequeen-larp",
            SmartPresetProfile::Performance,
            Some(amd_rig),
        )
        .unwrap();
        assert_eq!(amd_plan.ini_settings.get("upscaler").map(String::as_str), Some("fsr"));
        assert_eq!(amd_plan.ini_settings.get("reflex").map(String::as_str), Some("off"));
    }
}
