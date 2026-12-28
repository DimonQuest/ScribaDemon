# Внешние API

По умолчанию распознавание, перевод и улучшение текста выполняются локально. В разделе «Внешние API» каждую из трёх операций можно независимо переключить на собственный сервис. Для каждой операции задаются адрес, модель и ключ; ключ необязателен для локальных серверов LM Studio и Ollama.

## Поддерживаемые операции

| Операция | Запрос | Что отправляется |
|---|---|---|
| Распознавание речи | `POST {адрес}/audio/transcriptions` | WAV 16 кГц, моно, PCM16; имя модели и необязательный код языка из выбранной папки модели |
| Перевод | `POST {адрес}/chat/completions` | только текст расшифровки и языки направления в системной инструкции |
| Улучшение текста | `POST {адрес}/chat/completions` | только текст после словаря |
| Проверка подключения | `GET {адрес}/models` | ничего, кроме заголовка авторизации |

Формат запросов соответствует OpenAI-совместимому API. Адрес можно указывать с версией (`http://127.0.0.1:1234/v1`) или без неё (`http://127.0.0.1:1234`): адрес без пути автоматически получает `/v1`. Если используется шлюз с собственным префиксом, укажите полный путь, например `https://gateway.example/openai/v1`. Удалённый сервис обязан использовать `https://`, иначе ключ, аудио и текст пошли бы по сети открыто; `http://` разрешён только для локальных адресов `127.0.0.1`, `localhost` и `[::1]`.

| Сервис | Поддерживаемые операции |
|---|---|
| OpenAI-совместимый API | Все три операции, если сервер предоставляет соответствующую модель и конечную точку. Для распознавания нужна модель Whisper-совместимого типа |
| LM Studio | `/v1/models` и `/v1/chat/completions` для перевода и улучшения текста. Распознавание речи работает только если ваш сервер публикует `/v1/audio/transcriptions`; иначе оставьте распознавание локальным |
| Ollama | `/v1/models` и `/v1/chat/completions` для перевода и улучшения текста. Собственной OpenAI-совместимой конечной точки распознавания речи нет: речевые операции оставляйте локальными или используйте другой сервер |

Имя модели должно совпадать с идентификатором из `GET {адрес}/models`. Ключ передаётся только в заголовке `Authorization: Bearer …`; если поле ключа пустое, заголовок не отправляется. Сервисы с локальным адресом обычно работают без ключа.

## Ключ и приватность

- Ключ хранится в SQLite только в виде зашифрованного Windows DPAPI блоба для текущего пользователя Windows. В базе нет открытого текста ключа.
- Фронтенд получает только признак `has_key`; сам ключ никогда не возвращается в интерфейс, не попадает в состояние настроек, журналы, диагностику или отчёт. Текст ошибок и коды сбоев фиксированные и не содержат ключ или ответ сервера.
- При сохранении пустое поле ключа оставляет ранее сохранённый ключ. Чтобы удалить ключ, введите и сотрите символ (пустое значение отправляется как замена) либо задайте новый ключ.
- Локальная обработка включена по умолчанию. Внешняя операция используется только после явного переключения. Если локальный движок выбрал пользователь, сетевой запрос не строится; ошибка локальной обработки не запускает автоматическую отправку в сеть.
- При выборе внешнего сервиса локальный движок этой операции не используется. При сбое внешнего сервиса исходный текст сохраняется (для перевода и улучшения), а в интерфейсе показывается причина. Автоматического возврата к локальному обработчику или другой сети нет.
- Переводчик и улучшение текста получают только текст. Аудио отправляется только выбранной операции распознавания; если распознавание локальное, аудио не покидает компьютер.
- Пока хотя бы одна операция внешняя, в верхней панели, разделе «Диктовка» и плавающем окне показывается индикатор «Данные уходят во внешний API: …» с перечнем операций. Для локальной конфигурации индикатор пуст.

## Улучшение текста и словарь

Голосовые команды и замены словаря выполняются локально до обращения к внешнему улучшению. Если выбрано локальное улучшение, используется режим оформления и словарь целиком. Если выбрано внешнее улучшение, локальное оформление не запускается: во внешний сервис уходит текст после команд и словаря, а при ошибке сохраняется этот же текст. Так локальная ошибка словаря не приводит к сетевому запросу.

## Проверка

Автотесты используют локальный макет HTTP-сервера и внедряемый транспорт; реальные ключи и внешняя сеть не нужны:

```powershell
node --test "tests/external.test.mjs" "tests/recording.test.mjs" "tests/translation.test.mjs"
cargo test --manifest-path src-tauri/Cargo.toml --test external --locked
```

Ручная проверка с LM Studio или Ollama:

1. Запустите сервер: LM Studio — Local Server на `http://127.0.0.1:1234`, Ollama — `ollama serve` на `http://127.0.0.1:11434`; загрузите модель.
2. Откройте «Внешние API», включите только нужную операцию, укажите адрес и идентификатор модели из `/v1/models`, нажмите «Проверить подключение» — должно появиться «Соединение установлено.».
3. Сохраните настройки: в верхней панели и на странице диктовки появится индикатор внешнего API. Для перевода выберите несовпадающую раскладку поля; для улучшения — диктовку с настроенным словарём.
4. Остановите сервер и повторите диктовку: появится сообщение о недоступности внешнего API, исходный текст останется, локальный обработчик не запустится.
5. Проверьте, что после сохранения ключа файл `settings.sqlite` не содержит его открытый текст, а `external_state` возвращает только `has_key`.

## English

By default speech recognition, translation and text enhancement run locally. On the External APIs page each of the three operations can be switched independently to your own service. Each operation has an address, a model and a key; the key is optional for local LM Studio and Ollama servers.

### Supported operations

| Operation | Request | Payload |
|---|---|---|
| Speech recognition | `POST {address}/audio/transcriptions` | 16 kHz mono PCM16 WAV, model name and an optional language code from the selected model folder |
| Translation | `POST {address}/chat/completions` | transcript text only, plus the source and target languages in the system instruction |
| Text enhancement | `POST {address}/chat/completions` | text after dictionary replacements only |
| Connection probe | `GET {address}/models` | nothing but the authorization header |

The requests follow the OpenAI-compatible API. The address may include the version (`http://127.0.0.1:1234/v1`) or omit it (`http://127.0.0.1:1234`): a bare address without a path gets `/v1` appended automatically. For a gateway with its own prefix, enter the full path, for example `https://gateway.example/openai/v1`. A remote service must use `https://`; plain `http://` would expose the key, audio and text in transit and is allowed only for local addresses `127.0.0.1`, `localhost` and `[::1]`.

| Service | Supported operations |
|---|---|
| OpenAI-compatible API | All three operations when the server offers a matching model and endpoint. Speech needs a Whisper-compatible model |
| LM Studio | `/v1/models` and `/v1/chat/completions` for translation and text enhancement. Speech works only when your server exposes `/v1/audio/transcriptions`; otherwise keep speech local |
| Ollama | `/v1/models` and `/v1/chat/completions` for translation and text enhancement. It has no OpenAI-compatible speech transcription endpoint of its own: keep speech local or use another server |

The model name must match the identifier returned by `GET {address}/models`. The key is sent only in the `Authorization: Bearer …` header; an empty key sends no header. Services on local addresses usually work without a key.

### Key and privacy

- The key is stored in SQLite only as a Windows DPAPI blob encrypted for the current Windows user. The database never contains the plaintext key.
- The frontend receives only a `has_key` flag; the key itself is never returned to the UI, never placed into settings state, logs, diagnostics or reports. Error texts and failure codes are fixed and contain neither the key nor a server response body.
- On save, an empty key field keeps the previously stored key. To delete it, type and erase a character (an empty value is submitted as a replacement) or enter a new key.
- Local processing is the default. An external operation is used only after an explicit switch. When the user chose a local engine no network request is built; a local failure never triggers an automatic network call.
- When an external service is selected the local engine for that operation is not used. An external failure keeps the source text (translation and enhancement) and shows the reason. There is no automatic fallback to the local handler or to another network service.
- Translation and enhancement receive text only. Audio goes only to the selected speech-recognition operation; if recognition is local, audio never leaves the computer.
- While at least one operation is external, the top bar, the Dictation page and the floating window show an indicator "Data leaves this computer via the external API: …" listing the operations. For a local configuration the indicator is empty.

### Text enhancement and the dictionary

Voice commands and dictionary replacements run locally before any external enhancement call. With local enhancement selected, the formatting mode and the dictionary are applied as a whole. With external enhancement selected, local formatting is skipped: the service receives the text after commands and dictionary, and on failure that same text is kept. A local dictionary failure therefore never causes a network request.

### Verification

Automated tests use a local mock HTTP server and an injectable transport; no real keys or external network are needed:

```powershell
node --test "tests/external.test.mjs" "tests/recording.test.mjs" "tests/translation.test.mjs"
cargo test --manifest-path src-tauri/Cargo.toml --test external --locked
```

Manual check with LM Studio or Ollama:

1. Start the server: LM Studio — Local Server on `http://127.0.0.1:1234`, Ollama — `ollama serve` on `http://127.0.0.1:11434`; load a model.
2. Open External APIs, enable only the operation you need, enter the address and the model id from `/v1/models`, and press "Test connection" — "Connection OK." should appear.
3. Save: the indicator appears in the top bar and on the Dictation page. For translation choose a field with a different layout; for enhancement dictate with a configured dictionary.
4. Stop the server and dictate again: an external API error is shown, the source text is kept and the local handler is not started.
5. Verify that after saving a key `settings.sqlite` does not contain its plaintext and `external_state` returns only `has_key`.
