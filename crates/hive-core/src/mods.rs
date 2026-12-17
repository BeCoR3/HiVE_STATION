use crate::paths::{StationRoots, is_reparse_point};
use crate::security::{self, AuthenticodeReport};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_FILES: usize = 2_000;
const MAX_DEPTH: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModRiskLevel {
    HighRiskProxy,
    ThirdPartyAsi,
    ModFolderDll,
    UnexpectedDll,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModBinary {
    pub scope: String,
    pub path: PathBuf,
    pub sha256: String,
    pub risk: ModRiskLevel,
    pub authenticode: AuthenticodeReport,
    pub review_note_pt: String,
    pub review_note_en: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModScanReport {
    pub binaries: Vec<ModBinary>,
    pub read_errors: Vec<String>,
    pub truncated: bool,
}

impl ModScanReport {
    pub fn is_clean(&self) -> bool {
        self.binaries.is_empty()
    }
}

const KNOWN_GAME_LIBRARIES: &[&str] = &[
    "amd_fidelityfx_loader_xbox.dll",
    "amd_fidelityfx_loader_dx12.dll",
    "amd_fidelityfx_upscaler_xbox.dll",
    "amd_fidelityfx_dx12.dll",
    "amd_fidelityfx_framegeneration_dx12.dll",
    "amd_fidelityfx_upscaler_dx12.dll",
    "amd_fidelityfx_vk.dll",
    "bink2scarlett.dll",
    "concrt140.dll",
    "libhttpclient.gdk.dll",
    "msvcp140.dll",
    "msvcp140_1.dll",
    "msvcp140_2.dll",
    "msvcp140_atomic_wait.dll",
    "msvcp140_codecvt_ids.dll",
    "vccorlib140.dll",
    "vcomp140.dll",
    "vcruntime140.dll",
    "vcruntime140_1.dll",
    "xboxbvhbuilder.dll",
    "xcurl.dll",
    "nvngx_dlss.dll",
    "nvngx_dlssg.dll",
    "nvngx_dlssd.dll",
    "d3d12core.dll",
    "d3d12sdklayers.dll",
    "sl.interposer.dll",
    "sl.common.dll",
    "sl.dlss.dll",
    "sl.dlss_g.dll",
    "sl.reflex.dll",
    "sl.pcl.dll",
];

/// Full parity with `SecurityService.HighRiskModNames` (`v2.5.1`).
const HIGH_RISK_MOD_NAMES: &[&str] = &[
    "vicex.dll",
    "worldsmith.dll",
    "mfgunlocker.dll",
    "optiscaler.dll",
    "optiscaler.asi",
    "winmm.dll",
    "dxgi.dll",
    "version.dll",
    "dbghelp.dll",
    "wininet.dll",
    "winhttp.dll",
    "sdl3.dll",
    "sm86_backend.dll",
    "dlssg_sm86.dll",
    "fg_kernels.dll",
    "sr_kernels.dll",
    "rr_kernels.dll",
    "vicehook.dll",
    "bogdymenu.asi",
    "kerosene.asi",
];

/// Scans installed port DLL/ASI files, `%LOCALAPPDATA%\HiVE Station\mods\`, and the user-selected
/// game folder. Local-only and read-only: never loads or executes any inspected binary.
pub fn scan_local_mods(roots: &StationRoots, game_folder: Option<&Path>) -> ModScanReport {
    let mut report = ModScanReport::default();
    let mut seen = HashSet::new();

    // 1. Central HiVE Station mods folder
    inspect_tree(&roots.mods(), "HiVE Station mods", 0, &mut seen, &mut report);
    if report.truncated {
        return report;
    }

    // 2. All isolated ports under %LOCALAPPDATA%\HiVE Station\ports\*
    if let Ok(ports) = fs::read_dir(roots.ports()) {
        for item in ports.flatten() {
            let install_dir = item.path();
            let Ok(metadata) = fs::symlink_metadata(&install_dir) else {
                continue;
            };
            if !metadata.is_dir()
                || metadata.file_type().is_symlink()
                || is_reparse_point(&metadata)
            {
                continue;
            }
            let port_name = install_dir
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            inspect_top_level(&install_dir, &port_name, false, &mut seen, &mut report);
            inspect_tree(
                &install_dir.join("mods"),
                &port_name,
                0,
                &mut seen,
                &mut report,
            );
            if report.truncated {
                return report;
            }
        }
    }

    // 3. User-selected game folder (if configured)
    if let Some(game_folder) = game_folder.filter(|path| path.is_dir()) {
        inspect_top_level(game_folder, "GTA VI", false, &mut seen, &mut report);
        inspect_tree(
            &game_folder.join("mods"),
            "GTA VI mods",
            0,
            &mut seen,
            &mut report,
        );
    }

    report
}

fn inspect_top_level(
    dir: &Path,
    label: &str,
    is_mod_dir: bool,
    seen: &mut HashSet<PathBuf>,
    report: &mut ModScanReport,
) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => {
            report
                .read_errors
                .push(format!("{}: {error}", dir.display()));
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            report
                .read_errors
                .push(format!("{}: could not read metadata", path.display()));
            continue;
        };
        if metadata.file_type().is_symlink() || is_reparse_point(&metadata) {
            report
                .read_errors
                .push(format!("{}: link skipped", path.display()));
            continue;
        }
        if metadata.is_file() && is_binary_mod(&path) {
            inspect_file(&path, label, is_mod_dir, seen, report);
        }
        if report.truncated {
            return;
        }
    }
}

fn inspect_tree(
    dir: &Path,
    label: &str,
    depth: usize,
    seen: &mut HashSet<PathBuf>,
    report: &mut ModScanReport,
) {
    if depth > MAX_DEPTH || report.truncated {
        return;
    }
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => {
            report
                .read_errors
                .push(format!("{}: {error}", dir.display()));
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            report
                .read_errors
                .push(format!("{}: could not read metadata", path.display()));
            continue;
        };
        if metadata.file_type().is_symlink() || is_reparse_point(&metadata) {
            report
                .read_errors
                .push(format!("{}: link skipped", path.display()));
            continue;
        }
        if metadata.is_dir() {
            inspect_tree(&path, label, depth + 1, seen, report);
        } else if metadata.is_file() && is_binary_mod(&path) {
            inspect_file(&path, label, true, seen, report);
        }
        if report.truncated {
            return;
        }
    }
}

fn inspect_file(
    path: &Path,
    label: &str,
    is_mod_dir: bool,
    seen: &mut HashSet<PathBuf>,
    report: &mut ModScanReport,
) {
    let key = path.to_string_lossy().to_ascii_lowercase();
    if !seen.insert(PathBuf::from(key)) {
        return;
    }
    let file_name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let is_high_risk = HIGH_RISK_MOD_NAMES.contains(&file_name.as_str());
    if !is_mod_dir && !is_high_risk && KNOWN_GAME_LIBRARIES.contains(&file_name.as_str()) {
        return;
    }
    let sha256 = match security::sha256_file(path) {
        Ok(digest) => digest,
        Err(error) => {
            report
                .read_errors
                .push(format!("{}: {error}", path.display()));
            return;
        }
    };
    let authenticode = security::verify_authenticode(path);
    let (risk, review_note_pt, review_note_en) = if is_high_risk {
        (
            ModRiskLevel::HighRiskProxy,
            "DLL/ASI de alto risco (proxy/injetor conhecido); verifique origem e assinatura antes de iniciar.",
            "High-risk proxy/loader binary name; verify its source and signature before launching.",
        )
    } else if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("asi"))
    {
        (
            ModRiskLevel::ThirdPartyAsi,
            "Módulo .ASI de terceiro carregado no processo do jogo; confirme que você confia na fonte.",
            "Third-party ASI module loaded into the game process; confirm you trust its source.",
        )
    } else if is_mod_dir {
        (
            ModRiskLevel::ModFolderDll,
            "DLL encontrada em pasta de mods; confirme origem e comportamento.",
            "DLL inside a mods folder; verify its origin and behavior.",
        )
    } else {
        (
            ModRiskLevel::UnexpectedDll,
            "DLL inesperada na raiz do jogo ou do port; compare com a release oficial.",
            "Unexpected DLL in the game or port root; compare with the official release.",
        )
    };
    report.binaries.push(ModBinary {
        scope: label.to_string(),
        path: path.to_path_buf(),
        sha256,
        risk,
        authenticode,
        review_note_pt: review_note_pt.into(),
        review_note_en: review_note_en.into(),
    });
    if report.binaries.len() >= MAX_FILES {
        report.truncated = true;
    }
}

fn is_binary_mod(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("dll") || extension.eq_ignore_ascii_case("asi")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_high_risk_proxy_and_ignores_known_sdk_at_root() {
        let dir = std::env::temp_dir().join(format!("hive-core-mods-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let roots = StationRoots::from_root(&dir);
        roots.ensure_layout().unwrap();

        let port_dir = roots.port_install("hivequeen-victory").unwrap();
        fs::create_dir_all(&port_dir).unwrap();
        fs::write(port_dir.join("nvngx_dlssd.dll"), b"legit-name").unwrap();
        fs::write(port_dir.join("vicehook.dll"), b"proxy").unwrap();

        let report = scan_local_mods(&roots, None);
        assert_eq!(report.binaries.len(), 1);
        assert_eq!(report.binaries[0].risk, ModRiskLevel::HighRiskProxy);
        assert!(report.binaries[0].path.ends_with("vicehook.dll"));

        let _ = fs::remove_dir_all(&dir);
    }
}
