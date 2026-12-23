# General

### A screenshot with --tab settings always opens the Look page, so picturing another Settings page needs a temporary change to the default page.
- Kind: how-it-works
- About: src/ui/settings.rs, src/main.rs
- Noted: 2026-12-22, implement-review

### A window drawn over the page must be added to the Escape guard in src/ui/details.rs, because Details reads Escape without consuming it.
- Kind: convention
- About: src/ui/details.rs, src/ui/mod.rs
- Why: Otherwise one Escape closes the window and also steps the Details view back.
- Noted: 2026-12-22, implement-review

### Build into a separate `CARGO_TARGET_DIR` in a scratch folder to run or screenshot a change while Highwater is running.
- Kind: correction
- About: src/main.rs, Cargo.toml
- Why: Windows locks `target/debug/highwater.exe`, so `cargo build` fails with "Access is denied".
- Noted: 2026-12-22, Failure log

### claude -p /usage prints only a cost summary with "Total duration (API)" without a subscription sign-in, even when signed out; claude auth status names the sign-in.
- Kind: how-it-works
- About: src/sources/claude.rs
- Noted: 2026-12-22, diagnose

### Inno Setup runs [InstallDelete] before it copies files, so nothing there may delete the .old programs that DeinitializeSetup puts back when setup fails.
- Kind: how-it-works
- About: installer/highwater.iss
- Noted: 2026-12-22, implement-review

### On Windows, a second copy of Highwater with its own HIGHWATER_DATA can be walked through with UI Automation, which finds egui buttons and switches by name.
- Kind: how-it-works
- About: src/ui
- Noted: 2026-12-22, implement-review

### Run `claude -p /usage` by hand from PowerShell, or from Git Bash with `MSYS_NO_PATHCONV=1`; plain Git Bash turns `/usage` into a Windows path.
- Kind: correction
- About: src/sources/claude.rs
- Why: Claude Code then sends the path to the model as a prompt instead of running the command.
- Noted: 2026-12-22, Failure log
