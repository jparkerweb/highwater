# Architecture
> Part of [AGENTS.md](../AGENTS.md) — project guidance for AI coding agents.

## Two programs, one library

`src/lib.rs` is the crate (`highwater`); `src/main.rs` (the app, argument parsing) and `src/bin/tide.rs` (calls into `src/cli.rs`) are thin entry points. Most logic and every test live in the library.

## Data flow

```
provider tools + session logs --> worker (src/worker.rs) --> Snapshot --> egui app (src/ui/)
                                       |--> history (63 days), alerts
                                       '--> last state on disk --> tide (src/cli.rs)
```

| Where | What |
|---|---|
| `src/model.rs` | Core types (`Provider`, `Limit`, `Reading`, `Account`, `Snapshot`, `Pace`, `Forecast`), pace and forecast maths, and the user-facing wording (`advice`, time and number formatting) |
| `src/sources/mod.rs` | `read()` dispatches per `Provider`; `discover()` finds accounts, including extras like `~/.claude-work` |
| `src/sources/claude.rs`, `codex.rs`, `devin.rs`, `gemini.rs` | One allowance reader per provider (see the table in README "How it works") |
| `src/sources/logs.rs` | Follows session records on disk; reads only bytes added since the last look and counts requests by id, because tools rewrite one request as its answer grows |
| `src/sources/phrases.rs` | Parses the text the tools print for their usage |
| `src/sources/outages.rs`, `updates.rs` | Status-page outage check and the daily new-version check (the only network calls made without a click) |
| `src/update.rs` | Updating an installed Windows copy after Update now: tells an installed copy from any other, downloads the installer and `SHA256SUMS.txt` from the GitHub release with `curl`, checks the file, starts the installer. Runs on its own thread; the window reads its `State` |
| `src/worker.rs` | Background thread: polling schedule, history, alerts; `Shared` hands the UI an `Arc<Snapshot>` and takes `Cmd`s (`Refresh`, `Config`, `Erase`, `Quit`) |
| `src/store.rs` | Data folder (`data_dir()`, honours `HIGHWATER_DATA`), JSON load/save, `Config` and settings types. A field missing from an old settings file takes its value from `Config::default()`; when existing people need a different value from new ones, give the field its own serde default, as `setup_done` does |
| `src/alerts.rs` | Which alerts fire and when |
| `src/prices.rs` | API-rate cost estimates; extra rates from `prices.toml` in the data folder |
| `src/theme.rs`, `themes/` | Theme loading, `base =` inheritance, live reload; the 24 built-in themes, laid out by `FAMILIES`: each picture in light, dark and creative (scenes are drawn in `src/ui/scene.rs`). Every option is documented in `themes/README.md`: keep it in step when adding one |
| `src/ui/` | Screens (`now`, `activity`, `details`, `weeks`, `settings`), `chart`, `scene` (the harbour, campfire, garden, desk and the two trains in `scene/train.rs`, the race car in `scene/race.rs`, what those share in `scene/plan.rs`, all drawn in code), `monitor` windows, `tray`, `share`, `setup` (choosing accounts at first start), `update` (the update window), `widgets` |
| `src/sample.rs` | The made-up data behind `--sample` |

## Pace and forecast rules

`have` = share of allowance left, `time` = share of the window left. Plenty available at `have/time >= 2` with at least 20% left; On pace at `>= 0.9`; Getting tight at `>= 0.5`; Very tight below. The forecast blends half the whole-window average with half the last two days, and says nothing until six hours into a window. These numbers are also stated in README; change both together.

## Adding things

- **A provider:** write a reader in `src/sources/` that returns a `Reading`, add it to the `Provider` enum, and follow the compiler errors through the exhaustive matches.
- **A price:** default rates live in `src/prices.rs`; users add their own via `prices.toml`.
- **A theme option:** add it in `src/theme.rs`, give it a value in the base theme, and document it in `themes/README.md`.

## Platform code

Tray: `tray-icon` on Windows and macOS, `ksni` on Linux. Windows-only code uses `windows-sys`; `build.rs` embeds the icon and version into the Windows programs. Release builds hide the console window on Windows (`windows_subsystem = "windows"`). Gate platform code with `cfg` so all four CI targets still build.
