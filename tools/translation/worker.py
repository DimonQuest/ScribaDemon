"""Translate JSON Lines with local, pinned Helsinki-NLP OPUS-MT models."""
import hashlib
import json
import os
from pathlib import Path
import sys
import time


WEIGHTS = {
    "ru-en": "535450eb5613f3cc912f9ca3e54cfef6c14d201b319c24a88faf776a65538b5d",
    "en-ru": "d15fa58c6bc3efd3629c1b6b86d9aa6d15d2751a4620aa4cdd7eed7b5cbe583b",
}


def offline(event, args):
    if event in {"socket.connect", "socket.getaddrinfo", "socket.sendto"}:
        raise PermissionError("offline worker")


class Translator:
    def __init__(self, root):
        self.root = root
        self.pair = None

    def load(self, pair):
        folder = self.root / pair
        if not (folder / "pytorch_model.bin").is_file():
            return "missing"
        with (folder / "pytorch_model.bin").open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != WEIGHTS[pair]:
                return "invalid"
        import torch
        from transformers import MarianMTModel, MarianTokenizer
        torch.set_num_threads(min(4, os.cpu_count() or 1))
        self.pair = self.model = self.tokenizer = None
        self.tokenizer = MarianTokenizer.from_pretrained(folder, local_files_only=True)
        self.model = MarianMTModel.from_pretrained(folder, local_files_only=True, weights_only=True).eval()
        self.pair = pair

    def translate(self, request):
        text = request["text"]
        pair = request["source"] + "-" + request["target"]
        if pair not in WEIGHTS:
            return {"text": text, "status": "unsupported"}
        if not text.strip():
            return {"text": text, "status": "empty"}
        try:
            if pair != self.pair:
                error = self.load(pair)
                if error:
                    return {"text": text, "status": error}
            tokens = self.tokenizer(text, return_tensors="pt", truncation=False)
            limit = self.model.config.max_position_embeddings
            if tokens.input_ids.shape[1] > limit:
                return {"text": text, "status": "too_long"}
            output = self.model.generate(**tokens, max_length=limit, num_beams=4)[0]
            translated = self.tokenizer.decode(output, skip_special_tokens=True).strip()
            if not translated or len(output) >= limit:
                return {"text": text, "status": "incomplete"}
            return {"text": translated, "status": "translated"}
        except Exception:
            return {"text": text, "status": "unavailable"}


if __name__ == "__main__":
    os.environ.update(HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1", HF_HUB_DISABLE_TELEMETRY="1")
    sys.addaudithook(offline)
    translator = Translator(Path(sys.argv[1]))
    for raw in sys.stdin.buffer:
        started = time.perf_counter()
        try:
            result = translator.translate(json.loads(raw))
        except (KeyError, ValueError, TypeError, AttributeError):
            result = {"status": "bad_request"}
        result["ms"] = round((time.perf_counter() - started) * 1000)
        print(json.dumps(result), flush=True)

