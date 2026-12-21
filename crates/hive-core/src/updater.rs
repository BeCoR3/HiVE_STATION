use crate::paths::{StationRoots, path_has_link_component};
use crate::security;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

pub const LAUNCHER_REPO: &str = "BeCoR3/HiVE_STATION";
pub const LATEST_RELEASE_API_URL: &str =
    "https://api.github.com/repos/BeCoR3/HiVE_STATION/releases/latest";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

const MAX_API_BYTES: usize = 2 * 1024 * 1024;
const MAX_SUMS_BYTES: usize = 256 * 1024;
const MAX_INSTALLER_BYTES: u64 = 250 * 1024 * 1024;

const ALLOWED_DOWNLOAD_HOSTS: &[&str] = &["api.github.com", "github.com"];
const TRUSTED_RELEASE_DOWNLOAD_PREFIX: &str =
    "https://github.com/BeCoR3/HiVE_STATION/releases/download/";

/// Result of a strictly manual GitHub release check.
/// No background polling or silent downloading is ever performed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub release_notes: String,
    pub installer_url: Option<String>,
    pub installer_name: Option<String>,
    pub expected_sha256: Option<String>,
}

/// Strictly manual release check against `BeCoR3/HiVE_STATION` latest GitHub release.
/// Downloads metadata JSON (and `SHA256SUMS.txt` if present) only — zero binaries.
pub fn check_for_updates() -> Result<UpdateCheckResult, String> {
    let (api_host, api_path) = validate_github_https_url(LATEST_RELEASE_API_URL)?;
    let api_bytes = winhttp_get_https_bytes(
        &api_host,
        &api_path,
        MAX_API_BYTES as u64,
        Some("Accept: application/vnd.github+json\r\n"),
    )?;
    let api_json =
        String::from_utf8(api_bytes).map_err(|_| "GitHub API response is not valid UTF-8.")?;

    let (mut result, sums_url) = parse_release_json(&api_json, CURRENT_VERSION)?;

    if let (Some(installer_url), Some(installer_name)) = (
        result.installer_url.as_deref(),
        result.installer_name.as_deref(),
    ) {
        validate_release_asset_url(installer_url, installer_name)?;
    }

    if let (Some(installer_name), Some(sums_url)) = (&result.installer_name, sums_url)
        && let Ok((sums_host, sums_path)) =
            validate_release_asset_url(&sums_url, "SHA256SUMS.txt")
        && let Ok(sums_bytes) =
            winhttp_get_https_bytes(&sums_host, &sums_path, MAX_SUMS_BYTES as u64, None)
        && let Ok(sums_text) = String::from_utf8(sums_bytes)
    {
        result.expected_sha256 = parse_expected_sha256(&sums_text, installer_name);
    }

    Ok(result)
}

/// Re-checks the official GitHub Release in the backend and downloads/launches only the
/// installer URL, filename and SHA-256 derived from `BeCoR3/HiVE_STATION` metadata.
/// The frontend supplies no URL, filename or hash.
pub fn download_and_launch_update() -> Result<PathBuf, String> {
    let info = check_for_updates()?;
    if !info.has_update {
        return Err("No newer official HiVE Station release is available.".into());
    }
    let installer_url = info
        .installer_url
        .as_deref()
        .ok_or_else(|| "Release without NSIS installer asset.".to_string())?;
    let installer_name = info
        .installer_name
        .as_deref()
        .ok_or_else(|| "Release without NSIS installer filename.".to_string())?;
    let expected_sha256 = info
        .expected_sha256
        .as_deref()
        .ok_or_else(|| "Release SHA256SUMS.txt is missing the installer hash.".to_string())?;
    download_and_launch_verified_update(installer_url, installer_name, expected_sha256)
}

fn download_and_launch_verified_update(
    installer_url: &str,
    installer_name: &str,
    expected_sha256: &str,
) -> Result<PathBuf, String> {
    let expected = expected_sha256.trim().to_ascii_lowercase();
    if !is_valid_sha256(&expected) {
        return Err(
            "Update aborted: valid 64-character SHA-256 hash is required (fail-closed policy)."
                .into(),
        );
    }

    let safe_name = validate_installer_name(installer_name)?;
    let (host, path) = validate_release_asset_url(installer_url, &safe_name)?;

    let roots = StationRoots::from_environment()
        .ok_or_else(|| "Could not resolve %LOCALAPPDATA%\\HiVE Station.".to_string())?;
    let updates_dir = roots.root.join("updates");

    if path_has_link_component(&updates_dir).map_err(|e| format!("Path safety check failed: {e}"))?
    {
        return Err("Refusing to download update through a symlink or reparse point.".into());
    }
    fs::create_dir_all(&updates_dir)
        .map_err(|e| format!("Could not create updates directory: {e}"))?;

    let part_path = updates_dir.join(format!("{safe_name}.part"));
    let final_path = updates_dir.join(&safe_name);
    let _ = fs::remove_file(&part_path);

    if let Err(err) = winhttp_download_https_to_file(&host, &path, &part_path, MAX_INSTALLER_BYTES) {
        let _ = fs::remove_file(&part_path);
        return Err(err);
    }

    let actual = match security::sha256_file(&part_path) {
        Ok(hash) => hash.to_ascii_lowercase(),
        Err(err) => {
            let _ = fs::remove_file(&part_path);
            return Err(format!("Failed to compute SHA-256 of installer: {err}"));
        }
    };

    if actual != expected {
        let _ = fs::remove_file(&part_path);
        return Err(format!(
            "SHA-256 verification failed; installer deleted (expected {expected}, got {actual})."
        ));
    }

    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }
    fs::rename(&part_path, &final_path).map_err(|e| {
        let _ = fs::remove_file(&part_path);
        format!("Could not finalize verified installer: {e}")
    })?;

    std::process::Command::new(&final_path)
        .current_dir(&updates_dir)
        .spawn()
        .map_err(|e| format!("Failed to launch verified installer: {e}"))?;

    Ok(final_path)
}

/// Parses a GitHub Releases API JSON payload and extracts the NSIS installer asset and `SHA256SUMS.txt` URL.
pub fn parse_release_json(
    json: &str,
    current_version: &str,
) -> Result<(UpdateCheckResult, Option<String>), String> {
    let root: Value =
        serde_json::from_str(json).map_err(|e| format!("Invalid GitHub release JSON: {e}"))?;

    let tag = root
        .get("tag_name")
        .and_then(Value::as_str)
        .unwrap_or("0.0.0")
        .trim()
        .to_string();
    let release_notes = root
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let release_url = root
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or("https://github.com/BeCoR3/HiVE_STATION/releases")
        .to_string();

    let mut preferred_installer: Option<(String, String)> = None;
    let mut fallback_exe: Option<(String, String)> = None;
    let mut sums_url: Option<String> = None;

    if let Some(assets) = root.get("assets").and_then(Value::as_array) {
        for asset in assets {
            let name = asset
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let url = asset
                .get("browser_download_url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if name.is_empty() || url.is_empty() {
                continue;
            }
            let lower = name.to_ascii_lowercase();
            if lower == "sha256sums.txt" {
                sums_url = Some(url.to_string());
            } else if lower.ends_with("-setup.exe") || (lower.contains("setup") && lower.ends_with(".exe")) {
                preferred_installer = Some((name.to_string(), url.to_string()));
            } else if lower.ends_with(".exe") && fallback_exe.is_none() {
                fallback_exe = Some((name.to_string(), url.to_string()));
            }
        }
    }

    let (installer_name, installer_url) = match preferred_installer.or(fallback_exe) {
        Some((name, url)) => (Some(name), Some(url)),
        None => (None, None),
    };

    let has_update = is_remote_version_newer(current_version, &tag);

    Ok((
        UpdateCheckResult {
            current_version: current_version.to_string(),
            latest_version: tag,
            has_update,
            release_url,
            release_notes,
            installer_url,
            installer_name,
            expected_sha256: None,
        },
        sums_url,
    ))
}

/// Compares two semantic version strings (ignoring leading `v`/`V` and prerelease/build suffixes).
pub fn is_remote_version_newer(current: &str, remote_tag: &str) -> bool {
    let cur = parse_semver_tuple(current).unwrap_or((0, 0, 0));
    let Some(rem) = parse_semver_tuple(remote_tag) else {
        return false;
    };
    rem > cur
}

fn parse_semver_tuple(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.len() >= 6 && trimmed[..6].eq_ignore_ascii_case("local-") {
        return Some((0, 0, 0));
    }
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let core = stripped
        .split(['-', '+'])
        .next()
        .unwrap_or(stripped)
        .trim();
    let mut parts = core.split('.');
    let major: u64 = parts.next()?.parse().ok()?;
    let minor: u64 = parts.next().unwrap_or("0").parse().ok()?;
    let patch: u64 = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

/// Parses a standard `SHA256SUMS.txt` file and returns the exact lowercase SHA-256 hex digest
/// for `file_name` (matching the exact basename, ignoring optional leading `*` or `./`).
pub fn parse_expected_sha256(sha256sums_content: &str, file_name: &str) -> Option<String> {
    let target = file_name.trim().to_ascii_lowercase();
    if target.is_empty() {
        return None;
    }
    for raw_line in sha256sums_content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut iter = line.splitn(2, |c: char| c.is_ascii_whitespace());
        let hash = iter.next()?.trim();
        let rest = iter.next()?.trim();
        if !is_valid_sha256(hash) {
            continue;
        }
        let cleaned_name = rest
            .trim_start_matches('*')
            .trim()
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if cleaned_name == target {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn is_valid_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn validate_installer_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains(['/', '\\', '\0'])
        || trimmed.contains("..")
        || trimmed.chars().any(char::is_control)
        || !trimmed.to_ascii_lowercase().ends_with(".exe")
    {
        return Err("Invalid installer filename.".into());
    }
    Ok(trimmed.to_string())
}

fn validate_github_https_url(url: &str) -> Result<(String, String), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://")
        || trimmed.chars().any(|c| c.is_control() || c.is_ascii_whitespace())
    {
        return Err("Update URL must be a valid HTTPS URL.".into());
    }
    let without_scheme = &trimmed["https://".len()..];
    let (host, path) = match without_scheme.find('/') {
        Some(idx) => (&without_scheme[..idx], &without_scheme[idx..]),
        None => (without_scheme, "/"),
    };
    let host_lower = host.to_ascii_lowercase();
    if !ALLOWED_DOWNLOAD_HOSTS.contains(&host_lower.as_str()) {
        return Err(format!("Blocked untrusted update host: {host_lower}"));
    }
    Ok((host_lower, path.to_string()))
}

fn validate_release_asset_url(
    url: &str,
    expected_file_name: &str,
) -> Result<(String, String), String> {
    let (host, path) = validate_github_https_url(url)?;
    if host != "github.com" {
        return Err("Blocked update URL outside github.com release downloads.".into());
    }
    let trimmed = url.trim();
    let Some(rest) = trimmed.strip_prefix(TRUSTED_RELEASE_DOWNLOAD_PREFIX) else {
        return Err("Blocked update URL outside BeCoR3/HiVE_STATION releases.".into());
    };
    if rest.is_empty()
        || trimmed.contains(['?', '#', '@', '\\'])
        || rest.split('/').count() != 2
        || rest
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
    {
        return Err("Blocked malformed release asset URL.".into());
    }
    if expected_file_name.is_empty()
        || expected_file_name.contains(['/', '\\', '\0'])
        || expected_file_name == "."
        || expected_file_name == ".."
    {
        return Err("Invalid expected release asset filename.".into());
    }
    if !path.ends_with(&format!("/{expected_file_name}")) {
        return Err("Release asset URL does not match the expected filename.".into());
    }
    Ok((host, path))
}

#[cfg(windows)]
fn winhttp_get_https_bytes(
    host: &str,
    path: &str,
    max_bytes: u64,
    extra_headers: Option<&str>,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    winhttp_stream_https(host, path, max_bytes, extra_headers, |chunk| {
        out.extend_from_slice(chunk);
        Ok(())
    })?;
    Ok(out)
}

#[cfg(windows)]
fn winhttp_download_https_to_file(
    host: &str,
    path: &str,
    dest: &std::path::Path,
    max_bytes: u64,
) -> Result<(), String> {
    let mut file = std::fs::File::create(dest)
        .map_err(|e| format!("Failed to create temporary installer file: {e}"))?;
    winhttp_stream_https(host, path, max_bytes, None, |chunk| {
        std::io::Write::write_all(&mut file, chunk)
            .map_err(|e| format!("Failed to write installer data: {e}"))
    })?;
    std::io::Write::flush(&mut file)
        .map_err(|e| format!("Failed to flush installer file: {e}"))
}

#[cfg(windows)]
fn winhttp_stream_https<F>(
    host: &str,
    path: &str,
    max_bytes: u64,
    extra_headers: Option<&str>,
    mut on_chunk: F,
) -> Result<(), String>
where
    F: FnMut(&[u8]) -> Result<(), String>,
{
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
    let agent = wide(&format!("HiVE-Station/{CURRENT_VERSION}"));
    let host_w = wide(host);
    let verb_w = wide("GET");
    let path_w = wide(path);
    let headers_w = extra_headers.map(wide);

    unsafe {
        let session = Handle(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            null(),
            null(),
            0,
        ));
        if session.0.is_null() {
            return Err("WinHttpOpen failed.".into());
        }
        let _ = WinHttpSetTimeouts(session.0, 5000, 10000, 10000, 30000);
        let connect = Handle(WinHttpConnect(session.0, host_w.as_ptr(), 443, 0));
        if connect.0.is_null() {
            return Err(format!("HTTPS connection failed for {host}."));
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
            return Err("Failed to open HTTPS request.".into());
        }
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        let _ = WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&raw const policy).cast(),
            std::mem::size_of::<u32>() as u32,
        );

        let (hdr_ptr, hdr_len) = match &headers_w {
            Some(h) => (h.as_ptr(), (h.len().saturating_sub(1)) as u32),
            None => (null(), 0),
        };

        if WinHttpSendRequest(req.0, hdr_ptr, hdr_len, null_mut(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err(format!("No HTTPS response from https://{host}{path}."));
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
            return Err(format!("GitHub returned HTTP {status_code}."));
        }

        let mut total_read: u64 = 0;
        let mut chunk = [0u8; 32 * 1024];
        loop {
            let mut read: u32 = 0;
            if WinHttpReadData(
                req.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &raw mut read,
            ) == 0
            {
                return Err("HTTPS read error while downloading update.".into());
            }
            if read == 0 {
                break;
            }
            total_read += u64::from(read);
            if total_read > max_bytes {
                return Err(format!(
                    "Download exceeded maximum safe size ({max_bytes} bytes)."
                ));
            }
            on_chunk(&chunk[..read as usize])?;
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn winhttp_get_https_bytes(
    _host: &str,
    _path: &str,
    _max_bytes: u64,
    _extra_headers: Option<&str>,
) -> Result<Vec<u8>, String> {
    Err("WinHTTP update check is only available on Windows.".into())
}

#[cfg(not(windows))]
fn winhttp_download_https_to_file(
    _host: &str,
    _path: &str,
    _dest: &std::path::Path,
    _max_bytes: u64,
) -> Result<(), String> {
    Err("WinHTTP update download is only available on Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions_accurately() {
        assert!(is_remote_version_newer("0.3.0", "v0.3.1"));
        assert!(is_remote_version_newer("0.3.0", "0.10.0"));
        assert!(is_remote_version_newer("0.3.0", "v1.0.0-beta.1"));
        assert!(!is_remote_version_newer("0.3.0", "v0.3.0"));
        assert!(!is_remote_version_newer("0.3.0", "v0.2.9"));
        assert!(!is_remote_version_newer("0.3.0", "not-a-version"));
        assert!(is_remote_version_newer("local-dev", "v0.3.0"));
    }

    #[test]
    fn parses_sha256sums_with_exact_basename_matching() {
        let digest = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";
        let other = "0000000000000000000000000000000000000000000000000000000000000000";
        let sums = format!(
            "# release checksums\n\
             {other}  HiVE-Station_0.3.0_x64-setup.exe.sig\n\
             {other}  evil-HiVE-Station_0.3.0_x64-setup.exe\n\
             {digest} *./HiVE-Station_0.3.0_x64-setup.exe\n"
        );
        assert_eq!(
            parse_expected_sha256(&sums, "HiVE-Station_0.3.0_x64-setup.exe").as_deref(),
            Some(digest)
        );
        assert_eq!(
            parse_expected_sha256(&sums, "missing.exe"),
            None
        );
    }

    #[test]
    fn parses_github_release_json_and_prefers_nsis_setup_exe() {
        let sample = r#"{
            "tag_name": "v0.4.0",
            "html_url": "https://github.com/BeCoR3/HiVE_STATION/releases/tag/v0.4.0",
            "body": "Release notes",
            "assets": [
                {
                    "name": "HiVE-Station_0.4.0_x64-setup.exe",
                    "browser_download_url": "https://github.com/BeCoR3/HiVE_STATION/releases/download/v0.4.0/HiVE-Station_0.4.0_x64-setup.exe"
                },
                {
                    "name": "SHA256SUMS.txt",
                    "browser_download_url": "https://github.com/BeCoR3/HiVE_STATION/releases/download/v0.4.0/SHA256SUMS.txt"
                }
            ]
        }"#;
        let (res, sums) = parse_release_json(sample, "0.3.0").unwrap();
        assert!(res.has_update);
        assert_eq!(res.latest_version, "v0.4.0");
        assert_eq!(
            res.installer_name.as_deref(),
            Some("HiVE-Station_0.4.0_x64-setup.exe")
        );
        assert!(sums.is_some());
    }

    #[test]
    fn rejects_untrusted_hosts_and_unsafe_installer_names() {
        assert!(validate_github_https_url("http://github.com/a/b").is_err());
        assert!(validate_github_https_url("https://evil.example/setup.exe").is_err());
        assert!(validate_github_https_url("https://github.com/BeCoR3/HiVE_STATION/releases/latest").is_ok());

        assert!(validate_installer_name("..\\evil.exe").is_err());
        assert!(validate_installer_name("setup.bat").is_err());
        assert_eq!(
            validate_installer_name("HiVE-Station_0.3.0_x64-setup.exe").unwrap(),
            "HiVE-Station_0.3.0_x64-setup.exe"
        );
    }

    #[test]
    fn release_asset_urls_are_pinned_to_official_repo_and_filename() {
        assert!(
            validate_release_asset_url(
                "https://github.com/BeCoR3/HiVE_STATION/releases/download/v0.3.0/setup.exe",
                "setup.exe"
            )
            .is_ok()
        );
        assert!(
            validate_release_asset_url(
                "https://github.com/Evil/Repo/releases/download/v1/setup.exe",
                "setup.exe"
            )
            .is_err()
        );
        assert!(
            validate_release_asset_url(
                "https://github.com/BeCoR3/HiVE_STATION/releases/download/v1/other.exe",
                "setup.exe"
            )
            .is_err()
        );
        assert!(
            validate_release_asset_url(
                "https://github.com/BeCoR3/HiVE_STATION/releases/download/../setup.exe",
                "setup.exe"
            )
            .is_err()
        );
        assert!(
            validate_release_asset_url(
                "https://github.com/BeCoR3/HiVE_STATION/releases/latest",
                "setup.exe"
            )
            .is_err()
        );
    }

    #[test]
    fn download_and_launch_fails_closed_without_valid_sha256() {
        let err = download_and_launch_verified_update(
            "https://github.com/BeCoR3/HiVE_STATION/releases/download/v0.3.0/setup.exe",
            "setup.exe",
            "",
        )
        .unwrap_err();
        assert!(err.contains("SHA-256"));
    }
}
