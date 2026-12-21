//! The allowance curve. Cards, monitors and past weeks all draw this one.

use super::widgets::*;
use crate::model::*;
use crate::theme::{Theme, fade, mix};
use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

pub struct Curve<'a> {
    pub account: &'a Account,
    pub activity: &'a Activity,
    pub at: i64,
    /// Which window: 0 is now, 1 the one before, and so on. In between while dragging.
    pub back: f32,
    /// Bars share this scale, so a busy account looks busy beside a quiet one.
    pub bar_top: u64,
    pub show_session: bool,
    pub small: bool,
}

/// Tokens in each of `n` equal steps, for one account.
pub fn steps(act: &Activity, account: Option<u32>, from: i64, to: i64, n: usize, fresh: bool) -> Vec<Tokens> {
    let mut out = vec![Tokens::default(); n];
    let step = ((to - from) as f64 / n as f64).max(1.0);
    for b in act.between(from, to) {
        if account.is_some_and(|a| a != b.key.account) {
            continue;
        }
        let mid = b.key.slot * SLOT + SLOT / 2;
        let i = ((mid - from) as f64 / step).floor();
        if i >= 0.0 && (i as usize) < n {
            let mut t = b.t;
            if fresh {
                t.cached = 0;
            }
            out[i as usize].add(&t);
        }
    }
    out
}

pub const CARD_STEPS: usize = 42;

/// The tallest bar over all accounts' current windows.
pub fn shared_top(s: &Snapshot) -> u64 {
    s.accounts
        .iter()
        .filter_map(|a| {
            let r = a.reading.as_ref()?;
            let me = s.activity.id(&a.cfg.id)?;
            let (from, to) = (r.main.start(), r.main.resets_at);
            steps(&s.activity, Some(me), from, to, CARD_STEPS, false).iter().map(Tokens::all).max()
        })
        .max()
        .unwrap_or(0)
        .max(1)
}

/// Where a window begins, `back` windows before the current one. Halfway values slide between two.
fn window_start(a: &Account, m: &Limit, back: f32) -> i64 {
    let past = &a.history.past;
    let start = |n: usize| match n {
        0 => m.start(),
        n if n <= past.len() => past[past.len() - n].start,
        n => m.start() - n as i64 * m.window,
    };
    let (i, k) = (back.max(0.0).floor(), back.max(0.0).fract() as f64);
    let (a, b) = (start(i as usize), start(i as usize + 1));
    a + ((b - a) as f64 * k) as i64
}

/// The value of a curve at a moment, if a reading covers it.
pub fn value_at(points: &[Point], t: i64) -> Option<f32> {
    let i = points.partition_point(|p| p.at <= t);
    let a = points.get(i.checked_sub(1)?)?;
    match points.get(i) {
        Some(b) if (b.resets - a.resets).abs() < 3 * HOUR => {
            let k = (t - a.at) as f32 / (b.at - a.at).max(1) as f32;
            Some(a.left + (b.left - a.left) * k)
        }
        _ => Some(a.left),
    }
}

/// Split readings into runs that belong to one window, with a step up between them.
pub fn runs(points: &[Point]) -> Vec<&[Point]> {
    let mut out = Vec::new();
    let mut from = 0;
    for i in 1..points.len() {
        if (points[i].resets - points[i - 1].resets).abs() > 3 * HOUR {
            out.push(&points[from..i]);
            from = i;
        }
    }
    if from < points.len() {
        out.push(&points[from..]);
    }
    out
}

pub fn curve(ui: &Ui, r: Rect, th: &Theme, c: &Curve) {
    let Some(reading) = &c.account.reading else { return };
    let m = &reading.main;
    let p = ui.painter();
    let k = &th.colors;
    let from = window_start(c.account, m, c.back);
    let to = from + m.window;
    let room = if c.small { 30.0 } else { 40.0 };
    let plot = Rect::from_min_max(r.min + vec2(0.0, 5.0), r.max - vec2(room, 17.0));
    let x = |t: i64| plot.left() + plot.width() * ((t - from) as f64 / (to - from) as f64) as f32;
    let y = |left: f32| plot.bottom() - plot.height() * left / 100.0;
    let clip = p.with_clip_rect(p.clip_rect().intersect(plot.expand2(vec2(1.0, 6.0))));
    let now_here = c.back.abs() < 0.02;
    let pace = c.account.pace(c.at);
    let ink = if now_here { th.pace(pace) } else { th.provider(c.account.cfg.provider) };

    // Days, with today lit.
    let days = midnights(from, to);
    let mut edges = vec![from];
    edges.extend(&days);
    edges.push(to);
    let fit = (plot.width() / if edges.len() > 11 { 54.0 } else { 17.0 }).max(1.0) as usize;
    let sparse = edges.len().div_ceil(fit).max(1);
    let sparse = if edges.len() > 11 { sparse.max(2) } else { sparse };
    for (i, w) in edges.windows(2).enumerate() {
        let (a, b) = (x(w[0]), x(w[1]));
        let is_today = w[0] <= c.at && c.at < w[1];
        if is_today && now_here {
            clip.rect_filled(Rect::from_min_max(pos2(a, plot.top()), pos2(b, plot.bottom())), 0.0, fade(*k.line, 0.16));
        }
        if i > 0 && (sparse == 1 || i % sparse == 0) {
            clip.vline(a, plot.y_range(), Stroke::new(1.0, fade(*k.line, 0.35)));
        }
        let name = if sparse == 1 { weekday2(w[0]).to_owned() } else { local(w[0]).format("%b %-d").to_string() };
        let font = if is_today && now_here { th.bold(12.0) } else { th.body(12.0) };
        let fits = b - a > 17.0 || sparse > 1;
        if (sparse == 1 && fits) || (sparse > 1 && i % sparse == sparse / 2 && i + 1 < edges.len()) {
            let color = if is_today && now_here { *k.ink } else { *k.faint };
            text(p, pos2((a + b) / 2.0, plot.bottom() + 3.0), Align2::CENTER_TOP, name, font, color);
        }
    }
    // This computer's tokens stand behind the line.
    if let Some(me) = c.activity.id(&c.account.cfg.id) {
        let n = CARD_STEPS;
        let bars = steps(c.activity, Some(me), from, to, n, false);
        let w = plot.width() / n as f32;
        for (i, t) in bars.iter().enumerate().filter(|(_, t)| t.all() > 0) {
            // A square root keeps quiet hours visible beside a very busy one.
            let tall = plot.height() * 0.72 * ((t.all() as f32 / c.bar_top as f32).min(1.0)).sqrt();
            let b = Rect::from_min_size(pos2(plot.left() + i as f32 * w + 0.5, plot.bottom() - tall), vec2((w - 1.5).max(1.0), tall));
            clip.rect_filled(b, 0.0, fade(*k.bars, 0.75));
        }
    }

    let points = c.account.window_points(from - 12 * HOUR, to + HOUR);
    for run in runs(&points) {
        let own = (run[0].resets - to).abs() < 6 * HOUR;
        let mut line: Vec<Pos2> = run.iter().map(|q| pos2(x(q.at), y(q.left))).collect();
        if own && run[0].at > from && run[0].at - from < DAY {
            line.insert(0, pos2(x(from), y(100.0)));
        }
        if own && run[0].at - from >= DAY {
            // Before the first reading only the start is known: full.
            clip.extend(Shape::dotted_line(&[pos2(x(from), y(100.0)), line[0]], fade(ink, 0.6), 5.0, 0.9));
        }
        if own && now_here {
            line.push(pos2(x(c.at.min(to)), y(run[run.len() - 1].left)));
        }
        let color = if own { ink } else { fade(ink, 0.35) };
        area(&clip, &line, plot.bottom(), plot.top(), th, color);
        clip.add(Shape::line(line.clone(), Stroke::new(4.0, fade(*k.panel, 0.8))));
        clip.add(Shape::line(line, Stroke::new(2.0, color)));
    }

    // Even pace: straight down from full to empty.
    dashed(&clip, pos2(x(from), y(100.0)), pos2(x(to), y(0.0)), Stroke::new(1.0, fade(*k.soft, 0.8)), 4.0, 4.0);
    // The forecast's height where the words would go; they step aside for it.
    let ahead = c.account.forecast(c.at).map(|f| {
        let (end, low) = f.empty_at.map_or((to, f.spare), |t| (t, 0.0));
        let k = ((from + (to - from) * 8 / 10 - c.at) as f32 / (end - c.at).max(1) as f32).clamp(0.0, 1.0);
        m.left() + (low - m.left()) * k
    });
    let clear = ahead.is_none_or(|v| !(18.0..52.0).contains(&v));
    if !c.small && now_here && clear && c.at < from + (to - from) * 7 / 10 {
        let spot = pos2(x(to) - plot.width() * 0.27, y(27.0) - 2.0);
        text(p, spot, Align2::LEFT_BOTTOM, "even pace", th.aside(12.0), *k.faint);
    }

    if now_here {
        let here = pos2(x(c.at), y(m.left()));
        if let Some(f) = c.account.forecast(c.at) {
            let (end, low) = match f.empty_at {
                Some(t) => (t, 0.0),
                None => (to, f.spare),
            };
            let tip = pos2(x(end), y(low));
            clip.extend(Shape::dotted_line(&[here, tip], ink, 5.0, 1.1));
            if f.empty_at.is_some() {
                warning(p, tip - vec2(0.0, 5.0), 6.0, *k.critical, *k.panel);
            }
        }
        if let Some(s) = reading.session.as_ref().filter(|s| c.show_session && s.resets_at > c.at && c.account.live) {
            let q = pos2(here.x, y(s.left()));
            p.circle(q, 4.0, *k.panel, Stroke::new(2.0, *k.session));
        }
        p.circle(here, 4.0, ink, Stroke::new(1.5, *k.panel));
        let mut at = here.y.clamp(plot.top() + 6.0, plot.bottom() - 6.0);
        let session = reading.session.as_ref().filter(|_| c.show_session && c.account.live);
        if let Some(s) = session {
            let mut sy = y(s.left()).clamp(plot.top() + 6.0, plot.bottom() - 6.0);
            // Two numbers never sit on top of each other.
            if (sy - at).abs() < 14.0 {
                if s.left() > m.left() { sy = at - 14.0 } else { sy = at + 14.0 }
                if sy < plot.top() + 4.0 {
                    sy += 14.0;
                    at += 14.0;
                }
                if sy > plot.bottom() - 2.0 {
                    sy -= 14.0;
                    at -= 14.0;
                }
            }
            text(p, pos2(plot.right() + 6.0, sy), Align2::LEFT_CENTER, format!("{:.0}%", s.left()), th.bold(12.0), *k.session);
        }
        text(p, pos2(plot.right() + 6.0, at), Align2::LEFT_CENTER, format!("{:.0}%", m.left()), th.bold(12.0), ink);
    } else if let Some(end) = value_at(&points, to - 60) {
        text(p, pos2(plot.right() + 6.0, y(end).clamp(plot.top() + 6.0, plot.bottom() - 6.0)), Align2::LEFT_CENTER, format!("{end:.0}%"), th.bold(12.0), ink);
    } else {
        let b = Rect::from_center_size(plot.center(), vec2(width(p, "Not recorded", th.body(13.0)) + 16.0, 22.0));
        p.rect_filled(b, 0.0, *k.panel);
        text(p, b.center(), Align2::CENTER_CENTER, "Not recorded", th.body(13.0), *k.faint);
    }
    p.hline(plot.x_range(), plot.bottom(), Stroke::new(1.0, fade(*k.line, 0.8)));

    // Rest the pointer on it to read any moment.
    if let Some(q) = ui.ctx().pointer_hover_pos().filter(|q| plot.contains(*q) && ui.clip_rect().contains(*q)) {
        let t = from + ((q.x - plot.left()) / plot.width() * (to - from) as f32) as i64;
        if t <= c.at {
            if let Some(v) = value_at(&points, t) {
                clip.vline(q.x, plot.y_range(), Stroke::new(1.0, *k.ink));
                clip.circle_filled(pos2(q.x, y(v)), 3.0, *k.ink);
                let words = format!("{} · {v:.0}% left", when(t, c.at));
                flag_note(p, pos2(q.x + 8.0, plot.top()), r, th, &words);
            }
        }
    }
}

pub fn warning(p: &Painter, c: Pos2, s: f32, ink: Color32, on: Color32) {
    let pts = vec![c + vec2(0.0, -s), c + vec2(s * 1.05, s * 0.8), c + vec2(-s * 1.05, s * 0.8)];
    p.add(Shape::convex_polygon(pts, ink, Stroke::new(1.0, on)));
    p.vline(c.x, c.y - s * 0.4..=c.y + s * 0.25, Stroke::new(1.4, on));
    p.circle_filled(c + vec2(0.0, s * 0.52), 0.8, on);
}

/// A curve with nothing but its shape, for a compact row.
pub fn spark(p: &Painter, r: Rect, th: &Theme, a: &Account, at: i64) {
    let Some(reading) = &a.reading else { return };
    let m = &reading.main;
    let x = |t: i64| r.left() + r.width() * ((t - m.start()) as f32 / m.window as f32);
    let y = |v: f32| r.bottom() - r.height() * v / 100.0;
    let ink = th.pace(a.pace(at));
    p.rect_filled(Rect::from_min_max(pos2(x(at).min(r.right()), r.top()), r.max), 0.0, fade(*th.colors.line, 0.12));
    dashed(p, r.left_top(), r.right_bottom(), Stroke::new(1.0, fade(*th.colors.soft, 0.5)), 3.0, 3.0);
    let pts: Vec<Pos2> = a
        .window_points(m.start(), at)
        .iter()
        .filter(|q| (q.resets - m.resets_at).abs() < 6 * HOUR)
        .map(|q| pos2(x(q.at), y(q.left)))
        .chain([pos2(x(at).min(r.right()), y(m.left()))])
        .collect();
    area(p, &pts, r.bottom(), r.top(), th, ink);
    p.circle_filled(pts[pts.len() - 1], 3.0, ink);
    p.add(Shape::line(pts, Stroke::new(1.8, ink)));
    p.hline(r.x_range(), r.bottom(), Stroke::new(1.0, fade(*th.colors.line, 0.6)));
}

/// Past windows as bars, all on the same scale. Returns the one clicked, counted back from now.
pub fn past_bars(ui: &mut Ui, r: Rect, th: &Theme, a: &Account, picked: Option<usize>) -> Option<usize> {
    let all = &a.history.past;
    let list: Vec<&PastWindow> = all.iter().rev().take(8).rev().collect();
    let n = list.len();
    let slots = 8;
    let gap = 8.0;
    let w = ((r.width() - gap * (slots - 1) as f32) / slots as f32).min(64.0);
    let ink = th.provider(a.cfg.provider);
    let k = &th.colors;
    let base = r.bottom() - 36.0;
    let tall = base - r.top() - 4.0;
    let mut clicked = None;
    ui.painter().hline(r.left()..=r.left() + (w + gap) * slots as f32 - gap, r.top() + 4.0, Stroke::new(1.0, fade(*k.line, 0.4)));
    ui.painter().hline(r.left()..=r.left() + (w + gap) * slots as f32 - gap, base, Stroke::new(1.0, fade(*k.line, 0.8)));
    for (i, past) in list.iter().enumerate() {
        let back = n - i;
        let x = r.left() + (slots - n + i) as f32 * (w + gap);
        let slot = Rect::from_min_max(pos2(x, r.top()), pos2(x + w, r.bottom()));
        let resp = ui.interact(slot, ui.scope_id().with(("past", &a.cfg.id, i)), eframe::egui::Sense::click());
        let on = picked == Some(back);
        let h = tall * past.used / 100.0;
        let bar = Rect::from_min_max(pos2(x, base - h.max(1.0)), pos2(x + w, base));
        let color = if on || resp.hovered() { ink } else { mix(*k.panel, ink, 0.72) };
        let p = ui.painter();
        p.rect_filled(bar, th.round_small(), color);
        if past.at_least {
            let cap = bar.top() - 5.0;
            p.extend(Shape::dotted_line(&[pos2(x, cap), pos2(x + w, cap)], ink, 4.0, 1.0));
        }
        if past.ran_out {
            warning(p, pos2(bar.center().x, bar.top() + 12.0), 6.5, *k.panel, color);
        }
        if on {
            p.rect_stroke(bar.expand(2.0), th.round_small(), Stroke::new(2.0, *k.ink), StrokeKind::Outside);
        }
        let font = if on { th.bold(12.0) } else { th.body(12.0) };
        let day = local(past.end).format("%b %-d").to_string();
        text(p, pos2(bar.center().x, base + 5.0), Align2::CENTER_TOP, day, font.clone(), if on { *k.ink } else { *k.faint });
        text(p, pos2(bar.center().x, base + 19.0), Align2::CENTER_TOP, format!("{:.0}%", past.used), th.bold(12.0), *k.soft);
        if resp.clicked() {
            clicked = Some(back);
        }
        let mut words = format!("To {}: {}{:.0}% used", local(past.end).format("%A %b %-d"), if past.at_least { "at least " } else { "" }, past.used);
        if past.ran_out {
            words += ". Ran out before renewal";
        }
        if past.hit_session {
            words += ". Hit the session limit";
        }
        if past.reset_early {
            words += ". Reset early";
        }
        resp.on_hover_text(words).on_hover_cursor(eframe::egui::CursorIcon::PointingHand);
    }
    clicked
}
