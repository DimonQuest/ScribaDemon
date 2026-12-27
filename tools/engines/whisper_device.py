"""CUDA selection and in-memory input for the local Whisper worker."""
from array import array
import os
from pathlib import Path
import sys
import wave


def decode(request, validate):
    if "samples" in request:
        samples = request["samples"]
        if not isinstance(samples, list) or not samples:
            raise ValueError("Expected signed PCM16 samples")
        return array("h", samples).tobytes()
    audio = Path(request["path"])
    validate(audio)
    with wave.open(str(audio)) as src:
        return src.readframes(src.getnframes())


def select(device):
    if device == "cpu":
        return device
    directory = Path(sys.prefix) / "Lib/site-packages/nvidia/cublas/bin"
    if directory.is_dir() and str(directory) not in os.environ["PATH"].split(os.pathsep):
        os.environ["PATH"] = str(directory) + os.pathsep + os.environ["PATH"]
    import ctranslate2
    if not ctranslate2.get_cuda_device_count() or not (directory / "cublas64_12.dll").exists():
        if device == "auto":
            return "cpu"
        raise RuntimeError("CUDA unavailable: check the GPU and local nvidia-cublas-cu12 package")
    return "cuda"


def dedicated_memory():
    """Sample per-process WDDM dedicated bytes, excluding other applications."""
    import ctypes as c
    from ctypes import wintypes as w

    class Value(c.Structure):
        _fields_ = [("status", w.DWORD), ("bytes", c.c_longlong)]

    pdh = c.WinDLL("pdh.dll", winmode=0x800)
    size = w.DWORD()
    pattern = r"\GPU Process Memory(*)\Dedicated Usage"
    pdh.PdhExpandWildCardPathW(None, pattern, None, c.byref(size), 0)
    if not size.value:
        return None
    paths = c.create_unicode_buffer(size.value)
    if pdh.PdhExpandWildCardPathW(None, pattern, paths, c.byref(size), 0):
        return None
    query = w.HANDLE()
    if pdh.PdhOpenQueryW(None, 0, c.byref(query)):
        return None
    try:
        counters = []
        for path in paths[:].split("\0"):
            if f"(pid_{os.getpid()}_" in path.lower():
                handle = w.HANDLE()
                if not pdh.PdhAddCounterW(query, path, 0, c.byref(handle)):
                    counters.append(handle)
        if not counters or pdh.PdhCollectQueryData(query):
            return None
        total = 0
        for counter in counters:
            value = Value()
            if pdh.PdhGetFormattedCounterValue(counter, 0x400, None, c.byref(value)) or value.status > 1:
                return None
            total += value.bytes
        return total / 2**20
    finally:
        pdh.PdhCloseQuery(query)
