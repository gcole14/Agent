"""Voice contract tests. No real microphones, speakers, or remote services."""
import threading
import unittest
from unittest.mock import patch

import bridge


class FakeOutput:
    def __init__(self, cancel):
        self.cancel = cancel
        self.writes = 0
        self.aborted = False

    def __enter__(self):
        return self

    def __exit__(self, *args):
        pass

    def write(self, frames):
        self.writes += 1
        self.cancel.set()

    def abort(self):
        self.aborted = True


class BridgeTests(unittest.TestCase):
    def test_worker_offline(self):
        with patch.object(bridge, "request", side_effect=ConnectionRefusedError), patch.object(bridge, "emit") as emit:
            bridge.run({"id": 8, "op": "check"}, threading.Event(), threading.Event())
            self.assertEqual(emit.call_args.args[:2], (8, "error"))
            self.assertIn("type", emit.call_args.args[2])

    def test_no_late_audio(self):
        cancel = threading.Event()
        def synth(text):
            cancel.set()
            return b"late", 100
        bridge.speak("Stale. Next.", cancel, self.fail, synth, self.fail)

    def test_queue_order_and_interrupt(self):
        cancel = threading.Event()
        played = []
        ready = threading.Event()
        def synth(text):
            if text == "Two.":
                ready.set()
            return text, 42
        def player(audio, token, report):
            played.append(audio)
            if audio == "One.":
                self.assertTrue(ready.wait(1))
            if audio == "Two.":
                token.set()
        bridge.speak("One. Two. Three.", cancel, lambda *args: None, synth, player)
        self.assertEqual(played, ["One.", "Two."])

    def test_audio_abort_and_level(self):
        cancel = threading.Event()
        sink = FakeOutput(cancel)
        events = []
        bridge.play(bridge.wav_bytes(bytes([0, 10])*16000, 16000), cancel,
                    lambda *event: events.append(event), lambda **kwargs: sink)
        self.assertTrue(sink.aborted)
        self.assertEqual(sink.writes, 1)
        self.assertGreater(events[0][2], 0)

    def test_transcription(self):
        with patch.object(bridge, "capture", return_value=b"wav"), patch.object(bridge, "request", side_effect=[b'{"stt_available":true}', b'{"text":"hello"}']) as send, patch.object(bridge, "emit") as emit:
            bridge.run({"id": 3, "op": "record"}, threading.Event(), threading.Event())
            send.assert_called_with("/stt", b"wav")
            self.assertEqual(emit.call_args.args[:3], (3, "transcript", "hello"))


if __name__ == "__main__":
    unittest.main()
