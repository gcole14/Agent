"""Create the Windows installer, the private kit and the app-only update archive.

    python voice/package_windows.py              # private ZIP kit with voices
    python voice/package_windows.py --installer  # Agent-Setup-<version>.exe (needs Inno Setup 6)
    python voice/package_windows.py --installer --no-voices
"""
import os
import re
import shutil
import subprocess
import sys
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
VOICES = []
for name in ("jarvis", "ultron", "cowboy"):
    VOICES += [f"local/voices/{name}.mp3", f"local/previews/{name}.wav"]
files = app + VOICES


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


def version() -> str:
    cargo = (root / "Cargo.toml").read_text(encoding="utf-8")
    return re.search(r'\[workspace\.package\][^\[]*?\nversion = "([^"]+)"', cargo, re.S).group(1)


def iscc() -> Path:
    candidates = [shutil.which("ISCC.exe")]
    for base in (os.environ.get("LOCALAPPDATA"), os.environ.get("ProgramFiles(x86)"), os.environ.get("ProgramFiles")):
        if base:
            candidates.append(str(Path(base) / "Programs/Inno Setup 6/ISCC.exe"))
            candidates.append(str(Path(base) / "Inno Setup 6/ISCC.exe"))
    for candidate in candidates:
        if candidate and Path(candidate).is_file():
            return Path(candidate)
    sys.exit("Inno Setup 6 is required: winget install JRSoftware.InnoSetup")


def installer(voices: bool = True, out: Path = root / "local/installer") -> Path:
    """Stage the app (plus uv and optionally the voice clips) and compile Agent-Setup-<version>.exe."""
    stage = out / "stage"
    shutil.rmtree(stage, ignore_errors=True)
    copies = {f"app/{item}": item for item in app}
    copies.update({f"app/{name}": source for name, source in LICENSES.items()})
    if voices:
        copies.update({f"voices/{item}": item for item in VOICES})
    for dest, source in copies.items():
        target = stage / dest
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(root / source, target)
    uv = shutil.which("uv.exe") or sys.exit("uv is required: winget install astral-sh.uv")
    shutil.copy2(uv, stage / "app/uv.exe")
    current = version()
    command = [str(iscc()), "/Qp", f"/DAppVersion={current}", f"/DRoot={root}",
               f"/DStageDir={stage}", f"/DOutputDir={out}"]
    if voices:
        command.append("/DWithVoices")
    subprocess.run(command + [str(root / "installer/agent.iss")], check=True)
    shutil.rmtree(stage, ignore_errors=True)
    return out / f"Agent-Setup-{current}.exe"


if __name__ == "__main__":
    if "--installer" in sys.argv:
        print(installer(voices="--no-voices" not in sys.argv))
    else:
        print(kit())
