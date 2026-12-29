// SPDX-License-Identifier: GPL-2.0-or-later
//! The apps and each one's own settings: its line in eink.conf, bgprio.conf's rules
//! (glassine-bgprio), its drawing (glassine-app-render), its window's mode (glassine-swayd), and
//! where it comes from.
use crate::backend::Backend;
use crate::eink::{app_fluid, app_paint, CONF};
use crate::sys::{exists, home, read, remove, replace, run, why, write};
use glassine_text::tr;
use std::collections::{BTreeMap, HashMap, HashSet};

/// an app's icon by its categories, the first that fits
const ICONS: [(&str, &str); 26] = [
    ("WebBrowser", "public"), ("TerminalEmulator", "terminal"), ("Email", "mail"), ("Calendar", "calendar_month"), ("FileManager", "folder"),
    ("Spreadsheet", "table_chart"), ("WordProcessor", "description"), ("Astronomy", "nights_stay"), ("Geography", "language"), ("Maps", "map"),
    ("Chess", "chess"), ("Game", "sports_esports"), ("Education", "school"), ("Science", "science"), ("Viewer", "menu_book"), ("Literature", "menu_book"),
    ("Audio", "music_note"), ("Video", "movie"), ("Graphics", "draw"), ("Office", "edit_note"), ("Development", "code"), ("PackageManager", "storefront"),
    ("Settings", "settings"), ("System", "settings"), ("Network", "language"), ("Utility", "build"),
];
/// what runs the tablet
const CORE_PKGS: [&str; 5] = ["foot", "thunar", "nautilus", "gnome-software", "glassine-settings"];
const CORE_IDS: [&str; 6] = ["io.github.kolunmi.Bazaar", "org.gnome.Software", "org.gnome.Nautilus", "thunar", "foot", "org.glassine.Settings"];
const UPDATES: &str = "/etc/glassine/flatpak-updates";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From { Core, System, Package, Flatpak, Android }

/// where an app comes from: the package's or the app's name there, the pack that brought it
#[derive(Clone, Debug)]
pub struct Origin { pub from: From, pub id: String, pub pack: Option<String> }

#[derive(Clone, Debug)]
pub struct App {
    /// the desktop file's name
    pub id: String,
    pub name: String,
    pub icon: String,
    /// the name of its line in eink.conf
    line: String,
    /// what a line's name may be a part of
    ident: String,
    /// the program's name for glassine-bgprio
    pub proc: String,
    /// "user" or "system"; empty: no Flatpak
    pub flatpak: &'static str,
    /// in the app drawer; not: only a line in eink.conf
    pub desk: bool,
    pub fav: bool,
    /// its own Fluidity
    pub fluid: Option<&'static str>,
    /// what counts as motion: normal, pages, moving
    pub content: &'static str,
    /// pages=N: a full flash every Nth page; None: the panel program's own count
    pub flash: Option<u32>,
    pub dither: Option<String>,
    /// off, auto, always
    pub freeze: String,
    /// gpu, short, l3, cpu
    pub render: String,
    /// opens over the whole screen
    pub immersive: bool,
    /// just now, by Remove
    pub removed: bool,
}

impl App {
    fn new(id: &str, name: &str, icon: &str) -> App {
        App {
            id: id.into(), name: name.into(), icon: icon.into(), line: id.to_lowercase(), ident: id.to_lowercase(), proc: id.to_lowercase(), flatpak: "", desk: true,
            fav: false, fluid: None, content: "normal", flash: None, dither: None, freeze: "auto".into(), render: "gpu".into(), immersive: false, removed: false,
        }
    }

    /// how many of its settings are its own
    pub fn changes(&self) -> usize {
        [self.fluid.is_some(), self.content != "normal", self.dither.is_some(), self.render != "gpu", self.freeze != "auto", self.immersive].iter().filter(|c| **c).count()
    }
}

#[derive(Default)]
pub struct Apps {
    pub all: Vec<App>,
    /// the desktop files, read once
    desk: Option<Vec<App>>,
    /// the desktop file -> its package
    owners: Option<HashMap<String, String>>,
    /// the package -> the pack that brought it
    packs: Option<HashMap<String, String>>,
    /// the job's word: automatic, notify, off
    pub updates: String,
    /// apps with an update (notify)
    pub pending: usize,
}

fn config(name: &str) -> String { format!("{}/.config/glassine/{name}", home()) }

/// the lines of a file without comments, in words
fn lines(path: &str) -> Vec<Vec<String>> {
    read(path).lines().map(|l| l.split('#').next().unwrap_or("").split_whitespace().map(String::from).collect()).collect()
}

fn app_of(id: &str, dir: &str, text: &str) -> Option<App> {
    let mut e: HashMap<&str, &str> = HashMap::new();
    let mut main = false;
    for l in text.lines().map(str::trim) {
        if l.starts_with('[') {
            main = l == "[Desktop Entry]";
        } else if let (true, Some((k, v))) = (main, l.split_once('=')) {
            e.entry(k.trim()).or_insert(v.trim());
        }
    }
    let get = |k: &str| e.get(k).copied().unwrap_or("");
    if get("Type") != "Application" || get("NoDisplay") == "true" || get("Hidden") == "true" || get("Name").is_empty() {
        return None;
    }
    let cats: Vec<&str> = get("Categories").split(';').collect();
    let mut icon = ICONS.iter().find(|i| cats.contains(&i.0)).map_or("apps", |i| i.1);
    // its own, drawn for e-ink
    if !get("Icon").is_empty() && exists(format!("/usr/share/icons/glassine-mono/scalable/apps/{}.svg", get("Icon"))) {
        icon = get("Icon");
    }
    let mut a = App::new(id, get("Name"), icon);
    if dir.contains("/flatpak/") {
        // (its window's class is the Flatpak's name, whatever StartupWMClass says)
        (a.flatpak, a.proc) = (if dir.starts_with(&home()) { "user" } else { "system" }, id.into());
        return Some(a);
    }
    let prog = get("Exec").split_whitespace().find(|t| *t != "env" && !t.contains('=')).map_or("", |t| t.rsplit('/').next().unwrap_or(t));
    // KOReader's window belongs to its script's interpreter, and so does its line
    let runs = if prog == "koreader" { "luajit" } else { prog };
    let class = get("StartupWMClass").to_lowercase();
    a.ident = [class.as_str(), &id.to_lowercase(), &prog.to_lowercase(), runs].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ");
    a.proc = runs.chars().take(15).collect();
    if !class.is_empty() {
        a.line = class;
    } else if runs != prog {
        a.line = runs.into();
    }
    Some(a)
}

/// the apps of the app drawer, by name
/// what the app drawer leaves out (src/glassine-shell.c, hidden_ids)
fn hidden(files: &[String]) -> Vec<String> {
    files.iter().flat_map(|p| read(p).lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect::<Vec<_>>()).collect()
}

fn desktop_apps() -> Vec<App> {
    let hidden = hidden(&["/usr/share/glassine/grid-hidden".into(), "/etc/glassine/grid-hidden".into(), config("grid-hidden")]);
    let mut seen = HashSet::new();
    // a Flatpak and a package of one name are two rows
    let mut apps: BTreeMap<(String, bool), App> = BTreeMap::new();
    let h = home();
    for dir in ["/usr/share/applications".into(), "/usr/local/share/applications".into(), format!("{h}/.local/share/applications"),
                "/var/lib/flatpak/exports/share/applications".into(), format!("{h}/.local/share/flatpak/exports/share/applications")] {
        let mut files: Vec<String> = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|f| f.file_name().into_string().ok()).collect();
        files.sort();
        for id in files.iter().filter_map(|f| f.strip_suffix(".desktop")) {
            let text = read(format!("{dir}/{id}.desktop"));
            if !text.is_empty() && seen.insert(id.to_string()) {
                if let Some(a) = app_of(id, &dir, &text).filter(|_| !hidden.iter().any(|h| h == id)) {
                    apps.entry((a.name.clone(), !a.flatpak.is_empty())).or_insert(a);
                }
            }
        }
    }
    let mut apps: Vec<App> = apps.into_values().collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

/// The window classes the panel's program has seen, of this run and, kept in a file, of earlier ones.
fn seen_classes() -> Vec<String> {
    let kept = home() + "/.cache/glassine/epdd-classes";
    let mut all: Vec<String> = read("/run/glassine-epdd-desktop.classes").lines().filter(|l| !l.trim().is_empty() && !l.starts_with(' ')).map(String::from).collect();
    let old: Vec<String> = read(&kept).lines().map(String::from).collect();
    let new: Vec<&String> = all.iter().filter(|l| !old.contains(l)).collect();
    if !new.is_empty() {
        let text: String = old.iter().chain(new).map(|l| format!("{l}\n")).collect();
        let _ = write(&kept, &text);
    }
    let more: Vec<String> = old.into_iter().filter(|l| !all.contains(l)).collect();
    all.extend(more);
    all
}

/// Once its window was seen, an app's line is named as the panel's program knows the window.
fn as_seen(a: &mut App, seen: &[String]) {
    let id = a.id.to_lowercase();
    let mut names: HashSet<&str> = a.ident.split(' ').collect();
    names.extend([id.as_str(), id.rsplit('.').next().unwrap_or(&id)]);
    let hits: Vec<&String> = seen.iter().filter(|c| c.split_whitespace().any(|w| names.contains(w))).collect();
    let Some(c) = hits.iter().find(|c| c.split_whitespace().any(|w| w == id)).or(hits.first()) else { return };
    let line = if c.split_whitespace().any(|w| w == id) { id.clone() } else { c.split_whitespace().next().unwrap_or(&id).into() };
    (a.line, a.ident) = (line, c.to_string());
}

/// the package that owns each desktop file
fn owners() -> HashMap<String, String> {
    let (mut own, mut pkg, mut here) = (HashMap::new(), "", false);
    let db = read("/lib/apk/db/installed");
    for l in db.lines() {
        match l.split_once(':') {
            Some(("P", v)) => pkg = v.trim(),
            Some(("F", v)) => here = v.trim() == "usr/share/applications",
            Some(("R", v)) if here => {
                if let Some(id) = v.trim().strip_suffix(".desktop") {
                    own.insert(id.into(), pkg.into());
                }
            }
            _ => {}
        }
    }
    own
}

/// the packages of the packs chosen at the first start
fn packs() -> HashMap<String, String> { packs_in(&read("/etc/glassine/setup.conf"), &read("/usr/share/glassine/setup/packs.conf")) }

fn packs_in(setup: &str, all: &str) -> HashMap<String, String> {
    let chosen = setup.lines().filter_map(|l| l.split_once('=')).find(|l| l.0.trim() == "packs").map_or("", |l| l.1);
    let chosen: Vec<&str> = chosen.split([',', ' ', '\t']).collect();
    let (mut of, mut id, mut name, mut found) = (HashMap::new(), "".to_string(), HashMap::new(), Vec::new());
    for l in all.lines().map(str::trim) {
        if let Some(i) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            id = i.into();
        } else if let Some((k, v)) = l.split_once('=') {
            match k.trim() {
                "name" => { name.insert(id.clone(), v.trim().to_string()); }
                "apk" if chosen.contains(&id.as_str()) => found.extend(v.split_whitespace().map(|p| (p.to_string(), id.clone()))),
                _ => {}
            }
        }
    }
    for (p, id) in found {
        of.insert(p, name.get(&id).unwrap_or(&id).clone());
    }
    of
}

fn updates() -> String { match read(UPDATES).lines().next().unwrap_or("").trim() { w @ ("notify" | "off") => w.into(), _ => "automatic".into() } }

impl Apps {
    pub fn sample() -> Apps {
        let app = |&(name, icon): &(&str, &str)| {
            let mut a = App::new(name, name, icon);
            a.fluid = match name { "KOReader" => Some("calm"), "Terminal" => Some("balanced"), "Stellarium" => Some("clear"), _ => None };
            a.content = match name { "KOReader" => "pages", "OpenMW" => "moving", _ => "normal" };
            a.flash = (name == "KOReader").then_some(30);
            a.dither = match name { "KOReader" => Some("bayer".into()), "Stellarium" => Some("dizzy".into()), _ => None };
            a.freeze = match name { "Terminal" => "off", "Stellarium" | "Chess" => "always", _ => "auto" }.into();
            a.render = match name { "Software" => "short", "Marble" => "cpu", "Stellarium" => "l3", _ => "gpu" }.into();
            a.immersive = name == "KOReader";
            a.fav = ["KOReader", "Firefox ESR", "Notes", "Terminal", "Calendar", "Chess", "Files", "Mail"].contains(&name);
            if matches!(name, "Calendar" | "Mail" | "OpenMW") {
                a.flatpak = "system";
            }
            a
        };
        let all = [("Firefox ESR", "public"), ("KOReader", "menu_book"), ("Terminal", "terminal"), ("Stellarium", "nights_stay"), ("Marble", "language"),
            ("Software", "storefront"), ("Notes", "edit_note"), ("SAGA", "terrain"), ("Gnumeric", "table_chart"), ("WordQuiz", "quiz"), ("Files", "folder"),
            ("Calendar", "calendar_month"), ("Mail", "mail"), ("Chess", "chess"), ("OpenMW", "sports_esports"), ("Transit", "directions_transit")];
        Apps { all: all.iter().map(app).collect(), updates: "automatic".into(), ..Apps::default() }
    }

    pub fn read(&mut self) {
        let lines_of = CONF.words();
        let rules = lines("/etc/glassine/bgprio.conf");
        let ruled = |word: &str, p: &str| rules.iter().any(|r| r.first().is_some_and(|w| w == word) && r[1..].iter().any(|x| x == p));
        let (favs, seen) = (crate::favourites::read(), seen_classes());
        let two = |path: &str| -> HashMap<String, String> { lines(path).into_iter().filter(|l| l.len() == 2).map(|mut l| (l.remove(0), l.remove(0))).collect() };
        let (render, modes) = (two(&config("app-render.conf")), two(&config("app-modes")));
        let mut apps = self.desk.get_or_insert_with(desktop_apps).clone();
        let mut used = HashSet::new();
        for a in &mut apps {
            a.fav = favs.contains(&a.id);
            as_seen(a, &seen);
            // the panel's rule: the first line whose name is part of the window's class
            if let Some(l) = lines_of.iter().find(|l| l.0 == a.line).or_else(|| lines_of.iter().find(|l| a.ident.contains(&l.0))) {
                a.line = l.0.clone();
                used.insert(l.0.clone());
            }
        }
        // a line of no app here is a row of its own
        for (l, _) in &lines_of {
            if used.insert(l.clone()) && !apps.iter().any(|a| a.line == *l) {
                let name: String = l.chars().take(1).flat_map(char::to_uppercase).chain(l.chars().skip(1)).collect();
                apps.push(App { id: format!("eink:{l}"), line: l.clone(), ident: l.clone(), proc: l.chars().take(15).collect(), desk: false, ..App::new(l, &name, "apps") });
            }
        }
        for a in &mut apps {
            let get = |k: &str| lines_of.iter().rfind(|l| l.0 == a.line).and_then(|l| l.1.iter().rfind(|v| v.0 == k)).map(|v| v.1.as_str());
            a.fluid = get("paint").and_then(app_fluid);
            a.content = if get("motion") == Some("always") { "moving" } else if !matches!(get("pages"), None | Some("off" | "0")) { "pages" } else { "normal" };
            a.flash = get("pages").and_then(|n| n.parse().ok()).filter(|n| *n > 0);
            a.dither = get("dither").filter(|d| ["blue", "bayer", "dizzy", "off"].contains(d)).map(String::from);
            a.freeze = if ruled("nofreeze", &a.proc) { "off" } else if ruled("freeze", &a.proc) { "always" } else { "auto" }.into();
            a.render = render.get(&a.id).filter(|r| ["short", "l3", "cpu"].contains(&r.as_str())).cloned().unwrap_or("gpu".into());
            a.immersive = modes.get(&a.id).is_some_and(|m| m == "immersive");
        }
        self.all = apps;
        self.updates = updates();
        self.pending = waiting(&read("/var/lib/glassine/flatpak-updates-pending"));
    }

    pub fn get(&self, id: &str) -> Option<&App> { self.all.iter().find(|a| a.id == id) }
    fn get_mut(&mut self, id: &str) -> Option<&mut App> { self.all.iter_mut().find(|a| a.id == id) }

    /// a window's class as its app's name
    pub fn name(&self, class: &str) -> String {
        let c = class.to_lowercase();
        let is = |a: &&App| { let id = a.id.to_lowercase(); id == c || a.line == c || id.rsplit('.').next() == Some(&c) };
        self.all.iter().filter(|a| a.desk).find(is).map(|a| a.name.clone())
            .unwrap_or_else(|| class.chars().take(1).flat_map(char::to_uppercase).chain(class.chars().skip(1)).collect())
    }
}

/// a Content as the words of an app's line: motion=, pages= (a page count of its own stays)
fn content_words(content: &str, flash: Option<u32>) -> [Option<String>; 2] {
    [(content == "moving").then(|| "always".into()), (content == "pages").then(|| flash.map_or("on".into(), |n| n.to_string()))]
}

/// how many apps have an update, from the job's list
fn waiting(list: &str) -> usize { list.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<HashSet<_>>().len() }

/// app-modes with the app's line in or out; None: no app is left in it
fn with_mode(old: &str, id: &str, immersive: bool) -> Option<String> {
    let words = |l: &str| l.split('#').next().unwrap_or("").trim().to_string();
    let mut keep: Vec<String> = old.lines().filter(|l| words(l).split_whitespace().next() != Some(id)).map(String::from).collect();
    if immersive {
        keep.push(format!("{id} immersive"));
    }
    keep.iter().any(|l| !words(l).is_empty()).then(|| keep.join("\n") + "\n")
}

impl Backend {
    pub fn origin(&mut self, a: &App) -> Origin {
        let of = |from, id: &str| Origin { from, id: id.into(), pack: None };
        if self.demo {
            use self::From::{Android, Core, Flatpak, Package, System};
            let (from, id, pack) = match a.id.as_str() {
                "Firefox ESR" => (System, "firefox", ""), "KOReader" => (System, "koreader", ""), "Terminal" => (Core, "foot", ""),
                "Stellarium" => (System, "stellarium", ""), "Marble" => (Package, "marble", ""), "Software" => (Core, "glassine-software", ""),
                "Notes" => (System, "glassine-notes", ""), "SAGA" => (Package, "saga", ""), "Gnumeric" => (Package, "gnumeric", "Office"),
                "WordQuiz" => (Package, "kwordquiz", ""), "Files" => (Core, "glassine-files", ""), "Calendar" => (Flatpak, "org.gnome.Calendar", ""),
                "Mail" => (Flatpak, "org.gnome.Geary", ""), "Chess" => (Package, "gnome-chess", "Games"), "OpenMW" => (Flatpak, "org.openmw.OpenMW", ""),
                "Transit" => (Android, "com.example.transit", ""), id => (Package, id, ""),
            };
            return Origin { pack: Some(pack.to_string()).filter(|p| !p.is_empty()), ..of(from, id) };
        }
        if CORE_IDS.contains(&a.id.as_str()) {
            return of(From::Core, &a.id);
        }
        if !a.flatpak.is_empty() {
            return of(From::Flatpak, &a.id);
        }
        if let Some(id) = a.id.strip_prefix("waydroid.") {
            return of(From::Android, id);
        }
        // no package: the system's own
        let Some(pkg) = self.apps.owners.get_or_insert_with(owners).get(&a.id).cloned() else { return of(From::Core, &a.id) };
        if CORE_PKGS.contains(&pkg.as_str()) {
            return of(From::Core, &pkg);
        }
        let pack = self.apps.packs.get_or_insert_with(packs).get(&pkg).cloned();
        let from = if pack.is_some() || self.packages.added.contains(&pkg) { From::Package } else { From::System };
        Origin { from, id: pkg, pack }
    }

    /// changes an app here, and its word on its line in eink.conf
    fn app_words(&mut self, id: &str, words: &[(&str, Option<&str>)], change: impl FnOnce(&mut App)) {
        let Some(a) = self.apps.get_mut(id) else { return };
        change(a);
        let line = a.line.clone();
        if !self.demo {
            let r = words.iter().try_for_each(|(k, v)| CONF.set_word(&line, k, *v));
            self.saved(r);
        }
    }

    pub fn set_app_fluid(&mut self, id: &str, v: Option<&'static str>) {
        // (an older line has a curve of its own)
        self.app_words(id, &[("paint", v.map(app_paint).as_deref()), ("curve", None)], |a| a.fluid = v);
    }

    pub fn set_app_content(&mut self, id: &str, v: &'static str) {
        let [motion, pages] = content_words(v, self.apps.get(id).and_then(|a| a.flash));
        self.app_words(id, &[("motion", motion.as_deref()), ("pages", pages.as_deref())], |a| a.content = v);
    }

    pub fn set_app_flash(&mut self, id: &str, n: u32) { self.app_words(id, &[("pages", Some(&n.to_string()))], |a| a.flash = Some(n)) }

    pub fn set_app_dither(&mut self, id: &str, v: Option<&str>) { self.app_words(id, &[("dither", v)], |a| a.dither = v.map(String::from)) }

    pub fn set_app_freeze(&mut self, id: &str, v: &str) {
        let Some(a) = self.apps.get_mut(id).filter(|a| !a.proc.is_empty()) else { return };
        a.freeze = v.into();
        let p = a.proc.clone();
        self.root(&["freeze", &p, v]);
    }

    pub fn set_app_render(&mut self, id: &str, v: &str) {
        let Some(a) = self.apps.get_mut(id).filter(|a| a.desk) else { return };
        a.render = v.into();
        if self.demo {
            return;
        }
        let (id, v) = (id.to_string(), v.to_string());
        self.bg(move |post| {
            let (rc, _, err) = run(&["/usr/bin/glassine-app-render", &id, &v], 30);
            if rc != 0 {
                post.error(tr!("Could not change the setting"), if err.is_empty() { tr!("glassine-app-render failed").into() } else { err });
            }
            post.send(|ui| ui.be.apps.read());
        });
    }

    pub fn set_app_mode(&mut self, id: &str, immersive: bool) {
        let Some(a) = self.apps.get_mut(id).filter(|a| a.desk) else { return };
        a.immersive = immersive;
        if self.demo {
            return;
        }
        let p = config("app-modes");
        let old = read(&p);
        let r = with_mode(&old, id, immersive).map_or_else(|| remove(&p), |t| replace(&p, &t));
        self.saved(r.map_err(|e| why(&e)));
    }

    pub fn set_fav(&mut self, id: &str, on: bool) {
        let favs = if self.demo {
            if let Some(a) = self.apps.get_mut(id) {
                a.fav = on;
            }
            return;
        } else {
            crate::favourites::set(id, on)
        };
        let favs = favs.unwrap_or_else(|e| {
            self.bg(move |post| post.error(tr!("Favourite not saved"), e));
            crate::favourites::read()
        });
        for a in &mut self.apps.all {
            a.fav = favs.contains(&a.id);
        }
    }

    /// every setting of its own away
    pub fn reset_app(&mut self, id: &str) {
        let Some(a) = self.apps.get(id).cloned() else { return };
        self.app_words(id, &[("paint", None), ("curve", None), ("motion", None), ("pages", None), ("dither", None)], |a| {
            (a.fluid, a.content, a.flash, a.dither) = (None, "normal", None, None);
        });
        if a.freeze != "auto" {
            self.set_app_freeze(id, "auto");
        }
        if a.render != "gpu" {
            self.set_app_render(id, "gpu");
        }
        if a.immersive {
            self.set_app_mode(id, false);
        }
        if a.fav {
            self.set_fav(id, false);
        }
    }

    /// Remove took it: its settings go too, its page says so
    pub fn app_removed(&mut self, id: &str) {
        self.reset_app(id);
        if let Some(a) = self.apps.get_mut(id) {
            a.removed = true;
        }
        // (the next read lists what is left)
        (self.apps.desk, self.apps.owners) = (None, None);
    }

    pub fn set_updates(&mut self, v: &str) {
        self.apps.updates = v.into();
        self.root(&["flatpak-updates", v]);
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_desktop_file_names_its_window() {
        let list = format!("{}/../../rootfs/usr/share/glassine/grid-hidden", env!("CARGO_MANIFEST_DIR"));
        assert_eq!(hidden(&[list, "/nowhere".into()]), ["foot-server", "footclient", "blueman-manager", "blueman-adapters"]);
        let a = app_of("koreader", "/usr/share/applications", "[Desktop Entry]\nType=Application\nName=KOReader\nName[de]=Leser\nExec=env A=1 /usr/bin/koreader %U\nCategories=Office;Viewer;\n[Desktop Action x]\nName=No").unwrap();
        assert_eq!((a.name.as_str(), a.proc.as_str(), a.line.as_str(), a.icon.as_str()), ("KOReader", "luajit", "luajit", "menu_book"));
        assert_eq!(a.ident, "koreader koreader luajit");
        assert!(app_of("x", "/usr/share/applications", "[Desktop Entry]\nType=Application\nName=X\nNoDisplay=true\n").is_none());
        let f = app_of("org.a.B", "/var/lib/flatpak/exports/share/applications", "[Desktop Entry]\nType=Application\nName=B\nExec=/usr/bin/flatpak run org.a.B\nStartupWMClass=Bee").unwrap();
        assert_eq!((f.proc.as_str(), f.line.as_str(), f.flatpak), ("org.a.B", "org.a.b", "system"));
    }

    #[test]
    fn a_window_that_was_seen_names_the_line() {
        let mut a = App { line: "chromium-browser".into(), ident: "chromium-browser org.chromium.chromium chromium".into(), ..App::new("org.chromium.Chromium", "Chromium", "public") };
        as_seen(&mut a, &["foot".into(), "org.chromium.chromium x".into()]);
        assert_eq!((a.line.as_str(), a.ident.as_str()), ("org.chromium.chromium", "org.chromium.chromium x"));
    }

    #[test]
    fn a_reset_clears_every_setting() {
        let mut b = Backend::new(true);
        b.reset_app("KOReader");
        let a = b.apps.get("KOReader").unwrap();
        assert_eq!((a.changes(), a.fav), (0, false));
        assert_eq!(b.apps.name("firefox"), "Firefox");
    }

    #[test]
    fn an_app_that_covers_the_screen() {
        let t = with_mode("# kept\norg.other.App immersive\n", "org.koreader.KOReader", true).unwrap();
        assert_eq!(t, "# kept\norg.other.App immersive\norg.koreader.KOReader immersive\n");
        assert_eq!(with_mode(&t, "org.koreader.KOReader", true).as_ref(), Some(&t), "written once");
        let t = with_mode(&t, "org.koreader.KOReader", false).unwrap();
        assert_eq!(t, "# kept\norg.other.App immersive\n");
        assert_eq!(with_mode(&t, "org.other.App", false), None, "nothing is left");
    }

    #[test]
    fn a_page_count_stays() {
        assert_eq!(content_words("pages", Some(30)), [None, Some("30".into())]);
        assert_eq!(content_words("pages", None), [None, Some("on".into())]);
        assert_eq!(content_words("moving", Some(30)), [Some("always".into()), None]);
        assert_eq!(content_words("normal", Some(30)), [None, None]);
    }

    #[test]
    fn where_an_app_is_from() {
        let packs = packs_in("lang = de\npacks = web, dev\n", include_str!("../../../rootfs/usr/share/glassine/setup/packs.conf"));
        let first = packs.keys().next().expect("a pack's package").clone();
        assert!(packs_in("packs =", include_str!("../../../rootfs/usr/share/glassine/setup/packs.conf")).is_empty());
        let mut b = Backend::new(false);
        b.apps.owners = Some([("ff", "firefox"), ("foot", "foot"), ("mine", "mine"), ("packed", first.as_str())].map(|(a, p)| (a.to_string(), p.to_string())).into());
        b.apps.packs = Some(packs.clone());
        b.packages.added = ["mine".to_string()].into_iter().collect();
        let mut from = |id: &str, flatpak: &'static str| {
            let o = b.origin(&App { flatpak: flatpak.into(), ..App::new(id, id, "") });
            (o.from, o.id, o.pack)
        };
        assert_eq!(from("ff", ""), (From::System, "firefox".into(), None));
        assert_eq!(from("foot", "").0, From::Core);
        assert_eq!(from("mine", ""), (From::Package, "mine".into(), None));
        assert_eq!(from("overlay-kit", "").0, From::Core);
        assert_eq!(from("org.x", "user").0, From::Flatpak);
        assert_eq!(from("waydroid.com.a", ""), (From::Android, "com.a".into(), None));
        assert_eq!(from("packed", ""), (From::Package, first.clone(), packs.get(&first).cloned()));
    }

    #[test]
    fn updates_of_apps() {
        assert_eq!((waiting(""), waiting("org.a.One\n\norg.b.Two\norg.a.One\n")), (0, 2));
    }
}
