Dr. Unslopovich's diagnosis
Verdict: The landing page is gone and what is left finally behaves like a small macOS utility, though the two floating cards still whisper "dashboard" rather than "settings pane."
Stack: Tauri 2 + TypeScript/HTML/CSS, macOS desktop, dark appearance
Reviewed: Main Chromify window, EN and RU, from the running app; top tasks are checking Chrome status, restarting Chrome, and opening the test profile
Score: 21/24 Discharged  Task path 4 · Truth 4 · Native fit 3 · States 4 · Access ~3 · Specificity 3
Performance: Not profiled.

Noticeable
- src/main.ts:page-heading and src/styles.css:.page-heading — the second "Settings" H1 created a title tier above an already-titled window; removed, so the 48px titlebar is the only heading. -> Keep the titlebar as the single title.
- src/main.ts:chrome-status row — "Chrome is running" was duplicated in the header and the first card row; the card row now shows version and last-checked metadata only. -> Status lives in the header; the card carries facts.
- src/styles.css:.group-footer / .quit-button — an in-card Quit button competed with the real window chrome and duplicated Cmd+Q; removed along with the backend `quit_app` command. -> Quit stays native.
- src/styles.css:--text-secondary/--text-tertiary — 0.56/0.36 alpha labels sat too low on the glass; raised to 0.68/0.5 for readable metadata. -> Secondary copy clears contrast without shouting.

Minor
- src/main.ts:locale-value — raw `ru_RU` replaced with a human-readable name via `localeDisplayName` ("Русский (Россия)"/"Russian (Russia)"), raw code kept in `title`.
- src/main.ts:app-icon — 20px icon at radius 5 looked cramped against the 22px/6px squircle; aligned to the header type.
- src-tauri/tauri.conf.json — window tightened from 1040×780 to 840×310 (min 720×300) so the pane has no dead vertical space.

Waived
- glass-everywhere kept because real glass cards are an explicit user requirement, recorded in the chart.
- status-dot kept because each dot is live state (running/checking/toast) paired with text, never color alone.

Worth keeping
- The 48px titlebar with app icon, live Chrome indicator, and EN/RU segmented switch.
- Locale auto-detection and persisted language choice.
- Real `NSVisualEffectView` desktop material behind the cards.
- Terse one-line row subtitles and hairline separators.

Not checked
- Performance was not profiled.
- VoiceOver and full keyboard traversal were not run.
- Light appearance is out of scope; the app ships dark only.
- Restart was not triggered on the live profile during review, to avoid closing user tabs; the detector logic is covered by Rust tests.

Task path 3 -> 4
Truth 3 -> 4
Native fit 2 -> 3
States 3 -> 4
Access 2 -> 3
Specificity 2 -> 3
