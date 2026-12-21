//! Made-up accounts and activity, for looking around before any tool is connected.
//! Always marked as a sample on screen.

use crate::model::*;
use std::sync::{Arc, Mutex};

/// Small repeatable random numbers.
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % 10_000) as f32 / 10_000.0
    }
}

struct Plan {
    id: &'static str,
    name: &'static str,
    provider: Provider,
    plan: &'static str,
    left: f32,
    renews: i64,
    window: i64,
    session: Option<f32>,
    past: &'static [f32],
    credits: &'static [i64],
}

const PLANS: &[Plan] = &[
    Plan {
        id: "claude", name: "Claude", provider: Provider::Claude, plan: "MAX 5\u{d7}",
        left: 74.0, renews: 31 * HOUR, window: WEEK, session: Some(58.0),
        past: &[41.0, 62.0, 100.0, 55.0, 73.0, 48.0, 66.0, 34.0], credits: &[],
    },
    Plan {
        id: "codex", name: "OpenAI", provider: Provider::Codex, plan: "PRO",
        left: 31.0, renews: 3 * DAY + 7 * HOUR, window: WEEK, session: Some(82.0),
        past: &[58.0, 71.0, 90.0, 100.0, 36.0, 62.0, 100.0, 83.0], credits: &[2 * DAY + 5 * HOUR, 12 * DAY],
    },
    Plan {
        id: "gemini", name: "Gemini", provider: Provider::Gemini, plan: "ULTRA",
        left: 77.0, renews: 5 * DAY + 2 * HOUR, window: WEEK, session: None,
        past: &[30.0, 44.0, 28.0, 51.0, 39.0, 57.0, 46.0, 42.0], credits: &[],
    },
    Plan {
        id: "devin", name: "Devin", provider: Provider::Devin, plan: "TEAM",
        left: 63.0, renews: 17 * DAY, window: 30 * DAY, session: None, past: &[78.0], credits: &[],
    },
];

const PROJECTS: &[(&str, f32)] =
    &[("/work/harbour-map", 0.42), ("/work/ferry-times", 0.27), ("/work/lamp-room", 0.19), ("/work/notes", 0.12)];

static KEEP_ONE: Mutex<Option<(i64, Arc<Activity>)>> = Mutex::new(None);

fn busy(t: i64, dice: &mut Dice) -> f32 {
    use chrono::{Datelike, Timelike};
    let d = local(t);
    let h = d.hour() as f32 + d.minute() as f32 / 60.0;
    let weekend = d.weekday().num_days_from_monday() >= 5;
    let shape = (-((h - 10.5) / 2.0).powi(2)).exp() + 0.9 * (-((h - 15.5) / 2.4).powi(2)).exp()
        + 0.35 * (-((h - 21.0) / 1.2).powi(2)).exp();
    let v = shape * (0.35 + dice.next()) * if weekend { 0.3 } else { 1.0 };
    if v < 0.16 { 0.0 } else { v }
}

fn activity(at: i64) -> Arc<Activity> {
    let slot_now = at.div_euclid(SLOT);
    let mut keep = KEEP_ONE.lock().unwrap();
    if let Some((s, a)) = &*keep {
        if *s == slot_now {
            return a.clone();
        }
    }
    let mut names: Vec<String> = PLANS.iter().map(|p| p.id.to_owned()).collect();
    let mut id = |s: &str| match names.iter().position(|n| n == s) {
        Some(i) => i as u32,
        None => {
            names.push(s.to_owned());
            names.len() as u32 - 1
        }
    };
    let projects: Vec<(u32, f32)> = PROJECTS.iter().map(|(p, w)| (id(p), *w)).collect();
    let models: [&[(&str, &str, f32)]; 4] = [
        &[("claude-opus-5-5", "high", 0.5), ("claude-opus-5-5", "medium", 0.2), ("claude-sonnet-5-5", "medium", 0.3)],
        &[("gpt-5-codex", "high", 0.6), ("gpt-5-codex", "medium", 0.4)],
        &[("gemini-3-pro", "", 1.0)],
        &[("swe-2", "high", 0.8), ("claude-opus-5-5", "medium", 0.2)],
    ];
    let mut buckets = Vec::new();
    for slot in slot_now - KEEP / SLOT + 1..=slot_now {
        for (account, (list, weight)) in models.iter().zip([1.0, 0.62, 0.34, 0.45]).enumerate() {
            let mut dice = Dice((slot as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (account as u64 + 3) * 7919);
            dice.next();
            let mut v = busy(slot * SLOT, &mut dice) * weight;
            if slot > slot_now - 3 {
                // Right now: one flat out, two working, one resting.
                v = [0.55, 0.03, 0.0, 0.006][account];
            }
            if v == 0.0 {
                continue;
            }
            // A stretch of ten minutes usually belongs to one project.
            let mut pick = dice.next();
            let project = projects.iter().find(|(_, w)| { pick -= w; pick <= 0.0 }).unwrap_or(&projects[0]).0;
            for (model, effort, share) in *list {
                let sub = dice.next() < 0.3;
                let total = (v * share * 2_600_000.0) as u64;
                let key = Key { slot, account: account as u32, project, model: id(model), effort: id(effort), sub };
                let t = Tokens {
                    cached: total * 94 / 100,
                    written: total * 4 / 100,
                    input: total / 200,
                    output: total * 3 / 200,
                };
                buckets.push(Bucket { key, t });
            }
        }
    }
    let a = Arc::new(Activity { buckets, names });
    *keep = Some((slot_now, a.clone()));
    a
}

fn curve(p: &Plan, at: i64, salt: u64) -> History {
    let mut h = History::default();
    let resets = at + p.renews;
    let mut draw = |start: i64, end: i64, stop: i64, used: f32, salt: u64| {
        let mut dice = Dice(salt * 104_729 + 17);
        let step = 2 * HOUR;
        let mut weights = Vec::new();
        let mut t = start;
        while t < stop {
            weights.push(busy(t, &mut dice) + 0.02);
            t += step;
        }
        let sum: f32 = weights.iter().sum();
        let mut left = 100.0;
        for (i, w) in weights.iter().enumerate() {
            h.points.push(Point { at: start + i as i64 * step, left, resets: end });
            left -= w / sum * used;
        }
        h.points.push(Point { at: stop - 1, left: left.max(0.0), resets: end });
    };
    for (i, used) in p.past.iter().rev().enumerate() {
        let end = resets - p.window * (i as i64 + 1);
        draw(end - p.window, end, end, *used, salt + i as u64 + 11);
    }
    draw(resets - p.window, resets, at, 100.0 - p.left, salt);
    h.points.sort_by_key(|x| x.at);
    for (i, used) in p.past.iter().rev().enumerate() {
        let end = resets - p.window * (i as i64 + 1);
        h.past.insert(0, PastWindow {
            start: end - p.window,
            end,
            used: *used,
            ran_out: *used >= 99.5,
            reset_early: false,
            hit_session: p.session.is_some() && *used > 60.0,
            at_least: false,
        });
    }
    if let Some(left) = p.session {
        for i in 0..60 {
            let t = at - i * HOUR;
            let ends = at + 2 * HOUR - (i / 5) * 5 * HOUR;
            let into = 1.0 - (ends - t) as f32 / (5 * HOUR) as f32;
            h.session.insert(0, Point { at: t, left: 100.0 - (100.0 - left) * into.clamp(0.0, 1.0) * 1.6, resets: ends });
        }
    }
    h
}

pub fn snapshot(at: i64) -> Snapshot {
    let accounts = PLANS
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let reading = Reading {
                at: at - 70 - 20 * i as i64,
                main: Limit { label: String::new(), used: 100.0 - p.left, resets_at: at + p.renews, window: p.window },
                session: p.session.map(|l| Limit {
                    label: "Session".into(), used: 100.0 - l, resets_at: at + 2 * HOUR, window: 5 * HOUR,
                }),
                caps: vec![],
                plan: Some(p.plan.into()),
                credits: p.credits.iter().map(|c| at + c).collect(),
            };
            let mut history = curve(p, at, i as u64 + 1);
            history.last = Some(reading.clone());
            Account {
                cfg: AccountCfg {
                    id: p.id.into(), provider: p.provider, name: p.name.into(), short: String::new(),
                    home: None, in_tray: true, forgotten_at: None,
                },
                reading: Some(reading),
                live: true,
                problem: None,
                outage: None,
                history: Arc::new(history),
            }
        })
        .collect();
    Snapshot { accounts, activity: activity(at), sample: true, ..Default::default() }
}
