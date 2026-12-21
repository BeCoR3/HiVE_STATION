use hive_core::{
    config::{AppSettings, larp_allowlist, set_ini_value},
    mods::{ModRiskLevel, scan_local_mods},
    paths::{APP_DATA_DIR, StationRoots},
    ports::{self, HIVE_CNF_SLUG, HIVE_VICTORY_SLUG, HIVE_VODKA_SLUG},
    sdk::inspect_port_sdks,
    security::{
        self, BinaryVerifyOutcome, clean_legacy_hardening_artifacts, pin_compiled_binary,
        sanitize_build, scan_repo_for_breaches, verify_pinned_binary,
    },
};
use std::fs;
use std::path::PathBuf;

#[test]
fn hive_core_itself_has_zero_security_breaches() {
    let crate_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let report = scan_repo_for_breaches(&crate_root);

    // Strict allowlist pinned to exact (relative_file, rule_id) and expected count
    // for intentional first-party modules only. `src/security.rs` stays unchanged
    // so third-party repos still flag both rules.
    const ALLOWED_FIRST_PARTY: &[(&str, &str, usize)] = &[
        ("src/nvprofile.rs", "DRIVER_PROFILE_WRITE", 3),
        ("src/nvprofile.rs", "ADMIN_ELEVATION", 1),
        ("src/updater.rs", "UNEXPECTED_NETWORK_OR_UPDATE", 1),
    ];

    let unexpected: Vec<_> = report
        .findings
        .iter()
        .filter(|f| {
            let norm_path = f.relative_path.to_string_lossy().replace('\\', "/");
            !ALLOWED_FIRST_PARTY
                .iter()
                .any(|(path, rule, _)| norm_path == *path && f.rule == *rule)
        })
        .collect();

    assert!(
        unexpected.is_empty(),
        "hive-core must have 0 unexpected security findings, found: {unexpected:#?}"
    );
    for (path, rule, max_expected) in ALLOWED_FIRST_PARTY {
        let count = report
            .findings
            .iter()
            .filter(|f| f.relative_path.to_string_lossy().replace('\\', "/") == *path && f.rule == *rule)
            .count();
        assert_eq!(
            count, *max_expected,
            "unexpected allowlisted finding count for ({path}, {rule}): got {count}, expected {max_expected}"
        );
    }
    assert!(
        report.read_errors.is_empty(),
        "hive-core self-scan had read errors: {:#?}",
        report.read_errors
    );
    assert!(
        report.files_scanned >= 10,
        "expected >=10 scanned files, got {}",
        report.files_scanned
    );
}

#[test]
fn hardened_codeberg_repos_scan_clean_when_present_locally() {
    let workspace_parent = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .map(PathBuf::from);
    let Some(parent) = workspace_parent else {
        return;
    };

    for repo_name in [
        "HiVEEdition_VictoryBogdy",
        "HiVEEdition_Vodka",
        "HiVEEdition_CNF",
    ] {
        let repo = parent.join(repo_name);
        if repo.is_dir() {
            let report = scan_repo_for_breaches(&repo);
            assert!(
                report.is_clean(),
                "Hardened repo {repo_name} should have 0 breaches, found: {:#?}",
                report.findings
            );
        }
    }
}

#[test]
fn end_to_end_station_isolation_and_hardening_flow() {
    let temp = std::env::temp_dir().join(format!("hive-station-e2e-{}", std::process::id()));
    let _ = fs::remove_dir_all(&temp);
    let roots = StationRoots::from_root(temp.join(APP_DATA_DIR));
    roots.ensure_layout().unwrap();

    // 1. Settings always keep auto_update = false and protect official builds
    let settings = AppSettings {
        auto_update: true,
        ..AppSettings::default()
    };
    settings.save(&roots).unwrap();
    let loaded = AppSettings::load(&roots).unwrap();
    assert!(!loaded.auto_update);

    // 2. Official editions never collide with upstream installs
    let (v_dir, _, _) = ports::port_dirs(&roots, HIVE_VICTORY_SLUG).unwrap();
    let (vk_dir, _, _) = ports::port_dirs(&roots, HIVE_VODKA_SLUG).unwrap();
    let (c_dir, _, _) = ports::port_dirs(&roots, HIVE_CNF_SLUG).unwrap();
    let (up_v, _, _) = ports::port_dirs(&roots, "victory-bogdy").unwrap();
    let (up_vk, _, _) = ports::port_dirs(&roots, "vodka").unwrap();
    let (up_c, _, _) = ports::port_dirs(&roots, "larp-original").unwrap();
    assert_ne!(v_dir, up_v);
    assert_ne!(vk_dir, up_vk);
    assert_ne!(c_dir, up_c);

    // 3. Deploy mock official binary + SDKs + unsafe proxy DLL
    fs::create_dir_all(v_dir.join("D3D12")).unwrap();
    fs::create_dir_all(v_dir.join("dlss")).unwrap();
    fs::create_dir_all(v_dir.join("shader-replace")).unwrap();
    let exe = v_dir.join("bogdy.exe");
    fs::write(&exe, b"MZ-hive-edition").unwrap();
    fs::write(v_dir.join("D3D12").join("D3D12Core.dll"), b"d3d12").unwrap();
    fs::write(v_dir.join("dlss").join("nvngx_dlss.dll"), b"dlss").unwrap();
    fs::write(v_dir.join("dlss").join("nvngx_dlssg.dll"), b"dlssg").unwrap();
    fs::write(v_dir.join("dlss").join("nvngx_dlssd.dll"), b"dlssd").unwrap();
    fs::write(v_dir.join("shader-replace").join("s.cso"), b"shader").unwrap();
    fs::write(v_dir.join("vicehook.dll"), b"unsigned-proxy").unwrap();

    let sdk_status = inspect_port_sdks(&v_dir);
    assert!(sdk_status.has_agility_d3d12);
    assert!(sdk_status.has_dlss);
    assert!(sdk_status.has_dlss_g);
    assert!(sdk_status.has_dlss_d);

    let mod_report = scan_local_mods(&roots, None);
    assert_eq!(mod_report.binaries.len(), 1);
    assert_eq!(mod_report.binaries[0].risk, ModRiskLevel::HighRiskProxy);

    // 4. Clean legacy hardening artifacts quarantines unsigned vicehook.dll
    let remediated = clean_legacy_hardening_artifacts(&v_dir, &roots.quarantine()).unwrap();
    assert_eq!(remediated.len(), 1);
    assert!(!v_dir.join("vicehook.dll").exists());
    assert!(remediated[0].starts_with(roots.quarantine()));

    // 5. Pin binary + shaders and verify
    let pinned = pin_compiled_binary(
        &exe,
        "port:hivequeen-victory",
        "local-build",
        Some(&v_dir.join("shader-replace")),
        Some("ccbdbae".into()),
        0,
        &roots.security_manifest(),
    )
    .unwrap();
    assert!(pinned.audited_clean);
    assert!(matches!(
        verify_pinned_binary(&exe, "port:hivequeen-victory", &roots.security_manifest()).unwrap(),
        BinaryVerifyOutcome::Matched { .. }
    ));

    // 6. Bidirectional settings.ini edit
    let ini = v_dir.join("data").join("545408A7").join("settings.ini");
    set_ini_value(&ini, "picture", "upscaler", "dlss", &larp_allowlist()).unwrap();
    assert!(hive_core::config::has_existing_settings_ini(&v_dir));

    // 7. Sanitize build removes port/source/target & manifest pin, preserving saves vault
    fs::write(roots.saves_vault().join("save0.bin"), b"precious-save").unwrap();
    let sanitized = sanitize_build(&roots, HIVE_VICTORY_SLUG).unwrap();
    assert!(sanitized.manifest_entry_removed);
    assert!(!v_dir.exists());
    assert!(roots.saves_vault().join("save0.bin").is_file());

    // 8. Manifest no longer pins the removed build
    let manifest = security::load_manifest(&roots.security_manifest()).unwrap();
    assert!(!manifest.files.contains_key("port:hivequeen-victory"));

    let _ = fs::remove_dir_all(&temp);
}
