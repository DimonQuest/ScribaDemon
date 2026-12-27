# Локальный перевод RU ↔ EN

Отдельный процесс для локального перевода. Выбор направления задаёт вызывающая программа. Обработчик принимает по одной строке JSON в UTF-8 на запрос, возвращает текст, статус и время обработки в миллисекундах. Загружает только одно направление за раз. При отсутствии весов, неверной контрольной сумме или ошибке обработки сохраняет исходный текст. Только статус translated обозначает готовый перевод; при остальных статусах нужно оставить исходный текст.

## Источники и лицензии

Использованы неизменённые предобученные модели OPUS-MT группы Helsinki-NLP (Университет Хельсинки, Jörg Tiedemann и соавторы).

- [Русский → английский](https://huggingface.co/Helsinki-NLP/opus-mt-ru-en/tree/fbd6dc73284f95536648512cc21d57f19191961a), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Сохранить сведения об авторстве, ссылку на лицензию и указать возможные изменения при распространении.
- [Английский → русский](https://huggingface.co/Helsinki-NLP/opus-mt-en-ru/tree/bb09c99d180016eac6819df3dae68edb1690fdee), [Apache 2.0](https://www.apache.org/licenses/LICENSE-2.0). Сохранить лицензию и применимые уведомления при распространении.
- [Transformers](https://github.com/huggingface/transformers/blob/v4.57.6/LICENSE) — Apache 2.0. [PyTorch](https://github.com/pytorch/pytorch/blob/v2.8.0/LICENSE) — BSD с отдельными условиями зависимостей.

Весов в Git нет. Оба файла весят по 306 991 893 байта без вспомогательных файлов. Установку запускать отдельно, с сетью, из корневой папки в PowerShell. Пример для Python 3.12 x64 Windows:

~~~powershell
python -m venv work/mt-env
$py = 'work/mt-env/Scripts/python.exe'
& $py -m pip install torch==2.8.0 --index-url https://download.pytorch.org/whl/cpu
& $py -m pip install transformers==4.57.6 sentencepiece==0.2.3 sacremoses==0.1.1 psutil
& $py tools/translation/prepare.py work/mt ru-en en-ru
~~~

Дальнейшая работа без сети:

~~~powershell
$env:MT_ROOT = (Resolve-Path work/mt).Path
& $py -m unittest discover tools/translation
& $py tools/translation/measure.py $env:MT_ROOT
'{"source":"en","target":"ru","text":"Anna did not buy 15 books."}' | & $py tools/translation/worker.py $env:MT_ROOT
~~~

## Предварительный замер

Windows x64, Intel Xeon E5-2680 v4, CPU, до 4 потоков PyTorch 2.8.0. Один холодный запуск каждого направления с загрузкой процесса и проверкой SHA-256, один повтор в памяти. Максимум рабочего набора измерен по самому крупному процессу цепочки Python. Замеры не включают приложение и распознавание.

| Исходная фраза | Полученный перевод | Первый проход | Повтор | Пиковый рабочий набор |
| --- | --- | ---: | ---: | ---: |
| Анна не купила 15 книг. | Anna didn't buy 15 books. | 18 030 мс | 270 мс | 621,8 МиБ |
| Anna did not buy 15 books. | Анна не купила 15 книг. | 19 093 мс | 210 мс | 622,1 МиБ |

Оба результата сохранили смысл, имя, количество и отрицание. Оценка относится только к двум тестовым фразам. Не измерены процентили, длинные тексты, смешанная речь и смена языка при диктовке.

## Подключение к приложению

Раздел «Перевод» в ScribaDemon запускает этот же обработчик как локальный дочерний процесс. Язык речи определяется выбранной моделью Vosk, язык ввода — раскладкой поля при запуске диктовки. При совпадении языков, выключенном переводе, неизвестной раскладке или недоступном обработчике остаётся исходный текст; только статус `translated` заменяет расшифровку. Пути к Python, `worker.py` и папке моделей можно задать в настройках. Подробности и ограничения — в [документации по переводу](../../docs/translation.md).

## Application integration

The Translation section of ScribaDemon launches this same worker as a local child process. The selected Vosk model determines the speech language, and the keyboard layout of the target field sampled at dictation start determines the output language. The source text is kept when the languages match, translation is off, the layout is unknown, or the worker is unavailable; only a `translated` status replaces the transcript. Python, `worker.py`, and the models folder can be set in the app. See the [translation guide](../../docs/translation.md) for details and limitations.
