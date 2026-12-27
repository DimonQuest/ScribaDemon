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
