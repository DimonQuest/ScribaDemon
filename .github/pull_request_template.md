## Что изменено / What changed

<!-- Кратко опишите изменение и задачу, которую оно закрывает. / Briefly describe the change and the issue it closes. -->

Closes #

## Как проверено / How it was verified

```powershell
npm run build
node --test "tests/*.test.mjs" "tools/bench/*.test.mjs"
$env:TEMP = "$PWD\.tmp"; $env:TMP = "$PWD\.tmp"
$env:CARGO_PROFILE_DEV_DEBUG = '0'; $env:CARGO_INCREMENTAL = '0'
cargo test --manifest-path src-tauri/Cargo.toml --workspace --locked --all-targets
```

- [ ] UI-сборка и Node-тесты пройдены. / UI build and Node tests pass.
- [ ] Rust-тесты пройдены (debug, `--locked`). / Rust tests pass (debug, `--locked`).
- [ ] Результаты и среда указаны в описании. / Results and environment are stated above.

## Наблюдаемое поведение / Observable behavior

<!-- Что пользователь видит до и после. Для ручных сценариев — воспроизводимые шаги. / What the user sees before and after. For manual scenarios, reproducible steps. -->

## Риски / Risks

- [ ] Нет новых моделей, аудио, ключей, секретов и пользовательских данных в репозитории. / No models, audio, keys, secrets or user data added to the repo.
- [ ] Нет скрытой сетевой отправки и записи текстов диктовок в журналы. / No hidden network sending or transcript logging.
- [ ] Лицензии новых зависимостей проверены. / Licenses of new dependencies were reviewed.
- [ ] Изменение не снижает сохранность текста и не ослабляет проверку адресата вставки. / The change does not weaken text preservation or insertion-target checks.
- [ ] Документация RU/EN обновлена, если изменилось поведение. / RU/EN docs are updated if behavior changed.

## Примечания для ревьюера / Reviewer notes

<!-- Что проверить особенно внимательно, какие сценарии не проверены. / What needs extra attention, which scenarios remain unverified. -->
