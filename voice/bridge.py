"""Local voice sidecar. The only device input entry point is an explicit press."""
import array
import concurrent.futures
import http.client
import io
import json
import math
import os
import re
import threading
import time
import wave
import sys

PORT = int(os.getenv("VOICE_WORKER_PORT", "8100"))
PRINT_LOCK = threading.Lock()


def emit(generation, kind, text="", level=0.0):
    with PRINT_LOCK:
        print(json.dumps(dict(id=generation, kind=kind, text=text, level=level)), flush=True)


def request(path, data=None, expected=None):
    conn = http.client.HTTPConnection("127.0.0.1", PORT, timeout=30)
    headers = {"Content-Type": "audio/wav" if path == "/stt" else "application/json"}
    token = os.getenv("VOICE_WORKER_TOKEN")
    if token:
        headers["Authorization"] = "Bearer " + token
    try:
        conn.connect()
        conn.request("GET" if data is None else "POST", path, body=data, headers=headers)
        response = conn.getresponse()
        if response.status != 200:
            raise ValueError(f"Worker returned HTTP {response.status}. Check model and local configuration.")
        if expected and response.getheader("X-TTS-Voice") != expected:
            raise ValueError("Voice mismatch. Playback blocked.")
        body = response.read(16_777_217)
        if len(body) > 16_777_216:
            raise ValueError("Worker response too large.")
        return body
    finally:
        conn.close()


def wav_bytes(pcm, rate):
    buf = io.BytesIO()
    with wave.open(buf, "wb") as wav:
        wav.setparams((1, 2, rate, 0, "NONE", ""))
        wav.writeframes(pcm)
    return buf.getvalue()


def phrases(text):
    return [p for p in re.split(r"(?<=[.!?])\s+", text.strip()) if p]


def synthesize(text, voice="builtin"):
    start = time.monotonic()
    if os.getenv("COMPANION_MANAGED") == "1":
        audio = request("/profile-tts", json.dumps({"text":text, "voice":voice}).encode(), voice)
    elif voice != "builtin":
        raise ValueError("Start the managed launcher for local clips.")
    else:
        audio = request("/tts", json.dumps({"text":text}).encode())
    return audio, round((time.monotonic() - start) * 1000)


def capture(cancel, release, report):
    import sounddevice as sd
    device = sd.query_devices(kind="input")
    rate = int(device["default_samplerate"])
    peak = 0
    block = rate // 50
    pcm = bytearray()
    if cancel.is_set():
        return None
    if release.is_set():
        raise ValueError("Hold the shortcut until the listening indicator appears.")
    with sd.RawInputStream(channels=1, samplerate=rate, dtype="int16", blocksize=block) as stream:
        report("listening", f"Listening on {device['name']}")
        for index in range(15 * 50):
            if cancel.is_set() or release.is_set():
                break
            data, overflow = stream.read(block)
            if overflow:
                raise ValueError("Input overflow. Try again.")
            pcm.extend(data)
            samples = array.array("h", bytes(data))
            rms = math.sqrt(sum(x*x for x in samples) / len(samples))
            peak = max(peak, rms)
            if index % 2 == 0:
                report("input", "", min(1.0, math.log10(max(1, rms)) / 4))
    if cancel.is_set():
        return None
    if len(pcm) < rate * 0.25 * 2:
        raise ValueError("Hold the recording shortcut for at least a quarter second.")
    if peak < 3:
        raise ValueError("No microphone signal. Check the mic mute button and Windows input level.")
    return wav_bytes(pcm, rate)


def outputs():
    import sounddevice as sd
    devices = sd.query_devices()
    default = sd.default.device[1]
    return [(i, d["name"] + (" (default)" if i == default else ""))
            for i, d in enumerate(devices)
            if d["max_output_channels"] and (i == default or d["hostapi"] == devices[default]["hostapi"])]


def tone():
    rate = 24000
    frames = rate // 2
    pcm = array.array("h", (int(3400 * math.sin(2*math.pi*523*i/rate)
                                * min(1, i/300, (frames-i)/300)) for i in range(frames)))
    return wav_bytes(pcm.tobytes(), rate)


def play(audio, cancel, report, output=None, device=None):
    if output is None:
        import sounddevice as sd
        output = sd.RawOutputStream
    with wave.open(io.BytesIO(audio), "rb") as wav:
        if wav.getsampwidth() != 2 or not wav.getnframes():
            raise ValueError("Expected a PCM16 WAV.")
        rate = wav.getframerate()
        if cancel.is_set():
            return
        with output(device=device, samplerate=rate, channels=wav.getnchannels(), dtype="int16",
                    latency="low") as stream:
            while True:
                if cancel.is_set():
                    stream.abort()
                    return
                chunk = wav.readframes(rate // 50)
                if not chunk:
                    break
                stream.write(chunk)
                samples = array.array("h", chunk)
                rms = math.sqrt(sum(x*x for x in samples) / len(samples))
                report("level", "", min(1.0, rms / 4800))
            report("level", "", 0.0)


def speak(text, cancel, report, synth=synthesize, player=play):
    if cancel.is_set():
        return
    parts = phrases(text)
    if not parts:
        raise ValueError("Enter text to read.")
    # At most one item playing and one in synthesis. Never queue the full reply.
    with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
        pending = pool.submit(synth, parts[0])
        for i in range(len(parts)):
            audio, ms = pending.result()
            if cancel.is_set():
                return
            if i + 1 < len(parts):
                pending = pool.submit(synth, parts[i + 1])
            report("segment", f"Phrase {i+1}/{len(parts)} generated in {ms} ms")
            player(audio, cancel, report)
            if cancel.is_set():
                return
            if i + 1 < len(parts) and not pending.done():
                report("working", "Generating next phrase...")
    report("done", "Playback complete.")


def run(command, cancel, release):
    def report(kind, text="", level=0.0):
        if not cancel.is_set():
            emit(command["id"], kind, text, level)
    def generate(text):
        return synthesize(text, command.get("voice", "builtin"))
    def playback(audio, token, notify):
        try:
            play(audio, token, notify, device=command.get("output"))
        except Exception as exc:
            raise ValueError(f"Playback failed. Try another audio output. {str(exc)[:75]}") from exc
    try:
        op = command["op"]
        if op == "ask":
            from chat import ask
            ask(command, cancel, report, generate, playback)
        elif op == "tone":
            playback(tone(), cancel, report)
            report("done", "Test sound sent. If silent, select another output.")
        elif op == "check":
            if os.getenv("COMPANION_MANAGED") == "1":
                report("profiles", request("/profiles").decode())
            health = json.loads(request("/health"))
            report("done", f"Speech: {health['status']} / Dictation: " +
                   ("ready" if health["stt_available"] else "unavailable"))
        elif op == "record":
            audio = capture(cancel, release, report)
            if not audio or cancel.is_set():
                return
            report("working", "Transcribing locally...")
            start = time.monotonic()
            result = json.loads(request("/stt", audio))
            text = result["text"].strip()
            if not text:
                raise ValueError("No speech detected.")
            report("timing", f"Transcription: {round((time.monotonic()-start)*1000)} ms")
            report("transcript", text)
        elif op == "speak":
            speak(command["text"], cancel, report, synth=generate, player=playback)
    except (OSError, http.client.HTTPException):
        report("error", "Local worker unavailable. You can still type.")
    except ValueError as exc:
        report("error", str(exc)[:120])
    except Exception as exc:
        report("error", f"Audio device error: {str(exc)[:130]}" if type(exc).__name__ == "PortAudioError" else f"Voice unavailable ({type(exc).__name__}). Check the local audio device.")


def main():
    # Initialize PortAudio without opening a stream so the first press is responsive.
    try:
        import sounddevice as sd
        sd.query_devices(kind="input")
    except Exception:
        pass
    cancel, release = threading.Event(), threading.Event()
    current = None
    worker = None
    try:
        for raw in sys.stdin:
            cmd = json.loads(raw)
            if cmd["op"] == "preferences":
                from pathlib import Path
                prefs = Path(__file__).resolve().parents[1] / "local" / "voice-settings.json"
                try:
                    if cmd.get("save"):
                        tmp = prefs.with_suffix(".tmp")
                        tmp.write_text(json.dumps(cmd["save"]), encoding="utf8")
                        tmp.replace(prefs)
                    elif prefs.exists():
                        emit(cmd["id"], "preferences", prefs.read_text(encoding="utf8"))
                except (OSError, UnicodeError):
                    emit(cmd["id"], "preferences", "{}")
                continue
            if cmd["op"] == "outputs":
                try:
                    emit(cmd["id"], "outputs", json.dumps(outputs()))
                except Exception:
                    emit(cmd["id"], "outputs", "[]")
                continue
            if cmd["op"] == "release":
                if current == cmd["id"]:
                    release.set()
                continue
            cancel.set()
            current = cmd["id"]
            if cmd["op"] == "stop":
                continue
            cancel, release = threading.Event(), threading.Event()
            worker = threading.Thread(target=run, args=(cmd, cancel, release), daemon=True)
            worker.start()
    finally:
        cancel.set()
        if worker:
            worker.join(timeout=0.3)


if __name__ == "__main__":
    main()
