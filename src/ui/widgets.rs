//! Small pieces every screen shares.

use crate::cli::filled;
use crate::model::*;
use crate::theme::{Fill, Gauge, Marks, Theme, fade, mix};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, pos2, vec2,
};

pub fn text(p: &Painter, at: Pos2, anchor: Align2, s: impl ToString, font: FontId, c: Color32) -> Rect {
    p.text(at, anchor, s, font, c)
}

pub fn width(p: &Painter, s: &str, font: FontId) -> f32 {
    p.layout_no_wrap(s.to_owned(), font, Color32::WHITE).size().x
}

/// Cut a name to fit, with an ellipsis.
pub fn fit(p: &Painter, s: &str, font: &FontId, wide: f32) -> String {
    if width(p, s, font.clone()) <= wide {
        return s.to_owned();
    }
    let mut t: Vec<char> = s.chars().collect();
    while !t.is_empty() {
        t.pop();
        let cut: String = t.iter().collect::<String>().trim_end().to_owned() + "…";
        if width(p, &cut, font.clone()) <= wide {
            return cut;
        }
    }
    String::new()
}

pub fn label(ui: &mut Ui, s: impl Into<String>, font: FontId, c: Color32) -> Response {
    ui.label(egui::RichText::new(s.into()).font(font).color(c))
}

pub fn para(ui: &mut Ui, s: impl Into<String>, font: FontId, c: Color32) -> Response {
    ui.add(egui::Label::new(egui::RichText::new(s.into()).font(font).color(c)).wrap())
}

/// A row of choices where one is on.
pub fn choose<T: PartialEq + Copy>(ui: &mut Ui, th: &Theme, now: &mut T, all: &[(T, &str)]) -> bool {
    let mut changed = false;
    let font = th.bold(13.0);
    let pad = 11.0;
    let sizes: Vec<f32> = all.iter().map(|(_, s)| width(ui.painter(), s, font.clone()) + pad * 2.0).collect();
    let (outer, _) = ui.allocate_exact_size(vec2(sizes.iter().sum(), 28.0), Sense::hover());
    let c = &th.colors;
    ui.painter().rect(outer, th.round_small(), mix(*c.panel, *c.ground, 0.45), th.hair(), StrokeKind::Inside);
    let mut x = outer.left();
    for ((v, s), w) in all.iter().zip(sizes) {
        let r = Rect::from_min_size(pos2(x, outer.top()), vec2(w, outer.height()));
        x += w;
        let resp = ui.interact(r, ui.scope_id().with(("choose", *s, outer.left() as i32, outer.top() as i32)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, *v == *now, *s));
        let on = *v == *now;
        let ink = if on {
            ui.painter().rect_filled(r, th.round_small(), *c.accent);
            *c.on_accent
        } else {
            if resp.hovered() {
                ui.painter().rect_filled(r.shrink(2.0), th.round_small(), mix(*c.panel, *c.accent, 0.14));
            }
            *c.ink
        };
        focus_ring(ui, th, r, &resp);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, s, font.clone(), ink);
        if resp.clicked() && !on {
            *now = *v;
            changed = true;
        }
        resp.on_hover_cursor(CursorIcon::PointingHand);
    }
    changed
}

fn focus_ring(ui: &Ui, th: &Theme, r: Rect, resp: &Response) {
    if resp.has_focus() {
        ui.painter().rect_stroke(r.expand(1.0), th.round_small(), Stroke::new(2.0, *th.colors.ink), StrokeKind::Outside);
    }
}

pub fn button(ui: &mut Ui, th: &Theme, s: &str, main: bool) -> Response {
    let c = &th.colors;
    let mut b = egui::Button::new(egui::RichText::new(s).font(th.bold(13.5)).color(if main { *c.on_accent } else { *c.ink }));
    if main {
        b = b.fill(*c.accent);
    }
    ui.add(b).on_hover_cursor(CursorIcon::PointingHand)
}

/// Text that acts: underlined on hover.
pub fn link(ui: &mut Ui, th: &Theme, s: &str) -> Response {
    let font = th.bold(13.0);
    let size = vec2(width(ui.painter(), s, font.clone()), 24.0);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, s));
    let c = *th.colors.accent;
    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, s, font, c);
    if resp.hovered() || resp.has_focus() {
        ui.painter().hline(r.x_range(), r.center().y + 9.0, Stroke::new(1.0, c));
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// An on/off setting with its explanation. The whole row can be clicked.
pub fn switch(ui: &mut Ui, th: &Theme, on: &mut bool, title: &str, about: &str) -> bool {
    let c = &th.colors;
    let wide = ui.available_width().min(620.0);
    let room = wide - 56.0;
    let head = ui.painter().layout(title.to_owned(), th.bold(14.0), *c.ink, room);
    let body = ui.painter().layout(about.to_owned(), th.body(13.0), *c.soft, room);
    let tall = head.size().y + if about.is_empty() { 0.0 } else { body.size().y + 2.0 } + 12.0;
    let (r, resp) = ui.allocate_exact_size(vec2(wide, tall), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, title));
    if resp.clicked() {
        *on = !*on;
    }
    let f = ui.ctx().animate_bool_responsive(resp.id, *on);
    let track = Rect::from_min_size(r.min + vec2(0.0, 7.0), vec2(38.0, 20.0));
    let p = ui.painter();
    let round = CornerRadius::same((th.shape.radius * 1.5).min(10.0) as u8);
    p.rect(track, round, mix(mix(*c.panel, *c.ground, 0.6), *c.accent, f), Stroke::new(1.2, mix(*c.line, *c.accent, f)), StrokeKind::Inside);
    let knob = Rect::from_center_size(pos2(egui::lerp(track.left() + 10.0..=track.right() - 10.0, f), track.center().y), Vec2::splat(13.0));
    p.rect_filled(knob, round, mix(*c.ink, *c.on_accent, f));
    let y = r.top() + 6.0;
    p.galley(pos2(r.left() + 52.0, y), head.clone(), *c.ink);
    if !about.is_empty() {
        p.galley(pos2(r.left() + 52.0, y + head.size().y + 2.0), body, *c.soft);
    }
    if resp.has_focus() {
        p.rect_stroke(track.expand(3.0), round, Stroke::new(2.0, *c.ink), StrokeKind::Outside);
    }
    let clicked = resp.clicked();
    resp.on_hover_cursor(CursorIcon::PointingHand);
    clicked
}

pub fn gradient(p: &Painter, r: Rect, top: Color32, low: Color32) {
    let mut m = Mesh::default();
    for (pos, c) in [(r.left_top(), top), (r.right_top(), top), (r.right_bottom(), low), (r.left_bottom(), low)] {
        m.colored_vertex(pos, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

/// Each provider's mark: a signal flag for its first letter, or a plain initial.
/// The flags are the international code flags C, O, G and D.
pub fn mark(p: &Painter, r: Rect, th: &Theme, who: Provider) {
    if th.shape.marks == Marks::Letters {
        p.rect_filled(r, th.round_small(), th.provider(who));
        p.text(r.center(), Align2::CENTER_CENTER, &who.name()[..1], th.bold(r.height() * 0.68), *th.colors.panel);
        return;
    }
    let (blue, red) = (Color32::from_rgb(23, 78, 148), Color32::from_rgb(201, 38, 45));
    let (yellow, white) = (Color32::from_rgb(250, 205, 51), Color32::WHITE);
    let across = |parts: &[(f32, Color32)]| {
        let total: f32 = parts.iter().map(|x| x.0).sum();
        let mut y = r.top();
        for (n, c) in parts {
            let next = y + r.height() * n / total;
            p.rect_filled(Rect::from_min_max(pos2(r.left(), y), pos2(r.right(), next)), 0.0, *c);
            y = next;
        }
    };
    match who {
        Provider::Claude => across(&[(1.0, blue), (1.0, white), (1.0, red), (1.0, white), (1.0, blue)]),
        Provider::Devin => across(&[(1.0, yellow), (2.0, blue), (1.0, yellow)]),
        Provider::Codex => {
            p.rect_filled(r, 0.0, yellow);
            p.add(Shape::convex_polygon(vec![r.left_top(), r.right_top(), r.right_bottom()], red, Stroke::NONE));
        }
        Provider::Gemini => {
            for i in 0..6 {
                let x = |k: i32| r.left() + r.width() * k as f32 / 6.0;
                let c = if i % 2 == 0 { yellow } else { blue };
                p.rect_filled(Rect::from_min_max(pos2(x(i), r.top()), pos2(x(i + 1), r.bottom())), 0.0, c);
            }
        }
    }
    p.rect_stroke(r, 0.0, Stroke::new(1.0, fade(*th.colors.ink, 0.65)), StrokeKind::Outside);
}

pub fn mark_ui(ui: &mut Ui, th: &Theme, who: Provider, h: f32) {
    let w = if th.shape.marks == Marks::Flags { h * 1.3 } else { h };
    let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    mark(ui.painter(), r, th, who);
}

/// Five cells, in the theme's own make.
pub fn gauge(p: &Painter, r: Rect, th: &Theme, left: f32, pace: Pace) {
    let c = th.pace(pace);
    let empty = mix(*th.colors.panel, *th.colors.line, 0.28);
    let n = filled(left);
    let gap = match th.shape.gauge {
        Gauge::Staff => 0.0,
        Gauge::Blocks => 2.0,
        _ => (r.width() * 0.018).clamp(1.5, 6.0),
    };
    let w = (r.width() - gap * 4.0) / 5.0;
    match th.shape.gauge {
        Gauge::Staff => {
            // One graduated board, filled exactly to the reading.
            p.rect_filled(r, 0.0, empty);
            let to = r.left() + r.width() * left / 100.0;
            p.rect_filled(Rect::from_min_max(r.min, pos2(to, r.bottom())), 0.0, c);
            for i in 1..20 {
                let x = r.left() + r.width() * i as f32 / 20.0;
                let (big, ink) = (i % 4 == 0, if x < to { *th.colors.panel } else { *th.colors.soft });
                if !big && r.width() < 110.0 {
                    continue;
                }
                let tall = if big { 1.0 } else { 0.38 };
                p.vline(x, r.bottom() - r.height() * tall..=r.bottom(), Stroke::new(if big { 1.5 } else { 1.0 }, fade(ink, 0.85)));
            }
            p.rect_stroke(r, 0.0, Stroke::new(1.0, *th.colors.ink), StrokeKind::Outside);
        }
        _ => {
            for i in 0..5 {
                let b = Rect::from_min_size(pos2(r.left() + i as f32 * (w + gap), r.top()), vec2(w, r.height()));
                let on = i < n;
                match th.shape.gauge {
                    Gauge::Logs => {
                        let round = CornerRadius::same((r.height() / 2.0) as u8);
                        if on {
                            p.rect_filled(b, round, c);
                            let end = pos2(b.right() - r.height() / 2.0, b.center().y);
                            if r.height() > 7.0 {
                                p.circle_filled(end, r.height() * 0.36, mix(c, *th.colors.ink, 0.45));
                                p.circle_stroke(end, r.height() * 0.17, Stroke::new(1.0, c));
                            }
                        } else {
                            p.rect_stroke(b, round, Stroke::new(1.0, mix(empty, *th.colors.line, 0.6)), StrokeKind::Inside);
                        }
                    }
                    Gauge::Blocks => {
                        p.rect_filled(b, 0.0, if on { c } else { empty });
                    }
                    _ => {
                        let round = CornerRadius::same((r.height() * 0.28).min(5.0) as u8);
                        p.rect_filled(b, round, if on { c } else { empty });
                    }
                }
            }
        }
    }
}

/// Fill the area between a line and the floor in the theme's style.
pub fn area(p: &Painter, line: &[Pos2], floor: f32, top: f32, th: &Theme, c: Color32) {
    if line.len() < 2 {
        return;
    }
    let strip = |from: &dyn Fn(f32) -> f32, to: &dyn Fn(f32) -> f32, a: Color32, b: Color32| {
        let mut m = Mesh::default();
        for q in line {
            m.colored_vertex(pos2(q.x, from(q.y)), a);
            m.colored_vertex(pos2(q.x, to(q.y).max(from(q.y))), b);
        }
        for i in 0..line.len() as u32 - 1 {
            m.add_triangle(i * 2, i * 2 + 1, i * 2 + 2);
            m.add_triangle(i * 2 + 1, i * 2 + 2, i * 2 + 3);
        }
        p.add(m);
    };
    match th.shape.chart {
        Fill::Fade => strip(&|y| y, &|_| floor, fade(c, 0.38), fade(c, 0.04)),
        Fill::Flat => strip(&|y| y, &|_| floor, fade(c, 0.16), fade(c, 0.16)),
        Fill::Bands => {
            // Depth tints, as on a chart: a deeper blue for every twenty points.
            for i in 0..5 {
                let low = floor - (floor - top) * i as f32 / 5.0;
                strip(&|y| y.min(low), &|_| low, fade(c, 0.085), fade(c, 0.085));
            }
        }
        Fill::Hatch => {
            strip(&|y| y, &|_| floor, fade(c, 0.10), fade(c, 0.10));
            let (x0, x1) = (line[0].x, line[line.len() - 1].x);
            let height = |x: f32| -> f32 {
                let i = line.partition_point(|q| q.x <= x).clamp(1, line.len() - 1);
                let (a, b) = (line[i - 1], line[i]);
                a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x).max(0.01)).clamp(0.0, 1.0)
            };
            let mut x = x0;
            while x < x1 {
                let y = height(x);
                // Down to the left at 45 degrees until the floor or the edge.
                let run = (floor - y).min(x - x0).max(0.0);
                p.line_segment([pos2(x, y), pos2(x - run, y + run)], Stroke::new(1.0, fade(c, 0.55)));
                x += 6.0;
            }
        }
    }
}

pub fn dashed(p: &Painter, a: Pos2, b: Pos2, st: Stroke, dash: f32, gap: f32) {
    p.extend(Shape::dashed_line(&[a, b], st, dash, gap));
}

/// A small box of text that stays inside `inside`.
pub fn flag_note(p: &Painter, at: Pos2, inside: Rect, th: &Theme, s: &str) {
    let g = p.layout_no_wrap(s.to_owned(), th.body(12.0), *th.colors.ink);
    let size = g.size() + vec2(12.0, 6.0);
    let mut r = Rect::from_min_size(at, size);
    r = r.translate(vec2((inside.right() - r.right()).min(0.0), (inside.bottom() - r.bottom()).min(0.0)));
    r = r.translate(vec2((inside.left() - r.left()).max(0.0), (inside.top() - r.top()).max(0.0)));
    p.rect(r, th.round_small(), *th.colors.raised, Stroke::new(1.0, *th.colors.line), StrokeKind::Inside);
    p.galley(r.min + vec2(6.0, 3.0), g, *th.colors.ink);
}

pub fn swatch(ui: &mut Ui, c: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(11.0, 14.0), Sense::hover());
    ui.painter().rect_filled(Rect::from_center_size(r.center(), Vec2::splat(10.0)), 1.0, c);
}

/// Round numbers for an axis: the step that gives two to four lines.
pub fn nice_step(top: f64) -> f64 {
    if top <= 0.0 {
        return 1.0;
    }
    let raw = top / 3.0;
    let mag = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0].iter().map(|k| k * mag).find(|s| *s >= raw).unwrap_or(mag * 10.0)
}
