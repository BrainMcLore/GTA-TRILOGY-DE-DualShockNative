#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod core;
mod i18n;
mod payload;

use eframe::egui;
use i18n::Lang;
use windows::Win32::Globalization::{
    GetSystemDefaultLocaleName, GetSystemDefaultUILanguage, GetUserDefaultLocaleName,
    GetUserDefaultUILanguage,
};

fn locale_is_russian() -> bool {
    let mut buf = [0u16; 85];
    let sys_len = unsafe { GetSystemDefaultLocaleName(&mut buf) };
    if sys_len > 1 {
        let locale = String::from_utf16_lossy(&buf[..(sys_len as usize - 1)]);
        if locale.to_ascii_lowercase().starts_with("ru") {
            return true;
        }
    }
    let mut buf = [0u16; 85];
    let user_len = unsafe { GetUserDefaultLocaleName(&mut buf) };
    if user_len > 1 {
        let locale = String::from_utf16_lossy(&buf[..(user_len as usize - 1)]);
        return locale.to_ascii_lowercase().starts_with("ru");
    }
    false
}

fn system_language() -> Lang {
    let user = unsafe { GetUserDefaultUILanguage() } & 0x3ff;
    let system = unsafe { GetSystemDefaultUILanguage() } & 0x3ff;
    // LANG_RUSSIAN = 0x19
    if user == 0x19 || system == 0x19 || locale_is_russian() {
        Lang::Ru
    } else {
        Lang::En
    }
}

fn make_icon() -> egui::IconData {
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];
    let set = |buf: &mut [u8], x: usize, y: usize, c: [u8; 4]| {
        let o = (y * size + x) * 4;
        buf[o..o + 4].copy_from_slice(&c);
    };
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 / (size - 1) as f32;
            let fy = y as f32 / (size - 1) as f32;
            // rounded square mask
            let dx = (fx - 0.5).abs() - 0.30;
            let dy = (fy - 0.5).abs() - 0.30;
            let dist = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - 0.11;
            if dist > 0.0 {
                continue;
            }
            let r = (14.0 + 18.0 * fx) as u8;
            let g = (20.0 + 12.0 * fy) as u8;
            let b = (38.0 + 34.0 * fy) as u8;
            set(&mut rgba, x, y, [r, g, b, 255]);
        }
    }
    // Four face-button colours (triangle/circle/cross/square) as small dots.
    let dots = [
        (0.62f32, 0.30f32, [76, 217, 160, 255]),
        (0.71, 0.40, [255, 92, 108, 255]),
        (0.53, 0.40, [86, 156, 255, 255]),
        (0.62, 0.50, [255, 122, 182, 255]),
    ];
    for (cx, cy, color) in dots {
        let cx = (cx * size as f32) as i32;
        let cy = (cy * size as f32) as i32;
        for y in 0..size as i32 {
            for x in 0..size as i32 {
                if (x - cx).pow(2) + (y - cy).pow(2) <= 16 {
                    set(&mut rgba, x as usize, y as usize, color);
                }
            }
        }
    }
    // DualShock-ish left pad mark.
    for y in 0..size as i32 {
        for x in 0..size as i32 {
            let d1 = (x - 20).pow(2) + (y - 32).pow(2);
            let d2 = (x - 34).pow(2) + (y - 32).pow(2);
            if d1 <= 30 || d2 <= 30 {
                set(&mut rgba, x as usize, y as usize, [230, 238, 248, 255]);
            }
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

fn main() -> eframe::Result<()> {
    let lang = system_language();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([920.0, 840.0])
            .with_min_inner_size([840.0, 760.0])
            .with_title("DualShock Native Setup")
            .with_icon(make_icon()),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "DualShock Native Setup",
        options,
        Box::new(move |cc| Ok(Box::new(app::InstallerApp::new(cc, lang)))),
    )
}
