mod commands;

use hive_core::{migration, paths::StationRoots};

fn ensure_writable_webview2_dir(roots: Option<&StationRoots>) {
    if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_some() {
        return;
    }

    let can_write = |dir: &std::path::Path| -> bool {
        if std::fs::create_dir_all(dir).is_err() {
            return false;
        }
        let probe = dir.join(".hive_write_probe");
        let ok = std::fs::write(&probe, b"ok").is_ok();
        let _ = std::fs::remove_file(&probe);
        ok
    };

    let preferred = roots.map(|r| r.root.join("webview"));
    let chosen = match preferred {
        Some(dir) if can_write(&dir) => Some(dir),
        _ => {
            let fallback =
                std::env::temp_dir().join(format!("HiVE-Station-WebView2-{}", std::process::id()));
            can_write(&fallback).then_some(fallback)
        }
    };

    if let Some(dir) = chosen {
        // Safe: runs strictly single-threaded at process startup before Tauri/WebView2 spawns.
        unsafe {
            std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", dir);
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let roots = StationRoots::from_environment();
    ensure_writable_webview2_dir(roots.as_ref());
    if let Some(roots) = roots {
        let _ = roots.ensure_layout();
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from)
        {
            let current_exe = std::env::current_exe().ok();
            let seed_roots = migration::default_read_only_seed_roots();
            let _ = migration::run_startup_install_and_migration(
                &roots,
                current_exe.as_deref(),
                &local_app_data,
                &seed_roots,
                true,
            );
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap_state,
            commands::refresh_portwatch,
            commands::run_install_and_migration,
            commands::get_multiplayer_state,
            commands::save_multiplayer_settings,
            commands::refresh_multiplayer_servers,
            commands::ping_multiplayer_server,
            commands::prepare_multiplayer_client,
            commands::launch_multiplayer_server,
            commands::save_settings,
            commands::audit_port_source,
            commands::sync_port_source,
            commands::build_port,
            commands::launch_port,
            commands::stop_running_port,
            commands::read_port_log,
            commands::sanitize_port,
            commands::read_port_settings,
            commands::save_port_settings,
            commands::preview_smart_preset,
            commands::apply_smart_preset,
            commands::run_diagnostics,
            commands::check_toolchain,
            commands::sync_official_sdk,
            commands::install_official_sdk,
            commands::query_nv_profile,
            commands::apply_nv_profile,
            commands::remove_nv_profile,
            commands::inspect_portable_toolchain,
            commands::install_portable_mingit,
            commands::install_portable_rust,
            commands::check_launcher_updates,
            commands::download_and_launch_update,
            commands::get_port_launch_options,
            commands::save_port_launch_options,
            commands::load_port_keybinds,
            commands::set_first_run_completed,
            commands::scan_mods,
            commands::sync_saves,
            commands::list_save_backups,
            commands::restore_save_backup,
            commands::import_legacy_saves,
            commands::verify_game_integrity,
            commands::detect_hardware_opt_in,
            commands::open_managed_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running HiVE Station");
}
