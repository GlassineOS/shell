// SPDX-License-Identifier: GPL-2.0-or-later
//! The sample's account service, kept in memory. The connection flow is worked out from the address:
//! cloud.example.org (Nextcloud) signs in in the browser; example.net names another host;
//! self.example.org has a certificate nobody trusts; nothing.example.org has no server; http:// and
//! the password "wrong" are refused; any other address signs in with a password. Steps that wait
//! end with `advance`.
use super::{host_of, kinds_words, Account, Coll, Fault, Flow, Remote, Status, PATH};
use serde_json::{json, Value};
use std::collections::BTreeMap;

type Answer = Result<Value, Fault>;

pub struct Demo {
    pub browser: bool,
    /// the waits end by themselves, a moment later
    pub auto: bool,
    pub accounts: Vec<Account>,
    pub flow: Option<DemoFlow>,
    pub next_file: String,
    /// signals to be given
    pub out: Vec<(&'static str, Value)>,
    /// (account, remote collection, the one on this device)
    links: Vec<(String, String, String)>,
    colls: Vec<Coll>,
    versions: BTreeMap<String, Vec<Value>>,
    refused: BTreeMap<String, Vec<Value>>,
    waiting: BTreeMap<String, Vec<Value>>,
    n: u32,
    now: i64,
    /// what was asked, and what it does not have ("*": it isn't there)
    #[cfg(test)]
    pub calls: Vec<(String, Value)>,
    #[cfg(test)]
    pub lacks: Vec<&'static str>,
}

/// what a waiting step goes on with
#[derive(Clone, Copy, PartialEq)]
enum Wait { Probe, SignIn, Added }

pub struct DemoFlow {
    path: String,
    nc: bool,
    reconnect: Option<String>,
    pub state: Flow,
    hist: Vec<String>,
    wait: Option<Wait>,
    host: String,
    accepted: Vec<String>,
    trusted: bool,
    pw: String,
}

const HERE: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:call-1\r\nDTSTAMP:20261130T091200Z\r\nLAST-MODIFIED:20261130T091200Z\r\nDTSTART:20261130T100000\r\n\
DTEND:20261130T103000\r\nSUMMARY:team call\r\nDESCRIPTION:bring the slides\r\nX-GLASSINE-INK:QUJD\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

pub fn status(state: &str, words: &str, action: &str) -> Status { Status { state: state.into(), words: words.into(), action: action.into(), ..Status::default() } }

fn fault(kind: &'static str, words: &str) -> Fault { Fault { kind, words: words.into() } }

/// a server's five
fn remotes(user: &str) -> Vec<Remote> {
    [("personal", "calendar", "Personal", &["event", "todo"][..], false), ("work", "calendar", "Work", &["event"], false), ("birthdays", "calendar", "Contact birthdays", &["event"], true),
        ("contacts", "addressbook", "Contacts", &["contact"], false), ("recent", "addressbook", "Recently contacted", &["contact"], true)]
        .map(|(p, typ, name, kinds, read_only)| Remote {
            remote: format!("/{user}/{p}/"), typ: typ.into(), name: name.into(), kinds: kinds.iter().map(|k| k.to_string()).collect(), read_only, linked: false, on: true,
        }).into()
}

impl Demo {
    pub fn new() -> Demo {
        let own = |href: &str, typ: &str, name: &str, kinds: &[&str], count| Coll {
            href: href.into(), typ: typ.into(), name: name.into(), kinds: kinds.iter().map(|k| k.to_string()).collect(), on_this_device: true, count, ..Coll::default()
        };
        let now = crate::sys::now();
        let mut d = Demo {
            browser: std::env::var("GLASSINE_DEMO_BROWSER").map_or(true, |v| v != "none"), auto: false, accounts: vec![], flow: None, next_file: "/tmp/demo/holidays-2027.ics".into(), out: vec![], links: vec![],
            colls: vec![own("/me/calendar/", "calendar", "Calendar", &["event", "todo", "journal"], 182), own("/me/contacts/", "addressbook", "Contacts", &["contact"], 48)],
            versions: BTreeMap::new(), refused: BTreeMap::new(), waiting: BTreeMap::new(), n: 0, now,
            #[cfg(test)]
            calls: vec![],
            #[cfg(test)]
            lacks: vec![],
        };
        d.add("nc", "nextcloud", "reader@cloud.example.org", "cloud.example.org", "reader", Status { last_sync: now - 300, ..status("synced", "Synced 5 minutes ago", "sync-now") }, None);
        d.add("club", "other", "club@example.org", "dav.example.org", "club", Status { waiting: 2, last_sync: now - 86400, ..status("sign-in", "Sign in again", "sign-in") }, None);
        d
    }

    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, id: &str, kind: &str, name: &str, host: &str, user: &str, status: Status, cols: Option<Vec<Remote>>) {
        let cols = cols.unwrap_or_else(|| remotes(user));
        for (i, c) in cols.iter().enumerate() {
            let href = format!("/me/{id}-{}-{i}/", c.name.to_lowercase().replace(' ', "-"));
            let count = if id != "nc" { 3 } else { match c.name.as_str() { "Personal" => 120, "Work" => 42, "Contacts" => 48, _ => 0 } };
            self.link(id, c, href, count);
        }
        self.accounts.push(Account { id: id.into(), kind: kind.into(), name: name.into(), host: host.into(), user: user.into(), remote_collections: cols, status, ..Account::default() });
    }

    fn link(&mut self, id: &str, c: &Remote, href: String, count: i64) {
        self.links.push((id.into(), c.remote.clone(), href.clone()));
        self.colls.push(Coll { href, typ: c.typ.clone(), name: c.name.clone(), kinds: c.kinds.clone(), read_only: c.read_only, account: id.into(), on_this_device: false, count });
    }

    /// what synced with an account, or with one collection of it, is kept here or goes
    fn unlink(&mut self, id: &str, remote: Option<&str>, keep: bool) {
        let (gone, stay) = std::mem::take(&mut self.links).into_iter().partition(|l| l.0 == id && remote.is_none_or(|r| r == l.1));
        self.links = stay;
        let gone: Vec<(String, String, String)> = gone;
        let mine = |c: &Coll| gone.iter().any(|l| l.2 == c.href);
        if keep {
            self.colls.iter_mut().filter(|c| mine(c)).for_each(|c| c.account.clear());
        } else {
            self.colls.retain(|c| !mine(c));
        }
    }

    pub fn drop(&mut self, id: &str, keep: bool) {
        self.accounts.retain(|a| a.id != id);
        self.unlink(id, None, keep);
    }

    fn account(&mut self, id: &str) -> Result<&mut Account, Fault> { self.accounts.iter_mut().find(|a| a.id == id).ok_or(fault("notfound", "There's no such account.")) }

    fn first(&self, id: &str) -> String { self.links.iter().find(|l| l.0 == id).map(|l| l.2.clone()).unwrap_or_default() }

    /// two entries not accepted, one changed in two places
    fn give(&mut self, id: &str, titles: [&str; 2]) {
        let c = self.first(id);
        self.refused.insert(id.into(), titles.map(|t| json!({"title": t, "reason": "too-large", "words": "too large", "collection": c, "collection_name": "Personal"})).into());
        self.versions.insert(id.into(), vec![json!({"id": "v1", "collection": c, "side": "device", "saved": self.now - 3000, "title": "team call", "text": HERE})]);
    }

    /// an account in every status
    pub fn every(&mut self) {
        self.drop("club", false);
        let now = self.now;
        let s = |st: Status, waiting, last: i64| Status { waiting, last_sync: if last > 0 { now - last } else { 0 }, ..st };
        for (id, kind, name, host, st) in [
            ("school", "nextcloud", "school@cloud.example.net", "cloud.example.net", Status { progress_done: 120, progress_total: 900, ..status("syncing", "Syncing… 120 of 900", "") }),
            ("work", "other", "Work", "dav.example.com", s(status("waiting", "Offline: 3 changes waiting", ""), 3, 7200)),
            ("family", "other", "Family", "family.example.net", s(status("paused", "Paused", "resume"), 1, 3600)),
            ("club", "other", "club@example.org", "dav.example.org", s(status("sign-in", "Sign in again", "sign-in"), 2, 86400)),
            ("archive", "other", "archive@files.example.org", "files.example.org", s(status("unreachable", "Can't reach files.example.org. Trying again later.", "sync-now"), 0, 9000)),
            ("home", "other", "Home server", "home.example.org", s(status("certificate", "The server's certificate changed", "trust"), 0, 3 * 86400)),
            ("choir", "other", "choir@groups.example.org", "groups.example.org", Status { refused: 2, ..s(status("not-kept", "2 entries weren't accepted: too large", "show-refused"), 0, 600) }),
            ("team", "nextcloud", "team@cloud.example.com", "cloud.example.com", Status { conflicts: 1, ..s(status("conflict", "1 entry was changed in two places", "show-versions"), 0, 120) }),
        ] {
            self.add(id, kind, name, host, &name.split('@').next().unwrap_or(name).to_lowercase(), st, None);
        }
        self.give("choir", ["Choir rehearsal plan", "Concert poster"]);
        self.give("team", ["", ""]);
        self.wait_for("work", 3);
    }

    fn wait_for(&mut self, id: &str, n: i64) {
        let c = self.first(id);
        self.waiting.insert(id.into(), (0..n).map(|i| json!({"collection": c, "time": self.now - 7300 + i * 600})).collect());
    }

    /// only the main account, in one status
    pub fn one(&mut self, state: &str) {
        self.drop("club", false);
        let now = self.now;
        let s = |st: Status, last: i64| Status { last_sync: now - last, ..st };
        let st = match state {
            "first0" => Status { progress_total: 230, ..status("syncing", "Syncing… 0 of 230", "") },
            "first" => Status { progress_done: 120, progress_total: 900, ..status("syncing", "Syncing… 120 of 900", "") },
            "syncing" => s(status("syncing", "Syncing…", ""), 900),
            "waiting" => Status { waiting: 3, ..s(status("waiting", "Offline: 3 changes waiting", ""), 7200) },
            "paused" => Status { waiting: 1, ..s(status("paused", "Paused", "resume"), 3600) },
            "signin" => Status { waiting: 2, ..s(status("sign-in", "Sign in again", "sign-in"), 86400) },
            "unreach" => s(status("unreachable", "Can't reach cloud.example.org. Trying again later.", "sync-now"), 9000),
            "cert" => s(status("certificate", "The server's certificate changed", "trust"), 3 * 86400),
            "notkept" => Status { refused: 2, ..s(status("not-kept", "2 entries weren't accepted: too large", "show-refused"), 600) },
            "two" => Status { conflicts: 1, ..s(status("conflict", "1 entry was changed in two places", "show-versions"), 120) },
            "appdata" => Status { notes: vec!["This server doesn't keep app data, such as handwriting, so other devices syncing with it won't get it.".into()], ..s(status("synced", "Synced 5 minutes ago", "sync-now"), 300) },
            _ => s(status("synced", "Synced 5 minutes ago", "sync-now"), 300),
        };
        self.wait_for("nc", st.waiting);
        self.give("nc", ["Holiday photos", "Scanned letter"]);
        if let Ok(a) = self.account("nc") {
            (a.status, a.paused) = (st, state == "paused");
        }
    }

    /// (for the tests) that collection has no entries
    #[cfg(test)]
    pub fn empty(&mut self, name: &str) { self.colls.iter_mut().filter(|c| c.name == name).for_each(|c| c.count = 0) }

    fn emit(&mut self, name: &'static str) { self.out.push((name, json!([]))) }

    fn set_status(&mut self, id: &str, st: Status) -> Answer {
        self.account(id)?.status = st.clone();
        self.out.push(("StatusChanged", json!([id, st])));
        Ok(Value::Null)
    }

    fn start(&mut self, nc: bool, reconnect: Option<&Account>) -> Value {
        self.n += 1;
        let path = format!("{PATH}/Flow/{}", self.n);
        let mut f = DemoFlow {
            path: path.clone(), nc, reconnect: reconnect.map(|a| a.id.clone()), state: Flow { state: "address".into(), ..Flow::default() }, hist: vec![], wait: None,
            host: String::new(), accepted: vec![], trusted: false, pw: String::new(),
        };
        if let Some(a) = reconnect {
            (f.host, f.state.address, f.state.user, f.accepted) = (a.host.clone(), a.host.clone(), a.user.clone(), vec![a.host.clone()]);
            f.go("finding", "");
            f.wait = Some(Wait::Probe);
        }
        self.flow = Some(f);
        path.into()
    }

    /// a call to the service
    pub fn call(&mut self, method: &str, a: &Value) -> Answer {
        #[cfg(test)]
        {
            self.calls.push((method.into(), a.clone()));
            if self.lacks.contains(&"*") {
                return Err(fault("missing", super::MISSING));
            } else if self.lacks.contains(&method) {
                return Err(super::lacks(method));
            }
        }
        let s = |i: usize| a[i].as_str().unwrap_or("");
        let id = s(0);
        let list = |m: &BTreeMap<String, Vec<Value>>| Ok(m.get(id).cloned().unwrap_or_default().into());
        match method {
            "ListAccounts" => {
                let mut l = self.accounts.clone();
                for a in &mut l {
                    let mine: Vec<_> = self.links.iter().filter(|l| l.0 == a.id).collect();
                    a.collections = mine.iter().map(|l| l.2.clone()).collect();
                    a.remote_collections.iter_mut().for_each(|c| c.linked = mine.iter().any(|l| l.1 == c.remote));
                }
                return Ok(json!(l));
            }
            "ListCollections" => return Ok(json!(self.colls)),
            "StartFlow" => return Ok(self.start(id == "nextcloud", None)),
            "Reconnect" => {
                let a = self.account(id)?.clone();
                return Ok(self.start(a.kind == "nextcloud", Some(&a)));
            }
            "Rename" => {
                self.account(id)?.name = s(1).into();
                self.emit("AccountsChanged");
            }
            "SetPaused" => {
                let on = a[1] == true;
                self.account(id)?.paused = on;
                self.emit("AccountsChanged");
                let st = if on { status("paused", "Paused", "resume") } else { Status { last_sync: self.now - 600, ..status("syncing", "Syncing…", "") } };
                return self.set_status(id, st);
            }
            "SyncNow" => {
                let last_sync = self.account(id)?.status.last_sync;
                return self.set_status(id, Status { last_sync, ..status("syncing", "Syncing…", "") });
            }
            "SetCollectionEnabled" => {
                let c = self.account(id)?.remote_collections.iter().find(|c| c.remote == s(1)).cloned().ok_or(fault("notfound", "There's no such collection."))?;
                if a[2] == true {
                    self.link(id, &c, format!("/me/{id}-{}-new/", c.name.to_lowercase().replace(' ', "-")), 0);
                } else {
                    self.unlink(id, Some(s(1)), a[3] == true);
                }
                self.emit("CollectionsChanged");
                self.emit("AccountsChanged");
            }
            "GetRemovalInfo" => return Ok(json!({"waiting": self.account(id)?.status.waiting})),
            "Remove" => {
                self.drop(id, a[1] == true);
                self.emit("AccountsChanged");
                self.emit("CollectionsChanged");
            }
            "ListReplaced" => return list(&self.versions),
            "ListRefused" => return list(&self.refused),
            "ListWaiting" => return list(&self.waiting),
            "RestoreReplaced" => {
                let text = HERE.replace("team call", "team call\\, room 3").replace("T100000", "T110000").replace("T103000", "T113000");
                let v = self.versions.get_mut(id).and_then(|l| l.iter_mut().find(|v| v["id"] == s(1))).ok_or(fault("notfound", "That version isn't kept any more."))?;
                let side = if v["side"] == "device" { "server" } else { "device" };
                *v = json!({"id": format!("{}r", s(1)), "side": side, "saved": self.now, "title": "team call, room 3", "text": text});
            }
            "InspectImport" => {
                if id.rsplit('/').next().is_some_and(|f| f.contains("bad")) {
                    return Err(fault("invalid", "The file isn't an iCalendar or vCard file (not UTF-8 text)."));
                }
                return Ok(if id.ends_with(".vcf") { json!({"kinds": ["contact"], "count": 31}) } else { json!({"kinds": ["event"], "count": 124}) });
            }
            "Import" => return Ok(json!([120, 4])),
            _ => return Err(super::lacks(method)),
        }
        Ok(Value::Null)
    }

    /// a call to a flow
    pub fn call_flow(&mut self, path: &str, method: &str, a: &Value) -> Answer {
        let Some(f) = self.flow.as_mut().filter(|f| f.path == path) else { return Err(super::lacks(method)) };
        #[cfg(test)]
        self.calls.push((method.into(), a.clone()));
        if method == "GetState" {
            return Ok(json!(f.state));
        }
        let r = f.call(method, a);
        self.tell();
        r.map(|_| Value::Null)
    }

    /// the flow's new states, as signals
    fn tell(&mut self) {
        if let Some(f) = &mut self.flow {
            if std::mem::take(&mut f.state.news) {
                self.out.push(("StateChanged", json!([f.path, f.state])));
            }
        }
    }

    pub fn waits(&self) -> bool { self.flow.as_ref().is_some_and(|f| f.wait.is_some()) }

    /// the wait ends
    pub fn advance(&mut self) {
        let Some(mut f) = self.flow.take() else { return };
        match f.wait.take() {
            Some(Wait::Probe) => f.probe(),
            Some(Wait::SignIn) => self.signed_in(&mut f),
            Some(Wait::Added) => self.added(&mut f),
            None => {}
        }
        self.flow = Some(f);
        self.tell();
    }

    /// the browser's sign-in went through
    pub fn grant(&mut self) {
        if let Some(f) = self.flow.as_mut().filter(|f| f.state.state == "browser") {
            (f.state.user, f.pw, f.wait) = ("reader".into(), "app-password".into(), Some(Wait::SignIn));
            f.go("finding", "");
        }
        self.tell();
    }

    /// (for the pictures) the flow at that step
    pub fn put(&mut self, state: &str, words: &str) {
        if let Some(f) = &mut self.flow {
            f.wait = None;
            f.go(state, words);
        }
        self.tell();
    }

    fn signed_in(&mut self, f: &mut DemoFlow) {
        if f.pw == "wrong" {
            f.pw.clear();
            return f.go("password", "The server refused the sign-in. Check the user name and the password.");
        }
        if let Some(id) = f.reconnect.clone() {
            let last_sync = self.account(&id).map_or(0, |a| a.status.last_sync);
            let _ = self.set_status(&id, Status { last_sync, ..status("syncing", "Syncing…", "") });
            f.state.account = id;
            return f.go("done", "");
        }
        if let Some(a) = self.accounts.iter().find(|a| a.host == f.host && a.user == f.state.user) {
            f.state.account = a.id.clone();
            return f.go("exists", "This account is already there.");
        }
        f.state.collections = remotes(&f.state.user);
        f.state.host = f.host.clone();
        let u = &f.state.user;
        f.state.defaults = [("event", "personal"), ("todo", "personal"), ("contact", "contacts")].map(|(k, c)| (k.to_string(), format!("/{u}/{c}/"))).into();
        f.go("choose", "");
    }

    fn added(&mut self, f: &mut DemoFlow) {
        let id = format!("acct{}", self.n);
        let cols = f.state.collections.iter().filter(|c| c.on).cloned().collect();
        let (name, kind) = (format!("{}@{}", f.state.user, f.host), if f.nc { "nextcloud" } else { "other" });
        self.add(&id, kind, &name, &f.host, &f.state.user, Status { progress_total: 230, ..status("syncing", "Syncing… 0 of 230", "") }, Some(cols));
        self.emit("AccountsChanged");
        self.emit("CollectionsChanged");
        f.state.account = id;
        f.go("done", "");
    }
}

const INPUTS: [&str; 7] = ["address", "confirm-host", "certificate", "browser", "password", "choose", "leaves"];

impl DemoFlow {
    #[cfg(test)]
    pub fn keeps_nothing(&self) -> bool { self.pw.is_empty() }

    fn go(&mut self, state: &str, words: &str) {
        let s = &mut self.state;
        if INPUTS.contains(&s.state.as_str()) && state != s.state && INPUTS.contains(&state) {
            self.hist.push(s.state.clone());
        }
        (s.state, s.words, s.news) = (state.into(), words.into(), true);
        s.can_back = !self.hist.is_empty() && INPUTS.contains(&state);
    }

    fn wait(&mut self, w: Wait) {
        self.go("finding", "");
        self.wait = Some(w);
    }

    fn probe(&mut self) {
        let h = self.host.clone();
        if h.starts_with("nothing.") {
            self.hist.clear();
            self.go("address", "No calendar or contacts service was found at this address. Type the service's full address.");
        } else if h == "example.net" && !self.accepted.iter().any(|a| a == "dav.example.net") {
            self.state.host = "dav.example.net".into();
            self.go("confirm-host", "The service for this address is at dav.example.net. Go on with it?");
        } else if h.starts_with("self.") && !self.trusted {
            let hex = "3F9A1C07B244E85D700CA9136EF128D4953B0A7CE641BF2218D7639E05AA4FC0";
            self.state.fingerprint = (0..32).map(|i| &hex[2 * i..2 * i + 2]).collect::<Vec<_>>().join(":");
            self.go("certificate", &format!("The system doesn't trust the certificate of {h}. Trust this one certificate for this account only if its fingerprint is the one the server's owner gave you."));
            self.state.host = h;
        } else if self.nc {
            self.state.login_url = format!("https://{h}/login/v2/flow/{}", "k7Q2mXr9Lp4T".repeat(10));
            self.go("browser", "Sign in in the web browser. This waits for the server to answer.");
        } else {
            self.go("password", "An app password is better than your main password, where your provider offers one.");
        }
    }

    fn call(&mut self, method: &str, a: &Value) -> Result<(), Fault> {
        let s = |i: usize| a[i].as_str().unwrap_or("").trim().to_string();
        let now = self.state.state.clone();
        let need = |l: &[&str]| if l.contains(&now.as_str()) { Ok(()) } else { Err(fault("wrongstate", "The flow isn't at that step.")) };
        match method {
            "SubmitAddress" => {
                need(&["address", "failed"])?;
                self.state.address = s(0);
                self.host = host_of(&s(0));
                if s(0).to_lowercase().starts_with("http://") {
                    self.go("address", "This address isn't encrypted (http). Only https addresses can be used.");
                } else if !self.host.contains('.') {
                    self.go("address", "That isn't an address. Type the server's address, such as example.org.");
                } else {
                    (self.accepted, self.hist) = (vec![self.host.clone()], vec![]);
                    self.wait(Wait::Probe);
                    self.hist = vec!["address".into()];
                }
            }
            "AcceptHost" => {
                need(&["confirm-host"])?;
                self.host = self.state.host.clone();
                self.accepted.push(self.host.clone());
                self.wait(Wait::Probe);
            }
            "TrustCertificate" => {
                need(&["certificate"])?;
                self.trusted = true;
                self.wait(if self.pw.is_empty() { Wait::Probe } else { Wait::SignIn });
            }
            "SubmitPassword" => {
                need(&["password"])?;
                (self.state.user, self.pw) = (s(0), s(1));
                self.wait(Wait::SignIn);
            }
            "Choose" => {
                need(&["choose"])?;
                let on: Vec<&str> = a[0].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                for (k, h) in a[1].as_object().into_iter().flatten() {
                    if !self.state.collections.iter().any(|c| *h == c.remote && on.contains(&c.remote.as_str()) && c.kinds.contains(k) && !c.read_only) {
                        return Err(fault("invalid", &format!("That collection doesn't take new {}.", kinds_words(std::slice::from_ref(k)))));
                    }
                }
                self.state.collections.iter_mut().for_each(|c| c.on = on.contains(&c.remote.as_str()));
                self.state.defaults = serde_json::from_value(a[1].clone()).unwrap_or_default();
                self.state.copy_count = 230;
                self.go("leaves", "");
            }
            "Confirm" => {
                need(&["leaves"])?;
                self.go("adding", "");
                self.wait = Some(Wait::Added);
            }
            "Back" => {
                need(&["address", "confirm-host", "certificate", "browser", "password", "choose", "leaves", "failed", "finding"])?;
                self.wait = None;
                let mut to = self.hist.pop().unwrap_or("address".into());
                if matches!(to.as_str(), "confirm-host" | "certificate" | "browser") || now == "failed" {
                    to = "address".into();
                    self.hist.clear();
                }
                if to == "address" || to == "password" {
                    self.pw.clear();
                }
                self.state.state.clear();
                self.go(&to, "");
            }
            "Cancel" => {
                self.wait = None;
                self.pw.clear();
                self.go("cancelled", "");
            }
            _ => return Err(super::lacks(method)),
        }
        Ok(())
    }
}
