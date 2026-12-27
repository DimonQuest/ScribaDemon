import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


def run(root, requests):
    lines = "".join(json.dumps(r) + "\n" for r in requests)
    result = subprocess.run(
        [sys.executable, str(Path(__file__).with_name("worker.py")), str(root)],
        input=lines, capture_output=True, check=True, text=True, timeout=120
    )
    return [json.loads(line) for line in result.stdout.splitlines()]


class TranslationTest(unittest.TestCase):
    def test_missing_model_preserves_source_and_explicit_status(self):
        with tempfile.TemporaryDirectory() as root:
            [response] = run(root, [{"source":"ru", "target":"en", "text":"Анна, не отправляй 15 файлов."}])
            self.assertEqual(response["text"], "Анна, не отправляй 15 файлов.")
            self.assertEqual(response["status"], "missing")


    def test_bad_weights_preserve_text(self):
        with tempfile.TemporaryDirectory() as root:
            folder = Path(root) / "en-ru"
            folder.mkdir()
            (folder / "pytorch_model.bin").write_bytes(b"not weights")
            [response] = run(root, [{"source":"en", "target":"ru", "text":"Never send 15 files."}])
            self.assertEqual(response["status"], "invalid")
            self.assertEqual(response["text"], "Never send 15 files.")

    @unittest.skipUnless(os.getenv("MT_ROOT"), "requires both local model directories")
    def test_synthetic_pairs_preserve_names_numbers_and_negation(self):
        requests = [
            {"source":"ru", "target":"en", "text":"Анна не купила 15 книг."},
            {"source":"en", "target":"ru", "text":"Anna did not buy 15 books."},
        ]
        for result, tokens in zip(run(os.environ["MT_ROOT"], requests), [("anna", "not", "15"), ("анна", "не", "15")], strict=True):
            self.assertEqual(result["status"], "translated")
            for token in tokens:
                self.assertIn(token, result["text"].lower().replace("didn't", "did not"))

if __name__ == "__main__":
    unittest.main()



