export type Translate = (ru: string, en: string) => string;

const messages: Record<string, [string, string]> = {
  duplicate: [
    "Несколько микрофонов с одним именем. Переименуйте устройство в Windows.",
    "Duplicate microphone name. Rename the device in Windows."
  ],
  expired: ["Сеанс завершён. Начните заново.", "Session ended. Start again."],
  busy: ["Микрофон уже используется. Повторите попытку.", "Microphone busy. Try again."],
  format: [
    "Выберите формат 16 бит или 32 бита float в Windows.",
    "Select 16-bit or 32-bit float format in Windows."
  ],
  model: [
    "Укажите локальную папку распакованной модели Vosk.",
    "Enter the local folder of an extracted Vosk model."
  ],
  runtime: [
    "Проверьте установку библиотек Vosk рядом с приложением.",
    "Check the Vosk libraries next to the application."
  ],
  recognition: [
    "Не удалось распознать речь. Проверьте модель.",
    "Speech recognition failed. Check your model."
  ],
  limit: ["Превышено 30 минут. Запись сброшена.", "30-minute limit exceeded. Recording discarded."],
  device: [
    "Не удалось открыть или читать микрофон. Проверьте устройство.",
    "Could not open or read the microphone. Check the device."
  ],
  engine: [
    "Не удалось запустить локальный движок распознавания. Проверьте Python и воркер GigaAM.",
    "Could not start the local speech engine. Check the GigaAM Python environment and worker."
  ]
};

/** Localized capture failure text; `undefined` for errors of other layers. */
export function captureError(code: string | undefined, t: Translate): string | undefined {
  const message = code ? messages[code] : undefined;
  return message ? t(message[0], message[1]) : undefined;
}
