//! `highwater --quit`: asks the running app to leave, as its tray menu does. The Windows installer
//! uses it, since closing the window may only hide it. The two talk through a file in the data folder.

use crate::store::data_dir;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn asked() -> PathBuf {
    data_dir().join("quit-asked")
}

fn leaving() -> PathBuf {
    data_dir().join("quit-leaving")
}

/// Ask, then wait until the app has saved and gone. Returns soon if none is running.
pub fn ask() {
    let _ = fs::remove_file(leaving());
    if !data_dir().is_dir() || fs::write(asked(), "").is_err() {
        return;
    }
    wait_until_gone(asked(), Duration::from_secs(2));
    // Nobody answered: don't leave the question lying around.
    let _ = fs::remove_file(asked());
    wait_until_gone(leaving(), Duration::from_secs(10));
}

fn wait_until_gone(path: PathBuf, limit: Duration) {
    let end = Instant::now() + limit;
    while path.exists() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Watch for the question for as long as the app runs.
pub fn listen(leave: impl Fn() + Send + 'static) {
    let _ = fs::remove_file(asked());
    let _ = fs::remove_file(leaving());
    std::thread::spawn(move || {
        while fs::rename(asked(), leaving()).is_err() {
            std::thread::sleep(Duration::from_millis(400));
        }
        leave();
    });
}

/// Everything is saved.
pub fn done() {
    let _ = fs::remove_file(leaving());
}
