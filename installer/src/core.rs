//! Game detection, status inspection and per-game install/uninstall logic.

use std::fs;
use std::path::{Path, PathBuf};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, ERROR_MORE_DATA, ERROR_SUCCESS};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
    HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, REG_SAM_FLAGS, REG_SZ, REG_VALUE_TYPE,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameId {
    Gta3,
    ViceCity,
    SanAndreas,
}

#[derive(Clone, Copy, Debug)]
pub struct GameDef {
    pub id: GameId,
    /// Executable name inside `Gameface\Binaries\Win64`.
    pub exe: &'static str,
    /// Short badge shown on the game card.
    pub badge: &'static str,
    pub title: &'static str,
    /// Accent colour (RGB) used by the UI.
    pub accent: [u8; 3],
}

pub const GAMES: [GameDef; 3] = [
    GameDef {
        id: GameId::Gta3,
        exe: "LibertyCity.exe",
        badge: "III",
        title: "Grand Theft Auto III",
        accent: [77, 182, 172],
    },
    GameDef {
        id: GameId::ViceCity,
        exe: "ViceCity.exe",
        badge: "VC",
        title: "Grand Theft Auto: Vice City",
        accent: [255, 102, 171],
    },
    GameDef {
        id: GameId::SanAndreas,
        exe: "SanAndreas.exe",
        badge: "SA",
        title: "Grand Theft Auto: San Andreas",
        accent: [154, 205, 92],
    },
];

pub const LOADER_NAME: &str = "ClassicRendererLoader.dll";
pub const DLL_NAME: &str = "XINPUT1_3.dll";
pub const INI_NAME: &str = "DS4Native.ini";
pub const LOG_NAME: &str = "DS4Native.log";
pub const PAK_NAME: &str = "DS4NativePlayStation_p.pak";
const MARKER: &[u8] = b"DS4Native";

pub struct Payload<'a> {
    pub dll: &'a [u8],
    pub ini: &'a [u8],
    pub pak: &'a [u8],
}

impl Payload<'_> {
    pub fn is_valid(&self) -> bool {
        !self.dll.is_empty() && !self.ini.is_empty() && !self.pak.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    DllInstalled,
    DllReplaced,
    ClassicRendererMoved,
    ForeignDllBackedUp(String),
    IniWritten,
    IniKept,
    PakInstalled,
    PakUpdated,
    DllRemoved,
    PakRemoved,
    IniRemoved,
    LogRemoved,
    ClassicRendererRestored,
    ForeignDllKept,
    NothingToRemove,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DllState {
    Missing,
    Current,
    OtherVersion,
    Foreign,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PakState {
    Missing,
    Current,
    Outdated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameStatus {
    pub dll: DllState,
    pub pak: PakState,
    pub ini: bool,
    pub log: bool,
    pub loader: bool,
}

impl GameStatus {
    pub fn is_installed(&self) -> bool {
        matches!(self.dll, DllState::Current | DllState::OtherVersion)
            && !matches!(self.pak, PakState::Missing)
    }

    pub fn is_current(&self) -> bool {
        self.dll == DllState::Current && self.pak == PakState::Current
    }
}

pub struct GamePaths {
    pub dll: PathBuf,
    pub ini: PathBuf,
    pub log: PathBuf,
    pub loader: PathBuf,
    pub pak: PathBuf,
    pub mods_dir: PathBuf,
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

fn is_our_dll(bytes: &[u8]) -> bool {
    contains_bytes(bytes, MARKER)
}

/// Returns the `Gameface\Binaries\Win64` folder for a user-picked or detected
/// path. Accepts the game folder, the `Win64` folder, `Binaries` or `Gameface`.
pub fn resolve_game_win64(candidate: &Path, exe: &str) -> Option<PathBuf> {
    let checks = [
        candidate.to_path_buf(),
        candidate.join("Gameface").join("Binaries").join("Win64"),
        candidate.join("Binaries").join("Win64"),
        candidate.join("Win64"),
    ];
    checks.into_iter().find(|dir| dir.join(exe).is_file())
}

/// Like [`resolve_game_win64`], but also looks one level down (useful when the
/// user picks the trilogy root folder instead of a single game folder).
pub fn resolve_manual(candidate: &Path, game: &GameDef) -> Option<PathBuf> {
    if let Some(found) = resolve_game_win64(candidate, game.exe) {
        return Some(found);
    }
    let entries = fs::read_dir(candidate).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = resolve_game_win64(&path, game.exe) {
                return Some(found);
            }
        }
    }
    None
}

pub fn game_paths(win64: &Path) -> Option<GamePaths> {
    let gameface = win64.parent()?.parent()?;
    let mods_dir = gameface.join("Content").join("Paks").join("~mods");
    Some(GamePaths {
        dll: win64.join(DLL_NAME),
        ini: win64.join(INI_NAME),
        log: win64.join(LOG_NAME),
        loader: win64.join(LOADER_NAME),
        pak: mods_dir.join(PAK_NAME),
        mods_dir,
    })
}

pub fn inspect(win64: &Path, payload: &Payload) -> Option<GameStatus> {
    let paths = game_paths(win64)?;
    let dll = match fs::read(&paths.dll) {
        Ok(bytes) if bytes == payload.dll => DllState::Current,
        Ok(bytes) if is_our_dll(&bytes) => DllState::OtherVersion,
        Ok(_) => DllState::Foreign,
        Err(_) => DllState::Missing,
    };
    let pak = match fs::read(&paths.pak) {
        Ok(bytes) if bytes == payload.pak => PakState::Current,
        Ok(_) => PakState::Outdated,
        Err(_) => PakState::Missing,
    };
    Some(GameStatus {
        dll,
        pak,
        ini: paths.ini.is_file(),
        log: paths.log.is_file(),
        loader: paths.loader.is_file(),
    })
}

fn backup_name(win64: &Path, base: &str) -> PathBuf {
    let first = win64.join(format!("{base}.bak"));
    if !first.exists() {
        return first;
    }
    for i in 2..100 {
        let candidate = win64.join(format!("{base}.bak{i}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    win64.join(format!("{base}.bak"))
}

pub fn install_game(game: &GameDef, win64: &Path, payload: &Payload) -> Result<Vec<Event>, String> {
    if !payload.is_valid() {
        return Err("payload files are not embedded in this build".to_owned());
    }
    if !win64.join(game.exe).is_file() {
        return Err(format!("{} not found in {}", game.exe, win64.display()));
    }
    let paths = game_paths(win64).ok_or_else(|| "invalid game folder layout".to_owned())?;
    let mut events = Vec::new();

    fs::create_dir_all(&paths.mods_dir)
        .map_err(|e| format!("cannot create {}: {e}", paths.mods_dir.display()))?;

    let existing = fs::read(&paths.dll).ok();
    match &existing {
        Some(bytes) if bytes == payload.dll => {}
        Some(bytes) if is_our_dll(bytes) => events.push(Event::DllReplaced),
        Some(bytes) => {
            if game.id == GameId::ViceCity && !paths.loader.exists() {
                fs::rename(&paths.dll, &paths.loader).map_err(|e| {
                    format!(
                        "cannot move existing {} to {}: {e}",
                        paths.dll.display(),
                        paths.loader.display()
                    )
                })?;
                events.push(Event::ClassicRendererMoved);
            } else if game.id == GameId::ViceCity
                && paths.loader.is_file()
                && fs::read(&paths.loader)
                    .map(|b| &b == bytes)
                    .unwrap_or(false)
            {
                events.push(Event::DllReplaced);
            } else {
                let backup = backup_name(win64, DLL_NAME);
                fs::rename(&paths.dll, &backup)
                    .map_err(|e| format!("cannot back up existing {}: {e}", paths.dll.display()))?;
                let name = backup
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "XINPUT1_3.dll.bak".to_owned());
                events.push(Event::ForeignDllBackedUp(name));
            }
        }
        None => events.push(Event::DllInstalled),
    }
    fs::write(&paths.dll, payload.dll)
        .map_err(|e| format!("cannot write {}: {e}", paths.dll.display()))?;

    if paths.ini.is_file() {
        events.push(Event::IniKept);
    } else {
        fs::write(&paths.ini, payload.ini)
            .map_err(|e| format!("cannot write {}: {e}", paths.ini.display()))?;
        events.push(Event::IniWritten);
    }

    let pak_existed = paths.pak.is_file();
    fs::write(&paths.pak, payload.pak)
        .map_err(|e| format!("cannot write {}: {e}", paths.pak.display()))?;
    events.push(if pak_existed {
        Event::PakUpdated
    } else {
        Event::PakInstalled
    });

    Ok(events)
}

pub fn uninstall_game(
    _game: &GameDef,
    win64: &Path,
    payload: &Payload,
) -> Result<Vec<Event>, String> {
    let paths = game_paths(win64).ok_or_else(|| "invalid game folder layout".to_owned())?;
    let mut events = Vec::new();

    if paths.dll.is_file() {
        let bytes = fs::read(&paths.dll).unwrap_or_default();
        let ours = bytes == payload.dll || is_our_dll(&bytes);
        if ours {
            fs::remove_file(&paths.dll)
                .map_err(|e| format!("cannot remove {}: {e}", paths.dll.display()))?;
            events.push(Event::DllRemoved);
        } else {
            events.push(Event::ForeignDllKept);
        }
    }
    if paths.loader.is_file() && !paths.dll.exists() {
        fs::rename(&paths.loader, &paths.dll).map_err(|e| {
            format!(
                "cannot restore {} -> {}: {e}",
                paths.loader.display(),
                paths.dll.display()
            )
        })?;
        events.push(Event::ClassicRendererRestored);
    }
    if paths.pak.is_file() {
        fs::remove_file(&paths.pak)
            .map_err(|e| format!("cannot remove {}: {e}", paths.pak.display()))?;
        events.push(Event::PakRemoved);
    }
    if paths.ini.is_file() {
        let _ = fs::remove_file(&paths.ini);
        events.push(Event::IniRemoved);
    }
    if paths.log.is_file() {
        let _ = fs::remove_file(&paths.log);
        events.push(Event::LogRemoved);
    }
    if events.is_empty() {
        events.push(Event::NothingToRemove);
    }
    Ok(events)
}

/// Returns true when a process with the given executable name is running.
/// Installing over a running game would fail to replace the loaded DLL, so the
/// UI checks this before touching files.
pub fn is_process_running(exe_name: &str) -> bool {
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        let mut ok = Process32FirstW(snapshot, &mut entry).is_ok();
        while ok {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
            if name.eq_ignore_ascii_case(exe_name) {
                found = true;
                break;
            }
            ok = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        found
    }
}

// ---------------------------------------------------------------------------
// Windows detection (registry, Steam, Epic, common folders)
// ---------------------------------------------------------------------------

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn reg_open(root: HKEY, subkey: &str, extra_flags: u32) -> Option<HKEY> {
    let w = wide(subkey);
    let mut key = HKEY::default();
    let err = unsafe {
        RegOpenKeyExW(
            root,
            PCWSTR(w.as_ptr()),
            Some(0),
            REG_SAM_FLAGS(KEY_READ.0 | extra_flags),
            &mut key,
        )
    };
    (err == ERROR_SUCCESS).then_some(key)
}

fn reg_query_string(key: HKEY, name: &str) -> Option<String> {
    let w = wide(name);
    let mut ty = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    let err = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(w.as_ptr()),
            None,
            Some(&mut ty),
            None,
            Some(&mut size),
        )
    };
    if err != ERROR_SUCCESS || ty != REG_SZ || size == 0 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let err = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(w.as_ptr()),
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        )
    };
    if err != ERROR_SUCCESS && err != ERROR_MORE_DATA {
        return None;
    }
    let units: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
    let text = String::from_utf16_lossy(&units[..end]);
    (!text.is_empty()).then_some(text)
}

fn reg_value_string(root: HKEY, subkey: &str, name: &str) -> Option<String> {
    let key = reg_open(root, subkey, 0)?;
    let value = reg_query_string(key, name);
    unsafe {
        let _ = RegCloseKey(key);
    }
    value
}

fn reg_enum_subkeys(key: HKEY) -> Vec<String> {
    let mut out = Vec::new();
    let mut index = 0u32;
    loop {
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let err = unsafe {
            RegEnumKeyExW(
                key,
                index,
                Some(windows::core::PWSTR(buf.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        };
        if err != ERROR_SUCCESS {
            break;
        }
        out.push(String::from_utf16_lossy(&buf[..len as usize]));
        index += 1;
    }
    out
}

fn clean_registry_path(raw: &str) -> Option<PathBuf> {
    let mut s = raw.trim().trim_matches('"').trim().to_owned();
    // DisplayIcon may be "C:\...\game.exe,0" or "C:\...\icon.ico,-101".
    if let Some((head, tail)) = s.rsplit_once(',') {
        if !tail.is_empty() && tail.trim().chars().all(|c| c.is_ascii_digit() || c == '-') {
            s = head.trim().trim_matches('"').to_owned();
        }
    }
    if s.is_empty() {
        return None;
    }
    let p = PathBuf::from(s);
    if p.is_file() {
        p.parent().map(Path::to_path_buf)
    } else if p.extension().is_some() {
        // Non-existent exe path (e.g. stale uninstaller): use its folder.
        p.parent().map(Path::to_path_buf)
    } else {
        Some(p)
    }
}

fn looks_like_gta(display_name: &str) -> bool {
    let n = display_name.to_ascii_lowercase();
    n.contains("grand theft auto")
        || n.contains("gta")
        || n.contains("vice city")
        || n.contains("san andreas")
        || (n.contains("trilogy") && n.contains("definitive"))
}

fn registry_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let hives = [
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            KEY_WOW64_64KEY.0,
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            0,
        ),
        (
            HKEY_CURRENT_USER,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            0,
        ),
    ];
    for (root, path, flags) in hives {
        let Some(key) = reg_open(root, path, flags) else {
            continue;
        };
        for sub in reg_enum_subkeys(key) {
            let full = format!("{path}\\{sub}");
            let Some(sub_key) = reg_open(root, &full, flags) else {
                continue;
            };
            let display = reg_query_string(sub_key, "DisplayName").unwrap_or_default();
            if looks_like_gta(&display) {
                for value_name in ["InstallLocation", "DisplayIcon", "UninstallString"] {
                    if let Some(value) = reg_query_string(sub_key, value_name) {
                        if let Some(cleaned) = clean_registry_path(&value) {
                            out.push(cleaned);
                        }
                    }
                }
            }
            unsafe {
                let _ = RegCloseKey(sub_key);
            }
        }
        unsafe {
            let _ = RegCloseKey(key);
        }
    }
    out
}

fn extract_vdf_path(line: &str) -> Option<String> {
    let rest = line.trim().strip_prefix("\"path\"")?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].replace("\\\\", "\\"))
}

fn steam_candidates() -> Vec<PathBuf> {
    let mut steam_dirs = Vec::new();
    if let Some(p) = reg_value_string(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath") {
        steam_dirs.push(PathBuf::from(p.replace('/', "\\")));
    }
    for key in [r"SOFTWARE\WOW6432Node\Valve\Steam", r"SOFTWARE\Valve\Steam"] {
        if let Some(p) = reg_value_string(HKEY_LOCAL_MACHINE, key, "InstallPath") {
            steam_dirs.push(PathBuf::from(p.replace('/', "\\")));
        }
    }
    let mut libraries = Vec::new();
    for sd in steam_dirs {
        libraries.push(sd.clone());
        let vdf = sd.join("steamapps").join("libraryfolders.vdf");
        if let Ok(text) = fs::read_to_string(&vdf) {
            for line in text.lines() {
                if let Some(path) = extract_vdf_path(line) {
                    libraries.push(PathBuf::from(path));
                }
            }
        }
    }
    let mut out = Vec::new();
    for lib in libraries {
        let common = lib.join("steamapps").join("common");
        if let Ok(entries) = fs::read_dir(&common) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    out.push(p);
                }
            }
        }
    }
    out
}

fn epic_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let program_data =
        std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".to_owned());
    let manifests = PathBuf::from(program_data)
        .join("Epic")
        .join("EpicGamesLauncher")
        .join("Data")
        .join("Manifests");
    let Ok(entries) = fs::read_dir(&manifests) else {
        return out;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("item") {
            continue;
        }
        let Ok(text) = fs::read_to_string(&p) else {
            continue;
        };
        let needle = "\"InstallLocation\"";
        if let Some(pos) = text.find(needle) {
            let rest = &text[pos + needle.len()..];
            if let Some(start) = rest.find('"') {
                let rest = &rest[start + 1..];
                if let Some(end) = rest.find('"') {
                    let raw = &rest[..end];
                    let unescaped = raw.replace("\\\\", "\\").replace("\\/", "/");
                    if !unescaped.is_empty() {
                        out.push(PathBuf::from(unescaped));
                    }
                }
            }
        }
    }
    out
}

fn common_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".to_owned());
    let pfx86 =
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".to_owned());
    let names = [
        "GTA III - The Definitive Edition",
        "GTA Vice City - The Definitive Edition",
        "GTA San Andreas - The Definitive Edition",
        "Grand Theft Auto III - The Definitive Edition",
        "Grand Theft Auto III The Definitive Edition",
        "Grand Theft Auto Vice City - The Definitive Edition",
        "Grand Theft Auto Vice City The Definitive Edition",
        "Grand Theft Auto San Andreas - The Definitive Edition",
        "Grand Theft Auto San Andreas The Definitive Edition",
        "GTA Trilogy - The Definitive Edition",
        "GTA - The Trilogy - The Definitive Edition",
        "GTA - The Trilogy - DE",
        "GTA: The Trilogy - DE",
    ];
    let bases = [
        PathBuf::from(&pf).join("Rockstar Games"),
        PathBuf::from(&pfx86).join("Rockstar Games"),
        PathBuf::from(&pf),
        PathBuf::from(&pfx86),
        PathBuf::from(r"C:\Games"),
        PathBuf::from(r"C:\Games\GTA - The Trilogy - DE"),
    ];
    for base in bases {
        for name in names {
            out.push(base.join(name));
        }
    }
    out
}

fn scan_root(root: &Path, found: &mut [Option<PathBuf>; 3]) {
    if !root.is_dir() {
        return;
    }
    for (i, game) in GAMES.iter().enumerate() {
        if found[i].is_none() {
            if let Some(win64) = resolve_game_win64(root, game.exe) {
                found[i] = Some(win64);
            }
        }
    }
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            for (i, game) in GAMES.iter().enumerate() {
                if found[i].is_none() {
                    if let Some(win64) = resolve_game_win64(&p, game.exe) {
                        found[i] = Some(win64);
                    }
                }
            }
        }
    }
}

/// Auto-detects the three games from the registry (uninstall entries), Steam,
/// Epic Games and common install folders. Returns the `Win64` folder per game.
pub fn detect_games() -> [Option<PathBuf>; 3] {
    let mut roots = Vec::new();
    roots.extend(registry_candidates());
    roots.extend(steam_candidates());
    roots.extend(epic_candidates());
    roots.extend(common_candidates());

    let mut found: [Option<PathBuf>; 3] = [None, None, None];
    for root in roots {
        if found.iter().all(Option::is_some) {
            break;
        }
        scan_root(&root, &mut found);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ds4native_inst_test_{}_{}_{}",
            std::process::id(),
            n,
            tag
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_game(root: &Path, exe: &str) -> PathBuf {
        let win64 = root
            .join("GTA Vice City - The Definitive Edition")
            .join("Gameface")
            .join("Binaries")
            .join("Win64");
        fs::create_dir_all(&win64).unwrap();
        fs::write(win64.join(exe), b"stub").unwrap();
        win64
    }

    fn payload() -> Payload<'static> {
        Payload {
            dll: b"fake-dll with DS4Native marker",
            ini: b"[General]\nEnabled=true\n",
            pak: b"fake-pak",
        }
    }

    #[test]
    fn resolves_game_from_any_folder_level() {
        let root = temp_dir("resolve");
        let win64 = fake_game(&root, "ViceCity.exe");
        let game_root = win64.parent().unwrap().parent().unwrap().parent().unwrap();
        assert_eq!(
            resolve_game_win64(&win64, "ViceCity.exe"),
            Some(win64.clone())
        );
        assert_eq!(
            resolve_game_win64(game_root, "ViceCity.exe"),
            Some(win64.clone())
        );
        assert_eq!(
            resolve_game_win64(&game_root.join("Gameface"), "ViceCity.exe"),
            Some(win64.clone())
        );
        // Selecting the trilogy root finds the game one level down.
        assert_eq!(resolve_manual(&root, &GAMES[1]), Some(win64));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn installs_and_uninstalls_with_classic_renderer_chainload() {
        let root = temp_dir("vc");
        let win64 = fake_game(&root, "ViceCity.exe");
        let p = payload();
        let game = GAMES[1];

        // Simulate ClassicRenderer's original xinput1_3.dll being present.
        fs::write(win64.join(DLL_NAME), b"classic-renderer-proxy").unwrap();

        let events = install_game(&game, &win64, &p).unwrap();
        assert!(events.contains(&Event::ClassicRendererMoved));
        assert!(events.contains(&Event::IniWritten));
        assert!(events.contains(&Event::PakInstalled));
        assert_eq!(fs::read(win64.join(DLL_NAME)).unwrap(), p.dll);
        assert_eq!(
            fs::read(win64.join(LOADER_NAME)).unwrap(),
            b"classic-renderer-proxy"
        );
        let status = inspect(&win64, &p).unwrap();
        assert_eq!(status.dll, DllState::Current);
        assert_eq!(status.pak, PakState::Current);
        assert!(status.is_installed() && status.is_current());

        // Reinstall keeps user's INI edits.
        fs::write(win64.join(INI_NAME), b"custom ini").unwrap();
        let events = install_game(&game, &win64, &p).unwrap();
        assert!(events.contains(&Event::IniKept));
        assert!(!events.contains(&Event::DllInstalled));
        assert_eq!(fs::read(win64.join(INI_NAME)).unwrap(), b"custom ini");

        let events = uninstall_game(&game, &win64, &p).unwrap();
        assert!(events.contains(&Event::DllRemoved));
        assert!(events.contains(&Event::ClassicRendererRestored));
        assert!(events.contains(&Event::PakRemoved));
        assert_eq!(
            fs::read(win64.join(DLL_NAME)).unwrap(),
            b"classic-renderer-proxy"
        );
        assert!(!win64.join(LOADER_NAME).exists());
        assert!(!win64.join(INI_NAME).exists());
        assert!(!inspect(&win64, &p).unwrap().is_installed());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn backs_up_foreign_dll_for_other_games() {
        let root = temp_dir("gta3");
        let win64 = fake_game(&root, "LibertyCity.exe");
        let p = payload();
        let game = GAMES[0];
        fs::write(win64.join(DLL_NAME), b"some other xinput mod").unwrap();

        let events = install_game(&game, &win64, &p).unwrap();
        assert!(events.contains(&Event::ForeignDllBackedUp("XINPUT1_3.dll.bak".into())));
        assert_eq!(fs::read(win64.join(DLL_NAME)).unwrap(), p.dll);
        assert_eq!(
            fs::read(win64.join("XINPUT1_3.dll.bak")).unwrap(),
            b"some other xinput mod"
        );

        let events = uninstall_game(&game, &win64, &p).unwrap();
        assert!(events.contains(&Event::DllRemoved));
        assert!(!win64.join(DLL_NAME).exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn uninstall_keeps_foreign_dll_and_reports_empty() {
        let root = temp_dir("foreign");
        let win64 = fake_game(&root, "SanAndreas.exe");
        let p = payload();
        let game = GAMES[2];
        fs::write(win64.join(DLL_NAME), b"foreign").unwrap();
        let events = uninstall_game(&game, &win64, &p).unwrap();
        assert!(events.contains(&Event::ForeignDllKept));
        assert!(win64.join(DLL_NAME).exists());
        assert!(!events.contains(&Event::NothingToRemove));

        fs::remove_file(win64.join(DLL_NAME)).unwrap();
        let events = uninstall_game(&game, &win64, &p).unwrap();
        assert_eq!(events, vec![Event::NothingToRemove]);
        let _ = fs::remove_dir_all(&root);
    }
}
