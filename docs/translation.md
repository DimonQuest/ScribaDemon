# Перевод по раскладке

ScribaDemon переводит расшифровку локально: выбранная модель Vosk задаёт язык речи, а раскладка клавиатуры поля ввода — язык, на котором нужен текст. Переводчик запускается отдельным локальным процессом и не обращается к сети. В разделе «Внешние API» перевод можно отдельно переключить на собственный OpenAI-совместимый сервис: тогда переводчику уходит только текст, а при сбое внешнего сервиса исходный текст сохраняется ([подробнее](external-apis.md)).

| Язык модели Vosk | Раскладка поля | Результат при включённом переводе |
|---|---|---|
| русский | русская | исходный текст |
| русский | английская | перевод RU → EN |
| английский | русская | перевод EN → RU |
| английский | английская | исходный текст |

Если перевод выключен, язык речи или раскладка не определены, остаётся исходный текст. Направление показывается в разделе «Перевод» и рядом с результатом диктовки, в том числе в плавающем окне.

## Настройки

В разделе «Перевод» есть переключатель «Перевод по раскладке» и три необязательных пути: исполняемый файл Python, сценарий [worker.py](../tools/translation/worker.py) и папка моделей перевода. Пустое поле означает автоматический поиск. В отладочной сборке проверяются пути репозитория: `work/mt-env`, `work/cache/translation/env`, локальное окружение из `work/cache/giga/env` с пакетами из `work/cache/translation/packages`, а также `tools/translation/worker.py`, `work/mt` и `work/cache/translation`. В обычной установке используются пути рядом с исполняемым файлом: `tools/translation/worker.py` или `worker.py`, `models/translation`, `python/python.exe` или `python.exe`, а Python также ищется в `PATH` (кроме псевдонима из Microsoft Store). Для гарантированной настройки укажите все три пути вручную.

Подготовка моделей описана в [инструкции для переводчика](../tools/translation/README.md). Нужны каталоги `ru-en` и `en-ru` с файлами `pytorch_model.bin`; контрольные суммы проверяет сам обработчик. Перевод по умолчанию включён, но без настроенного переводчика приложение просто сохраняет исходный текст.

## Поведение и ограничения

Раскладка снимается один раз при запуске диктовки у активного поля, а язык речи берётся из имени папки выбранной модели Vosk. Если папка переименована так, что язык не определяется однозначно, перевод не выполняется. Поддерживаются только направления RU ↔ EN. Раздел «Перевод» показывает язык выбранной в профиле модели и раскладку окна приложения; окончательное направление определяется при запуске диктовки по целевому полю.

Только ответ со статусом `translated` заменяет текст. При отсутствии моделей, неверной контрольной сумме, неподдерживаемом направлении, слишком длинном тексте, ошибке или недоступности процесса остаётся исходный текст; причина показывается рядом с результатом. Ответ обработчика ожидается не дольше 90 секунд: при зависании процесс перезапускается, а текст остаётся исходным. При выключенном переводе процесс не запускается. Аудио и текст не сохраняются в журналы, а при ошибке локального переводчика данные не отправляются во внешние сервисы.

Первый перевод загружает модель и занимает секунды, повторный использует тот же процесс и отвечает значительно быстрее. Предварительные замеры на синтетических фразах: холодный запуск около 18–19 с, повтор 0,2–0,3 с, пиковый рабочий набор около 622 МиБ; оба направления сохранили имя, число и отрицание. Процесс переводчика остаётся в памяти до выхода из приложения, смены путей или перезапуска после ошибки: автоматическая выгрузка по таймеру бездействия для него пока не реализована. Проверка с живым полем на двух реальных приложениях, разными раскладками и физической клавиатурой ещё не проводилась.

## English

ScribaDemon translates transcripts locally: the selected Vosk model defines the speech language, and the keyboard layout of the input field defines the language of the output text. The translator runs as a local child process and never uses the network. On the External APIs page translation can be switched separately to your own OpenAI-compatible service: only text is sent, and an external failure keeps the source text ([details](external-apis.md)).

With translation enabled, matching speech and layout languages keep the source text, while RU speech with an EN layout produces English and EN speech with a RU layout produces Russian. Translation disabled, an unknown model language, or an unknown layout keeps the source text. The chosen direction is shown in the Translation section and next to the dictation result, including in the floating panel.

The Translation section toggles layout translation and accepts optional paths to the Python executable, `worker.py`, and the translation models folder. Empty fields use automatic discovery. In a debug build the repository locations are checked: `work/mt-env`, `work/cache/translation/env`, the local environment in `work/cache/giga/env` with the packages from `work/cache/translation/packages`, plus `tools/translation/worker.py`, `work/mt` and `work/cache/translation`. An installed build looks next to the executable: `tools/translation/worker.py` or `worker.py`, `models/translation`, `python/python.exe` or `python.exe`, and searches `PATH` for Python (skipping the Microsoft Store alias). Set all three paths explicitly for a guaranteed setup. Follow the [translator instructions](../tools/translation/README.md) to prepare the `ru-en` and `en-ru` folders with `pytorch_model.bin`; the worker verifies their checksums. Translation is enabled by default, but without a configured translator the app keeps the source text.

The layout is sampled once when dictation starts for the active field, and the speech language comes from the selected Vosk model folder name. Renamed folders with an ambiguous language, or unknown layouts, keep the source text. Only RU ↔ EN directions are supported. The Translation section shows the language of the model selected in the profile and the layout of the app window; the final direction is determined when dictation starts from the target field.

Only a `translated` response replaces the text. Missing models, a checksum mismatch, an unsupported direction, an over-long text, or an unavailable worker keeps the source text and shows the reason. A response is expected within 90 seconds; on timeout the worker is restarted and the source text is kept. When translation is off, the worker is not started. Text and audio are not logged, and a local failure never sends data to a remote service.

The first translation loads the model and takes seconds; later requests reuse the same process and answer faster. Preliminary measurements on synthetic phrases were about 18–19 s cold, 0.2–0.3 s warm, and 622 MiB peak, preserving a name, a number, and negation in both directions. The translator process stays in memory until the app exits, the paths change, or it restarts after an error: automatic idle unloading is not implemented yet. Checks with a live field in two real applications, different layouts, and a physical keyboard have not been performed yet.
