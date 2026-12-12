# Companion

A Windows desktop assistant for a second monitor. The character stays responsive during long tasks. The display reports what the assistant actually did, which app it used and when it needs you.

Start with [architecture](docs/ARCHITECTURE.md), [character direction](docs/CHARACTER.md), [runtime contract](docs/RUNTIME.md) and the [delivery plan](tasks/ROADMAP.md). The [first assignment](tasks/001-viewer.md) is a standalone visual proof.

## Foundation

Run `cargo test --workspace` from the repository root. The initial workspace contains a dependency-free presentation reducer and thirteen expression identifiers. See the latest handoff for implemented features. The example workload is synthetic. No provider account, microphone, NAS or running Jeff Bot is needed for the viewer.

Working name and package names are provisional. The two user-supplied images in assets/references are local art direction. Exclude them from distributed binaries. Keep personal data in local/ during development.

## Character studio

Launch with `cargo run -p studio` at the repository root. The floating panel can be dragged aside. Press Tab for an unobstructed view and Tab again to tune.

- Left and right arrows cycle all 13 poses. The dropdown shows their names. Number keys 1 through 9 and 0 pick the first ten.
- Adjust eye size, curvature, glow, dot density, saturation, light, head turn and tempo. Reduced motion removes cursor tracking, idle movement and crown spikes.
- Select a Look slot (1?3) and Save to replace that local preset. Load restores pose and controls. Reset or R restores defaults without deleting saved looks. The studio opens at defaults. Slots live under local/look-N.json.
- F11 toggles fullscreen on the current monitor. Escape leaves fullscreen or closes the window.

Run `cargo run -p studio -- --smoke` for a bounded 40-frame GPU check. Run `cargo test -p studio art_proof -- --ignored` for offscreen renders in captures/. Open expressions.png for the grid and motion.png for the animated blink and turn. Stills are named by width and zero-based pose index. These use factory settings independent of saved looks.
