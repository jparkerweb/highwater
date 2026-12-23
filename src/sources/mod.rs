//! Reads allowances from the tools already signed in on this computer. Read-only: nothing here
//! sends a prompt, spends a reset credit, or touches a sign-in.

pub mod claude;
pub mod codex;
pub mod devin;
pub mod gemini;
pub mod logs;
pub mod outages;
pub mod phrases;
pub mod updates;

use crate::model::*;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub fn read(a: &AccountCfg) -> Result<Reading, String> {
    let home = a.home.as_deref();
    match a.provider {
        Provider::Claude => claude::read(home),
        Provider::Codex => codex::read(home),
        Provider::Gemini => gemini::read(),
        Provider::Devin => devin::read(),
    }
}

/// How old a reading may be and still count as live.
pub fn fresh_for(p: Provider, poll_minutes: u32) -> i64 {
    match p {
        // Devin writes its figures down each time it runs, so they are as fresh as its last use.
        Provider::Devin => 2 * DAY,
        _ => (poll_minutes as i64 * 60 * 3).max(30 * 60),
    }
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Accounts this computer seems to have: usual folders, plus `~/.claude-work` style extras.
pub fn discover() -> Vec<AccountCfg> {
    let mut out = Vec::new();
    let mut add = |id: String, provider: Provider, name: String, home: Option<PathBuf>| {
        out.push(AccountCfg { id, provider, name, short: String::new(), home, in_tray: true, forgotten_at: None });
    };
    let Some(home) = dirs::home_dir() else { return out };
    // Claude Desktop alone can't be read, but its account is listed so the card can say what to install.
    if find("claude").is_some() || home.join(".claude").is_dir() || claude::desktop_installed() {
        add("claude".into(), Provider::Claude, "Claude".into(), None);
    }
    if find("codex").is_some() || home.join(".codex").is_dir() {
        add("codex".into(), Provider::Codex, "OpenAI".into(), None);
    }
    if find("agy").is_some() || home.join(".gemini/tmp").is_dir() {
        add("gemini".into(), Provider::Gemini, "Gemini".into(), None);
    }
    if devin::sessions_db().is_some_and(|p| p.is_file()) || find("devin").is_some() {
        add("devin".into(), Provider::Devin, "Devin".into(), None);
    }
    for entry in std::fs::read_dir(&home).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let extra = [(".claude-", "projects", Provider::Claude), (".codex-", "sessions", Provider::Codex)];
        for (prefix, inside, provider) in extra {
            if let Some(rest) = name.strip_prefix(prefix) {
                if !rest.is_empty() && entry.path().join(inside).is_dir() {
                    add(format!("{}-{rest}", provider.key()), provider, title_case(rest), Some(entry.path()));
                }
            }
        }
    }
    out
}

fn extra_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(h) = dirs::home_dir() {
        for d in [".local/bin", ".bun/bin", ".npm-global/bin", ".volta/bin", ".cargo/bin", ".claude/local"] {
            v.push(h.join(d));
        }
    }
    v.push("/opt/homebrew/bin".into());
    v.push("/usr/local/bin".into());
    v
}

fn search_path() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> =
        std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    // Apps opened from a desktop often get a shorter PATH than a terminal does.
    v.extend(extra_dirs());
    v
}

/// Find a command the way a terminal would.
pub fn find(tool: &str) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) {
        ["exe", "cmd", "bat"].iter().map(|e| format!("{tool}.{e}")).collect()
    } else {
        vec![tool.to_owned()]
    };
    search_path().iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

pub fn command(path: &Path) -> Command {
    let mut c = Command::new(path);
    if let Ok(p) = std::env::join_paths(search_path()) {
        c.env("PATH", p);
    }
    let dir = crate::store::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    c.current_dir(dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // no console window
    }
    c
}

/// Run a command and collect what it prints, giving up after `limit`.
/// `say` goes to its input; `enough` can end it early.
pub fn talk(mut c: Command, say: &str, limit: Duration, enough: impl Fn(&str) -> bool) -> Result<String, String> {
    let mut child = c
        .stdin(if say.is_empty() { Stdio::null() } else { Stdio::piped() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Couldn't start it ({e})."))?;
    let mut input = child.stdin.take();
    if let Some(i) = input.as_mut() {
        let _ = i.write_all(say.as_bytes());
        let _ = i.flush();
    }
    let out = child.stdout.take().ok_or("No output.")?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let end = Instant::now() + limit;
    let mut text = String::new();
    let mut timed_out = false;
    loop {
        match rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
            Ok(line) => {
                let done = enough(&line);
                text.push_str(&line);
                text.push('\n');
                if done {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                timed_out = true;
                break;
            }
        }
    }
    // Closing its input lets a server leave by itself; the stop below is for one that doesn't.
    drop(input);
    for _ in 0..20 {
        if matches!(child.try_wait(), Ok(Some(_))) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    if timed_out && text.is_empty() { Err("It took too long to answer.".into()) } else { Ok(text) }
}
