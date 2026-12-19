# GTA Trilogy DE DualShock Native

[English](README.md) | **Русский**

Нативная поддержка **DualShock 4 / DualSense** и **подсказки кнопок PlayStation** для **GTA III**,
**GTA Vice City** и **GTA San Andreas – The Definitive Edition** (все `1.0.112.48699928` / `1.112.48699928`).
Написано на **Rust**: прокси `XINPUT1_3.dll`, один общий `.pak` со схемой контроллера и отдельный графический
**автоустановщик**, в котором каждую игру можно установить или удалить отдельно. Без ASI Loader, CLEO,
DS4Windows, ViGEm и инжектора.

## Возможности

- **Автоустановщик (`DualShockNativeSetup.exe`)**: тёмный интерфейс на Rust/egui (RU/EN), который сам находит
  GTA III, Vice City и San Andreas (реестр, Steam, Epic, стандартные папки), показывает статус каждой игры и
  устанавливает/удаляет каждую игру **отдельно** или все найденные сразу. DLL, INI и pak встроены в exe
  установщика, поэтому достаточно одного файла. Установщик не трогает запущенную игру, сохраняет ваш
  `DS4Native.ini` при переустановке, сам обрабатывает ClassicRenderer в Vice City и восстанавливает его при
  удалении.
- **Контроллер PlayStation с самого запуска игры** во всех трёх играх: фоновый HID-поток открывает
  DualShock 4 / DualSense и отдаёт его игре как XInput-геймпад в выбранном слоте (стики, курки, кнопки,
  D-pad, Share/Options, L3/R3, вибрация).
- **Настоящие Xbox-контроллеры продолжают работать**: все вызовы XInput, которые не обслуживает виртуальный
  геймпад Sony, перенаправляются в `%SystemRoot%\System32\XInput1_3.dll`.
- **Подсказки PlayStation везде**: DLL патчит таблицу типов контроллера каждой игры и все три места, где
  XInput-слой сбрасывает её в `0`, поэтому игра создаёт и сохраняет родной набор глифов PlayStation. Подсказки
  в углах, «Назад», обучающие тексты, легенда карты и списки управления показывают символы PlayStation.
- **Схема DualShock 4**: один общий `DS4NativePlayStation_p.pak` работает во всех трёх играх (общие
  UI-ресурсы контроллера в их `pakchunk1` побайтово совпадают). Он заменяет схемы Xbox One / Xbox Series / общую
  на родную схему DualShock 4 из игры (mip-уровни 512–32 пересобраны из базового mip DualShock 4, поэтому
  картинка остаётся чёткой) и переставляет подписи-выноски на ПК так, чтобы каждая подсказка стояла на своей
  линии (L2/L1/D-pad/стики, Cross/Circle/Square/Triangle, L3/R3).
- **Совместимость с ClassicRenderer в Vice City**: если рядом с `ViceCity.exe` уже есть его собственный
  `xinput1_3.dll`, установщик (или вы вручную) переименует его в `ClassicRendererLoader.dll` — наш прокси
  загрузит его при старте процесса, и ClassicRenderer продолжит работать. В San Andreas мод работает вместе с
  Ultimate ASI Loader (`version.dll`) / `SkyGfxDE.asi`; в GTA III — вместе с ReShade (`dxgi.dll`).
- **Настраивается**: `DS4Native.ini` — включение, слот XInput, мёртвая зона, приоритет геймпада, подсказки
  PlayStation, перестановка Cross/Circle, вибрация.
- **Безопасно на других сборках**: патчи в памяти применяются только если процесс — поддерживаемая игра и байты
  во всех патчимых местах совпадают с ожидаемыми; иначе мод остаётся пассивным и только перенаправляет XInput.
- **Открытый исходный код** (MIT): Rust-workspace (прокси DLL + установщик), unit-тесты и воспроизводимый скрипт
  сборки pak.

## Скачивание и установка

Скачайте `DualShockNativeSetup.exe` (или `GTA-Trilogy-DE-DualShockNative-v1.2.0-win64.zip`) на странице
[Releases](../../releases).

### Автоустановщик (рекомендуется)

Запустите `DualShockNativeSetup.exe` и нажмите **«Установить»** на карточке нужной игры (или **«Установить во
все найденные»**):

- на каждой карточке видно, найдена ли игра и установлен ли мод;
- **«Установить» / «Переустановить»** и **«Удалить»** работают для каждой игры отдельно;
- **«Обзор…»** позволяет указать папку игры вручную (подойдёт папка игры, папка `Win64` и даже корень
  трилогии);
- установщик содержит внутри `XINPUT1_3.dll`, `DS4Native.ini` и `DS4NativePlayStation_p.pak` и копирует их в
  выбранную игру (при необходимости создаёт `Gameface\Content\Paks\~mods`);
- перед установкой/удалением проверяется, не запущена ли игра (если запущена — установщик предупредит);
- при переустановке существующий `DS4Native.ini` сохраняется.

| Игра (`exe`) | Что делает установщик |
|---|---|
| GTA III (`LibertyCity.exe`) | `XINPUT1_3.dll`, `DS4Native.ini`, `DS4NativePlayStation_p.pak` |
| Vice City (`ViceCity.exe`) | Если найден чужой `xinput1_3.dll` (загрузчик ClassicRenderer), он переименовывается в `ClassicRendererLoader.dll`, затем ставятся файлы мода. Удаление убирает мод, возвращает `ClassicRendererLoader.dll` на место `xinput1_3.dll` и не трогает другие моды/ClassicRenderer. |
| San Andreas (`SanAndreas.exe`) | `XINPUT1_3.dll`, `DS4Native.ini`, `DS4NativePlayStation_p.pak` (работает с Ultimate ASI Loader `version.dll` / `SkyGfxDE.asi`) |

### Ручная установка

Те же три файла отдельно приложены к релизу, их можно скопировать вручную в любую из трёх игр:

| Файл | Куда |
|---|---|
| `XINPUT1_3.dll` | `...\<Игра> - The Definitive Edition\Gameface\Binaries\Win64\` (рядом с `.exe` игры) |
| `DS4Native.ini` | в ту же папку, что и `XINPUT1_3.dll` (необязательно; без файла используются значения по умолчанию) |
| `DS4NativePlayStation_p.pak` | `...\<Игра> - The Definitive Edition\Gameface\Content\Paks\~mods\` (создайте `~mods`, если её нет) |

> **Vice City с ClassicRenderer (вручную):** переименуйте существующий `xinput1_3.dll` рядом с `ViceCity.exe` в
> `ClassicRendererLoader.dll`, затем скопируйте туда наш `XINPUT1_3.dll`. При старте прокси загружает
> `ClassicRendererLoader.dll`, если он есть. Для ручного удаления удалите `XINPUT1_3.dll`, `DS4Native.ini`,
> `DS4Native.log` и `DS4NativePlayStation_p.pak`, затем переименуйте `ClassicRendererLoader.dll` обратно в
> `xinput1_3.dll`.
>
> Не запускайте DS4Windows или эмулятор Xbox на ViGEm с тем же контроллером одновременно — игра увидит два
> геймпада. ReShade (`dxgi.dll`), SkyGfxDE / Ultimate ASI Loader (`version.dll`) и ClassicRenderer с этим
> прокси не конфликтуют.

Запускайте игру как обычно. В логе рядом с `.exe` видно, какая игра определена:

```text
PS prompts: host ViceCity.exe; controller type table at 0x7ff6e1556290 starts as [20, 20, 20, 20]
PS prompts: controller type setter patched
PS prompts: XInput controller type writer A patched
PS prompts: XInput controller type writer B patched
opened Wireless Controller (054c:09cc) as DualShock 4
```

В Vice City с ClassicRenderer в логе также будет строка `companion ClassicRendererLoader.dll loaded`.

## Настройка (`DS4Native.ini`)

```ini
[General]
Enabled=true            ; включить мост DualShock/DualSense -> XInput
Slot=0                  ; слот XInput для игры (0-3)
Deadzone=0.12           ; мёртвая зона стиков (0.0 - 0.6)
PreferDualShock=true    ; предпочитать геймпад Sony настоящему XInput-геймпаду в том же слоте
PlayStationPrompts=true ; переключить глифы и подсказки на PlayStation (нужен .pak)
SwapFaceButtons=false   ; поменять местами Cross/Circle (A/B)
Rumble=true             ; вибрация
```

## Сборка из исходников

Нужны Windows 10/11 x64, [Rust 1.99.1](https://rustup.rs/) (закреплён в `rust-toolchain.toml`),
Visual Studio 2022 Build Tools с компонентом **Desktop development with C++** и Windows SDK.

Репозиторий — Cargo-workspace: корневой пакет собирает `XINPUT1_3.dll`, пакет `installer/` — графический
`DualShockNativeSetup.exe` (eframe/egui).

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked

# 1) прокси DLL -> target\release\XINPUT1_3.dll (скопируйте в dist\)
cargo build --release --locked -p dualshock-native

# 2) пересборка pak в dist\ (необязательно; нужны pakchunk1 игры, Pillow, numpy, repak)
python tools/build_ps_prompt_pak.py `
  --paks "C:\Games\GTA - The Trilogy - DE\GTA III - The Definitive Edition\Gameface\Content\Paks" `
  --repak path\to\repak.exe `
  --out dist\DS4NativePlayStation_p.pak

# 3) установщик -> target\release\DualShockNativeSetup.exe
#    (встраивает XINPUT1_3.dll, DS4Native.ini и DS4NativePlayStation_p.pak из dist\;
#     DUALSHOCK_PAYLOAD_DIR задаёт другую папку, DUALSHOCK_REQUIRE_PAYLOAD=1 — ошибка, если файлов нет)
cargo build --release --locked -p dualshock-native-installer
```

Либо запустите `tools/build_release.ps1` — он собирает DLL и установщик, готовит `dist\` и zip с контрольными
суммами (pak должен уже лежать в `dist\`, либо передайте `-BuildPak` с `-Repak` и `-Paks`).

Скрипт сборки установщика читает `XINPUT1_3.dll`, `DS4Native.ini` и `DS4NativePlayStation_p.pak` из `dist\`
(или `DUALSHOCK_PAYLOAD_DIR`) и встраивает их в setup-exe; без этих файлов dev-сборка всё равно компилируется
с пустыми заглушками и предупреждением.

### Структура проекта

| Путь | Назначение |
|---|---|
| `src/lib.rs` | Экспорты прокси XInput, общий загрузчик компаньона, патчи подсказок GTA III / Vice City / San Andreas, перенаправление в системный XInput |
| `src/pad.rs` | HID-поток, разбор отчётов DualShock 4 / DualSense, вибрация |
| `src/config.rs` | Парсер `DS4Native.ini` |
| `installer/src/app.rs` | Интерфейс установщика на egui (карточки игр, установка/удаление, журнал, RU/EN) |
| `installer/src/core.rs` | Логика установки/удаления/статусов, обработка ClassicRenderer, автопоиск в реестре/Steam/Epic |
| `installer/src/i18n.rs` | Русские и английские строки интерфейса |
| `installer/src/main.rs` | Точка входа установщика, шрифты, стиль, иконка окна |
| `XINPUT1_3.def` | Таблица экспортов с нужными ординалами (`@2`, `@3`, `@100`…) |
| `tools/build_ps_prompt_pak.py` | Воспроизводимая сборка `DS4NativePlayStation_p.pak` |
| `tools/build_release.ps1` | Релизный скрипт: DLL + установщик + zip + `SHA256SUMS.txt` |
| `DS4Native.ini` | Пример конфигурации |

## Как это работает

- **Ввод**: каждая игра импортирует `XInputGetState` (ординал 2) и `XInputSetState` (ординал 3) из
  `XINPUT1_3.dll`. Windows загружает этот прокси из папки игры вместо системной библиотеки. Прокси читает
  HID-отчёты Sony (DualShock 4 USB `0x01` и Bluetooth `0x11`; DualSense USB `0x01` и Bluetooth `0x31`),
  преобразует их в состояние/вибрацию XInput, а остальное перенаправляет в системный XInput. При первом вызове
  он ждёт завершения первой попытки открытия HID-потока, чтобы игра видела геймпад подключённым с запуска, а не
  только после переподключения.
- **Подсказки**: таблица типов контроллера на 4 игроков хранит `20` = Xbox 360 и `16` = PS4. Сеттер и две
  записи XInput-опроса перезаписывают её в `0`; все три патчатся в памяти (со сверкой ожидаемых байтов), поэтому
  таблица остаётся `16` и игра создаёт глифы `ButtonsPS4`. Файлы игры на диске для подсказок не меняются.
  Код во всех трёх играх одинаковый, различаются только адреса:

  | Игра (`exe`) | RVA таблицы | RVA сеттера (патч на +6) | RVA записей XInput A / B |
  |---|---|---|---|
  | GTA III (`LibertyCity.exe`) | `0x04d63290` | `0x00bf48b0` | `0x00bf5fcd` / `0x00bf65cf` |
  | Vice City (`ViceCity.exe`) | `0x04de6290` | `0x00bf9400` | `0x00bfab1d` / `0x00bfb11f` |
  | San Andreas (`SanAndreas.exe`) | `0x05025290` | `0x00c15cf0` | `0x00c1740d` / `0x00c17a0f` |

- **Загрузчик компаньона**: `DllMain` загружает `ClassicRendererLoader.dll` рядом с прокси, если этот файл есть
  (переименованный оригинальный `xinput1_3.dll` от ClassicRenderer для Vice City), чтобы ClassicRenderer
  инициализировался как обычно.
- **Pak со схемой**: экран управления на ПК использует общую/Xbox-текстуру и виджет `ControllerUI_Base` из
  pakchunk1. Мод-pak заменяет эту текстуру на родную схему DualShock 4 (с пересобранными mip-уровнями),
  переставляет якоря 16 подписей-выносок в `ControllerUI_Base.uexp` на позиции DualShock 4 (размер файла и
  байткод не меняются; слотов Share/Options на ПК нет, как и в оригинале) и заменяет раскладки
  `ControllerUI` для Xbox One / Xbox Series на раскладку DualShock 4. Так как `.uexp` в мод-pak должен
  совпадать по размеру с сериализованным экспортом, сборщик отрезает 4-байтовый концевой тег пакета.
- **Автопоиск**: установщик сканирует записи об удалении программ в реестре Windows, библиотеки Steam,
  манифесты Epic Games и стандартные папки установки, затем проверяет каждую папку наличием
  `Gameface\Binaries\Win64\<exe>`. Сеть не используется.

## Благодарности и лицензия

- Код, скрипты и документация: **MIT** — см. [LICENSE](LICENSE).
- Сторонние компоненты и примечания об ассетах игры: см. [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- Проект не связан с Rockstar Games и Take-Two Interactive и не одобрен ими.
