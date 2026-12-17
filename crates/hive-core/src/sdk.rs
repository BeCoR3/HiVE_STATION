use crate::security::{self, AuthenticodeReport};
use serde::{Deserialize, Serialize};
use std::path::Path;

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
    /// WHQL NVIDIA DLSS Ray Reconstruction (`nvngx_dlssd.dll`, fixed in v2.5.1).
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
            integrity_check_pt: "Assinatura Authenticode Win32 obrigatória (Microsoft Corporation).".into(),
            integrity_check_en: "Mandatory Win32 Authenticode verification (Microsoft Corporation).".into(),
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

    let src_sub = source_root.join(&info.subfolder);
    if !src_sub.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("Source SDK folder not found: {}", src_sub.display()),
        ));
    }

    let dst_sub = target_runtime_dir.join(&info.subfolder);
    std::fs::create_dir_all(&dst_sub)?;

    let mut verified = Vec::new();
    for dll in &info.exact_dlls {
        let src_file = src_sub.join(dll);
        if !src_file.is_file() {
            continue;
        }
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
            std::fs::copy(&src_file, dst_sub.join(dll))?;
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
