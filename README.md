# Companion

A Windows desktop assistant for a second monitor. The character stays responsive during long tasks. The display reports what the assistant actually did, which app it used and when it needs you.

Start with [architecture](docs/ARCHITECTURE.md), [character direction](docs/CHARACTER.md), [runtime contract](docs/RUNTIME.md) and the [delivery plan](tasks/ROADMAP.md). The [first assignment](tasks/001-viewer.md) is a standalone visual proof.

## Foundation

Run `cargo test --workspace` from the repository root. The initial workspace contains a dependency-free presentation reducer and thirteen expression identifiers. See the latest handoff for implemented features. The example workload is synthetic. No provider account, microphone, NAS or running Jeff Bot is needed for the viewer.

Working name and package names are provisional. The two user-supplied images in assets/references are local art direction. Exclude them from distributed binaries. Keep personal data in local/ during development.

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
