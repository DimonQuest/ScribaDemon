"""Offline Windows ASR benchmark worker. One persistent model per process."""
from contextlib import redirect_stdout
from importlib.metadata import version
import json
import os
from pathlib import Path
import sys
import wave


def load_vosk(path):
    from vosk import Model, KaldiRecognizer, SetLogLevel

    SetLogLevel(-1)
    model = Model(str(path))

    def transcribe(audio, language):
        recognizer = KaldiRecognizer(model, 16000)
        segments = []
        with wave.open(str(audio)) as src:
            while chunk := src.readframes(4000):
                if recognizer.AcceptWaveform(chunk):
                    segments.append(json.loads(recognizer.Result())["text"])
        segments.append(json.loads(recognizer.FinalResult())["text"])
        return " ".join(segments).strip()

    return transcribe


def load(engine, device, model):
    if not model.is_dir():
        raise FileNotFoundError(model)
    if engine == "vosk":
        return load_vosk(model), version("vosk")
    if engine == "whisper":
        for name in ("model.bin", "config.json", "tokenizer.json"):
            if not (model / name).is_file():
                raise FileNotFoundError(model / name)
        import numpy as np
        from faster_whisper import WhisperModel

        whisper = WhisperModel(str(model), device=device, local_files_only=True,
                               compute_type="int8" if device == "cpu" else "float16")

        def transcribe(audio, language):
            hint = language if language in {"ru", "en"} else None
            # Input is validated mono PCM16 at 16 kHz. Avoid a second decoder
            # and its PyAV-specific container metadata options.
            pcm = audio
            samples = np.frombuffer(pcm, dtype="<i2").astype(np.float32) / 32768.0
            segments, _ = whisper.transcribe(samples, language=hint)
            return "".join(segment.text for segment in segments).strip()

        return transcribe, version("faster-whisper")
    if engine == "gigaam":
        checkpoint = model / "v3_ctc.ckpt"
        if not checkpoint.is_file():
            raise FileNotFoundError(checkpoint)
        import gigaam
        import torch

        if device == "cuda" and not torch.cuda.is_available():
            raise RuntimeError("CUDA unavailable")
        network = gigaam.load_model("v3_ctc", device=device, download_root=str(model),
                                    fp16_encoder=device == "cuda")
        return lambda audio, language: network.transcribe(str(audio)).text, version("gigaam")
    raise ValueError(f"Unknown engine {engine}")


def validate(audio):
    if not audio.is_file():
        raise FileNotFoundError(audio)
    try:
        with wave.open(str(audio)) as src:
            if src.getparams()[:3] != (1, 2, 16000) or src.getnframes() == 0:
                raise ValueError("Expected mono PCM16 16000 Hz WAV")
            src.setpos(src.getnframes() - 1)
            if len(src.readframes(1)) != 2:
                raise ValueError("Truncated WAV")
    except (wave.Error, EOFError) as exc:
        raise ValueError("Invalid WAV") from exc


def deny_network(event, args):
    if event in {"socket.connect", "socket.getaddrinfo", "urllib.Request"}:
        raise PermissionError("Offline benchmark: network request blocked")


def main():
    sys.addaudithook(deny_network)
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8")
    _, engine, device, model = sys.argv
    if device == "cpu":
        os.environ["CUDA_VISIBLE_DEVICES"] = ""
    os.environ["HF_HUB_OFFLINE"] = "1"
    transcribe = None
    pending = None
    for line in sys.stdin:
        try:
            previous, pending = pending, None
            request = json.loads(line)
            if engine == "vosk" and device != "cpu":
                raise ValueError("Vosk supports CPU only")
            if device not in {"cpu", "cuda"} and not (engine == "whisper" and device == "auto"):
                raise ValueError("Unknown device")
            if engine == "whisper":
                from whisper_device import decode, select
                if request.get("retry") == "cpu":
                    if previous is None:
                        raise ValueError("No previous CUDA request")
                    audio, language = previous
                    device, transcribe = "cpu", None
                else:
                    audio, language = decode(request, validate), request["language"]
                    if device != "cpu":
                        pending = audio, language
                    device = select(device)
                    if device == "cpu":
                        pending = None
            else:
                audio = Path(request["path"])
                validate(audio)
                language = request["language"]
            with redirect_stdout(sys.stderr):
                if transcribe is None:
                    transcribe, release = load(engine, device, Path(model))
                import psutil
                text = transcribe(audio, language)
                pending = None
                peak = psutil.Process().memory_info().peak_wset
                result = {"text": text, "version": release, "ramMiB": peak / 2**20}
                if engine == "whisper":
                    result["device"] = device
                    if device == "cuda":
                        from whisper_device import dedicated_memory
                        try:
                            result["vramMiB"] = dedicated_memory()
                        except OSError:
                            result["vramMiB"] = None
                if device == "cuda" and engine == "gigaam":
                    import torch
                    result["vramMiB"] = torch.cuda.max_memory_reserved() / 2**20
            pending = None
        except Exception as exc:
            result = {"error": str(exc) or type(exc).__name__}
            if pending is not None:
                result["canRetryCpu"] = True
        print(json.dumps(result), flush=True)


if __name__ == "__main__":
    main()
