//! Gemini: the Antigravity tool's `/usage`, read with the sign-in it already has.
//! Written without a real answer to compare against, so it accepts any line with a percentage
//! used or left.

use super::{command, find, phrases, talk};
use crate::model::*;
use std::time::Duration;

pub fn read() -> Result<Reading, String> {
    let exe = find("agy").ok_or("Antigravity's command line tool (agy) isn't installed on this computer.")?;
    let mut c = command(&exe);
    c.args(["-p", "/usage"]);
    parse(&talk(c, "", Duration::from_secs(45), |_| false)?, now())
}

pub fn parse(text: &str, at: i64) -> Result<Reading, String> {
    let (mut main, mut session, mut caps) = (None::<Limit>, None, Vec::new());
    for line in text.lines() {
        let Some((label, used, resets)) = phrases::limit_line(line, at) else { continue };
        let low = label.to_lowercase();
        if ["session", "5h", "5-hour", "5 hour"].iter().any(|w| low.contains(w)) {
            session = Some(Limit { label, used, resets_at: resets.unwrap_or(at + 5 * HOUR), window: 5 * HOUR });
        } else {
            let window = if low.contains("month") {
                30 * DAY
            } else if low.contains("day") || low.contains("daily") {
                DAY
            } else {
                WEEK
            };
            let limit = Limit { label, used, resets_at: resets.unwrap_or(at + window), window };
            if main.is_none() { main = Some(limit) } else { caps.push(limit) }
        }
    }
    main.map(|main| Reading { at, main, session, caps, plan: None, credits: vec![] })
        .ok_or_else(|| "Sign in to Antigravity for Gemini's allowance.".into())
}
