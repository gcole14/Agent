# Development agreement

Read README.md and the assigned task first. Work only on the assigned slice. Preserve existing user edits. Keep subsequent work in this workspace. No external publishing, provider charges, additional agents or edits to Jeff Bot. No microphone, screen capture or computer control in the viewer. Use the local reference sheets as visual guidance.

Use stable Rust 2024 and commit Cargo.lock for reproducibility. Keep companion-core independent of window, GPU, runtime and provider libraries. Prefer one executable with modules until boundaries need a separate process. Never block the window thread on I/O, inference or task completion. Review dependency compatibility before expanding the stack.

Run cargo fmt --all -- --check, cargo test --workspace and cargo clippy --workspace --all-targets -- -D warnings. Run the relevant acceptance scenario. Distinguish compiled, executed and visually inspected results. Use captures/ for local evidence. Report files, commands, measured results, limitations and next task in a short handoff. No full logs unless needed to diagnose a failure. After two unsuccessful fixes to the same issue, document the smallest reproduction and seek design review.
