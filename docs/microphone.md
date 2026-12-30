# Микрофон и локальная диктовка

В «Диктовке» или «Микрофоне» выберите устройство. Для проверки уровня нажмите «Проверить микрофон», произнесите фразу и завершите проверку. Этот режим измеряет уровень без накопления записи. При отсутствии сигнала разрешите доступ к микрофону для классических приложений в параметрах Windows и обновите список.

Для распознавания выберите папку модели: для профиля Lite это распакованная модель Vosk с файлами am/final.mdl и conf/model.conf, для профиля Balanced — папка GigaAM с файлом v3_ctc.ckpt (русский язык). Язык задаётся моделью. В отладочной сборке список включает локальные модели из [стенда испытаний](../tools/engines/README.md). Для обычной сборки положите проверенные библиотеки Vosk 0.3.45 x64 (libvosk.dll, libgcc_s_seh-1.dll, libstdc++-6.dll и libwinpthread-1.dll) в подпапку vosk рядом с исполняемым файлом. Balanced дополнительно требует локальные Python-окружение и `tools/gigaam/worker.py`: воркер один раз загружает модель (несколько секунд), затем распознаёт запись после остановки (без потокового предпросмотра). Установщик пока не добавляет библиотеки и модели автоматически.

«Начать диктовку» включает захват. «Остановить и распознать» освобождает микрофон и запускает распознавание в отдельном потоке. Результат можно выделить и скопировать. При отмене, сворачивании приложения или переходе в другой раздел активная запись сбрасывается. После остановки отмена скрывает запоздалый результат, уже запущенное вычисление заканчивается в фоне. Аудио хранится в памяти, максимум 30 минут. При превышении лимита запись сбрасывается. Формат ввода Windows должен быть float32 или PCM16.

Если во время диктовки переключиться в другое приложение, захват останавливается, а уже записанный фрагмент сохраняется в черновике исходного места ввода и не вставляется в новое поле. На страницах «Главная», «Диктовка» и «Микрофон» доступна панель черновика места с правкой, «Продолжить», «Вставить» и «Удалить»; микрофон остаётся выключенным до явного запуска. Подробности и ограничения — в [описании черновиков](drafts.md).

Плавающее окно микрофона полупрозрачное: прозрачность следует настройке «Внешний вид → Непрозрачность панелей». Во время диктовки текст в нём прокручивается к последним словам. Если результат не вставлен автоматически (черновик места или неподтверждённая вставка), его можно исправить прямо в этом окне — правки сохраняются в черновик места. После успешной вставки окно очищается и показывает кнопку микрофона для новой записи; у невставленного результата в заголовке панели есть кнопка микрофона, чтобы сразу начать следующую запись.

Кнопка микрофона всегда появляется у текстового курсора и перемещается вместе с ним. Окно текста открывается там же, где и раньше; его можно перетаскивать мышью за заголовок. Рядом с × в заголовке есть кнопка-закрепка 📌: нажата (перевёрнута вниз) — окно остаётся на месте (при перетаскивании закрепляется там, куда его отпустили, позиция запоминается), не нажата — окно снова следует за курсором. После закрытия окна кнопка микрофона опять появляется у курсора. В разделе «Микрофон» у «Плавающего окна» два режима: «У курсора» и «Только клавиши» (скрыть окно).

В редактируемом окне текста (невставленный результат или черновик) орфографические ошибки подчёркиваются волнистой линией по словарям Windows (русский и английский, проверка идёт офлайн, текст никуда не отправляется). Кликните по подчёркнутому слову — под текстом появятся варианты замены; клик по варианту исправляет слово и сохраняет правку в черновик места. Смешанный русско-английский текст проверяется: латинские слова, которые русский словарь не знает, перепроверяются английским.

В разделе «Модели» рядом с профилями указан расход RAM (Lite ≈0,3 ГБ, Balanced ≈1,5 ГБ) и размер моделей на диске. Там же можно указать свою модель: поле «Своя модель: путь к папке», кнопка «Обзор…» открывает выбор папки, «Заменить модель» проверяет папку (Vosk или GigaAM) и делает её активной.

## Проверка на оборудовании

С согласия владельца устройства проверьте поступление сигнала после явного нажатия кнопки, выключение индикатора Windows при остановке и отмене, доступность другого приложения сразу после остановки, обработку отключения USB-микрофона и запрета доступа Windows. Сравните результаты двух коротких диктовок на русском и английском с соответствующими моделями. Автотесты используют синтетические буферы и не открывают устройство.

## English

In Dictation or Microphone choose an input and press Test microphone to check the level. If access fails, enable desktop microphone access in Windows and refresh the list. Select the model folder: for Lite it is an extracted Vosk model with am/final.mdl and conf/model.conf, for Balanced it is a GigaAM folder with v3_ctc.ckpt (Russian). The model determines the language. Place the trusted Vosk 0.3.45 x64 DLLs listed above in a vosk subfolder next to the executable. Debug builds also discover the local benchmark cache. Balanced additionally requires a local Python environment and `tools/gigaam/worker.py`: the worker loads the model once (several seconds) and transcribes after Stop without streaming preview.

Press Start dictation, speak, then Stop and transcribe. Select the resulting text to copy it. Audio stays in memory. Cancel, leaving this screen, minimizing or reaching the 30-minute limit discards the active recording. Cancelling during recognition suppresses the result while the computation finishes. Windows input formats supported are float32 and PCM16.

Switching to another application during dictation stops the capture and saves the recorded fragment to the draft of its original input place; nothing is inserted into the new field. Home, Dictation and Microphone show the place draft panel with editing, Continue, Insert and Delete; the microphone stays off until an explicit start. See [drafts](drafts.md) for behavior and limits.

The floating microphone window is semi-transparent and follows Appearance → Panel opacity. While dictating, its text scrolls to the latest words. A result that was not inserted automatically (a place draft or an unconfirmed insertion) can be edited right in that window; edits are saved to the place draft. After a successful insertion the window clears and shows the microphone button for a new recording; an undelivered result keeps a microphone button in the panel header so the next recording can start immediately.

The microphone button always appears at the text cursor and moves with it. The transcript window opens next to the caret as before and can be dragged by its header. A 📌 pin button next to × in the header pins the window in place: pressed (rotated down) — it stays where it is (dragging moves and keeps it there; the position is remembered), not pressed — the window follows the cursor again. After the window is closed the microphone button reappears at the cursor. The Floating window section on the Microphone page has two modes: «У курсора» (At caret) and «Только клавиши» (Keyboard only, hides the window).

In the editable transcript window (an undelivered result or a draft) spelling mistakes are underlined with a wavy line using the offline Windows dictionaries (Russian and English; the text never leaves the machine). Click an underlined word to see replacement suggestions under the text; clicking a suggestion fixes the word and stores the edit in the place draft. Mixed Russian/English text is supported: Latin words the Russian dictionary does not know are re-checked with the English one.

The Models section shows RAM use next to the profiles (Lite ≈0.3 GB, Balanced ≈1.5 GB) and model sizes on disk. It also accepts a custom model folder: the "Custom model: folder path" field, the "Browse…" button, and "Use this model" validates the Vosk or GigaAM folder and makes it active.

## Горячие клавиши

Нажмите и отпустите правый Ctrl для запуска или завершения диктовки. Короткое нажатие (до 300 мс) срабатывает после окна 450 мс; быстрые двойные нажатия считаются одним переключателем. Esc отменяет сеанс. В разделе «Горячие клавиши» можно отключить обработку клавиш, включить запись при удержании правого Ctrl дольше 400 мс или назначить F6–F11 отдельно либо с Ctrl, Alt или Shift. Сочетания проверяются через регистрацию в Windows. Конфликты внутри конкретного редактора Windows не обнаруживает. Win+H остаётся системным.

При захвате значок в трее меняется на красную точку. Основное окно при вызове из трея не получает фокус. Чтобы увидеть результат, откройте приложение. Проверьте копирование и вставку через Ctrl+C и Ctrl+V в тестовом документе, отсутствие записи после Esc, отказ назначения уже зарегистрированного сочетания и отключение после перезапуска. Проверка на клавиатуре и микрофоне требует явного запуска пользователем.

## Keyboard shortcuts

Tap and release right Ctrl to start or stop; a short tap fires after a 450 ms pairing window and quick double taps count as one toggle. Esc cancels an active session. Use Shortcuts to disable global controls, enable right Ctrl push-to-talk (400 ms), or select F6–F11 alone or with Ctrl, Alt or Shift. Windows detects conflicts with other registered global shortcuts. Application-local shortcuts may still conflict. Win+H remains unchanged. A red tray dot indicates active capture. Open the window to view the result.
