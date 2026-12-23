//! Whether a newer Highwater is out. A plain page load, like the status pages: nothing about you is sent.

use super::{command, find, talk};
use std::time::Duration;

/// Each release carries its own copy of `version.json`, so this only moves once the files are there.
const LATEST: &str = "https://github.com/jparkerweb/highwater/releases/latest/download/version.json";

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// The page to get a version from.
pub fn page(version: &str) -> String {
    format!("https://github.com/jparkerweb/highwater/releases/tag/v{version}")
}

/// The newer version, `Ok(None)` when this is the latest, `Err` when it couldn't be read.
pub fn check() -> Result<Option<String>, ()> {
    let curl = find("curl").ok_or(())?;
    let mut c = command(&curl);
    c.args(["-sfL", "--max-time", "8", LATEST]);
    let text = talk(c, "", Duration::from_secs(10), |_| false).map_err(|_| ())?;
    newer(&text, CURRENT)
}

fn newer(text: &str, current: &str) -> Result<Option<String>, ()> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|_| ())?;
    let (a, b, c) = parts(v["version"].as_str().ok_or(())?).ok_or(())?;
    Ok(((a, b, c) > parts(current).ok_or(())?).then(|| format!("{a}.{b}.{c}")))
}

/// Only plain numbers count, so nothing else in the file can reach the screen or a link.
pub fn parts(s: &str) -> Option<(u32, u32, u32)> {
    let mut n = s.split('.').map(|p| p.parse().ok());
    let found = (n.next()??, n.next()??, n.next()??);
    n.next().is_none().then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        let ask = |v: &str| newer(&format!(r#"{{"version":"{v}"}}"#), "0.9.0");
        assert_eq!(ask("0.10.0"), Ok(Some("0.10.0".into())));
        assert_eq!(ask("0.9.0"), Ok(None));
        assert_eq!(ask("0.8.9"), Ok(None));
        assert_eq!(ask("1.0"), Err(()));
        assert_eq!(ask("1.0.0/../evil"), Err(()));
        assert_eq!(newer("Not Found", "0.9.0"), Err(()));
    }

    #[test]
    fn version_file_matches_the_app() {
        assert_eq!(newer(include_str!("../../version.json"), CURRENT), Ok(None));
        assert!(include_str!("../../version.json").contains(&format!("\"{CURRENT}\"")));
    }
}
