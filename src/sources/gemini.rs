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
    parse(&talk(c, "", Duration::from_secs(45), |_| false).map_err(|e| e.say(Provider::Gemini.tool()))?, now())
}

pub(crate) const EMPTY: &str = "Antigravity printed nothing for its usage. Run agy in a terminal to check that it is signed in.";
pub(crate) const UNREADABLE: &str = "Antigravity answered, but not with an allowance Highwater can read. Run agy in a terminal to check that it is signed in.";

pub fn parse(text: &str, at: i64) -> Result<Reading, String> {
    if text.trim().is_empty() {
        return Err(EMPTY.into());
    }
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
        .ok_or_else(|| UNREADABLE.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_empty_answer_is_told_from_an_unreadable_one() {
        assert_eq!(parse("", 0).unwrap_err(), EMPTY);
        assert_eq!(parse("  \n\t\n", 0).unwrap_err(), EMPTY);
        assert_eq!(parse("Welcome to Antigravity\nNothing to see", 0).unwrap_err(), UNREADABLE);
    }
}
