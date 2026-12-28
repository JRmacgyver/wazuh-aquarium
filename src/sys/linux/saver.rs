//! Starts the aquarium when nobody has used the computer for a while (`--watch`).
//!
//! Cinnamon has no way to plug in another screensaver, so this small background process watches the
//! idle time itself. While the aquarium is on screen it asks the desktop not to blank, and when
//! somebody returns the aquarium asks the desktop to lock first, so the password is never skipped.

use super::dbus::{Bus, Writer};
use super::x11;
use crate::sys::settings::{Lock, Settings};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener};
use std::process::Command;
use std::time::Duration;

const SESSION: &str = "org.gnome.SessionManager";
const SESSION_PATH: &str = "/org/gnome/SessionManager";
const SAVER: &str = "org.cinnamon.ScreenSaver";
const SAVER_PATH: &str = "/org/cinnamon/ScreenSaver";
/// "Do not treat the session as idle."
const INHIBIT_IDLE: u32 = 8;

/// Is something (a video, a call) asking for the screen to stay on?
fn inhibited(bus: &mut Bus) -> bool {
    let mut w = Writer::new();
    w.u32(INHIBIT_IDLE);
    bus.call(SESSION, SESSION_PATH, SESSION, "IsInhibited", "u", w.buf).ok().and_then(|m| m.reader().u32()).is_some_and(|v| v != 0)
}

/// Lasts as long as the connection `bus` stays open.
fn inhibit(bus: &mut Bus) -> Result<(), String> {
    let mut w = Writer::new();
    w.string("wazuh-aquarium");
    w.u32(0);
    w.string("The aquarium is on screen");
    w.u32(INHIBIT_IDLE);
    bus.call(SESSION, SESSION_PATH, SESSION, "Inhibit", "susu", w.buf).map(|_| ())
}

fn locked() -> bool {
    Bus::session().ok().and_then(|mut b| b.call(SAVER, SAVER_PATH, SAVER, "GetActive", "", Vec::new()).ok()).and_then(|m| m.reader().u32()).is_some_and(|v| v != 0)
}

fn gsetting(schema: &str, key: &str) -> Option<String> {
    let out = Command::new("gsettings").args(["get", schema, key]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Minutes until the desktop's own screen lock starts, if it is on.
pub fn desktop_delay() -> Option<u32> {
    let v = gsetting("org.cinnamon.desktop.session", "idle-delay")?;
    v.rsplit(' ').next()?.parse::<u32>().ok().filter(|s| *s > 0).map(|s| s / 60)
}

/// Locks the screen if the settings say so. Called before the aquarium leaves the screen.
pub fn lock(set: &Settings) {
    let wanted = match set.lock {
        Lock::Always => true,
        Lock::Never => false,
        // If the desktop's setting cannot be read, locking is the safe answer.
        Lock::Desktop => gsetting("org.cinnamon.desktop.screensaver", "lock-enabled").as_deref() != Some("false"),
    };
    if !wanted {
        return;
    }
    let mut w = Writer::new();
    w.string("");
    let done = Bus::session().and_then(|mut b| b.call_within(Duration::from_secs(4), SAVER, SAVER_PATH, SAVER, "Lock", "s", w.buf));
    if done.is_err() {
        let _ = Command::new("loginctl").arg("lock-session").status();
    }
    // Give the lock screen a moment to cover the desktop.
    std::thread::sleep(Duration::from_millis(400));
}

/// Shows the screensaver now, without locking afterwards.
pub fn preview() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(exe).arg("/s").spawn().map_err(|e| e.to_string())?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Should the aquarium start now?
fn due(idle: Option<Duration>, minutes: u32, waiting: bool) -> bool {
    minutes > 0 && !waiting && idle.is_some_and(|i| i >= Duration::from_secs(minutes as u64 * 60))
}

pub fn watch() -> Result<(), String> {
    // One watcher per user and display.
    let name = format!("wazuh-aquarium-{}-{}", unsafe { libc::getuid() }, std::env::var("DISPLAY").unwrap_or_default());
    let addr = SocketAddr::from_abstract_name(name).map_err(|e| e.to_string())?;
    let Ok(_only) = UnixListener::bind_addr(&addr) else { return Ok(()) };
    if x11::idle().is_none() {
        return Err("The idle time cannot be read: the screensaver needs an X11 session.".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // After the aquarium ends, somebody must use the computer before it may start again.
    let mut waiting = false;
    loop {
        std::thread::sleep(Duration::from_secs(2));
        // Logged out: the display is gone, and so is the reason to run.
        let Some(idle) = x11::idle() else { return Ok(()) };
        let set = Settings::load();
        let limit = Duration::from_secs(set.idle as u64 * 60);
        if waiting && idle < limit {
            waiting = false;
        }
        if !due(Some(idle), set.idle, waiting) || x11::fullscreen_active() || locked() {
            continue;
        }
        let mut bus = Bus::session().ok();
        if bus.as_mut().is_some_and(inhibited) {
            continue;
        }
        if let Some(Err(e)) = bus.as_mut().map(inhibit) {
            eprintln!("the desktop may blank the aquarium: {e}");
        }
        if let Err(e) = Command::new(&exe).args(["/s", "--from-watch"]).status() {
            eprintln!("the aquarium could not start: {e}");
        }
        drop(bus);
        waiting = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_starts_only_after_the_chosen_time() {
        let min = |m: u64| Some(Duration::from_secs(m * 60));
        assert!(due(min(10), 10, false));
        assert!(!due(min(9), 10, false));
        // Switched off, just ended, or idle time unknown.
        assert!(!due(min(500), 0, false));
        assert!(!due(min(500), 10, true));
        assert!(!due(None, 10, false));
    }
}
