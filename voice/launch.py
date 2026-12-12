"""Start the opt-in local voice session or exercise it with synthetic audio."""
from pathlib import Path
import os
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
os.chdir(root)
worker = Path(os.getenv("JEFF_WORKER_DIR", Path.home() / "Jeff-Bot/voice_worker"))
python = worker / "venv/Scripts/python.exe"
helper = root / "local/voice-env/Scripts/python.exe"
if not python.exists() or not helper.exists():
    sys.exit("Local voice environments missing. See README, Local voice.")
verify = "--verify" in sys.argv
if not verify:
    subprocess.run(["cargo", "build", "--release", "-p", "studio"], check=True)
sys.exit(subprocess.call([str(python), "-B", "voice/worker.py",
                          "--verify" if verify else "--studio"]))
