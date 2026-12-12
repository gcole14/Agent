"""Render local samples and transcribe them without using any audio devices."""
from pathlib import Path
import json
from bridge import request, synthesize

if __name__ == "__main__":
    folder = Path("local/previews")
    folder.mkdir(parents=True, exist_ok=True)
    print(json.loads(request("/profiles")))
    for profile, line in (
        ("cowboy", "Go Israel"),
        ("jarvis", "Good evening. Your workspace is ready. Shall we get started?"),
        ("ultron", "What is this? What is this place?"),
    ):
        if json.loads(request("/profiles"))[profile] != "Ready":
            continue
        audio, elapsed = synthesize(line, profile)
        transcript = json.loads(request("/stt", audio))["text"]
        print(profile, elapsed, transcript, flush=True)
        (folder / (profile + ".wav")).write_bytes(audio)
