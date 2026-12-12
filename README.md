# Companion

A Windows desktop assistant for a second monitor. The character stays responsive during long tasks. The display reports what the assistant actually did, which app it used and when it needs you.

Start with [architecture](docs/ARCHITECTURE.md), [character direction](docs/CHARACTER.md), [runtime contract](docs/RUNTIME.md) and the [delivery plan](tasks/ROADMAP.md). The [first assignment](tasks/001-viewer.md) is a standalone visual proof.

## Foundation

Run `cargo test --workspace` from the repository root. The initial workspace contains a dependency-free presentation reducer and thirteen expression identifiers. See the latest handoff for implemented features. The example workload is synthetic. No provider account, microphone, NAS or running Jeff Bot is needed for the viewer.

Working name and package names are provisional. The two user-supplied images in assets/references are local art direction. Exclude them from distributed binaries. Keep personal data in local/ during development.

## Character viewer

Launch the offline viewer with `cargo run -p studio`. Use keys `1`–`5` to select Calm, Warm, Listening, Curious and Thinking; `R` resets the pose; `F11` toggles borderless fullscreen on the current monitor; `Esc` exits fullscreen or closes the window. `cargo run -p studio -- --smoke` runs a bounded GPU render smoke pass.
