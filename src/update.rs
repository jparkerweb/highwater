//! Updating from inside the app: download the installer, check it, start it. Only an installed Windows
//! copy can do this. Nothing is loaded until the person asks, and only from Highwater's own releases.

use crate::sources::{command, find, updates};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{JoinHandle, sleep};
use std::time::{Duration, Instant};

/// Bytes the installer may have, and the checksum list.
const MOST: u64 = 200_000_000;
const MOST_LIST: u64 = 1_000_000;

/// How a download folder's name starts. Digits and dashes follow.
const FOLDER: &str = "highwater-update-";

/// Which copy of Highwater this is, which decides how it is updated.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Put here by the Windows installer, so the installer can replace it.
    Installed,
    Zip,
    Mac,
    Linux,
}

/// What `AppId` is in `installer/highwater.iss`.
#[cfg(any(windows, test))]
const APP_ID: &str = "{6E0B6C53-52E8-4E0C-9F0B-5C1B7D0A4F27}";

pub fn kind() -> Kind {
    if cfg!(target_os = "macos") {
        Kind::Mac
    } else if !cfg!(windows) {
        Kind::Linux
    } else if installed() {
        Kind::Installed
    } else {
        Kind::Zip
    }
}

fn installed() -> bool {
    let exe = std::env::current_exe().ok();
    let here = exe.as_deref().and_then(Path::parent).and_then(Path::to_str);
    here.zip(install_folder()).is_some_and(|(here, there)| same_folder(here, &there))
}

/// Where the installer says it put Highwater for this person.
#[cfg(windows)]
fn install_folder() -> Option<String> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let key = wide(&format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{APP_ID}_is1"));
    let name = wide("InstallLocation");
    let mut found = [0u16; 2048];
    let mut bytes = std::mem::size_of_val(&found) as u32;
    // SAFETY: both names end in a zero, and `bytes` is the size of `found`.
    let failed = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), found.as_mut_ptr().cast(), &mut bytes)
    };
    let end = found.iter().position(|c| *c == 0)?;
    (failed == 0).then(|| String::from_utf16(&found[..end]).ok()).flatten()
}

#[cfg(not(windows))]
fn install_folder() -> Option<String> {
    None
}

fn same_folder(a: &str, b: &str) -> bool {
    let plain = |s: &str| s.trim_end_matches('\\').to_lowercase();
    !plain(a).is_empty() && plain(a) == plain(b)
}

/// Where an update comes from.
struct Source {
    folder: String,
    /// The installer's file name.
    name: String,
    /// What curl may use, for the first address and for redirects.
    protocols: &'static str,
}

impl Source {
    /// None unless the version is plain numbers, as `updates::check` returns it.
    fn of(version: &str) -> Option<Self> {
        updates::parts(version)?;
        let name = format!("highwater-v{version}-windows-x64-setup.exe");
        // For trying a broken download by hand. Release builds don't have it.
        #[cfg(debug_assertions)]
        if let Ok(folder) = std::env::var("HIGHWATER_UPDATE_FROM") {
            return Some(Self { folder, name, protocols: "=http,https" });
        }
        let folder = format!("https://github.com/jparkerweb/highwater/releases/download/v{version}");
        Some(Self { folder, name, protocols: "=https" })
    }

    fn address(&self, file: &str) -> String {
        format!("{}/{file}", self.folder)
    }
}

/// A file's checksum in the release's list, in lower case. The name must match exactly.
fn listed(list: &str, name: &str) -> Option<String> {
    list.lines().find_map(|line| {
        let (sum, rest) = line.trim_end().split_once(' ')?;
        // Two spaces, or a space and a star, come before the name.
        let found = rest.strip_prefix([' ', '*'])? == name;
        (found && sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit())).then(|| sum.to_ascii_lowercase())
    })
}

fn checksum(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut sum = Sha256::new();
    let mut part = vec![0; 1 << 16];
    loop {
        match file.read(&mut part)? {
            0 => break,
            n => sum.update(&part[..n]),
        }
    }
    Ok(sum.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn check(path: &Path, want: &str) -> Result<(), Halt> {
    match checksum(path) {
        Ok(sum) if sum == want => Ok(()),
        Ok(_) => {
            let _ = fs::remove_file(path);
            Err(failed("The download doesn't match the release's checksum, so it was deleted."))
        }
        Err(_) => Err(failed("The download couldn't be read.")),
    }
}

/// The size of the file being sent, from the headers curl saved. Each redirect adds a block of its own.
fn length(headers: &str) -> Option<u64> {
    let (mut sent, mut size) = (false, None);
    for line in headers.lines() {
        if line.starts_with("HTTP/") {
            sent = line.split(' ').nth(1).is_some_and(|code| code.starts_with('2'));
            size = None;
        } else if let Some((name, value)) = line.split_once(':')
            && sent
            && name.eq_ignore_ascii_case("content-length")
        {
            size = value.trim().parse().ok().filter(|n| *n > 0);
        }
    }
    size
}

/// Why curl gave up, from its exit code.
fn trouble(code: Option<i32>) -> &'static str {
    match code {
        Some(5..=7) => "GitHub couldn't be reached. Check your internet connection.",
        Some(22) => "GitHub didn't have the file.",
        Some(23) => "The download couldn't be saved. The disk may be full.",
        Some(63) => "The download is larger than it should be.",
        _ => "The download stopped before it was finished.",
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum State {
    Offer,
    Downloading { got: u64, total: Option<u64> },
    Checking,
    Installing,
    Manual { reason: String },
}

/// Why the job ended early.
#[derive(Debug)]
enum Halt {
    /// Canceled, or Highwater is closing.
    Stopped,
    Failed(String),
}

fn failed(why: &str) -> Halt {
    Halt::Failed(why.to_owned())
}

/// A new folder for one download, removed again unless the installer is still using it.
struct Folder {
    path: PathBuf,
    /// Held open, which tells another Highwater's `sweep` to leave the folder alone.
    held: Option<File>,
    keep: bool,
}

impl Folder {
    fn new() -> std::io::Result<Self> {
        let nanos = std::time::UNIX_EPOCH.elapsed().unwrap_or_default().as_nanos();
        let path = std::env::temp_dir().join(format!("{FOLDER}{}-{nanos}", std::process::id()));
        fs::create_dir(&path)?;
        let held = File::create(path.join("in-use")).ok();
        Ok(Self { path, held, keep: false })
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        self.held = None;
        // A program that was just stopped, or a virus scanner, can hold a file for a moment.
        for _ in 0..10 {
            if self.keep || fs::remove_dir_all(&self.path).is_ok() || !self.path.exists() {
                break;
            }
            sleep(Duration::from_millis(100));
        }
    }
}

/// Remove folders left by earlier updates. Right after an update the installer is still closing, so
/// one in use is tried again for a while.
pub fn sweep() {
    for _ in 0..4 {
        if sweep_in(&std::env::temp_dir()) {
            break;
        }
        sleep(Duration::from_secs(20));
    }
}

/// False if a folder had to stay.
fn sweep_in(dir: &Path) -> bool {
    let mut clean = true;
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let ours = name.strip_prefix(FOLDER).is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit() || b == b'-'));
        if !ours || !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        // Windows won't rename a folder while something in it is open, so nothing in use is touched.
        let aside = entry.path().with_file_name(format!("{name}-0"));
        clean &= fs::rename(entry.path(), &aside).is_ok() && fs::remove_dir_all(&aside).is_ok();
    }
    clean
}

/// One update, on its own thread. The window draws `state`.
pub struct Job {
    state: Mutex<State>,
    /// Only changed while `state` is locked, so a cancel can't cross with the next step.
    stop: AtomicBool,
    showing: AtomicBool,
    wake: Box<dyn Fn() + Send + Sync>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Job {
    pub fn new(state: State, wake: impl Fn() + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(state),
            stop: AtomicBool::new(false),
            showing: AtomicBool::new(true),
            wake: Box::new(wake),
            thread: Mutex::default(),
        })
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    /// The person chose Update now.
    pub fn start(self: &Arc<Self>, version: &str) {
        match Source::of(version) {
            Some(from) => self.start_from(from),
            None => self.set(State::Manual { reason: "The new version's number couldn't be read.".into() }),
        }
    }

    fn start_from(self: &Arc<Self>, from: Source) {
        {
            let mut state = self.state.lock().unwrap();
            if *state != State::Offer {
                return;
            }
            *state = State::Downloading { got: 0, total: None };
            self.stop.store(false, Ordering::SeqCst);
        }
        let me = self.clone();
        *self.thread.lock().unwrap() = Some(std::thread::spawn(move || {
            // The folder is gone by the time this returns.
            let end = me.work(&from);
            me.set(match end {
                Halt::Stopped => State::Offer,
                Halt::Failed(reason) => State::Manual { reason },
            });
        }));
    }

    /// Stop a download. Once the file is being checked it is too late.
    pub fn cancel(&self) {
        let state = self.state.lock().unwrap();
        if matches!(*state, State::Downloading { .. }) {
            self.stop.store(true, Ordering::SeqCst);
        }
    }

    /// Highwater is closing: stop a download and tidy up, but leave a running installer to its work.
    pub fn leave(&self) {
        {
            let _state = self.state.lock().unwrap();
            self.stop.store(true, Ordering::SeqCst);
        }
        let Some(thread) = self.thread.lock().unwrap().take() else { return };
        let end = Instant::now() + Duration::from_secs(3);
        while !thread.is_finished() && Instant::now() < end {
            sleep(Duration::from_millis(20));
        }
    }

    /// Whether the person can see the window. The installer waits until they can.
    pub fn show(&self, showing: bool) {
        self.showing.store(showing, Ordering::SeqCst);
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    fn set(&self, to: State) {
        *self.state.lock().unwrap() = to;
        (self.wake)();
    }

    /// Go on to the next state, unless the job was stopped.
    fn step(&self, to: State) -> Result<(), Halt> {
        {
            let mut state = self.state.lock().unwrap();
            if self.stopped() {
                return Err(Halt::Stopped);
            }
            if *state == to {
                return Ok(());
            }
            *state = to;
        }
        (self.wake)();
        Ok(())
    }

    /// Everything after Update now. It only returns when there is no update to wait for any more.
    fn work(&self, from: &Source) -> Halt {
        self.try_work(from).err().unwrap_or(Halt::Stopped)
    }

    fn try_work(&self, from: &Source) -> Result<(), Halt> {
        let mut folder = Folder::new().map_err(|_| failed("The download couldn't be saved."))?;
        let list = folder.path.join("SHA256SUMS.txt");
        self.fetch(from, "SHA256SUMS.txt", &list, MOST_LIST, |_, _| Ok(()))?;
        let sums = fs::read(&list).map_err(|_| failed("The download couldn't be read."))?;
        let want = listed(&String::from_utf8_lossy(&sums), &from.name)
            .ok_or_else(|| failed("The release has no checksum for the installer, so it can't be checked."))?;
        let setup = folder.path.join(&from.name);
        self.fetch(from, &from.name, &setup, MOST, |got, total| self.step(State::Downloading { got, total }))?;
        while !self.showing.load(Ordering::SeqCst) {
            if self.stopped() {
                return Err(Halt::Stopped);
            }
            sleep(Duration::from_millis(200));
        }
        self.step(State::Checking)?;
        check(&setup, &want)?;
        self.step(State::Installing)?;
        // No /SUPPRESSMSGBOXES, so an error in the installer is shown.
        let installer = Command::new(&setup)
            .args(["/SILENT", "/SP-", "/NORESTART", "/NOCANCEL", "/REOPEN=1"])
            .spawn()
            .map_err(|_| failed("The installer couldn't be started. Security software may have blocked it."))?;
        Err(self.watch(installer, &mut folder))
    }

    /// Wait for the installer. It asks Highwater to quit, so this normally ends with the app.
    fn watch(&self, mut installer: Child, folder: &mut Folder) -> Halt {
        loop {
            if self.stopped() {
                folder.keep = true;
                return Halt::Stopped;
            }
            match installer.try_wait() {
                Ok(None) => sleep(Duration::from_millis(200)),
                Ok(Some(end)) if end.success() => {
                    return failed("The installer finished, but this Highwater is still open. Quit it from the tray menu, then open it again.");
                }
                _ => return failed("The installer stopped before it was finished."),
            }
        }
    }

    /// Load one file with curl, telling `progress` how many bytes there are so far, and of how many.
    fn fetch(&self, from: &Source, file: &str, to: &Path, most: u64, progress: impl Fn(u64, Option<u64>) -> Result<(), Halt>) -> Result<(), Halt> {
        let curl = find("curl").ok_or_else(|| failed("Downloading needs curl, which isn't on this computer."))?;
        let headers = to.with_extension("headers");
        let mut child = command(&curl)
            // The person's own curl settings are read too, for a proxy, but may not turn off certificate checks.
            .args(["-sfL", "--no-insecure", "--proto", from.protocols, "--proto-redir", from.protocols, "--connect-timeout", "20"])
            // Slow is fine, stalled isn't.
            .args(["--speed-limit", "500", "--speed-time", "30", "--max-filesize", &most.to_string()])
            .arg("--dump-header")
            .arg(&headers)
            .arg("-o")
            .arg(to)
            .arg(from.address(file))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| failed("The download couldn't be started."))?;
        let mut total = None;
        let end = loop {
            let ended = child.try_wait();
            let got = fs::metadata(to).map_or(0, |m| m.len());
            if total.is_none() {
                total = fs::read(&headers).ok().and_then(|h| length(&String::from_utf8_lossy(&h)));
            }
            let go_on = if self.stopped() {
                Err(Halt::Stopped)
            } else if got > most {
                Err(failed(trouble(Some(63))))
            } else {
                progress(got, total)
            };
            if let Err(halt) = go_on {
                let _ = child.kill();
                let _ = child.wait();
                return Err(halt);
            }
            match ended {
                Ok(None) => sleep(Duration::from_millis(100)),
                Ok(Some(end)) => break end.code(),
                Err(_) => break None,
            }
        };
        if end == Some(0) { Ok(()) } else { Err(failed(trouble(end))) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    const NAME: &str = "highwater-v1.2.3-windows-x64-setup.exe";
    /// The checksum of "abc".
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn installed_only_in_the_installers_folder() {
        let here = r"C:\Users\Me\Programs\Highwater";
        assert!(same_folder(here, here));
        assert!(same_folder(here, r"c:\users\me\programs\HIGHWATER"));
        assert!(same_folder(here, r"C:\Users\Me\Programs\Highwater\"));
        assert!(!same_folder(here, r"C:\Users\Me\Programs\Highwater2"));
        assert!(!same_folder(here, ""));
        assert!(!same_folder("", ""));
    }

    #[test]
    fn the_installer_uses_the_same_names() {
        let script = include_str!("../installer/highwater.iss");
        assert!(script.contains(&format!("AppId={{{APP_ID}")));
        assert!(script.contains("OutputBaseFilename=highwater-v{#Version}-windows-x64-setup"));
    }

    #[test]
    fn addresses_come_from_plain_versions_only() {
        let s = Source::of("1.2.3").unwrap();
        assert_eq!(s.address(&s.name), format!("https://github.com/jparkerweb/highwater/releases/download/v1.2.3/{NAME}"));
        assert_eq!(s.protocols, "=https");
        assert!(Source::of("1.2.3/../evil").is_none());
    }

    #[test]
    fn checksums_are_found_by_exact_name() {
        let other = "0".repeat(64);
        let list = format!("{other}  highwater-v1.2.3-windows-x64.zip\n{other}  old-{NAME}\n{other}  {NAME}.sig\n{ABC}  {NAME}\r\n");
        assert_eq!(listed(&list, NAME).as_deref(), Some(ABC));
        assert_eq!(listed(&format!("{} *{NAME}", ABC.to_uppercase()), NAME).as_deref(), Some(ABC));
        assert_eq!(listed(&format!("{other}  old-{NAME}\n{other}  {NAME}.sig"), NAME), None);
        assert_eq!(listed(&format!("{}  {NAME}", &ABC[1..]), NAME), None);
        assert_eq!(listed(&format!("{}g  {NAME}", &ABC[1..]), NAME), None);
        assert_eq!(listed("", NAME), None);
    }

    #[test]
    fn a_file_must_match_its_checksum() {
        let folder = Folder::new().unwrap();
        let file = folder.path.join("file");
        fs::write(&file, "abc").unwrap();
        let upper = listed(&format!("{}  {NAME}", ABC.to_uppercase()), NAME).unwrap();
        assert!(check(&file, &upper).is_ok());
        assert!(matches!(check(&file, &"0".repeat(64)), Err(Halt::Failed(_))));
        assert!(!file.exists(), "a file that doesn't match is deleted");
    }

    #[test]
    fn size_comes_from_the_last_answer() {
        let hop = "HTTP/1.1 302 Found\r\nContent-Length: 12\r\n\r\n";
        assert_eq!(length(hop), None);
        assert_eq!(length(&format!("{hop}HTTP/2 200\r\ncontent-length: 5000\r\n\r\n")), Some(5000));
        assert_eq!(length(&format!("{hop}HTTP/2 200\r\nserver: x\r\n\r\n")), None);
    }

    #[test]
    fn sweeping_takes_only_our_folders() {
        let folder = Folder::new().unwrap();
        let dir = &folder.path;
        for name in ["highwater-update-12-34", "highwater-update-12-35-0", "highwater-update-notes", "highwater-update-", "other"] {
            fs::create_dir(dir.join(name)).unwrap();
            fs::write(dir.join(name).join("file"), "x").unwrap();
        }
        fs::write(dir.join("highwater-update-5"), "a file, not a folder").unwrap();
        assert!(sweep_in(dir));
        let mut left: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["highwater-update-", "highwater-update-5", "highwater-update-notes", "in-use", "other"]);
    }

    #[cfg(windows)]
    #[test]
    fn sweeping_leaves_a_folder_in_use() {
        let folder = Folder::new().unwrap();
        let busy = folder.path.join("highwater-update-1-2");
        fs::create_dir(&busy).unwrap();
        fs::write(busy.join("setup.exe"), "x").unwrap();
        let held = File::create(busy.join("in-use")).unwrap();
        assert!(!sweep_in(&folder.path));
        assert!(busy.join("setup.exe").exists());
        drop(held);
        assert!(sweep_in(&folder.path));
        assert!(!busy.exists());
    }

    /// Serves a checksum list and an installer on this computer. With `slow`, the installer never ends.
    fn serve(sum: &str, slow: bool) -> Source {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let folder = format!("http://{}", listener.local_addr().unwrap());
        let list = format!("{sum}  {NAME}\n");
        std::thread::spawn(move || {
            for mut to in listener.incoming().flatten() {
                let mut ask = [0; 2048];
                let n = to.read(&mut ask).unwrap_or(0);
                let body = if String::from_utf8_lossy(&ask[..n]).contains("SHA256SUMS") { &list } else { "abc" };
                let size = if slow && body == "abc" { 5_000_000 } else { body.len() };
                let _ = write!(to, "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n{body}");
                while slow && body == "abc" && to.write_all(&[0; 1000]).is_ok() {
                    sleep(Duration::from_millis(50));
                }
            }
        });
        Source { folder, name: NAME.into(), protocols: "=http" }
    }

    fn wait(job: &Job, what: impl Fn(&State) -> bool) -> State {
        let end = Instant::now() + Duration::from_secs(20);
        while !what(&job.state()) {
            assert!(Instant::now() < end, "still {:?}", job.state());
            sleep(Duration::from_millis(10));
        }
        job.state()
    }

    fn job() -> Arc<Job> {
        Job::new(State::Offer, || {})
    }

    fn reason(job: &Job) -> String {
        match wait(job, |s| matches!(s, State::Manual { .. })) {
            State::Manual { reason } => reason,
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_download_that_does_not_match_never_runs() {
        let j = job();
        j.start_from(serve(&"0".repeat(64), false));
        assert!(reason(&j).contains("checksum"));
    }

    #[test]
    fn an_installer_that_cannot_start_says_so() {
        // The right checksum, but three letters are no program.
        let j = job();
        j.start_from(serve(ABC, false));
        assert!(reason(&j).contains("couldn't be started"));
    }

    #[test]
    fn a_download_can_be_canceled_and_started_again() {
        let j = job();
        j.start_from(serve(ABC, true));
        wait(&j, |s| matches!(s, State::Downloading { got: 1.., total: Some(5_000_000) }));
        j.cancel();
        wait(&j, |s| *s == State::Offer);
        j.start_from(serve(&"0".repeat(64), false));
        assert!(reason(&j).contains("checksum"));
    }

    #[test]
    fn the_installer_waits_for_the_window() {
        let j = job();
        j.show(false);
        j.start_from(serve(ABC, false));
        wait(&j, |s| matches!(s, State::Downloading { got: 3, .. }));
        sleep(Duration::from_millis(600));
        assert!(matches!(j.state(), State::Downloading { .. }));
        j.show(true);
        assert!(reason(&j).contains("couldn't be started"));
    }

    #[test]
    fn closing_highwater_ends_a_download() {
        let j = job();
        j.start_from(serve(ABC, true));
        wait(&j, |s| matches!(s, State::Downloading { got: 1.., .. }));
        j.leave();
        assert_eq!(j.state(), State::Offer);
    }

    #[cfg(windows)]
    #[test]
    fn an_installer_that_ends_too_soon_says_why() {
        for (code, words) in [("1", "stopped before"), ("0", "still open")] {
            let mut folder = Folder::new().unwrap();
            let installer = Command::new("cmd").args(["/C", "exit", code]).spawn().unwrap();
            let end = job().watch(installer, &mut folder);
            assert!(matches!(&end, Halt::Failed(why) if why.contains(words)), "{end:?}");
            assert!(!folder.keep);
        }
    }

    #[cfg(windows)]
    #[test]
    fn closing_highwater_leaves_the_installer_its_folder() {
        let mut folder = Folder::new().unwrap();
        let path = folder.path.clone();
        // Waits for its input to close, which it does when the test is over.
        let mut installer = Command::new("cmd").args(["/C", "set /p x="]).stdin(Stdio::piped()).spawn().unwrap();
        let input = installer.stdin.take();
        let j = job();
        j.leave();
        assert!(matches!(j.watch(installer, &mut folder), Halt::Stopped));
        drop(folder);
        assert!(path.exists());
        drop(input);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn no_connection_says_so() {
        let j = job();
        // Nothing listens on a port that was just given back.
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        j.start_from(Source { folder: format!("http://127.0.0.1:{port}"), name: NAME.into(), protocols: "=http" });
        assert!(reason(&j).contains("internet connection"));
    }
}
