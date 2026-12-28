# Вставка в Windows

В этой версии автоматическая вставка ограничена стандартными доступными для редактирования Unicode-полями Win32 класса Edit. Выберите модель и устройство, перейдите в поле, начните и завершите диктовку горячей клавишей. Открывать окно приложения для остановки не нужно. Подтверждённое выделение заменяется. Следующая диктовка вставляется в текущую позицию курсора. Автоматическая вставка не меняет буфер обмена, не нажимает клавиши и не отправляет сообщение.

Проверяются окно, элемент, процесс, поток, доступность, режим пароля, длина текста, границы выделения и ограничение длины. Содержимое исходного поля не считывается. Изменение выделения требует явного согласия. Подтвердите замену в приложении и в течение трёх секунд вернитесь к исходному полю. Повторное изменение выделения снова потребует подтверждения.

Если адресат не определён, изменился или недоступен, скопируйте результат вручную. При неопределённом результате сначала проверьте поле. Автоматической повторной попытки нет. Неподтверждённые результаты хранятся в оперативной памяти до удаления или выхода. Кнопка копирования явно заменяет содержимое буфера обмена.

Кнопка «Вставить» у черновика места (#14) проверяет место повторно и пишет только в поле этого места. Если поле в фокусе сейчас, адресат фиксируется заново. Если фокус в окне ScribaDemon, используется адресат, снятый, пока место было в фокусе; после подтверждения вернитесь в исходное поле в течение трёх секунд. Проверка адресата включает и место ввода (#15): перед чтением и записью место (чат, вкладка, документ) вычисляется заново и сравнивается с ключом, для которого готовилась вставка; смена чата, вкладки или документа в том же окне при том же Win32-элементе переводит вставку в `manual`. Для браузеров, Telegram, RichEdit и других полей без надёжной поддержки автоматическая вставка не выполняется — текст остаётся в черновике и предлагается для копирования. После успешной вставки черновик места удаляется; при `manual`, `unknown` и `confirm` он сохраняется.

## Ограничения

Браузеры, Telegram, RichEdit и пользовательские элементы без надёжной идентификации требуют ручной вставки. Нет проверки содержимого документа при правке той же длины. Краткая смена фокуса между проверками может остаться незамеченной. Проверка адресата и отправка сообщения Windows не атомарны. Проверка результата сверяет длину и положение курсора, не считывая текст. Управляющие символы, включая переносы строк, требуют ручной вставки. Аппаратные проверки во внешних приложениях пока не проводились.

## English

Automatic insertion currently supports standard writable Unicode Win32 Edit controls only. Start and stop dictation with the shortcut while the intended field is focused. No simulated keystrokes or clipboard changes occur during automatic insertion. If the selection changed, confirm the replacement and return to that field within three seconds. Unsupported fields, including browser editors, require manual copy. Check the target after any uncertain delivery before pasting. Unconfirmed text stays in memory until cleared or the application exits.

The target check and the write are separate Windows operations. A transient focus change or an edit of equal length may go undetected. Verification checks the resulting length and caret position without reading the original text.

The **Insert** action on a place draft (#14) verifies the place again and writes only into that place. With the field focused the target is captured afresh; with the ScribaDemon window focused a target captured while the place was focused is used after confirmation and returning to the original field within three seconds. The target check includes the input place (#15): before every read and write the place (chat, tab or document) is computed again and compared with the key the insertion was prepared for; switching chats, tabs or documents in the same window with the same Win32 control turns the insertion into `manual`. Browsers, Telegram, RichEdit and other fields without reliable support keep the text in the draft and offer copying instead. A successful insertion deletes the place draft; `manual`, `unknown` and `confirm` results keep it.
