//! Claude: what `/usage` shows inside Claude Code. The command is local and costs no tokens.

use super::{command, find, phrases, talk};
use crate::model::*;
use std::path::Path;
use std::time::Duration;

pub fn read(home: Option<&Path>) -> Result<Reading, String> {
    let exe = find("claude").ok_or("Claude Code isn't installed on this computer.")?;
    let run = |args: &[&str], secs| {
        let mut c = command(&exe);
        if let Some(h) = home {
            c.env("CLAUDE_CONFIG_DIR", h);
        }
        c.args(args);
        talk(c, "", Duration::from_secs(secs), |_| false)
    };
    // Hooks off and nothing saved, so a check never shows up as a session. Only the stream form
    // carries the monthly usage credits that some plans (enterprise seats) have instead of a week.
    let out = run(
        &[
            "-p",
            "/usage",
            "--no-session-persistence",
            "--settings",
            r#"{"disableAllHooks":true}"#,
            "--output-format",
            "stream-json",
            "--verbose",
        ],
        45,
    )?;
    let mut r = parse_stream(&out, now())?;
    r.plan = run(&["auth", "status"], 15).ok().and_then(|t| plan(&t));
    Ok(r)
}

/// Only the plan name is taken from the sign-in status; the rest is dropped at once.
fn plan(status: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(status.trim()).ok()?;
    let tier = v["planTier"].as_str().filter(|t| *t != "other").or(v["subscriptionType"].as_str())?;
    Some(tier.replace('_', " ").to_uppercase().replace("5X", "5\u{d7}").replace("20X", "20\u{d7}"))
}

/// What `/usage` prints as stream-json: its text, plus the monthly usage credits some plans have.
/// Only the printed text and the credit figures are looked at; every other part is dropped.
pub fn parse_stream(out: &str, at: i64) -> Result<Reading, String> {
    let (mut text, mut credits) = (String::new(), None);
    for v in out.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l.trim()).ok()) {
        if let Some(t) = v["result"].as_str() {
            text = t.to_owned();
        }
        let extra = &v["usage_report"]["rate_limits"]["extra_usage"];
        if extra.is_object() {
            credits = Some(extra.clone());
        }
    }
    match (parse(&text, at), credits.and_then(|c| monthly(&c, at))) {
        (Err(_), Some(main)) => Ok(Reading { at, main, session: None, caps: vec![], plan: None, credits: vec![] }),
        (r, _) => r,
    }
}

/// Usage credits: a spending limit in cents that renews at the start of each calendar month.
/// The renewal isn't in the data; Claude Code shows it as the 1st of next month.
fn monthly(c: &serde_json::Value, at: i64) -> Option<Limit> {
    use chrono::{Datelike, Months, TimeZone};
    let (limit, spent) = (c["monthly_limit"].as_f64()?, c["used_credits"].as_f64().unwrap_or(0.0));
    if c["is_enabled"].as_bool() != Some(true) || limit <= 0.0 {
        return None;
    }
    let used = c["utilization"].as_f64().unwrap_or(spent / limit * 100.0) as f32;
    let first = local(at).date_naive().with_day(1)?;
    // Where clocks change at midnight, the day starts at the first hour that exists.
    let midnight = |d: chrono::NaiveDate| {
        (0..3).find_map(|h| chrono::Local.from_local_datetime(&d.and_hms_opt(h, 0, 0)?).earliest())
    };
    let (start, end) = (midnight(first)?, midnight(first.checked_add_months(Months::new(1))?)?);
    // Amounts are in cents (or the currency's own hundredths).
    let (spent, limit) = (spent / 100.0, limit / 100.0);
    let label = match c["currency"].as_str().unwrap_or("USD") {
        "USD" => format!("{} of {} spent", money(spent), money(limit)),
        code => format!("{spent:.2} of {limit:.2} {code} spent"),
    };
    let window = end.timestamp() - start.timestamp();
    Some(Limit { label, used: used.clamp(0.0, 100.0), resets_at: end.timestamp(), window })
}

pub fn parse(text: &str, at: i64) -> Result<Reading, String> {
    let (mut main, mut session, mut caps) = (None, None, Vec::new());
    for line in text.lines() {
        let Some((label, used, resets)) = phrases::limit_line(line, at) else { continue };
        let low = label.to_lowercase();
        if low.contains("session") {
            session = Some(Limit { label, used, resets_at: resets.unwrap_or(at + 5 * HOUR), window: 5 * HOUR });
        } else if low.contains("week") {
            let limit = Limit { label: label.clone(), used, resets_at: resets.unwrap_or(at + WEEK), window: WEEK };
            let only = label.split_once('(').map(|(_, m)| m.trim_end_matches(')').to_owned());
            match only {
                Some(m) if !m.to_lowercase().contains("all") => caps.push(Limit { label: m, ..limit }),
                _ => main = Some(limit),
            }
        }
    }
    let low = text.to_lowercase();
    main.map(|main| Reading { at, main, session, caps, plan: None, credits: vec![] }).ok_or_else(|| {
        if ["log in", "logged out", "not logged", "/login", "sign in"].iter().any(|w| low.contains(w)) {
            "Sign in to Claude Code for its allowance.".into()
        } else if low.contains("api") && low.contains("usage") {
            "This sign-in has no weekly allowance (API or enterprise billing).".into()
        } else {
            "Claude Code answered without a weekly allowance.".into()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    #[test]
    fn splits_week_session_and_model_caps() {
        let text = "You are currently using your subscription\n\nCurrent session: 8% used · resets Dec 20, 11:10pm (x)\n\
                    Current week (all models): 69% used · day 5 of 7 · resets Dec 23, 4pm (x)\n\
                    Current week (Fable): 80% used · resets Dec 23, 4pm (x)\n  83%  Start fresh";
        let r = parse(text, now()).unwrap();
        assert_eq!(r.main.used, 69.0);
        assert_eq!(r.session.unwrap().used, 8.0);
        assert_eq!((r.caps.len(), r.caps[0].label.as_str()), (1, "Fable"));
        assert!(parse("Please log in", 0).unwrap_err().contains("Sign in"));
    }

    /// `/usage` as an enterprise sign-in gives it: no session or week lines, only monthly usage credits.
    const ENTERPRISE: &str = concat!(
        r#"{"type":"system","subtype":"init","cwd":"C:\\x"}"#,
        "\n",
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"You are currently using your subscription to power your Claude Code usage\n\nWhat's contributing to your usage?\nLast 24h · 70 requests · 5 sessions\n  90%  Make /x use less"}]},"usage_report":{"rate_limits":{"limits":[],"extra_usage":{"is_enabled":true,"monthly_limit":30000,"used_credits":12675,"utilization":42.25,"currency":"USD"}}}}"#,
        "\n",
        r#"{"type":"result","subtype":"success","result":"You are currently using your subscription to power your Claude Code usage\n\nWhat's contributing to your usage?\n  90%  Make /x use less"}"#,
        "\n"
    );

    #[test]
    fn reads_monthly_usage_credits_when_there_is_no_week() {
        let at = chrono::Local.with_ymd_and_hms(2026, 12, 22, 10, 0, 0).unwrap().timestamp();
        let r = parse_stream(ENTERPRISE, at).unwrap();
        assert_eq!(r.main.used, 42.25);
        assert_eq!(r.main.label, "$127 of $300 spent");
        let jan1 = chrono::Local.with_ymd_and_hms(2027, 1, 1, 0, 0, 0).unwrap().timestamp();
        let dec1 = chrono::Local.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap().timestamp();
        assert_eq!((r.main.resets_at, r.main.window), (jan1, jan1 - dec1));
        assert_eq!(r.main.noun(), "month");
        assert!(r.session.is_none());
    }

    #[test]
    fn stream_text_still_gives_the_week() {
        let line = serde_json::json!({"type": "result", "result": "Current week (all models): 69% used · resets Dec 23, 4pm (x)"});
        assert_eq!(parse_stream(&line.to_string(), now()).unwrap().main.used, 69.0);
        let off = ENTERPRISE.replace(r#""is_enabled":true"#, r#""is_enabled":false"#);
        assert!(parse_stream(&off, now()).unwrap_err().contains("without a weekly allowance"));
    }

    #[test]
    fn the_week_wins_over_enabled_credits() {
        let week = r#"{"type":"result","result":"Current week (all models): 69% used · resets Dec 23, 4pm (x)"}"#;
        let both: String = ENTERPRISE.lines().filter(|l| !l.contains(r#""type":"result""#)).chain([week]).collect::<Vec<_>>().join("\n");
        let r = parse_stream(&both, now()).unwrap();
        assert_eq!((r.main.used, r.main.noun()), (69.0, "week"));
    }

    #[test]
    fn credit_edge_cases() {
        let at = chrono::Local.with_ymd_and_hms(2026, 12, 22, 10, 0, 0).unwrap().timestamp();
        let eur = ENTERPRISE.replace(r#""currency":"USD""#, r#""currency":"EUR""#);
        assert_eq!(parse_stream(&eur, at).unwrap().main.label, "126.75 of 300.00 EUR spent");
        let none = ENTERPRISE.replace(r#","currency":"USD""#, "");
        assert_eq!(parse_stream(&none, at).unwrap().main.label, "$127 of $300 spent");
        let computed = ENTERPRISE.replace(r#""utilization":42.25,"#, "");
        assert_eq!(parse_stream(&computed, at).unwrap().main.used, 42.25);
        let zero = ENTERPRISE.replace(r#""monthly_limit":30000"#, r#""monthly_limit":0"#);
        assert!(parse_stream(&zero, at).is_err());
        let no_result: String = ENTERPRISE.lines().filter(|l| !l.contains(r#""type":"result""#)).collect::<Vec<_>>().join("\n");
        assert_eq!(parse_stream(&no_result, at).unwrap().main.used, 42.25);
        assert!(parse_stream("", at).is_err());
    }

    #[test]
    fn plan_prefers_the_subscription_over_other() {
        assert_eq!(plan(r#"{"subscriptionType":"enterprise","planTier":"other"}"#).as_deref(), Some("ENTERPRISE"));
        assert_eq!(plan(r#"{"subscriptionType":"max","planTier":"max_5x"}"#).as_deref(), Some("MAX 5\u{d7}"));
    }
}
