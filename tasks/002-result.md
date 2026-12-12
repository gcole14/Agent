# 002 ? Visual review

The previous shader rendered a cropped form without visible eyes in the portrait motion fixture. Replaced the projection in crates/studio/src/face.wgsl with an aspect-aware tapered front surface, local spherical color and dot coordinates, expressive lids, a cropped flared neck and timed blinks. The silhouette adapts to roll but remains symmetric during yaw. In crates/studio/src/main.rs independent expression weights prevent unrelated intermediate poses. Motion uses elapsed frame time and continues past one minute.

Run cargo test -p studio art_proof -- --ignored from the root. The test in crates/studio/src/proof.rs uses a private GPU texture and the production pipeline. The png dev dependency encodes 10 stills (1280x720 and 720x1280, indices 00?04 in keyboard order) and a three-second 30 fps motion.png in captures/. All 100 frames passed bounds and presence checks. Inspected representative stills and individual motion frames spanning closed lids, turn and retarget. The bust stays attached, both eyes read clearly, and the dots follow the turn. Live timing, monitor switching and perceived shimmer remain unverified. Neck shading is simpler and colors are softer than the art sheets.

Next is 003, adding the remaining eight presets and studio tuning controls. Keep the current five as regression examples.
