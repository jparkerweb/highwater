//! Token activity, from the session records the tools already keep on this computer.
//! Only counts, times, folder names and model names are taken. After the first look, only
//! what was added since is read.

use crate::model::*;
use memchr::memmem;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Serialize, Deserialize, Clone, Default)]
struct Cursor {
    offset: u64,
    #[serde(default)]
    cwd: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    effort: String,
    #[serde(default)]
    sub: bool,
}

struct Event {
    at: i64,
    cwd: String,
    model: String,
    effort: String,
    sub: bool,
    id: u64,
    t: Tokens,
}

#[derive(Default)]
struct Found {
    events: Vec<Event>,
    main: Vec<Point>,
    session: Vec<Point>,
    window: i64,
}

/// Allowance readings found in the logs, by account: the main line, the session, and how long
/// the main window is.
pub type Curves = HashMap<String, (Vec<Point>, Vec<Point>, i64)>;

#[derive(Serialize, Deserialize, Default)]
pub struct Ledger {
    names: Vec<String>,
    rows: Vec<(i64, u32, u32, u32, u32, bool, Tokens)>,
    files: HashMap<String, Cursor>,
    /// Requests already counted, with the output last seen for each.
    seen: Vec<(u64, u64, i64)>,
    #[serde(skip)]
    index: HashMap<String, u32>,
    #[serde(skip)]
    map: HashMap<Key, Tokens>,
    #[serde(skip)]
    seen_map: HashMap<u64, (u64, i64)>,
    #[serde(skip)]
    repos: HashMap<String, String>,
    #[serde(skip)]
    pub dirty: bool,
}

const FILE: &str = "activity.json";

impl Ledger {
    pub fn load() -> Self {
        let mut l: Ledger = crate::store::load(FILE).unwrap_or_default();
        l.index = l.names.iter().enumerate().map(|(i, n)| (n.clone(), i as u32)).collect();
        for (slot, account, project, model, effort, sub, t) in std::mem::take(&mut l.rows) {
            l.map.insert(Key { slot, account, project, model, effort, sub }, t);
        }
        l.seen_map = std::mem::take(&mut l.seen).into_iter().map(|(h, o, t)| (h, (o, t))).collect();
        l
    }

    pub fn save(&mut self) {
        let floor = now() - KEEP;
        self.map.retain(|k, _| (k.slot + 1) * SLOT > floor);
        self.seen_map.retain(|_, (_, t)| *t > floor);
        self.rows =
            self.map.iter().map(|(k, t)| (k.slot, k.account, k.project, k.model, k.effort, k.sub, *t)).collect();
        self.seen = self.seen_map.iter().map(|(h, (o, t))| (*h, *o, *t)).collect();
        crate::store::save(FILE, self);
        self.rows.clear();
        self.seen.clear();
        self.dirty = false;
    }

    fn intern(&mut self, s: &str) -> u32 {
        if let Some(i) = self.index.get(s) {
            return *i;
        }
        let i = self.names.len() as u32;
        self.names.push(s.to_owned());
        self.index.insert(s.to_owned(), i);
        i
    }

    pub fn publish(&self) -> Activity {
        let mut buckets: Vec<Bucket> = self.map.iter().map(|(key, t)| Bucket { key: *key, t: *t }).collect();
        buckets.sort_by_key(|b| (b.key.slot, b.key.account, b.key.project, b.key.model, b.key.effort, b.key.sub));
        Activity { buckets, names: self.names.clone() }
    }

    fn take(&mut self, account: &str, e: Event) {
        if e.at < now() - KEEP || e.at > now() + HOUR {
            return;
        }
        let mut t = e.t;
        // One request is often written several times as its answer grows: count it once.
        match self.seen_map.get_mut(&e.id) {
            Some((out, _)) => {
                let more = t.output.saturating_sub(*out);
                if more == 0 {
                    return;
                }
                *out = t.output;
                t = Tokens { output: more, ..Tokens::default() };
            }
            None => {
                self.seen_map.insert(e.id, (t.output, e.at));
            }
        }
        if t.all() == 0 {
            return;
        }
        let repo = match self.repos.get(&e.cwd) {
            Some(r) => r.clone(),
            None => {
                let r = repo_of(&e.cwd);
                self.repos.insert(e.cwd.clone(), r.clone());
                r
            }
        };
        let key = Key {
            slot: e.at.div_euclid(SLOT),
            account: self.intern(account),
            project: self.intern(&repo),
            model: self.intern(&e.model),
            effort: self.intern(&e.effort),
            sub: e.sub,
        };
        self.map.entry(key).or_default().add(&t);
        self.dirty = true;
    }

    /// Read whatever is new. Returns allowance readings found along the way.
    pub fn scan(&mut self, accounts: &[AccountCfg]) -> Curves {
        let mut curves = Curves::new();
        for a in accounts {
            let found = match a.provider {
                Provider::Devin => {
                    let mut c = self.files.get("devin").cloned().unwrap_or_default();
                    let f = devin(&mut c).unwrap_or_default();
                    self.files.insert("devin".into(), c);
                    f
                }
                p => self.files_of(p, a.home.as_deref()),
            };
            for e in found.events {
                self.take(&a.id, e);
            }
            if !found.main.is_empty() {
                curves.insert(a.id.clone(), (found.main, found.session, found.window));
            }
        }
        curves
    }

    fn files_of(&mut self, p: Provider, home: Option<&Path>) -> Found {
        let Some(root) = root_of(p, home) else { return Found::default() };
        let mut list = Vec::new();
        walk(&root, 0, &mut list);
        let floor = now() - KEEP;
        let work: Vec<(PathBuf, String, Cursor)> = list
            .into_iter()
            .filter(|(_, len, changed)| *changed > floor && *len > 0)
            .filter_map(|(path, len, _)| {
                let key = path.to_string_lossy().into_owned();
                let c = self.files.get(&key).cloned().unwrap_or_default();
                // A file that shrank was rewritten: start it again (requests are counted once anyway).
                let c = if len < c.offset { Cursor::default() } else { c };
                (len != c.offset).then_some((path, key, c))
            })
            .collect();
        if work.is_empty() {
            return Found::default();
        }
        let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 6));
        let next = std::sync::atomic::AtomicUsize::new(0);
        let parts: Vec<(Vec<(String, Cursor)>, Found)> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..threads.min(work.len()))
                .map(|_| {
                    s.spawn(|| {
                        let (mut cursors, mut found) = (Vec::new(), Found::default());
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some((path, key, c)) = work.get(i) else { break };
                            let mut c = c.clone();
                            let _ = match p {
                                Provider::Gemini => gemini(path, &mut c, &mut found),
                                _ => lines(p, path, &mut c, &mut found),
                            };
                            cursors.push((key.clone(), c));
                        }
                        (cursors, found)
                    })
                })
                .collect();
            jobs.into_iter().filter_map(|j| j.join().ok()).collect()
        });
        let mut all = Found::default();
        for (cursors, f) in parts {
            self.files.extend(cursors);
            all.events.extend(f.events);
            all.main.extend(f.main);
            all.session.extend(f.session);
            all.window = all.window.max(f.window);
        }
        self.dirty = true;
        all
    }
}

fn root_of(p: Provider, home: Option<&Path>) -> Option<PathBuf> {
    let user = dirs::home_dir()?;
    let base = |env: &str, usual: &str| {
        home.map(Path::to_path_buf).or_else(|| std::env::var_os(env).map(PathBuf::from)).unwrap_or(user.join(usual))
    };
    Some(match p {
        Provider::Claude => base("CLAUDE_CONFIG_DIR", ".claude").join("projects"),
        Provider::Codex => base("CODEX_HOME", ".codex").join("sessions"),
        Provider::Gemini => user.join(".gemini/tmp"),
        Provider::Devin => return None,
    })
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<(PathBuf, u64, i64)>) {
    if depth > 7 {
        return;
    }
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(kind) = e.file_type() else { continue };
        let path = e.path();
        if kind.is_dir() {
            walk(&path, depth + 1, out);
        } else if path.extension().is_some_and(|x| x == "jsonl" || x == "json") {
            if let Ok(m) = e.metadata() {
                let t = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
                out.push((path, m.len(), t as i64));
            }
        }
    }
}

fn stamp(s: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(s).ok().map(|d| d.timestamp())
}

fn hash(parts: impl Hash) -> u64 {
    // Fixed keys, so the numbers mean the same after a restart.
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
}

fn lines(p: Provider, path: &Path, c: &mut Cursor, out: &mut Found) -> std::io::Result<()> {
    if path.extension().is_none_or(|x| x != "jsonl") {
        return Ok(());
    }
    let mut f = std::fs::File::open(path)?;
    f.seek(SeekFrom::Start(c.offset))?;
    let mut r = BufReader::with_capacity(1 << 18, f);
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = r.read_until(b'\n', &mut line)?;
        // A last line without its ending is still being written: leave it for next time.
        if n == 0 || line.last() != Some(&b'\n') {
            return Ok(());
        }
        c.offset += n as u64;
        match p {
            Provider::Claude => out.events.extend(claude_line(&line)),
            _ => codex_line(&line, path, c, out),
        }
    }
}

#[derive(Deserialize)]
struct ClaudeLine<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    timestamp: Option<&'a str>,
    cwd: Option<String>,
    #[serde(rename = "requestId")]
    request: Option<String>,
    #[serde(rename = "isSidechain", default)]
    side: bool,
    #[serde(default)]
    effort: Value,
    message: Option<ClaudeMessage>,
}
#[derive(Deserialize)]
struct ClaudeMessage {
    id: Option<String>,
    model: Option<String>,
    usage: Option<ClaudeUsage>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct ClaudeUsage {
    input_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
    output_tokens: Option<u64>,
}

fn claude_line(line: &[u8]) -> Option<Event> {
    memmem::find(line, b"\"usage\"")?;
    memmem::find(line, b"\"assistant\"")?;
    let l: ClaudeLine = serde_json::from_slice(line).ok()?;
    if l.kind != "assistant" {
        return None;
    }
    let m = l.message?;
    let u = m.usage?;
    let model = m.model.unwrap_or_default();
    if model == "<synthetic>" {
        return None;
    }
    Some(Event {
        at: stamp(l.timestamp?)?,
        cwd: l.cwd.unwrap_or_default(),
        model,
        effort: l.effort.as_str().unwrap_or("").to_owned(),
        sub: l.side,
        id: hash(("claude", m.id, l.request)),
        t: Tokens {
            cached: u.cache_read_input_tokens.unwrap_or(0),
            written: u.cache_creation_input_tokens.unwrap_or(0),
            input: u.input_tokens.unwrap_or(0),
            output: u.output_tokens.unwrap_or(0),
        },
    })
}

fn codex_line(line: &[u8], path: &Path, c: &mut Cursor, out: &mut Found) {
    let head = &line[..line.len().min(400)];
    let has = |w: &str| memmem::find(head, w.as_bytes()).is_some();
    if !(has("session_meta") || has("turn_context") || has("token_count")) {
        return;
    }
    let Ok(v) = serde_json::from_slice::<Value>(line) else { return };
    let p = &v["payload"];
    match v["type"].as_str() {
        Some("session_meta") => {
            c.cwd = p["cwd"].as_str().unwrap_or("").to_owned();
            c.sub = p["source"].get("subagent").is_some() || p["thread_source"] == "subagent";
        }
        Some("turn_context") => {
            for (field, slot) in [("cwd", &mut c.cwd), ("model", &mut c.model), ("effort", &mut c.effort)] {
                if let Some(s) = p[field].as_str() {
                    *slot = s.to_owned();
                }
            }
        }
        Some("event_msg") if p["type"] == "token_count" => {
            let Some(at) = v["timestamp"].as_str().and_then(stamp) else { return };
            let last = &p["info"]["last_token_usage"];
            if last.is_object() {
                let n = |k: &str| last[k].as_u64().unwrap_or(0);
                let (cached, written) = (n("cached_input_tokens"), n("cache_write_input_tokens"));
                let total = p["info"]["total_token_usage"]["total_tokens"].as_u64();
                out.events.push(Event {
                    at,
                    cwd: c.cwd.clone(),
                    model: c.model.clone(),
                    effort: c.effort.clone(),
                    sub: c.sub,
                    id: hash(("codex", path.file_name(), total)),
                    t: Tokens {
                        cached,
                        written,
                        input: n("input_tokens").saturating_sub(cached + written),
                        output: n("output_tokens"),
                    },
                });
            }
            if let Some((main, session)) = super::codex::limits(&p["rate_limits"], at) {
                out.window = main.window;
                out.main.push(Point { at, left: main.left(), resets: main.resets_at });
                if let Some(s) = session {
                    out.session.push(Point { at, left: s.left(), resets: s.resets_at });
                }
            }
        }
        _ => {}
    }
}

/// Gemini keeps each chat as one JSON file, rewritten as it grows.
fn gemini(path: &Path, c: &mut Cursor, out: &mut Found) -> std::io::Result<()> {
    let text = std::fs::read(path)?;
    c.offset = text.len() as u64;
    if !path.to_string_lossy().contains("chats") {
        return Ok(());
    }
    let Ok(v) = serde_json::from_slice::<Value>(&text) else { return Ok(()) };
    let project = path.ancestors().nth(2).and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy();
    // Hashed folder names say nothing to a person.
    let project = if project.len() >= 40 { "Gemini chats".into() } else { project.into_owned() };
    for m in v["messages"].as_array().into_iter().flatten() {
        let (t, Some(at)) = (&m["tokens"], m["timestamp"].as_str().and_then(stamp)) else { continue };
        if !t.is_object() {
            continue;
        }
        let n = |k: &str| t[k].as_u64().unwrap_or(0);
        out.events.push(Event {
            at,
            cwd: project.clone(),
            model: m["model"].as_str().unwrap_or("gemini").to_owned(),
            effort: String::new(),
            sub: false,
            id: hash(("gemini", path.file_name(), m["id"].as_str(), at)),
            t: Tokens {
                cached: n("cached"),
                written: 0,
                input: n("input").saturating_sub(n("cached")),
                output: n("output") + n("thoughts"),
            },
        });
    }
    Ok(())
}

fn devin(c: &mut Cursor) -> Option<Found> {
    let db = super::devin::sessions_db().filter(|p| p.is_file())?;
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let con = rusqlite::Connection::open_with_flags(db, flags).ok()?;
    con.busy_timeout(std::time::Duration::from_secs(3)).ok()?;
    let mut q = con
        .prepare(
            "SELECT m.row_id, m.created_at, s.working_directory,
                    json_extract(m.chat_message, '$.metadata.request_id'),
                    json_extract(m.chat_message, '$.metadata.generation_model'),
                    json_extract(m.chat_message, '$.metadata.metrics.input_tokens'),
                    json_extract(m.chat_message, '$.metadata.metrics.output_tokens'),
                    json_extract(m.chat_message, '$.metadata.metrics.cache_read_tokens'),
                    json_extract(m.chat_message, '$.metadata.metrics.cache_creation_tokens')
             FROM message_nodes m JOIN sessions s ON s.id = m.session_id
             WHERE m.row_id > ?1 AND m.created_at > ?2
               AND json_extract(m.chat_message, '$.role') = 'assistant'",
        )
        .ok()?;
    let mut found = Found::default();
    let mut top = c.offset as i64;
    let rows = q
        .query_map((c.offset as i64, now() - KEEP), |r| {
            let n = |i| r.get::<_, Option<i64>>(i).map(|v| v.unwrap_or(0).max(0) as u64);
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                Tokens { input: n(5)?, output: n(6)?, cached: n(7)?, written: n(8)? },
            ))
        })
        .ok()?;
    for (row, at, cwd, request, model, t) in rows.flatten() {
        top = top.max(row);
        let model = model.unwrap_or_default();
        let (model, effort) = split_effort(&model);
        let id = match request {
            Some(r) => hash(("devin", r)),
            None => hash(("devin-row", row)),
        };
        found.events.push(Event { at, cwd, model, effort, sub: false, id, t });
    }
    c.offset = top.max(0) as u64;
    Some(found)
}

/// "swe-2-high" is the model swe-2 at high effort.
fn split_effort(model: &str) -> (String, String) {
    for e in ["minimal", "low", "medium", "high", "xhigh", "max"] {
        if let Some(m) = model.strip_suffix(e).and_then(|m| m.strip_suffix('-')) {
            return (m.to_owned(), e.to_owned());
        }
    }
    (model.to_owned(), String::new())
}

/// The repository a folder belongs to, with worktrees folded into the one they came from.
fn repo_of(cwd: &str) -> String {
    if cwd.is_empty() {
        return String::new();
    }
    let plain = |p: &Path| {
        let s = p.to_string_lossy();
        s.trim_end_matches(['/', '\\']).to_owned()
    };
    for mark in ["/.claude/worktrees/", "\\.claude\\worktrees\\", "/.worktrees/", "\\.worktrees\\"] {
        if let Some(i) = cwd.find(mark) {
            return cwd[..i].to_owned();
        }
    }
    let home = dirs::home_dir();
    for dir in Path::new(cwd).ancestors() {
        if Some(dir) == home.as_deref() {
            break;
        }
        let git = dir.join(".git");
        if git.is_dir() {
            return plain(dir);
        }
        if git.is_file() {
            let main = std::fs::read_to_string(&git).ok().and_then(|t| {
                let target = PathBuf::from(t.strip_prefix("gitdir:")?.trim());
                let at = target.ancestors().find(|a| a.file_name().is_some_and(|n| n == ".git"))?;
                target.to_string_lossy().contains("worktrees").then(|| at.parent().map(plain)).flatten()
            });
            return main.unwrap_or_else(|| plain(dir));
        }
    }
    plain(Path::new(cwd))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_growing_answer_counts_once() {
        let mut l = Ledger::default();
        let ts = chrono::Utc::now().to_rfc3339();
        for out in [5, 5, 40] {
            let line = format!(
                r#"{{"type":"assistant","timestamp":"{ts}","cwd":"","requestId":"r","message":{{"id":"m","model":"claude-opus-5-5","usage":{{"input_tokens":3,"cache_read_input_tokens":100,"output_tokens":{out}}}}}}}"#
            );
            l.take("claude", claude_line(line.as_bytes()).unwrap());
        }
        let a = l.publish();
        let mut sum = Tokens::default();
        a.buckets.iter().for_each(|b| sum.add(&b.t));
        assert_eq!((sum.cached, sum.input, sum.output), (100, 3, 40));
    }

    #[test]
    fn effort_and_worktrees() {
        assert_eq!(split_effort("swe-2-high"), ("swe-2".into(), "high".into()));
        assert_eq!(split_effort("compactor"), ("compactor".into(), String::new()));
        assert_eq!(repo_of("/x/app/.claude/worktrees/fix"), "/x/app");
    }
}
