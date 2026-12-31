# Установщик, Portable и обновления / Installer, Portable and updates

Windows 10/11 x64. Инструкция по сборке и запуску — в [руководстве по запуску](launch.md). Проверки на реальных машинах Windows 10 и 11 с установщиком, Portable и настоящим выпуском GitHub в этом окружении **не выполнялись**; воспроизводимые шаги приведены ниже.

Windows 10/11 x64. See the [launch guide](launch.md) for build and run instructions. Checks on real Windows 10 and 11 machines with the installer, Portable and a real GitHub release have **not** been performed in this environment; reproducible steps are provided below.

## Что собирается / What gets built

Установщик — NSIS, только для текущего пользователя (`bundle.windows.nsis.installMode = "currentUser"`), без установки для всех пользователей. Команда из корня проекта:

```powershell
npm ci
npm run tauri -- build --bundles nsis -- --locked
```

Установщик появляется в `src-tauri/target/release/bundle/nsis/ScribaDemon_<версия>_x64-setup.exe`. Сборка использует заблокированные зависимости (`--locked`).

Portable — тот же исполняемый файл без установки. Его даёт `npm run tauri -- build --no-bundle -- --locked` (файл `src-tauri/target/release/scribademon.exe`) или уже собранный exe из рядом лежащей папки `target/release`. Запускать можно из любой папки. Автозапуск по настройке привязывается к текущему пути exe, поэтому переносите Portable до включения автозапуска.

GitHub Actions (`.github/workflows/windows.yml`) собирает NSIS-установщик и переносимый архив из одной заблокированной сборки, проверяет неизменность `package-lock.json` и `src-tauri/Cargo.lock` и загружает артефакты `ScribaDemon-installer-x64` и `ScribaDemon-portable-x64`. Подписи кода, теги и GitHub Releases workflow не создаёт.

The installer is NSIS, per-user only (`bundle.windows.nsis.installMode = "currentUser"`). The command above writes `src-tauri/target/release/bundle/nsis/ScribaDemon_<version>_x64-setup.exe` using the locked dependencies. Portable is the same executable without installation (`npm run tauri -- build --no-bundle -- --locked`); run it from any folder. Autostart binds to the current exe path, so move the Portable exe before enabling autostart. CI builds the NSIS installer and a portable archive from one locked build, verifies that both lockfiles are unchanged and uploads `ScribaDemon-installer-x64` and `ScribaDemon-portable-x64`. The workflow neither signs binaries nor creates tags or GitHub Releases.

## Модели и настройки / Models and settings

В поставку входят только библиотеки движка Vosk (`libvosk.dll` и его зависимости лежат в папке `vosk` рядом с exe). Модели распознавания в установщик и Portable-архив **не входят**: при первом запуске мастер предлагает скачать модель для выбранного языка (кнопка «Скачать модель», около 44 МБ для русского и 39 МБ для английского), а также её можно установить позже в разделе «Модели». Загрузка идёт с зеркала GitHub Releases (тег `models-v1`) или с официального сайта alphacephei.com; контрольная сумма проверяется в обоих случаях, прерванная загрузка продолжается. Модели перевода OPUS-MT и Balanced (GigaAM с локальным Python-окружением) устанавливаются отдельно; для Balanced нужны Python-окружение, модель GigaAM и воркер рядом с exe. Обновление приложения не удаляет и не заменяет модели, настройки, черновики и историю.

Настройки хранятся в SQLite в профиле пользователя: `%LOCALAPPDATA%\io.github.dimonquest.scribademon\settings.sqlite` (рядом лежат базы черновиков и истории). У установщика и Portable одинаковый идентификатор `io.github.dimonquest.scribademon`, поэтому они используют одни настройки; повторный запуск и замена exe сохраняют выбор. Удаление папки данных сбрасывает настройки и загруженные через приложение модели.

Only the Vosk engine DLLs ship (`libvosk.dll` and its dependencies in a `vosk` folder next to the exe). Speech models are **not** part of the installer or portable archive: during the first run the wizard offers to download the model for the chosen language (a Download model button, about 44 MB for Russian and 39 MB for English), and it can also be installed later from the Models page. The download comes from a GitHub Releases mirror (tag `models-v1`) or the official alphacephei.com site; the checksum is verified either way and an interrupted download resumes. Translation models (OPUS-MT) and Balanced (GigaAM with a local Python environment) are installed separately; Balanced needs the Python environment, the GigaAM model and the worker next to the exe. App updates keep models, settings, drafts and history. Settings live in `%LOCALAPPDATA%\io.github.dimonquest.scribademon\settings.sqlite`; both the installer and Portable use the same identifier and therefore share them. Restarts and exe replacement preserve the choice. Deleting the data folder resets settings and models downloaded through the app.

## Проверка обновлений / Update checks

Проверка идёт через GitHub Releases: `GET https://api.github.com/repos/<owner>/<name>/releases/latest`. По умолчанию используется `DimonQuest/ScribaDemon`; переменная окружения `SCRIBADEMON_UPDATE_REPO=owner/name` подменяет репозиторий для тестового выпуска. Предлагаются только опубликованные выпуски без пометок draft/prerelease с более новым тегом; версии сравниваются как SemVer (числовые части, предварительные выпуски, метаданные сборки игнорируются).

Update checks use GitHub Releases (`GET https://api.github.com/repos/<owner>/<name>/releases/latest`). The default repository is `DimonQuest/ScribaDemon`; `SCRIBADEMON_UPDATE_REPO=owner/name` overrides it for a test release. Only published, non-draft, non-prerelease releases with a newer tag are offered; tags are compared as SemVer (numeric parts, prereleases, build metadata ignored).

- Ошибки проверки и установки возвращаются из Rust фиксированными кодами (`unauthorized`, `not_found`, `http`, `offline`, `unsupported_release`, `confirmation_required` и т. п.), а интерфейс переводит их через `t(ru,en)`; английский текст диагностики в русский UI не попадает.
- Настройка «Проверять обновления» хранится в `settings.sqlite` (`updates.enabled`, по умолчанию включена) и переживает перезапуск. При выключенной настройке команда возвращает `disabled` **до** любого сетевого запроса.
- Проверка при запуске выполняется после первой отрисовки окна в фоновом потоке Rust (`spawn_blocking`), с таймаутами 5 с на разрешение имени и соединение, 5 с на отправку и 8 с на ответ. Офлайн, DNS, TLS и таймаут дают состояние `offline`; окно, диктовка и остальные функции работают как обычно. Автоматических повторов и телеметрии нет.
- Раздел «О программе» показывает версию из собранного бинарника, переключатель, состояние проверки, кнопку «Проверить обновления», доступную версию и кнопку «Открыть страницу выпуска». Кнопка «Скачать и установить» появляется только если в выпуске есть пригодный `.exe`-ассет из GitHub Releases.
- Установка только с явного согласия: нажатие «Скачать и установить» показывает второй шаг «Подтвердить установку»; бэкенд дополнительно требует аргумент `confirmed = true`. Скачиваются только адреса `https://github.com/<owner>/<repo>/releases/download/...` с именем файла, очищенным от опасных символов и query-строки. Установщик сохраняется в кэш приложения и запускается через `ShellExecuteW` с обычным интерфейсом NSIS; тихие ключи (`/S`) не передаются, приложение не закрывается и не перезапускается само.
- Check and installation failures are returned from Rust as fixed codes (`unauthorized`, `not_found`, `http`, `offline`, `unsupported_release`, `confirmation_required`, etc.); the UI localizes them via `t(ru,en)`, so English diagnostics never leak into the Russian UI.
- The persisted toggle lives in `settings.sqlite` (`updates.enabled`, on by default). When it is off the command returns `disabled` **before** any network request. The startup check runs after the first paint on a Rust blocking worker (`spawn_blocking`) with 5 s resolve/connect/send and 8 s receive timeouts. Offline, DNS, TLS and timeout failures become `offline`; the window, dictation and everything else keep working. There are no automatic retries or telemetry. The About page shows the compiled version, the toggle, status, a check button, the offered version and an “Open release page” button. “Download and install” is shown only when the release has a usable `.exe` asset hosted on GitHub Releases. Installation requires a second confirmation step in the UI and `confirmed = true` in the backend; only `https://github.com/<owner>/<repo>/releases/download/...` URLs are accepted, the file name is sanitized, the installer is saved to the app cache and started interactively through `ShellExecuteW` with no `/S` flag. The app neither closes nor restarts itself.

### Закрытый репозиторий и токен / Private repository and token

Пока репозиторий закрыт, GitHub отвечает `404` без авторизации (репозиторий скрыт) и требует токен для чтения выпусков и ассетов. Укажите токен только на чтение в переменной окружения процесса `SCRIBADEMON_UPDATE_TOKEN` перед запуском приложения. Подойдёт fine-grained token с правом чтения содержимого репозитория (Releases/Contents read-only) или классический токен с областью `repo`. Токен не входит в сборку, не хранится в настройках и не записывается в журнал; он добавляется только в заголовок `Authorization: Bearer ...` запросов к GitHub. Без токена закрытый репозиторий даёт код `not_found` (404), с неверным или просроченным токеном — `unauthorized` (401/403); интерфейс показывает локализованное пояснение. После публикации репозитория или выпуска токен не нужен. Ассеты закрытого выпуска скачиваются с тем же заголовком; если GitHub перенаправит загрузку на другой узел, поведение зависит от WinHTTP.

While the repository is private, GitHub answers `404` without authorization and requires a token to read releases and assets. Set a read-only token in the process environment variable `SCRIBADEMON_UPDATE_TOKEN` before launching the app (fine-grained token with read-only repository contents/releases, or a classic token with `repo`). The token is not bundled, not stored in settings and not logged; it is sent only in the `Authorization: Bearer ...` header to GitHub. Without a token a private repository yields the `not_found` code (404); a wrong or expired token yields `unauthorized` (401/403). The UI shows a localized explanation. Once the repository or release is public no token is needed. Private release assets are downloaded with the same header; if GitHub redirects the download to another host, WinHTTP's redirect handling applies.

## Проверка на тестовом выпуске без публикации проекта / Testing with a test release without publishing the project

1. Создайте отдельный **закрытый** репозиторий для теста, например `ScribaDemon-updates-test`, и опубликуйте в нём обычный (не draft и не prerelease) выпуск с тегом выше текущей версии, например `v9.9.9`. Можно приложить безвредный `ScribaDemon_9.9.9_x64-setup.exe` (если проверяется только предложение обновления, не запускайте его) или не прикладывать ассеты — тогда кнопка установки не появится, а откроется страница выпуска.
2. Перед запуском приложения задайте переменные окружения (PowerShell): `$env:SCRIBADEMON_UPDATE_REPO = 'ВАШ_ЛОГИН/ScribaDemon-updates-test'` и `$env:SCRIBADEMON_UPDATE_TOKEN = '<токен только на чтение>'` (для публичного тестового репозитория токен не нужен). Запустите `ScribaDemon.exe` из этой же консоли.
3. Откройте «О программе»: должна появиться версия `v9.9.9` и кнопка установки/страницы выпуска. Переключите проверку, перезапустите и убедитесь, что настройка сохранилась. После снятия переменных окружения приложение снова смотрит на основной репозиторий.
4. Основной проект не публикуется, теги и выпуски в нём не создаются: тестовый репозиторий остаётся закрытым и не связан с релизом проекта.

1. Create a separate **private** test repository, for example `ScribaDemon-updates-test`, and publish a normal (not draft, not prerelease) release with a tag above the current version, for example `v9.9.9`. Attach a harmless `ScribaDemon_9.9.9_x64-setup.exe` (if only the offer is being checked, do not run it) or omit assets — then the install button is hidden and the release page is opened instead.
2. Set `SCRIBADEMON_UPDATE_REPO` to `YOUR_ACCOUNT/ScribaDemon-updates-test` and, for a private repository, `SCRIBADEMON_UPDATE_TOKEN` to a read-only token in the PowerShell session, then start the app from that session.
3. On the About page the `v9.9.9` offer should appear. Toggle the check, restart and confirm the setting persisted. Remove the variables to return to the main repository.
4. Nothing is published in the main project and no tags or releases are created there; the test repository stays private and separate.

Автоматический эквивалент без сети — тесты с подставными payload-ами в `src-tauri/tests/updates.rs`. The network-free automated equivalent is the mocked-payload tests in `src-tauri/tests/updates.rs`.

## Автоматические проверки / Automated checks

```powershell
npm run build
node --test "tests/*.test.mjs" "tools/bench/*.test.mjs"
$env:TEMP = "$PWD\.tmp"; $env:TMP = "$PWD\.tmp"
$env:CARGO_PROFILE_DEV_DEBUG = '0'; $env:CARGO_INCREMENTAL = '0'
cargo test --manifest-path src-tauri/Cargo.toml --workspace --locked --all-targets
```

`tests/packaging.test.mjs` проверяет конфигурацию NSIS (`active`, `targets: ["nsis"]`, `installMode: "currentUser"`), отсутствие моделей/ресурсов/секретов в бандле, неизменность идентификатора данных и шаги CI с NSIS-сборкой, Portable-архивом и проверкой lockfile. `tests/updates.test.mjs` и `src-tauri/tests/updates.rs` проверяют сравнение версий, решение по подставным release payload-ам (новее/равно/старее, draft/prerelease, нет `.exe`, битый JSON, выключенная проверка), сохранение переключателя после повторного открытия базы, JSON-контракт состояния, отказ установки без подтверждения и с недоверенного URL, преобразование сетевых ошибок и то, что при выключенной проверке сетевой код не вызывается.

`tests/packaging.test.mjs` checks the NSIS configuration, absence of models/resources/secrets in the bundle, the unchanged data identifier and CI steps for the NSIS build, portable archive and lockfile check. `tests/updates.test.mjs` and `src-tauri/tests/updates.rs` cover version comparison, decisions on mocked release payloads (newer/equal/older, draft/prerelease, no `.exe`, malformed JSON, disabled checks), the toggle surviving reopening the database, the JSON status contract, refusal to install without confirmation or from an untrusted URL, network error mapping and the disabled check short-circuiting before network code.

### Что остаётся непроверенным здесь / Not verified here

- Полная локальная сборка `npm run tauri -- build --bundles nsis` и запуск установщика: NSIS скачивается и работает только в Windows-окружении со сборкой, локально она не выполнялась. Проверены конфигурация и шаги CI.
- Установка, обновление поверх установленной версии, удаление и запуск Portable на реальных Windows 10 и 11 x64, сохранение настроек и моделей после перезапуска/переустановки.
- Настоящий запрос к GitHub API (включая закрытый репозиторий и токен), настоящий тестовый выпуск, скачивание и запуск NSIS-ассета. В репозитории только подставные данные и документация шагов.
- Подпись установщика, SmartScreen и поведение антивирусов. Подписи в проекте не настроены.

- A full local `npm run tauri -- build --bundles nsis` and running the installer were not performed here; only the configuration and CI steps are checked.
- Installing, upgrading over an installed version, uninstalling and running the Portable build on real Windows 10/11 x64, including settings and models surviving restart/reinstall.
- A real GitHub API request (including a private repository and token), a real test release and downloading/starting the NSIS asset; only mocked payloads and these steps exist in the repository.
- Code signing, SmartScreen and antivirus behavior; no signing is configured.
