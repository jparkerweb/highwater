# Highwater

<img src="https://github.com/jparkerweb/highwater/blob/main/banner.jpg?raw=true" alt="banner" style="max-height:350px;">

**See how much of your Claude, OpenAI, Gemini and Devin allowance is left, and whether it will last until it renews.**

Highwater is a native desktop app and a terminal command, written in Rust. It reads the tools you're
already signed in to, works out your pace, and names the day you'd run out. No account, no API key, no
telemetry, no Electron.

[Features](#features) · [Install](#install) · [The `tide` command](#the-tide-command) · [How it works](#how-it-works) · [Themes](#themes) · [Privacy](#privacy) · [Development](#development)

![Four account cards, each with the percentage left, a chart of the week and a forecast, above a timeline of renewals](docs/img/now-tide-table.webp)

<sub>Shown with the built-in sample data. Try it yourself with `highwater --sample`.</sub>

## Features

- **Pace, not only a percentage.** 31% left means something different on Tuesday than on Friday. Each card draws your allowance against even pace and says which side of the line you're on.
- **A forecast.** Your pace is carried forward to renewal. If it reaches zero first, you get the day, and one alert while there's still time to ease off.
- **Every limit that can stop you.** The weekly or monthly allowance, the 5-hour session, a model's own cap, and reset credits about to expire.
- **Where the tokens went.** Zoom from 63 days to 20 minutes, then break it down by project, model, effort and subagent. Git worktrees are folded into the repository they came from.
- **What it would have cost.** An estimate at public API rates, for Claude models. You can add rates for others.
- **Monitors.** Small windows that stay on top. Drag two together and they join and move as one.
- **For scripts and agents.** The same numbers as text, JSON, a status line, a blocking `wait`, or an MCP tool.
- **Themes as text files.** Twenty-four are built in, and edits reload while the app runs.
- **Updates when you say so.** A new version shows a button. On Windows, the installed app can download, check and install it for you.

<table>
  <tr>
    <td width="62%"><img src="docs/img/details-tide-table.webp" alt="Details: allowance lines over token bars, with a table of projects"></td>
    <td><img src="docs/img/monitor2-tide-table.webp" alt="A monitor listing the projects behind the last 24 hours"></td>
  </tr>
  <tr>
    <td>Allowance and tokens on one chart. Drag to zoom.</td>
    <td>A monitor, opened up.</td>
  </tr>
</table>

### Status

| | |
|---|---|
| Windows 11 | Developed and tested here |
| macOS, Linux | Compile from the same code, not yet run. Reports are very welcome |
| Claude Code, Codex, Devin CLI | Tested with live accounts |
| Gemini, through Antigravity (`agy`) | Written, but not yet tried against a live account |

## Install

From the [latest release](https://github.com/jparkerweb/highwater/releases/latest):

- **Windows:** run the file ending in `-setup.exe`. It installs for you alone, with no administrator password, and can make `tide` work in any terminal. There's a zip too, if you'd rather not install.
- **macOS and Linux:** unpack the file for your system and run `highwater`.

The programs aren't code-signed yet, so your system may warn you the first time. Or build it:

```sh
cargo build --release
```

You need Rust 1.92 or newer and a C compiler (SQLite is compiled in). That makes two programs in
`target/release`. Keep them in the same folder:

| | |
|---|---|
| `highwater` | The app: window, tray icon, monitors, alerts |
| `tide` | The terminal companion |

Highwater finds your tools by itself, and the first time it opens you choose which accounts it watches.
Extra accounts in folders such as `~/.claude-work` or `~/.codex-personal` are picked up too. To change your
choice or add any other folder, open Settings, Accounts.

**Only have Claude Desktop?** Highwater reads your Claude allowance through Claude Code, so install
[Claude Code](https://code.claude.com/docs/en/setup) and sign in once with the same account. On Pro and Max plans the two
share one allowance, so the figure includes what you use in Claude Desktop. Token counts and projects cover only
sessions recorded by Claude Code.

**Updating.** Once a day the app asks GitHub whether a newer version is out, and shows a button at the top
of the window. If you used the Windows installer, click it and choose **Update now**: Highwater downloads the
new version from its GitHub releases, checks it against the release's checksum, closes, and opens again. Nothing is
downloaded before that. Any other copy shows the steps instead: quit Highwater from its tray menu, then put the new
`highwater` and `tide` over the old ones. Settings and history are kept in another folder, so they stay.

**Update now** arrived in version 0.3.0. From an older version, update by hand once: run the new `-setup.exe`, or
replace the two programs.

## The `tide` command

```console
$ tide
🟦🟦🟦🟦⬛ Claude: 74% left, renews in 31h
   at this pace about 69% is spare at renewal
🟨🟨⬛⬛⬛ OpenAI: 31% left, renews in 3d
   at this pace you'll run out on Wednesday
```

| Command | What it does |
|---|---|
| `tide` | Every account, with pace and forecast |
| `tide --json` | The same, for scripts |
| `tide statusline` | One short line for Claude Code, tmux or a prompt |
| `tide wait` | Holds until no limit or outage is in the way, then exits |
| `tide wait --json` | Answers at once: exit code 0 when clear, 1 when blocked |
| `tide mcp` | A read-only MCP server over stdio |

Add `--refresh` to `tide` to ask the tools now rather than use the app's last reading, and
`--account <name>` to `tide` or `tide wait` to look at one account.

**Hold a long job until there's room:**

```sh
tide wait --account claude && ./run-the-big-migration.sh
```

**Let an agent check before it starts.** This gives it one tool, `get_allowance`:

```sh
claude mcp add --scope user highwater -- /path/to/tide mcp
codex mcp add highwater -- /path/to/tide mcp
```

<details>
<summary>What the JSON looks like</summary>

```json
{
  "recorded_at": 1797868800,
  "accounts": [
    {
      "account": "OpenAI",
      "provider": "codex",
      "live": true,
      "pace": "tight",
      "left_percent": 31.0,
      "window": "week",
      "renews_at": 1798153200,
      "runs_out_at": 1798038000,
      "spare_at_renewal_percent": 0.0,
      "session_left_percent": 82.0,
      "session_resets_at": 1797876000,
      "model_limits": [],
      "tokens_last_24h": 17600000,
      "outage": null,
      "problem": null,
      "read_at": 1797868740
    }
  ]
}
```

Times are Unix seconds.

</details>

## How it works

```mermaid
flowchart LR
  A["Each tool's own<br>usage report"] --> W[Background worker]
  B["Session records<br>on disk"] --> W
  W --> H[("History<br>63 days")]
  W --> U["highwater<br>window, tray, monitors, alerts"]
  W --> S[("Last state")]
  S --> T["tide<br>text, JSON, wait, MCP"]
```

| Provider | Allowance | Tokens |
|---|---|---|
| Claude | `claude -p "/usage" --output-format stream-json --verbose`, with hooks off and nothing saved; enterprise seats' monthly usage credits come from the same answer | `~/.claude/projects/**/*.jsonl` |
| OpenAI | `account/rateLimits/read` from `codex app-server` | `~/.codex/sessions/**/*.jsonl` |
| Devin | The plan status the CLI saves each time it runs | Its `sessions.db`, opened read-only |
| Gemini | `agy -p "/usage"` | `~/.gemini/tmp/*/chats` |

**Reading the records.** The first look runs in parallel. After that, only bytes added since the last
look are read. Tools often write one request several times as its answer grows, so requests are counted
by id. On the development laptop, a first run over 1.2 GB of Claude logs and a 900 MB Devin database was
ready in about 3 seconds, with the files already in the system's cache.

**Pace.** With `have` as the share of allowance left and `time` as the share of the window left:

| Verdict | When |
|---|---|
| Plenty available | `have / time` is 2 or more, with at least 20% left |
| On pace | 0.9 or more |
| Getting tight | 0.5 or more |
| Very tight | below that |

**Forecast.** Half the average of the whole window, half the last two days, carried to renewal. It waits
until six hours into a window before it says anything.

**Drawing.** [egui](https://github.com/emilk/egui) on wgpu, with no web view. The harbour is drawn in code:
the water level is what's left, the boat and the waves follow your last 20 minutes of tokens, and the sun
and moon follow the clock. The other scenes keep the same rule: Campfire's log pile, Garden's rain barrel,
Computer Desk's sticky notes, the coal behind the two trains and the race car's fuel cells show what's left, and the flames, bees,
scrolling code, turning wheels, smoke and wind follow the tokens.

## Themes

| Night Watch | Campfire | Two-Ink Press | Clear View |
|---|---|---|---|
| ![Night Watch](docs/img/card-night-watch.webp) | ![Campfire](docs/img/card-campfire.webp) | ![Two-Ink Press](docs/img/card-two-ink.webp) | ![Clear View](docs/img/card-clear-view.webp) |

Tide Table is the one in the first picture. There are seven pictures and a plain look, and each comes in a light, a dark and a creative theme:

| Picture | Light | Dark | Creative |
|---|---|---|---|
| Harbour | Tide Table | Night Watch | Two-Ink Press |
| Campfire | Campfire Day | Campfire | Witchfire |
| Hill Express | Hill Express | Hill Express Night | Candy Express |
| Branch Line | Branch Line | Branch Line Night | Travel Poster |
| Garden | Garden | Moonlit Garden | Wonder Garden |
| Computer Desk | Desk by Day | Computer Desk | Phosphor |
| Race Car | Race Day | Night Race | Neon Circuit |
| Plain, no picture | Clear View | Clear View Dark | Blueprint |

A theme is one TOML file with colours, type, gauges, chart style and scenery. It inherits from a base, so
it only says what's different:

```toml
base = "tide-table"
name = "Ferry Green"

[colors]
raised = "#cfe3c8"
accent = "#0a6b4f"

[shape]
gauge = "cells"
```

Save it in the themes folder and the app picks it up while running. Or start from Settings, "Make my own
from this", which writes the file and opens an editor with colour pickers. The full list of options is in
[`themes/README.md`](themes/README.md).

## Privacy

- Read-only. It never sends a prompt, spends a reset credit, or changes a sign-in.
- From session records it keeps times, token counts, folder names and model names, never what was said.
- Highwater itself loads two things from the internet: the public status pages of Claude and OpenAI, to spot outages, and a small file on GitHub, to see if a new version is out. Each has a switch. The new version itself is downloaded only when you choose Update now, from Highwater's GitHub releases. The tools it asks contact their own services, as they always do.
- Shared pictures and text name the provider, never the account or project. "Copy image" in Details is the exception: it copies exactly what's on screen.

Everything is kept in one folder that you can open from Settings: `%APPDATA%\Highwater` on Windows,
`~/Library/Application Support/Highwater` on macOS, `~/.local/share/Highwater` on Linux.

## Development

```sh
cargo run -- --sample     # the app, with made-up data
cargo test --lib          # the tests
```

| Where | What |
|---|---|
| `src/model.rs` | Limits, windows, pace, forecast and wording |
| `src/sources/` | One reader per provider, plus the session records |
| `src/worker.rs` | The background schedule and history |
| `src/theme.rs`, `themes/` | Loading, inheritance and the built-in themes |
| `src/ui/` | Screens, first-start setup, charts, scenery, monitors, tray |
| `src/update.rs` | Downloading, checking and starting an update |
| `src/cli.rs` | `tide`, including the MCP server |
| `installer/` | The Windows installer, built with Inno Setup |
| `docs/` | The project's web page, plain HTML |

Set `HIGHWATER_DATA` to a folder to keep test data apart from your own. `--screenshot out.png` saves a
picture of the window and exits, and `--theme`, `--tab`, `--size`, `--hour`, `--setup` and `--update` choose what's
in it.

**To add a provider,** write a function in `src/sources/` that returns a `Reading`, then add it to the
`Provider` enum and let the compiler show you what's left. **To add a price,** put a `prices.toml` in the
data folder, in dollars per million tokens:

```toml
[model-name-prefix]
input = 2.0
output = 10.0
write = 2.5
read = 0.2
```

The most useful help right now: trying it on macOS or Linux, and sending the output of `agy -p "/usage"`
so the Gemini reader can be checked against the real thing.

## License

[Apache License 2.0](LICENSE). The typefaces in `assets/fonts` and `docs/fonts` keep their own license, the
[SIL Open Font License 1.1](assets/fonts/LICENSES.md).

Highwater is an independent project, not made by or connected to Anthropic, OpenAI, Google or Cognition.
Their names belong to them.
