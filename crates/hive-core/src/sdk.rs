use crate::paths::{
    StationRoots, is_reparse_point, path_has_link_component, resolve_effective_local_app_data,
};
use crate::security::{self, AuthenticodeReport};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Microsoft D3D12 Agility SDK minor version exported by `D3D12SDKVersion`.
pub const AGILITY_SDK_VERSION: u32 = 620;

/// Official Microsoft.Direct3D.D3D12 NuGet package version.
pub const AGILITY_PACKAGE_VERSION: &str = "1.620.2";

/// Pinned SHA-256 of `microsoft.direct3d.d3d12.1.620.2.nupkg` from nuget.org.
pub const AGILITY_PACKAGE_SHA256: &str =
    "70489669c2bbeaf318b62d72b0ac3e753d521387bfc848c9763791c4e920bfcc";

/// Official NuGet flat-container URL for Microsoft.Direct3D.D3D12 1.620.2.
pub const AGILITY_PACKAGE_URL: &str =
    "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg";

pub const AGILITY_DLLS: &[&str] = &["D3D12Core.dll", "d3d12SDKLayers.dll"];

/// Official NVIDIA DLSS runtime DLL URL from `NVIDIA/DLSS`.
pub const DLSS_OFFICIAL_URL: &str =
    "https://raw.githubusercontent.com/NVIDIA/DLSS/main/lib/Windows_x86_64/rel/nvngx_dlss.dll";

/// Official GitHub releases API endpoint for `NVIDIAGameWorks/Streamline`.
pub const STREAMLINE_API_URL: &str =
    "https://api.github.com/repos/NVIDIAGameWorks/Streamline/releases/latest";

/// Pinned commit for official AMD FidelityFX SDK 2.4.0 signed binaries.
pub const AMD_FFX_COMMIT: &str = "7539ae8b6568ad29ed78a753404351daf3b5cca7";

/// Base raw GitHub URL for pinned AMD FidelityFX SDK 2.4.0 signed DLLs.
pub const AMD_FFX_BASE_URL: &str = "https://raw.githubusercontent.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX/signedbin";

/// Pinned official AMD FidelityFX SDK 2.4.0 signed DLL SHA-256 digests
/// (commit `7539ae8b6568ad29ed78a753404351daf3b5cca7` on GPUOpen-LibrariesAndSDKs/FidelityFX-SDK).
pub const AMD_FSR_PINNED_DLLS: &[(&str, &str)] = &[
    (
        "amd_fidelityfx_loader_dx12.dll",
        "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb",
    ),
    (
        "amd_fidelityfx_upscaler_dx12.dll",
        "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace",
    ),
    (
        "amd_fidelityfx_framegeneration_dx12.dll",
        "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6",
    ),
];

pub const STREAMLINE_DLLS: &[&str] = &[
    "sl.interposer.dll",
    "sl.common.dll",
    "sl.dlss.dll",
    "sl.dlss_g.dll",
    "sl.reflex.dll",
    "sl.pcl.dll",
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficialSdkStatus {
    pub has_agility_d3d12: bool,
    pub has_dlss: bool,
    pub has_dlss_g: bool,
    /// WHQL NVIDIA DLSS Ray Reconstruction (`nvngx_dlssd.dll`).
    pub has_dlss_d: bool,
    pub has_streamline: bool,
    pub streamline_dll_count: usize,
    pub has_amd_fsr: bool,
    pub amd_fsr_hashes_verified: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VendorDllVerification {
    pub file_name: String,
    pub sha256: String,
    pub hash_matched: bool,
    pub authenticode: AuthenticodeReport,
    pub trusted: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SdkInstallResult {
    pub sdk_id: String,
    pub destination: PathBuf,
    pub files: Vec<VendorDllVerification>,
    pub log: Vec<String>,
}

/// Inspects an isolated port runtime folder (`%LOCALAPPDATA%\HiVE Station\ports\<slug>`)
/// for official graphics SDK components (Microsoft Agility D3D12, NVIDIA DLSS/DLSS-G/DLSS-D,
/// NVIDIA Streamline, and AMD FidelityFX FSR 3.1/4). Strictly local/offline.
pub fn inspect_port_sdks(runtime_dir: &Path) -> OfficialSdkStatus {
    let d3d12_dir = runtime_dir.join("D3D12");
    let dlss_dir = runtime_dir.join("dlss");
    let sl_dir = runtime_dir.join("streamline");
    let fsr_dir = runtime_dir.join("fsr");

    let has_agility_d3d12 = d3d12_dir.join("D3D12Core.dll").is_file();
    let has_dlss = dlss_dir.join("nvngx_dlss.dll").is_file();
    let has_dlss_g = dlss_dir.join("nvngx_dlssg.dll").is_file();
    let has_dlss_d = dlss_dir.join("nvngx_dlssd.dll").is_file();
    let streamline_dll_count = STREAMLINE_DLLS
        .iter()
        .filter(|name| sl_dir.join(name).is_file())
        .count();
    let has_amd_fsr = AMD_FSR_PINNED_DLLS
        .iter()
        .all(|(name, _)| fsr_dir.join(name).is_file());
    let amd_fsr_hashes_verified = has_amd_fsr
        && AMD_FSR_PINNED_DLLS.iter().all(|(name, expected_sha)| {
            security::sha256_file(&fsr_dir.join(name))
                .is_ok_and(|actual| actual.eq_ignore_ascii_case(expected_sha))
        });

    OfficialSdkStatus {
        has_agility_d3d12,
        has_dlss,
        has_dlss_g,
        has_dlss_d,
        has_streamline: streamline_dll_count >= 5,
        streamline_dll_count,
        has_amd_fsr,
        amd_fsr_hashes_verified,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficialSdkTransparencyInfo {
    pub id: String,
    pub title_pt: String,
    pub title_en: String,
    pub vendor: String,
    pub official_url: String,
    pub subfolder: String,
    pub exact_dlls: Vec<String>,
    pub integrity_check_pt: String,
    pub integrity_check_en: String,
}

/// Returns transparency disclosures for all 4 official vendor SDK packs (parity with `OfficialComponentsService.cs`).
pub fn official_sdk_catalog() -> Vec<OfficialSdkTransparencyInfo> {
    vec![
        OfficialSdkTransparencyInfo {
            id: "agility-d3d12".into(),
            title_pt: "Microsoft D3D12 Agility SDK 1.620.2".into(),
            title_en: "Microsoft D3D12 Agility SDK 1.620.2".into(),
            vendor: "Microsoft".into(),
            official_url: "https://www.nuget.org/packages/Microsoft.Direct3D.D3D12/1.620.2".into(),
            subfolder: "D3D12".into(),
            exact_dlls: vec!["D3D12Core.dll".into(), "d3d12SDKLayers.dll".into()],
            integrity_check_pt:
                "SHA-256 exato do pacote NuGet + assinatura Authenticode Win32 (Microsoft Corporation)."
                    .into(),
            integrity_check_en:
                "Exact NuGet package SHA-256 + mandatory Win32 Authenticode verification (Microsoft Corporation)."
                    .into(),
        },
        OfficialSdkTransparencyInfo {
            id: "nvidia-dlss".into(),
            title_pt: "NVIDIA DLSS + DLSS-G + DLSS-D (WHQL Ray Reconstruction)".into(),
            title_en: "NVIDIA DLSS + DLSS-G + DLSS-D (WHQL Ray Reconstruction)".into(),
            vendor: "NVIDIA".into(),
            official_url: "https://github.com/NVIDIA/DLSS".into(),
            subfolder: "dlss".into(),
            exact_dlls: vec![
                "nvngx_dlss.dll".into(),
                "nvngx_dlssg.dll".into(),
                "nvngx_dlssd.dll".into(),
            ],
            integrity_check_pt: "Assinatura Authenticode Win32 obrigatória (NVIDIA / WHQL).".into(),
            integrity_check_en: "Mandatory Win32 Authenticode verification (NVIDIA / WHQL).".into(),
        },
        OfficialSdkTransparencyInfo {
            id: "nvidia-streamline".into(),
            title_pt: "NVIDIA Streamline SDK x64 (Frame Generation + Reflex)".into(),
            title_en: "NVIDIA Streamline SDK x64 (Frame Generation + Reflex)".into(),
            vendor: "NVIDIA".into(),
            official_url: "https://github.com/NVIDIAGameWorks/Streamline/releases".into(),
            subfolder: "streamline".into(),
            exact_dlls: STREAMLINE_DLLS.iter().map(|s| (*s).to_string()).collect(),
            integrity_check_pt: "Assinatura Authenticode Win32 obrigatória (NVIDIA Corporation).".into(),
            integrity_check_en: "Mandatory Win32 Authenticode verification (NVIDIA Corporation).".into(),
        },
        OfficialSdkTransparencyInfo {
            id: "amd-fsr".into(),
            title_pt: "AMD FidelityFX SDK 2.4.0 (FSR 3.1 / FSR 4 + Frame Gen)".into(),
            title_en: "AMD FidelityFX SDK 2.4.0 (FSR 3.1 / FSR 4 + Frame Gen)".into(),
            vendor: "AMD".into(),
            official_url: "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK".into(),
            subfolder: "fsr".into(),
            exact_dlls: AMD_FSR_PINNED_DLLS
                .iter()
                .map(|(name, _)| (*name).to_string())
                .collect(),
            integrity_check_pt: "Validação dupla: SHA-256 oficial pinado + Authenticode AMD.".into(),
            integrity_check_en: "Dual check: pinned official SHA-256 + AMD Authenticode.".into(),
        },
    ]
}

/// Copies and strictly verifies official vendor SDK DLLs from a local verified source directory
/// (such as another isolated port or legacy install) into `<target_runtime_dir>/<subfolder>`.
/// Rejects any DLL that fails Authenticode vendor verification (and pinned SHA-256 for AMD FSR).
pub fn sync_verified_sdk_from_local_cache(
    sdk_id: &str,
    source_root: &Path,
    target_runtime_dir: &Path,
) -> std::io::Result<Vec<VendorDllVerification>> {
    let catalog = official_sdk_catalog();
    let Some(info) = catalog.into_iter().find(|item| item.id == sdk_id) else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("Unknown official SDK id: {sdk_id}"),
        ));
    };
    if !source_root.is_absolute()
        || path_has_link_component(source_root)?
        || !source_root.is_dir()
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Selected SDK source folder must be an absolute non-linked directory.",
        ));
    }
    let source_root = source_root.canonicalize()?;
    let src_sub = source_root.join(&info.subfolder);
    if !src_sub.is_dir() || path_has_link_component(&src_sub)? {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("Source SDK folder not found: {}", src_sub.display()),
        ));
    }

    let dst_sub = target_runtime_dir.join(&info.subfolder);
    fs::create_dir_all(&dst_sub)?;

    let mut verified = Vec::new();
    for dll in &info.exact_dlls {
        let src_file = src_sub.join(dll);
        let meta = match fs::symlink_metadata(&src_file) {
            Ok(meta)
                if meta.is_file()
                    && !meta.file_type().is_symlink()
                    && !is_reparse_point(&meta) => meta,
            Ok(_) => {
                verified.push(VendorDllVerification {
                    file_name: dll.clone(),
                    sha256: String::new(),
                    hash_matched: false,
                    authenticode: security::verify_authenticode(&src_file),
                    trusted: false,
                });
                continue;
            }
            Err(_) => continue,
        };
        let _ = meta;
        let sha256 = security::sha256_file(&src_file)?;
        let authenticode = security::verify_authenticode(&src_file);
        let pinned_sha = AMD_FSR_PINNED_DLLS
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(dll))
            .map(|(_, sha)| *sha);
        let hash_matched = pinned_sha.is_none_or(|exp| sha256.eq_ignore_ascii_case(exp));
        let vendor_ok = match info.vendor.as_str() {
            "Microsoft" => authenticode.is_microsoft_signed(),
            "NVIDIA" => authenticode.is_nvidia_signed(),
            "AMD" => authenticode.is_amd_signed(),
            _ => false,
        };
        let trusted = hash_matched && vendor_ok;
        if trusted {
            fs::copy(&src_file, dst_sub.join(dll))?;
        }
        verified.push(VendorDllVerification {
            file_name: dll.clone(),
            sha256,
            hash_matched,
            authenticode,
            trusted,
        });
    }

    if verified.is_empty() || !verified.iter().any(|v| v.trusted) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "No Authenticode-verified official vendor DLLs were found in the selected source.",
        ));
    }
    Ok(verified)
}

/// Verifies an AMD FidelityFX DLL against its pinned SHA-256 and Win32 Authenticode AMD/WHQL signer.
pub fn verify_amd_fsr_dll(path: &Path, expected_sha256: &str) -> std::io::Result<VendorDllVerification> {
    let sha256 = security::sha256_file(path)?;
    let hash_matched = sha256.eq_ignore_ascii_case(expected_sha256);
    let authenticode = security::verify_authenticode(path);
    let trusted = hash_matched && authenticode.is_amd_signed();
    Ok(VendorDllVerification {
        file_name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string(),
        sha256,
        hash_matched,
        authenticode,
        trusted,
    })
}

/// Mirrors a verified SDK from `source_runtime_dir` into the shared SDK pool (`%LOCALAPPDATA%\HiVE Station\sdks\`)
/// so every other installed port automatically inherits verified vendor DLLs without re-downloading.
pub fn mirror_sdk_to_shared_pool(sdk_id: &str, source_runtime_dir: &Path, roots: &StationRoots) {
    let shared = roots.shared_sdks();
    if source_runtime_dir == shared {
        return;
    }
    let _ = fs::create_dir_all(&shared);
    let _ = sync_verified_sdk_from_local_cache(sdk_id, source_runtime_dir, &shared);
    // Also mirror optional WHQL nvngx_dlssg.dll inside streamline/ if present and NVIDIA-signed.
    if sdk_id == "nvidia-streamline" {
        let src_g = source_runtime_dir.join("streamline").join("nvngx_dlssg.dll");
        let dst_g = shared.join("streamline").join("nvngx_dlssg.dll");
        if src_g.is_file()
            && !dst_g.is_file()
            && security::verify_authenticode(&src_g).is_nvidia_signed()
        {
            let _ = fs::create_dir_all(shared.join("streamline"));
            let _ = fs::copy(&src_g, &dst_g);
        }
    }
}

/// Ensures `target_runtime_dir` receives all verified official SDKs (`D3D12`, `dlss`, `streamline`, `fsr`)
/// already installed in `%LOCALAPPDATA%\HiVE Station\sdks\` (or in any sibling port / legacy install),
/// re-verifying Authenticode + pinned SHA-256 on copy. Strictly local/offline.
pub fn ensure_port_sdks_from_shared_pool(
    roots: &StationRoots,
    target_runtime_dir: &Path,
) -> OfficialSdkStatus {
    let mut current = inspect_port_sdks(target_runtime_dir);
    if current.has_agility_d3d12
        && current.has_dlss
        && current.has_dlss_g
        && current.has_dlss_d
        && current.has_streamline
        && current.has_amd_fsr
    {
        return current;
    }

    let shared = roots.shared_sdks();
    let _ = fs::create_dir_all(&shared);
    let shared_status = inspect_port_sdks(&shared);

    // Seed shared pool from existing sibling ports or legacy installs if any SDK is missing in `sdks/`.
    if !(shared_status.has_agility_d3d12
        && shared_status.has_dlss
        && shared_status.has_streamline
        && shared_status.has_amd_fsr)
    {
        let mut donors = Vec::new();
        if let Ok(entries) = fs::read_dir(roots.ports()) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    donors.push(p);
                }
            }
        }
        if let Some(local_app) = resolve_effective_local_app_data() {
            donors.push(local_app.join("HiveQueen").join("Ports").join("hivequeen-victory"));
            donors.push(local_app.join("HiveQueen-Larp"));
        }

        for sdk_id in ["agility-d3d12", "nvidia-dlss", "nvidia-streamline", "amd-fsr"] {
            let need = match sdk_id {
                "agility-d3d12" => !inspect_port_sdks(&shared).has_agility_d3d12,
                "nvidia-dlss" => {
                    let s = inspect_port_sdks(&shared);
                    !s.has_dlss || !s.has_dlss_g || !s.has_dlss_d
                }
                "nvidia-streamline" => !inspect_port_sdks(&shared).has_streamline,
                "amd-fsr" => !inspect_port_sdks(&shared).has_amd_fsr,
                _ => false,
            };
            if !need {
                continue;
            }
            for donor in &donors {
                if donor == &shared {
                    continue;
                }
                if sync_verified_sdk_from_local_cache(sdk_id, donor, &shared).is_ok() {
                    if sdk_id == "nvidia-streamline" {
                        let dg = donor.join("streamline").join("nvngx_dlssg.dll");
                        let sg = shared.join("streamline").join("nvngx_dlssg.dll");
                        if dg.is_file()
                            && !sg.is_file()
                            && security::verify_authenticode(&dg).is_nvidia_signed()
                        {
                            let _ = fs::copy(&dg, &sg);
                        }
                    }
                    break;
                }
            }
        }
    }

    if target_runtime_dir == shared {
        return inspect_port_sdks(target_runtime_dir);
    }

    let _ = fs::create_dir_all(target_runtime_dir);
    if !current.has_agility_d3d12 {
        let _ = sync_verified_sdk_from_local_cache("agility-d3d12", &shared, target_runtime_dir);
    }
    if !current.has_dlss || !current.has_dlss_g || !current.has_dlss_d {
        let _ = sync_verified_sdk_from_local_cache("nvidia-dlss", &shared, target_runtime_dir);
    }
    if !current.has_streamline {
        let _ =
            sync_verified_sdk_from_local_cache("nvidia-streamline", &shared, target_runtime_dir);
        let sg = shared.join("streamline").join("nvngx_dlssg.dll");
        let tg = target_runtime_dir.join("streamline").join("nvngx_dlssg.dll");
        if sg.is_file()
            && !tg.is_file()
            && security::verify_authenticode(&sg).is_nvidia_signed()
        {
            let _ = fs::create_dir_all(target_runtime_dir.join("streamline"));
            let _ = fs::copy(&sg, &tg);
        }
    }
    if !current.has_amd_fsr {
        let _ = sync_verified_sdk_from_local_cache("amd-fsr", &shared, target_runtime_dir);
    }

    current = inspect_port_sdks(target_runtime_dir);
    current
}

/// Explicit user-triggered online installer dispatcher for all 4 official vendor SDK packs.
/// Zero background network calls: runs only when invoked directly by user action.
pub fn install_official_sdk(
    sdk_id: &str,
    target_runtime_dir: &Path,
    fallback_cache_root: Option<&Path>,
) -> Result<SdkInstallResult, String> {
    match sdk_id {
        "agility-d3d12" => install_agility_d3d12_online(target_runtime_dir, fallback_cache_root),
        "nvidia-dlss" => install_nvidia_dlss_online(target_runtime_dir, fallback_cache_root),
        "nvidia-streamline" => {
            install_nvidia_streamline_online(target_runtime_dir, fallback_cache_root)
        }
        "amd-fsr" => install_amd_fsr_online(target_runtime_dir, fallback_cache_root),
        _ => Err(format!("ID de SDK oficial desconhecido: {sdk_id}")),
    }
}

/// Downloads and installs official Microsoft D3D12 Agility SDK 1.620.2 (`D3D12Core.dll`,
/// `d3d12SDKLayers.dll`) into `<target_runtime_dir>\D3D12\`, enforcing exact pinned archive
/// SHA-256 and Microsoft Win32 Authenticode verification (fail closed).
pub fn install_agility_d3d12_online(
    target_runtime_dir: &Path,
    fallback_cache_root: Option<&Path>,
) -> Result<SdkInstallResult, String> {
    let dest = target_runtime_dir.join("D3D12");
    let mut log = Vec::new();

    if AGILITY_DLLS.iter().all(|dll| dest.join(dll).is_file()) {
        let core = dest.join("D3D12Core.dll");
        let core_auth = security::verify_authenticode(&core);
        if core_auth.is_microsoft_signed() {
            let mut files = Vec::new();
            for dll in AGILITY_DLLS {
                let p = dest.join(dll);
                let sha = security::sha256_file(&p).map_err(|e| e.to_string())?;
                let auth = security::verify_authenticode(&p);
                let trusted = auth.is_microsoft_signed();
                files.push(VendorDllVerification {
                    file_name: (*dll).to_string(),
                    sha256: sha,
                    hash_matched: true,
                    authenticode: auth,
                    trusted,
                });
            }
            log.push(format!(
                "[D3D12] Microsoft D3D12 Agility SDK {AGILITY_PACKAGE_VERSION} já instalado e verificado."
            ));
            return Ok(SdkInstallResult {
                sdk_id: "agility-d3d12".into(),
                destination: dest,
                files,
                log,
            });
        }
    }

    let temp_dir = TempDirGuard::new("hive-agility")?;
    let nupkg_zip = temp_dir.path.join("agility.zip");
    let staging = temp_dir.path.join("extracted");

    log.push(format!(
        "[D3D12] Baixando Microsoft D3D12 Agility SDK {AGILITY_PACKAGE_VERSION} oficial (api.nuget.org)..."
    ));
    let downloaded = winhttp_download_https(AGILITY_PACKAGE_URL, 64 * 1024 * 1024, None);
    let bytes = match downloaded {
        Ok(data) => data,
        Err(err) => {
            if let Some(cache_root) = fallback_cache_root {
                log.push(format!(
                    "[OFFLINE][D3D12] Falha de rede ({err}); tentando cache local verificado..."
                ));
                let files =
                    sync_verified_sdk_from_local_cache("agility-d3d12", cache_root, target_runtime_dir)
                        .map_err(|e| format!("Falha ao baixar Agility SDK ({err}) e cache indisponível: {e}"))?;
                log.push("[OK] D3D12 Agility SDK restaurado a partir do cache local assinado.".into());
                return Ok(SdkInstallResult {
                    sdk_id: "agility-d3d12".into(),
                    destination: dest,
                    files,
                    log,
                });
            }
            return Err(format!(
                "Falha ao baixar Microsoft D3D12 Agility SDK {AGILITY_PACKAGE_VERSION}: {err}"
            ));
        }
    };

    fs::write(&nupkg_zip, &bytes)
        .map_err(|e| format!("Falha ao gravar pacote Agility SDK temporário: {e}"))?;

    let archive_sha = security::sha256_file(&nupkg_zip)
        .map_err(|e| format!("Falha ao calcular SHA-256 do Agility SDK: {e}"))?;
    if !archive_sha.eq_ignore_ascii_case(AGILITY_PACKAGE_SHA256) {
        let _ = fs::remove_file(&nupkg_zip);
        return Err(format!(
            "BLOQUEADO: SHA-256 do Agility SDK diverge do oficial esperado (obtido {archive_sha}, esperado {AGILITY_PACKAGE_SHA256})."
        ));
    }
    log.push(format!(
        "[SHA-256 OK] Pacote NuGet verificado ({}).",
        short_hash(&archive_sha)
    ));

    extract_zip_native_tar(&nupkg_zip, &staging, false)?;
    fs::create_dir_all(&dest)
        .map_err(|e| format!("Falha ao criar pasta D3D12 de destino: {e}"))?;

    let mut verified_files = Vec::new();
    let mut staged_pairs = Vec::new();
    for dll in AGILITY_DLLS {
        let preferred = staging
            .join("build")
            .join("native")
            .join("bin")
            .join("x64")
            .join(dll);
        let src_dll = if preferred.is_file() {
            preferred
        } else {
            find_file_recursive(&staging, dll, &["x64"], &[]).ok_or_else(|| {
                format!("{dll} não encontrada dentro do pacote oficial Microsoft.Direct3D.D3D12.")
            })?
        };
        let sha256 = security::sha256_file(&src_dll).map_err(|e| e.to_string())?;
        let auth = security::verify_authenticode(&src_dll);
        let trusted = auth.is_microsoft_signed();
        log.push(format!(
            "[AUTHENTICODE] {dll} -> {:?} ({})",
            auth.status, auth.signer
        ));
        if !trusted {
            return Err(format!(
                "BLOQUEADO: assinatura Authenticode Microsoft inválida em {dll} ({:?}, {}).",
                auth.status, auth.signer
            ));
        }
        staged_pairs.push((src_dll, dest.join(dll)));
        verified_files.push(VendorDllVerification {
            file_name: (*dll).to_string(),
            sha256,
            hash_matched: true,
            authenticode: auth,
            trusted,
        });
    }

    for (src, dst) in staged_pairs {
        fs::copy(&src, &dst)
            .map_err(|e| format!("Falha ao instalar {} em {}: {e}", src.display(), dst.display()))?;
    }

    log.push(format!(
        "[OK] Microsoft D3D12 Agility SDK {AGILITY_PACKAGE_VERSION} instalado e verificado em {}.",
        dest.display()
    ));
    Ok(SdkInstallResult {
        sdk_id: "agility-d3d12".into(),
        destination: dest,
        files: verified_files,
        log,
    })
}

/// Downloads official `nvngx_dlss.dll` from `NVIDIA/DLSS` and scans the local NVIDIA DriverStore
/// for WHQL `nvngx_dlssg.dll` (Frame Gen) and `nvngx_dlssd.dll` (Ray Reconstruction).
/// Every deployed DLL must pass Win32 Authenticode verification (NVIDIA / Microsoft WHQL).
pub fn install_nvidia_dlss_online(
    target_runtime_dir: &Path,
    fallback_cache_root: Option<&Path>,
) -> Result<SdkInstallResult, String> {
    let dest = target_runtime_dir.join("dlss");
    let temp_dir = TempDirGuard::new("hive-dlss")?;
    let mut log = Vec::new();
    let mut files = Vec::new();

    fs::create_dir_all(&dest)
        .map_err(|e| format!("Falha ao criar pasta dlss de destino: {e}"))?;

    // 1. Official nvngx_dlss.dll from NVIDIA/DLSS GitHub (or local verified cache on offline error).
    let tmp_dlss = temp_dir.path.join("nvngx_dlss.dll");
    log.push("[DLSS] Baixando nvngx_dlss.dll oficial de github.com/NVIDIA/DLSS...".into());
    match winhttp_download_https(DLSS_OFFICIAL_URL, 128 * 1024 * 1024, None) {
        Ok(bytes) => {
            fs::write(&tmp_dlss, &bytes)
                .map_err(|e| format!("Falha ao gravar nvngx_dlss.dll temporária: {e}"))?;
        }
        Err(err) => {
            let cached = fallback_cache_root.map(|r| r.join("dlss").join("nvngx_dlss.dll"));
            if let Some(cached_path) = cached.filter(|p| p.is_file()) {
                log.push(format!(
                    "[OFFLINE][DLSS] Falha de rede ({err}); usando cache local: {}",
                    cached_path.display()
                ));
                fs::copy(&cached_path, &tmp_dlss)
                    .map_err(|e| format!("Falha ao copiar cache local nvngx_dlss.dll: {e}"))?;
            } else {
                return Err(format!("Falha ao baixar nvngx_dlss.dll oficial: {err}"));
            }
        }
    }

    let report = verify_nvidia_or_discard(&tmp_dlss, &mut log)?;
    fs::copy(&tmp_dlss, dest.join("nvngx_dlss.dll"))
        .map_err(|e| format!("Falha ao instalar nvngx_dlss.dll: {e}"))?;
    files.push(report);
    log.push(format!("[OK] Instalado: {}", dest.join("nvngx_dlss.dll").display()));

    // 2. WHQL nvngx_dlssg.dll (Frame Generation) from local NVIDIA DriverStore or fallback cache.
    let cached_g = fallback_cache_root.map(|r| r.join("dlss").join("nvngx_dlssg.dll"));
    if let Some(src_g) = find_in_nvidia_driver_store(&["nvngx_dlssg.dll"])
        .or_else(|| cached_g.filter(|p| p.is_file()))
    {
        let tmp_g = temp_dir.path.join("nvngx_dlssg.dll");
        fs::copy(&src_g, &tmp_g)
            .map_err(|e| format!("Falha ao copiar nvngx_dlssg.dll: {e}"))?;
        match verify_nvidia_or_discard(&tmp_g, &mut log) {
            Ok(report) => {
                fs::copy(&tmp_g, dest.join("nvngx_dlssg.dll"))
                    .map_err(|e| format!("Falha ao instalar nvngx_dlssg.dll: {e}"))?;
                log.push(format!(
                    "[OK] nvngx_dlssg.dll (Frame Gen) instalada de {}.",
                    src_g.display()
                ));
                files.push(report);
            }
            Err(err) => {
                log.push(format!("[AVISO] nvngx_dlssg.dll descartada: {err}"));
            }
        }
    } else {
        log.push(
            "[AVISO] nvngx_dlssg.dll não encontrada no DriverStore local (driver NVIDIA atualizado instalado?)."
                .into(),
        );
    }

    // 3. WHQL nvngx_dlssd.dll (Ray Reconstruction) from local NVIDIA DriverStore or fallback cache.
    let cached_d = fallback_cache_root.map(|r| r.join("dlss").join("nvngx_dlssd.dll"));
    if let Some(src_d) = find_in_nvidia_driver_store(&[
        "ngx-builtins\\nvngx_dlssd.dll",
        "nvngx_dlssd.dll",
    ])
    .or_else(|| cached_d.filter(|p| p.is_file()))
    {
        let tmp_d = temp_dir.path.join("nvngx_dlssd.dll");
        fs::copy(&src_d, &tmp_d)
            .map_err(|e| format!("Falha ao copiar nvngx_dlssd.dll: {e}"))?;
        match verify_nvidia_or_discard(&tmp_d, &mut log) {
            Ok(report) => {
                fs::copy(&tmp_d, dest.join("nvngx_dlssd.dll"))
                    .map_err(|e| format!("Falha ao instalar nvngx_dlssd.dll: {e}"))?;
                log.push(format!(
                    "[OK] nvngx_dlssd.dll (Ray Reconstruction) instalada de {}.",
                    src_d.display()
                ));
                files.push(report);
            }
            Err(err) => {
                log.push(format!("[AVISO] nvngx_dlssd.dll descartada: {err}"));
            }
        }
    } else {
        log.push(
            "[AVISO] nvngx_dlssd.dll não encontrada no DriverStore local.".into(),
        );
    }

    Ok(SdkInstallResult {
        sdk_id: "nvidia-dlss".into(),
        destination: dest,
        files,
        log,
    })
}

/// Downloads the latest official x64 NVIDIA Streamline SDK release from
/// `NVIDIAGameWorks/Streamline`, extracts the 6 official `sl.*.dll` libraries, verifies each with
/// Win32 Authenticode (NVIDIA / Microsoft WHQL), and copies WHQL `nvngx_dlssg.dll` if available.
pub fn install_nvidia_streamline_online(
    target_runtime_dir: &Path,
    fallback_cache_root: Option<&Path>,
) -> Result<SdkInstallResult, String> {
    let dest = target_runtime_dir.join("streamline");
    let temp_dir = TempDirGuard::new("hive-streamline")?;
    let mut log = Vec::new();
    let mut files = Vec::new();

    fs::create_dir_all(&dest)
        .map_err(|e| format!("Falha ao criar pasta streamline de destino: {e}"))?;

    log.push("[STREAMLINE] Consultando última release x64 em NVIDIAGameWorks/Streamline...".into());
    let zip_path_opt = match fetch_streamline_release_zip(&temp_dir.path, &mut log) {
        Ok(path) => Some(path),
        Err(err) => {
            if let Some(cache_root) = fallback_cache_root
                && cache_root.join("streamline").is_dir()
                && STREAMLINE_DLLS
                    .iter()
                    .all(|d| cache_root.join("streamline").join(d).is_file())
            {
                log.push(format!(
                    "[OFFLINE][STREAMLINE] Falha de rede ({err}); usando cache local assinado."
                ));
                None
            } else {
                return Err(format!("Falha ao baixar NVIDIA Streamline SDK: {err}"));
            }
        }
    };

    if let Some(zip_path) = zip_path_opt {
        let staging = temp_dir.path.join("extracted");
        extract_zip_native_tar(&zip_path, &staging, false)?;
        let _ = fs::remove_file(&zip_path);

        for dll in STREAMLINE_DLLS {
            let tmp_dll = temp_dir.path.join(dll);
            let src_opt = if dll.eq_ignore_ascii_case("sl.dlss_g.dll") {
                find_nvidia_ngx_override_sl_dlss_g()
                    .or_else(|| find_streamline_dll_in_staging(&staging, dll))
            } else {
                find_streamline_dll_in_staging(&staging, dll)
            };
            let copied = src_opt.is_some_and(|entry| fs::copy(&entry, &tmp_dll).is_ok());

            if !copied {
                log.push(format!("[AVISO][STREAMLINE] {dll} não encontrada no pacote."));
                continue;
            }
            match verify_nvidia_or_discard(&tmp_dll, &mut log) {
                Ok(report) => {
                    fs::copy(&tmp_dll, dest.join(dll))
                        .map_err(|e| format!("Falha ao instalar {dll}: {e}"))?;
                    files.push(report);
                }
                Err(err) => {
                    log.push(format!("[BLOQUEADO][STREAMLINE] {dll}: {err}"));
                }
            }
        }
    } else if let Some(cache_root) = fallback_cache_root {
        let cached_files =
            sync_verified_sdk_from_local_cache("nvidia-streamline", cache_root, target_runtime_dir)
                .map_err(|e| format!("Cache local Streamline inválido: {e}"))?;
        files.extend(cached_files);
    }

    // Copy WHQL nvngx_dlssg.dll into streamline\ too when available (parity with OfficialComponentsService.cs).
    let dlss_g_src = {
        let port_g = target_runtime_dir.join("dlss").join("nvngx_dlssg.dll");
        let cache_g = fallback_cache_root.map(|r| r.join("streamline").join("nvngx_dlssg.dll"));
        if port_g.is_file() {
            Some(port_g)
        } else {
            cache_g.filter(|p| p.is_file())
        }
    };
    if let Some(src_g) = dlss_g_src {
        let tmp_g = temp_dir.path.join("nvngx_dlssg.dll");
        if fs::copy(&src_g, &tmp_g).is_ok()
            && let Ok(report) = verify_nvidia_or_discard(&tmp_g, &mut log)
            && fs::copy(&tmp_g, dest.join("nvngx_dlssg.dll")).is_ok()
        {
            files.push(report);
        }
    }

    let core_verified = STREAMLINE_DLLS
        .iter()
        .filter(|name| {
            files
                .iter()
                .any(|f| f.trusted && f.file_name.eq_ignore_ascii_case(name))
        })
        .count();
    if core_verified < 5 {
        return Err(format!(
            "Apenas {core_verified}/{} DLLs oficiais do Streamline passaram na verificação Authenticode.",
            STREAMLINE_DLLS.len()
        ));
    }

    log.push(format!(
        "[OK] NVIDIA Streamline SDK x64 ({core_verified}/{} DLLs) instalado e validado em {}.",
        STREAMLINE_DLLS.len(),
        dest.display()
    ));
    Ok(SdkInstallResult {
        sdk_id: "nvidia-streamline".into(),
        destination: dest,
        files,
        log,
    })
}

/// Downloads and installs the 3 pinned AMD FidelityFX SDK 2.4.0 signed DLLs into
/// `<target_runtime_dir>\fsr\`, enforcing dual verification: exact pinned SHA-256 AND
/// AMD/WHQL Win32 Authenticode signature (fail closed).
pub fn install_amd_fsr_online(
    target_runtime_dir: &Path,
    fallback_cache_root: Option<&Path>,
) -> Result<SdkInstallResult, String> {
    let dest = target_runtime_dir.join("fsr");
    let temp_dir = TempDirGuard::new("hive-fsr")?;
    let mut log = Vec::new();
    let mut files = Vec::new();

    fs::create_dir_all(&dest)
        .map_err(|e| format!("Falha ao criar pasta fsr de destino: {e}"))?;

    for (file_name, expected_sha) in AMD_FSR_PINNED_DLLS {
        let dest_path = dest.join(file_name);
        if dest_path.is_file()
            && let Ok(existing) = verify_amd_fsr_dll(&dest_path, expected_sha)
            && existing.trusted
        {
            log.push(format!("[FSR] Já instalada e verificada: {file_name}"));
            files.push(existing);
            continue;
        }

        let tmp_path = temp_dir.path.join(file_name);
        let url = format!("{AMD_FFX_BASE_URL}/{file_name}");
        log.push(format!(
            "[FSR] Baixando {file_name} oficial de GPUOpen-LibrariesAndSDKs/FidelityFX-SDK..."
        ));
        match winhttp_download_https(&url, 64 * 1024 * 1024, None) {
            Ok(bytes) => {
                fs::write(&tmp_path, &bytes)
                    .map_err(|e| format!("Falha ao gravar {file_name} temporária: {e}"))?;
            }
            Err(err) => {
                let cached = fallback_cache_root.map(|r| r.join("fsr").join(file_name));
                if let Some(cached_path) = cached.filter(|p| p.is_file()) {
                    log.push(format!(
                        "[OFFLINE][FSR] Falha de rede ({err}); usando cache local: {}",
                        cached_path.display()
                    ));
                    fs::copy(&cached_path, &tmp_path)
                        .map_err(|e| format!("Falha ao copiar cache local {file_name}: {e}"))?;
                } else {
                    return Err(format!("Falha ao baixar {file_name} oficial: {err}"));
                }
            }
        }

        let report = verify_amd_fsr_dll(&tmp_path, expected_sha)
            .map_err(|e| format!("Falha ao verificar {file_name}: {e}"))?;
        if !report.hash_matched {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!(
                "BLOQUEADO: SHA-256 divergente em {file_name} (obtido {}, esperado {expected_sha}).",
                short_hash(&report.sha256)
            ));
        }
        if !report.trusted {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!(
                "BLOQUEADO: assinatura Authenticode AMD inválida em {file_name} ({:?}, {}).",
                report.authenticode.status, report.authenticode.signer
            ));
        }

        log.push(format!(
            "[AUTHENTICODE+SHA256] {file_name} -> {:?} ({}) [SHA-256 OK]",
            report.authenticode.status, report.authenticode.signer
        ));
        fs::copy(&tmp_path, &dest_path)
            .map_err(|e| format!("Falha ao instalar {file_name}: {e}"))?;
        files.push(report);
    }

    log.push(format!(
        "[OK] AMD FidelityFX SDK 2.4.0 oficial instalado e validado em {}.",
        dest.display()
    ));
    Ok(SdkInstallResult {
        sdk_id: "amd-fsr".into(),
        destination: dest,
        files,
        log,
    })
}

fn verify_nvidia_or_discard(
    dll_path: &Path,
    log: &mut Vec<String>,
) -> Result<VendorDllVerification, String> {
    let file_name = dll_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let sha256 = security::sha256_file(dll_path).map_err(|e| e.to_string())?;
    let authenticode = security::verify_authenticode(dll_path);
    let trusted = authenticode.is_nvidia_signed();
    log.push(format!(
        "[AUTHENTICODE] {file_name} -> {:?} ({})",
        authenticode.status, authenticode.signer
    ));
    if !trusted {
        let _ = fs::remove_file(dll_path);
        return Err(format!(
            "Assinatura NVIDIA/WHQL inválida em {file_name} ({:?}, {}) — arquivo descartado.",
            authenticode.status, authenticode.signer
        ));
    }
    Ok(VendorDllVerification {
        file_name,
        sha256,
        hash_matched: true,
        authenticode,
        trusted,
    })
}

fn fetch_streamline_release_zip(temp_dir: &Path, log: &mut Vec<String>) -> Result<PathBuf, String> {
    let json_bytes = winhttp_download_https(
        STREAMLINE_API_URL,
        4 * 1024 * 1024,
        Some("application/vnd.github+json"),
    )?;
    let doc: Value = serde_json::from_slice(&json_bytes)
        .map_err(|e| format!("JSON inválido da API GitHub Streamline: {e}"))?;
    let (asset_name, download_url) = pick_streamline_x64_asset(&doc)
        .ok_or_else(|| "Nenhum pacote ZIP x64 encontrado na última release do Streamline.".to_string())?;
    log.push(format!("[STREAMLINE] Baixando {asset_name}..."));
    let zip_path = temp_dir.join(sanitize_asset_filename(&asset_name));
    winhttp_download_https_to_file(&download_url, &zip_path, 640 * 1024 * 1024, None)?;
    Ok(zip_path)
}

fn pick_streamline_x64_asset(doc: &Value) -> Option<(String, String)> {
    let assets = doc.get("assets")?.as_array()?;
    for asset in assets {
        let name = asset.get("name").and_then(Value::as_str).unwrap_or("");
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".zip") && !lower.contains("aarch64") && !lower.contains("arm64") {
            let url = asset
                .get("browser_download_url")
                .and_then(Value::as_str)?;
            if url.starts_with("https://") {
                return Some((name.to_string(), url.to_string()));
            }
        }
    }
    None
}

fn sanitize_asset_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let cleaned: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if cleaned.is_empty() {
        "download.zip".to_string()
    } else {
        cleaned
    }
}

fn find_streamline_dll_in_staging(staging: &Path, dll_name: &str) -> Option<PathBuf> {
    find_file_recursive(
        staging,
        dll_name,
        &["x64"],
        &["debug", "development", "develop"],
    )
    .or_else(|| find_file_recursive(staging, dll_name, &["x64"], &[]))
}

fn find_file_recursive(
    dir: &Path,
    target_name: &str,
    must_contain_ci: &[&str],
    exclude_ci: &[&str],
) -> Option<PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() || is_reparse_point(&meta) {
                continue;
            }
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !name.eq_ignore_ascii_case(target_name) {
                    continue;
                }
                let full_lower = path.to_string_lossy().to_ascii_lowercase();
                if must_contain_ci.iter().all(|m| full_lower.contains(m))
                    && !exclude_ci.iter().any(|ex| full_lower.contains(ex))
                {
                    return Some(path);
                }
            }
        }
    }
    None
}

fn find_in_nvidia_driver_store(relative_candidates: &[&str]) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let win_dir = std::env::var_os("SystemRoot")
            .or_else(|| std::env::var_os("WINDIR"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let repo = win_dir
            .join("System32")
            .join("DriverStore")
            .join("FileRepository");
        let Ok(entries) = fs::read_dir(&repo) else {
            return None;
        };
        let mut nv_dirs: Vec<(SystemTime, PathBuf)> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                if !name.starts_with("nv_") {
                    return None;
                }
                let meta = fs::symlink_metadata(e.path()).ok()?;
                if !meta.is_dir() || meta.file_type().is_symlink() || is_reparse_point(&meta) {
                    return None;
                }
                let modified = meta.modified().unwrap_or(UNIX_EPOCH);
                Some((modified, e.path()))
            })
            .collect();
        // Prefer the newest NVIDIA driver directory.
        nv_dirs.sort_by_key(|a| std::cmp::Reverse(a.0));
        for (_, dir) in nv_dirs {
            for rel in relative_candidates {
                let cand = dir.join(rel);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        let _ = relative_candidates;
        None
    }
}

fn find_nvidia_ngx_override_sl_dlss_g() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let program_data = std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        let ngx_base = program_data
            .join("NVIDIA")
            .join("NGX")
            .join("models")
            .join("dlss_override");
        if !ngx_base.is_dir() {
            return None;
        }
        find_file_recursive(&ngx_base, "sl.dlss_g.dll", &[], &[])
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn short_hash(hash: &str) -> &str {
    if hash.len() >= 12 {
        &hash[..12]
    } else {
        hash
    }
}

pub(crate) struct TempDirGuard {
    pub path: PathBuf,
}

impl TempDirGuard {
    pub fn new(prefix: &str) -> Result<Self, String> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&path)
            .map_err(|e| format!("Não foi possível criar pasta temporária: {e}"))?;
        Ok(Self { path })
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Shared native Windows WinHTTP HTTPS GET helper (zero external crates).
/// Enforces HTTPS-only requests and disallows HTTPS-to-HTTP redirects.
#[cfg(windows)]
pub(crate) fn winhttp_download_https(
    url: &str,
    max_bytes: usize,
    accept_header: Option<&str>,
) -> Result<Vec<u8>, String> {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
    const INTERNET_DEFAULT_HTTPS_PORT: u16 = 443;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const WINHTTP_OPTION_REDIRECT_POLICY: u32 = 88;
    const WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP: u32 = 1;
    const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
    const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;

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
        fn WinHttpSetOption(
            handle: *mut c_void,
            option: u32,
            buffer: *const c_void,
            buffer_len: u32,
        ) -> i32;
        fn WinHttpConnect(
            session: *mut c_void,
            server: *const u16,
            port: u16,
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
        fn WinHttpQueryHeaders(
            request: *mut c_void,
            info_level: u32,
            name: *const u16,
            buffer: *mut c_void,
            buffer_len: *mut u32,
            index: *mut u32,
        ) -> i32;
        fn WinHttpReadData(
            request: *mut c_void,
            buffer: *mut c_void,
            to_read: u32,
            read: *mut u32,
        ) -> i32;
        fn WinHttpCloseHandle(handle: *mut c_void) -> i32;
    }

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    let stripped = url
        .trim()
        .strip_prefix("https://")
        .ok_or_else(|| "URL deve usar HTTPS.".to_string())?;
    let (host, path) = match stripped.find('/') {
        Some(idx) => (&stripped[..idx], &stripped[idx..]),
        None => (stripped, "/"),
    };
    if host.is_empty() || host.contains(['\r', '\n', ' ']) {
        return Err("Host HTTPS inválido.".into());
    }

    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let agent = wide("HiVE-Station/0.3");
    let host_w = wide(host);
    let verb_w = wide("GET");
    let path_w = wide(path);
    let headers_w = accept_header.map(|accept| wide(&format!("Accept: {accept}\r\n")));

    unsafe {
        let session = Handle(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ));
        if session.0.is_null() {
            return Err("WinHttpOpen falhou.".into());
        }
        let _ = WinHttpSetTimeouts(session.0, 10_000, 15_000, 20_000, 120_000);

        let connect = Handle(WinHttpConnect(
            session.0,
            host_w.as_ptr(),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ));
        if connect.0.is_null() {
            return Err(format!("Falha ao conectar em {host}."));
        }

        let req = Handle(WinHttpOpenRequest(
            connect.0,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ));
        if req.0.is_null() {
            return Err("Falha ao abrir requisição HTTPS.".into());
        }

        let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        let _ = WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&raw const policy).cast(),
            std::mem::size_of::<u32>() as u32,
        );

        let (hdr_ptr, hdr_len) = match &headers_w {
            Some(h) => (h.as_ptr(), h.len().saturating_sub(1) as u32),
            None => (null(), 0),
        };
        if WinHttpSendRequest(req.0, hdr_ptr, hdr_len, null_mut(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err(format!("Sem resposta HTTPS de {host}."));
        }

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status_code).cast(),
            &raw mut status_len,
            null_mut(),
        ) == 0
            || status_code != 200
        {
            return Err(format!("HTTP {status_code} ao acessar {host}."));
        }

        let mut buf = Vec::new();
        let mut chunk = [0u8; 64 * 1024];
        loop {
            let mut read: u32 = 0;
            if WinHttpReadData(
                req.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &raw mut read,
            ) == 0
            {
                return Err("Erro durante download HTTPS.".into());
            }
            if read == 0 {
                break;
            }
            if buf.len().saturating_add(read as usize) > max_bytes {
                return Err("Download excedeu o limite seguro de tamanho.".into());
            }
            buf.extend_from_slice(&chunk[..read as usize]);
        }
        Ok(buf)
    }
}

#[cfg(windows)]
pub(crate) fn winhttp_download_https_to_file(
    url: &str,
    dest_path: &Path,
    max_bytes: usize,
    accept_header: Option<&str>,
) -> Result<u64, String> {
    use std::ffi::c_void;
    use std::io::Write;
    use std::ptr::{null, null_mut};

    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
    const INTERNET_DEFAULT_HTTPS_PORT: u16 = 443;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const WINHTTP_OPTION_REDIRECT_POLICY: u32 = 88;
    const WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP: u32 = 1;
    const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
    const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;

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
        fn WinHttpSetOption(
            handle: *mut c_void,
            option: u32,
            buffer: *const c_void,
            buffer_len: u32,
        ) -> i32;
        fn WinHttpConnect(
            session: *mut c_void,
            server: *const u16,
            port: u16,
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
        fn WinHttpQueryHeaders(
            request: *mut c_void,
            info_level: u32,
            name: *const u16,
            buffer: *mut c_void,
            buffer_len: *mut u32,
            index: *mut u32,
        ) -> i32;
        fn WinHttpReadData(
            request: *mut c_void,
            buffer: *mut c_void,
            to_read: u32,
            read: *mut u32,
        ) -> i32;
        fn WinHttpCloseHandle(handle: *mut c_void) -> i32;
    }

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    let stripped = url
        .trim()
        .strip_prefix("https://")
        .ok_or_else(|| "URL deve usar HTTPS.".to_string())?;
    let (host, path) = match stripped.find('/') {
        Some(idx) => (&stripped[..idx], &stripped[idx..]),
        None => (stripped, "/"),
    };
    if host.is_empty() || host.contains(['\r', '\n', ' ']) {
        return Err("Host HTTPS inválido.".into());
    }

    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let agent = wide("HiVE-Station/0.3");
    let host_w = wide(host);
    let verb_w = wide("GET");
    let path_w = wide(path);
    let headers_w = accept_header.map(|accept| wide(&format!("Accept: {accept}\r\n")));

    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Falha ao criar pasta de destino do download: {e}"))?;
    }
    let mut file = fs::File::create(dest_path)
        .map_err(|e| format!("Falha ao criar arquivo temporário de download: {e}"))?;

    unsafe {
        let session = Handle(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ));
        if session.0.is_null() {
            drop(file);
            let _ = fs::remove_file(dest_path);
            return Err("WinHttpOpen falhou.".into());
        }
        let _ = WinHttpSetTimeouts(session.0, 10_000, 15_000, 20_000, 180_000);

        let connect = Handle(WinHttpConnect(
            session.0,
            host_w.as_ptr(),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ));
        if connect.0.is_null() {
            drop(file);
            let _ = fs::remove_file(dest_path);
            return Err(format!("Falha ao conectar em {host}."));
        }

        let req = Handle(WinHttpOpenRequest(
            connect.0,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ));
        if req.0.is_null() {
            drop(file);
            let _ = fs::remove_file(dest_path);
            return Err("Falha ao abrir requisição HTTPS.".into());
        }

        let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        let _ = WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&raw const policy).cast(),
            std::mem::size_of::<u32>() as u32,
        );

        let (hdr_ptr, hdr_len) = match &headers_w {
            Some(h) => (h.as_ptr(), h.len().saturating_sub(1) as u32),
            None => (null(), 0),
        };
        if WinHttpSendRequest(req.0, hdr_ptr, hdr_len, null_mut(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            drop(file);
            let _ = fs::remove_file(dest_path);
            return Err(format!("Sem resposta HTTPS de {host}."));
        }

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status_code).cast(),
            &raw mut status_len,
            null_mut(),
        ) == 0
            || status_code != 200
        {
            drop(file);
            let _ = fs::remove_file(dest_path);
            return Err(format!("HTTP {status_code} ao acessar {host}."));
        }

        let mut total_written: usize = 0;
        let mut chunk = [0u8; 64 * 1024];
        loop {
            let mut read: u32 = 0;
            if WinHttpReadData(
                req.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &raw mut read,
            ) == 0
            {
                drop(file);
                let _ = fs::remove_file(dest_path);
                return Err("Erro durante download HTTPS.".into());
            }
            if read == 0 {
                break;
            }
            let next_total = total_written.saturating_add(read as usize);
            if next_total > max_bytes {
                drop(file);
                let _ = fs::remove_file(dest_path);
                return Err("Download excedeu o limite seguro de tamanho.".into());
            }
            if let Err(e) = file.write_all(&chunk[..read as usize]) {
                drop(file);
                let _ = fs::remove_file(dest_path);
                return Err(format!("Falha ao gravar download em disco: {e}"));
            }
            total_written = next_total;
        }
        if let Err(e) = file.flush() {
            drop(file);
            let _ = fs::remove_file(dest_path);
            return Err(format!("Falha ao finalizar arquivo de download: {e}"));
        }
        Ok(total_written as u64)
    }
}

#[cfg(not(windows))]
pub(crate) fn winhttp_download_https_to_file(
    _url: &str,
    _dest_path: &Path,
    _max_bytes: usize,
    _accept_header: Option<&str>,
) -> Result<u64, String> {
    Err("Download WinHTTP disponível apenas no Windows.".into())
}

#[cfg(not(windows))]
pub(crate) fn winhttp_download_https(
    _url: &str,
    _max_bytes: usize,
    _accept_header: Option<&str>,
) -> Result<Vec<u8>, String> {
    Err("Download WinHTTP disponível apenas no Windows.".into())
}

/// Validates archive entry names before invoking `tar.exe -xf` (blocks Zip Slip via absolute
/// paths, drive letters, alternate data streams, `..` traversal, backslashes and control chars).
pub(crate) fn validate_archive_entries(
    tar_exe: &Path,
    zip_path: &Path,
    no_window_flag: u32,
) -> Result<(), String> {
    let mut cmd = Command::new(tar_exe);
    #[cfg(windows)]
    {
        let _ = no_window_flag;
        cmd.creation_flags(no_window_flag);
    }
    #[cfg(not(windows))]
    let _ = no_window_flag;
    let out = cmd
        .arg("-tf")
        .arg(zip_path)
        .output()
        .map_err(|e| format!("Falha ao listar conteudo do ZIP com tar.exe: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "Falha ao validar conteudo do ZIP ({}): {}",
            out.status,
            stderr.trim()
        ));
    }
    let listing = String::from_utf8_lossy(&out.stdout);
    let mut total = 0usize;
    for raw_line in listing.lines() {
        let entry = raw_line.trim_end_matches('\r');
        if entry.is_empty() {
            continue;
        }
        total += 1;
        if total > 200_000 {
            return Err("ZIP contem entradas demais para extracao segura.".into());
        }
        if entry.starts_with('/')
            || entry.starts_with('\\')
            || entry.contains(':')
            || entry.contains('\\')
            || entry.chars().any(|c| c.is_control())
        {
            return Err("ZIP bloqueado: entrada com caminho absoluto ou caractere proibido.".into());
        }
        let segments: Vec<&str> = entry.split('/').collect();
        if segments
            .iter()
            .any(|seg| seg.is_empty() || *seg == "." || *seg == "..")
        {
            return Err("ZIP bloqueado: entrada com travessia de diretorio (..).".into());
        }
    }
    if total == 0 {
        return Err("ZIP vazio: nenhuma entrada encontrada.".into());
    }
    Ok(())
}

/// Rejects symlinks/reparse points and verifies every extracted file stays inside `dest_dir`.
pub(crate) fn verify_extracted_tree(dest_dir: &Path) -> Result<(), String> {
    let root = dest_dir
        .canonicalize()
        .map_err(|e| format!("Falha ao resolver pasta extraida: {e}"))?;
    let mut stack = vec![root.clone()];
    let mut inspected = 0usize;
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir)
            .map_err(|e| format!("Falha ao inspecionar pasta extraida: {e}"))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("Falha ao ler entrada extraida: {e}"))?;
            inspected += 1;
            if inspected > 200_000 {
                return Err("ZIP extraiu arquivos demais; extracao bloqueada.".into());
            }
            let path = entry.path();
            let meta = fs::symlink_metadata(&path)
                .map_err(|e| format!("Falha ao inspecionar item extraido: {e}"))?;
            if meta.file_type().is_symlink() || is_reparse_point(&meta) {
                return Err("ZIP bloqueado: link simbolico/reparse point extraido.".into());
            }
            let canonical = path
                .canonicalize()
                .map_err(|e| format!("Falha ao canonicalizar item extraido: {e}"))?;
            if !canonical.starts_with(&root) {
                return Err("ZIP bloqueado: arquivo extraido fora da pasta temporaria.".into());
            }
            if meta.is_dir() {
                stack.push(canonical);
            }
        }
    }
    Ok(())
}

/// Extracts a ZIP/NUPKG archive using the built-in Windows `System32\tar.exe` (zero extra crates).
pub(crate) fn extract_zip_native_tar(
    zip_path: &Path,
    dest_dir: &Path,
    strip_top: bool,
) -> Result<(), String> {
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Não foi possível criar pasta de extração: {e}"))?;
    let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let tar_exe = PathBuf::from(sys_root).join("System32").join("tar.exe");
    validate_archive_entries(&tar_exe, zip_path, CREATE_NO_WINDOW)?;
    let mut cmd = Command::new(&tar_exe);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.arg("-xf").arg(zip_path).arg("-C").arg(dest_dir);
    if strip_top {
        cmd.arg("--strip-components=1");
    }
    let out = cmd
        .output()
        .map_err(|e| format!("Falha ao iniciar tar.exe do Windows: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "Falha ao extrair arquivo ZIP ({}): {}",
            out.status,
            stderr.trim()
        ));
    }
    verify_extracted_tree(dest_dir)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamline_asset_picker_skips_arm64_and_selects_x64() {
        let sample = serde_json::json!({
            "assets": [
                {
                    "name": "streamline-sdk-v2.9.0-aarch64.zip",
                    "browser_download_url": "https://github.com/NVIDIAGameWorks/Streamline/releases/download/v2.9.0/streamline-sdk-v2.9.0-aarch64.zip"
                },
                {
                    "name": "streamline-sdk-v2.9.0.zip",
                    "browser_download_url": "https://github.com/NVIDIAGameWorks/Streamline/releases/download/v2.9.0/streamline-sdk-v2.9.0.zip"
                }
            ]
        });
        let (name, url) = pick_streamline_x64_asset(&sample).unwrap();
        assert_eq!(name, "streamline-sdk-v2.9.0.zip");
        assert!(url.starts_with("https://github.com/NVIDIAGameWorks/Streamline/"));
    }

    #[test]
    fn catalog_contains_all_four_official_sdks() {
        let cat = official_sdk_catalog();
        let ids: Vec<&str> = cat.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["agility-d3d12", "nvidia-dlss", "nvidia-streamline", "amd-fsr"]
        );
    }

    #[test]
    fn unknown_sdk_id_is_rejected() {
        let err = install_official_sdk("unknown-sdk", Path::new("nonexistent"), None).unwrap_err();
        assert!(err.contains("desconhecido"));
    }

    #[test]
    fn sanitize_filename_strips_traversal() {
        assert_eq!(
            sanitize_asset_filename("../../evil<file>.zip"),
            "evilfile.zip"
        );
    }
}
