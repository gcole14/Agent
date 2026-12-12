import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock, patch

import bridge
import profiles


class ProfileTests(unittest.TestCase):
    def test_invalid_references_are_never_substituted(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            inspect = Mock(return_value=SimpleNamespace(duration=15))
            (root / "ultron.wav").touch()
            with self.assertRaises(ValueError):
                profiles.reference("jarvis", root, inspect)
            self.assertEqual(profiles.reference("ultron", root, inspect).stem, "ultron")
            inspect.return_value.duration = 4
            with self.assertRaises(ValueError):
                profiles.reference("ultron", root, inspect)
            inspect.return_value.duration = 15
            (root / "ultron.mp3").touch()
            with self.assertRaises(ValueError):
                profiles.reference("ultron", root, inspect)

    def test_restore_original_after_failure(self):
        model = SimpleNamespace(conds="original")
        def fail(text, path):
            model.conds = "custom"
            raise RuntimeError("fixture")
        with self.assertRaises(RuntimeError):
            profiles.render(SimpleNamespace(_model=model, _generate_wav_sync=fail), "test", "clip")
        self.assertEqual(model.conds, "original")

    def test_mismatched_header(self):
        with patch("bridge.http.client.HTTPConnection") as conn:
            response = conn.return_value.getresponse.return_value
            response.status = 200
            response.getheader.return_value = "builtin"
            with self.assertRaisesRegex(ValueError, "mismatch"):
                bridge.request("/profile-tts", b"{}", "jarvis")
            response.read.assert_not_called()
