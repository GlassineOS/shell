// SPDX-License-Identifier: GPL-2.0-or-later
//! What the setup offers: languages, keyboard layouts, the software packs of packs.conf, and the
//! design's sample places, networks and packs.
use super::Net;
use glassine_text::{m, trn};

/// (code, its own name, in English)
pub const LANGS: [(&str, &str, &str); 8] = [
    ("en-GB", "English (UK)", m!("English")), ("en-US", "English (US)", m!("English")), ("de", "Deutsch", m!("German")), ("fr", "Français", m!("French")),
    ("es", "Español", m!("Spanish")), ("nb", "Norsk bokmål", m!("Norwegian")), ("nl", "Nederlands", m!("Dutch")), ("pl", "Polski", m!("Polish")),
];

/// a keyboard layout: xkb's "LAYOUT [VARIANT]", the letter keys' three rows, a text to try
pub struct Layout { pub id: &'static str, pub name: &'static str, pub xkb: &'static str, pub rows: [&'static str; 3], pub test: &'static str }

const QWERTY: [&str; 3] = ["qwertyuiop[", "asdfghjkl;'", "zxcvbnm,./"];
const QWERTZ: [&str; 3] = ["qwertzuiopü", "asdfghjklöä", "yxcvbnm,.-"];
pub const LAYOUTS: [Layout; 6] = [
    Layout { id: "en-gb", name: m!("English (UK)"), xkb: "gb", rows: QWERTY, test: "Greetings from Dresden" },
    Layout { id: "en-us", name: m!("English (US)"), xkb: "us", rows: QWERTY, test: "Greetings from Dresden" },
    Layout { id: "de", name: m!("German"), xkb: "de", rows: QWERTZ, test: "Grüße aus Dresden" },
    Layout { id: "de-nd", name: m!("German, no dead keys"), xkb: "de nodeadkeys", rows: QWERTZ, test: "Grüße aus Dresden" },
    Layout { id: "fr", name: m!("French (AZERTY)"), xkb: "fr", rows: ["azertyuiop^", "qsdfghjklmù", "wxcvbn,;:!"], test: "Bonjour de Dresde" },
    Layout { id: "no", name: m!("Norwegian"), xkb: "no", rows: ["qwertyuiopå", "asdfghjkløæ", "zxcvbnm,.-"], test: "Hilsen fra Dresden" },
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place { pub name: String, pub zone: String, pub line: String, pub h24: String, pub h12: String }

pub fn sample_places() -> Vec<Place> {
    let p = |name: &str, zone: &str, off: &str, h24: &str, h12: &str| Place { name: name.into(), zone: zone.into(), line: format!("{zone} · {off}"), h24: h24.into(), h12: h12.into() };
    vec![
        p("Dresden, Germany", "Europe/Berlin", "CET, UTC+1", "14:51", "2:51 pm"),
        p("Dresden, Ohio, USA", "America/New_York", "EDT, UTC−4", "09:51", "9:51 am"),
        p("Dresden, Ontario, Canada", "America/Toronto", "EDT, UTC−4", "09:51", "9:51 am"),
    ]
}

pub fn sample_nets() -> Vec<Net> {
    [("Fernweh", 4, "WPA2 · strong", "lock"), ("FRITZ!Box 7590 KQ", 3, "WPA2 · good", "lock"), ("Vodafone-7C21", 2, "WPA3 · fair", "lock"),
     ("Telekom_FON", 2, "Open · sign-in page", ""), ("eduroam", 1, "Enterprise · weak", "badge")]
        .map(|(ssid, bars, line, icon)| Net { ssid: ssid.into(), bars, line: line.into(), icon }).into()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pack {
    pub id: String,
    pub icon: String,
    pub name: String,
    pub desc: String,
    pub apps: String,
    pub mb: u32,
    pub rec: bool,
    pub offered: bool,
    /// Alpine packages, Flathub apps
    pub apk: Vec<String>,
    pub flatpak: Vec<String>,
}

pub fn sample_packs() -> Vec<Pack> {
    [("reading", "menu_book", m!("Reading"), m!("Books, PDFs and comics, tuned for e-ink"), "KOReader · Foliate · Calibre", 420),
     ("notes", "stylus_note", m!("Note-taking"), m!("Handwriting with pen pressure, and typed notes"), "Xournal++ · Rnote · Joplin", 340),
     ("office", "description", m!("Office"), m!("Documents, spreadsheets and slides"), "LibreOffice · Gnumeric", 1150),
     ("writing", "edit_document", m!("Writing"), m!("Distraction-free Markdown with grammar checks"), "Apostrophe · LanguageTool · Pandoc", 260),
     ("containers", "deployed_code", m!("Containers"), m!("Run containers with Podman, under your own account"), "Podman · Compose", 60),
     ("dev", "code", m!("Development"), m!("Editors, compilers and version control"), "Git · VSCodium · Python 3 · build tools", 1400),
     ("science", "nights_stay", m!("Science & education"), m!("Sky charts, maps, flash cards, GIS"), "Stellarium · Marble · WordQuiz · SAGA", 780),
     ("sync", "sync", m!("Sync & backup"), m!("Keep folders in step with your other devices"), "Syncthing · Déjà Dup · Nextcloud", 180),
     ("android", "android", m!("Android apps"), m!("Run Android apps in a window (Waydroid)"), "Waydroid · F-Droid", 1900),
     ("games", "chess", m!("Games"), m!("Slow games that suit a slow screen"), "Chess · Sudoku · Solitaire · Crosswords", 150)]
        .map(|(id, icon, name, desc, apps, mb)| Pack {
            id: id.into(), icon: icon.into(), name: name.into(), desc: desc.into(), apps: apps.into(), mb, rec: mb == 420 || mb == 340, offered: true, ..Pack::default()
        }).into()
}

impl Pack {
    /// offered, and the system can install it
    pub fn fits(&self, flatpak: bool) -> bool { self.offered && (flatpak || self.flatpak.is_empty()) }
}

/// packs.conf: an [id] section per pack
pub fn packs(text: &str) -> Vec<Pack> {
    let mut out: Vec<Pack> = Vec::new();
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some(id) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            out.push(Pack { id: id.into(), ..Pack::default() });
        } else if let (Some(p), Some((k, v))) = (out.last_mut(), l.split_once('=')) {
            let v = v.trim();
            let words = || v.split_whitespace().map(String::from).collect();
            match k.trim() {
                "apk" => p.apk = words(),
                "flatpak" => p.flatpak = words(),
                "mb" => p.mb = v.parse().unwrap_or(0),
                "rec" => p.rec = matches!(v, "1" | "yes" | "true"),
                "status" => p.offered = v == "offered",
                "icon" => p.icon = v.into(),
                "name" => p.name = v.into(),
                "desc" => p.desc = v.into(),
                "apps" => p.apps = v.into(),
                _ => {}
            }
        }
    }
    out
}

/// "1 pack", "3 packs"
pub fn count(n: usize) -> String { trn!(n, "{n} pack", "{n} packs") }

/// "420 MB", "1.15 GB"
pub fn size(mb: u64) -> String {
    if mb < 1000 {
        return format!("{mb} MB");
    }
    format!("{} GB", glassine_text::number(mb as f64 / 1000.0, 2).trim_end_matches('0').trim_end_matches(['.', ',']))
}

/// a pack's size, one decimal
pub fn size1(mb: u32) -> String { if mb >= 1000 { format!("{} GB", glassine_text::number(mb as f64 / 1000.0, 1)) } else { format!("{mb} MB") } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_conf() {
        let p = packs("# x\n[web]\nname = Web\nmb=900\nrec=yes\nstatus=offered\napk=a b\n[games]\nicon=chess\nflatpak=org.a.B\n");
        assert_eq!((p[0].name.as_str(), p[0].mb, p[0].rec, p[0].offered, p[0].apk.len()), ("Web", 900, true, true, 2));
        assert_eq!((p[1].icon.as_str(), p[1].offered, p[1].flatpak.len()), ("chess", false, 1));
        assert!(p[0].fits(false) && !p[1].fits(true));
        let store = &packs("[store]\nstatus=offered\nflatpak=org.a.B\n")[0];
        assert!(store.fits(true) && !store.fits(false), "no Flatpak, no pack from it");
    }

    #[test]
    fn sizes() {
        assert_eq!((size(820), size(1000), size(1150), size1(1150)), ("820 MB".into(), "1 GB".into(), "1.15 GB".into(), "1.1 GB".into()));
    }
}
