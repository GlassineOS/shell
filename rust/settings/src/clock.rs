// SPDX-License-Identifier: GPL-2.0-or-later
//! Date and time: the zone, the clock's look and the network's time.
use crate::backend::Backend;
use crate::sys::{at, exists, home, read, remove, run, write};
use std::collections::BTreeMap;
use glassine_text::{m, tr};

/// the bar shows it now, not at its next look
const BAR: &[&str] = &["glassine-shell", "status"];
const ZONES: &str = "/usr/share/zoneinfo";
const REGIONS: [&str; 9] = [m!("Africa"), m!("America"), m!("Antarctica"), m!("Asia"), m!("Atlantic"), m!("Australia"), m!("Europe"), m!("Indian"), m!("Pacific")];

#[derive(Clone, Debug)]
pub struct Clock { pub zone: (String, String), pub h24: bool, pub ntp: bool, pub synced: String, zones: Option<BTreeMap<String, Vec<String>>> }

impl Default for Clock {
    fn default() -> Clock { Clock { zone: ("Europe".into(), "Berlin".into()), h24: true, ntp: true, synced: String::new(), zones: None } }
}

/// "Los_Angeles", "Argentina/Ushuaia" as a person reads it
pub fn city(c: &str) -> String { c.rsplit('/').next().unwrap_or(c).replace('_', " ") }

/// a zone's region as shown; its name stays the id
pub fn region(r: &str) -> &str { REGIONS.iter().find(|x| **x == r).map_or(r, |x| tr(x)) }

fn clock12() -> String { home() + "/.config/glassine-shell/clock12" }

fn find(dir: &std::path::Path, base: &std::path::Path, to: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            find(&p, base, to);
        } else if let Ok(r) = p.strip_prefix(base) {
            to.push(r.to_string_lossy().into_owned());
        }
    }
}

impl Clock {
    pub fn sample() -> Clock {
        let z = [("Africa", "Cairo Johannesburg Lagos Nairobi"), ("America", "Chicago Los_Angeles Mexico_City New_York Sao_Paulo Toronto Vancouver"),
            ("Asia", "Bangkok Dubai Kolkata Seoul Shanghai Singapore Tokyo"), ("Australia", "Adelaide Brisbane Melbourne Perth Sydney"),
            ("Europe", "Amsterdam Athens Berlin Brussels Dublin Helsinki Lisbon London Madrid Paris Prague Rome Stockholm Vienna Warsaw Zurich"),
            ("Pacific", "Auckland Fiji Honolulu")];
        let zones = z.iter().map(|(r, c)| (r.to_string(), c.split(' ').map(String::from).collect())).collect();
        Clock { synced: glassine_text::tr!("today at 19:02").into(), zones: Some(zones), ..Clock::default() }
    }

    pub fn read(&mut self) {
        self.h24 = !exists(clock12());
        self.ntp = !exists("/etc/glassine/ntp-off");
        let real = std::fs::canonicalize("/etc/localtime").ok().and_then(|p| p.strip_prefix(ZONES).ok().map(|p| p.to_string_lossy().into_owned()));
        if let Some((r, c)) = real.unwrap_or_else(|| read("/etc/timezone")).split_once('/') {
            self.zone = (r.into(), c.into());
        }
        let t = std::fs::metadata("/var/lib/glassine/ntp-synced").and_then(|m| m.modified()).ok();
        self.synced = t.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|t| at(Some(t.as_secs() as i64), glassine_text::tr!("%-d %b at %H:%M"))).unwrap_or_default();
    }

    /// region -> its cities; read once
    pub fn zones(&mut self) -> &BTreeMap<String, Vec<String>> {
        self.zones.get_or_insert_with(|| REGIONS.iter().filter_map(|r| {
            let (d, mut c) = (std::path::Path::new(ZONES).join(r), Vec::new());
            find(&d, &d, &mut c);
            c.sort();
            (!c.is_empty()).then(|| (r.to_string(), c))
        }).collect())
    }

    /// the time as the bar shows it
    pub fn now(h24: bool) -> String {
        if h24 {
            return at(None, "%H:%M");
        }
        let time = at(None, "%-I:%M");
        if at(None, "%H").as_str() < "12" { glassine_text::tr!("{time} am", time = time) } else { glassine_text::tr!("{time} pm", time = time) }
    }
}

impl Backend {
    /// what became of saving something
    pub fn saved(&mut self, r: Result<(), String>) {
        if let Err(e) = r {
            self.bg(move |post| post.error(glassine_text::tr!("Could not save the setting"), e));
        }
    }

    pub fn set_zone(&mut self, region: &str, city: &str) {
        self.clock.zone = (region.into(), city.into());
        self.root_then(&["timezone", &format!("{region}/{city}")], BAR);
    }

    pub fn set_h24(&mut self, on: bool) {
        self.clock.h24 = on;
        if !self.demo {
            let r = if on { remove(&clock12()) } else { write(&clock12(), "") };
            self.saved(r.map_err(|e| e.to_string()));
            self.bg(|_| { run(BAR, 20); });
        }
    }

    pub fn set_ntp(&mut self, on: bool) {
        self.clock.ntp = on;
        self.root(&["ntp", if on { "on" } else { "off" }]);
    }
}
