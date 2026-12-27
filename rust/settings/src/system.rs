// SPDX-License-Identifier: GPL-2.0-or-later
//! The system: its updates and the restore point (glassine-deploy, GlassineOS/boot), what takes the
//! space, and what this machine is.
use crate::backend::Backend;
use crate::sys::{at, hhmm, home, read, run, AUTH_REFUSED, ROOT};
use glassine_text::{m, number, tr, trn};
use std::collections::HashMap;

type Rec = HashMap<String, String>;

/// the system before the last update
#[derive(Clone, Debug, PartialEq)]
pub struct Restore { pub day: String, /** what removing it frees; 0: not known */ pub bytes: f64, pub pinned: bool, pub usable: bool }

#[derive(Clone, Debug, Default)]
pub struct Update {
    /// the last check's result, as its file has it
    pub res: Rec,
    pub version: String,
    pub since: String,
    pub staged: bool,
    pub staged_version: String,
    pub soft: bool,
    pub restore: Option<Restore>,
}

#[derive(Default)]
pub struct System {
    /// the job's word: automatic, notify, off
    pub mode: String,
    /// None: no system updates here
    pub update: Option<Update>,
    /// what runs: "", check, install
    pub busy: &'static str,
    /// name, used, all
    pub space: Vec<(&'static str, f64, f64)>,
    /// None: being measured
    pub folders: Option<Vec<(String, f64)>>,
    pub measured: String,
    /// name, value
    pub about: Vec<(&'static str, String)>,
}

/// "52 GB", "18.2 GB", "820 MB"
pub fn gb(b: f64) -> String {
    if b < 1e9 {
        return format!("{} MB", (b / 1e6).round_ties_even());
    }
    let g = number(b / 1e9, 1);
    format!("{} GB", g.strip_suffix(".0").or(g.strip_suffix(",0")).unwrap_or(&g))
}

/// a download: "380 MB", "4.3 MB", "900 KB"
pub fn size(n: f64) -> String {
    if n < 1e6 { format!("{} KB", (n / 1e3).round_ties_even().max(1.0)) } else if n < 1e7 { format!("{} MB", number(n / 1e6, 1)) } else { gb(n) }
}

impl Update {
    fn get(&self, k: &str) -> &str { self.res.get(k).map_or("", String::as_str) }
    fn num(&self, k: &str) -> f64 { self.get(k).parse::<i64>().unwrap_or(0) as f64 }

    /// the room it lacks; "": enough, or not known
    fn short(&self) -> String { let k = self.num("short_kib"); if k > 0.0 { size(k * 1024.0) } else { String::new() } }

    /// what it downloads: the system's steps, unless they are here already, and the added packages
    fn load(&self) -> String {
        let n = self.num("package_bytes") + if matches!(self.get("path"), "deltas" | "full") { self.num("bytes") } else { 0.0 };
        if n != 0.0 { size(n) } else { String::new() }
    }

    /// it waits for room the person has to make
    pub fn needs_room(&self) -> bool {
        matches!((self.get("result"), self.get("reason")), ("failed", "no-room")) || (self.get("result") == "available" && !self.short().is_empty())
    }

    pub fn can_download(&self) -> bool { !self.staged && matches!((self.get("result"), self.get("reason")), ("available", _) | ("skipped", "declined")) }
    pub fn lost_restore(&self) -> bool { !self.get("restore_removed").is_empty() }

    /// the last result in plain words, and more about it
    pub fn status(&self, busy: &str) -> (String, String) {
        let say = |a: &str, b: String| (a.to_string(), b);
        if !busy.is_empty() {
            return say(if busy == "check" { tr!("Looking for an update…") } else { tr!("Downloading the update…") }, tr!("This can take a few minutes").into());
        }
        let last = self.get("at").parse().ok().map_or(tr!("Last checked ").into(), |t| {
            at(Some(t), if at(Some(t), "%F") == at(None, "%F") { tr!("Last checked today at %H:%M") } else { tr!("Last checked %-d %b at %H:%M") })
        });
        let size = |s: String| if s.is_empty() { s } else { format!(" · {}", tr!("Download size {size}", size = s)) };
        let (r, why) = (self.get("result"), self.get("reason"));
        match (r, why) {
            ("", _) => say(tr!("Not checked yet"), String::new()),
            // (applied since: nothing waits any more)
            ("staged", _) if self.staged => say(tr!("The update is ready"), last),
            ("staged" | "up-to-date", _) => say(tr!("Your system is up to date"), last),
            _ if self.needs_room() => {
                let short = self.short();
                (if short.is_empty() { tr!("This update needs more space").into() } else { tr!("This update needs {size} more space", size = short) },
                    tr!("Remove files or apps you don’t need, then check again. Nothing was changed. {last}", last = last))
            }
            ("available", _) => say(tr!("An update is available"), last + &size(self.load())),
            ("waiting", _) => {
                let what = match why { "metered" => tr!("The connection is metered"), "battery" => tr!("The battery is low"), "kernel" => tr!("It waits for a newer kernel"), _ => tr!("Not now") };
                // (for the kernel: it is here already)
                say(tr!("The update is waiting"), what.to_string() + &size(if why == "kernel" { String::new() } else { self.load() }))
            }
            ("unavailable", _) => say(tr!("No updates are published for this device yet"), last),
            ("skipped", "declined") => say(tr!("You chose not to install this update"), tr!("You can still download it. {last}", last = last)),
            ("skipped", _) => say(tr!("The new version did not start"), tr!("The device went back to the one before. This update is not tried again. {last}", last = last)),
            ("failed", _) => {
                let what = match why {
                    "network" => tr!("The update server could not be reached"),
                    "download" => tr!("The update could not be downloaded"),
                    "stage" => tr!("The update could not be prepared. Nothing was changed, and it is tried again later"),
                    "packages" => tr!("Packages you added do not work with the new system yet. Nothing was changed, and it is tried again later"),
                    "signature" | "serial" | "wrong-channel" | "malformed" | "sha256" | "size" | "receive" => tr!("The download was refused and not installed"),
                    "no-stream" => tr!("This update has nothing to download yet"),
                    _ => tr!("Something went wrong. Nothing was changed"),
                };
                say(if matches!(why, "network" | "no-stream") { tr!("The last check did not work") } else { tr!("The update was not installed") }, format!("{what}. {last}"))
            }
            _ => say(tr!("Not checked yet"), String::new()),
        }
    }

    /// The result's file and the deployment tool's records; None where that tool says nothing.
    fn of(result: &str, info: &str) -> Option<Update> {
        let recs: Vec<Rec> = info.lines().map(|l| l.split('\t').filter_map(|f| f.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect()).collect();
        let get = |r: &Rec, k: &str| r.get(k).cloned().unwrap_or_default();
        let of = |t: &str| recs.iter().filter(|r| get(r, "type") == t).cloned().collect::<Vec<_>>();
        let status = of("status").into_iter().next()?;
        let deps = of("deployment");
        let by_id = |id: &str| deps.iter().rfind(|d| get(d, "id") == id && !id.is_empty());
        let in_state = |s: &str| deps.iter().find(|d| get(d, "state") == s);
        let cur = by_id(&get(&status, "current")).or(in_state("current")).cloned().unwrap_or_default();
        let staged = get(&status, "staged");
        Some(Update {
            res: result.lines().filter_map(|l| l.split_once('=')).filter(|l| !l.0.trim().is_empty()).map(|(k, v)| (k.trim().into(), v.trim().into())).collect(),
            version: get(&cur, "version"), since: date(&get(&cur, "created"), tr!("%-d %b %Y")).unwrap_or(get(&cur, "created")), staged: !staged.is_empty(),
            staged_version: by_id(&staged).map_or(String::new(), |d| get(d, "version")), soft: of("restart").first().is_some_and(|r| get(r, "restart") == "soft"),
            restore: in_state("previous").map(|r| Restore {
                day: until(&get(r, "current_until"), &get(r, "created")), bytes: get(r, "own_kib").parse::<i64>().unwrap_or(0) as f64 * 1024.0,
                pinned: get(r, "pinned") == "yes", usable: get(r, "base_present") != "no",
            }),
        })
    }
}

/// a day "2026-12-10..." in `format`
fn date(d: &str, format: &str) -> Option<String> {
    let mut p = d.get(..10)?.split('-').map(|n| n.parse::<i32>().ok());
    let (y, m, d) = (p.next()??, p.next()??, p.next()??);
    let noon = pango::glib::DateTime::from_local(y, m, d, 12, 0, 0.0).ok()?.to_unix();
    Some(at(Some(noon), format))
}

/// the day an earlier system was in use last
fn until(secs: &str, created: &str) -> String {
    let secs = secs.parse::<i64>().ok().filter(|s| *s != 0);
    let year = secs.map(|s| at(Some(s), "%Y")).or(created.get(..4).map(String::from)).unwrap_or_default();
    let f = if year == at(None, "%Y") { tr!("%-d %B") } else { tr!("%-d %B %Y") };
    secs.map(|s| at(Some(s), f)).or(date(created, f)).unwrap_or_default()
}

impl System {
    pub fn sample() -> System {
        let kind = std::env::var("GLASSINE_DEMO_UPDATE").unwrap_or("current".into());
        let now: i64 = at(None, "%s").parse().unwrap_or(0) - 3 * 3600;
        let mut u = Update {
            version: "2026.12.10".into(), since: date("2026-12-03", tr!("%-d %b %Y")).unwrap_or_default(), soft: true,
            restore: Some(Restore { day: date("2026-12-10", tr!("%-d %B")).unwrap_or_default(), bytes: 3.2e9, pinned: false, usable: true }), ..Update::default()
        };
        // (the tests' states)
        let res = match kind.as_str() {
            "available" => "result=available path=deltas bytes=4300000",
            "staged-soft" | "staged-cold" => "result=staged path=deltas bytes=4300000",
            "waiting" => "result=waiting reason=metered path=full bytes=380000000",
            "failed" => "result=failed reason=network",
            "short" => "result=available path=deltas bytes=4300000 package_bytes=700000000 short_kib=1465000",
            "no-room" => "result=failed reason=no-room path=local short_kib=1465000",
            "packages" => "result=failed reason=packages path=local",
            "not-started" => "result=skipped reason=failed-before",
            "notify" => "result=available path=full bytes=380000000",
            _ => "result=up-to-date reason=current",
        };
        u.res = res.split(' ').filter_map(|w| w.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect();
        u.res.insert("at".into(), now.to_string());
        if kind.starts_with("staged") {
            (u.staged, u.staged_version, u.soft) = (true, "2026.12.17".into(), kind == "staged-soft");
        }
        System {
            mode: match kind.as_str() { "off" => "off", "notify" => "notify", _ => "automatic" }.into(), update: (kind != "none").then_some(u), busy: "",
            space: vec![(m!("Userdata"), 18.2e9, 52e9), (m!("System"), 6.1e9, 8e9)], measured: "20:11".into(),
            folders: Some([("Books", 4.1e9), ("Downloads", 2.7e9), (".cache", 1.9e9), ("Music", 1.2e9), ("Maps", 0.82e9)].map(|f| (f.0.into(), f.1)).to_vec()),
            about: [(m!("Model"), "the device · 10.3″ e-ink"), (m!("Hostname"), "glassine"), (m!("Kernel"), "6.12.8-glassine"), (m!("Boot slot"), "A"), (m!("Image"), "glassine-ml 2026.09.28"),
                (m!("Battery health"), "94 %"), (m!("IP address"), "192.168.1.47")].map(|a| (a.0, a.1.into())).into_iter()
                .chain([(m!("Uptime"), trn!(2, "{n} day, {h} h", "{n} days, {h} h", h = 4))]).collect(),
        }
    }

    pub fn read(&mut self) {
        self.mode = policy(&read("/etc/glassine/system-updates")).into();
    }
}

/// as the job reads it: another word is notify, never a download
fn policy(text: &str) -> &'static str { match text.lines().next().unwrap_or("").trim() { "" | "automatic" => "automatic", "off" => "off", _ => "notify" } }

fn read_update() -> Option<Update> {
    let (rc, out, _) = run(&["doas", ROOT, "update-info"], 30);
    if rc == 0 { Update::of(&read("/run/glassine/update-check"), &out) } else { None }
}

/// used and all of a file system's bytes
fn space(path: &str) -> Option<(f64, f64)> {
    let p = std::ffi::CString::new(path).ok()?;
    // SAFETY: a path that ends in 0 and a zeroed struct the call fills
    let v = unsafe {
        let mut v: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(p.as_ptr(), &mut v) == 0).then_some(v)?
    };
    let (block, all, free) = (v.f_frsize as f64, v.f_blocks as f64, v.f_bavail as f64);
    Some(((all - free) * block, all * block))
}

fn model() -> String { model_of([read("/sys/class/dmi/id/product_name"), read("/proc/device-tree/model")]) }

/// a PC's own name, else the device tree's
fn model_of(names: [String; 2]) -> String {
    let odd = ["default string", "to be filled by o.e.m.", "system product name", ""];
    names.iter().map(|n| n.replace('\0', "").trim().to_string())
        .find(|m| !odd.contains(&m.to_lowercase().as_str())).unwrap_or("–".into())
}

fn uptime() -> String {
    let up = read("/proc/uptime").split('.').next().and_then(|u| u.parse::<i64>().ok()).unwrap_or(0);
    let (d, h) = (up / 86400, up % 86400 / 3600);
    if d > 0 { trn!(d, "{n} day, {h} h", "{n} days, {h} h", h = h) } else { tr!("{h} h {min} min", h = h, min = up % 3600 / 60) }
}

impl Backend {
    pub fn read_about(&mut self) {
        let dash = |s: String| if s.is_empty() { "–".into() } else { s };
        let ip = self.wifi.conn.clone().map(|c| self.net_info(&c).ip).unwrap_or_default();
        let slot = read("/proc/cmdline").split("androidboot.slot_suffix=_").nth(1).and_then(|s| s.chars().next()).map(|c| c.to_uppercase().to_string());
        self.system.about = vec![
            (m!("Model"), model()), (m!("Hostname"), dash(read("/proc/sys/kernel/hostname"))), (m!("Kernel"), dash(read("/proc/sys/kernel/osrelease"))),
            (m!("Boot slot"), dash(slot.unwrap_or_default())), (m!("Image"), dash(read("/etc/glassine-ml-id"))),
            (m!("Battery health"), dash(self.power.battery.as_ref().map_or(String::new(), |b| b.health.clone()))), (m!("IP address"), dash(ip)), (m!("Uptime"), uptime()),
        ];
    }

    pub fn read_updates(&mut self) {
        if !self.demo {
            self.bg(|post| {
                let u = read_update();
                post.send(move |ui| ui.be.system.update = u);
            });
        }
    }

    pub fn measure(&mut self) {
        let h = home();
        self.system.space = [(m!("Userdata"), h.as_str()), (m!("System"), "/")].iter().filter_map(|(n, p)| space(p).map(|s| (*n, s.0, s.1))).collect();
        self.system.folders = None;
        self.bg(move |post| {
            let all: Vec<String> = std::fs::read_dir(&h).into_iter().flatten().flatten().filter_map(|e| e.path().to_str().map(String::from)).collect();
            let mut rows = Vec::new();
            if !all.is_empty() {
                let cmd: Vec<&str> = ["du", "-s", "-k"].into_iter().chain(all.iter().map(String::as_str)).collect();
                rows = run(&cmd, 120).1.lines().filter_map(|l| l.split_once('\t')).filter_map(|(k, p)| Some((p.rsplit('/').next()?.to_string(), k.parse::<f64>().ok()? * 1024.0))).collect();
            }
            rows.sort_by(|a, b| b.1.total_cmp(&a.1));
            rows.truncate(5);
            post.send(move |ui| (ui.be.system.folders, ui.be.system.measured) = (Some(rows), hhmm()));
        });
    }

    pub fn set_update_mode(&mut self, v: &str) {
        self.system.mode = v.into();
        self.root(&["system-updates", v]);
    }

    /// "check" looks for an update, "install" downloads and prepares it; the page says so meanwhile
    pub fn update(&mut self, what: &'static str) {
        if self.demo || !self.system.busy.is_empty() {
            return;
        }
        self.system.busy = what;
        self.bg(move |post| {
            let check = what == "check";
            let (rc, _, err) = run(&["doas", ROOT, if check { "update-check" } else { "update-install" }], if check { 600 } else { 3600 });
            let u = read_update();
            post.send(move |ui| {
                (ui.be.system.busy, ui.be.system.update) = ("", u);
                match rc {
                    // the result's file says what happened; the page shows it
                    0 | 5 | 7 | 8 | 10 | 11 => {}
                    AUTH_REFUSED => ui.ask_admin(tr!("To update the system"), move |ui| ui.be.update(what)),
                    6 => ui.error(tr!("System update").into(), tr!("An update is already running. Try again in a few minutes.").into()),
                    _ => ui.error(tr!("System update").into(), if err.is_empty() { tr!("The update could not be started.").into() } else { err }),
                }
            });
        });
    }

    /// a verb of the root helper about the update or the restore point: `title` its errors', `why` an
    /// administrator is asked, `or` what it says when the helper says nothing
    fn system_verb(&mut self, verb: &'static str, title: &'static str, why: &'static str, or: &'static str, then: fn(&mut Backend)) {
        self.bg(move |post| {
            let (rc, _, err) = run(&["doas", ROOT, verb], 300);
            post.send(move |ui| match rc {
                0 => then(&mut ui.be),
                AUTH_REFUSED => ui.ask_admin(why, move |ui| ui.be.system_verb(verb, title, why, or, then)),
                _ => {
                    ui.error(title.into(), if err.is_empty() { or.into() } else { err });
                    ui.be.read_updates();
                }
            });
        });
    }

    /// not the prepared update: it is offered again only when asked for
    pub fn drop_update(&mut self) {
        if !self.demo {
            return self.system_verb("update-drop", tr!("System update"), tr!("To keep the update off"), tr!("The update could not be removed."), Backend::read_updates);
        }
        if let Some(u) = &mut self.system.update {
            u.staged = false;
            u.res.insert("result".into(), "available".into());
        }
    }

    /// the menu's restart: it starts the prepared system
    pub fn restart(&mut self) {
        if !self.demo {
            self.bg(|_| { run(&["doas", "/usr/sbin/glassine-power-root", "reboot"], 120); });
        }
    }

    pub fn restore_back(&mut self) {
        if !self.demo {
            self.system_verb("restore-back", tr!("Restore point"), tr!("To change the restore point"), tr!("That did not work. Nothing was changed."), Backend::restart);
        }
    }

    pub fn restore_remove(&mut self) {
        if !self.demo {
            return self.system_verb("restore-remove", tr!("Restore point"), tr!("To change the restore point"), tr!("That did not work. Nothing was changed."), |b| { b.read_updates(); b.measure() });
        }
        if let Some(u) = &mut self.system.update {
            u.restore = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INFO: &str = "glassine-deploy 1\ntype=status\tcurrent=d1\tstaged=d2\ntype=deployment\tid=d1\tstate=current\tversion=2026.12.10\tcreated=2026-12-10T08:00:00Z\n\
        type=deployment\tid=d2\tstate=staged\tversion=2026.12.17\ntype=deployment\tid=d0\tstate=previous\tcreated=2025-11-03T08:00:00Z\town_kib=2000000\tbase_present=no\ntype=restart\trestart=soft\n";

    #[test]
    fn the_tools_records() {
        let u = Update::of("result=staged\nat=1\n", INFO).unwrap();
        assert_eq!((u.version.as_str(), u.since.as_str(), u.staged_version.as_str(), u.staged, u.soft), ("2026.12.10", "10 Dec 2026", "2026.12.17", true, true));
        assert_eq!(u.restore, Some(Restore { day: "3 November 2025".into(), bytes: 2_048_000_000.0, pinned: false, usable: false }));
        assert_eq!(u.status("").0, "The update is ready");
        assert_eq!(Update { staged: false, ..u }.status("").0, "Your system is up to date");
        assert!(Update::of("", "").is_none());
    }

    #[test]
    fn sizes() {
        assert_eq!([size(900.0), size(4.3e6), size(3.8e8), gb(52e9), gb(18.2e9)], ["1 KB", "4.3 MB", "380 MB", "52 GB", "18.2 GB"]);
    }

    #[test]
    fn the_model() {
        for (pc, tree, is) in [("Surface Go 3\n", "Reader\0", "Surface Go 3"), ("", "Reader\0", "Reader"), ("Default string\n", "Reader\0", "Reader"), ("", "", "–")] {
            assert_eq!(model_of([pc.into(), tree.into()]), is);
        }
    }

    #[test]
    fn the_policy() {
        assert_eq!(["", "automatic\n", "off\n", "notify\n", "weekly\n", "Off"].map(policy), ["automatic", "automatic", "off", "notify", "notify", "notify"]);
    }

    #[test]
    fn a_restore_point() {
        let prev = |present: &str, kib: &str, until: &str, pinned: &str| {
            let r = format!("type=deployment\tid=d0\tstate=previous\tbase_present={present}\tcreated=2025-11-27T22:57:38Z\town_kib={kib}\tcurrent_until={until}\tpinned={pinned}\n");
            Update::of("", &(INFO.lines().filter(|l| !l.contains("id=d0")).map(|l| format!("{l}\n")).collect::<String>() + &r)).unwrap().restore.unwrap()
        };
        let now = pango::glib::DateTime::now_local().unwrap();
        let day = now.format("%-d %B").unwrap().to_string();
        assert_eq!(prev("yes", "3125000", &now.to_unix().to_string(), "no"), Restore { day, bytes: 3.2e9, pinned: false, usable: true });
        assert_eq!(prev("no", "", "", "yes"), Restore { day: "27 November 2025".into(), bytes: 0.0, pinned: true, usable: false });
        assert_eq!(Update::of("", "type=status\tcurrent=d1\ntype=deployment\tid=d1\tstate=current\tcreated=soon\n").map(|u| (u.restore, u.since, u.staged)), Some((None, "soon".into(), false)));
    }

    #[test]
    fn the_last_check_in_words() {
        let now = pango::glib::DateTime::now_local().unwrap();
        let last = format!("Last checked today at {}", now.format("%H:%M").unwrap());
        let say = |res: &str| Update::of(&format!("{res} at={}", now.to_unix()).replace(' ', "\n"), "type=status\n").unwrap().status("");
        for (res, words, more) in [
            ("result=up-to-date", "Your system is up to date", "@"),
            ("result=available path=deltas bytes=4300000", "An update is available", "@ · Download size 4.3 MB"),
            ("result=available path=local bytes=4300000 short_kib=0", "An update is available", "@"),
            ("result=available path=deltas bytes=4300000 package_bytes=700000000", "An update is available", "@ · Download size 704 MB"),
            ("result=available path=local bytes=4300000 package_bytes=700000000", "An update is available", "@ · Download size 700 MB"),
            ("result=waiting reason=metered path=full bytes=380000000", "The update is waiting", "The connection is metered · Download size 380 MB"),
            ("result=waiting reason=kernel path=local bytes=0", "The update is waiting", "It waits for a newer kernel"),
            ("result=unavailable reason=no-channel exit=11", "No updates are published for this device yet", "@"),
            ("result=skipped reason=declined", "You chose not to install this update", "You can still download it. @"),
            ("result=skipped reason=failed-before", "The new version did not start", "The device went back to the one before. This update is not tried again. @"),
            ("result=available path=deltas bytes=1 short_kib=1465000", "This update needs 1.5 GB more space", "Remove files or apps you don’t need, then check again. Nothing was changed. @"),
            ("result=failed reason=no-room short_kib=1465000", "This update needs 1.5 GB more space", "Remove files or apps you don’t need, then check again. Nothing was changed. @"),
            ("result=failed reason=no-room short_kib=", "This update needs more space", "Remove files or apps you don’t need, then check again. Nothing was changed. @"),
            ("result=failed reason=network", "The last check did not work", "The update server could not be reached. @"),
            ("result=failed reason=sha256", "The update was not installed", "The download was refused and not installed. @"),
            ("result=failed reason=stage", "The update was not installed", "The update could not be prepared. Nothing was changed, and it is tried again later. @"),
            ("result=failed reason=packages", "The update was not installed", "Packages you added do not work with the new system yet. Nothing was changed, and it is tried again later. @"),
            ("result=failed reason=new", "The update was not installed", "Something went wrong. Nothing was changed. @"),
        ] {
            let (w, m) = say(res);
            assert_eq!((w.as_str(), m), (words, more.replace('@', &last)), "{res}");
            // (words for people)
            for jargon in ["base", "deployment", "delta", "stream", "channel"] {
                assert!(!(w.clone() + more).to_lowercase().contains(jargon), "{w}");
            }
        }
        assert_eq!(Update::default().status(""), ("Not checked yet".into(), String::new()));
        assert_eq!(["check", "install"].map(|b| Update::default().status(b)), [("Looking for an update…".into(), "This can take a few minutes".into()), ("Downloading the update…".into(), "This can take a few minutes".into())]);
    }
}
