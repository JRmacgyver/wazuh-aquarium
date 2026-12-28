//! The status board's data: Wazuh agents and scheduled scripts, read from small read-only feeds.
//!
//! Each server runs `server/aquarium_feed.py`, which answers a plain HTTP request with one
//! tab-separated line per agent or script. The aquarium holds no password or key: all it can ever
//! see is what those lines contain.

use super::settings::Settings;
use super::{Category, ProcEntry, Snapshot};
use crate::fish::species::SpeciesId;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_secs(5);
const TIMEOUT: Duration = Duration::from_secs(3);
const MAX_REPLY: u64 = 64 * 1024;
const MAX_LINES: usize = 200;
/// After this long without an answer the last known state no longer counts as current.
const STALE: f32 = 45.0;
/// A script that takes a second would never be seen: its figure stays at least this long.
const VISIT: u32 = 60;
/// More figures than this at once would crowd out the fish.
const MAX_VISITORS: usize = 6;

/// What a swimmer stands for.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Role {
    #[default]
    Program,
    Agent(Agent),
    Job(Job),
}

/// How a swimmer looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Normal,
    /// Offline, or nothing heard from Wazuh: grey, slow, near the bottom.
    Dim,
    /// High alert within the last hour.
    Amber,
    /// Critical alert within the last hour, or a failed script.
    Red,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub group: String,
    pub online: bool,
    /// False while the feed itself is silent: the state above is then only the last known one.
    pub known: bool,
    /// Seconds since the agent last reported.
    pub seen: u32,
    pub os: String,
    /// Alerts in the last 24 hours: critical, high, medium, low.
    pub alerts: [u32; 4],
    /// Critical and high alerts in the last hour.
    pub recent: [u32; 2],
    /// Everything reported in the last hour.
    pub events: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Job {
    pub host: String,
    pub unit: String,
    pub title: String,
    pub figure: Option<SpeciesId>,
    pub running: bool,
    pub failed: bool,
    /// Seconds since it last started.
    pub age: Option<u32>,
}

impl Job {
    pub fn key(&self) -> String {
        format!("{}/{}", self.host, self.unit)
    }

    fn visiting(&self) -> bool {
        self.running || self.age.is_some_and(|a| a < VISIT)
    }
}

/// "45 s", "12 min", "3 h", "2 days".
pub fn span(secs: u32) -> String {
    match secs {
        0..=89 => format!("{secs} s"),
        90..=5399 => format!("{} min", (secs + 30) / 60),
        5400..=172_799 => format!("{} h", (secs + 1800) / 3600),
        _ => format!("{} days", secs / 86400),
    }
}

impl Role {
    pub fn mood(&self) -> Mood {
        match self {
            Role::Program => Mood::Normal,
            Role::Agent(a) if !a.online || !a.known => Mood::Dim,
            Role::Agent(a) if a.recent[0] > 0 => Mood::Red,
            Role::Agent(a) if a.recent[1] > 0 => Mood::Amber,
            Role::Agent(_) => Mood::Normal,
            Role::Job(j) if j.failed && !j.running => Mood::Red,
            Role::Job(_) => Mood::Normal,
        }
    }

    /// The second line under the name, if there is something to say.
    pub fn note(&self) -> Option<String> {
        match self {
            Role::Program => None,
            Role::Agent(a) if !a.known => Some("no news".into()),
            Role::Agent(a) if !a.online => Some(format!("offline, last seen {} ago", span(a.seen))),
            Role::Agent(a) if a.recent[0] > 0 => Some(plural(a.recent[0], "critical alert")),
            Role::Agent(a) if a.recent[1] > 0 => Some(plural(a.recent[1], "high alert")),
            Role::Agent(_) => None,
            Role::Job(j) if j.failed && !j.running => Some(format!("failed on {}", j.host)),
            Role::Job(j) => Some(format!("on {}", j.host)),
        }
    }
}

pub fn plural(n: u32, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// One feed: its address, the last good answer and how long ago that was.
#[derive(Clone, Debug, Default)]
pub struct Source {
    pub addr: String,
    pub agents: Vec<Agent>,
    pub jobs: Vec<Job>,
    pub age: Option<f32>,
}

impl Source {
    pub fn fresh(&self) -> bool {
        self.age.is_some_and(|a| a < STALE)
    }
}

/// What the status panel and the settings menu show.
#[derive(Clone, Debug, Default)]
pub struct Board {
    /// No server is set up at all.
    pub unset: bool,
    pub total: u32,
    pub online: u32,
    pub offline: Vec<(String, u32)>,
    pub alerts: [u32; 4],
    pub running: Vec<(String, String)>,
    pub failed: Vec<(String, String)>,
    /// (address, seconds since the last answer, still current?)
    pub sources: Vec<(String, Option<f32>, bool)>,
    pub groups: Vec<(String, u32)>,
    pub jobs: Vec<Job>,
}

// --- Reading a feed --------------------------------------------------------------

/// Names come from other machines: keep them short and printable.
fn clean(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control() && *c != '=').take(max).collect::<String>().trim().to_string()
}

pub fn parse(text: &str) -> Option<(Vec<Agent>, Vec<Job>)> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "aquarium 1" {
        return None;
    }
    let (mut agents, mut jobs) = (Vec::new(), Vec::new());
    for line in lines.take(MAX_LINES) {
        let f: Vec<&str> = line.split('\t').collect();
        let num = |i: usize| f.get(i).and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(0);
        match f[0] {
            "agent" if f.len() >= 14 => agents.push(Agent {
                id: clean(f[1], 12),
                name: clean(f[2], 32),
                group: clean(f[3], 24),
                online: f[4] == "1",
                known: true,
                seen: num(5),
                os: clean(f[6], 40),
                alerts: [num(7), num(8), num(9), num(10)],
                recent: [num(11), num(12)],
                events: num(13),
            }),
            "job" if f.len() >= 8 => jobs.push(Job {
                host: clean(f[1], 32),
                unit: clean(f[2], 48),
                title: clean(f[3], 40),
                figure: SpeciesId::from_key(f[4]).filter(|s| crate::fish::critters::is_critter(*s)),
                running: f[5] == "1",
                failed: f[6] == "1",
                age: f[7].trim().parse().ok(),
            }),
            _ => {}
        }
    }
    Some((agents, jobs))
}

fn fetch(addr: &str) -> Option<(Vec<Agent>, Vec<Job>)> {
    let to = addr.to_socket_addrs().ok()?.next()?;
    let mut s = TcpStream::connect_timeout(&to, TIMEOUT).ok()?;
    s.set_read_timeout(Some(TIMEOUT)).ok()?;
    s.set_write_timeout(Some(TIMEOUT)).ok()?;
    s.write_all(b"GET /aquarium HTTP/1.0\r\n\r\n").ok()?;
    let mut raw = Vec::new();
    // A silent or endless server must not hold the thread: size and total time are both limited.
    let until = Instant::now() + TIMEOUT * 2;
    let mut part = [0u8; 4096];
    loop {
        match s.read(&mut part) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&part[..n]),
            Err(_) => return None,
        }
        if raw.len() as u64 > MAX_REPLY || Instant::now() > until {
            return None;
        }
    }
    let text = String::from_utf8_lossy(&raw);
    let (head, body) = text.split_once("\r\n\r\n")?;
    let status = head.lines().next()?;
    if status.split_whitespace().nth(1) != Some("200") {
        return None;
    }
    parse(body)
}

pub fn spawn(tx: Sender<Vec<Source>>, stop: Arc<AtomicBool>, addrs: Vec<String>) {
    std::thread::spawn(move || {
        let mut sources: Vec<Source> = addrs.into_iter().map(|addr| Source { addr, ..Default::default() }).collect();
        let mut last: Vec<Option<Instant>> = vec![None; sources.len()];
        while !stop.load(Ordering::Relaxed) {
            let began = Instant::now();
            for (s, at) in sources.iter_mut().zip(&mut last) {
                if let Some((agents, jobs)) = fetch(&s.addr) {
                    s.agents = agents;
                    s.jobs = jobs;
                    *at = Some(Instant::now());
                }
                s.age = at.map(|t| t.elapsed().as_secs_f32());
            }
            if tx.send(sources.clone()).is_err() {
                return;
            }
            while began.elapsed() < POLL && !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    });
}

// --- From feeds to swimmers --------------------------------------------------------

/// The kind of fish a group gets until another one is chosen in the menu.
pub fn default_species(group: &str) -> SpeciesId {
    match group.to_lowercase().as_str() {
        "servers" => SpeciesId::Whale,
        "workstations" => SpeciesId::BlueTang,
        "laptops" => SpeciesId::Clown,
        _ => [SpeciesId::YellowTang, SpeciesId::Idol, SpeciesId::Bream, SpeciesId::Bonito][(crate::util::hash_str(group) % 4) as usize],
    }
}

/// `target_len` turns memory into length; this is the reverse, for a length we choose ourselves.
fn weight(scale: f32) -> f32 {
    crate::sim::BASE_MB * scale.powf(1.0 / 0.3)
}

fn swimmer(key: String, name: String, species: SpeciesId, scale: f32, busy: f32, role: Role) -> ProcEntry {
    ProcEntry { key, name, detail: String::new(), category: Category::Other, school: false, mem_mb: weight(scale), cpu: busy, procs: 1, pid: 0, conns: 0, countries: Vec::new(), fresh: Vec::new(), role, species: Some(species) }
}

pub fn snapshot(sources: &[Source], set: &Settings) -> Snapshot {
    let mut b = Board { unset: sources.is_empty() && set.feeds.is_empty(), ..Default::default() };
    let mut entries = Vec::new();
    let mut busy_total = 0.0f32;
    let size = [0.75, 1.0, 1.35][set.size.min(2)];
    for s in sources {
        let fresh = s.fresh();
        b.sources.push((s.addr.clone(), s.age, fresh));
        for a in &s.agents {
            let mut a = a.clone();
            a.known = fresh;
            b.total += 1;
            if fresh && a.online {
                b.online += 1;
            } else if fresh {
                b.offline.push((a.name.clone(), a.seen));
            }
            for (sum, n) in b.alerts.iter_mut().zip(a.alerts) {
                *sum += n;
            }
            match b.groups.iter_mut().find(|g| g.0 == a.group) {
                Some(g) => g.1 += 1,
                None => b.groups.push((a.group.clone(), 1)),
            }
            let species = set.species_of(&a.group);
            // Whales and rays are large already; the reef fish are enlarged so they can be read.
            let own = match species {
                SpeciesId::Whale => 1.5,
                SpeciesId::Manta | SpeciesId::Shark => 1.0,
                _ => 1.55,
            };
            // The more an agent reports, the livelier its fish.
            let busy = if a.online && fresh { (a.events as f32 / 12.0).min(12.0) } else { 0.0 };
            busy_total += busy;
            entries.push(swimmer(format!("agent:{}", a.id), a.name.clone(), species, own * size, busy, Role::Agent(a)));
        }
        for j in &s.jobs {
            b.jobs.push(j.clone());
            if !fresh {
                continue;
            }
            if j.running {
                b.running.push((j.title.clone(), j.host.clone()));
            }
            if j.failed {
                b.failed.push((j.title.clone(), j.host.clone()));
            }
        }
    }
    b.groups.sort();
    if set.jobs {
        let live: Vec<Job> = sources.iter().filter(|s| s.fresh()).flat_map(|s| s.jobs.iter()).filter(|j| j.visiting()).cloned().collect();
        let figures = live.into_iter().filter_map(|j| set.figure_of(&j).map(|f| (j, f)));
        for (j, figure) in figures.take(MAX_VISITORS) {
            entries.push(swimmer(format!("job:{}", j.key()), j.title.clone(), figure, size, 1.5, Role::Job(j)));
        }
    }
    let count = entries.len() as u32;
    Snapshot { entries, cpu_total: 8.0 + busy_total * 1.5, mem_used_gb: 1.0, mem_total_gb: 4.0, proc_count: count, conn_count: 0, board: Some(b), ..Default::default() }
}

// --- Sample data --------------------------------------------------------------------

/// Made-up machines for `--demo`: one offline, one with a fresh alert, and scripts that come and go.
#[derive(Default)]
pub struct Sample {
    time: f32,
}

impl Sample {
    pub fn step(&mut self, dt: f32) -> Vec<Source> {
        self.time += dt;
        let agent = |id: &str, name: &str, group: &str, online: bool, os: &str, alerts: [u32; 4], recent: [u32; 2], events: u32| Agent {
            id: id.into(),
            name: name.into(),
            group: group.into(),
            online,
            known: true,
            seen: if online { 20 } else { 11_000 },
            os: os.into(),
            alerts,
            recent,
            events,
        };
        let agents = vec![
            agent("001", "atlas", "Servers", true, "Debian GNU/Linux 13", [0, 1, 32, 14], [0, 0], 9),
            agent("002", "nautilus", "Servers", true, "Ubuntu 24.04", [0, 0, 9, 106], [0, 0], 60),
            agent("003", "library", "Servers", true, "Ubuntu 24.04", [0, 0, 1, 2], [0, 0], 2),
            agent("004", "playroom", "Workstations", true, "Linux Mint 22.3", [0, 7, 0, 11], [0, 2], 14),
            agent("005", "study", "Workstations", true, "Windows 11 Pro", [0, 0, 321, 185], [0, 0], 30),
            agent("006", "travel", "Laptops", false, "Windows 11 Home", [0, 2, 12, 5], [0, 0], 0),
            agent("007", "kitchen", "Laptops", true, "Windows 11 Home", [1, 3, 40, 9], [1, 0], 25),
        ];
        let t = self.time;
        let job = |host: &str, unit: &str, title: &str, figure: SpeciesId, from: f32, len: f32| {
            let at = (t + 90.0 - from).rem_euclid(90.0);
            Job { host: host.into(), unit: unit.into(), title: title.into(), figure: Some(figure), running: at < len, failed: false, age: Some(if at < len { at as u32 } else { VISIT + at as u32 }) }
        };
        let jobs = vec![
            job("nautilus", "backup", "Nightly backup", SpeciesId::Diver, 0.0, 55.0),
            job("nautilus", "cleanup", "Quarantine cleanup", SpeciesId::Turtle, 8.0, 60.0),
            job("nautilus", "screensaver", "TV screensaver", SpeciesId::Mermaid, 4.0, 50.0),
        ];
        vec![Source { addr: "sample data".into(), agents, jobs, age: Some(1.0) }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEED: &str = "aquarium 1\nagent\t004\treef-pc\tWorkstations\t1\t40\tLinux Mint\t0\t7\t0\t11\t0\t0\t5\nagent\t006\told\tLaptops\t0\t7300\tWindows\t0\t0\t0\t0\t0\t0\t0\njob\tbox\tbackup\tNightly backup\tdiver\t0\t0\t12\njob\tbox\told\tOld\tshark\t0\t1\t999\nnoise\nagent\tshort\n";

    fn source(age: Option<f32>) -> Vec<Source> {
        let (agents, jobs) = parse(FEED).unwrap();
        vec![Source { addr: "x".into(), agents, jobs, age }]
    }

    #[test]
    fn a_feed_is_read_and_junk_is_skipped() {
        let (agents, jobs) = parse(FEED).unwrap();
        assert_eq!((agents.len(), jobs.len()), (2, 2));
        assert_eq!(agents[0].alerts, [0, 7, 0, 11]);
        assert!(!agents[1].online);
        assert_eq!(jobs[0].figure, Some(SpeciesId::Diver));
        // Only the three figures may be named; a shark is not one of them.
        assert_eq!(jobs[1].figure, None);
        assert!(parse("<html>").is_none());
        assert!(parse("").is_none());
        assert_eq!(clean("a\u{1b}[31m=b", 40), "a[31mb");
    }

    #[test]
    fn agents_and_recent_jobs_become_swimmers() {
        let s = snapshot(&source(Some(2.0)), &Settings::default());
        let keys: Vec<&str> = s.entries.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, ["agent:004", "agent:006", "job:box/backup"]);
        let b = s.board.unwrap();
        assert_eq!((b.total, b.online, b.offline.len()), (2, 1, 1));
        assert_eq!(s.entries[1].role.mood(), Mood::Dim);
        let off = Settings { jobs: false, ..Default::default() };
        assert_eq!(snapshot(&source(Some(2.0)), &off).entries.len(), 2);
    }

    #[test]
    fn only_a_missing_setup_counts_as_not_set_up() {
        let unset = |sources: &[Source], feeds: Vec<String>| snapshot(sources, &Settings { feeds, ..Default::default() }).board.unwrap().unset;
        assert!(unset(&[], Vec::new()));
        // Set up, but not answered yet.
        assert!(!unset(&[], vec!["x".into()]));
        assert!(!unset(&source(None), Vec::new()));
    }

    #[test]
    fn old_answers_are_never_shown_as_current() {
        let s = snapshot(&source(Some(600.0)), &Settings::default());
        assert!(s.entries.iter().all(|e| e.role.mood() == Mood::Dim));
        let b = s.board.unwrap();
        assert_eq!((b.total, b.online), (2, 0));
        assert!(!b.sources[0].2);
        assert!(b.running.is_empty());
    }

    #[test]
    fn a_feed_is_fetched_over_http() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let t = std::thread::spawn(move || {
            for reply in [format!("HTTP/1.0 200 OK\r\n\r\n{FEED}"), "HTTP/1.0 403 Forbidden\r\n\r\naquarium 1\n".to_string()] {
                let (mut s, _) = l.accept().unwrap();
                let mut buf = [0u8; 256];
                let _ = s.read(&mut buf);
                s.write_all(reply.as_bytes()).unwrap();
            }
        });
        assert_eq!(fetch(&addr).unwrap().0.len(), 2);
        assert!(fetch(&addr).is_none());
        t.join().unwrap();
    }

    #[test]
    fn spans_read_naturally() {
        assert_eq!([span(20), span(600), span(11_000), span(200_000)], ["20 s", "10 min", "3 h", "2 days"]);
    }
}
