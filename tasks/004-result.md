# 004 ? Desktop placement and frame pacing

The winit event loop now uses timed waits and OS visibility. See README for Q, F11, automatic ambient mode and the benchmark. Studio placement restores windowed bounds in logical units on the matching monitor. Disk reads precede the event loop and atomic replacement happens on normal exit. See crates/studio/src/placement.rs, pacing.rs, main.rs and panel.rs.

## Release measurements

Ran cargo run --release -p studio -- --benchmark on Windows at 1280 ? 720, 60 Hz, 150% scaling. Two seconds of warmup per phase. The first active test with FIFO alone gave 2.79 / 50.13 / 61.13 ms at p50 / p95 / p99. Added refresh-aware deadlines to smooth out bursts. Results below are from the second run.

|Mode|Seconds|Frames|Interval ms p50 / p95 / p99|Draw wall ms p50 / p95 / p99|
|---|---:|---:|---|---|
|Active|60|3464|17.02 / 17.25 / 22.86|0.18 / 0.46 / 0.70|
|Ambient|60|1159|50.26 / 50.75 / 92.28|0.23 / 0.60 / 0.95|
|Quiet|5|19|250.38 / 284.53 / 284.53|0.35 / 0.78 / 0.78|
|Minimized|5|0|?|?|

Windows reported minimized. Frame intervals measure redraw starts and draw times include presentation waits. No GPU utilization or power measurement. Ambient tail latency includes time when other validation ran. This is a windowed sample on the detected display. Physical monitor removal, high-refresh screens and real mixed-DPI moves were not exercised.

## Checks and handoff

Formatting, 12 workspace tests and Clippy with warnings denied passed. The separately invoked GPU art proof and 40-frame smoke passed. Test coverage includes logical scaling, negative coordinates, fallback bounds, replacement and corrupt placement files, timing policy and percentile calculation. No desktop captures or external services.

Next is 005, a scripted coordinator for verified activity, approval, speech state and cancellation without external actions.
