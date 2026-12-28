# Запуск ScribaDemon / Running ScribaDemon

Windows 10/11 x64 · WebView2 · Node.js 24 · Rust stable MSVC · Visual Studio C++ Build Tools и Windows SDK / and Windows SDK.

Из корня проекта / From the project root

```powershell
npm ci
npm run build
npm test
npm run tauri dev
```

Запускайте приложение через Tauri. В браузере нет доступа к настройкам Windows. Для проверки автозапуска используйте постоянный путь к приложению, собранному командой `npm run tauri build -- --no-bundle`.

Run the application through Tauri. A browser cannot access Windows preferences. To verify autostart, use a stable path to the executable built with `npm run tauri build -- --no-bundle`.

## Проверка на Windows / Windows checks

1. При первом запуске открываются настройки. Убедитесь, что микрофон не активен и оба переключателя выключены. / On first launch, settings open with the microphone inactive and both switches off.
2. Сверните и закройте окно по очереди. После каждого действия верните его щелчком по значку в трее. / Minimize and close the window separately. Reopen it from the tray after each action.
3. Включите запуск в трее. Выберите «Выход» в меню значка. После перезапуска окно должно остаться скрытым. / Enable hidden startup. Quit via the tray menu and restart. The window stays hidden.
4. На тестовой учётной записи включите автозапуск, повторно войдите в Windows и проверьте наличие значка. Отключите автозапуск и повторите вход. Значок не должен появиться. / In a test account, enable autostart, sign in again and check for the tray icon. Disable autostart and sign in again. The icon should be absent.

## Установщик, Portable и обновления / Installer, portable and updates

Установщик NSIS и Portable собираются из одной заблокированной сборки; модели в них не входят и устанавливаются отдельно. Настройки хранятся в профиле пользователя и сохраняются при повторном запуске и обновлении. Проверка обновлений через GitHub Releases отключается в разделе «О программе», установка начинается только после явного подтверждения, а отказ сети не мешает запуску и работе. Подробности, сборка и ограничения — в [руководстве по установщику и обновлениям](updates.md).

The NSIS installer and Portable build come from one locked build; models are not included and are installed separately. Settings live in the user profile and survive restarts and updates. GitHub Releases checks can be disabled on the About page, installation starts only after explicit confirmation, and network failure never blocks startup or dictation. See the [installer and updates guide](updates.md) for details, build commands and limitations.

1. Установите приложение установщиком (`ScribaDemon_<версия>_x64-setup.exe`) на Windows 10 и 11 x64. Убедитесь, что модели не появились вместе с приложением, выберите модель Vosk в разделе «Модели», измените настройку и перезапустите приложение — настройка сохраняется. / Install with the NSIS setup on Windows 10 and 11 x64. Confirm that models were not installed with the app, choose a Vosk model on the Models page, change a setting, restart and check that it persists.
2. Запустите `ScribaDemon.exe` из Portable-архива в отдельной папке, повторите проверку сохранения настроек и отсутствия моделей в архиве. / Run `ScribaDemon.exe` from the portable archive in a separate folder and repeat the settings persistence and no-models checks.
3. В разделе «О программе» отключите проверку обновлений, перезапустите приложение и убедитесь, что запроса нет и состояние «отключена»; затем включите и проверьте обновление. При отсутствии сети приложение должно запускаться и работать, показывая состояние «Нет сети». / On the About page disable update checks, restart, confirm there is no request and the disabled state is shown; then enable and check. With no network the app still starts and works and shows the offline state.
4. Проверьте предложение обновления на тестовом выпуске в отдельном закрытом репозитории по шагам из [руководства по обновлениям](updates.md), не публикуя основной проект. / Verify an update offer against a test release in a separate private repository using the steps in the [updates guide](updates.md), without publishing the main project.

## Перевод / Translation

В разделе «Перевод» включите перевод по раскладке и при необходимости укажите `python.exe`, `worker.py` и папку моделей; пустые поля означают автоматический поиск. Затем выберите русскую модель Vosk, переведите фокус в поле с английской раскладкой и продиктуйте русскую фразу — после остановки появится английский перевод. С русской раскладкой и при выключенном переводе остаётся исходный текст. Если переводчик не настроен, текст сохраняется, рядом показано сообщение о недоступности перевода; конкретная причина указана в разделе «Перевод». Подробности — в [руководстве по переводу](translation.md). Проверка на живом поле в другом приложении с физической клавиатурой ещё не проводилась. / In Translation, enable translation by layout and set `python.exe`, `worker.py`, and the models folder if needed; empty fields use automatic discovery. Select a Russian Vosk model, focus a field with the English layout, and dictate a Russian phrase — the English translation appears after stopping. A Russian layout or disabled translation keeps the source text. When the translator is not configured, the source text is kept and a translation-unavailable notice is shown; the specific reason is listed in Translation. See the [translation guide](translation.md). Live checks in another application with a physical keyboard have not been performed yet.

## Внешний вид / Appearance

На «Главной» раскройте «Запуск приложения», чтобы изменить настройки запуска. В разделе «Внешний вид» выберите язык, тему и непрозрачность панелей. Системный язык определяется через WebView2, для неподдерживаемых языков используется английский. Эти три параметра хранятся локально в профиле WebView2. Язык меню значка в трее пока русский.

Expand Startup on Home to change launch preferences. In Appearance, choose the language, theme and panel opacity. The system language comes from WebView2 and defaults to English for unsupported languages. These three settings are stored in the local WebView2 profile. The native tray menu is currently in Russian.

1. Запустите / Run `node --test tests/*.test.mjs`.
2. Проверьте все 14 разделов при ширине 420, 640 и 980 пикселей. В узком окне наведите указатель на значок, чтобы увидеть название. / Visit all 14 sections at 420, 640 and 980 pixels wide. In compact mode, hover over an icon to see its name.
3. Выберите английский, графитовую тему и непрозрачность 40%. Перезапустите, убедитесь в сохранении выбора, затем верните системные настройки. / Select English, Graphite and 40% opacity. Restart, check that these choices persist, then restore system defaults.
4. Проверьте, что недоступные действия не запускают запись. / Check that disabled controls do not start recording.
