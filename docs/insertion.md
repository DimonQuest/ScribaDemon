# Вставка в Windows

В этой версии автоматическая вставка ограничена стандартными доступными для редактирования Unicode-полями Win32 класса Edit. Выберите модель и устройство, перейдите в поле, начните и завершите диктовку горячей клавишей. Открывать окно приложения для остановки не нужно. Подтверждённое выделение заменяется. Следующая диктовка вставляется в текущую позицию курсора. Автоматическая вставка не меняет буфер обмена, не нажимает клавиши и не отправляет сообщение.

Проверяются окно, элемент, процесс, поток, доступность, режим пароля, длина текста, границы выделения и ограничение длины. Содержимое исходного поля не считывается. Изменение выделения требует явного согласия. Подтвердите замену в приложении и в течение трёх секунд вернитесь к исходному полю. Повторное изменение выделения снова потребует подтверждения.

Если адресат не определён, изменился или недоступен, скопируйте результат вручную. При неопределённом результате сначала проверьте поле. Автоматической повторной попытки нет. Неподтверждённые результаты хранятся в оперативной памяти до удаления или выхода. Кнопка копирования явно заменяет содержимое буфера обмена.

## Ограничения

Браузеры, Telegram, RichEdit и пользовательские элементы без надёжной идентификации требуют ручной вставки. Нет проверки содержимого документа при правке той же длины. Краткая смена фокуса между проверками может остаться незамеченной. Проверка адресата и отправка сообщения Windows не атомарны. Проверка результата сверяет длину и положение курсора, не считывая текст. Управляющие символы, включая переносы строк, требуют ручной вставки. Аппаратные проверки во внешних приложениях пока не проводились.

## English

Automatic insertion currently supports standard writable Unicode Win32 Edit controls only. Start and stop dictation with the shortcut while the intended field is focused. No simulated keystrokes or clipboard changes occur during automatic insertion. If the selection changed, confirm the replacement and return to that field within three seconds. Unsupported fields, including browser editors, require manual copy. Check the target after any uncertain delivery before pasting. Unconfirmed text stays in memory until cleared or the application exits.

The target check and the write are separate Windows operations. A transient focus change or an edit of equal length may go undetected. Verification checks the resulting length and caret position without reading the original text.
