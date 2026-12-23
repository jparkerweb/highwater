# Changelog

All notable changes to Highwater are listed here, newest first.

<!-- Each entry starts `## vX.Y.Z (YYYY-MM-DD)`, with sections in the order Added, Changed, Fixed. The top entry becomes the GitHub release notes, and its version must match Cargo.toml and version.json. -->

## v0.3.0 (2026-12-22)

### Fixed

- **Claude sign-ins without an allowance**: when Highwater can't show a Claude allowance, the card now says why: you're signed out, or Claude Code is using an API key, an access token or an outside provider such as Bedrock instead of a subscription. Before, it blamed "API or enterprise billing" for all of these.

## v0.2.0 (2026-12-22)

### Added

- **Three new themes, each with its own picture**: Garden (a rain barrel that drains as you go, and bees that come out with the work), Computer Desk (a stack of sticky notes and a screen that scrolls with the work) and Kitchen (a tall sandwich eaten layer by layer, and a pot that boils harder when your agents are busy). Pick them in Settings → Look and themes, or use `scene = "garden"`, `"desk"` or `"kitchen"` in your own.
- **Delete a theme**: Settings → Look and themes has a "Delete this theme" button for your own themes, so you no longer have to find the file in the themes folder. It asks first, and if the theme was in use, Highwater goes back to Tide Table or Night Watch.

### Changed

- **The window fits its cards**: Highwater now sizes its window to the Now page, about 360 px per card and only as tall as the cards and the Back to 100% timeline, so there's no empty space at the bottom. It stops adjusting once you resize the window yourself.
- **Clearer card pictures**: the harbour picture on each card grows with the card's width, and the resting rowing boat is drawn larger, so you can tell what's going on at a glance on wide cards.

### Fixed

- **Claude enterprise seats**: the Claude card now reads an enterprise sign-in's monthly usage credits (for example "$128 of $300 spent this month") with pace and forecast, where before it said "Claude Code answered without a weekly allowance". The card also shows the ENTERPRISE badge.

## v0.1.0 (2026-12-21)

The first release.

### Added

- **The app, `highwater`**: a card for each Claude, OpenAI, Gemini and Devin account, with what's left, your pace, and the day you'd run out.
- **Limits**: weekly and monthly allowances, 5-hour sessions, caps on single models, and reset credits about to expire.
- **Details**: allowance and tokens on one chart, from 63 days down to 20 minutes, broken down by project, model, effort and subagent, with a cost estimate at public API rates for Claude models.
- **Monitors, tray icon and alerts**: small windows that stay on top and join together, and alerts when you're running out, have plenty to spare, or a limit or outage ends.
- **The terminal companion, `tide`**: the same numbers as text, JSON, a status line, a blocking `wait`, or a read-only MCP server.
- **New versions**: once a day the app asks GitHub whether a newer version is out, and shows a button that opens its page. There's a switch for it in Settings.
- **A Windows installer**: it installs for you alone, with no administrator password, and can make `tide` work in any terminal. A newer one closes Highwater, replaces it, and keeps your settings and history.
- **Themes**: five built in, and your own as TOML files that reload while the app runs.

### Good to know

- Windows 11 is where Highwater is developed and tested. The macOS and Linux builds haven't been tried on real machines yet, so reports are very welcome.
- Gemini support, through Antigravity, hasn't been tried with a live account yet.
- The programs aren't code-signed, so Windows or macOS may warn you the first time you open them.
