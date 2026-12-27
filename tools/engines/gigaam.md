# Проверка GigaAM v3 CTC на CPU

[Результаты прогона](gigaam-smoke.json) на Intel Xeon E5-2680 v4, Windows 10.0.26200, Python 3.12.13 и GigaAM 1.0.0.

| Запись | Холодный запуск | После прогрева | Результат в обоих режимах |
|---|---:|---:|---|
| Русская фраза, 6,26 с | 11 223 мс | 384 мс | WER 8,33%, одна ошибка на 12 слов. Все три контрольных выражения сохранены |
| Тишина | 9 982 мс | 401 мс | Ложных слов нет |
| Шум | 12 278 мс | 369 мс | Ложных слов нет |

Максимальный рабочий набор процесса Python составил 1 469 МиБ. Время холодного запуска включает создание процесса, импорт библиотек и загрузку модели. Для прогретого замера повторно обрабатывается тот же файл в том же процессе. CUDA здесь не проверялась.

Для одноязычной модели измеряем русскую фразу, тишину и шум. Английская и смешанная фразы остаются в отчёте с отметкой о пропуске. Один прогон на режим позволяет проверить запуск. Для оценки p95 нужны повторные измерения на реальном корпусе.

## Подготовка

Выполните из корня проекта в PowerShell 7. Понадобятся Python 3.12 и Git. Установка ограничена рабочей папкой. Доступ к сети требуется для подготовки окружения и скачивания весов.

~~~powershell
$ErrorActionPreference = 'Stop'
$dir = 'work/cache/giga'
python -m venv "$dir/env"
$py = "$dir/env/Scripts/python.exe"
& $py -m pip install 'psutil==7.0.0' 'torch==2.8.0' 'torchaudio==2.8.0' 'imageio-ffmpeg==0.8.2' 'gigaam @ git+https://github.com/salute-developers/GigaAM.git@323ca6982c2238f9a7dd728e769dce09e1bcb908'
if ($LASTEXITCODE) { throw 'Installation failed' }
$ffmpeg = & $py -c 'import imageio_ffmpeg;print(imageio_ffmpeg.get_ffmpeg_exe())'
Copy-Item -LiteralPath $ffmpeg -Destination "$dir/env/Scripts/ffmpeg.exe"
$env:PATH = "$(Resolve-Path "$dir/env/Scripts");$env:PATH"
$url = 'https://cdn.chatwm.opensmodel.sberdevices.ru/GigaAM/v3_ctc.ckpt'
curl.exe -fLS --retry 2 -C - -o "$dir/v3_ctc.ckpt" $url
if ($LASTEXITCODE) { throw 'Download failed' }
if ((Get-FileHash "$dir/v3_ctc.ckpt").Hash -ne 'A20A9B5B8ED929C4A60141753CD3DD1284138879A46FB4A1CEF6430EC019A02F') {
    throw 'Checkpoint differs from the benchmark'
}
~~~

[Загрузчик модели](https://github.com/salute-developers/GigaAM/blob/323ca6982c2238f9a7dd728e769dce09e1bcb908/gigaam/__init__.py) использует формат PyTorch с десериализацией Python. Используйте только доверенные веса из официального источника. [Загрузка WAV](https://github.com/salute-developers/GigaAM/blob/323ca6982c2238f9a7dd728e769dce09e1bcb908/gigaam/preprocess.py) вызывает внешний процесс ffmpeg. Каждый новый сеанс оболочки требует повторной настройки PATH.

## Измерение

~~~powershell
./tools/bench/synthetic.ps1
$cfg = (Get-Content tools/engines/neural.example.json -Raw | ConvertFrom-Json) |
    Where-Object engine -eq GigaAM
$cfg.command[0] = $py
$cfg.command[4] = $dir
ConvertTo-Json -InputObject @($cfg) -Depth 5 | Set-Content "$dir/run.json"
node tools/bench/run.mjs work/synthetic/clips.json "$dir/run.json" 1 > "$dir/report.json"
if ($LASTEXITCODE) { throw 'Benchmark failed' }
$rows = (Get-Content "$dir/report.json" -Raw | ConvertFrom-Json).rows
if (($rows | Where-Object error) -or @($rows | Where-Object samples -eq 1).Count -ne 6) {
    throw "Incomplete benchmark. See $dir/report.json"
}
~~~

Память в отчёте отражает пик рабочего набора процесса Python. Дочерний процесс ffmpeg в этот показатель не входит.
