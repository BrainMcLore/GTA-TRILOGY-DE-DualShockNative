# GTA3DE DualShock Native

**English** | [Русский](README_RU.md)

Native **DualShock 4 / DualSense** support and **PlayStation button prompts** for **GTA III – The Definitive Edition**
(`LibertyCity.exe` **1.112.48699928**). Written in **Rust**. No ASI Loader, no CLEO, no DS4Windows, no ViGEm, no
injector: just an `XINPUT1_3.dll` proxy, an optional INI and one small `.pak` for the controller diagram.

## Features

- **PlayStation controller from game launch**: a background HID worker opens the DualShock 4 / DualSense and
  exposes it to the game as an XInput pad on the configured slot (sticks, triggers, face buttons, D-pad,
  Share/Options, L3/R3, rumble).
- **Real Xbox controllers still work**: every XInput call that is not served by the virtual Sony pad is forwarded
  to `%SystemRoot%\System32\XInput1_3.dll`.
- **PlayStation prompts everywhere**: the DLL patches GTA III's controller-type table and all three places where
  the XInput layer resets it, so the game builds and keeps its own `ButtonsPS4` glyph set. Map legend, corner
  hints (`L1`/`R1`), **Back** hints and help texts show PlayStation symbols.
- **DualShock 4 controls diagram**: `DS4NativePlayStation_p.pak` replaces the Xbox One / Xbox Series / generic
  controller diagrams in **Options → Controls** and **Adjust Control Layout** with the game's own DualShock 4
  diagram (mip levels 512–32 are regenerated from the DualShock 4 base mip, so the picture stays sharp). The
  callout labels use the generic PC `ControllerUI_Base` widget, so the pak also moves its label slots to the
  DualShock 4 positions — every hint now sits on its own callout line (L2/L1/D-pad/sticks, Cross/Circle/Square/
  Triangle, L3/R3) instead of the old Xbox positions.
- **Configurable**: `DS4Native.ini` — enable/disable, XInput slot, deadzone, pad priority, PlayStation prompts,
  swapped Cross/Circle, rumble.
- **Safe on other builds**: the in-memory patches run only when the host executable is `LibertyCity.exe` with the
  expected bytes at the patched locations; otherwise the mod stays passive and only forwards XInput.
- **Open source** (MIT): Rust crate, unit tests and the reproducible pak build script.

## Download and installation

Download `GTA3DE-DualShockNative-v1.0.1-win64.zip` from the [Releases](../../releases) page (or use the files from
`dist/`) and copy:

| File | Destination |
|---|---|
| `XINPUT1_3.dll` | `...\GTA III - The Definitive Edition\Gameface\Binaries\Win64\` (next to `LibertyCity.exe`) |
| `DS4Native.ini` | same folder as `XINPUT1_3.dll` (optional; defaults are used if missing) |
| `DS4NativePlayStation_p.pak` | `...\GTA III - The Definitive Edition\Gameface\Content\Paks\~mods\` (create `~mods` if needed) |

Start the game normally. The log is written to `DS4Native.log` next to `LibertyCity.exe`:

```text
PS prompts: controller type setter patched
PS prompts: XInput controller type writer A patched
PS prompts: XInput controller type writer B patched
opened Wireless Controller (054c:09cc) as DualShock 4
```

> Do not run DS4Windows or a ViGEm Xbox emulator with the same controller at the same time; the game would see
> two pads. ReShade's `dxgi.dll` works fine alongside this proxy. To uninstall, delete `XINPUT1_3.dll`,
> `DS4Native.ini`, `DS4Native.log` and `DS4NativePlayStation_p.pak`.

## Configuration (`DS4Native.ini`)

```ini
[General]
Enabled=true            ; enable the DualShock/DualSense -> XInput bridge
Slot=0                  ; XInput slot exposed to the game (0-3)
Deadzone=0.12           ; stick dead zone (0.0 - 0.6)
PreferDualShock=true    ; prefer the Sony pad over a real XInput pad on the same slot
PlayStationPrompts=true ; switch glyphs and prompts to PlayStation (requires the .pak)
SwapFaceButtons=false   ; swap Cross/Circle (A/B)
Rumble=true             ; vibration feedback
```

## Building from source

Requirements: Windows 10/11 x64, [Rust 1.99.1](https://rustup.rs/) (pinned in `rust-toolchain.toml`),
Visual Studio 2022 Build Tools with **Desktop development with C++** and the Windows SDK.

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked        # -> target\release\XINPUT1_3.dll
```

Rebuilding the prompt pak (optional; requires Python 3.10+, Pillow, numpy and `repak.exe`):

```powershell
python tools/build_ps_prompt_pak.py `
  --paks "C:\Games\GTA - The Trilogy - DE\GTA III - The Definitive Edition\Gameface\Content\Paks" `
  --repak path\to\repak.exe `
  --out dist\DS4NativePlayStation_p.pak
```

### Project layout

| Path | Description |
|---|---|
| `src/lib.rs` | XInput proxy exports, GTA III prompt patches, real-XInput forwarding |
| `src/pad.rs` | HID worker, DualShock 4 / DualSense report parser, rumble |
| `src/config.rs` | `DS4Native.ini` parser |
| `XINPUT1_3.def` | Export table with the right ordinals (`@2`, `@3`, `@100`…) |
| `tools/build_ps_prompt_pak.py` | Reproducible builder of `DS4NativePlayStation_p.pak` |
| `DS4Native.ini` | Example configuration |

## How it works

- **Input**: `LibertyCity.exe` imports `XInputGetState` (ordinal 2) and `XInputSetState` (ordinal 3) from
  `XINPUT1_3.dll`. Windows loads this proxy from the game folder instead of the system library. The proxy reads
  Sony HID gamepad reports (DualShock 4 USB `0x01` and Bluetooth `0x11`; DualSense USB `0x01` and Bluetooth
  `0x31`), maps them to XInput state/rumble and forwards everything else to system XInput. On the first call it
  waits until the HID worker finishes its first open attempt, so the game sees the pad connected from startup
  instead of latching “no controller” until a reconnect.
- **Prompts**: in GTA III 1.0.112.48699928 the four-player controller type table is at RVA `0x04d63290`
  (`20` = Xbox 360, `16` = PS4). The setter at RVA `0x00bf48b0` and two XInput poll writers at `0x00bf5fcd` and
  `0x00bf65cf` overwrite it with `0`; all three are patched in memory (verified against expected bytes) so the
  table stays `16` and the game builds `ButtonsPS4` glyphs. No game file on disk is modified for prompts.
- **Diagram pak**: the controls screen on PC uses the generic/Xbox controller texture and the `ControllerUI_Base`
  widget from pakchunk1. The mod pak overrides that texture with the game's DualShock 4 diagram (including
  regenerated mips), moves the 16 callout label anchors in `ControllerUI_Base.uexp` to the DualShock 4 positions
  (same file size, bytecode untouched; Share/Options have no PC slots, as in the original) and replaces the
  Xbox One / Xbox Series controller UI layouts with the DualShock 4 layout. Because mod `.uexp` files must match
  the export serial size, the builder strips the 4-byte trailing package tag from override files.

## Credits and licence

- Code, scripts and documentation: **MIT** — see [LICENSE](LICENSE).
- Third-party components and game asset notes: see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- Not affiliated with or endorsed by Rockstar Games or Take-Two Interactive.
