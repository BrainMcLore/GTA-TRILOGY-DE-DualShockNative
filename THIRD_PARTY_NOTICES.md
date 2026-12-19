# Third-party notices

This project uses the following third-party libraries:

- [`hidapi`](https://crates.io/crates/hidapi) (MIT / BSD-3-Clause) — HID access to DualShock 4 / DualSense.
- [`windows`](https://crates.io/crates/windows) (MIT OR Apache-2.0) — Win32 API bindings (DLL proxy and installer).
- [`eframe` / `egui`](https://github.com/emilk/egui) (MIT OR Apache-2.0) — GUI of `DualShockNativeSetup.exe`.
- [`rfd`](https://crates.io/crates/rfd) (MIT) — native folder picker dialog in the installer.
- [`repak`](https://github.com/trumank/repak) (MIT OR Apache-2.0) — build-time tool for packing `DS4NativePlayStation_p.pak`.
- Python, Pillow, numpy — build-time tools for `tools/build_ps_prompt_pak.py`.

Game content:

- `DS4NativePlayStation_p.pak` contains modified versions of controller diagram and
  button-layout assets that ship with GTA III / Vice City / San Andreas – The Definitive Edition. It contains
  no third-party artwork and is meant to be used only with a legitimately owned copy of the games.
- Grand Theft Auto and GTA are trademarks of Take-Two Interactive. This project
  is not affiliated with or endorsed by Rockstar Games or Take-Two Interactive.
