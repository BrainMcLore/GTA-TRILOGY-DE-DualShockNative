//! Files embedded into the setup executable by `build.rs` (taken from `dist/`).

pub const DLL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload/XINPUT1_3.dll"));
pub const INI: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload/DS4Native.ini"));
pub const PAK: &[u8] = include_bytes!(concat!(
    env!("OUT_DIR"),
    "/payload/DS4NativePlayStation_p.pak"
));

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn is_embedded() -> bool {
    !DLL.is_empty() && !INI.is_empty() && !PAK.is_empty()
}
