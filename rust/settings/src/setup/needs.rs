// SPDX-License-Identifier: GPL-2.0-or-later
//! What the setup still has to ask: a step is asked only when what it sets is missing, so a reset
//! brings back the steps whose answers it removed, and no others.
//!
//!   account   no desktop account (uid 1000 to 65533) with its home folder. A full reset keeps it:
//!             glassine-home restores it from the record in the home; a wiped home has none.
//!   look      with the account, or with `system` when the account's home has no theme
//!   system    language, location, keyboard: /etc/glassine/setup.conf is missing
//!   network   no saved connection, and setup.conf does not say network=skipped
//!   software  setup.conf is missing, or names packs of which nothing is installed any more. "None
//!             for now" is packs= and is not asked again; a pack that failed is in packs-failed=,
//!             which nobody asks for again, so that it can't keep the setup in place of the desktop.
//!
//! For tests: GLASSINE_SETUP_ROOT stands in for /, GLASSINE_SETUP_PACKS is another packs.conf.
use super::data;
use crate::sys::{exists, read};
use std::collections::HashMap;

pub const ORDER: [&str; 5] = ["account", "look", "system", "network", "software"];
const RUN: &str = "/run/glassine-setup.needs";

fn at(path: &str) -> String { std::env::var("GLASSINE_SETUP_ROOT").unwrap_or_default() + path }

pub fn packs_conf() -> String {
    std::env::var("GLASSINE_SETUP_PACKS").unwrap_or_else(|_| at("/usr/share/glassine/setup/packs.conf"))
}

fn pairs(text: &str) -> HashMap<String, String> {
    text.lines().map(str::trim).filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().into(), v.trim().into())).collect()
}

/// setup.conf; None: there is none
pub fn conf() -> Option<HashMap<String, String>> { std::fs::read_to_string(at("/etc/glassine/setup.conf")).ok().map(|t| pairs(&t)) }

/// the language and the keyboard chosen in the installer, in small letters
pub fn installer(key: &str) -> Option<String> {
    pairs(&read(at("/etc/glassine/settings-applied"))).get(key).filter(|v| !v.is_empty()).map(|v| v.to_lowercase())
}

/// the desktop account's home
pub fn home() -> Option<String> {
    read(at("/etc/passwd")).lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        let uid: u32 = f.get(2)?.parse().ok()?;
        (f.len() >= 7 && (1000..65534).contains(&uid)).then(|| at(f[5]))
    })
}

pub fn needs() -> Vec<&'static str> {
    let (conf, home) = (conf(), home().filter(|h| std::path::Path::new(h).is_dir()));
    let network = std::fs::read_dir(at("/etc/NetworkManager/system-connections")).into_iter().flatten().flatten()
        .any(|f| !f.file_name().to_string_lossy().starts_with('.'));
    let get = |k: &str| conf.as_ref().and_then(|c| c.get(k)).map_or("", String::as_str);
    let gone = || {
        let chosen: Vec<&str> = get("packs").split_whitespace().collect();
        let (all, db) = (data::packs(&read(packs_conf())), read(at("/lib/apk/db/installed")));
        let have = |p: &data::Pack| p.apk.iter().any(|n| db.lines().any(|l| l.strip_prefix("P:") == Some(n)))
            || p.flatpak.iter().any(|i| exists(at("/var/lib/flatpak/app/") + i));
        !chosen.is_empty() && !all.iter().any(|p| chosen.contains(&p.id.as_str()) && have(p))
    };
    ORDER.into_iter().filter(|n| match *n {
        "account" => home.is_none(),
        "look" => home.as_ref().is_none_or(|h| conf.is_none() && !exists(format!("{h}/.config/glassine-shell/theme"))),
        "system" => conf.is_none(),
        "network" => !network && get("network") != "skipped",
        _ => conf.is_none() || gone(),
    }).collect()
}

fn known(text: &str) -> Vec<&'static str> { ORDER.into_iter().filter(|n| text.split([',', ' ', '\n']).any(|w| w.trim() == *n)).collect() }

/// what glassine-session found: it is root, and only root may read the saved networks
pub fn from_session() -> Option<Vec<&'static str>> { std::fs::read_to_string(RUN).ok().map(|t| known(&t)) }

/// the sample asks everything, or what GLASSINE_SETUP_DEMO_NEEDS names
pub fn sample() -> Vec<&'static str> { std::env::var("GLASSINE_SETUP_DEMO_NEEDS").map_or(ORDER.into(), |v| known(&v)) }
