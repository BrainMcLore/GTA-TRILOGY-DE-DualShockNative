//! Tiny INI reader for `DS4Native.ini`.
//!
//! Only the keys this mod understands are read; unknown keys and comments are ignored.

use std::path::Path;

#[derive(Clone, Debug)]
pub struct Config {
    pub enabled: bool,
    pub slot: u32,
    pub deadzone: f32,
    pub prefer_dualshock: bool,
    pub playstation_prompts: bool,
    pub swap_face_buttons: bool,
    pub rumble: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            slot: 0,
            deadzone: 0.12,
            prefer_dualshock: true,
            playstation_prompts: true,
            swap_face_buttons: false,
            rumble: true,
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(_) => Self::default(),
        }
    }

    pub fn parse(text: &str) -> Self {
        let mut cfg = Self::default();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty()
                || line.starts_with(';')
                || line.starts_with('#')
                || line.starts_with('[')
            {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            let value = value.trim();
            match key.as_str() {
                "enabled" => cfg.enabled = parse_bool(value).unwrap_or(cfg.enabled),
                "slot" => {
                    if let Ok(slot) = value.parse::<u32>() {
                        cfg.slot = slot.min(3);
                    }
                }
                "deadzone" => {
                    if let Ok(deadzone) = value.replace(',', ".").parse::<f32>() {
                        cfg.deadzone = deadzone.clamp(0.0, 0.6);
                    }
                }
                "preferdualshock" => {
                    cfg.prefer_dualshock = parse_bool(value).unwrap_or(cfg.prefer_dualshock)
                }
                "playstationprompts" => {
                    cfg.playstation_prompts = parse_bool(value).unwrap_or(cfg.playstation_prompts)
                }
                "swapfacebuttons" => {
                    cfg.swap_face_buttons = parse_bool(value).unwrap_or(cfg.swap_face_buttons)
                }
                "rumble" => cfg.rumble = parse_bool(value).unwrap_or(cfg.rumble),
                _ => {}
            }
        }
        cfg
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_documented_keys_and_ignores_junk() {
        let cfg = Config::parse(
            "; comment\n[General]\nEnabled = false\nSlot=9\nDeadzone=0,25\n\
             PreferDualShock=no\nPlayStationPrompts=off\nSwapFaceButtons=yes\n\
             Rumble=0\nUnknownKey=123\n",
        );
        assert!(!cfg.enabled);
        assert_eq!(cfg.slot, 3);
        assert!((cfg.deadzone - 0.25).abs() < f32::EPSILON);
        assert!(!cfg.prefer_dualshock);
        assert!(!cfg.playstation_prompts);
        assert!(cfg.swap_face_buttons);
        assert!(!cfg.rumble);
    }

    #[test]
    fn defaults_are_sane() {
        let cfg = Config::parse("");
        assert!(cfg.enabled);
        assert_eq!(cfg.slot, 0);
        assert!(cfg.prefer_dualshock);
        assert!(cfg.playstation_prompts);
        assert!(cfg.rumble);
    }
}
