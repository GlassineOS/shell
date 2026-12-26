// SPDX-License-Identifier: GPL-2.0-or-later
//! What Settings shows and what a tap does. The trial has the Wi-Fi pages; the other tabs open a
//! page that says so.
use crate::backend::{Backend, Login, Net, NetInfo};
use crate::blocks::Block;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fld { User, Pw }

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Go(String),
    OpenNet(String),
    Wifi(bool),
    /// a page's page
    Page(String, usize),
    MoreTabs(usize),
    Refresh,
    Auto(bool),
    Connect(String),
    /// with what was typed
    Login,
    AskForget,
    Forget(String),
    CloseSheet,
    Focus(Fld),
    ShowPw,
    /// takes the tap and does nothing
    Nothing,
}

/// a question or a message over the page
#[derive(Clone, Debug)]
pub struct Sheet { pub title: String, pub body: String, pub ok: Option<(String, Action)>, pub cancel: &'static str }

pub struct Ui {
    pub be: Backend,
    pub theme: String,
    pub text_size: i32,
    pub page: String,
    pub net: String,
    pub info: NetInfo,
    pub pw: String,
    pub user: String,
    pub fld: Fld,
    pub show_pw: bool,
    pub asked: bool,
    pub eap: bool,
    pub uuid: Option<String>,
    pub sheet: Option<Sheet>,
    /// page -> its page number
    pub pp: HashMap<String, usize>,
    /// the tabs' page, when they need a More tab
    pub tp: Option<usize>,
    /// the control the Tab key is on
    pub kfocus: Option<usize>,
    osk: bool,
}

const TABS: &[(&str, &str, &str)] = &[
    ("eink", "contrast", "E-ink"), ("apps", "apps", "Apps"), ("power", "battery_5_bar", "Power"), ("appearance", "palette", "Appearance"),
    ("pen", "draw", "Pen"), ("wifi", "wifi", "Wi-Fi"), ("sound", "volume_up", "Sound"), ("light", "light_mode", "Light"),
    ("bt", "bluetooth", "Bluetooth"), ("accounts", "calendar_month", "Accounts"), ("keyboard", "keyboard", "Keyboard"),
    ("gestures", "swipe", "Gestures"), ("time", "schedule", "Date & time"), ("storage", "hard_drive", "Storage"), ("about", "info", "About"),
];

/// the tabs of this machine: E-ink only with a panel
pub fn tabs() -> &'static [(&'static str, &'static str, &'static str)] {
    static PANEL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let panel = PANEL.get_or_init(|| {
        let p = std::env::var("GLASSINE_DISPLAY_CONF").unwrap_or("/etc/glassine/display.conf".into());
        !std::fs::read_to_string(p).is_ok_and(|s| s.lines().any(|l| l.trim() == "kind=drm"))
    });
    if *panel { TABS } else { &TABS[1..] }
}

pub fn parent(page: &str) -> Option<&'static str> {
    matches!(page, "wifi-net" | "wifi-new").then_some("wifi")
}

pub fn top_of(page: &str) -> &str { parent(page).unwrap_or(page) }

/// which of the voice's drawings a page gets: neighbours differ, a page keeps its own
pub fn ornament(page: &str) -> u32 {
    tabs().iter().position(|t| t.0 == page).map_or_else(|| page.chars().map(|c| c as u32).sum(), |i| i as u32)
}

const SIG: [&str; 5] = ["", "network_wifi_1_bar", "network_wifi_2_bar", "network_wifi_3_bar", "signal_wifi_4_bar"];
const SIG_TXT: [&str; 5] = ["", "Weak", "Fair", "Good", "Excellent"];

impl Ui {
    pub fn new(be: Backend, theme: &str) -> Ui {
        Ui {
            be, theme: theme.into(), text_size: 100, page: String::new(), net: String::new(), info: NetInfo::default(), pw: String::new(),
            user: String::new(), fld: Fld::Pw, show_pw: false, asked: false, eap: false, uuid: None, sheet: None, pp: HashMap::new(),
            tp: None, kfocus: None, osk: false,
        }
    }

    fn net_obj(&self) -> Option<&Net> { self.be.wifi.nets.iter().find(|n| n.ssid == self.net) }

    pub fn go(&mut self, page: &str) {
        if top_of(page) != top_of(&self.page) {
            self.tp = None;
        }
        self.page = page.into();
        (self.sheet, self.kfocus) = (None, None);
        if page == "wifi-new" {
            self.pw.clear();
            self.user.clear();
            self.fld = if self.eap { Fld::User } else { Fld::Pw };
        }
        self.be.refresh(page);
        self.sync_osk();
    }

    /// a notice was tapped: NetworkManager needs this network's secret
    pub fn ask(&mut self, ssid: &str, eap: bool, uuid: Option<String>) {
        (self.asked, self.eap, self.uuid, self.net) = (true, eap, uuid, ssid.into());
        self.go("wifi-new");
    }

    pub fn typing(&self) -> bool { self.sheet.is_none() && self.page == "wifi-new" }

    fn sync_osk(&mut self) {
        let want = self.typing();
        if want != self.osk {
            self.osk = want;
            self.be.osk(want);
        }
    }

    pub fn close(&mut self) {
        if std::mem::take(&mut self.osk) {
            self.be.osk(false);
        }
    }

    fn secret_ok(&self) -> bool {
        if self.eap { !self.user.is_empty() && !self.pw.is_empty() } else { self.pw.chars().count() >= 8 }
    }

    fn connect(&mut self, ssid: &str, mut l: Login) {
        if self.asked {
            l.uuid = self.uuid.take();
        }
        self.be.connect(ssid, l);
        self.pw.clear();
        self.user.clear();
        self.go("wifi");
    }

    fn login(&mut self) {
        let l = Login { pw: Some(self.pw.clone()), user: self.eap.then(|| self.user.clone()), uuid: None };
        self.connect(&self.net.clone(), l);
    }

    pub fn act(&mut self, a: Action) {
        match a {
            Action::Go(p) => self.go(&p),
            Action::OpenNet(ssid) => {
                let Some(n) = self.be.wifi.nets.iter().find(|n| n.ssid == ssid).cloned() else { return };
                (self.asked, self.eap, self.uuid) = (false, false, None);
                if self.be.wifi.conn.as_ref() == Some(&ssid) || n.known {
                    self.info = self.be.net_info(&ssid);
                    self.net = ssid;
                    self.go("wifi-net");
                } else if n.lock {
                    self.net = ssid;
                    self.go("wifi-new");
                } else {
                    self.connect(&ssid, Login::default());
                }
            }
            Action::Wifi(on) => self.be.set_wifi(on),
            Action::Page(p, n) => {
                self.pp.insert(p, n);
            }
            Action::MoreTabs(n) => self.tp = Some((self.tp.unwrap_or(0) + 1) % n),
            Action::Refresh => self.be.refresh(&self.page.clone()),
            Action::Auto(on) => {
                self.info.auto = on;
                self.be.set_autoconnect(&self.net, on);
            }
            Action::Connect(ssid) => self.connect(&ssid, Login::default()),
            Action::Login => self.login(),
            Action::AskForget => {
                self.sheet = Some(Sheet {
                    title: format!("Forget {}?", self.net),
                    body: "The saved password is removed. You will need it again to reconnect.".into(),
                    ok: Some(("Forget".into(), Action::Forget(self.net.clone()))),
                    cancel: "Cancel",
                });
            }
            Action::Forget(ssid) => {
                self.be.forget(&ssid);
                self.go("wifi");
            }
            Action::CloseSheet => self.sheet = None,
            Action::Focus(f) => self.fld = f,
            Action::ShowPw => self.show_pw = !self.show_pw,
            Action::Nothing => {}
        }
    }

    pub fn error(&mut self, title: String, body: String) {
        self.sheet = Some(Sheet { title, body, ok: None, cancel: "OK" });
        self.sync_osk();
    }

    // ---- the keys of a text field ----

    fn field(&mut self) -> &mut String {
        if self.eap && self.fld == Fld::User { &mut self.user } else { &mut self.pw }
    }

    pub fn typed(&mut self, s: &str) {
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        self.field().push_str(&s);
    }

    pub fn backspace(&mut self) { self.field().pop(); }

    pub fn enter(&mut self) {
        if self.eap && self.fld == Fld::User {
            self.fld = Fld::Pw;
        } else if self.secret_ok() {
            self.login();
        }
    }

    /// a sheet, then a step back
    pub fn escape(&mut self) {
        if self.sheet.take().is_none() {
            if let Some(p) = parent(&self.page) {
                self.go(p);
            }
        }
    }

    // ---- the pages ----

    /// the page's title and rows
    pub fn build(&self) -> (String, Vec<Block>) {
        let w = &self.be.wifi;
        let head = |label: &str, aside: String| Block::Head { label: label.into(), aside };
        let kv = |label: &str, val: &str| Block::Kv { label: label.into(), val: if val.is_empty() { "–" } else { val }.into() };
        let mut b = Vec::new();
        match self.page.as_str() {
            "wifi" => {
                let sub = if self.be.busy { "Switching…" } else if w.on { "Radio on" } else { "Radio off" };
                b.push(Block::Toggle { label: "Wi-Fi".into(), sub: sub.into(), on: w.on, act: Action::Wifi(!w.on) });
                if !w.on {
                    b.push(Block::Note("Turn Wi-Fi on to scan for networks.".into()));
                    return ("Wi-Fi".into(), b);
                }
                b.push(head("Networks", if w.scan_at.is_empty() { "Scanning…".into() } else { format!("Scanned at {}, strongest first", w.scan_at) }));
                let mut nets: Vec<&Net> = w.nets.iter().collect();
                nets.sort_by_key(|n| (w.conn.as_ref() != Some(&n.ssid), std::cmp::Reverse(n.sig), n.ssid.to_lowercase()));
                for n in nets {
                    let on = w.conn.as_ref() == Some(&n.ssid);
                    let sub = if on { "Connected" } else if n.known { "Saved" } else if n.lock { "Secured" } else { "Open" };
                    b.push(Block::Item { label: n.ssid.clone(), sub: sub.into(), icon: SIG[n.sig], lock: n.lock, bold: on, act: Action::OpenNet(n.ssid.clone()) });
                }
                if w.nets.is_empty() && !w.scan_at.is_empty() {
                    b.push(Block::Note("No networks found. Tap Refresh to scan again.".into()));
                }
                ("Wi-Fi".into(), b)
            }
            "wifi-net" => {
                if let Some(n) = self.net_obj() {
                    let on = w.conn.as_ref() == Some(&n.ssid);
                    b.push(head("Status", String::new()));
                    b.push(kv("Connection", if on { "Connected" } else { "Saved, not connected" }));
                    b.push(kv("Security", &n.sec));
                    b.push(kv("Signal", SIG_TXT[n.sig]));
                    if on {
                        b.push(kv("IP address", &self.info.ip));
                        b.push(kv("MAC address", &self.info.mac));
                    }
                    b.push(Block::Toggle { label: "Connect automatically".into(), sub: "When this network is in range".into(), on: self.info.auto, act: Action::Auto(!self.info.auto) });
                    if !on {
                        b.push(Block::Button { label: "Connect".into(), icon: "wifi", primary: true, off: false, act: Action::Connect(n.ssid.clone()) });
                    }
                    b.push(Block::Button { label: "Forget network".into(), icon: "delete", primary: false, off: false, act: Action::AskForget });
                }
                (self.net.clone(), b)
            }
            "wifi-new" => {
                let sec = if self.eap { "WPA Enterprise" } else { self.net_obj().map_or("", |n| &n.sec) };
                b.push(head("Secured network", sec.into()));
                if self.asked {
                    let what = if self.eap { "login" } else { "password" };
                    b.push(Block::Note(format!("The network refused the saved {what}, or none is saved. Connect stores the new one.")));
                }
                let user = self.fld == Fld::User;
                let hint = |empty: bool, here: bool| if empty && here { "Type here" } else { "" };
                if self.eap {
                    b.push(Block::Field { label: "User name".into(), val: self.user.clone(), hint: hint(self.user.is_empty(), user), caret: user, act: Some(Action::Focus(Fld::User)) });
                }
                let val = if self.show_pw { self.pw.clone() } else { "•".repeat(self.pw.chars().count()) };
                b.push(Block::Field { label: "Password".into(), val, hint: hint(self.pw.is_empty(), !user), caret: !self.eap || !user, act: self.eap.then_some(Action::Focus(Fld::Pw)) });
                b.push(Block::Toggle { label: "Show password".into(), sub: String::new(), on: self.show_pw, act: Action::ShowPw });
                b.push(Block::Button { label: "Connect".into(), icon: "wifi", primary: true, off: !self.secret_ok(), act: Action::Login });
                (self.net.clone(), b)
            }
            p => {
                b.push(Block::Note("This page is not part of the trial.".into()));
                (tabs().iter().find(|t| t.0 == p).map_or("Settings", |t| t.2).into(), b)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui() -> Ui {
        let mut u = Ui::new(Backend::new(true), "white");
        u.go("wifi");
        u
    }

    #[test]
    fn a_new_network_asks_for_its_password() {
        let mut u = ui();
        u.act(Action::OpenNet("FRITZ!Box 7590 KL".into()));
        assert!(u.typing());
        u.typed("kranich");
        u.enter();
        assert_eq!(u.page, "wifi-new", "seven characters are no WPA password");
        u.typed("8\n");
        u.enter();
        assert_eq!((u.page.as_str(), u.be.wifi.conn.as_deref(), u.pw.as_str()), ("wifi", Some("FRITZ!Box 7590 KL"), ""));
    }

    #[test]
    fn forgetting_asks_first() {
        let mut u = ui();
        u.act(Action::OpenNet("Pi-Home".into()));
        assert_eq!(u.page, "wifi-net");
        u.act(Action::AskForget);
        u.escape();
        assert!(u.sheet.is_none() && u.page == "wifi-net");
        u.act(Action::AskForget);
        let ok = u.sheet.clone().and_then(|s| s.ok).unwrap().1;
        u.act(ok);
        assert_eq!((u.page.as_str(), u.be.wifi.conn.as_deref()), ("wifi", None));
    }

    #[test]
    fn an_enterprise_login_needs_both() {
        let mut u = ui();
        u.ask("eduroam", true, None);
        u.typed("sample@example.org");
        u.enter();
        assert_eq!(u.fld, Fld::Pw);
        u.enter();
        assert_eq!(u.page, "wifi-new");
        u.typed("x");
        u.enter();
        assert_eq!(u.page, "wifi");
    }
}
