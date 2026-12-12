"""Exercise both models using generated WAV only. No input or output devices."""
import io
import wave
from unittest.mock import patch
import json
import time
import threading
from bridge import capture, request, speak, play

if __name__ == "__main__":
    health = json.loads(request("/health"))
    assert health["stt_available"] and health["status"] == "ok"
    samples = []
    started = time.monotonic()

    def consume(audio, cancel, report):
        levels = []
        with patch("sounddevice.RawOutputStream") as sink:
            play(audio, cancel, lambda kind, msg, value: levels.append(value))
            assert sink.return_value.__enter__.return_value.write.called
            assert max(levels) > 0.01, "Generated speech is silent"
        samples.append(audio)
        print("WAV ready at", round(1000*(time.monotonic()-started)), "ms")

    speak("The blue window is open. Please review the project notes.",
          threading.Event(), lambda kind, msg: print(msg), player=consume)
    assert len(samples) == 2
    for audio in samples:
        # Feed the actual capture loop synthetic mono samples at the desktop input rate.
        with wave.open(io.BytesIO(audio)) as wav:
            rate = wav.getframerate()
            pcm = wav.readframes(wav.getnframes())
        release = threading.Event()
        with patch("sounddevice.query_devices", return_value={"name":"Synthetic","default_samplerate":44100}), patch("sounddevice.RawInputStream") as stream:
            offset = 0
            def read(block):
                global offset
                data = bytearray()
                for i in range(offset, offset+block):
                    start = (i*rate//44100)*2
                    if start >= len(pcm):
                        release.set()
                        break
                    data.extend(pcm[start:start+2])
                offset += block
                return bytes(data).ljust(block*2, bytes(1)), False
            stream.return_value.__enter__.return_value.read.side_effect = read
            audio = capture(threading.Event(),release,lambda *args:None)
        start = time.monotonic()
        response = json.loads(request("/stt", audio))
        print(round(1000*(time.monotonic()-start)), "ms", response["text"])
        assert response["text"].strip()

    import os
    from pathlib import Path
    from bridge import synthesize, wav_bytes
    if "COMPANION_TEST_CLIPS" in os.environ:
        folder = Path(os.environ["COMPANION_TEST_CLIPS"])
        assert json.loads(request("/profiles"))["jarvis"] == "Add one clip"
        for name, sample in zip(("jarvis", "ultron"), samples):
            with wave.open(io.BytesIO(sample)) as source:
                rate = source.getframerate()
                data = source.readframes(source.getnframes())
                repeated = (data * (1 + 16 * rate // len(data)))[:16 * rate]
                (folder / (name + ".wav")).write_bytes(wav_bytes(repeated, rate))
        assert set(json.loads(request("/profiles")).values()) == {"Ready"}
        for name in ("jarvis", "ultron", "builtin"):
            audio, elapsed = synthesize("The project is ready.", name)
            consume(audio, threading.Event(), None)
            print(name, "header and audio verified", elapsed, "ms")
