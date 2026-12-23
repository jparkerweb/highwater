//! Sharing: a picture or a few lines of text. Never which account, never a project name, unless
//! it is the Details view, which copies exactly what's on screen.

use super::activity::bars_in;
use super::chart::steps;
use super::widgets::*;
use super::{App, scene};
use crate::cli::filled;
use crate::model::*;
use crate::theme::{SceneKind, fade};
use eframe::egui::{self, Align2, Color32, ColorImage, Id, Modal, Rect, Sense, StrokeKind, Ui, pos2, vec2};
use std::sync::{Arc, Mutex};

pub enum What {
    Card(String),
    Stretch { from: i64, to: i64, only: Option<String> },
    View,
}

pub struct Share {
    pub what: What,
    /// The picture's place in the window, once drawn.
    area: Option<Rect>,
    shot: Arc<Mutex<Option<ColorImage>>>,
    asked: bool,
    save: bool,
}

impl Share {
    fn new(what: What) -> Self {
        Self { what, area: None, shot: Arc::default(), asked: false, save: false }
    }
    pub fn card(id: String) -> Self {
        Self::new(What::Card(id))
    }
    pub fn stretch(from: i64, to: i64, only: Option<String>) -> Self {
        Self::new(What::Stretch { from, to, only })
    }
    /// The whole Details screen as it stands.
    pub fn view() -> Self {
        Self::new(What::View)
    }
}

fn cut(img: &ColorImage, r: Rect, ppp: f32) -> ColorImage {
    let whole = Rect::from_min_size(pos2(0.0, 0.0), vec2(img.width() as f32 / ppp, img.height() as f32 / ppp));
    img.region(&r.intersect(whole), Some(ppp))
}

impl App {
    pub fn sharing(&mut self, ctx: &egui::Context, s: &Snapshot, page: Rect) {
        let Some(mut share) = self.share.take() else { return };
        let ppp = ctx.pixels_per_point();
        let done = share.shot.lock().unwrap().take();
        if let Some(img) = done {
            let img = cut(&img, share.area.unwrap_or(page), ppp);
            if share.save {
                let dir = dirs::picture_dir().or_else(dirs::home_dir).unwrap_or_default();
                let path = dir.join(format!("highwater-{}.png", local(now()).format("%Y%m%d-%H%M%S")));
                let ok = image::save_buffer(&path, img.as_raw(), img.width() as u32, img.height() as u32, image::ColorType::Rgba8);
                self.say(if ok.is_ok() { "Saved to your Pictures folder" } else { "The picture couldn't be saved" });
            } else {
                ctx.copy_image(img);
                self.say("Picture copied");
            }
            return;
        }
        let snap = |share: &mut Share, ctx: &egui::Context| {
            if !share.asked {
                share.asked = true;
                let slot = share.shot.clone();
                let again = ctx.clone();
                ctx.request_screenshot(move |img| {
                    *slot.lock().unwrap() = Some((*img).clone());
                    again.request_repaint();
                });
            }
        };
        if matches!(share.what, What::View) {
            snap(&mut share, ctx);
            self.share = Some(share);
            return;
        }
        let th = self.th.clone();
        let mut keep = true;
        let m = Modal::new(Id::unique("share")).frame(th.panel().inner_margin(16.0)).show(ctx, |ui| {
            ui.set_width(520.0f32.min(page.width() - 60.0));
            label(ui, "Share", th.bold(18.0), *th.colors.ink);
            let r = picture(ui, self, s, &share.what);
            share.area = Some(r);
            ui.add_space(8.0);
            para(ui, "Says which AI it is, never which account or project.", th.aside(13.5), *th.colors.soft);
            ui.horizontal(|ui| {
                if button(ui, &th, "Copy picture", true).clicked() {
                    snap(&mut share, ctx);
                }
                if button(ui, &th, "Save picture", false).clicked() {
                    share.save = true;
                    snap(&mut share, ctx);
                }
                if button(ui, &th, "Copy as text", false).clicked() {
                    ctx.copy_text(words(s, &share.what, now()));
                    self.say("Text copied");
                    keep = false;
                }
                if button(ui, &th, "Close", false).clicked() {
                    keep = false;
                }
            });
        });
        if keep && !m.should_close() {
            self.share = Some(share);
        }
    }
}

struct Facts<'a> {
    title: String,
    who: Vec<&'a Account>,
    from: i64,
    to: i64,
    sum: Tokens,
}

fn facts<'a>(s: &'a Snapshot, what: &What, at: i64) -> Facts<'a> {
    let (from, to, only) = match what {
        What::Stretch { from, to, only } => (*from, *to, only.clone()),
        What::Card(id) => (at - DAY, at, Some(id.clone())),
        What::View => (at - DAY, at, None),
    };
    let who: Vec<&Account> = s.accounts.iter().filter(|a| only.as_ref().is_none_or(|o| *o == a.cfg.id)).collect();
    let ids: Vec<u32> = who.iter().filter_map(|a| s.activity.id(&a.cfg.id)).collect();
    let mut sum = Tokens::default();
    s.activity.between(from, to).iter().filter(|b| ids.contains(&b.key.account)).for_each(|b| sum.add(&b.t));
    // The provider's name, not the account's: that one is private.
    let title = if who.len() == 1 { who[0].cfg.provider.name().to_owned() } else { "All my agents".into() };
    Facts { title, who, from, to, sum }
}

fn picture(ui: &mut Ui, app: &mut App, s: &Snapshot, what: &What) -> Rect {
    let th = app.th.clone();
    let k = &th.colors;
    let at = now();
    let f = facts(s, what, at);
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 270.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect(r, 0.0, *k.panel, egui::Stroke::new(2.0, *k.ink), StrokeKind::Inside);
    let band = Rect::from_min_size(r.min + vec2(2.0, 2.0), vec2(w - 4.0, 96.0));
    let one = (f.who.len() == 1).then(|| f.who[0]);
    let left = one.and_then(Account::left);
    if th.shape.scene != SceneKind::None {
        let v = scene::View { left: left.unwrap_or(70.0) / 100.0, burn: 0.45, at: app.sky(at), t: app.clock, worked: 0.45 * app.clock, grey: false, seed: 5 };
        scene::paint(&p, band, &th, &v);
    } else {
        p.rect_filled(band, 0.0, *k.accent);
    }
    let x = r.left() + 20.0;
    let y = band.bottom() + 16.0;
    if let Some(a) = one {
        mark(&p, Rect::from_min_size(pos2(x, y), vec2(23.0, 18.0)), &th, a.cfg.provider);
    }
    text(&p, pos2(x + if one.is_some() { 32.0 } else { 0.0 }, y + 9.0), Align2::LEFT_CENTER, &f.title, th.bold(17.0), *k.ink);
    let span = if f.to >= at - 60 { format!("last {}", long_span(f.to - f.from)) } else { format!("{} to {}", when(f.from, at), when(f.to, at)) };
    text(&p, pos2(r.right() - 20.0, y + 9.0), Align2::RIGHT_CENTER, span, th.body(13.5), *k.soft);
    let big = text(&p, pos2(x, y + 24.0), Align2::LEFT_TOP, count(f.sum.all()), th.figures(46.0), *k.ink);
    text(&p, pos2(x, big.bottom()), Align2::LEFT_TOP, format!("tokens, {}", mix_words(&f.sum)), th.body(13.5), *k.soft);
    let n = bars_in(((f.to - f.from) / HOUR).max(1)).min(32);
    let ids: Vec<u32> = f.who.iter().filter_map(|a| s.activity.id(&a.cfg.id)).collect();
    let mut bars = vec![0u64; n];
    for id in ids {
        for (b, t) in bars.iter_mut().zip(steps(&s.activity, Some(id), f.from, f.to, n, false)) {
            *b += t.all();
        }
    }
    let top = bars.iter().copied().max().unwrap_or(1).max(1) as f32;
    let plot = Rect::from_min_max(pos2(r.left() + w * 0.56, y + 34.0), pos2(r.right() - 20.0, r.bottom() - 46.0));
    let bw = plot.width() / n as f32;
    let color = one.map_or(*k.accent, |a| th.provider(a.cfg.provider));
    for (i, v) in bars.iter().enumerate().filter(|(_, v)| **v > 0) {
        let h = plot.height() * *v as f32 / top;
        p.rect_filled(Rect::from_min_size(pos2(plot.left() + i as f32 * bw, plot.bottom() - h), vec2((bw - 2.0).max(1.0), h)), 0.0, color);
    }
    p.hline(plot.x_range(), plot.bottom(), egui::Stroke::new(1.0, fade(*k.line, 0.8)));
    let foot = r.bottom() - 25.0;
    if let (Some(a), Some(l)) = (one, left) {
        gauge(&p, Rect::from_min_size(pos2(x, foot - 7.0), vec2(120.0, 14.0)), &th, l, a.pace(at));
        let noun = a.reading.as_ref().map_or("week", |r| r.main.noun());
        text(&p, pos2(x + 131.0, foot), Align2::LEFT_CENTER, format!("{l:.0}% of the {noun} left"), th.bold(13.5), *k.ink);
    }
    text(&p, pos2(r.right() - 20.0, foot), Align2::RIGHT_CENTER, if s.sample { "Highwater, sample data" } else { "Highwater" }, th.body(13.0), *k.soft);
    let _: Color32 = color;
    r
}

fn mix_words(t: &Tokens) -> String {
    let all = t.all().max(1) as f32;
    format!("{:.0}% re-read, {:.1}% new, {:.1}% out", t.cached as f32 / all * 100.0, (t.input + t.written) as f32 / all * 100.0, t.output as f32 / all * 100.0)
}

pub fn words(s: &Snapshot, what: &What, at: i64) -> String {
    let f = facts(s, what, at);
    let n = 12;
    let ids: Vec<u32> = f.who.iter().filter_map(|a| s.activity.id(&a.cfg.id)).collect();
    let mut bars = vec![0u64; n];
    for id in ids {
        for (b, t) in bars.iter_mut().zip(steps(&s.activity, Some(id), f.from, f.to, n, false)) {
            *b += t.all();
        }
    }
    let top = bars.iter().copied().max().unwrap_or(0).max(1) as f32;
    let tower: String = bars.iter().map(|v| ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][((*v as f32 / top) * 7.0).round() as usize]).collect();
    let mut t = format!("{} · {} to {}\n{} tokens\n{tower}\n{}", f.title, when(f.from, at), if f.to >= at - 60 { "now".into() } else { when(f.to, at) }, count(f.sum.all()), mix_words(&f.sum));
    if let [a] = f.who[..] {
        if let Some(l) = a.left() {
            let c = match a.pace(at) {
                Pace::Plenty => "🟦",
                Pace::Steady => "🟩",
                Pace::Tight => "🟨",
                Pace::Critical => "🟥",
                Pace::Unknown => "⬜",
            };
            let noun = a.reading.as_ref().map_or("week", |r| r.main.noun());
            t += &format!("\n{}{} {l:.0}% of the {noun} left", c.repeat(filled(l)), "⬛".repeat(5 - filled(l)));
        }
    }
    t
}
