//! The little picture beside the clock: each account's five cells, a number, or stacked bars.

use crate::cli::filled;
use crate::model::*;
use crate::store::{Config, TrayLook};
use crate::theme::Theme;
use eframe::egui::{self, Color32};
use std::sync::{Arc, Mutex};

pub const SIZE: usize = 32;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask {
    Open,
    Refresh,
    Quit,
}

pub type Asks = Arc<Mutex<Vec<Ask>>>;

/// Draw the icon as plain pixels, so it looks the same on every system.
pub fn draw(cfg: &Config, th: &Theme, s: &Snapshot, at: i64, dark_bar: bool) -> Vec<u8> {
    let mut px = vec![0u8; SIZE * SIZE * 4];
    let mut fill = |x0: usize, y0: usize, w: usize, h: usize, c: Color32| {
        for y in y0..(y0 + h).min(SIZE) {
            for x in x0..(x0 + w).min(SIZE) {
                px[(y * SIZE + x) * 4..][..4].copy_from_slice(&c.to_srgba_unmultiplied());
            }
        }
    };
    let plain = if dark_bar { Color32::WHITE } else { Color32::from_gray(30) };
    let empty = if dark_bar { Color32::from_rgba_unmultiplied(255, 255, 255, 70) } else { Color32::from_rgba_unmultiplied(0, 0, 0, 60) };
    let ink = |a: &Account| {
        if cfg.tray_mono {
            return plain;
        }
        let c = th.pace(a.pace(at));
        // Keep dark theme colours visible on a dark taskbar, and light ones on a light bar.
        let bright = (c.r() as u32 + c.g() as u32 + c.b() as u32) / 3;
        match (dark_bar, bright) {
            (true, b) if b < 130 => crate::theme::mix(c, Color32::WHITE, 0.4),
            (false, b) if b > 150 => crate::theme::mix(c, Color32::BLACK, 0.4),
            _ => c,
        }
    };
    let list: Vec<&Account> = s.accounts.iter().filter(|a| a.cfg.in_tray && a.reading.is_some()).collect();
    if list.is_empty() {
        for i in 0..5 {
            fill(8, 2 + i * 6, 16, 4, empty);
        }
        return px;
    }
    match cfg.tray_look {
        TrayLook::Cells => {
            let n = list.len().min(3);
            let gap = 3;
            let w = if n == 1 { 18 } else { (SIZE - gap * (n - 1)) / n };
            let x0 = (SIZE - (w * n + gap * (n - 1))) / 2;
            for (i, a) in list.iter().take(n).enumerate() {
                let on = filled(a.left().unwrap_or(0.0));
                for cell in 0..5 {
                    let c = if 4 - cell < on { ink(a) } else { empty };
                    fill(x0 + i * (w + gap), 1 + cell * 6, w, 5, c);
                }
            }
        }
        TrayLook::Stacked => {
            let n = list.len().min(4);
            let h = (SIZE - 2 - 2 * (n - 1)) / n;
            let h = h.min(12);
            let y0 = (SIZE - (h * n + 2 * (n - 1))) / 2;
            for (i, a) in list.iter().take(n).enumerate() {
                let y = y0 + i * (h + 2);
                fill(0, y, SIZE, h, empty);
                fill(0, y, (SIZE as f32 * a.left().unwrap_or(0.0) / 100.0).round() as usize, h, ink(a));
            }
        }
        TrayLook::Number => {
            let low = list.iter().min_by(|a, b| a.left().unwrap_or(0.0).total_cmp(&b.left().unwrap_or(0.0))).unwrap();
            let digits = format!("{:.0}", low.left().unwrap_or(0.0));
            let scale = if digits.len() > 2 { 3 } else { 4 };
            let (w, h) = (digits.len() * 4 * scale - scale, 5 * scale);
            let (x0, y0) = ((SIZE.saturating_sub(w)) / 2, (SIZE - h) / 2);
            for (i, d) in digits.bytes().enumerate() {
                for (row, bits) in GLYPHS[(d - b'0') as usize].iter().enumerate() {
                    for col in 0..3 {
                        if bits >> (2 - col) & 1 == 1 {
                            fill(x0 + (i * 4 + col) * scale, y0 + row * scale, scale, scale, ink(low));
                        }
                    }
                }
            }
        }
    }
    px
}

/// Three by five dots per digit.
const GLYPHS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7], [2, 6, 2, 2, 7], [7, 1, 7, 4, 7], [7, 1, 7, 1, 7], [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7], [7, 4, 7, 5, 7], [7, 1, 2, 2, 2], [7, 5, 7, 5, 7], [7, 5, 7, 1, 7],
];

pub fn tip(s: &Snapshot, at: i64) -> String {
    let line = |a: &Account| {
        let r = a.reading.as_ref()?;
        Some(format!("{} {:.0}%, {}", a.cfg.name, r.main.left(), short_span(r.main.resets_at - at)))
    };
    let all: Vec<String> = s.accounts.iter().filter_map(line).collect();
    // Windows cuts long tips, so stop at a whole line.
    let mut out = String::from("Highwater");
    for l in all {
        if out.chars().count() + l.chars().count() > 120 {
            break;
        }
        out += "\n";
        out += &l;
    }
    out
}

pub fn push(asks: &Asks, ctx: &egui::Context, a: Ask) {
    asks.lock().unwrap().push(a);
    ctx.request_repaint();
}

#[cfg(any(windows, target_os = "macos"))]
pub use native::Tray;
#[cfg(target_os = "linux")]
pub use linux::Tray;

#[cfg(any(windows, target_os = "macos"))]
mod native {
    use super::*;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct Tray {
        icon: TrayIcon,
    }

    impl Tray {
        pub fn new(ctx: &egui::Context, asks: Asks) -> Option<Self> {
            let menu = Menu::new();
            let items = [
                (MenuItem::new("Open Highwater", true, None), Ask::Open),
                (MenuItem::new("Read again now", true, None), Ask::Refresh),
                (MenuItem::new("Quit", true, None), Ask::Quit),
            ];
            for (i, _) in &items {
                menu.append(i).ok()?;
            }
            let ids: Vec<_> = items.iter().map(|(i, a)| (i.id().clone(), *a)).collect();
            let (c, q) = (ctx.clone(), asks.clone());
            MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
                if let Some((_, a)) = ids.iter().find(|(i, _)| *i == e.id) {
                    push(&q, &c, *a);
                }
            })));
            let c = ctx.clone();
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                if matches!(e, TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }) {
                    push(&asks, &c, Ask::Open);
                }
            }));
            let icon = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .with_tooltip("Highwater")
                .build()
                .ok()?;
            Some(Self { icon })
        }

        pub fn set(&mut self, px: Vec<u8>, tip: &str) {
            if let Ok(i) = Icon::from_rgba(px, SIZE as u32, SIZE as u32) {
                let _ = self.icon.set_icon(Some(i));
            }
            let _ = self.icon.set_tooltip(Some(tip));
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use ksni::blocking::{Handle, TrayMethods};
    use ksni::menu::StandardItem;

    struct Item {
        px: Vec<u8>,
        tip: String,
        asks: Asks,
        ctx: egui::Context,
    }

    impl ksni::Tray for Item {
        fn id(&self) -> String {
            "highwater".into()
        }
        fn title(&self) -> String {
            "Highwater".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            // The system wants alpha first.
            let data = self.px.chunks_exact(4).flat_map(|c| [c[3], c[0], c[1], c[2]]).collect();
            vec![ksni::Icon { width: SIZE as i32, height: SIZE as i32, data }]
        }
        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip { title: self.tip.clone(), ..Default::default() }
        }
        fn activate(&mut self, _x: i32, _y: i32) {
            push(&self.asks, &self.ctx, Ask::Open);
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            [("Open Highwater", Ask::Open), ("Read again now", Ask::Refresh), ("Quit", Ask::Quit)]
                .into_iter()
                .map(|(label, ask)| {
                    StandardItem {
                        label: label.into(),
                        activate: Box::new(move |t: &mut Self| push(&t.asks, &t.ctx, ask)),
                        ..Default::default()
                    }
                    .into()
                })
                .collect()
        }
    }

    pub struct Tray {
        handle: Handle<Item>,
    }

    impl Tray {
        pub fn new(ctx: &egui::Context, asks: Asks) -> Option<Self> {
            let px = vec![0; SIZE * SIZE * 4];
            let item = Item { px, tip: "Highwater".into(), asks, ctx: ctx.clone() };
            item.spawn().ok().map(|handle| Self { handle })
        }
        pub fn set(&mut self, px: Vec<u8>, tip: &str) {
            let tip = tip.to_owned();
            self.handle.update(move |t| {
                t.px = px;
                t.tip = tip;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_look_draws_something() {
        let s = crate::sample::snapshot(now());
        let th = crate::theme::Shelf::load().get("tide-table");
        let mut cfg = Config::default();
        for look in [TrayLook::Cells, TrayLook::Number, TrayLook::Stacked] {
            cfg.tray_look = look;
            let px = draw(&cfg, &th, &s, now(), true);
            assert!(px.chunks_exact(4).filter(|c| c[3] > 0).count() > 60);
        }
    }
}
