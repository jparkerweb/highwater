//! The background: reads allowances on a schedule, follows the logs, keeps history, sends alerts.

use crate::model::*;
use crate::sources::{self, logs::Ledger};
use crate::store::{self, Config, Histories, Shelf, ShelfAccount};
use crate::{alerts, sample};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub enum Cmd {
    Refresh,
    Config(Box<Config>),
    Erase,
    Quit(Sender<()>),
}

#[derive(Clone)]
pub struct Shared {
    snap: Arc<Mutex<Arc<Snapshot>>>,
    tx: Sender<Cmd>,
}

impl Shared {
    pub fn get(&self) -> Arc<Snapshot> {
        self.snap.lock().unwrap().clone()
    }
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
    /// Let the background write everything down before the app leaves.
    pub fn quit(&self) {
        let (tx, rx) = channel();
        self.send(Cmd::Quit(tx));
        let _ = rx.recv_timeout(Duration::from_secs(4));
    }
}

pub fn start(cfg: Config, wake: impl Fn() + Send + Sync + 'static) -> Shared {
    let (tx, rx) = channel();
    let snap = Arc::new(Mutex::new(Arc::new(Snapshot { scanning: true, reading: true, ..Default::default() })));
    let shared = Shared { snap: snap.clone(), tx };
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
    std::thread::spawn(move || {
        let mut w = Worker::new(cfg, snap, wake);
        w.run(rx);
    });
    shared
}

#[derive(Default, Clone)]
struct Status {
    problem: Option<String>,
    outage: Option<String>,
}

struct Worker {
    cfg: Config,
    snap: Arc<Mutex<Arc<Snapshot>>>,
    wake: Arc<dyn Fn() + Send + Sync>,
    ledger: Ledger,
    activity: Arc<Activity>,
    histories: HashMap<String, Arc<History>>,
    status: HashMap<String, Status>,
    sent: alerts::Sent,
    scanning: bool,
    reading: bool,
    newer: Option<String>,
}

type Reply = (Vec<(String, Result<Reading, String>)>, HashMap<Provider, Option<String>>);

impl Worker {
    fn new(cfg: Config, snap: Arc<Mutex<Arc<Snapshot>>>, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        let saved: Histories = store::load("history.json").unwrap_or_default();
        Self {
            cfg,
            snap,
            wake,
            ledger: Ledger::default(),
            activity: Arc::default(),
            histories: saved.into_iter().map(|(k, v)| (k, Arc::new(v))).collect(),
            status: HashMap::new(),
            sent: store::load("alerts.json").unwrap_or_default(),
            scanning: true,
            reading: true,
            newer: None,
        }
    }

    fn publish(&self) {
        let snap = if self.cfg.sample {
            sample::snapshot(now())
        } else {
            let at = now();
            let accounts = self
                .cfg
                .active()
                .map(|cfg| {
                    let history = self.histories.get(&cfg.id).cloned().unwrap_or_default();
                    let status = self.status.get(&cfg.id).cloned().unwrap_or_default();
                    let reading = history.last.clone();
                    let limit = sources::fresh_for(cfg.provider, self.cfg.poll_minutes);
                    let live = reading.as_ref().is_some_and(|r| at - r.at < limit && r.main.resets_at > at);
                    Account { cfg: cfg.clone(), reading, live, problem: status.problem, outage: status.outage, history }
                })
                .collect();
            Snapshot {
                accounts,
                activity: self.activity.clone(),
                scanning: self.scanning,
                reading: self.reading,
                sample: false,
                notices: self.sent.log.clone(),
                newer: self.newer.clone().filter(|_| self.cfg.check_updates),
            }
        };
        *self.snap.lock().unwrap() = Arc::new(snap);
        (self.wake)();
    }

    fn run(&mut self, rx: Receiver<Cmd>) {
        self.publish();
        let (tell, hear) = channel::<Reply>();
        let mut read_busy = false;
        let (tell_newer, hear_newer) = channel();
        let mut next_update = Instant::now();
        let mut next_read = Instant::now();
        let mut next_scan = Instant::now();
        let mut next_save = Instant::now() + Duration::from_secs(120);
        let mut loaded = false;
        loop {
            let t = Instant::now();
            if !self.cfg.sample {
                if t >= next_read && !read_busy {
                    read_busy = true;
                    self.reading = true;
                    self.ask(tell.clone());
                    next_read = t + Duration::from_secs(self.cfg.poll_minutes.max(1) as u64 * 60);
                }
                if self.cfg.check_updates && t >= next_update {
                    let tell = tell_newer.clone();
                    std::thread::spawn(move || tell.send(sources::updates::check()));
                    next_update = t + Duration::from_secs(24 * 60 * 60);
                }
                if t >= next_scan {
                    if !loaded {
                        self.ledger = Ledger::load();
                        self.activity = Arc::new(self.ledger.publish());
                        loaded = true;
                        self.publish();
                    }
                    self.scan();
                    next_scan = Instant::now() + Duration::from_secs(20);
                }
                if t >= next_save {
                    self.save();
                    next_save = t + Duration::from_secs(120);
                }
            }
            while let Ok(reply) = hear.try_recv() {
                read_busy = false;
                self.reading = false;
                self.settle(reply);
            }
            while let Ok(found) = hear_newer.try_recv() {
                match found {
                    Ok(newer) => {
                        self.newer = newer;
                        self.publish();
                    }
                    // Offline, perhaps: try again in an hour.
                    Err(()) => next_update = Instant::now() + Duration::from_secs(60 * 60),
                }
            }
            let wait = if read_busy { 250 } else { 1500 };
            match rx.recv_timeout(Duration::from_millis(wait)) {
                Ok(Cmd::Refresh) => {
                    next_read = Instant::now();
                    next_scan = Instant::now();
                }
                Ok(Cmd::Config(c)) => {
                    let key = |c: &Config| c.active().map(|a| (a.id.clone(), a.home.clone())).collect::<Vec<_>>();
                    if key(&c) != key(&self.cfg) || c.sample != self.cfg.sample {
                        next_read = Instant::now();
                        next_scan = Instant::now();
                    }
                    self.cfg = *c;
                    self.publish();
                }
                Ok(Cmd::Erase) => {
                    self.histories.clear();
                    self.ledger = Ledger::default();
                    self.ledger.dirty = true;
                    self.activity = Arc::default();
                    self.save();
                    self.scanning = true;
                    next_read = Instant::now();
                    next_scan = Instant::now();
                    self.publish();
                }
                Ok(Cmd::Quit(done)) => {
                    if loaded {
                        self.save();
                    }
                    let _ = done.send(());
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// Ask every tool at once, off this thread, so the log keeps moving.
    fn ask(&self, tell: Sender<Reply>) {
        let accounts: Vec<AccountCfg> = self.cfg.active().cloned().collect();
        let outages = self.cfg.check_outages;
        std::thread::spawn(move || {
            let mut kinds: Vec<Provider> = accounts.iter().map(|a| a.provider).collect();
            kinds.sort();
            kinds.dedup();
            let (reads, status) = std::thread::scope(|s| {
                let reads: Vec<_> =
                    accounts.iter().map(|a| s.spawn(move || (a.id.clone(), sources::read(a)))).collect();
                let status: Vec<_> = kinds
                    .iter()
                    .filter(|_| outages)
                    .map(|p| s.spawn(move || (*p, sources::outages::check(*p))))
                    .collect();
                (
                    reads.into_iter().filter_map(|j| j.join().ok()).collect(),
                    status.into_iter().filter_map(|j| j.join().ok()).filter_map(|(p, r)| Some((p, r.ok()?))).collect(),
                )
            });
            let _ = tell.send((reads, status));
        });
    }

    fn settle(&mut self, (reads, outages): Reply) {
        for (id, result) in reads {
            let status = self.status.entry(id.clone()).or_default();
            match result {
                Ok(r) => {
                    status.problem = None;
                    let mut h = self.histories.get(&id).map(|h| (**h).clone()).unwrap_or_default();
                    h.push(&r);
                    self.histories.insert(id, Arc::new(h));
                }
                Err(why) => status.problem = Some(why),
            }
        }
        for a in &self.cfg.accounts {
            let status = self.status.entry(a.id.clone()).or_default();
            if let Some(o) = outages.get(&a.provider) {
                status.outage = o.clone();
            } else if !self.cfg.check_outages {
                status.outage = None;
            }
        }
        self.publish();
        self.save_history();
        if alerting(&self.cfg) {
            let snap = self.snap.lock().unwrap().clone();
            alerts::consider(&self.cfg, &snap, &mut self.sent);
            self.publish();
        }
    }

    fn scan(&mut self) {
        let accounts: Vec<AccountCfg> = self.cfg.active().cloned().collect();
        let curves = self.ledger.scan(&accounts);
        for (id, (main, session, found)) in curves {
            let mut h = self.histories.get(&id).map(|h| (**h).clone()).unwrap_or_default();
            merge(&mut h.points, main);
            merge(&mut h.session, session);
            let window = h.last.as_ref().map_or(found, |r| r.main.window);
            h.settle(window);
            self.histories.insert(id, Arc::new(h));
        }
        if self.ledger.dirty || self.scanning {
            self.activity = Arc::new(self.ledger.publish());
        }
        if self.scanning {
            self.scanning = false;
            self.save();
        }
        self.publish();
    }

    fn save_history(&self) {
        let plain: HashMap<&String, &History> = self.histories.iter().map(|(k, v)| (k, &**v)).collect();
        store::save("history.json", &plain);
        store::save("alerts.json", &self.sent);
        store::save("shelf.json", &shelf(&self.snap.lock().unwrap(), now()));
    }

    fn save(&mut self) {
        if self.ledger.dirty {
            self.ledger.save();
        }
        self.save_history();
    }
}

/// Whether alerts are sent: not on sample data, nor before setup is finished.
fn alerting(cfg: &Config) -> bool {
    !cfg.sample && cfg.setup_done
}

fn merge(into: &mut Vec<Point>, mut more: Vec<Point>) {
    more.sort_by_key(|p| p.at);
    // Keep a point when the value moved, or every half hour.
    let mut last: Option<Point> = None;
    more.retain(|p| {
        let keep = last.is_none_or(|l| (l.left - p.left).abs() > 0.05 || p.at - l.at > 1800);
        if keep {
            last = Some(*p);
        }
        keep
    });
    into.extend(more);
    into.sort_by_key(|p| p.at);
    into.dedup_by_key(|p| p.at);
}

/// What the terminal command may see: no project names, no folders.
pub fn shelf(s: &Snapshot, at: i64) -> Shelf {
    let accounts = s
        .accounts
        .iter()
        .map(|a| {
            let f = a.forecast(at);
            let me = s.activity.id(&a.cfg.id);
            ShelfAccount {
                name: a.cfg.name.clone(),
                provider: a.cfg.provider,
                reading: a.reading.clone(),
                live: a.live,
                problem: a.problem.clone(),
                outage: a.outage.clone(),
                empty_at: f.and_then(|f| f.empty_at),
                spare: f.map(|f| f.spare),
                tokens_24h: s
                    .activity
                    .between(at - DAY, at)
                    .iter()
                    .filter(|b| Some(b.key.account) == me)
                    .map(|b| b.t.all())
                    .sum(),
            }
        })
        .collect();
    Shelf { at, accounts }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alerts_wait_for_setup_and_real_data() {
        for (done, sample, send) in [(false, false, false), (false, true, false), (true, false, true), (true, true, false)] {
            let cfg = Config { setup_done: done, sample, ..Default::default() };
            assert_eq!(alerting(&cfg), send, "setup_done {done}, sample {sample}");
        }
    }
}
