// SPDX-License-Identifier: GPL-2.0-or-later
//! Accounts: calendars and contacts (spec 014), a client of GlassineOS/pim's account service on the
//! session bus. Settings makes no network request of its own: it shows what the service says and
//! passes on what the person types. The service answers changes only to this program itself, and a
//! flow only to the connection that began it.
mod demo;
mod entry;
mod preset;

use crate::backend::{Backend, Post};
use crate::bus;
use crate::ui::Ui;
pub use demo::Demo;
pub use entry::{ago_when, item_text};
use gio::glib;
use gio::prelude::*;
use glassine_window::{Compose, Field, Purpose};
pub use preset::preset;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant};

const BUS: &str = "org.glassine.Pim1";
const PATH: &str = "/org/glassine/Pim1";
const PORTAL: &str = "org.freedesktop.portal.Desktop";
pub const MISSING: &str = "The calendar and contacts service isn’t running, so accounts can’t be shown or changed here.";
/// the pages of adding one: leaving them by any other way ends the flow
const ADD: [&str; 11] = ["acc-kind", "acc-address", "acc-finding", "acc-host", "acc-cert", "acc-browser", "acc-password", "acc-choose", "acc-leaves", "acc-adding", "acc-failed"];
/// an account's own pages
const OF_ONE: [&str; 5] = ["account", "acc-ask", "acc-versions", "acc-refused", "acc-waiting"];
/// kind, as many
const KINDS: [(&str, &str); 4] = [("event", "events"), ("todo", "to-dos"), ("journal", "notes"), ("contact", "contacts")];
/// a status line during a first sync: at most this often
const EVERY: Duration = Duration::from_secs(5);

pub fn is(page: &str) -> bool { page == "accounts" || page == "acc-import" || ADD.contains(&page) || OF_ONE.contains(&page) }

// ---- what the service says ----

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    pub state: String,
    pub words: String,
    /// what the person can do about it
    pub action: String,
    pub waiting: i64,
    pub refused: i64,
    pub conflicts: i64,
    pub last_sync: i64,
    pub progress_done: i64,
    pub progress_total: i64,
    pub notes: Vec<String>,
}

fn yes() -> bool { true }

/// a calendar or address book on the server
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Remote {
    pub remote: String,
    #[serde(rename = "type")]
    pub typ: String,
    pub name: String,
    pub kinds: Vec<String>,
    pub read_only: bool,
    pub linked: bool,
    #[serde(default = "yes")]
    pub on: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub host: String,
    pub user: String,
    pub paused: bool,
    pub collections: Vec<String>,
    pub remote_collections: Vec<Remote>,
    pub status: Status,
}

/// a calendar or address book on this device
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Coll {
    pub href: String,
    #[serde(rename = "type")]
    pub typ: String,
    pub name: String,
    pub kinds: Vec<String>,
    pub read_only: bool,
    pub account: String,
    pub on_this_device: bool,
    pub count: i64,
}

/// where adding an account is
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Flow {
    pub state: String,
    pub words: String,
    pub address: String,
    pub user: String,
    pub can_back: bool,
    pub host: String,
    pub fingerprint: String,
    pub login_url: String,
    pub collections: Vec<Remote>,
    pub defaults: BTreeMap<String, String>,
    pub copy_count: i64,
    pub account: String,
    /// (the sample's: not told yet)
    #[serde(skip)]
    news: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Version { pub id: String, pub side: String, pub saved: i64, pub title: String, pub text: String }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Refused { pub title: String, pub words: String, pub reason: String, pub collection_name: String }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Waiting { pub collection: String, pub time: i64 }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Info { pub kinds: Vec<String>, pub count: i64 }

/// a failed call in plain words
#[derive(Clone, Debug, PartialEq)]
pub struct Fault { pub kind: &'static str, pub words: String }

fn lacks(method: &str) -> Fault { Fault { kind: "method", words: format!("The calendar and contacts service on this system can’t do this (it has no {method}).") } }

fn fault(e: glib::Error, method: &str) -> Fault {
    let name = gio::DBusError::remote_error(&e).map(String::from).unwrap_or_default();
    let said = bus::msg(e.clone());
    let say = |kind, words: &str| Fault { kind, words: words.into() };
    match name.strip_prefix("org.freedesktop.DBus.Error.").unwrap_or("") {
        "ServiceUnknown" | "NameHasNoOwner" => return say("missing", MISSING),
        s if s.starts_with("Spawn") => return say("missing", MISSING),
        "UnknownMethod" | "UnknownInterface" | "UnknownObject" | "UnknownProperty" => return lacks(method),
        "NoReply" | "Timeout" => return say("timeout", "The calendar and contacts service didn’t answer."),
        _ => {}
    }
    match e.kind::<gio::IOErrorEnum>() {
        Some(gio::IOErrorEnum::TimedOut) => return say("timeout", "The calendar and contacts service didn’t answer."),
        Some(gio::IOErrorEnum::Closed | gio::IOErrorEnum::NotConnected) => return say("missing", MISSING),
        _ => {}
    }
    if name.ends_with(".NotAllowed") {
        return say("refused", if said.is_empty() { "The calendar and contacts service only answers Settings itself." } else { &said });
    }
    say("failed", if said.is_empty() { "That didn’t work." } else { &said })
}

// ---- what the pages keep ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum F { Addr, User, Pw, Name }

/// where an error belongs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At { Addr, Pw, Exists }

/// a list the service is asked for
pub type Asked<T> = Option<Result<Vec<T>, Fault>>;

#[derive(Clone, Debug)]
pub enum What { Remove { waiting: i64 }, Off { remote: String, count: Option<i64> } }

/// remove an account, or stop syncing a collection?
#[derive(Clone, Debug)]
pub struct Ask { pub aid: String, pub name: String, pub what: What }

#[derive(Clone, Debug, Default)]
pub struct Import { pub path: String, pub info: Option<Result<Info, Fault>>, pub to: Option<String>, pub busy: bool, pub result: Option<Result<(i64, i64), Fault>> }

/// what an ask says: lines and the quiet ones, a warning and what follows from it
pub struct Question { pub title: String, pub lines: Vec<(String, bool)>, pub warn: Option<(String, &'static str)> }

#[derive(Default)]
pub struct Accounts {
    pub demo: Option<Demo>,
    started: bool,
    /// the service isn't there
    pub down: Option<Fault>,
    pub loaded: bool,
    pub list: Vec<Account>,
    pub colls: Vec<Coll>,
    /// said once on the accounts page
    pub note: Option<String>,
    /// a call that failed, on the page it was made from
    pub msg: Option<String>,
    // adding
    pub other: bool,
    pub addr: String,
    pub user: String,
    pub pw: String,
    pub show_pw: bool,
    pub focus: Option<F>,
    /// the input method's pending text
    pub preedit: String,
    pub flow: Option<String>,
    pub fs: Flow,
    /// the password was passed on in this flow
    pub submitted: bool,
    pub reconnect: Option<String>,
    from: &'static str,
    pub err: Option<(At, String)>,
    pub exists: String,
    pub on: HashSet<String>,
    defs: BTreeMap<String, String>,
    pub copy: bool,
    pub link: bool,
    // one account
    pub sel: String,
    pub name: Option<String>,
    pub ask: Option<Ask>,
    pub versions: Asked<Version>,
    pub refused: Asked<Refused>,
    pub waiting: Asked<Waiting>,
    pub imp: Import,
    pub chooser: bool,
    /// account -> when its status was put in place last, and a newer one that waits
    shown: HashMap<String, (Instant, Option<Status>)>,
}

/// whom a call is for
#[derive(Clone, Debug)]
pub enum To { Accounts, Store, Flow(String) }

/// what the person typed -> the host the pages name
pub fn host_of(addr: &str) -> String {
    let a = addr.trim();
    let low = a.to_ascii_lowercase();
    let cut = ["https://", "http://"].iter().find(|p| low.starts_with(*p)).map_or(0, |p| p.len());
    let a = a[cut..].split('/').next().unwrap_or("");
    a.rsplit('@').next().unwrap_or(a).into()
}

/// "a, b and c"
pub fn join(l: &[&str]) -> String {
    match l { [] => String::new(), [one] => one.to_string(), [first @ .., last] => format!("{} and {last}", first.join(", ")) }
}

pub fn kinds_words(kinds: &[String]) -> String { join(&KINDS.iter().filter(|k| kinds.iter().any(|x| x == k.0)).map(|k| k.1).collect::<Vec<_>>()) }

/// The service's answer. It gives some times with a fraction (Python's), the pages count in whole numbers.
fn from<T: DeserializeOwned>(mut v: Value) -> Result<T, Fault> {
    fn whole(v: &mut Value) {
        match v {
            Value::Number(n) if n.is_f64() => *v = (n.as_f64().unwrap_or(0.0).floor() as i64).into(),
            Value::Array(l) => l.iter_mut().for_each(whole),
            Value::Object(o) => o.values_mut().for_each(whole),
            _ => {}
        }
    }
    whole(&mut v);
    serde_json::from_value(v).map_err(|e| Fault { kind: "failed", words: format!("The calendar and contacts service gave an answer Settings can’t read ({e}).") })
}

/// a program that opens web pages
fn browser() -> bool { gio::AppInfo::default_for_uri_scheme("https").is_some() }

impl Accounts {
    pub fn new(demo: bool) -> Accounts { Accounts { demo: demo.then(Demo::new), from: "accounts", ..Accounts::default() } }

    pub fn get(&self, id: &str) -> Option<&Account> { self.list.iter().find(|a| a.id == id) }
    pub fn one(&self) -> Option<&Account> { self.get(&self.sel) }
    pub fn coll(&self, href: &str) -> Option<&Coll> { self.colls.iter().find(|c| c.href == href) }
    pub fn has_browser(&self) -> bool { self.demo.as_ref().map_or_else(browser, |d| d.browser) }

    /// a collection as the pages name it
    pub fn coll_name(&self, href: &str) -> String {
        match self.coll(href) {
            Some(c) if !c.on_this_device => c.name.clone(),
            None if !matches!(href, "" | "/me/calendar/" | "/me/contacts/") => href.into(),
            _ => "On this device".into(),
        }
    }

    pub fn value(&self, f: F) -> &str { match f { F::Addr => &self.addr, F::User => &self.user, F::Pw => &self.pw, F::Name => self.name.as_deref().unwrap_or("") } }

    /// can the address or password page go on?
    pub fn can_go(&self, page: &str) -> bool {
        let login = !self.user.trim().is_empty() && !self.pw.is_empty();
        if self.err.as_ref().is_some_and(|e| e.0 == At::Exists) {
            false
        } else if self.reconnect.is_some() || page == "acc-password" {
            login
        } else {
            !self.addr.trim().is_empty() && (!self.other || login)
        }
    }

    /// The collection here that a linked remote one syncs with: the account's one of its type and name
    /// (the service gives no link between the two).
    fn local_of(&self, a: &Account, r: &Remote) -> Option<&Coll> {
        let mut same = a.collections.iter().filter_map(|h| self.coll(h)).filter(|c| c.typ == r.typ && c.name == r.name);
        same.next().filter(|_| same.next().is_none())
    }

    pub fn question(&self) -> Option<Question> {
        let q = self.ask.as_ref()?;
        let a = self.get(&q.aid);
        let host = a.map_or("the server", |a| &a.host);
        let plural = |n: i64, one: &'static str, more: &'static str| if n == 1 { one } else { more };
        Some(match &q.what {
            What::Off { remote, count } => {
                let held = match count { Some(n) => format!("{} holds {n} {}.", q.name, plural(*n, "entry", "entries")), None => format!("{} may hold entries.", q.name) };
                let book = a.and_then(|a| a.remote_collections.iter().find(|r| r.remote == *remote)).is_some_and(|r| r.typ != "calendar");
                Question {
                    title: format!("Stop syncing {}?", q.name),
                    lines: vec![(format!("{held} Keep a copy, and they stay on this device as {} of their own.", if book { "an address book" } else { "a calendar" }), false),
                        (format!("{} on {host} is not changed.", q.name), true)],
                    warn: None,
                }
            }
            What::Remove { waiting: w } => Question {
                title: "Remove this account?".into(),
                lines: vec![("Its calendars and address books stop syncing. Keep a copy, and their entries stay on this device.".into(), false), (format!("Nothing on {host} is changed."), true)],
                warn: (*w > 0).then(|| (format!("{w} {} reached the server yet", plural(*w, "change hasn’t", "changes haven’t")), "They stay only in the copy on this device.")),
            },
        })
    }

    pub fn targets(&self, info: &Info) -> Vec<Coll> {
        self.colls.iter().filter(|c| !c.read_only && !info.kinds.is_empty() && info.kinds.iter().all(|k| c.kinds.contains(k))).cloned().collect()
    }
}

impl Backend {
    /// a call on the session bus, whose answer comes on the bus thread, in the order of the calls
    fn pim(&mut self, to: To, method: &'static str, args: Value, then: impl FnOnce(&mut Ui, Result<Value, Fault>) + Send + 'static) {
        self.later(move |post| bus::on_loop(move || {
            let (path, face) = match to { To::Accounts => (PATH.into(), "Accounts"), To::Store => (PATH.into(), "Store"), To::Flow(p) => (p, "Flow") };
            let conn = match bus::session() {
                Ok(c) => c,
                Err(_) => return post.end(move |ui| then(ui, Err(Fault { kind: "missing", words: MISSING.into() }))),
            };
            conn.call(Some(BUS), &path, &format!("{BUS}.{face}"), method, bus::args(&args).as_ref(), None, gio::DBusCallFlags::NONE, 120_000, gio::Cancellable::NONE, move |r| {
                let r = r.map_err(|e| fault(e, method)).map(|v| match bus::json(&v) {
                    Value::Array(mut l) if l.len() < 2 => l.pop().unwrap_or(Value::Null),
                    v => v,
                });
                post.end(move |ui| then(ui, r));
            });
        }));
    }
}

/// the service's signals, and it coming and going, for as long as the program runs
fn listen(post: Post) {
    thread_local!(static KEPT: std::cell::RefCell<Vec<gio::SignalSubscription>> = const { std::cell::RefCell::new(vec![]) });
    bus::on_loop(move || {
        let Ok(conn) = bus::session() else { return };
        for (face, name) in [("Accounts", "AccountsChanged"), ("Accounts", "StatusChanged"), ("Store", "CollectionsChanged"), ("Flow", "StateChanged")] {
            let post = post.clone();
            let s = conn.subscribe_to_signal(Some(BUS), Some(&format!("{BUS}.{face}")), Some(name), None, None, gio::DBusSignalFlags::NONE, move |s| {
                let mut v = bus::json(s.parameters);
                if let (Some(l), "StateChanged") = (v.as_array_mut(), name) {
                    l.insert(0, s.object_path.into());
                }
                post.send(move |ui| ui.pim_signal(name, v));
            });
            KEPT.with_borrow_mut(|k| k.push(s));
        }
        let (up, down) = (post.clone(), post);
        gio::bus_watch_name_on_connection(&conn, BUS, gio::BusNameWatcherFlags::NONE,
            move |_, _, _| up.send(|ui| ui.pim_signal("appeared", Value::Null)), move |_, _| down.send(|ui| ui.pim_signal("vanished", Value::Null)));
    });
}

/// is there a file chooser?
fn has_chooser() -> bool {
    let names = |m: &str| -> Vec<Value> {
        let r = bus::session().and_then(|c| c.call_sync(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", "org.freedesktop.DBus", m, None, None, gio::DBusCallFlags::NONE, 2000, gio::Cancellable::NONE));
        r.ok().and_then(|v| bus::json(&v)[0].as_array().cloned()).unwrap_or_default()
    };
    ["ListActivatableNames", "ListNames"].iter().any(|m| names(m).iter().any(|n| n == PORTAL))
}

/// the system's file chooser for iCalendar and vCard files
fn choose_file(post: Post, then: impl Fn(&mut Ui, String) + Send + Sync + 'static) {
    use glib::Variant;
    bus::on_loop(move || {
        let Ok(conn) = bus::session() else { return };
        let me = conn.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
        let token = format!("glassine{}", std::process::id());
        let types: Vec<(u32, &str)> = ["*.ics", "*.ICS", "*.ical", "*.vcf", "*.VCF", "*.vcard"].map(|p| (0, p)).into_iter()
            .chain(["text/calendar", "text/vcard", "text/x-vcard", "text/directory"].map(|m| (1, m))).collect();
        let opts = glib::VariantDict::new(None);
        opts.insert("handle_token", &token);
        opts.insert("accept_label", "Choose");
        opts.insert("filters", vec![("Calendar and contacts files", types)]);
        thread_local!(static ANSWER: std::cell::RefCell<Option<gio::SignalSubscription>> = const { std::cell::RefCell::new(None) });
        let (then, path) = (std::sync::Arc::new(then), format!("/org/freedesktop/portal/desktop/request/{me}/{token}"));
        let s = conn.subscribe_to_signal(Some(PORTAL), Some("org.freedesktop.portal.Request"), Some("Response"), Some(&path), None, gio::DBusSignalFlags::NONE, move |s| {
            let v = bus::json(s.parameters);
            if let (Some(0), Some(uri)) = (v[0].as_i64(), v[1]["uris"][0].as_str()) {
                if let Some(p) = gio::File::for_uri(uri).path() {
                    let then = then.clone();
                    post.send(move |ui| then(ui, p.to_string_lossy().into_owned()));
                }
            }
        });
        ANSWER.set(Some(s));
        let args = Variant::tuple_from_iter(["".to_variant(), "Import a file".to_variant(), opts.end()]);
        conn.call(Some(PORTAL), "/org/freedesktop/portal/desktop", "org.freedesktop.portal.FileChooser", "OpenFile", Some(&args), None, gio::DBusCallFlags::NONE, -1, gio::Cancellable::NONE, |_| {});
    });
}

impl Ui {
    // ---- the service ----

    fn pim(&mut self, to: To, method: &'static str, args: Value, then: impl FnOnce(&mut Ui, Result<Value, Fault>) + Send + 'static) {
        let Some(d) = self.acc.demo.as_mut() else { return self.be.pim(to, method, args, then) };
        let waited = d.waits();
        let r = if let To::Flow(p) = &to { d.call_flow(p, method, &args) } else { d.call(method, &args) };
        self.demo_told(waited);
        then(self, r);
    }

    /// the sample's signals, and its next step a moment later
    fn demo_told(&mut self, waited: bool) {
        let Some(d) = &mut self.acc.demo else { return };
        let (out, soon) = (std::mem::take(&mut d.out), d.auto && !waited && d.waits());
        for (n, v) in out {
            self.pim_signal(n, v);
        }
        if soon {
            self.be.bg(|post| {
                std::thread::sleep(Duration::from_millis(700));
                post.send(|ui| ui.demo_step(Demo::advance));
            });
        }
    }

    pub fn demo_step(&mut self, f: impl FnOnce(&mut Demo)) {
        if let Some(d) = &mut self.acc.demo {
            f(d);
        }
        self.demo_told(false);
    }

    /// a change: its words on the page when it fails
    fn pim_do(&mut self, to: To, method: &'static str, args: Value, then: impl FnOnce(&mut Ui, Value) + Send + 'static) {
        self.pim(to, method, args, |ui, r| match r {
            Ok(v) => {
                ui.acc.msg = None;
                then(ui, v);
            }
            Err(e) => {
                ui.acc.msg = Some(e.words.clone());
                if e.kind == "missing" {
                    ui.acc.down = Some(e);
                }
            }
        });
    }
    /// a step of the flow
    pub fn flow_do(&mut self, method: &'static str, args: Value) {
        if let Some(p) = self.acc.flow.clone() {
            self.pim_do(To::Flow(p), method, args, |_, _| {});
        }
    }

    pub fn acc_ensure(&mut self) {
        if std::mem::replace(&mut self.acc.started, true) {
            return;
        }
        if self.acc.demo.is_some() {
            self.acc.chooser = true;
        } else {
            self.be.bg(|post| {
                listen(post.clone());
                let c = has_chooser();
                post.send(move |ui| ui.acc.chooser = c);
            });
        }
        self.acc_load();
    }

    pub fn acc_load(&mut self) {
        self.load_accounts();
        self.load_colls();
    }

    fn load_accounts(&mut self) {
        self.pim(To::Accounts, "ListAccounts", json!([]), Ui::accounts_in);
    }

    fn accounts_in(&mut self, r: Result<Value, Fault>) {
        let l: Vec<Account> = match r.and_then(from) {
            Ok(l) => l,
            // (without any list the page can only say why, and offer to try again)
            Err(e) if !self.acc.loaded || matches!(e.kind, "missing" | "method" | "timeout" | "refused") => return (self.acc.down, self.acc.msg) = (Some(e), None),
            Err(e) => return self.acc.msg = Some(e.words),
        };
        (self.acc.down, self.acc.loaded, self.acc.list) = (None, true, l);
        if OF_ONE.contains(&self.topic()) && !self.acc.sel.is_empty() && self.acc.one().is_none() {
            self.acc.note = Some("That account was removed.".into());
            self.acc.sel.clear();
            self.go("accounts");
        }
    }

    fn load_colls(&mut self) {
        self.pim(To::Store, "ListCollections", json!([]), |ui, r| if let Ok(l) = r.and_then(from) { ui.acc.colls = l });
    }

    pub fn pim_signal(&mut self, name: &str, v: Value) {
        match name {
            "AccountsChanged" => self.load_accounts(),
            "StatusChanged" => {
                let id = v[0].as_str().unwrap_or("").to_string();
                match from::<Status>(v[1].clone()) {
                    Ok(s) if self.acc.get(&id).is_some() => self.status(id, s),
                    _ => self.load_accounts(),
                }
            }
            "CollectionsChanged" => {
                self.load_colls();
                if !self.acc.sel.is_empty() {
                    self.load_accounts();
                }
            }
            "StateChanged" if self.acc.flow.is_some() && self.acc.flow.as_deref() == v[0].as_str() => {
                if let Ok(s) = from(v[1].clone()) {
                    self.flow_state(s);
                }
            }
            "vanished" if self.acc.loaded => self.acc.down = Some(Fault { kind: "missing", words: MISSING.into() }),
            "appeared" if self.acc.down.is_some() => {
                self.acc.down = None;
                self.acc_load();
            }
            _ => {}
        }
    }

    /// A new status of an account. A first sync counts up all the time: its line is put in place
    /// every five seconds at most.
    fn status(&mut self, id: String, s: Status) {
        let now = Instant::now();
        if s.progress_total > 0 {
            if let Some((last, held)) = self.acc.shown.get_mut(&id).filter(|l| now < l.0 + EVERY) {
                let wait = *last + EVERY - now;
                if held.replace(s).is_none() {
                    self.be.bg(move |post| {
                        std::thread::sleep(wait);
                        post.send(move |ui| if let Some(s) = ui.acc.shown.get_mut(&id).and_then(|l| l.1.take()) { ui.status(id, s) });
                    });
                }
                return;
            }
        }
        self.acc.shown.insert(id.clone(), (now, None));
        if let Some(a) = self.acc.list.iter_mut().find(|a| a.id == id) {
            a.status = s;
        }
    }

    // ---- from page to page ----

    fn topic(&self) -> &str { self.page.split('#').next().unwrap_or("") }

    /// `go` is about to show that page
    pub fn acc_leaving(&mut self, page: &str) {
        let new = page.split('#').next().unwrap_or("");
        let cur = self.topic().to_string();
        let a = &mut self.acc;
        if new != cur {
            (a.focus, a.name) = (None, None);
            a.preedit.clear();
            if cur == "accounts" {
                a.note = None;
            }
            if is(&cur) {
                a.msg = None;
            }
        }
        if ADD.contains(&cur.as_str()) && !ADD.contains(&new) {
            self.end_flow(true);
            self.acc.pw.clear();
        }
        if is(new) {
            if self.acc.started && new != cur && matches!(new, "accounts" | "account") {
                self.load_colls();      // the counts again
            }
            self.acc_ensure();
        }
    }

    /// Back, and Escape: a step of the flow, else the page behind
    pub fn acc_back(&mut self) {
        if self.page.contains('#') {
            let p = self.topic().to_string();
            return self.go(&p);
        }
        let p = self.topic().to_string();
        let (back, failed) = (self.acc.fs.can_back, self.acc.fs.state == "failed");
        let first = if self.acc.reconnect.is_some() { self.acc.from } else if p == "acc-address" { "acc-kind" } else { "acc-address" };
        match p.as_str() {
            "acc-choose" | "acc-leaves" | "acc-host" | "acc-cert" | "acc-failed" | "acc-browser" if self.acc.flow.is_some() && (back || failed) => {
                self.acc.msg = None;
                self.flow_do("Back", json!([]));
            }
            "acc-address" | "acc-finding" | "acc-browser" | "acc-password" | "acc-host" | "acc-cert" | "acc-choose" | "acc-leaves" | "acc-failed" => {
                self.end_flow(true);
                self.go(first);
            }
            "acc-adding" => {}
            _ => {
                self.acc.ask = None;
                self.go(crate::pages::parent(&p).unwrap_or("accounts"));
            }
        }
    }

    /// Escape: the keyboard first, then a step back
    pub fn acc_escape(&mut self) {
        if !self.acc_typing() {
            return self.acc_back();
        }
        if self.acc.focus == Some(F::Name) {
            self.acc.name = None;
        }
        self.acc.focus = None;
        self.acc.preedit.clear();
        self.sync_osk();
    }

    // ---- adding ----

    pub fn acc_add(&mut self) {
        let a = &mut self.acc;
        (a.other, a.err, a.reconnect, a.from, a.show_pw, a.link) = (false, None, None, "accounts", false, false);
        [&mut a.addr, &mut a.user, &mut a.pw].into_iter().for_each(String::clear);
        self.go("acc-kind");
    }

    pub fn acc_kind(&mut self, other: bool) {
        let a = &mut self.acc;
        if std::mem::replace(&mut a.other, other) != other {
            [&mut a.addr, &mut a.user, &mut a.pw].into_iter().for_each(String::clear);
        }
        a.err = None;
        self.go("acc-address");
        self.acc_focus(F::Addr);
    }

    /// Continue on the address or the password page
    pub fn acc_proceed(&mut self) {
        if !self.acc.can_go(self.topic()) {
            return;
        }
        self.acc.focus = None;
        self.sync_osk();
        let a = &mut self.acc;
        let again = a.reconnect.is_some();
        let addr = a.addr.trim().to_string();
        a.err = None;
        match a.fs.state.as_str() {
            _ if a.flow.is_none() => {}
            "password" if again || a.fs.address == addr => return self.submit_password(),
            "address" | "failed" if !again => {
                a.submitted = false;
                return self.flow_do("SubmitAddress", json!([addr]));
            }
            "address" => {
                let addr = if a.fs.address.is_empty() { addr } else { a.fs.address.clone() };
                return self.flow_do("SubmitAddress", json!([addr]));
            }
            _ => {}
        }
        self.end_flow(true);
        self.acc.submitted = false;
        let kind = if self.acc.other { "other" } else { "nextcloud" };
        self.pim_do(To::Accounts, "StartFlow", json!([kind]), move |ui, path| {
            ui.open_flow(path);
            ui.flow_do("SubmitAddress", json!([addr]));
        });
    }

    fn submit_password(&mut self) {
        self.acc.submitted = true;
        let login = json!([self.acc.user.trim(), self.acc.pw]);
        self.flow_do("SubmitPassword", login);
    }

    /// Sign in again, or trust the new certificate: the flow from the sign-in on
    pub fn acc_sign_in(&mut self, id: &str, from: &'static str) {
        let Some(x) = self.acc.get(id).cloned() else { return };
        self.end_flow(true);
        let a = &mut self.acc;
        (a.other, a.reconnect, a.from, a.sel) = (x.kind != "nextcloud", Some(id.into()), from, id.into());
        (a.addr, a.user, a.pw) = (x.host, x.user, String::new());
        (a.err, a.show_pw, a.link, a.submitted) = (None, false, false, false);
        self.pim_do(To::Accounts, "Reconnect", json!([id]), Ui::open_flow);
    }

    fn open_flow(&mut self, path: Value) {
        let path = path.as_str().unwrap_or("").to_string();
        (self.acc.flow, self.acc.fs) = (Some(path.clone()), Flow::default());
        self.pim(To::Flow(path.clone()), "GetState", json!([]), move |ui, r| {
            if let (Ok(s), true) = (r.and_then(from), ui.acc.flow.as_ref() == Some(&path)) {
                ui.flow_state(s);
            }
        });
    }

    fn end_flow(&mut self, cancel: bool) {
        if let Some(p) = self.acc.flow.take() {
            self.acc.fs = Flow::default();
            if cancel {
                self.pim(To::Flow(p), "Cancel", json!([]), |_, _| {});
            }
        }
    }

    /// the flow moved on: its page
    fn flow_state(&mut self, s: Flow) {
        let a = &mut self.acc;
        let prev = std::mem::replace(&mut a.fs, s).state;
        let s = a.fs.clone();
        let again = a.reconnect.is_some();
        if !s.address.is_empty() && !again && (s.state != "address" || a.addr.is_empty()) {
            a.addr = s.address.clone();
        }
        if a.user.is_empty() {
            a.user = s.user.clone();
        }
        a.msg = None;
        let typed = if again { "acc-password" } else { "acc-address" };
        let page = match s.state.as_str() {
            "address" => {
                a.err = (!s.words.is_empty()).then(|| (At::Addr, s.words.clone()));
                typed
            }
            "finding" => "acc-finding",
            "confirm-host" => "acc-host",
            "certificate" => "acc-cert",
            "browser" | "timed-out" => {
                if s.state == "browser" {
                    a.link = !a.has_browser();
                }
                "acc-browser"
            }
            "password" => {
                if a.submitted && !s.words.is_empty() {
                    (a.err, a.submitted) = (Some((At::Pw, s.words.clone())), false);
                    a.pw.clear();
                } else if a.other && !again && !a.user.trim().is_empty() && !a.pw.is_empty() && !a.submitted && prev != "password" {
                    // typed with the address already
                    return self.submit_password();
                }
                if a.other { typed } else { "acc-password" }
            }
            "choose" => {
                if prev != "choose" && prev != "leaves" {
                    a.on = s.collections.iter().filter(|c| c.on).map(|c| c.remote.clone()).collect();
                    a.defs = s.defaults.clone();
                }
                "acc-choose"
            }
            "leaves" => {
                a.copy = false;
                "acc-leaves"
            }
            "adding" => "acc-adding",
            "done" => {
                (a.sel, a.err) = (s.account.clone(), None);
                a.pw.clear();
                self.end_flow(false);
                self.load_accounts();
                "account"
            }
            "exists" => {
                (a.err, a.exists) = (Some((At::Exists, "This account is already on this device.".into())), s.account.clone());
                a.pw.clear();
                self.end_flow(false);
                typed
            }
            "cancelled" => {
                let from = a.from;
                self.end_flow(false);
                from
            }
            "failed" => "acc-failed",
            _ => return,
        };
        if page != self.topic() {
            self.go(page);
        }
    }

    /// nobody signed in in time: a new flow with what was typed
    pub fn acc_again(&mut self) {
        self.end_flow(false);
        match self.acc.reconnect.clone() {
            Some(id) => self.acc_sign_in(&id, self.acc.from),
            None => self.acc_proceed(),
        }
    }

    pub fn acc_choose(&mut self) {
        let a = &self.acc;
        let on: Vec<&Remote> = a.fs.collections.iter().filter(|c| a.on.contains(&c.remote)).collect();
        // Where new entries go is the apps' choice: the service gets its own preselection back, the
        // first chosen collection that takes each kind.
        let mut defs = BTreeMap::new();
        for (k, _) in KINDS {
            let its = a.defs.get(k).filter(|r| on.iter().any(|c| c.remote == **r));
            if let Some(r) = its.or_else(|| on.iter().find(|c| !c.read_only && c.kinds.iter().any(|x| x == k)).map(|c| &c.remote)) {
                defs.insert(k, r.clone());
            }
        }
        let args = json!([on.iter().map(|c| &c.remote).collect::<Vec<_>>(), defs]);
        self.flow_do("Choose", args);
    }

    pub fn acc_confirm(&mut self) { self.flow_do("Confirm", json!([self.acc.copy])) }

    /// Cancel while adding: nothing is added
    pub fn acc_cancel(&mut self) {
        self.end_flow(true);
        self.acc.err = None;
        self.go(self.acc.from);
    }

    // ---- typing ----

    pub fn acc_fields(&self) -> &'static [F] {
        match self.topic() {
            "account" => &[F::Name],
            "acc-password" => &[F::User, F::Pw],
            "acc-address" if self.acc.other => &[F::Addr, F::User, F::Pw],
            "acc-address" => &[F::Addr],
            _ => &[],
        }
    }

    pub fn acc_typing(&self) -> bool { self.acc.focus.is_some_and(|f| self.acc_fields().contains(&f)) }

    pub fn acc_focus(&mut self, f: F) {
        self.acc.focus = Some(f);
        self.acc.preedit.clear();
        if f == F::Name && self.acc.name.is_none() {
            self.acc.name = Some(self.acc.one().map(|a| a.name.clone()).unwrap_or_default());
        }
        self.sync_osk();
    }

    /// the field that takes the keys, about to change
    fn acc_field(&mut self) -> Option<&mut String> {
        let f = self.acc.focus.filter(|_| self.acc_typing())?;
        let a = &mut self.acc;
        a.err.take_if(|e| match f { F::Addr => e.0 != At::Pw, F::User | F::Pw => e.0 == At::Pw, F::Name => false });
        Some(match f { F::Addr => &mut a.addr, F::User => &mut a.user, F::Pw => &mut a.pw, F::Name => a.name.get_or_insert_default() })
    }

    pub fn acc_insert(&mut self, s: &str) {
        self.acc.preedit.clear();
        if let Some(v) = self.acc_field() {
            v.push_str(s);
        }
    }

    /// takes the last n characters
    pub fn acc_delete(&mut self, n: usize) {
        if let Some(v) = self.acc_field() {
            (0..n).for_each(|_| { v.pop(); });
        }
    }

    /// the field for an input method: only Accounts' ones, the others take the keys
    pub fn im_field(&self) -> Option<Field> {
        let f = self.acc.focus.filter(|_| self.acc_typing())?;
        let purpose = match f { F::Addr => Purpose::Url, F::User => Purpose::User, F::Pw => Purpose::Password, F::Name => Purpose::Normal };
        Some(Field { id: f as u32, purpose, text: self.acc.value(f).into() })
    }

    /// an input method's step; says whether anything changed
    pub fn compose(&mut self, c: Compose) -> bool {
        if !self.acc_typing() || c.delete == 0 && c.text.is_empty() && c.preedit == self.acc.preedit {
            return false;
        }
        if c.delete > 0 || !c.text.is_empty() {
            self.acc_delete(c.delete);
            self.acc_insert(&c.text.replace(char::is_control, ""));
        }
        self.acc.preedit = c.preedit;
        true
    }

    pub fn acc_enter(&mut self) {
        let Some(f) = self.acc.focus else { return };
        if f == F::Name {
            return self.acc_rename();
        }
        let next = self.acc_fields().iter().skip_while(|x| **x != f).nth(1).copied();
        match next {
            Some(n) if self.acc.value(n).is_empty() || !self.acc.can_go(self.topic()) => self.acc_focus(n),
            _ => self.acc_proceed(),
        }
    }

    // ---- an account ----

    pub fn acc_open(&mut self, id: &str) {
        self.acc.sel = id.into();
        self.go("account");
    }

    /// a status's action, on its row or on its page
    pub fn acc_act(&mut self, id: &str, action: &str, from: &'static str) {
        match action {
            "sync-now" => self.pim_do(To::Accounts, "SyncNow", json!([id]), |_, _| {}),
            "resume" => self.pim_do(To::Accounts, "SetPaused", json!([id, false]), |_, _| {}),
            "sign-in" | "trust" => self.acc_sign_in(id, from),
            _ => {
                self.acc.sel = id.into();
                match action {
                    "show-versions" => self.acc_list("acc-versions"),
                    "show-refused" => self.acc_list("acc-refused"),
                    "remove" => self.acc_ask_remove(),
                    _ => {}
                }
            }
        }
    }

    pub fn acc_rename(&mut self) {
        let name = self.acc.name.take().unwrap_or_default().trim().to_string();
        self.acc.focus = None;
        self.sync_osk();
        let sel = self.acc.sel.clone();
        if let Some(a) = self.acc.list.iter_mut().find(|a| a.id == sel && !name.is_empty() && a.name != name) {
            a.name = name.clone();
            self.pim_do(To::Accounts, "Rename", json!([sel, name]), |_, _| {});
        }
    }

    pub fn acc_pause(&mut self, on: bool) { self.pim_do(To::Accounts, "SetPaused", json!([self.acc.sel, on]), |_, _| {}) }

    /// opens one of an account's lists
    pub fn acc_list(&mut self, page: &'static str) {
        let id = self.acc.sel.clone();
        let method = match page { "acc-versions" => "ListReplaced", "acc-refused" => "ListRefused", _ => "ListWaiting" };
        let a = &mut self.acc;
        (a.versions, a.refused, a.waiting) = (None, None, None);
        self.go(page);
        self.pim(To::Accounts, method, json!([id]), move |ui, r| {
            let a = &mut ui.acc;
            if a.sel == id {
                match page {
                    "acc-versions" => a.versions = Some(r.and_then(from)),
                    "acc-refused" => a.refused = Some(r.and_then(from)),
                    _ => a.waiting = Some(r.and_then(from)),
                }
            }
        });
    }

    pub fn acc_restore(&mut self, version: &str) {
        self.pim_do(To::Accounts, "RestoreReplaced", json!([self.acc.sel, version]), |ui, _| if ui.page == "acc-versions" { ui.acc_list("acc-versions") });
    }

    /// a collection's switch: off asks first when it holds entries
    pub fn acc_toggle(&mut self, r: &Remote) {
        let (id, r) = (self.acc.sel.clone(), r.clone());
        if !r.linked {
            return self.pim_do(To::Accounts, "SetCollectionEnabled", json!([id, r.remote, true, false]), |_, _| {});
        }
        // (the counts as they are now: entries change without a signal)
        self.pim(To::Store, "ListCollections", json!([]), move |ui, l| {
            let fresh = l.and_then(from).map(|l| ui.acc.colls = l).is_ok();
            let Some(a) = ui.acc.get(&id) else { return };
            let count = if fresh { ui.acc.local_of(a, &r).map(|c| c.count) } else { None };
            if count == Some(0) {
                return ui.pim_do(To::Accounts, "SetCollectionEnabled", json!([id, r.remote, false, false]), |_, _| {});
            }
            ui.acc_show_ask(Ask { aid: id, name: r.name, what: What::Off { remote: r.remote, count } });
        });
    }

    pub fn acc_ask_remove(&mut self) {
        let Some((id, name)) = self.acc.one().map(|a| (a.id.clone(), a.name.clone())) else { return };
        self.pim_do(To::Accounts, "GetRemovalInfo", json!([id]), move |ui, v| {
            ui.acc_show_ask(Ask { aid: id, name, what: What::Remove { waiting: v["waiting"].as_i64().unwrap_or(0) } });
        });
    }

    /// the question over the page, or as a page of its own in a small window (a sheet can't page)
    fn acc_show_ask(&mut self, q: Ask) {
        self.acc.ask = Some(q);
        if self.view.narrow || self.view.low { self.go("acc-ask") } else { crate::pages::accounts::ask_sheet(self) }
    }

    pub fn acc_answer(&mut self, keep: bool) {
        self.sheet = None;
        let Some(q) = self.acc.ask.take() else { return };
        match q.what {
            What::Off { remote, .. } => {
                self.pim_do(To::Accounts, "SetCollectionEnabled", json!([q.aid, remote, false, keep]), |_, _| {});
                if self.page == "acc-ask" {
                    self.go("account");
                }
            }
            What::Remove { .. } => self.pim_do(To::Accounts, "Remove", json!([q.aid, keep]), move |ui, _| {
                ui.acc.sel.clear();
                ui.acc.list.retain(|a| a.id != q.aid);
                ui.go("accounts");
                ui.acc.note = Some(format!("{} was removed.{}", q.name, if keep { " Its calendars and address books stay on this device." } else { "" }));
            }),
        }
    }

    // ---- a file ----

    pub fn acc_import(&mut self) {
        match self.acc.demo.as_ref().map(|d| d.next_file.clone()) {
            Some(f) => self.acc_file(f),
            None => self.be.bg(|post| choose_file(post.clone(), Ui::acc_file)),
        }
    }

    pub fn acc_file(&mut self, path: String) {
        self.acc.imp = Import { path: path.clone(), ..Import::default() };
        self.go("acc-import");
        self.pim(To::Accounts, "InspectImport", json!([path]), |ui, r| {
            let info = r.and_then(from::<Info>);
            ui.acc.imp.to = info.as_ref().ok().and_then(|i| ui.acc.targets(i).first().map(|c| c.href.clone()));
            ui.acc.imp.info = Some(info);
        });
    }

    pub fn acc_do_import(&mut self) {
        let Some(to) = self.acc.imp.to.clone() else { return };
        self.acc.imp.busy = true;
        self.pim(To::Accounts, "Import", json!([self.acc.imp.path, to]), |ui, r| ui.acc.imp.result = Some(r.and_then(from)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gio::glib::Variant;

    #[test]
    fn what_the_service_says() {
        let v = Variant::parse(None, "([{'id': <'a'>, 'server': <'https://x'>, 'remote_collections': <[{'remote': <'/r/'>, 'linked': <true>}]>, \
            'status': <{'waiting': <int64 2>, 'last_sync': <1798197448.4843266>, 'notes': <@as []>, 'state': <'waiting'>}>}],)").unwrap();
        let l: Vec<Account> = from(bus::json(&v)[0].clone()).unwrap();
        assert_eq!((l[0].status.last_sync, l[0].status.waiting, l[0].remote_collections[0].on), (1798197448, 2, true));
        assert_eq!(from::<Vec<Account>>(json!([{"id": 3}])).unwrap_err().kind, "failed");
    }

    #[test]
    fn a_list_that_can_not_be_read() {
        let mut ui = Ui::new(crate::backend::Backend::new(true), "white");
        ui.acc.loaded = false;
        ui.accounts_in(Err(Fault { kind: "failed", words: "why".into() }));
        assert_eq!(ui.acc.down.as_ref().map(|e| e.words.as_str()), Some("why"));
        ui.accounts_in(Ok(json!([])));
        assert!(ui.acc.loaded && ui.acc.down.is_none());
        ui.accounts_in(Err(Fault { kind: "failed", words: "why".into() }));
        assert!(ui.acc.down.is_none() && ui.acc.msg.as_deref() == Some("why"), "the list there is stays");
    }
}
