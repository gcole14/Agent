# Character and motion specification

Use [expressions](../assets/references/expressions.jpg) and [rest poses](../assets/references/rest.jpg). Match the soft, mouthless sculptural quality. White or slightly warm off-white canvas, generous space, no frame, sci-fi HUD or black outline. Create original geometry. Keep the dots attached to the skin as it turns.

## Geometry and shading

Use head height H as the unit. Start with width 0.73H, depth 0.72H, broad crown above center and a gently narrowing lower third ending in a rounded chin. Neck width 0.39H, visible length 0.15H, behind jaw. Pivot near base of skull. Frame the whole bust within 74% of viewport height and 80% of width, whichever is limiting. Preserve aspect and use physical pixels for dot antialiasing.

Start with a continuous opaque surface. Shade in linear light, convert to display space once. Blend three large soft color fields in object space plus a subtle moving low frequency field. Gentle rim light, restrained grain, no glossy metallic highlight. Wrap a staggered dot grid around the form, strongest near silhouette, lower cheeks and neck. Fade below pixel resolution using screen derivatives. Keep the center near the eyes clean. Use analytic glow around each eye before adding a separate bloom pass. Check gradients for banding.

Place eye centers about 0.28H apart just below face midpoint. Neutral eye width 0.105H, height 0.13H. Use head-local curved coordinates and an antialiased distance field for a white oval, clipped lid or curved stroke. Occlude the far side. Project gaze through the head rotation. Limit yaw to ±18°, pitch to ±10° and roll to ±9°. No pupils, nose or mouth.

## Preset targets

|Pose|Color field|Eye and posture cue|
|---|---|---|
|Calm|rose gold, pear, lime|round, level, tiny breath|
|Warm|lavender, coral, apricot|raised smiling crescents, small nod|
|Listening|aqua, clear blue, chartreuse|tall open ovals, lean in|
|Curious|periwinkle, cyan, lime|unequal ovals, 8° tilt|
|Thinking|indigo, fuchsia, lilac|smaller eyes, glance up and aside|
|Unsure|mist, sage, straw|uneven lowered lids, slight retreat|
|Delighted|pink, mango, yellow|high arches, lift then settle|
|Startled|ice blue, pale lemon, white|brief crown spikes and open eyes|
|Angry|orange, crimson, magenta|inward lid slope, tense silhouette|
|Deflated|slate, sea green, navy|small eyes, lowered compressed head|
|Bored|olive, teal, sand|half lids, slow drift|
|Sleeping|indigo, violet, blush|closed arcs, bowed, slow breath|
|Sad|slate blue, teal, muted violet|inner corners raised, tilt down|

## Timing and tuning

Separate base pose, expression target, attention, blink and voice envelope. Retarget from the current interpolated value. For first pass use exponential smoothing with alpha = 1 − exp(−dt / tau), tau around 90 ms for gaze and 180 ms for palette. Clamp long frame gaps and reset clock after resume. Eyes lead head by about 70 ms. Stagger blinks every 3–7 s with a 65 ms close and 110 ms reopen. Breathing excursion below 1% H over 4–6 s. Suppress blink while sleeping. Reduced motion disables drift, spikes, gaze chase and rapid changes.

Later studio controls expose palette, dot pitch, eye size and curvature, light, turn limits and motion timing. Save versioned presets atomically. Reject invalid or nonfinite parameters. Capture all poses at fixed seed and time, then review a moving transition reel for popping, shimmer and accidental expressions.
