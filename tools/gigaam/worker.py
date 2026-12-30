"""Local GigaAM v3 CTC speech worker (Balanced profile, Russian).

Protocol over binary stdio, one persistent process and one loaded model:
  stdin : <u32 le byte length><PCM16 le mono 16 kHz bytes>
  stdout: <u32 le byte length><UTF-8 JSON: {"text": "..."} | {"error": "..."}>

A zero-length request only loads the model (warm-up). Audio never touches the
disk. The worker is not a general-purpose API; it is started by the application
with the model folder as the only argument.
"""
from contextlib import redirect_stdout
import json
import os
import struct
import sys


def read_exact(stream, count):
    """Reads exactly `count` bytes; a pipe may deliver the message in parts."""
    chunks = []
    remaining = count
    while remaining > 0:
        chunk = stream.read(remaining)
        if not chunk:
            return None
        chunks.append(chunk)
        remaining -= len(chunk)
    return b"".join(chunks)


def write_result(stream, payload):
    data = json.dumps(payload, ensure_ascii=False).encode("utf-8")
    stream.write(struct.pack("<I", len(data)) + data)
    stream.flush()


def split_points(samples, window=24 * 16000, search=4 * 16000, quiet=4800):
    """Split long audio at the quietest 0.3 s window near each window end."""
    points = []
    start = 0
    total = len(samples)
    while total - start > 30 * 16000:
        end = min(start + window, total)
        low = max(start + window - search, start + quiet)
        best = end
        best_energy = None
        for position in range(low, end - quiet, quiet):
            frame = samples[position:position + quiet]
            energy = sum(int(value) * int(value) for value in frame)
            if best_energy is None or energy < best_energy:
                best_energy = energy
                best = position + quiet // 2
        if best <= start:
            best = end
        points.append((start, best))
        start = best
    points.append((start, total))
    return points


def transcribe(network, samples, torch):
    device = next(network.parameters()).device
    texts = []
    for start, end in split_points(samples):
        part = samples[start:end]
        if len(part) == 0:
            continue
        wav = torch.from_numpy(part).to(device=device, dtype=torch.float32).unsqueeze(0)
        length = torch.full([1], wav.shape[-1], device=device)
        with torch.inference_mode():
            encoded, encoded_len = network.forward(wav, length)
            text, _ = network._decode(encoded, encoded_len, length)[0]
        if text:
            texts.append(text.strip())
    return " ".join(texts).strip()


def main():
    if len(sys.argv) != 2:
        raise SystemExit("usage: worker.py <model_dir>")
    model_dir = sys.argv[1]
    os.environ["HF_HUB_OFFLINE"] = "1"
    os.environ["CUDA_VISIBLE_DEVICES"] = ""
    stdin = sys.stdin.buffer
    stdout = sys.stdout.buffer
    network = None
    numpy = None
    torch = None
    while True:
        header = read_exact(stdin, 4)
        if header is None:
            break
        size = struct.unpack("<I", header)[0]
        payload = read_exact(stdin, size) if size else b""
        if payload is None:
            break
        try:
            with redirect_stdout(sys.stderr):
                if network is None:
                    import numpy as numpy_module
                    import torch as torch_module
                    import gigaam
                    numpy = numpy_module
                    torch = torch_module
                    network = gigaam.load_model(
                        "v3_ctc",
                        device="cpu",
                        download_root=model_dir,
                        fp16_encoder=False,
                    )
                if size:
                    samples = numpy.frombuffer(payload, dtype="<i2").astype("float32") / 32768.0
                    text = transcribe(network, samples, torch)
                else:
                    text = ""
            write_result(stdout, {"text": text})
        except Exception as exc:  # noqa: BLE001 - reported to the application
            write_result(stdout, {"error": str(exc) or type(exc).__name__})


if __name__ == "__main__":
    main()
