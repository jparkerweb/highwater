//! Alerts: each one comes once for each thing that happens.

use crate::model::*;
use crate::store::Config;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Sent {
    /// What was already said, and when.
    said: HashMap<String, i64>,
    /// How each account looked last time: (resets_at, left, blocked, credits).
    before: HashMap<String, (i64, f32, bool, usize)>,
    morning: String,
    /// The latest alerts, for the app's own list.
    #[serde(default)]
    pub log: Vec<Notice>,
}

pub fn consider(cfg: &Config, s: &Snapshot, sent: &mut Sent) {
    let at = now();
    for n in decide(cfg, s, sent, at) {
        show(&n.title, &n.body);
        sent.log.insert(0, n);
    }
    sent.log.truncate(30);
    sent.said.retain(|_, t| at - *t < 40 * DAY);
}

pub fn decide(cfg: &Config, s: &Snapshot, sent: &mut Sent, at: i64) -> Vec<Notice> {
    let on = &cfg.alerts;
    let mut out = Vec::new();
    let mut say = |sent: &mut Sent, key: String, title: String, body: String| {
        if sent.said.insert(key, at).is_none() {
            out.push(Notice { at, title, body });
        }
    };
    for a in s.accounts.iter().filter(|a| a.live) {
        let Some(r) = &a.reading else { continue };
        let (id, name, m, left) = (&a.cfg.id, &a.cfg.name, &r.main, r.main.left());
        let noun = m.noun();
        let blocked = left <= 0.5 || a.outage.is_some() || r.session.as_ref().is_some_and(|s| s.left() <= 0.5);
        let before = sent.before.insert(id.clone(), (m.resets_at, left, blocked, r.credits.len()));
        if let Some(o) = a.outage.as_ref().filter(|_| on.outage) {
            let key = format!("{id}:outage:{o}");
            say(sent, key, format!("{name} is having trouble"), o.clone());
        }
        if let Some((resets, was, was_blocked, credits)) = before {
            if on.back && was_blocked && !blocked {
                let body = format!("{left:.0}% of the {noun} left.");
                say(sent, format!("{id}:back:{at}"), format!("{name} is back"), body);
            } else if on.early_reset && m.resets_at > resets + 12 * HOUR && at < resets - 6 * HOUR && left > was + 5.0 {
                let body = format!("{left:.0}% left, and it renews {}.", when(m.resets_at, at));
                say(sent, format!("{id}:early:{}", m.resets_at / DAY), format!("{name}'s {noun} reset early"), body);
            }
            if on.early_reset && r.credits.len() > credits {
                let n = r.credits.len() - credits;
                let first = r.credits.iter().min().map(|t| format!("Use the first {}.", day_word(*t, at)));
                let title = format!("{n} new reset credit{} for {name}", if n == 1 { "" } else { "s" });
                say(sent, format!("{id}:credit:{at}"), title, first.unwrap_or_default());
            }
        }
        if on.drop {
            let hour = a.window_points(at - HOUR, at);
            let top = hour.iter().filter(|p| (p.resets - m.resets_at).abs() < 3 * HOUR).map(|p| p.left).fold(left, f32::max);
            if top - left >= on.drop_points as f32 {
                let title = format!("{name} dropped {:.0} points in an hour", top - left);
                say(sent, format!("{id}:drop:{}", at / (6 * HOUR)), title, format!("{left:.0}% of the {noun} is left."));
            }
        }
        let window = m.resets_at / DAY;
        let f = a.forecast(at);
        if let Some(t) = f.and_then(|f| f.empty_at).filter(|t| on.running_out && m.resets_at - t >= 12 * HOUR) {
            let body = format!(
                "At this pace you'll run out {}, about {} before renewal. {left:.0}% of the {noun} is left.",
                day_word(t, at),
                long_span(m.resets_at - t)
            );
            say(sent, format!("{id}:out:{window}"), format!("{name} may run out before it renews"), body);
        }
        let hour = chrono::Timelike::hour(&local(at));
        let spare = f.map_or(0.0, |f| f.spare);
        if on.to_spare && a.spare_soon(at) && spare >= 30.0 && (9..20).contains(&hour) {
            let body = format!("{left:.0}% of the {noun} is left, and it renews {}.", when(m.resets_at, at));
            say(sent, format!("{id}:spare:{window}"), format!("{name} has room to spare"), body);
        }
    }
    let t = local(at);
    let today = t.format("%F").to_string();
    let hour = chrono::Timelike::hour(&t);
    if on.morning && hour >= on.morning_hour && hour < on.morning_hour + 4 && sent.morning != today && !s.accounts.is_empty() {
        sent.morning = today;
        out.push(Notice { at, title: "This morning".into(), body: morning(s, at) });
    }
    out
}

pub fn morning(s: &Snapshot, at: i64) -> String {
    let line = |a: &Account| {
        let r = a.reading.as_ref()?;
        let mut t = format!("{}: {:.0}% left, renews in {}", a.cfg.name, r.main.left(), short_span(r.main.resets_at - at));
        if let Some(e) = a.forecast(at).and_then(|f| f.empty_at) {
            t += &format!(", may run out {}", day_word(e, at));
        }
        Some(t)
    };
    s.accounts.iter().filter_map(line).collect::<Vec<_>>().join("\n")
}

pub fn show(title: &str, body: &str) {
    let (title, body) = (title.to_owned(), body.to_owned());
    std::thread::spawn(move || {
        let _ = notify_rust::Notification::new().appname("Highwater").summary(&title).body(&body).show();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_alert_comes_once() {
        let at = now();
        let reading = Reading {
            at,
            main: Limit { label: String::new(), used: 70.0, resets_at: at + 4 * DAY, window: WEEK },
            session: None,
            caps: vec![],
            plan: None,
            credits: vec![],
        };
        let cfg = AccountCfg {
            id: "a".into(), provider: Provider::Claude, name: "Claude".into(), short: String::new(),
            home: None, in_tray: true, forgotten_at: None,
        };
        let account = Account {
            cfg, reading: Some(reading), live: true, problem: None, outage: None, history: Default::default(),
        };
        let mut s = Snapshot { accounts: vec![account], ..Default::default() };
        let (c, mut sent) = (Config::default(), Sent::default());
        let first = decide(&c, &s, &mut sent, at);
        assert_eq!(first.len(), 1);
        assert!(first[0].title.contains("may run out"));
        assert!(decide(&c, &s, &mut sent, at + 60).is_empty());
        // Used up, then back.
        s.accounts[0].reading.as_mut().unwrap().main.used = 100.0;
        assert!(decide(&c, &s, &mut sent, at + 120).is_empty());
        s.accounts[0].reading.as_mut().unwrap().main.used = 0.0;
        s.accounts[0].reading.as_mut().unwrap().main.resets_at = at + 7 * DAY;
        let back = decide(&c, &s, &mut sent, at + 180);
        assert_eq!(back.iter().filter(|n| n.title.contains("is back")).count(), 1);
    }
}
