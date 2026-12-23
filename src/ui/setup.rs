//! First-start setup: which accounts Highwater watches. Settings can open it again.

use super::widgets::*;
use super::{App, Tab};
use crate::model::*;
use crate::store::Config;
use eframe::egui::{Key, Modifiers, Ui};
use std::collections::HashMap;

/// Choices not yet saved.
pub struct Draft {
    /// Opened from a button, so it can be cancelled.
    again: bool,
    /// Only the switches that were touched.
    touched: HashMap<String, bool>,
}

impl Draft {
    pub fn new(again: bool) -> Self {
        Self { again, touched: HashMap::new() }
    }

    /// How an account's switch stands: everything starts on for a new person, and as things
    /// are for someone choosing again.
    fn on(&self, cfg: &Config, a: &AccountCfg) -> bool {
        let start = || !self.again || cfg.active().any(|x| x.id == a.id);
        self.touched.get(&a.id).copied().unwrap_or_else(start)
    }

    /// Write the choices into the settings and mark setup finished.
    fn apply(&self, cfg: &mut Config, at: i64) {
        // Read every switch before changing anything they start from.
        let on: Vec<bool> = cfg.accounts.iter().map(|a| self.on(cfg, a)).collect();
        // A provider comes back on with any of its accounts.
        for (a, _) in cfg.accounts.iter().zip(&on).filter(|(_, on)| **on) {
            cfg.off.retain(|p| *p != a.provider);
        }
        for (a, on) in cfg.accounts.iter_mut().zip(on) {
            if on {
                a.forgotten_at = None;
            } else if !cfg.off.contains(&a.provider) {
                // One that is off only because its provider is stays as it is, to come back with it.
                a.forgotten_at.get_or_insert(at);
            }
        }
        cfg.setup_done = true;
    }
}

/// Whether first-start setup takes the place of the page.
pub fn due(done: bool, accounts: usize, sample: bool, picture: bool) -> bool {
    !done && accounts > 0 && !sample && !picture
}

/// The account's name, with its provider when another account goes by the same one.
fn title(all: &[AccountCfg], a: &AccountCfg) -> String {
    if all.iter().any(|x| x.id != a.id && x.name == a.name) { format!("{} ({})", a.name, a.provider.name()) } else { a.name.clone() }
}

/// What an account answered, for its row. `active` is whether it is being read now.
fn answer(seen: Option<&Account>, active: bool, at: i64) -> String {
    let Some(a) = seen else {
        // Nothing has been published for it yet, or it is off.
        return if active { super::now::WAITING.into() } else { "Not being read".into() };
    };
    match (&a.reading, &a.problem) {
        (Some(r), _) => {
            let plan = r.plan.as_ref().map_or(String::new(), |p| format!("{p}: "));
            let age = if a.live { String::new() } else { format!(", seen {} ago", short_span(at - r.at)) };
            format!("{plan}{:.0}% left{age}", r.main.left())
        }
        (None, Some(problem)) => problem.clone(),
        (None, None) => super::now::WAITING.into(),
    }
}

pub fn show(ui: &mut Ui, app: &mut App, s: &Snapshot) {
    let th = app.th.clone();
    let k = &th.colors;
    let Some(mut draft) = app.setup.take() else { return };
    ui.set_max_width(ui.available_width().min(620.0));
    ui.add_space(8.0);
    para(ui, "Choose your accounts", th.bold(24.0), *k.ink);
    para(ui, "Highwater watches the accounts you leave on, using the sign-ins your tools already have.", th.body(15.0), *k.soft);
    ui.add_space(10.0);
    for a in &app.cfg.accounts {
        let mut on = draft.on(&app.cfg, a);
        let seen = s.accounts.iter().find(|x| x.cfg.id == a.id);
        let words = answer(seen, app.cfg.active().any(|x| x.id == a.id), now());
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.add_space(9.0);
                mark_ui(ui, &th, a.provider, 17.0);
            });
            if switch(ui, &th, &mut on, &title(&app.cfg.accounts, a), &words) {
                draft.touched.insert(a.id.clone(), on);
            }
        });
    }
    ui.add_space(12.0);
    let (mut finish, mut cancel) = (false, false);
    ui.horizontal(|ui| {
        finish = button(ui, &th, "Start using Highwater", true).clicked();
        if draft.again {
            cancel = button(ui, &th, "Cancel", false).clicked() || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        }
    });
    ui.add_space(4.0);
    para(ui, "You can change this later in Settings, Accounts.", th.aside(13.0), *k.soft);
    if finish {
        draft.apply(&mut app.cfg, now());
        app.tab = Tab::Now;
        app.save();
    } else if cancel {
        ui.ctx().request_repaint();
    } else {
        app.setup = Some(draft);
    }
    // Readings arrive from the background while this is open.
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: &str, provider: Provider, forgotten_at: Option<i64>) -> AccountCfg {
        AccountCfg { id: id.into(), provider, name: id.into(), short: String::new(), home: None, in_tray: true, forgotten_at }
    }

    fn switches(d: &Draft, cfg: &Config) -> Vec<bool> {
        cfg.accounts.iter().map(|a| d.on(cfg, a)).collect()
    }

    /// One in use, one forgotten, and two of a provider that is turned off.
    fn mixed() -> Config {
        Config {
            accounts: vec![
                account("claude", Provider::Claude, None),
                account("old", Provider::Claude, Some(5)),
                account("codex", Provider::Codex, None),
                account("codex-work", Provider::Codex, None),
            ],
            off: vec![Provider::Codex],
            ..Default::default()
        }
    }

    #[test]
    fn setup_shows_only_to_a_new_person_with_something_to_choose() {
        assert!(due(false, 1, false, false));
        assert!(!due(true, 1, false, false), "already finished");
        assert!(!due(false, 0, false, false), "nothing found");
        assert!(!due(false, 1, true, false), "sample data");
        assert!(!due(false, 1, false, true), "a picture");
    }

    #[test]
    fn switches_start_on_when_new_and_as_things_are_when_choosing_again() {
        let cfg = mixed();
        assert_eq!(switches(&Draft::new(false), &cfg), [true; 4]);
        assert_eq!(switches(&Draft::new(true), &cfg), [true, false, false, false]);
    }

    #[test]
    fn finishing_applies_the_choices() {
        let mut cfg = mixed();
        let mut d = Draft::new(true);
        d.touched.insert("claude".into(), false);
        d.touched.insert("codex".into(), true);
        d.apply(&mut cfg, 9);
        assert!(cfg.setup_done);
        assert!(cfg.off.is_empty(), "switching an account on turns its provider on");
        // One already off keeps its time, and the provider's other account stays off.
        let forgotten: Vec<_> = cfg.accounts.iter().map(|a| a.forgotten_at).collect();
        assert_eq!(forgotten, [Some(9), Some(5), None, Some(9)]);
    }

    #[test]
    fn switching_on_brings_an_account_back() {
        let mut cfg = mixed();
        let mut d = Draft::new(true);
        d.touched.insert("old".into(), true);
        d.apply(&mut cfg, 9);
        assert_eq!(cfg.accounts[1].forgotten_at, None);
    }

    #[test]
    fn choosing_again_keeps_the_accounts_of_a_provider_left_off() {
        let mut cfg = mixed();
        Draft::new(true).apply(&mut cfg, 9);
        assert_eq!(cfg.off, [Provider::Codex]);
        assert_eq!(cfg.accounts[2].forgotten_at, None);
        assert_eq!(cfg.accounts[3].forgotten_at, None);
    }

    #[test]
    fn rows_with_one_name_say_their_provider() {
        let mut all = vec![account("claude-work", Provider::Claude, None), account("codex-work", Provider::Codex, None)];
        assert_eq!(title(&all, &all[0]), "claude-work");
        all[0].name = "Work".into();
        all[1].name = "Work".into();
        assert_eq!(title(&all, &all[1]), format!("Work ({})", Provider::Codex.name()));
    }

    #[test]
    fn a_row_says_what_the_account_answered() {
        assert_eq!(answer(None, false, 0), "Not being read");
        assert_eq!(answer(None, true, 0), super::super::now::WAITING);
        let mut a = crate::sample::snapshot(now()).accounts.swap_remove(0);
        let r = a.reading.as_mut().unwrap();
        r.plan = Some("Max".into());
        let (left, r_at) = (r.main.left(), r.at);
        a.live = true;
        a.problem = Some("Sign in again".into());
        let at = r_at + 3 * HOUR;
        assert_eq!(answer(Some(&a), true, at), format!("Max: {left:.0}% left"));
        a.live = false;
        assert_eq!(answer(Some(&a), true, at), format!("Max: {left:.0}% left, seen {} ago", short_span(3 * HOUR)));
        a.reading = None;
        assert_eq!(answer(Some(&a), true, at), "Sign in again");
        a.problem = None;
        assert_eq!(answer(Some(&a), true, at), super::super::now::WAITING);
    }
}
