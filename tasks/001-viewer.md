# 001 · Interactive character viewer

Deliver a runnable vertical slice. Budget one focused implementation pass. Read docs/CHARACTER.md. Add crates/studio as a binary named studio. Run with cargo run -p studio. Keep the existing core API and use its Expression and EXPRESSIONS values. No runtime services.

1. Use winit and wgpu with WGSL. Create a normal resizable Windows window. Keep the default monitor unchanged. F11 toggles borderless on its current monitor, Escape exits fullscreen or closes. Handle minimized and resized surfaces. Pause redraws when minimized.
2. Draw a genuinely three-dimensional, smoothly tapered head and short neck with depth, curved surface dots, luminous gradient and two white expressive eyes. A procedural mesh or analytic ray intersections are both acceptable. Give the head subtle idle motion, blinking and damped cursor tracking. Prioritize silhouette, eyes and surface quality over menus.
3. Keys 1–5 smoothly select Calm, Warm, Listening, Curious and Thinking in reference order. Show active name and controls in title. R resets pose. No fake task activity. Keep rendering offline.
4. Add a bounded smoke mode, e.g. --smoke, which exercises actual GPU rendering, changes expressions and exits automatically with failure on rendering errors. Add unit tests for transition continuity and time-step behavior. Run smoke and repository checks. Document controls in README and record results in tasks/001-result.md.

Acceptance at 1280×720 and portrait aspect: never stretch the face or clip eyes, preserve neck attachment while turning, no solid eye rectangles or abrupt pose swaps. A GPU smoke pass proves pipeline operation only. Flag visual checks you could not perform. Defer sliders, capture export, remaining expressions and agent integration to later tasks.
