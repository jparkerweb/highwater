//! The `tide` command: the same numbers in a terminal, a status line, a script or an AI agent.

use crate::model::*;
use crate::store::{Config, Shelf, ShelfAccount, load};
use serde_json::{Value, json};
use std::io::{BufRead, Write};

const HELP: &str = "tide: how much of your AI allowance is left

  tide                 every account, with pace and forecast
  tide statusline      one short line, for a status bar
  tide wait            waits until nothing is blocked, then exits
  tide mcp             a read-only tool server for AI agents
  tide help            this text

  --json               print numbers for scripts
  --refresh            ask the tools now, instead of using the app's last reading
  --account <name>     only this account (wait, status)
";

pub fn run(args: Vec<String>) -> i32 {
    let has = |f: &str| args.iter().any(|a| a == f);
    let only = args.iter().position(|a| a == "--account").and_then(|i| args.get(i + 1)).cloned();
    let verb = args.first().map(String::as_str).filter(|a| !a.starts_with("--")).unwrap_or("status");
    let get = |refresh: bool| -> Shelf {
        let mut s = shelf(refresh);
        if let Some(o) = &only {
            s.accounts.retain(|a| a.name.eq_ignore_ascii_case(o));
        }
        s
    };
    if has("--help") || has("-h") {
        print!("{HELP}");
        return 0;
    }
    match verb {
        "status" => {
            let s = get(has("--refresh"));
            if has("--json") {
                println!("{}", serde_json::to_string_pretty(&as_json(&s)).unwrap_or_default());
            } else if s.accounts.is_empty() {
                println!("No readings yet. Open Highwater once, or run: tide --refresh");
            } else {
                s.accounts.iter().for_each(|a| println!("{}", lines(a, now())));
            }
            0
        }
        "statusline" => {
            println!("{}", statusline(&get(false), now()));
            0
        }
        "wait" => wait(&get, has("--json")),
        "mcp" => {
            mcp();
            0
        }
        "help" => {
            print!("{HELP}");
            0
        }
        other => {
            eprintln!("Unknown command: {other}\n\n{HELP}");
            2
        }
    }
}

/// The app's last state, or a fresh look at the tools when asked (or when nothing is recorded).
pub fn shelf(refresh: bool) -> Shelf {
    let saved: Shelf = load("shelf.json").unwrap_or_default();
    if !refresh && !saved.accounts.is_empty() {
        return saved;
    }
    if !refresh {
        return Shelf::default();
    }
    let cfg = Config::load();
    let list: Vec<AccountCfg> =
        if cfg.accounts.is_empty() { crate::sources::discover() } else { cfg.active().cloned().collect() };
    let at = now();
    let accounts = std::thread::scope(|s| {
        let jobs: Vec<_> = list
            .iter()
            .map(|a| {
                let old = saved.accounts.iter().find(|o| o.name == a.name && o.provider == a.provider).cloned();
                s.spawn(move || {
                    let r = crate::sources::read(a);
                    let live = r.as_ref().is_ok_and(|r| {
                        at - r.at < crate::sources::fresh_for(a.provider, 5) && r.main.resets_at > at
                    });
                    ShelfAccount {
                        name: a.name.clone(),
                        provider: a.provider,
                        live,
                        problem: r.as_ref().err().cloned(),
                        reading: r.ok().or_else(|| old.as_ref().and_then(|o| o.reading.clone())),
                        outage: old.as_ref().and_then(|o| o.outage.clone()),
                        empty_at: old.as_ref().and_then(|o| o.empty_at),
                        spare: old.as_ref().and_then(|o| o.spare),
                        tokens_24h: old.map_or(0, |o| o.tokens_24h),
                    }
                })
            })
            .collect();
        jobs.into_iter().filter_map(|j| j.join().ok()).collect()
    });
    Shelf { at, accounts }
}

/// The app may have closed since it wrote its last state, so liveness is judged again here.
fn pace(a: &ShelfAccount, at: i64) -> Pace {
    match &a.reading {
        Some(r) if a.live && r.main.resets_at > at && at - r.at < crate::sources::fresh_for(a.provider, 5) => {
            Pace::of(r.main.left(), r.main.resets_at, r.main.window, at)
        }
        _ => Pace::Unknown,
    }
}

fn cells(left: f32, pace: Pace) -> String {
    let on = match pace {
        Pace::Plenty => "🟦",
        Pace::Steady => "🟩",
        Pace::Tight => "🟨",
        Pace::Critical => "🟥",
        Pace::Unknown => "⬜",
    };
    let n = filled(left);
    on.repeat(n) + &"⬛".repeat(5 - n)
}

/// How many of the five cells are lit.
pub fn filled(left: f32) -> usize {
    ((left / 20.0).ceil() as usize).min(5)
}

fn lines(a: &ShelfAccount, at: i64) -> String {
    let Some(r) = &a.reading else {
        return format!("⬛⬛⬛⬛⬛ {}: {}", a.name, a.problem.as_deref().unwrap_or("no reading yet"));
    };
    let p = pace(a, at);
    let left = r.main.left();
    let mut t = format!("{} {}: {left:.0}% left, renews in {}", cells(left, p), a.name, short_span(r.main.resets_at - at));
    if p == Pace::Unknown {
        t += &format!("\n   last read {}", when(r.at, at));
    } else if let Some(e) = a.empty_at {
        t += &format!("\n   at this pace you'll run out {}", day_word(e, at));
    } else if let Some(s) = a.spare {
        t += &format!("\n   at this pace about {s:.0}% is spare at renewal");
    }
    if let Some(s) = r.session.as_ref().filter(|s| s.resets_at > at) {
        t += &format!("\n   session: {:.0}% left, resets {}", s.left(), when(s.resets_at, at));
    }
    if let Some(o) = &a.outage {
        t += &format!("\n   trouble reported: {o}");
    }
    t
}

pub fn statusline(s: &Shelf, at: i64) -> String {
    let part = |a: &ShelfAccount| {
        let r = a.reading.as_ref()?;
        let left = r.main.left();
        Some(format!("{} {} {left:.0}% · {}", a.name, cells(left, pace(a, at)), short_span(r.main.resets_at - at)))
    };
    let all: Vec<String> = s.accounts.iter().filter_map(part).collect();
    if all.is_empty() { "Highwater: no readings yet".into() } else { all.join("  ") }
}

/// Why an account can't be used right now, and when it can again.
fn blocked(a: &ShelfAccount, at: i64) -> Option<(String, Option<i64>)> {
    let r = a.reading.as_ref()?;
    if r.main.left() <= 0.5 && r.main.resets_at > at {
        return Some((format!("{}: allowance used up", a.name), Some(r.main.resets_at)));
    }
    if let Some(s) = r.session.as_ref().filter(|s| s.left() <= 0.5 && s.resets_at > at) {
        return Some((format!("{}: session limit reached", a.name), Some(s.resets_at)));
    }
    a.outage.as_ref().map(|o| (format!("{}: {o}", a.name), None))
}

fn wait(get: &dyn Fn(bool) -> Shelf, as_json: bool) -> i32 {
    loop {
        let at = now();
        let s = get(false);
        let s = if at - s.at > 15 * 60 { get(true) } else { s };
        let stops: Vec<_> = s.accounts.iter().filter_map(|a| blocked(a, at)).collect();
        if as_json {
            let list: Vec<Value> = stops.iter().map(|(why, t)| json!({"reason": why, "back_at": t})).collect();
            println!("{}", json!({"clear": stops.is_empty(), "blocked": list}));
            return if stops.is_empty() { 0 } else { 1 };
        }
        if stops.is_empty() {
            println!("Clear to go.");
            return 0;
        }
        for (why, t) in &stops {
            println!("{why}{}", t.map_or(String::new(), |t| format!(", back {}", when(t, at))));
        }
        let next = stops.iter().filter_map(|(_, t)| *t).min().unwrap_or(at + 300);
        std::thread::sleep(std::time::Duration::from_secs((next - at).clamp(30, 300) as u64));
    }
}

fn as_json(s: &Shelf) -> Value {
    let at = now();
    let list: Vec<Value> = s
        .accounts
        .iter()
        .map(|a| {
            let r = a.reading.as_ref();
            json!({
                "account": a.name,
                "provider": a.provider.key(),
                "live": pace(a, at) != Pace::Unknown,
                "pace": format!("{:?}", pace(a, at)).to_lowercase(),
                "left_percent": r.map(|r| r.main.left()),
                "window": r.map(|r| r.main.noun()),
                "renews_at": r.map(|r| r.main.resets_at),
                "session_left_percent": r.and_then(|r| r.session.as_ref()).map(|s| s.left()),
                "session_resets_at": r.and_then(|r| r.session.as_ref()).map(|s| s.resets_at),
                "model_limits": r.map(|r| r.caps.iter().map(|c| json!({"model": c.label, "left_percent": c.left()})).collect::<Vec<_>>()),
                "runs_out_at": a.empty_at,
                "spare_at_renewal_percent": a.spare,
                "tokens_last_24h": a.tokens_24h,
                "outage": a.outage,
                "problem": a.problem,
                "read_at": r.map(|r| r.at),
            })
        })
        .collect();
    json!({"recorded_at": s.at, "accounts": list})
}

fn mcp() {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(answer) = mcp_answer(&v) {
            let _ = writeln!(out, "{answer}");
            let _ = out.flush();
        }
    }
}

fn mcp_answer(v: &Value) -> Option<Value> {
    let id = v.get("id").filter(|i| !i.is_null())?;
    let ok = |r: Value| Some(json!({"jsonrpc": "2.0", "id": id, "result": r}));
    match v["method"].as_str().unwrap_or("") {
        "initialize" => ok(json!({
            "protocolVersion": v["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "highwater", "version": env!("CARGO_PKG_VERSION")},
        })),
        "ping" => ok(json!({})),
        "tools/list" => ok(json!({"tools": [{
            "name": "get_allowance",
            "description": "How much of the person's AI allowance is left for each account, its pace, when it renews, and whether anything blocks work right now. Read-only. Check it before starting something big.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
            "annotations": {"readOnlyHint": true}
        }]})),
        "tools/call" if v["params"]["name"] == "get_allowance" => {
            let text = serde_json::to_string_pretty(&as_json(&shelf(false))).unwrap_or_default();
            ok(json!({"content": [{"type": "text", "text": text}]}))
        }
        _ => Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Not something this server does"}})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn agents_get_an_answer() {
        let a = mcp_answer(&json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})).unwrap();
        assert_eq!(a["result"]["tools"][0]["name"], "get_allowance");
        assert!(mcp_answer(&json!({"method":"notifications/initialized"})).is_none());
        assert_eq!(mcp_answer(&json!({"id":2,"method":"nope"})).unwrap()["error"]["code"], -32601);
    }
    #[test]
    fn five_cells() {
        assert_eq!([0.0, 1.0, 20.0, 37.0, 81.0, 100.0].map(filled), [0, 1, 1, 2, 5, 5]);
    }
}
