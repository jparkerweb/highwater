# Changelog

All notable changes to Highwater are listed here, newest first.

<!-- Each entry starts `## vX.Y.Z (YYYY-MM-DD)`, with sections in the order Added, Changed, Fixed. The top entry becomes the GitHub release notes, and its version must match Cargo.toml and version.json. -->

## v0.4.2 (2026-12-25)

### Changed

- **Clearer messages when a tool can't be read**: the card now names the tool, says what went wrong as far as Highwater can tell (it wouldn't start, it didn't answer in time, or it answered without an allowance), and gives a next step, such as checking that the tool opens in a terminal and is signed in, or that it will be tried again at the next check.
- **The whole message on hover**: on the Now page, hovering a row with a problem shows the full message, even when the row has to cut it short.

## v0.4.1 (2026-12-23)

### Fixed

- **The window shaking at some sizes**: at certain window sizes the page's scroll bar came and went many times a second, and everything on the page jumped from side to side with it. The scroll bar now sits in the page's margin, so nothing moves when it appears.

## v0.4.0 (2026-12-23)

### Added

- **Two train themes**: Branch Line (a blue steam engine in rolling country) and Hill Express (a black express under snowy peaks). The coal stacked on the wagon is what's left, a lump for every 10%. Idle, the train stands with a wisp of smoke; busy, it races along with a long plume, wind and dust behind it. Pick them in Settings → Look and themes, or use `scene = "branch"` or `"express"` in your own.
- **A race car theme**: a racer on a circuit, with ten fuel cells along its side for what's left. Idle, it sits on the track; busy, the grandstands rush by and flames come out of the back. Use `scene = "race"` in your own.
- **Light, dark and creative versions of every theme**: all seven pictures, and the plain Clear View, now come in all three, for 24 built-in themes. Settings → Look and themes shows them one picture to a row, with your own themes below.
- **Hide a card that can't be read**: if Highwater tried an account and has nothing to show for it, its card now has a Hide link. It does the same as Forget in Settings → Accounts, where you can restore it.

### Changed

- **The Kitchen theme is gone**, replaced by the trains. If you had picked it, Highwater goes back to Tide Table. A theme of your own that used `scene = "kitchen"` or `base = "kitchen"` needs a new one before it will load.
- **Help for Claude Desktop users**: if you have Claude Desktop but not Claude Code, Highwater now lists your Claude account and tells you to install Claude Code and sign in to see your allowance. Before, it could leave Claude out, or only say that Claude Code wasn't installed. Cards with no reading, and Settings → Accounts, now also say that an account's command line tool must be installed, and that the desktop app alone isn't enough.

### Fixed

- **Pictures suddenly racing**: every so often a card's or monitor's picture, such as the boat on the harbour, rushed for a second or two, and more wildly the longer Highwater had been open. It now speeds up and slows down smoothly as your agents get busier or quieter.

## v0.3.0 (2026-12-22)

### Added

- **Update from inside the app**: if you used the Windows installer, click the new-version button and choose Update now. Highwater downloads the new version from its GitHub releases, checks it against the release's checksum, closes, and opens again. Nothing is downloaded until you choose it. Any other copy shows the steps for updating by hand. This starts with the update after this one, so to get from 0.2.0 to 0.3.0, run the new installer yourself.
- **Choose your accounts at the start**: the first time Highwater opens, it lists the accounts it found and you pick which ones it watches. No alerts are sent until you've finished. To choose again later, open Settings → Accounts.
- **An About page**: Settings → About shows your version, how Highwater works, and links to the website, GitHub and the place to report a problem.

### Changed

- **Switched-off accounts stay off**: "Look for accounts again" now only adds new accounts, where before it also brought back ones you had removed. If every account is off, the Now page says so and lets you choose.
- **A safer Windows installer**: if setup stops before it's finished, it puts the version you had back.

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
