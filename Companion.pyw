"""Windows desktop entry point. No provider keys are written to settings."""
import ctypes
import json
import os
from pathlib import Path
import subprocess
import sys
import tkinter as tk
import winsound

ROOT = Path(__file__).resolve().parent
SETTINGS = ROOT / "local/voice-settings.json"
STUDIO = ROOT / "target/release/studio.exe"
WORKER = Path(os.getenv("JEFF_WORKER_DIR", Path.home() / "Jeff-Bot/voice_worker")) / "venv/Scripts/python.exe"
NAMES = ["Original", "JARVIS", "Ultron"]
KEYS = ["Ctrl+Space", "F8", "F9", "F10"]
BG, PANEL, TEXT, MUTED, BLUE = "#000000", "#171b22", "#f3f6fa", "#abb4c4", "#89dffa"


def settings():
    try:
        data = json.loads(SETTINGS.read_text(encoding="utf8"))
        if isinstance(data, dict) and data.get("profile") in range(3) and data.get("shortcut") in range(4):
            return data
    except (ValueError, OSError):
        pass
    return dict(profile=0, shortcut=0, toggle=False, clip=False, output=None)


class Launcher:
    def __init__(self, window):
        self.w = window
        window.title("Companion")
        window.configure(bg=BG)
        window.resizable(False, False)
        self.proc = None
        self.profile = tk.IntVar()
        self.shortcut = tk.IntVar()
        self.clip = tk.BooleanVar()
        self.toggle = tk.BooleanVar()
        self.status = tk.StringVar(value="Ready  /  Local voice")
        self.load()
        body = tk.Frame(window, bg=BG, padx=26, pady=20)
        body.pack(fill="both")
        def label(text, size=10, color=MUTED):
            tk.Label(body, text=text, bg=BG, fg=color, font=("Segoe UI", size, "bold"),
                     anchor="w").pack(fill="x", pady=(6, 4))
        def row():
            bar = tk.Frame(body, bg=BG)
            bar.pack(fill="x", pady=3)
            return bar
        def button(parent, text, command, primary=False):
            b = tk.Button(parent, text=text, command=command, bg=BLUE if primary else PANEL,
                          fg=BG if primary else TEXT, activebackground="#c3eafa",
                          font=("Segoe UI", 10, "bold"), bd=0, padx=13, pady=8, cursor="hand2")
            b.pack(side="left", expand=True, fill="x", padx=2)
            return b
        def options(items, var):
            bar = row()
            for i, name in enumerate(items):
                tk.Radiobutton(bar, text=name, variable=var, value=i, indicatoron=False,
                               bg=PANEL, fg=TEXT, selectcolor="#245771", activebackground="#326580",
                               activeforeground=TEXT, bd=0, font=("Segoe UI", 10), padx=10, pady=6,
                               cursor="hand2").pack(side="left", fill="x", expand=True, padx=2)
        def check(bar, text, variable):
            tk.Checkbutton(bar, text=text, variable=variable, bg=BG, fg=TEXT, selectcolor=PANEL,
                           activebackground=BG, activeforeground=BLUE, font=("Segoe UI", 10)).pack(side="left")
        label("COMPANION    /    DESKTOP", 10, BLUE)
        label("Start a session", 21, TEXT)
        label("Voice profile")
        options(NAMES, self.profile)
        bar = row()
        check(bar, "Use local clip", self.clip)
        button(bar, "Play saved sample", self.preview)
        label("Recording shortcut")
        options(KEYS, self.shortcut)
        check(row(), "Tap to toggle recording", self.toggle)
        label("Optional API keys    /    this session only")
        self.entries = {}
        for name, key in (("DeepSeek", "DEEPSEEK_API_KEY"), ("Jev", "TYPESAFE_API_KEY")):
            bar = row()
            tk.Label(bar, text=name, width=10, anchor="w", bg=BG, fg=MUTED,
                     font=("Segoe UI", 10)).pack(side="left")
            field = tk.Entry(bar, bg=PANEL, fg=TEXT, insertbackground=BLUE,
                             show="*", width=29, relief="flat", font=("Segoe UI", 11))
            field.pack(side="left", expand=True, fill="x", ipady=4)
            self.entries[key] = field
        tk.Label(body, textvariable=self.status, wraplength=355, justify="left", anchor="w",
                 bg=BG, fg=BLUE, font=("Segoe UI", 10)).pack(fill="x", pady=10)
        bar = row()
        button(bar, "Save", self.save)
        button(bar, "Studio", lambda: self.start(False))
        button(bar, "Launch assistant", lambda: self.start(True), True)
        window.protocol("WM_DELETE_WINDOW", self.close)

    def load(self):
        data = settings()
        for var, key in ((self.profile,"profile"),(self.clip,"clip"),(self.toggle,"toggle"),(self.shortcut,"shortcut")):
            var.set(data.get(key, False))

    def save(self):
        if self.proc:
            self.status.set("Close the active studio before changing startup settings.")
            return False
        data = settings()
        data.update(profile=self.profile.get(), shortcut=self.shortcut.get(),
                    toggle=self.toggle.get(), clip=self.clip.get())
        try:
            SETTINGS.parent.mkdir(exist_ok=True)
            tmp = SETTINGS.with_suffix(".new")
            tmp.write_text(json.dumps(data), encoding="utf8")
            tmp.replace(SETTINGS)
        except OSError as error:
            self.status.set(str(error))
            return False
        self.status.set("Settings saved.")
        return True

    def preview(self):
        name = NAMES[self.profile.get()].lower()
        path = ROOT / "local/previews" / (name + ".wav")
        if not path.exists():
            self.status.set("Choose JARVIS or Ultron for a saved sample.")
            return
        try:
            winsound.PlaySound(str(path), winsound.SND_FILENAME | winsound.SND_ASYNC | winsound.SND_NODEFAULT)
            self.status.set("Saved sample on Windows default output.")
        except RuntimeError:
            self.status.set("Could not play the saved sample.")

    def start(self, voice):
        if "--check-session" not in sys.argv and not self.save():
            return
        if not STUDIO.exists():
            self.status.set("Build the studio release first. See README.")
            return
        env = os.environ.copy()
        if voice:
            for key, entry in self.entries.items():
                if entry.get().strip():
                    env[key] = entry.get().strip()
                entry.delete(0, "end")
        cmd = [str(WORKER), "-B", "voice/worker.py", "--studio"] if voice else [str(STUDIO)]
        if "--check-session" in sys.argv:
            cmd.append("--studio-smoke")
        try:
            with (ROOT / "local/session.log").open("wb") as log:
                self.proc = subprocess.Popen(cmd, cwd=ROOT, env=env, stdin=subprocess.DEVNULL,
                    stdout=log, stderr=subprocess.STDOUT, creationflags=subprocess.CREATE_NO_WINDOW)
        except OSError as error:
            self.status.set(str(error))
            return
        self.status.set("Loading local models. The assistant opens when ready." if voice else "Studio running.")
        self.w.after(500, self.poll)

    def poll(self):
        code = self.proc.poll()
        if code is None:
            self.w.after(500, self.poll)
            return
        self.proc = None
        self.load()
        self.status.set("Session ended." if not code else "Startup or session error. See local/session.log.")

    def close(self):
        self.w.destroy()


if __name__ == "__main__":
    ctypes.windll.user32.SetProcessDPIAware()
    root = tk.Tk()
    app = Launcher(root)
    if "--check-session" in sys.argv:
        root.withdraw()
        app.start(True)
        if app.proc is None:
            sys.exit(app.status.get())
        sys.exit(app.proc.wait())
    elif "--check" in sys.argv:
        root.withdraw()
        root.update_idletasks()
        assert STUDIO.exists() and WORKER.exists()
        print("Launcher layout", root.winfo_reqwidth(), root.winfo_reqheight(), NAMES[app.profile.get()])
        root.destroy()
    else:
        root.mainloop()
