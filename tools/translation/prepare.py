"""Explicit network preparation, separate from the offline worker."""
from pathlib import Path
import sys
import hashlib
from huggingface_hub import snapshot_download
from worker import WEIGHTS

REVISIONS = {
    "ru-en": "fbd6dc73284f95536648512cc21d57f19191961a",
    "en-ru": "bb09c99d180016eac6819df3dae68edb1690fdee"
}

for pair in sys.argv[2:] or REVISIONS:
    folder = Path(sys.argv[1]) / pair
    snapshot_download(
        repo_id=f"Helsinki-NLP/opus-mt-{pair}", revision=REVISIONS[pair],
        local_dir=folder, allow_patterns=["*.spm", "*.json", "pytorch_model.bin", "README.md"]
    )
    with (folder / "pytorch_model.bin").open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != WEIGHTS[pair]:
            raise RuntimeError(f"Checksum mismatch: {pair}")
