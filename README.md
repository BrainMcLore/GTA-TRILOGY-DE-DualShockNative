# GTA Trilogy DE DualShock Native

**English** | [Русский](README_RU.md)

Native **DualShock 4 / DualSense** support and **PlayStation button prompts** for **GTA III**, **GTA Vice City**
and **GTA San Andreas – The Definitive Edition** (all `1.0.112.48699928` / `1.112.48699928`). Written in
**Rust**: an `XINPUT1_3.dll` proxy, one shared `.pak` for the controller diagram and a standalone graphical
**auto-installer** where each game can be installed or removed separately. No ASI Loader, no CLEO, no DS4Windows,
no ViGEm, no injector.

## Features

- **One-click installer (`DualShockNativeSetup.exe`)**: a dark themed Rust/egui GUI (RU/EN) that finds GTA III,
  Vice City and San Andreas automatically (registry, Steam, Epic, common folders), shows the status of every
  game and installs/uninstalls each game **independently** or all detected games at once. The DLL, INI and pak
  are embedded in the setup exe, so a single file is enough. It refuses to touch a running game, keeps your
  `DS4Native.ini` on reinstall, handles Vice City's ClassicRenderer automatically and can restore it on uninstall.
- **PlayStation controller from game launch** in all three games: a background HID worker opens the
  DualShock 4 / DualSense and exposes it to the game as an XInput pad on the configured slot (sticks, triggers,
  face buttons, D-pad, Share/Options, L3/R3, rumble).
- **Real Xbox controllers still work**: every XInput call that is not served by the virtual Sony pad is forwarded
  to `%SystemRoot%\System32\XInput1_3.dll`.
- **PlayStation prompts everywhere**: the DLL patches each game's controller-type table and all three places where
  the PC XInput layer resets it, so the game builds and keeps its own PlayStation glyph set. Corner hints, **Back**
  hints, help texts, map legend and control lists show PlayStation symbols.
- **DualShock 4 controls diagram**: one shared `DS4NativePlayStation_p.pak` works in all three games (the common
  controller UI assets in their `pakchunk1` are byte-identical). It replaces the Xbox One / Xbox Series / generic
  controller diagrams with the game's own DualShock 4 diagram (mip levels 512–32 are regenerated from the
  DualShock 4 base mip, so the picture stays sharp) and repositions the PC callout labels so every hint sits on
  its callout line (L2/L1/D-pad/sticks, Cross/Circle/Square/Triangle, L3/R3).
- **Vice City `ClassicRenderer` compatible**: if ClassicRenderer's own `xinput1_3.dll` bootstrap is present it is
  renamed to `ClassicRendererLoader.dll` and chain-loaded by this proxy at process start, so ClassicRenderer keeps
  working. San Andreas works alongside Ultimate ASI Loader (`version.dll`) / `SkyGfxDE.asi`; GTA III works
  alongside ReShade (`dxgi.dll`).
- **Configurable**: `DS4Native.ini` — enable/disable, XInput slot, deadzone, pad priority, PlayStation prompts,
  swapped Cross/Circle, rumble.
- **Safe on other builds**: the in-memory patches run only when the host executable is a supported game with the
  expected bytes at every patched location; otherwise the mod stays passive and only forwards XInput.
- **Open source** (MIT): Rust workspace (proxy DLL + installer), unit tests and the reproducible pak build script.

## Download and installation

Download `DualShockNativeSetup.exe` (or `GTA-Trilogy-DE-DualShockNative-v1.2.0-win64.zip`) from the
[Releases](../../releases) page.

### Auto-installer (recommended)

Run `DualShockNativeSetup.exe` and press **Install** on any game card (or **Install to all detected**):

- each game card shows whether the game was found and whether the mod is installed;
- **Install / Reinstall** and **Uninstall** work per game, independently;
- **Browse…** lets you point to a game folder manually (the game folder, the `Win64` folder or even the trilogy
  root work);
- the installer embeds `XINPUT1_3.dll`, `DS4Native.ini` and `DS4NativePlayStation_p.pak` and copies them into
  the selected game (creating `Gameface\Content\Paks\~mods` if needed);
- the game must be closed while installing/uninstalling (the installer checks and warns);
- on reinstall, your existing `DS4Native.ini` is kept.

| Game (`exe`) | What the installer does |
|---|---|
| GTA III (`LibertyCity.exe`) | `XINPUT1_3.dll`, `DS4Native.ini`, `DS4NativePlayStation_p.pak` |
| Vice City (`ViceCity.exe`) | If a foreign `xinput1_3.dll` exists (ClassicRenderer bootstrap) it is renamed to `ClassicRendererLoader.dll`, then the mod files are installed. Uninstall removes the mod, restores `ClassicRendererLoader.dll` back to `xinput1_3.dll` and leaves other mods/ClassicRenderer intact. |
| San Andreas (`SanAndreas.exe`) | `XINPUT1_3.dll`, `DS4Native.ini`, `DS4NativePlayStation_p.pak` (works with Ultimate ASI Loader `version.dll` / `SkyGfxDE.asi`) |

### Manual installation

The same three files are also attached to the release separately and can be copied by hand into any of the
three games:

| File | Destination |
|---|---|
| `XINPUT1_3.dll` | `...\<Game> - The Definitive Edition\Gameface\Binaries\Win64\` (next to the game `.exe`) |
| `DS4Native.ini` | same folder as `XINPUT1_3.dll` (optional; defaults are used if missing) |
| `DS4NativePlayStation_p.pak` | `...\<Game> - The Definitive Edition\Gameface\Content\Paks\~mods\` (create `~mods` if needed) |

> **Vice City with ClassicRenderer (manual install):** rename the existing `xinput1_3.dll` next to
> `ViceCity.exe` to `ClassicRendererLoader.dll` first, then copy `XINPUT1_3.dll` there. On startup the proxy
> loads `ClassicRendererLoader.dll` if present. To uninstall manually, delete `XINPUT1_3.dll`, `DS4Native.ini`,
> `DS4Native.log` and `DS4NativePlayStation_p.pak`, then rename `ClassicRendererLoader.dll` back to
> `xinput1_3.dll`.
>
> Do not run DS4Windows or a ViGEm Xbox emulator with the same controller at the same time; the game would see
> two pads. ReShade (`dxgi.dll`), SkyGfxDE / Ultimate ASI Loader (`version.dll`) and ClassicRenderer do not
> conflict with this proxy.

Start the game normally. The log next to the executable shows which game was detected:

```text
PS prompts: host ViceCity.exe; controller type table at 0x7ff6e1556290 starts as [20, 20, 20, 20]
PS prompts: controller type setter patched
PS prompts: XInput controller type writer A patched
PS prompts: XInput controller type writer B patched
opened Wireless Controller (054c:09cc) as DualShock 4
```

For Vice City with ClassicRenderer the log also contains `companion ClassicRendererLoader.dll loaded`.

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

The repository is a Cargo workspace: the root package is the `XINPUT1_3.dll` proxy, `installer/` is the
`DualShockNativeSetup.exe` GUI installer (eframe/egui).

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked

# 1) proxy DLL -> target\release\XINPUT1_3.dll (copy it to dist\)
cargo build --release --locked -p dualshock-native

# 2) rebuild the prompt pak into dist\ (optional, requires the game's pakchunk1)
python tools/build_ps_prompt_pak.py `
  --paks "C:\Games\GTA - The Trilogy - DE\GTA III - The Definitive Edition\Gameface\Content\Paks" `
  --repak path\to\repak.exe `
  --out dist\DS4NativePlayStation_p.pak

# 3) installer -> target\release\DualShockNativeSetup.exe
#    (embeds XINPUT1_3.dll, DS4Native.ini and DS4NativePlayStation_p.pak from dist\;
#     set DUALSHOCK_PAYLOAD_DIR to use another folder, DUALSHOCK_REQUIRE_PAYLOAD=1 to fail if missing)
cargo build --release --locked -p dualshock-native-installer
```

Or run `tools/build_release.ps1` which builds the DLL and installer, stages `dist\` and produces the zip with
checksums (expects the pak to be built in `dist\` already, or pass `-BuildPak` with `-Repak` and `-Paks`).

The installer's build script reads `XINPUT1_3.dll`, `DS4Native.ini` and `DS4NativePlayStation_p.pak` from
`dist\` (or `DUALSHOCK_PAYLOAD_DIR`) and embeds them into the setup executable; without those files a dev build
still compiles with empty placeholders and a warning.

### Project layout

| Path | Description |
|---|---|
| `src/lib.rs` | XInput proxy exports, shared companion loader, per-game GTA III / Vice City / San Andreas prompt patches, real-XInput forwarding |
| `src/pad.rs` | HID worker, DualShock 4 / DualSense report parser, rumble |
| `src/config.rs` | `DS4Native.ini` parser |
| `installer/src/app.rs` | egui installer UI (game cards, per-game install/uninstall, log, RU/EN) |
| `installer/src/core.rs` | Install/uninstall/status logic, ClassicRenderer handling, registry/Steam/Epic auto-detection |
| `installer/src/i18n.rs` | Russian / English UI strings |
| `installer/src/main.rs` | Installer entry point, fonts, style, window icon |
| `XINPUT1_3.def` | Export table with the right ordinals (`@2`, `@3`, `@100`…) |
| `tools/build_ps_prompt_pak.py` | Reproducible builder of `DS4NativePlayStation_p.pak` |
| `tools/build_release.ps1` | Release script: DLL + installer + zip + `SHA256SUMS.txt` |
| `DS4Native.ini` | Example configuration |

## How it works

- **Input**: each game imports `XInputGetState` (ordinal 2) and `XInputSetState` (ordinal 3) from
  `XINPUT1_3.dll`. Windows loads this proxy from the game folder instead of the system library. The proxy reads
  Sony HID gamepad reports (DualShock 4 USB `0x01` and Bluetooth `0x11`; DualSense USB `0x01` and Bluetooth
  `0x31`), maps them to XInput state/rumble and forwards everything else to system XInput. On the first call it
  waits until the HID worker finishes its first open attempt, so the game sees the pad connected from startup
  instead of latching “no controller” until a reconnect.
- **Prompts**: the four-player controller type table holds `20` = Xbox 360 and `16` = PS4. A setter and two
  XInput poll writers overwrite it with `0`; all three are patched in memory (verified against expected bytes) so
  the table stays `16` and the game builds `ButtonsPS4` glyphs. No game file on disk is modified for prompts.
  All three games share the same code shape with different addresses:

  | Game (`exe`) | Prompt table RVA | Setter function RVA (patched at +6) | XInput writers A / B RVA |
  |---|---|---|---|
  | GTA III (`LibertyCity.exe`) | `0x04d63290` | `0x00bf48b0` | `0x00bf5fcd` / `0x00bf65cf` |
  | Vice City (`ViceCity.exe`) | `0x04de6290` | `0x00bf9400` | `0x00bfab1d` / `0x00bfb11f` |
  | San Andreas (`SanAndreas.exe`) | `0x05025290` | `0x00c15cf0` | `0x00c1740d` / `0x00c17a0f` |

- **Companion loader**: `DllMain` loads `ClassicRendererLoader.dll` next to the proxy if that file exists (the
  renamed original ClassicRenderer `xinput1_3.dll` from Vice City), so ClassicRenderer initialises as usual.
- **Diagram pak**: the controls screen on PC uses the generic/Xbox controller texture and the `ControllerUI_Base`
  widget from `pakchunk1`. The mod pak overrides that texture with the game's DualShock 4 diagram (including
  regenerated mips), moves the 16 callout label anchors in `ControllerUI_Base.uexp` to the DualShock 4 positions
  (same file size, bytecode untouched; Share/Options have no PC slots, as in the original) and replaces the
  Xbox One / Xbox Series controller UI layouts with the DualShock 4 layout. Because mod `.uexp` files must match
  the export serial size, the builder strips the 4-byte trailing package tag from override files.
- **Auto-detection**: the installer scans the Windows uninstall registry entries, Steam library folders, Epic
  Games manifests and common install folders, then validates each candidate by looking for
  `Gameface\Binaries\Win64\<exe>`. No network access is used.

## Credits and licence

- Code, scripts and documentation: **MIT** — see [LICENSE](LICENSE).
- Third-party components and game asset notes: see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- Not affiliated with or endorsed by Rockstar Games or Take-Two Interactive.
