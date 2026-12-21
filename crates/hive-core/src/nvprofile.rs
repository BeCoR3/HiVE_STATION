//! Opt-in NVIDIA DRS Shader Heap (`0x001ABC0F`) manager.
//!
//! Dynamically loads `nvapi64.dll` exclusively from `System32` (`LOAD_LIBRARY_SEARCH_SYSTEM32`)
//! so runner binaries (`bogdy.exe`, `larp.exe`) can remain 100% read-only with zero NVAPI write
//! imports. Gracefully reports `nvidia_available: false` on non-NVIDIA systems.

use serde::{Deserialize, Serialize};

/// NVIDIA DRS setting ID for Shader Heap size (bytes, stored as DWORD = MB << 20).
pub const SHADER_HEAP_SETTING_ID: u32 = 0x001A_BC0F;

/// Default DRS profile names for supported runner executables.
pub const DEFAULT_LARP_PROFILE_NAME: &str = "HiveQueen Larp";
pub const DEFAULT_VICTORY_PROFILE_NAME: &str = "HiveQueen Victory";
pub const DEFAULT_VODKA_PROFILE_NAME: &str = "HiveQueen Vodka";

/// Runner executables managed by `query_status` and `apply_profile`.
pub const TARGET_EXES: &[&str] = &["bogdy.exe", "vodka.exe", "larp.exe"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NvExeProfileStatus {
    pub exe_name: String,
    pub profile_found: bool,
    pub profile_name: String,
    pub shader_heap_mb: Option<u32>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NvProfileStatus {
    pub nvidia_available: bool,
    pub setting_id: u32,
    pub targets: Vec<NvExeProfileStatus>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NvProfileApplyResult {
    pub ok: bool,
    pub nvidia_available: bool,
    pub shader_heap_mb: u32,
    pub applied_targets: Vec<String>,
    pub needs_admin: bool,
    pub message: String,
}

fn default_profile_name_for_exe(exe_name: &str) -> &'static str {
    let lower = exe_name.to_ascii_lowercase();
    if lower.starts_with("bogdy") {
        DEFAULT_VICTORY_PROFILE_NAME
    } else if lower.starts_with("vodka") {
        DEFAULT_VODKA_PROFILE_NAME
    } else {
        DEFAULT_LARP_PROFILE_NAME
    }
}

/// Strictly read-only query of the NVIDIA DRS Shader Heap setting (`0x001ABC0F`) for
/// `bogdy.exe` and `larp.exe`. Returns a non-error `nvidia_available: false` status on
/// systems without an active NVIDIA driver.
pub fn query_status() -> NvProfileStatus {
    query_targets_status(TARGET_EXES)
}

/// Strictly read-only query for a single executable name (e.g. `"larp.exe"` or `"bogdy.exe"`).
pub fn query_exe_status(exe_name: &str) -> NvProfileStatus {
    query_targets_status(&[exe_name])
}

/// Explicitly writes Shader Heap (`0x001ABC0F`) in MB (`256..=4096`) for both `bogdy.exe`
/// and `larp.exe` after explicit user consent.
pub fn apply_profile(megabytes: u32) -> NvProfileApplyResult {
    apply_targets_profile(megabytes, TARGET_EXES, None)
}

/// Explicitly writes Shader Heap (`0x001ABC0F`) in MB (`256..=4096`) for a single executable.
pub fn apply_exe_profile(
    megabytes: u32,
    exe_name: &str,
    custom_profile_name: Option<&str>,
) -> NvProfileApplyResult {
    apply_targets_profile(megabytes, &[exe_name], custom_profile_name)
}

/// Explicitly removes the custom NVIDIA DRS profile associated with `exe_name`.
pub fn remove_profile(exe_name: &str) -> NvProfileApplyResult {
    #[cfg(windows)]
    {
        imp::remove_profile_win(exe_name)
    }
    #[cfg(not(windows))]
    {
        let _ = exe_name;
        NvProfileApplyResult {
            ok: false,
            nvidia_available: false,
            shader_heap_mb: 0,
            applied_targets: Vec::new(),
            needs_admin: false,
            message: "Perfis NVIDIA DRS estão disponíveis apenas no Windows.".into(),
        }
    }
}

/// Removes custom NVIDIA DRS profiles for both `bogdy.exe` and `larp.exe` in one call.
pub fn remove_all_profiles() -> NvProfileApplyResult {
    let mut removed = Vec::new();
    for exe in TARGET_EXES {
        let res = remove_profile(exe);
        if !res.ok {
            return NvProfileApplyResult {
                applied_targets: removed,
                ..res
            };
        }
        if !res.applied_targets.is_empty() {
            removed.extend(res.applied_targets);
        }
    }
    let message = if removed.is_empty() {
        "Nenhum perfil customizado encontrado para bogdy.exe ou larp.exe (driver já está no padrão)."
            .to_string()
    } else {
        format!(
            "Perfis NVIDIA removidos com sucesso ({}). Driver voltou ao padrão.",
            removed.join(", ")
        )
    };
    NvProfileApplyResult {
        ok: true,
        nvidia_available: true,
        shader_heap_mb: 0,
        applied_targets: removed,
        needs_admin: false,
        message,
    }
}

/// Tries applying Shader Heap (`0x001ABC0F`) directly; if the NVIDIA driver requires elevation
/// (`-137`, `-170`, or `-1`), launches a headless UAC-elevated helper of this same executable
/// (`--apply-nvprofile <MB>`; result returns strictly via process exit code, never a temp file).
pub fn apply_profile_with_uac(megabytes: u32) -> NvProfileApplyResult {
    let direct = apply_profile(megabytes);
    if direct.ok || !direct.needs_admin {
        return direct;
    }
    #[cfg(windows)]
    {
        imp::run_elevated_nvprofile_helper(&format!("--apply-nvprofile {megabytes}"), megabytes)
    }
    #[cfg(not(windows))]
    {
        direct
    }
}

/// Tries removing custom profiles for both `bogdy.exe` and `larp.exe`; if elevation is required,
/// launches a headless UAC-elevated helper of this same executable (`--remove-nvprofile`).
pub fn remove_all_profiles_with_uac() -> NvProfileApplyResult {
    let direct = remove_all_profiles();
    if direct.ok || !direct.needs_admin {
        return direct;
    }
    #[cfg(windows)]
    {
        imp::run_elevated_nvprofile_helper("--remove-nvprofile", 0)
    }
    #[cfg(not(windows))]
    {
        direct
    }
}

fn query_targets_status(targets: &[&str]) -> NvProfileStatus {
    #[cfg(windows)]
    {
        imp::query_targets_status_win(targets)
    }
    #[cfg(not(windows))]
    {
        let _ = targets;
        NvProfileStatus {
            nvidia_available: false,
            setting_id: SHADER_HEAP_SETTING_ID,
            targets: Vec::new(),
            message: "NVAPI disponível apenas no Windows.".into(),
        }
    }
}

fn apply_targets_profile(
    megabytes: u32,
    targets: &[&str],
    custom_profile_name: Option<&str>,
) -> NvProfileApplyResult {
    if !(256..=4096).contains(&megabytes) {
        return NvProfileApplyResult {
            ok: false,
            nvidia_available: true,
            shader_heap_mb: megabytes,
            applied_targets: Vec::new(),
            needs_admin: false,
            message: "Valor inválido: escolha entre 256 MB e 4096 MB.".into(),
        };
    }
    #[cfg(windows)]
    {
        imp::apply_targets_profile_win(megabytes, targets, custom_profile_name)
    }
    #[cfg(not(windows))]
    {
        let _ = (targets, custom_profile_name);
        NvProfileApplyResult {
            ok: false,
            nvidia_available: false,
            shader_heap_mb: megabytes,
            applied_targets: Vec::new(),
            needs_admin: false,
            message: "Perfis NVIDIA DRS estão disponíveis apenas no Windows.".into(),
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::{CString, c_char, c_void};
    use std::ptr::null_mut;

    const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;

    const NVAPI_OK: i32 = 0;
    const NVAPI_INVALID_USER_PRIVILEGE: i32 = -137;
    const NVAPI_SETTING_NOT_FOUND: i32 = -160;
    const NVAPI_EXECUTABLE_NOT_FOUND: i32 = -166;
    const NVAPI_ACCESS_DENIED: i32 = -170;
    const NVAPI_ERROR: i32 = -1;
    const UNICODE_LEN: usize = 2048;

    const ID_INITIALIZE: u32 = 0x0150_E828;
    const ID_CREATE_SESSION: u32 = 0x0694_D52E;
    const ID_DESTROY_SESSION: u32 = 0xDAD9_CFF8;
    const ID_LOAD_SETTINGS: u32 = 0x375D_BD6B;
    const ID_SAVE_SETTINGS: u32 = 0xFCBC_7E14;
    const ID_CREATE_PROFILE: u32 = 0xCC17_6068;
    const ID_DELETE_PROFILE: u32 = 0x1709_3206;
    const ID_FIND_PROFILE_BY_NAME: u32 = 0x7E4A_9A0B;
    const ID_CREATE_APPLICATION: u32 = 0x4347_A9DE;
    const ID_FIND_APPLICATION_BY_NAME: u32 = 0xEEE5_66B2;
    const ID_GET_SETTING: u32 = 0x73BF_8338;
    const ID_SET_SETTING: u32 = 0x577D_D202;
    const ID_GET_PROFILE_INFO: u32 = 0x61CD_6FD6;

    // Exact ABI struct sizes (matching NVAPI v1 definitions):
    // NVDRS_PROFILE_V1:      4 + 4096 + 4 + 4 + 4 + 4 = 4116
    // NVDRS_APPLICATION_V1:  4 + 4 + 4096 + 4096 + 4096 = 12296
    // NVDRS_SETTING_V1:      4 + 4096 + 4 + 4 + 4 + 4 + 4 + 4100 + 4100 = 12320
    const PROFILE_SIZE: usize = 4116;
    const APPLICATION_SIZE: usize = 12296;
    const SETTING_SIZE: usize = 12320;
    const SETTING_ID_OFFSET: usize = 4100;
    const SETTING_TYPE_OFFSET: usize = 4104;
    const SETTING_CURRENT_DWORD_OFFSET: usize = 8220;
    const APP_NAME_OFFSET: usize = 8;
    const APP_FRIENDLY_NAME_OFFSET: usize = 8 + UNICODE_LEN * 2;
    const PROFILE_NAME_OFFSET: usize = 4;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
        fn FreeLibrary(module: *mut c_void) -> i32;
        fn GetProcAddress(module: *mut c_void, proc_name: *const c_char) -> *mut c_void;
    }

    type QueryInterfaceFn = unsafe extern "C" fn(id: u32) -> *mut c_void;
    type InitializeFn = unsafe extern "C" fn() -> i32;
    type CreateSessionFn = unsafe extern "C" fn(session: *mut *mut c_void) -> i32;
    type SessionOnlyFn = unsafe extern "C" fn(session: *mut c_void) -> i32;
    type CreateProfileFn = unsafe extern "C" fn(
        session: *mut c_void,
        profile_buf: *mut c_void,
        profile_handle: *mut *mut c_void,
    ) -> i32;
    type DeleteProfileFn =
        unsafe extern "C" fn(session: *mut c_void, profile_handle: *mut c_void) -> i32;
    type FindProfileByNameFn = unsafe extern "C" fn(
        session: *mut c_void,
        name_u16: *const u16,
        profile_handle: *mut *mut c_void,
    ) -> i32;
    type CreateApplicationFn = unsafe extern "C" fn(
        session: *mut c_void,
        profile_handle: *mut c_void,
        app_buf: *mut c_void,
    ) -> i32;
    type FindApplicationByNameFn = unsafe extern "C" fn(
        session: *mut c_void,
        app_name_u16: *const u16,
        profile_handle: *mut *mut c_void,
        app_buf: *mut c_void,
    ) -> i32;
    type GetSettingFn = unsafe extern "C" fn(
        session: *mut c_void,
        profile_handle: *mut c_void,
        setting_id: u32,
        setting_buf: *mut c_void,
    ) -> i32;
    type SetSettingFn = unsafe extern "C" fn(
        session: *mut c_void,
        profile_handle: *mut c_void,
        setting_buf: *mut c_void,
    ) -> i32;
    type GetProfileInfoFn = unsafe extern "C" fn(
        session: *mut c_void,
        profile_handle: *mut c_void,
        profile_buf: *mut c_void,
    ) -> i32;

    const fn struct_version(size: usize, ver: u32) -> u32 {
        (size as u32) | (ver << 16)
    }

    fn encode_unicode_2048(text: &str) -> Vec<u16> {
        let mut buf = vec![0u16; UNICODE_LEN];
        for (dst, ch) in buf.iter_mut().take(UNICODE_LEN - 1).zip(text.encode_utf16()) {
            *dst = ch;
        }
        buf
    }

    fn write_unicode(buf: &mut [u8], byte_offset: usize, text: &str) {
        let encoded = encode_unicode_2048(text);
        let max_bytes = UNICODE_LEN * 2;
        for (idx, unit) in encoded.iter().enumerate() {
            let pos = byte_offset + idx * 2;
            if pos + 2 > buf.len() || idx * 2 >= max_bytes {
                break;
            }
            let bytes = unit.to_le_bytes();
            buf[pos] = bytes[0];
            buf[pos + 1] = bytes[1];
        }
    }

    fn read_unicode(buf: &[u8], byte_offset: usize) -> String {
        let mut units = Vec::new();
        for idx in 0..UNICODE_LEN {
            let pos = byte_offset + idx * 2;
            if pos + 2 > buf.len() {
                break;
            }
            let u = u16::from_le_bytes([buf[pos], buf[pos + 1]]);
            if u == 0 {
                break;
            }
            units.push(u);
        }
        String::from_utf16_lossy(&units)
    }

    fn write_u32(buf: &mut [u8], offset: usize, value: u32) {
        buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn read_u32(buf: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes([buf[offset], buf[offset + 1], buf[offset + 2], buf[offset + 3]])
    }

    fn alloc_aligned(byte_size: usize) -> Vec<u8> {
        vec![0u8; byte_size]
    }

    struct NvApi {
        module: *mut c_void,
        query: QueryInterfaceFn,
    }

    impl NvApi {
        fn open() -> Result<Self, String> {
            let dll_w: Vec<u16> = "nvapi64.dll".encode_utf16().chain(Some(0)).collect();
            let module =
                unsafe { LoadLibraryExW(dll_w.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
            if module.is_null() {
                return Err(
                    "nvapi64.dll não encontrada em System32 (GPU NVIDIA não detectada).".into(),
                );
            }
            let sym = CString::new("nvapi_QueryInterface").unwrap();
            let qi_ptr = unsafe { GetProcAddress(module, sym.as_ptr()) };
            if qi_ptr.is_null() {
                unsafe { FreeLibrary(module) };
                return Err("nvapi_QueryInterface não encontrada em nvapi64.dll.".into());
            }
            let query: QueryInterfaceFn =
                unsafe { std::mem::transmute::<*mut c_void, QueryInterfaceFn>(qi_ptr) };
            let init_ptr = unsafe { query(ID_INITIALIZE) };
            if init_ptr.is_null() {
                unsafe { FreeLibrary(module) };
                return Err("NvAPI_Initialize não encontrada em nvapi64.dll.".into());
            }
            let init: InitializeFn =
                unsafe { std::mem::transmute::<*mut c_void, InitializeFn>(init_ptr) };
            let rc = unsafe { init() };
            if rc != NVAPI_OK {
                unsafe { FreeLibrary(module) };
                return Err(format!(
                    "NvAPI_Initialize falhou (código {rc}). Driver NVIDIA ativo?"
                ));
            }
            Ok(Self { module, query })
        }

        fn fn_ptr(&self, id: u32) -> Result<*mut c_void, String> {
            let ptr = unsafe { (self.query)(id) };
            if ptr.is_null() {
                return Err(format!(
                    "Símbolo NVAPI 0x{id:08X} indisponível neste driver."
                ));
            }
            Ok(ptr)
        }
    }

    impl Drop for NvApi {
        fn drop(&mut self) {
            if !self.module.is_null() {
                unsafe { FreeLibrary(self.module) };
            }
        }
    }

    struct NvSession<'a> {
        api: &'a NvApi,
        handle: *mut c_void,
    }

    impl<'a> NvSession<'a> {
        fn open(api: &'a NvApi) -> Result<Self, String> {
            let create: CreateSessionFn =
                unsafe { std::mem::transmute::<*mut c_void, CreateSessionFn>(api.fn_ptr(ID_CREATE_SESSION)?) };
            let mut handle = null_mut();
            let rc = unsafe { create(&mut handle) };
            if rc != NVAPI_OK || handle.is_null() {
                return Err(format!("Falha ao criar sessão NVAPI (código {rc})."));
            }
            let load: SessionOnlyFn =
                unsafe { std::mem::transmute::<*mut c_void, SessionOnlyFn>(api.fn_ptr(ID_LOAD_SETTINGS)?) };
            let rc = unsafe { load(handle) };
            if rc != NVAPI_OK {
                if let Ok(destroy_ptr) = api.fn_ptr(ID_DESTROY_SESSION) {
                    let destroy: SessionOnlyFn =
                        unsafe { std::mem::transmute::<*mut c_void, SessionOnlyFn>(destroy_ptr) };
                    unsafe { destroy(handle) };
                }
                return Err(format!("Falha ao ler perfis NVAPI (código {rc})."));
            }
            Ok(Self { api, handle })
        }
    }

    impl Drop for NvSession<'_> {
        fn drop(&mut self) {
            if !self.handle.is_null()
                && let Ok(destroy_ptr) = self.api.fn_ptr(ID_DESTROY_SESSION)
            {
                let destroy: SessionOnlyFn =
                    unsafe { std::mem::transmute::<*mut c_void, SessionOnlyFn>(destroy_ptr) };
                unsafe { destroy(self.handle) };
            }
        }
    }

    fn format_write_error(call: &str, rc: i32) -> (bool, String) {
        if rc == NVAPI_INVALID_USER_PRIVILEGE || rc == NVAPI_ACCESS_DENIED || rc == NVAPI_ERROR {
            (
                true,
                format!(
                    "Permissão de Administrador necessária para gravar no driver NVIDIA ({call}, código {rc}). \
                     O HiVE Station solicitará elevação pontual (UAC) apenas para gravar o perfil 0x001ABC0F."
                ),
            )
        } else {
            (false, format!("Falha em {call} (código {rc})."))
        }
    }

    pub fn run_elevated_nvprofile_helper(
        mode_arg: &str,
        shader_heap_mb: u32,
    ) -> NvProfileApplyResult {
        use std::ffi::c_void;
        use std::ptr::{null, null_mut};

        const SEE_MASK_NOCLOSEPROCESS: u32 = 0x0000_0040;
        const SW_HIDE: i32 = 0;
        const ERROR_CANCELLED: u32 = 1223;
        const WAIT_OBJECT_0: u32 = 0x0000_0000;
        const WAIT_TIMEOUT: u32 = 0x0000_0102;

        let is_remove = mode_arg == "--remove-nvprofile";
        let is_apply = mode_arg == format!("--apply-nvprofile {shader_heap_mb}")
            && (256..=4096).contains(&shader_heap_mb);
        if !is_remove && !is_apply {
            return NvProfileApplyResult {
                ok: false,
                nvidia_available: true,
                shader_heap_mb,
                applied_targets: Vec::new(),
                needs_admin: true,
                message: "Modo inválido para o assistente elevado NVIDIA.".into(),
            };
        }

        #[repr(C)]
        struct ShellExecuteInfoW {
            cb_size: u32,
            f_mask: u32,
            hwnd: *mut c_void,
            lp_verb: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show: i32,
            h_inst_app: *mut c_void,
            lp_id_list: *mut c_void,
            lp_class: *const u16,
            hkey_class: *mut c_void,
            dw_hot_key: u32,
            h_icon_or_monitor: *mut c_void,
            h_process: *mut c_void,
        }

        #[link(name = "shell32")]
        unsafe extern "system" {
            fn ShellExecuteExW(exec_info: *mut ShellExecuteInfoW) -> i32;
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn WaitForSingleObject(handle: *mut c_void, ms: u32) -> u32;
            fn GetExitCodeProcess(handle: *mut c_void, exit_code: *mut u32) -> i32;
            fn CloseHandle(handle: *mut c_void) -> i32;
            fn GetLastError() -> u32;
        }

        let current_exe = match std::env::current_exe() {
            Ok(p) => p,
            Err(e) => {
                return NvProfileApplyResult {
                    ok: false,
                    nvidia_available: true,
                    shader_heap_mb,
                    applied_targets: Vec::new(),
                    needs_admin: true,
                    message: format!("Não foi possível localizar o executável atual para elevação UAC: {e}"),
                };
            }
        };

        let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
        let verb_w = wide("runas");
        let file_w = wide(&current_exe.to_string_lossy());
        let params_str = if is_remove {
            "--remove-nvprofile".to_string()
        } else {
            format!("--apply-nvprofile {shader_heap_mb}")
        };
        let params_w = wide(&params_str);

        let mut info = ShellExecuteInfoW {
            cb_size: std::mem::size_of::<ShellExecuteInfoW>() as u32,
            f_mask: SEE_MASK_NOCLOSEPROCESS,
            hwnd: null_mut(),
            lp_verb: verb_w.as_ptr(),
            lp_file: file_w.as_ptr(),
            lp_parameters: params_w.as_ptr(),
            lp_directory: null(),
            n_show: SW_HIDE,
            h_inst_app: null_mut(),
            lp_id_list: null_mut(),
            lp_class: null(),
            hkey_class: null_mut(),
            dw_hot_key: 0,
            h_icon_or_monitor: null_mut(),
            h_process: null_mut(),
        };

        let ok = unsafe { ShellExecuteExW(&mut info) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            let msg = if err == ERROR_CANCELLED {
                "Autorização de Administrador (UAC) cancelada pelo usuário.".to_string()
            } else {
                format!("Não foi possível abrir o assistente elevado para gravar o perfil NVIDIA (erro Win32 {err}).")
            };
            return NvProfileApplyResult {
                ok: false,
                nvidia_available: true,
                shader_heap_mb,
                applied_targets: Vec::new(),
                needs_admin: true,
                message: msg,
            };
        }

        let mut exit_code: u32 = 1;
        if !info.h_process.is_null() {
            let wait_rc = unsafe { WaitForSingleObject(info.h_process, 30_000) };
            if wait_rc == WAIT_OBJECT_0 {
                let _ = unsafe { GetExitCodeProcess(info.h_process, &mut exit_code) };
            }
            unsafe {
                CloseHandle(info.h_process);
            }
            if wait_rc == WAIT_TIMEOUT {
                return NvProfileApplyResult {
                    ok: false,
                    nvidia_available: true,
                    shader_heap_mb,
                    applied_targets: Vec::new(),
                    needs_admin: true,
                    message: "Tempo esgotado aguardando o assistente elevado de perfil NVIDIA."
                        .into(),
                };
            }
            if wait_rc != WAIT_OBJECT_0 {
                return NvProfileApplyResult {
                    ok: false,
                    nvidia_available: true,
                    shader_heap_mb,
                    applied_targets: Vec::new(),
                    needs_admin: true,
                    message: "Não foi possível aguardar o assistente elevado de perfil NVIDIA."
                        .into(),
                };
            }
        }

        if exit_code == 0 {
            let applied_targets = TARGET_EXES
                .iter()
                .map(|name| (*name).to_string())
                .collect();
            let message = if is_remove {
                "Perfis NVIDIA DRS removidos com sucesso (elevação UAC). Driver voltou ao padrão."
                    .to_string()
            } else {
                format!(
                    "Perfil NVIDIA DRS aplicado com sucesso: Shader Heap {} MB (elevação UAC).",
                    shader_heap_mb
                )
            };
            return NvProfileApplyResult {
                ok: true,
                nvidia_available: true,
                shader_heap_mb: if is_remove { 0 } else { shader_heap_mb },
                applied_targets,
                needs_admin: false,
                message,
            };
        }

        NvProfileApplyResult {
            ok: false,
            nvidia_available: true,
            shader_heap_mb,
            applied_targets: Vec::new(),
            needs_admin: true,
            message: format!(
                "O assistente elevado NVIDIA não concluiu a operação (código {exit_code}). Verifique se o driver NVIDIA está ativo."
            ),
        }
    }

    pub fn query_targets_status_win(targets: &[&str]) -> NvProfileStatus {
        let api = match NvApi::open() {
            Ok(api) => api,
            Err(msg) => {
                return NvProfileStatus {
                    nvidia_available: false,
                    setting_id: SHADER_HEAP_SETTING_ID,
                    targets: Vec::new(),
                    message: msg,
                };
            }
        };

        let session = match NvSession::open(&api) {
            Ok(s) => s,
            Err(msg) => {
                return NvProfileStatus {
                    nvidia_available: true,
                    setting_id: SHADER_HEAP_SETTING_ID,
                    targets: Vec::new(),
                    message: msg,
                };
            }
        };

        let (find_app, get_profile_info, get_setting): (
            FindApplicationByNameFn,
            GetProfileInfoFn,
            GetSettingFn,
        ) = match (
            api.fn_ptr(ID_FIND_APPLICATION_BY_NAME),
            api.fn_ptr(ID_GET_PROFILE_INFO),
            api.fn_ptr(ID_GET_SETTING),
        ) {
            (Ok(fa), Ok(gp), Ok(gs)) => unsafe {
                (
                    std::mem::transmute::<*mut c_void, FindApplicationByNameFn>(fa),
                    std::mem::transmute::<*mut c_void, GetProfileInfoFn>(gp),
                    std::mem::transmute::<*mut c_void, GetSettingFn>(gs),
                )
            },
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => {
                return NvProfileStatus {
                    nvidia_available: true,
                    setting_id: SHADER_HEAP_SETTING_ID,
                    targets: Vec::new(),
                    message: e,
                };
            }
        };

        let mut results = Vec::with_capacity(targets.len());
        let mut summary_parts = Vec::with_capacity(targets.len());

        for exe_name in targets {
            let mut app_buf = alloc_aligned(APPLICATION_SIZE);
            write_u32(&mut app_buf, 0, struct_version(APPLICATION_SIZE, 1));
            let exe_w = encode_unicode_2048(exe_name);
            let mut profile_handle = null_mut();
            let rc = unsafe {
                find_app(
                    session.handle,
                    exe_w.as_ptr(),
                    &mut profile_handle,
                    app_buf.as_mut_ptr().cast(),
                )
            };

            let status = if rc == NVAPI_EXECUTABLE_NOT_FOUND {
                NvExeProfileStatus {
                    exe_name: (*exe_name).to_string(),
                    profile_found: false,
                    profile_name: String::new(),
                    shader_heap_mb: None,
                    message: format!(
                        "Nenhum perfil customizado encontrado para {exe_name} (usando padrão do driver)."
                    ),
                }
            } else if rc != NVAPI_OK {
                NvExeProfileStatus {
                    exe_name: (*exe_name).to_string(),
                    profile_found: false,
                    profile_name: String::new(),
                    shader_heap_mb: None,
                    message: format!("Erro ao consultar {exe_name} (código {rc})."),
                }
            } else {
                let mut prof_buf = alloc_aligned(PROFILE_SIZE);
                write_u32(&mut prof_buf, 0, struct_version(PROFILE_SIZE, 1));
                let profile_name = unsafe {
                    if get_profile_info(session.handle, profile_handle, prof_buf.as_mut_ptr().cast())
                        == NVAPI_OK
                    {
                        read_unicode(&prof_buf, PROFILE_NAME_OFFSET)
                    } else {
                        "(perfil NVIDIA)".to_string()
                    }
                };

                let mut set_buf = alloc_aligned(SETTING_SIZE);
                write_u32(&mut set_buf, 0, struct_version(SETTING_SIZE, 1));
                let set_rc = unsafe {
                    get_setting(
                        session.handle,
                        profile_handle,
                        SHADER_HEAP_SETTING_ID,
                        set_buf.as_mut_ptr().cast(),
                    )
                };
                if set_rc == NVAPI_SETTING_NOT_FOUND {
                    NvExeProfileStatus {
                        exe_name: (*exe_name).to_string(),
                        profile_found: true,
                        profile_name: profile_name.clone(),
                        shader_heap_mb: None,
                        message: format!(
                            "Perfil \"{profile_name}\" existe para {exe_name}, mas Shader Heap (0x001ABC0F) está no padrão."
                        ),
                    }
                } else if set_rc != NVAPI_OK {
                    NvExeProfileStatus {
                        exe_name: (*exe_name).to_string(),
                        profile_found: true,
                        profile_name: profile_name.clone(),
                        shader_heap_mb: None,
                        message: format!(
                            "Perfil \"{profile_name}\" encontrado, mas erro ao ler 0x001ABC0F (código {set_rc})."
                        ),
                    }
                } else {
                    let bytes_val = read_u32(&set_buf, SETTING_CURRENT_DWORD_OFFSET);
                    let mb = bytes_val >> 20;
                    NvExeProfileStatus {
                        exe_name: (*exe_name).to_string(),
                        profile_found: true,
                        profile_name: profile_name.clone(),
                        shader_heap_mb: Some(mb),
                        message: format!(
                            "Ativo para {exe_name}: {mb} MB (Perfil: \"{profile_name}\", ID 0x001ABC0F)."
                        ),
                    }
                }
            };

            let short = match status.shader_heap_mb {
                Some(mb) => format!("{exe_name}: {mb} MB"),
                None if status.profile_found => format!("{exe_name}: padrão"),
                None => format!("{exe_name}: sem perfil"),
            };
            summary_parts.push(short);
            results.push(status);
        }

        NvProfileStatus {
            nvidia_available: true,
            setting_id: SHADER_HEAP_SETTING_ID,
            targets: results,
            message: format!("NVIDIA DRS (0x001ABC0F) — {}", summary_parts.join(" · ")),
        }
    }

    pub fn apply_targets_profile_win(
        megabytes: u32,
        targets: &[&str],
        custom_profile_name: Option<&str>,
    ) -> NvProfileApplyResult {
        let api = match NvApi::open() {
            Ok(api) => api,
            Err(msg) => {
                return NvProfileApplyResult {
                    ok: false,
                    nvidia_available: false,
                    shader_heap_mb: megabytes,
                    applied_targets: Vec::new(),
                    needs_admin: false,
                    message: msg,
                };
            }
        };

        let session = match NvSession::open(&api) {
            Ok(s) => s,
            Err(msg) => {
                return NvProfileApplyResult {
                    ok: false,
                    nvidia_available: true,
                    shader_heap_mb: megabytes,
                    applied_targets: Vec::new(),
                    needs_admin: false,
                    message: msg,
                };
            }
        };

        let (save_settings, find_app, find_profile, create_profile, create_app, set_setting): (
            SessionOnlyFn,
            FindApplicationByNameFn,
            FindProfileByNameFn,
            CreateProfileFn,
            CreateApplicationFn,
            SetSettingFn,
        ) = match (
            api.fn_ptr(ID_SAVE_SETTINGS),
            api.fn_ptr(ID_FIND_APPLICATION_BY_NAME),
            api.fn_ptr(ID_FIND_PROFILE_BY_NAME),
            api.fn_ptr(ID_CREATE_PROFILE),
            api.fn_ptr(ID_CREATE_APPLICATION),
            api.fn_ptr(ID_SET_SETTING),
        ) {
            (Ok(sv), Ok(fa), Ok(fp), Ok(cp), Ok(ca), Ok(ss)) => unsafe {
                (
                    std::mem::transmute::<*mut c_void, SessionOnlyFn>(sv),
                    std::mem::transmute::<*mut c_void, FindApplicationByNameFn>(fa),
                    std::mem::transmute::<*mut c_void, FindProfileByNameFn>(fp),
                    std::mem::transmute::<*mut c_void, CreateProfileFn>(cp),
                    std::mem::transmute::<*mut c_void, CreateApplicationFn>(ca),
                    std::mem::transmute::<*mut c_void, SetSettingFn>(ss),
                )
            },
            (Err(e), _, _, _, _, _)
            | (_, Err(e), _, _, _, _)
            | (_, _, Err(e), _, _, _)
            | (_, _, _, Err(e), _, _)
            | (_, _, _, _, Err(e), _)
            | (_, _, _, _, _, Err(e)) => {
                return NvProfileApplyResult {
                    ok: false,
                    nvidia_available: true,
                    shader_heap_mb: megabytes,
                    applied_targets: Vec::new(),
                    needs_admin: false,
                    message: e,
                };
            }
        };

        let mut applied = Vec::with_capacity(targets.len());
        let bytes_value = megabytes << 20;

        for exe_name in targets {
            let profile_name = custom_profile_name
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| default_profile_name_for_exe(exe_name));

            let mut app_buf = alloc_aligned(APPLICATION_SIZE);
            write_u32(&mut app_buf, 0, struct_version(APPLICATION_SIZE, 1));
            let exe_w = encode_unicode_2048(exe_name);
            let mut profile_handle = null_mut();
            let mut rc = unsafe {
                find_app(
                    session.handle,
                    exe_w.as_ptr(),
                    &mut profile_handle,
                    app_buf.as_mut_ptr().cast(),
                )
            };

            if rc == NVAPI_EXECUTABLE_NOT_FOUND {
                let prof_name_w = encode_unicode_2048(profile_name);
                let find_prof_rc =
                    unsafe { find_profile(session.handle, prof_name_w.as_ptr(), &mut profile_handle) };
                if find_prof_rc != NVAPI_OK {
                    let mut prof_buf = alloc_aligned(PROFILE_SIZE);
                    write_u32(&mut prof_buf, 0, struct_version(PROFILE_SIZE, 1));
                    write_unicode(&mut prof_buf, PROFILE_NAME_OFFSET, profile_name);
                    rc = unsafe {
                        create_profile(
                            session.handle,
                            prof_buf.as_mut_ptr().cast(),
                            &mut profile_handle,
                        )
                    };
                    if rc != NVAPI_OK {
                        let (needs_admin, message) = format_write_error("DRS CreateProfile", rc);
                        return NvProfileApplyResult {
                            ok: false,
                            nvidia_available: true,
                            shader_heap_mb: megabytes,
                            applied_targets: applied,
                            needs_admin,
                            message,
                        };
                    }
                }

                app_buf.fill(0);
                write_u32(&mut app_buf, 0, struct_version(APPLICATION_SIZE, 1));
                write_unicode(&mut app_buf, APP_NAME_OFFSET, exe_name);
                write_unicode(&mut app_buf, APP_FRIENDLY_NAME_OFFSET, exe_name);
                rc = unsafe {
                    create_app(session.handle, profile_handle, app_buf.as_mut_ptr().cast())
                };
                if rc != NVAPI_OK {
                    let (needs_admin, message) = format_write_error("DRS CreateApplication", rc);
                    return NvProfileApplyResult {
                        ok: false,
                        nvidia_available: true,
                        shader_heap_mb: megabytes,
                        applied_targets: applied,
                        needs_admin,
                        message,
                    };
                }
            } else if rc != NVAPI_OK {
                return NvProfileApplyResult {
                    ok: false,
                    nvidia_available: true,
                    shader_heap_mb: megabytes,
                    applied_targets: applied,
                    needs_admin: false,
                    message: format!("Erro ao buscar {exe_name} na NVAPI (código {rc})."),
                };
            }

            let mut set_buf = alloc_aligned(SETTING_SIZE);
            write_u32(&mut set_buf, 0, struct_version(SETTING_SIZE, 1));
            write_u32(&mut set_buf, SETTING_ID_OFFSET, SHADER_HEAP_SETTING_ID);
            write_u32(&mut set_buf, SETTING_TYPE_OFFSET, 0); // NVDRS_DWORD_TYPE = 0
            write_u32(&mut set_buf, SETTING_CURRENT_DWORD_OFFSET, bytes_value);

            rc = unsafe { set_setting(session.handle, profile_handle, set_buf.as_mut_ptr().cast()) };
            if rc != NVAPI_OK {
                let (needs_admin, message) = format_write_error("DRS SetSetting", rc);
                return NvProfileApplyResult {
                    ok: false,
                    nvidia_available: true,
                    shader_heap_mb: megabytes,
                    applied_targets: applied,
                    needs_admin,
                    message,
                };
            }

            applied.push((*exe_name).to_string());
        }

        let save_rc = unsafe { save_settings(session.handle) };
        if save_rc != NVAPI_OK {
            let (needs_admin, message) = format_write_error("DRS SaveSettings", save_rc);
            return NvProfileApplyResult {
                ok: false,
                nvidia_available: true,
                shader_heap_mb: megabytes,
                applied_targets: Vec::new(),
                needs_admin,
                message,
            };
        }

        NvProfileApplyResult {
            ok: true,
            nvidia_available: true,
            shader_heap_mb: megabytes,
            applied_targets: applied.clone(),
            needs_admin: false,
            message: format!(
                "Perfil NVIDIA aplicado: {} → Shader Heap {} MB (0x001ABC0F = 0x{:08X}).",
                applied.join(", "),
                megabytes,
                bytes_value
            ),
        }
    }

    pub fn remove_profile_win(exe_name: &str) -> NvProfileApplyResult {
        let api = match NvApi::open() {
            Ok(api) => api,
            Err(msg) => {
                return NvProfileApplyResult {
                    ok: false,
                    nvidia_available: false,
                    shader_heap_mb: 0,
                    applied_targets: Vec::new(),
                    needs_admin: false,
                    message: msg,
                };
            }
        };

        let session = match NvSession::open(&api) {
            Ok(s) => s,
            Err(msg) => {
                return NvProfileApplyResult {
                    ok: false,
                    nvidia_available: true,
                    shader_heap_mb: 0,
                    applied_targets: Vec::new(),
                    needs_admin: false,
                    message: msg,
                };
            }
        };

        let (find_app, delete_profile, save_settings): (
            FindApplicationByNameFn,
            DeleteProfileFn,
            SessionOnlyFn,
        ) = match (
            api.fn_ptr(ID_FIND_APPLICATION_BY_NAME),
            api.fn_ptr(ID_DELETE_PROFILE),
            api.fn_ptr(ID_SAVE_SETTINGS),
        ) {
            (Ok(fa), Ok(dp), Ok(sv)) => unsafe {
                (
                    std::mem::transmute::<*mut c_void, FindApplicationByNameFn>(fa),
                    std::mem::transmute::<*mut c_void, DeleteProfileFn>(dp),
                    std::mem::transmute::<*mut c_void, SessionOnlyFn>(sv),
                )
            },
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => {
                return NvProfileApplyResult {
                    ok: false,
                    nvidia_available: true,
                    shader_heap_mb: 0,
                    applied_targets: Vec::new(),
                    needs_admin: false,
                    message: e,
                };
            }
        };

        let mut app_buf = alloc_aligned(APPLICATION_SIZE);
        write_u32(&mut app_buf, 0, struct_version(APPLICATION_SIZE, 1));
        let exe_w = encode_unicode_2048(exe_name);
        let mut profile_handle = null_mut();
        let rc = unsafe {
            find_app(
                session.handle,
                exe_w.as_ptr(),
                &mut profile_handle,
                app_buf.as_mut_ptr().cast(),
            )
        };
        if rc == NVAPI_EXECUTABLE_NOT_FOUND {
            return NvProfileApplyResult {
                ok: true,
                nvidia_available: true,
                shader_heap_mb: 0,
                applied_targets: Vec::new(),
                needs_admin: false,
                message: format!(
                    "Nenhum perfil customizado existe para {exe_name} (já está no padrão do driver)."
                ),
            };
        }
        if rc != NVAPI_OK {
            return NvProfileApplyResult {
                ok: false,
                nvidia_available: true,
                shader_heap_mb: 0,
                applied_targets: Vec::new(),
                needs_admin: false,
                message: format!("Erro ao localizar perfil para {exe_name} (código {rc})."),
            };
        }

        let del_rc = unsafe { delete_profile(session.handle, profile_handle) };
        if del_rc != NVAPI_OK {
            let (needs_admin, message) = format_write_error("DRS DeleteProfile", del_rc);
            return NvProfileApplyResult {
                ok: false,
                nvidia_available: true,
                shader_heap_mb: 0,
                applied_targets: Vec::new(),
                needs_admin,
                message,
            };
        }
        let save_rc = unsafe { save_settings(session.handle) };
        if save_rc != NVAPI_OK {
            let (needs_admin, message) = format_write_error("DRS SaveSettings", save_rc);
            return NvProfileApplyResult {
                ok: false,
                nvidia_available: true,
                shader_heap_mb: 0,
                applied_targets: Vec::new(),
                needs_admin,
                message,
            };
        }

        NvProfileApplyResult {
            ok: true,
            nvidia_available: true,
            shader_heap_mb: 0,
            applied_targets: vec![exe_name.to_string()],
            needs_admin: false,
            message: format!(
                "Perfil customizado para {exe_name} removido com sucesso (driver voltou ao padrão)."
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_out_of_range_shader_heap_mb() {
        let low = apply_profile(128);
        assert!(!low.ok);
        let high = apply_profile(8192);
        assert!(!high.ok);
    }

    #[test]
    fn default_profile_names_match_legacy_parity() {
        assert_eq!(default_profile_name_for_exe("bogdy.exe"), "HiveQueen Victory");
        assert_eq!(default_profile_name_for_exe("larp.exe"), "HiveQueen Larp");
    }

    #[test]
    fn query_status_never_panics() {
        let status = query_status();
        assert_eq!(status.setting_id, 0x001A_BC0F);
        assert!(!status.message.is_empty());
    }
}
