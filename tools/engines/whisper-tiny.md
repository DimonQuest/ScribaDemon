# Whisper tiny на CPU

Использованы [faster-whisper 1.2.1 (MIT)](https://github.com/SYSTRAN/faster-whisper/blob/v1.2.1/LICENSE)
и [многоязычные веса Systran/faster-whisper-tiny (MIT)](https://huggingface.co/Systran/faster-whisper-tiny/tree/d90ca5fe260221311c53c58e660288d3deb8d356).
У адаптера задан режим INT8. Для русской и английской речи задан язык, для остальных файлов включено определение языка.

## Результаты

[Проверочный прогон](whisper-smoke.json) на Intel Xeon E5-2680 v4, Python 3.12.13, CTranslate2 4.9.5 и PyAV 19.1.0.
Для каждого WAV выполнено одно измерение с загрузкой модели и одно после прогрева. У обеих фаз совпали ошибки.

| Запись | WER | Ошибки терминов | Первый запуск, мс | После прогрева, мс |
|---|---:|---:|---:|---:|
| RU | 50,0% | 2 из 3 | 4217 | 513 |
| EN | 14,3% | 1 из 3 | 3337 | 471 |
| Смешанная | 36,4% | 1 из 2 | 4569 | 864 |
| Тишина | одно ложное слово | — | 9124 | 767 |
| Шум | нет ложных слов | — | 4514 | 830 |

Пиковый рабочий набор процесса достиг 220,7 МиБ. На двух одноязычных примерах
[Vosk](vosk-smoke.json) допустил меньше ошибок, но его английская модель выдала слово на шуме.
Whisper tiny нарушил требование к тишине. Это проверка конкретных весов на синтетических примерах.
Для выбора движка нужны естественная речь, повторные замеры, сравнение с GigaAM и оценка на GPU.

## Повторение

Из корня проекта в PowerShell 7 с Python 3.12 и Node.js. Установка зависимостей и загрузка модели требуют сети.
На стадии распознавания используются только локальные файлы. Набор записей готовится по [инструкции стенда](../bench/README.md).

~~~powershell
$ErrorActionPreference = 'Stop'
$dir = 'work/cache/whisper'
python -m venv "$dir/venv"
& "$dir/venv/Scripts/python.exe" -m pip install --cache-dir "$dir/cache" psutil==7.0.0 faster-whisper==1.2.1
if ($LASTEXITCODE) { throw 'Installation failed' }
$revision = 'd90ca5fe260221311c53c58e660288d3deb8d356'
$checksums = @{
    'config.json' = 'A73A28CDFE1C43CCC7202FA333D1F89C202477271407AE9A7F19AFA52039CAC8'
    'tokenizer.json' = 'FB7B63191E9BB045082C79FD742A3106A12C99513AB30DF4A0D47FA6CB6FD0AB'
    'vocabulary.txt' = '34CE3FE1C5041027B3F8D42912270993F986DBC4BB34CF27F951E34A1E453913'
    'model.bin' = 'DCB76C6586FC06CBDAC6DD21F14CFD129CC4CDD9DCE19BF4FFA62E59CBE6E6D1'
}
New-Item -ItemType Directory -Force "$dir/tiny" | Out-Null
foreach ($file in $checksums.Keys) {
    $target = "$dir/tiny/$file"
    if (!(Test-Path $target)) {
        Invoke-WebRequest "https://huggingface.co/Systran/faster-whisper-tiny/resolve/$revision/$file" -OutFile $target
    }
    if ((Get-FileHash $target).Hash -ne $checksums[$file]) { throw "Checksum mismatch: $file" }
}
node tools/bench/run.mjs work/synthetic/clips.json tools/engines/whisper-tiny.json 1 > work/whisper-smoke.json
~~~
