//! Where the tokens go: one row of bars per account, on one clock, with a breakdown below.

use super::chart::steps;
use super::widgets::*;
use super::{App, share::Share};
use crate::model::*;
use crate::prices;
use crate::theme::{Theme, fade, mix};
use eframe::egui::{self, Align, Align2, CursorIcon, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
pub enum By {
    Project,
    Model,
    Agent,
}

pub struct State {
    pub hours: i64,
    pub fresh: bool,
    pub by: By,
    pub only: Option<String>,
    /// The stretch dragged over, in seconds.
    pub picked: Option<(i64, i64)>,
    drag: Option<i64>,
}

impl Default for State {
    fn default() -> Self {
        Self { hours: 24, fresh: false, by: By::Project, only: None, picked: None, drag: None }
    }
}

pub fn bars_in(hours: i64) -> usize {
    match hours {
        0..=24 => 48,
        25..=168 => 56,
        _ => 60,
    }
}

pub fn show(ui: &mut Ui, app: &mut App, s: &Snapshot) {
    let th = app.th.clone();
    let k = &th.colors;
    let at = now();
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        let mut h = app.act.hours;
        if choose(ui, &th, &mut h, &[(24, "24 hours"), (168, "7 days"), (720, "30 days")]) {
            app.act.hours = h;
            app.act.picked = None;
        }
        choose(ui, &th, &mut app.act.fresh, &[(false, "Everything"), (true, "New only")]);
        ui.add_space(8.0);
        label(ui, "Re-read history", th.body(13.0), *k.soft);
        swatch(ui, mix(*k.panel, *k.soft, 0.3));
        label(ui, "New input", th.body(13.0), *k.soft);
        swatch(ui, mix(*k.panel, *k.soft, 0.68));
        label(ui, "Output", th.body(13.0), *k.soft);
        swatch(ui, *k.soft);
    });
    ui.add_space(6.0);
    if s.scanning && s.activity.buckets.is_empty() {
        para(ui, "Reading the records on this computer for the first time. This can take a minute.", th.body(15.0), *k.soft);
        return;
    }
    let step = app.act.hours * HOUR / bars_in(app.act.hours) as i64;
    // Bars sit on the clock, so they don't slide with every refresh.
    let to = (at.div_euclid(step) + 1) * step;
    let from = to - step * bars_in(app.act.hours) as i64;
    let shown: Vec<&Account> =
        s.accounts.iter().filter(|a| app.act.only.as_ref().is_none_or(|o| *o == a.cfg.id)).collect();
    charts(ui, app, s, &shown, from, to, at);
    ui.add_space(8.0);
    breakdown(ui, app, s, &shown, from, to, at);
}

fn charts(ui: &mut Ui, app: &mut App, s: &Snapshot, list: &[&Account], from: i64, to: i64, at: i64) {
    let th = app.th.clone();
    let k = &th.colors;
    let w = ui.available_width();
    let n = bars_in(app.act.hours);
    let row = if list.len() == 1 { 190.0 } else { 92.0 };
    let side = 128.0f32.min(w * 0.3);
    let (r, _) = ui.allocate_exact_size(vec2(w, row * list.len() as f32 + 32.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect(r, th.round(), *k.panel, th.edge(), StrokeKind::Inside);
    let plot = Rect::from_min_max(r.min + vec2(side, 8.0), r.max - vec2(14.0, 24.0));
    let x = |t: i64| plot.left() + plot.width() * (t - from) as f32 / (to - from) as f32;
    let when_at = |px: f32| from + ((px - plot.left()) / plot.width() * (to - from) as f32) as i64;

    // The clock along the bottom.
    let days = midnights(from, to);
    if app.act.hours <= 24 {
        let mut t = (from / HOUR + 1) * HOUR;
        while t < to {
            let h = local(t).format("%-H").to_string().parse::<i64>().unwrap_or(0);
            if h % 3 == 0 {
                p.vline(x(t), plot.y_range(), Stroke::new(1.0, fade(*k.line, if h == 0 { 0.7 } else { 0.22 })));
                let words = if h == 0 { local(t).format("%a").to_string() } else { clock(t) };
                text(&p, pos2(x(t), plot.bottom() + 4.0), Align2::CENTER_TOP, words, th.body(12.0), *k.faint);
            }
            t += HOUR;
        }
    } else {
        let every = if app.act.hours <= 168 { 1 } else { 5 };
        for (i, d) in days.iter().enumerate() {
            p.vline(x(*d), plot.y_range(), Stroke::new(1.0, fade(*k.line, 0.22)));
            if i % every == 0 && x(*d) < plot.right() - 20.0 {
                let f = if every == 1 { "%a %-d" } else { "%b %-d" };
                text(&p, pos2(x(*d) + 3.0, plot.bottom() + 4.0), Align2::LEFT_TOP, local(*d).format(f).to_string(), th.body(12.0), *k.faint);
            }
        }
    }

    let resp = ui.interact(plot, ui.scope_id().with("activity"), Sense::click_and_drag());
    let step = (to - from) / n as i64;
    let snap = |t: i64| from + ((t - from) as f64 / step as f64).round() as i64 * step;
    if resp.drag_started() {
        app.act.drag = resp.interact_pointer_pos().map(|q| when_at(q.x));
    }
    if let (Some(a), Some(q)) = (app.act.drag, resp.interact_pointer_pos()) {
        let b = when_at(q.x).clamp(from, to);
        let (lo, hi) = (snap(a.min(b)), snap(a.max(b)));
        app.act.picked = (hi > lo).then_some((lo, hi));
    }
    if resp.drag_stopped() {
        app.act.drag = None;
    }
    if resp.double_clicked() {
        // From here until now.
        app.act.picked = resp.interact_pointer_pos().map(|q| (from + (when_at(q.x) - from) / step * step, to));
    } else if resp.clicked() {
        app.act.picked = None;
    }
    if let Some((a, b)) = app.act.picked {
        let sel = Rect::from_min_max(pos2(x(a), plot.top()), pos2(x(b), plot.bottom()));
        p.rect(sel, 0.0, fade(*k.accent, 0.13), Stroke::new(1.2, *k.accent), StrokeKind::Inside);
    }

    let all: Vec<Vec<Tokens>> =
        list.iter().map(|a| steps(&s.activity, s.activity.id(&a.cfg.id).or(Some(u32::MAX)), from, to, n, app.act.fresh)).collect();
    // One scale for every row, with a square root so a quiet account can still be read.
    let top = all.iter().flatten().map(Tokens::all).max().unwrap_or(1).max(1) as f32;
    let hover = resp.hover_pos().map(|q| ((when_at(q.x) - from) / step).clamp(0, n as i64 - 1) as usize);
    for (i, (a, bars)) in list.iter().zip(&all).enumerate() {
        let lane = Rect::from_min_size(pos2(plot.left(), plot.top() + i as f32 * row), vec2(plot.width(), row));
        let floor = lane.bottom() - 4.0;
        let tall = row - 16.0;
        let ink = th.provider(a.cfg.provider);
        p.hline(plot.x_range(), floor, Stroke::new(1.0, fade(*k.line, 0.6)));
        let w = plot.width() / n as f32;
        for (j, t) in bars.iter().enumerate().filter(|(_, t)| t.all() > 0) {
            let full = tall * (t.all() as f32 / top).sqrt();
            let b = Rect::from_min_max(pos2(plot.left() + j as f32 * w + 1.0, floor - full), pos2(plot.left() + (j + 1) as f32 * w - 1.0, floor));
            let share = |v: u64| full * v as f32 / t.all() as f32;
            let strong = hover == Some(j);
            let tint = |k2: f32| mix(*k.panel, ink, if strong { (k2 + 0.2).min(1.0) } else { k2 });
            p.rect_filled(b, 0.0, tint(0.32));
            let new = b.bottom() - share(t.fresh());
            p.rect_filled(Rect::from_min_max(pos2(b.left(), new), b.max), 0.0, tint(0.7));
            p.rect_filled(Rect::from_min_max(pos2(b.left(), b.bottom() - share(t.output)), b.max), 0.0, tint(1.0));
        }
        // Whose row this is, and its total.
        let (a0, b0) = app.act.picked.unwrap_or((from, to));
        let mut sum = Tokens::default();
        let me = s.activity.id(&a.cfg.id);
        for b in s.activity.between(a0, b0).iter().filter(|b| Some(b.key.account) == me) {
            sum.add(&b.t);
        }
        let left = r.left() + 14.0;
        let mid = lane.center().y - 4.0;
        mark(&p, Rect::from_min_size(pos2(left, mid - 27.0), vec2(19.0, 15.0)), &th, a.cfg.provider);
        text(&p, pos2(left + 27.0, mid - 20.0), Align2::LEFT_CENTER, fit(&p, &a.cfg.name, &th.bold(14.0), side - 44.0), th.bold(14.0), *k.ink);
        text(&p, pos2(left, mid + 2.0), Align2::LEFT_CENTER, count(if app.act.fresh { sum.fresh() } else { sum.all() }), th.figures(21.0), ink);
        let cached = if sum.all() > 0 { sum.cached as f32 / sum.all() as f32 * 100.0 } else { 0.0 };
        let note = if sum.all() == 0 { "nothing here".into() } else if app.act.fresh { "new tokens".into() } else { format!("{cached:.0}% re-read") };
        text(&p, pos2(left, mid + 21.0), Align2::LEFT_CENTER, note, th.body(12.5), *k.soft);
        if let Some(t) = hover.filter(|_| resp.hovered()).map(|j| bars[j]).filter(|t| t.all() > 0) {
            let j = hover.unwrap();
            let words = format!("{}: {} ({} new)", clock(from + j as i64 * step), count(t.all()), count(t.fresh()));
            flag_note(&p, pos2(plot.left() + (j + 1) as f32 * w + 4.0, lane.top() + 2.0), lane, &th, &words);
        }
    }
    resp.on_hover_cursor(CursorIcon::Crosshair);
    let _ = at;
}

pub struct Line {
    pub name: String,
    pub who: Option<Provider>,
    pub t: Tokens,
    pub cost: f64,
    pub unpriced: bool,
}

/// Totals grouped the way the person asked.
pub fn group(s: &Snapshot, list: &[&Account], from: i64, to: i64, by: By) -> Vec<Line> {
    let labels = s.activity.project_labels();
    let who: HashMap<u32, Provider> =
        list.iter().filter_map(|a| Some((s.activity.id(&a.cfg.id)?, a.cfg.provider))).collect();
    let mut map: HashMap<String, Line> = HashMap::new();
    for b in s.activity.between(from, to) {
        let Some(p) = who.get(&b.key.account) else { continue };
        let model = s.activity.name(b.key.model);
        let (name, tag) = match by {
            By::Project => (labels.get(&b.key.project).cloned().unwrap_or_default(), None),
            By::Model => {
                let e = s.activity.name(b.key.effort);
                let m = prices::model_label(model);
                (if e.is_empty() { m } else { format!("{m} · {e}") }, Some(*p))
            }
            By::Agent => (if b.key.sub { "Subagents".into() } else { "Main sessions".into() }, None),
        };
        let line = map.entry(name.clone()).or_insert(Line { name, who: tag, t: Tokens::default(), cost: 0.0, unpriced: false });
        line.t.add(&b.t);
        match prices::cost(model, &b.t) {
            Some(c) => line.cost += c,
            None => line.unpriced = true,
        }
    }
    let mut v: Vec<Line> = map.into_values().collect();
    v.sort_by(|a, b| b.t.all().cmp(&a.t.all()).then(a.name.cmp(&b.name)));
    v
}

pub fn cost_words(l: &Line) -> String {
    match (l.cost > 0.0, l.unpriced) {
        (true, false) => money(l.cost),
        (true, true) => format!("{}+", money(l.cost)),
        _ => "no price".into(),
    }
}

fn breakdown(ui: &mut Ui, app: &mut App, s: &Snapshot, list: &[&Account], from: i64, to: i64, at: i64) {
    let th = app.th.clone();
    let k = &th.colors;
    let (a, b) = app.act.picked.unwrap_or((from, to));
    ui.horizontal_wrapped(|ui| {
        choose(ui, &th, &mut app.act.by, &[(By::Project, "By project"), (By::Model, "By model"), (By::Agent, "By agent")]);
        if s.accounts.len() > 1 {
            let now_all = app.act.only.is_none();
            if chip(ui, &th, "All accounts", now_all) {
                app.act.only = None;
            }
            for acc in &s.accounts {
                let on = app.act.only.as_ref() == Some(&acc.cfg.id);
                if chip(ui, &th, &acc.cfg.name, on) {
                    app.act.only = if on { None } else { Some(acc.cfg.id.clone()) };
                }
            }
        }
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if button(ui, &th, "Share this stretch", false).clicked() {
                app.share = Some(Share::stretch(a, b.min(at), app.act.only.clone()));
            }
        });
    });
    let span = if app.act.picked.is_some() {
        format!("{} to {}", when(a, at), if b >= at { "now".into() } else { when(b, at) })
    } else {
        "Drag across the bars to pick a stretch. Double-click a bar to go from there to now.".into()
    };
    label(ui, span, th.aside(13.5), *k.soft);
    let lines = group(s, list, a, b, app.act.by);
    table(ui, &th, &lines, app.act.fresh, app.cfg.show_cost);
}

pub fn chip(ui: &mut Ui, th: &Theme, s: &str, on: bool) -> bool {
    let c = &th.colors;
    let ink = if on { *c.on_accent } else { *c.ink };
    let b = egui::Button::new(egui::RichText::new(s).font(th.bold(13.0)).color(ink));
    let b = if on { b.fill(*c.accent) } else { b };
    ui.add(b).on_hover_cursor(CursorIcon::PointingHand).clicked()
}

pub fn table(ui: &mut Ui, th: &Theme, lines: &[Line], fresh: bool, cost: bool) {
    let k = &th.colors;
    let w = ui.available_width();
    if lines.is_empty() {
        para(ui, "Nothing recorded on this computer in this stretch.", th.body(14.0), *k.soft);
        return;
    }
    let size = |l: &Line| if fresh { l.t.fresh() } else { l.t.all() };
    let total: u64 = lines.iter().map(size).sum::<u64>().max(1);
    let row = 33.0;
    let (r, _) = ui.allocate_exact_size(vec2(w, row * (lines.len() as f32 + 1.0) + 6.0), Sense::hover());
    let p = ui.painter();
    p.rect(r, th.round(), *k.panel, th.edge(), StrokeKind::Inside);
    let c_cost = r.right() - 16.0;
    let c_tok = if cost { c_cost - 96.0 } else { c_cost };
    let c_share = c_tok - 92.0;
    let left = r.left() + 14.0;
    let name_w = ((c_share - left) * 0.42).max(110.0);
    let bar = left + name_w + 10.0..=(c_share - 58.0).max(left + name_w + 11.0);
    let y = r.top() + row / 2.0 + 2.0;
    let head = th.body(12.5);
    text(p, pos2(c_tok, y), Align2::RIGHT_CENTER, if fresh { "New tokens" } else { "Tokens" }, head.clone(), *k.faint);
    text(p, pos2(c_share, y), Align2::RIGHT_CENTER, "Share", head.clone(), *k.faint);
    if cost {
        text(p, pos2(c_cost, y), Align2::RIGHT_CENTER, "At API rates", head, *k.faint);
    }
    for (i, l) in lines.iter().enumerate() {
        let y = r.top() + row * (i as f32 + 1.5) + 2.0;
        p.hline(left..=c_cost, y - row / 2.0, th.hair());
        let mut x = left;
        if let Some(who) = l.who {
            mark(p, Rect::from_center_size(pos2(x + 9.0, y), vec2(17.0, 13.0)), th, who);
            x += 25.0;
        }
        text(p, pos2(x, y), Align2::LEFT_CENTER, fit(p, &l.name, &th.bold(14.0), name_w - (x - left)), th.bold(14.0), *k.ink);
        let share = size(l) as f32 / total as f32;
        let long = bar.end() - bar.start();
        p.rect_filled(Rect::from_min_size(pos2(*bar.start(), y - 4.0), vec2(long, 8.0)), 0.0, mix(*k.panel, *k.line, 0.16));
        let c = l.who.map_or(*k.accent, |w| th.provider(w));
        p.rect_filled(Rect::from_min_size(pos2(*bar.start(), y - 4.0), vec2(long * share, 8.0)), 0.0, c);
        text(p, pos2(c_share, y), Align2::RIGHT_CENTER, if share < 0.01 { "<1%".into() } else { format!("{:.0}%", share * 100.0) }, th.bold(14.0), *k.ink);
        text(p, pos2(c_tok, y), Align2::RIGHT_CENTER, count(size(l)), th.body(14.0), *k.soft);
        if cost {
            text(p, pos2(c_cost, y), Align2::RIGHT_CENTER, cost_words(l), th.body(14.0), *k.soft);
        }
    }
    if cost && lines.iter().any(|l| l.unpriced) {
        label(ui, "Some models have no public price here, so they are left out of the estimate.", th.aside(13.0), *k.soft);
    }
}
