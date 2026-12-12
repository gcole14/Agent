# Delivery plan

One assignment at a time. Each row is a handoff boundary. Read the linked design documents in README. Run repository checks on every slice. Record actual outcomes in tasks/NNN-result.md. Only 001 is authorized for this initial implementation handoff.

|ID|Deliverable and dependency|Acceptance evidence|
|---|---|---|
|001|[Viewer](001-viewer.md) after core|GPU smoke, five poses, cursor, fullscreen, tests|
|002|Art review after 001|Fixed-time captures in landscape and portrait. Compare silhouette, shading, neck, gaze and dots to both sheets. Review a moving blink and retarget before locking geometry|
|003|Studio after 002|All 13 poses, editable controls, reset, save/load presets, invalid preset recovery, reduced motion. Supply contact sheet and repeatable capture command|
|004|Desktop after 003|Remember screen, recover unplug, mixed DPI, quiet mode, idle throttle. Record measured frame percentiles and minimized behavior|
|005|Scripted coordinator after 001|Replay typed request → work → wait → resume → speech → result plus decline, cancel and failure. Window remains responsive during 15 s fake delay. Persistent approval and truthful labels|
|006|Voice after 005|Local push-to-talk, Jeff-compatible adapter, queued speech and generation cancellation. Test worker unavailable, interruptions, no stale playback. Report measured segment timings|
|007|Harness after 005|Hermes feasibility report and adapter with scoped read-only web search. Answer with clickable sources. Prove disconnect, cancellation, no independent action execution, text fallback|
|008|Broker after 007|One reversible edit in temporary project with preview and verification. Run runtime fixtures with fake external tools. Review permission boundaries before expanding actions|
|009|Persistence after 008|SQLite migrations, receipt deduplication, interrupted-run recovery, project isolation, editable memory, export and deletion tests|
|010|Integration after 004, 006, 009|Ask by voice for web research, interrupt, resume in text, preview local save, inspect receipt. Repeat offline and after restart. Record performance and remaining gaps|
|011|Optional optimization after 010|Benchmark routing, wake word, GPU contention and NAS backup separately. Adopt only measured improvements with opt-in controls|

## Credit discipline

Use Luna for bounded changes and tests. Reserve higher-cost review for visual direction after 002, permissions before expanding 008 and reproducible cross-module blockers. Track attempts, elapsed time and available usage per accepted task. Do not assume a fixed savings ratio. Review the diff, short report and selected visual evidence. Avoid passing complete logs across agents.
