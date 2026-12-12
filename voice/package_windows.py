"""Create the private Windows kit and the public app-only update archive."""
import shutil
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

root = Path(__file__).resolve().parents[1]
# App files shipped in both the kit and every update. Updates never include voices or local data.
app = ["Setup.cmd", "target/release/agent.exe", "target/release/studio.exe"]
app += ["voice/" + name for name in (
    "bridge.py", "chat.py", "host.py", "profiles.py", "worker.py", "previews.py",
    "requirements.txt", "cuda.lock", "models.lock")]
# Allo Clean is embedded in agent.exe; the SIL OFL asks for its license to travel with it.
LICENSES = {"licenses/AlloClean-OFL.txt": "crates/launcher/assets/fonts/OFL.txt"}
files = list(app)
for name in ("jarvis", "ultron", "cowboy"):
    files += [f"local/voices/{name}.mp3", f"local/previews/{name}.wav"]


def update_archive(path: Path) -> Path:
    """Write the update ZIP with paths relative to the install folder."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with ZipFile(path, "w", ZIP_DEFLATED, compresslevel=6) as archive:
        for item in app:
            archive.write(root / item, item)
        for name, source in LICENSES.items():
            archive.write(root / source, name)
    return path


def kit(path: Path = root / "local/Agent-Windows-private.zip") -> Path:
    with ZipFile(path, "w", ZIP_DEFLATED, compresslevel=2) as kit:
        kit.write(shutil.which("uv.exe"), "Agent/uv.exe")
        for item in files:
            kit.write(root / item, "Agent/" + item)
        for name, source in LICENSES.items():
            kit.write(root / source, "Agent/" + name)
    return path


if __name__ == "__main__":
    print(kit())
