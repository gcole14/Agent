"""Create a local Windows kit with only explicitly selected voice assets."""
import shutil
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

root = Path(__file__).resolve().parents[1]
files = ["Setup.cmd", "target/release/companion.exe", "target/release/studio.exe"]
files += ["voice/" + name for name in (
    "bridge.py", "chat.py", "host.py", "profiles.py", "worker.py", "previews.py",
    "requirements.txt", "cuda.lock", "models.lock")]
for name in ("jarvis", "ultron", "cowboy"):
    files += [f"local/voices/{name}.mp3", f"local/previews/{name}.wav"]
if __name__ == "__main__":
    with ZipFile(root / "local/Companion-Windows-private.zip", "w", ZIP_DEFLATED, compresslevel=2) as kit:
        kit.write(shutil.which("uv.exe"), "Companion/uv.exe")
        for item in files:
            kit.write(root / item, "Companion/" + item)
