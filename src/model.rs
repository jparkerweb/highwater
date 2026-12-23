//! What Highwater knows: allowances, readings, pace, and the tokens behind them.

use chrono::{Datelike, Local, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

pub const HOUR: i64 = 3600;
pub const DAY: i64 = 86_400;
pub const WEEK: i64 = 7 * DAY;
/// Width of one stored activity bar.
pub const SLOT: i64 = 600;
/// How long activity and allowance curves are kept.
pub const KEEP: i64 = 63 * DAY;

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Claude,
    Codex,
    Gemini,
    Devin,
}

impl Provider {
    pub const ALL: [Provider; 4] = [Self::Claude, Self::Codex, Self::Gemini, Self::Devin];

    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Codex => "OpenAI",
            Self::Gemini => "Gemini",
            Self::Devin => "Devin",
        }
    }
    pub fn tool(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
            Self::Gemini => "Antigravity",
            Self::Devin => "Devin CLI",
        }
    }
    /// What has to be installed for there to be any numbers: people often have only the desktop app.
    pub fn needs(self) -> String {
        let cli = match self {
            Self::Claude => "Claude Code",
            Self::Codex => "the Codex CLI",
            Self::Gemini => "the Antigravity CLI (agy)",
            Self::Devin => "the Devin CLI",
        };
        format!("To measure {} usage, {cli} must be installed and signed in. The desktop app alone isn't enough.", self.name())
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Gemini => "gemini",
            Self::Devin => "devin",
        }
    }
}

/// One allowance: how much is used, and when it comes back.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Limit {
    pub label: String,
    /// 0 to 100.
    pub used: f32,
    pub resets_at: i64,
    /// Length of the window in seconds.
    pub window: i64,
}

impl Limit {
    pub fn left(&self) -> f32 {
        (100.0 - self.used).clamp(0.0, 100.0)
    }
    pub fn start(&self) -> i64 {
        self.resets_at - self.window
    }
    /// "week", "month", "day" or "5-hour window".
    pub fn noun(&self) -> &'static str {
        match self.window {
            w if w <= 6 * HOUR => "session",
            w if w <= 2 * DAY => "day",
            w if w <= 10 * DAY => "week",
            _ => "month",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Reading {
    pub at: i64,
    pub main: Limit,
    pub session: Option<Limit>,
    /// Limits of single models, such as one model's own weekly cap.
    #[serde(default)]
    pub caps: Vec<Limit>,
    pub plan: Option<String>,
    /// When each unused reset credit lapses.
    #[serde(default)]
    pub credits: Vec<i64>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub at: i64,
    pub left: f32,
    pub resets: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PastWindow {
    pub start: i64,
    pub end: i64,
    pub used: f32,
    pub ran_out: bool,
    pub reset_early: bool,
    pub hit_session: bool,
    /// The last reading came well before the end, so the truth can only be higher.
    pub at_least: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct History {
    #[serde(default)]
    pub points: Vec<Point>,
    #[serde(default)]
    pub session: Vec<Point>,
    #[serde(default)]
    pub past: Vec<PastWindow>,
    #[serde(default)]
    pub last: Option<Reading>,
}

/// Two reset times this close belong to the same window.
const SAME_WINDOW: i64 = 3 * HOUR;

impl History {
    pub fn push(&mut self, r: &Reading) {
        let p = Point { at: r.at, left: r.main.left(), resets: r.main.resets_at };
        push_point(&mut self.points, p);
        if let Some(s) = &r.session {
            push_point(&mut self.session, Point { at: r.at, left: s.left(), resets: s.resets_at });
        }
        self.last = Some(r.clone());
        self.settle(r.main.window);
    }

    /// Trim old readings and turn finished windows into summaries.
    pub fn settle(&mut self, window: i64) {
        self.points.sort_by_key(|p| p.at);
        let current = self.points.last().map(|p| p.resets).unwrap_or(0);
        let mut groups: Vec<Vec<Point>> = Vec::new();
        for p in &self.points {
            match groups.last_mut() {
                Some(g) if (g[0].resets - p.resets).abs() <= SAME_WINDOW => g.push(*p),
                _ => groups.push(vec![*p]),
            }
        }
        let starts: Vec<i64> = groups.iter().map(|g| g[0].at).collect();
        for (i, g) in groups.iter().enumerate() {
            let end = g[0].resets;
            if (end - current).abs() <= SAME_WINDOW && end > now() {
                continue;
            }
            let last = *g.last().unwrap();
            // Some allowances only start counting once used: until then the reset time keeps
            // moving ahead, and there was no window to look back on.
            if g.iter().all(|p| p.left >= 99.5) && starts.get(i + 1).is_some_and(|n| *n < end) {
                continue;
            }
            let low = g.iter().map(|p| p.left).fold(100.0, f32::min);
            let next = starts.get(i + 1).copied().unwrap_or(end);
            let early = next < end - 6 * HOUR;
            let real_end = if early { next } else { end };
            let hit = self
                .session
                .iter()
                .any(|s| s.at >= end - window && s.at < real_end && s.left <= 0.5);
            let summary = PastWindow {
                start: end - window,
                end: real_end,
                used: 100.0 - low,
                ran_out: low <= 0.5,
                reset_early: early,
                hit_session: hit,
                at_least: low > 0.5 && real_end - last.at > 12 * HOUR,
            };
            match self.past.iter_mut().find(|w| (w.start - summary.start).abs() <= SAME_WINDOW || (w.end - summary.end).abs() <= SAME_WINDOW) {
                Some(w) => *w = summary,
                None => self.past.push(summary),
            }
        }
        self.past.sort_by_key(|w| w.start);
        // Two that ended together are one window, first seen before its length was known.
        self.past.dedup_by(|b, a| (b.end - a.end).abs() <= SAME_WINDOW);
        let extra = self.past.len().saturating_sub(52);
        self.past.drain(..extra);
        let floor = now() - KEEP;
        self.points.retain(|p| p.at >= floor);
        self.session.retain(|p| p.at >= floor);
    }
}

fn push_point(list: &mut Vec<Point>, p: Point) {
    if let Some(last) = list.last_mut() {
        if p.at <= last.at {
            return;
        }
        // An unchanged reading only needs its first and last moment.
        let n = list.len();
        if n >= 2 {
            let (a, b) = (list[n - 2], list[n - 1]);
            let flat = |x: Point, y: Point| (x.left - y.left).abs() < 0.01 && (x.resets - y.resets).abs() < SAME_WINDOW;
            if flat(a, b) && flat(b, p) && p.at - a.at < 3 * HOUR {
                list[n - 1] = p;
                return;
            }
        }
    }
    list.push(p);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Pace {
    Plenty,
    Steady,
    Tight,
    Critical,
    /// No live reading: never shown in a pace colour.
    Unknown,
}

impl Pace {
    pub fn of(left: f32, resets_at: i64, window: i64, at: i64) -> Pace {
        let time = ((resets_at - at) as f32 / window.max(1) as f32).clamp(0.0, 1.0);
        let have = left / 100.0;
        if left <= 0.5 {
            return Pace::Critical;
        }
        let ratio = have / time.max(0.005);
        if ratio >= 2.0 && left >= 20.0 {
            Pace::Plenty
        } else if ratio >= 0.9 {
            Pace::Steady
        } else if ratio >= 0.5 {
            Pace::Tight
        } else {
            Pace::Critical
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Pace::Plenty => "Plenty available",
            Pace::Steady => "On pace",
            Pace::Tight => "Getting tight",
            Pace::Critical => "Very tight",
            Pace::Unknown => "Last seen",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Forecast {
    /// When the allowance would be empty, if that comes before renewal.
    pub empty_at: Option<i64>,
    /// What would be left at renewal.
    pub spare: f32,
    /// Percent per day.
    pub per_day: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AccountCfg {
    pub id: String,
    pub provider: Provider,
    pub name: String,
    /// Name used where space is short.
    #[serde(default)]
    pub short: String,
    /// A tool folder other than the usual one, for a second account.
    #[serde(default)]
    pub home: Option<PathBuf>,
    #[serde(default = "yes")]
    pub in_tray: bool,
    #[serde(default)]
    pub forgotten_at: Option<i64>,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug)]
pub struct Account {
    pub cfg: AccountCfg,
    pub reading: Option<Reading>,
    pub live: bool,
    /// Why there is no live reading, in plain words.
    pub problem: Option<String>,
    pub outage: Option<String>,
    pub history: Arc<History>,
}

impl Account {
    pub fn left(&self) -> Option<f32> {
        self.reading.as_ref().map(|r| r.main.left())
    }
    pub fn pace(&self, at: i64) -> Pace {
        match &self.reading {
            Some(r) if self.live && r.main.resets_at > at => {
                Pace::of(r.main.left(), r.main.resets_at, r.main.window, at)
            }
            _ => Pace::Unknown,
        }
    }
    /// Blue and renewing within 48 hours: a nudge to use the surplus.
    pub fn spare_soon(&self, at: i64) -> bool {
        self.pace(at) == Pace::Plenty
            && self.reading.as_ref().is_some_and(|r| r.main.resets_at - at < 48 * HOUR)
    }
    pub fn window_points(&self, start: i64, end: i64) -> Vec<Point> {
        let h = &self.history.points;
        let a = h.partition_point(|p| p.at < start);
        let b = h.partition_point(|p| p.at <= end);
        h[a..b].to_vec()
    }
    pub fn forecast(&self, at: i64) -> Option<Forecast> {
        let r = self.reading.as_ref()?;
        if !self.live || r.main.resets_at <= at {
            return None;
        }
        let m = &r.main;
        let elapsed = (at - m.start()).max(1);
        if elapsed < 6 * HOUR {
            return None;
        }
        let average = m.used as f64 / elapsed as f64;
        // Recent use counts for half, the whole window for the other half.
        let since = (at - 2 * DAY).max(m.start());
        let recent = self
            .window_points(since, at)
            .iter()
            .find(|p| (p.resets - m.resets_at).abs() <= SAME_WINDOW)
            .filter(|p| at - p.at > 12 * HOUR)
            .map(|p| ((p.left - m.left()).max(0.0)) as f64 / (at - p.at) as f64);
        let rate = recent.map_or(average, |x| (average + x) / 2.0);
        let left = m.left() as f64;
        let remaining = (m.resets_at - at) as f64;
        let spare = (left - rate * remaining).max(0.0);
        let empty_at = (left > 0.0 && rate * remaining > left).then(|| at + (left / rate) as i64);
        Some(Forecast { empty_at, spare: spare as f32, per_day: (rate * DAY as f64) as f32 })
    }
    /// The tightest single-model limit, when it is tighter than the main one.
    pub fn tight_cap(&self) -> Option<&Limit> {
        let r = self.reading.as_ref()?;
        r.caps
            .iter()
            .filter(|c| c.left() < r.main.left() - 0.5)
            .min_by(|a, b| a.left().total_cmp(&b.left()))
    }
}

/// Tokens in ten minutes, for one mix of account, project, model and effort.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub slot: i64,
    pub account: u32,
    pub project: u32,
    pub model: u32,
    pub effort: u32,
    pub sub: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tokens {
    pub cached: u64,
    pub written: u64,
    pub input: u64,
    pub output: u64,
}

impl Tokens {
    pub fn all(&self) -> u64 {
        self.cached + self.fresh()
    }
    /// Everything that was not re-read history.
    pub fn fresh(&self) -> u64 {
        self.written + self.input + self.output
    }
    pub fn add(&mut self, o: &Tokens) {
        self.cached += o.cached;
        self.written += o.written;
        self.input += o.input;
        self.output += o.output;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Bucket {
    pub key: Key,
    pub t: Tokens,
}

#[derive(Clone, Default, Debug)]
pub struct Activity {
    /// Sorted by slot.
    pub buckets: Vec<Bucket>,
    pub names: Vec<String>,
}

impl Activity {
    pub fn between(&self, from: i64, to: i64) -> &[Bucket] {
        let a = self.buckets.partition_point(|b| (b.key.slot + 1) * SLOT <= from);
        let b = self.buckets.partition_point(|b| b.key.slot * SLOT < to);
        &self.buckets[a..b.max(a)]
    }
    pub fn name(&self, i: u32) -> &str {
        self.names.get(i as usize).map(String::as_str).unwrap_or("")
    }
    pub fn id(&self, name: &str) -> Option<u32> {
        self.names.iter().position(|n| n == name).map(|i| i as u32)
    }
    /// Folder names, with parent folders added where two projects share one.
    pub fn project_labels(&self) -> HashMap<u32, String> {
        let mut ids: Vec<u32> = self.buckets.iter().map(|b| b.key.project).collect();
        ids.sort_unstable();
        ids.dedup();
        let tail = |i: u32, n: usize| {
            let parts: Vec<&str> = self.name(i).split(['/', '\\']).filter(|p| !p.is_empty()).collect();
            parts[parts.len().saturating_sub(n)..].join("/")
        };
        let mut out: HashMap<u32, String> = HashMap::new();
        let mut seen: HashMap<String, u32> = HashMap::new();
        for &i in &ids {
            *seen.entry(tail(i, 1)).or_default() += 1;
        }
        for i in ids {
            let short = tail(i, 1);
            let label = if short.is_empty() {
                "No project".to_owned()
            } else if short.ends_with(':') {
                format!("Drive {short}")
            } else if seen[&short] > 1 {
                tail(i, 2)
            } else {
                short
            };
            out.insert(i, label);
        }
        out
    }
}

#[derive(Clone, Default)]
pub struct Snapshot {
    pub accounts: Vec<Account>,
    pub activity: Arc<Activity>,
    /// First look at the logs still under way.
    pub scanning: bool,
    pub reading: bool,
    pub sample: bool,
    pub notices: Vec<Notice>,
    /// A newer version of Highwater, when one is out.
    pub newer: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Notice {
    pub at: i64,
    pub title: String,
    pub body: String,
}

// ---- words -----------------------------------------------------------------

/// 20h, 4d, 35m.
pub fn short_span(secs: i64) -> String {
    let s = secs.max(0);
    if s >= 2 * DAY {
        format!("{}d", (s as f64 / DAY as f64).round() as i64)
    } else if s >= HOUR {
        format!("{}h", (s as f64 / HOUR as f64).round() as i64)
    } else {
        format!("{}m", (s / 60).max(if s > 0 { 1 } else { 0 }))
    }
}

/// "20 hours", "about 3 days".
pub fn long_span(secs: i64) -> String {
    let s = secs.max(0);
    let plural = |n: i64, w: &str| if n == 1 { format!("1 {w}") } else { format!("{n} {w}s") };
    if s >= 2 * DAY {
        plural((s as f64 / DAY as f64).round() as i64, "day")
    } else if s >= HOUR {
        plural((s as f64 / HOUR as f64).round() as i64, "hour")
    } else {
        plural((s / 60).max(1), "minute")
    }
}

pub fn local(t: i64) -> chrono::DateTime<Local> {
    Local.timestamp_opt(t, 0).single().unwrap_or_else(Local::now)
}

/// "6 AM", "12:30 PM".
pub fn clock(t: i64) -> String {
    let d = local(t);
    if d.minute() == 0 { d.format("%-I %p").to_string() } else { d.format("%-I:%M %p").to_string() }
}

/// "today at 6 AM", "Saturday at 1 PM", "Jan 4 at 1 PM".
pub fn when(t: i64, at: i64) -> String {
    let (d, n) = (local(t), local(at));
    let days = d.date_naive().signed_duration_since(n.date_naive()).num_days();
    let day = match days {
        0 => "today".to_owned(),
        1 => "tomorrow".to_owned(),
        -1 => "yesterday".to_owned(),
        2..=6 => d.format("%A").to_string(),
        _ => d.format("%b %-d").to_string(),
    };
    format!("{day} at {}", clock(t))
}

pub fn day_word(t: i64, at: i64) -> String {
    let w = when(t, at);
    let day = w.split(" at ").next().unwrap_or(&w).to_owned();
    if day == "today" || day == "tomorrow" || day == "yesterday" { day } else { format!("on {day}") }
}

pub fn day_start(t: i64) -> i64 {
    let d = local(t);
    t - d.num_seconds_from_midnight() as i64
}

/// Local midnights strictly inside a span (safe across clock changes).
pub fn midnights(from: i64, to: i64) -> Vec<i64> {
    let mut out = Vec::new();
    let mut day = local(from).date_naive();
    while out.len() < 400 {
        day = match day.succ_opt() {
            Some(d) => d,
            None => break,
        };
        let Some(t) = day.and_hms_opt(0, 0, 0).and_then(|n| Local.from_local_datetime(&n).earliest()) else {
            continue;
        };
        if t.timestamp() >= to {
            break;
        }
        out.push(t.timestamp());
    }
    out
}

pub fn weekday2(t: i64) -> &'static str {
    ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"][local(t).weekday().num_days_from_monday() as usize]
}

/// 189M, 1.48M, 995K.
pub fn count(n: u64) -> String {
    let f = n as f64;
    let fmt = |v: f64, u: &str| {
        if v >= 100.0 {
            format!("{v:.0}{u}")
        } else if v >= 10.0 {
            format!("{v:.1}{u}")
        } else {
            format!("{v:.2}{u}")
        }
    };
    if f >= 1e9 {
        fmt(f / 1e9, "B")
    } else if f >= 1e6 {
        fmt(f / 1e6, "M")
    } else if f >= 1e3 {
        format!("{:.0}K", f / 1e3)
    } else {
        n.to_string()
    }
}

pub fn money(v: f64) -> String {
    if v >= 100.0 { format!("${v:.0}") } else { format!("${v:.2}") }
}

/// The advice line on a card: a title, one sentence, and the forecast.
pub fn advice(a: &Account, at: i64) -> (String, String, Option<String>) {
    let Some(r) = &a.reading else {
        let why = a.problem.clone().unwrap_or_else(|| "Waiting for the first reading.".into());
        return ("No reading yet".into(), why, None);
    };
    let m = &r.main;
    let pace = a.pace(at);
    if pace == Pace::Unknown {
        let why = if m.resets_at <= at {
            format!("It renewed {}. Waiting for a fresh reading.", when(m.resets_at, at))
        } else {
            a.problem.clone().unwrap_or_else(|| format!("Read {}. At most this much is left now.", when(r.at, at)))
        };
        return (pace.title().into(), why, None);
    }
    let left = m.left();
    let text = if left <= 0.5 {
        format!("Used up. It comes back {}.", when(m.resets_at, at))
    } else {
        match pace {
            _ if m.used < 0.5 => format!("Nothing used yet this {}.", m.noun()),
            Pace::Plenty if m.resets_at - at < 48 * HOUR => {
                format!("Use the surplus in the next {}, before it renews.", long_span(m.resets_at - at))
            }
            Pace::Plenty => "More than twice what the clock says you need.".into(),
            Pace::Steady => format!("Roughly level with the {}.", m.noun()),
            Pace::Tight => "Ease off a little to make it to renewal.".into(),
            _ => "You'll likely run short before renewal.".into(),
        }
    };
    let title = if left <= 0.5 { "Run out" } else { pace.title() };
    let outlook = a.forecast(at).filter(|_| left > 0.5).map(|f| match f.empty_at {
        Some(t) if m.resets_at - t < 6 * HOUR => "At this pace it will be close, running out around renewal.".into(),
        Some(t) => format!(
            "At this pace you'll run out {}, about {} before renewal.",
            day_word(t, at),
            long_span(m.resets_at - t)
        ),
        None => format!("At this pace about {:.0}% is spare at renewal.", f.spare),
    });
    (title.into(), text, outlook)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pace_follows_the_clock() {
        let t = 1_800_000_000;
        let at = |left: f32, days: f64| Pace::of(left, t + (days * DAY as f64) as i64, WEEK, t);
        assert_eq!(at(86.0, 1.0), Pace::Plenty);
        assert_eq!(at(59.0, 4.0), Pace::Steady);
        assert_eq!(at(37.0, 3.1), Pace::Tight);
        assert_eq!(at(8.0, 3.0), Pace::Critical);
        // A big ratio on almost nothing left is not "plenty".
        assert_ne!(at(12.0, 0.2), Pace::Plenty);
    }

    #[test]
    fn a_finished_window_becomes_one_summary() {
        let end = now() - DAY;
        let mut h = History::default();
        for i in 0..20 {
            h.points.push(Point { at: end - WEEK + i * 8 * HOUR, left: 100.0 - i as f32 * 3.0, resets: end });
        }
        h.points.push(Point { at: end + HOUR, left: 99.0, resets: end + WEEK });
        h.settle(WEEK);
        h.settle(WEEK);
        assert_eq!(h.past.len(), 1);
        assert_eq!(h.past[0].used, 57.0);
        assert!(!h.past[0].ran_out && !h.past[0].reset_early);
    }

    #[test]
    fn learning_the_real_length_later_adds_no_second_bar() {
        let end = now() - 3 * DAY;
        let mut h = History::default();
        for i in 0..5 {
            h.points.push(Point { at: end - 10 * DAY + i * DAY, left: 90.0 - i as f32, resets: end });
        }
        h.settle(WEEK);
        let twin = PastWindow { start: end - WEEK, ..h.past[0].clone() };
        h.settle(30 * DAY);
        h.past.push(twin);
        h.settle(30 * DAY);
        assert_eq!(h.past.len(), 1);
        assert_eq!(h.past[0].end - h.past[0].start, 30 * DAY);
    }

    #[test]
    fn an_untouched_allowance_leaves_no_past() {
        let mut h = History::default();
        for i in 0..10 {
            let at = now() - (10 - i) * 6 * HOUR;
            h.points.push(Point { at, left: 100.0, resets: at + 30 * DAY });
        }
        h.settle(30 * DAY);
        assert!(h.past.is_empty());
    }

    #[test]
    fn numbers_read_well() {
        assert_eq!(count(189_000_000), "189M");
        assert_eq!(count(1_480_000), "1.48M");
        assert_eq!(count(995_000), "995K");
        assert_eq!(short_span(20 * HOUR), "20h");
        assert_eq!(short_span(4 * DAY), "4d");
    }
}
