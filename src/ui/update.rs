//! The window behind the new-version button: update now, or steps for doing it by hand.

use super::App;
use super::widgets::*;
use crate::sources::updates;
use crate::store::Motion;
use crate::theme::Theme;
use crate::update::{Job, Kind, State, kind};
use eframe::egui::{self, Color32, Id, Key, Modal, Modifiers, ProgressBar, Role, ScrollArea, Sense, StrokeKind, Ui, WidgetInfo, vec2};
use std::sync::Arc;

pub struct Window {
    /// The new version.
    version: String,
    kind: Kind,
    pub job: Arc<Job>,
}

/// What was chosen in the window.
#[derive(PartialEq, Debug)]
enum Act {
    Start,
    Cancel,
    Later,
}

impl Window {
    pub fn new(version: String, ctx: &egui::Context) -> Self {
        Self::with(version, kind(), State::Offer, ctx)
    }

    fn with(version: String, kind: Kind, state: State, ctx: &egui::Context) -> Self {
        let ctx = ctx.clone();
        Self { version, kind, job: Job::new(state, move || ctx.request_repaint()) }
    }

    /// One of its views, for pictures.
    pub fn view(name: &str, ctx: &egui::Context) -> Self {
        let (kind, state) = match name {
            "downloading" => (Kind::Installed, State::Downloading { got: 9_400_000, total: Some(24_800_000) }),
            "unsized" => (Kind::Installed, State::Downloading { got: 9_400_000, total: None }),
            "checking" => (Kind::Installed, State::Checking),
            "installing" => (Kind::Installed, State::Installing),
            "failed" => (Kind::Installed, State::Manual { reason: "The download doesn't match the release's checksum, so it was deleted.".into() }),
            "zip" => (Kind::Zip, State::Offer),
            "macos" => (Kind::Mac, State::Offer),
            "linux" => (Kind::Linux, State::Offer),
            _ => (Kind::Installed, State::Offer),
        };
        Self::with("9.9.9".into(), kind, state, ctx)
    }
}

/// How to update by hand, in order.
fn steps(kind: Kind) -> Vec<String> {
    let file = match kind {
        Kind::Installed => {
            return vec![
                "Open the release page.".into(),
                "Download the file ending in -setup.exe.".into(),
                "Run it. It closes Highwater and replaces it.".into(),
            ];
        }
        Kind::Zip => "-windows-x64.zip",
        Kind::Mac => "-macos-arm64.tar.gz, or -macos-x64.tar.gz for a Mac with an Intel chip",
        Kind::Linux => "-linux-x64.tar.gz",
    };
    vec![
        format!("Open the release page and download the file ending in {file}."),
        "Quit Highwater from its tray menu.".into(),
        "Unpack the download, and put its highwater and tide over the old ones.".into(),
        "Open Highwater.".into(),
    ]
}

fn megabytes(n: u64) -> String {
    format!("{:.1}", n as f64 / 1e6)
}

impl App {
    /// Draw the update window, if it is open.
    pub fn updating(&mut self, ctx: &egui::Context) {
        let Some(w) = &self.update else { return };
        if !self.update_fits() {
            return;
        }
        let act = show(ctx, &self.th, w, self.cfg.motion != Motion::Still);
        match act {
            Some(Act::Start) => w.job.start(&w.version),
            Some(Act::Cancel) => w.job.cancel(),
            Some(Act::Later) => self.update = None,
            None => {}
        }
    }

    /// Never over the setup screen or sample data, except for pictures of the window itself.
    fn update_fits(&self) -> bool {
        self.start.update.is_some() || !(self.setup.is_some() || self.cfg.sample || self.start.sample)
    }

    /// Tell a running update whether the person can see it.
    pub fn tell_update(&self, ctx: &egui::Context) {
        if let Some(w) = &self.update {
            let small = ctx.input(|i| i.viewport().minimized == Some(true));
            w.job.show(!self.hidden && !small && self.update_fits());
        }
    }
}

fn show(ctx: &egui::Context, th: &Theme, w: &Window, lively: bool) -> Option<Act> {
    let k = &th.colors;
    let state = w.job.state();
    let by_hand = w.kind != Kind::Installed || matches!(state, State::Manual { .. });
    let room = ctx.content_rect().size() - vec2(60.0, 60.0);
    let mut act = None;
    let m = Modal::new(Id::unique("update")).frame(th.panel().inner_margin(16.0)).show(ctx, |ui| {
        ui.set_width(420.0f32.min(room.x));
        ScrollArea::vertical().max_height(room.y).show(ui, |ui| match &state {
            _ if by_hand => {
                let reason = if let State::Manual { reason } = &state { reason } else { "" };
                act = by_hand_view(ui, th, w, reason);
            }
            State::Downloading { got, total } => {
                title(ui, th, &format!("Downloading version {}", w.version));
                bar(ui, th, *got, *total, lively);
                ui.add_space(10.0);
                if button(ui, th, "Cancel", false).clicked() {
                    act = Some(Act::Cancel);
                }
            }
            State::Checking => {
                title(ui, th, &format!("Updating to version {}", w.version));
                para(ui, "Checking the download.", th.body(14.0), *k.soft);
            }
            State::Installing => {
                title(ui, th, &format!("Updating to version {}", w.version));
                para(ui, "Starting the installer. Highwater closes, then opens again.", th.body(14.0), *k.soft);
            }
            State::Offer | State::Manual { .. } => {
                title(ui, th, &format!("Version {} is out", w.version));
                para(ui, format!("You have version {}.", updates::CURRENT), th.body(14.0), *k.soft);
                para(ui, "Highwater will close and open again. Your settings and history stay.", th.body(14.0), *k.soft);
                if link(ui, th, "What's new").clicked() {
                    let _ = open::that_detached(updates::page(&w.version));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if button(ui, th, "Update now", true).clicked() {
                        act = Some(Act::Start);
                    }
                    if button(ui, th, "Later", false).clicked() {
                        act = Some(Act::Later);
                    }
                });
            }
        });
    });
    match state {
        _ if by_hand => act.or_else(|| m.should_close().then_some(Act::Later)),
        State::Offer => act.or_else(|| m.should_close().then_some(Act::Later)),
        // Only Escape: a stray click beside the window shouldn't throw a download away.
        State::Downloading { .. } => {
            act.or_else(|| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)).then_some(Act::Cancel))
        }
        _ => None,
    }
}

fn title(ui: &mut Ui, th: &Theme, words: &str) {
    para(ui, words, th.bold(18.0), *th.colors.ink);
    ui.add_space(6.0);
}

fn by_hand_view(ui: &mut Ui, th: &Theme, w: &Window, reason: &str) -> Option<Act> {
    let k = &th.colors;
    if reason.is_empty() {
        title(ui, th, &format!("Version {} is out", w.version));
        para(ui, format!("You have version {}. To update:", updates::CURRENT), th.body(14.0), *k.soft);
    } else {
        title(ui, th, "The update didn't finish");
        para(ui, reason, th.body(14.0), *k.ink);
        para(ui, "You can update by hand:", th.body(14.0), *k.soft);
    }
    ui.add_space(4.0);
    for (i, step) in steps(w.kind).iter().enumerate() {
        ui.horizontal_top(|ui| {
            label(ui, format!("{}.", i + 1), th.bold(14.0), *k.accent);
            para(ui, step, th.body(14.0), *k.ink);
        });
    }
    ui.add_space(4.0);
    para(ui, "Your settings and history are kept in another folder, so they stay.", th.body(14.0), *k.soft);
    if w.kind == Kind::Zip {
        para(ui, "Or run the file ending in -setup.exe instead. After that, Highwater can install new versions for you.", th.body(14.0), *k.soft);
    }
    ui.add_space(8.0);
    let mut act = None;
    ui.horizontal_wrapped(|ui| {
        if button(ui, th, "Open the release page", true).clicked() {
            let _ = open::that_detached(updates::page(&w.version));
        }
        if button(ui, th, "Later", false).clicked() {
            act = Some(Act::Later);
        }
    });
    act
}

/// How far the download is, or only that it is moving when nobody knows how big it is.
fn bar(ui: &mut Ui, th: &Theme, got: u64, total: Option<u64>, lively: bool) {
    let k = &th.colors;
    let words = match total {
        Some(all) => format!("{} of {} MB", megabytes(got.min(all)), megabytes(all)),
        None => format!("{} MB so far", megabytes(got)),
    };
    if let Some(all) = total {
        let part = (got as f64 / all as f64).min(1.0) as f32;
        ui.add(ProgressBar::new(part).desired_height(14.0).corner_radius(th.round_small()).fill(*k.accent));
    } else {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
        resp.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, &words));
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        p.rect(r, th.round_small(), *k.ground, th.hair(), StrokeKind::Inside);
        let turn = if lively { (ui.input(|i| i.time) * 0.6).fract() as f32 } else { 0.5 };
        let wide = r.width() * 0.25;
        let x = egui::lerp(r.left() - wide..=r.right(), turn);
        p.rect(egui::Rect::from_min_size(egui::pos2(x, r.top()), vec2(wide, r.height())), th.round_small(), *k.accent, egui::Stroke::new(0.0, Color32::TRANSPARENT), StrokeKind::Inside);
        if lively {
            ui.ctx().request_repaint_after(super::FRAME);
        }
    }
    ui.add_space(2.0);
    para(ui, words, th.body(14.0), *k.soft);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Shelf;

    #[test]
    fn every_kind_of_copy_has_its_own_steps() {
        let file = |k: Kind| steps(k).join(" ");
        assert!(file(Kind::Installed).contains("-setup.exe"));
        assert!(!file(Kind::Installed).contains("Unpack"), "the installer does it all");
        for (kind, ending) in [(Kind::Zip, "-windows-x64.zip"), (Kind::Mac, "-macos-arm64.tar.gz"), (Kind::Linux, "-linux-x64.tar.gz")] {
            let all = steps(kind);
            assert!(all[0].contains(ending), "{kind:?}");
            assert!(all[1].starts_with("Quit") && all[2].starts_with("Unpack") && all[3].starts_with("Open"), "{kind:?}");
            assert!(!all.join(" ").contains("setup.exe"), "{kind:?}");
        }
    }

    /// What pressing Escape does in one of the views.
    fn escape(view: &str) -> Option<Act> {
        let ctx = egui::Context::default();
        let shelf = Shelf::load();
        shelf.install_fonts(&ctx);
        let th = shelf.get("");
        let w = Window::view(view, &ctx);
        let press = egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        let mut act = None;
        for events in [vec![], vec![press]] {
            let input = egui::RawInput { events, ..Default::default() };
            ctx.run_ui(input, |ui| act = show(ui.ctx(), &th, &w, false)).textures_delta.clear();
        }
        act
    }

    #[test]
    fn escape_leaves_or_cancels_but_never_stops_the_installer() {
        for view in ["offer", "failed", "zip", "macos", "linux"] {
            assert_eq!(escape(view), Some(Act::Later), "{view}");
        }
        assert_eq!(escape("downloading"), Some(Act::Cancel));
        assert_eq!(escape("checking"), None);
        assert_eq!(escape("installing"), None);
    }
}
