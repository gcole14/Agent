# Agent rename, icon and self-update

Files: assets/brand (source art, agent.ico, make_icon.py), crates/launcher (package `agent`, build.rs, src/update.rs, header and update banner), crates/studio (build.rs, window icon, titles), release.json, release.py, voice/package_windows.py, Setup.cmd, Companion.pyw, README.

- Executables embed the icon and VERSIONINFO (Agent / Agent Studio). Verified via ExtractAssociatedIcon and VersionInfo.
- Updater: GitHub Releases feed (latest.json + app-only ZIP), SHA-256 check, Windows curl.exe and tar.exe (no new HTTP or ZIP crates), rename-to-.old swap with rollback, Setup rerun when Python locks change. Only new crates: embed-resource 3.0.12 (already in lockfile via gpui) and sha2 0.10 (already in lockfile).
- Compiled and executed: cargo fmt check, cargo test --workspace, clippy -D warnings all clean. Five new update tests including a real ZIP install through tar.exe.
- End to end: a 0.1.0 install in a temp folder with AGENT_UPDATE_FEED pointing at a local 0.1.1 feed showed the banner; Update and restart installed 0.1.1, relaunched with --updated, and the next start removed the .old files. Visually inspected the header, title-bar icon and v0.1.1 label (captures/agent-update-banner.png).
- Limitations: no code signing, so SmartScreen may warn on first run and updates trust HTTPS plus the feed checksum. release.json repo is empty until a public releases repository exists; nothing was published. Existing Companion installs need the new kit once.
- Next: create the releases repository, set release.json, publish 0.1.1 to prove the hosted path.

## Follow-up: FastDeck interface and new icon

- Launcher restyled after FastDeck (sidebar navigation, title strip with native snap-aware window controls, page titles, cards, segmented controls) in a dark palette whose accents and neutrals come from the icon (rose, coral, orange gradient); src/ui.rs holds tokens, line icons and widgets. Allo Clean is embedded from FastDeck's assets.
- DirectWrite reports the bundled fonts as "Allo Clean Sharp" and "Allo Clean SemiBold Sharp"; the name-table family "Allo Clean" silently falls back to Segoe UI. Verified with a font probe and zoomed captures.
- Icon replaced with the transparent "Agent Icon" art; specks removed by morphological opening. Captures: captures/agent-ui-*.png, captures/agent-icon-sizes.png.

## Follow-up: Setup from source and Windows installer

- Reported failure: Setup.cmd run from inside the GitHub ZIP (only that file is extracted to a temp folder), so voice\requirements.txt was missing. Setup.cmd now stops first with extract instructions, builds agent.exe and studio.exe with cargo when missing (or explains how to get Rust), checks for uv, warns when no voice clips exist, and accepts --installed for the installer. Executed: opened-alone and source-without-Rust cases both stop before creating anything.
- installer/agent.iss (Inno Setup 6.7, dark wizard): per-user install to %LOCALAPPDATA%\Programs\Agent, Start menu and optional desktop shortcut, NVIDIA check, runs Setup.cmd --installed with an error prompt if it fails, uninstall removes local\ with a long-path-safe rd. Built with `python voice/package_windows.py --installer` (22.7 MB with voices). release.py attaches it to each release; release.json now points at gcole14/Agent.
- Executed: silent install into a temp folder (47 s with warm caches; Setup created both environments and the session check rendered 40 frames, no error prompt, Start menu shortcut created), then silent uninstall (exit 0, folder, shortcut and Apps entry removed). Visually inspected the wizard (captures/installer-welcome.png). Not run: a cold install on a PC without cached downloads.

## Follow-up: official Allo everywhere

- Replaced FastDeck's Allo Clean with Allo Regular and SemiBold OTFs from github.com/joshpuckett/allo (SHA-256 verified against the repository's SHA256SUMS) in assets/fonts. The launcher selects family "Allo" with SemiBold by weight; Studio and the voice window (egui) use Allo for all proportional text and Allo SemiBold for headings, with egui's fonts as symbol fallbacks. The kit, installer and update ship licenses/Allo-OFL.txt.
