# 001 Viewer result

Implemented `crates/studio` as an offline winit/wgpu viewer using a WGSL analytic ellipsoid bust, soft color fields, surface dots, luminous eyes, idle bob, cursor tracking, and eased preset changes. The original `companion-core` API remains unchanged. Added launch controls to README and committed the resolved dependency graph in Cargo.lock.

## Run

```powershell
cargo run -p studio
```

Keys `1`–`5` select Calm, Warm, Listening, Curious and Thinking; `R` resets; `F11` toggles borderless fullscreen; `Esc` exits fullscreen or closes. `cargo run -p studio -- --smoke` executes the bounded GPU smoke pass.

## Checks

- Compiled: `cargo check -p studio` passed.
- Executed: `cargo test --workspace` passed (5 unit tests, 0 failures); `cargo clippy --workspace --all-targets -- -D warnings` passed; `cargo fmt --all -- --check` passed.
- Executed on the local Windows GPU: `cargo run -p studio -- --smoke` completed 40 rendered frames, changed the selected preset during the run, and exited successfully.
- Visual inspection: not performed. The workspace prohibits capture and computer control, so 1280×720 framing, portrait layout, eye expression quality, and neck attachment during turning remain unverified. The smoke result establishes pipeline operation only.

## Files and limits

Changed `crates/studio/Cargo.toml`, `crates/studio/src/main.rs`, `Cargo.lock`, and `README.md`; added this result note. The shader currently provides a simple shared palette transition and oval eye treatment; detailed pose-specific lids, full expression fidelity, visual acceptance at both aspect ratios, sliders, export and remaining expressions are deferred.
