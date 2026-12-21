//! Turns lines such as "Current week: 69% used, resets Dec 23, 4pm" into limits.

use crate::model::*;
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone};

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

/// One line with a percentage: (label, percent used, reset time).
pub fn limit_line(line: &str, at: i64) -> Option<(String, f32, Option<i64>)> {
    let pct = line.find('%')?;
    let from = line[..pct].rfind(|c: char| !(c.is_ascii_digit() || c == '.')).map_or(0, |i| {
        i + line[i..].chars().next().map_or(1, char::len_utf8)
    });
    let value: f32 = line[from..pct].parse().ok()?;
    let after = line[pct..].to_lowercase();
    let used = if after.contains("used") {
        value
    } else if ["left", "remaining", "available"].iter().any(|w| after.contains(w)) {
        100.0 - value
    } else {
        return None;
    };
    let label = line[..from].split(':').next().unwrap_or("").trim().trim_matches(['*', '-', '|', ' ']);
    let resets = ["reset", "refresh", "renew"]
        .iter()
        .find_map(|w| after.find(w))
        .and_then(|i| moment(&after[i..], at));
    Some((label.to_owned(), used.clamp(0.0, 100.0), resets))
}

/// "resets Dec 23, 4pm", "resets 11:10pm", "resets in 2d 4h", "resets Friday at 6 PM".
pub fn moment(text: &str, at: i64) -> Option<i64> {
    let text = text.split('(').next().unwrap_or(text).to_lowercase();
    let words: Vec<&str> = text.split([' ', ',', '\u{a0}']).filter(|w| !w.is_empty()).collect();
    if let Some(i) = words.iter().position(|w| *w == "in") {
        let mut total = 0;
        let mut number: Option<i64> = None;
        for w in &words[i + 1..] {
            let digits = w.bytes().take_while(u8::is_ascii_digit).count();
            let (n, unit) = w.split_at(digits);
            let value = if n.is_empty() { number.take() } else { n.parse().ok() };
            let size = match unit.chars().next() {
                Some('d') => DAY,
                Some('h') => HOUR,
                Some('m') => 60,
                Some('s') => 1,
                _ => {
                    number = value;
                    continue;
                }
            };
            total += value.unwrap_or(0) * size;
        }
        return (total > 0).then_some(at + total);
    }
    let today = local(at).date_naive();
    let (mut month, mut dom, mut year, mut time, mut weekday) = (None, None, None, None, None);
    let mut last_number: Option<u32> = None;
    for w in &words {
        if let Some(i) = MONTHS.iter().position(|m| w.starts_with(m)) {
            month = Some(i as u32 + 1);
        } else if let Some(i) = DAYS.iter().position(|d| w.starts_with(d)) {
            weekday = Some(i as i64);
        } else if *w == "tomorrow" {
            weekday = Some((today.weekday().num_days_from_monday() as i64 + 1) % 7);
        } else if let Some(t) = clock_word(w, last_number) {
            time = Some(t);
            last_number = None;
        } else if let Ok(n) = w.trim_end_matches(|c: char| !c.is_ascii_digit()).parse::<u32>() {
            if n > 1900 {
                year = Some(n as i32);
            } else {
                if month.is_some() && dom.is_none() {
                    dom = Some(n);
                }
                last_number = Some(n);
            }
        }
    }
    let time = match time {
        Some(t) => t,
        None if month.is_some() || weekday.is_some() => NaiveTime::MIN,
        None => return None,
    };
    let stamp = |d: NaiveDate| Local.from_local_datetime(&d.and_time(time)).earliest().map(|t| t.timestamp());
    if let (Some(m), Some(d)) = (month, dom) {
        let y = year.unwrap_or(today.year());
        let t = stamp(NaiveDate::from_ymd_opt(y, m, d)?)?;
        // Late December talking about early January.
        return if year.is_none() && t < at - 2 * DAY { stamp(NaiveDate::from_ymd_opt(y + 1, m, d)?) } else { Some(t) };
    }
    if let Some(w) = weekday {
        let ahead = (w - today.weekday().num_days_from_monday() as i64).rem_euclid(7);
        let t = stamp(today + Duration::days(ahead))?;
        return if t <= at { stamp(today + Duration::days(ahead + 7)) } else { Some(t) };
    }
    let t = stamp(today)?;
    if t <= at { stamp(today + Duration::days(1)) } else { Some(t) }
}

fn clock_word(w: &str, before: Option<u32>) -> Option<NaiveTime> {
    let w = w.trim_end_matches('.');
    let (body, pm) = if let Some(b) = w.strip_suffix("pm") {
        (b, Some(true))
    } else if let Some(b) = w.strip_suffix("am") {
        (b, Some(false))
    } else {
        (w, None)
    };
    let (h, m) = if body.is_empty() {
        (before?, 0)
    } else if let Some((h, m)) = body.split_once(':') {
        (h.parse::<u32>().ok()?, m.get(..2)?.parse::<u32>().ok()?)
    } else {
        pm?;
        (body.parse::<u32>().ok()?, 0)
    };
    let h = match pm {
        Some(true) if h < 12 => h + 12,
        Some(false) if h == 12 => 0,
        _ => h,
    };
    NaiveTime::from_hms_opt(h, m, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> i64 {
        Local
            .from_local_datetime(&chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap())
            .unwrap()
            .timestamp()
    }

    #[test]
    fn reads_the_usage_screen() {
        let at = t("2026-12-20 18:00");
        let (label, used, when) =
            limit_line("Current session: 8% used · 4h 45m of 5h · resets Dec 20, 11:10pm (America/Los_Angeles)", at).unwrap();
        assert_eq!((label.as_str(), used, when), ("Current session", 8.0, Some(t("2026-12-20 23:10"))));
        let (_, used, when) = limit_line("Current week (all models): 69% used · day 5 of 7 · resets Dec 23, 4pm (x)", at).unwrap();
        assert_eq!((used, when), (69.0, Some(t("2026-12-23 16:00"))));
        assert!(limit_line("  83%  Start fresh when you switch tasks", at).is_none());
    }

    #[test]
    fn reads_other_ways_to_say_it() {
        let at = t("2026-12-30 18:00");
        assert_eq!(moment("resets Jan 2, 9am", at), Some(t("2027-01-02 09:00")));
        assert_eq!(moment("resets in 2d 4h", at), Some(at + 2 * DAY + 4 * HOUR));
        assert_eq!(moment("resets in 3 hours 5 minutes", at), Some(at + 3 * HOUR + 300));
        assert_eq!(moment("resets 7:30am", at), Some(t("2026-12-31 07:30")));
        assert_eq!(moment("resets Friday at 6 PM", at), Some(t("2027-01-01 18:00")));
        assert_eq!(limit_line("Weekly limit: 28% left, resets in 5h", at).unwrap().1, 72.0);
    }
}
