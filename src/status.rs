//! The status panel and the agent card, drawn instead of the original's CPU and memory panel.

use crate::gfx::ui::{rgba, Color, Painter};
use crate::hud::{card, Hud, View, ACCENT, DIM, GREEN, RED, WARM, WHITE};
use crate::sys::wazuh::{plural, span, Board, Mood, Role};

/// The second line under a name stands in the water and not on the panel: lighter colours, and
/// alerts in bold, so that it reads over green kelp and pale sand. (colour, bold)
pub fn note_style(m: Mood) -> (u32, bool) {
    match m {
        Mood::Normal => (0xD6ECF8, false),
        Mood::Dim => (0xE6EDF1, false),
        Mood::Amber => (0xFFC67A, true),
        Mood::Red => (0xFF9C90, true),
    }
}

/// The panel's lines: (left text, colour, right text, bold).
fn lines(b: &Board) -> Vec<(String, u32, String, bool)> {
    let mut out = Vec::new();
    let line = |l: String, c: u32, r: String| (l, c, r, false);
    if b.unset {
        out.push(("No servers set up yet".into(), WARM, String::new(), true));
        out.push(line("Add feed= lines to".into(), DIM, String::new()));
        out.push(line("/etc/wazuh-aquarium/settings.txt".into(), DIM, String::new()));
    }
    let quiet: Vec<&(String, Option<f32>, bool)> = b.sources.iter().filter(|s| !s.2).collect();
    let all_quiet = !b.sources.is_empty() && quiet.len() == b.sources.len();
    if b.total > 0 && !(all_quiet) {
        let c = if b.online == b.total { GREEN } else { WARM };
        out.push((format!("{} of {} online", b.online, b.total), c, String::new(), true));
    }
    for (name, seen) in b.offline.iter().take(4) {
        out.push(line(format!("{name} is offline"), WARM, span(*seen)));
    }
    if b.offline.len() > 4 {
        out.push(line(format!("and {} more", b.offline.len() - 4), DIM, String::new()));
    }
    for (addr, age, _) in quiet {
        let when = age.map(|a| span(a as u32)).unwrap_or_else(|| "never".into());
        out.push(line(format!("No answer from {addr}"), RED, when));
    }
    if b.total > 0 {
        out.push(line("Critical alerts, 24 h".into(), if b.alerts[0] > 0 { RED } else { DIM }, b.alerts[0].to_string()));
        out.push(line("High alerts, 24 h".into(), if b.alerts[1] > 0 { WARM } else { DIM }, b.alerts[1].to_string()));
        out.push(line("Medium and low".into(), DIM, (b.alerts[2] + b.alerts[3]).to_string()));
    }
    for (title, host) in b.failed.iter().take(3) {
        out.push(line(format!("{title} failed"), RED, host.clone()));
    }
    for (title, host) in b.running.iter().take(4) {
        out.push(line(title.clone(), ACCENT, host.clone()));
    }
    out
}

impl Hud {
    pub fn draw_status(&mut self, p: &mut Painter, v: &View, b: &Board) {
        let s = v.scale;
        let (px, pad) = (13.0 * s, 16.0 * s);
        let row = p.line_height(px) + 5.0 * s;
        let list = lines(b);
        let gap = 26.0 * s;
        let title = "Wazuh Aquarium";
        let m = (v.hour * 60.0).round() as i32;
        let clock = format!("{:02}:{:02}", (m / 60).rem_euclid(24), m.rem_euclid(60));
        let tag = if v.demo { "SAMPLE" } else { "" };
        let mut inner = p.measure(px, true, title) + gap + p.measure(px, false, &clock) + if v.demo { p.measure(px, true, tag) + 14.0 * s } else { 0.0 };
        for (l, _, r, bold) in &list {
            inner = inner.max(p.measure(px, *bold, l) + if r.is_empty() { 0.0 } else { gap + p.measure(px, true, r) });
        }
        let inner = inner.max(230.0 * s).min(v.area[2] - v.area[0] - 80.0 * s);
        let (w, h) = (inner + pad * 2.0, pad * 2.0 + row * (list.len() + 1) as f32 + 6.0 * s);
        let (x, y) = (v.area[2] - w - 20.0 * s, v.area[1] + 20.0 * s);
        card(p, x, y, w, h, s);
        let mut cy = y + pad - 1.0 * s;
        let tw = p.text(x + pad, cy, px, true, rgba(WHITE, 0.98), title);
        if v.demo {
            p.text(x + pad + tw + 14.0 * s, cy, px, true, rgba(WARM, 0.95), tag);
        }
        let cw = p.measure(px, false, &clock);
        p.text(x + w - pad - cw, cy, px, false, rgba(DIM, 0.95), &clock);
        cy += row + 6.0 * s;
        for (l, c, r, bold) in &list {
            let rw = p.measure(px, true, r);
            let l = Self::fit(p, px, l, inner - rw - 8.0 * s);
            p.text(x + pad, cy, px, *bold, rgba(*c, 0.98), &l);
            p.text(x + w - pad - rw, cy, px, true, rgba(if *c == DIM { WHITE } else { *c }, 0.95), r);
            cy += row;
        }
        self.panel_rect = Some([x, y, w, h]);
    }

    /// The card beside the pointer: everything known about one agent or script.
    pub fn draw_role_card(&self, p: &mut Painter, v: &View, title: &str, role: &Role, fade: f32) {
        let Some((mx, my)) = v.cursor else { return };
        if fade < 0.05 {
            return;
        }
        let s = v.scale;
        let mut rows: Vec<(String, String, Color)> = Vec::new();
        let mut add = |l: &str, r: String, c: u32| rows.push((l.to_string(), r, rgba(c, 0.98)));
        match role {
            Role::Program => return,
            Role::Agent(a) => {
                let state = role.note().filter(|_| role.mood() == Mood::Dim).unwrap_or_else(|| "online".into());
                add("Status", state, if role.mood() == Mood::Dim { WARM } else { GREEN });
                add("Group", a.group.clone(), WHITE);
                add("System", a.os.clone(), WHITE);
                add("Critical, 24 h", a.alerts[0].to_string(), if a.alerts[0] > 0 { RED } else { WHITE });
                add("High, 24 h", a.alerts[1].to_string(), if a.alerts[1] > 0 { WARM } else { WHITE });
                add("Medium / low", format!("{} / {}", a.alerts[2], a.alerts[3]), WHITE);
                add("Last hour", plural(a.events, "event"), WHITE);
            }
            Role::Job(j) => {
                add("Runs on", j.host.clone(), WHITE);
                add("State", if j.running { "running".into() } else if j.failed { "failed".into() } else { "finished".into() }, if j.failed && !j.running { RED } else { GREEN });
                add("Started", j.age.map(|a| format!("{} ago", span(a))).unwrap_or_default(), WHITE);
            }
        }
        let (big, px, pad) = (17.0 * s, 13.0 * s, 14.0 * s);
        let row = p.line_height(px) + 4.0 * s;
        let lw = rows.iter().map(|r| p.measure(px, false, &r.0)).fold(0.0, f32::max) + 20.0 * s;
        let rw = rows.iter().map(|r| p.measure(px, true, &r.1)).fold(0.0, f32::max);
        let w = (lw + rw).max(p.measure(big, true, title)) + pad * 2.0;
        let h = pad * 2.0 + p.line_height(big) + 6.0 * s + row * rows.len() as f32;
        let x = if mx + 20.0 * s + w < v.w - 8.0 { mx + 20.0 * s } else { mx - w - 20.0 * s }.max(8.0);
        let y = (my + 20.0 * s).min(v.h - h - 8.0).max(8.0);
        card(p, x, y, w, h, s);
        p.text(x + pad, y + pad - 2.0 * s, big, true, rgba(WHITE, 1.0), title);
        let mut cy = y + pad + p.line_height(big) + 6.0 * s;
        for (l, r, c) in rows {
            p.text(x + pad, cy, px, false, rgba(DIM, 0.95), &l);
            p.text(x + pad + lw, cy, px, true, c, &r);
            cy += row;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_silent_feed_never_reads_as_all_online() {
        let b = Board { total: 6, online: 0, sources: vec![("a".into(), Some(600.0), false)], ..Default::default() };
        let l = lines(&b);
        assert!(!l.iter().any(|r| r.0.contains("online")));
        assert_eq!((l[0].0.as_str(), l[0].1, l[0].2.as_str()), ("No answer from a", RED, "10 min"));
        // Before the very first answer there is nothing to count, only the missing feed.
        let first = Board { sources: vec![("a".into(), None, false)], ..Default::default() };
        assert_eq!(lines(&first).len(), 1);
    }

    /// Contrast of the second line under a name against its plate over the palest sand and water.
    #[test]
    fn the_second_line_reads_over_the_brightest_ground() {
        let lin = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        let light = |rgb: [f32; 3]| 0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2]);
        let parts = |c: u32| [16, 8, 0].map(|s| ((c >> s) & 255) as f32 / 255.0);
        // A pale ground (0xC8E0D8) under the plate that `draw_labels` puts behind the text.
        let (ground, plate, a) = (parts(0xC8E0D8), parts(0x05121F), crate::hud::PLATE);
        let behind = light([0, 1, 2].map(|i| ground[i] * (1.0 - a) + plate[i] * a));
        for m in [Mood::Normal, Mood::Dim, Mood::Amber, Mood::Red] {
            let c = (light(parts(note_style(m).0)) + 0.05) / (behind + 0.05);
            assert!(c >= 3.0, "{m:?}: contrast {c:.1}");
        }
        assert!(note_style(Mood::Red).1 && note_style(Mood::Amber).1);
    }

    #[test]
    fn offline_agents_and_failures_are_named() {
        let b = Board {
            total: 3,
            online: 2,
            offline: vec![("reef-pc".into(), 7200)],
            failed: vec![("Nightly backup".into(), "box".into())],
            sources: vec![("a".into(), Some(1.0), true)],
            ..Default::default()
        };
        let l: Vec<String> = lines(&b).into_iter().map(|r| r.0).collect();
        assert_eq!(l[0], "2 of 3 online");
        assert!(l.contains(&"reef-pc is offline".to_string()) && l.contains(&"Nightly backup failed".to_string()));
    }
}
