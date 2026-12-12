# Agent

A Windows desktop assistant for a second monitor. The character stays responsive during long tasks. The display reports what the assistant actually did, which app it used and when it needs you.

Start with [architecture](docs/ARCHITECTURE.md), [character direction](docs/CHARACTER.md), [runtime contract](docs/RUNTIME.md) and the [delivery plan](tasks/ROADMAP.md). The [first assignment](tasks/001-viewer.md) is a standalone visual proof.

## Windows GPU setup

**Users:** download `Agent-Setup-<version>.exe` from the latest GitHub release and run it. It installs per user (no admin) to `%LOCALAPPDATA%\Programs\Agent`, adds Start menu (and optionally desktop) shortcuts, then sets up the local voice engine in a console window: it checks for NVIDIA drivers, uses bundled uv to find or download Python 3.11, installs separate helper and CUDA 12.8 inference environments, downloads Whisper and Chatterbox and runs a GPU smoke test. Allow about 9 GB of disk space and time for the downloads. If that step fails, run `Setup.cmd` in the install folder to retry. Uninstall from Windows Settings removes the app, its Python environments and settings; the shared Hugging Face model cache in your user profile and saved API keys in Credential Manager stay. AMD, Intel and CPU inference are unsupported. After setup, the local voice engine works offline.

**From source:** extract the whole ZIP or clone the repository, then run `Setup.cmd` from that folder (it cannot run from inside a ZIP). A source checkout has no built programs, so Setup builds them with `cargo` first; install Rust from https://rustup.rs with the Visual Studio C++ build tools. Setup also needs uv (`winget install astral-sh.uv`). Voice clips are not in the repository; add them to local/voices (see Switching profiles). For a development checkout, run `Setup.cmd --test` to skip shortcut creation and the interactive launch.

**Packaging:** build both release executables, then `python voice/package_windows.py --installer` writes `local/installer/Agent-Setup-<version>.exe` (needs Inno Setup 6: `winget install JRSoftware.InnoSetup`). The installer includes the three voice clips unless you add `--no-voices`; only distribute it with permission for every included voice. `python voice/package_windows.py` still writes the older private ZIP kit. Settings, provider credentials, logs and the model cache are never packaged.

## Desktop launcher

Open the Agent shortcut or double-click `target/release/agent.exe` for the native Windows GPUI launcher. The launcher follows FastDeck's layout in a dark palette: a sidebar with Assistant, Voice, Models and Updates pages, cards, a rose-to-orange accent taken from the icon and Josh Puckett's Allo typeface (SIL OFL, assets/fonts, from github.com/joshpuckett/allo), which Studio and the voice window use too. `--page voice` opens a specific page. Build both programs with `cargo build --release -p studio -p agent`. The launcher opens Studio in a separate process. Voice sessions also use the existing local Python worker environments. Older shortcuts through Companion.pyw still work.

Run `target\release\agent.exe --check` for a brief window check or `target\release\agent.exe --check-session` to load the local models, run the 40-frame Studio smoke test and exit without recording.

Enter an optional preferred name and set a primary and alternate recording shortcut. Type bindings such as Ctrl+Space, Ctrl+Shift+R or F8, then click Save. Letters, digits and Space require Ctrl or Alt. Function keys can be used by themselves except for Studio's F2 and F11. Save writes preferences to local/voice-settings.json and nonblank keys to the current Windows account's Credential Manager. Blank key fields keep the credentials saved for each model slot and endpoint. To remove a key, delete its Companion entry under Windows Credentials (stored keys keep the earlier name so they survive the rename). Play sample uses a previously generated WAV through Windows default output. Studio opens the renderer alone. Launch assistant starts both local models and the voice window. The Thinking and Decision slots use DeepSeek and Jev by default. Launch without Save to override a stored key for one session. Close the voice window to release the models. The startup log is local/session.log.

Tab hides or restores the controls on the pure black canvas. F11 toggles fullscreen. Starting a recording restores the panel. To regenerate the private WAV samples from the reference clips on this PC, run `local/models/Scripts/python.exe -B voice/worker.py --previews`. These files live under local/previews and stay out of version control.

## Releases and updates

Installed copies check for a newer release on start and every six hours. When one exists the launcher shows a banner with the first line of the release notes and an **Update and restart** button. The Updates page checks on demand and shows the full release notes. Updates are disabled while a session or Studio is running.

The update downloads an app-only ZIP (Setup.cmd, both executables and the voice scripts), verifies its SHA-256 against the feed, swaps the files in place and reopens Agent. Replaced files are kept as `*.old` until the next start, and a failed install restores them. Voices, previews, settings, models and the Python environments under local/ are never touched. If the Python requirement locks changed, Setup.cmd reruns instead of a plain restart.

To publish:

1. release.json names the repository (`gcole14/Agent`). Clients download releases without signing in, so the repository must be public. Copies built before this setting existed cannot see updates and need the installer once.
2. Commit your changes, then run `python release.py 0.2.0 --notes "What changed" --publish`. The script bumps the workspace version, runs fmt, tests and clippy, builds both executables, writes `local/releases/v0.2.0/` (installer, update ZIP and latest.json), commits and tags the release, pushes and uploads all three with `gh release create`. Add `--no-voices` to leave the clips out of the installer. Omit `--publish` to build and tag only; the script prints the upload command.

Installed copies read `https://github.com/<repo>/releases/latest/download/latest.json`. To test against a local feed, set `AGENT_UPDATE_FEED` to the absolute path of a latest.json whose `url` is an absolute path to the ZIP. Regenerate the icon from the transparent assets/brand/agent.png with `python assets/brand/make_icon.py` (needs Pillow). It removes stray specks and uses a head-only crop at 16-32 px.

## Foundation

Run `cargo test --workspace` from the repository root. The initial workspace contains a dependency-free presentation reducer and thirteen expression identifiers. See the latest handoff for implemented features. The example workload is synthetic. No provider account, microphone, NAS or running Jeff Bot is needed for the viewer.

The app is named Agent. Internal identifiers such as companion-core, the COMPANION_* environment variables and Credential Manager entries keep the earlier name. The two user-supplied images in assets/references are local art direction. Exclude them from distributed binaries. Keep personal data in local/ during development.

## Local voice

Run `python voice/launch.py` from the repository root. Allow time for the cached Chatterbox and Whisper models to load. The launcher builds the release studio, starts a separate local worker on a private loopback port with JARVIS as the default, then opens the voice panel. Close the studio to shut down the managed worker. The default studio and scripted demo never start the audio helper. Both shortcuts work while the voice window is focused. They default to Ctrl+Space and F8. Existing settings retain the previously selected key as the primary. The status shows press and release events. Tap to toggle lets you press once to start and once to finish. Shortcuts are window-local. The name, both shortcuts, toggle mode, output name and profile are saved in local/voice-settings.json.

- With the voice panel focused, hold Ctrl+Space, wait for Listening, speak, then release. Alternatively click Record, speak, then click Finish and transcribe. Check the displayed input name and green Mic input meter while talking. The separate audio helper reads the default input for up to 15 seconds. A successful transcript replaces the text in the editor.
- Select Audio output and click Test sound to check the route without calling a model. Read aloud and spoken answers use that same device. If the saved device is absent, the studio uses Windows default.
- Edit the text or type your own and click Read aloud. Stop interrupts playback. The selected shortcut also interrupts and requests a new recording. Switching to Studio with F2 cancels voice work. Losing focus stops recording but leaves speech and replies running. Already running model inference can finish but its stale result is discarded.
- Recording and Read aloud are local. The managed worker suppresses its normal transcript info logs. There is no wake word or computer control.

### Switching profiles

Choose JARVIS, Ultron or Cowboy. Preview voice synthesizes locally. Changing profiles also changes conversational style while keeping chat history. The default is JARVIS, including when upgrading from Original.

Place one authorized single-speaker recording per profile in local/voices, named jarvis.mp3, ultron.mp3 and cowboy.mp3. WAV, FLAC and OGG are also supported by the worker. Use 6 to 30 seconds of clean speech. Click Check worker after changing files. Missing or duplicate references block playback. Regenerate saved previews after replacing clips.

Switching cancels active playback, recording or generation. Completed turns remain available. Reference audio is processed locally. The managed launcher isolates voice selection. External standalone Jeff workers keep their own default voice and cannot load these profile clips through this adapter.

### Optional online answers

From an interactive terminal run `python voice/launch.py --chat` to enter fresh keys at hidden prompts for this session. Skip Jev with Enter. The launcher also accepts DEEPSEEK_API_KEY and TYPESAFE_API_KEY from its environment. Keep them out of source files and chat.

In the launcher, set each model's full Chat Completions API endpoint, model ID and API key. Use HTTPS for remote services and HTTP for localhost. For example, a running Ollama instance can use `http://localhost:11434/v1/chat/completions` with an installed model ID and a blank key. Existing DeepSeek and Jev keys still work with their default endpoints.

- **Thinking** generates the conversational answer. Ask sends your text, optional preferred name and up to four completed turns to that endpoint. Speak answer uses the local speech worker. DeepSeek's hosted search remains an opt-in option on the default Thinking endpoint.
- **Decision** optionally sends the current prompt to a second model to choose the assistant's expression. Enable it in Studio. It has no access to the conversation history or desktop actions.

Cloud requests may incur charges. Clear chat discards conversation context. Stop discards late events but cannot retract a submitted request. Recording never automatically sends a prompt.

Run `python voice/launch.py --verify` to test both real models with generated WAV and the Rust helper connection, without opening audio devices. Run `local/voice-env/Scripts/python.exe -B voice/test_bridge.py` for offline interruption and failure tests.

## Offline assistant demo

Run `cargo run -p studio -- --demo` or press F2 in the studio. Type a project note and press Enter or Prepare draft. The character thinks for 15 seconds while the window continues drawing. Review the exact draft and approve a silent speech preview or decline. Stop cancels the current run, including during the preview. To try a failed run, check Simulate a failure before submitting. F2 returns to the studio once the run ends.

Notes and Companion are scripted app and project labels. Text stays in memory. There is no file creation, live app inspection, voice output, external tool or language model in this demo. Approval waits until you choose, stop, or close the session.

For a bounded diagnostic, `cargo run -p studio -- --demo-smoke` uses a fixed sample and automatically accepts only the simulated review after one second. It checks redraw continuity, the silent speech phase and completion. The interactive demo never auto-approves.

## Character studio

Launch with `cargo run -p studio` at the repository root. The floating panel can be dragged aside. Press Tab for an unobstructed view and Tab again to tune.

- Left and right arrows cycle all 13 poses. The dropdown shows their names. Number keys 1 through 9 and 0 pick the first ten.
- Adjust eye size, curvature, glow, dot density, saturation, light, head turn and tempo. Reduced motion removes cursor tracking, idle movement and crown spikes.
- Select a Look slot (1-3) and Save to replace that local preset. Load restores pose and controls. Reset or R restores defaults without deleting saved looks. The studio opens at defaults. Slots live under local/look-N.json.
- F11 toggles fullscreen on the current monitor. Escape leaves fullscreen or closes the window.

Run `cargo run -p studio -- --smoke` for a bounded 40-frame GPU check. Run `cargo test -p studio art_proof -- --ignored` for offscreen renders in captures/. Open expressions.png for the grid and motion.png for the animated blink and turn. Stills are named by width and zero-based pose index. These use factory settings independent of saved looks.

## Desktop behavior

Move the studio to the desired monitor and close normally. The next launch restores windowed size and position from `local/placement.json` using the display name and logical units. Missing displays fall back to the primary. Fullscreen is always explicit with F11. Delete the placement file while the studio is closed to return to Windows defaults.

The active target follows monitor refresh up to 120 Hz. After four seconds without input, the studio targets 20 FPS. Press Q or use Quiet mode to freeze idle movement and cursor tracking and target 4 FPS while unattended. The panel remains interactive. Quiet mode is temporary and separate from saved looks. Minimized windows suspend rendering.

Run `cargo run --release -p studio -- --benchmark` to measure the windowed renderer. The diagnostic opens a 1280 by 720 window, hides its panel, measures active and ambient modes for 60 seconds each, then quiet and minimized for five seconds each. Each phase warms up for two seconds. It minimizes only its own window, prints frame interval and draw wall-time percentiles, then exits. Diagnostic and smoke runs leave saved placement alone. Draw timing includes presentation waits and does not measure GPU utilization.
