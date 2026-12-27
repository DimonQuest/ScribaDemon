# Локальные адаптеры для сравнения движков

Команды выполняются из корня проекта в PowerShell. Требуются Python 3.12 x64 и Node.js. Для каждого движка создаётся отдельный venv под work/cache. Сеть нужна на этапе подготовки. Флаг -FetchVoskModels загружает две [модели Vosk](https://alphacephei.com/vosk/models) после принятия пользователем решения об их использовании. Сверяем SHA-256 с архивами исходного прогона.

~~~powershell
./tools/engines/setup.ps1 -Engine vosk -FetchVoskModels
node tools/bench/run.mjs work/synthetic/clips.json tools/engines/config.example.json 1
$env:ASR_CLIPS = "work/synthetic"
$env:ASR_MODEL = "work/cache/vosk-model-small-ru-0.22"
./work/cache/venv/Scripts/python.exe -m unittest discover tools/engines
~~~

[Проверочный прогон Vosk](vosk-smoke.json) использует синтетические записи и по одному измерению на режим. На единственной фразе RU доля ошибочных слов составила 8,3% при первом распознавании и 16,7% при повторном. EN распознана без ошибок, но на шуме английская модель выдала лишнее слово в обоих режимах. Смешанная речь пропущена для одноязычных моделей. Такой объём данных не позволяет выбирать движок или оценивать p95.

## Дополнительные движки

Для [проверенного варианта Whisper tiny на CPU](whisper-tiny.md) приведены отдельные команды, контрольные суммы и результаты сравнения с Vosk.

Запустите setup.ps1 отдельно с -Engine whisper и -Engine gigaam. Для второго потребуется Git. Пример конфигурации в [neural.example.json](neural.example.json). До запуска получите проверенные веса с подходящей лицензией отдельно.

- Для [faster-whisper](https://github.com/SYSTRAN/faster-whisper) нужен локальный каталог модели CTranslate2 с файлом tokenizer.json. Пример рассчитан на [small](https://huggingface.co/Systran/faster-whisper-small).
- Для GigaAM положите оригинальный v3_ctc.ckpt в work/cache/gigaam. Используйте только доверенный файл, поскольку [загрузчик](https://github.com/salute-developers/GigaAM/blob/323ca6982c2238f9a7dd728e769dce09e1bcb908/gigaam/__init__.py#L344-L360) применяет torch.load с weights_only=False. Для v3_ctc отдельный токенизатор не требуется. [Результат transcribe](https://github.com/salute-developers/GigaAM/blob/323ca6982c2238f9a7dd728e769dce09e1bcb908/gigaam/model.py#L299-L309) содержит поле text.
- Для GPU установите совместимые с CUDA зависимости и замените cpu на cuda и в device, и в command. CPU у Whisper использует int8, CUDA использует float16. Пик выделенной PyTorch памяти сообщается только для GigaAM CUDA. У Whisper VRAM остаётся неизвестной. RAM измеряется как пиковый рабочий набор процесса Python в Windows.
- Рабочий процесс блокирует запросы urllib и соединения через стандартные сокеты Python. Проверку полной автономности, включая нативные библиотеки, выполняйте отдельно с отключённой сетью.
