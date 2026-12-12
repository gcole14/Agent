"""Managed loopback-only model host. No edits to the existing Jeff worker."""
import asyncio
import os
import logging
from pathlib import Path
import socket
import sys


async def session(app, verify):
    import uvicorn
    # Bind once so the child is always talking to this worker.
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        os.environ["VOICE_WORKER_PORT"] = str(sock.getsockname()[1])
        server = uvicorn.Server(uvicorn.Config(app, log_level="warning"))
        task = asyncio.create_task(server.serve(sockets=[sock]))
        try:
            while not server.started:
                if task.done():
                    await task
                    raise RuntimeError("Model startup failed")
                await asyncio.sleep(0.1)
            commands = [
                [str(Path("local/voice-env/Scripts/python.exe").resolve()), "-B", "voice/probe.py"],
                ["cargo", "test", "-p", "studio", "local_voice_contract", "--", "--ignored"],
            ] if verify else [[str(Path("target/release/studio.exe").resolve()), "--voice"]]
            if "--studio-smoke" in sys.argv:
                commands[0].append("--smoke")
            if "--previews" in sys.argv:
                commands = [[str(Path("local/voice-env/Scripts/python.exe").resolve()), "-B", "voice/previews.py"]]
            for cmd in commands:
                child = await asyncio.create_subprocess_exec(*cmd)
                code = await child.wait()
                if code:
                    return code
            return 0
        finally:
            server.should_exit = True
            await task


if __name__ == "__main__":
    root = Path(os.environ.get("JEFF_WORKER_DIR", Path.home() / "Jeff-Bot/voice_worker"))
    sys.path.insert(0, str(root))
    sys.dont_write_bytecode = True
    os.environ["HF_HUB_OFFLINE"] = "1"
    os.environ["TRANSFORMERS_OFFLINE"] = "1"
    os.environ["VOICES_DIR"] = str(Path(__file__).resolve().parent / "builtin-only")
    os.environ["STT_DEFAULT_PROMPT"] = ""
    import server
    import profiles
    if "--verify" in sys.argv:
        import tempfile
        fixtures = tempfile.TemporaryDirectory(dir="local")
        profiles.CLIPS = Path(fixtures.name).resolve()
        os.environ["COMPANION_TEST_CLIPS"] = str(profiles.CLIPS)
    profiles.install(server)
    app = server.app
    os.environ["COMPANION_MANAGED"] = "1"
    # The stock worker includes transcripts in its info messages.
    logging.getLogger("jeff-voice-worker").setLevel(logging.WARNING)
    print("Loading cached voice models on this PC...", flush=True)
    try:
        sys.exit(asyncio.run(session(app, "--verify" in sys.argv)))
    finally:
        if "--verify" in sys.argv:
            fixtures.cleanup()
