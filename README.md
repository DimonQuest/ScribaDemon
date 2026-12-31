# ScribaDemon

[Русский](README.ru.md) · [Сайт проекта](https://dimonquest.github.io/ScribaDemon/) · [Release readiness](docs/release-readiness.md) · [Roadmap](ROADMAP.md)

Локальная диктовка для Windows 10 и 11 x64. Текущая сборка позволяет выбрать микрофон, проверить уровень сигнала и распознать речь с локальной моделью Vosk для русского или английского. Мастер первого запуска проверяет микрофон, помогает выбрать язык, модель и перевод, измеряет скорость и память на тестовой записи и рекомендует профиль ([подробнее](docs/onboarding.md)). Текст появляется в окне приложения. При включённом переводе по раскладке расшифровка переводится локальной моделью OPUS-MT или, если выбран внешний API, настроенным внешним сервисом ([подготовка перевода](docs/translation.md), [внешние API](docs/external-apis.md)). Отключаемые голосовые команды на русском и английском управляют пунктуацией, строками, абзацами, удалением слова и отменой записи ([голосовые команды](docs/voice-commands.md)). Для распознавания, перевода и улучшения текста каждую операцию можно независимо переключить на собственный OpenAI-совместимый сервис, LM Studio или Ollama; ключ хранится в защищённом хранилище Windows ([внешние API](docs/external-apis.md)). Установщик NSIS, Portable-сборка и отключаемая проверка обновлений через GitHub Releases описаны в [руководстве по установке и обновлениям](docs/updates.md). Рабочие сборки и сравнение моделей описаны в [дорожной карте](ROADMAP.md).

## Статус

Версия **1.1.0**: [GitHub Releases](https://github.com/DimonQuest/ScribaDemon/releases). Установщик и Portable компактные (внутри движок Vosk); модели распознавания скачиваются при первом запуске — мастер предлагает кнопку «Скачать модель» (русская ≈44 МБ, английская ≈39 МБ). Профиль Balanced (GigaAM v3 CTC, только русский) устанавливается кнопкой «Скачать и установить» в «Моделях»: ≈670 МБ (модель, самодостаточное Python-окружение и воркер), с прогрессом и отменой. Модели перевода устанавливаются отдельно. Аппаратные и ручные сценарии из [отчёта о готовности](docs/release-readiness.md) на разных машинах пока не выполнены — отчёт остаётся открытым.

Поддерживаются два профиля: **Lite** на компактных моделях Vosk/CPU и **Balanced** на GigaAM v3 CTC для русского языка (локальный Python-воркер, около 1,5 ГБ RAM, без потокового предпросмотра). Quality недоступен. Ускорение CUDA и Vulkan реализовано на уровне стендовых адаптеров и в приложение пока не подключено. Код распространяется по лицензии [GPL-3.0-only](LICENSE).

## Сборка

Установите Node.js 24, Rust с инструментами сборки C++ для Windows, Windows SDK и WebView2. Из корня проекта выполните команды ниже. Подготовка моделей и библиотек описана в [руководстве по микрофону](docs/microphone.md).

```powershell
npm ci
npm run tauri -- build --debug --no-bundle -- --locked
```

Исполняемый файл находится в `src-tauri/target/debug/scribademon.exe`. В отладочной сборке приложение находит модели Vosk, подготовленные по [инструкции для стенда](tools/engines/README.md).

## Проверка

```powershell
npm run build
node --test "tests/*.test.mjs" "tools/bench/*.test.mjs"
$env:TEMP = "$PWD\.tmp"; $env:TMP = "$PWD\.tmp"
$env:CARGO_PROFILE_DEV_DEBUG = '0'; $env:CARGO_INCREMENTAL = '0'
cargo test --manifest-path src-tauri/Cargo.toml --workspace --locked --all-targets
```

## Участие и материалы проекта

- [Как участвовать](CONTRIBUTING.md)
- [Кодекс поведения](CODE_OF_CONDUCT.md)
- [Сообщение об уязвимостях](SECURITY.md)
- [Приватность](PRIVACY.md)
- [История изменений](CHANGELOG.md)
- [Дорожная карта](ROADMAP.md)
- [Лицензия GPL-3.0-only](LICENSE)
- [Отчёт о готовности к выпуску](docs/release-readiness.md)

## English

ScribaDemon is a local dictation app for Windows 10 and 11 x64. The current build lets you select a microphone, check its input level, and transcribe speech with a local Russian or English Vosk model. The first-run wizard checks the microphone, helps choose the language, model and translation, measures speed and memory on a test recording and recommends a profile ([details](docs/onboarding.md)). The transcript appears in the application window. With layout translation enabled, the transcript is translated by the local OPUS-MT model or, when an external API is selected, by the configured external service ([translation setup](docs/translation.md), [external APIs](docs/external-apis.md)). Configurable Russian and English voice commands control punctuation, lines, paragraphs, word deletion and cancellation ([voice commands](docs/voice-commands.md)). Speech recognition, translation and text enhancement can each be switched independently to an OpenAI-compatible service, LM Studio or Ollama; the key is kept in Windows protected storage ([external APIs](docs/external-apis.md)). The NSIS installer, Portable build and opt-out GitHub Releases update checks are described in the [installer and updates guide](docs/updates.md). See the [roadmap](ROADMAP.md) for implementation and benchmark status.

### Status

Version **1.1.0**: [GitHub Releases](https://github.com/DimonQuest/ScribaDemon/releases). The installer and Portable are small (the Vosk engine is inside); speech models are downloaded during the first run — the wizard offers a Download model button (Russian ≈44 MB, English ≈39 MB). The Balanced profile (GigaAM v3 CTC, Russian only) is installed with the Download and install button on the Models page: ≈670 MB (model, self-contained Python environment and worker) with progress and cancel. Translation models are installed separately. The hardware and manual scenarios listed in the [release-readiness report](docs/release-readiness.md) have not been performed across machines yet — the report remains open.

Two profiles are supported: **Lite** with compact Vosk models on CPU and **Balanced** with GigaAM v3 CTC for Russian (a local Python worker, about 1.5 GB RAM, no streaming preview). Quality is unavailable. CUDA and Vulkan acceleration exist as benchmark adapters and are not connected to the application yet. The code is licensed under [GPL-3.0-only](LICENSE).

### Build

Install Node.js 24, Rust with the Windows C++ build tools, the Windows SDK, and WebView2. Run the commands above from the project root. Find the executable at `src-tauri/target/debug/scribademon.exe` and follow the [microphone setup instructions](docs/microphone.md) to prepare the models and runtime.

### Checks

See the PowerShell block above; it runs the UI build, Node tests and the locked Rust workspace tests.

### Contributing and project files

- [Contributing](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Security policy](SECURITY.md)
- [Privacy](PRIVACY.md)
- [Changelog](CHANGELOG.md)
- [Roadmap](ROADMAP.md)
- [GPL-3.0-only license](LICENSE)
- [Release-readiness report](docs/release-readiness.md)
