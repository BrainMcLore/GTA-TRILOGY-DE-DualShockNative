# GTA3DE DualShock Native

[English](README.md) | **Русский**

Нативная поддержка **DualShock 4 / DualSense** и **подсказки кнопок PlayStation** для **GTA III – The Definitive
Edition** (`LibertyCity.exe` **1.112.48699928**). Написано на **Rust**. Без ASI Loader, CLEO, DS4Windows, ViGEm и
инжектора: только прокси `XINPUT1_3.dll`, необязательный INI и небольшой `.pak` со схемой контроллера.

## Возможности

- **Контроллер PlayStation с самого запуска игры**: фоновый HID-поток открывает DualShock 4 / DualSense и отдаёт
  его игре как XInput-геймпад в выбранном слоте (стики, курки, кнопки, D-pad, Share/Options, L3/R3, вибрация).
- **Настоящие Xbox-контроллеры продолжают работать**: все вызовы XInput, которые не обслуживает виртуальный
  геймпад Sony, перенаправляются в `%SystemRoot%\System32\XInput1_3.dll`.
- **Подсказки PlayStation везде**: DLL патчит таблицу типов контроллера и все три места, где XInput-слой
  сбрасывает её в `0`, поэтому игра создаёт и сохраняет родной набор глифов `ButtonsPS4`. Легенда карты,
  подсказки в углах (`L1`/`R1`), «Назад» и обучающие тексты показывают символы PlayStation.
- **Схема DualShock 4**: `DS4NativePlayStation_p.pak` заменяет схемы Xbox One / Xbox Series / общую в
  **Настройки → Управление** и **Изменить раскладку управления** на родную схему DualShock 4 из игры
  (mip-уровни 512–32 пересобраны из базового mip DualShock 4, поэтому картинка остаётся чёткой). Подписи
  вокруг схемы на ПК рисует общий виджет `ControllerUI_Base`, поэтому pak также переставляет его слоты подписей
  на позиции DualShock 4 — теперь каждая подсказка стоит на своей линии-выноске (L2/L1/D-pad/стики, Cross/
  Circle/Square/Triangle, L3/R3), а не на старых Xbox-позициях.
- **Настраивается**: `DS4Native.ini` — включение, слот XInput, мёртвая зона, приоритет геймпада, подсказки
  PlayStation, перестановка Cross/Circle, вибрация.
- **Безопасно на других сборках**: патчи в памяти применяются только если процесс — `LibertyCity.exe` и байты в
  патчимых местах совпадают с ожидаемыми; иначе мод остаётся пассивным и только перенаправляет XInput.
- **Открытый исходный код** (MIT): Rust-crate, unit-тесты и воспроизводимый скрипт сборки pak.

## Скачивание и установка

Скачайте `GTA3DE-DualShockNative-v1.0.1-win64.zip` на странице [Releases](../../releases) (или возьмите файлы из
`dist/`) и скопируйте:

| Файл | Куда |
|---|---|
| `XINPUT1_3.dll` | `...\GTA III - The Definitive Edition\Gameface\Binaries\Win64\` (рядом с `LibertyCity.exe`) |
| `DS4Native.ini` | в ту же папку, что и `XINPUT1_3.dll` (необязательно; без файла используются значения по умолчанию) |
| `DS4NativePlayStation_p.pak` | `...\GTA III - The Definitive Edition\Gameface\Content\Paks\~mods\` (создайте `~mods`, если её нет) |

Запускайте игру как обычно. Лог пишется в `DS4Native.log` рядом с `LibertyCity.exe`:

```text
PS prompts: controller type setter patched
PS prompts: XInput controller type writer A patched
PS prompts: XInput controller type writer B patched
opened Wireless Controller (054c:09cc) as DualShock 4
```

> Не запускайте DS4Windows или эмулятор Xbox на ViGEm с тем же контроллером одновременно — игра увидит два
> геймпада. ReShade (`dxgi.dll`) рядом с этим прокси работает нормально. Для удаления удалите `XINPUT1_3.dll`,
> `DS4Native.ini`, `DS4Native.log` и `DS4NativePlayStation_p.pak`.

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

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked        # -> target\release\XINPUT1_3.dll
```

Пересборка pak с подсказками (необязательно; нужны Python 3.10+, Pillow, numpy и `repak.exe`):

```powershell
python tools/build_ps_prompt_pak.py `
  --paks "C:\Games\GTA - The Trilogy - DE\GTA III - The Definitive Edition\Gameface\Content\Paks" `
  --repak path\to\repak.exe `
  --out dist\DS4NativePlayStation_p.pak
```

### Структура проекта

| Путь | Назначение |
|---|---|
| `src/lib.rs` | Экспорты прокси XInput, патчи подсказок GTA III, перенаправление в системный XInput |
| `src/pad.rs` | HID-поток, разбор отчётов DualShock 4 / DualSense, вибрация |
| `src/config.rs` | Парсер `DS4Native.ini` |
| `XINPUT1_3.def` | Таблица экспортов с нужными ординалами (`@2`, `@3`, `@100`…) |
| `tools/build_ps_prompt_pak.py` | Воспроизводимая сборка `DS4NativePlayStation_p.pak` |
| `DS4Native.ini` | Пример конфигурации |

## Как это работает

- **Ввод**: `LibertyCity.exe` импортирует `XInputGetState` (ординал 2) и `XInputSetState` (ординал 3) из
  `XINPUT1_3.dll`. Windows загружает этот прокси из папки игры вместо системной библиотеки. Прокси читает
  HID-отчёты Sony (DualShock 4 USB `0x01` и Bluetooth `0x11`; DualSense USB `0x01` и Bluetooth `0x31`),
  преобразует их в состояние/вибрацию XInput, а остальное перенаправляет в системный XInput. При первом вызове
  он ждёт завершения первой попытки открытия HID-потока, чтобы игра видела геймпад подключённым с запуска, а не
  только после переподключения.
- **Подсказки**: в GTA III 1.0.112.48699928 таблица типов контроллера на 4 игроков находится по RVA
  `0x04d63290` (`20` = Xbox 360, `16` = PS4). Сеттер по RVA `0x00bf48b0` и два записи XInput-опроса по
  `0x00bf5fcd` и `0x00bf65cf` перезаписывают её в `0`; все три патчатся в памяти (со сверкой ожидаемых байтов),
  поэтому таблица остаётся `16` и игра создаёт глифы `ButtonsPS4`. Файлы игры на диске для подсказок не меняются.
- **Pak со схемой**: экран управления на ПК использует общую/Xbox-текстуру и виджет `ControllerUI_Base` из
  pakchunk1. Мод-pak заменяет эту текстуру на родную схему DualShock 4 (с пересобранными mip-уровнями),
  переставляет якоря 16 подписей-выносок в `ControllerUI_Base.uexp` на позиции DualShock 4 (размер файла и
  байткод не меняются; слотов Share/Options на ПК нет, как и в оригинале) и заменяет раскладки
  `ControllerUI` для Xbox One / Xbox Series на раскладку DualShock 4. Так как `.uexp` в мод-pak должен
  совпадать по размеру с сериализованным экспортом, сборщик отрезает 4-байтовый концевой тег пакета.

## Благодарности и лицензия

- Код, скрипты и документация: **MIT** — см. [LICENSE](LICENSE).
- Сторонние компоненты и примечания об ассетах игры: см. [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- Проект не связан с Rockstar Games и Take-Two Interactive и не одобрен ими.
