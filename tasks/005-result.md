# 005 ? Scripted assistant

The core script projects typed note preparation, review, resume, silent speech and completion through View. The studio assistant module adds a responsive activity panel and phase-driven poses. F2 toggles modes outside an active run. See README for commands.

Formatting, Clippy with warnings denied, 18 workspace tests, the explicit GPU art proof and the 40-frame viewer smoke passed. The final --demo-smoke replay rendered 510 frames total, including 431 during preparation and 40 during silent speech. Maximum observed working gap was 229 ms including startup. This verifies continued rendering across the 15-second delay. Manual typing, perceived smoothness and visual UI inspection were not tested. Unit tests cover both layouts, persistent review, cancellation, decline, stale decisions and failure.

The demo acts only on in-memory sample state. No real note, inference, audio, app observation or external actions. Next is 006, local push-to-talk and text fallback.
