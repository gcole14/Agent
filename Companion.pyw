from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parent
launcher = root / "target/release/companion.exe"
if launcher.is_file():
    subprocess.Popen([str(launcher), *sys.argv[1:]], cwd=root)
else:
    import ctypes

    ctypes.windll.user32.MessageBoxW(
        None,
        "Build the launcher first with cargo build --release -p studio -p companion",
        "Companion",
        0x30,
    )
