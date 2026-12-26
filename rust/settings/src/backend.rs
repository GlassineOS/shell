// SPDX-License-Identifier: GPL-2.0-or-later
//! Wi-Fi through nmcli, or the design's sample data (`--demo`). What takes time runs in a thread
//! and arrives as a [`Msg`].
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default)]
pub struct Net { pub ssid: String, pub sig: usize, pub lock: bool, pub known: bool, pub sec: String }

#[derive(Clone, Debug, Default)]
pub struct Wifi {
    pub on: bool,
    pub conn: Option<String>,
    pub nets: Vec<Net>,
    pub scan_at: String,
    dev: String,
    /// SSID -> the profile's name
    known: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct NetInfo { pub ip: String, pub mac: String, pub auto: bool }

impl Default for NetInfo {
    fn default() -> Self { NetInfo { ip: String::new(), mac: String::new(), auto: true } }
}

pub enum Msg { Wifi(Wifi), Done, Error(String, String) }

/// What to log in with.
#[derive(Default)]
pub struct Login { pub pw: Option<String>, pub user: Option<String>, pub uuid: Option<String> }

pub struct Backend {
    pub demo: bool,
    pub wifi: Wifi,
    pub busy: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    wake: Arc<dyn Fn() + Send + Sync>,
    running: usize,
    /// the sample networks that do not connect by themselves
    demo_manual: Vec<String>,
}

fn run(args: &[&str], timeout: u64) -> (i32, String, String) {
    let child = Command::new("nmcli").args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return (127, String::new(), e.to_string()),
    };
    // the pipes are read in threads of their own, so that a long answer can't block nmcli
    fn all(mut r: impl std::io::Read + Send + 'static) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = r.read_to_end(&mut b);
            String::from_utf8_lossy(&b).into_owned()
        })
    }
    let (o, e) = (child.stdout.take().map(all), child.stderr.take().map(all));
    let end = Instant::now() + Duration::from_secs(timeout);
    let code = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s.code().unwrap_or(1),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return (127, String::new(), "NetworkManager did not answer in time.".into());
            }
        }
    };
    let get = |h: Option<std::thread::JoinHandle<String>>| h.and_then(|h| h.join().ok()).unwrap_or_default();
    (code, get(o), get(e).trim().to_string())
}

fn out(args: &[&str]) -> String { run(args, 20).1 }

/// one `nmcli -t` line: ':' separates, '\:' is a colon
fn terse(l: &str) -> Vec<String> {
    let (mut f, mut it) = (vec![String::new()], l.chars());
    while let Some(c) = it.next() {
        let last = f.len() - 1;
        match c {
            '\\' => f[last].extend(it.next()),
            ':' => f.push(String::new()),
            c => f[last].push(c),
        }
    }
    f
}

fn hhmm() -> String {
    use pango::glib::DateTime;
    DateTime::now_local().and_then(|t| t.format("%H:%M")).map(String::from).unwrap_or_default()
}

fn read_wifi(rescan: bool) -> Wifi {
    let mut w = Wifi { on: out(&["radio", "wifi"]).trim() == "enabled", ..Wifi::default() };
    for l in out(&["-t", "-f", "DEVICE,TYPE", "dev"]).lines() {
        if let [dev, ty, ..] = &terse(l)[..] {
            if ty == "wifi" { w.dev = dev.clone() }
        }
    }
    for l in out(&["-t", "-f", "NAME,TYPE", "con", "show"]).lines() {
        if let [name, ty, ..] = &terse(l)[..] {
            if ty == "802-11-wireless" {
                let s = out(&["-g", "802-11-wireless.ssid", "con", "show", "id", name]);
                let s = if s.trim().is_empty() { name.clone() } else { s.trim().to_string() };
                w.known.retain(|k| k.0 != s);
                w.known.push((s, name.clone()));
            }
        }
    }
    if !w.on {
        return w;
    }
    if rescan {
        run(&["dev", "wifi", "rescan"], 15);
    }
    for l in out(&["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "dev", "wifi", "list", "--rescan", "no"]).lines() {
        let f = terse(l);
        let [used, ssid, sig, sec, ..] = &f[..] else { continue };
        if ssid.is_empty() {
            continue;
        }
        let sig = match sig.parse().unwrap_or(0) { 75.. => 4, 50.. => 3, 25.. => 2, _ => 1 };
        if used == "*" {
            w.conn = Some(ssid.clone());
        }
        let lock = !sec.is_empty() && sec != "--";
        let sec = if !lock { "Open" } else if sec.contains("WPA") { "WPA2/3 Personal" } else { sec };
        let n = Net { ssid: ssid.clone(), sig, lock, known: w.known.iter().any(|k| k.0 == *ssid), sec: sec.into() };
        match w.nets.iter_mut().find(|o| o.ssid == *ssid) {
            Some(o) if o.sig < sig => *o = n,
            Some(_) => {}
            None => w.nets.push(n),
        }
    }
    w.scan_at = hhmm();
    w
}

fn profile<'a>(w: &'a Wifi, ssid: &str) -> Option<&'a str> {
    w.known.iter().find(|k| k.0 == ssid).map(|k| k.1.as_str())
}

impl Backend {
    pub fn new(demo: bool) -> Backend {
        let (tx, rx) = channel();
        let mut b = Backend { demo, wifi: Wifi::default(), busy: false, tx, rx, wake: Arc::new(|| {}), running: 0, demo_manual: Vec::new() };
        if demo {
            let nets = [("Pi-Home", 4, true, true), ("Bibliothek", 3, false, false), ("FRITZ!Box 7590 KL", 3, true, false),
                ("Cafe Kranich", 2, true, true), ("Vodafone-2F4A", 2, true, false), ("eduroam", 1, true, true),
                ("DIRECT-roku-551", 1, true, false), ("Telekom_FON", 1, false, false)];
            b.wifi = Wifi {
                on: true,
                conn: Some("Pi-Home".into()),
                scan_at: "20:11".into(),
                nets: nets.iter().map(|&(s, sig, lock, known)| Net {
                    ssid: s.into(), sig, lock, known, sec: if lock { "WPA2 Personal" } else { "Open" }.into(),
                }).collect(),
                ..Wifi::default()
            };
        }
        b
    }

    /// called from a thread when a message waits
    pub fn on_message(&mut self, f: impl Fn() + Send + Sync + 'static) { self.wake = Arc::new(f) }

    fn bg(&mut self, job: impl FnOnce(&dyn Fn(Msg)) + Send + 'static) {
        self.running += 1;
        let (tx, wake) = (self.tx.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let send = |m| {
                let _ = tx.send(m);
                wake();
            };
            job(&send);
            send(Msg::Done);
        });
    }

    fn take(&mut self, m: Msg) -> Option<(String, String)> {
        match m {
            Msg::Wifi(w) => (self.wifi, self.busy) = (w, false),
            Msg::Done => self.running -= 1,
            Msg::Error(t, x) => return Some((t, x)),
        }
        None
    }

    /// takes what has arrived: did anything, and an error to show
    pub fn poll(&mut self) -> (bool, Option<(String, String)>) {
        let (mut any, mut err) = (false, None);
        while let Ok(m) = self.rx.try_recv() {
            any |= !matches!(m, Msg::Done);
            err = self.take(m).or(err);
        }
        (any, err)
    }

    /// waits for every thread (a picture of a page needs the data)
    pub fn settle(&mut self) {
        while self.running > 0 {
            let Ok(m) = self.rx.recv() else { break };
            self.take(m);
        }
    }

    pub fn refresh(&mut self, page: &str) {
        if !self.demo && matches!(page, "wifi" | "wifi-net" | "wifi-new") {
            let scan = page == "wifi";
            self.bg(move |send| send(Msg::Wifi(read_wifi(scan))));
        }
    }

    pub fn net_info(&self, ssid: &str) -> NetInfo {
        let w = &self.wifi;
        let here = w.conn.as_deref() == Some(ssid);
        if self.demo {
            let (ip, mac) = if here { ("192.168.1.47", "00:00:5E:00:53:04") } else { ("", "") };
            return NetInfo { ip: ip.into(), mac: mac.into(), auto: !self.demo_manual.iter().any(|a| a == ssid) };
        }
        let mut i = NetInfo::default();
        if let Some(name) = profile(w, ssid) {
            i.auto = out(&["-g", "connection.autoconnect", "con", "show", "id", name]).trim() != "no";
        }
        if here && !w.dev.is_empty() {
            for l in out(&["-t", "-f", "IP4.ADDRESS,GENERAL.HWADDR", "dev", "show", &w.dev]).lines() {
                let (k, v) = l.split_once(':').unwrap_or((l, ""));
                let v = v.replace("\\:", ":");
                if k.starts_with("IP4.ADDRESS") && i.ip.is_empty() {
                    i.ip = v.split('/').next().unwrap_or("").into();
                } else if k == "GENERAL.HWADDR" {
                    i.mac = v;
                }
            }
        }
        i
    }

    pub fn set_wifi(&mut self, on: bool) {
        if self.demo {
            self.wifi.on = on;
            return;
        }
        self.busy = true;
        self.bg(move |send| {
            run(&["radio", "wifi", if on { "on" } else { "off" }], 20);
            if on {
                std::thread::sleep(Duration::from_secs(2));
            }
            send(Msg::Wifi(read_wifi(on)));
        });
    }

    /// a login given for a saved profile replaces its secret; `uuid` names exactly one profile
    pub fn connect(&mut self, ssid: &str, l: Login) {
        if self.demo {
            if let Some(n) = self.wifi.nets.iter_mut().find(|n| n.ssid == ssid) {
                n.known = true;
                self.wifi.conn = Some(ssid.into());
            }
            return;
        }
        self.busy = true;
        let (ssid, w) = (ssid.to_string(), self.wifi.clone());
        self.bg(move |send| {
            let secret = l.pw.is_some() || l.user.is_some();
            let mut name = profile(&w, &ssid).map(String::from);
            if l.uuid.is_none() && name.is_none() && secret {
                name = profile(&read_wifi(false), &ssid).map(String::from);
            }
            let saved = l.uuid.map(|u| ("uuid", u)).or(name.map(|n| ("id", n)));
            let pw = l.pw.unwrap_or_default();
            let (rc, _, err) = match &saved {
                Some((by, id)) => {
                    let mut r = (0, String::new(), String::new());
                    if secret {
                        r = match &l.user {
                            Some(u) => run(&["con", "mod", by, id, "802-1x.identity", u, "802-1x.password", &pw], 20),
                            None => run(&["con", "mod", by, id, "wifi-sec.psk", &pw], 20),
                        };
                    }
                    if r.0 == 0 { run(&["con", "up", by, id], 60) } else { r }
                }
                None if pw.is_empty() => run(&["dev", "wifi", "connect", &ssid], 60),
                None => run(&["dev", "wifi", "connect", &ssid, "password", &pw], 60),
            };
            if rc != 0 {
                let e = if err.is_empty() { "NetworkManager gave no reason.".into() } else { err };
                send(Msg::Error(format!("Could not connect to {ssid}"), e));
            }
            send(Msg::Wifi(read_wifi(false)));
        });
    }

    pub fn forget(&mut self, ssid: &str) {
        if self.demo {
            if self.wifi.conn.as_deref() == Some(ssid) {
                self.wifi.conn = None;
            }
            self.wifi.nets.iter_mut().filter(|n| n.ssid == ssid).for_each(|n| n.known = false);
            return;
        }
        let name = profile(&self.wifi, ssid).unwrap_or(ssid).to_string();
        self.bg(move |send| {
            run(&["con", "delete", "id", &name], 20);
            send(Msg::Wifi(read_wifi(false)));
        });
    }

    pub fn set_autoconnect(&mut self, ssid: &str, on: bool) {
        if self.demo {
            self.demo_manual.retain(|a| a != ssid);
            if !on {
                self.demo_manual.push(ssid.into());
            }
        } else if let Some(name) = profile(&self.wifi, ssid).map(String::from) {
            self.bg(move |_| {
                run(&["con", "mod", "id", &name, "connection.autoconnect", if on { "yes" } else { "no" }], 20);
            });
        }
    }

    /// asks the system's keyboard for a drawn text field
    pub fn osk(&self, on: bool) {
        if !self.demo {
            if let Ok(mut c) = Command::new("/usr/bin/glassine-osk").args(["field", if on { "show" } else { "hide" }])
                .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
                std::thread::spawn(move || c.wait());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terse_lines() {
        assert_eq!(terse(r"*:My\:Net:80:WPA2"), ["*", "My:Net", "80", "WPA2"]);
        assert_eq!(terse(r"a\\b::"), [r"a\b", "", ""]);
    }

    #[test]
    fn demo_connects_and_forgets() {
        let mut b = Backend::new(true);
        b.connect("Bibliothek", Login::default());
        assert_eq!(b.wifi.conn.as_deref(), Some("Bibliothek"));
        b.forget("Bibliothek");
        assert_eq!(b.wifi.conn, None);
    }
}
