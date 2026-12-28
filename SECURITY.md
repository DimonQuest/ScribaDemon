# Политика безопасности / Security policy

## Поддерживаемые версии / Supported versions

Кандидат 1.0.0 и последующие исправления в линии 1.0.x. Более ранних публичных выпусков нет. / Release candidate 1.0.0 and subsequent 1.0.x fixes. There are no earlier public releases.

## Сообщение об уязвимости / Reporting a vulnerability

Не создавайте публичную задачу (issue) для уязвимости. / Do not open a public issue for a vulnerability.

- После открытия репозитория используйте приватное сообщение GitHub Security Advisory («Report a vulnerability»). / Once the repository is public, use GitHub Security Advisory private reporting ("Report a vulnerability").
- Пока репозиторий закрыт или приватный канал недоступен, свяжитесь с владельцем проекта **DimonQuest** через GitHub и передайте детали приватно. / While the repository is private or no private channel is available, contact the project owner **DimonQuest** via GitHub and share details privately.
- Укажите версию, шаги воспроизведения, ожидаемое и наблюдаемое поведение. Не прикладывайте аудио, тексты диктовок, ключи API, токены и другие личные данные. / Include the version, reproduction steps, expected and observed behavior. Do not attach audio, dictation transcripts, API keys, tokens or other personal data.

Мы подтвердим получение по возможности быстро и сообщим, когда исправление станет доступно. Публичное раскрытие — только по согласованию с сообщившим. / We will acknowledge receipt as soon as practical and tell you when a fix is available. Public disclosure only by agreement with the reporter.

## Область проверки / Scope

Приложение ScribaDemon для Windows: локальное хранение, шифрование DPAPI, обработка микрофона, вставка текста, внешние API, проверка и установка обновлений, установщик и Portable. / The ScribaDemon Windows application: local storage, DPAPI encryption, microphone handling, text insertion, external APIs, update checks and installation, installer and Portable.

Проблемы сторонних движков и моделей (Vosk, OPUS-MT, faster-whisper, GigaAM, whisper.cpp) следует сообщать их авторам, если уязвимость не вызвана интеграцией в ScribaDemon. / Report issues in third-party engines and models (Vosk, OPUS-MT, faster-whisper, GigaAM, whisper.cpp) to their authors unless caused by the ScribaDemon integration.

## Известные ограничения / Known limitations

- Подпись кода не настроена; SmartScreen и антивирусы могут предупреждать о сборке. / Code signing is not configured; SmartScreen and antivirus products may warn about the build.
- Обновления загружаются только с адресов `https://github.com/<owner>/<repo>/releases/download/...` после явного подтверждения, но приложение не проверяет отдельную подпись или хэш установщика. / Updates are downloaded only from `https://github.com/<owner>/<repo>/releases/download/...` after explicit confirmation, but the app does not verify a separate installer signature or hash.
- Модели и локальный переводчик подготавливаются отдельно и не входят в установщик; используйте только доверенные файлы. / Models and the local translator are prepared separately and are not bundled; use trusted files only.
- Приложение не читает содержимое полей паролей и не вставляет текст в них автоматически. / The app does not read password fields or insert text into them automatically.

Сведения о данных и приватности — в [PRIVACY.md](PRIVACY.md), о готовности версии — в [отчёте](docs/release-readiness.md). / See [PRIVACY.md](PRIVACY.md) for data and privacy, and the [release-readiness report](docs/release-readiness.md) for version status.
