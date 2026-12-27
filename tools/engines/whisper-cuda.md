# Whisper tiny на RTX 3060

На синтетическом наборе [первый запуск](whisper-cuda-smoke.json) занял 4,62 с для RU и 6,93 с для EN. Повторный запуск занял 179 и 114 мс. Замер выделенной памяти процесса по счётчику WDDM после распознавания показал 239 МиБ. WER составил 75% для RU, 14,3% для EN и 36,4% для смешанной фразы. По одному примеру на режим нельзя оценить p95 или выбрать модель для выпуска. [Замеры CPU](whisper-tiny.md) проведены на тех же записях. CUDA использует float16, CPU использует int8.

Подготовьте [локальные веса и окружение Whisper](whisper-tiny.md). Для воспроизведения замера установите в это окружение версии CTranslate2 и cuBLAS, которые использовались на RTX 3060.

```powershell
& work/cache/whisper/venv/Scripts/python.exe -m pip install ctranslate2==4.9.5 nvidia-cublas-cu12==12.4.5.8
node tools/bench/run.mjs work/synthetic/clips.json tools/engines/whisper-tiny-cuda.json 1 > work/whisper-cuda.json
```

Адаптер принимает режимы `auto`, `cuda` и `cpu`. Если запрос на CUDA не удался и ответ содержит `canRetryCpu`, следующей строкой можно передать `{"retry":"cpu"}`. Адаптер обработает тот же звук из памяти и продолжит на CPU. Приложение Tauri пока использует Vosk на CPU.
