//! OpenAI: asks the Codex tool's own app server for the account's limits.

use super::{command, find, talk};
use crate::model::*;
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

const HELLO: &str = concat!(
    r#"{"id":1,"method":"initialize","params":{"clientInfo":{"name":"highwater","title":"Highwater","version":"0.1.0"}}}"#,
    "\n",
    r#"{"method":"initialized"}"#,
    "\n",
    r#"{"id":2,"method":"account/rateLimits/read"}"#,
    "\n"
);

pub fn read(home: Option<&Path>) -> Result<Reading, String> {
    let exe = find("codex").ok_or("Codex isn't installed on this computer.")?;
    let mut c = command(&exe);
    if let Some(h) = home {
        c.env("CODEX_HOME", h);
    }
    c.arg("app-server");
    let is_answer = |l: &str| serde_json::from_str::<Value>(l).is_ok_and(|v| v["id"] == 2);
    let text = talk(c, HELLO, Duration::from_secs(30), is_answer).map_err(|e| e.say(Provider::Codex.tool()))?;
    answer(&text, now())
}

pub(crate) const NO_ANSWER: &str = "Codex started but didn't send its limits. Check that it opens in a terminal and is signed in.";
pub(crate) const NO_ALLOWANCE: &str = "Codex didn't answer with an allowance for this account. It will be tried again at the next check.";

pub(crate) fn answer(text: &str, at: i64) -> Result<Reading, String> {
    let answer = text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|v| v["id"] == 2)
        .ok_or(NO_ANSWER)?;
    if let Some(e) = answer["error"]["message"].as_str() {
        let e = e.to_lowercase();
        return Err(if e.contains("auth") || e.contains("log") { "Sign in to Codex with ChatGPT for its allowance.".into() } else { NO_ALLOWANCE.into() });
    }
    parse(&answer["result"], at)
}

fn window(v: &Value, at: i64) -> Option<Limit> {
    let used = v["usedPercent"].as_f64().or(v["used_percent"].as_f64())?;
    let mins = v["windowDurationMins"].as_i64().or(v["window_minutes"].as_i64()).unwrap_or(7 * 24 * 60);
    let resets = v["resetsAt"].as_i64().or(v["resets_at"].as_i64()).unwrap_or(at + mins * 60);
    Some(Limit { label: String::new(), used: used as f32, resets_at: resets, window: mins * 60 })
}

/// The longer window is the allowance; a shorter one beside it is the session.
pub fn limits(v: &Value, at: i64) -> Option<(Limit, Option<Limit>)> {
    let mut all: Vec<Limit> = [&v["primary"], &v["secondary"]].into_iter().filter_map(|w| window(w, at)).collect();
    all.sort_by_key(|l| l.window);
    let main = all.pop()?;
    Some((main, all.pop().filter(|s| s.window < DAY)))
}

pub fn parse(result: &Value, at: i64) -> Result<Reading, String> {
    let v = &result["rateLimits"];
    let (main, session) = limits(v, at).ok_or(NO_ALLOWANCE)?;
    let credits = result["rateLimitResetCredits"]["credits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let e = ["expiresAt", "expires_at"].iter().map(|k| &c[*k]).find(|e| !e.is_null())?;
            e.as_i64().or_else(|| chrono::DateTime::parse_from_rfc3339(e.as_str()?).ok().map(|d| d.timestamp()))
        })
        .collect();
    let plan = v["planType"].as_str().map(str::to_uppercase);
    Ok(Reading { at, main, session, caps: vec![], plan, credits })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_answer_line_is_told_so() {
        assert_eq!(answer("", 0).unwrap_err(), NO_ANSWER);
    }
    #[test]
    fn a_sign_in_error_asks_to_sign_in() {
        assert_eq!(answer(r#"{"id":2,"error":{"message":"Not logged in"}}"#, 0).unwrap_err(), "Sign in to Codex with ChatGPT for its allowance.");
    }
    #[test]
    fn another_error_or_no_window_has_no_allowance() {
        assert_eq!(answer(r#"{"id":2,"error":{"message":"rate limit service down"}}"#, 0).unwrap_err(), NO_ALLOWANCE);
        assert_eq!(answer(r#"{"id":2,"result":{"rateLimits":{}}}"#, 0).unwrap_err(), NO_ALLOWANCE);
    }
    #[test]
    fn longer_window_is_the_allowance() {
        let v = serde_json::json!({"rateLimits": {
            "primary": {"usedPercent": 20, "windowDurationMins": 300, "resetsAt": 5000},
            "secondary": {"usedPercent": 41, "windowDurationMins": 10080, "resetsAt": 9000}, "planType": "pro"},
            "rateLimitResetCredits": {"credits": [{"expiresAt": 7000}]}});
        let r = parse(&v, 0).unwrap();
        assert_eq!((r.main.used, r.session.unwrap().used), (41.0, 20.0));
        assert_eq!((r.plan.as_deref(), r.credits), (Some("PRO"), vec![7000]));
    }
    #[test]
    fn a_monthly_plan_has_no_session() {
        let v = serde_json::json!({"rateLimits": {"primary": {"usedPercent": 0, "windowDurationMins": 43200, "resetsAt": 9}, "secondary": null}});
        let r = parse(&v, 0).unwrap();
        assert_eq!((r.main.noun(), r.session.is_none()), ("month", true));
    }
}
