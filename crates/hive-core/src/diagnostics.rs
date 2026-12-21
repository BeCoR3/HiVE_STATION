use crate::community::HardwareRig;
use crate::hardware;
use crate::paths::StationRoots;
use crate::sdk;
use crate::toolchain;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiagSeverity {
    Critical,
    Warn,
    Ok,
    Info,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticCheck {
    pub id: String,
    pub severity: DiagSeverity,
    pub category: String,
    pub title_pt: String,
    pub title_en: String,
    pub summary_pt: String,
    pub summary_en: String,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsReport {
    pub rig: HardwareRig,
    pub conflicting_overlays: Vec<String>,
    pub checks: Vec<DiagnosticCheck>,
    pub critical_count: usize,
    pub warn_count: usize,
    pub ok_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolchainToolStatus {
    pub name: String,
    pub available: bool,
    pub version: String,
    pub install_hint: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolchainReport {
    pub ready_to_build: bool,
    pub tools: Vec<ToolchainToolStatus>,
}

/// 100% opt-in, local read-only hardware + Windows + port bottleneck diagnostics.
/// Detects RTSS/Afterburner crash overlays, missing SDKs (incl. DLSS-D WHQL), RAM/VRAM headroom,
/// and runtime isolation writability. Never changes system settings silently.
pub fn run_performance_diagnostics(
    roots: &StationRoots,
    port_slug: Option<&str>,
    game_folder: Option<&Path>,
) -> DiagnosticsReport {
    let rig = hardware::detect_local_hardware_opt_in().unwrap_or_default();
    let mut checks = Vec::new();

    // 1. Conflicting overlays (RTSS / MSI Afterburner -> proven crash cause with D3D12 Agility 1.620.2)
    let conflicting_overlays = detect_running_overlays();
    if conflicting_overlays.is_empty() {
        checks.push(DiagnosticCheck {
            id: "overlays".into(),
            severity: DiagSeverity::Ok,
            category: "Estabilidade".into(),
            title_pt: "Nenhum overlay conflitante ativo".into(),
            title_en: "No conflicting overlay running".into(),
            summary_pt: "RTSS e MSI Afterburner não estão rodando agora.".into(),
            summary_en: "RTSS and MSI Afterburner are not running right now.".into(),
            detail: "Use o contador nativo F9 do port para evitar conflitos com D3D12Core.dll."
                .into(),
        });
    } else {
        let list = conflicting_overlays.join(", ");
        checks.push(DiagnosticCheck {
            id: "overlays".into(),
            severity: DiagSeverity::Critical,
            category: "Estabilidade".into(),
            title_pt: "Overlay conflitante detectado (risco de crash)".into(),
            title_en: "Conflicting overlay detected (crash risk)".into(),
            summary_pt: format!(
                "Detectado em execução: {list}. RTSSHooks64.dll colide com D3D12 Agility e derruba o jogo em poucos minutos."
            ),
            summary_en: format!(
                "Currently running: {list}. RTSSHooks64.dll conflicts with D3D12 Agility and crashes the game within minutes."
            ),
            detail: "Feche o RTSS/Afterburner ou adicione exceção para bogdy.exe/larp.exe e use F9."
                .into(),
        });
    }

    // 2. Hardware / VRAM & RAM check
    if rig.gpu.is_empty() {
        checks.push(DiagnosticCheck {
            id: "gpu".into(),
            severity: DiagSeverity::Info,
            category: "Hardware".into(),
            title_pt: "GPU não identificada automaticamente".into(),
            title_en: "GPU not detected automatically".into(),
            summary_pt: "Não foi possível ler o adaptador primário no registro.".into(),
            summary_en: "Could not read primary display adapter from the registry.".into(),
            detail: "Sem impacto na execução; escolha o preset manualmente.".into(),
        });
    } else {
        let vram_sev = if rig.vram_gb > 0 && rig.vram_gb < 8 {
            DiagSeverity::Warn
        } else {
            DiagSeverity::Ok
        };
        checks.push(DiagnosticCheck {
            id: "gpu".into(),
            severity: vram_sev,
            category: "Hardware".into(),
            title_pt: format!("GPU: {} ({} GB VRAM)", rig.gpu, rig.vram_gb),
            title_en: format!("GPU: {} ({} GB VRAM)", rig.gpu, rig.vram_gb),
            summary_pt: if vram_sev == DiagSeverity::Warn {
                "VRAM abaixo de 8 GB: recomendamos o Smart Preset 'Desempenho' com texturas reduzidas."
                    .into()
            } else {
                format!(
                    "Hardware adequado ({} · {} GB RAM).",
                    rig.cpu, rig.ram_gb
                )
            },
            summary_en: if vram_sev == DiagSeverity::Warn {
                "VRAM below 8 GB: use the 'Performance' Smart Preset with lowered texture detail."
                    .into()
            } else {
                format!("Hardware looks good ({} · {} GB RAM).", rig.cpu, rig.ram_gb)
            },
            detail: format!("Vendor: {} | CPU: {}", rig.gpu_vendor, rig.cpu),
        });
    }

    // 3. Game folder presence
    match game_folder {
        Some(folder) if folder.join("game_scarlett_master.exe").is_file() => {
            checks.push(DiagnosticCheck {
                id: "game-folder".into(),
                severity: DiagSeverity::Ok,
                category: "Jogo".into(),
                title_pt: "Pasta do GTA VI configurada".into(),
                title_en: "GTA VI folder configured".into(),
                summary_pt: "Executável game_scarlett_master.exe localizado com sucesso.".into(),
                summary_en: "game_scarlett_master.exe located successfully.".into(),
                detail: folder.display().to_string(),
            });
        }
        _ => {
            checks.push(DiagnosticCheck {
                id: "game-folder".into(),
                severity: DiagSeverity::Warn,
                category: "Jogo".into(),
                title_pt: "Pasta do GTA VI não configurada".into(),
                title_en: "GTA VI folder not configured".into(),
                summary_pt: "Selecione em Configurações a pasta que contém game_scarlett_master.exe."
                    .into(),
                summary_en: "Select the folder containing game_scarlett_master.exe in Settings."
                    .into(),
                detail: "HiVE Station nunca assume C:\\ automaticamente.".into(),
            });
        }
    }

    // 4. Selected port SDK readiness (D3D12 + DLSS/DLSS-D + Streamline / FSR)
    if let Some(slug) = port_slug
        && let Some(install_dir) = roots.port_install(slug)
    {
        let sdks = sdk::inspect_port_sdks(&install_dir);
        let is_nvidia = rig.gpu_vendor.eq_ignore_ascii_case("nvidia");
        if !sdks.has_agility_d3d12 {
            checks.push(DiagnosticCheck {
                id: "sdk-d3d12".into(),
                severity: DiagSeverity::Warn,
                category: "SDKs".into(),
                title_pt: "D3D12 Agility SDK 1.620 ausente nesta build".into(),
                title_en: "D3D12 Agility SDK 1.620 missing for this build".into(),
                summary_pt: "Instale o D3D12 Agility oficial na aba SDKs para máxima compatibilidade e estabilidade."
                    .into(),
                summary_en: "Install official D3D12 Agility in the SDKs tab for maximum stability."
                    .into(),
                detail: install_dir.join("D3D12").display().to_string(),
            });
        } else {
            checks.push(DiagnosticCheck {
                id: "sdk-d3d12".into(),
                severity: DiagSeverity::Ok,
                category: "SDKs".into(),
                title_pt: "D3D12 Agility SDK pronto".into(),
                title_en: "D3D12 Agility SDK ready".into(),
                summary_pt: "D3D12Core.dll presente na pasta isolada da build.".into(),
                summary_en: "D3D12Core.dll present in the build's isolated folder.".into(),
                detail: install_dir.join("D3D12").display().to_string(),
            });
        }

        if is_nvidia && (!sdks.has_dlss || !sdks.has_dlss_d || !sdks.has_streamline) {
            checks.push(DiagnosticCheck {
                id: "sdk-nvidia".into(),
                severity: DiagSeverity::Warn,
                category: "SDKs".into(),
                title_pt: "DLLs NVIDIA DLSS / Ray Reconstruction incompletas".into(),
                title_en: "NVIDIA DLSS / Ray Reconstruction DLLs incomplete".into(),
                summary_pt: "Sem nvngx_dlss.dll, nvngx_dlssd.dll (WHQL) e Streamline a imagem pode ficar borrada e o Frame Gen desativado."
                    .into(),
                summary_en: "Without nvngx_dlss.dll, nvngx_dlssd.dll (WHQL), and Streamline, image clarity and Frame Gen are limited."
                    .into(),
                detail: format!(
                    "DLSS: {} | DLSS-G: {} | DLSS-D: {} | Streamline: {}/6",
                    sdks.has_dlss, sdks.has_dlss_g, sdks.has_dlss_d, sdks.streamline_dll_count
                ),
            });
        } else if !is_nvidia && !sdks.has_amd_fsr {
            checks.push(DiagnosticCheck {
                id: "sdk-fsr".into(),
                severity: DiagSeverity::Info,
                category: "SDKs".into(),
                title_pt: "AMD FidelityFX FSR 3.1/4 não instalado nesta build".into(),
                title_en: "AMD FidelityFX FSR 3.1/4 not installed for this build".into(),
                summary_pt: "Você pode instalar as 3 DLLs assinadas da AMD com 1 clique na aba SDKs."
                    .into(),
                summary_en: "You can install the 3 AMD-signed DLLs with 1 click in the SDKs tab."
                    .into(),
                detail: install_dir.join("fsr").display().to_string(),
            });
        }
    }

    // 5. Runtime isolation check (%LOCALAPPDATA%\HiVE Station\)
    let writable = crate::paths::is_directory_writable(&roots.root);
    checks.push(DiagnosticCheck {
        id: "runtime-isolation".into(),
        severity: if writable {
            DiagSeverity::Ok
        } else {
            DiagSeverity::Critical
        },
        category: "Isolamento".into(),
        title_pt: if writable {
            "Isolamento em %LOCALAPPDATA% operacional"
        } else {
            "Pasta de dados sem permissão de escrita"
        }
        .into(),
        title_en: if writable {
            "%LOCALAPPDATA% isolation healthy"
        } else {
            "Runtime data folder is not writable"
        }
        .into(),
        summary_pt: "Funciona em conta padrão do Windows sem privilégios de Administrador.".into(),
        summary_en: "Runs cleanly on standard Windows accounts without Administrator rights."
            .into(),
        detail: roots.root.display().to_string(),
    });

    let critical_count = checks
        .iter()
        .filter(|c| c.severity == DiagSeverity::Critical)
        .count();
    let warn_count = checks
        .iter()
        .filter(|c| c.severity == DiagSeverity::Warn)
        .count();
    let ok_count = checks
        .iter()
        .filter(|c| c.severity == DiagSeverity::Ok)
        .count();

    DiagnosticsReport {
        rig,
        conflicting_overlays,
        checks,
        critical_count,
        warn_count,
        ok_count,
    }
}

/// Checks local build toolchain availability (`git`, `cargo`, `rustc`) strictly locally,
/// including zero-Admin portable tools installed in `%LOCALAPPDATA%\HiVE Station\tools\`.
pub fn check_toolchain() -> ToolchainReport {
    let git_bin = toolchain::resolve_git_exe().unwrap_or_else(|| PathBuf::from("git"));
    let cargo_bin = toolchain::resolve_cargo_exe();
    let rustc_bin = cargo_bin
        .as_ref()
        .and_then(|c| c.parent())
        .map(|dir| dir.join(if cfg!(windows) { "rustc.exe" } else { "rustc" }))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("rustc"));
    let cargo_path = cargo_bin.unwrap_or_else(|| PathBuf::from("cargo"));
    let rust_env = toolchain::portable_rust_env();

    let git = probe_command_path(
        "git",
        &git_bin,
        &["--version"],
        &[],
        "Instalar MinGit (Configurações · sem Admin)",
    );
    let rustc = probe_command_path(
        "rustc",
        &rustc_bin,
        &["--version"],
        &rust_env,
        "Instalar Rust Portátil (Configurações · sem Admin)",
    );
    let cargo = probe_command_path(
        "cargo",
        &cargo_path,
        &["--version"],
        &rust_env,
        "Instalar Rust Portátil (Configurações · sem Admin)",
    );

    let ready_to_build = git.available && rustc.available && cargo.available;
    ToolchainReport {
        ready_to_build,
        tools: vec![git, rustc, cargo],
    }
}

fn probe_command_path(
    display_name: &str,
    bin: &Path,
    args: &[&str],
    extra_env: &[(String, String)],
    install_hint: &str,
) -> ToolchainToolStatus {
    let mut cmd = Command::new(bin);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    match cmd.args(args).output() {
        Ok(out) if out.status.success() => ToolchainToolStatus {
            name: display_name.to_string(),
            available: true,
            version: String::from_utf8_lossy(&out.stdout).trim().to_string(),
            install_hint: install_hint.to_string(),
        },
        _ => ToolchainToolStatus {
            name: display_name.to_string(),
            available: false,
            version: "Ausente".into(),
            install_hint: install_hint.to_string(),
        },
    }
}

#[cfg(windows)]
fn detect_running_overlays() -> Vec<String> {
    let mut cmd = Command::new("tasklist");
    cmd.creation_flags(CREATE_NO_WINDOW);
    let output = match cmd.args(["/FO", "CSV", "/NH"]).output() {
        Ok(out) if out.status.success() => out,
        _ => return Vec::new(),
    };
    let text = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
    let known = [
        ("rtss.exe", "RivaTuner Statistics Server (RTSS)"),
        ("rtsshooksloader64.exe", "RTSS Hooks Loader"),
        ("msiafterburner.exe", "MSI Afterburner"),
    ];
    known
        .iter()
        .filter(|(proc_name, _)| text.contains(proc_name))
        .map(|(_, label)| (*label).to_string())
        .collect()
}

#[cfg(not(windows))]
fn detect_running_overlays() -> Vec<String> {
    Vec::new()
}
