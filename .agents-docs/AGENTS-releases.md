# Releases
> Part of [AGENTS.md](../AGENTS.md) — project guidance for AI coding agents.

- Use the `highwater-publish` skill (`.claude/skills/highwater-publish/SKILL.md`) for the whole flow: pick the version, draft the CHANGELOG entry, bump the version files, push the tag, and watch the run.
- **Four files carry the version and must agree:** `CHANGELOG.md` (top `## vX.Y.Z (YYYY-MM-DD)` heading), `Cargo.toml`, `Cargo.lock` (the `highwater` package entry) and `version.json` (which also holds the release date; each release attaches a copy, and the app's update check in `src/sources/updates.rs` downloads it). `scripts/release-notes.sh` fails the release if they don't.
- Run `bash scripts/set-version.sh X.Y.Z` to set the version in `Cargo.toml`, `Cargo.lock` and `version.json` (write the CHANGELOG entry yourself first).
- Run `bash scripts/set-version.sh X.Y.Z` to set the version in `Cargo.toml`, `Cargo.lock` and `version.json` (write the CHANGELOG entry yourself first).
- **CHANGELOG entries** are newest first, with sections in the order Added, Changed, Fixed. The top entry becomes the GitHub release notes, so write it for users, in plain words.
- **The workflow** (`.github/workflows/release.yml`) runs on a pushed `vX.Y.Z` tag: tests and builds on Windows x64, macOS arm64, macOS x64 and Linux x64, builds and tests the Windows installer (`installer/highwater.iss`), drafts the release, attaches every file, then publishes. Started by hand (`workflow_dispatch`) it is a trial run that publishes nothing.
- **The app depends on the release's file names.** `src/update.rs` downloads `highwater-vX.Y.Z-windows-x64-setup.exe` and finds its line in `SHA256SUMS.txt` by that exact name; `src/ui/update.rs` names the endings of the other files. Renaming one breaks updating in every copy already installed.
- Windows builds are linked with a static C runtime (`+crt-static`) so nothing needs installing first.
- Never push a tag or publish a release unless the user asks.
