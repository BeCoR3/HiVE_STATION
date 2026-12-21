#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn maybe_run_nvprofile_helper() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args
        .iter()
        .any(|arg| arg == "--apply-nvprofile" || arg == "--remove-nvprofile")
    {
        return;
    }

    let mut apply_mb: Option<u32> = None;
    let mut remove_all = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--apply-nvprofile" => {
                let Some(val) = args.get(i + 1) else {
                    std::process::exit(2);
                };
                let Ok(mb) = val.parse::<u32>() else {
                    std::process::exit(2);
                };
                if !(256..=4096).contains(&mb) {
                    std::process::exit(2);
                }
                apply_mb = Some(mb);
                i += 2;
            }
            "--remove-nvprofile" => {
                remove_all = true;
                i += 1;
            }
            _ => std::process::exit(2),
        }
    }

    if apply_mb.is_some() && remove_all {
        std::process::exit(2);
    }

    let res = if let Some(mb) = apply_mb {
        Some(hive_core::nvprofile::apply_profile(mb))
    } else if remove_all {
        Some(hive_core::nvprofile::remove_all_profiles())
    } else {
        None
    };

    if let Some(result) = res {
        std::process::exit(if result.ok { 0 } else { 1 });
    }
}

fn main() {
    maybe_run_nvprofile_helper();
    hive_station_desktop_lib::run();
}
