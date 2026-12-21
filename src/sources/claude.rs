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
    // Hooks off and nothing saved, so a check never shows up as a session.
    let text = run(
        &["-p", "/usage", "--no-session-persistence", "--settings", r#"{"disableAllHooks":true}"#],
        45,
    )?;
    let mut r = parse(&text, now())?;
    r.plan = run(&["auth", "status"], 15).ok().and_then(|t| plan(&t));
    Ok(r)
}

/// Only the plan name is taken from the sign-in status; the rest is dropped at once.
fn plan(status: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(status.trim()).ok()?;
    let tier = v["planTier"].as_str().or(v["subscriptionType"].as_str())?;
    Some(tier.replace('_', " ").to_uppercase().replace("5X", "5\u{d7}").replace("20X", "20\u{d7}"))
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
}
