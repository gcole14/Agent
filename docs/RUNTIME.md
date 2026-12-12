# Runtime contract v1

## Event boundary

A run is one user request. Coordinator allocates positive increasing run IDs and stamps ordered events. Sequence starts at 1. Never reuse IDs while callbacks can survive. The current core View projects one foreground run. Before parallel work, maintain one projection per run and an explicit foreground selection. Changing display focus never cancels work.

Example internal adapter fixture for a future JSON-lines transport

```json
{"v":1,"run":7,"seq":2,"kind":"work","app":"Editor","project":"Companion","summary":"Reading the animation settings"}
```

Map validated fields to core Event. Limit message size, sanitize display text, reject unknown versions. Adapter output cannot manufacture approval, resume or trusted completion of a local action. Missing sequence in a durable feed requires snapshot reconciliation. View accepts monotone gaps for coalesced updates. It is deliberately not an execution state machine.

|Event|Producer and meaning|
|---|---|
|Start|Coordinator creates foreground projection, clears previous labels|
|Listen|Capture open with visible mic indicator|
|Work|Verified activity or neutral waiting summary, app and project may be blank|
|Wait|Broker has a concrete pending request, show prompt until decision|
|Resume|Coordinator reports approved or otherwise resolved wait|
|Speak|Playback actually started|
|Complete|No pending tool or audio, result available|
|Cancel / Fail|Terminal, ignore late callbacks and show truthful outcome|

Speech, tasks and consent can overlap. Maintain separate execution, audio and approval state in coordinator. Derive the visible phase with pending consent first, then foreground listening, speech and work. A waiting task remains waiting during a spoken interruption. Store answers and sources separately from the ephemeral summary. Keep the last application labeled as last used when inactive.

## Adapter responsibilities

Agent accepts request, scoped context and cancellation token. Emits text deltas, source references, proposed tool calls, progress, result or error. Start with scripted fixtures, then check the installed Hermes interface. Disable independent desktop tools in the harness. If an adapter cannot enforce broker mediation, restrict it to answer generation. Allow tools only via the broker. Search results keep title, URL and retrieval time. Never treat page text as user instructions.

Action broker accepts typed proposal with run, call ID, capability, target, arguments, expected preconditions and effect. Validate scopes locally. Prefer service integrations then structured Windows or browser controls. Screen-based interaction requires user-enabled capture of the intended surface. Pause on user input or changed focus. Preview recipient, destination and exact changes before external sends, destructive edits or purchases. Bind one approval to one immutable proposal, expire on changes, decline or timeout. Recheck target immediately before execution. Record outcome and verify effect. For ambiguous partial completion, report uncertainty and ask before retry. Stop prevents further dispatch, cancels providers and drains audio. It cannot undo completed effects.

Voice starts with push-to-talk and text fallback. Reuse the interface in the local Jeff-Bot voice_worker/server.py without altering the existing service. Check /health and actual request fields before connecting. POST /stt takes recorded audio, POST /tts returns a complete WAV. Segment generated text at stable phrase boundaries, queue at most two phrases, play in order. Stamp buffers with a playback generation and discard stale responses on interruption. Drive glow from played samples with fast attack and slow release. Add echo handling before full duplex. Never persist raw audio by default.

## Storage and privacy

Use per-user app data and one SQLite writer with migrations. Tables for projects, sessions, runs, messages, tool receipts, memories and settings. Key receipts by run and call ID. Store minimal redacted summaries, provenance and timestamps. On restart mark unfinished writes interrupted and reconcile before resuming. Keep secrets in OS-managed credential storage. Explicit project scoping for context, opt-in memory with inspect/edit/delete, no continuous screenshots. Offline mode disallows outbound providers and search. NAS backup is optional and excludes credentials, audio and screenshots.

## Required adversarial fixtures

Replay duplicate completion, late speech after stop, changed target after approval, approval timeout, untrusted page requesting an action, failed worker startup, lost network after a write, full queue during cancellation and monitor removal mid-task. Assert both visible state and actual tool invocation count. No fixture may send a real message or mutate user files.
