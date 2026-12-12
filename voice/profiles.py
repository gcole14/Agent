"""Strict local voice selection for the managed model process."""
import asyncio
from pathlib import Path

CLIPS = Path(__file__).resolve().parents[1] / "local" / "voices"
NAMES = ("jarvis", "ultron")


def reference(name, directory, inspect):
    if name not in NAMES:
        raise ValueError("Unknown profile")
    files = [f for f in directory.iterdir() if f.is_file() and not f.is_symlink()
             and f.stem.lower() == name and f.suffix.lower() in (".wav", ".mp3", ".flac", ".ogg")]
    if len(files) != 1:
        raise ValueError("Add one clip" if not files else "Remove duplicate clips")
    info = inspect(files[0])
    if not 5 < info.duration <= 30:
        raise ValueError("Use 6-30 seconds")
    return files[0]


def render(server, text, path):
    # Chatterbox changes model.conds even if synthesis subsequently fails.
    original = server._model.conds
    try:
        return server._generate_wav_sync(text, str(path) if path else None)
    finally:
        server._model.conds = original


def install(server):
    from fastapi import Depends, HTTPException, Response
    import soundfile
    CLIPS.mkdir(parents=True, exist_ok=True)

    @server.app.get("/profiles", dependencies=[Depends(server._verify_auth)])
    def profiles():
        status = {}
        for name in NAMES:
            try:
                reference(name, CLIPS, soundfile.info)
                status[name] = "Ready"
            except ValueError as error:
                status[name] = str(error)
            except (RuntimeError, OSError):
                status[name] = "Unreadable clip"
        return status

    @server.app.post("/profile-tts", dependencies=[Depends(server._verify_auth)])
    async def profile_tts(req: server.TTSRequest):
        name = req.voice or "builtin"
        try:
            path = None if name == "builtin" else reference(name, CLIPS, soundfile.info)
        except (RuntimeError, OSError, ValueError) as error:
            raise HTTPException(422, "Reference unavailable") from error
        async with server._gpu_lock:
            job = asyncio.create_task(asyncio.to_thread(render, server, req.text, path))
            try:
                audio = await asyncio.shield(job)
            except asyncio.CancelledError:
                await job
                raise
        return Response(content=audio, media_type="audio/wav", headers={"X-TTS-Voice":name})
