use crate::community::HardwareRig;
use std::io;

#[cfg(windows)]
const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as isize;
#[cfg(windows)]
const KEY_READ: u32 = 0x0002_0019;
#[cfg(windows)]
const REG_SZ: u32 = 1;
#[cfg(windows)]
const REG_EXPAND_SZ: u32 = 2;
#[cfg(windows)]
const REG_QWORD: u32 = 11;

/// Reads only CPU model, total RAM, and primary GPU adapter on explicit user action.
/// Collects zero machine identifiers and transmits zero telemetry.
pub fn detect_local_hardware_opt_in() -> io::Result<HardwareRig> {
    #[cfg(windows)]
    {
        detect_windows()
    }
    #[cfg(not(windows))]
    {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "hardware detection is available only on Windows",
        ))
    }
}

#[cfg(windows)]
fn detect_windows() -> io::Result<HardwareRig> {
    let cpu = read_registry_string(
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .unwrap_or_default()
    .trim()
    .to_string();
    let ram_gb = total_ram_gb().unwrap_or_default();
    let (gpu_model, gpu_vendor, vram_gb) =
        primary_gpu().unwrap_or_else(|| (String::new(), "Unknown".into(), 0));
    Ok(HardwareRig {
        cpu,
        gpu: gpu_model,
        gpu_vendor,
        vram_gb,
        ram_gb,
    })
}

#[cfg(windows)]
fn primary_gpu() -> Option<(String, String, u32)> {
    let class = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let mut candidates = Vec::new();
    for index in 0..32 {
        let subkey = format!(r"{class}\{index:04}");
        let Some(model) = read_registry_string(&subkey, "DriverDesc")
            .or_else(|| read_registry_string(&subkey, "Device Description"))
        else {
            continue;
        };
        let normalized = model.to_ascii_lowercase();
        let vendor = if normalized.contains("nvidia") || normalized.contains("geforce") {
            "NVIDIA"
        } else if normalized.contains("amd") || normalized.contains("radeon") {
            "AMD"
        } else if normalized.contains("intel") || normalized.contains("arc") {
            "Intel"
        } else {
            "Unknown"
        };
        if vendor == "Unknown" {
            continue;
        }
        let vram = read_registry_qword(&subkey, "HardwareInformation.qwMemorySize")
            .or_else(|| read_registry_qword(&subkey, "MemorySize"))
            .map(|bytes| (bytes / (1024 * 1024 * 1024)).min(u64::from(u32::MAX)) as u32)
            .unwrap_or_default();
        let preference = match vendor {
            "NVIDIA" => 3,
            "AMD" => 2,
            _ => 1,
        };
        candidates.push((preference, model.trim().to_string(), vendor.to_string(), vram));
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.3.cmp(&a.3)));
    candidates
        .into_iter()
        .next()
        .map(|(_, model, vendor, vram)| (model, vendor, vram))
}

#[cfg(windows)]
fn total_ram_gb() -> Option<u32> {
    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut MemoryStatusEx) -> i32;
    }
    let mut status = MemoryStatusEx {
        length: std::mem::size_of::<MemoryStatusEx>() as u32,
        memory_load: 0,
        total_phys: 0,
        avail_phys: 0,
        total_page_file: 0,
        avail_page_file: 0,
        total_virtual: 0,
        avail_virtual: 0,
        avail_extended_virtual: 0,
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    (ok != 0)
        .then(|| ((status.total_phys + (1024 * 1024 * 1024 / 2)) / (1024 * 1024 * 1024)) as u32)
}

#[cfg(windows)]
fn read_registry_string(subkey: &str, value_name: &str) -> Option<String> {
    let (kind, bytes) = read_registry_value(subkey, value_name)?;
    if kind != REG_SZ && kind != REG_EXPAND_SZ {
        return None;
    }
    let utf16: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    Some(String::from_utf16_lossy(&utf16))
}

#[cfg(windows)]
fn read_registry_qword(subkey: &str, value_name: &str) -> Option<u64> {
    let (kind, bytes) = read_registry_value(subkey, value_name)?;
    if kind != REG_QWORD || bytes.len() < 8 {
        return None;
    }
    Some(u64::from_le_bytes(bytes[..8].try_into().ok()?))
}

#[cfg(windows)]
fn read_registry_value(subkey: &str, value_name: &str) -> Option<(u32, Vec<u8>)> {
    type HKey = isize;
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(
            key: HKey,
            subkey: *const u16,
            options: u32,
            access: u32,
            result: *mut HKey,
        ) -> i32;
        fn RegQueryValueExW(
            key: HKey,
            value_name: *const u16,
            reserved: *mut u32,
            kind: *mut u32,
            data: *mut u8,
            size: *mut u32,
        ) -> i32;
        fn RegCloseKey(key: HKey) -> i32;
    }
    let subkey: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
    let value_name: Vec<u16> = value_name.encode_utf16().chain(Some(0)).collect();
    let mut key: HKey = 0;
    if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut key) } != 0 {
        return None;
    }
    let mut kind = 0_u32;
    let mut size = 0_u32;
    let query_size = unsafe {
        RegQueryValueExW(
            key,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if query_size != 0 || size == 0 || size > 16 * 1024 {
        unsafe { RegCloseKey(key) };
        return None;
    }
    let mut bytes = vec![0_u8; size as usize];
    let query_data = unsafe {
        RegQueryValueExW(
            key,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            bytes.as_mut_ptr(),
            &mut size,
        )
    };
    unsafe { RegCloseKey(key) };
    if query_data != 0 {
        return None;
    }
    bytes.truncate(size as usize);
    Some((kind, bytes))
}
