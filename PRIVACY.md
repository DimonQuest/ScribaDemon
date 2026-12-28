# Приватность / Privacy

ScribaDemon — локальное приложение для диктовки. По умолчанию распознавание, перевод, оформление, черновики и история выполняются на компьютере пользователя. / ScribaDemon is a local dictation app. By default recognition, translation, formatting, drafts and history stay on the user's computer.

## Что хранится / What is stored

- **Настройки** — `settings.sqlite` в `%LOCALAPPDATA%\io.github.dimonquest.scribademon`: выбор модели, микрофона, языка, оформления, перевод, внешние API, проверка обновлений, а также запись о прохождении мастера первого запуска (таблица `onboarding`). / **Settings** — `settings.sqlite` under `%LOCALAPPDATA%\io.github.dimonquest.scribademon`: model, microphone, language, formatting, translation, external APIs, update checks, and the first-run wizard record (the `onboarding` table).
- **Переключатели приватности** — «История диктовок», «Инкогнито» и «Телеметрия» хранятся в таблице `privacy` файла `history.sqlite` (не в `settings.sqlite`). / **Privacy switches** — dictation history, incognito and telemetry live in the `privacy` table of `history.sqlite` (not in `settings.sqlite`).
- **Черновики** — `drafts.sqlite` рядом: тексты и подписи мест ввода, зашифрованные Windows DPAPI для текущего пользователя; срок хранения по умолчанию 7 дней. / **Drafts** — `drafts.sqlite` alongside: texts and input-place labels encrypted with Windows DPAPI for the current user; default retention is 7 days.
- **История** — `history.sqlite`: последние 50 завершённых результатов, также зашифрованные DPAPI; её можно отключить или очистить (очистка доступна и при выключенной истории/инкогнито). / **History** — `history.sqlite`: the latest 50 finished results, also DPAPI-encrypted; it can be disabled or cleared (clearing remains available while history is off or incognito is on).
- **Ключи внешних API** — только в зашифрованном виде в `settings.sqlite`; в интерфейс, журналы и диагностику ключ не возвращается. / **External API keys** — encrypted in `settings.sqlite` only; the key is never returned to the UI, logs or diagnostics.
- **Интерфейс** — выбранные язык, тема, прозрачность, команды/оформление, путь модели, устройство и зеркало состояния мастера первого запуска хранятся в локальном профиле WebView2 (`localStorage`). / **UI** — chosen language, theme, opacity, commands/formatting settings, model path, device and the first-run wizard mirror are kept in the local WebView2 profile (`localStorage`).

Аудио по умолчанию не сохраняется; оно находится в памяти во время сеанса. Тексты диктовок не записываются в технические журналы и диагностику. / Audio is not saved by default; it lives in memory during the session. Dictation transcripts are not written to technical logs or diagnostics.

## Инкогнито и телеметрия / Incognito and telemetry

- **Инкогнито** исключает запись черновиков и истории на диск. Черновики живут только в памяти процесса до выхода из приложения. / **Incognito** prevents drafts and history from being written to disk. Drafts live only in process memory until the app exits.
- **Телеметрия** по умолчанию выключена. Переключатель только сохраняет выбор: канал отправки телеметрии в приложении не реализован, приложение не отправляет аналитику и не содержит рекламных или сторонних SDK. / **Telemetry** is off by default. The switch only persists the choice: no telemetry sender exists in the app, and it contains no analytics, ads or third-party SDKs.

## Сеть / Network

- Локальный режим не обращается к сети. Приложение не отправляет аудио, тексты или ключи без явного выбора пользователя. / Local mode makes no network requests. The app sends no audio, text or keys without an explicit user choice.
- Если пользователь включает внешнюю операцию, ей уходит только необходимое: для распознавания — аудио, для перевода и улучшения — текст; адрес, модель и ключ задаёт пользователь. Индикатор показывает, что данные покидают компьютер. / If the user enables an external operation, only what it needs is sent: audio for recognition, text for translation and enhancement; the user supplies the address, model and key. An indicator shows that data leaves the computer.
- Проверка обновлений обращается к `https://api.github.com/repos/<owner>/<repo>/releases/latest`; её можно отключить, тогда запрос не создаётся. Необязательный токен `SCRIBADEMON_UPDATE_TOKEN` читается из переменной окружения, не входит в сборку и не сохраняется. / Update checks request `https://api.github.com/repos/<owner>/<repo>/releases/latest`; they can be disabled, in which case no request is made. The optional `SCRIBADEMON_UPDATE_TOKEN` is read from the environment, never bundled or stored.
- Адрес GitHub и загруженный установщик обрабатываются как обычные сетевые данные; при установке требуется отдельное подтверждение. / The GitHub address and downloaded installer are ordinary network data; installation requires a separate confirmation.

## Диагностика / Diagnostics

Отчёт для GitHub Issues содержит только разрешённые технические поля: устройство, память, скорость, задержку, состояние микрофона. Тексты, аудио, имена файлов и ключи в него не входят. / The GitHub Issues report contains only allowlisted technical fields: device, memory, speed, latency and microphone state. Transcripts, audio, file names and keys are not included.

## Контакты / Contact

Вопросы о приватности — через GitHub к владельцу проекта **DimonQuest**. Уязвимости — по [SECURITY.md](SECURITY.md). / Privacy questions — via GitHub to the project owner **DimonQuest**. Vulnerabilities — see [SECURITY.md](SECURITY.md).
