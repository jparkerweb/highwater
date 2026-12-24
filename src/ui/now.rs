//! The first screen: every account, what's left, and when it comes back.

use super::chart::{self, Curve};
use super::scene;
use super::widgets::*;
use super::{App, BAR, LEAST, PAGE, Tab};
use crate::model::*;
use crate::store::Layout;
use crate::theme::{SceneKind, fade, mix};
use eframe::egui::{self, Align, Align2, CursorIcon, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

/// Shown for an account whose first reading hasn't arrived.
pub(super) const WAITING: &str = "Please wait, asking the agent for usage data...";

pub fn show(ui: &mut Ui, app: &mut App, s: &Snapshot) {
    let th = app.th.clone();
    let at = now();
    if s.accounts.is_empty() {
        return welcome(ui, app, s);
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let (head, more) = headline(s, at);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.set_width((ui.available_width() - 270.0).max(200.0));
            para(ui, head, th.bold(21.0), *th.colors.ink);
            para(ui, more, th.body(14.0), *th.colors.soft);
        });
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            let mut l = app.cfg.layout;
            if choose(ui, &th, &mut l, &[(Layout::Automatic, "Auto"), (Layout::Cards, "Cards"), (Layout::Rows, "Rows")]) {
                app.cfg.layout = l;
                app.save();
            }
        });
    });
    ui.add_space(8.0);
    if rows(app.cfg.layout, s.accounts.len(), ui.available_width()) {
        list(ui, app, s, at);
    } else {
        cards(ui, app, s, at);
    }
    ui.add_space(10.0);
    if s.accounts.iter().filter(|a| a.reading.is_some()).count() > 1 {
        comeback(ui, app, s, at);
    }
}

/// The one thing worth knowing first.
fn headline(s: &Snapshot, at: i64) -> (String, String) {
    let live: Vec<&Account> = s.accounts.iter().filter(|a| a.pace(at) != Pace::Unknown).collect();
    if live.is_empty() {
        let wait = if s.reading { "Asking your tools for a fresh reading." } else { "The cards show the last reading of each account." };
        return ("No live readings yet".into(), wait.into());
    }
    let out = live
        .iter()
        .filter_map(|a| Some((a, a.forecast(at)?.empty_at?)))
        .filter(|(a, t)| a.reading.as_ref().is_some_and(|r| r.main.resets_at - t > 6 * HOUR))
        .min_by_key(|(_, t)| *t);
    let empty = live.iter().find(|a| a.left().is_some_and(|l| l <= 0.5));
    let spare = live
        .iter()
        .filter(|a| a.pace(at) == Pace::Plenty)
        .max_by(|a, b| a.left().unwrap_or(0.0).total_cmp(&b.left().unwrap_or(0.0)));
    let head = if let Some(a) = empty {
        format!("{} has run out", a.cfg.name)
    } else if let Some((a, t)) = out {
        format!("{} runs out {} at this pace", a.cfg.name, day_word(t, at))
    } else if live.len() == 1 {
        format!("{} lasts to renewal at this pace", live[0].cfg.name)
    } else {
        "Everything lasts to renewal at this pace".into()
    };
    let more = if let Some(a) = spare {
        format!("{} has plenty to spare: {:.0}% left, renews in {}.", a.cfg.name, a.left().unwrap_or(0.0), short_span(a.reading.as_ref().map_or(0, |r| r.main.resets_at - at)))
    } else {
        let next = live.iter().filter_map(|a| Some((a, a.reading.as_ref()?.main.resets_at))).min_by_key(|(_, t)| *t);
        next.map_or(String::new(), |(a, t)| format!("{} renews first, {}.", a.cfg.name, when(t, at)))
    };
    (head, more)
}

fn welcome(ui: &mut Ui, app: &mut App, s: &Snapshot) {
    let th = app.th.clone();
    ui.add_space(24.0);
    let wide = ui.available_width().min(620.0);
    if th.shape.scene != SceneKind::None {
        let (r, _) = ui.allocate_exact_size(vec2(wide, 190.0), Sense::hover());
        let v = scene::View { left: 0.62, burn: 0.35, at: app.sky(now()), t: app.clock, worked: 0.35 * app.clock, grey: false, seed: 3 };
        scene::paint(ui.painter(), r, &th, &v);
        ui.painter().rect_stroke(r, 0.0, th.edge(), StrokeKind::Inside);
        app.animate(ui.ctx(), true);
        ui.add_space(14.0);
    }
    ui.set_max_width(wide);
    let k = &th.colors;
    if s.reading && app.cfg.accounts.is_empty() {
        para(ui, "Looking for your AI tools", th.bold(24.0), *k.ink);
        return;
    }
    if !app.cfg.accounts.is_empty() && app.cfg.active().next().is_none() {
        para(ui, "Every account is switched off", th.bold(24.0), *k.ink);
        para(ui, "Highwater isn't reading any of your accounts. Switch on the ones you want to watch.", th.body(15.0), *k.soft);
        ui.add_space(8.0);
        if button(ui, &th, "Choose accounts", true).clicked() {
            app.setup = Some(super::setup::Draft::new(true));
        }
        return;
    }
    para(ui, "No AI tools found on this computer yet", th.bold(24.0), *k.ink);
    para(
        ui,
        "Highwater reads the allowance of tools you're already signed in to: Claude Code, Codex, Antigravity (for Gemini) and the Devin CLI. \
         Sign in to any of them, then look again. A desktop app alone, such as Claude Desktop, isn't enough.",
        th.body(15.0),
        *k.soft,
    );
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if button(ui, &th, "Look again", true).clicked() {
            app.find_accounts();
        }
        if button(ui, &th, "Look around with sample data", false).clicked() {
            app.cfg.sample = true;
            app.save();
        }
    });
}

/// Whether the accounts are shown as a list of rows rather than cards.
pub fn rows(layout: Layout, n: usize, wide: f32) -> bool {
    match layout {
        Layout::Rows => true,
        Layout::Cards => false,
        Layout::Automatic => n > 6 || (n > 2 && wide < 620.0),
    }
}

/// How wide a card is when the window fits itself to them, and the narrowest a card gets.
const CARD: f32 = 360.0;
const NARROWEST: f32 = 330.0;
const GAP: f32 = 12.0;
/// The page's margins either side.
const SIDES: f32 = (PAGE.left + PAGE.right) as f32;

/// Cards across a page this wide.
pub fn columns(full: f32, n: usize) -> usize {
    let cols = (((full + GAP) / NARROWEST) as usize).clamp(1, 4).min(n.max(1));
    // Two rows of two rather than three and one.
    if n == 4 && cols == 3 { 2 } else { cols }
}

/// Height of a card's picture: it keeps its shape as the card widens, up to a point.
pub fn picture_height(w: f32) -> f32 {
    (w * 0.27).round().clamp(90.0, 130.0)
}

/// The window that shows the Now page with no empty space: cards at their own width, as tall as
/// the page (`content`), and kept on the screen. A list of rows keeps the width it has.
pub fn window_for(n: usize, rows: bool, now: egui::Vec2, content: f32, screen: Option<egui::Vec2>) -> egui::Vec2 {
    let wide = if rows {
        now.x
    } else {
        let cols = if n == 4 { 2 } else { n.clamp(1, 3) } as f32;
        cols * CARD + (cols - 1.0) * GAP + SIDES
    };
    let mut size = vec2(wide, BAR + content);
    if let Some(s) = screen.filter(|s| s.x > 0.0 && s.y > 0.0) {
        // Room for the title bar and the taskbar.
        size = size.min(s - vec2(40.0, 90.0));
    }
    size.max(vec2(LEAST[0], LEAST[1])).round()
}

fn cards(ui: &mut Ui, app: &mut App, s: &Snapshot, at: i64) {
    let gap = GAP;
    let full = ui.available_width();
    let cols = columns(full, s.accounts.len());
    let w = ((full - gap * (cols - 1) as f32) / cols as f32).floor();
    let top = chart::shared_top(s);
    for row in s.accounts.chunks(cols) {
        let key = egui::Id::unique(("row height", &row[0].cfg.id, cols, w as i32));
        let tall: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(0.0);
        let mut most: f32 = 0.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for a in row {
                let made = ui
                    .allocate_ui_with_layout(vec2(w, tall), egui::Layout::top_down(Align::Min), |ui| card(ui, app, s, a, at, w, tall, top))
                    .inner;
                most = most.max(made);
            }
        });
        if (most - tall).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(key, most));
            ui.ctx().request_repaint();
        }
        ui.add_space(gap - 6.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn card(ui: &mut Ui, app: &mut App, s: &Snapshot, a: &Account, at: i64, w: f32, tall: f32, top: u64) -> f32 {
    let th = app.th.clone();
    let k = &th.colors;
    let pace = a.pace(at);
    let ink = th.pace(pace);
    let pad = 14.0;
    let frame = Rect::from_min_size(ui.cursor().min, vec2(w, tall));
    let p = ui.painter().clone();
    p.rect(frame, th.round(), *k.panel, th.edge(), StrokeKind::Inside);
    let origin = frame.min;
    let mut y = origin.y;
    let (left, right) = (origin.x + pad, origin.x + w - pad);

    // Name and age.
    let head = y + 21.0;
    let mark_w = if th.shape.marks == crate::theme::Marks::Flags { 23.0 } else { 18.0 };
    mark(&p, Rect::from_center_size(pos2(left + mark_w / 2.0, head), vec2(mark_w, 18.0)), &th, a.cfg.provider);
    let age = match &a.reading {
        Some(r) if a.live => format!("{} ago", short_span((at - r.at).max(60))),
        Some(r) => format!("last seen {} ago", short_span(at - r.at)),
        None if s.reading => "reading".into(),
        None => String::new(),
    };
    let age_box = text(&p, pos2(right, head), Align2::RIGHT_CENTER, age, th.body(12.5), *k.faint);
    if a.live && a.reading.as_ref().is_some_and(|r| at - r.at < HOUR) {
        p.circle_filled(pos2(age_box.left() - 9.0, head), 3.5, *k.steady);
    }
    let room = age_box.left() - 24.0 - (left + mark_w + 9.0);
    let name = fit(&p, &a.cfg.name, &th.bold(16.0), room);
    let name_box = text(&p, pos2(left + mark_w + 9.0, head), Align2::LEFT_CENTER, name, th.bold(16.0), *k.ink);
    if let Some(plan) = a.reading.as_ref().and_then(|r| r.plan.as_ref()) {
        let font = th.bold(11.5);
        let pw = width(&p, plan, font.clone()) + 12.0;
        if name_box.right() + 8.0 + pw < age_box.left() - 18.0 {
            let tag = Rect::from_min_size(pos2(name_box.right() + 8.0, head - 9.0), vec2(pw, 18.0));
            p.rect_stroke(tag, th.round_small(), Stroke::new(1.0, th.provider(a.cfg.provider)), StrokeKind::Inside);
            text(&p, tag.center(), Align2::CENTER_CENTER, plan, font, th.provider(a.cfg.provider));
        }
    }
    y += 42.0;

    let Some(r) = &a.reading else {
        let (title, why, _) = advice(a, at);
        let mut need = 170.0;
        if s.reading {
            let g = p.layout(WAITING.into(), th.bold(16.0), *k.ink, w - pad * 2.0);
            p.galley(pos2(left, y + 20.0), g, *k.ink);
        } else {
            text(&p, pos2(left, y + 20.0), Align2::LEFT_TOP, title, th.bold(16.0), *k.ink);
            let g = p.layout(why, th.body(14.0), *k.soft, w - pad * 2.0);
            let mut under = y + 44.0 + g.size().y;
            p.galley(pos2(left, y + 44.0), g, *k.soft);
            let g = p.layout(a.cfg.provider.needs(), th.aside(13.0), *k.soft, w - pad * 2.0);
            let note = pos2(left, under + 8.0);
            under = note.y + g.size().y;
            p.galley(note, g, *k.soft);
            need = f32::max(need, under + pad - origin.y);
            if can_hide(a, s.reading) {
                // On the floor of the card, where the others have their actions.
                let floor = (origin.y + tall - 34.0).max(under + 8.0);
                need = f32::max(need, under + 8.0 + 34.0 - origin.y);
                let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(left, floor), vec2(w - pad * 2.0, 28.0))).layout(egui::Layout::left_to_right(Align::Center)));
                if link(&mut bar, &th, "Hide").on_hover_text("Forget this account. Restore it in Settings, Accounts.").clicked() {
                    app.forget(&a.cfg.id);
                }
            }
        }
        ui.allocate_rect(frame, Sense::hover());
        return need;
    };
    let m = &r.main;

    // The picture: how full, and how busy.
    if th.shape.scene != SceneKind::None {
        let edge = th.shape.border.max(0.0);
        let high = picture_height(w);
        let r = Rect::from_min_size(pos2(origin.x + edge, y), vec2(w - edge * 2.0, high));
        let (burn, worked) = app.burn(s, &a.cfg.id, at);
        let view = scene::View { left: m.left() / 100.0, burn, at: app.sky(at), t: app.clock, worked, grey: pace == Pace::Unknown, seed: seed(&a.cfg.id) };
        if ui.is_rect_visible(r) {
            scene::paint(&p, r, &th, &view);
            app.animate(ui.ctx(), burn > 0.05);
        }
        p.hline(r.x_range(), r.top(), th.hair());
        p.hline(r.x_range(), r.bottom(), th.hair());
        y += high;
    }
    y += 10.0;

    // The number, and when it comes back.
    let big = text(&p, pos2(left, y), Align2::LEFT_TOP, format!("{:.0}", m.left()), th.figures(50.0), ink);
    let base = big.bottom() - big.height() * 0.2;
    let pct = text(&p, pos2(big.right() + 2.0, base), Align2::LEFT_BOTTOM, "%", th.figures(24.0), ink);
    text(&p, pos2(pct.right() + 5.0, base - 1.0), Align2::LEFT_BOTTOM, if a.live { "left" } else { "left then" }, th.body(14.0), *k.soft);
    let span = text(&p, pos2(right, y + 4.0), Align2::RIGHT_TOP, short_span(m.resets_at - at), th.figures(26.0), *k.ink);
    if a.spare_soon(at) {
        hourglass(&p, pos2(span.left() - 13.0, span.center().y), 8.0, ink);
    }
    let renews = if m.resets_at > at { format!("renews {}", when(m.resets_at, at)) } else { format!("renewed {}", when(m.resets_at, at)) };
    text(&p, pos2(right, base - 1.0), Align2::RIGHT_BOTTOM, renews, th.body(12.5), *k.soft);
    y = big.bottom() - big.height() * 0.08;
    let bar = Rect::from_min_size(pos2(left, y), vec2(w - pad * 2.0, 14.0));
    gauge(&p, bar, &th, m.left(), pace);
    y += 22.0;

    // The curve. Drag it back through past weeks.
    let plot = Rect::from_min_size(pos2(left, y), vec2(w - pad * 2.0, 106.0));
    let resp = ui.interact(plot, ui.scope_id().with(("curve", &a.cfg.id)), Sense::click_and_drag());
    let limit = a.history.past.len().min(8) as f32;
    let back = app.back.entry(a.cfg.id.clone()).or_insert((0.0, 0.0));
    if resp.dragged() {
        back.0 = (back.0 + resp.drag_delta().x / plot.width()).clamp(0.0, limit);
        back.1 = back.0;
    } else {
        if resp.drag_stopped() {
            back.1 = back.0.round();
        }
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        back.0 += (back.1 - back.0) * (dt * 14.0).min(1.0);
        if (back.1 - back.0).abs() < 0.004 {
            back.0 = back.1;
        } else {
            ui.ctx().request_repaint_after(super::FRAME);
        }
    }
    let shown = back.0;
    let settled = back.1.round() as usize;
    if resp.clicked() {
        app.open_details(&a.cfg.id);
    }
    if resp.hovered() {
        ui.set_cursor_icon(if resp.dragged() { CursorIcon::Grabbing } else { CursorIcon::PointingHand });
    }
    let c = Curve { account: a, activity: &s.activity, at, back: shown, bar_top: top, show_session: app.cfg.show_session, small: false };
    chart::curve(ui, plot, &th, &c);
    y += 112.0;

    // What to make of it.
    let words = w - pad * 2.0;
    let put = |y: &mut f32, s: String, font: egui::FontId, c: egui::Color32, x: f32| {
        let g = p.layout(s, font, c, words - (x - left));
        p.galley(pos2(x, *y), g.clone(), c);
        *y += g.size().y;
    };
    if shown > 0.02 && settled > 0 {
        let past = &a.history.past[a.history.past.len() - settled.min(a.history.past.len())];
        put(&mut y, format!("The {} to {}", m.noun(), local(past.end).format("%B %-d")), th.bold(14.5), *k.ink, left);
        let end = if past.ran_out { "It ran out before renewal." } else if past.reset_early { "It reset early." } else { "" };
        let least = if past.at_least { "At least " } else { "" };
        put(&mut y, format!("{least}{:.0}% used. {end}", past.used), th.body(13.5), *k.soft, left);
    } else {
        let (title, why, outlook) = advice(a, at);
        p.rect_filled(Rect::from_min_size(pos2(left, y + 4.0), vec2(10.0, 10.0)), 1.0, ink);
        put(&mut y, title, th.bold(14.5), *k.ink, left + 18.0);
        y += 1.0;
        put(&mut y, why, th.body(13.5), *k.soft, left + 18.0);
        if let Some(o) = outlook {
            put(&mut y, o, th.body(13.5), *k.soft, left + 18.0);
        }
    }
    y += 6.0;
    let detail = if m.label.contains("units") {
        Some(format!("{} used this {}", m.label, m.noun()))
    } else if m.label.ends_with("spent") {
        Some(format!("{} this {}", m.label, m.noun()))
    } else {
        None
    };
    if let Some(d) = detail {
        put(&mut y, d, th.aside(13.0), *k.soft, left);
        y += 3.0;
    }
    if let Some(x) = r.session.as_ref().filter(|x| x.resets_at > at && a.live) {
        let c = if x.left() <= 0.5 { *k.critical } else { *k.session };
        put(&mut y, format!("5-hour session: {:.0}% left, resets {}", x.left(), when(x.resets_at, at)), th.aside(13.0), c, left);
        y += 3.0;
    }
    if let Some(x) = a.tight_cap().filter(|_| a.live) {
        let c = if x.left() <= 10.0 { *k.critical } else { *k.tight };
        let line = if x.left() <= 0.5 { format!("{} is used up until {}", x.label, when(x.resets_at, at)) } else { format!("{} has its own limit: {:.0}% left", x.label, x.left()) };
        put(&mut y, line, th.aside(13.0), c, left);
        y += 3.0;
    }
    let mut credits: Vec<i64> = r.credits.iter().copied().filter(|c| *c > at).collect();
    credits.sort();
    if let Some(first) = credits.first() {
        let c = if first - at < WEEK { *k.tight } else { *k.soft };
        let all = if credits.len() > 1 { format!(", {} in all", credits.len()) } else { String::new() };
        put(&mut y, format!("Reset credit expires {}{all}", when(*first, at)), th.aside(13.0), c, left);
        y += 3.0;
    }
    if let Some(o) = &a.outage {
        put(&mut y, format!("Trouble reported: {o}"), th.aside(13.0), *k.critical, left);
        y += 3.0;
    }

    // Actions sit on the floor of the card, level with its neighbours.
    let floor = (origin.y + tall - 34.0).max(y + 4.0);
    let need = y + 4.0 + 34.0 - origin.y;
    let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(left, floor), vec2(words, 28.0))).layout(egui::Layout::left_to_right(Align::Center)));
    bar.spacing_mut().item_spacing.x = 16.0;
    if link(&mut bar, &th, "Details").clicked() {
        app.open_details(&a.cfg.id);
    }
    if link(&mut bar, &th, "Monitor").clicked() {
        app.open_monitor(&a.cfg.id);
    }
    if link(&mut bar, &th, "Share").clicked() {
        app.share = Some(super::share::Share::card(a.cfg.id.clone()));
    }
    if limit > 0.0 {
        bar.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let slot = app.back.get_mut(&a.cfg.id).unwrap();
            if arrow(ui, &th, false, slot.1 > 0.0, "Later").clicked() {
                slot.1 = (slot.1 - 1.0).max(0.0).round();
            }
            if arrow(ui, &th, true, slot.1 < limit, "Earlier").clicked() {
                slot.1 = (slot.1 + 1.0).min(limit).round();
            }
        });
    }
    ui.allocate_rect(frame, Sense::hover());
    need
}

/// Whether a card offers to hide its account: it was read, and there is nothing to show.
fn can_hide(a: &Account, reading: bool) -> bool {
    !reading && a.reading.is_none() && a.problem.is_some()
}

pub fn arrow(ui: &mut Ui, th: &crate::theme::Theme, back: bool, on: bool, name: &str) -> egui::Response {
    let sense = if on { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, name));
    let c = if on { *th.colors.ink } else { fade(*th.colors.faint, 0.45) };
    if on && (resp.hovered() || resp.has_focus()) {
        ui.painter().rect_filled(r, th.round_small(), mix(*th.colors.panel, *th.colors.accent, 0.16));
    }
    let d = if back { 1.0 } else { -1.0 };
    let q = r.center();
    ui.painter().add(Shape::line(vec![q + vec2(2.5 * d, -5.0), q + vec2(-2.5 * d, 0.0), q + vec2(2.5 * d, 5.0)], Stroke::new(1.8, c)));
    if on { resp.on_hover_text(name).on_hover_cursor(CursorIcon::PointingHand) } else { resp }
}

/// The same arrow, pointing up or down.
pub fn arrow_up(ui: &mut Ui, th: &crate::theme::Theme, up: bool, on: bool) -> egui::Response {
    let name = if up { "Move up" } else { "Move down" };
    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), if on { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, name));
    let c = if on { *th.colors.ink } else { fade(*th.colors.faint, 0.45) };
    if on && (resp.hovered() || resp.has_focus()) {
        ui.painter().rect_filled(r, th.round_small(), mix(*th.colors.panel, *th.colors.accent, 0.16));
    }
    let d = if up { 1.0 } else { -1.0 };
    let q = r.center();
    ui.painter().add(Shape::line(vec![q + vec2(-5.0, 2.5 * d), q + vec2(0.0, -2.5 * d), q + vec2(5.0, 2.5 * d)], Stroke::new(1.8, c)));
    if on { resp.on_hover_text(name) } else { resp }
}

/// Room to spare and renewing soon: the sand is nearly through.
pub fn hourglass(p: &egui::Painter, c: egui::Pos2, h: f32, ink: egui::Color32) {
    let w = h * 0.7;
    let tri = |a: f32| vec![c + vec2(-w, a * h), c + vec2(w, a * h), c];
    p.add(Shape::closed_line(tri(-1.0), Stroke::new(1.4, ink)));
    p.add(Shape::convex_polygon(tri(1.0), ink, Stroke::new(1.4, ink)));
}

pub fn seed(id: &str) -> u32 {
    id.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) % 97
}

/// The problem a row prints in place of its usual line, if any.
fn row_problem(a: &Account) -> Option<&str> {
    match &a.reading {
        None => a.problem.as_deref(),
        Some(_) if !a.live && a.outage.is_none() => a.problem.as_deref(),
        Some(_) => None,
    }
}

/// The hover of a row: the whole problem, then the install note for an account never read.
fn row_note(a: &Account, reading_now: bool) -> Option<String> {
    match row_problem(a) {
        Some(p) if a.reading.is_none() && !p.contains("installed") => Some(format!("{p}

{}", a.cfg.provider.needs())),
        Some(p) => Some(p.to_string()),
        None => (a.reading.is_none() && !reading_now).then(|| a.cfg.provider.needs().to_string()),
    }
}

fn list(ui: &mut Ui, app: &mut App, s: &Snapshot, at: i64) {
    let th = app.th.clone();
    let k = &th.colors;
    let w = ui.available_width();
    let row_h = 62.0;
    let (all, _) = ui.allocate_exact_size(vec2(w, row_h * s.accounts.len() as f32), Sense::hover());
    ui.painter().rect(all, th.round(), *k.panel, th.edge(), StrokeKind::Inside);
    for (i, a) in s.accounts.iter().enumerate() {
        let r = Rect::from_min_size(pos2(all.left(), all.top() + i as f32 * row_h), vec2(w, row_h));
        let resp = ui.interact(r, ui.scope_id().with(("row", &a.cfg.id)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &a.cfg.name));
        let p = ui.painter();
        if resp.hovered() || resp.has_focus() {
            p.rect_filled(r.shrink(th.shape.border.max(1.0)), th.round(), mix(*k.panel, *k.accent, 0.07));
        }
        if i > 0 {
            p.hline(r.shrink2(vec2(14.0, 0.0)).x_range(), r.top(), th.hair());
        }
        let mid = r.center().y;
        mark(p, Rect::from_center_size(pos2(r.left() + 28.0, mid), vec2(23.0, 18.0)), &th, a.cfg.provider);
        let pace = a.pace(at);
        let ink = th.pace(pace);
        let right = r.right() - 16.0;
        let num = text(p, pos2(right, mid), Align2::RIGHT_CENTER, a.left().map_or("–".into(), |l| format!("{l:.0}%")), th.figures(26.0), ink);
        let mut edge = right - 78.0f32.max(num.width() + 12.0);
        if w > 520.0 {
            let g = Rect::from_min_size(pos2(edge - 120.0, mid - 6.0), vec2(110.0, 12.0));
            gauge(p, g, &th, a.left().unwrap_or(0.0), pace);
            edge = g.left() - 14.0;
        }
        if w > 700.0 {
            let g = Rect::from_min_size(pos2(edge - 170.0, r.top() + 11.0), vec2(160.0, row_h - 22.0));
            chart::spark(p, g, &th, a, at);
            edge = g.left() - 14.0;
        }
        let x = r.left() + 52.0;
        let name = fit(p, &a.cfg.name, &th.bold(15.0), edge - x);
        text(p, pos2(x, mid - 10.0), Align2::LEFT_CENTER, name, th.bold(15.0), *k.ink);
        let line = match &a.reading {
            Some(m) => {
                let mut t = format!("100% {}", when(m.main.resets_at, at));
                if let Some(x) = m.session.as_ref().filter(|x| x.resets_at > at && a.live) {
                    t += &format!(" · session {:.0}%", x.left());
                }
                if let Some(o) = &a.outage {
                    t = format!("Trouble reported: {o}");
                } else if let Some(p) = row_problem(a) {
                    t = p.to_string();
                }
                t
            }
            None => row_problem(a).map_or(WAITING.into(), str::to_string),
        };
        text(p, pos2(x, mid + 10.0), Align2::LEFT_CENTER, fit(p, &line, &th.body(13.0), edge - x), th.body(13.0), *k.soft);
        if resp.clicked() {
            app.open_details(&a.cfg.id);
        }
        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        // A row has no space for the whole problem or the note a blank card carries.
        if let Some(n) = row_note(a, s.reading) {
            resp.on_hover_text(n);
        }
    }
}

/// When each allowance is back to 100%, all on one line of time.
fn comeback(ui: &mut Ui, app: &App, s: &Snapshot, at: i64) {
    let th = app.th.clone();
    let k = &th.colors;
    struct Pin {
        t: i64,
        words: String,
        who: Provider,
        kind: u8,
    }
    let mut pins = Vec::new();
    let mut last = at;
    for a in &s.accounts {
        let Some(r) = a.reading.as_ref().filter(|r| r.main.resets_at > at) else { continue };
        last = last.max(r.main.resets_at);
        pins.push(Pin { t: r.main.resets_at, words: format!("{} {}", a.cfg.name, short_span(r.main.resets_at - at)), who: a.cfg.provider, kind: 0 });
        if let Some(x) = r.session.as_ref().filter(|x| x.resets_at > at && a.live && x.used >= 1.0) {
            pins.push(Pin { t: x.resets_at, words: format!("{} session {}", a.cfg.name, short_span(x.resets_at - at)), who: a.cfg.provider, kind: 1 });
        }
        if let Some(c) = r.credits.iter().filter(|c| **c > at && **c < at + WEEK).min() {
            pins.push(Pin { t: *c, words: format!("{} credit expires {}", a.cfg.name, short_span(*c - at)), who: a.cfg.provider, kind: 2 });
        }
    }
    if pins.is_empty() {
        return;
    }
    pins.sort_by_key(|p| p.t);
    let w = ui.available_width();
    let pad = 14.0;
    let end = at + 7 * DAY;
    let later: Vec<&Pin> = pins.iter().filter(|p| p.t > end).collect();
    let side = if later.is_empty() { 14.0 } else { 150.0f32.min(w * 0.2) };
    let x = |origin: f32, t: i64| origin + pad + (w - pad - side) * ((t - at) as f32 / (end - at) as f32);

    // Labels take the first lane with room.
    let font = th.bold(12.5);
    let mut lanes: Vec<f32> = Vec::new();
    let mut spots = Vec::new();
    for pin in pins.iter().filter(|p| p.t <= end) {
        let wide = width(ui.painter(), &pin.words, font.clone()) + 33.0;
        let start = (x(0.0, pin.t) - 10.0).min(w - pad - wide).max(pad);
        let lane = lanes.iter().position(|e| *e + 8.0 <= start).unwrap_or(lanes.len());
        if lane == lanes.len() {
            lanes.push(0.0);
        }
        lanes[lane] = start + wide;
        spots.push((pin, start, wide, lane));
    }
    let axis = 62.0;
    let tall = axis + 14.0 + lanes.len().max(1) as f32 * 27.0 + 8.0;
    let (r, _) = ui.allocate_exact_size(vec2(w, tall), Sense::hover());
    let p = ui.painter();
    p.rect(r, th.round(), *k.panel, th.edge(), StrokeKind::Inside);
    text(p, r.min + vec2(pad, 10.0), Align2::LEFT_TOP, "Back to 100%", th.bold(14.5), *k.ink);
    let by = local(last).format("%A %b %-d").to_string();
    text(p, pos2(r.right() - pad, r.top() + 11.0), Align2::RIGHT_TOP, format!("all full again by {by}"), th.aside(13.0), *k.soft);
    let line = r.top() + axis;
    let days = midnights(at, end);
    for (i, d) in days.iter().enumerate() {
        let a = x(r.left(), *d);
        let b = x(r.left(), days.get(i + 1).copied().unwrap_or(end));
        p.vline(a, line - 9.0..=line, Stroke::new(1.0, fade(*k.line, 0.8)));
        if b - a > 34.0 {
            text(p, pos2((a + b) / 2.0, line - 6.0), Align2::CENTER_BOTTOM, local(*d).format("%a").to_string(), th.body(12.0), *k.faint);
        }
    }
    let start = x(r.left(), at);
    p.hline(start..=x(r.left(), end), line, Stroke::new(1.5, *k.soft));
    p.vline(start, line - 14.0..=line + 6.0, Stroke::new(2.0, *k.ink));
    if days.first().is_none_or(|d| x(r.left(), *d) - start > 36.0) {
        text(p, pos2(start + 6.0, line - 6.0), Align2::LEFT_BOTTOM, "now", th.bold(12.0), *k.ink);
    }
    let pill = |b: Rect, pin: &Pin| {
        let c = if pin.kind == 2 { *k.tight } else { th.provider(pin.who) };
        let fill = if pin.kind == 0 { mix(*k.panel, c, 0.16) } else { *k.panel };
        p.rect(b, th.round_small(), fill, Stroke::new(1.2, c), StrokeKind::Inside);
        mark(p, Rect::from_center_size(b.left_center() + vec2(15.0, 0.0), vec2(14.0, 11.0)), &th, pin.who);
        text(p, b.left_center() + vec2(26.0, 0.0), Align2::LEFT_CENTER, &pin.words, font.clone(), *k.ink);
    };
    for (pin, left, wide, lane) in &spots {
        let c = if pin.kind == 2 { *k.tight } else { th.provider(pin.who) };
        let q = pos2(x(r.left(), pin.t), line);
        let b = Rect::from_min_size(pos2(r.left() + left, line + 14.0 + *lane as f32 * 27.0), vec2(*wide, 22.0));
        p.vline(q.x.clamp(b.left() + 4.0, b.right() - 4.0), line..=b.top(), Stroke::new(1.0, fade(c, 0.6)));
        if pin.kind == 0 {
            p.circle(q, 5.0, c, Stroke::new(1.5, *k.panel));
        } else {
            p.circle(q, 3.5, *k.panel, Stroke::new(1.8, c));
        }
    }
    for (pin, left, wide, lane) in &spots {
        pill(Rect::from_min_size(pos2(r.left() + left, line + 14.0 + *lane as f32 * 27.0), vec2(*wide, 22.0)), pin);
    }
    if !later.is_empty() {
        let edge = x(r.left(), end);
        dashed(p, pos2(edge, line), pos2(r.right() - pad, line), Stroke::new(1.5, *k.soft), 4.0, 4.0);
        text(p, pos2(r.right() - pad, line - 6.0), Align2::RIGHT_BOTTOM, "later", th.body(12.0), *k.faint);
        for (i, pin) in later.iter().enumerate().take(lanes.len().max(1)) {
            let wide = width(p, &pin.words, font.clone()) + 33.0;
            let b = Rect::from_min_size(pos2(r.right() - pad - wide, line + 14.0 + i as f32 * 27.0), vec2(wide, 22.0));
            let taken = spots.iter().any(|(_, l, w, lane)| *lane == i && r.left() + l + w > b.left() - 6.0);
            if !taken {
                pill(b, pin);
            }
        }
    }
}

impl App {
    pub fn open_details(&mut self, id: &str) {
        self.detail.account = Some(id.to_owned());
        self.tab = Tab::Details;
    }

    /// The same as Forget under Settings, Accounts.
    fn forget(&mut self, id: &str) {
        let Some(a) = self.cfg.accounts.iter_mut().find(|a| a.id == id) else { return };
        a.forgotten_at = Some(now());
        let name = a.name.clone();
        self.save();
        self.say(format!("{name} is hidden. Restore it in Settings, Accounts"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(reading: bool, live: bool, problem: Option<&str>, outage: Option<&str>) -> Account {
        let mut a = crate::sample::snapshot(now()).accounts[0].clone();
        if !reading {
            a.reading = None;
        }
        a.live = live;
        a.problem = problem.map(str::to_string);
        a.outage = outage.map(str::to_string);
        a
    }

    #[test]
    fn a_row_hovers_its_whole_problem() {
        let needs = row(false, false, None, None).cfg.provider.needs();
        let p = "Codex could not be read. Sign in again.";
        assert_eq!(row_note(&row(false, false, Some(p), None), false), Some(format!("{p}

{needs}")));
        assert_eq!(row_note(&row(false, false, Some(p), None), true), Some(format!("{p}

{needs}")));
        let i = "Codex isn't installed on this computer.";
        assert_eq!(row_note(&row(false, false, Some(i), None), false), Some(i.to_string()));
        assert_eq!(row_note(&row(false, false, None, None), false), Some(needs.to_string()));
        assert_eq!(row_note(&row(false, false, None, None), true), None);
        assert_eq!(row_note(&row(true, false, Some(p), None), false), Some(p.to_string()));
        assert_eq!(row_note(&row(true, false, Some(p), Some("down")), false), None);
        assert_eq!(row_note(&row(true, true, Some(p), None), false), None);
    }

    fn fit(n: usize, rows: bool, content: f32, screen: Option<egui::Vec2>) -> egui::Vec2 {
        window_for(n, rows, vec2(1120.0, 850.0), content, screen)
    }

    #[test]
    fn the_window_is_as_wide_as_its_cards() {
        // One card is held at the smallest window; two rows of two for four.
        for (n, wide, cols) in [(1, 460.0, 1), (2, 764.0, 2), (3, 1136.0, 3), (4, 764.0, 2), (5, 1136.0, 3), (6, 1136.0, 3)] {
            let w = fit(n, false, 600.0, None).x;
            assert_eq!(w, wide, "{n} cards");
            assert_eq!(columns(w - SIDES, n), cols, "{n} cards");
        }
        // A list of rows keeps whatever width the window has.
        assert_eq!(window_for(7, true, vec2(900.0, 850.0), 500.0, None).x, 900.0);
    }

    #[test]
    fn the_window_is_as_tall_as_the_page() {
        assert_eq!(fit(2, false, 600.0, None).y, BAR + 600.0);
        assert_eq!(fit(2, false, 100.0, None), vec2(764.0, 480.0));
    }

    #[test]
    fn the_window_stays_on_the_screen() {
        let laptop = fit(3, false, 900.0, Some(vec2(1024.0, 720.0)));
        assert!(laptop.x <= 1024.0 - 40.0 && laptop.y <= 720.0 - 90.0, "{laptop:?}");
        // A screen smaller than the smallest window still gets the smallest window.
        assert_eq!(fit(3, false, 900.0, Some(vec2(400.0, 300.0))), vec2(460.0, 480.0));
    }

    #[test]
    fn rows_are_picked_by_the_layout_or_by_room() {
        assert!(rows(Layout::Rows, 1, f32::INFINITY));
        assert!(!rows(Layout::Cards, 9, 300.0));
        assert!(rows(Layout::Automatic, 3, 600.0));
        assert!(!rows(Layout::Automatic, 2, 300.0));
        // Fitting asks with endless room: only a long list is shown as rows.
        assert!(!rows(Layout::Automatic, 6, f32::INFINITY));
        assert!(rows(Layout::Automatic, 7, f32::INFINITY));
    }

    #[test]
    fn only_a_card_that_could_not_be_read_offers_to_hide() {
        let mut s = crate::sample::snapshot(now());
        let a = &mut s.accounts[0];
        assert!(!can_hide(a, false), "it has numbers to show");
        a.reading = None;
        assert!(!can_hide(a, false), "not tried yet");
        a.problem = Some("Sign in again".into());
        assert!(!can_hide(a, true), "being tried again");
        assert!(can_hide(a, false));
    }

    #[test]
    fn the_picture_keeps_its_shape_as_cards_widen() {
        assert_eq!(picture_height(330.0), 90.0);
        assert_eq!(picture_height(200.0), 90.0);
        assert_eq!(picture_height(1000.0), 130.0);
        let mut last = 0.0;
        for w in (200..1200).step_by(10) {
            let h = picture_height(w as f32);
            assert!(h >= last);
            last = h;
        }
        assert!(picture_height(420.0) > 100.0);
    }
}
