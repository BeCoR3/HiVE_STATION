mod commands;

use hive_core::{
    migration,
    paths::{self, APP_DATA_DIR, StationRoots, is_reparse_point, path_has_link_component},
};
use std::fs;
use std::path::PathBuf;

/// Resolves a private Edge WebView2 user-data folder strictly inside the interactive desktop
/// user's `%LOCALAPPDATA%\HiVE Station`, using separate profiles for elevated vs normal runs.
/// Never honors inherited `WEBVIEW2_USER_DATA_FOLDER`, `%PUBLIC%`, or `%TEMP%` fallbacks.
fn resolve_webview2_data_dir() -> Option<PathBuf> {
    let elevated = paths::is_current_process_elevated();
    let local_app_data = paths::resolve_trusted_local_app_data()?;
    let dir = local_app_data
        .join(APP_DATA_DIR)
        .join(if elevated { "webview-admin" } else { "webview" });
    if path_has_link_component(&dir).ok()? {
        return None;
    }
    fs::create_dir_all(&dir).ok()?;
    if path_has_link_component(&dir).ok()? {
        return None;
    }
    let metadata = fs::symlink_metadata(&dir).ok()?;
    if metadata.file_type().is_symlink() || is_reparse_point(&metadata) || !metadata.is_dir() {
        return None;
    }
    Some(dir)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Never trust an inherited override for the WebView2 profile location.
    unsafe {
        std::env::remove_var("WEBVIEW2_USER_DATA_FOLDER");
    }
    let roots = StationRoots::from_environment();
    let webview_data_dir = resolve_webview2_data_dir();
    if let Some(ref dir) = webview_data_dir {
        // Safe: runs strictly single-threaded at process startup before Tauri/WebView2 initializes.
        unsafe {
            std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", dir);
        }
    }

    if let Some(ref roots) = roots {
        let _ = roots.ensure_layout();
        if let Some(local_app_data) = paths::resolve_effective_local_app_data() {
            let current_exe = std::env::current_exe().ok();
            let seed_roots = migration::default_read_only_seed_roots();
            let _ = migration::run_startup_install_and_migration(
                roots,
                current_exe.as_deref(),
                &local_app_data,
                &seed_roots,
                true,
            );
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let mut win_builder = tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::default(),
            )
            .title("HiVE Station")
            .inner_size(1280.0, 820.0)
            .min_inner_size(1024.0, 680.0)
            .center()
            .resizable(true)
            .decorations(false)
            .theme(Some(tauri::Theme::Dark))
            .background_color(tauri::window::Color(11, 15, 25, 255));

            if let Some(ref data_dir) = webview_data_dir {
                win_builder = win_builder.data_directory(data_dir.clone());
            }

            win_builder.build()?;
            Ok(())
        })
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
            commands::install_official_prebuilt,
            commands::build_port,
            commands::precompile_port_pipelines,
            commands::launch_port,
            commands::check_process_running,
            commands::stop_running_port,
            commands::read_port_log,
            commands::read_port_ops_log,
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
            commands::open_external_repo_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running HiVE Station");
}
