# История изменений / Changelog

Формат основан на [Keep a Changelog](https://keepachangelog.com/ru/1.1.0/); версии следуют [SemVer](https://semver.org/lang/ru/). / Format based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [SemVer](https://semver.org/).

## Не выпущено / Unreleased

- Правый Ctrl запускает и завершает диктовку одиночным нажатием; быстрые двойные нажатия считаются одним переключателем. / Right Ctrl starts and stops dictation with a single tap; quick double taps count as one toggle.
- Автоматическая вставка в поля без поддержки Edit/RichEdit (браузеры, мессенджеры) одним Ctrl+V через буфер обмена; поля паролей и неизвестные адресаты остаются вручную. / Automatic insertion into non-Edit/RichEdit fields (browsers, messengers) via one Ctrl+V through the clipboard; password fields and unknown targets stay manual.
- Плавающее окно: полупрозрачный фон по настройке панелей, автопрокрутка к последним словам, правка невставленного результата с сохранением в черновик места, конкретный текст ошибки записи. / Floating window: semi-transparent background following panel opacity, auto-scroll to the latest words, editing of an undelivered result saved to the place draft, specific capture error text.
- Стабильнее завершение записи: гонка опроса уровня больше не превращает автоостановку в ошибку «device», кратковременный сбой UI Automation не завершает диктовку. / More reliable capture completion: a level-poll race no longer turns an automatic stop into a "device" error, and a transient UI Automation failure no longer ends dictation.
- Исправлена «ошибка записи» после паузы в речи: Vosk после распознанного фрагмента отвечает на запрос частичного результата `{"text": ""}` без ключа `partial`, и обёртка считала это ошибкой распознавания. Теперь отсутствующий сегмент — пустой результат. / Fixed the “capture error” after a pause in speech: after an endpoint Vosk answers a partial-result request with `{"text": ""}` without a `partial` key, which the wrapper treated as a recognition failure. A missing segment is now an empty result.
- Плавающее окно можно перетаскивать мышью и закреплять на месте (позиция запоминается) или вернуть режим «У курсора»; после успешной вставки окно очищается и показывает кнопку микрофона для новой записи, а у невставленного результата в панели есть кнопка микрофона, чтобы продолжить. / The floating window can be dragged and pinned in place (the position is remembered) or returned to the At caret mode; after a successful insertion the window clears and shows the microphone button for a new recording, and an undelivered result has a microphone button in the panel to continue.
- Профиль Balanced: распознавание русского языка моделью GigaAM v3 CTC через локальный Python-воркер (около 1,5 ГБ RAM, без потокового предпросмотра); выбор профиля и модели в мастере и разделе «Модели», прогрев модели в фоне при запуске. / Balanced profile: Russian speech recognition with GigaAM v3 CTC through a local Python worker (about 1.5 GB RAM, no streaming preview); profile/model selection in the wizard and Models, background model warm-up at startup.
- Плавающее окно: кнопка микрофона всегда следует за курсором; у окна текста есть кнопка-закрепка 📌 рядом с × (нажата — стоит на месте, не нажата — следует за курсором); закрытие окна возвращает кнопку микрофона к курсору. В «Моделях» можно указать свою модель (поле пути, «Обзор…» с выбором папки, «Заменить модель»); рядом с профилями показан расход RAM и размер моделей. / Floating window: the microphone button always follows the cursor; the transcript window has a 📌 pin button next to × (pressed — stays in place, not pressed — follows the cursor); closing the window returns the microphone button to the cursor. Models accepts a custom model (path field, Browse… folder picker, Use this model); profile RAM use and model sizes are shown.
- Проверка орфографии в редактируемом окне текста: подчёркивания ошибочных слов по словарям Windows (русский/английский, офлайн), подсказки по клику на слово и замена по клику на вариант. / Spell check in the editable transcript window: underlined misspelled words via the offline Windows dictionaries (Russian/English), suggestions on word click and replacement on suggestion click.
- Плавающая кнопка микрофона стала полупрозрачной (около 50–75% прозрачности); в браузерах и Electron-приложениях без Win32-курсора она появляется у активного поля ввода (через UI Automation), а не в углу монитора. / The floating microphone button is now translucent (about 50–75% transparency); in browsers and Electron apps without a Win32 caret it is placed at the focused input field (via UI Automation) instead of a monitor corner.

## 1.0.0 — кандидат на выпуск (release candidate), 2026-12-28

Публичный выпуск не создан. Кандидат подготовлен для финальной проверки; аппаратные и ручные сценарии из [отчёта о готовности](docs/release-readiness.md) ещё не выполнены. / No public release has been created. This candidate is prepared for final verification; hardware and manual scenarios from the [release-readiness report](docs/release-readiness.md) are still open.

### Добавлено / Added

- Локальная диктовка RU/EN на Vosk с потоковым предпросмотром, выбором микрофона, шумоподавлением и остановкой после паузы; плавающая кнопка у курсора, режим клавиатуры и закреплённая позиция. / Local RU/EN Vosk dictation with streaming preview, microphone selection, noise attenuation and pause-based stop; floating caret button, keyboard mode and pinned fallback.
- Горячие клавиши, удержание, отмена по Esc, трей и автозапуск. / Hotkeys, push-to-talk, Esc cancel, tray and autostart.
- Режимы оформления «дословный», «стандартный», «умный», словарь замен с импортом и экспортом, голосовые команды на двух языках. / Verbatim, standard and smart formatting modes, a replacement dictionary with import/export, bilingual voice commands.
- Зашифрованные Windows DPAPI черновики, независимые места ввода (приложение, окно, чат, вкладка, документ), восстановление после сбоя, срок хранения, инкогнито. / DPAPI-encrypted drafts, independent input places (app, window, chat, tab, document), crash recovery, retention and incognito.
- Безопасная вставка в стандартные Win32 Edit- и RichEdit-поля с повторной проверкой адресата, подтверждением смены выделения и ручным копированием для поддерживаемых только вручную полей. / Safe insertion into standard Win32 Edit and RichEdit fields with target re-check, selection-change confirmation and manual copy for unsupported fields.
- История последних 50 диктовок с шифрованием, очисткой и отключением. / History of the latest 50 dictations with encryption, clearing and opt-out.
- Перевод RU ↔ EN по раскладке через локальный OPUS-MT. / RU ↔ EN layout translation via local OPUS-MT.
- Мастер первого запуска, профиль Lite, менеджер моделей, диагностика без текстов диктовок. / First-run wizard, Lite profile, model manager and diagnostics without transcripts.
- Внешние OpenAI-совместимые API, LM Studio и Ollama для распознавания, перевода и улучшения текста; ключи в DPAPI; индикатор внешней передачи. / External OpenAI-compatible APIs, LM Studio and Ollama for recognition, translation and enhancement; DPAPI keys and an external-transfer indicator.
- Установщик NSIS, Portable-сборка и отключаемая проверка обновлений GitHub Releases с подтверждаемой установкой. / NSIS installer, Portable build and opt-out GitHub Releases update checks with confirmed installation.
- Материалы открытого проекта: GPL-3.0-only, README RU/EN, правила участия и поведения, политики безопасности и приватности, шаблоны GitHub, отчёт о готовности. / Open-project materials: GPL-3.0-only, RU/EN README, contribution and conduct rules, security and privacy policies, GitHub templates and the release-readiness report.

### Ограничения кандидата / Candidate limitations

- Поддерживается только профиль Lite (Vosk/CPU); Balanced и Quality недоступны. / Only the Lite profile (Vosk/CPU) is supported; Balanced and Quality are unavailable.
- Ускорение CUDA/Vulkan проверено только в стендовых адаптерах и не подключено к приложению. / CUDA/Vulkan acceleration exists only in benchmark adapters and is not connected to the app.
- Подпись кода не настроена; телеметрия только сохраняет переключатель и ничего не отправляет. / Code signing is not configured; the telemetry switch only persists the choice and sends nothing.
- Не выполнены проверки на Windows 10, CPU без дискретной графики, AMD и Intel, замеры задержек окна/предпросмотра/обработки, простоя, физического микрофона, реальных приложений и установщика на чистых машинах. / Checks on Windows 10, CPU-only, AMD and Intel, window/preview/processing latency, idle load, a physical microphone, real applications and the installer on clean machines have not been performed.

## 0.1.0 — прототип

Начальные спецификации и прототип до финальной проверки. / Initial specifications and prototype before the final check.
