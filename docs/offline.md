# Локальная расшифровка на CPU

Vosk 0.3.45 — предварительный вариант для проверки, выбор движков ещё открыт. Для проверки используйте доверенную установку движка из [инструкции стенда](../tools/engines/README.md) и модели vosk-model-small-ru-0.22 и vosk-model-small-en-us-0.15. Скрипт установки требует сети только для начальной подготовки. Для самой расшифровки достаточно четырёх DLL из папки vosk, модели нужного языка и скомпилированного приложения. Python при распознавании не запускается.

Из корня проекта в PowerShell после подготовки моделей и [синтетического набора](../tools/bench/README.md):

~~~powershell
$env:ASR_CLIPS = (Resolve-Path work/synthetic).Path
$env:ASR_CACHE = (Resolve-Path work/cache).Path
cargo test --manifest-path src-tauri/Cargo.toml -p scriba-speech
cargo test --manifest-path src-tauri/Cargo.toml -p scriba-speech -- --ignored
cargo run --manifest-path src-tauri/Cargo.toml -p scriba-speech --example offline -- "$env:ASR_CACHE/venv/Lib/site-packages/vosk" "$env:ASR_CACHE/vosk-model-small-ru-0.22" "$env:ASR_CLIPS/ru.wav"
~~~

Пример выводит текст в консоль и время двух проходов в миллисекундах. Используйте тестовое аудио без личных данных. При первом проходе измерение включает загрузку модели. Смена языка требует смены модели. Тишина должна возвращать пустую строку. Адаптер не загружает файлы и не обращается к внешним API при ошибке.

Координатор диктовки открывает Vosk в выделенном рабочем потоке и передаёт сеанс в SpeechEngine::transcribe как монофонический PCM16 с частотой 16 кГц. Модель переиспользуется между сеансами. Вызовы блокирующие. Каталог библиотек должен задавать доверенный установщик приложения, отдельно от каталога моделей. Нельзя брать путь к библиотекам из интерфейса пользователя. Контракт нативных вызовов описан в [vosk_api.h](https://github.com/alphacep/vosk-api/blob/master/src/vosk_api.h).
