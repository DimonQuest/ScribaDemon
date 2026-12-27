import json
import os
from pathlib import Path
import subprocess
import sys
import unittest

HERE = Path(__file__).parent


def run_adapter(*lines, engine="vosk", device="cpu", model="missing-model"):
    proc = subprocess.run(
        [sys.executable, HERE / "adapter.py", engine, device, model],
        input="".join(line + "\n" for line in lines), text=True, encoding="utf-8",
        capture_output=True, check=True,
    )
    return [json.loads(line) for line in proc.stdout.splitlines()]


class AdapterTests(unittest.TestCase):
    def test_bad_request_does_not_break_next_request(self):
        bad, missing = run_adapter("{", '{"language":"ru","path":"нет.wav"}')
        self.assertIn("error", bad)
        self.assertIn("нет.wav", missing["error"])

    def test_vosk_gpu_cannot_be_mislabeled_as_cuda(self):
        result, = run_adapter('{"path":"test.wav","language":"en"}', device="cuda")
        self.assertIn("CPU", result["error"])

    def test_non_wav_rejected_before_loading_weights(self):
        for engine in ("vosk", "whisper", "gigaam"):
            result, = run_adapter(json.dumps({"path": __file__, "language": "ru"}), engine=engine)
            self.assertIn("WAV", result["error"])

    @unittest.skipUnless(
        os.getenv("ASR_CLIPS") and os.getenv("ASR_MODEL"),
        "requires synthetic samples and local weights",
    )
    def test_synthetic_speech_and_warm_repeat(self):

        root = Path(os.environ["ASR_CLIPS"])
        req = json.dumps({"path": str(root / "ru.wav"), "language": "ru"})
        cold, warm = run_adapter(req, req, model=os.environ["ASR_MODEL"],
                                 engine=os.getenv("ASR_ENGINE", "vosk"))
        for output in (cold, warm):
            self.assertIn("пятниц", output["text"].lower())
            self.assertGreater(output["ramMiB"], 0)
            self.assertTrue(output["version"])

    def test_missing_local_weights_do_not_trigger_download(self):
        import tempfile
        import wave
        with tempfile.TemporaryDirectory() as folder:
            audio = Path(folder) / "silence.wav"
            with wave.open(str(audio), "wb") as stream:
                stream.setparams((1, 2, 16000, 0, "NONE", ""))
                stream.writeframes(bytes(32000))
            for engine, required in (("whisper", "model.bin"), ("gigaam", "v3_ctc.ckpt")):
                result, = run_adapter(json.dumps({"path": str(audio), "language": "ru"}),
                                      engine=engine, model=folder)
                self.assertIn(required, result["error"])
