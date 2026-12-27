// SPDX-License-Identifier: GPL-2.0-or-later
//! Wi-Fi through nmcli.
use crate::backend::Backend;
use crate::sys::hhmm;
use glassine_text::tr;
use std::time::Duration;

#[derive(Clone, Debug, Default)]
pub struct Net { pub ssid: String, pub sig: usize, pub lock: bool, pub known: bool, pub sec: String }

#[derive(Clone, Debug, Default)]
pub struct Wifi {
    pub on: bool,
    pub conn: Option<String>,
    pub nets: Vec<Net>,
    pub scan_at: String,
    pub busy: bool,
    dev: String,
    /// SSID -> the profile's name
    known: Vec<(String, String)>,
    /// the sample networks that do not connect by themselves
    demo_manual: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct NetInfo { pub ip: String, pub mac: String, pub auto: bool }

impl Default for NetInfo {
    fn default() -> Self { NetInfo { ip: String::new(), mac: String::new(), auto: true } }
}

/// What to log in with.
#[derive(Default)]
pub struct Login { pub pw: Option<String>, pub user: Option<String>, pub uuid: Option<String> }

fn run(args: &[&str], timeout: u64) -> (i32, String, String) { crate::sys::run(&[&["nmcli"], args].concat(), timeout) }

fn out(args: &[&str]) -> String { run(args, 20).1 }

/// the radio: on or off; None: NetworkManager doesn't say
pub fn radio(timeout: u64) -> Option<bool> {
    let (rc, o, _) = run(&["radio", "wifi"], timeout);
    match o.trim() { "enabled" if rc == 0 => Some(true), "disabled" if rc == 0 => Some(false), _ => None }
}

/// turns the radio on or off; did NetworkManager take it?
pub fn switch(on: bool, timeout: u64) -> bool { run(&["radio", "wifi", if on { "on" } else { "off" }], timeout).0 == 0 }

/// the network it is on, without looking for others; None: NetworkManager doesn't say
pub fn connected(timeout: u64) -> Option<Option<String>> {
    let (rc, o, _) = run(&["-t", "-f", "IN-USE,SSID", "dev", "wifi", "list", "--rescan", "no"], timeout);
    (rc == 0).then(|| o.lines().map(terse).find(|f| f.len() > 1 && f[0] == "*" && !f[1].is_empty()).map(|f| f[1].clone()))
}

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

fn read_wifi(rescan: bool) -> Wifi {
    let mut w = Wifi { on: radio(20) == Some(true), ..Wifi::default() };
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

impl Wifi {
    pub fn sample() -> Wifi {
        let nets = [("Pi-Home", 4, true, true), ("Bibliothek", 3, false, false), ("FRITZ!Box 7590 KL", 3, true, false),
            ("Cafe Kranich", 2, true, true), ("Vodafone-2F4A", 2, true, false), ("eduroam", 1, true, true),
            ("DIRECT-roku-551", 1, true, false), ("Telekom_FON", 1, false, false)];
        Wifi {
            on: true,
            conn: Some("Pi-Home".into()),
            scan_at: "20:11".into(),
            nets: nets.iter().map(|&(s, sig, lock, known)| Net {
                ssid: s.into(), sig, lock, known, sec: if lock { "WPA2 Personal" } else { "Open" }.into(),
            }).collect(),
            ..Wifi::default()
        }
    }
}

impl Backend {
    pub fn scan_wifi(&mut self, scan: bool) {
        self.bg(move |post| {
            let w = read_wifi(scan);
            post.send(move |ui| ui.be.wifi = w);
        });
    }

    pub fn net_info(&self, ssid: &str) -> NetInfo {
        let w = &self.wifi;
        let here = w.conn.as_deref() == Some(ssid);
        if self.demo {
            let (ip, mac) = if here { ("192.168.1.47", "00:00:5E:00:53:04") } else { ("", "") };
            return NetInfo { ip: ip.into(), mac: mac.into(), auto: !self.wifi.demo_manual.iter().any(|a| a == ssid) };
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
        self.wifi.busy = true;
        self.bg(move |post| {
            switch(on, 20);
            if on {
                std::thread::sleep(Duration::from_secs(2));
            }
            let w = read_wifi(on);
            post.send(move |ui| ui.be.wifi = w);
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
        self.wifi.busy = true;
        let (ssid, w) = (ssid.to_string(), self.wifi.clone());
        self.bg(move |post| {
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
                let e = if err.is_empty() { tr!("NetworkManager gave no reason.").into() } else { err };
                post.error(tr!("Could not connect to {name}", name = ssid), e);
            }
            let w = read_wifi(false);
            post.send(move |ui| ui.be.wifi = w);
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
        self.bg(move |post| {
            run(&["con", "delete", "id", &name], 20);
            let w = read_wifi(false);
            post.send(move |ui| ui.be.wifi = w);
        });
    }

    pub fn set_autoconnect(&mut self, ssid: &str, on: bool) {
        if self.demo {
            self.wifi.demo_manual.retain(|a| a != ssid);
            if !on {
                self.wifi.demo_manual.push(ssid.into());
            }
        } else if let Some(name) = profile(&self.wifi, ssid).map(String::from) {
            self.bg(move |_| {
                run(&["con", "mod", "id", &name, "connection.autoconnect", if on { "yes" } else { "no" }], 20);
            });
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
