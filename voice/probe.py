"""Exercise both models using generated WAV only. No input or output devices."""
import json
import time
import threading
from bridge import request, speak

if __name__ == "__main__":
    health = json.loads(request("/health"))
    assert health["stt_available"] and health["status"] == "ok"
    samples = []
    started = time.monotonic()

    def consume(audio, cancel, report):
        samples.append(audio)
        print("WAV ready at", round(1000*(time.monotonic()-started)), "ms")

    speak("The blue window is open. Please review the project notes.",
          threading.Event(), lambda kind, msg: print(msg), player=consume)
    assert len(samples) == 2
    for audio in samples:
        start = time.monotonic()
        response = json.loads(request("/stt", audio))
        print(round(1000*(time.monotonic()-start)), "ms", response["text"])
        assert response["text"].strip()
