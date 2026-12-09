# Chart

Stack: Tauri 2 (Rust backend) + pure TypeScript, HTML, CSS frontend
Platforms: macOS desktop only (Apple Silicon); dark appearance only
Visits: on

## Top tasks
1. Check whether Google Chrome is running and which version is installed — starts on the main window.
2. Restart Chrome to apply policies, or open Chrome when it is closed — main window.
3. Open an isolated test profile with separate user data — main window.

## Users and context
A single user at a macOS desk using a small on-demand utility. The window is opened briefly, acted on, and closed; there is no background process and no menu bar extra.

## Brand
- Color: system blue `#0a84ff`, the macOS accent used for the primary action only.
- Type: SF Pro via `-apple-system`; no custom typeface.
- Keep: the native `NSVisualEffectView` desktop material and the two glass cards — the user explicitly asked for real glass cards over a flat settings list.
- Style: ios-native adapted to macOS Settings, 2026-12-09.

## Accepted
- glass-everywhere: real glass cards are an explicit user requirement for this app; decided 2026-12-09.
- status-dot: the 6–8 px dots are live Chrome/checking/toast state paired with text, never color alone; decided 2026-12-09.

## Off limits
- Chrome process detection, restart, and test-profile behavior: business logic must not change.
- The 48px titlebar carrying app identity, Chrome status, and the EN/RU switch.
