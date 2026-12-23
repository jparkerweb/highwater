#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, ViewportBuilder};
use highwater::ui::{App, Start, Tab};

fn main() -> eframe::Result {
    if std::env::args().nth(1).as_deref() == Some("--quit") {
        highwater::quit::ask();
        return Ok(());
    }
    let mut start = Start::default();
    let mut size = [1120.0, 850.0];
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--screenshot" => start.screenshot = args.next().map(Into::into),
            "--sample" => start.sample = true,
            "--flow" => start.flow = true,
            "--share" => start.share = true,
            "--setup" => start.setup = true,
            "--update" => start.update = args.next(),
            "--hour" => start.hour = args.next().and_then(|n| n.parse().ok()),
            "--measure" => start.measure = true,
            "--zoom" => start.zoom = args.next().and_then(|n| n.parse().ok()),
            "--quiet" => start.quiet = true,
            "--theme" => start.theme = args.next(),
            "--frames" => start.wait = args.next().and_then(|n| n.parse().ok()),
            "--size" => {
                start.fixed = true;
                if let Some((w, h)) = args.next().as_deref().and_then(|s| s.split_once('x')) {
                    size = [w.parse().unwrap_or(size[0]), h.parse().unwrap_or(size[1])];
                }
            }
            "--tab" => {
                start.tab = match args.next().as_deref() {
                    Some("activity") => Some(Tab::Activity),
                    Some("details") => Some(Tab::Details),
                    Some("past") => Some(Tab::Weeks),
                    Some("settings") => Some(Tab::Settings),
                    Some("monitors") => Some(Tab::Sheet),
                    _ => Some(Tab::Now),
                }
            }
            _ => {}
        }
    }
    let checking = start.screenshot.is_some();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default();
    let mut view = ViewportBuilder::default()
        .with_title("Highwater")
        .with_app_id("highwater")
        .with_icon(icon)
        .with_inner_size(size)
        .with_min_inner_size(highwater::ui::LEAST)
        .with_visible(!start.quiet || checking);
    if checking {
        // Stay out of the way while the picture is taken.
        view = view.with_active(false);
        if cfg!(windows) {
            view = view.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let mut options = eframe::NativeOptions { viewport: view, ..Default::default() };
    highwater::ui::graphics::choose(&mut options.wgpu_options);
    #[cfg(target_os = "macos")]
    if checking {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    eframe::run_native("Highwater", options, Box::new(move |cc| Ok(Box::new(App::new(cc, start)))))
}
