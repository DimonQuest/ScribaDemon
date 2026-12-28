# История и инкогнито

Изменение #17: повторное использование завершённых диктовок и управление приватностью.

## Что реализовано

- **История диктовок** хранит последние **50** завершённых результатов в `history.sqlite`
  (папка `app_local_data_dir`) в зашифрованном виде (DPAPI, как черновики). Старые записи
  удаляются при каждой вставке, список отдаётся от новых к старым.
- Страница **«История»**: список результатов, кнопка **«Очистить историю»**, переключатель
  **«Хранить историю диктовок»** (выключение скрывает список и прекращает запись, но не
  удаляет уже сохранённое; очистка удаляет насовсем). Кнопка очистки остаётся доступной и
  при выключенной истории или включённом инкогнито, потому что сохранённые строки при этом
  не удаляются автоматически.
- Каждый результат можно отправить в черновик кнопкой **«В черновик»** — это способ
  повторного использования текста через существующий механизм черновиков.
- Страница **«Приватность»**: переключатели «История диктовок», «Инкогнито»,
  «Телеметрия». Они хранятся в таблице `privacy` файла `history.sqlite` (рядом с
  историей), а не в `settings.sqlite`, и переживают перезапуск.
- **Инкогнито**:
  - новые результаты не пишутся в историю (команда `add_history` не обращается к диску);
  - черновики, сохранённые в инкогнито, живут только в памяти процесса (`MemoryDrafts`,
    отрицательные идентификаторы) и исчезают при выходе — сбой или перезапуск не может
    обнажить их на диске; это же относится к независимым черновикам мест (#14), включая
    фрагменты, завершённые на смене места;
  - правка уже сохранённого на диске черновика в инкогнито отклоняется (`incognito`),
    а не записывается молча на диск;
  - список истории в инкогнито пуст, ранее сохранённые записи не удаляются и
    возвращаются после выключения инкогнито.
- **Телеметрия** по умолчанию выключена. Приложение ничего не отправляет по сети;
  переключатель только сохраняет выбор пользователя.
- В журналах и диагностике нет текста диктовок и аудио: диагностика содержит только
  технические поля (устройство, RAM, время обработки, задержка), аудио живёт только в
  оперативной памяти сеанса.

## Ограничения

- В инкогнито черновики доступны только до перезапуска — это ожидаемое поведение.
- Повторное использование — через черновик; прямая вставка истории в поле приложения
  не реализована (вне рамок #17).
- Выключение истории не очищает записи; для удаления нужна явная очистка.
- Телеметрия — только флаг настройки: канал отправки не реализован и не будет
  включён без отдельного изменения.

## Проверка

Автотесты:

```powershell
node --test "tests/*.test.mjs"
cargo test --manifest-path src-tauri/Cargo.toml --workspace --locked --all-targets
```

Поведение в приложении (наблюдаемые сценарии):

1. Диктовка → результат появляется на странице «История»; 51-я запись вытесняет самую
   старую (всего не больше 50).
2. «Очистить историю» → список пуст, после новой диктовки история пополняется заново.
3. Выключить «Хранить историю диктовок» → список скрыт, новая диктовка не появляется;
   включение возвращает ранее сохранённые записи.
4. Включить «Инкогнито» → новая диктовка не попадает в историю, черновик из расшифровки
   не появляется на странице «Черновики» после перезапуска; журналы (`%LOCALAPPDATA%`)
   не содержат текста.
5. Телеметрия выключена по умолчанию; переключатель сохраняется после перезапуска.

## English

Implemented for ticket #17: reuse of finished dictations and privacy controls.

- **History** keeps the newest **50** finished results encrypted at rest (DPAPI, same as
  drafts) in `history.sqlite`; older rows are trimmed on every insert, newest first.
- **History page**: list, «Clear history» button, and a «Keep dictation history» switch.
  Switching off hides the list and stops recording but keeps stored rows; clearing
  deletes them permanently. The clear button stays available while history is off or
  incognito is on, because stored rows are not removed automatically in those states.
- Each result can be sent to a draft («To draft») — reuse goes through the existing
  drafts mechanism.
- **Privacy page**: switches for history, incognito, and telemetry, persisted in
  the `privacy` table of `history.sqlite` (next to the history rows), not in
  `settings.sqlite`.
- **Incognito**: new results are never written to history or disk; drafts saved while
  incognito live in process memory only (`MemoryDrafts`) and vanish on exit, so a crash
  cannot expose them; editing an on-disk draft while incognito is refused; the history
  list reads as empty until incognito is switched off (stored rows stay untouched).
  Independent place drafts (#14), including fragments finished on a place change, follow
  the same memory-only rule.
- **Telemetry** defaults to off. Nothing is ever sent anywhere; the switch only persists
  the choice.
- Logs and diagnostics contain no transcript text and no audio: diagnostics expose only
  technical fields (device, RAM, processing time, latency).

Limits: incognito drafts are session-only; reuse goes through drafts (no direct
re-insertion from history in #17); disabling history does not delete stored rows.

Verify with `node --test "tests/*.test.mjs"` and
`cargo test --manifest-path src-tauri/Cargo.toml --workspace --locked --all-targets`,
plus the manual scenarios listed above.
