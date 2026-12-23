//! The window: what is open, which theme is on, and the pieces that live beside it.

pub mod activity;
pub mod chart;
pub mod details;
pub mod graphics;
pub mod monitor;
pub mod now;
pub mod scene;
pub mod settings;
pub mod setup;
pub mod share;
pub mod tray;
pub mod update;
pub mod weeks;
pub mod widgets;

use crate::model::*;
use crate::sources;
use crate::store::{Config, Motion};
use crate::theme::{Shelf, Theme};
use crate::worker::{self, Cmd, Shared};
use eframe::egui::{self, Align2, CentralPanel, CursorIcon, Frame, Panel, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, ViewportCommand, ViewportId, pos2, vec2};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use widgets::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Now,
    Activity,
    Details,
    Weeks,
    Settings,
    /// Monitors in a row, only for pictures.
    Sheet,
}

/// How the app was started.
#[derive(Default, Clone)]
pub struct Start {
    pub screenshot: Option<PathBuf>,
    pub tab: Option<Tab>,
    pub theme: Option<String>,
    pub sample: bool,
    /// Start in the tray, without a window.
    pub quiet: bool,
    /// Print how long drawing takes.
    pub measure: bool,
    /// Look at Details as ribbons, or with a card to share, in a picture.
    pub flow: bool,
    pub share: bool,
    /// Pretend it is this hour, for pictures of the scenery.
    pub hour: Option<i64>,
    /// Everything this much larger, for sharp pictures.
    pub zoom: Option<f32>,
    pub wait: Option<u32>,
    /// A size was asked for, so the window never fits itself.
    pub fixed: bool,
    /// Open on the setup screen, for pictures. Nothing is saved.
    pub setup: bool,
    /// Open one view of the update window, for pictures.
    pub update: Option<String>,
}

/// The smallest window.
pub const LEAST: [f32; 2] = [460.0, 480.0];
/// Height of the bar along the top.
const BAR: f32 = 52.0;
/// Room around every page.
const PAGE: egui::Margin = egui::Margin { left: 18, right: 14, top: 10, bottom: 18 };

/// The page's scroll bar sits in the margin on the right and takes no width of its own. If it did,
/// a page could be too tall only without the bar, and the bar would come and go without end.
fn page_scroll() -> egui::style::ScrollStyle {
    let solid = egui::style::ScrollStyle::solid();
    egui::style::ScrollStyle {
        floating: true,
        floating_allocated_width: 0.0,
        // Always there at its full width, as a solid bar is.
        floating_width: solid.bar_width,
        dormant_background_opacity: 1.0,
        active_background_opacity: 1.0,
        interact_background_opacity: 1.0,
        dormant_handle_opacity: 1.0,
        active_handle_opacity: 1.0,
        interact_handle_opacity: 1.0,
        ..solid
    }
}

/// How long after asking for a size the window may still be getting there.
const SETTLE: Duration = Duration::from_millis(800);
/// How long a new window may settle in by itself before anything has been asked of it.
const GRACE: Duration = Duration::from_secs(2);

/// The window fitting itself to the Now page, until it is sized by hand.
#[derive(Default)]
struct Fit {
    off: bool,
    begun: Option<Instant>,
    asked: Option<(egui::Vec2, Instant)>,
    /// The window has reached the size last asked for.
    landed: bool,
    /// The size the window last had by our doing (or before we first asked).
    seen: Option<egui::Vec2>,
    /// How tall the Now page was when last drawn.
    page: f32,
}

fn close(a: egui::Vec2, b: egui::Vec2) -> bool {
    (a - b).length() <= 1.5
}

impl Fit {
    /// Follow the window's size: false, for good, once it is sized by hand, maximized or full screen.
    fn watch(&mut self, size: egui::Vec2, held: bool, now: Instant) -> bool {
        if self.off {
            return false;
        }
        // Ours: the new window settling in just after it opens, or the window on its way to the
        // size asked for, until it gets there. Anything else is a hand on the edge, however slowly
        // it moves, since `seen` only follows our own changes.
        let begun = *self.begun.get_or_insert(now);
        let ours = match self.asked {
            None => now.duration_since(begun) < GRACE,
            Some((a, at)) => {
                let there = close(a, size);
                let ours = there || (!self.landed && now.duration_since(at) < SETTLE);
                self.landed |= there;
                ours
            }
        };
        if held || (!ours && self.seen.is_some_and(|seen| !close(seen, size))) {
            self.off = true;
            return false;
        }
        if ours {
            self.seen = Some(size);
        }
        true
    }

    /// Whether `want` is worth asking for: not when it is already what was last asked.
    fn ask(&mut self, want: egui::Vec2, size: egui::Vec2, now: Instant) -> bool {
        if close(want, self.asked.map_or(size, |(a, _)| a)) {
            return false;
        }
        self.asked = Some((want, now));
        self.landed = false;
        true
    }
}

/// Add the found accounts not on the list yet and say how many. Those already there are left
/// as they are, so one that was switched off stays off.
fn add_new(have: &mut Vec<AccountCfg>, found: Vec<AccountCfg>) -> usize {
    let before = have.len();
    for a in found {
        if !have.iter().any(|x| x.id == a.id) {
            have.push(a);
        }
    }
    have.len() - before
}

/// The shortest time between two pictures while something moves under the hand.
pub const FRAME: Duration = Duration::from_millis(12);

struct Shot {
    path: PathBuf,
    frames: u32,
    need: u32,
    begun: Instant,
    asked: bool,
}

struct Moving {
    id: u64,
    from: Pos2,
    start: HashMap<u64, [f32; 2]>,
}

pub struct App {
    pub shared: Shared,
    pub cfg: Config,
    pub shelf: Shelf,
    pub th: Arc<Theme>,
    /// A theme being changed, shown before it is saved.
    pub preview: Option<Arc<Theme>>,
    applied: Option<Arc<Theme>>,
    pub tab: Tab,
    /// How far back each card's chart is: shown, and heading for.
    pub back: HashMap<String, (f32, f32)>,
    pub week: HashMap<String, usize>,
    pub act: activity::State,
    pub detail: details::State,
    pub set: settings::State,
    /// The setup screen, while it takes the place of the page.
    pub setup: Option<setup::Draft>,
    pub share: Option<share::Share>,
    /// The update window, while it is open.
    pub update: Option<update::Window>,
    moving: Option<Moving>,
    tray: Option<tray::Tray>,
    asks: tray::Asks,
    tray_seen: Option<(Vec<u8>, String)>,
    toast: Option<(String, Instant)>,
    pub clock: f32,
    ticked: Instant,
    checked: Instant,
    burns: HashMap<String, (f32, f32, f32)>,
    shot: Option<Shot>,
    start: Start,
    leaving: bool,
    hidden: bool,
    frames: (u64, Duration),
    fit: Fit,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, start: Start) -> Self {
        let mut cfg = Config::load();
        if start.sample {
            cfg.sample = true;
        }
        add_new(&mut cfg.accounts, sources::discover());
        if !start.sample && !start.setup {
            cfg.save();
        }
        let shelf = Shelf::load();
        shelf.install_fonts(&cc.egui_ctx);
        if let Some(z) = start.zoom {
            cc.egui_ctx.set_zoom_factor(z.clamp(0.5, 4.0));
        }
        let ctx = cc.egui_ctx.clone();
        let shared = worker::start(cfg.clone(), move || ctx.request_repaint());
        let asks: tray::Asks = Arc::default();
        if start.screenshot.is_none() {
            let (asks, ctx) = (asks.clone(), cc.egui_ctx.clone());
            crate::quit::listen(move || tray::push(&asks, &ctx, tray::Ask::Quit));
            // Only Windows downloads updates.
            if cfg!(windows) {
                std::thread::spawn(crate::update::sweep);
            }
        }
        let tray = (cfg.tray && start.screenshot.is_none()).then(|| tray::Tray::new(&cc.egui_ctx, asks.clone())).flatten();
        let th = shelf.get(&cfg.day_theme);
        Self {
            shared,
            shelf,
            th,
            preview: None,
            applied: None,
            tab: start.tab.unwrap_or(Tab::Now),
            back: HashMap::new(),
            week: HashMap::new(),
            act: Default::default(),
            detail: details::State::with(if start.flow { details::Body::Flow } else { details::Body::Table }),
            set: Default::default(),
            setup: start.setup.then(|| setup::Draft::new(false)),
            share: start.share.then(|| share::Share::card("claude".into())),
            update: start.update.as_deref().map(|view| update::Window::view(view, &cc.egui_ctx)),
            moving: None,
            hidden: start.quiet && tray.is_some(),
            tray,
            asks,
            tray_seen: None,
            toast: None,
            clock: 0.0,
            ticked: Instant::now(),
            checked: Instant::now(),
            burns: HashMap::new(),
            shot: start.screenshot.clone().map(|path| Shot {
                path, frames: 0, need: start.wait.unwrap_or(120), begun: Instant::now(), asked: false,
            }),
            start,
            leaving: false,
            frames: Default::default(),
            fit: Default::default(),
            cfg,
        }
    }

    pub fn save(&mut self) {
        // Started with sample data, or to picture setup, only for this once: keep that out of the settings.
        if !self.start.sample && !self.start.setup {
            self.cfg.save();
        }
        self.shared.send(Cmd::Config(Box::new(self.cfg.clone())));
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }

    pub fn find_accounts(&mut self) {
        let n = add_new(&mut self.cfg.accounts, sources::discover());
        self.say(match n {
            0 => "Nothing new found".to_owned(),
            1 => "Found one more account".into(),
            n => format!("Found {n} more accounts"),
        });
        self.save();
        self.shared.send(Cmd::Refresh);
    }

    pub fn reload_themes(&mut self, ctx: &egui::Context) {
        let fonts = self.shelf.fonts.clone();
        self.shelf = Shelf::load();
        if self.shelf.fonts != fonts {
            self.shelf.install_fonts(ctx);
        }
        self.preview = None;
    }

    /// The time the scenery shows.
    pub fn sky(&self, at: i64) -> i64 {
        self.start.hour.map_or(at, |h| day_start(at) + h * HOUR)
    }

    /// Keep pictures moving, as much as the person likes.
    pub fn animate(&self, ctx: &egui::Context, lively: bool) {
        let ms = match (self.cfg.motion, lively) {
            (Motion::Still, _) => return,
            (Motion::Full, true) => 33,
            (Motion::Full, false) => 66,
            (Motion::Calm, _) => 125,
        };
        ctx.request_repaint_after(Duration::from_millis(ms));
    }

    /// How busy an account's agents were in the last 20 minutes, from 0 to 1, eased,
    /// and that added up over the animation's seconds (see `scene::View::worked`).
    pub fn burn(&mut self, s: &Snapshot, id: &str, at: i64) -> (f32, f32) {
        let me = s.activity.id(id);
        let n: u64 = s.activity.between(at - 1200, at).iter().filter(|b| Some(b.key.account) == me).map(|b| b.t.all()).sum();
        // Ten thousand tokens barely stir the water; thirty million is flat out.
        let want = if n < 1000 { 0.0 } else { (((n as f32).log10() - 4.0) / 3.5).clamp(0.04, 1.0) };
        let slot = self.burns.entry(id.to_owned()).or_insert((want, self.clock, 0.0));
        let dt = (self.clock - slot.1).clamp(0.0, 0.2);
        slot.0 += (want - slot.0) * (dt * 1.5).min(1.0);
        slot.1 = self.clock;
        slot.2 += slot.0 * dt;
        (slot.0, slot.2)
    }

    fn pick_theme(&mut self, ctx: &egui::Context) {
        let night = self.cfg.follow_system && ctx.system_theme() == Some(egui::Theme::Dark);
        let id = if self.tab == Tab::Settings && self.cfg.follow_system && self.set.page == settings::Page::Look {
            // Show the one being chosen, whatever the computer is set to.
            if self.set_night() { &self.cfg.night_theme } else { &self.cfg.day_theme }
        } else if night {
            &self.cfg.night_theme
        } else {
            &self.cfg.day_theme
        };
        let id = self.start.theme.as_ref().unwrap_or(id);
        self.th = self.preview.clone().unwrap_or_else(|| self.shelf.get(id));
        if self.applied.as_ref().is_none_or(|a| !Arc::ptr_eq(a, &self.th)) {
            self.th.apply(ctx);
            self.applied = Some(self.th.clone());
        }
    }

    fn update_tray(&mut self, ctx: &egui::Context, s: &Snapshot) {
        if self.cfg.tray && self.tray.is_none() && self.shot.is_none() {
            self.tray = tray::Tray::new(ctx, self.asks.clone());
            self.tray_seen = None;
        } else if !self.cfg.tray {
            self.tray = None;
        }
        let Some(t) = &mut self.tray else { return };
        let at = crate::model::now();
        let dark = cfg!(windows) || ctx.system_theme() != Some(egui::Theme::Light);
        let look = (tray::draw(&self.cfg, &self.th, s, at, dark), tray::tip(s, at));
        if self.tray_seen.as_ref() != Some(&look) {
            t.set(look.0.clone(), &look.1);
            self.tray_seen = Some(look);
        }
    }

    fn header(&mut self, ui: &mut Ui, s: &Snapshot) {
        let th = self.th.clone();
        let k = &th.colors;
        let bar = ui.max_rect();
        let mid = bar.center().y;
        let p = ui.painter().clone();
        let x = bar.left() + 18.0;
        logo(&p, Rect::from_center_size(pos2(x + 13.0, mid), vec2(26.0, 26.0)), &th);
        let narrow = bar.width() < 700.0;
        let mut left = x + 36.0;
        if !narrow {
            left = text(&p, pos2(left, mid), Align2::LEFT_CENTER, "Highwater", th.bold(18.0), *k.ink).right();
        }
        left += 22.0;
        // Setup is finished or cancelled before going anywhere else.
        let setting_up = self.setup.is_some();
        let tabs = [(Tab::Now, "Now"), (Tab::Activity, "Activity"), (Tab::Details, "Details"), (Tab::Weeks, "Past"), (Tab::Settings, "Settings")];
        for (tab, name) in tabs.into_iter().filter(|_| !setting_up) {
            let on = self.tab == tab;
            let font = th.bold(14.5);
            let w = width(&p, name, font.clone()) + 22.0;
            let r = Rect::from_min_max(pos2(left, bar.top()), pos2(left + w, bar.bottom()));
            left += w;
            let resp = ui.interact(r, ui.scope_id().with(name), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, name));
            if resp.hovered() && !on {
                p.rect_filled(r.shrink2(vec2(2.0, 9.0)), th.round_small(), crate::theme::mix(*k.raised, *k.ink, 0.08));
            }
            if resp.has_focus() {
                p.rect_stroke(r.shrink2(vec2(2.0, 9.0)), th.round_small(), Stroke::new(2.0, *k.ink), StrokeKind::Inside);
            }
            text(&p, r.center(), Align2::CENTER_CENTER, name, font, if on { *k.ink } else { *k.soft });
            if on {
                p.rect_filled(Rect::from_min_max(pos2(r.left() + 11.0, r.bottom() - 4.0), pos2(r.right() - 11.0, r.bottom())), 0.0, *k.accent);
            }
            if resp.clicked() {
                self.tab = tab;
            }
            resp.on_hover_cursor(CursorIcon::PointingHand);
        }
        // Read again, then the way out of the sample or to a new version.
        let mut right = bar.right() - 16.0;
        let r = Rect::from_center_size(pos2(right - 13.0, mid), vec2(28.0, 28.0));
        let resp = ui.interact(r, ui.scope_id().with("refresh"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Read again now"));
        if resp.hovered() || resp.has_focus() {
            p.rect_filled(r, th.round_small(), crate::theme::mix(*k.raised, *k.ink, 0.1));
        }
        let busy = (s.reading || s.scanning) && !s.sample;
        let turn = if busy { self.clock * 4.0 } else { 0.0 };
        spinner(&p, r.center(), 6.5, turn, *k.ink);
        if busy {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        if resp.clicked() {
            self.shared.send(Cmd::Refresh);
        }
        resp.on_hover_text(if busy { "Reading" } else { "Read again now" }).on_hover_cursor(CursorIcon::PointingHand);
        right -= 38.0;
        let words = match (&s.newer, narrow) {
            _ if setting_up => None,
            _ if s.sample => Some(if narrow { "Sample" } else { "Sample data. Use my own" }.to_owned()),
            (Some(_), true) => Some("Update".into()),
            (Some(v), false) => Some(format!("Version {v} is out")),
            (None, _) => None,
        };
        if let Some(words) = &words {
            let w = width(&p, words, th.bold(13.0)) + 20.0;
            if right - w > left + 8.0 {
                let r = Rect::from_min_max(pos2(right - w, mid - 13.0), pos2(right, mid + 13.0));
                let resp = ui.interact(r, ui.scope_id().with("notice"), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
                p.rect(r, th.round_small(), if resp.hovered() { *k.accent } else { *k.panel }, Stroke::new(1.2, *k.accent), StrokeKind::Inside);
                text(&p, r.center(), Align2::CENTER_CENTER, words, th.bold(13.0), if resp.hovered() { *k.on_accent } else { *k.accent });
                if resp.clicked() {
                    if s.sample {
                        self.start.sample = false;
                        self.cfg.sample = false;
                        self.save();
                    } else if let Some(v) = &s.newer {
                        self.update = Some(update::Window::new(v.clone(), ui.ctx()));
                    }
                }
                resp.on_hover_cursor(CursorIcon::PointingHand);
            }
        }
        p.hline(bar.x_range(), bar.bottom(), Stroke::new(th.shape.border.max(1.0), *k.line));
    }

    fn picture(&mut self, ctx: &egui::Context, s: &Snapshot) {
        let Some(shot) = &mut self.shot else { return };
        shot.frames += 1;
        ctx.request_repaint_after(FRAME);
        // Give the first reading a moment, so the picture shows numbers and not a wait.
        let settled = !(s.reading || s.scanning) || shot.begun.elapsed() > Duration::from_secs(20);
        if shot.frames < shot.need || !settled || shot.asked {
            return;
        }
        shot.asked = true;
        let path = shot.path.clone();
        let again = ctx.clone();
        ctx.request_screenshot(move |img| {
            if let Some(d) = path.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let saved = image::save_buffer(&path, img.as_raw(), img.width() as u32, img.height() as u32, image::ColorType::Rgba8);
            if let Err(e) = saved {
                eprintln!("The picture couldn't be saved: {e}");
            }
            again.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
            again.request_repaint();
        });
    }

    /// Everything under the bar along the top.
    fn page(&mut self, ui: &mut Ui, s: &Snapshot) {
        CentralPanel::default().frame(Frame::new().fill(*self.th.colors.ground)).show(ui, |ui| {
            let setting_up = self.setup.is_some();
            let salt = if setting_up { u8::MAX } else { self.tab as u8 };
            ui.spacing_mut().scroll = page_scroll();
            let out = ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show(ui, |ui| {
                Frame::new().inner_margin(PAGE).show(ui, |ui| match self.tab {
                    _ if setting_up => setup::show(ui, self, s),
                    Tab::Now => now::show(ui, self, s),
                    Tab::Activity => activity::show(ui, self, s),
                    Tab::Details => details::show(ui, self, s),
                    Tab::Weeks => weeks::show(ui, self, s),
                    Tab::Settings => settings::show(ui, self, s),
                    Tab::Sheet if !s.accounts.is_empty() => monitor::sheet(ui, self, s),
                    Tab::Sheet => {}
                });
            });
            if self.tab == Tab::Now && !setting_up {
                self.fit.page = out.content_size.y;
            }
        });
    }

    /// Size the window to the Now page, and stop for good once it is sized by hand.
    fn fit_window(&mut self, ctx: &egui::Context, s: &Snapshot) {
        let (size, screen, held, small) = ctx.input(|i| {
            let v = i.viewport();
            (v.inner_rect.map(|r| r.size()), v.monitor_size, v.maximized == Some(true) || v.fullscreen == Some(true), v.minimized == Some(true))
        });
        // Out of sight (minimized, or in the tray): leave it be.
        let Some(size) = size.filter(|_| !small && !self.hidden) else { return };
        if !self.fit.watch(size, held, Instant::now()) {
            return;
        }
        if self.start.fixed || self.setup.is_some() || self.tab != Tab::Now || s.accounts.is_empty() || self.fit.page <= 0.0 {
            return;
        }
        let rows = now::rows(self.cfg.layout, s.accounts.len(), f32::INFINITY);
        let want = now::window_for(s.accounts.len(), rows, size, self.fit.page, screen);
        if self.fit.ask(want, size, Instant::now()) {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::InnerSize(want));
        }
    }

    /// Opened by the picture check, whose window must stay out of the way.
    fn quiet_check(&self) -> bool {
        self.shot.is_some()
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let dt = self.ticked.elapsed().as_secs_f32().min(0.25);
        self.ticked = Instant::now();
        if self.cfg.motion != Motion::Still {
            self.clock += dt * if self.cfg.motion == Motion::Calm { 0.5 } else { 1.0 };
        }
        if self.checked.elapsed() > Duration::from_secs(2) {
            self.checked = Instant::now();
            if self.shelf.changed() && self.preview.is_none() {
                self.reload_themes(ctx);
            }
        }
        self.pick_theme(ctx);
        let s = self.shared.get();
        self.update_tray(ctx, &s);
        let asks: Vec<tray::Ask> = std::mem::take(&mut *self.asks.lock().unwrap());
        for a in asks {
            match a {
                tray::Ask::Open => {
                    self.hidden = false;
                    for c in [ViewportCommand::Visible(true), ViewportCommand::Minimized(false), ViewportCommand::Focus] {
                        ctx.send_viewport_cmd_to(ViewportId::ROOT, c);
                    }
                }
                tray::Ask::Refresh => self.shared.send(Cmd::Refresh),
                tray::Ask::Quit => {
                    self.leaving = true;
                    ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
                }
            }
        }
        self.tell_update(ctx);
        if self.hidden && !self.cfg.monitors.is_empty() {
            // The monitors are drawn from here, so keep going without the main window.
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::RequestPaintWhileHidden);
        }
        ctx.request_repaint_after(Duration::from_secs(if self.hidden { 5 } else { 2 }));
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let begun = Instant::now();
        let s = self.shared.get();
        if ui.input(|i| i.viewport().close_requested()) && !self.leaving && !self.quiet_check() {
            if self.cfg.keep_in_tray && self.tray.is_some() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                self.hidden = true;
                self.tell_update(&ctx);
                if crate::store::load::<bool>("told.json").is_none() {
                    crate::store::save("told.json", &true);
                    crate::alerts::show("Highwater is still running", "Find it beside the clock. Quit from its menu, or change this in Settings.");
                }
            }
        }
        let sample = self.cfg.sample || self.start.sample;
        if self.setup.is_none() && setup::due(self.cfg.setup_done, self.cfg.accounts.len(), sample, self.shot.is_some()) {
            self.setup = Some(setup::Draft::new(false));
        }
        let th = self.th.clone();
        let page = ui.max_rect();
        Panel::top("bar").exact_size(BAR).show_separator_line(false).frame(Frame::new().fill(*th.colors.raised)).show(ui, |ui| self.header(ui, &s));
        self.page(ui, &s);
        self.fit_window(&ctx, &s);
        self.sharing(&ctx, &s, page);
        self.updating(&ctx);
        if let Some((words, at)) = &self.toast {
            if at.elapsed() > Duration::from_millis(2600) {
                self.toast = None;
            } else {
                let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("toast")));
                let g = p.layout_no_wrap(words.clone(), th.bold(14.0), *th.colors.panel);
                let r = Rect::from_center_size(pos2(page.center().x, page.bottom() - 40.0), g.size() + vec2(32.0, 18.0));
                p.rect_filled(r, th.round(), *th.colors.ink);
                p.galley(r.min + vec2(16.0, 9.0), g, *th.colors.panel);
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
        if !self.quiet_check() {
            self.monitors(&ctx, &s);
        }
        self.picture(&ctx, &s);
        if self.start.measure {
            self.frames.0 += 1;
            self.frames.1 += begun.elapsed();
            if self.frames.0 % 60 == 0 {
                eprintln!(
                    "{} frames, {:.2} ms each for the screen, {:.2} ms with drawing it",
                    self.frames.0,
                    self.frames.1.as_secs_f64() * 1000.0 / self.frames.0 as f64,
                    frame.info().cpu_usage.unwrap_or(0.0) * 1000.0
                );
            }
        }
    }

    fn on_exit(&mut self) {
        // First, so a download can't finish and start the installer while the rest is saved.
        if let Some(w) = &self.update {
            w.job.leave();
        }
        self.shared.quit();
        crate::quit::done();
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        self.th.colors.ground.to_normalized_gamma_f32()
    }
}

/// The app's own mark: a tide staff standing in water.
pub fn logo(p: &egui::Painter, r: Rect, th: &Theme) {
    let k = &th.colors;
    let c = r.center();
    p.circle_filled(c, r.width() / 2.0, *k.ink);
    let w = r.width();
    let staff = Rect::from_center_size(c - vec2(0.0, w * 0.04), vec2(w * 0.2, w * 0.62));
    p.rect_filled(staff, 0.0, *k.raised);
    for i in 0..3 {
        let y = staff.top() + staff.height() * (i as f32 * 2.0 + 1.0) / 6.0;
        let x = if i % 2 == 0 { staff.left() } else { staff.center().x };
        p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(staff.width() / 2.0, staff.height() / 6.0)), 0.0, *k.ink);
    }
    let y = c.y + w * 0.1;
    for (dy, dim) in [(0.0, 1.0), (w * 0.14, 0.75)] {
        let pts: Vec<Pos2> = (0..=16)
            .map(|i| {
                let u = i as f32 / 16.0;
                let half = (0.25 - ((y + dy - c.y) / w).powi(2)).max(0.0).sqrt() * w * 0.9;
                pos2(c.x - half + u * half * 2.0, y + dy + (u * 12.5).sin() * w * 0.035)
            })
            .collect();
        p.line(pts, Stroke::new(w * 0.075, crate::theme::mix(*k.ink, *k.raised, dim)));
    }
}

fn spinner(p: &egui::Painter, c: Pos2, r: f32, turn: f32, ink: egui::Color32) {
    let at = |a: f32| c + vec2(a.cos(), a.sin()) * r;
    let (from, sweep) = (turn - 0.6, 5.0f32);
    p.line((0..=20).map(|i| at(from + sweep * i as f32 / 20.0)).collect(), Stroke::new(1.8, ink));
    let end = from + sweep;
    let tip = at(end);
    let along = vec2(-end.sin(), end.cos());
    let out = vec2(end.cos(), end.sin());
    p.add(egui::Shape::convex_polygon(vec![tip + along * 4.2, tip + out * 3.4 - along * 1.0, tip - out * 3.4 - along * 1.0], ink, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: &str, name: &str, forgotten_at: Option<i64>) -> AccountCfg {
        AccountCfg { id: id.into(), provider: Provider::Claude, name: name.into(), short: String::new(), home: None, in_tray: true, forgotten_at }
    }

    #[test]
    fn looking_again_adds_only_what_is_new() {
        let mut have = vec![account("b", "Work", None), account("a", "Claude", Some(5))];
        let found = vec![account("a", "Claude", None), account("b", "Claude", None), account("c", "OpenAI", None)];
        assert_eq!(add_new(&mut have, found.clone()), 1);
        // Order and names are the person's own, and a switched-off account stays off.
        assert_eq!(have, [account("b", "Work", None), account("a", "Claude", Some(5)), account("c", "OpenAI", None)]);
        assert_eq!(add_new(&mut have, found), 0);
    }

    /// The page used to get narrower when its scroll bar came, which could make it short enough
    /// not to need one: the bar went, the page grew, and the two swapped places without end.
    #[test]
    fn the_scroll_bar_never_moves_the_page() {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = App::new(&cc, Start { sample: true, screenshot: Some("unused.png".into()), ..Default::default() });
        app.setup = None;
        app.tab = Tab::Now;
        app.cfg.layout = crate::store::Layout::Automatic;
        let s = crate::sample::snapshot(now());
        let mut time = 0.0;
        let mut draw = |app: &mut App, w: f32, h: f32| {
            time += 0.05;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))), time: Some(time), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                app.pick_theme(ui.ctx());
                app.page(ui, &s);
            });
            out.textures_delta.clear();
            app.fit.page
        };
        for w in (460..1300).step_by(6) {
            let w = w as f32;
            let mut tall = 0.0;
            for _ in 0..4 {
                tall = draw(&mut app, w, 5000.0);
            }
            // Just too short for the page, so the bar is needed.
            for n in 0..16 {
                let got = draw(&mut app, w, tall - 1.0);
                assert!((got - tall).abs() < 0.5, "{w} wide, frame {n}: the page went from {tall} to {got} tall");
            }
        }
    }

    const START: egui::Vec2 = vec2(1120.0, 850.0);

    /// A fit that has asked for `want` at `at`.
    fn asked(want: egui::Vec2, at: Instant) -> Fit {
        let mut f = Fit::default();
        assert!(f.watch(START, false, at));
        assert!(f.ask(want, START, at));
        f
    }

    #[test]
    fn the_window_settling_in_is_not_a_hand() {
        let (mut f, t) = (Fit::default(), Instant::now());
        for size in [START, vec2(1100.0, 830.0), vec2(1180.0, 900.0)] {
            assert!(f.watch(size, false, t + GRACE / 2));
        }
        assert!(f.watch(vec2(1180.0, 900.0), false, t + GRACE * 3));
    }

    #[test]
    fn a_hand_before_the_first_fit_still_counts() {
        // Sized by hand on another tab, or while the accounts are still being found.
        let (mut f, t) = (Fit::default(), Instant::now());
        assert!(f.watch(START, false, t));
        assert!(!f.watch(vec2(900.0, 700.0), false, t + GRACE * 2));
        assert!(!f.watch(vec2(900.0, 700.0), false, t + GRACE * 3), "and it stays off");
    }

    #[test]
    fn a_quick_drag_right_after_a_fit_still_counts() {
        let t = Instant::now();
        let want = vec2(764.0, 990.0);
        let mut f = asked(want, t);
        assert!(f.watch(want, false, t + SETTLE / 4));
        assert!(!f.watch(vec2(820.0, 990.0), false, t + SETTLE / 2));
    }

    #[test]
    fn our_own_resize_keeps_fitting() {
        let t = Instant::now();
        let want = vec2(764.0, 990.0);
        let mut f = asked(want, t);
        assert!(f.watch(vec2(900.0, 900.0), false, t + SETTLE / 4));
        assert!(f.watch(want, false, t + SETTLE / 2));
        assert!(f.watch(want, false, t + SETTLE * 10));
        // The same size again is not asked for twice; a new one is.
        assert!(!f.ask(want, want, t + SETTLE * 10));
        assert!(f.ask(vec2(764.0, 700.0), want, t + SETTLE * 10));
    }

    #[test]
    fn a_size_the_system_holds_back_is_not_a_hand() {
        let t = Instant::now();
        let mut f = asked(vec2(764.0, 2000.0), t);
        let held_back = vec2(764.0, 1040.0);
        assert!(f.watch(held_back, false, t + SETTLE / 2));
        assert!(f.watch(held_back, false, t + SETTLE * 10));
        assert!(!f.ask(vec2(764.0, 2000.0), held_back, t + SETTLE * 10));
    }

    #[test]
    fn a_hand_on_the_edge_stops_it_for_good() {
        let t = Instant::now();
        let want = vec2(764.0, 990.0);
        let mut f = asked(want, t);
        assert!(f.watch(want, false, t + SETTLE / 2));
        assert!(!f.watch(vec2(900.0, 990.0), false, t + SETTLE * 2));
        assert!(!f.watch(want, false, t + SETTLE * 3), "and it stays off");
    }

    #[test]
    fn a_slow_drag_is_still_a_hand() {
        let t = Instant::now();
        let want = vec2(764.0, 990.0);
        let mut f = asked(want, t);
        assert!(f.watch(want, false, t + SETTLE / 2));
        let mut on = true;
        for i in 1..=5 {
            on = f.watch(want + vec2(i as f32, 0.0), false, t + SETTLE * 2 + SETTLE * i);
        }
        assert!(!on);
    }

    #[test]
    fn maximized_or_full_screen_stops_it() {
        let t = Instant::now();
        let mut f = asked(vec2(764.0, 990.0), t);
        assert!(!f.watch(vec2(1920.0, 1040.0), true, t + SETTLE / 4));
        assert!(!f.watch(vec2(764.0, 990.0), false, t + SETTLE * 4));
    }
}
