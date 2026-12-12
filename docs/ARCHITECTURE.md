# Local desktop architecture

## Decisions

Windows first, local session owner, optional remote inference. No NAS dependency for interaction. The second monitor is a surface the user can move or dismiss. The assistant survives a detached display. Local execution does not imply offline answers. Show the selected provider and what context leaves the device.

Use Rust, winit, wgpu and WGSL. The head needs custom surface math and a predictable render loop. Start with procedural geometry and analytic eyes. Move to authored GLB morphs only if silhouette review demands them. Use egui for tuning after the viewer passes review. Avoid adding a second window framework until a specific accessibility or interface requirement justifies it.

## Ownership and data flow

    Mouse / keyboard ──> Studio (winit main thread) ──> GPU
                              ↑ latest View       ↓ typed commands
                         Session coordinator (Rust worker)
                         ├── voice adapter ──> local Python worker
                         ├── agent adapter ──> Hermes or scripted fake
                         ├── action broker ──> app, browser, web tools
                         └── SQLite owner ──> history, projects, preferences

Only companion-core is shared across layers. It contains presentation types and pure transitions. Studio owns GPU resources, frame time, interpolation and window state. The coordinator owns run IDs, cancellation, approvals, provider selection and authoritative task state. It publishes a snapshot after accepted transitions. The UI cannot infer success from elapsed time. See [runtime contract](RUNTIME.md).

Initially run coordinator and renderer in one executable on different threads. Add Tokio when I/O arrives. Use latest-value channels for snapshots, microphone levels and cursor samples. Use bounded ordered channels for commands and task events. Coalesce text deltas before delivery. Reserve an independent stop signal so a full queue cannot block cancellation. Audio callbacks only exchange samples through bounded buffers. All disk writes, provider calls and speech inference stay off the render thread.

Keep Python and harness processes replaceable. Own only processes launched for this session. Use inherited stdio for new sidecars and loopback HTTP for the existing speech API. On shutdown cancel tasks, cut playback, flush durable state and close owned workers with a timeout. A disconnected adapter prompts a visible retry. Do not replay writes on reconnect.

## Experience

Ambient shows a quiet character. Working shows a short verified verb, app, project and recent milestones. Conversation surfaces live text, sources and push-to-talk. Approval shows a persistent exact action preview with separate accept and decline controls. A direct user question may interrupt speech without cancelling an unrelated job. Keep text usable with the voice worker offline. Never present private reasoning or guessed progress.

Remember the chosen monitor and window placement. On unplug, return to a visible window on the primary display. Restore fullscreen only on explicit request. Use desktop coordinates and DPI-aware bounds for gaze. Distinguish the user's foreground app from the agent's active tool. Provide quiet hours, pause, reduced motion, microphone mute and a single global stop shortcut.

## Validation budgets

Benchmark release on the actual second monitor with resolution and refresh logged. Aim for 60 Hz at 16.7 ms per frame, 120 Hz at 8.3 ms when supported. Measure CPU and GPU separately, p50/p95/p99 over 60 seconds after warmup. Compare idle 15–30 Hz, active, minimized, voice inference and concurrent gaming. Suspend minimized redraw. Reduce resolution or effects before starving audio. Log device loss and recover surface resize without losing session state.

Timestamp speech endpoint, transcript, first token, first phrase, synthesized buffer and first audible sample using one monotonic clock. Target local visual response under 50 ms and playback interruption under 150 ms. Treat subsecond speech response as an experiment. Compare warmed desktop and NAS paths on the same 20 prompts. Measure missed speech and false wakeups alongside latency.

## Decisions to revisit

Keep Hermes if it passes event, cancellation and tool-control fixtures. Compare Jev against deterministic routing and a local classifier only after a labeled set exists. Evaluate accuracy, abstention, privacy, p95 latency and cost per correct decision. Neither classifier nor model authorizes actions. Defer always-on listening, long-term inference about the user and concurrent autonomous jobs until explicit opt-in and recovery tests exist.
