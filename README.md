# ScribaDemon

Локальная диктовка для Windows 10 и 11 x64. Текущая сборка позволяет выбрать микрофон, проверить уровень сигнала и распознать речь с локальной моделью Vosk для русского или английского. Текст появляется в окне приложения. При включённом переводе по раскладке расшифровка переводится локальной моделью OPUS-MT ([подготовка перевода](docs/translation.md)). Отключаемые голосовые команды на русском и английском управляют пунктуацией, строками, абзацами, удалением слова и отменой записи ([голосовые команды](docs/voice-commands.md)). Для распознавания, перевода и улучшения текста каждую операцию можно независимо переключить на собственный OpenAI-совместимый сервис, LM Studio или Ollama; ключ хранится в защищённом хранилище Windows ([внешние API](docs/external-apis.md)). Рабочие сборки и сравнение моделей описаны в [дорожной карте](ROADMAP.md).

Установите Node.js 24, Rust с инструментами сборки C++ для Windows, Windows SDK и WebView2. Из корня проекта выполните команды ниже. Подготовка моделей и библиотек описана в [руководстве по микрофону](docs/microphone.md).

```powershell
npm ci
npm run tauri -- build --debug --no-bundle -- --locked
```

Исполняемый файл находится в `src-tauri/target/debug/scribademon.exe`. В отладочной сборке приложение находит модели Vosk, подготовленные по [инструкции для стенда](tools/engines/README.md).

## English

ScribaDemon is a local dictation app for Windows 10 and 11 x64. The current build lets you select a microphone, check its input level, and transcribe speech with a local Russian or English Vosk model. The transcript appears in the application window. With layout translation enabled, a local OPUS-MT model translates the transcript ([translation setup](docs/translation.md)). Configurable Russian and English voice commands control punctuation, lines, paragraphs, word deletion and cancellation ([voice commands](docs/voice-commands.md)). Speech recognition, translation and text enhancement can each be switched independently to an OpenAI-compatible service, LM Studio or Ollama; the key is kept in Windows protected storage ([external APIs](docs/external-apis.md)). See the [roadmap](ROADMAP.md) for implementation and benchmark status.

Install Node.js 24, Rust with the Windows C++ build tools, the Windows SDK, and WebView2. Run the commands above from the project root. Find the executable at `src-tauri/target/debug/scribademon.exe` and follow the [microphone setup instructions](docs/microphone.md) to prepare the models and runtime.
