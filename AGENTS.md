# AGENTS.md

This file provides guidance to AI coding agents like Claude Code (claude.ai/code), Cursor AI, Codex, GitHub Copilot, Devin, Zed, and other AI coding assistants when working with code in this repository.

## Project Overview

Highwater is a native desktop app (`highwater`) and a terminal companion (`tide`), written in Rust (edition 2024, Rust 1.92+). It reads the Claude, OpenAI (Codex), Gemini (Antigravity `agy`) and Devin tools already signed in on the machine, works out allowance pace, and forecasts the day you would run out. The UI is egui on wgpu, with no web view. SQLite is compiled in (`own-sqlite` feature).

- **Read-only by design.** Nothing may send a prompt, spend a reset credit, change a sign-in, or keep what was said in a session. Only times, token counts, folder names and model names are kept.
- **Network:** only the Claude and OpenAI public status pages and a version file on GitHub, each behind a switch in Settings; and, only after the person clicks Update now, the installer and checksum list from Highwater's own GitHub releases. Don't add other calls.
- **Shared pictures and text** name the provider, never the account or project ("Copy image" in Details is the one exception).
- Windows 11 is the only platform tested on real machines; macOS and Linux must still compile (CI builds all four targets).

## How to Use This File

The sections below hold short summaries. Follow a section's `Details:` link into `.agents-docs/` for the full content, and read only the files relevant to the task at hand.

## Development Commands

`cargo run -- --sample` runs the app on made-up data; `cargo test --lib` runs every test (all tests are inline `#[cfg(test)]` modules); `cargo build --release` makes both programs. Set `HIGHWATER_DATA` to a scratch folder so runs never touch your real settings and history.

Details: [Development Commands](./.agents-docs/AGENTS-development-commands.md)

## Test map

Which `cargo test --lib <filter>` to run for each area of the code.

Details: [Test map](./.agents-docs/AGENTS-test-map.md)

## Architecture

A background worker reads each provider and the session logs on a schedule, keeps 63 days of history, sends alerts, and writes a last-state file; the egui app draws from the worker's snapshot, and `tide` reads the last state (or asks the tools itself with `--refresh`). Providers live one per file in `src/sources/`; pace, forecast and wording live in `src/model.rs`.

Details: [Architecture](./.agents-docs/AGENTS-architecture.md)

## Releases

A pushed `vX.Y.Z` tag runs `.github/workflows/release.yml`. `CHANGELOG.md`, `Cargo.toml`, `Cargo.lock` and `version.json` must all agree on the version (`scripts/release-notes.sh` checks). Use the `highwater-publish` skill in `.claude/skills/` to cut a release.

Details: [Releases](./.agents-docs/AGENTS-releases.md)

## Git Commit Messages

Follow the repository's existing style: a one-line, imperative, plain-English summary in sentence case with no trailing period (for example `Add a Windows installer`, `Move running programs aside when updating, instead of closing them`). Add a body after a blank line only when the reason isn't obvious from the summary. No ticket IDs and no prefixes such as `feat:`.

Lessons: approved lessons about this codebase live in `.plan2code/lessons/`, one file per area plus `general.md`. Each file lists the paths it covers; read the matching file before changing that code.

## Keeping this file current

During a Plan2Code skill run, mistakes are offered as lessons at the end of the run, not written here. Outside a skill run, add one line to the failure log as before.

The `Failure log` section below is a recording of mistakes made by previous AI Agents while working with this code base.

When you make a mistake, get corrected, or discover something about this codebase that wasn't written down:

1. Add one line to the `Failure log` below, in the imperative, describing the correct behavior.
2. Keep it specific to this repo. General advice belongs nowhere.
3. If this fix is a workflow rather than a rule, put it in `.claude/skills/` and link it from here.
4. Include the change in the same commit and mention it in your summary.
5. A rule broken twice becomes an automated check (a test, a lint rule or a script), not more prose.
6. Before adding a line, look for one on the same topic: sharpen or extend that one rather than adding a near-duplicate.
7. Keep the log to 17 entries at most. Over the cap, first merge entries that share a cause, then drop the lowest-value ones: one-offs unlikely to recur, rules a test or script now enforces, and entries about code that no longer exists.

## Failure log

- In the scene pictures, never multiply `View::t` by a speed that depends on `burn` (the picture leaps); use `a * v.t + b * v.worked`. (kept in the log)
- A scratch `HIGHWATER_DATA` still finds and reads the machine's real tools at startup; for made-up accounts only, list the discovered ids in its `settings.json` with `forgotten_at` set.

