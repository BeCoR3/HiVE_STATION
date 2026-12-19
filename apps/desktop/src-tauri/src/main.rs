#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn maybe_run_nvprofile_helper() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        return;
    }

    let mut apply_mb: Option<u32> = None;
    let mut remove_all = false;
    let mut result_path: Option<String> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--apply-nvprofile" => {
                if let Some(val) = args.get(i + 1) {
                    apply_mb = val.parse::<u32>().ok();
                    i += 1;
                }
            }
            "--remove-nvprofile" => {
                remove_all = true;
            }
            "--result" => {
                if let Some(val) = args.get(i + 1) {
                    result_path = Some(val.clone());
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }

    let res = if let Some(mb) = apply_mb {
        Some(hive_core::nvprofile::apply_profile(mb))
    } else if remove_all {
        Some(hive_core::nvprofile::remove_all_profiles())
    } else {
        None
    };

    if let Some(result) = res {
        let code = if result.ok { 0 } else { 1 };
        if let Some(path) = result_path
            && let Ok(json) = serde_json::to_string(&result)
        {
            let _ = std::fs::write(path, json);
        }
        std::process::exit(code);
    }
}

fn main() {
    maybe_run_nvprofile_helper();
    hive_station_desktop_lib::run();
}
