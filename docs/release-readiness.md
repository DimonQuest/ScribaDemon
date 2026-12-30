# Готовность ScribaDemon 1.0.0 к выпуску

**Отчёт о финальной проверке (GitHub #31), дополнен после ревью интеграционной ветки.** Дата проверки: 2026-12-28. Исходная ветка: `ticket-31-final-check` (поверх `integration` `a9835db`); исправления ревью выполнены в ветке `review-fixes` (база `integration` `b21ff15`). Это внутренний отчёт без открытия репозитория, тегов и релизов.

> **Обновление 2026-12-30, перед выпуском 1.0.0.** С момента отчёта добавлены профиль Balanced (GigaAM v3 CTC для русского языка через локальный Python-воркер), выбор и замена модели, доработки плавающего окна (кнопка у курсора, закрепка 📌, редактирование, проверка орфографии), библиотеки Vosk в поставке (папка `vosk` рядом с exe) и публикация репозитория с выпуском 1.0.0. Автоматические проверки пройдены; невыполненными остаются проверки на Windows 10, чистой машине, CPU без дискретной графики, AMD/Intel, подпись кода и живые сценарии в реальных приложениях — они переносятся на следующие выпуски.
>
> **Update 2026-12-30, before the 1.0.0 release.** Since the report, the Balanced profile (GigaAM v3 CTC for Russian via a local Python worker), model choice and replacement, floating-window improvements (caret button, 📌 pin, editing, spell check), Vosk runtime DLLs in the package (`vosk` folder next to the exe) and repository publication with the 1.0.0 release were added. Automated checks pass; checks on Windows 10, clean machines, CPU-only, AMD/Intel, code signing and live scenarios in real applications remain open and move to later releases.

## Краткий вывод / Summary

**Вердикт: NO-GO для публичного выпуска 1.0.** Автоматическая часть кандидата 1.0.0 проходит; материалы открытого проекта и лицензия подготовлены. Выпуск блокируют непроверенные аппаратные и ручные сценарии: Windows 10, CPU без дискретной графики, AMD и Intel, замеры задержек окна/предпросмотра/обработки, простой, физический микрофон, реальные приложения и установщик на чистых машинах, а также отсутствие профилей Balanced/Quality и подключения GPU-ускорения к приложению. Условие «потеря текста или чужая вставка блокирует выпуск» проверено только автоматическими тестами логики, но не на живых приложениях.

**После ревью (ветка `review-fixes`) исправлены** локализация ошибок обновлений, честное предупреждение о внешнем переводе в мастере, ограничение `http://` петлёй, порядок выбора места и обхода `Document` в UI Automation, продолжение черновика при внешнем распознавании, оптимистическая блокировка ревизий черновиков с конфликтом/перезагрузкой, `manual` при неоднозначном месте вставки, «Продолжить» без локальной модели, обновление панели после сохранённых фрагментов, пауза опроса в фоне, тестовый режим мастера без черновика/истории, очистка истории при выключенной истории/инкогнито, документация и очистка API. Остающиеся пробелы перечислены ниже; они по-прежнему блокируют публичный выпуск вместе с ручной матрицей.

**Verdict: NO-GO for a public 1.0 release.** The automated part of candidate 1.0.0 passes and the open-source materials are in place. Release blockers are the untested hardware and manual scenarios and the missing Balanced/Quality profiles and in-app GPU acceleration; see the English summary at the end. The review-fixes pass addressed the findings listed below but left explicit gaps: place-change/Continue fragments bypass the formatting/translation pipeline and history, unplaced ambiguous drafts cannot be assigned from the manual-choice panel, auto-stop on a place change lacks an anchor for app-started sessions, Balanced/Quality remain unsupported, and the installed build still lacks the Vosk runtime DLLs.

## Среда проверки

| Параметр | Значение |
|---|---|
| ОС | Windows 11 Pro, версия 10.0.26200, x64 (не Windows 10) |
| Процессор | Intel Xeon E5-2680 v4, 14 ядер / 28 потоков |
| Видеокарта | NVIDIA GeForce RTX 3060 (драйвер 32.0.16.1742) — в приложении не используется, только стендовые адаптеры |
| Node.js / npm | 24.21.0 / 11.19.1 |
| Rust | 1.101.0 (stable, MSVC), тесты в debug-профиле, `--locked` |
| Рабочая копия | `work/impl-review`, ветка `review-fixes` (исправления после ревью; исходный отчёт — `ticket-31-final-check`); модели Vosk, OPUS-MT и Python-окружение не установлены |

Физический микрофон, Vosk DLL/модели, Python для переводчика, LM Studio/Ollama, NSIS и подписанные сборки в этом окружении недоступны.

## Автоматические проверки

Все команды выполнены из корня рабочей копии 2026-12-28. Результаты относятся к изменённому кандидату 1.0.0.

| № | Команда | Результат |
|---|---|---|
| 1 | `npm ci --no-audit --fund=false` | Успех: установлено 24 пакета; предупреждение `npm install-scripts` о неподтверждённом postinstall `esbuild@0.28.2` (сборка при этом прошла). |
| 2 | `npm run build` | Успех: `tsc --noEmit` и `vite build`; 65 модулей, `dist/assets/index-BuI7ZySe.js` 333.50 kB (gzip 104.68 kB), `index-B6S4odXM.css` 7.68 kB. |
| 3 | `node --test "tests/*.test.mjs" "tools/bench/*.test.mjs"` | Успех: **116 тестов, 116 pass, 0 fail, 0 skipped** (включая новые проверки лицензии, публичных файлов, версии, локализации ошибок обновлений и конфликтов черновиков). |
| 4 | `$env:TEMP="$PWD\.tmp"; $env:TMP=$env:TEMP; $env:CARGO_PROFILE_DEV_DEBUG='0'; $env:CARGO_INCREMENTAL='0'; cargo test --manifest-path src-tauri/Cargo.toml --workspace --locked --all-targets` | Успех: **114 passed, 0 failed, 5 ignored** (после исправлений ревью; добавлены тесты ревизий черновиков, мест, внешних URL, `TextAnswer`, `Delivery`, порядка контекста UI Automation и тестового режима мастера). |
| 5 | `python -m unittest discover -s tools/translation` | Не выполнялось: доступен только псевдоним Microsoft Store (`python.exe` без установленного Python), локальных моделей перевода нет; модели не скачивались. |

Пропущенные (`ignored`) Rust-тесты требуют того, чего нет в окружении: 2 теста Vosk на синтетических записях, 2 теста менеджера моделей (архив Vosk и сетевой smoke-тест), 1 тест реального переводчика с Python и OPUS-MT. Их имена и причины видны в выводе `cargo test`; подготовка описана в `docs/offline.md` и `docs/translation.md`.

### Что покрывают автоматические тесты

- **Черновики, места ввода и сохранность текста:** `src-tauri/tests/drafts.rs` (17), `places.rs` (4), `tests/place-drafts.test.mjs`, `tests/place-draft-state.test.mjs`, `tests/history.test.mjs` — раздельные черновики, поздние результаты, удаление/истечение, ручные правки, оптимистическая проверка ревизии и конфликт/перезагрузка, инкогнито только в памяти, шифрование без открытого текста.
- **Вставка и адресат:** `src-tauri/tests/insertion.rs` (5), `src-tauri/src/delivery.rs` (1), `src-tauri/src/place_capture.rs` (1) — пароль/смена фокуса/документа → ручное копирование, отсутствие повтора при неизвестном результате, управляющие символы не попадают в поле, подтверждение при смене выделения; `manual` для неоднозначного/неизвестного места без собственного окна; выбранный чат/вкладка побеждает `Document`. `tests/recording.test.mjs`, `src-tauri/src/microphone.rs` (2), `tests/transcript.test.mjs`, `tests/commands.test.mjs` — отмена, поздние ответы, порядок команд/словаря/оформления/перевода/истории, тестовый режим мастера.
- **Приватность и внешние API:** `src-tauri/tests/external.rs` (18), `history.rs` (3), `tests/external.test.mjs`, `tests/history.test.mjs` — ключ только в DPAPI, не возвращается во фронтенд, локальная ошибка не вызывает сеть, фиксированные коды ошибок, `http://` только для петли, история ≤50 и инкогнито.
- **Перевод:** `src-tauri/tests/translation.rs` (8 + 1 ignored) — направление по модели и раскладке, fallback при ошибке/таймауте/битом обработчике; `docs/translation.md` — замеры.
- **Мастер, профиль, модели:** `src-tauri/tests/onboarding.rs` (4), `models.rs` (1 + 2 ignored), `tests/onboarding.test.mjs`, `tests/profiles.test.mjs` — только Lite, рекомендация по памяти, отказ неподдерживаемых профилей, сохранение состояния.
- **Обновления и упаковка:** `src-tauri/tests/updates.rs` (18), `tests/updates.test.mjs`, `tests/packaging.test.mjs` — SemVer, подставные payload-ы, подтверждение установки, только GitHub-адреса, NSIS-конфигурация, отсутствие моделей/секретов в бандле, версия 1.0.0 во всех метаданных.
- **Лицензии и публичные файлы:** `tests/licenses.test.mjs` — npm-политика, полный текст GPL-3.0 в `LICENSE`, `GPL-3.0-only` в `package.json`/`Cargo.toml`, наличие README RU/EN, правил и шаблонов. `tools/ci/licenses.mjs` и `cargo-deny` в CI проверяют зависимости.
- **Аудио, жесты, диагностика, оформление, голосовые команды, внешний вид, запуск:** соответствующие `tests/*.test.mjs` и `src-tauri/tests/audio.rs`, `gesture.rs`, `launch.rs` (см. полный список в выводе тестов).

### Что автоматические тесты не покрывают

Реальный звук с микрофона, реальные окна Telegram/браузеров/редакторов, реальные установщик/Portable, настоящий сетевой выпуск GitHub, живые LM Studio/Ollama, реальный переводчик с моделями, GPU-путь в приложении, длительные прогоны на утечки, замеры задержек/памяти/CPU приложения и установка на Windows 10. Всё это — ручные/аппаратные проверки.

## Исправления после ревью (ветка `review-fixes`)

Исправлено в этом проходе, с тестами на публичных швах:

1. **Двуязычная документация голосовых команд.** В `docs/voice-commands.md` добавлен полный английский раздел.
2. **Ошибки обновлений без английского текста в русском UI.** `updates.rs` возвращает фиксированные коды (`Status::Error { code, status }`, `ErrorCode` из команд); `updates.ts`/`useUpdates.ts` переводят коды через `t(ru,en)`. Тесты обновлены и проверяют отсутствие английской прозы.
3. **Честный перевод в мастере.** `translation_state.external` сохраняется в состоянии мастера; шаг перевода показывает предупреждение о внешнем провайдере вместо утверждения «текст не покидает компьютер».
4. **Файлы приватности в документации.** `docs/history.md` исправлен: переключатели приватности — в таблице `privacy` файла `history.sqlite`; `PRIVACY.md` перечисляет реальные файлы для настроек, записи мастера, приватности, черновиков и истории. Очистка истории доступна и при выключенной истории/инкогнито.
5. **Ограничение внешних URL.** `http://` разрешён только для `127.0.0.1`, `localhost`, `[::1]`; удалённые хосты требуют `https://`. Добавлены тесты и обновлены `docs/external-apis.md` и сообщение об ошибке.
6. **Идентичность места.** Контекст UI Automation без `resource` больше не проигрывает заголовку окна (чаты внутри браузера разделяются); в `place_capture.rs` `Document` больше не возвращается до проверки выбранной вкладки/чата. Добавлены тесты в `place.rs` и `tests/places.rs`.
7. **«Продолжить» с внешним распознаванием.** Кнопка доступна при включённом внешнем API речи и без локальной модели — по тому же условию, что и обычный старт диктовки.
8. **Оптимистическая ревизия черновиков.** Ручное/автосохранение и сохранение перед вставкой передают ожидаемую ревизию; сервер отклоняет устаревшую запись (`conflict`) и не воскрешает удалённую (`deleted`). Панель показывает предупреждение и «Загрузить последнюю версию», не перезаписывая новую ревизию. Добавлены Rust- и Node-тесты.
9. **`insert_now` при неоднозначном месте.** Подтверждение через сохранённый слот возможно только когда впереди собственное окно приложения; неоднозначное/неизвестное место другого приложения даёт `manual`. Добавлен тест `confirm_allowed`.
10. **Мелкие UI/документы.** «Закрыть» в мастере скрывает его до конца сеанса и это отражено в `docs/onboarding.md`; «Очистить историю» доступна при скрытом списке; панель черновиков обновляется и после сохранённого фрагмента; опрос `focused_place` (700 мс) ставится на паузу, когда окно скрыто или не в фокусе.
11. **Тестовый захват мастера.** `start_capture` получил `measure: true`: тест скорости измеряет распознавание, но не создаёт черновик места и историю. Добавлен тест `onboarding_speed_test_is_not_a_dictation`.
12. **Очистки.** Общий `unix_now()` вместо двух `now()`; удалено дублирующее `let dictation`; `text_answer` возвращает `TextAnswer`; убраны неиспользуемый `Place::context()` и публичный тестовый `Place::new`; удалён однострочный делегат `completionFromStore`; README/README.ru упоминают внешний перевод; в ROADMAP добавлен английский итог; лицензии новых Rust-крейтов проверены ниже.

### Остающиеся пробелы и осознанные отказы

- **A. Фрагменты места и «Продолжить» идут мимо конвейера и истории.** Фрагмент, завершённый на смене места или по «Продолжить», сохраняется бэкендом сразу как распознанный текст: голосовые команды, словарь, оформление, перевод и запись в историю не применяются. Исправление требует изменить контракт `stop_capture` (возвращать фрагмент с ревизией, применять конвейер на фронте и сохранять результат с проверкой ревизии) и пересмотреть правило «сначала сохранить, чтобы не потерять». В этом проходе не реализовано, чтобы не дестабилизировать сохранность текста; зафиксировано в `docs/drafts.md`.
- **B. Неразмеченный черновик не назначается месту.** Свежая неоднозначная диктовка сохраняется отдельным черновиком без привязки; ручной выбор в панели показывает только черновики с известным местом. Назначение такого черновика месту из панели не реализовано; он доступен в общем разделе «Черновики». Зафиксировано в `docs/drafts.md`.
- **C. Автоостановка только с Win32-якорем.** Для сеансов «Продолжить», начатых из окна приложения, якоря нет; смена приложения не останавливает запись автоматически. Зафиксировано в `docs/drafts.md`; ручной сценарий — завершение кнопкой/горячей клавишей.
- **D. Balanced/Quality недоступны.** Ручной выбор фактически только Lite; Balanced и Quality отклоняются (`chooseProfile` → `unsupported`). Это остаётся отклонением от объёма 1.0 (см. отклонение 1 ниже).
- **E. Vosk runtime DLL в установленной сборке.** `bundle.resources` отсутствует, CI копирует только exe; установленная сборка без ручной подготовки библиотек Vosk не распознаёт речь. Остаётся блокером (см. отклонение 7 ниже).
- **F. UIA и живые приложения.** Исправлен порядок выбора контекста, но UI Automation по-прежнему не проверялась на реальных Telegram/браузерах/редакторах; нестандартные деревья доступности могут не распознаваться.
- **G. Дополнительные запахи (не исправлялись).** Завершение черновика дублируется в `microphone.rs`, `delivery.rs` и `drafts.rs`; `PlaceKey` остаётся строкой; таблица внешних операций продублирована в Rust и TS. Это follow-up-рефакторинги, не блокеры сохранности.

## Лицензии и происхождение новых Rust-крейтов

Проверка выполнена по `cargo metadata --locked` и `Cargo.lock` (без запуска `cargo-deny`; в CI job `rust-policy` выполняет `cargo-deny advisories licenses sources`). Все перечисленные пакеты взяты из crates.io, их контрольные суммы закреплены в `src-tauri/Cargo.lock`; новых git- или path-зависимостей нет. `src-tauri/deny.toml` запрещает неизвестные registry/git-источники и разрешает перечисленные ниже выражения лицензий.

| Крейт | Версия | Лицензия | Назначение/происхождение |
|---|---|---|---|
| `ureq` | 2.12.1 | MIT OR Apache-2.0 | прямой HTTP-клиент внешних API; crates.io, algesten/ureq |
| `ring` | 0.17.14 | Apache-2.0 AND ISC | транзитивный TLS-криптографический бэкенд; crates.io, briansmith/ring |
| `rustls` | 0.23.49 | Apache-2.0 OR ISC OR MIT | транзитивный TLS; crates.io, rustls/rustls |
| `rustls-pki-types` | 1.16.0 | MIT OR Apache-2.0 | типы сертификатов/ключей; crates.io, rustls/pki-types |
| `rustls-webpki` | 0.103.17 | ISC | проверка сертификатов; crates.io, rustls/webpki |
| `webpki-roots` | 0.26.11, 1.0.12 | CDLA-Permissive-2.0 | корневые сертификаты; crates.io, rustls/webpki-roots |
| `base64` | 0.21.7, 0.22.1, 0.23.1 | MIT OR Apache-2.0 | кодирование; crates.io, marshallpierce/rust-base64 |
| `sha2` | 0.11.3 | MIT OR Apache-2.0 | SHA-256 ключей мест; crates.io, RustCrypto/hashes |
| `windows` | 0.62.2 (и транзитивный 0.54.0) | MIT OR Apache-2.0 | UI Automation (места ввода); crates.io, microsoft/windows-rs |
| `windows-sys` | 0.61.2 (и транзитивные версии) | MIT OR Apache-2.0 | WinHTTP, DPAPI, Win32 вставка; crates.io, microsoft/windows-rs |
| `windows-*` | 0.54–0.62 линии | MIT OR Apache-2.0 | транзитивные части windows-rs; crates.io, microsoft/windows-rs |

Все выражения лицензий покрыты `deny.toml`; `cargo-deny` локально не запускался — это остаётся обязательной проверкой CI перед выпуском.

## Существующие измерения

Все приведённые ниже числа — **стендовые замеры движков на синтетических записях**, а не замеры приложения. Это не прогрев приложения, не задержка окна/предпросмотра и не 30 прогонов для p95. Источники: `tools/engines/*.json`, `tools/engines/*.md`, `docs/translation.md`.

### Распознавание (стенд: Intel Xeon E5-2680 v4, Windows 10.0.26200, Python 3.12.13)

| Движок / устройство | Запись | Холодный запуск | После прогрева | WER | Память |
|---|---|---:|---:|---:|---:|
| Vosk small RU 0.3.45 / CPU | RU, 6,26 с | 3052 мс | 1359 мс | 8,33% / 16,67% | ≈228 МиБ |
| Vosk small EN 0.3.45 / CPU | EN, 6,0 с | 3163 мс | 1760 мс | 0% | ≈184 МиБ |
| faster-whisper tiny 1.2.1 / CPU int8 | RU | 4217 мс | 513 мс | 50,0% | 220,7 МиБ (пик) |
| faster-whisper tiny 1.2.1 / CPU int8 | EN | 3337 мс | 471 мс | 14,3% | 220,7 МиБ (пик) |
| faster-whisper tiny 1.2.1 / CPU int8 | смешанная | 4569 мс | 864 мс | 36,4% | 220,7 МиБ (пик) |
| faster-whisper tiny 1.2.1 / CUDA RTX 3060 | RU / EN | 4,62 с / 6,93 с | 179 / 114 мс | 75% / 14,3% (смешанная 36,4%) | 239 МиБ VRAM |
| GigaAM v3 CTC / CPU | RU | 11 223 мс | 384 мс | 8,33% | 1469 МиБ (пик) |

Ограничения: по одному измерению на фазу, поэтому p95 не оценивается; тишина/шум проверены отдельно (Vosk: пустой результат, но английская модель выдала одно ложное слово на шуме; Whisper tiny — одно ложное слово на тишине; GigaAM — без ложных слов); смешанная речь для одноязычных моделей пропущена. Для выбора движка нужны записи живой речи и повторные замеры. **Приложение использует Vosk на CPU; GigaAM, faster-whisper и CUDA/Vulkan в приложение не подключены.**

### Перевод (стендовые синтетические фразы, `docs/translation.md`)

Холодный запуск ≈18–19 с, повторный запрос 0,2–0,3 с, пиковый рабочий набор ≈622 МиБ; имя, число и отрицание сохранены в обоих направлениях. Процесс переводчика не выгружается по бездействию. Эти замеры в рамках #31 не повторялись.

### Замеры приложения

**Отсутствуют.** Задержка появления окна, первые слова предпросмотра, время «стоп → готовый текст», простой RAM/CPU, Lite/Balanced/Quality и утечки в приложении не измерялись. Цели из `docs/requirements.md` не подтверждены.

## Матрица критериев приёмки #31

Обозначения: ✅ выполнено в доступном объёме; ⚠️ частично/только автоматически; ❌ не выполнено.

| Критерий | Статус | Факт и пробел |
|---|---|---|
| Сценарии #1 на Windows 10/11 | ❌ | Проверена только Windows 11 10.0.26200 (среда сборки); Windows 10 не запускалась. |
| CPU без дискретной графики | ❌ | Нет машины/проверки без dGPU. |
| NVIDIA | ⚠️ | Есть стендовый CUDA-замер faster-whisper на RTX 3060; приложение CUDA не использует. |
| AMD, Intel | ❌ | Vulkan-адаптер проверен только контрактом процесса (`src-tauri/speech/tests/vulkan.rs`, 1 тест); реальные AMD/Intel и сборка whisper.cpp не проверялись. В выбор микрофона адаптер не подключён (`docs/vulkan.md`). |
| Прогретое окно ≤200 мс | ❌ | Нет замеров. |
| Предпросмотр ≤1 с | ❌ | Потоковый предпросмотр реализован (#11), но время до первых слов не измерялось. |
| Обработка GPU ≤1 с / CPU ≤2 с | ❌ | Нет замеров полного пути приложения. Стенд: Vosk тёплый 1,36 с (RU) и 1,76 с (EN) на 6-секундных клипах — другой путь и не критерий приёмки. |
| Простой ≤100 МБ и <1% CPU | ❌ | Не измерялось. |
| Balanced ≤2 ГБ | ❌ | Профиль отсутствует; поддерживается только Lite (`docs/onboarding.md`, `src/Models.tsx`). Ориентир Lite ≤1 ГБ в приложении не измерен. |
| Утечки | ❌ | Длительных/циклических прогонов приложения нет; есть модульные проверки освобождения моделей (`profiles`, #26) и отсутствие открытого текста в базах. |
| Приватность | ⚠️ | Логика подтверждена тестами (DPAPI, инкогнито, ключи, отсутствие сети при локальной ошибке, история ≤50, диагностика без текстов); ручная проверка `%LOCALAPPDATA%`, журналов и сетевого трафика не проводилась. Телеметрия — только сохраняемый переключатель, отправителя нет (`docs/history.md`). |
| Восстановление | ⚠️ | Логика сбоя/перезапуска/срока/инкогнито покрыта `drafts.rs` и Node-тестами; реальный сбой и перезапуск приложения не проверялись. |
| Перевод | ⚠️ | Логика и подставной обработчик покрыты; есть стендовые замеры. Живое поле, раскладка и физическая клавиатура не проверялись (`docs/translation.md`). |
| Сохранность текста и адресат | ⚠️ | Автотесты логики: нет автоповтора при неизвестном результате, поздний результат не перезаписывает чужой черновик, смена чата/вкладки/документа → `manual`, пароли → ручное копирование. В реальных Telegram/браузере/редакторе не проверялось; критерий блокирует выпуск до ручной проверки. |
| GPL-3.0-only | ✅ | `LICENSE` (полный официальный текст с gnu.org, 35 149 байт), GPL-3.0-only в `package.json`, `src-tauri/Cargo.toml`, `src-tauri/speech/Cargo.toml`; проверено `tests/licenses.test.mjs`. |
| Документация RU/EN | ✅ | README.md (RU/EN), README.ru.md, docs; внутренние документы на русском. |
| Правила участия и поведения, безопасность, приватность, история изменений, план, шаблоны | ✅ | `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `PRIVACY.md`, `CHANGELOG.md`, `ROADMAP.md`, `docs/testing.md`, `.github/ISSUE_TEMPLATE/*`, `.github/pull_request_template.md`. |
| Наблюдаемое поведение на успешных и пограничных сценариях | ⚠️ | 114 Node-тестов и 106 Rust-тестов покрывают логику и границы; ручные сценарии из `docs/testing.md`, `docs/onboarding.md`, `docs/launch.md`, `docs/insertion.md`, `docs/updates.md`, `docs/external-apis.md` не выполнены. |
| Приложены результаты тестов или воспроизводимые шаги | ✅ | Команды и результаты — выше; шаги — ниже и в перечисленных документах. |

## Отклонения и ограничения кандидата

1. **Профили Lite (Vosk/CPU) и Balanced (GigaAM v3 CTC, русский).** Balanced работает через локальный Python-воркер (`tools/gigaam/worker.py`), модель `v3_ctc.ckpt` и окружение `work/cache/giga` в установщик не входят; на живом микрофоне качество Balanced не измерялось (стендовая проверка — 1 ошибка на 12 слов, около 1,5 ГБ RAM, ~0,2–0,4 с после прогрева). Quality не реализован и отклоняется (`chooseProfile` → `unsupported`).
2. **GPU-ускорение не в приложении.** CUDA проверена стендовым faster-whisper, Vulkan — контрактом процесса whisper.cpp; оба адаптера находятся в `scriba-speech`, но приложение распознаёт только Vosk на CPU (`docs/vulkan.md`, `docs/offline.md`, `tools/engines/whisper-cuda.md`).
3. **Подпись кода отсутствует**, SmartScreen/антивирусы не проверялись (`docs/updates.md`). Приложение не проверяет отдельную подпись/хэш установщика.
4. **Телеметрия — только флаг.** Отправителя нет и не планируется без отдельного изменения (`docs/history.md`).
5. **Автоматическая вставка: Win32 Edit- и RichEdit-поля (включая «Блокнот» Windows 11)** — сообщением редактирования (нужно определённое место); остальные поля — одним Ctrl+V через буфер обмена (предыдущий текст восстанавливается) по проверенной Win32-идентичности фокуса, место проверяется, если известно. Поля паролей отклоняются; Edit/RichEdit с неизвестным местом требуют ручного копирования; проверка адресата и запись не атомарны, содержимое поля не читается (`docs/insertion.md`).
6. **Перевод:** только RU ↔ EN, модели не входят в поставку, процесс переводчика не выгружается по бездействию, первый перевод 18–19 с (`docs/translation.md`).
7. **Модели и Vosk DLL не входят в установщик/Portable**; установщик пока не добавляет библиотеки Vosk автоматически (`docs/microphone.md`, `docs/updates.md`). Без ручной подготовки моделей установленная сборка не распознаёт речь.
8. **NSIS-сборка и установка не проверялись локально**; CI-конфигурация проверена тестами (`tests/packaging.test.mjs`), но сам workflow в этом окружении не запускался.
9. **Нет настоящего релиза/тестового выпуска GitHub и живых LM Studio/Ollama**; проверка обновлений и внешние API проверены только подставными данными.
10. **Замеры движков синтетические и однократные**, без p95 и живой речи. Замеров приложения нет.
11. **Требование «CPU без дискретной графики»** — полноценный целевой сценарий по ТЗ; здесь не проверялось.
12. **Фрагменты места и «Продолжить» не проходят конвейер и историю** (A): сохраняются как распознанный текст; голосовые команды, словарь, оформление, перевод и история к ним не применяются.
13. **Неразмеченный черновик не назначается месту из панели ручного выбора** (B); он доступен только в общем разделе «Черновики».
14. **Автоостановка при смене места только для сеансов с Win32-якорем** (C); сеансы «Продолжить» из окна приложения завершаются вручную.
15. **UI Automation не проверена на живых Telegram/браузерах/редакторах** после исправления порядка контекста; остаётся ручная проверка.

## Готовность открытого проекта

Подготовлено без открытия репозитория:

- `LICENSE` — полный официальный текст GNU GPL v3 с `https://www.gnu.org/licenses/gpl-3.0.txt` (HTTP 200, 35 149 байт, SHA-256 `3972DC9744F6499F0F9B2DBF76696F2AE7AD8AF9B23DDE66D6AF86C9DFB36986`), без изменений.
- `README.md` (RU/EN), `README.ru.md`.
- `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `PRIVACY.md`.
- `CHANGELOG.md` (кандидат 1.0.0), `ROADMAP.md` (статус этапов), `docs/testing.md` (статус проверок).
- `.github/ISSUE_TEMPLATE/bug_report.md`, `.github/ISSUE_TEMPLATE/feature_request.md`, `.github/pull_request_template.md`.
- `package.json`, `src-tauri/Cargo.toml`, `src-tauri/speech/Cargo.toml` — `GPL-3.0-only`.

Лицензии зависимостей: `tools/ci/licenses.mjs` (политика разрешённых npm-лицензий), `src-tauri/deny.toml` и job `rust-policy` (`cargo-deny advisories licenses sources`) в `.github/workflows/windows.yml`. В этом окружении запускались только Node-тесты политики лицензий; сам `cargo-deny` не запускался.

## Решение о версии

Версия поднята до **1.0.0** (кандидат) и синхронизирована в:

- `package.json`;
- `package-lock.json` (корень и `packages[""]`);
- `src-tauri/Cargo.toml`, `src-tauri/speech/Cargo.toml`;
- `src-tauri/Cargo.lock` (пакеты `scribademon` и `scriba-speech`);
- `src-tauri/tauri.conf.json`;
- запасное значение версии в `src/main.tsx` (до ответа `app_version`).

Версия из `updates.rs`/`update_commands.rs` берётся из `CARGO_PKG_VERSION`, поэтому обновляется вместе с Cargo. `tests/packaging.test.mjs` проверяет согласованность всех перечисленных мест. В `src-tauri/tests/updates.rs` строки `0.1.0` и `0.2.0` — это входные данные SemVer-сценариев (сравнение с подставными релизами), а не версия продукта; они оставлены как есть. Решение не рискованное: блокирующих зависимостей от номера версии нет, сборка и тесты после изменения проходят.

## Воспроизводимые шаги оставшихся ручных проверок

1. **Подготовка стенда.** Поставить Node.js 24, Rust MSVC, Windows SDK, WebView2. По `docs/microphone.md` подготовить Vosk DLL и модели RU/EN; по `docs/translation.md` — Python и OPUS-MT; собрать отладочную сборку: `npm ci; npm run tauri -- build --debug --no-bundle -- --locked` (или `npm run tauri dev`).
2. **Базовый сценарий диктовки.** Выбрать микрофон и модель, поставить курсор в поле Notepad, начать и остановить запись правым Ctrl и кнопкой; проверить предпросмотр, звук, отмену Esc, удержание, отсутствие случайной записи на Ctrl+C/Ctrl+V, результат и его сохранность при отказе вставки.
3. **Смена приложения (блокирующий сценарий).** Начать в Telegram, до прихода результата перейти в браузер, продиктовать вторую фразу, вставить; вернуться в Telegram и убедиться, что первая фраза доступна для правки, в браузере — только вторая, микрофон выключен. Повторить с двумя чатами, двумя вкладками и неизвестным полем; проверить ручной выбор, выделение, поле пароля, сбой вставки и восстановление.
4. **Приватность и восстановление.** Проверить отсутствие открытого текста в `drafts.sqlite`/`history.sqlite`/`settings.sqlite`; сбой/перезапуск, истечение срока, инкогнито; отсутствие текстов в журналах и диагностике; отключение сети и ошибку локального движка (скрытых запросов нет).
5. **Языки, перевод, внешние API.** RU→RU, RU→EN, EN→RU, EN→EN с разными раскладками и выключенным переводом; смысл, имена, числа, отрицания; LM Studio/Ollama: перевод и улучшение, остановка сервера, отсутствие ключа в БД/логах, индикатор.
6. **Замеры (по `docs/testing.md`).** Для каждой конфигурации (Windows 10 и 11; CPU без dGPU; NVIDIA; AMD; Intel) — не менее 30 фраз по 5–15 с: окно, первые слова, стоп → текст, стоп → вставка, пик RAM/VRAM, простой RAM/CPU за минуту. Отдельно холодный и прогретый запуск, распознавание и полный путь с переводом. Сравнить с целями и записать отклонения в этот отчёт.
7. **Утечки и устойчивость.** Длинная запись, повторные циклы загрузки/выгрузки моделей, прерванная загрузка, повреждённая модель, отказ GPU; наблюдать память и отсутствие пропусков на стыках.
8. **Установщик и обновления.** `npm run tauri -- build --bundles nsis -- --locked`; установка, запуск, настройка, диктовка, повторный запуск, удаление на чистых Windows 10 и 11 x64; Portable из архива; тестовый выпуск в отдельном закрытом репозитории (`docs/updates.md`); проверить, что модели, настройки и черновики не теряются.
9. **Прочее.** Два монитора с разным масштабом; темы/язык/непрозрачность; звуки; трей/автозапуск; запуск мастера и профиль Lite; отсутствие моделей/Vosk DLL в установщике и Portable.

## Что нужно для GO

- Пройти аппаратную матрицу (Windows 10/11; CPU без dGPU; NVIDIA; AMD; Intel) и зафиксировать замеры и отклонения.
- Подтвердить задержки, простой и память приложения на целях; решить судьбу профилей Balanced/Quality и GPU-ускорения (реализовать или официально исключить из объёма 1.0 с решением владельца).
- Выполнить ручные сценарии сохранности текста/адресата, приватности, восстановления, перевода, внешних API, установщика/Portable и настоящего обновления; подтвердить отсутствие потери текста и чужой вставки.
- Подтвердить подпись/доверие к сборке (или явно принять риск) и проверить установку без ручной подготовки Vosk-библиотек.
- После этого — отдельное решение владельца об открытии репозитория и выпуске 1.0.

## English summary

**Verdict: NO-GO for a public 1.0 release.** After the review-fixes pass, the automated checks pass: `npm run build` succeeds, 116 Node tests pass (0 failed), and the locked Rust workspace debug test run reports 114 passed, 0 failed, 5 ignored (the ignored tests need Vosk models, a Python OPUS-MT environment, or a network model download). Python translation tests were not run because no Python/models are installed, and no models were downloaded. The full GPL-3.0 text, README RU/EN, contributing/conduct/security/privacy/changelog/roadmap docs, GitHub templates and version 1.0.0 consistency were added and are covered by tests. The review pass fixed update-error localization, the wizard's external-translation notice, the external URL policy, place/UIA precedence, draft concurrency, Continue with external speech, delivery ambiguity, saved-fragment refresh, background polling, wizard test capture, history clearing and small cleanups; see the review section above. Remaining explicit gaps: place-change/Continue fragments bypass the voice-command/dictionary/formatting/translation pipeline and history; unplaced ambiguous drafts cannot be assigned from the manual-choice panel; auto-stop on place change lacks an anchor for app-started sessions; Balanced/Quality are unavailable; the installed build still lacks the Vosk runtime DLLs; and UIA remains unverified in live apps.

No application-level measurements exist yet: window ≤200 ms, preview ≤1 s, stop-to-text ≤1 s GPU / ≤2 s CPU, idle ≤100 MB and <1% CPU are unverified. Only synthetic engine benchmarks exist (Vosk CPU cold 3.1 s / warm 1.4 s RU; Whisper tiny warm 0.5 s CPU / 0.18 s CUDA; GigaAM warm 0.38 s; translation cold 18–19 s, warm 0.2–0.3 s, peak 622 MiB) and they are not app-path acceptance measurements. Windows 10, CPU-only, AMD and Intel scenarios, a physical microphone, live Telegram/browser/editor insertions, live LM Studio/Ollama, the NSIS/Portable builds on clean machines and a real GitHub release were not exercised. Only Lite is supported; Balanced/Quality are unavailable; CUDA/Vulkan exist only as benchmark adapters; code signing is absent; the telemetry switch has no sender; insertion supports only standard Win32 Edit controls. New Rust crates (`ureq`, ring/rustls/base64/webpki, `windows` and `windows-*`) were reviewed against `deny.toml` from locked crates.io metadata; `cargo-deny` was not run locally and remains a CI gate. Release blockers: the hardware/manual matrix and text-preservation/target verification; see the manual steps above. Publishing and shipping 1.0 remain an explicit owner decision.
