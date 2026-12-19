//! `XINPUT1_3.dll` proxy that exposes a connected DualShock 4 / DualSense as
//! an XInput gamepad and switches GTA III DE to its built-in PlayStation
//! button prompt set.
//!
//! The DLL is meant to be dropped next to `LibertyCity.exe`. The game imports
//! `XInputGetState` (ordinal 2) and `XInputSetState` (ordinal 3) from
//! `XINPUT1_3.dll`, so Windows loads this proxy instead of the system library.
//! All calls that are not served by the virtual Sony pad are forwarded to the
//! real `%SystemRoot%\System32\XInput1_3.dll`.

#![allow(non_snake_case)]
// The exported XInput entry points are C ABI functions called by the game;
// their pointer arguments follow the XInput SDK contract.
#![allow(clippy::missing_safety_doc)]

mod config;
mod log;
mod pad;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use config::Config;
use windows::core::{s, PCSTR, PCWSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{
    GetModuleFileNameW, GetModuleHandleExW, GetModuleHandleW, GetProcAddress, LoadLibraryW,
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
};
use windows::Win32::System::Memory::{
    VirtualProtect, PAGE_EXECUTE_READWRITE, PAGE_PROTECTION_FLAGS,
};

pub(crate) const ERROR_SUCCESS: u32 = 0;
const ERROR_BAD_ARGUMENTS: u32 = 160;
const ERROR_DEVICE_NOT_CONNECTED: u32 = 1167;
const ERROR_EMPTY: u32 = 4306;

// RVAs in GTA III: The Definitive Edition 1.112.48699928 (LibertyCity.exe
// 1.0.112.48699928). The table holds four controller type ids (one per
// player). 20 = Xbox 360 prompts, 16 = PlayStation 4 prompts. The function at
// 0xbf48b0 is the setter the PC input layer calls with 0 (generic XInput)
// whenever it polls the pad; without patching it the table never stays at 16.
const EXE_PS_PROMPT_TABLE_RVA: usize = 0x04d6_3290;
const EXE_SET_CONTROLLER_TYPE_RVA: usize = 0x00bf_48b0;
const CONTROLLER_TYPE_PS4: u32 = 16;

// Bytes at EXE_SET_CONTROLLER_TYPE_RVA + 6 in the stock executable:
//   xor ecx, ecx; mov eax, 0x14; test dl, dl; lea rdx, [rip+...]; cmove ecx, eax
// Patched to always leave 0x10 (PS4) in ecx:
//   mov ecx, 0x10; nop; nop; test dl, dl; lea rdx, [rip+...]; nop; nop; nop
const SET_CONTROLLER_TYPE_ORIGINAL: [u8; 19] = [
    0x33, 0xC9, 0xB8, 0x14, 0x00, 0x00, 0x00, 0x84, 0xD2, 0x48, 0x8D, 0x15, 0xCA, 0xE9, 0x16, 0x04,
    0x0F, 0x44, 0xC8,
];
const SET_CONTROLLER_TYPE_PATCHED: [u8; 19] = [
    0xB9, 0x10, 0x00, 0x00, 0x00, 0x90, 0x90, 0x84, 0xD2, 0x48, 0x8D, 0x15, 0xCA, 0xE9, 0x16, 0x04,
    0x90, 0x90, 0x90,
];

// Two more places in the stock executable overwrite table[slot] with 0
// (generic XInput) while the pad is polled:
//   mov dword ptr [rdx + rcx*4 + table], edi   (with edi = 0)
//   mov dword ptr [rdx + rcx*4 + table], 0
// NOP both stores so the table keeps the PS4 id written at startup.
const EXE_XINPUT_TYPE_WRITER_A_RVA: usize = 0x00bf_5fcd;
const XINPUT_TYPE_WRITER_A_ORIGINAL: [u8; 7] = [0x89, 0xBC, 0x8A, 0x90, 0x32, 0xD6, 0x04];
const EXE_XINPUT_TYPE_WRITER_B_RVA: usize = 0x00bf_65cf;
const XINPUT_TYPE_WRITER_B_ORIGINAL: [u8; 11] = [
    0xC7, 0x84, 0x8A, 0x90, 0x32, 0xD6, 0x04, 0x00, 0x00, 0x00, 0x00,
];

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct XInputGamepad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct XInputState {
    pub packet_number: u32,
    pub gamepad: XInputGamepad,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct XInputVibration {
    pub left_motor_speed: u16,
    pub right_motor_speed: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct XInputCapabilities {
    pub type_: u8,
    pub sub_type: u8,
    pub flags: u16,
    pub gamepad: XInputGamepad,
    pub vibration: XInputVibration,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct XInputBatteryInformation {
    pub battery_type: u8,
    pub battery_level: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct XInputKeystroke {
    pub virtual_key: u16,
    pub unicode: u16,
    pub flags: u16,
    pub user_index: u8,
    pub hid_code: u8,
}

type FnGetState = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
type FnSetState = unsafe extern "system" fn(u32, *const XInputVibration) -> u32;
type FnGetCapabilities = unsafe extern "system" fn(u32, u32, *mut XInputCapabilities) -> u32;
type FnEnable = unsafe extern "system" fn(i32);
type FnGetBattery = unsafe extern "system" fn(u32, u8, *mut XInputBatteryInformation) -> u32;
type FnGetKeystroke = unsafe extern "system" fn(u32, u32, *mut XInputKeystroke) -> u32;
type FnWaitGuide = unsafe extern "system" fn(u32, u32, *mut u32) -> u32;
type FnCancelGuide = unsafe extern "system" fn(u32) -> u32;
type FnPowerOff = unsafe extern "system" fn(u32) -> u32;

struct RealXInput {
    _module: HMODULE,
    get_state: FnGetState,
    set_state: FnSetState,
    get_capabilities: Option<FnGetCapabilities>,
    enable: Option<FnEnable>,
    get_battery: Option<FnGetBattery>,
    get_keystroke: Option<FnGetKeystroke>,
    get_state_ex: Option<FnGetState>,
    wait_guide: Option<FnWaitGuide>,
    cancel_guide: Option<FnCancelGuide>,
    power_off: Option<FnPowerOff>,
}

// The module handle and function pointers are process-wide Windows objects.
unsafe impl Send for RealXInput {}
unsafe impl Sync for RealXInput {}

struct Bridge {
    config: Config,
    real: Option<RealXInput>,
    shared: Arc<Mutex<pad::Shared>>,
    enabled: AtomicBool,
    packet_number: AtomicU32,
}

static BRIDGE: OnceLock<Bridge> = OnceLock::new();

/// Directory that contains this DLL (next to `LibertyCity.exe` in the game).
fn module_dir() -> PathBuf {
    let mut module = HMODULE::default();
    let address = XInputGetState as *const () as *const u16;
    let flags =
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    let ok = unsafe { GetModuleHandleExW(flags, PCWSTR(address), &mut module) }.is_ok();
    if ok {
        let mut buffer = [0u16; 32768];
        let len = unsafe { GetModuleFileNameW(Some(module), &mut buffer) } as usize;
        if len > 0 {
            let path = String::from_utf16_lossy(&buffer[..len]);
            if let Some(parent) = PathBuf::from(path).parent() {
                return parent.to_path_buf();
            }
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn bridge() -> &'static Bridge {
    BRIDGE.get_or_init(|| {
        let dir = module_dir();
        log::init(dir.join("DS4Native.log"));
        let config = Config::load(&dir.join("DS4Native.ini"));
        log::write(&format!(
            "init: enabled={} slot={} deadzone={} prefer_dualshock={} playstation_prompts={} swap_face_buttons={} rumble={}",
            config.enabled,
            config.slot,
            config.deadzone,
            config.prefer_dualshock,
            config.playstation_prompts,
            config.swap_face_buttons,
            config.rumble
        ));

        if config.playstation_prompts {
            apply_ps_prompt_patch();
        }

        let shared = Arc::new(Mutex::new(pad::Shared::default()));
        if config.enabled {
            pad::start(shared.clone(), config.clone());
        }

        let real = load_real_xinput();
        log::write(&format!(
            "real XInput1_3 loaded: {}",
            if real.is_some() { "yes" } else { "no" }
        ));

        Bridge {
            config,
            real,
            shared,
            enabled: AtomicBool::new(true),
            packet_number: AtomicU32::new(0),
        }
    })
}

/// Resolves the address of GTA III's controller-type table, but only when the
/// host executable really is LibertyCity.exe (the proxy can also be loaded by
/// other tools and tests, where that RVA would point into unrelated memory).
fn ps_prompt_table() -> Option<usize> {
    static TABLE: OnceLock<Option<usize>> = OnceLock::new();
    *TABLE.get_or_init(|| {
        let mut path_buffer = [0u16; 32768];
        let path_len = unsafe { GetModuleFileNameW(None, &mut path_buffer) } as usize;
        let host_path = String::from_utf16_lossy(&path_buffer[..path_len]);
        let host_name = PathBuf::from(&host_path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !host_name.eq_ignore_ascii_case("LibertyCity.exe") {
            log::write(&format!(
                "PS prompts: host is {host_name}, not LibertyCity.exe; skipping in-memory patch"
            ));
            return None;
        }
        let host_size = std::fs::metadata(&host_path).map(|m| m.len()).unwrap_or(0);
        if host_size < (EXE_PS_PROMPT_TABLE_RVA + 16) as u64 {
            log::write("PS prompts: unexpected executable size; skipping patch");
            return None;
        }
        let module = match unsafe { GetModuleHandleW(None) } {
            Ok(module) => module,
            Err(_) => {
                log::write("PS prompts: GetModuleHandleW failed");
                return None;
            }
        };
        let base = module.0 as usize;
        let address = base + EXE_PS_PROMPT_TABLE_RVA;
        let values = unsafe { std::slice::from_raw_parts(address as *const u32, 4) };
        log::write(&format!(
            "PS prompts: controller type table at {address:#x} starts as {values:?}"
        ));
        install_controller_type_patch(base);
        Some(address)
    })
}

fn patch_code(base: usize, rva: usize, original: &[u8], patched: &[u8], label: &str) {
    let target = (base + rva) as *mut u8;
    let current = unsafe { std::slice::from_raw_parts(target, original.len()) };
    if current == patched {
        log::write(&format!("PS prompts: {label} already patched"));
        return;
    }
    if current != original {
        log::write(&format!(
            "PS prompts: unexpected bytes at {label}; skipping code patch"
        ));
        return;
    }
    let mut old_protect = PAGE_PROTECTION_FLAGS(0);
    let protected = unsafe {
        VirtualProtect(
            target as *const core::ffi::c_void,
            patched.len(),
            PAGE_EXECUTE_READWRITE,
            &mut old_protect,
        )
    };
    if protected.is_err() {
        log::write(&format!(
            "PS prompts: VirtualProtect failed for {label}; skipping code patch"
        ));
        return;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(patched.as_ptr(), target, patched.len());
        let mut ignored = PAGE_PROTECTION_FLAGS(0);
        let _ = VirtualProtect(
            target as *const core::ffi::c_void,
            patched.len(),
            old_protect,
            &mut ignored,
        );
    }
    log::write(&format!("PS prompts: {label} patched"));
}

/// Patches the controller-type setter and the two XInput poll writers so the
/// game keeps asking for the PS4 prompt set instead of falling back to 0
/// (generic XInput = Xbox 360) whenever the pad is used.
fn install_controller_type_patch(base: usize) {
    patch_code(
        base,
        EXE_SET_CONTROLLER_TYPE_RVA + 6,
        &SET_CONTROLLER_TYPE_ORIGINAL,
        &SET_CONTROLLER_TYPE_PATCHED,
        "controller type setter",
    );
    patch_code(
        base,
        EXE_XINPUT_TYPE_WRITER_A_RVA,
        &XINPUT_TYPE_WRITER_A_ORIGINAL,
        &[0x90; 7],
        "XInput controller type writer A",
    );
    patch_code(
        base,
        EXE_XINPUT_TYPE_WRITER_B_RVA,
        &XINPUT_TYPE_WRITER_B_ORIGINAL,
        &[0x90; 11],
        "XInput controller type writer B",
    );
}

/// GTA III keeps rewriting the controller-type table to 0 ("default XInput")
/// whenever it notices the pad, and 0 is rendered as Xbox 360 prompts. Keep the
/// PS4 type (16) in place so the next input-mode switch builds `ButtonsPS4`.
fn ensure_ps_prompt_table() {
    let Some(address) = ps_prompt_table() else {
        return;
    };
    let table = address as *mut u32;
    let values = unsafe { std::slice::from_raw_parts(table, 4) };
    if values.iter().all(|&v| v == CONTROLLER_TYPE_PS4) {
        return;
    }
    let previous = values.to_vec();
    for index in 0..4 {
        unsafe {
            *table.add(index) = CONTROLLER_TYPE_PS4;
        }
    }
    log::write(&format!(
        "PS prompts: restored controller type table {previous:?} -> [{CONTROLLER_TYPE_PS4}; 4]"
    ));
}

fn apply_ps_prompt_patch() -> bool {
    if ps_prompt_table().is_none() {
        return false;
    }
    ensure_ps_prompt_table();
    true
}

fn load_real_xinput() -> Option<RealXInput> {
    let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_owned());
    let system_path = format!("{sysroot}\\System32\\XInput1_3.dll");
    let mut module = load_library(&system_path)?;

    // If Windows resolved the full path to our own proxy (it can happen when a
    // module with the same base name is already loaded), load a renamed copy.
    let mut get_state: FnGetState = unsafe { resolve(module, s!("XInputGetState")) }?;
    if get_state as usize == XInputGetState as *const () as usize {
        log::write("system XInput resolved to proxy; loading renamed copy");
        let temp_name = format!("ds4native_real_{}.dll", std::process::id());
        let temp_path = std::env::temp_dir().join(&temp_name);
        if std::fs::copy(&system_path, &temp_path).is_err() {
            log::write("failed to copy real XInput1_3.dll");
            return None;
        }
        let wide: Vec<u16> = temp_path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        module = unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) }.ok()?;
        get_state = unsafe { resolve(module, s!("XInputGetState")) }?;
    }

    let set_state: FnSetState = unsafe { resolve(module, s!("XInputSetState")) }?;
    let real = RealXInput {
        _module: module,
        get_state,
        set_state,
        get_capabilities: unsafe { resolve(module, s!("XInputGetCapabilities")) },
        enable: unsafe { resolve(module, s!("XInputEnable")) },
        get_battery: unsafe { resolve(module, s!("XInputGetBatteryInformation")) },
        get_keystroke: unsafe { resolve(module, s!("XInputGetKeystroke")) },
        get_state_ex: unsafe { resolve(module, PCSTR(100usize as *const u8)) },
        wait_guide: unsafe { resolve(module, PCSTR(101usize as *const u8)) },
        cancel_guide: unsafe { resolve(module, PCSTR(102usize as *const u8)) },
        power_off: unsafe { resolve(module, PCSTR(103usize as *const u8)) },
    };
    Some(real)
}

fn load_library(path: &str) -> Option<HMODULE> {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) }.ok()
}

unsafe fn resolve<F: Copy>(module: HMODULE, name: PCSTR) -> Option<F> {
    let proc = GetProcAddress(module, name)?;
    Some(std::mem::transmute_copy(&proc))
}

fn lock_shared(shared: &Mutex<pad::Shared>) -> std::sync::MutexGuard<'_, pad::Shared> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

impl Bridge {
    /// Returns the virtual gamepad state if the Sony pad should serve `index`.
    fn virtual_gamepad(&self, index: u32) -> Option<XInputGamepad> {
        if !self.config.enabled || index != self.config.slot {
            return None;
        }
        let guard = lock_shared(&self.shared);
        if !guard.connected {
            return None;
        }
        if !self.enabled.load(Ordering::Relaxed) {
            return Some(XInputGamepad::default());
        }
        Some(guard.state.gamepad())
    }

    fn has_virtual_pad(&self, index: u32) -> bool {
        if !self.config.enabled || index != self.config.slot {
            return false;
        }
        lock_shared(&self.shared).connected
    }

    fn next_packet(&self) -> u32 {
        self.packet_number
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_add(1)
    }
}

fn write_virtual_state(bridge: &Bridge, index: u32, out: *mut XInputState) -> bool {
    if let Some(gamepad) = bridge.virtual_gamepad(index) {
        unsafe {
            *out = XInputState {
                packet_number: bridge.next_packet(),
                gamepad,
            };
        }
        true
    } else {
        false
    }
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetState(dw_user_index: u32, p_state: *mut XInputState) -> u32 {
    if p_state.is_null() {
        return ERROR_BAD_ARGUMENTS;
    }
    let bridge = bridge();
    if bridge.config.playstation_prompts {
        ensure_ps_prompt_table();
    }
    if bridge.config.prefer_dualshock && write_virtual_state(bridge, dw_user_index, p_state) {
        return ERROR_SUCCESS;
    }
    if let Some(real) = &bridge.real {
        let result = (real.get_state)(dw_user_index, p_state);
        if result == ERROR_SUCCESS {
            return result;
        }
        if write_virtual_state(bridge, dw_user_index, p_state) {
            return ERROR_SUCCESS;
        }
        return result;
    }
    if write_virtual_state(bridge, dw_user_index, p_state) {
        return ERROR_SUCCESS;
    }
    ERROR_DEVICE_NOT_CONNECTED
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetStateEx(
    dw_user_index: u32,
    p_state: *mut XInputState,
) -> u32 {
    if p_state.is_null() {
        return ERROR_BAD_ARGUMENTS;
    }
    let bridge = bridge();
    if bridge.config.playstation_prompts {
        ensure_ps_prompt_table();
    }
    if bridge.config.prefer_dualshock && write_virtual_state(bridge, dw_user_index, p_state) {
        return ERROR_SUCCESS;
    }
    if let Some(real) = &bridge.real {
        if let Some(get_state_ex) = real.get_state_ex {
            let result = get_state_ex(dw_user_index, p_state);
            if result == ERROR_SUCCESS {
                return result;
            }
            if write_virtual_state(bridge, dw_user_index, p_state) {
                return ERROR_SUCCESS;
            }
            return result;
        }
    }
    XInputGetState(dw_user_index, p_state)
}

#[no_mangle]
pub unsafe extern "system" fn XInputSetState(
    dw_user_index: u32,
    p_vibration: *const XInputVibration,
) -> u32 {
    if p_vibration.is_null() {
        return ERROR_BAD_ARGUMENTS;
    }
    let bridge = bridge();
    let vibration = *p_vibration;
    let use_virtual = if bridge.config.prefer_dualshock {
        bridge.has_virtual_pad(dw_user_index)
    } else if bridge.has_virtual_pad(dw_user_index) {
        match &bridge.real {
            Some(real) => {
                let mut probe = XInputState::default();
                (real.get_state)(dw_user_index, &mut probe) != ERROR_SUCCESS
            }
            None => true,
        }
    } else {
        false
    };
    if use_virtual {
        let strong = (vibration.left_motor_speed >> 8) as u8;
        let weak = (vibration.right_motor_speed >> 8) as u8;
        lock_shared(&bridge.shared).rumble_request = Some((strong, weak));
        return ERROR_SUCCESS;
    }
    if let Some(real) = &bridge.real {
        return (real.set_state)(dw_user_index, p_vibration);
    }
    ERROR_DEVICE_NOT_CONNECTED
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetCapabilities(
    dw_user_index: u32,
    dw_flags: u32,
    p_capabilities: *mut XInputCapabilities,
) -> u32 {
    if p_capabilities.is_null() {
        return ERROR_BAD_ARGUMENTS;
    }
    let bridge = bridge();
    if bridge.has_virtual_pad(dw_user_index) {
        *p_capabilities = XInputCapabilities {
            type_: 1,    // XINPUT_DEVTYPE_GAMEPAD
            sub_type: 1, // XINPUT_DEVSUBTYPE_GAMEPAD
            flags: 0,
            gamepad: XInputGamepad {
                buttons: 0xF3FF,
                left_trigger: 0xFF,
                right_trigger: 0xFF,
                thumb_lx: 0xFF,
                thumb_ly: 0xFF,
                thumb_rx: 0xFF,
                thumb_ry: 0xFF,
            },
            vibration: XInputVibration {
                left_motor_speed: 0xFFFF,
                right_motor_speed: 0xFFFF,
            },
        };
        return ERROR_SUCCESS;
    }
    if let Some(real) = &bridge.real {
        if let Some(get_capabilities) = real.get_capabilities {
            return get_capabilities(dw_user_index, dw_flags, p_capabilities);
        }
    }
    ERROR_DEVICE_NOT_CONNECTED
}

#[no_mangle]
pub extern "system" fn XInputEnable(enable: i32) {
    let bridge = bridge();
    bridge.enabled.store(enable != 0, Ordering::Relaxed);
    if let Some(real) = &bridge.real {
        if let Some(real_enable) = real.enable {
            unsafe { real_enable(enable) };
        }
    }
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetBatteryInformation(
    dw_user_index: u32,
    dev_type: u8,
    p_battery_information: *mut XInputBatteryInformation,
) -> u32 {
    if p_battery_information.is_null() {
        return ERROR_BAD_ARGUMENTS;
    }
    let bridge = bridge();
    if bridge.has_virtual_pad(dw_user_index) {
        *p_battery_information = XInputBatteryInformation {
            battery_type: 1,  // BATTERY_TYPE_WIRED
            battery_level: 3, // BATTERY_LEVEL_FULL
        };
        return ERROR_SUCCESS;
    }
    if let Some(real) = &bridge.real {
        if let Some(get_battery) = real.get_battery {
            return get_battery(dw_user_index, dev_type, p_battery_information);
        }
    }
    ERROR_DEVICE_NOT_CONNECTED
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetKeystroke(
    dw_user_index: u32,
    dw_reserved: u32,
    p_keystroke: *mut XInputKeystroke,
) -> u32 {
    let bridge = bridge();
    if bridge.has_virtual_pad(dw_user_index) {
        return ERROR_EMPTY;
    }
    if let Some(real) = &bridge.real {
        if let Some(get_keystroke) = real.get_keystroke {
            return get_keystroke(dw_user_index, dw_reserved, p_keystroke);
        }
    }
    ERROR_DEVICE_NOT_CONNECTED
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetDSoundAudioDeviceGuids(
    _dw_user_index: u32,
    _p_dsound_render_guid: *mut core::ffi::c_void,
    _p_dsound_capture_guid: *mut core::ffi::c_void,
) -> u32 {
    // The virtual DualShock/DualSense is a standard HID gamepad without XInput
    // audio endpoints, so there are no DSound GUIDs to report.
    ERROR_DEVICE_NOT_CONNECTED
}

#[no_mangle]
pub unsafe extern "system" fn XInputWaitForGuideButton(
    dw_user_index: u32,
    dw_flag: u32,
    p_keystroke: *mut u32,
) -> u32 {
    let bridge = bridge();
    if let Some(real) = &bridge.real {
        if let Some(wait_guide) = real.wait_guide {
            return wait_guide(dw_user_index, dw_flag, p_keystroke);
        }
    }
    ERROR_DEVICE_NOT_CONNECTED
}

#[no_mangle]
pub unsafe extern "system" fn XInputCancelGuideButtonWait(dw_user_index: u32) -> u32 {
    let bridge = bridge();
    if let Some(real) = &bridge.real {
        if let Some(cancel_guide) = real.cancel_guide {
            return cancel_guide(dw_user_index);
        }
    }
    ERROR_DEVICE_NOT_CONNECTED
}

#[no_mangle]
pub unsafe extern "system" fn XInputPowerOffController(dw_user_index: u32) -> u32 {
    let bridge = bridge();
    if let Some(real) = &bridge.real {
        if let Some(power_off) = real.power_off {
            return power_off(dw_user_index);
        }
    }
    ERROR_DEVICE_NOT_CONNECTED
}
