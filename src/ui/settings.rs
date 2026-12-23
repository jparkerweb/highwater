//! Settings, grouped by what you want to do.

use super::widgets::*;
use super::{App, scene};
use crate::model::*;
use crate::sources;
use crate::store::{Layout, Motion, TrayLook, data_dir, themes_dir};
use crate::theme::{self, Fill, Gauge, Ink, Marks, SceneKind, Theme, mix};
use crate::worker::Cmd;
use eframe::egui::{self, Align, Align2, Color32, CursorIcon, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Look,
    Accounts,
    Readings,
    Alerts,
    Agents,
    Privacy,
    About,
}

const PAGES: [(Page, &str); 7] = [
    (Page::Look, "Look and themes"),
    (Page::Accounts, "Accounts"),
    (Page::Readings, "Readings"),
    (Page::Alerts, "Alerts"),
    (Page::Agents, "Terminal and agents"),
    (Page::Privacy, "What stays private"),
    (Page::About, "About"),
];

const INDEPENDENT: &str = "Highwater is an independent app, not made by or connected to Anthropic, OpenAI, Google or Cognition. Their names belong to them.";

pub struct State {
    pub page: Page,
    night: bool,
    /// The person's theme while they change it.
    edit: Option<Theme>,
    unsaved: bool,
    folder: String,
    folder_for: Provider,
    sure: bool,
    login: Option<bool>,
    /// The theme waiting for the person to confirm it should be deleted.
    drop: Option<(String, std::path::PathBuf)>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            page: Page::Look, night: false, edit: None, unsaved: false, folder: String::new(),
            folder_for: Provider::Claude, sure: false, login: None, drop: None,
        }
    }
}

impl App {
    /// True while the dark-mode theme is the one being chosen.
    pub fn set_night(&self) -> bool {
        self.set.night
    }
}

pub fn show(ui: &mut Ui, app: &mut App, s: &Snapshot) {
    let th = app.th.clone();
    ui.add_space(4.0);
    let wide = ui.available_width() > 720.0;
    if !wide {
        ui.horizontal_wrapped(|ui| {
            for (p, name) in PAGES {
                if super::activity::chip(ui, &th, name, app.set.page == p) {
                    app.set.page = p;
                }
            }
        });
        ui.add_space(10.0);
        return page(ui, app, s);
    }
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(178.0, 0.0), egui::Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (p, name) in PAGES {
                let on = app.set.page == p;
                let (r, resp) = ui.allocate_exact_size(vec2(178.0, 32.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, name));
                let c = &th.colors;
                if on || resp.hovered() || resp.has_focus() {
                    ui.painter().rect_filled(r, th.round_small(), if on { *c.panel } else { mix(*c.ground, *c.panel, 0.5) });
                }
                text(ui.painter(), r.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, name, if on { th.bold(14.0) } else { th.body(14.0) }, *c.ink);
                if resp.clicked() {
                    app.set.page = p;
                }
                resp.on_hover_cursor(CursorIcon::PointingHand);
            }
        });
        ui.add_space(16.0);
        ui.vertical(|ui| {
            th.panel().inner_margin(20.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                page(ui, app, s);
            });
        });
    });
}

fn head(ui: &mut Ui, th: &Theme, title: &str, about: &str) {
    para(ui, title, th.bold(20.0), *th.colors.ink);
    if !about.is_empty() {
        para(ui, about, th.body(14.0), *th.colors.soft);
    }
    ui.add_space(10.0);
}

fn sub(ui: &mut Ui, th: &Theme, title: &str) {
    ui.add_space(14.0);
    label(ui, title, th.bold(15.0), *th.colors.ink);
    ui.add_space(2.0);
}

fn page(ui: &mut Ui, app: &mut App, s: &Snapshot) {
    match app.set.page {
        Page::Look => look(ui, app),
        Page::Accounts => accounts(ui, app, s),
        Page::Readings => readings(ui, app, s),
        Page::Alerts => alerts(ui, app, s),
        Page::Agents => agents(ui, app),
        Page::Privacy => privacy(ui, app),
        Page::About => about(ui, app),
    }
}

fn look(ui: &mut Ui, app: &mut App) {
    let th = app.th.clone();
    let k = &th.colors;
    head(ui, &th, "Pick a theme", "A theme changes the colours, typeface, gauges, charts and scenery everywhere, monitors included.");
    if switch(ui, &th, &mut app.cfg.follow_system, "Change with the computer's light and dark mode", "Choose one theme for each.") {
        app.save();
    }
    if app.cfg.follow_system {
        ui.add_space(4.0);
        choose(ui, &th, &mut app.set.night, &[(false, "For light mode"), (true, "For dark mode")]);
    } else {
        app.set.night = false;
    }
    ui.add_space(8.0);
    // The theme in use: a saved one that has gone falls back, and its stand-in is the one marked.
    let saved = if app.set.night { &app.cfg.night_theme } else { &app.cfg.day_theme };
    let current = app.shelf.get(saved).id.clone();
    // One picture to a row: light, dark, creative. The person's own come after, three to a row.
    let list = app.shelf.all.clone();
    let find = |id: &str| list.iter().find(|t| t.id == id);
    let own: Vec<_> = list.iter().filter(|t| !theme::FAMILIES.iter().any(|(_, ids)| ids.contains(&t.id.as_str()))).map(Some).collect();
    let mut rows: Vec<(&str, Vec<_>)> = theme::FAMILIES.iter().map(|(name, ids)| (*name, ids.iter().map(|id| find(id)).collect())).collect();
    rows.extend(own.chunks(3).enumerate().map(|(i, c)| (if i == 0 { "Your own" } else { "" }, c.to_vec())));
    let gap = 10.0;
    let w = (ui.available_width() - gap * 2.0) / 3.0;
    let mut take = None;
    let (heads, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    for (i, what) in ["Light", "Dark", "Creative"].into_iter().enumerate() {
        text(ui.painter(), pos2(heads.left() + (w + gap) * i as f32, heads.center().y), Align2::LEFT_CENTER, what, th.body(13.0), *k.faint);
    }
    for (name, row) in rows {
        if !name.is_empty() {
            label(ui, name, th.bold(15.0), *k.ink);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for t in row {
                match t {
                    Some(t) if swatch_card(ui, app, &th, t, w, t.id == current) => take = Some(t.id.clone()),
                    Some(_) => {}
                    // A built-in theme replaced by a broken file leaves its place empty.
                    None => {
                        ui.allocate_exact_size(vec2(w, 150.0), Sense::hover());
                    }
                }
            }
        });
        ui.add_space(8.0);
    }
    if let Some(id) = take {
        let slot = if app.set.night { &mut app.cfg.night_theme } else { &mut app.cfg.day_theme };
        *slot = id;
        app.set.edit = None;
        app.save();
    }
    for (id, why) in app.shelf.broken.clone() {
        para(ui, format!("The theme file \"{id}\" has a problem: {why}"), th.body(13.5), *k.critical);
    }
    let chosen = app.shelf.get(&current);
    ui.horizontal_wrapped(|ui| {
        if button(ui, &th, "Make my own from this", true).clicked() {
            match theme::copy_of(&chosen, &format!("My {}", chosen.name.trim_start_matches("My "))) {
                Ok(id) => {
                    app.reload_themes(ui.ctx());
                    let slot = if app.set.night { &mut app.cfg.night_theme } else { &mut app.cfg.day_theme };
                    *slot = id;
                    app.set.edit = None;
                    app.save();
                }
                Err(_) => app.say("The theme folder couldn't be written to"),
            }
        }
        if button(ui, &th, "Open the themes folder", false).clicked() {
            let _ = std::fs::create_dir_all(themes_dir());
            let _ = open::that_detached(themes_dir());
        }
        if let Some(f) = &chosen.file {
            if button(ui, &th, "Delete this theme", false).clicked() {
                app.set.drop = Some((chosen.id.clone(), f.clone()));
            }
        }
    });
    // Gone this frame: skip the editor, which would hold on to the deleted theme.
    let deleted = app.set.drop.is_some() && confirm_delete(ui.ctx(), app);
    if chosen.file.is_some() && !deleted {
        editor(ui, app, &chosen);
    } else if chosen.file.is_none() {
        para(ui, "Your own copy can be changed right here. Theme files made by others go in the themes folder and show up by themselves.", th.aside(13.5), *k.soft);
    }

    sub(ui, &th, "Movement");
    let mut m = app.cfg.motion;
    if choose(ui, &th, &mut m, &[(Motion::Full, "Lively"), (Motion::Calm, "Calm"), (Motion::Still, "Still")]) {
        app.cfg.motion = m;
        app.save();
    }
    sub(ui, &th, "First screen");
    let mut l = app.cfg.layout;
    if choose(ui, &th, &mut l, &[(Layout::Automatic, "Automatic"), (Layout::Cards, "Cards"), (Layout::Rows, "Rows")]) {
        app.cfg.layout = l;
        app.save();
    }
    ui.add_space(6.0);
    let mut changed = switch(ui, &th, &mut app.cfg.show_session, "Show the 5-hour session on charts", "Its own mark and percentage beside the main line.");
    changed |= switch(ui, &th, &mut app.cfg.show_cost, "Show what the tokens would cost at API rates", "A comparison, not a bill. Only for models with a known public price.");

    sub(ui, &th, "Beside the clock");
    changed |= switch(ui, &th, &mut app.cfg.tray, "Show an icon in the tray or menu bar", "Rest the pointer on it for every account, click it to open Highwater.");
    if app.cfg.tray {
        let mut t = app.cfg.tray_look;
        if choose(ui, &th, &mut t, &[(TrayLook::Cells, "Cells"), (TrayLook::Number, "Lowest number"), (TrayLook::Stacked, "Stacked bars")]) {
            app.cfg.tray_look = t;
            changed = true;
        }
        changed |= switch(ui, &th, &mut app.cfg.tray_mono, "One colour", "Leave out the pace colours.");
        changed |= switch(ui, &th, &mut app.cfg.keep_in_tray, "Keep running when the window closes", "Alerts and monitors carry on. Quit from the icon's menu.");
    }
    let state = *app.set.login.get_or_insert_with(|| launcher().is_some_and(|l| l.is_enabled().unwrap_or(false)));
    let mut on = state;
    if switch(ui, &th, &mut on, "Open when I sign in to this computer", "") {
        let ok = launcher().is_some_and(|l| if on { l.enable().is_ok() } else { l.disable().is_ok() });
        app.set.login = Some(if ok { on } else { state });
        if !ok {
            app.say("The computer didn't allow that change");
        }
    }
    if changed {
        app.save();
    }
}

/// Asks before a theme file is deleted, then deletes it and picks the usual theme in its place.
/// True once it is deleted.
fn confirm_delete(ctx: &egui::Context, app: &mut App) -> bool {
    let Some((id, file)) = app.set.drop.clone() else { return false };
    let th = app.th.clone();
    let name = app.shelf.all.iter().find(|t| t.id == id).map_or(id.clone(), |t| t.name.clone());
    let (mut keep, mut gone) = (true, false);
    let m = egui::Modal::new(egui::Id::unique("delete-theme")).frame(th.panel().inner_margin(16.0)).show(ctx, |ui| {
        ui.set_width(380.0);
        label(ui, format!("Delete {name}?"), th.bold(18.0), *th.colors.ink);
        ui.add_space(6.0);
        para(ui, "Its file is removed from the themes folder. This can't be undone.", th.body(14.0), *th.colors.soft);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if button(ui, &th, "Keep it", true).clicked() {
                keep = false;
            }
            if button(ui, &th, "Delete", false).clicked() {
                gone = true;
            }
        });
    });
    if gone {
        app.set.drop = None;
        if theme::remove(&file).is_err() {
            app.say("The theme file couldn't be deleted");
            return false;
        }
        app.set.edit = None;
        app.set.unsaved = false;
        app.reload_themes(ctx);
        // A file can stand in for a built-in theme of the same name, which is still there afterwards.
        if !app.shelf.all.iter().any(|t| t.id == id) {
            let usual = crate::store::Config::default();
            if app.cfg.day_theme == id {
                app.cfg.day_theme = usual.day_theme;
            }
            if app.cfg.night_theme == id {
                app.cfg.night_theme = usual.night_theme;
            }
        }
        app.save();
        app.say("Theme deleted");
        return true;
    }
    if !keep || m.should_close() {
        app.set.drop = None;
    }
    false
}

fn launcher() -> Option<auto_launch::AutoLaunch> {
    let exe = std::env::current_exe().ok()?;
    auto_launch::AutoLaunchBuilder::new().set_app_name("Highwater").set_app_path(exe.to_str()?).set_args(&["--quiet"]).build().ok()
}

/// A theme shown in its own colours.
fn swatch_card(ui: &mut Ui, app: &App, now_th: &Theme, t: &Theme, w: f32, on: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(w, 150.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, &t.name));
    if !ui.is_rect_visible(r) {
        return resp.clicked();
    }
    let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(r.expand(3.0)));
    let c = &t.colors;
    p.rect_filled(r, t.round(), *c.ground);
    let inner = r.shrink(8.0);
    p.rect(inner, t.round(), *c.panel, t.edge(), StrokeKind::Inside);
    let pic = Rect::from_min_size(inner.min + vec2(t.shape.border, t.shape.border), vec2(inner.width() - t.shape.border * 2.0, 58.0));
    if t.shape.scene == SceneKind::None {
        area(&p, &[pic.left_top() + vec2(0.0, 8.0), pic.center(), pic.right_bottom() - vec2(0.0, 12.0)], pic.bottom(), pic.top(), t, *c.plenty);
        p.line(vec![pic.left_top() + vec2(0.0, 8.0), pic.center(), pic.right_bottom() - vec2(0.0, 12.0)], Stroke::new(2.0, *c.plenty));
    } else {
        // Always at mid-morning here, so themes can be compared at any hour.
        let hour = day_start(crate::model::now()) + if t.dark { 17 * HOUR } else { 10 * HOUR };
        let v = scene::View { left: 0.66, burn: 0.35, at: hour, t: app.clock * 0.6, worked: 0.35 * app.clock * 0.6, grey: false, seed: 4 };
        scene::paint(&p, pic, t, &v);
    }
    let y = pic.bottom() + 9.0;
    let x = inner.left() + 11.0;
    let n = text(&p, pos2(x, y - 3.0), Align2::LEFT_TOP, "66%", t.figures(25.0), *c.plenty);
    let bar = Rect::from_min_max(pos2(n.right() + 11.0, n.center().y - 5.0), pos2(inner.right() - 11.0, n.center().y + 5.0));
    gauge(&p, bar, t, 66.0, Pace::Plenty);
    text(&p, pos2(x, inner.bottom() - 15.0), Align2::LEFT_CENTER, fit(&p, &t.name, &t.bold(14.0), inner.width() - 22.0), t.bold(14.0), *c.ink);
    if on || resp.hovered() || resp.has_focus() {
        let st = Stroke::new(if on { 3.0 } else { 1.5 }, if on { *now_th.colors.accent } else { *now_th.colors.ink });
        p.rect_stroke(r, now_th.round_small(), st, StrokeKind::Inside);
    }
    let clicked = resp.clicked();
    resp.on_hover_text(&t.about).on_hover_cursor(CursorIcon::PointingHand);
    clicked
}

fn editor(ui: &mut Ui, app: &mut App, chosen: &Theme) {
    let th = app.th.clone();
    let mut t = match app.set.edit.take() {
        Some(t) if t.id == chosen.id => t,
        _ => chosen.clone(),
    };
    let before = t.clone();
    sub(ui, &th, "Change your theme");
    ui.horizontal(|ui| {
        label(ui, "Name", th.body(14.0), *th.colors.soft);
        ui.add(egui::TextEdit::singleline(&mut t.name).align(Align2::LEFT_CENTER).desired_width(200.0));
        ui.checkbox(&mut t.dark, "Dark");
    });
    let c = &mut t.colors;
    let colors: [(&str, &mut Ink); 20] = [
        ("Page", &mut c.ground), ("Panels", &mut c.panel), ("Top bar", &mut c.raised), ("Lines", &mut c.line),
        ("Text", &mut c.ink), ("Quiet text", &mut c.soft), ("Small print", &mut c.faint), ("Buttons", &mut c.accent),
        ("Text on buttons", &mut c.on_accent), ("Plenty", &mut c.plenty), ("On pace", &mut c.steady), ("Tight", &mut c.tight),
        ("Very tight", &mut c.critical), ("Not live", &mut c.stale), ("Session", &mut c.session), ("Token bars", &mut c.bars),
        ("Claude", &mut c.claude), ("OpenAI", &mut c.openai), ("Gemini", &mut c.gemini), ("Devin", &mut c.devin),
    ];
    pickers(ui, &th, "colors", colors);
    let v = &mut t.scene;
    label(ui, "Scenery", th.bold(14.0), *th.colors.ink);
    let scenery: [(&str, &mut Ink); 13] = [
        ("Day, high", &mut v.day_top), ("Day, low", &mut v.day_low), ("Dusk, high", &mut v.dusk_top), ("Dusk, low", &mut v.dusk_low),
        ("Night, high", &mut v.night_top), ("Night, low", &mut v.night_low), ("Far land", &mut v.far), ("Near land", &mut v.near),
        ("Water or fire", &mut v.fill), ("Its depth", &mut v.deep), ("Boat or wood", &mut v.craft), ("Its trim", &mut v.trim), ("Light", &mut v.glow),
    ];
    pickers(ui, &th, "scenery", scenery);
    egui::Grid::new("theme words").num_columns(2).spacing(vec2(14.0, 8.0)).show(ui, |ui| {
        let row = |ui: &mut Ui, s: &str| label(ui, s, th.body(14.0), *th.colors.soft);
        row(ui, "Scene");
        let scenes = [
            (SceneKind::Harbour, "Harbour"), (SceneKind::Campfire, "Campfire"), (SceneKind::Garden, "Garden"),
            (SceneKind::Desk, "Desk"), (SceneKind::Branch, "Branch line"), (SceneKind::Express, "Express"),
            (SceneKind::Race, "Race car"), (SceneKind::None, "None"),
        ];
        // Rows of three, so every choice still fits at the narrowest window.
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for half in scenes.chunks(3) {
                choose(ui, &th, &mut t.shape.scene, half);
            }
        });
        ui.end_row();
        row(ui, "Gauge");
        choose(ui, &th, &mut t.shape.gauge, &[(Gauge::Staff, "Tide staff"), (Gauge::Cells, "Cells"), (Gauge::Blocks, "Blocks"), (Gauge::Logs, "Logs")]);
        ui.end_row();
        row(ui, "Chart");
        choose(ui, &th, &mut t.shape.chart, &[(Fill::Bands, "Depth bands"), (Fill::Fade, "Fade"), (Fill::Flat, "Flat"), (Fill::Hatch, "Hatched")]);
        ui.end_row();
        row(ui, "Marks");
        choose(ui, &th, &mut t.shape.marks, &[(Marks::Flags, "Signal flags"), (Marks::Letters, "Letters")]);
        ui.end_row();
        for (name, slot) in [("Text font", &mut t.kind.body), ("Bold font", &mut t.kind.bold), ("Number font", &mut t.kind.figures), ("Note font", &mut t.kind.aside)] {
            row(ui, name);
            egui::ComboBox::from_id_salt(name).selected_text(slot.as_str()).width(190.0).show_ui(ui, |ui| {
                for f in &app.shelf.fonts {
                    ui.selectable_value(slot, f.clone(), f);
                }
            });
            ui.end_row();
        }
        row(ui, "Text size");
        ui.add(egui::Slider::new(&mut t.kind.size, 0.8..=1.3).show_value(false));
        ui.end_row();
        row(ui, "Round corners");
        ui.add(egui::Slider::new(&mut t.shape.radius, 0.0..=20.0).show_value(false));
        ui.end_row();
        row(ui, "Line weight");
        ui.add(egui::Slider::new(&mut t.shape.border, 0.0..=3.0).show_value(false));
        ui.end_row();
    });
    if t != before {
        app.set.unsaved = true;
        app.preview = Some(std::sync::Arc::new(t.clone()));
    }
    // Write once the hand is off the control, not on every step of a drag.
    if app.set.unsaved && !ui.input(|i| i.pointer.any_down()) {
        if let Some(f) = &t.file {
            crate::store::write_whole(f, t.to_toml().as_bytes());
        }
        app.set.unsaved = false;
        app.reload_themes(ui.ctx());
    }
    app.set.edit = Some(t);
}

fn pickers<const N: usize>(ui: &mut Ui, th: &Theme, id: &str, list: [(&str, &mut Ink); N]) {
    let cols = ((ui.available_width() / 165.0) as usize).clamp(1, 5);
    egui::Grid::new(id).num_columns(cols).min_col_width(150.0).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
        for (i, (name, ink)) in list.into_iter().enumerate() {
            ui.horizontal(|ui| {
                let mut c: Color32 = ink.0;
                if egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::Opaque).changed() {
                    ink.0 = c;
                }
                label(ui, name, th.body(13.5), *th.colors.ink);
            });
            if i % cols == cols - 1 {
                ui.end_row();
            }
        }
    });
    ui.add_space(6.0);
}

fn accounts(ui: &mut Ui, app: &mut App, s: &Snapshot) {
    let th = app.th.clone();
    let k = &th.colors;
    head(ui, &th, "Arrange your accounts", "Rename them, change their order, or forget one you don't need. Emoji are welcome.");
    para(
        ui,
        "To measure an account's usage, its command line tool must be installed and signed in: Claude Code, the Codex CLI, \
         the Antigravity CLI (agy) or the Devin CLI. The desktop app alone, such as Claude Desktop, isn't enough.",
        th.body(14.0),
        *k.soft,
    );
    ui.add_space(10.0);
    if s.sample {
        para(ui, "You're looking at sample data. Turn it off to see your own accounts.", th.body(14.0), *k.tight);
        if button(ui, &th, "Use my own accounts", true).clicked() {
            app.cfg.sample = false;
            app.save();
        }
        ui.add_space(10.0);
    }
    let mut swap = None;
    let mut changed = false;
    let count = app.cfg.accounts.len();
    for i in 0..count {
        let a = &mut app.cfg.accounts[i];
        if a.forgotten_at.is_some() {
            continue;
        }
        ui.horizontal(|ui| {
            mark_ui(ui, &th, a.provider, 17.0);
            changed |= ui.add(egui::TextEdit::singleline(&mut a.name).align(Align2::LEFT_CENTER).desired_width(160.0)).lost_focus();
            changed |= ui.checkbox(&mut a.in_tray, "In the tray").changed();
            if super::now::arrow_up(ui, &th, true, i > 0).clicked() {
                swap = Some((i, i - 1));
            }
            if super::now::arrow_up(ui, &th, false, i + 1 < count).clicked() {
                swap = Some((i, i + 1));
            }
            if link(ui, &th, "Forget").clicked() {
                a.forgotten_at = Some(now());
                changed = true;
            }
        });
        let status = s.accounts.iter().find(|x| x.cfg.id == a.id);
        let words = match status {
            _ if app.cfg.off.contains(&a.provider) => "Turned off under Readings".into(),
            Some(x) if x.live => format!("Read live from {}", a.provider.tool()),
            Some(x) => x.problem.clone().unwrap_or("Waiting for a reading".into()),
            None => a.provider.tool().to_owned(),
        };
        label(ui, words, th.aside(13.0), *k.soft);
        ui.add_space(8.0);
    }
    if let Some((a, b)) = swap {
        app.cfg.accounts.swap(a, b);
        changed = true;
    }
    let gone: Vec<usize> = (0..count).filter(|i| app.cfg.accounts[*i].forgotten_at.is_some()).collect();
    if !gone.is_empty() {
        sub(ui, &th, "Recently forgotten");
        for i in gone {
            ui.horizontal(|ui| {
                mark_ui(ui, &th, app.cfg.accounts[i].provider, 15.0);
                label(ui, app.cfg.accounts[i].name.clone(), th.body(14.0), *k.soft);
                if link(ui, &th, "Restore").clicked() {
                    app.cfg.accounts[i].forgotten_at = None;
                    changed = true;
                }
            });
        }
    }
    sub(ui, &th, "Add a second Claude or ChatGPT account");
    para(
        ui,
        "Give each extra account a tool folder of its own, sign in there once, and point Highwater at the folder. \
         Folders named like .claude-work in your home folder are found by themselves.",
        th.body(14.0),
        *k.soft,
    );
    ui.add_space(4.0);
    choose(ui, &th, &mut app.set.folder_for, &[(Provider::Claude, "Claude"), (Provider::Codex, "OpenAI")]);
    let env = if app.set.folder_for == Provider::Claude { ("CLAUDE_CONFIG_DIR", "claude") } else { ("CODEX_HOME", "codex login") };
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut app.set.folder).hint_text("Folder of the extra account").align(Align2::LEFT_CENTER).desired_width(320.0));
        if button(ui, &th, "Add account", true).clicked() {
            let path = std::path::PathBuf::from(app.set.folder.trim());
            if !path.is_dir() {
                app.say("That folder doesn't exist yet. Sign in there first");
            } else if app.cfg.accounts.iter().any(|a| a.home.as_deref() == Some(&path)) {
                app.say("That account is already on the list");
            } else {
                let p = app.set.folder_for;
                let base = path.file_name().unwrap_or_default().to_string_lossy().trim_start_matches('.').to_owned();
                app.cfg.accounts.push(AccountCfg {
                    id: format!("{}-{}", p.key(), path.to_string_lossy()), provider: p, name: base, short: String::new(),
                    home: Some(path), in_tray: true, forgotten_at: None,
                });
                app.set.folder.clear();
                changed = true;
            }
        }
    });
    let how = if cfg!(windows) { format!("$env:{}=\"<folder>\"; {}", env.0, env.1) } else { format!("{}=<folder> {}", env.0, env.1) };
    copyable(ui, app, &how);
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if button(ui, &th, "Look for accounts again", false).clicked() {
            app.find_accounts();
        }
        if !s.sample && !app.cfg.sample && button(ui, &th, "Choose accounts again", false).clicked() {
            app.setup = Some(super::setup::Draft::new(true));
        }
    });
    if changed {
        app.save();
    }
}

fn readings(ui: &mut Ui, app: &mut App, s: &Snapshot) {
    let th = app.th.clone();
    let k = &th.colors;
    head(ui, &th, "Keep readings reliable", "Highwater asks each tool the way its own usage screen does. Checking uses none of your allowance.");
    let mut changed = false;
    for p in Provider::ALL {
        let mut on = !app.cfg.off.contains(&p);
        let about = match p {
            Provider::Claude => "Runs Claude Code's local usage command.",
            Provider::Codex => "Asks Codex for the account's limits.",
            Provider::Gemini => "Runs the usage command of Antigravity (agy).",
            Provider::Devin => "Reads the plan figures Devin writes down each time it runs. They are as fresh as your last use of it here.",
        };
        let found = sources::find(match p {
            Provider::Claude => "claude",
            Provider::Codex => "codex",
            Provider::Gemini => "agy",
            Provider::Devin => "devin",
        });
        let about = if found.is_some() { about.to_owned() } else { format!("{about} Not found on this computer.") };
        if switch(ui, &th, &mut on, p.name(), &about) {
            app.cfg.off.retain(|x| *x != p);
            if !on {
                app.cfg.off.push(p);
            }
            changed = true;
        }
    }
    sub(ui, &th, "Read every");
    let mut m = app.cfg.poll_minutes;
    if choose(ui, &th, &mut m, &[(2, "2 minutes"), (5, "5 minutes"), (15, "15 minutes"), (30, "30 minutes")]) {
        app.cfg.poll_minutes = m;
        changed = true;
    }
    ui.add_space(6.0);
    changed |= switch(ui, &th, &mut app.cfg.check_outages, "Watch for outages", "Loads the public status pages of Claude and OpenAI. Nothing about you is sent.");
    let about = format!("Asks GitHub once a day and tells you at the top of the window. You have version {}. The new version is downloaded only when you choose Update now. Nothing about you is sent.", sources::updates::CURRENT);
    changed |= switch(ui, &th, &mut app.cfg.check_updates, "Look for new versions", &about);
    changed |= switch(ui, &th, &mut app.cfg.sample, "Show sample data", "Made-up accounts and activity, for looking around.");
    if button(ui, &th, "Read again now", false).clicked() {
        app.shared.send(Cmd::Refresh);
        app.say("Reading");
    }
    sub(ui, &th, "Start clean");
    para(ui, "Highwater keeps 63 days of readings and activity. Erasing them can't be undone, though activity still in the tools' own records is read again.", th.body(14.0), *k.soft);
    ui.horizontal(|ui| {
        if !app.set.sure {
            if button(ui, &th, "Erase recorded history", false).clicked() {
                app.set.sure = true;
            }
        } else {
            if button(ui, &th, "Yes, erase it", true).clicked() {
                app.shared.send(Cmd::Erase);
                app.set.sure = false;
                app.say("History erased");
            }
            if button(ui, &th, "Keep it", false).clicked() {
                app.set.sure = false;
            }
        }
    });
    let _ = s;
    if changed {
        app.save();
    }
}

fn alerts(ui: &mut Ui, app: &mut App, s: &Snapshot) {
    let th = app.th.clone();
    let k = &th.colors;
    head(ui, &th, "Alerts", "Each one comes once for each thing that happens, then stays quiet.");
    let a = &mut app.cfg.alerts;
    let mut c = switch(ui, &th, &mut a.running_out, "Running out", "When your pace would leave you empty at least 12 hours before renewal.");
    c |= switch(ui, &th, &mut a.to_spare, "Plenty to spare", "In the daytime, when 30% or more would go unused and renewal is under two days away.");
    c |= switch(ui, &th, &mut a.back, "You're back", "When a limit or an outage that stopped you ends.");
    c |= switch(ui, &th, &mut a.early_reset, "Early reset or new credit", "When an allowance comes back before its time, or a reset credit arrives.");
    c |= switch(ui, &th, &mut a.outage, "Outages", "When a provider's status page reports trouble with your tool.");
    c |= switch(ui, &th, &mut a.drop, "A sudden drop", "When an allowance falls fast within an hour.");
    if a.drop {
        ui.horizontal(|ui| {
            ui.add_space(52.0);
            c |= choose(ui, &th, &mut a.drop_points, &[(5, "5 points"), (10, "10 points"), (20, "20 points")]);
        });
    }
    c |= switch(ui, &th, &mut a.morning, "Morning report", "One line per account to start the day.");
    if a.morning {
        ui.horizontal(|ui| {
            ui.add_space(52.0);
            c |= choose(ui, &th, &mut a.morning_hour, &[(6, "6 AM"), (7, "7 AM"), (8, "8 AM"), (9, "9 AM")]);
        });
    }
    ui.add_space(8.0);
    if button(ui, &th, "Send a test alert", false).clicked() {
        crate::alerts::show("This is how alerts look", &crate::alerts::morning(s, now()));
    }
    if !s.notices.is_empty() {
        sub(ui, &th, "Lately");
        for n in s.notices.iter().take(8) {
            label(ui, format!("{}: {}", when(n.at, now()), n.title), th.bold(13.5), *k.ink);
            para(ui, &n.body, th.body(13.5), *k.soft);
        }
    }
    if c {
        app.save();
    }
}

fn copyable(ui: &mut Ui, app: &mut App, s: &str) {
    let th = app.th.clone();
    let k = &th.colors;
    ui.horizontal(|ui| {
        egui::Frame::new().fill(mix(*k.panel, *k.ground, 0.6)).corner_radius(th.round_small()).inner_margin(vec2(10.0, 6.0)).show(ui, |ui| {
            ui.set_max_width((ui.available_width() - 80.0).max(120.0));
            ui.add(egui::Label::new(egui::RichText::new(s).monospace().color(*k.ink)).wrap());
        });
        if link(ui, &th, "Copy").clicked() {
            ui.ctx().copy_text(s.to_owned());
            app.say("Copied");
        }
    });
}

/// The terminal command sits beside the app itself.
fn tide() -> String {
    let name = if cfg!(windows) { "tide.exe" } else { "tide" };
    let p = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(name))).unwrap_or(name.into());
    p.to_string_lossy().replace('\\', "/")
}

fn agents(ui: &mut Ui, app: &mut App) {
    let th = app.th.clone();
    let k = &th.colors;
    head(ui, &th, "Use it in a terminal or an agent", "The tide command comes with Highwater. It reads what the app already knows and sends nothing anywhere.");
    let t = tide();
    let there = std::path::Path::new(&t).is_file();
    if !there {
        para(ui, "The tide command isn't next to the app. Keep both files in the same folder.", th.body(14.0), *k.critical);
    }
    let q = format!("\"{t}\"");
    // PowerShell runs a quoted path only when it is called with an ampersand.
    let run = if cfg!(windows) { format!("& {q}") } else { q.clone() };
    for (title, about, line) in [
        ("See it in a terminal", "Every account, with its pace and forecast.", run.clone()),
        ("Give Claude an allowance tool", "Then Claude can check there's room before it starts something big.", format!("claude mcp add --scope user highwater -- {q} mcp")),
        ("Give Codex the same tool", "", format!("codex mcp add highwater -- {q} mcp")),
        ("Wait until there's room", "In a script: holds the next step until no limit is in the way.", format!("{run} wait")),
        ("Put it in a status line", "One short line. In Claude Code, use this as the statusLine command in its settings.", format!("{q} statusline")),
    ] {
        sub(ui, &th, title);
        if !about.is_empty() {
            para(ui, about, th.body(14.0), *k.soft);
        }
        copyable(ui, app, &line);
    }
}

fn privacy(ui: &mut Ui, app: &mut App) {
    let th = app.th.clone();
    let k = &th.colors;
    head(ui, &th, "Read-only, and it stays on your computer", "");
    for line in [
        "Uses the sign-ins your tools already have. No new account and no key to paste.",
        "Never sends a prompt, uses a reset credit, or changes a sign-in.",
        "No analytics. Your numbers, folder names and account names stay on this computer.",
        "From the tools' records it keeps only times, token counts, folder names and model names, never what was said.",
        "Highwater itself loads two things: the public status pages of Claude and OpenAI, and a small file on GitHub that names the latest version. You can turn off either. The new version itself is downloaded only when you choose Update now, from Highwater's GitHub releases.",
    ] {
        ui.horizontal_top(|ui| {
            swatch(ui, *k.steady);
            para(ui, line, th.body(14.5), *k.ink);
        });
        ui.add_space(3.0);
    }
    sub(ui, &th, "Everything it keeps is in one folder");
    if button(ui, &th, "Open the folder", false).clicked() {
        let _ = open::that_detached(data_dir());
    }
    ui.add_space(12.0);
    para(ui, INDEPENDENT, th.aside(13.5), *k.soft);
}

fn about(ui: &mut Ui, app: &mut App) {
    let th = app.th.clone();
    let k = &th.colors;
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
        super::logo(ui.painter(), r, &th);
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            label(ui, "Highwater", th.bold(20.0), *k.ink);
            label(ui, format!("Version {}", sources::updates::CURRENT), th.body(14.0), *k.soft);
        });
    });
    ui.add_space(8.0);
    para(ui, "Highwater shows what's left of your AI tool allowances and when each one comes back.", th.body(14.5), *k.ink);
    sub(ui, &th, "How it works");
    for line in [
        "Asks the tools you're already signed in to.",
        "Reads their session records for times and token counts.",
        "Works out your pace and the day you would run out.",
        "Everything stays on this computer.",
    ] {
        ui.horizontal_top(|ui| {
            swatch(ui, *k.steady);
            para(ui, line, th.body(14.5), *k.ink);
        });
        ui.add_space(3.0);
    }
    ui.add_space(12.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        for (name, url) in [
            ("Website", "https://highwater.equilllabs.com/"),
            ("GitHub", "https://github.com/jparkerweb/highwater"),
            ("Report a problem or suggest a feature", "https://github.com/jparkerweb/highwater/issues"),
            ("eQuill Labs", "https://www.equilllabs.com/"),
        ] {
            if link(ui, &th, name).clicked() {
                let _ = open::that_detached(url);
            }
        }
    });
    ui.add_space(12.0);
    para(ui, INDEPENDENT, th.aside(13.5), *k.soft);
}
