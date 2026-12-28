# Голосовые команды

Сеанс диктовки управляется голосом на русском и английском: пунктуация, перевод строки, абзац, удаление последнего слова в предпросмотре и отмена записи. Пользователь может отключить любую команду или добавить свою. Задача — GitHub #22, пользовательская история 31.

## Порядок обработки

Распознанная речь проходит конвейер в фиксированном порядке:

1. **Голосовые команды** (`src/commands.ts`, `applyVoiceCommands`) — распознавание включённых фраз и замена их на символы, переводы строк или действия. Фраза отмены прерывает сеанс до оформления и без доставки.
2. **Оформление** (`src/transcript.ts`, `formatTranscript`) — режим дословный/стандартный/умный и словарь замен.
3. **Перевод** (`src/translation.ts`) — только при включённом переводе по раскладке и несовпадении языков.
4. **Вставка или подтверждение** (`src/recording.ts`, `deliver`) — результат попадает в поле только после этих шагов.

Предпросмотр в окне диктовки показывает текст уже после голосовых команд, поэтому пользователь видит результат команд до остановки записи. Команды применяются и к окончательной расшифровке, поэтому предпросмотр и вставленный текст совпадают.

## Команды по умолчанию

| Действие | Русские фразы | Английские фразы | Результат |
|---|---|---|---|
| Запятая | запятая | comma | `,` |
| Точка | точка | period, full stop | `.` |
| Восклицательный знак | восклицательный знак, восклицательный | exclamation mark, exclamation | `!` |
| Вопросительный знак | вопросительный знак | question mark | `?` |
| Открывающая скобка | открывающая скобка | open bracket | `(` |
| Закрывающая скобка | закрывающая скобка | close bracket | `)` |
| Кавычки | кавычки | quotes | `"` |
| Новая строка | новая строка, с новой строки | new line, newline | перевод строки |
| Новый абзац | новый абзац | new paragraph | пустая строка |
| Удалить слово | удали слово, удали последнее слово | delete word, delete last word | удаляет предшествующее слово |
| Отмена диктовки | отмени запись, отмени диктовку | cancel dictation, cancel recording | отменяет активную запись |

Фразы сопоставляются целыми словами без учёта регистра; более длинные фразы имеют приоритет. Русские и английские фразы живут в одном списке, поэтому команда работает на обоих языках.

## Настройки

Раздел «Диктовка» → «Голосовые команды» (`src/CommandSettings.tsx`):

- переключатель включает и выключает команду;
- выключенная команда не распознается — её фразы остаются в тексте обычными словами;
- фразы редактируются списком через запятую;
- пользовательские команды добавляются (действие, символ, фразы) и удаляются; стандартные только отключаются;
- настройки хранятся в `localStorage` под ключом `scribademon.commands`, как остальные настройки оформления, с проверкой формата при чтении (`readCommands`);
- при загрузке сохранённые выключенные команды и пользовательские фразы сохраняются, а новые стандартные команды добавляются автоматически (`mergeCommands`).

Отправка сообщений голосом не реализована и не включается: доставка текста происходит только по явному действию пользователя («Вставить», подтверждение смены выделения). Отключенные команды и любые фразы вида «отправь сообщение» остаются обычным текстом.

## Проверка

Автоматические проверки:

```powershell
node --test tests/commands.test.mjs   # чистые преобразования и поведение записи
node --test "tests/*.test.mjs"        # весь набор Node
npm run build                         # tsc --noEmit + vite build
```

Покрытие (`tests/commands.test.mjs`):

- включенные команды заменяют фразы на пунктуацию, строку и абзац на обоих языках, в том числе в начале и конце текста;
- выключенные стандартные и пользовательские команды оставляют фразы текстом;
- «удали слово» удаляет ровно одно предшествующее слово в предпросмотре и в окончательном тексте, включая начало и середину;
- фраза отмены отменяет активную запись в предпросмотре, а в окончательной расшифровке прерывает конвейер до оформления, перевода, вставки и записи в историю;
- команды применяются до словаря, оформления, перевода, доставки и истории;
- произвольная пользовательская команда применяется наравне со стандартными;
- выключенные фразы остаются текстом, пустой ввод не меняется, автоматической отправки сообщения нет;
- сохранённые выключенные команды и пользовательские фразы переживают перезагрузку настроек, новые стандартные команды добавляются к ним.

Ручной сценарий (граница приложения): начать диктовку, произнести «привет запятая мир новая строка вторая строка» — в предпросмотре появляется `привет, мир` и перевод строки; произнести «отмени запись» — запись отключается без вставки. В разделе «Голосовые команды» выключить запятую, повторить диктовку — фраза «запятая» остаётся текстом.

## English

A dictation session is controlled by voice in Russian and English: punctuation, line breaks, paragraphs, deleting the last word from the preview, and cancelling the recording. The user can disable any command or add a custom one. This implements GitHub issue #22 and user story 31.

### Processing order

Recognized speech goes through a fixed pipeline:

1. **Voice commands** (`src/commands.ts`, `applyVoiceCommands`) — enabled phrases are replaced with punctuation, line breaks, or actions. The cancel phrase stops the session before formatting and without delivery.
2. **Formatting** (`src/transcript.ts`, `formatTranscript`) — literal/standard/smart mode and dictionary replacements.
3. **Translation** (`src/translation.ts`) — only when layout translation is enabled and the languages differ.
4. **Insertion or confirmation** (`src/recording.ts`, `deliver`) — the result reaches the field only after these steps.

The dictation preview already shows text after voice commands, so the user sees the command result before stopping the recording. Commands also apply to the final transcript, so the preview and the inserted text match.

### Default commands

| Action | Russian phrases | English phrases | Result |
|---|---|---|---|
| Comma | запятая | comma | `,` |
| Period | точка | period, full stop | `.` |
| Exclamation mark | восклицательный знак, восклицательный | exclamation mark, exclamation | `!` |
| Question mark | вопросительный знак | question mark | `?` |
| Open bracket | открывающая скобка | open bracket | `(` |
| Close bracket | закрывающая скобка | close bracket | `)` |
| Quotes | кавычки | quotes | `"` |
| New line | новая строка, с новой строки | new line, newline | line break |
| New paragraph | новый абзац | new paragraph | blank line |
| Delete word | удали слово, удали последнее слово | delete word, delete last word | removes the preceding word |
| Cancel dictation | отмени запись, отмени диктовку | cancel dictation, cancel recording | cancels the active recording |

Phrases are matched as whole words, case-insensitively; longer phrases take priority. Russian and English phrases live in one list, so a command works in both languages.

### Settings

Dictation → Voice commands (`src/CommandSettings.tsx`):

- the switch enables and disables a command;
- a disabled command is not recognized — its phrases remain ordinary text;
- phrases are edited as a comma-separated list;
- custom commands are added (action, symbol, phrases) and removed; built-in commands can only be disabled;
- settings are stored in `localStorage` under `scribademon.commands`, like the other formatting settings, and are validated when read (`readCommands`);
- on load, saved disabled commands and custom phrases are kept, while new built-in commands are added automatically (`mergeCommands`).

Sending messages by voice is not implemented and is not enabled: text is delivered only through an explicit user action («Insert», selection-change confirmation). Disabled commands and any phrases like “send a message” remain ordinary text.

### Verification

Automated checks:

```powershell
node --test tests/commands.test.mjs   # pure transformations and recording behavior
node --test "tests/*.test.mjs"        # full Node suite
npm run build                         # tsc --noEmit + vite build
```

Coverage (`tests/commands.test.mjs`):

- enabled commands replace phrases with punctuation, line and paragraph breaks in both languages, including at the start and end of text;
- disabled built-in and custom commands leave phrases as text;
- “delete word” removes exactly one preceding word in both the preview and the final text, including at the start and in the middle;
- the cancel phrase cancels the active recording in the preview and, in the final transcript, stops the pipeline before formatting, translation, delivery and history;
- commands run before dictionary, formatting, translation, delivery and history;
- an arbitrary custom command works like a built-in one;
- disabled phrases stay text, empty input is unchanged, and no automatic message sending occurs;
- saved disabled commands and custom phrases survive a settings reload, and new built-in commands are appended to them.

Manual scenario (application boundary): start dictation and say “привет запятая мир новая строка вторая строка” — the preview shows `привет, мир` and a line break; say “отмени запись” — recording turns off without insertion. On the Voice commands page disable the comma and repeat — the phrase “запятая” stays text.
