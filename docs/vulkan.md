# Проверка Vulkan на AMD и Intel

Предварительный адаптер для Windows x64 работает через локальный [whisper-cli](https://github.com/ggml-org/whisper.cpp/blob/master/examples/cli/cli.cpp), собранный с GGML_VULKAN=ON и без других GPU-бэкендов. Нужна версия с параметром --device, [чтением WAV из стандартного ввода](https://github.com/ggml-org/whisper.cpp/blob/master/examples/common-whisper.cpp) и [сообщением о выбранном бэкенде](https://github.com/ggml-org/whisper.cpp/blob/master/src/whisper.cpp). Передавайте только доверенный исполняемый файл и локальные мультиязычные веса формата GGML. Ввод передаётся по каналу в памяти. Адаптер не загружает модели.

После [подготовки CPU](offline.md) укажите абсолютные пути в переменных WHISPER_CLI и WHISPER_MODEL. Запуск из корня:

~~~powershell
cargo run --manifest-path src-tauri/Cargo.toml -p scriba-speech --example offline -- "$env:ASR_CACHE/venv/Lib/site-packages/vosk" "$env:ASR_CACHE/vosk-model-small-ru-0.22" "$env:ASR_CLIPS/ru.wav" "$env:WHISPER_CLI" "$env:WHISPER_MODEL"
~~~

Без последнего числового параметра используется первый GPU среды Vulkan. Для ручного выбора добавьте индекс устройства после пути модели, например 1. При недоступности CLI, ошибке процесса или отсутствии подтверждения Vulkan с выбранным индексом исходные отсчёты обрабатывает Vosk. Флаги firstVulkan и secondVulkan показывают подтверждение ускорения для каждого прохода. При цифровой тишине оба ложны.

Проверен контракт процесса через тестовый исполняемый файл, включая выход с ошибкой и ложное переключение на CPU. Реальные AMD, Intel и сборка whisper.cpp на них не проверены. Сравнение точности и задержек с теми же весами на CPU остаётся открытым. Каждый проход запускает новый процесс, поэтому второй проход не является измерением прогретой модели. Первый включает открытие резервной модели Vosk. Адаптер доступен через Rust и пример, в выбор микрофона не подключён.
