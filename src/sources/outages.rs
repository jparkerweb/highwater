//! Public status pages. Nothing about you is sent: these are plain page loads.

use super::{command, find, talk};
use crate::model::Provider;
use std::time::Duration;

fn page(p: Provider) -> Option<(&'static str, &'static str)> {
    match p {
        Provider::Claude => Some(("https://status.claude.com/api/v2/summary.json", "Claude Code")),
        Provider::Codex => Some(("https://status.openai.com/api/v2/summary.json", "Codex")),
        _ => None,
    }
}

/// `Ok(None)` when all is well, `Err` when the page couldn't be read.
pub fn check(p: Provider) -> Result<Option<String>, ()> {
    let Some((url, part)) = page(p) else { return Ok(None) };
    let curl = find("curl").ok_or(())?;
    let mut c = command(&curl);
    c.args(["-sfL", "--max-time", "8", url]);
    let text = talk(c, "", Duration::from_secs(10), |_| false).map_err(|_| ())?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|_| ())?;
    let bad = v["components"].as_array().into_iter().flatten().any(|c| {
        c["name"].as_str().unwrap_or("").contains(part)
            && matches!(c["status"].as_str(), Some("partial_outage" | "major_outage" | "degraded_performance"))
    });
    if !bad {
        return Ok(None);
    }
    let title = v["incidents"][0]["name"].as_str().unwrap_or("Service trouble reported");
    Ok(Some(title.chars().take(90).collect()))
}
