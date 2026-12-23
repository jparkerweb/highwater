# Development Commands
> Part of [AGENTS.md](../AGENTS.md) — project guidance for AI coding agents.

## Build, run, test

| Command | What it does |
|---|---|
| `cargo run -- --sample` | The app, with the built-in sample data (`src/sample.rs`) |
| `cargo run` | The app, reading your real tools |
| `cargo run --bin tide` | The terminal companion (`tide --json`, `tide statusline`, `tide wait`, `tide mcp`) |
| `cargo test --lib` | Every test. Quick: this is the check to run after any change |
| `cargo test --lib <module>::` | One area's tests; several areas need `--`: `cargo test --lib -- model:: theme::` (see the [Test map](./AGENTS-test-map.md)) |
| `cargo test --lib <test_name>` | A single test by name |
| `cargo build --release` | Both programs in `target/release`; keep `highwater` and `tide` side by side |
| `cargo test --lib --locked` / `cargo build --release --locked` | What CI runs; use `--locked` to catch a stale `Cargo.lock` |

No `rustfmt.toml` or `clippy.toml`, and CI runs neither `cargo fmt --check` nor `cargo clippy`. Match the surrounding code's style (long lines, compact one-line bodies are common) rather than reformatting whole files.

Building needs a C compiler, because SQLite is compiled in through the default `own-sqlite` feature.

## Running the app for checks and screenshots

- `HIGHWATER_DATA=<folder>` points settings, history and themes at a scratch folder. Use it for any run that saves something, so the real data folder (`%APPDATA%\Highwater`, `~/Library/Application Support/Highwater`, `~/.local/share/Highwater`) is never touched.
- `--screenshot out.png` saves a picture of the window and exits. Combine with `--sample`, `--setup` (the first-start setup screen, which never saves settings), `--update offer|downloading|unsized|checking|installing|failed|zip|macos|linux` (one view of the update window), `--theme <id>`, `--tab now|activity|details|past|settings|monitors`, `--size 1120x850` and `--hour <0-23>` to choose what is in it. Without `--size` the window fits itself to the Now page (cards across, height to the page, inside the screen) until it is resized by hand; a set `--size` keeps it exactly that size. `--frames <n>` waits that many frames first.
- Save test pictures under `shots/`, which is gitignored: screenshots can show real usage and project names, so never commit them.
- `HIGHWATER_UPDATE_FROM=<address>` makes a debug build load the installer and `SHA256SUMS.txt` from that folder address instead of GitHub (http is allowed), to try a wrong checksum or a failing installer. Release builds ignore it.
- `highwater --quit` asks a running copy to quit (`src/quit.rs`).

## Other scripts (Git Bash)

| Script | Use |
|---|---|
| `scripts/release-notes.sh [vX.Y.Z]` | Prints the top CHANGELOG entry; fails if the four version files disagree |
| `scripts/windows-installer.sh [bin dir] [out dir]` | Builds the Inno Setup installer from already-built programs (downloads Inno Setup into `target/`) |
| `scripts/test-windows-installer.sh` | Installs and uninstalls for real; CI only (refuses unless `CI=true`) |

## The web page

`docs/` is the project's site (GitHub Pages, plain HTML/CSS/JS, `docs/CNAME`). There is no build step; open `docs/index.html` directly.
