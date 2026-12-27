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

## Перевод / Translation

В разделе «Перевод» включите перевод по раскладке и при необходимости укажите `python.exe`, `worker.py` и папку моделей; пустые поля означают автоматический поиск. Затем выберите русскую модель Vosk, переведите фокус в поле с английской раскладкой и продиктуйте русскую фразу — после остановки появится английский перевод. С русской раскладкой и при выключенном переводе остаётся исходный текст. Если переводчик не настроен, текст сохраняется, рядом показано сообщение о недоступности перевода; конкретная причина указана в разделе «Перевод». Подробности — в [руководстве по переводу](translation.md). Проверка на живом поле в другом приложении с физической клавиатурой ещё не проводилась. / In Translation, enable translation by layout and set `python.exe`, `worker.py`, and the models folder if needed; empty fields use automatic discovery. Select a Russian Vosk model, focus a field with the English layout, and dictate a Russian phrase — the English translation appears after stopping. A Russian layout or disabled translation keeps the source text. When the translator is not configured, the source text is kept and a translation-unavailable notice is shown; the specific reason is listed in Translation. See the [translation guide](translation.md). Live checks in another application with a physical keyboard have not been performed yet.

## Внешний вид / Appearance

На «Главной» раскройте «Запуск приложения», чтобы изменить настройки запуска. В разделе «Внешний вид» выберите язык, тему и непрозрачность панелей. Системный язык определяется через WebView2, для неподдерживаемых языков используется английский. Эти три параметра хранятся локально в профиле WebView2. Язык меню значка в трее пока русский.

Expand Startup on Home to change launch preferences. In Appearance, choose the language, theme and panel opacity. The system language comes from WebView2 and defaults to English for unsupported languages. These three settings are stored in the local WebView2 profile. The native tray menu is currently in Russian.

1. Запустите / Run `node --test tests/*.test.mjs`.
2. Проверьте все 14 разделов при ширине 420, 640 и 980 пикселей. В узком окне наведите указатель на значок, чтобы увидеть название. / Visit all 14 sections at 420, 640 and 980 pixels wide. In compact mode, hover over an icon to see its name.
3. Выберите английский, графитовую тему и непрозрачность 40%. Перезапустите, убедитесь в сохранении выбора, затем верните системные настройки. / Select English, Graphite and 40% opacity. Restart, check that these choices persist, then restore system defaults.
4. Проверьте, что недоступные действия не запускают запись. / Check that disabled controls do not start recording.
