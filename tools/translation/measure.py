"""Measure only the built-in synthetic examples. Windows x64."""
import json
from pathlib import Path
import subprocess
import sys
import time
import psutil

for pair, text in [("ru-en", "Анна не купила 15 книг."), ("en-ru", "Anna did not buy 15 books.")]:
    source, target = pair.split("-")
    started = time.perf_counter()
    with subprocess.Popen([sys.executable, str(Path(__file__).with_name("worker.py")), sys.argv[1]],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as proc:
        for phase in ["cold", "warm"]:
            print(json.dumps(dict(source=source, target=target, text=text)), file=proc.stdin, flush=True)
            result = json.loads(proc.stdout.readline())
            elapsed = round((time.perf_counter() - started) * 1000)
            parent = psutil.Process(proc.pid)
            peak = round(max(p.memory_info().peak_wset for p in [parent, *parent.children(recursive=True)]) / 2**20, 1)
            print(json.dumps(dict(pair=pair, phase=phase, elapsed_ms=elapsed, peak_MiB=peak, result=result),ensure_ascii=False),flush=True)
            started = time.perf_counter()
        proc.stdin.close()

