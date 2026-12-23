//! Settings and history on disk. Everything stays in one folder on this computer.

use crate::model::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Where Highwater keeps its files. HIGHWATER_DATA points it elsewhere.
pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("HIGHWATER_DATA") {
        return PathBuf::from(d);
    }
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("Highwater")
}

pub fn themes_dir() -> PathBuf {
    data_dir().join("themes")
}

pub fn load<T: DeserializeOwned>(name: &str) -> Option<T> {
    let text = std::fs::read(data_dir().join(name)).ok()?;
    serde_json::from_slice(&text).ok()
}

pub fn save<T: Serialize>(name: &str, value: &T) {
    if let Ok(text) = serde_json::to_vec(value) {
        write_whole(&data_dir().join(name), &text);
    }
}

/// Write beside the file, then swap it in, so a crash never leaves half a file.
pub fn write_whole(path: &Path, bytes: &[u8]) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    Automatic,
    Cards,
    Rows,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrayLook {
    Cells,
    Number,
    Stacked,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Motion {
    Full,
    Calm,
    Still,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Alerts {
    pub back: bool,
    pub early_reset: bool,
    pub running_out: bool,
    pub to_spare: bool,
    pub outage: bool,
    pub morning: bool,
    pub morning_hour: u32,
    /// Tell me when an allowance drops this many points within an hour.
    pub drop: bool,
    pub drop_points: u32,
}

impl Default for Alerts {
    fn default() -> Self {
        Self {
            back: true,
            early_reset: true,
            running_out: true,
            to_spare: true,
            outage: true,
            morning: false,
            morning_hour: 6,
            drop: false,
            drop_points: 10,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum MonitorView {
    Scene,
    Activity,
    Allowance,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct MonitorCfg {
    pub id: u64,
    pub account: String,
    pub view: MonitorView,
    /// Hours covered by the totals.
    pub hours: u32,
    pub by_model: bool,
    pub pos: Option<[f32; 2]>,
    pub tall: bool,
    /// The monitor this one is snapped to.
    #[serde(default)]
    pub joined: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    pub accounts: Vec<AccountCfg>,
    pub day_theme: String,
    pub night_theme: String,
    /// Use the night theme while the computer is in dark mode.
    pub follow_system: bool,
    pub poll_minutes: u32,
    pub off: Vec<Provider>,
    pub check_outages: bool,
    pub check_updates: bool,
    pub layout: Layout,
    pub show_session: bool,
    pub show_cost: bool,
    pub motion: Motion,
    pub tray: bool,
    pub tray_look: TrayLook,
    pub tray_mono: bool,
    pub keep_in_tray: bool,
    pub alerts: Alerts,
    pub monitors: Vec<MonitorCfg>,
    pub sample: bool,
    /// First-start setup has been finished.
    #[serde(default = "set_up_already")]
    pub setup_done: bool,
}

/// A settings file from before `setup_done` belongs to someone who already uses Highwater.
fn set_up_already() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            accounts: Vec::new(),
            day_theme: "tide-table".into(),
            night_theme: "night-watch".into(),
            follow_system: false,
            poll_minutes: 5,
            off: Vec::new(),
            check_outages: true,
            check_updates: true,
            layout: Layout::Automatic,
            show_session: true,
            show_cost: true,
            motion: Motion::Full,
            tray: true,
            tray_look: TrayLook::Cells,
            tray_mono: false,
            keep_in_tray: true,
            alerts: Alerts::default(),
            monitors: Vec::new(),
            sample: false,
            setup_done: false,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        load("settings.json").unwrap_or_default()
    }
    pub fn save(&self) {
        let path = data_dir().join("settings.json");
        if let Ok(text) = serde_json::to_vec_pretty(self) {
            write_whole(&path, &text);
        }
    }
    pub fn account(&self, id: &str) -> Option<&AccountCfg> {
        self.accounts.iter().find(|a| a.id == id)
    }
    /// Accounts in use, in the person's own order.
    pub fn active(&self) -> impl Iterator<Item = &AccountCfg> {
        self.accounts.iter().filter(|a| a.forgotten_at.is_none() && !self.off.contains(&a.provider))
    }
}

pub type Histories = HashMap<String, History>;

/// What the terminal command reads: the last state the app knew.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Shelf {
    pub at: i64,
    pub accounts: Vec<ShelfAccount>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ShelfAccount {
    pub name: String,
    pub provider: Provider,
    pub reading: Option<Reading>,
    pub live: bool,
    pub problem: Option<String>,
    pub outage: Option<String>,
    pub empty_at: Option<i64>,
    pub spare: Option<f32>,
    pub tokens_24h: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Config {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn a_new_person_has_not_finished_setup() {
        assert!(!Config::default().setup_done);
    }

    #[test]
    fn a_settings_file_from_before_setup_counts_as_finished() {
        assert!(read("{}").setup_done);
        assert!(read(r#"{"check_updates":false}"#).setup_done);
    }

    #[test]
    fn a_saved_mark_is_read_back_unchanged() {
        assert!(!read(r#"{"setup_done":false}"#).setup_done);
        assert!(read(r#"{"setup_done":true}"#).setup_done);
    }
}
