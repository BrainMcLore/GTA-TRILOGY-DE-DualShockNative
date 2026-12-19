//! Sony controller HID worker and report parsing.
//!
//! A single background thread enumerates Sony gamepads (DualShock 4 / DualSense),
//! opens the first one it finds and keeps the shared XInput snapshot up to date.
//! Rumble requests are sent back to the device from the same thread.

use std::sync::{Arc, Mutex, Once};
use std::thread;
use std::time::{Duration, Instant};

use hidapi::{HidApi, HidDevice};

use crate::config::Config;
use crate::{log, XInputGamepad};

pub const SONY_VENDOR: u16 = 0x054c;

const DS4_PRODUCTS: [u16; 3] = [0x05c4, 0x09cc, 0x0ba0];
const DUALSENSE_PRODUCTS: [u16; 2] = [0x0ce6, 0x0df2];

// XInput button masks.
const XINPUT_DPAD_UP: u16 = 0x0001;
const XINPUT_DPAD_DOWN: u16 = 0x0002;
const XINPUT_DPAD_LEFT: u16 = 0x0004;
const XINPUT_DPAD_RIGHT: u16 = 0x0008;
const XINPUT_START: u16 = 0x0010;
const XINPUT_BACK: u16 = 0x0020;
const XINPUT_LEFT_THUMB: u16 = 0x0040;
const XINPUT_RIGHT_THUMB: u16 = 0x0080;
const XINPUT_LEFT_SHOULDER: u16 = 0x0100;
const XINPUT_RIGHT_SHOULDER: u16 = 0x0200;
const XINPUT_A: u16 = 0x1000;
const XINPUT_B: u16 = 0x2000;
const XINPUT_X: u16 = 0x4000;
const XINPUT_Y: u16 = 0x8000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    DualShock4,
    DualSense,
}

impl DeviceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::DualShock4 => "DualShock 4",
            Self::DualSense => "DualSense",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadState {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub left_x: i16,
    pub left_y: i16,
    pub right_x: i16,
    pub right_y: i16,
}

impl PadState {
    pub fn gamepad(&self) -> XInputGamepad {
        XInputGamepad {
            buttons: self.buttons,
            left_trigger: self.left_trigger,
            right_trigger: self.right_trigger,
            thumb_lx: self.left_x,
            thumb_ly: self.left_y,
            thumb_rx: self.right_x,
            thumb_ry: self.right_y,
        }
    }
}

#[derive(Debug, Default)]
pub struct Shared {
    pub connected: bool,
    pub kind: Option<DeviceKind>,
    pub name: String,
    pub state: PadState,
    pub rumble_request: Option<(u8, u8)>,
}

static WORKER_STARTED: Once = Once::new();

pub fn start(shared: Arc<Mutex<Shared>>, config: Config) {
    WORKER_STARTED.call_once(|| {
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<()>();
        let spawn = thread::Builder::new()
            .name("DS4Native".to_owned())
            .spawn(move || worker_loop(shared, config, ready_tx));
        match spawn {
            Ok(_) => {
                // Let the worker finish its first enumeration/open attempt
                // before the game gets its first XInputGetState result. The
                // game latches the controller state on that first poll; if we
                // answer "not connected" because the HID handle is still
                // opening, the pad is ignored until it is reconnected.
                let _ = ready_rx.recv_timeout(Duration::from_millis(800));
            }
            Err(err) => log::write(&format!("failed to start HID worker thread: {err}")),
        }
    });
}

struct Candidate {
    path: std::ffi::CString,
    vendor: u16,
    product: u16,
    kind: DeviceKind,
    name: String,
}

fn find_candidate(api: &HidApi) -> Option<Candidate> {
    for info in api.device_list() {
        if info.vendor_id() != SONY_VENDOR {
            continue;
        }
        let kind = match info.product_id() {
            pid if DS4_PRODUCTS.contains(&pid) => DeviceKind::DualShock4,
            pid if DUALSENSE_PRODUCTS.contains(&pid) => DeviceKind::DualSense,
            _ => continue,
        };
        if info.usage_page() != 0x0001 || info.usage() != 0x0005 {
            continue;
        }
        let name = info
            .product_string()
            .filter(|s| !s.is_empty())
            .unwrap_or(kind.label())
            .to_owned();
        return Some(Candidate {
            path: info.path().to_owned(),
            vendor: info.vendor_id(),
            product: info.product_id(),
            kind,
            name,
        });
    }
    None
}

fn worker_loop(shared: Arc<Mutex<Shared>>, config: Config, ready: std::sync::mpsc::Sender<()>) {
    log::write("HID worker started");
    let mut ready = Some(ready);
    loop {
        let api = match HidApi::new() {
            Ok(api) => api,
            Err(err) => {
                log::write(&format!("hidapi init failed: {err}"));
                if let Some(tx) = ready.take() {
                    let _ = tx.send(());
                }
                thread::sleep(Duration::from_millis(500));
                continue;
            }
        };
        let Some(candidate) = find_candidate(&api) else {
            if let Some(tx) = ready.take() {
                let _ = tx.send(());
            }
            thread::sleep(Duration::from_millis(400));
            continue;
        };
        let device = match api.open_path(&candidate.path) {
            Ok(device) => device,
            Err(err) => {
                log::write(&format!(
                    "failed to open {} ({:04x}:{:04x}): {err}",
                    candidate.name, candidate.vendor, candidate.product
                ));
                if let Some(tx) = ready.take() {
                    let _ = tx.send(());
                }
                thread::sleep(Duration::from_millis(200));
                continue;
            }
        };
        let _ = device.set_blocking_mode(false);
        {
            let mut guard = lock_shared(&shared);
            guard.connected = true;
            guard.kind = Some(candidate.kind);
            guard.name = candidate.name.clone();
            guard.state = PadState::default();
            guard.rumble_request = None;
        }
        if let Some(tx) = ready.take() {
            let _ = tx.send(());
        }
        log::write(&format!(
            "opened {} ({:04x}:{:04x}) as {}",
            candidate.name,
            candidate.vendor,
            candidate.product,
            candidate.kind.label()
        ));
        run_session(&device, &candidate, &shared, &config);
        {
            let mut guard = lock_shared(&shared);
            guard.connected = false;
            guard.kind = None;
            guard.state = PadState::default();
            guard.rumble_request = None;
        }
        log::write("controller disconnected");
        thread::sleep(Duration::from_millis(150));
    }
}

fn lock_shared(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

fn run_session(
    device: &HidDevice,
    candidate: &Candidate,
    shared: &Arc<Mutex<Shared>>,
    config: &Config,
) {
    let mut buffer = [0u8; 128];
    let mut last_sent_rumble = (0u8, 0u8);
    let mut last_error_log = Instant::now() - Duration::from_secs(10);

    loop {
        match device.read_timeout(&mut buffer, 8) {
            Ok(0) => {}
            Ok(read) => {
                if let Some(state) = parse_report(candidate.kind, &buffer[..read], config) {
                    let mut guard = lock_shared(shared);
                    if guard.state != state {
                        guard.state = state;
                    }
                }
            }
            Err(err) => {
                // A read error on an open HID handle means the device went
                // away (unplug, USB reset or re-enumeration). Return at once
                // so the worker loop can reopen it as soon as it is back.
                if last_error_log.elapsed() > Duration::from_secs(2) {
                    log::write(&format!("HID read error: {err}"));
                }
                return;
            }
        }

        let request = lock_shared(shared).rumble_request.take();
        if let Some((strong, weak)) = request {
            if !config.rumble {
                continue;
            }
            let values = (strong, weak);
            if values != last_sent_rumble {
                if let Err(err) = send_rumble(device, candidate.kind, strong, weak) {
                    if last_error_log.elapsed() > Duration::from_secs(2) {
                        log::write(&format!("HID rumble write failed: {err}"));
                        last_error_log = Instant::now();
                    }
                }
                last_sent_rumble = values;
            }
        }
    }
}

fn send_rumble(
    device: &HidDevice,
    kind: DeviceKind,
    strong: u8,
    weak: u8,
) -> Result<(), hidapi::HidError> {
    match kind {
        DeviceKind::DualShock4 => {
            // USB output report 0x05: flags=0x01 (rumble only), weak motor at
            // index 4, strong motor at index 5.
            let mut report = [0u8; 32];
            report[0] = 0x05;
            report[1] = 0x01;
            report[4] = weak;
            report[5] = strong;
            device.write(&report).map(|_| ())
        }
        DeviceKind::DualSense => {
            // USB output report 0x02: flags=0x01|0x02 (rumble), weak motor at
            // index 3, strong motor at index 4.
            let mut report = [0u8; 48];
            report[0] = 0x02;
            report[1] = 0x03;
            report[3] = weak;
            report[4] = strong;
            device.write(&report).map(|_| ())
        }
    }
}

/// Parses one raw HID input report into an XInput-compatible snapshot.
pub fn parse_report(kind: DeviceKind, report: &[u8], config: &Config) -> Option<PadState> {
    let id = *report.first()?;
    match kind {
        DeviceKind::DualShock4 => match id {
            0x01 if report.len() >= 10 => {
                // USB report: sticks 1..5, buttons 5..8, triggers 8..10.
                parse_ds4_body(report, 1, 5, 8, config)
            }
            0x11 if report.len() >= 12 => {
                // Bluetooth report: same body shifted by two extra bytes.
                parse_ds4_body(report, 3, 7, 10, config)
            }
            _ => None,
        },
        DeviceKind::DualSense => match id {
            0x01 if report.len() >= 11 => {
                // USB report: sticks 1..5, triggers 5..7, buttons at 8..11.
                parse_dualsense_body(report, 1, 5, 8, config)
            }
            0x31 if report.len() >= 12 => {
                // Bluetooth report: sticks 2..6, triggers 6..8, buttons at 9..12.
                parse_dualsense_body(report, 2, 6, 9, config)
            }
            _ => None,
        },
    }
}

fn parse_ds4_body(
    report: &[u8],
    stick: usize,
    buttons: usize,
    trigger: usize,
    config: &Config,
) -> Option<PadState> {
    let b1 = report[buttons];
    let b2 = report[buttons + 1];
    // Sticks are stored as X, Y pairs with Y=0 at the top.
    let mut state = PadState {
        buttons: 0,
        left_trigger: report[trigger],
        right_trigger: report[trigger + 1],
        left_x: convert_axis(report[stick], false, config.deadzone),
        left_y: convert_axis(report[stick + 1], true, config.deadzone),
        right_x: convert_axis(report[stick + 2], false, config.deadzone),
        right_y: convert_axis(report[stick + 3], true, config.deadzone),
    };
    apply_dpad(&mut state.buttons, b1 & 0x0f);
    apply_face_buttons(&mut state.buttons, b1 >> 4, config.swap_face_buttons);
    if b2 & 0x01 != 0 {
        state.buttons |= XINPUT_LEFT_SHOULDER;
    }
    if b2 & 0x02 != 0 {
        state.buttons |= XINPUT_RIGHT_SHOULDER;
    }
    if b2 & 0x10 != 0 {
        state.buttons |= XINPUT_BACK;
    }
    if b2 & 0x20 != 0 {
        state.buttons |= XINPUT_START;
    }
    if b2 & 0x40 != 0 {
        state.buttons |= XINPUT_LEFT_THUMB;
    }
    if b2 & 0x80 != 0 {
        state.buttons |= XINPUT_RIGHT_THUMB;
    }
    Some(state)
}

fn parse_dualsense_body(
    report: &[u8],
    stick: usize,
    trigger: usize,
    buttons: usize,
    config: &Config,
) -> Option<PadState> {
    let b1 = report[buttons];
    let b2 = report[buttons + 1];
    let b3 = report[buttons + 2];
    let mut state = PadState {
        buttons: 0,
        left_trigger: report[trigger],
        right_trigger: report[trigger + 1],
        left_x: 0,
        left_y: 0,
        right_x: 0,
        right_y: 0,
    };
    state.left_x = convert_axis(report[stick], false, config.deadzone);
    state.left_y = convert_axis(report[stick + 1], true, config.deadzone);
    state.right_x = convert_axis(report[stick + 2], false, config.deadzone);
    state.right_y = convert_axis(report[stick + 3], true, config.deadzone);
    apply_dpad(&mut state.buttons, b1 & 0x0f);
    apply_face_buttons(&mut state.buttons, b1 >> 4, config.swap_face_buttons);
    if b2 & 0x01 != 0 {
        state.buttons |= XINPUT_LEFT_SHOULDER;
    }
    if b2 & 0x02 != 0 {
        state.buttons |= XINPUT_RIGHT_SHOULDER;
    }
    if b2 & 0x10 != 0 {
        state.buttons |= XINPUT_BACK;
    }
    if b2 & 0x20 != 0 {
        state.buttons |= XINPUT_START;
    }
    if b2 & 0x40 != 0 {
        state.buttons |= XINPUT_LEFT_THUMB;
    }
    if b2 & 0x80 != 0 {
        state.buttons |= XINPUT_RIGHT_THUMB;
    }
    // DualSense also reports the mute button and the PS logo button in byte 3;
    // they have no direct XInput equivalent.
    let _ = b3;
    Some(state)
}

fn convert_axis(raw: u8, invert: bool, deadzone: f32) -> i16 {
    let mut value = (raw as f32 - 128.0) / 127.0;
    if invert {
        value = -value;
    }
    value = value.clamp(-1.0, 1.0);
    let magnitude = value.abs();
    if magnitude <= deadzone {
        return 0;
    }
    let scaled = (magnitude - deadzone) / (1.0 - deadzone);
    let signed = if value < 0.0 { -scaled } else { scaled };
    (signed * i16::MAX as f32).clamp(i16::MIN as f32, i16::MAX as f32) as i16
}

fn apply_dpad(buttons: &mut u16, hat: u8) {
    match hat {
        0 => *buttons |= XINPUT_DPAD_UP,
        1 => *buttons |= XINPUT_DPAD_UP | XINPUT_DPAD_RIGHT,
        2 => *buttons |= XINPUT_DPAD_RIGHT,
        3 => *buttons |= XINPUT_DPAD_DOWN | XINPUT_DPAD_RIGHT,
        4 => *buttons |= XINPUT_DPAD_DOWN,
        5 => *buttons |= XINPUT_DPAD_DOWN | XINPUT_DPAD_LEFT,
        6 => *buttons |= XINPUT_DPAD_LEFT,
        7 => *buttons |= XINPUT_DPAD_UP | XINPUT_DPAD_LEFT,
        _ => {}
    }
}

/// Face button bits sit in the high nibble of the DS4/DualSense button byte:
/// Square, Cross, Circle, Triangle (in that bit order).
fn apply_face_buttons(buttons: &mut u16, face: u8, swap: bool) {
    if face & 0x01 != 0 {
        *buttons |= XINPUT_X;
    }
    if face & 0x02 != 0 {
        *buttons |= if swap { XINPUT_B } else { XINPUT_A };
    }
    if face & 0x04 != 0 {
        *buttons |= if swap { XINPUT_A } else { XINPUT_B };
    }
    if face & 0x08 != 0 {
        *buttons |= XINPUT_Y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_axes_with_deadzone() {
        assert_eq!(convert_axis(128, false, 0.12), 0);
        assert_eq!(convert_axis(127, false, 0.12), 0);
        assert!(convert_axis(255, false, 0.12) > 32000);
        assert!(convert_axis(0, false, 0.12) < -32000);
        assert!(convert_axis(0, true, 0.12) > 32000);
        assert!(convert_axis(255, true, 0.12) < -32000);
    }

    #[test]
    fn maps_ds4_buttons_and_sticks() {
        let cfg = Config::default();
        let mut report = [0u8; 64];
        report[0] = 0x01;
        report[1] = 255; // LX right
        report[2] = 0; // LY up
        report[3] = 128;
        report[4] = 128;
        report[5] = 0x20; // dpad up (0) + Cross (0x20)
        report[6] = 0x21; // L1 + Options
        report[8] = 200; // L2
        let state = parse_report(DeviceKind::DualShock4, &report, &cfg).unwrap();
        assert_eq!(state.left_trigger, 200);
        assert!(state.left_x > 32000);
        assert!(state.left_y > 32000);
        assert_ne!(state.buttons & XINPUT_DPAD_UP, 0);
        assert_ne!(state.buttons & XINPUT_A, 0);
        assert_ne!(state.buttons & XINPUT_LEFT_SHOULDER, 0);
        assert_ne!(state.buttons & XINPUT_START, 0);
    }

    #[test]
    fn maps_dpad_diagonals() {
        let cfg = Config::default();
        let mut report = [0u8; 64];
        report[0] = 0x01;
        report[5] = 0x03; // down-right diagonal
        let state = parse_report(DeviceKind::DualShock4, &report, &cfg).unwrap();
        assert_eq!(state.buttons & !(XINPUT_DPAD_DOWN | XINPUT_DPAD_RIGHT), 0);
        assert_eq!(state.buttons & XINPUT_DPAD_DOWN, XINPUT_DPAD_DOWN);
        assert_eq!(state.buttons & XINPUT_DPAD_RIGHT, XINPUT_DPAD_RIGHT);
    }
}
