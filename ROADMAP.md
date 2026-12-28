# Дорожная карта ScribaDemon

[Техническое задание](docs/requirements.md) · [Архитектура](docs/architecture.md) · [Испытания](docs/testing.md)

В локальной ветке `integration` собирается приложение Windows. Первый запуск, сохранение настроек, локальное распознавание Vosk на CPU и перевод RU ↔ EN по раскладке поля подключены к приложению. Измерения на синтетических записях дают предварительное сравнение [Vosk](tools/engines/vosk-smoke.json), [GigaAM](tools/engines/gigaam.md) и Whisper ([CPU](tools/engines/whisper-tiny.md), [RTX 3060](tools/engines/whisper-cuda.md)). Для оценки точности нужны записи живой речи. CUDA работает на испытательном стенде. Проверка Vulkan на AMD и Intel, диктовка с физического микрофона, перевод на живом поле и сквозные испытания в других приложениях ещё впереди.

Версия 1.0.0 подготовлена как **кандидат на выпуск**: автоматические проверки пройдены, материалы открытого проекта добавлены. Аппаратные и ручные сценарии, цели по задержкам, простоя и памяти не подтверждены — см. [отчёт о готовности](docs/release-readiness.md).

| Этап | Результат и условие перехода |
|---|---|
| 0 | Согласовать спецификацию, проверить лицензии и сравнить модели на одних записях. Выбрать кандидатов по точности, скорости и памяти |
| 1 | Локально распознать RU и EN на CPU и GPU, подтвердить работу без сети |
| 2 | Запустить запись с микрофона горячей клавишей и вставить результат в активное поле. Проверить отмену и отказ вставки |
| 3 | Показать предпросмотр у курсора, проверить задержку, масштабирование и звуки |
| 4 | Реализовать независимые черновики, историю, восстановление и инкогнито. Проверить переход между приложениями |
| 5 | Проверить перевод RU ↔ EN по раскладке и отключение перевода |
| 6 | Добавить режимы оформления, словарь и голосовые команды. Проверить сохранность смысла |
| 7 | Завершить мастер запуска, настройки, менеджер моделей, диагностику и пользовательские API |
| 8 | Пройти проверки качества, производительности, приватности и устойчивости на целевом оборудовании |
| 9 | Проверить установщик и Portable, подготовить документацию и материалы GitHub |
| 10 | После отдельного решения о публикации открыть репозиторий и выпустить 1.0 |
| 11 | Добавить транскрибацию файлов, экспорт субтитров и перевод выделенного текста |

## Статус кандидата 1.0.0

- Этапы 0–7 реализованы в локальной ветке; их автоматические проверки перечислены в [отчёте о готовности](docs/release-readiness.md).
- Этап 8 (качество, производительность, приватность и устойчивость на целевом оборудовании) **не завершён**: Windows 10, CPU без дискретной графики, AMD, Intel, физический микрофон и замеры задержек/простоя не проверены. Поддерживается только профиль Lite; Balanced и Quality недоступны, ускорение CUDA/Vulkan не подключено к приложению.
- Этап 9: материалы GitHub, лицензия, документация и шаблоны подготовлены; установщик на чистых машинах Windows 10/11 не проверялся.
- Этап 10 (открыть репозиторий и выпустить 1.0) требует отдельного решения владельца и **не выполнен**.

## English summary

ScribaDemon is being built as a Windows dictation app in the local `integration` branch. First-run setup, persisted settings, local Vosk recognition on CPU and RU ↔ EN layout-based translation are wired into the app. Synthetic recordings provide preliminary engine comparisons for Vosk, GigaAM and Whisper; CUDA was measured on a test bench, while Vulkan on AMD/Intel, physical-microphone dictation, translation in a live field and end-to-end tests in other applications are still pending.

Version 1.0.0 is prepared as a **release candidate**: automated checks pass and the open-source materials are in place. Hardware/manual scenarios and latency, idle and memory targets are not yet verified — see the [release-readiness report](docs/release-readiness.md).

Stages 0–7 are implemented locally and their automated checks are listed in the release-readiness report. Stage 8 (quality, performance, privacy and resilience on target hardware) is **not complete**: Windows 10, CPU-only, AMD and Intel systems, a physical microphone, and latency/idle measurements have not been tested. Only the Lite profile is supported; Balanced and Quality are unavailable, and CUDA/Vulkan acceleration is not connected to the app. Stage 9: GitHub materials, licence, documentation and templates are prepared; the installer has not been tested on clean Windows 10/11 machines. Stage 10 (publishing the repository and shipping 1.0) requires a separate owner decision and is **not done**. Stage 11 covers future work: file transcription, subtitle export and translating selected text.
