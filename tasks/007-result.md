# 007 ? Online answers and shortcut diagnostics

Hermes was unavailable on PATH. This slice uses a direct DeepSeek Chat Completions adapter in voice/chat.py. It offers only provider-hosted search when enabled, renders HTTPS sources, and has no executable tool dispatcher. A future Hermes adapter still needs tests for mediated actions, interruption and progress. Jev is an independent optional sentiment request. No realtime provider was connected.

The voice panel now accepts logical and physical F8, F9 or F10 in the foreground. It shows focus and key edges and supports hold or tap-to-toggle. Focus loss stops input. Record remains available.

Verification used 22 default Rust tests, 12 Python tests, release voice smoke at three resolutions, formatting and Clippy. Fake provider streams covered interrupted, disconnected, missing-key, citation, scope and sentiment cases. No paid request, real key, physical keypress, microphone capture or live provider benchmark was used. See README for opt-in setup.
