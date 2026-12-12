# Companion

A Windows desktop assistant for a second monitor. The character stays responsive during long tasks. The display reports what the assistant actually did, which app it used and when it needs you.

Start with [architecture](docs/ARCHITECTURE.md), [character direction](docs/CHARACTER.md), [runtime contract](docs/RUNTIME.md) and the [delivery plan](tasks/ROADMAP.md). The [first assignment](tasks/001-viewer.md) is a standalone visual proof.

## Desktop launcher

Open the local Companion shortcut or double-click `target/release/companion.exe` for the native Windows GPUI launcher. Build both programs with `cargo build --release -p studio -p companion`. The launcher opens Studio in a separate process. Voice sessions also use the existing local Python worker environments. Older shortcuts through Companion.pyw still work.

Run `target\release\companion.exe --check` for a brief window check or `target\release\companion.exe --check-session` to load the local models, run the 40-frame Studio smoke test and exit without recording.

Choose a profile, local clip preference, shortcut and tap mode. Save stores only the non-secret preferences. Play sample uses a previously generated WAV through Windows default output. Studio opens the renderer alone. Launch assistant starts both local models and the voice window. The masked DeepSeek and Jev fields are optional and apply to the launched process only. Close the voice window to release the models. The startup log is local/session.log.

Tab hides or restores the controls on the pure black canvas. F11 toggles fullscreen. Starting a recording restores the panel. To regenerate the private WAV samples from the reference clips on this PC, run the Jeff worker virtual environment's Python executable with `-B voice/worker.py --previews`. These files live under local/previews and stay out of version control.

## Foundation

Run `cargo test --workspace` from the repository root. The initial workspace contains a dependency-free presentation reducer and thirteen expression identifiers. See the latest handoff for implemented features. The example workload is synthetic. No provider account, microphone, NAS or running Jeff Bot is needed for the viewer.

Working name and package names are provisional. The two user-supplied images in assets/references are local art direction. Exclude them from distributed binaries. Keep personal data in local/ during development.

## Local voice

Run `python voice/launch.py` from the repository root. Allow time for the cached Chatterbox and Whisper models to load. The launcher builds the release studio, starts a separate local worker on a private loopback port with the built-in voice, then opens the voice panel. Close the studio to shut down the managed worker. The default studio and scripted demo never start the audio helper. Use Ctrl+Space by default or select F8, F9 or F10 while the voice window is focused. The status shows press and release events. Tap to toggle lets you press once to start and once to finish. Shortcuts are window-local. The selected key, toggle mode, output name and profile are saved in local/voice-settings.json.

- With the voice panel focused, hold Ctrl+Space, wait for Listening, speak, then release. Alternatively click Record, speak, then click Finish and transcribe. Check the displayed input name and green Mic input meter while talking. The separate audio helper reads the default input for up to 15 seconds. A successful transcript replaces the text in the editor.
- Select Audio output and click Test sound to check the route without calling a model. Read aloud and spoken answers use that same device. If the saved device is absent, the studio uses Windows default.
- Edit the text or type your own and click Read aloud. Stop interrupts playback. The selected shortcut also interrupts and requests a new recording. Switching to Studio with F2 cancels voice work. Losing focus stops recording but leaves speech and replies running. Already running model inference can finish but its stale result is discarded.
- Recording and Read aloud are local. The managed worker suppresses its normal transcript info logs. There is no wake word or computer control.

### Switching profiles

In the managed voice panel, choose Original, JARVIS or Ultron. Preview voice speaks a sample locally. Both custom styles work with the built-in voice by default. Their colors and eye shapes blend on selection. Reduced motion applies the palette immediately. The profile changes the phrasing requested from DeepSeek while preserving the same conversation and tool settings.

For custom speech place one authorized, clean, single-speaker recording per profile in the ignored local/voices directory. Name the files jarvis.wav and ultron.wav. MP3, FLAC and OGG are also accepted. Use 6 to 30 seconds, ideally about 15 seconds without music. Click Check worker after changing files, select the profile and enable Use local reference clip. The checkbox applies to both custom profiles. Missing, invalid or duplicate clips block reference playback. Uncheck it or select Original to return to built-in speech.

Switching cancels active playback, recording or generation. Completed turns remain available. Reference audio is processed locally. The managed launcher isolates voice selection. External standalone Jeff workers keep their own default voice and cannot load these profile clips through this adapter.

### Optional online answers

From an interactive terminal run `python voice/launch.py --chat` to enter fresh keys at hidden prompts for this session. Skip Jev with Enter. The launcher also accepts DEEPSEEK_API_KEY and TYPESAFE_API_KEY from its environment. Keep them out of source files and chat.

Click Ask DeepSeek to send the editor text and up to four completed turns to deepseek-flash. Each request can incur charges. Speak answer locally uses the current speech worker. Allow web search opts into DeepSeek hosted search and HTTPS citation links. The optional Jev setting sends the current prompt separately to TypeSafe for a positive sentiment score that can change the speaking expression. Neither service can perform local actions. Clear chat discards conversation context. Stop discards late events but cannot retract a submitted request or its charges. Local recording never automatically sends a prompt.
- If running an existing Jeff-compatible worker, `cargo run -p studio -- --voice` connects to 127.0.0.1 on VOICE_WORKER_PORT (default 8100). It uses that worker's own voice and logging settings. The helper uses VOICE_WORKER_TOKEN from the environment when configured. The text editor stays available if the worker fails.

The Windows launcher expects Python 3.11, the existing Jeff-Bot/voice_worker virtual environment under the user profile (override JEFF_WORKER_DIR if moved), and cached models. The companion helper environment was created locally. To rebuild it run `python -m venv local/voice-env` followed by `local/voice-env/Scripts/python.exe -m pip install -r voice/requirements.txt`.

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
