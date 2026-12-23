# Test map

> Part of [AGENTS.md](../AGENTS.md): which checks cover which files.

| Area | Paths | Run | Shared |
|---|---|---|---|
| Model, pace and alerts | `src/model.rs`, `src/prices.rs`, `src/alerts.rs` | `cargo test --lib -- model:: prices:: alerts::` | no |
| Provider readers | `src/sources/**` | `cargo test --lib sources::` | no |
| Themes | `src/theme.rs`, `themes/**` | `cargo test --lib theme::` | no |
| Updating | `src/update.rs`, `src/sources/updates.rs`, `src/ui/update.rs` | `cargo test --lib -- update:: updates::` | no |
| Settings on disk | `src/store.rs` | `cargo test --lib store::` | no |
| Background worker | `src/worker.rs` | `cargo test --lib worker::` | no |
| UI | `src/ui/**` | `cargo test --lib ui::` | no |
| CLI (tide) | `src/cli.rs` | `cargo test --lib cli::` | no |
| Whole crate | `Cargo.toml`, `Cargo.lock`, `build.rs`, `src/lib.rs` | `cargo test --lib` | yes |
