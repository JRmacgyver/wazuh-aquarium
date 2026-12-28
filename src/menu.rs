//! The settings menu, drawn over the live aquarium so every change is visible at once.

use crate::fish::species::{SpeciesId, ALL_SPECIES};
use crate::gfx::ui::{rgba, Painter};
use crate::hud::{card, Labels, ACCENT, DIM, WARM, WHITE};
use crate::lang::{in_lang, Lang};
use crate::scene::place::ALL_PLACES;
use crate::sys::settings::{Lock, Settings};
use crate::sys::wazuh::{span, Board};

const PAGES: [&str; 5] = ["Fish", "Scripts", "Display", "Screensaver", "Connection"];
const PER_PAGE: usize = 9;
const IDLE: [u32; 8] = [0, 1, 2, 5, 10, 15, 30, 60];
const OFF_AFTER: [u32; 6] = [0, 30, 60, 120, 240, 480];
const TEXT: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const FIGURES: [Option<SpeciesId>; 4] = [Some(SpeciesId::Diver), Some(SpeciesId::Turtle), Some(SpeciesId::Mermaid), None];

/// What a click asks the program to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Changed,
    Preview,
}

#[derive(Clone, Debug, PartialEq)]
enum Row {
    Group(String),
    Size,
    Jobs,
    Job(String),
    Place,
    Bubbles,
    Panel,
    Labels,
    Text,
    Time,
    Smooth,
    Idle,
    Lock,
    OffAfter,
    Info,
}

#[derive(Clone, Debug, PartialEq)]
enum Hit {
    Toggle,
    Page(usize),
    Sheet(i32),
    Step(Row, i32),
    Preview,
}

#[derive(Default)]
pub struct Menu {
    pub open: bool,
    page: usize,
    sheet: usize,
    hits: Vec<([f32; 4], Hit)>,
    body: Option<[f32; 4]>,
    /// Minutes until the desktop's own lock starts, looked up once when the menu opens.
    pub desktop_delay: Option<u32>,
}

/// The neighbour of `now` in `list`, going round at the ends.
fn step<T: PartialEq + Copy>(list: &[T], now: T, by: i32) -> T {
    let at = list.iter().position(|v| *v == now).unwrap_or(0) as i32;
    list[(at + by).rem_euclid(list.len() as i32) as usize]
}

fn minutes(m: u32) -> String {
    match m {
        0 => "Never".into(),
        1 => "1 minute".into(),
        60 => "1 hour".into(),
        m if m > 60 => format!("{} hours", m / 60),
        m => format!("{m} minutes"),
    }
}

fn on_off(v: bool) -> String {
    if v { "On" } else { "Off" }.into()
}

fn fish_name(id: SpeciesId) -> String {
    in_lang(id.name(), Lang::En).to_string()
}

impl Settings {
    fn change(&mut self, row: &Row, by: i32, b: &Board) {
        match row {
            Row::Group(g) => {
                let fish: Vec<SpeciesId> = ALL_SPECIES.into_iter().filter(|s| !crate::fish::critters::is_critter(*s)).collect();
                let next = step(&fish, self.species_of(g), by);
                self.species.insert(g.clone(), next);
            }
            Row::Size => self.size = step(&[0, 1, 2], self.size, by),
            Row::Jobs => self.jobs = !self.jobs,
            Row::Job(key) => {
                if let Some(j) = b.jobs.iter().find(|j| j.key() == *key) {
                    let next = step(&FIGURES, self.figure_of(j), by);
                    self.figures.insert(key.clone(), next);
                }
            }
            Row::Place => {
                let all: Vec<_> = ALL_PLACES.into_iter().map(Some).chain([None]).collect();
                self.place = step(&all, self.place, by);
            }
            Row::Bubbles => self.bubbles = step(&[0, 1, 2], self.bubbles, by),
            Row::Panel => self.panel = !self.panel,
            Row::Labels => self.labels = if self.labels == Labels::Off { Labels::All } else { Labels::Off },
            Row::Text => self.text = step(&TEXT, self.text, by),
            Row::Time => self.tod = step(&[None, Some(0), Some(1), Some(2), Some(3)], self.tod, by),
            Row::Smooth => self.smooth = !self.smooth,
            Row::Idle => self.idle = step(&IDLE, self.idle, by),
            Row::Lock => self.lock = step(&[Lock::Desktop, Lock::Always, Lock::Never], self.lock, by),
            Row::OffAfter => self.off_after = step(&OFF_AFTER, self.off_after, by),
            Row::Info => {}
        }
    }
}

impl Menu {
    pub fn show(&mut self, page: usize) {
        self.open = true;
        self.page = page.min(PAGES.len() - 1);
    }

    /// The rows of the open page: (what it changes, name, value).
    fn rows(&self, set: &Settings, b: &Board) -> Vec<(Row, String, String)> {
        let row = |r: Row, name: &str, value: String| (r, name.to_string(), value);
        match self.page {
            0 => {
                let mut v: Vec<_> = b.groups.iter().map(|(g, n)| (Row::Group(g.clone()), format!("{g} ({n})"), fish_name(set.species_of(g)))).collect();
                v.push(row(Row::Size, "Fish size", ["Small", "Normal", "Large"][set.size.min(2)].into()));
                v
            }
            1 => {
                let mut v = vec![row(Row::Jobs, "Show running scripts", on_off(set.jobs))];
                v.extend(b.jobs.iter().map(|j| (Row::Job(j.key()), format!("{} · {}", j.title, j.host), set.figure_of(j).map(fish_name).unwrap_or_else(|| "Hidden".into()))));
                v
            }
            2 => vec![
                row(Row::Place, "Background", set.place.map(|p| p.name()).unwrap_or("Different every day").into()),
                row(Row::Bubbles, "Bubbles", ["Few", "Normal", "Many"][set.bubbles.min(2)].into()),
                row(Row::Panel, "Status panel", on_off(set.panel)),
                row(Row::Labels, "Names under the fish", on_off(set.labels != Labels::Off)),
                row(Row::Text, "Text size", format!("{:.0}%", set.text * 100.0)),
                row(Row::Time, "Time of day", match set.tod { None => "Follow the clock", Some(0) => "Morning", Some(1) => "Noon", Some(2) => "Sunset", Some(_) => "Night" }.into()),
                row(Row::Smooth, "Movement", if set.smooth { "Smoothest (60 fps)" } else { "Save power (30 fps)" }.into()),
            ],
            3 => vec![
                row(Row::Idle, "Start when idle for", minutes(set.idle)),
                row(Row::Lock, "Lock the screen afterwards", match set.lock { Lock::Desktop => "Same as desktop", Lock::Always => "Always", Lock::Never => "Never" }.into()),
                row(Row::OffAfter, "Turn off after", minutes(set.off_after)),
            ],
            _ => b.sources.iter().map(|(a, age, fresh)| (Row::Info, a.clone(), if *fresh { "Connected".to_string() } else { age.map(|x| format!("Silent for {}", span(x as u32))).unwrap_or_else(|| "No answer yet".into()) })).collect(),
        }
    }

    fn hint(&self, set: &Settings) -> Option<(String, u32)> {
        match self.page {
            1 => Some(("A figure swims in when the script starts and out when it ends.".into(), DIM)),
            3 => match self.desktop_delay {
                Some(d) if set.idle > 0 && d <= set.idle => Some((format!("The desktop's own lock starts first, after {}. Choose a shorter time here.", minutes(d.max(1))), WARM)),
                _ => Some(("It does not start during videos or full-screen games.".into(), DIM)),
            },
            4 => Some(("The addresses are in the settings file, on the lines that start with feed.".into(), DIM)),
            _ => None,
        }
    }

    pub fn over(&self, c: Option<(f32, f32)>) -> bool {
        let inside = |r: &[f32; 4], (x, y): (f32, f32)| x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3];
        c.is_some_and(|c| self.body.as_ref().is_some_and(|b| inside(b, c)) || self.hits.iter().any(|h| inside(&h.0, c)))
    }

    /// Handles a click. `None` if it was not on the menu.
    pub fn click(&mut self, x: f32, y: f32, set: &mut Settings, b: &Board) -> Option<Action> {
        let hit = self.hits.iter().rev().find(|(r, _)| x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]).map(|h| h.1.clone())?;
        match hit {
            Hit::Toggle => self.open = !self.open,
            Hit::Page(i) => {
                self.page = i;
                self.sheet = 0;
            }
            Hit::Sheet(by) => self.sheet = (self.sheet as i32 + by).max(0) as usize,
            Hit::Preview => return Some(Action::Preview),
            Hit::Step(row, by) => {
                set.change(&row, by, b);
                return Some(Action::Changed);
            }
        }
        None
    }

    pub fn draw(&mut self, p: &mut Painter, w: f32, h: f32, scale: f32, cursor: Option<(f32, f32)>, set: &Settings, b: &Board) {
        self.hits.clear();
        self.body = None;
        // The menu must fit a small window even when the text size is set large.
        let s = scale.min(w / 660.0).min(h / 610.0);
        let (px, pad) = (14.0 * s, 20.0 * s);
        let lh = p.line_height(px);
        let mut hits = Vec::new();
        let mut button = |p: &mut Painter, r: [f32; 4], text: &str, on: bool, hit: Hit| {
            let over = cursor.is_some_and(|(x, y)| x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]);
            p.rect(r[0], r[1], r[2], r[3], 8.0 * s, if on { rgba(ACCENT, 0.92) } else { rgba(0xFFFFFF, if over { 0.22 } else { 0.1 }) });
            let tw = p.measure(px, on, text);
            p.text(r[0] + (r[2] - tw) * 0.5, r[1] + (r[3] - lh) * 0.5, px, on, if on { rgba(0x04121C, 1.0) } else { rgba(WHITE, 0.96) }, text);
            hits.push((r, hit));
        };
        if !self.open {
            let r = [20.0 * s, 20.0 * s, 108.0 * s, 36.0 * s];
            p.rect(r[0], r[1], r[2], r[3], 8.0 * s, rgba(0x05121F, 0.7));
            button(p, r, "Settings", false, Hit::Toggle);
            self.hits = hits;
            return;
        }
        let rows = self.rows(set, b);
        let sheets = rows.len().div_ceil(PER_PAGE).max(1);
        self.sheet = self.sheet.min(sheets - 1);
        let shown = &rows[(self.sheet * PER_PAGE).min(rows.len())..((self.sheet + 1) * PER_PAGE).min(rows.len())];
        let (rh, bw) = (40.0 * s, 600.0 * s);
        let count = shown.len().max(4) as f32;
        let bh = pad * 2.0 + 34.0 * s + 14.0 * s + 34.0 * s + 14.0 * s + rh * count + 12.0 * s + lh + 14.0 * s + 36.0 * s;
        let (x, y) = (24.0 * s, ((h - bh) * 0.5).max(12.0 * s));
        card(p, x, y, bw, bh, s);
        self.body = Some([x, y, bw, bh]);
        p.text(x + pad, y + pad, 20.0 * s, true, rgba(WHITE, 1.0), "Aquarium settings");
        button(p, [x + bw - pad - 72.0 * s, y + pad - 3.0 * s, 72.0 * s, 32.0 * s], "Close", false, Hit::Toggle);
        let mut cy = y + pad + 48.0 * s;
        let tab = (bw - pad * 2.0 - 6.0 * s * 4.0) / 5.0;
        for (i, name) in PAGES.iter().enumerate() {
            button(p, [x + pad + i as f32 * (tab + 6.0 * s), cy, tab, 34.0 * s], name, i == self.page, Hit::Page(i));
        }
        cy += 48.0 * s;
        if shown.is_empty() {
            p.text(x + pad, cy + (rh - lh) * 0.5, px, false, rgba(DIM, 0.95), "Nothing to show until Wazuh answers.");
        }
        let (arrow, value_w) = (32.0 * s, 178.0 * s);
        for (i, (row, name, value)) in shown.iter().enumerate() {
            let ry = cy + i as f32 * rh;
            let ty = ry + (rh - lh) * 0.5;
            let vx = x + bw - pad - arrow * 2.0 - value_w;
            let name = crate::hud::Hud::fit(p, px, name, vx - x - pad - 10.0 * s);
            p.text(x + pad, ty, px, false, rgba(WHITE, 0.96), &name);
            let value = crate::hud::Hud::fit(p, px, value, value_w - 8.0 * s);
            let vw = p.measure(px, true, &value);
            p.text(vx + arrow + (value_w - vw) * 0.5, ty, px, true, rgba(ACCENT, 1.0), &value);
            if *row != Row::Info {
                button(p, [vx, ry + 4.0 * s, arrow, rh - 8.0 * s], "‹", false, Hit::Step(row.clone(), -1));
                button(p, [vx + arrow + value_w, ry + 4.0 * s, arrow, rh - 8.0 * s], "›", false, Hit::Step(row.clone(), 1));
            }
        }
        cy += rh * count + 12.0 * s;
        if let Some((text, c)) = self.hint(set) {
            let small = 12.5 * s;
            let text = crate::hud::Hud::fit(p, small, &text, bw - pad * 2.0);
            p.text(x + pad, cy, small, false, rgba(c, 0.95), &text);
        }
        cy += lh + 14.0 * s;
        button(p, [x + pad, cy, 210.0 * s, 36.0 * s], "Show the screensaver", false, Hit::Preview);
        if sheets > 1 {
            let label = format!("{} / {}", self.sheet + 1, sheets);
            let lw = p.measure(px, false, &label);
            let rx = x + bw - pad;
            button(p, [rx - 80.0 * s, cy, 80.0 * s, 36.0 * s], "More", false, if self.sheet + 1 < sheets { Hit::Sheet(1) } else { Hit::Sheet(-(sheets as i32)) });
            p.text(rx - 92.0 * s - lw, cy + (36.0 * s - lh) * 0.5, px, false, rgba(DIM, 0.95), &label);
        }
        self.hits = hits;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::wazuh::Job;

    fn board() -> Board {
        let job = |n: usize| Job { host: "box".into(), unit: format!("u{n}"), title: format!("Job {n}"), figure: Some(SpeciesId::Turtle), ..Default::default() };
        Board { groups: vec![("Servers".into(), 3)], jobs: (0..20).map(job).collect(), ..Default::default() }
    }

    fn press(m: &mut Menu, set: &mut Settings, b: &Board, want: &Hit) -> Option<Action> {
        m.draw(&mut Painter::new(), 1280.0, 720.0, 1.0, None, set, b);
        let r = m.hits.iter().find(|h| h.1 == *want).unwrap_or_else(|| panic!("{want:?} is not on the page")).0;
        m.click(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5, set, b)
    }

    #[test]
    fn clicking_changes_the_settings() {
        let (mut m, mut set, b) = (Menu { open: true, ..Default::default() }, Settings::default(), board());
        let before = set.species_of("Servers");
        assert_eq!(press(&mut m, &mut set, &b, &Hit::Step(Row::Group("Servers".into()), 1)), Some(Action::Changed));
        assert_ne!(set.species_of("Servers"), before);
        press(&mut m, &mut set, &b, &Hit::Step(Row::Group("Servers".into()), -1));
        assert_eq!(set.species_of("Servers"), before);
        press(&mut m, &mut set, &b, &Hit::Page(3));
        press(&mut m, &mut set, &b, &Hit::Step(Row::Idle, 1));
        assert_eq!(set.idle, 15);
        assert_eq!(press(&mut m, &mut set, &b, &Hit::Preview), Some(Action::Preview));
        press(&mut m, &mut set, &b, &Hit::Toggle);
        assert!(!m.open);
    }

    #[test]
    fn long_script_lists_are_split_into_sheets() {
        let (mut m, mut set, b) = (Menu { open: true, page: 1, ..Default::default() }, Settings::default(), board());
        press(&mut m, &mut set, &b, &Hit::Sheet(1));
        press(&mut m, &mut set, &b, &Hit::Sheet(1));
        // Turtle, one step on, is the mermaid; two more hide it.
        let last = Hit::Step(Row::Job("box/u19".into()), 1);
        press(&mut m, &mut set, &b, &last);
        assert_eq!(set.figure_of(&b.jobs[19]), Some(SpeciesId::Mermaid));
        press(&mut m, &mut set, &b, &last);
        assert_eq!(set.figure_of(&b.jobs[19]), None);
        assert_eq!(set.figure_of(&b.jobs[18]), Some(SpeciesId::Turtle));
    }

    #[test]
    fn everything_fits_a_small_window() {
        for (w, h) in [(480.0, 270.0), (1280.0, 720.0), (3840.0, 2160.0)] {
            for page in 0..PAGES.len() {
                let mut m = Menu { open: true, page, ..Default::default() };
                m.draw(&mut Painter::new(), w, h, 2.0, None, &Settings::default(), &board());
                for (r, hit) in &m.hits {
                    assert!(r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= w && r[1] + r[3] <= h, "{hit:?} at {r:?} in {w}x{h}");
                }
            }
        }
    }
}
