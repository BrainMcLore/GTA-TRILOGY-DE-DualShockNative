//! Russian / English strings for the installer UI.

use crate::core::Event;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}

pub struct Strings {
    pub subtitle: &'static str,
    pub tagline: &'static str,
    pub version_fmt: &'static str,
    pub badge_found: &'static str,
    pub badge_not_found: &'static str,
    pub badge_installed: &'static str,
    pub badge_not_installed: &'static str,
    pub badge_partial: &'static str,
    pub badge_update: &'static str,
    pub badge_foreign_vc: &'static str,
    pub path_missing: &'static str,
    pub btn_install: &'static str,
    pub btn_reinstall: &'static str,
    pub btn_remove: &'static str,
    pub btn_browse: &'static str,
    pub btn_install_all: &'static str,
    pub btn_remove_all: &'static str,
    pub browse_title: &'static str,
    pub log_title: &'static str,
    pub log_empty: &'static str,
    pub footer_embedded: &'static str,
    pub footer_missing: &'static str,
    pub browse_bad_folder: &'static str,
    pub browse_done: &'static str,
    pub install_all_done: &'static str,
    pub remove_all_done: &'static str,
    pub no_games_found: &'static str,
    pub remove_all_confirm: &'static str,
    pub yes: &'static str,
    pub no: &'static str,
    pub started: &'static str,
    pub select_folder_hint: &'static str,
    pub game_running: &'static str,
}

const RU: Strings = Strings {
    subtitle: "Установщик для GTA Trilogy — The Definitive Edition",
    tagline:
        "DualShock 4 / DualSense  ·  подсказки PlayStation  ·  установка отдельно для каждой игры",
    version_fmt: "Версия {v}  ·  GTA III, Vice City, San Andreas DE 1.0.112.48699928",
    badge_found: "Игра найдена",
    badge_not_found: "Игра не найдена",
    badge_installed: "Мод установлен",
    badge_not_installed: "Мод не установлен",
    badge_partial: "Установлен не полностью",
    badge_update: "Доступно обновление",
    badge_foreign_vc: "Найден ClassicRenderer — будет сохранён",
    path_missing: "Укажите папку игры",
    btn_install: "Установить",
    btn_reinstall: "Переустановить",
    btn_remove: "Удалить",
    btn_browse: "Обзор…",
    btn_install_all: "Установить во все найденные",
    btn_remove_all: "Удалить из всех",
    browse_title: "Укажите папку игры",
    log_title: "Журнал",
    log_empty: "Готово к установке. Выберите игру и нажмите «Установить».",
    footer_embedded:
        "Файлы XINPUT1_3.dll, DS4Native.ini и DS4NativePlayStation_p.pak встроены в установщик",
    footer_missing: "ВНИМАНИЕ: payload-файлы не встроены в этот exe (сборка без dist/)",
    browse_bad_folder: "В выбранной папке не найден {exe}",
    browse_done: "Указана папка игры: {game}",
    install_all_done: "Установка завершена для выбранных игр",
    remove_all_done: "Мод удалён из выбранных игр",
    no_games_found: "Не удалось автоматически найти игры — укажите папки вручную",
    remove_all_confirm: "Удалить DualShock Native из всех найденных игр?",
    yes: "Да, удалить",
    no: "Отмена",
    started: "DualShock Native {v} — установщик запущен",
    select_folder_hint: "Нажмите «Обзор…», чтобы указать папку игры",
    game_running: "Игра запущена — закройте {exe} и повторите",
};

const EN: Strings = Strings {
    subtitle: "Installer for GTA Trilogy — The Definitive Edition",
    tagline: "DualShock 4 / DualSense  ·  PlayStation prompts  ·  install per game independently",
    version_fmt: "Version {v}  ·  GTA III, Vice City, San Andreas DE 1.0.112.48699928",
    badge_found: "Game found",
    badge_not_found: "Game not found",
    badge_installed: "Mod installed",
    badge_not_installed: "Not installed",
    badge_partial: "Partially installed",
    badge_update: "Update available",
    badge_foreign_vc: "ClassicRenderer found — will be kept",
    path_missing: "Choose the game folder",
    btn_install: "Install",
    btn_reinstall: "Reinstall",
    btn_remove: "Uninstall",
    btn_browse: "Browse…",
    btn_install_all: "Install to all detected",
    btn_remove_all: "Uninstall from all",
    browse_title: "Select the game folder",
    log_title: "Log",
    log_empty: "Ready. Pick a game and press “Install”.",
    footer_embedded:
        "XINPUT1_3.dll, DS4Native.ini and DS4NativePlayStation_p.pak are embedded in this installer",
    footer_missing: "WARNING: payload files are not embedded in this build (built without dist/)",
    browse_bad_folder: "{exe} was not found in the selected folder",
    browse_done: "Game folder selected: {game}",
    install_all_done: "Installation finished for the selected games",
    remove_all_done: "Mod removed from the selected games",
    no_games_found: "No games detected automatically — choose the folders manually",
    remove_all_confirm: "Uninstall DualShock Native from all detected games?",
    yes: "Yes, uninstall",
    no: "Cancel",
    started: "DualShock Native {v} installer started",
    select_folder_hint: "Press “Browse…” to choose the game folder",
    game_running: "The game is running — close {exe} and try again",
};

pub fn strings(lang: Lang) -> &'static Strings {
    match lang {
        Lang::Ru => &RU,
        Lang::En => &EN,
    }
}

pub fn event_text(lang: Lang, event: &Event) -> String {
    match lang {
        Lang::Ru => event_ru(event),
        Lang::En => event_en(event),
    }
}

fn event_ru(event: &Event) -> String {
    match event {
        Event::DllInstalled => "XINPUT1_3.dll установлен".into(),
        Event::DllReplaced => "XINPUT1_3.dll обновлён".into(),
        Event::ClassicRendererMoved => {
            "ClassicRenderer: xinput1_3.dll сохранён как ClassicRendererLoader.dll".into()
        }
        Event::ForeignDllBackedUp(name) => format!("Прежний xinput1_3.dll сохранён как {name}"),
        Event::IniWritten => "DS4Native.ini записан (настройки по умолчанию)".into(),
        Event::IniKept => "DS4Native.ini сохранён (ваши настройки не тронуты)".into(),
        Event::PakInstalled => "Схема DualShock 4 установлена (DS4NativePlayStation_p.pak)".into(),
        Event::PakUpdated => "Схема DualShock 4 обновлена (DS4NativePlayStation_p.pak)".into(),
        Event::DllRemoved => "XINPUT1_3.dll удалён".into(),
        Event::PakRemoved => "DS4NativePlayStation_p.pak удалён".into(),
        Event::IniRemoved => "DS4Native.ini удалён".into(),
        Event::LogRemoved => "DS4Native.log удалён".into(),
        Event::ClassicRendererRestored => {
            "ClassicRenderer: ClassicRendererLoader.dll возвращён как xinput1_3.dll".into()
        }
        Event::ForeignDllKept => "Чужой XINPUT1_3.dll оставлен без изменений".into(),
        Event::NothingToRemove => "Удалять нечего — файлы мода не найдены".into(),
    }
}

fn event_en(event: &Event) -> String {
    match event {
        Event::DllInstalled => "XINPUT1_3.dll installed".into(),
        Event::DllReplaced => "XINPUT1_3.dll updated".into(),
        Event::ClassicRendererMoved => {
            "ClassicRenderer: xinput1_3.dll kept as ClassicRendererLoader.dll".into()
        }
        Event::ForeignDllBackedUp(name) => format!("Previous xinput1_3.dll backed up as {name}"),
        Event::IniWritten => "DS4Native.ini written (default settings)".into(),
        Event::IniKept => "DS4Native.ini kept (your settings are untouched)".into(),
        Event::PakInstalled => "DualShock 4 diagram installed (DS4NativePlayStation_p.pak)".into(),
        Event::PakUpdated => "DualShock 4 diagram updated (DS4NativePlayStation_p.pak)".into(),
        Event::DllRemoved => "XINPUT1_3.dll removed".into(),
        Event::PakRemoved => "DS4NativePlayStation_p.pak removed".into(),
        Event::IniRemoved => "DS4Native.ini removed".into(),
        Event::LogRemoved => "DS4Native.log removed".into(),
        Event::ClassicRendererRestored => {
            "ClassicRenderer: ClassicRendererLoader.dll restored to xinput1_3.dll".into()
        }
        Event::ForeignDllKept => "Foreign XINPUT1_3.dll left untouched".into(),
        Event::NothingToRemove => "Nothing to remove — mod files not found".into(),
    }
}
