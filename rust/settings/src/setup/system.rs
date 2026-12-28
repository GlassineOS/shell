// SPDX-License-Identifier: GPL-2.0-or-later
//! The device under the setup: places from the time zone data, networks from NetworkManager, and the
//! choices written by glassine-setup-apply, the one program the setup may run as root. In the sample
//! nothing is read or written.
use super::data::{self, Place};
use super::{needs, Net, Setup, Step};
use glassine_text::{given, tr};
use crate::sys::{exists, home, out, read, run, run_with, spawn};
use pango::glib::{DateTime, TimeZone};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const APPLY: &str = "/usr/sbin/glassine-setup-apply";
const SAMPLE_STEPS: [(&str, &str); 4] = [
    ("system", "Language, time zone and keyboard"), ("account", "Creating your account"), ("network", "Joining Wi-Fi"), ("look", "Writing the look and screen settings"),
];

/// a step's title as it is shown; the apply, a root program, names them in English
fn title(english: &str) -> String {
    match english {
        "Language, time zone and keyboard" => tr!("Language, time zone and keyboard").into(),
        "Creating your account" => tr!("Creating your account").into(),
        "Setting the administrator password" => tr!("Setting the administrator password").into(),
        "Joining Wi-Fi" => tr!("Joining Wi-Fi").into(),
        "Writing the look and screen settings" => tr!("Writing the look and screen settings").into(),
        "Cleaning up" => tr!("Cleaning up").into(),
        other => match other.strip_prefix("Installing ") { Some(name) => tr!("Installing {name}", name = given(name)), None => other.into() },
    }
}

/// the apply: its steps and what it said, a line per event
#[derive(Default)]
pub struct Apply { pub steps: Vec<(String, String)>, pub lines: Vec<String> }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At { Done, Now, Todo, Failed }

pub struct Progress { pub now: String, pub mb: String, pub steps: Vec<(String, At, String)>, /** why it stopped */ pub failed: Option<String> }

impl Apply {
    fn said<'a>(&'a self, word: &'a str) -> impl Iterator<Item = &'a str> { self.lines.iter().filter_map(move |l| l.strip_prefix(word)?.strip_prefix(' ')) }
    fn is(&self, word: &str, id: &str) -> bool { self.said(word).any(|r| r.split(' ').next() == Some(id)) }
    pub fn account_made(&self) -> bool { self.is("ok", "account") }
    pub fn finished(&self) -> bool { self.lines.last().is_some_and(|l| l.starts_with("done")) }
    pub fn stopped(&self) -> bool { self.lines.last().is_some_and(|l| l.starts_with("failed")) }
}

fn sum<'a>(l: impl Iterator<Item = &'a data::Pack>) -> u64 { l.map(|p| p.mb as u64).sum() }

/// a time zone as the Location step shows it
fn place(zone: &str) -> Place {
    let (region, city) = zone.rsplit_once('/').unwrap_or(("", zone));
    let name = |s: &str| s.replace('_', " ").replace('/', " / ");
    let mut p = Place { name: if region.is_empty() { zone.into() } else { format!("{}, {}", name(city), name(region)) }, zone: zone.into(), line: zone.into(), ..Place::default() };
    if let Ok(t) = DateTime::now(&TimeZone::new(Some(zone))) {
        let off = t.utc_offset().as_seconds() as f64 / 3600.0;
        let off = if off == 0.0 { String::new() } else { format!("{off:+}").replace('-', "−") };
        p.line = format!("{zone} · {}, UTC{off}", t.format("%Z").unwrap_or_default());
        let (h, m) = (t.hour(), t.minute());
        p.h24 = format!("{h:02}:{m:02}");
        p.h12 = format!("{}:{m:02} {}", (h + 11) % 12 + 1, if h < 12 { "am" } else { "pm" });
    }
    p
}

/// the zones whose city has q in its name, those that begin with it first; without q the present one
fn places(zones: &[String], q: &str) -> Vec<Place> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        let z = read("/etc/timezone");
        return vec![place(if z.is_empty() { "UTC" } else { &z })];
    }
    let city = |z: &str| z.rsplit('/').next().unwrap_or(z).to_lowercase();
    let mut hits: Vec<&String> = zones.iter().filter(|z| city(z).replace('_', " ").contains(&q)).collect();
    hits.sort_by_key(|z| (!city(z).starts_with(&q), z.as_str()));
    hits.into_iter().take(8).map(|z| place(z)).collect()
}

/// a line of nmcli -t in its fields: "\:" is a colon
fn fields(l: &str) -> Vec<String> { l.replace("\\:", "\0").split(':').map(|f| f.replace('\0', ":")).collect() }

fn nets(text: &str) -> Vec<Net> {
    let mut l: Vec<Net> = Vec::new();
    for f in text.lines().map(fields).filter(|f| f.len() >= 3 && !f[0].is_empty()) {
        if l.iter().any(|n| n.ssid == f[0]) {
            continue;
        }
        let (bars, word) = match f[1].parse().unwrap_or(0) { 75.. => (4, "strong"), 50.. => (3, "good"), 25.. => (2, "fair"), _ => (1, "weak") };
        let (kind, icon) = match f[2].as_str() {
            s if s.contains("802.1X") => ("Enterprise", "badge"),
            "" | "--" => ("Open", ""),
            s => (s.split_whitespace().last().unwrap_or(s), "lock"),
        };
        l.push(Net { ssid: f[0].clone(), bars, line: format!("{kind} · {word}"), icon });
    }
    l.truncate(7);
    l
}

impl Setup {
    /// What the program opens with on a device: no account yet, and for the rest what the device has.
    /// setup.conf wins over the installer's answers, those over what is set now.
    pub fn read_device(&mut self) {
        let conf = needs::conf().unwrap_or_default();
        let get = |k: &str| conf.get(k).filter(|v| !v.is_empty()).cloned();
        self.packs = data::packs(&read(needs::packs_conf())).into_iter().filter(|p| p.fits(crate::device::device().flatpak)).collect();
        let offered = |id: &str| self.packs.iter().any(|p| p.id == id);
        let s = &mut self.s;
        s.taken = read("/etc/passwd").lines().filter_map(|l| {
            let mut f = l.split(':');
            let (name, uid) = (f.next()?, f.nth(1)?.parse::<u32>().ok()?);
            (!(1000..65534).contains(&uid)).then(|| name.into())
        }).collect();
        for f in [&mut s.query, &mut s.name, &mut s.user, &mut s.pw, &mut s.pw2, &mut s.wpw, &mut s.net] {
            f.clear();
        }
        s.host = Some(read("/etc/hostname")).filter(|h| !h.is_empty()).unwrap_or("glassine".into());
        s.chosen = get("packs").unwrap_or_default().split_whitespace().filter(|p| offered(p)).map(String::from).collect();
        if s.chosen.is_empty() {
            s.chosen = self.packs.iter().filter(|p| p.rec).map(|p| p.id.clone()).collect();
        }
        let kbd = needs::installer("keyboard").filter(|k| data::LAYOUTS.iter().any(|l| l.id == k));
        let now = if read("/etc/glassine/osk-layers").starts_with("german") { "de" } else { "en-us" };
        s.layout = get("layout").or(kbd).filter(|k| data::LAYOUTS.iter().any(|l| l.id == k)).unwrap_or(now.into());
        let lang = needs::installer("language").and_then(|a| data::LANGS.iter().find(|l| l.0.to_lowercase() == a)).map(|l| l.0.to_string());
        s.lang = get("language").or(lang).filter(|k| data::LANGS.iter().any(|l| l.0 == k)).unwrap_or(s.lang.clone());
        s.voice = get("voice").unwrap_or(s.voice.clone());
        // what the steps that are not asked keep
        self.zone = Some(read("/etc/timezone")).filter(|z| !z.is_empty()).or(get("zone")).unwrap_or("UTC".into());
        s.ntp = !exists("/etc/glassine/ntp-off");
        if let Some(h) = needs::home().filter(|h| exists(h)) {
            s.h24 = !exists(h.clone() + "/.config/glassine-shell/clock12");
            s.osk = !exists(h + "/.config/glassine/osk-no-auto");
        }
        self.zones = read("/usr/share/zoneinfo/zone1970.tab").lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split('\t').nth(2)).map(String::from).collect();
        self.zones.sort();
        self.zones.dedup();
        self.find_places();
    }

    pub fn find_places(&mut self) { self.places = if self.demo { data::sample_places() } else { places(&self.zones, &self.s.query) } }

    /// the networks around, when the last look is 20 s old
    pub fn scan(&mut self) {
        if self.demo || self.scanned.is_some_and(|t| t.elapsed() < Duration::from_secs(20)) {
            return;
        }
        self.scanned = Some(Instant::now());
        self.bg(|post| {
            let l = nets(&run(&["nmcli", "-t", "-f", "SSID,SIGNAL,SECURITY", "dev", "wifi", "list"], 30).1);
            let on = out(&["nmcli", "-t", "-f", "ACTIVE,SSID", "dev", "wifi"]).lines().find_map(|l| l.strip_prefix("yes:").map(|s| s.replace("\\:", ":")));
            post(Box::new(move |a| {
                a.nets = l;
                a.s.joined = on.filter(|s| !s.is_empty()).or(a.s.joined.take());
            }));
        });
    }

    pub fn connect(&mut self, ssid: &str) {
        let (ssid, pw) = (ssid.to_string(), self.s.wpw.clone());
        self.s.net_err.clear();
        if self.demo {
            self.s.joined = Some(ssid);
            return;
        }
        self.bg(move |post| {
            let mut cmd = vec!["nmcli", "dev", "wifi", "connect", &ssid];
            if !pw.is_empty() {
                cmd.extend(["password", &pw]);
            }
            let (rc, o, e) = run(&cmd, 60);
            let why = if e.is_empty() { o } else { e };
            post(Box::new(move |a| if rc == 0 {
                (a.s.joined, a.s.wpw) = (Some(ssid), String::new());
            } else {
                a.s.net_err = why.trim().lines().last().unwrap_or(tr!("Not connected")).chars().take(80).collect();
            }));
        });
    }

    pub fn free(&self) -> String {
        if self.demo {
            return data::size(18400);
        }
        let mut st = std::mem::MaybeUninit::<libc::statvfs>::uninit();
        // SAFETY: statvfs fills st when it returns 0
        let st = unsafe { (libc::statvfs(c"/home".as_ptr(), st.as_mut_ptr()) == 0).then(|| st.assume_init()) };
        #[allow(clippy::unnecessary_cast)] // (its fields are narrower on 32 bits)
        st.map_or("?".into(), |s| data::size(s.f_bavail as u64 * s.f_frsize as u64 / 1_000_000))
    }

    pub fn battery(&self) -> String {
        if self.demo {
            return "84 %".into();
        }
        std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten().find_map(|d| {
            let get = |f: &str| read(d.path().join(f));
            // (not a peripheral's: it is read over Bluetooth, which can take long)
            let own = get("type") == "Battery" && get("scope") != "Device";
            let c = Some(get("capacity")).filter(|c| own && !c.is_empty())?;
            Some(if get("status") == "Charging" { format!("{c} % · {}", tr!("charging")) } else { format!("{c} %") })
        }).unwrap_or_default()
    }

    /// the on-screen keyboard for a field; glassine-swayd shows none while a keyboard is attached
    pub fn show_osk(&self, on: bool) {
        if !self.demo && self.s.osk {
            spawn(&["/usr/bin/glassine-osk", "field", if on { "show" } else { "hide" }]);
        }
    }

    /// a new step: the panel is cleaned once it stands
    pub fn refresh(&self) {
        if !self.demo {
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(250));
                run(&["glassine-refresh"], 20);
            });
        }
    }

    /// Only what was asked: the apply keeps what the device has for a key that is absent.
    pub fn plan(&self) -> serde_json::Value {
        let (s, asked) = (&self.s, |x| self.steps.contains(&x));
        let zone = if asked(Step::Location) { self.place().map_or("UTC".into(), |p| p.zone.clone()) } else { self.zone.clone() };
        let mut p = serde_json::json!({"language": s.lang, "zone": zone, "ntp": s.ntp, "clock24": s.h24, "layout": s.layout, "osk": s.osk, "hostname": s.host});
        if asked(Step::Look) {
            p["voice"] = s.voice.clone().into();
            if let Some(d) = self.display.screens.first() {
                p["ui_size"] = serde_json::json!({"key": d.key, "percent": d.percent});
            }
        }
        if asked(Step::Account) {
            p["user"] = serde_json::json!({"name": s.user, "fullname": s.name, "password": s.pw, "admin": s.admin, "autologin": s.auto});
            p["admin_password"] = s.apw.clone().into();
        }
        if asked(Step::Software) {
            p["packs"] = s.chosen.clone().into();
        }
        if asked(Step::Network) && s.joined.is_none() {
            p["network"] = "skipped".into();
        }
        p
    }

    /// the steps before the apply has named its own
    pub fn sample_steps(&self) -> Vec<(String, String)> {
        let own = SAMPLE_STEPS.iter().map(|(i, l)| (i.to_string(), l.to_string()));
        own.chain(self.chosen().map(|p| (format!("pack-{}", p.id), format!("Installing {}", p.name)))).chain([("clean".into(), "Cleaning up".into())]).collect()
    }

    pub fn install(&mut self) {
        self.apply = Apply::default();
        if self.demo {
            self.apply.steps = self.sample_steps();
            let n = self.apply.steps.len();
            self.sample_until(0);
            self.bg(move |post| for i in 1..=n {
                std::thread::sleep(Duration::from_secs(3));
                post(Box::new(move |a| a.sample_until(i)));
            });
            return;
        }
        let plan = self.plan().to_string();
        self.bg(move |post| {
            let say = |l: String| post(Box::new(move |a: &mut Setup| a.heard(l)));
            let (rc, o, _) = run_with(&[APPLY, "--dry-run"], 20, Some(&plan));
            let steps: Vec<(String, String)> = o.lines().filter_map(|l| {
                let mut w = l.strip_prefix("step ")?.splitn(3, ' ').skip(1);
                Some((w.next()?.into(), w.next()?.into()))
            }).collect();
            post(Box::new(move |a| a.apply.steps = steps));
            if rc != 0 {
                o.lines().filter(|l| l.starts_with("invalid ")).for_each(|l| say(l.into()));
                return say("failed check".into());
            }
            let child = Command::new("doas").args(["-n", APPLY]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn();
            let mut c = match child { Ok(c) => c, Err(e) => return say(format!("failed {e}")) };
            if let Some(mut i) = c.stdin.take() {
                let _ = i.write_all(plan.as_bytes());
            }
            let mut ended = false;
            for l in c.stdout.take().into_iter().flat_map(|o| BufReader::new(o).lines()).map_while(Result::ok) {
                ended |= l.starts_with("done") || l.starts_with("failed");
                say(l);
            }
            let rc = c.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
            if !ended {
                say(format!("failed exit-{rc}"));
            }
        });
    }

    pub fn heard(&mut self, l: String) {
        self.apply.lines.push(l);
        if self.apply.finished() && self.s.step == Step::Installing {
            self.go(Step::Done);
        }
    }

    /// the sample, i steps later
    pub fn sample_until(&mut self, i: usize) {
        let ids: Vec<String> = self.apply.steps.iter().map(|s| s.0.clone()).collect();
        self.apply.lines = ids[..i].iter().map(|id| format!("ok {id}")).collect();
        self.heard(if i < ids.len() { format!("step {} {}", i + 1, ids[i]) } else { "done".into() });
    }

    pub fn progress(&self) -> Progress {
        let (a, n) = (&self.apply, self.apply.steps.len());
        let begun = a.said("step").filter_map(|r| r.split(' ').next()?.parse::<usize>().ok()).last().unwrap_or(0);
        let ended = |id: &str| a.is("ok", id) || a.is("skip", id) || a.is("fail", id);
        let i = if begun > 0 && a.steps.get(begun - 1).is_some_and(|s| !ended(&s.0)) { begun - 1 } else { begun };
        let pack = |id: &str| self.packs.iter().find(|p| id.strip_prefix("pack-") == Some(&p.id));
        let steps = a.steps.iter().enumerate().map(|(j, (id, label))| {
            let at = if a.is("fail", id) { At::Failed } else if j < i || ended(id) { At::Done } else if j == i { At::Now } else { At::Todo };
            let note = match at {
                At::Failed => tr!("failed").into(),
                At::Done => if a.is("skip", id) { tr!("skipped").into() } else { String::new() },
                _ => pack(id).map_or(String::new(), |p| data::size(p.mb as u64)),
            };
            (title(label), at, note)
        }).collect();
        let packs: Vec<Option<&data::Pack>> = a.steps.iter().map(|s| pack(&s.0)).collect();
        let on_pack = packs.get(i).is_some_and(Option::is_some);
        Progress {
            // one line, no bar and no percent: megabytes only while a pack installs
            now: if i < n { format!("({}/{n}) {}", i + 1, title(&a.steps[i].1)) } else if n > 0 { tr!("Finishing").into() } else { String::new() },
            mb: if on_pack { tr!("{done} of {total} MB", done = sum(packs[..i].iter().flatten().copied()), total = sum(packs.iter().flatten().copied())) } else { String::new() },
            steps,
            failed: a.stopped().then(|| {
                let why: Vec<&str> = a.lines.iter().filter_map(|l| l.strip_prefix("invalid ").or(l.strip_prefix("fail "))).collect();
                if why.is_empty() { a.lines.last().cloned().unwrap_or_default() } else { why.join("; ") }
            }),
        }
    }

    /// how many packs were installed, and the names of those that were not: the apply goes on without them
    pub fn installed(&self) -> (usize, Vec<&str>) {
        let is = |w: &str, p: &data::Pack| self.apply.is(w, &format!("pack-{}", p.id));
        (self.chosen().filter(|p| is("ok", p)).count(), self.chosen().filter(|p| is("fail", p)).map(|p| p.name.as_str()).collect())
    }

    pub fn read_sizes(&mut self) {
        if !self.demo {
            self.display.text = glassine_ui::text_size_read(None);
            self.display.autograph = glassine_ui::font_read(None) == glassine_ui::FontChoice::Autograph;
        }
    }

    /// the program's own account keeps the size, its session applies it; the apply copies it to the new account
    pub fn set_ui_size(&mut self, percent: i32) {
        let demo = self.demo;
        if let Some(d) = self.display.screens.first_mut().filter(|d| d.percent != percent) {
            if !demo && glassine_ui::size_write(None, &d.key, percent).is_err() {
                return;
            }
            d.resize(percent);
        }
    }
}

/// the files whose change is drawn: the session's scale, the text size and the font
pub fn watched() -> Vec<std::path::PathBuf> {
    let config = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| home() + "/.config") + "/glassine/";
    ["text-size", "font"].iter().map(|f| (config.clone() + f).into()).chain(glassine_ui::output_scale_file().map(Into::into)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn networks() {
        let l = nets("Fern\\:weh:80:WPA2\nFern\\:weh:40:WPA2\n:50:WPA2\nCafe:30:\nedu:10:WPA2 802.1X\nx:60:WPA1 WPA2\n");
        assert_eq!(l.iter().map(|n| (n.ssid.as_str(), n.bars, n.line.as_str(), n.icon)).collect::<Vec<_>>(),
            [("Fern:weh", 4, "WPA2 · strong", "lock"), ("Cafe", 2, "Open · fair", ""), ("edu", 1, "Enterprise · weak", "badge"), ("x", 3, "WPA2 · good", "lock")]);
    }

    #[test]
    fn zones() {
        let z = ["America/New_York", "Europe/Berlin", "Asia/Yerevan", "Europe/York"].map(String::from);
        assert_eq!(places(&z, "york ").iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["York, Europe", "New York, America"]);
        assert_eq!(places(&z, "new y").len(), 1);
        assert!(places(&z, "xx").is_empty());
    }

    #[test]
    fn an_apply() {
        let steps = ["system", "account", "pack-notes", "clean"].map(|i| (i.to_string(), i.to_string())).to_vec();
        let mut a = Setup::new(true);
        a.apply = Apply { steps, lines: ["steps 4", "step 1 system x", "ok system", "step 2 account x"].map(String::from).to_vec() };
        let p = a.progress();
        assert_eq!((p.now.as_str(), p.mb.as_str(), p.steps[1].1, p.steps[2].2.as_str()), ("(2/4) account", "", At::Now, "340 MB"));
        a.apply.lines.extend(["ok account", "step 3 pack-notes x"].map(String::from));
        assert_eq!((a.progress().mb.as_str(), a.apply.account_made()), ("0 of 340 MB", true));
        a.apply.lines.extend(["fail pack-notes no network", "step 4 clean x", "ok clean", "done-with-skips"].map(String::from));
        assert_eq!((a.progress().steps[2].1, a.apply.finished(), a.progress().failed), (At::Failed, true, None));
        a.apply.lines.push("failed clean".into());
        assert_eq!(a.progress().failed.as_deref(), Some("pack-notes no network"));
    }
}
