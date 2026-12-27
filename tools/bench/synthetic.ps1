param([string]$Destination = 'work/synthetic')
$ErrorActionPreference = 'Stop'
$null = New-Item -ItemType Directory -Force $Destination
Add-Type -AssemblyName System.Speech
$voice = [System.Speech.Synthesis.SpeechSynthesizer]::new()
$format = [System.Speech.AudioFormat.SpeechAudioFormatInfo]::new(16000,16,1)
$noise = [Random]::new(42)
$clips = @(
    @{path='ru.wav';language='ru';reference='Анна не отправляй отчёт до пятницы пожалуйста проверь номер заказа сорок два';terms=@('Анна','не','сорок два')},
    @{path='en.wav';language='en';reference='Anna do not send the report until Friday please check order number forty two';terms=@('Anna','not','forty two')},
    @{path='mixed.wav';language='mixed';reference='Анна проверь последний отчёт проекта GitHub before the meeting on Friday';terms=@('Анна','GitHub')},
    @{path='silence.wav';language='auto';reference='';terms=@()},
    @{path='noise.wav';language='auto';reference='';terms=@()}
)
try {
    foreach ($clip in $clips) {
        $parts = switch ($clip.language) {
            'ru' { @{name='Irina';text=$clip.reference} }
            'en' { @{name='Zira';text=$clip.reference} }
            'mixed' { @{name='Irina';text='Анна проверь последний отчёт проекта'}; @{name='Zira';text='GitHub before the meeting on Friday'} }
        }
        $audio=[IO.MemoryStream]::new()
        foreach ($part in $parts) {
            $voice.SelectVoice("Microsoft $($part.name) Desktop")
            $voice.SetOutputToAudioStream($audio,$format)
            $voice.Speak($part.text)
            $voice.SetOutputToNull()
        }
        $pcm=[IO.BinaryWriter]::new($audio)
        while ($audio.Length -lt 192000) {
            if ($clip.path -eq 'noise.wav') { $pcm.Write([int16]$noise.Next(-2000,2001)) }
            else { $pcm.Write([int16]0) }
        }
        $file = [IO.BinaryWriter]::new([IO.File]::Create([IO.Path]::GetFullPath((Join-Path $Destination $clip.path))))
        try {
            $file.Write([Text.Encoding]::ASCII.GetBytes('RIFF'))
            $file.Write([int](36+$audio.Length))
            $file.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt '))
            $file.Write(16); $file.Write([int16]1); $file.Write([int16]1)
            $file.Write(16000); $file.Write(32000); $file.Write([int16]2); $file.Write([int16]16)
            $file.Write([Text.Encoding]::ASCII.GetBytes('data'))
            $file.Write([int]$audio.Length); $file.Write($audio.ToArray())
        } finally { $file.Dispose(); $pcm.Dispose() }
    }
    $clips | ConvertTo-Json | Set-Content (Join-Path $Destination 'clips.json') -Encoding utf8
} finally { $voice.Dispose() }
