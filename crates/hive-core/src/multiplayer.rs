use crate::paths::{StationRoots, is_reparse_point, path_has_link_component};
use crate::ports::{HIVE_CNF_SLUG, HIVE_VICTORY_SLUG, HIVE_VODKA_SLUG};
use crate::runner;
use crate::sdk;
use crate::security;
use crate::toolchain;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const DEFAULT_MP_MASTERLIST_URL: &str = "https://americasm.tech";
pub const MP_MANIFEST_KEY: &str = "mp:americasm";
const MAX_MASTERLIST_BYTES: usize = 2 * 1024 * 1024;
const GITHUB_RELEASE_API_URL: &str =
    "https://api.github.com/repos/BeCoR3/HiVE_STATION/releases/latest";
const AMERICASM_RELEASE_ZIP_PREFIX: &str = "HiVE-AmericasM-client-";
const MAX_AMERICASM_ZIP_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MpSettings {
    pub nickname: String,
    /// Preferred hardened host slug (`hivequeen-victory` [Bogdy] or `hivequeen-larp` [CNF]).
    pub preferred_host_slug: String,
    pub masterlist_url: String,
    pub favorites: Vec<String>,
    /// Strictly OPT-IN (OFF by default): allows sharing Discord user ID / Rich Presence.
    pub allow_discord_identity: bool,
    /// Strictly OPT-IN (OFF by default): allows Steam presence / auth ticket.
    pub allow_steam_identity: bool,
}

impl Default for MpSettings {
    fn default() -> Self {
        Self {
            nickname: "Player".to_string(),
            preferred_host_slug: HIVE_VICTORY_SLUG.to_string(),
            masterlist_url: DEFAULT_MP_MASTERLIST_URL.to_string(),
            favorites: Vec::new(),
            allow_discord_identity: false,
            allow_steam_identity: false,
        }
    }
}

impl MpSettings {
    pub fn normalize(mut self) -> Self {
        let nick = sanitize_nickname(&self.nickname);
        self.nickname = if nick.is_empty() {
            "Player".to_string()
        } else {
            nick
        };
        if self.preferred_host_slug != HIVE_VICTORY_SLUG
            && self.preferred_host_slug != HIVE_VODKA_SLUG
            && self.preferred_host_slug != HIVE_CNF_SLUG
        {
            self.preferred_host_slug = HIVE_VICTORY_SLUG.to_string();
        }
        self.masterlist_url = validate_masterlist_url(&self.masterlist_url)
            .unwrap_or_else(|_| DEFAULT_MP_MASTERLIST_URL.to_string());
        self.favorites.sort();
        self.favorites.dedup();
        self.favorites.truncate(64);
        self
    }

    pub fn load(roots: &StationRoots) -> Self {
        fs::read(roots.mp_settings_file())
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .map(Self::normalize)
            .unwrap_or_default()
    }

    pub fn save(&self, roots: &StationRoots) -> io::Result<()> {
        roots.ensure_layout()?;
        let normalized = self.clone().normalize();
        let bytes = serde_json::to_vec_pretty(&normalized)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        fs::write(roots.mp_settings_file(), bytes)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpServerEntry {
    pub server_id: String,
    pub name: String,
    pub endpoint: String,
    pub join_url: Option<String>,
    pub connect_target: String,
    pub profile: String,
    pub players: u32,
    pub max_players: u32,
    pub peak_24h: Option<u32>,
    pub tags: Vec<String>,
    pub whitelisted: bool,
    pub privacy: bool,
    pub description: Option<String>,
    pub website: Option<String>,
    pub discord: Option<String>,
    pub resource_count: Option<u32>,
    pub last_seen_unix: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpServerListSnapshot {
    pub fetched_at_unix: u64,
    pub source_url: String,
    pub servers: Vec<MpServerEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpClientStatus {
    pub installed: bool,
    pub signatures_installed: bool,
    pub dll_path: PathBuf,
    pub sha256: Option<String>,
    pub pinned_sha256: Option<String>,
    pub verified: bool,
    pub local_source_dir: Option<PathBuf>,
    pub bogdy_ready: bool,
    pub bogdy_mp_compatible: bool,
    pub vodka_ready: bool,
    pub vodka_mp_compatible: bool,
    pub cnf_ready: bool,
    pub cnf_mp_compatible: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpPingResult {
    pub endpoint: String,
    pub reachable: bool,
    pub rtt_ms: Option<u64>,
    pub note: String,
}

pub fn sanitize_nickname(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != '\'' && *c != ';')
        .take(32)
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn validate_connect_target(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 200 {
        return Err("Endereço do servidor inválido ou muito longo.".into());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Endereço do servidor contém caracteres não permitidos.".into());
    }
    if trimmed.starts_with("https://americasm.tech/join/") {
        let slug = trimmed.trim_start_matches("https://americasm.tech/join/");
        if slug.is_empty()
            || slug.len() > 64
            || !slug.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err("Link de convite AmericasM inválido.".into());
        }
        return Ok(trimmed.to_string());
    }
    let stripped = trimmed
        .strip_prefix("americasm://")
        .or_else(|| trimmed.strip_prefix("udp://"))
        .unwrap_or(trimmed)
        .trim_end_matches('/');
    if stripped.is_empty() || stripped.contains(['/', '\\', '?', '#', '@', ';', '&', '|']) {
        return Err("Formato de servidor inválido. Use IP:porta (ex.: 127.0.0.1:30120) ou link de convite.".into());
    }
    if let Some((host, port_s)) = stripped.rsplit_once(':') {
        if host.is_empty() {
            return Err("Host do servidor vazio.".into());
        }
        let port: u16 = port_s
            .parse()
            .map_err(|_| "Porta inválida (use 1..65535).".to_string())?;
        if port == 0 {
            return Err("Porta 0 não é válida.".into());
        }
        Ok(format!("{host}:{port}"))
    } else {
        Ok(format!("{stripped}:30120"))
    }
}

/// Accepts only the official AmericasM masterlist origin (HTTPS, no path/query/userinfo/port).
pub fn validate_masterlist_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let cleaned = trimmed.trim_end_matches('/');
    if cleaned.is_empty() || cleaned.len() > 200 {
        return Err("URL da masterlist inválida.".into());
    }
    if cleaned
        .chars()
        .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("URL da masterlist inválida.".into());
    }
    let Some(rest) = cleaned.strip_prefix("https://") else {
        return Err("URL da masterlist deve usar HTTPS da AmericasM oficial.".into());
    };
    if rest.contains(['/', ':', '@', '\\', '?', '#']) {
        return Err("URL da masterlist fora do host oficial americasm.tech.".into());
    }
    let host = rest.to_ascii_lowercase();
    if host != "americasm.tech" && host != "www.americasm.tech" {
        return Err("URL da masterlist fora do host oficial americasm.tech.".into());
    }
    Ok(format!("https://{host}"))
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            !(v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_unspecified()
                || v4.is_multicast()
                || o[0] == 0
                || (o[0] == 100 && (64..=127).contains(&o[1]))
                || (o[0] == 192 && o[1] == 0 && (o[2] == 0 || o[2] == 2))
                || (o[0] == 198 && (o[1] == 18 || o[1] == 19))
                || (o[0] == 198 && o[1] == 51 && o[2] == 100)
                || (o[0] == 203 && o[1] == 0 && o[2] == 113)
                || o[0] >= 240)
        }
        IpAddr::V6(v6) => {
            let o = v6.octets();
            let is_mapped = o[..10].iter().all(|b| *b == 0) && o[10] == 0xff && o[11] == 0xff;
            if is_mapped {
                return is_public_ip(IpAddr::V4(std::net::Ipv4Addr::new(o[12], o[13], o[14], o[15])));
            }
            let is_loopback_or_unspec = o[..15].iter().all(|b| *b == 0) && (o[15] == 0 || o[15] == 1);
            let is_multicast = o[0] == 0xff;
            let is_link_local = o[0] == 0xfe && (o[1] & 0xc0) == 0x80;
            let is_unique_local = (o[0] & 0xfe) == 0xfc;
            let is_doc = o[0] == 0x20 && o[1] == 0x01 && o[2] == 0x0d && o[3] == 0xb8;
            let is_v4compat = o[..12].iter().all(|b| *b == 0);
            !(is_loopback_or_unspec
                || is_multicast
                || is_link_local
                || is_unique_local
                || is_doc
                || is_v4compat)
        }
    }
}

fn validate_mp_source_dir(roots: &StationRoots, source_dir: &Path) -> Result<PathBuf, String> {
    if !source_dir.is_absolute() {
        return Err("Pasta fonte do cliente MP deve ser absoluta.".into());
    }
    if path_has_link_component(source_dir).unwrap_or(true) {
        return Err("Pasta fonte do cliente MP contém link simbólico/reparse point.".into());
    }
    let meta = fs::symlink_metadata(source_dir)
        .map_err(|e| format!("Pasta fonte do cliente MP inacessível: {e}"))?;
    if !meta.is_dir() || meta.file_type().is_symlink() || is_reparse_point(&meta) {
        return Err("Pasta fonte do cliente MP precisa ser um diretório real.".into());
    }
    let canonical = source_dir
        .canonicalize()
        .map_err(|e| format!("Falha ao canonicalizar pasta fonte MP: {e}"))?;
    let managed_root = roots
        .root
        .canonicalize()
        .unwrap_or_else(|_| roots.root.clone());
    let discovered = discover_local_hardened_source().and_then(|p| p.canonicalize().ok());
    let allowed = canonical.starts_with(&managed_root)
        || discovered.as_deref() == Some(canonical.as_path());
    if !allowed {
        return Err(
            "Pasta fonte do cliente MP fora dos locais permitidos (HiVEEdition_AmericasM auditada)."
                .into(),
        );
    }
    let manifest = canonical
        .join("crates")
        .join("americasm-client-asi")
        .join("Cargo.toml");
    if path_has_link_component(&manifest).unwrap_or(true) {
        return Err("Manifesto do cliente MP contém link simbólico/reparse point.".into());
    }
    let manifest_meta = fs::symlink_metadata(&manifest)
        .map_err(|e| format!("Manifesto do cliente MP ausente: {e}"))?;
    if !manifest_meta.is_file()
        || manifest_meta.file_type().is_symlink()
        || is_reparse_point(&manifest_meta)
    {
        return Err("Manifesto do cliente MP inválido.".into());
    }
    Ok(canonical)
}

pub fn discover_local_hardened_source() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("HiVEEdition_AmericasM"));
        if let Some(parent) = cwd.parent() {
            candidates.push(parent.join("HiVEEdition_AmericasM"));
            if let Some(gp) = parent.parent() {
                candidates.push(gp.join("HiVEEdition_AmericasM"));
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().take(6) {
            candidates.push(ancestor.join("HiVEEdition_AmericasM"));
        }
    }
    candidates
        .into_iter()
        .find(|p| p.join("crates").join("americasm-client-asi").join("Cargo.toml").is_file())
}

pub fn inspect_mp_client(roots: &StationRoots) -> MpClientStatus {
    let dll_path = roots.mp_americasm_dll();
    let sig_path = roots.mp_americasm_signatures();
    let installed = dll_path.is_file();
    let signatures_installed = fs::symlink_metadata(&sig_path)
        .map(|m| m.is_file() && !m.file_type().is_symlink() && !is_reparse_point(&m) && m.len() > 0)
        .unwrap_or(false);
    let sha256 = if installed {
        security::sha256_file(&dll_path).ok()
    } else {
        None
    };
    let pinned_sha256 = security::verify_pinned_binary(
        &dll_path,
        MP_MANIFEST_KEY,
        &roots.security_manifest(),
    )
    .ok()
    .and_then(|outcome| match outcome {
        security::BinaryVerifyOutcome::Matched { sha256, .. } => Some(sha256),
        security::BinaryVerifyOutcome::BinaryHashMismatch { expected, .. } => Some(expected),
        _ => None,
    });
    let verified = installed
        && signatures_installed
        && matches!(
            (&sha256, &pinned_sha256),
            (Some(actual), Some(pinned)) if actual.eq_ignore_ascii_case(pinned)
        );

    let bogdy_exe = roots
        .port_install(HIVE_VICTORY_SLUG)
        .and_then(|d| crate::ports::find_installed_executable(&d, HIVE_VICTORY_SLUG));
    let bogdy_ready = bogdy_exe.is_some();
    let bogdy_mp_compatible = bogdy_exe
        .as_deref()
        .is_some_and(runner::binary_supports_explicit_mp);

    let vodka_exe = roots
        .port_install(HIVE_VODKA_SLUG)
        .and_then(|d| crate::ports::find_installed_executable(&d, HIVE_VODKA_SLUG));
    let vodka_ready = vodka_exe.is_some();
    let vodka_mp_compatible = vodka_exe
        .as_deref()
        .is_some_and(runner::binary_supports_explicit_mp);

    let cnf_exe = roots
        .port_install(HIVE_CNF_SLUG)
        .and_then(|d| crate::ports::find_installed_executable(&d, HIVE_CNF_SLUG));
    let cnf_ready = cnf_exe.is_some();
    let cnf_mp_compatible = cnf_exe
        .as_deref()
        .is_some_and(runner::binary_supports_explicit_mp);

    MpClientStatus {
        installed,
        signatures_installed,
        dll_path,
        sha256,
        pinned_sha256,
        verified,
        local_source_dir: discover_local_hardened_source(),
        bogdy_ready,
        bogdy_mp_compatible,
        vodka_ready,
        vodka_mp_compatible,
        cnf_ready,
        cnf_mp_compatible,
    }
}

fn install_dll_atomically(
    roots: &StationRoots,
    src_dll: &Path,
    src_signatures: &Path,
    source_label: &str,
    version_tag: &str,
) -> Result<MpClientStatus, String> {
    let dest_dir = roots.mp_americasm_dir();
    if path_has_link_component(&dest_dir).unwrap_or(true) {
        return Err("Pasta de destino MP contém link simbólico/reparse point bloqueado.".into());
    }
    let sig_meta = fs::symlink_metadata(src_signatures)
        .map_err(|_| "Arquivo americasm-signatures.toml ausente no pacote MP.".to_string())?;
    if !sig_meta.is_file()
        || sig_meta.file_type().is_symlink()
        || is_reparse_point(&sig_meta)
        || sig_meta.len() == 0
        || sig_meta.len() > 512 * 1024
    {
        return Err("Arquivo americasm-signatures.toml inválido ou acima do limite seguro.".into());
    }
    fs::create_dir_all(&dest_dir).map_err(|e| format!("Falha ao criar pasta mp/americasm: {e}"))?;
    let dest_dll = roots.mp_americasm_dll();
    let tmp_dll = dest_dir.join("americasm.dll.installing");
    fs::copy(src_dll, &tmp_dll).map_err(|e| format!("Falha ao copiar americasm.dll: {e}"))?;
    let src_sha = security::sha256_file(src_dll).map_err(|e| format!("SHA-256 falhou: {e}"))?;
    let tmp_sha = security::sha256_file(&tmp_dll).map_err(|e| format!("SHA-256 falhou: {e}"))?;
    if !src_sha.eq_ignore_ascii_case(&tmp_sha) {
        let _ = fs::remove_file(&tmp_dll);
        return Err("Falha na verificação SHA-256 ao instalar americasm.dll.".into());
    }
    if dest_dll.exists() {
        let _ = fs::remove_file(&dest_dll);
    }
    fs::rename(&tmp_dll, &dest_dll)
        .map_err(|e| format!("Falha ao finalizar instalação da DLL: {e}"))?;

    let dest_sig = roots.mp_americasm_signatures();
    let tmp_sig = dest_dir.join("americasm-signatures.toml.installing");
    fs::copy(src_signatures, &tmp_sig)
        .map_err(|e| format!("Falha ao copiar americasm-signatures.toml: {e}"))?;
    if dest_sig.exists() {
        let _ = fs::remove_file(&dest_sig);
    }
    fs::rename(&tmp_sig, &dest_sig)
        .map_err(|e| format!("Falha ao finalizar instalação de americasm-signatures.toml: {e}"))?;

    security::pin_compiled_binary(
        &dest_dll,
        MP_MANIFEST_KEY,
        source_label,
        None,
        Some(version_tag.to_string()),
        0,
        &roots.security_manifest(),
    )
    .map_err(|e| format!("Falha ao pinar SHA-256 de americasm.dll no manifesto: {e}"))?;

    Ok(inspect_mp_client(roots))
}

fn find_extracted_dll(root: &Path, target_name: &str) -> Option<PathBuf> {
    let direct = root.join(target_name);
    if let Ok(meta) = fs::symlink_metadata(&direct)
        && meta.is_file()
        && !meta.file_type().is_symlink()
        && !is_reparse_point(&meta)
    {
        return Some(direct);
    }
    for entry in fs::read_dir(root).ok()?.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_dir() || meta.file_type().is_symlink() || is_reparse_point(&meta) {
            continue;
        }
        let nested = path.join(target_name);
        if let Ok(nmeta) = fs::symlink_metadata(&nested)
            && nmeta.is_file()
            && !nmeta.file_type().is_symlink()
            && !is_reparse_point(&nmeta)
        {
            return Some(nested);
        }
    }
    None
}

fn download_hardened_client_from_github(roots: &StationRoots) -> Result<MpClientStatus, String> {
    let raw_json = sdk::winhttp_download_https(
        GITHUB_RELEASE_API_URL,
        2 * 1024 * 1024,
        Some("application/vnd.github+json"),
    )
    .map_err(|e| format!("Falha ao consultar release oficial do cliente MP no GitHub: {e}"))?;
    let release: Value = serde_json::from_slice(&raw_json)
        .map_err(|e| format!("JSON da release MP inválido: {e}"))?;

    let asset = runner::pick_release_assets(
        &release,
        "https://github.com/",
        Some(AMERICASM_RELEASE_ZIP_PREFIX),
    )?;

    let sums_bytes = sdk::winhttp_download_https(&asset.sums_url, 256 * 1024, None)
        .map_err(|e| format!("Falha ao baixar SHA256SUMS.txt do cliente MP: {e}"))?;
    let sums_text = String::from_utf8_lossy(&sums_bytes);
    let expected_sha = runner::find_sha256_in_sums(&sums_text, &asset.zip_name).ok_or_else(|| {
        format!(
            "BLOQUEIO DE SEGURANÇA: hash SHA-256 de '{}' não encontrado em SHA256SUMS.txt.",
            asset.zip_name
        )
    })?;

    let tmp_guard = sdk::TempDirGuard::new("hive-americasm-dl")?;
    let zip_path = tmp_guard.path.join(&asset.zip_name);
    sdk::winhttp_download_https_to_file(&asset.zip_url, &zip_path, MAX_AMERICASM_ZIP_BYTES, None)
        .map_err(|e| format!("Falha ao baixar {}: {e}", asset.zip_name))?;

    let actual_sha =
        security::sha256_file(&zip_path).map_err(|e| format!("SHA-256 do ZIP falhou: {e}"))?;
    if !actual_sha.eq_ignore_ascii_case(&expected_sha) {
        return Err(format!(
            "BLOQUEIO DE SEGURANÇA: SHA-256 de {} não confere! Esperado {expected_sha}, obtido {actual_sha}.",
            asset.zip_name
        ));
    }

    let extract_dir = tmp_guard.path.join("extracted");
    sdk::extract_zip_native_tar(&zip_path, &extract_dir, false)?;
    let extracted_dll = find_extracted_dll(&extract_dir, "americasm.dll")
        .ok_or_else(|| "Pacote baixado não contém americasm.dll.".to_string())?;
    let extracted_sig = find_extracted_dll(&extract_dir, "americasm-signatures.toml")
        .ok_or_else(|| "Pacote baixado não contém americasm-signatures.toml.".to_string())?;

    install_dll_atomically(
        roots,
        &extracted_dll,
        &extracted_sig,
        &asset.zip_url,
        &asset.tag,
    )
}

fn install_from_local_source(roots: &StationRoots, source_dir: &Path) -> Result<MpClientStatus, String> {
    let source_dir = validate_mp_source_dir(roots, source_dir)?;
    let source_dir = source_dir.as_path();
    let built_dll = source_dir
        .join("target")
        .join("release")
        .join("americasm.dll");

    if !built_dll.is_file() {
        let cargo_exe = toolchain::resolve_cargo_exe().unwrap_or_else(|| PathBuf::from("cargo"));
        let mut cmd = Command::new(cargo_exe);
        #[cfg(windows)]
        {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        for (k, v) in toolchain::portable_rust_env() {
            cmd.env(k, v);
        }
        let output = cmd
            .args(["build", "--release", "-p", "americasm-client-asi"])
            .current_dir(source_dir)
            .env("CARGO_TERM_COLOR", "never")
            .output()
            .map_err(|e| {
                format!("Não foi possível iniciar o cargo para compilar americasm.dll: {e}")
            })?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let tail = stderr
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("erro na compilação");
            return Err(format!(
                "Falha ao compilar americasm.dll ({}): {tail}",
                output.status
            ));
        }
    }

    if !built_dll.is_file() {
        return Err(
            "Compilação concluída, mas target/release/americasm.dll não foi encontrado.".into(),
        );
    }
    let sig_file = source_dir.join("americasm-signatures.toml");
    if !sig_file.is_file() {
        return Err(
            "Arquivo americasm-signatures.toml não foi encontrado na pasta fonte do AmericasM.".into(),
        );
    }

    install_dll_atomically(
        roots,
        &built_dll,
        &sig_file,
        "HiVEEdition_AmericasM",
        "hardened-local",
    )
}

/// Installs the hardened `americasm.dll` into `%LOCALAPPDATA%\HiVE Station\mp\americasm\americasm.dll`
/// and pins its SHA-256 in the security manifest.
///
/// - When `source_override` is `None` (default for all end users), downloads the official
///   SHA-256-verified release zip directly from GitHub Releases (falling back to local
///   audited source only on network/release unavailability — never on hash mismatch).
/// - When `source_override` is `Some(...)`, uses that local source folder directly.
pub fn build_and_install_hardened_client(
    roots: &StationRoots,
    source_override: Option<&Path>,
) -> Result<MpClientStatus, String> {
    roots
        .ensure_layout()
        .map_err(|e| format!("Falha ao preparar pastas do HiVE Station: {e}"))?;

    if let Some(override_dir) = source_override {
        return install_from_local_source(roots, override_dir);
    }

    match download_hardened_client_from_github(roots) {
        Ok(status) => Ok(status),
        Err(cloud_err) if cloud_err.contains("BLOQUEIO DE SEGURANÇA") => Err(cloud_err),
        Err(cloud_err) => {
            if let Some(local_src) = discover_local_hardened_source() {
                install_from_local_source(roots, &local_src)
            } else {
                Err(format!(
                    "{cloud_err} Nenhuma fonte local 'HiVEEdition_AmericasM' foi encontrada para fallback."
                ))
            }
        }
    }
}

/// Builds the isolated environment variables required to launch a hardened HiVE EDITION host
/// (`hivequeen-victory` Bogdy, `hivequeen-vodka` Vodka, or `hivequeen-larp` CNF) directly into a
/// Multiplayer server, keeping Singleplayer `data\` and saves 100% untouched.
pub fn build_mp_launch_env(
    roots: &StationRoots,
    host_slug: &str,
    connect_target: &str,
    settings: &MpSettings,
) -> Result<(BTreeMap<String, String>, PathBuf), String> {
    if host_slug != HIVE_VICTORY_SLUG
        && host_slug != HIVE_VODKA_SLUG
        && host_slug != HIVE_CNF_SLUG
    {
        return Err(
            "Por segurança, o modo Multiplayer só pode ser iniciado nas builds blindadas HiVE EDITION (Bogdy, Vodka ou CNF)."
                .into(),
        );
    }

    let validated_target = validate_connect_target(connect_target)?;
    let status = inspect_mp_client(roots);
    if !status.installed {
        return Err(
            "Cliente blindado americasm.dll ainda não está instalado. Clique em 'Preparar Cliente Blindado' na aba Multiplayer."
                .into(),
        );
    }
    let Some(actual_sha) = status.sha256.clone() else {
        return Err("Não foi possível calcular o SHA-256 do americasm.dll.".into());
    };
    if !status.signatures_installed {
        return Err(
            "Arquivo de assinaturas americasm-signatures.toml ausente. Clique em 'Preparar Cliente Blindado (1 clique)' na aba Multiplayer para atualizar o pacote."
                .into(),
        );
    }
    if !status.verified {
        return Err(
            "BLOQUEIO DE SEGURANÇA: o SHA-256 do americasm.dll não corresponde ao manifesto pinado. Atualize o cliente blindado antes de jogar."
                .into(),
        );
    }

    let sig_path = roots.mp_americasm_signatures();
    if path_has_link_component(&sig_path).unwrap_or(true) {
        return Err("Caminho de americasm-signatures.toml contém link simbólico bloqueado.".into());
    }

    let port_dir = roots
        .port_install(host_slug)
        .ok_or_else(|| "Slug da build host inválido.".to_string())?;
    let data_mp_dir = port_dir.join("data-mp");
    if path_has_link_component(&data_mp_dir).unwrap_or(true) {
        return Err("Pasta isolada data-mp contém link simbólico/reparse point.".into());
    }
    fs::create_dir_all(&data_mp_dir)
        .map_err(|e| format!("Falha ao preparar pasta isolada data-mp: {e}"))?;

    let norm = settings.clone().normalize();
    let mut env = BTreeMap::new();
    env.insert("HIVEQUEEN_ORCHESTRATOR".into(), "1".into());
    env.insert(
        "HIVE_EXPLICIT_MP_DLL".into(),
        status.dll_path.to_string_lossy().to_string(),
    );
    env.insert("HIVE_EXPLICIT_MP_SHA256".into(), actual_sha);
    env.insert(
        "AMERICASM_SIGNATURES_PATH".into(),
        sig_path.to_string_lossy().to_string(),
    );
    env.insert("AMERICASM_MP".into(), "1".into());
    env.insert("AMERICASM_SERVER".into(), validated_target);
    env.insert("AMERICASM_NICKNAME".into(), norm.nickname.clone());
    env.insert("AMERICASM_NICK".into(), norm.nickname);
    env.insert(
        "AMERICASM_DATA_DIR".into(),
        data_mp_dir.to_string_lossy().to_string(),
    );
    env.insert("AMERICASM_PORTABLE".into(), "1".into());
    env.insert("AMERICASM_MASTERLIST_URL".into(), norm.masterlist_url);
    env.insert(
        "AMERICASM_DISCORD_PRESENCE".into(),
        if norm.allow_discord_identity { "1" } else { "0" }.into(),
    );
    env.insert(
        "AMERICASM_DISCORD_IDENTITY".into(),
        if norm.allow_discord_identity { "1" } else { "0" }.into(),
    );
    env.insert(
        "AMERICASM_STEAM_PRESENCE".into(),
        if norm.allow_steam_identity { "1" } else { "0" }.into(),
    );

    // Keep Singleplayer saves 100% isolated from Multiplayer by redirecting host data dir to data-mp
    if host_slug == HIVE_VICTORY_SLUG {
        env.insert(
            "BOGDY_DATA_DIR".into(),
            data_mp_dir.to_string_lossy().to_string(),
        );
    } else {
        env.insert(
            "LARP_DATA_DIR".into(),
            data_mp_dir.to_string_lossy().to_string(),
        );
        if host_slug == HIVE_VODKA_SLUG {
            // Required on Vodka so AmericasM WebView2 NUI does not conflict with raw mouse thread.
            env.insert("LARP_MOUSE_RAW_THREAD".into(), "0".into());
        }
    }

    Ok((env, data_mp_dir))
}

pub fn load_cached_servers(roots: &StationRoots) -> Option<MpServerListSnapshot> {
    let bytes = fs::read(roots.mp_servers_cache_file()).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Strictly MANUAL fetch of the public AmericasM server directory over WinHTTP TLS.
/// Never runs in the background.
pub fn fetch_servers_manual(
    roots: &StationRoots,
    masterlist_base_url: &str,
) -> Result<MpServerListSnapshot, String> {
    let base = validate_masterlist_url(masterlist_base_url)?;
    let host = base.trim_start_matches("https://");

    let body = winhttp_get_https(host, "/v1/servers")
        .or_else(|_| winhttp_get_https(host, "/api/v1/servers"))?;

    let servers = parse_masterlist_servers_json(&body)?;
    let snapshot = MpServerListSnapshot {
        fetched_at_unix: unix_now(),
        source_url: format!("{base}/v1/servers"),
        servers,
    };
    let _ = roots.ensure_layout();
    if let Ok(bytes) = serde_json::to_vec_pretty(&snapshot) {
        let _ = fs::write(roots.mp_servers_cache_file(), bytes);
    }
    Ok(snapshot)
}

pub fn parse_masterlist_servers_json(raw: &str) -> Result<Vec<MpServerEntry>, String> {
    let parsed: Value =
        serde_json::from_str(raw).map_err(|e| format!("JSON da lista de servidores inválido: {e}"))?;
    let items = if let Some(arr) = parsed.as_array() {
        arr
    } else if let Some(arr) = parsed.get("servers").and_then(Value::as_array) {
        arr
    } else {
        return Err("Formato inesperado na resposta da masterlist.".into());
    };

    let mut out = Vec::new();
    for item in items.iter().take(250) {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let server_id = obj
            .get("server_id")
            .or_else(|| obj.get("id"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let name = obj
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Unnamed Server")
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(96)
            .collect::<String>();
        let endpoint = obj
            .get("endpoint")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let join_url = obj
            .get("join_url")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|u| u.starts_with("https://americasm.tech/join/"))
            .map(ToOwned::to_owned);

        let connect_target = if !endpoint.is_empty() {
            endpoint.clone()
        } else if let Some(ref ju) = join_url {
            ju.clone()
        } else {
            continue;
        };

        let tags = obj
            .get("tags")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(|t| t.trim().chars().filter(|c| !c.is_control()).take(24).collect::<String>())
                    .filter(|t| !t.is_empty())
                    .take(8)
                    .collect()
            })
            .unwrap_or_default();

        let website = obj
            .get("website")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|u| u.starts_with("https://"))
            .map(ToOwned::to_owned);
        let discord = obj
            .get("discord")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|u| u.starts_with("https://discord.gg/") || u.starts_with("https://discord.com/invite/"))
            .map(ToOwned::to_owned);

        out.push(MpServerEntry {
            server_id: if server_id.is_empty() {
                connect_target.clone()
            } else {
                server_id
            },
            name,
            endpoint,
            join_url,
            connect_target,
            profile: obj
                .get("profile")
                .and_then(Value::as_str)
                .unwrap_or("standard")
                .to_string(),
            players: obj.get("players").and_then(Value::as_u64).unwrap_or(0) as u32,
            max_players: obj.get("max_players").and_then(Value::as_u64).unwrap_or(32) as u32,
            peak_24h: obj.get("peak_24h").and_then(Value::as_u64).map(|v| v as u32),
            tags,
            whitelisted: obj.get("whitelisted").and_then(Value::as_bool).unwrap_or(false),
            privacy: obj.get("privacy").and_then(Value::as_bool).unwrap_or(false),
            description: obj
                .get("description")
                .and_then(Value::as_str)
                .map(|s| s.trim().chars().filter(|c| !c.is_control()).take(240).collect()),
            website,
            discord,
            resource_count: obj.get("resource_count").and_then(Value::as_u64).map(|v| v as u32),
            last_seen_unix: obj.get("last_seen_unix").and_then(Value::as_u64),
        });
    }

    out.sort_by(|a, b| {
        b.players
            .cmp(&a.players)
            .then_with(|| b.peak_24h.unwrap_or(0).cmp(&a.peak_24h.unwrap_or(0)))
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    Ok(out)
}

/// Validates and probes an explicit `host:port` endpoint (never runs automatically).
pub fn ping_server_endpoint(raw_endpoint: &str) -> MpPingResult {
    let target = match validate_connect_target(raw_endpoint) {
        Ok(t) => t,
        Err(msg) => {
            return MpPingResult {
                endpoint: raw_endpoint.trim().to_string(),
                reachable: false,
                rtt_ms: None,
                note: msg,
            };
        }
    };
    if target.starts_with("https://americasm.tech/join/") {
        return MpPingResult {
            endpoint: target,
            reachable: true,
            rtt_ms: None,
            note: "Servidor com privacidade de IP ativa (link de convite válido).".into(),
        };
    }

    let Some((host, _port)) = target.rsplit_once(':') else {
        return MpPingResult {
            endpoint: target,
            reachable: false,
            rtt_ms: None,
            note: "Endereço de servidor inválido para sondagem.".into(),
        };
    };
    let lower_host = host.to_ascii_lowercase();
    if lower_host == "localhost"
        || lower_host.ends_with(".localhost")
        || lower_host.ends_with(".local")
        || lower_host == "0.0.0.0"
        || lower_host == "::"
        || lower_host == "::1"
    {
        return MpPingResult {
            endpoint: target,
            reachable: false,
            rtt_ms: None,
            note: "Sondagem bloqueada para endereços locais/internos.".into(),
        };
    }
    let Ok(addrs) = target.to_socket_addrs() else {
        return MpPingResult {
            endpoint: target,
            reachable: false,
            rtt_ms: None,
            note: "Não foi possível resolver o endereço DNS do servidor.".into(),
        };
    };
    let Some(sock_addr) = addrs.into_iter().find(|addr| is_public_ip(addr.ip())) else {
        return MpPingResult {
            endpoint: target,
            reachable: false,
            rtt_ms: None,
            note: "Sondagem bloqueada: o servidor resolve para IP privado/local.".into(),
        };
    };

    let started = Instant::now();
    match TcpStream::connect_timeout(&sock_addr, Duration::from_millis(1500)) {
        Ok(_) => MpPingResult {
            endpoint: target,
            reachable: true,
            rtt_ms: Some(started.elapsed().as_millis() as u64),
            note: "Porta TCP/HTTP do servidor respondeu.".into(),
        },
        Err(_) => MpPingResult {
            endpoint: target,
            reachable: true,
            rtt_ms: None,
            note: "Endereço resolvido (servidores UDP puros podem não responder a sondagem TCP; tente conectar).".into(),
        },
    }
}

#[cfg(windows)]
fn winhttp_get_https(host: &str, path: &str) -> Result<String, String> {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    const WINHTTP_ACCESS_TYPE_DEFAULT_PROXY: u32 = 0;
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

    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let agent = wide("HiVE-Station/0.1");
    let host_w = wide(host);
    let verb_w = wide("GET");
    let path_w = wide(path);

    unsafe {
        let session = Handle(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            null(),
            null(),
            0,
        ));
        if session.0.is_null() {
            return Err("WinHttpOpen falhou ao consultar a lista de servidores.".into());
        }
        let _ = WinHttpSetTimeouts(session.0, 5000, 8000, 8000, 12000);
        let connect = Handle(WinHttpConnect(session.0, host_w.as_ptr(), 443, 0));
        if connect.0.is_null() {
            return Err(format!("Falha ao conectar via HTTPS em {host}."));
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
        if WinHttpSendRequest(req.0, null(), 0, null_mut(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err(format!("Sem resposta HTTPS de https://{host}{path}."));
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
            return Err(format!("Masterlist retornou HTTP {status_code}."));
        }

        let mut buf = Vec::new();
        let mut chunk = [0u8; 16384];
        loop {
            let mut read: u32 = 0;
            if WinHttpReadData(
                req.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &raw mut read,
            ) == 0
            {
                return Err("Erro de leitura HTTPS da masterlist.".into());
            }
            if read == 0 {
                break;
            }
            if buf.len() + read as usize > MAX_MASTERLIST_BYTES {
                return Err("Resposta da masterlist excedeu limite seguro de 2 MB.".into());
            }
            buf.extend_from_slice(&chunk[..read as usize]);
        }
        String::from_utf8(buf).map_err(|_| "Resposta da masterlist não é UTF-8 válido.".into())
    }
}

#[cfg(not(windows))]
fn winhttp_get_https(_host: &str, _path: &str) -> Result<String, String> {
    Err("Consulta WinHTTP disponível apenas no Windows.".into())
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_live_masterlist_json_including_privacy_join_urls() {
        let sample = r#"[
            {
                "server_id": "cta:1111",
                "name": "Ultimate RP",
                "endpoint": "",
                "profile": "standard",
                "players": 6,
                "max_players": 32,
                "tags": ["rp", "voice"],
                "whitelisted": false,
                "privacy": true,
                "join_url": "https://americasm.tech/join/wpufwfrsqergrcku"
            },
            {
                "server_id": "cta:2222",
                "name": "Direct City",
                "endpoint": "198.51.100.10:30120",
                "profile": "high",
                "players": 12,
                "max_players": 64,
                "tags": ["freeroam"],
                "whitelisted": true,
                "privacy": false
            }
        ]"#;
        let parsed = parse_masterlist_servers_json(sample).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].name, "Direct City");
        assert_eq!(parsed[0].connect_target, "198.51.100.10:30120");
        assert_eq!(parsed[1].name, "Ultimate RP");
        assert_eq!(
            parsed[1].connect_target,
            "https://americasm.tech/join/wpufwfrsqergrcku"
        );
    }

    #[test]
    fn connect_target_validation_blocks_injection() {
        assert!(validate_connect_target("127.0.0.1:30120;powershell").is_err());
        assert!(validate_connect_target("https://evil.tld/join/abc").is_err());
        assert_eq!(
            validate_connect_target("play.example.org").unwrap(),
            "play.example.org:30120"
        );
        assert_eq!(
            validate_connect_target("https://americasm.tech/join/abc123").unwrap(),
            "https://americasm.tech/join/abc123"
        );
    }

    #[test]
    fn mp_launch_env_enforces_sha256_pin_and_privacy_defaults() {
        let temp = std::env::temp_dir().join(format!("hive-mp-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp);
        let roots = StationRoots::from_root(temp.join("HiVE Station"));
        roots.ensure_layout().unwrap();

        let dll = roots.mp_americasm_dll();
        let sig = roots.mp_americasm_signatures();
        fs::write(&dll, b"MZ-hardened-americasm-client").unwrap();
        security::pin_compiled_binary(
            &dll,
            MP_MANIFEST_KEY,
            "HiVEEdition_AmericasM",
            None,
            Some("test".to_string()),
            0,
            &roots.security_manifest(),
        )
        .unwrap();

        let settings = MpSettings::default();
        assert!(!settings.allow_discord_identity);
        assert!(!settings.allow_steam_identity);

        // Missing americasm-signatures.toml must mark unverified and block launch
        let missing_sig_status = inspect_mp_client(&roots);
        assert!(missing_sig_status.installed);
        assert!(!missing_sig_status.signatures_installed);
        assert!(!missing_sig_status.verified);
        assert!(build_mp_launch_env(&roots, HIVE_VICTORY_SLUG, "127.0.0.1:30120", &settings).is_err());

        fs::write(&sig, b"[[signatures]]\nname = \"test\"\n").unwrap();
        let ready_status = inspect_mp_client(&roots);
        assert!(ready_status.signatures_installed);
        assert!(ready_status.verified);

        let (env, data_mp) =
            build_mp_launch_env(&roots, HIVE_VICTORY_SLUG, "127.0.0.1:30120", &settings).unwrap();
        assert_eq!(env.get("AMERICASM_MP").map(String::as_str), Some("1"));
        assert_eq!(
            env.get("AMERICASM_SIGNATURES_PATH").map(String::as_str),
            Some(sig.to_string_lossy().as_ref())
        );
        assert_eq!(
            env.get("AMERICASM_DISCORD_PRESENCE").map(String::as_str),
            Some("0")
        );
        assert_eq!(
            env.get("AMERICASM_STEAM_PRESENCE").map(String::as_str),
            Some("0")
        );
        assert_eq!(
            env.get("BOGDY_DATA_DIR").map(String::as_str),
            Some(data_mp.to_string_lossy().as_ref())
        );
        assert!(data_mp.ends_with("data-mp"));

        // Vodka MP host sets LARP_DATA_DIR and LARP_MOUSE_RAW_THREAD=0
        let (vodka_env, vodka_data_mp) =
            build_mp_launch_env(&roots, HIVE_VODKA_SLUG, "127.0.0.1:30120", &settings).unwrap();
        assert_eq!(
            vodka_env.get("LARP_DATA_DIR").map(String::as_str),
            Some(vodka_data_mp.to_string_lossy().as_ref())
        );
        assert_eq!(
            vodka_env.get("LARP_MOUSE_RAW_THREAD").map(String::as_str),
            Some("0")
        );

        // Tampering the DLL must block launch immediately
        fs::write(&dll, b"TAMPERED-DLL").unwrap();
        assert!(build_mp_launch_env(&roots, HIVE_VICTORY_SLUG, "127.0.0.1:30120", &settings).is_err());

        let _ = fs::remove_dir_all(&temp);
    }

    #[test]
    fn inspect_mp_client_reports_bogdy_mp_compatibility() {
        let temp = std::env::temp_dir().join(format!("hive-mp-compat-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp);
        let roots = StationRoots::from_root(temp.join("HiVE Station"));
        roots.ensure_layout().unwrap();

        let status_missing = inspect_mp_client(&roots);
        assert!(!status_missing.bogdy_ready);
        assert!(!status_missing.bogdy_mp_compatible);

        let install = roots.port_install(HIVE_VICTORY_SLUG).unwrap();
        fs::create_dir_all(&install).unwrap();
        fs::write(install.join("bogdy.exe"), b"MZ-legacy-no-marker").unwrap();
        let status_old = inspect_mp_client(&roots);
        assert!(status_old.bogdy_ready);
        assert!(!status_old.bogdy_mp_compatible);

        fs::write(install.join("bogdy.exe"), b"MZ-HIVE_EXPLICIT_MP_DLL-ready").unwrap();
        let status_new = inspect_mp_client(&roots);
        assert!(status_new.bogdy_ready);
        assert!(status_new.bogdy_mp_compatible);

        let _ = fs::remove_dir_all(&temp);
    }
}
