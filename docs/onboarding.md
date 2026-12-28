# Мастер первого запуска / First-run setup

Мастер проверяет микрофон и оборудование и даёт рекомендацию профиля через пробное распознавание. / The wizard checks the microphone and equipment and recommends a profile using a trial recognition run.

## Когда открывается / When it opens

При первом запуске мастер открывается автоматически, пока состояние не сохранено (localStorage `scribademon.onboarding` и таблица `onboarding` в `settings.sqlite`, команды `onboarding_state` / `set_onboarding`). Позже мастер открывается кнопкой «Мастер первого запуска» на «Главной». Кнопка «Закрыть» не сохраняет состояние — при следующем запуске мастер откроется снова. / On first launch the wizard opens automatically until the completion state is stored (localStorage `scribademon.onboarding` and the `onboarding` table in `settings.sqlite` via the `onboarding_state` / `set_onboarding` commands). Later it is reopened from the Home page button «Мастер первого запуска». «Close» does not persist completion, so the wizard reappears on the next launch.

## Шаги / Steps

1. **Микрофон / Microphone.** Список устройств командой `microphones`, проверка уровня через `start_capture` + `capture_level` (режим проверки, аудио не сохраняется). Список можно обновить; «Далее» доступен всегда, уровень проверяется визуально. / Device list from `microphones`, level check via `start_capture` + `capture_level` (test mode, audio is not stored). The list can be refreshed; Next is always enabled and the level is checked visually.
2. **Язык и модель / Language and model.** Выбор RU или EN; показывается имя модели каталога (`vosk-model-small-ru-0.22` / `vosk-model-small-en-us-0.15`) и её доступность в `local_speech_models`. Если модель не загружена, шаг честно сообщает, что измерение станет доступно после загрузки в разделе «Модели». / RU or EN is chosen; the catalog model name (`vosk-model-small-ru-0.22` / `vosk-model-small-en-us-0.15`) and its availability in `local_speech_models` are shown. When the model is not downloaded yet, the step honestly says that measurement becomes available after downloading it in Models.
3. **Перевод / Translation.** Переключатель пишет в существующие настройки перевода (`translation_state` / `set_translation_settings`); выключенный перевод можно включить позже в разделе «Перевод». / The switch writes the existing translation settings (`translation_state` / `set_translation_settings`); disabled translation can be enabled later in Translation.
4. **Проверка скорости / Speed check.** Тестовая запись длиной 5 секунд (или ручная остановка) распознаётся локально, затем читается команда `diagnostics`: измеряется скорость распознавания и объём памяти процесса — даже без GPU (данных VRAM нет, они и не требуются). / A 5-second test recording (or a manual stop) is transcribed locally, then the `diagnostics` command is read: transcription speed and process memory are measured — even without GPU (there is no VRAM data, and none is required).
   - данные есть → состояние `measured`, показаны скорость и память; / data present → `measured` state with speed and memory;
   - память известна, распознавания не было → честное «Оцениваем время» (`estimating`); / memory known but no recognition → honest «Estimating time» (`estimating`);
   - данных нет и модель недоступна → `unavailable` и ручной выбор; шаг можно пропустить. / no data and no model → `unavailable` with a manual choice; the step can be skipped.
5. **Профиль / Profile.** Рекомендация `lite` ставится только после измерения; до этого показывается «Оцениваем время». Рекомендацию можно изменить вручную: поддерживаются только реально работающие профили (Lite на компактных моделях Vosk/CPU), Balanced и Quality отключены и помечены как недоступные — неподдерживаемый выбор отклоняется (`chooseProfile` → `unsupported`). / The `lite` recommendation is only set after a measurement; until then «Estimating time» is shown. The recommendation can be changed manually: only profiles that actually work are selectable (Lite on compact Vosk/CPU models); Balanced and Quality are disabled and marked unavailable — an unsupported choice is rejected (`chooseProfile` → `unsupported`).

После «Завершить настройку» сохраняются выбранный профиль и язык, микрофон — в `profile.device` (его же читает раздел «Микрофон»), путь модели пишется в `profile.path` (событие `lite-ready` обновляет поле модели), состояние мастера — в localStorage и `settings.sqlite`. Локальная диктовка доступна в разделе «Диктовка»: те же микрофон, модель и параметры, что настроил мастер. / After «Finish setup» the profile and language are stored, the model path is written to `profile.path` (the `lite-ready` event refreshes the model field) and the wizard state goes to localStorage and `settings.sqlite`. Local dictation is available in Dictation: the same microphone, model and parameters the wizard set.

## Пределы / Limits

- Мастер не предполагает ничего о железе: без измерения нет рекомендации, только ручной выбор. / The wizard assumes nothing about hardware: without a measurement there is no recommendation, only a manual choice.
- В браузере (без Tauri) команды недоступны, шаги показывают честные сообщения о недоступности. / In the browser (without Tauri) the commands are unavailable and the steps show honest unavailability messages.
- Balanced и Quality не выдумываются: приложение поддерживает только профиль Lite. / Balanced and Quality are not faked: the app only supports the Lite profile.
- Скорость измеряется на одной тестовой записи; это оценка, а не гарантия. / Speed comes from a single test recording; it is an estimate, not a guarantee.

## Проверка / Verification

Автотесты / Automated tests:

```powershell
node --test "tests/*.test.mjs"          # tests/onboarding.test.mjs: измерение, рекомендация, шаги, сохранение
cargo test --manifest-path src-tauri/Cargo.toml --workspace --locked --all-targets   # src-tauri/tests/onboarding.rs
npm run build
```

Ручные сценарии / Manual scenarios:

1. Успешный: удалите `scribademon.onboarding` из профиля WebView2 (или базу `settings.sqlite`), запустите мастер, выберите микрофон, проверьте уровень, скачайте модель, запишите тест — появятся скорость и память, рекомендация Lite, завершите; мастер не откроется при следующем запуске, кнопка на «Главной» открывает его снова. / Happy path: clear `scribademon.onboarding` (or `settings.sqlite`), run the wizard, pick a microphone, check the level, download the model, record the test — speed and memory appear, Lite is recommended, finish; the wizard does not reopen on the next launch and the Home button reopens it.
2. Пограничный: без модели нажмите «Записать тест» — кнопка недоступна с пояснением; «Пропустить» даёт «Данные недоступны» и ручной выбор; Balanced/Quality отключены; закрытие без завершения показывает мастер снова. / Boundary: without a model «Record test» is disabled with an explanation; «Skip» yields «No data available» and a manual choice; Balanced/Quality are disabled; closing without finishing shows the wizard again.
3. После настройки откройте «Диктовку» и продиктуйте — локальное распознавание работает с выбранными параметрами. / After setup open Dictation and dictate — local recognition works with the chosen parameters.
