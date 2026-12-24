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

/// Why a tool could not be run: it would not start (with the system's reason), or it stayed silent (seconds waited).
#[derive(Debug, Clone, PartialEq)]
pub enum Failed {
    Start(String),
    Slow(u64),
}

impl Failed {
    /// The sentence a card shows, naming the tool.
    pub fn say(&self, tool: &str) -> String {
        match self {
            Failed::Start(why) => format!("Highwater couldn't start {tool} ({}). Check that it opens in a terminal.", cut(why, 60)),
            Failed::Slow(n) => format!("{tool} didn't answer within {n} seconds. It will be tried again at the next check."),
        }
    }
}

fn cut(s: &str, n: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= n { s.to_owned() } else { s.chars().take(n).collect::<String>().trim_end().to_owned() + "…" }
}

/// Run a command and collect what it prints, giving up after `limit`.
/// `say` goes to its input; `enough` can end it early.
pub fn talk(mut c: Command, say: &str, limit: Duration, enough: impl Fn(&str) -> bool) -> Result<String, Failed> {
    let mut child = c
        .stdin(if say.is_empty() { Stdio::null() } else { Stdio::piped() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Failed::Start(e.to_string()))?;
    let mut input = child.stdin.take();
    if let Some(i) = input.as_mut() {
        let _ = i.write_all(say.as_bytes());
        let _ = i.flush();
    }
    let out = child.stdout.take().ok_or_else(|| Failed::Start("no output pipe".into()))?;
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
    if timed_out && text.is_empty() { Err(Failed::Slow(limit.as_secs())) } else { Ok(text) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_failure_names_the_tool_and_a_step() { assert_eq!(Failed::Start("access denied".into()).say("Codex"), "Highwater couldn't start Codex (access denied). Check that it opens in a terminal."); }
    #[test]
    fn a_missing_pipe_is_a_start_failure() { assert_eq!(Failed::Start("no output pipe".into()).say("Claude Code"), "Highwater couldn't start Claude Code (no output pipe). Check that it opens in a terminal."); }
    #[test]
    fn a_slow_tool_is_tried_again() { assert_eq!(Failed::Slow(45).say("Antigravity"), "Antigravity didn't answer within 45 seconds. It will be tried again at the next check."); }
    #[test]
    fn a_long_reason_is_cut() { assert!(Failed::Start("x".repeat(80)).say("Codex").contains(&format!("({}…)", "x".repeat(60)))); }
    #[test]
    fn a_reason_of_sixty_is_left_whole() { assert_eq!(cut(&"y".repeat(60), 60), "y".repeat(60)); }
    #[test]
    fn a_multibyte_reason_does_not_panic() { assert_eq!(cut(&"é".repeat(61), 60), "é".repeat(60) + "…"); }

    #[test]
    fn every_reworded_message_names_its_tool_and_gives_a_step() {
        let reason = "The system cannot find the file specified. (os error 2) and more words to pass sixty".to_string();
        let g = Provider::Gemini.tool();
        let codex_other = r#"{"id":2,"error":{"message":"rate limit service down"}}"#;
        let devin_empty = br#"{"fetched_at_secs":5,"payload":""}"#;
        let all: Vec<(&str, String)> = vec![
            (g, Failed::Start(reason).say(g)),
            (g, Failed::Slow(45).say(g)),
            (Provider::Claude.tool(), claude::parse("", 0).unwrap_err()),
            (Provider::Codex.tool(), codex::answer("", 0).unwrap_err()),
            (Provider::Codex.tool(), codex::answer(codex_other, 0).unwrap_err()),
            (g, gemini::parse("", 0).unwrap_err()),
            (g, gemini::parse("x", 0).unwrap_err()),
            ("Devin", devin::UNOPENED.to_string()),
            ("Devin", devin::record(b"x").unwrap_err()),
            ("Devin", devin::record(devin_empty).unwrap_err()),
        ];
        assert_eq!(all.len(), 10);
        for (tool, m) in &all {
            assert!(m.contains(tool), "{m}");
            assert!(m.chars().count() <= 140, "{m}");
            assert!(!m.contains('\u{2014}'), "{m}");
            let bare = match (m.find('('), m.rfind(')')) { (Some(a), Some(b)) if a < b => format!("{}{}", &m[..a], &m[b + 1..]), _ => m.clone() };
            assert!(bare.ends_with('.') && bare.matches(". ").count() == 1, "{m}");
        }
    }
}
