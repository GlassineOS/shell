// SPDX-License-Identifier: GPL-2.0-or-later
//! What Settings shows: the page and what is typed and chosen on it. The pages change it through
//! the functions here and the topics' in [`Backend`].
use crate::backend::Backend;
use crate::blocks::{act, Act, Part};
use crate::wifi::{Login, Net, NetInfo};
use glassine_text::{m, tr};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fld { User, Pw }

/// is a sheet waited on?
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage { #[default] Shown, /** a change is being worked out */ Wait }

/// a question or a message over the page
pub struct Sheet {
    pub title: String,
    pub body: String,
    /// shown large
    pub code: Option<String>,
    pub ok: Option<(String, Act)>,
    /// "": without it
    pub cancel: &'static str,
    /// what that button does, when it is more than to close
    pub other: Option<Act>,
    pub on_cancel: Option<Act>,
    /// a third button, between the two
    pub extra: Option<(&'static str, Act)>,
    pub icon: Option<&'static str>,
    pub parts: Vec<Box<dyn Part>>,
    /// a line over the buttons
    pub size: String,
    pub stage: Stage,
}

impl Sheet {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Sheet {
        Sheet { title: title.into(), body: body.into(), code: None, ok: None, cancel: tr!("Cancel"), other: None, on_cancel: None, extra: None, icon: None, parts: Vec::new(), size: String::new(), stage: Stage::Shown }
    }
    /// the button that does it; it closes the sheet first
    pub fn ok(self, label: &str, f: impl Fn(&mut Ui) + 'static) -> Sheet {
        Sheet { ok: Some((label.into(), act(move |ui| { ui.sheet = None; f(ui) }))), ..self }
    }
}

type Chosen = Rc<dyn Fn(&mut Ui, &str)>;

/// a page of choices, opened from a row
pub struct Pick {
    pub title: String,
    /// value ("#": a group's head), name, sub line
    pub opts: Vec<[&'static str; 3]>,
    pub cur: String,
    pub set: Chosen,
    pub from: String,
}

/// an administrator's password is asked for
pub struct Auth { pub why: String, pub busy: bool, pub err: &'static str, back: String, then: Rc<dyn Fn(&mut Ui)> }

/// the page's room, in design px
#[derive(Clone, Copy, Debug, Default)]
pub struct View { pub cw: f64, pub avail: f64, pub narrow: bool, /** a window too low for much */ pub low: bool }

/// as a page's page number: the one with the chosen row
pub const FOCUS: usize = usize::MAX;

pub struct Ui {
    /// how the page was laid out, where it is asked for (`--markers`)
    pub marks: Option<serde_json::Value>,
    pub be: Backend,
    pub theme: String,
    /// the display whose size is shown; "": the one Settings is on
    pub ui_disp: String,
    /// a size was changed: a word about open apps
    pub size_note: bool,
    /// the display that is measured, its number while it is typed, and was that no number?
    pub screen: String,
    pub ppm: Option<String>,
    pub ppm_err: bool,
    pub tryout: crate::pen::TryOut,
    pub view: View,
    /// "power", or a section of it: "power#1"
    pub page: String,
    pub net: String,
    pub info: NetInfo,
    /// the Bluetooth device shown, and the one that is being paired
    pub dev: String,
    pub pairing: Option<String>,
    pub acc: crate::accounts::Accounts,
    pub region: String,
    pub app: String,
    /// (app, setting) whose own control is shown though it has the default
    pub own: HashSet<(String, &'static str)>,
    pub pk: crate::pages::packages::State,
    /// what was copied last
    pub copied: String,
    /// on its way to the clipboard
    pub copy: Option<String>,
    pub pw: String,
    pub user: String,
    pub fld: Fld,
    pub show_pw: bool,
    pub asked: bool,
    pub eap: bool,
    pub uuid: Option<String>,
    pub sheet: Option<Sheet>,
    pub pick: Option<Pick>,
    pub auth: Option<Auth>,
    /// page -> its page number
    pub pp: HashMap<String, usize>,
    /// the tabs' page, when they need a More tab
    pub tp: Option<usize>,
    /// the control the Tab key is on
    pub kfocus: Option<usize>,
    osk: bool,
    /// come forward, with this token of the one who asks
    pub raise: Option<String>,
}

const TABS: &[(&str, &str, &str)] = &[
    ("eink", "contrast", m!("E-ink")), ("apps", "apps", m!("Apps")), ("power", "battery_5_bar", m!("Power")), ("appearance", "palette", m!("Appearance")),
    ("pen", "draw", m!("Pen")), ("wifi", "wifi", m!("Wi-Fi")), ("sound", "volume_up", m!("Sound")), ("light", "light_mode", m!("Light")),
    ("bt", "bluetooth", "Bluetooth"), ("accounts", "calendar_month", m!("Accounts")), ("keyboard", "keyboard", m!("Keyboard")),
    ("gestures", "swipe", m!("Gestures")), ("time", "schedule", m!("Date & time")), ("language", "translate", m!("Language")), ("storage", "hard_drive", m!("Storage")), ("about", "info", m!("About")),
];

/// the tabs of what this device has
pub fn tabs() -> &'static [(&'static str, &'static str, &'static str)] {
    static HERE: std::sync::OnceLock<Vec<(&str, &str, &str)>> = std::sync::OnceLock::new();
    HERE.get_or_init(|| TABS.iter().copied().filter(|t| crate::device::device().has(t.0)).collect())
}

fn topic(page: &str) -> &str { page.split('#').next().unwrap_or(page) }

/// which of the voice's drawings a page gets: neighbours differ, a page keeps its own
pub fn ornament(page: &str) -> u32 {
    let page = topic(page);
    tabs().iter().position(|t| t.0 == page).map_or_else(|| page.chars().map(|c| c as u32).sum(), |i| i as u32)
}

impl Ui {
    pub fn new(be: Backend, theme: &str) -> Ui {
        Ui {
            marks: None, acc: crate::accounts::Accounts::new(be.demo), be, theme: theme.into(), ui_disp: String::new(), size_note: false, screen: String::new(), ppm: None, ppm_err: false, tryout: Default::default(), view: View::default(), page: String::new(), net: String::new(), info: NetInfo::default(), dev: String::new(), pairing: None,
            region: String::new(), app: String::new(), own: HashSet::new(), pk: Default::default(), copied: String::new(), copy: None, pw: String::new(), user: String::new(), fld: Fld::Pw, show_pw: false, asked: false, eap: false, uuid: None,
            sheet: None, pick: None, auth: None, pp: HashMap::new(), tp: None, kfocus: None, osk: false, raise: None,
        }
    }

    // ---- from page to page ----

    /// where Back goes
    pub fn parent(&self, page: &str) -> Option<String> {
        if page.contains('#') {
            return Some(topic(page).into());
        }
        match page {
            "pick" => self.pick.as_ref().map(|p| p.from.clone()),
            "admin-auth" => self.auth.as_ref().map(|a| topic(&a.back).into()),
            _ => crate::pages::packages::parent(self, page).or(crate::pages::parent(page)).map(String::from),
        }
    }

    /// the tab a page is under
    pub fn top_of(&self, page: &str) -> String {
        let mut p = page.to_string();
        while let Some(up) = self.parent(&p) {
            p = up;
        }
        p
    }

    pub fn go(&mut self, page: &str) {
        self.acc_leaving(page);
        if !matches!(page, "developer-add" | "admin-auth") {
            self.be.dev_wait_over();
        }
        if self.top_of(page) != self.top_of(&self.page) {
            self.tp = None;
        }
        if topic(page) != topic(&self.page) {
            self.size_note = false;
            if page == "appearance" {
                self.ui_disp.clear();
            }
        }
        (self.ppm, self.ppm_err) = (None, false);
        self.page = page.into();
        (self.sheet, self.kfocus) = (None, None);
        self.pk.kb &= page == "packages";
        match page {
            "wifi-new" => {
                self.pw.clear();
                self.user.clear();
                self.fld = if self.eap { Fld::User } else { Fld::Pw };
            }
            "time-city" => {
                self.pp.insert(page.into(), FOCUS);
            }
            _ => {}
        }
        self.be.refresh(topic(page));
        if page == "developer-add" {
            self.be.dev_wait();
        }
        self.sync_osk();
    }

    /// the header's Refresh: the page's values again, and one full refresh of the panel
    pub fn refresh(&mut self) {
        self.be.refresh(topic(&self.page));
        if crate::accounts::is(topic(&self.page)) {
            self.acc_load();
        }
        self.be.refresh_screen();
    }

    pub fn set_pp(&mut self, page: &str, n: usize) { self.pp.insert(page.into(), n); }

    pub fn picked(&mut self, v: &str) {
        if let Some(p) = self.pick.take() {
            (p.set)(self, v);
            self.go(&p.from);
        }
    }

    pub fn put(&mut self, text: &str) { (self.copied, self.copy) = (text.into(), Some(text.into())) }

    pub fn close_sheet(&mut self) {
        if let Some(f) = self.sheet.take().and_then(|s| s.on_cancel) {
            f(self);
        }
        self.sync_osk();
    }

    pub fn error(&mut self, title: String, body: String) {
        self.sheet = Some(Sheet { cancel: tr!("OK"), ..Sheet::new(title, body) });
        self.sync_osk();
    }

    /// a sheet, the keyboard, then a step back
    pub fn escape(&mut self) {
        if self.sheet.is_some() {
            self.close_sheet();
        } else if crate::accounts::is(topic(&self.page)) && self.page != "accounts" {
            self.acc_escape();
        } else if std::mem::take(&mut self.pk.kb) {
            self.sync_osk();
        } else if self.ppm.take().is_some() {
            self.ppm_err = false;
            self.sync_osk();
        } else if let Some(p) = self.parent(&self.page) {
            self.go(&p);
        }
    }

    /// what has arrived from the threads; `wait`: until all are done. Did anything?
    pub fn news(&mut self, wait: bool) -> bool {
        let mut any = false;
        while let Some(f) = self.be.news(wait) {
            f(self);
            any = true;
        }
        any
    }

    // ---- the keys of a text field ----

    /// a drawn text field takes the keys
    pub fn typing(&self) -> bool { self.sheet.is_none() && (matches!(self.page.as_str(), "wifi-new" | "admin-auth") || self.pk.kb || self.ppm.is_some() || self.acc_typing()) }

    pub fn sync_osk(&mut self) {
        let want = self.typing();
        if want != self.osk {
            self.osk = want;
            self.be.osk(want);
        }
    }

    pub fn close(&mut self) {
        self.be.dev_wait_over();
        if std::mem::take(&mut self.osk) {
            self.be.osk(false);
        }
    }

    fn field(&mut self) -> &mut String {
        if self.pk.kb { &mut self.pk.q } else if self.eap && self.fld == Fld::User { &mut self.user } else { &mut self.pw }
    }

    pub fn typed(&mut self, s: &str) {
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        if self.acc_typing() {
            return self.acc_insert(&s);
        }
        if let Some(p) = &mut self.ppm {
            // digits and one separator
            for c in s.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',')) {
                if p.len() < 7 && (c.is_ascii_digit() || !p.contains(['.', ','])) {
                    p.push(c);
                    self.ppm_err = false;
                }
            }
            return;
        }
        self.field().push_str(&s);
    }

    pub fn backspace(&mut self) {
        if self.acc_typing() {
            return self.acc_delete(1);
        }
        self.ppm_err = false;
        match &mut self.ppm { Some(p) => p.pop(), None => self.field().pop() };
    }

    pub fn enter(&mut self) {
        if self.acc_typing() {
            self.acc_enter();
        } else if self.ppm.is_some() {
            self.keep_ppm();
        } else if self.pk.kb {
            self.pkg_search();
        } else if self.page == "admin-auth" {
            self.auth_submit();
        } else if self.eap && self.fld == Fld::User {
            self.fld = Fld::Pw;
        } else if self.secret_ok() {
            self.login();
        }
    }

    // ---- an administrator's password ----

    /// asks for it, then runs `then` where it was asked from
    pub fn ask_admin(&mut self, why: &str, then: impl Fn(&mut Ui) + 'static) {
        let back = if self.page == "admin-auth" { self.auth.take().map(|a| a.back) } else { Some(self.page.clone()) };
        self.auth = Some(Auth { why: why.into(), busy: false, err: "", back: back.unwrap_or("apps".into()), then: Rc::new(then) });
        (self.eap, self.fld, self.show_pw) = (false, Fld::Pw, false);
        self.pw.clear();
        self.go("admin-auth");
    }

    pub fn auth_submit(&mut self) {
        let Some(a) = self.auth.as_mut().filter(|a| !a.busy && !self.pw.is_empty()) else { return };
        (a.busy, a.err) = (true, "");
        let pw = std::mem::take(&mut self.pw);
        self.be.admin_auth(pw, |ui, good| {
            // (asked for again since: that one has not been answered)
            let Some(a) = ui.auth.as_mut().filter(|a| a.busy) else { return };
            a.busy = false;
            a.err = match good {
                Some(true) => {
                    let Some(a) = ui.auth.take() else { return };
                    ui.show_pw = false;
                    if ui.page == "admin-auth" {
                        ui.go(&a.back);
                    }
                    return (a.then)(ui);
                }
                Some(false) => tr!("That isn’t an administrator’s password."),
                None => tr!("The password couldn’t be checked. Try again, or restart the device."),
            };
        });
    }

    // ---- Wi-Fi ----

    pub fn net_obj(&self) -> Option<&Net> { self.be.wifi.nets.iter().find(|n| n.ssid == self.net) }

    pub fn open_net(&mut self, ssid: &str) {
        let Some(n) = self.be.wifi.nets.iter().find(|n| n.ssid == ssid).cloned() else { return };
        (self.asked, self.eap, self.uuid) = (false, false, None);
        if self.be.wifi.conn.as_deref() == Some(ssid) || n.known {
            self.info = self.be.net_info(ssid);
            self.net = ssid.into();
            self.go("wifi-net");
        } else if n.lock {
            self.net = ssid.into();
            self.go("wifi-new");
        } else {
            self.connect(ssid, Login::default());
        }
    }

    /// a notice was tapped: NetworkManager needs this network's secret
    pub fn ask(&mut self, ssid: &str, eap: bool, uuid: Option<String>) {
        (self.asked, self.eap, self.uuid, self.net) = (true, eap, uuid, ssid.into());
        self.go("wifi-new");
    }

    pub fn secret_ok(&self) -> bool {
        if self.eap { !self.user.is_empty() && !self.pw.is_empty() } else { self.pw.chars().count() >= 8 }
    }

    pub fn connect(&mut self, ssid: &str, mut l: Login) {
        if self.asked {
            l.uuid = self.uuid.take();
        }
        self.be.connect(ssid, l);
        self.pw.clear();
        self.user.clear();
        self.go("wifi");
    }

    pub fn login(&mut self) {
        let l = Login { pw: Some(self.pw.clone()), user: self.eap.then(|| self.user.clone()), uuid: None };
        self.connect(&self.net.clone(), l);
    }

    pub fn set_net_auto(&mut self, on: bool) {
        self.info.auto = on;
        self.be.set_autoconnect(&self.net, on);
    }

    pub fn sheet_forget_net(&mut self) {
        let ssid = self.net.clone();
        self.sheet = Some(Sheet::new(tr!("Forget {name}?", name = ssid), tr!("The saved password is removed. You will need it again to reconnect.")).ok(tr!("Forget"), move |ui| {
            ui.be.forget(&ssid);
            ui.go("wifi");
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui(page: &str) -> Ui {
        let mut u = Ui::new(Backend::new(true), "white");
        u.go(page);
        u
    }

    #[test]
    fn a_new_network_asks_for_its_password() {
        let mut u = ui("wifi");
        u.open_net("FRITZ!Box 7590 KL");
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
        let mut u = ui("wifi");
        u.open_net("Pi-Home");
        assert_eq!(u.page, "wifi-net");
        u.sheet_forget_net();
        u.escape();
        assert!(u.sheet.is_none() && u.page == "wifi-net");
        u.sheet_forget_net();
        let ok = u.sheet.as_ref().and_then(|s| s.ok.clone()).unwrap().1;
        ok(&mut u);
        assert_eq!((u.page.as_str(), u.be.wifi.conn.as_deref()), ("wifi", None));
    }

    #[test]
    fn an_enterprise_login_needs_both() {
        let mut u = ui("wifi");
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

    #[test]
    fn the_administrator_is_asked_once_and_back() {
        let mut u = ui("power#1");
        u.ask_admin("To change this setting", |ui| ui.region = "done".into());
        assert_eq!((u.page.as_str(), u.top_of("admin-auth")), ("admin-auth", "power".into()));
        u.typed("wrong");
        u.enter();
        assert!(u.pw.is_empty() && u.news(true));
        assert!(!u.auth.as_ref().unwrap().err.is_empty());
        u.typed("glassine");
        u.enter();
        u.news(true);
        assert_eq!((u.page.as_str(), u.region.as_str(), u.auth.is_none()), ("power#1", "done", true));
    }
}
