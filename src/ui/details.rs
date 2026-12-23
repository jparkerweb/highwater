//! Allowance and tokens on one chart, from two months down to twenty minutes, with everything
//! behind them underneath.

use super::activity::{chip, cost_words};
use super::chart::{runs, value_at};
use super::now::arrow;
use super::widgets::*;
use super::{App, share::Share};
use crate::model::*;
use crate::prices;
use crate::theme::{fade, mix};
use eframe::egui::{self, Align, Align2, Color32, CursorIcon, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq)]
pub enum Body {
    Table,
    Flow,
}

pub struct State {
    pub account: Option<String>,
    pub len: i64,
    /// Where the view ends, when it isn't following the present.
    pub to: i64,
    pub live: bool,
    /// Start kept still while the end follows the present.
    pub since: Option<i64>,
    pub fresh: bool,
    pub body: Body,
    pub by_model: bool,
    past: Vec<(i64, i64, bool, Option<i64>)>,
    drag: Option<i64>,
    grab: Option<(u8, i64, i64, i64)>,
    open: HashSet<u32>,
    pick: Option<(usize, String)>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            account: None, len: DAY, to: 0, live: true, since: None, fresh: true, body: Body::Table, by_model: false,
            past: vec![], drag: None, grab: None, open: HashSet::new(), pick: None,
        }
    }
}

impl State {
    pub fn with(body: Body) -> Self {
        Self { body, ..Self::default() }
    }
    pub fn view(&self, at: i64) -> (i64, i64) {
        match (self.live, self.since) {
            (true, Some(s)) => (s.min(at - 20 * 60), at),
            (true, None) => (at - self.len, at),
            _ => (self.to - self.len, self.to),
        }
    }
    fn remember(&mut self) {
        self.past.push((self.len, self.to, self.live, self.since));
        self.past.drain(..self.past.len().saturating_sub(30));
    }
    fn go(&mut self, from: i64, to: i64, at: i64) {
        let len = (to - from).clamp(20 * 60, KEEP);
        self.since = None;
        self.live = to >= at - 60;
        self.len = len;
        self.to = if from + len > at { at } else { from + len };
    }
    fn undo(&mut self) -> bool {
        self.past.pop().map(|(l, t, live, s)| (self.len, self.to, self.live, self.since) = (l, t, live, s)).is_some()
    }
}

const RANGES: [(i64, &str); 7] =
    [(1200, "20m"), (HOUR, "1h"), (3 * HOUR, "3h"), (6 * HOUR, "6h"), (DAY, "1d"), (WEEK, "7d"), (30 * DAY, "30d")];

pub fn show(ui: &mut Ui, app: &mut App, s: &Snapshot) {
    let th = app.th.clone();
    let k = &th.colors;
    let at = now();
    if app.detail.account.as_ref().is_some_and(|id| !s.accounts.iter().any(|a| a.cfg.id == *id)) {
        app.detail.account = None;
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if s.accounts.len() > 1 && chip(ui, &th, "All", app.detail.account.is_none()) {
            app.detail.account = None;
        }
        for a in &s.accounts {
            let on = app.detail.account.as_ref() == Some(&a.cfg.id);
            let words = a.left().map_or(a.cfg.name.clone(), |l| format!("{} {l:.0}%", a.cfg.name));
            if chip(ui, &th, &words, on) {
                app.detail.account = Some(a.cfg.id.clone());
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        let d = &mut app.detail;
        let mut len = if d.since.is_some() { 0 } else { d.len };
        if choose(ui, &th, &mut len, &RANGES) {
            d.remember();
            d.len = len;
            d.since = None;
            if d.to == 0 {
                d.to = at;
            }
        }
        let mut live = d.live;
        if choose(ui, &th, &mut live, &[(true, "Live"), (false, "Hold")]) {
            let (from, to) = d.view(at);
            d.live = live;
            d.since = None;
            d.to = to;
            d.len = to - from;
        }
        choose(ui, &th, &mut d.fresh, &[(true, "New only"), (false, "Everything")]);
        if arrow(ui, &th, true, !d.past.is_empty(), "Back to the last view").clicked() {
            d.undo();
        }
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if button(ui, &th, "Copy image", false).clicked() {
                app.share = Some(Share::view());
            }
        });
    });
    if !ui.ctx().egui_wants_keyboard_input() && app.share.is_none() && app.update.is_none() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.detail.undo();
    }
    let list: Vec<&Account> =
        s.accounts.iter().filter(|a| app.detail.account.as_ref().is_none_or(|o| *o == a.cfg.id)).collect();
    if list.is_empty() {
        para(ui, "Connect a tool first: its allowance and activity show here.", th.body(15.0), *k.soft);
        return;
    }
    big_chart(ui, app, s, &list, at);
    strip(ui, app, s, &list, at);
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        let d = &mut app.detail;
        choose(ui, &th, &mut d.body, &[(Body::Table, "Table"), (Body::Flow, "Flow")]);
        if d.body == Body::Table {
            choose(ui, &th, &mut d.by_model, &[(false, "Projects"), (true, "Models")]);
        } else if d.pick.is_some() && button(ui, &th, "Clear filter", false).clicked() {
            d.pick = None;
        }
        let hint = if d.body == Body::Table { "Click a row to open it up." } else { "Click a box to follow only its tokens." };
        label(ui, hint, th.aside(13.0), *k.soft);
    });
    let (from, to) = app.detail.view(at);
    match app.detail.body {
        Body::Table => matrix(ui, app, s, &list, from, to),
        Body::Flow => flow(ui, app, s, &list, from, to),
    }
}

fn bar_step(len: i64) -> i64 {
    [600, 1800, HOUR, 2 * HOUR, 3 * HOUR, 6 * HOUR, 12 * HOUR, DAY].into_iter().find(|s| len / s <= 100).unwrap_or(DAY)
}

fn time_ticks(from: i64, to: i64) -> Vec<(i64, String)> {
    let len = to - from;
    if len > 3 * DAY {
        let days = midnights(from, to);
        let every = (days.len() / 8).max(1);
        return days.into_iter().step_by(every).map(|d| (d, local(d).format(if len > 10 * DAY { "%b %-d" } else { "%a %-d" }).to_string())).collect();
    }
    let step = [300, 600, 1200, 1800, HOUR, 2 * HOUR, 3 * HOUR, 6 * HOUR, 12 * HOUR].into_iter().find(|s| len / s <= 9).unwrap_or(DAY);
    let zero = day_start(from);
    let mut t = zero + ((from - zero) / step + 1) * step;
    let mut out = Vec::new();
    while t < to {
        let midnight = day_start(t) == t;
        out.push((t, if midnight { local(t).format("%a %-d").to_string() } else { clock(t) }));
        t += step;
    }
    out
}

fn big_chart(ui: &mut Ui, app: &mut App, s: &Snapshot, list: &[&Account], at: i64) {
    let th = app.th.clone();
    let k = &th.colors;
    let (from, to) = app.detail.view(at);
    let single = list.len() == 1;
    let (outer, _) = ui.allocate_exact_size(vec2(ui.available_width(), 292.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect(outer, th.round(), *k.panel, th.edge(), StrokeKind::Inside);
    let plot = Rect::from_min_max(outer.min + vec2(58.0, 42.0), outer.max - vec2(54.0, 26.0));
    let x = |t: i64| plot.left() + plot.width() * ((t - from) as f64 / (to - from) as f64) as f32;
    let y = |v: f32| plot.bottom() - plot.height() * v / 100.0;
    let when_at = |px: f32| from + ((px - plot.left()) as f64 / plot.width() as f64 * (to - from) as f64) as i64;
    let clip = p.with_clip_rect(p.clip_rect().intersect(plot.expand2(vec2(1.0, 5.0))));

    // Bars: this computer's tokens, stacked by account.
    let step = bar_step(to - from);
    let first = from.div_euclid(step);
    let n = (to.div_euclid(step) - first + 1) as usize;
    let ids: Vec<Option<u32>> = list.iter().map(|a| s.activity.id(&a.cfg.id)).collect();
    let mut bars = vec![vec![0u64; list.len()]; n];
    for b in s.activity.between(first * step, to) {
        let i = (b.key.slot * SLOT).div_euclid(step) - first;
        if let (Some(j), true) = (ids.iter().position(|x| *x == Some(b.key.account)), i >= 0 && (i as usize) < n) {
            bars[i as usize][j] += if app.detail.fresh { b.t.fresh() } else { b.t.all() };
        }
    }
    let top = bars.iter().map(|b| b.iter().sum::<u64>()).max().unwrap_or(0).max(1) as f64 * 1.08;
    let tick = nice_step(top);
    let mut v = tick;
    while v < top {
        let gy = plot.bottom() - plot.height() * (v / top) as f32;
        text(&p, pos2(plot.left() - 7.0, gy), Align2::RIGHT_CENTER, count(v as u64), th.body(12.0), *k.faint);
        p.hline(plot.left() - 4.0..=plot.left(), gy, Stroke::new(1.0, *k.line));
        v += tick;
    }
    for v in [0.0, 50.0, 100.0] {
        p.hline(plot.x_range(), y(v), Stroke::new(1.0, fade(*k.line, if v == 0.0 { 0.8 } else { 0.28 })));
    }
    for (t, words) in time_ticks(from, to) {
        p.vline(x(t), plot.y_range(), Stroke::new(1.0, fade(*k.line, 0.2)));
        if x(t) < plot.right() - 12.0 {
            text(&p, pos2(x(t), plot.bottom() + 5.0), Align2::CENTER_TOP, words, th.body(12.0), *k.faint);
        }
    }
    let hover = ui.ctx().pointer_hover_pos().filter(|q| plot.contains(*q) && ui.clip_rect().contains(*q));
    let over = hover.map(|q| when_at(q.x));
    for (i, stack) in bars.iter().enumerate() {
        let t = (first + i as i64) * step;
        let (a, b) = (x(t) + 1.0, (x(t + step) - 1.0).max(x(t) + 2.0));
        let lit = over.is_some_and(|o| (t..t + step).contains(&o));
        let mut floor = plot.bottom();
        for (j, v) in stack.iter().enumerate().filter(|(_, v)| **v > 0) {
            let tall = plot.height() * (*v as f64 / top) as f32;
            let c = th.provider(list[j].cfg.provider);
            clip.rect_filled(Rect::from_min_max(pos2(a, floor - tall), pos2(b, floor)), 0.0, mix(*k.panel, c, if lit { 0.8 } else { 0.5 }));
            floor -= tall;
        }
    }

    // Lines: each whole account.
    let mut ends: Vec<(f32, f32, Color32)> = Vec::new();
    for a in list {
        let live = a.live;
        let color = if !live { *k.stale } else if single { th.pace(a.pace(at)) } else { th.provider(a.cfg.provider) };
        let mut pts = a.window_points(from - 2 * DAY, to);
        if let (Some(l), true) = (pts.last().copied(), live && to >= at - 60) {
            pts.push(Point { at, ..l });
        }
        let current = a.reading.as_ref().map(|r| r.main.resets_at);
        let mut last: Option<Pos2> = None;
        for run in runs(&pts) {
            let old = current.is_some_and(|c| (run[0].resets - c).abs() > 6 * HOUR);
            let c = if old { fade(color, 0.5) } else { color };
            let line: Vec<Pos2> = run.iter().map(|q| pos2(x(q.at), y(q.left))).collect();
            if let Some(l) = last {
                clip.extend(Shape::dotted_line(&[l, line[0]], fade(c, 0.6), 4.0, 0.8));
            }
            last = line.last().copied();
            clip.add(Shape::line(line.clone(), Stroke::new(4.5, fade(*k.panel, 0.75))));
            clip.add(Shape::line(line, Stroke::new(2.2, c)));
        }
        if let Some(l) = last.filter(|_| to >= at - 60) {
            ends.push((l.y, a.left().unwrap_or(0.0), color));
            clip.circle(l, 4.0, color, Stroke::new(1.5, *k.panel));
        }
        if single && app.cfg.show_session {
            let sp: Vec<Point> = a.history.session.iter().filter(|q| q.at > from - 5 * HOUR && q.at <= to).copied().collect();
            for run in runs(&sp) {
                let line: Vec<Pos2> = run.iter().map(|q| pos2(x(q.at), y(q.left))).collect();
                clip.add(Shape::line(line, Stroke::new(1.3, fade(*k.session, 0.65))));
            }
            if let Some(q) = a.reading.as_ref().and_then(|r| r.session.as_ref()).filter(|q| live && q.resets_at > at && to >= at - 60) {
                let c = pos2(x(at), y(q.left()));
                clip.circle(c, 4.0, *k.panel, Stroke::new(2.0, *k.session));
                ends.push((c.y, q.left(), *k.session));
            }
        }
    }
    // Percentages at the edge, pushed apart so they never overlap.
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut floor = plot.top() - 14.0;
    for (ey, v, c) in ends {
        let at_y = ey.max(floor + 14.0);
        floor = at_y;
        text(&p, pos2(plot.right() + 8.0, at_y), Align2::LEFT_CENTER, format!("{v:.0}%"), th.bold(13.0), c);
    }

    // The readout: both numbers at one moment, each with its own colour.
    let t = over.unwrap_or(to).min(at);
    let head = if over.is_some() { when(t, at) } else { span_words(app, from, to, at) };
    let hy = outer.top() + 22.0;
    let mut hx = text(&p, pos2(outer.left() + 14.0, hy), Align2::LEFT_CENTER, head, th.bold(14.0), *k.ink).right() + 18.0;
    for a in list {
        let pts = a.window_points(t - 9 * DAY, t);
        let Some(v) = value_at(&pts, t) else { continue };
        let c = if single { th.pace(a.pace(at)) } else { th.provider(a.cfg.provider) };
        p.hline(hx..=hx + 14.0, hy, Stroke::new(2.4, c));
        let words = if single { format!("{v:.0}% left, whole account") } else { format!("{} {v:.0}%", a.cfg.name) };
        hx = text(&p, pos2(hx + 19.0, hy), Align2::LEFT_CENTER, words, th.body(13.0), *k.soft).right() + 14.0;
    }
    let sum: u64 = match over {
        Some(o) => bars.get((o.div_euclid(step) - first) as usize).map_or(0, |b| b.iter().sum()),
        None => bars.iter().flatten().sum(),
    };
    p.rect_filled(Rect::from_center_size(pos2(hx + 5.0, hy), vec2(9.0, 11.0)), 0.0, mix(*k.panel, *k.ink, 0.45));
    let kind = if app.detail.fresh { "new" } else { "tokens" };
    text(&p, pos2(hx + 15.0, hy), Align2::LEFT_CENTER, format!("{} {kind} on this computer", count(sum)), th.body(13.0), *k.soft);
    if let Some(q) = hover {
        clip.vline(q.x, plot.y_range(), Stroke::new(1.0, *k.ink));
    }

    // Drag to zoom, scroll to slide, pinch or Ctrl+scroll to zoom.
    let resp = ui.interact(plot, ui.scope_id().with("details chart"), Sense::click_and_drag());
    let d = &mut app.detail;
    if resp.drag_started() {
        d.drag = resp.interact_pointer_pos().map(|q| when_at(q.x));
    }
    if let (Some(a), Some(q)) = (d.drag, resp.interact_pointer_pos()) {
        let b = when_at(q.x);
        let sel = Rect::from_x_y_ranges(x(a.min(b)).max(plot.left())..=x(a.max(b)).min(plot.right()), plot.y_range());
        p.rect(sel, 0.0, fade(*k.accent, 0.13), Stroke::new(1.2, *k.accent), StrokeKind::Inside);
        if resp.drag_stopped() {
            d.drag = None;
            if sel.width() > 6.0 {
                d.remember();
                let past_edge = q.x > plot.right() + 2.0 && to >= at - 60;
                d.go(a.min(b).max(from), a.max(b).min(to), at);
                if past_edge {
                    d.since = Some(a.min(b));
                }
            }
        }
    }
    if resp.double_clicked() && !d.undo() {
        d.go(at - (d.len * 3).min(KEEP), at, at);
    }
    if let Some(o) = over {
        let (zoom, scroll) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta()));
        if (zoom - 1.0).abs() > 0.001 {
            let len = ((to - from) as f64 / zoom as f64) as i64;
            let len = len.clamp(20 * 60, KEEP);
            let a = o - ((o - from) as f64 / (to - from) as f64 * len as f64) as i64;
            d.go(a, a + len, at);
        } else if scroll.x.abs() > 0.5 {
            let move_by = (-scroll.x as f64 / plot.width() as f64 * (to - from) as f64) as i64;
            let end = (to + move_by).clamp(at - KEEP + (to - from), at);
            d.go(end - (to - from), end, at);
        }
    }
    resp.on_hover_cursor(CursorIcon::Crosshair);
}

fn span_words(app: &App, from: i64, to: i64, at: i64) -> String {
    let d = &app.detail;
    match (d.live, d.since) {
        (true, Some(s)) => format!("Since {}, live", when(s, at)),
        (true, None) => format!("Last {}", long_span(to - from)),
        _ => format!("{} to {}", when(from, at), when(to, at)),
    }
}

/// Everything that is kept, with a box around what the chart shows.
fn strip(ui: &mut Ui, app: &mut App, s: &Snapshot, list: &[&Account], at: i64) {
    let th = app.th.clone();
    let k = &th.colors;
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect(r, th.round(), *k.panel, th.edge(), StrokeKind::Inside);
    let plot = Rect::from_min_max(r.min + vec2(14.0, 7.0), r.max - vec2(14.0, 20.0));
    let begin = at - KEEP;
    let x = |t: i64| plot.left() + plot.width() * ((t - begin) as f64 / KEEP as f64) as f32;
    let ids: Vec<Option<u32>> = list.iter().map(|a| s.activity.id(&a.cfg.id)).collect();
    let mut days = [0u64; 126];
    for b in s.activity.between(begin, at) {
        if ids.contains(&Some(b.key.account)) {
            let i = ((b.key.slot * SLOT - begin) / (12 * HOUR)).clamp(0, 125) as usize;
            days[i] += b.t.fresh();
        }
    }
    let top = days.iter().copied().max().unwrap_or(1).max(1) as f32;
    let w = plot.width() / days.len() as f32;
    for (i, v) in days.iter().enumerate().filter(|(_, v)| **v > 0) {
        let tall = plot.height() * (*v as f32 / top).sqrt();
        p.rect_filled(Rect::from_min_size(pos2(plot.left() + i as f32 * w, plot.bottom() - tall), vec2((w - 1.0).max(1.0), tall)), 0.0, mix(*k.panel, *k.bars, 0.55));
    }
    for a in list {
        for run in runs(&a.history.points) {
            let line = run.iter().filter(|q| q.at >= begin).map(|q| pos2(x(q.at), plot.bottom() - plot.height() * q.left / 100.0)).collect();
            p.add(Shape::line(line, Stroke::new(1.2, fade(th.provider(a.cfg.provider), 0.85))));
        }
    }
    for (i, d) in midnights(begin, at).iter().enumerate() {
        if i % 9 == 4 {
            text(&p, pos2(x(*d), plot.bottom() + 3.0), Align2::CENTER_TOP, local(*d).format("%b %-d").to_string(), th.body(12.0), *k.faint);
        }
    }
    let (from, to) = app.detail.view(at);
    let mut b = Rect::from_min_max(pos2(x(from), r.top() + 3.0), pos2(x(to), plot.bottom() + 2.0));
    if b.width() < 8.0 {
        b = Rect::from_center_size(b.center(), vec2(8.0, b.height()));
    }
    let resp = ui.interact(r, ui.scope_id().with("strip"), Sense::click_and_drag());
    let t_at = |px: f32| begin + ((px - plot.left()) as f64 / plot.width() as f64 * KEEP as f64) as i64;
    let d = &mut app.detail;
    let zone = |q: Pos2| if (q.x - b.left()).abs() < 5.0 && b.width() > 14.0 { 1 } else if (q.x - b.right()).abs() < 5.0 && b.width() > 14.0 { 2 } else { 0 };
    if resp.drag_started() || resp.clicked() {
        if let Some(q) = resp.interact_pointer_pos() {
            d.remember();
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(q);
            if !b.expand(5.0).contains(origin) {
                let mid = t_at(origin.x);
                let half = (to - from) / 2;
                let end = (mid + half).clamp(begin + 2 * half, at);
                d.go(end - 2 * half, end, at);
            }
            let (f, t) = d.view(at);
            d.grab = Some((zone(origin), t_at(origin.x), f, t));
        }
    }
    if let (Some((kind, start, f, t)), Some(q)) = (d.grab, resp.interact_pointer_pos().filter(|_| resp.dragged())) {
        let moved = t_at(q.x) - start;
        match kind {
            1 => d.go((f + moved).clamp(begin, t - 1200), t, at),
            2 => d.go(f, (t + moved).clamp(f + 1200, at), at),
            _ => {
                let end = (t + moved).clamp(begin + (t - f), at);
                d.go(end - (t - f), end, at);
            }
        }
    }
    if resp.drag_stopped() || resp.clicked() {
        d.grab = None;
    }
    p.rect(b, th.round_small(), fade(*k.accent, 0.12), Stroke::new(1.8, *k.accent), StrokeKind::Inside);
    let cursor = match ui.ctx().pointer_hover_pos() {
        Some(q) if zone(q) > 0 => CursorIcon::ResizeHorizontal,
        _ => CursorIcon::Grab,
    };
    resp.on_hover_cursor(cursor);
}

#[derive(Default, Clone)]
struct Sum {
    t: Tokens,
    sub: Tokens,
    cost: f64,
    unpriced: bool,
    bars: Vec<u64>,
    models: HashMap<(u32, u32), Tokens>,
}

fn matrix(ui: &mut Ui, app: &mut App, s: &Snapshot, list: &[&Account], from: i64, to: i64) {
    let th = app.th.clone();
    let k = &th.colors;
    let fresh = app.detail.fresh;
    let by_model = app.detail.by_model;
    let act = &s.activity;
    let ids: HashSet<u32> = list.iter().filter_map(|a| act.id(&a.cfg.id)).collect();
    let labels = act.project_labels();
    const N: usize = 24;
    let mut rows: HashMap<u32, Sum> = HashMap::new();
    for b in act.between(from, to).iter().filter(|b| ids.contains(&b.key.account)) {
        let r = rows.entry(if by_model { b.key.model } else { b.key.project }).or_insert_with(|| Sum { bars: vec![0; N], ..Default::default() });
        r.t.add(&b.t);
        if b.key.sub {
            r.sub.add(&b.t);
        }
        match prices::cost(act.name(b.key.model), &b.t) {
            Some(c) => r.cost += c,
            None => r.unpriced = true,
        }
        let i = ((b.key.slot * SLOT + SLOT / 2 - from) as f64 / (to - from) as f64 * N as f64).clamp(0.0, N as f64 - 1.0) as usize;
        r.bars[i] += if fresh { b.t.fresh() } else { b.t.all() };
        let inner = if by_model { (b.key.project, 0) } else { (b.key.model, b.key.effort) };
        r.models.entry(inner).or_default().add(&b.t);
    }
    let size = |t: &Tokens| if fresh { t.fresh() } else { t.all() };
    let mut rows: Vec<(u32, Sum)> = rows.into_iter().collect();
    rows.sort_by(|a, b| size(&b.1.t).cmp(&size(&a.1.t)).then(a.0.cmp(&b.0)));
    if rows.is_empty() {
        para(ui, "No activity recorded on this computer in this stretch.", th.body(14.0), *k.soft);
        return;
    }
    let total: u64 = rows.iter().map(|r| size(&r.1.t)).sum::<u64>().max(1);
    let peak = rows.iter().flat_map(|r| r.1.bars.iter()).copied().max().unwrap_or(1).max(1) as f32;
    let w = ui.available_width();
    let name_of = |i: u32| if by_model { prices::model_label(act.name(i)) } else { labels.get(&i).cloned().unwrap_or_default() };
    let row_h = 46.0;
    let inner_h = 25.0;
    let tall: f32 = 30.0 + rows.iter().map(|(i, r)| row_h + if app.detail.open.contains(i) { r.models.len() as f32 * inner_h + 10.0 } else { 0.0 }).sum::<f32>();
    let (r, _) = ui.allocate_exact_size(vec2(w, tall), Sense::hover());
    let p = ui.painter().clone();
    p.rect(r, th.round(), *k.panel, th.edge(), StrokeKind::Inside);

    // Columns give way from the right as the window narrows.
    let left = r.left() + 14.0;
    let right = r.right() - 16.0;
    let c_cost = right;
    let c_tok = if app.cfg.show_cost { right - 84.0 } else { right };
    let c_share = c_tok - 76.0;
    let name_w = (w * 0.24).clamp(130.0, 260.0);
    let mut free = c_share - 56.0 - (left + name_w + 16.0);
    let c_bars = left + name_w + 16.0;
    let bars_w = free.clamp(0.0, 210.0);
    free -= bars_w + 18.0;
    let show_top = free > 150.0;
    let top_w = if show_top { (free * 0.6).min(230.0) } else { 0.0 };
    let c_top = c_bars + bars_w + 18.0;
    let show_sub = free - top_w > 110.0;
    let c_sub = c_top + top_w + 18.0;
    let head = th.body(12.5);
    let hy = r.top() + 16.0;
    text(&p, pos2(left + 18.0, hy), Align2::LEFT_CENTER, if by_model { "Model" } else { "Project" }, head.clone(), *k.faint);
    if bars_w > 60.0 {
        text(&p, pos2(c_bars, hy), Align2::LEFT_CENTER, "Activity", head.clone(), *k.faint);
    }
    if show_top {
        text(&p, pos2(c_top, hy), Align2::LEFT_CENTER, if by_model { "Top project" } else { "Top model" }, head.clone(), *k.faint);
    }
    if show_sub {
        text(&p, pos2(c_sub, hy), Align2::LEFT_CENTER, "Main / subagents", head.clone(), *k.faint);
    }
    text(&p, pos2(c_share, hy), Align2::RIGHT_CENTER, "Share", head.clone(), *k.faint);
    text(&p, pos2(c_tok, hy), Align2::RIGHT_CENTER, if fresh { "New" } else { "Tokens" }, head.clone(), *k.faint);
    if app.cfg.show_cost {
        text(&p, pos2(c_cost, hy), Align2::RIGHT_CENTER, "API rates", head, *k.faint);
    }

    let mut y = r.top() + 30.0;
    for (i, sum) in &rows {
        let row = Rect::from_min_size(pos2(r.left(), y), vec2(w, row_h));
        let resp = ui.interact(row, ui.scope_id().with(("matrix", i)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name_of(*i)));
        if resp.clicked() && !app.detail.open.remove(i) {
            app.detail.open.insert(*i);
        }
        let open = app.detail.open.contains(i);
        if resp.hovered() || resp.has_focus() {
            p.rect_filled(row.shrink2(vec2(th.shape.border.max(1.0), 1.0)), 0.0, mix(*k.panel, *k.accent, 0.07));
        }
        resp.on_hover_cursor(CursorIcon::PointingHand);
        p.hline(left..=right, y, th.hair());
        let mid = row.center().y;
        let q = pos2(left + 4.0, mid);
        let tri = if open { [vec2(-4.0, -2.0), vec2(0.0, 2.5), vec2(4.0, -2.0)] } else { [vec2(-2.0, -4.0), vec2(2.5, 0.0), vec2(-2.0, 4.0)] };
        p.add(Shape::line(tri.iter().map(|d| q + *d).collect(), Stroke::new(1.6, *k.soft)));
        let share = size(&sum.t) as f32 / total as f32;
        text(&p, pos2(left + 18.0, mid - 6.0), Align2::LEFT_CENTER, fit(&p, &name_of(*i), &th.bold(14.0), name_w - 18.0), th.bold(14.0), *k.ink);
        let line = Rect::from_min_size(pos2(left + 18.0, mid + 8.0), vec2(name_w - 24.0, 4.0));
        p.rect_filled(line, 0.0, mix(*k.panel, *k.line, 0.2));
        p.rect_filled(Rect::from_min_size(line.min, vec2(line.width() * share, 4.0)), 0.0, *k.accent);
        if bars_w > 60.0 {
            let bw = bars_w / N as f32;
            for (j, v) in sum.bars.iter().enumerate().filter(|(_, v)| **v > 0) {
                let h = 27.0 * (*v as f32 / peak).sqrt().max(0.05);
                p.rect_filled(Rect::from_min_size(pos2(c_bars + j as f32 * bw, mid + 13.0 - h), vec2((bw - 1.5).max(1.0), h)), 0.0, mix(*k.panel, *k.ink, 0.5));
            }
            p.hline(c_bars..=c_bars + bars_w, mid + 13.0, Stroke::new(1.0, fade(*k.line, 0.6)));
        }
        let mut inner: Vec<(&(u32, u32), &Tokens)> = sum.models.iter().collect();
        inner.sort_by(|a, b| size(b.1).cmp(&size(a.1)).then(a.0.cmp(b.0)));
        let inner_name = |key: &(u32, u32)| {
            if by_model {
                return labels.get(&key.0).cloned().unwrap_or_default();
            }
            let (m, e) = (prices::model_label(act.name(key.0)), act.name(key.1));
            if e.is_empty() { m } else { format!("{m}, {e} effort") }
        };
        let part = |t: &Tokens| size(t) as f32 / size(&sum.t).max(1) as f32;
        if let (true, Some((key, t))) = (show_top, inner.first()) {
            text(&p, pos2(c_top, mid - 6.0), Align2::LEFT_CENTER, fit(&p, &inner_name(key), &th.body(13.5), top_w - 40.0), th.body(13.5), *k.ink);
            text(&p, pos2(c_top + top_w, mid - 6.0), Align2::RIGHT_CENTER, format!("{:.0}%", part(t) * 100.0), th.body(13.0), *k.soft);
            split(&p, Rect::from_min_size(pos2(c_top, mid + 7.0), vec2(top_w, 5.0)), part(t), *k.soft, mix(*k.panel, *k.line, 0.3));
        }
        if show_sub {
            let main = 1.0 - size(&sum.sub) as f32 / size(&sum.t).max(1) as f32;
            text(&p, pos2(c_sub, mid - 6.0), Align2::LEFT_CENTER, format!("{:.0} / {:.0}", main * 100.0, 100.0 - main * 100.0), th.body(13.5), *k.soft);
            split(&p, Rect::from_min_size(pos2(c_sub, mid + 7.0), vec2(92.0, 5.0)), main, *k.soft, mix(*k.panel, *k.session, 0.45));
        }
        text(&p, pos2(c_share, mid), Align2::RIGHT_CENTER, if share < 0.01 { "<1%".into() } else { format!("{:.0}%", share * 100.0) }, th.bold(14.5), *k.ink);
        text(&p, pos2(c_tok, mid), Align2::RIGHT_CENTER, count(size(&sum.t)), th.body(14.0), *k.soft);
        if app.cfg.show_cost {
            let l = super::activity::Line { name: String::new(), who: None, t: sum.t, cost: sum.cost, unpriced: sum.unpriced };
            text(&p, pos2(c_cost, mid), Align2::RIGHT_CENTER, cost_words(&l), th.body(14.0), *k.soft);
        }
        y += row_h;
        if open {
            p.rect_filled(Rect::from_min_size(pos2(r.left() + 1.5, y), vec2(w - 3.0, inner.len() as f32 * inner_h + 10.0)), 0.0, mix(*k.panel, *k.ground, 0.4));
            y += 5.0;
            for (key, t) in inner {
                let mid = y + inner_h / 2.0;
                text(&p, pos2(left + 30.0, mid), Align2::LEFT_CENTER, fit(&p, &inner_name(key), &th.body(13.5), name_w - 24.0), th.body(13.5), *k.ink);
                let long = (c_share - 60.0 - c_bars).max(20.0);
                split(&p, Rect::from_min_size(pos2(c_bars, mid - 3.0), vec2(long, 6.0)), part(t), *k.soft, mix(*k.panel, *k.line, 0.25));
                text(&p, pos2(c_share, mid), Align2::RIGHT_CENTER, format!("{:.0}%", part(t) * 100.0), th.body(13.5), *k.soft);
                text(&p, pos2(c_tok, mid), Align2::RIGHT_CENTER, count(size(t)), th.body(13.5), *k.soft);
                y += inner_h;
            }
            y += 5.0;
        }
    }
}

fn split(p: &egui::Painter, r: Rect, share: f32, a: Color32, b: Color32) {
    p.rect_filled(r, 0.0, b);
    p.rect_filled(Rect::from_min_size(r.min, vec2(r.width() * share, r.height())), 0.0, a);
}

/// Tokens as ribbons: account, project, model, effort.
fn flow(ui: &mut Ui, app: &mut App, s: &Snapshot, list: &[&Account], from: i64, to: i64) {
    let th = app.th.clone();
    let k = &th.colors;
    let act = &s.activity;
    let labels = act.project_labels();
    let names: HashMap<u32, (&str, Provider)> =
        list.iter().filter_map(|a| Some((act.id(&a.cfg.id)?, (a.cfg.name.as_str(), a.cfg.provider)))).collect();
    let mut paths: HashMap<[String; 4], u64> = HashMap::new();
    let mut hue: HashMap<String, Provider> = HashMap::new();
    for b in act.between(from, to) {
        let Some((name, who)) = names.get(&b.key.account) else { continue };
        let effort = act.name(b.key.effort);
        let key = [
            name.to_string(),
            labels.get(&b.key.project).cloned().unwrap_or_default(),
            prices::model_label(act.name(b.key.model)),
            if effort.is_empty() { "not recorded".into() } else { effort.to_owned() },
        ];
        hue.insert(name.to_string(), *who);
        *paths.entry(key).or_default() += if app.detail.fresh { b.t.fresh() } else { b.t.all() };
    }
    // Keep it readable: the biggest seven per column, the rest together.
    for col in 0..4 {
        let mut sums: HashMap<String, u64> = HashMap::new();
        paths.iter().for_each(|(p, v)| *sums.entry(p[col].clone()).or_default() += v);
        let mut order: Vec<(String, u64)> = sums.into_iter().collect();
        order.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let rest: HashSet<String> = order.into_iter().skip(7).map(|x| x.0).collect();
        if rest.len() > 1 {
            let mut next: HashMap<[String; 4], u64> = HashMap::new();
            for (mut p, v) in paths {
                if rest.contains(&p[col]) {
                    p[col] = "Everything else".into();
                }
                *next.entry(p).or_default() += v;
            }
            paths = next;
        }
    }
    let total: u64 = paths.values().sum();
    if total == 0 {
        para(ui, "No activity recorded on this computer in this stretch.", th.body(14.0), *k.soft);
        return;
    }
    let pick = app.detail.pick.clone();
    let on_path = |p: &[String; 4]| pick.as_ref().is_none_or(|(c, n)| p[*c] == *n);
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 380.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect(r, th.round(), *k.panel, th.edge(), StrokeKind::Inside);
    let inner = Rect::from_min_max(r.min + vec2(14.0, 38.0), r.max - vec2(14.0, 14.0));
    let box_w = (inner.width() * 0.17).clamp(92.0, 190.0);
    let gap = (inner.width() - box_w * 4.0) / 3.0;
    let mut nodes: Vec<Vec<(String, u64, Rect)>> = Vec::new();
    for (col, title) in ["Account", "Project", "Model", "Effort"].iter().enumerate() {
        let mut sums: HashMap<&str, u64> = HashMap::new();
        paths.iter().for_each(|(p, v)| *sums.entry(p[col].as_str()).or_default() += v);
        let mut order: Vec<(&str, u64)> = sums.into_iter().collect();
        order.sort_by(|a, b| (a.0 == "Everything else").cmp(&(b.0 == "Everything else")).then(b.1.cmp(&a.1)).then(a.0.cmp(b.0)));
        let x = inner.left() + col as f32 * (box_w + gap);
        text(&p, pos2(x, r.top() + 20.0), Align2::LEFT_CENTER, title, th.body(12.5), *k.faint);
        let least = 22.0;
        let space = inner.height() - 5.0 * (order.len() as f32 - 1.0);
        let extra = (space - least * order.len() as f32).max(0.0);
        let mut y = inner.top();
        let made = order
            .iter()
            .map(|(n, v)| {
                let h = least + extra * *v as f32 / total as f32;
                let b = Rect::from_min_size(pos2(x, y), vec2(box_w, h));
                y += h + 5.0;
                (n.to_string(), *v, b)
            })
            .collect();
        nodes.push(made);
    }
    for col in 0..3 {
        let mut links: HashMap<(usize, usize), (u64, u64, Option<Provider>)> = HashMap::new();
        let at = |c: usize, n: &str| nodes[c].iter().position(|x| x.0 == n).unwrap_or(0);
        for (path, v) in &paths {
            let l = links.entry((at(col, &path[col]), at(col + 1, &path[col + 1]))).or_default();
            l.0 += v;
            if on_path(path) {
                l.1 += v;
            }
            l.2 = if col == 0 { hue.get(&path[0]).copied() } else { None };
        }
        let mut order: Vec<_> = links.into_iter().collect();
        order.sort_by_key(|x| x.0);
        let mut used_a: HashMap<usize, f32> = HashMap::new();
        let mut used_b: HashMap<usize, f32> = HashMap::new();
        for ((a, b), (all, lit, who)) in order {
            let (na, nb) = (&nodes[col][a], &nodes[col + 1][b]);
            let ha = na.2.height() * all as f32 / na.1 as f32;
            let hb = nb.2.height() * all as f32 / nb.1 as f32;
            let (oa, ob) = (used_a.entry(a).or_default(), used_b.entry(b).or_default());
            let (y0, y1) = (na.2.top() + *oa, nb.2.top() + *ob);
            *oa += ha;
            *ob += hb;
            let c = who.map_or(*k.accent, |w| th.provider(w));
            let c = fade(c, if lit > 0 { 0.34 } else { 0.06 });
            let mut m = Mesh::default();
            let n = 18;
            for i in 0..=n {
                let u = i as f32 / n as f32;
                let e = u * u * (3.0 - 2.0 * u);
                let x = na.2.right() + gap * u;
                let y = y0 + (y1 - y0) * e;
                m.colored_vertex(pos2(x, y), c);
                m.colored_vertex(pos2(x, y + ha + (hb - ha) * e), c);
            }
            for i in 0..n as u32 {
                m.add_triangle(i * 2, i * 2 + 1, i * 2 + 2);
                m.add_triangle(i * 2 + 1, i * 2 + 2, i * 2 + 3);
            }
            p.add(m);
        }
    }
    for (col, list) in nodes.iter().enumerate() {
        for (name, all, b) in list {
            let v: u64 = paths.iter().filter(|(p, _)| p[col] == *name && on_path(p)).map(|(_, v)| v).sum();
            let resp = ui.interact(*b, ui.scope_id().with(("flow", col, name)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
            let mine = app.detail.pick.as_ref() == Some(&(col, name.clone()));
            let dim = v == 0;
            let c = if col == 0 { hue.get(name).map_or(*k.accent, |w| th.provider(*w)) } else { *k.accent };
            let fill = mix(*k.panel, c, if dim { 0.03 } else if resp.hovered() { 0.3 } else { 0.17 });
            let edge = if mine { Stroke::new(2.0, *k.ink) } else { Stroke::new(1.0, fade(c, if dim { 0.25 } else { 0.8 })) };
            p.rect(*b, th.round_small(), fill, edge, StrokeKind::Inside);
            let ink = if dim { *k.faint } else { *k.ink };
            let share = if v == 0 { 0.0 } else { v as f32 / total as f32 * 100.0 };
            let pct = if share > 0.0 && share < 1.0 { "<1%".into() } else { format!("{share:.0}%") };
            let py = if b.height() > 40.0 { b.top() + 14.0 } else { b.center().y };
            let pr = text(&p, pos2(b.right() - 7.0, py), Align2::RIGHT_CENTER, pct, th.body(12.5), if dim { *k.faint } else { *k.soft });
            text(&p, pos2(b.left() + 8.0, py), Align2::LEFT_CENTER, fit(&p, name, &th.bold(13.0), pr.left() - b.left() - 13.0), th.bold(13.0), ink);
            if b.height() > 40.0 {
                text(&p, pos2(b.left() + 8.0, py + 16.0), Align2::LEFT_CENTER, count(if v == 0 { *all } else { v }), th.body(12.5), *k.soft);
            }
            if resp.clicked() {
                app.detail.pick = if mine { None } else { Some((col, name.clone())) };
            }
            resp.on_hover_cursor(CursorIcon::PointingHand);
        }
    }
}
