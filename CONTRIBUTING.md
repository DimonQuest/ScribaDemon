# Участие в ScribaDemon / Contributing to ScribaDemon

Спасибо за интерес к проекту. Участие возможно только при соблюдении [Кодекса поведения](CODE_OF_CONDUCT.md) и условий лицензии [GPL-3.0-only](LICENSE).

Thank you for your interest. Participation requires following the [Code of Conduct](CODE_OF_CONDUCT.md) and the [GPL-3.0-only](LICENSE) license.

## Важно / Important

- Репозиторий и выпуск 1.0 открываются только по отдельному решению владельца. Не публикуйте код, сборки, модели, ключи и пользовательские данные без его согласия. / Opening the repository and shipping 1.0 is a separate owner decision. Do not publish code, builds, models, keys or user data without the owner's consent.
- Отправляя изменение, вы соглашаетесь распространять его по GPL-3.0-only (inbound = outbound). Отдельного CLA нет. / By submitting a change you agree to license it under GPL-3.0-only (inbound = outbound). There is no separate CLA.
- Уязвимости сообщайте по [SECURITY.md](SECURITY.md), а не через публичную задачу. / Report vulnerabilities through [SECURITY.md](SECURITY.md), not a public issue.

## Среда / Environment

Нужны Windows 10/11 x64, Node.js 24, Rust stable MSVC, Visual Studio C++ Build Tools, Windows SDK и WebView2. / Requires Windows 10/11 x64, Node.js 24, Rust stable MSVC, Visual Studio C++ Build Tools, Windows SDK and WebView2.

```powershell
npm ci --no-audit --fund=false
npm run build
node --test "tests/*.test.mjs" "tools/bench/*.test.mjs"
$env:TEMP = "$PWD\.tmp"; $env:TMP = "$PWD\.tmp"
$env:CARGO_PROFILE_DEV_DEBUG = '0'; $env:CARGO_INCREMENTAL = '0'
cargo test --manifest-path src-tauri/Cargo.toml --workspace --locked --all-targets
```

Не используйте `--release` и `cargo clean` в общем рабочем окружении без необходимости. Модели, аудио, ключи, `work/cache`, `.tmp`, `node_modules`, `dist` и `target` не коммитятся. / Avoid `--release` and `cargo clean` in a shared workspace unless needed. Models, audio, keys, `work/cache`, `.tmp`, `node_modules`, `dist` and `target` are never committed.

## Правила кода / Coding rules

- Код, имена, комментарии и сообщения коммитов — на английском. Внутренние документы — на русском, пользовательская документация и README — на русском и английском. / Code, names, comments and commit messages are in English. Internal docs are in Russian; user docs and README are bilingual.
- Изменение поведения сопровождайте тестом на наблюдаемый результат (пользовательская команда → текст, черновик, ошибка, состояние). Не заменяйте проверки снимками больших файлов. / Pair behavior changes with tests of the observable result (user command → text, draft, error, state). Do not replace checks with large file snapshots.
- Сохраняйте границы данных: тексты диктовок, аудио и ключи не попадают в журналы, диагностику и отчёты; внешняя отправка — только после явного выбора пользователя; ошибка локальной обработки не включает сеть. / Keep data boundaries: transcripts, audio and keys never reach logs, diagnostics or reports; network use only follows an explicit user choice; a local failure never triggers network access.
- Новые зависимости и модели допускаются только после проверки лицензии и происхождения. Список разрешённых npm-лицензий и политика Cargo (`src-tauri/deny.toml`) меняются отдельным обоснованным изменением. / New dependencies and models require a license and provenance review. The approved npm licenses and the Cargo policy (`src-tauri/deny.toml`) change only with an explicit rationale.
- Не заявляйте о проверенном там, где измерений не было: помечайте цели, замеры и непроверенные сценарии раздельно, как в [отчёте о готовности](docs/release-readiness.md). / Do not claim verification without measurements: label targets, measurements and unverified scenarios separately, as in the [release-readiness report](docs/release-readiness.md).

## Процесс / Process

1. Создайте задачу по шаблону или обсудите изменение с владельцем. / Open an issue from a template or discuss the change with the owner.
2. Сделайте отдельную ветку и небольшое сфокусированное изменение. / Use a separate branch and a small focused change.
3. Добавьте или обновите тесты и документацию, затем выполните проверки выше. / Add or update tests and docs, then run the checks above.
4. Откройте Pull Request по шаблону, укажите задачу, команды проверок и результаты. Для аппаратных и ручных сценариев приложите воспроизводимые шаги и среду. / Open a Pull Request from the template with the issue, commands and results. For hardware and manual scenarios include reproducible steps and the environment.
5. Изменения, затрагивающие лицензию, приватность, формат данных или установщик, требуют явного решения владельца. / Changes touching licensing, privacy, data formats or the installer need an explicit owner decision.
