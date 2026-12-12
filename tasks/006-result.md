# 006 ? Local speech

Launch with `python voice/launch.py`. The optional local Python helper handles audio devices and the Jeff loopback API. The Rust viewer receives transcripts, status and playback levels over pipes. Each new command invalidates older audio and transcript events. Speech is queued one phrase ahead. Microphone use requires a focused voice panel and explicit F8 press. The default viewer has no device access. See README for setup.

## Verification

- Managed launcher with --verify loaded both cached models on this machine, used built-in synthetic speech, and exited after the Rust health contract. First WAV ready at 469 ms, second at 906 ms cumulative. Synthesis took 469 and 437 ms. Whisper returned both test phrases correctly in 109 and 63 ms including local HTTP. Warm model sample only.
- 19 normal Rust tests and both explicit GPU and live worker tests passed. Five Python tests passed for simulated input, unavailable worker, stale synthesis, interrupted queue and output abort. Formatting, Clippy with warnings denied, release build and 40-frame voice panel smoke passed.
- No microphone or speakers were opened during testing. Physical device compatibility, playback latency, live interruption timing, and perceived synchronization remain unverified. The sample probe consumes WAV in memory without waiting for playback. No Jeff Bot edits.

Next is 007, connecting a reasoning and web search adapter. Currently the voice panel transcribes and reads text without generating an answer.