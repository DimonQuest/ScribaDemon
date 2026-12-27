import os
import json
from pathlib import Path
import subprocess
import sys
import unittest


class WhisperTests(unittest.TestCase):
    def test_auto_validates_audio_before_loading_model(self):
        command = [sys.executable, Path(__file__).with_name("adapter.py"), "whisper", "auto", "missing"]
        result = subprocess.run(command, input='{"path":"absent.wav","language":"ru"}\n',
                                text=True, capture_output=True, check=True, timeout=90)
        self.assertIn("absent.wav", json.loads(result.stdout)["error"])

    @unittest.skipUnless(os.getenv("WHISPER_HOME"), "needs local Whisper weights")
    def test_explicit_cpu_retry_retains_the_original_request_in_memory(self):

        import wave
        from array import array
        with wave.open(str(Path(os.environ["ASR_CLIPS"]) / "en.wav")) as audio:
            samples = list(array("h", audio.readframes(audio.getnframes())))
        command = [sys.executable, Path(__file__).with_name("adapter.py"), "whisper", "cuda",
                   Path(os.environ["WHISPER_HOME"]) / "tiny"]
        lines = [json.dumps({"samples": samples, "language": "en"}), '{"retry":"cpu"}', '{"retry":"cpu"}']
        result = subprocess.run(command, input="\n".join(lines)+"\n", text=True, capture_output=True,
                                env=dict(os.environ, CUDA_VISIBLE_DEVICES="-1"), encoding="utf-8", check=True, timeout=90)
        failed, retry, stale = map(json.loads, result.stdout.splitlines())
        self.assertTrue(failed.get("canRetryCpu"), failed)
        self.assertEqual(retry["device"], "cpu")
        self.assertIn("order", retry["text"].lower())
        self.assertIn("error", stale)

    @unittest.skipUnless(os.getenv("WHISPER_CUDA"), "needs local CUDA and weights")
    def test_auto_uses_cuda_and_reports_its_own_gpu_memory(self):

        command = [sys.executable, Path(__file__).with_name("adapter.py"), "whisper", "auto",
                   Path(os.environ["WHISPER_HOME"]) / "tiny"]
        lines = [json.dumps({"path": str(Path(os.environ["ASR_CLIPS"]) / (lang+".wav")), "language": lang})
                 for lang in ("ru", "en")]
        result = subprocess.run(command, input="\n".join(lines)+"\n", text=True, capture_output=True,
                                encoding="utf-8", check=True, timeout=90)
        for response in result.stdout.splitlines():
            item = json.loads(response)
            self.assertEqual(item.get("device"), "cuda", item)
            self.assertTrue(item["text"])
            self.assertGreater(item["vramMiB"], 0)
        self.assertEqual(len(result.stdout.splitlines()), 2)
