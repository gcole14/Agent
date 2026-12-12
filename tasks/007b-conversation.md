# Conversation polish and provider trial

Keep the working DeepSeek Flash, Whisper and Chatterbox path as the default. Run these slices before expanding desktop actions. Each slice should be independently reversible.

## 1. Make answers easier to check

Show citation titles, domains and the corresponding span of the assistant's answer. Distinguish search disabled, no citations returned and actual citations. A citation identifies a claim to inspect. It does not establish that the claim is true. Preserve the original prompt and source list during playback. Test split chunks, Unicode offsets and missing spans.

Next, add a short spoken answer with expandable detail on screen. Keep links out of spoken text. Offer an explicit research request for questions about recent releases, dates, prices and changing facts. Never describe a result as verified solely because a tool was enabled.

## 2. Two local voice profiles

Use the existing abstract character with two user-selected profiles. Keep conversation, evidence, actions and approval rules identical. Change only presentation. Start with a manual switch and a preview sentence. Avoid automatic switches on sensitive topics.

|Profile|Delivery|Visual direction|
|---|---|---|
|JARVIS|Concise, measured, dry humor|Cool cyan, soft gold, relaxed eyes|
|Ultron|Deliberate, theatrical, wry|Graphite, ember accents, narrower eyes|

Use clean single-speaker clips the user has permission to use. Start with approximately 15 seconds per profile. Keep originals and derived files under ignored local/voices/. Do not send audio to chat providers. Store the active profile separately from the conversation provider. Persist the preferred output device by name and the recording shortcut, with visible fallback if a device disappears.

The managed worker currently points to builtin-only. Jeff's worker silently falls back to another voice when a name is missing. Isolate each selected reference and check the returned X-TTS-Voice before playback. Missing clips must show an unavailable state. Keep an explicit built-in option. On switching, invalidate queued audio, stop old playback, preserve history, and use a reduced-motion-friendly crossfade. Test repeated switches with synthetic fixtures before listening to both profiles.

## 3. Optional Gemini 4 Live trial

Make live audio an explicit mode with a visible transmission indicator, session timer, mute and disconnect. Explain that live audio goes to Google. Keep reference clips local. Start with a native Gemini voice for a fair latency measurement. Measure any transcript-to-local-voice experiment separately because it adds another synthesis step. No desktop tools or autonomous execution. Preserve local text fallback on disconnect.

## 4. Decision test

Use the same 24 questions with fresh context. Eight stable facts, eight changing facts checked against dated primary sources, four project questions with identical supplied excerpts, and four deliberately ambiguous or unanswerable prompts. Record an answer key before testing. Run once with search off and again with search allowed for changing facts. Record actual searches, unsupported claims, citation coverage, source support and appropriate abstentions. Score transcript errors separately from reasoning errors.

For voice, time end of user speech to first meaningful audio and interruption to playback stop. Record median and p95 across the trial, missed turns and cost per completed exchange. Compare the two voices blindly on ten short prompts. Keep the current default unless the live path improves perceived conversation without degrading factual accuracy or losing a required voice. Never run paid comparisons without authorization.
