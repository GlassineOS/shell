// SPDX-License-Identifier: GPL-2.0-or-later
//! Alpine packages: the index files apk keeps, what is installed, what differs from the system
//! (glassine-deploy), and the changes. A change is worked out first, by apk's simulation, and shown
//! as a plan; the root helper runs it (`glassine apk`), its lines tell how far it is.
use crate::apps::{App, From, Origin};
use crate::backend::{Backend, Post};
use crate::sys::{at, exists, home, read, run, spawn, write, AUTH_REFUSED, ROOT};
use crate::typing::{lang_name, model_lang, MODEL_PKG};
use crate::ui::Ui;
use glassine_text::{number, tr, trc, trn};
use std::collections::{BTreeMap, HashSet};
use std::io::BufRead;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// search results shown
pub const LIMIT: usize = 100;
/// glassine apk's own note that the first change was explained
const ACK: &str = "/etc/glassine/apk-acknowledged";

fn checked_file() -> String { home() + "/.cache/glassine/packages-checked" }

/// a size: "48 MB", "0.9 MB"
pub fn mb(b: f64) -> String {
    let m = b / 1e6;
    if m < 10.0 { format!("{} MB", number(m, 1)) } else { format!("{} MB", m.round_ties_even()) }
}

pub fn pretty(n: &str) -> String {
    match (model_lang(n), n) {
        (Some(l), _) => tr!("{lang} for the keyboard", lang = lang_name(l)),
        (_, "retroarch") => "RetroArch".into(),
        _ => n.into(),
    }
}

/// "today at 22:41", "on 30 Oct at 22:41"
pub fn when(t: Option<i64>) -> String {
    let today = at(t, "%F") == at(None, "%F");
    at(t, if today { tr!("today at %H:%M") } else { tr!("on %-d %b at %H:%M") })
}

#[derive(Clone, Debug, Default)]
pub struct Info { pub version: String, pub text: String, pub download: f64, pub size: f64, pub url: String }

type Db = BTreeMap<String, Info>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op { Install, Remove, Uninstall, Update, Restore, Downgrade }

/// what follows a change that worked
#[derive(Clone, Debug)]
pub enum Then { Nothing, AppRemoved(String), /** its code */ Language(String) }

#[derive(Clone, Debug)]
pub struct Plan {
    pub op: Op,
    pub name: String,
    /// package, what happens to it
    pub items: Vec<(String, String)>,
    /// those that are part of the system
    pub sys: Vec<String>,
    pub download: f64,
    pub err: Option<String>,
    pub title: String,
    pub what: String,
    pub size: String,
    /// the button
    pub cta: String,
    pub verb: &'static str,
    pub done: String,
    pub after: String,
    pub warn: Option<(String, String)>,
    /// another program's change: a Flatpak's, an Android app's
    pub cmd: Vec<String>,
    pub then: Then,
}

impl Plan {
    /// `used`: bytes more on the disk, or fewer for a removal
    fn new(op: Op, name: &str, items: Vec<(String, String)>, download: f64, used: f64) -> Plan {
        let (pr, n) = (pretty(name), items.len());
        let up = items.iter().filter(|i| i.1.contains('→')).count();
        let mut p = Plan {
            op, name: name.into(), items, sys: Vec::new(), download, err: None, title: String::new(), what: String::new(), size: String::new(), cta: String::new(),
            verb: "Installing", done: String::new(), after: String::new(), warn: None, cmd: Vec::new(), then: Then::Nothing,
        };
        match op {
            Op::Remove | Op::Uninstall => {
                (p.title, p.verb) = (tr!("Remove {name}?", name = pr), "Removing");
                p.what = trn!(n, "{n} package removed", "{n} packages removed");
                p.size = if used != 0.0 { tr!("Frees {size}", size = mb(used)) } else { String::new() };
                p.cta = if n == 1 { tr!("Remove").into() } else { trn!(n, "Remove {n} package", "Remove {n} packages") };
                p.done = if n == 1 { tr!("Removed {name}", name = pr) } else { trn!(n, "Removed {name} ({n} package)", "Removed {name} ({n} packages)", name = pr) };
            }
            Op::Update => {
                let all = name == "*";
                (p.title, p.cta, p.done) = if !all {
                    (tr!("Update {name}?", name = pr), tr!("Update").into(), tr!("Updated {name}", name = pr))
                } else if n == 1 {
                    // (the English has always said "1 packages")
                    (tr!("Update 1 packages?").into(), tr!("Update all").into(), tr!("Updated 1 packages").into())
                } else {
                    (trn!(n, "Update {n} package?", "Update {n} packages?"), tr!("Update all").into(), trn!(n, "Updated {n} package", "Updated {n} packages"))
                };
                (p.what, p.verb) = (tr!("{n} upgraded", n = n), "Upgrading");
                p.size = tr!("Download {size}", size = mb(download)) + &if used > 0.0 { format!(" · {}", tr!("uses {size} more", size = mb(used))) } else { String::new() };
            }
            Op::Install | Op::Restore | Op::Downgrade => {
                let mut parts = Vec::new();
                if n > up {
                    parts.push(trn!(n - up, "{n} new package", "{n} new packages"));
                }
                if up > 0 {
                    parts.push(tr!("{n} upgraded", n = up));
                }
                p.what = if parts.is_empty() { tr!("Nothing to change").into() } else { parts.join(", ") };
                p.size = if download != 0.0 { tr!("Download {download} · uses {used}", download = mb(download), used = mb(used.max(0.0))) } else { String::new() };
                (p.title, p.cta, p.done) = match op {
                    Op::Restore => (tr!("Restore {name}?", name = pr), tr!("Restore").into(), tr!("Restored {name}", name = pr)),
                    Op::Downgrade => (tr!("Restore the system’s {name}?", name = pr), tr!("Restore").into(), tr!("Restored the system’s {name}", name = pr)),
                    _ => (tr!("Install {name}?", name = pr), tr!("Install").into(),
                        if n <= 1 { tr!("Installed {name}", name = pr) } else { trn!(n, "Installed {name} ({n} package)", "Installed {name} ({n} packages)", name = pr) }),
                };
                match op {
                    Op::Restore => p.what = tr!("Puts the system’s package back").into(),
                    Op::Downgrade => (p.what, p.verb) = (tr!("Replaces your newer version").into(), "Downgrading"),
                    _ => {}
                }
            }
        }
        p
    }

    /// Remove on an app's page, in words for where the app comes from. `base`: what apk would do for
    /// a package; more than one item keeps its words.
    fn uninstall(name: &str, org: &Origin, size: &str, base: Option<Plan>) -> Plan {
        let tag = match (org.from, &org.pack) {
            (From::System, _) => tr!("part of the system").into(),
            (From::Flatpak, _) => "flatpak".into(),
            (From::Android, _) => "android".into(),
            (_, Some(p)) => tr!("from the {pack} pack", pack = p),
            _ => tr!("added by you").to_string(),
        };
        let id = org.id.clone();
        let mut p = base.unwrap_or_else(|| Plan::new(Op::Uninstall, name, vec![(id.clone(), tag.clone())], 0.0, 0.0));
        (p.title, p.done) = (tr!("Remove {name}?", name = name), tr!("Removed {name}", name = name));
        let single = p.items.len() == 1;
        if single {
            (p.items, p.cta) = (vec![(id.clone(), tag)], tr!("Remove").into());
        }
        if !size.is_empty() {
            p.size = tr!("Frees {size}", size = size);
        }
        match org.from {
            From::System => {
                if single {
                    (p.what, p.sys) = (tr!("1 package removed · part of the system").into(), vec![id]);
                }
                p.warn = Some((tr!("{name} is part of the system", name = name), tr!("Restore it any time under Packages › Your changes.").into()));
                p.after = tr!("{name} is gone until you restore it under Packages › Your changes.", name = name);
            }
            From::Flatpak => (p.what, p.after) = (tr!("1 Flatpak removed · your documents stay").into(), tr!("Runtimes it shared stay until no other app needs them.").into()),
            From::Android => {
                (p.what, p.sys) = (tr!("1 Android app removed").into(), vec![id]);
                p.warn = Some((tr!("Its data inside Android is deleted").into(), tr!("Files it saved to the tablet’s own storage stay.").into()));
            }
            _ if single => p.what = tr!("1 package removed · your documents stay").into(),
            _ => {}
        }
        p
    }

    pub fn removes(&self) -> bool { matches!(self.op, Op::Remove | Op::Uninstall) }
}

/// one of apk's lines, "(3/12) Installing name (1.2-r0)": step, of, verb, name, versions
fn step(l: &str) -> Option<(usize, usize, &str, &str, &str)> {
    let (i, l) = l.strip_prefix('(')?.split_once('/')?;
    let (n, l) = l.split_once(") ")?;
    let (verb, l) = l.split_once(' ')?;
    let (name, l) = l.split_once(" (")?;
    let known = ["Installing", "Upgrading", "Downgrading", "Replacing", "Reinstalling", "Purging", "Removing"].contains(&verb);
    known.then_some((i.parse().ok()?, n.parse().ok()?, verb, name, &l[..l.rfind(')')?]))
}

/// apk's version order, near enough to pick the newer of two repositories
fn order(v: &str) -> Vec<(bool, u64, String)> {
    let mut out: Vec<(bool, u64, String)> = Vec::new();
    let mut last = ' ';
    for c in v.chars() {
        let fits = out.last().is_some_and(|_| (c.is_ascii_digit() && last.is_ascii_digit()) || (c.is_ascii_lowercase() && last.is_ascii_lowercase()));
        if c.is_ascii_digit() || c.is_ascii_lowercase() {
            if !fits {
                out.push((c.is_ascii_lowercase(), 0, String::new()));
            }
            if let Some(o) = out.last_mut() {
                match c.to_digit(10) { Some(d) => o.1 = o.1.saturating_mul(10).saturating_add(d as u64), None => o.2.push(c) }
            }
        }
        last = c;
    }
    out
}

/// apk's records into `db`; of two the newer, or (`installed`) the later
fn parse(text: &str, db: &mut Db, installed: bool) {
    for rec in text.split("\n\n") {
        let get = |k: &str| rec.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("");
        let (n, v) = (get("P:"), get("V:"));
        if n.is_empty() || (!installed && db.get(n).is_some_and(|o| order(v) <= order(&o.version))) {
            continue;
        }
        let url = get("U:");
        let url = url.strip_prefix("https://").or(url.strip_prefix("http://")).unwrap_or(url).trim_end_matches('/');
        let num = |k: &str| get(k).parse().unwrap_or(0.0);
        db.insert(n.into(), Info { version: v.into(), text: get("T:").into(), download: num("S:"), size: num("I:"), url: url.into() });
    }
}

/// the index files of the repositories: the fetched ones and those of local folders
fn indexes() -> Vec<String> {
    let mut f: Vec<String> = std::fs::read_dir("/var/cache/apk").into_iter().flatten().flatten().filter_map(|e| e.path().to_str().map(String::from))
        .filter(|p| p.rsplit('/').next().is_some_and(|n| n.starts_with("APKINDEX.") && n.ends_with(".tar.gz"))).collect();
    for l in read("/etc/apk/repositories").lines() {
        let l = l.split('#').next().unwrap_or("").trim();
        let l = if l.starts_with('@') { l.split_once(char::is_whitespace).map_or("", |l| l.1.trim()) } else { l };
        let p = format!("{l}/{}/APKINDEX.tar.gz", std::env::consts::ARCH);
        if l.starts_with('/') && exists(&p) {
            f.push(p);
        }
    }
    f
}

/// what apk knows; without the indexes when they have not changed since `had`
struct Loaded { db: Option<(Db, i64)>, inst: Db, world: HashSet<String> }

fn load(had: i64) -> Loaded {
    use std::os::unix::fs::MetadataExt;
    let files = indexes();
    let now = files.iter().filter_map(|f| Some(std::fs::metadata(f).ok()?.mtime())).max().unwrap_or(0);
    let db = (now != had).then(|| {
        let mut db = Db::new();
        for f in &files {
            parse(&run(&["tar", "-xzOf", f, "APKINDEX"], 60).1, &mut db, false);
        }
        (db, now)
    });
    let mut inst = Db::new();
    parse(&read("/lib/apk/db/installed"), &mut inst, true);
    let world = read("/etc/apk/world").split_whitespace().map(|w| w.split(['<', '>', '=', '~']).next().unwrap_or(w).into()).collect();
    Loaded { db, inst, world }
}

/// a change that runs
#[derive(Clone, Debug)]
pub struct Run { pub plan: Option<Arc<Plan>>, pub i: usize, pub n: usize, pub verb: String, pub item: String, pub note: String }

/// how it ended
#[derive(Clone, Debug)]
pub enum End { Ok, Notes { files: Vec<String>, restart: String }, Failed(String) }

/// apk's own words for the last change
#[derive(Clone, Debug)]
pub struct Output { pub cmd: String, pub when: Option<i64>, pub code: i32, pub lines: Vec<String> }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Updates { #[default] Never, None, List }

/// a package newer (or older) than the system's: name, version, the system's, what changed
pub type Newer = (String, String, String, String);

#[derive(Default)]
pub struct Packages {
    db: Db,
    inst: Db,
    /// what was asked for by name
    world: HashSet<String>,
    index_at: i64,
    loaded: bool,
    pub run: Option<Run>,
    pub output: Option<Output>,
    pub state: Updates,
    /// name, installed, available
    pub updates: Vec<(String, String, String)>,
    pub updates_size: f64,
    pub checked: Option<i64>,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub newer: Vec<Newer>,
    /// there is a system to compare with
    pub no_base: bool,
    /// what the shell's bar was told of the running change
    told: String,
    acked: bool,
}

const RETRO: [(&str, &str, &str, f64, f64, &str); 13] = [
    ("retroarch", "1.21.0-r0", "Frontend for emulators, game engines and media players: one interface for the libretro cores", 12.0, 38.0, "retroarch.com"),
    ("retroarch-assets", "1.21.0-r0", "Menu icons, fonts and wallpapers for RetroArch", 18.0, 52.0, "github.com/libretro/retroarch-assets"),
    ("libretro-mgba", "0.10.3-r0", "Game Boy Advance core", 1.2, 3.4, "mgba.io"),
    ("libretro-snes9x", "1.62.3-r0", "Super Nintendo core", 1.4, 3.9, "github.com/libretro/snes9x"),
    ("libretro-genesis-plus-gx", "1.7.4-r0", "Mega Drive, Master System and Game Gear core", 1.1, 3.0, "github.com/libretro/Genesis-Plus-GX"),
    ("libretro-nestopia", "1.52.1-r0", "NES core (Nestopia UE)", 0.8, 2.2, "github.com/libretro/nestopia"),
    ("libretro-gambatte", "0.5.0-r0", "Game Boy and Game Boy Color core", 0.5, 1.4, "github.com/libretro/gambatte-libretro"),
    ("libretro-picodrive", "2.04-r0", "Master System, Mega Drive and 32X core", 1.0, 2.8, "github.com/libretro/picodrive"),
    ("libretro-fceumm", "0.0.1-r0", "NES core (FCEUmm)", 0.9, 2.4, "github.com/libretro/libretro-fceumm"),
    ("libretro-beetle-pce-fast", "0.0.1-r0", "PC Engine core", 0.6, 1.7, "github.com/libretro/beetle-pce-fast-libretro"),
    ("libretro-mupen64plus-next", "2.6-r0", "Nintendo 64 core", 2.9, 8.4, "github.com/libretro/mupen64plus-libretro-nx"),
    ("libretro-dosbox-pure", "0.9.9-r0", "DOS core", 1.6, 4.5, "github.com/schellingb/dosbox-pure"),
    ("libretro-core-info", "1.21.0-r0", "Information files for libretro cores", 0.1, 0.6, "github.com/libretro/libretro-core-info"),
];
const LIBS: &str = "libcurl libxml2 libpng libjpeg-turbo libwebp libuv libffi libarchive libseccomp libinput libdrm libevdev libnotify libsecret libsoup3 libssh2 \
    libtasn1 libunistring libusb libva libvorbis libwacom libxkbcommon libzip libgcrypt libgpg-error libidn2 libmount libnftnl libpciaccess libpsl librsvg libsndfile libtirpc";
const NEWS: [(&str, &str, &str); 9] = [
    ("firefox", "142.0", "142.0.1"), ("mesa", "24.2.7", "24.2.8"), ("labwc", "0.8.1", "0.8.2"), ("syncthing", "1.28.1", "1.28.2"), ("koreader", "2024.11", "2025.04"),
    ("openssl", "3.3.2", "3.3.3"), ("curl", "8.11.0", "8.11.1"), ("sqlite-libs", "3.47.1", "3.47.2"), ("linux-firmware", "20241110", "20241210"),
];

impl Packages {
    pub fn new() -> Packages {
        use std::os::unix::fs::MetadataExt;
        Packages { checked: std::fs::metadata(checked_file()).ok().map(|m| m.mtime()), ..Packages::default() }
    }

    /// the design's sample data
    pub fn sample() -> Packages {
        let mut p = Packages { loaded: true, ..Packages::default() };
        let more = [
            ("htop", "3.3.0-r0", "Interactive process viewer", 0.2, 0.5, "htop.dev"), ("vim", "9.1.0707-r0", "Improved vi-style text editor", 1.9, 3.6, "vim.org"),
            ("nano", "8.2-r0", "Small, friendly text editor", 0.6, 2.4, "nano-editor.org"),
            ("sdl2", "2.30.9-r0", "Simple DirectMedia Layer: low-level audio, input and graphics", 0.8, 2.3, "libsdl.org"),
            ("firefox", "142.0.1-r0", "Web browser", 78.0, 254.0, "mozilla.org/firefox"), ("mesa", "24.2.8-r0", "Open-source OpenGL and Vulkan drivers", 21.0, 88.0, "mesa3d.org"),
        ];
        let mut put = |n: &str, v: &str, d: &str, dl: f64, size: f64, url: &str| {
            p.db.insert(n.into(), Info { version: v.into(), text: d.into(), download: dl * 1e6, size: size * 1e6, url: url.into() });
        };
        for (n, v, d, dl, size, url) in RETRO.into_iter().chain(more) {
            put(n, v, d, dl, size, url);
        }
        for (code, name, dl, size) in [("en", "English", 2.6, 5.3), ("de", "Deutsch", 3.0, 6.0), ("fr", "Français", 2.8, 5.6), ("es", "Español", 2.7, 5.5)] {
            put(&format!("{MODEL_PKG}{code}"), "0_git20261114-r0", &format!("Keyboard suggestions: {name}"), dl, size, "github.com/GlassineOS/shell");
        }
        for (i, b) in LIBS.split_whitespace().enumerate() {
            for (sfx, d) in [("", format!("{b}: shared library")), ("-dev", format!("Development files for {b}")), ("-doc", format!("Documentation for {b}"))] {
                put(&format!("{b}{sfx}"), &format!("{}.{}.{}-r0", 1 + i % 3, i * 7 % 20, i % 5), &d, 0.3, 0.9, "pkgs.alpinelinux.org");
            }
        }
        let de = format!("{MODEL_PKG}de");
        let mut inst = vec!["libretro-mgba".to_string(), "htop".into(), "vim".into(), "sdl2".into(), format!("{MODEL_PKG}en"), de.clone()];
        p.added = vec!["htop".into(), "vim".into(), de.clone()];
        // (the typing page's sample state of that name)
        if std::env::var("GLASSINE_DEMO_KB").is_ok_and(|k| k == "layout-missing") {
            inst.retain(|n| *n != de);
            p.added.retain(|n| *n != de);
        }
        p.inst = inst.into_iter().map(|n| (n, Info::default())).collect();
        p.removed = vec!["nano".into()];
        p.newer = [("firefox", "142.0.1", "142.0"), ("mesa", "24.2.8", "24.2.7")].map(|n| (n.0.into(), n.1.into(), n.2.into(), "raised".into())).to_vec();
        use pango::glib::DateTime;
        p.checked = DateTime::now_local().and_then(|d| DateTime::from_local(d.year(), d.month(), d.day_of_month(), 22, 41, 0.0)).ok().map(|d| d.to_unix());
        p
    }

    /// what is installed is known
    pub fn known(&self) -> bool { !self.inst.is_empty() }
    pub fn installed(&self, n: &str) -> bool { self.inst.contains_key(n) }

    pub fn info(&self, n: &str) -> Info {
        let mut i = self.db.get(n).or(self.inst.get(n)).cloned().unwrap_or_default();
        if let Some(had) = self.inst.get(n).filter(|_| i.size == 0.0) {
            i.size = had.size;
        }
        i
    }

    /// the packages of that name's beginning, in the indexes or installed
    pub fn names(&self, prefix: &str) -> Vec<String> {
        let mut all: Vec<String> = self.db.keys().chain(self.inst.keys()).filter(|n| n.starts_with(prefix)).cloned().collect();
        all.sort();
        all.dedup();
        all
    }

    /// how many match, and the best of them
    pub fn search(&self, q: &str, demo: bool) -> (usize, Vec<String>) {
        let q = q.trim().to_lowercase();
        if q.is_empty() {
            return (0, Vec::new());
        }
        if demo && q.contains("retro") {
            return (RETRO.len(), RETRO.iter().map(|r| r.0.into()).collect());
        }
        if demo && q == "lib" {
            let all = LIBS.split_whitespace().flat_map(|b| ["", "-dev", "-doc"].map(|s| format!("{b}{s}")));
            return (312, all.take(LIMIT).collect());
        }
        let mut hits: Vec<(u8, &String)> = self.db.iter().filter_map(|(n, i)| {
            let l = n.to_lowercase();
            let rank = if l == q { 0 } else if l.starts_with(&q) { 1 } else if l.contains(&q) { 2 } else if i.text.to_lowercase().contains(&q) { 3 } else { return None };
            Some((rank, n))
        }).collect();
        hits.sort();
        (hits.len(), hits.into_iter().take(LIMIT).map(|h| h.1.clone()).collect())
    }

    /// the first change is explained once
    pub fn acked(&self) -> bool { self.acked || exists(ACK) }

    fn take(&mut self, l: Loaded) {
        if let Some((db, at)) = l.db {
            (self.db, self.index_at) = (db, at);
        }
        (self.inst, self.world) = (l.inst, l.world);
    }

    /// the bar shows a running change
    fn tell(&mut self) {
        let now = self.run.as_ref().filter(|r| r.plan.is_some()).map_or(String::new(), |r| format!("{}/{}", r.i, r.n));
        if now != self.told {
            let words = if now.is_empty() { "change".to_string() } else { format!("change\0{}\0{now}", std::process::id()) };
            let to = std::env::var("XDG_RUNTIME_DIR").unwrap_or("/run".into()) + "/glassine-shell";
            if let Ok(s) = std::os::unix::net::UnixDatagram::unbound() {
                let _ = s.send_to(words.as_bytes(), to);
            }
            self.told = now;
        }
    }

    fn set_run(&mut self, r: Option<Run>) {
        self.run = r;
        self.tell();
    }

    fn system_version(&self, n: &str) -> &str { self.newer.iter().find(|x| x.0 == n).map_or("", |x| &x.2) }

    /// what apk's simulation says as a plan
    fn planned(&self, op: Op, name: &str, code: i32, out: &str) -> Plan {
        let (mut items, mut download, mut used) = (Vec::new(), 0.0, 0.0);
        for (_, _, verb, n, ver) in out.lines().filter_map(|l| step(l.trim())) {
            let had = self.inst.get(n).map_or(0.0, |i| i.size);
            if matches!(verb, "Purging" | "Removing") {
                used += had;
                items.push((n.to_string(), trc!("package change", "removed").to_string()));
                continue;
            }
            if let Some(i) = self.db.get(n) {
                download += i.download;
                used += i.size;
            }
            used -= had;
            items.push((n.into(), if matches!(verb, "Upgrading" | "Downgrading") { ver.replace(" -> ", " → ") } else { trc!("package change", "new").into() }));
        }
        let mut sys = Vec::new();
        if op == Op::Remove {
            for i in &mut items {
                if self.world.contains(&i.0) && !self.added.contains(&i.0) && i.0 != name {
                    i.1 = tr!("part of the system").into();
                    sys.push(i.0.clone());
                }
            }
        }
        Plan { sys, err: (code != 0).then(|| out.trim().to_string()), ..Plan::new(op, name, items, download, used) }
    }

    pub fn sample_plan(&self, op: Op, name: &str) -> Plan {
        let item = |n: &str, t: &str| (n.to_string(), t.to_string());
        match (op, name) {
            (Op::Install, "retroarch") => {
                let order = ["retroarch-joypad-autoconfig", "libretro-core-info", "retroarch-assets", "ffmpeg-libavcodec", "ffmpeg-libavformat", "ffmpeg-libswscale",
                    "ffmpeg-libswresample", "mbedtls", "miniupnpc", "libudev-zero", "retroarch", "mesa-dri-gallium"];
                let items = order.map(|n| item(n, if n == "mesa-dri-gallium" { "24.2.7 → 24.2.8" } else { trc!("package change", "new") }));
                Plan { done: trn!(12, "Installed {name} ({n} package)", "Installed {name} ({n} packages)", name = "RetroArch"), after: tr!("RetroArch is in the app drawer under Games.").into(), ..Plan::new(op, name, items.to_vec(), 48e6, 160e6) }
            }
            (Op::Remove, "sdl2") => {
                let sys = ["koreader", "stellarium", "glassine-games"].map(String::from).to_vec();
                let items = ["koreader", "stellarium", "glassine-games", "sdl2_ttf", "sdl2_image", "sdl2"]
                    .map(|n| item(n, if sys.iter().any(|s| s == n) { tr!("part of the system") } else { trc!("package change", "removed") }));
                Plan { sys, after: tr!("KOReader and Stellarium are gone until you restore them under Your changes.").into(), ..Plan::new(op, name, items.to_vec(), 0.0, 182e6) }
            }
            (Op::Update, "*") => Plan::new(op, name, self.updates.iter().map(|(n, a, b)| (n.clone(), format!("{a} → {b}"))).collect(), 186e6, 4e6),
            _ => {
                let tag = match op {
                    Op::Install => trc!("package change", "new"), Op::Remove | Op::Uninstall => trc!("package change", "removed"),
                    Op::Restore | Op::Downgrade => trc!("package change", "system version"), Op::Update => trc!("package change", "upgrade"),
                };
                Plan::new(op, name, vec![item(name, tag)], 1e6, 3e6)
            }
        }
    }

    /// what the sample change changes
    pub fn sample_done(&mut self, p: &Plan) {
        let n = &p.name;
        match p.op {
            Op::Install => {
                if !self.removed.contains(n) && !self.added.contains(n) {
                    self.added.push(n.clone());
                }
                self.removed.retain(|x| x != n);
                self.inst.insert(n.clone(), Info::default());
            }
            Op::Remove => {
                let gone: Vec<&String> = p.items.iter().map(|i| &i.0).collect();
                self.inst.retain(|k, _| !gone.contains(&k));
                if !self.added.contains(n) {
                    let more: Vec<String> = gone.iter().filter(|x| !self.added.contains(x) && !self.removed.contains(x)).map(|x| x.to_string()).collect();
                    self.removed.extend(more);
                }
                self.added.retain(|x| !gone.contains(&x));
            }
            Op::Restore => {
                self.removed.retain(|x| x != n);
                self.inst.insert(n.clone(), Info::default());
            }
            Op::Downgrade => self.newer.retain(|x| x.0 != *n),
            Op::Update if n == "*" => (self.state, self.updates) = (Updates::None, Vec::new()),
            _ => {}
        }
    }

    pub fn sample_updates(&mut self) {
        (self.state, self.updates_size) = (Updates::List, 186e6);
        self.updates = NEWS.map(|n| (n.0.into(), n.1.into(), n.2.into())).to_vec();
    }
}

/// what an apk run of the sample data and of the device leaves to know
fn notes(lines: &[String], names: &[(String, String)]) -> End {
    let mut files: Vec<String> = lines.iter().flat_map(|l| l.split_whitespace()).filter_map(|w| Some(w[w.find('/')?..].split_inclusive(".apk-new").next()?.to_string()))
        .filter(|w| w.ends_with(".apk-new")).collect();
    files.sort();
    files.dedup();
    let desk = names.iter().map(|n| n.0.as_str()).find(|n| matches!(*n, "sway" | "sway-glassine" | "glassine-epdd-desktop" | "glassine-epdd") || n.starts_with("wlroots"));
    let restart = desk.map_or(String::new(), |d| tr!("Restart the desktop to use the new version of {name}.", name = d));
    if files.is_empty() && restart.is_empty() { End::Ok } else { End::Notes { files, restart } }
}

/// runs a command, its lines (errors among them) as they come -> its exit code
fn stream(cmd: &[&str], mut line: impl FnMut(&str)) -> std::io::Result<i32> {
    let (r, w) = std::io::pipe()?;
    let mut child = std::process::Command::new(cmd[0]).args(&cmd[1..]).stdin(std::process::Stdio::null()).stdout(w.try_clone()?).stderr(w).spawn()?;
    for l in std::io::BufReader::new(r).lines() {
        line(&l?);
    }
    Ok(child.wait()?.code().unwrap_or(1))
}

fn finish(post: &Post, plan: Arc<Plan>, had: i64, code: i32, lines: Vec<String>, cmd: String) {
    let end = if code == 0 { notes(&lines, &plan.items) } else {
        let said: Vec<&String> = lines.iter().filter(|l| l.starts_with("ERROR") || l.starts_with("  ")).collect();
        let last = lines.len().saturating_sub(6);
        End::Failed(if said.is_empty() { lines[last..].join("\n") } else { said.into_iter().cloned().collect::<Vec<_>>().join("\n") })
    };
    let l = load(had);
    post.send(move |ui| {
        let p = &mut ui.be.packages;
        p.take(l);
        p.set_run(None);
        p.output = Some(Output { cmd, when: at(None, "%s").parse().ok(), code, lines });
        if code == 0 && plan.op == Op::Update && plan.name == "*" {
            (p.state, p.updates) = (Updates::None, Vec::new());
        }
        ui.be.read_changes();
        ui.pkg_end(Some(plan), end);
    });
}

impl Backend {
    /// the first visit reads the indexes and what was changed
    pub fn ensure_packages(&mut self) {
        if !std::mem::replace(&mut self.packages.loaded, true) {
            let had = self.packages.index_at;
            self.bg(move |post| {
                let l = load(had);
                post.send(move |ui| ui.be.packages.take(l));
            });
            self.read_changes();
        }
    }

    /// what differs from the system
    fn read_changes(&mut self) {
        if self.demo {
            return;
        }
        self.bg(|post| {
            let (code, out, _) = run(&["doas", ROOT, "pkg-changes"], 60);
            if code == 127 {
                return;
            }
            let (mut added, mut removed, mut newer) = (Vec::new(), Vec::new(), Vec::new());
            for l in out.lines().skip(1) {
                let get = |k: &str| l.split('\t').filter_map(|f| f.split_once('=')).find(|f| f.0 == k).map_or(String::new(), |f| f.1.to_string());
                match (get("type").as_str(), get("change").as_str()) {
                    ("package", "added") => added.push(get("entry")),
                    ("package", "removed") => removed.push(get("entry")),
                    ("package", c @ ("raised" | "lowered" | "changed")) => newer.push((get("name"), get("version"), get("base_version"), c.to_string())),
                    _ => {}
                }
            }
            post.send(move |ui| {
                let p = &mut ui.be.packages;
                (p.added, p.removed, p.newer, p.no_base) = (added, removed, newer, code != 0);
            });
        });
    }

    pub fn ack_packages(&mut self) {
        self.packages.acked = true;
        if !self.demo {
            run(&["doas", ROOT, "apk-ack"], 10);
        }
    }

    /// works a change out; nothing changes
    pub fn plan(&mut self, op: Op, name: &str, then: impl FnOnce(&mut Ui, Plan) + Send + 'static) {
        if self.demo {
            let p = self.packages.sample_plan(op, name);
            return self.bg(move |post| post.send(move |ui| then(ui, p)));
        }
        let mut cmd: Vec<String> = match op {
            Op::Remove | Op::Uninstall => vec!["apk", "del", "-s", "-r"],
            Op::Update => vec!["apk", "upgrade", "-s"],
            _ => vec!["apk", "add", "-s"],
        }.into_iter().map(String::from).collect();
        match op {
            Op::Update if name == "*" => {}
            Op::Downgrade => cmd.push(format!("{name}={}", self.packages.system_version(name))),
            _ => cmd.push(name.into()),
        }
        let name = name.to_string();
        self.bg(move |post| {
            let (code, out, err) = run(&cmd.iter().map(String::as_str).collect::<Vec<_>>(), 120);
            post.send(move |ui| {
                let p = ui.be.packages.planned(op, &name, code, &(out + &err));
                then(ui, p);
            });
        });
    }

    /// the same for Remove on an app's page
    pub fn plan_uninstall(&mut self, a: &App, org: Origin, then: impl FnOnce(&mut Ui, Plan) + Send + 'static) {
        let name = a.name.clone();
        if self.demo {
            let size = match org.from { From::System => "74 MB", From::Flatpak => "18 MB", From::Android => "62 MB", _ => "38 MB" };
            let p = Plan::uninstall(&name, &org, size, None);
            return self.bg(move |post| post.send(move |ui| then(ui, p)));
        }
        if matches!(org.from, From::System | From::Package) {
            return self.plan(Op::Remove, &org.id.clone(), move |ui, p| then(ui, Plan::uninstall(&name, &org, "", Some(p))));
        }
        let user = a.flatpak == "user";
        self.bg(move |post| {
            let flatpak = org.from == From::Flatpak;
            let size = if flatpak { run(&["flatpak", "info", "--show-size", &org.id], 30).1.trim().to_string() } else { String::new() };
            let mut p = Plan::uninstall(&name, &org, &size, None);
            let cmd: &[&str] = if !flatpak { &["waydroid", "app", "remove"] } else if user { &["flatpak", "uninstall", "--user", "-y", "--noninteractive"] } else { &["doas", ROOT, "uninstall"] };
            p.cmd = cmd.iter().map(|c| c.to_string()).chain([org.id.clone()]).collect();
            post.send(move |ui| then(ui, p));
        });
    }

    /// runs a plan
    pub fn change(&mut self, plan: Plan) {
        let plan = Arc::new(plan);
        let item = if plan.cmd.is_empty() { plan.name.clone() } else { plan.items.first().map_or(String::new(), |i| i.0.clone()) };
        self.packages.set_run(Some(Run { plan: Some(plan.clone()), i: 1, n: plan.items.len().max(1), verb: plan.verb.into(), item, note: plan.what.clone() }));
        if self.demo {
            return self.sample_change(plan);
        }
        let had = self.packages.index_at;
        if !plan.cmd.is_empty() {
            return self.bg(move |post| {
                let cmd: Vec<&str> = plan.cmd.iter().map(String::as_str).collect();
                let (code, out, err) = run(&cmd, 300);
                if code == AUTH_REFUSED {
                    return post.send(move |ui| {
                        ui.be.packages.set_run(None);
                        ui.ask_admin(&tr!("To remove {name}", name = pretty(&plan.name)), move |ui| ui.be.change((*plan).clone()));
                    });
                }
                let lines = out.lines().chain(err.lines()).map(String::from).collect();
                finish(post, plan.clone(), had, code, lines, plan.cmd.join(" "));
            });
        }
        let (verb, mut what) = match plan.op { Op::Remove | Op::Uninstall => ("del", plan.name.clone()), Op::Update => ("upgrade", plan.name.clone()), _ => ("add", plan.name.clone()) };
        if plan.op == Op::Downgrade {
            what = format!("{what}={}", self.packages.system_version(&what));
        }
        if what == "*" {
            what.clear();
        }
        // how much has come when a step begins
        let sizes: Vec<f64> = plan.items.iter().map(|i| self.packages.db.get(&i.0).map_or(0.0, |i| i.download)).collect();
        self.bg(move |post| {
            let helper = format!("apk-{verb}");
            let mut cmd = vec!["doas", ROOT, &helper];
            if !what.is_empty() {
                cmd.push(&what);
            }
            let (mut lines, mut last) = (Vec::new(), None::<Instant>);
            let r = stream(&cmd, |l| {
                lines.push(l.to_string());
                // at most one picture a second
                if let Some((i, n, verb, item, _)) = step(l).filter(|_| last.is_none_or(|t| t.elapsed() >= Duration::from_secs(1))) {
                    last = Some(Instant::now());
                    let come: f64 = sizes.iter().take(i.saturating_sub(1)).sum();
                    let note = if plan.download > 0.0 && !plan.removes() { tr!("{done} of {total}", done = number(come / 1e6, 1), total = mb(plan.download)) } else { plan.what.clone() };
                    let (plan, verb, item) = (plan.clone(), verb.to_string(), item.to_string());
                    post.send(move |ui| ui.be.packages.set_run(Some(Run { plan: Some(plan), i, n, verb, item, note })));
                }
            });
            let code = r.unwrap_or_else(|e| { lines.push(e.to_string()); 1 });
            finish(post, plan.clone(), had, code, lines, format!("apk {verb} {what}").trim().into());
        });
    }

    /// the sample change: a step a second
    fn sample_change(&mut self, plan: Arc<Plan>) {
        self.bg(move |post| {
            let n = plan.items.len();
            for (k, (item, tag)) in plan.items.iter().enumerate() {
                let (i, item, verb) = (k + 1, item.clone(), if tag.contains('→') { "Upgrading" } else { plan.verb });
                let note = if plan.download > 0.0 {
                    tr!("{done} of {total}", done = number(plan.download / 1e6 * i as f64 / n as f64, 1), total = format!("{} MB", (plan.download / 1e6).round_ties_even()))
                } else { plan.what.clone() };
                let p = plan.clone();
                post.send(move |ui| ui.be.packages.set_run(Some(Run { plan: Some(p), i, n, verb: verb.into(), item, note })));
                std::thread::sleep(Duration::from_secs(1));
            }
            post.send(move |ui| {
                ui.be.packages.sample_done(&plan);
                ui.be.packages.set_run(None);
                let end = if plan.name == "*" { sample_notes() } else { End::Ok };
                ui.pkg_end(Some(plan), end);
            });
        });
    }

    /// fetches the package lists, then sees what is newer in them
    pub fn check_updates(&mut self) {
        if self.demo {
            return self.packages.sample_updates();
        }
        self.packages.set_run(Some(Run { plan: None, i: 1, n: 1, verb: "Checking".into(), item: "for updates".into(), note: tr!("Fetching the package lists").into() }));
        let had = self.packages.index_at;
        self.bg(move |post| {
            let (code, out, err) = run(&["doas", ROOT, "apk-update"], 300);
            let said = out + &err;
            let news = run(&["apk", "version", "-l", "<"], 120).1;
            let ups: Vec<(String, String, String)> = news.lines().skip(1).filter_map(|l| {
                let mut w = l.split_whitespace();
                let (nv, _, new) = (w.next()?, w.next().filter(|s| *s == "<")?, w.next()?);
                let at = nv.rmatch_indices('-').nth(1).map(|m| m.0)?;
                Some((nv[..at].into(), nv[at + 1..].into(), new.into()))
            }).collect();
            let l = load(had);
            post.send(move |ui| {
                let p = &mut ui.be.packages;
                p.set_run(None);
                p.take(l);
                let now = at(None, "%s").parse().ok();
                if code == 0 {
                    let _ = write(&checked_file(), "");
                    p.checked = now;
                    p.updates_size = ups.iter().filter_map(|u| p.db.get(&u.0)).map(|i| i.download).sum();
                    p.state = if ups.is_empty() { Updates::None } else { Updates::List };
                    p.updates = ups;
                } else {
                    p.output = Some(Output { cmd: "apk update".into(), when: now, code: 1, lines: said.lines().map(String::from).collect() });
                    let said = said.trim();
                    let cut = said.char_indices().rev().nth(599).map_or(0, |c| c.0);
                    ui.pkg_end(None, End::Failed(said[cut..].into()));
                }
            });
        });
    }

    pub fn restart_desktop(&self) {
        if !self.demo {
            spawn(&["doas", ROOT, "restart-desktop"]);
        }
    }

    /// may a package be changed now, without a password?
    pub fn admin_ok(&mut self, then: impl FnOnce(&mut Ui, bool) + Send + 'static) {
        let demo = self.demo;
        self.bg(move |post| {
            let ok = demo || run(&["doas", ROOT, "auth-check", "password"], 10).0 == 0;
            post.send(move |ui| then(ui, ok));
        });
    }
}

pub fn sample_notes() -> End {
    End::Notes { files: vec!["/etc/xdg/labwc/rc.xml.apk-new".into(), "/etc/conf.d/syncthing.apk-new".into()], restart: tr!("Restart the desktop to use the new version of {name}.", name = "labwc") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apk_says_what_it_does() {
        assert_eq!(step("(3/12) Upgrading mesa (24.2.7-r0 -> 24.2.8-r0)"), Some((3, 12, "Upgrading", "mesa", "24.2.7-r0 -> 24.2.8-r0")));
        assert_eq!((step("OK: 12 MiB"), step("(1/2) Dancing x (1)")), (None, None));
        assert!(order("1.10-r0") > order("1.9-r3") && order("2.0_rc1") > order("2.0"));
    }

    #[test]
    fn the_newer_of_two_repositories() {
        let mut db = Db::new();
        parse("P:a\nV:1.2-r0\nT:First\nS:1000000\nI:5\nU:https://a.org/\n\nP:b\nV:1\n\nP:a\nV:1.10-r0\nT:Second\n", &mut db, false);
        assert_eq!((db["a"].text.as_str(), db["a"].version.as_str(), db.len()), ("Second", "1.10-r0", 2));
    }

    #[test]
    fn a_plan_names_what_the_system_loses() {
        let mut p = Packages { added: vec!["mine".into()], ..Packages::default() };
        p.world = ["mine", "theirs", "lib"].map(String::from).into();
        p.inst.insert("lib".into(), Info { size: 2e6, ..Info::default() });
        let plan = p.planned(Op::Remove, "lib", 0, "(1/3) Purging theirs (1-r0)\n(2/3) Purging mine (1-r0)\n(3/3) Purging lib (2-r0)\nOK");
        assert_eq!((plan.sys.as_slice(), plan.size.as_str(), plan.cta.as_str()), (["theirs".to_string()].as_slice(), "Frees 2.0 MB", "Remove 3 packages"));
        assert!(p.planned(Op::Install, "x", 1, "ERROR: no\n").err.is_some());
    }

    #[test]
    fn what_is_left_to_know() {
        let l = ["Installing to /etc/a.conf.apk-new".to_string(), "ok /usr/bin/x".into()];
        assert!(matches!(notes(&l, &[]), End::Notes { files, restart } if files == ["/etc/a.conf.apk-new"] && restart.is_empty()));
        assert!(matches!(notes(&[], &[("wlroots0.19".into(), String::new())]), End::Notes { .. }));
        assert!(matches!(notes(&l[1..], &[]), End::Ok));
    }

    #[test]
    fn a_command_is_read_as_it_runs() {
        let mut got = Vec::new();
        assert_eq!(stream(&["sh", "-c", "echo a; echo b >&2; exit 3"], |l| got.push(l.to_string())).unwrap(), 3);
        assert_eq!(got, ["a", "b"]);
    }
}
