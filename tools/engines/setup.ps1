param(
    [ValidateSet('vosk','whisper','gigaam')] [string] $Engine = 'vosk',
    [string] $Python = 'python',
    [switch] $FetchVoskModels
)
$ErrorActionPreference = 'Stop'
$root = Join-Path $PSScriptRoot '../../work/cache'
$venv = Join-Path $root (@{vosk='venv'; whisper='whisper-env'; gigaam='gigaam-env'}[$Engine])
$exe = Join-Path $venv 'Scripts/python.exe'
if (!(Test-Path $exe)) {
    & $Python -m venv $venv
    if ($LASTEXITCODE) { throw 'Cannot create venv' }
}
$package = @{
    vosk = 'vosk==0.3.45'
    whisper = 'faster-whisper==1.2.1'
    gigaam = 'gigaam[torch] @ git+https://github.com/salute-developers/GigaAM.git@323ca6982c2238f9a7dd728e769dce09e1bcb908'
}[$Engine]
& $exe -m pip install 'psutil==7.0.0' $package
if ($LASTEXITCODE) { throw "Cannot install $Engine" }
if ($FetchVoskModels) {
    $archives = @{
        'vosk-model-small-en-us-0.15' = '30F26242C4EB449F948E42CB302DD7A686CB29A3423A8367F99FF41780942498'
        'vosk-model-small-ru-0.22' = '961D5FF98A17F4AA6DE69864D0AA71FA5BAC682301D2B5D17A3F24C5C99A46D4'
    }
    foreach ($name in $archives.Keys) {
        $zip = Join-Path $root "$name.zip"
        if (!(Test-Path $zip)) {
            Invoke-WebRequest "https://alphacephei.com/vosk/models/$name.zip" -OutFile $zip
        }
        if ((Get-FileHash $zip).Hash -ne $archives[$name]) { throw "Different archive: $zip" }
        if (!(Test-Path (Join-Path $root $name))) {
            Expand-Archive $zip $root
        }
    }
}
