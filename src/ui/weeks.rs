//! Is this week unusual? One bar for every finished window, all on the same scale.

use super::App;
use super::chart::{self, Curve};
use super::widgets::*;
use crate::model::*;
use eframe::egui::{Align2, Rect, Sense, StrokeKind, Ui, pos2, vec2};

pub fn show(ui: &mut Ui, app: &mut App, s: &Snapshot) {
    let th = app.th.clone();
    let k = &th.colors;
    let at = now();
    ui.add_space(4.0);
    para(ui, "How much was used by renewal", th.bold(21.0), *k.ink);
    para(ui, "A triangle marks one that ran out. A dotted cap means at least that much. Click a bar to see how it went.", th.body(14.0), *k.soft);
    ui.add_space(8.0);
    let top = chart::shared_top(s);
    for a in &s.accounts {
        let n = a.history.past.len();
        let picked = app.week.get(&a.cfg.id).copied().or((n > 0).then_some(1));
        let w = ui.available_width();
        let wide = w > 760.0;
        let tall = if n == 0 { 76.0 } else if wide { 196.0 } else { 346.0 };
        let (r, _) = ui.allocate_exact_size(vec2(w, tall), Sense::hover());
        let p = ui.painter().clone();
        p.rect(r, th.round(), *k.panel, th.edge(), StrokeKind::Inside);
        let x = r.left() + 14.0;
        mark(&p, Rect::from_center_size(pos2(x + 11.0, r.top() + 21.0), vec2(22.0, 17.0)), &th, a.cfg.provider);
        let name = text(&p, pos2(x + 31.0, r.top() + 21.0), Align2::LEFT_CENTER, &a.cfg.name, th.bold(16.0), *k.ink);
        if n == 0 {
            text(&p, pos2(x, r.top() + 50.0), Align2::LEFT_CENTER, "Nothing finished yet. Highwater adds a bar each time this one renews.", th.body(13.5), *k.soft);
            continue;
        }
        let last: Vec<&PastWindow> = a.history.past.iter().rev().take(8).collect();
        let out = last.iter().filter(|w| w.ran_out).count();
        let noun = a.reading.as_ref().map_or("week", |r| r.main.noun());
        let many = if last.len() == 1 { noun.to_owned() } else { format!("{} {noun}s", last.len()) };
        let words = if out == 0 { format!("Never ran out in the last {many}") } else { format!("Ran out in {out} of the last {many}") };
        text(&p, pos2(name.right() + 14.0, r.top() + 22.0), Align2::LEFT_CENTER, words, th.body(13.5), *k.soft);
        let bars_w = if wide { (w - 42.0) * 0.52 } else { w - 28.0 };
        let bars = Rect::from_min_size(pos2(x, r.top() + 40.0), vec2(bars_w, 146.0));
        if let Some(b) = chart::past_bars(ui, bars, &th, a, picked) {
            app.week.insert(a.cfg.id.clone(), b);
        }
        let curve = if wide {
            Rect::from_min_max(pos2(bars.right() + 18.0, r.top() + 40.0), r.max - vec2(12.0, 26.0))
        } else {
            Rect::from_min_size(pos2(x, bars.bottom() + 6.0), vec2(w - 28.0, 118.0))
        };
        if let Some(b) = picked.filter(|b| *b <= n) {
            let past = &a.history.past[n - b];
            let c = Curve { account: a, activity: &s.activity, at, back: b as f32, bar_top: top, show_session: false, small: false };
            chart::curve(ui, curve, &th, &c);
            let how = if past.ran_out { "ran out before renewal" } else if past.reset_early { "reset early" } else { "made it to renewal" };
            text(&p, pos2(curve.left(), curve.bottom() + 6.0), Align2::LEFT_TOP, format!("To {}: {:.0}% used, {how}", local(past.end).format("%B %-d"), past.used), th.aside(13.0), *k.soft);
        }
    }
}
