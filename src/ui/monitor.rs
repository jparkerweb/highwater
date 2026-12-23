//! Monitors: small windows that float beside your work. Drag one up to another and they join.

use super::activity::{By, group};
use super::chart::{self, Curve};
use super::widgets::*;
use super::{App, Moving, scene};
use crate::model::*;
use crate::store::{MonitorCfg, MonitorView};
use crate::theme::{SceneKind, fade, mix};
use eframe::egui::{self, Align2, CursorIcon, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2};
use std::collections::{HashMap, HashSet};

pub const W: f32 = 212.0;
const SNAP: f32 = 18.0;

pub fn tall(m: &MonitorCfg) -> f32 {
    if m.tall { 392.0 } else { 262.0 }
}

pub fn view_id(id: u64) -> ViewportId {
    ViewportId::from_hash_of(("monitor", id))
}

fn rect(m: &MonitorCfg) -> Option<Rect> {
    m.pos.map(|p| Rect::from_min_size(pos2(p[0], p[1]), vec2(W, tall(m))))
}

/// Everyone joined to this one, itself included.
pub fn group_of(all: &[MonitorCfg], id: u64) -> HashSet<u64> {
    let mut set = HashSet::from([id]);
    loop {
        let more: Vec<u64> = all
            .iter()
            .filter(|m| !set.contains(&m.id))
            .filter(|m| m.joined.is_some_and(|j| set.contains(&j)) || all.iter().any(|o| set.contains(&o.id) && o.joined == Some(m.id)))
            .map(|m| m.id)
            .collect();
        if more.is_empty() {
            return set;
        }
        set.extend(more);
    }
}

/// Where a dragged monitor would click into place beside another.
pub fn snap(all: &[MonitorCfg], moving: &HashSet<u64>, id: u64) -> Option<(u64, Pos2)> {
    let me = rect(all.iter().find(|m| m.id == id)?)?;
    let mut best: Option<(f32, u64, Pos2)> = None;
    for o in all.iter().filter(|o| !moving.contains(&o.id)) {
        let Some(r) = rect(o) else { continue };
        let spots = [
            pos2(r.right(), r.top()),
            pos2(r.left() - me.width(), r.top()),
            pos2(r.left(), r.bottom()),
            pos2(r.left(), r.top() - me.height()),
        ];
        for s in spots {
            let d = (s - me.min).abs().max_elem();
            if d < SNAP && best.is_none_or(|b| d < b.0) {
                best = Some((d, o.id, s));
            }
        }
    }
    best.map(|(_, i, p)| (i, p))
}

impl App {
    pub fn open_monitor(&mut self, account: &str) {
        let id = self.cfg.monitors.iter().map(|m| m.id).max().unwrap_or(0) + 1;
        self.cfg.monitors.push(MonitorCfg {
            id, account: account.to_owned(), view: MonitorView::Scene, hours: 3, by_model: false, pos: None, tall: false, joined: None,
        });
        self.save();
    }

    pub fn monitors(&mut self, ctx: &egui::Context, s: &Snapshot) {
        let list = self.cfg.monitors.clone();
        let mut close = None;
        for m in &list {
            let Some(a) = s.accounts.iter().find(|a| a.cfg.id == m.account).or(s.accounts.first()) else { continue };
            let mut b = ViewportBuilder::default()
                .with_title(format!("{} monitor", a.cfg.name))
                .with_inner_size([W, tall(m)])
                .with_decorations(false)
                .with_resizable(false)
                .with_taskbar(false)
                .with_always_on_top();
            if let Some(p) = m.pos {
                b = b.with_position(p);
            }
            ctx.show_viewport_immediate(view_id(m.id), b, |ui, _| {
                if ui.input(|i| i.viewport().close_requested()) {
                    close = Some(m.id);
                }
                if body(ui, self, s, a, m) {
                    close = Some(m.id);
                }
            });
        }
        if let Some(id) = close {
            self.cfg.monitors.retain(|m| m.id != id);
            for m in &mut self.cfg.monitors {
                if m.joined == Some(id) {
                    m.joined = None;
                }
            }
            self.save();
        }
    }

    /// Shift a monitor and everyone joined to it.
    fn move_monitor(&mut self, ctx: &egui::Context, id: u64, by: egui::Vec2) {
        let set = group_of(&self.cfg.monitors, id);
        let start = self.cfg.monitors.iter().filter(|m| set.contains(&m.id)).filter_map(|m| Some((m.id, m.pos?))).collect();
        self.place(ctx, &start, by);
    }

    fn place(&mut self, ctx: &egui::Context, start: &HashMap<u64, [f32; 2]>, by: egui::Vec2) {
        for m in &mut self.cfg.monitors {
            if let Some(p) = start.get(&m.id) {
                let to = [p[0] + by.x, p[1] + by.y];
                m.pos = Some(to);
                ctx.send_viewport_cmd_to(view_id(m.id), ViewportCommand::OuterPosition(pos2(to[0], to[1])));
            }
        }
    }
}

/// Monitors laid side by side in the main window, for looking them over in a picture.
pub fn sheet(ui: &mut Ui, app: &mut App, s: &Snapshot) {
    let views = [(MonitorView::Scene, false), (MonitorView::Scene, true), (MonitorView::Activity, true), (MonitorView::Allowance, false)];
    let origin = ui.max_rect().min + vec2(20.0, 20.0);
    for (i, (view, tall_one)) in views.into_iter().enumerate() {
        let a = &s.accounts[i % s.accounts.len().max(1)];
        let m = MonitorCfg { id: 900 + i as u64, account: a.cfg.id.clone(), view, hours: 24, by_model: i == 2, pos: None, tall: tall_one, joined: None };
        let r = Rect::from_min_size(origin + vec2(i as f32 * (W + 20.0), 0.0), vec2(W, tall(&m)));
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(i).max_rect(r));
        body(&mut child, app, s, a, &m);
    }
}

/// One monitor. Returns true when it should close.
fn body(ui: &mut Ui, app: &mut App, s: &Snapshot, a: &Account, m: &MonitorCfg) -> bool {
    let th = app.th.clone();
    let k = &th.colors;
    let at = now();
    let ctx = ui.ctx().clone();
    let r = ui.max_rect();
    let p = ui.painter().clone();
    let pace = a.pace(at);
    let ink = th.pace(pace);
    let mut close = false;
    p.rect_filled(r, 0.0, *k.panel);

    // Learn where the window really is, until the person starts moving it.
    let outer = ui.input(|i| i.viewport().outer_rect);
    let slot = app.cfg.monitors.iter().position(|x| x.id == m.id);
    if let (Some(o), Some(i), None) = (outer, slot, &app.moving) {
        if app.cfg.monitors[i].pos.is_none() {
            app.cfg.monitors[i].pos = Some([o.left(), o.top()]);
            app.save();
        }
    }

    // Drag from anywhere that isn't a control.
    let drag = ui.interact(r, ui.scope_id().with("drag"), Sense::click_and_drag());
    // Positions are taken on the screen, not in the window, since the window itself moves.
    let hand = ui.input(|i| i.pointer.interact_pos()).zip(outer).map(|(q, o)| o.min + q.to_vec2());
    if drag.drag_started() {
        let set = group_of(&app.cfg.monitors, m.id);
        let start: HashMap<u64, [f32; 2]> =
            app.cfg.monitors.iter().filter(|x| set.contains(&x.id)).filter_map(|x| Some((x.id, x.pos?))).collect();
        // From where the button went down, so the window doesn't trail behind the hand.
        let from = ui.input(|i| i.pointer.press_origin()).zip(outer).map(|(q, o)| o.min + q.to_vec2());
        match from {
            Some(from) if !start.is_empty() => app.moving = Some(Moving { id: m.id, from, start }),
            // Some Linux desktops don't tell apps where their windows are: let the system move it.
            _ => ctx.send_viewport_cmd(ViewportCommand::StartDrag),
        }
    }
    if let (true, Some(hand)) = (drag.dragged(), hand) {
        if let Some(mv) = app.moving.take_if(|x| x.id == m.id) {
            app.place(&ctx, &mv.start, hand - mv.from);
            app.moving = Some(mv);
        }
        ctx.request_repaint_after(super::FRAME);
    }
    if drag.drag_stopped() {
        app.moving = None;
        let set = group_of(&app.cfg.monitors, m.id);
        if let Some((other, spot)) = snap(&app.cfg.monitors, &set, m.id) {
            if let Some(mine) = app.cfg.monitors.iter().find(|x| x.id == m.id).and_then(|x| x.pos) {
                app.move_monitor(&ctx, m.id, spot - pos2(mine[0], mine[1]));
            }
            // Joined through whichever of the two is still free.
            if let Some(x) = app.cfg.monitors.iter_mut().find(|x| x.id == m.id && x.joined.is_none()) {
                x.joined = Some(other);
            } else if let Some(x) = app.cfg.monitors.iter_mut().find(|x| x.id == other && x.joined.is_none()) {
                x.joined = Some(m.id);
            }
        }
        app.save();
    }

    // The name opens the account list; the dots open the options.
    let bar = Rect::from_min_size(r.min, vec2(r.width(), 32.0));
    p.rect_filled(bar, 0.0, *k.raised);
    p.rect_filled(Rect::from_min_size(r.min, vec2(5.0, r.height())), 0.0, th.provider(a.cfg.provider));
    mark(&p, Rect::from_center_size(bar.left_center() + vec2(24.0, 0.0), vec2(20.0, 15.0)), &th, a.cfg.provider);
    let name = text(&p, bar.left_center() + vec2(40.0, 0.0), Align2::LEFT_CENTER, fit(&p, &a.cfg.name, &th.bold(14.0), 88.0), th.bold(14.0), *k.ink);
    let tip = pos2(name.right() + 9.0, bar.center().y);
    p.add(Shape::line(vec![tip + vec2(-3.5, -1.5), tip + vec2(0.0, 2.0), tip + vec2(3.5, -1.5)], Stroke::new(1.5, *k.soft)));
    let pick = ui.interact(Rect::from_min_max(bar.min, pos2(tip.x + 8.0, bar.bottom())), ui.scope_id().with("name"), Sense::click());
    let edit = |app: &mut App, f: &dyn Fn(&mut MonitorCfg)| {
        if let Some(x) = app.cfg.monitors.iter_mut().find(|x| x.id == m.id) {
            f(x);
        }
        app.save();
    };
    egui::Popup::menu(&pick).show(|ui| {
        for o in &s.accounts {
            if ui.button(&o.cfg.name).clicked() {
                let id = o.cfg.id.clone();
                edit(app, &|x| x.account = id.clone());
            }
        }
    });
    pick.on_hover_cursor(CursorIcon::PointingHand);
    let dots = Rect::from_center_size(bar.right_center() - vec2(20.0, 0.0), vec2(28.0, 24.0));
    let more = ui.interact(dots, ui.scope_id().with("more"), Sense::click());
    more.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Options"));
    if more.hovered() {
        p.rect_filled(dots, th.round_small(), mix(*k.raised, *k.accent, 0.2));
    }
    for d in [-6.0, 0.0, 6.0] {
        p.circle_filled(dots.center() + vec2(d, 0.0), 1.8, *k.ink);
    }
    let joined = group_of(&app.cfg.monitors, m.id).len() > 1;
    egui::Popup::menu(&more).show(|ui| {
        for (v, n) in [(MonitorView::Scene, "Scene"), (MonitorView::Activity, "Activity"), (MonitorView::Allowance, "Allowance")] {
            if ui.selectable_label(m.view == v, n).clicked() {
                edit(app, &|x| x.view = v);
            }
        }
        ui.separator();
        if ui.button(if m.tall { "Make it smaller" } else { "Show what's driving it" }).clicked() {
            edit(app, &|x| x.tall = !x.tall);
        }
        if m.tall && ui.button(if m.by_model { "List projects" } else { "List models" }).clicked() {
            edit(app, &|x| x.by_model = !x.by_model);
        }
        if joined && ui.button("Let go of the others").clicked() {
            let id = m.id;
            for x in &mut app.cfg.monitors {
                if x.id == id || x.joined == Some(id) {
                    x.joined = None;
                }
            }
            edit(app, &|_| {});
            app.move_monitor(ui.ctx(), id, vec2(28.0, 28.0));
        }
        if ui.button("Close").clicked() {
            close = true;
        }
    });

    // The picture, with the last twenty minutes on it.
    let stage = Rect::from_min_size(pos2(r.left() + 5.0, bar.bottom()), vec2(r.width() - 5.0, 128.0));
    let me = s.activity.id(&a.cfg.id);
    let total = |from: i64| -> Tokens {
        let mut t = Tokens::default();
        s.activity.between(from, at).iter().filter(|b| Some(b.key.account) == me).for_each(|b| t.add(&b.t));
        t
    };
    match m.view {
        MonitorView::Scene if th.shape.scene != SceneKind::None => {
            let (burn, worked) = app.burn(s, &a.cfg.id, at);
            let v = scene::View {
                left: a.left().unwrap_or(0.0) / 100.0, burn, at: app.sky(at), t: app.clock, worked, grey: pace == Pace::Unknown, seed: super::now::seed(&a.cfg.id),
            };
            scene::paint(&p, stage, &th, &v);
            app.animate(&ctx, burn > 0.05);
        }
        MonitorView::Allowance => {
            let c = Curve { account: a, activity: &s.activity, at, back: 0.0, bar_top: chart::shared_top(s), show_session: app.cfg.show_session, small: true };
            chart::curve(ui, stage.shrink2(vec2(8.0, 7.0)), &th, &c);
        }
        _ => {
            let n = 36;
            let from = at - m.hours as i64 * HOUR;
            let bars = chart::steps(&s.activity, me.or(Some(u32::MAX)), from, at, n, false);
            let top = bars.iter().map(Tokens::all).max().unwrap_or(1).max(1) as f32;
            let plot = stage.shrink2(vec2(10.0, 12.0));
            let w = plot.width() / n as f32;
            for (i, t) in bars.iter().enumerate() {
                let h = plot.height() * (t.all() as f32 / top).sqrt();
                p.rect_filled(Rect::from_min_size(pos2(plot.left() + i as f32 * w, plot.bottom() - h), vec2(w - 1.5, h)), 0.0, th.provider(a.cfg.provider));
            }
            p.hline(plot.x_range(), plot.bottom(), Stroke::new(1.0, fade(*k.line, 0.8)));
        }
    }
    p.hline(stage.x_range(), stage.bottom(), th.hair());

    let left = r.left() + 17.0;
    let right = r.right() - 12.0;
    let y = stage.bottom() + 6.0;
    let big = text(&p, pos2(left, y), Align2::LEFT_TOP, a.left().map_or("–".into(), |l| format!("{l:.0}%")), th.figures(38.0), ink);
    if let Some(x) = &a.reading {
        text(&p, pos2(right, big.center().y - 8.0), Align2::RIGHT_CENTER, short_span(x.main.resets_at - at), th.bold(17.0), *k.ink);
        let day = local(x.main.resets_at).format("%a").to_string();
        text(&p, pos2(right, big.center().y + 10.0), Align2::RIGHT_CENTER, format!("{day} {}", clock(x.main.resets_at)), th.body(12.5), *k.soft);
    }
    // Totals over a period you choose.
    let y = big.bottom() + 2.0;
    let row = Rect::from_min_max(pos2(left, y), pos2(right, y + 26.0));
    let sum = total(at - m.hours as i64 * HOUR);
    let resp = ui.interact(row, ui.scope_id().with("period"), Sense::click());
    p.rect(row, th.round_small(), if resp.hovered() { mix(*k.panel, *k.accent, 0.14) } else { mix(*k.panel, *k.ground, 0.45) }, th.hair(), StrokeKind::Inside);
    text(&p, row.left_center() + vec2(9.0, 0.0), Align2::LEFT_CENTER, format!("Last {}h", m.hours), th.bold(13.0), *k.ink);
    text(&p, row.right_center() - vec2(9.0, 0.0), Align2::RIGHT_CENTER, format!("{} tokens", count(sum.all())), th.body(13.0), *k.soft);
    egui::Popup::menu(&resp).show(|ui| {
        for h in [1u32, 3, 6, 24, 168] {
            let words = if h == 168 { "7 days".to_owned() } else { format!("{h} hour{}", if h == 1 { "" } else { "s" }) };
            if ui.selectable_label(m.hours == h, words).clicked() {
                edit(app, &|x| x.hours = h);
            }
        }
    });
    resp.on_hover_cursor(CursorIcon::PointingHand);
    if m.tall {
        let mut y = row.bottom() + 10.0;
        let lines = group(s, &[a], at - m.hours as i64 * HOUR, at, if m.by_model { By::Model } else { By::Project });
        let all: u64 = lines.iter().map(|l| l.t.all()).sum::<u64>().max(1);
        if lines.is_empty() {
            text(&p, pos2(left, y), Align2::LEFT_TOP, "Quiet in this period", th.body(13.0), *k.soft);
        }
        for l in lines.iter().take(4) {
            let share = l.t.all() as f32 / all as f32;
            let pct = text(&p, pos2(right, y), Align2::RIGHT_TOP, format!("{:.0}%", share * 100.0), th.body(13.0), *k.soft);
            text(&p, pos2(left, y), Align2::LEFT_TOP, fit(&p, &l.name, &th.bold(13.0), pct.left() - left - 8.0), th.bold(13.0), *k.ink);
            let b = Rect::from_min_size(pos2(left, y + 17.0), vec2(right - left, 4.0));
            p.rect_filled(b, 0.0, mix(*k.panel, *k.line, 0.2));
            p.rect_filled(Rect::from_min_size(b.min, vec2(b.width() * share, 4.0)), 0.0, th.provider(a.cfg.provider));
            y += 29.0;
        }
    }
    p.rect_stroke(r, 0.0, Stroke::new(1.0, *k.line), StrokeKind::Inside);
    close
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(id: u64, x: f32, y: f32, joined: Option<u64>) -> MonitorCfg {
        MonitorCfg { id, account: String::new(), view: MonitorView::Scene, hours: 3, by_model: false, pos: Some([x, y]), tall: false, joined }
    }
    /// Carry a monitor across a pretend screen with a pretend hand.
    #[test]
    fn dragging_one_beside_another_joins_them() {
        use crate::ui::Start;
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let start = Start { sample: true, screenshot: Some("unused.png".into()), ..Default::default() };
        let mut app = App::new(&cc, start);
        app.cfg.monitors = vec![at(1, 300.0, 200.0, None), at(2, 700.0, 230.0, None)];
        app.cfg.monitors[0].account = "claude".into();
        app.cfg.monitors[1].account = "codex".into();
        let s = crate::sample::snapshot(now());
        let grab = vec2(120.0, 90.0);
        let mut hand = pos2(700.0, 230.0) + grab;
        let goal = pos2(300.0 + W + 8.0, 206.0) + grab;
        let mut step = |app: &mut App, hand: Pos2, down: Option<bool>, n: f64| {
            let m = app.cfg.monitors[1].clone();
            let place = rect(&m).unwrap();
            let local = hand - place.min.to_vec2();
            let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, place.size())), time: Some(n * 0.02), ..Default::default() };
            input.viewports.entry(ViewportId::ROOT).or_default().outer_rect = Some(place);
            input.events.push(egui::Event::PointerMoved(local));
            if let Some(pressed) = down {
                input.events.push(egui::Event::PointerButton { pos: local, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
            }
            let a = s.accounts.iter().find(|a| a.cfg.id == m.account).unwrap().clone();
            let mut out = ctx.run_ui(input, |ui| {
                app.pick_theme(ui.ctx());
                body(ui, app, &s, &a, &m);
            });
            out.textures_delta.clear();
        };
        for n in 0..3 {
            step(&mut app, hand, None, n as f64);
        }
        step(&mut app, hand, Some(true), 3.0);
        for n in 0..20 {
            hand = hand + (goal - hand) * 0.3;
            step(&mut app, hand, None, 4.0 + n as f64);
        }
        step(&mut app, goal, None, 30.0);
        step(&mut app, goal, Some(false), 31.0);
        let m = &app.cfg.monitors[1];
        assert_eq!((m.pos, m.joined), (Some([300.0 + W, 200.0]), Some(1)));
        assert_eq!(app.cfg.monitors[0].pos, Some([300.0, 200.0]));
    }

    #[test]
    fn close_edges_click_together() {
        let all = vec![at(1, 100.0, 100.0, None), at(2, 100.0 + W + 9.0, 92.0, None), at(3, 900.0, 900.0, None)];
        let (other, spot) = snap(&all, &HashSet::from([2]), 2).unwrap();
        assert_eq!((other, spot), (1, pos2(100.0 + W, 100.0)));
        assert!(snap(&all, &HashSet::from([3]), 3).is_none());
    }
    #[test]
    fn joined_ones_move_as_one() {
        let all = vec![at(1, 0.0, 0.0, None), at(2, 0.0, 0.0, Some(1)), at(3, 0.0, 0.0, Some(2)), at(4, 0.0, 0.0, None)];
        assert_eq!(group_of(&all, 1), HashSet::from([1, 2, 3]));
        assert_eq!(group_of(&all, 4), HashSet::from([4]));
    }
}
