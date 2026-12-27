// SPDX-License-Identifier: GPL-2.0-or-later
//! Accounts by hand, with the sample's service: adding one in each of its turns, leaving at every
//! step, an account's page, the lists, a file, a service that isn't there or lacks a call.
//! Against the real service: test/rust-settings/real_pim.py.
use super::*;
use crate::finger::Finger;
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

fn preset(name: &str) -> Finger {
    let mut f = Finger::at("accounts");
    super::preset::preset(&mut f.ui, name);
    f
}
fn demo(f: &mut Finger) -> &mut Demo { f.ui.acc.demo.as_mut().unwrap() }
fn step(f: &mut Finger) { f.ui.demo_step(Demo::advance) }
fn asked(f: &mut Finger, method: &str) -> Vec<Value> { demo(f).calls.iter().filter(|c| c.0 == method).map(|c| c.1.clone()).collect() }
fn purpose(f: &Finger) -> Option<Purpose> { f.ui.im_field().map(|f| f.purpose) }
/// to the address page of an account of that kind, the address typed
fn adding(kind: &str, address: &str) -> Finger {
    let mut f = Finger::at("accounts");
    f.does("Add an account").does(kind).types(address);
    f
}
/// "Other server": the address, the user name and the password
fn login(address: &str, pw: &str) -> Finger {
    let mut f = adding("Other server", address);
    f.ui.enter();
    f.types("club");
    f.ui.enter();
    f.types(pw);
    f
}

#[test]
fn the_page() {
    let mut f = Finger::at("gestures");
    f.look();
    assert!(demo(&mut f).calls.is_empty(), "asked before its page opens");
    f.does("Accounts");
    assert!(["ListAccounts", "ListCollections"].iter().all(|m| !asked(&mut f, m).is_empty()) && asked(&mut f, "GetDefaults").is_empty());
    assert_eq!(f.of("acct"), ["reader@cloud.example.org", "club@example.org"]);
    assert!(f.sees("Sign in again") && f.offers("Import a file") && f.sees("On this device"));
    let mut f = preset("none");
    assert!(f.sees("Your calendars and contacts are kept on this device only.") && f.of("acct").is_empty());
}

#[test]
fn nextcloud() {
    let mut f = Finger::at("accounts");
    f.does("Add an account");
    assert!(f.offers("Nextcloud") && f.offers("Other server"));
    f.does("Nextcloud");
    assert_eq!((f.of("field").len(), purpose(&f)), (1, Some(Purpose::Url)));
    assert!(!f.offers("Continue"), "nothing is typed");
    f.types("cloud.example.net").does("Continue");
    assert_eq!((f.ui.page.as_str(), purpose(&f)), ("acc-finding", None));
    assert!(f.sees("Looking for the calendar at cloud.example.net…") && f.offers("Cancel") && !f.offers("Continue"));
    step(&mut f);
    assert!(f.offers("Cancel") && !f.sees("/login/v2/flow/"));
    f.does("Show link");
    assert!(f.of("code").len() == 1 && f.sees("https://cloud.example.net/login/v2/flow/"));
    f.ui.demo_step(Demo::grant);
    step(&mut f);
    assert_eq!(f.ui.page, "acc-choose");
    assert!(!f.sees("New entries go to") && !f.sees("stay on this device"));
    f.does("Personal").does("Continue");
    // the service's own preselection, among the chosen ones
    let c = asked(&mut f, "Choose").pop().unwrap();
    assert!(!c[0].to_string().contains("/personal/"));
    assert!(c[1]["event"].as_str().unwrap().ends_with("/work/") && c[1].get("todo").is_none() && c[1]["contact"].as_str().unwrap().ends_with("/contacts/"), "{c}");
    assert!(f.sees("Also copy the 230 entries") && !f.ui.acc.copy);
    f.does("Start syncing");
    assert_eq!(f.ui.page, "acc-adding");
    step(&mut f);
    assert_eq!((f.ui.page.clone().as_str(), demo(&mut f).accounts.len()), ("account", 3));
    assert!(f.ui.acc.one().is_some() && asked(&mut f, "SetDefault").is_empty());
}

#[test]
fn leaving_at_every_step() {
    let go = |name: &str| {
        let mut f = match name {
            "address" => adding("Other server", "example.org"),
            "password" => login("example.org", "wrong"),
            "certificate" => adding("Nextcloud", "self.example.org"),
            "host" => adding("Nextcloud", "example.net"),
            _ => adding("Nextcloud", "cloud.example.net"),
        };
        if name != "address" { f.does("Continue"); }
        if !["address", "finding"].contains(&name) { step(&mut f); }
        if name == "password" { step(&mut f); }
        if ["choose", "leaves"].contains(&name) {
            f.ui.demo_step(Demo::grant);
            step(&mut f);
        }
        if name == "leaves" { f.does("Continue"); }
        f
    };
    for (name, page) in [("address", "acc-address"), ("finding", "acc-finding"), ("browser", "acc-browser"), ("choose", "acc-choose"), ("leaves", "acc-leaves"), ("password", "acc-address"), ("certificate", "acc-cert"), ("host", "acc-host")] {
        for how in ["Cancel", "tab", "Back"] {
            let mut f = go(name);
            assert_eq!(f.ui.page, page, "{name}");
            match how {
                "Cancel" => if !f.tap("Cancel") { continue },
                "tab" => drop(f.does("Wi-Fi")),
                _ => for _ in 0..12 {
                    if ADD.contains(&f.ui.page.as_str()) {
                        f.ui.escape();
                        step(&mut f);
                    }
                },
            }
            assert!(!ADD.contains(&f.ui.page.as_str()), "{how} at {name}: on {}", f.ui.page);
            assert!(f.ui.acc.flow.is_none() && f.ui.acc.pw.is_empty(), "{how} at {name}");
            let d = demo(&mut f);
            assert!(d.accounts.len() == 2 && !d.waits() && d.flow.as_ref().is_none_or(|f| f.state.state == "cancelled" && f.keeps_nothing()), "{how} at {name}");
        }
    }
    let mut f = preset("dav-typing");
    f.does("Wi-Fi");
    assert!(f.ui.acc.pw.is_empty());
}

#[test]
fn another_server() {
    let mut f = adding("Other server", "http://example.org");
    assert_eq!(f.of("field").len(), 3);
    assert!(f.sees("Show password"));
    f.ui.enter();
    assert_eq!(purpose(&f), Some(Purpose::User), "a name the keyboard doesn't learn");
    f.types("club");
    assert!(!f.offers("Continue"));
    f.ui.enter();
    assert_eq!(purpose(&f), Some(Purpose::Password));
    f.types("mantel");
    assert!(f.sees("••••••") && !f.sees("mantel"));
    f.does("Show password");
    assert!(f.sees("mantel"));
    // Enter goes on; what is wrong with the address stands under it
    f.ui.enter();
    assert!(f.sees("isn't encrypted (http)") && f.ui.page == "acc-address" && asked(&mut f, "SubmitPassword").is_empty());
    f.ui.acc_focus(F::Addr);
    f.wipes().types("nothing.example.org").does("Continue");
    step(&mut f);
    assert!(f.sees("No calendar or contacts service was found"));
    f.ui.acc_focus(F::Addr);
    f.wipes().types("example.org");
    f.ui.acc_focus(F::Pw);
    f.wipes().types("wrong").does("Continue");
    step(&mut f);
    step(&mut f);
    assert!(f.of("alert")[0].contains("refused the sign-in") && f.ui.page == "acc-address" && f.ui.acc.pw.is_empty());
    f.ui.acc_focus(F::Pw);
    f.types("mantel-ruby-4").does("Continue");
    assert_eq!(asked(&mut f, "StartFlow").len(), 1, "the same flow goes on");
    assert_eq!(asked(&mut f, "SubmitPassword").pop(), Some(json!(["club", "mantel-ruby-4"])));
    step(&mut f);
    assert_eq!(f.ui.page, "acc-choose");
}

#[test]
fn another_host_and_a_certificate() {
    let mut f = login("example.net", "mantel-ruby-4");
    f.does("Continue");
    step(&mut f);
    assert!(f.sees("dav.example.net") && f.offers("Back"));
    f.does("Continue");
    step(&mut f);
    assert_eq!((f.ui.page.clone().as_str(), asked(&mut f, "SubmitPassword").len()), ("acc-finding", 1), "the password is typed already");
    step(&mut f);
    assert_eq!(f.ui.page, "acc-choose");
    let mut f = adding("Nextcloud", "self.example.org");
    f.does("Continue");
    step(&mut f);
    assert!(f.sees("3F 9A 1C 07  B2 44 E8 5D") && f.offers("Trust this certificate"));
    f.does("Back");
    assert_eq!(f.ui.page, "acc-address");
    let mut f = preset("exists");
    assert!(f.sees("This account is already on this device."));
    f.does("Open that account");
    assert_eq!((f.ui.page.as_str(), f.ui.acc.sel.as_str()), ("account", "nc"));
}

#[test]
fn the_browser() {
    let mut f = preset("browser-timeout");
    assert!(f.offers("Cancel") && !f.offers("Show link"));
    f.does("Try again");
    assert_eq!((f.ui.page.clone().as_str(), asked(&mut f, "StartFlow").len()), ("acc-finding", 2));
    let mut f = preset("browser-none");
    assert!(f.of("code").len() == 1 && f.sees("no web browser"));
}

#[test]
fn an_account() {
    let mut f = preset("account-synced");
    for s in ["Synced 5 minutes ago", "Name", "Server", "Sync", "Sync now", "Calendars", "Address books", "Waiting", "Not accepted", "Remove account"] {
        assert!(f.sees(s), "{s}");
    }
    assert!(!f.sees("New entries go to"));
    f.ui.acc_focus(F::Name);
    assert_eq!(purpose(&f), Some(Purpose::Normal));
    f.wipes().types("Reading club");
    f.ui.enter();
    assert_eq!(asked(&mut f, "Rename"), [json!(["nc", "Reading club"])]);
    assert_eq!(demo(&mut f).accounts[0].name, "Reading club");
    f.does("Sync");
    assert!(demo(&mut f).accounts[0].paused && f.ui.acc.one().unwrap().status.state == "paused");
    let n = asked(&mut f, "SyncNow").len();
    f.tap("Sync now");
    assert_eq!(asked(&mut f, "SyncNow").len(), n, "paused");
    f.does("Sync");
    assert!(!demo(&mut f).accounts[0].paused);
    // a collection with entries: asked first
    f.does("Work");
    assert!(f.sees("Stop syncing Work?") && f.sees("42 entries"));
    f.does("Keep a copy on this device");
    assert_eq!(asked(&mut f, "SetCollectionEnabled"), [json!(["nc", "/reader/work/", false, true])]);
    f.ui.acc.demo.as_mut().unwrap().empty("Contact birthdays");
    f.does("Contact birthdays");
    assert!(f.ui.sheet.is_none());
    assert_eq!(asked(&mut f, "SetCollectionEnabled").pop(), Some(json!(["nc", "/reader/birthdays/", false, false])));
    // a section's page, then the account's
    f.ui.go("account#1");
    f.ui.escape();
    assert_eq!(f.ui.page, "account");
    // removed elsewhere while it is open
    f.ui.demo_step(|d| {
        d.drop("nc", false);
        d.out.push(("AccountsChanged", json!([])));
    });
    assert!(f.ui.page == "accounts" && f.sees("That account was removed."));
}

#[test]
fn removing() {
    let mut f = preset("remove-waiting");
    assert!(f.sees("Remove this account?") && f.sees("3 changes haven’t reached the server yet"));
    assert!(f.offers("Cancel") && f.offers("Keep a copy on this device"));
    f.does("Remove from this device");
    assert_eq!(asked(&mut f, "Remove"), [json!(["nc", false])]);
    assert!(f.ui.page == "accounts" && f.sees("reader@cloud.example.org was removed."));
    f.does("Wi-Fi").does("Accounts");
    assert!(!f.sees("was removed"), "said once");
    let mut f = Finger::at("accounts");
    f.size = (350.0, 441.0);
    f.look();
    super::preset::preset(&mut f.ui, "remove");
    assert!(f.ui.page == "acc-ask" && f.ui.sheet.is_none());
    f.size.1 = 3000.0;
    assert!(f.offers("Remove from this device") && f.offers("Keep a copy on this device"));
    f.does("Cancel");
    assert_eq!((f.ui.page.clone().as_str(), asked(&mut f, "Remove").len()), ("account", 0));
}

#[test]
fn the_lists() {
    let mut f = preset("versions");
    assert!(f.sees("team call") && f.sees("Changed "));
    f.does("Use this one");
    assert_eq!(asked(&mut f, "RestoreReplaced"), [json!(["nc", "v1"])]);
    let mut f = preset("refused-list");
    assert_eq!((f.of("item").len(), f.texts.iter().filter(|t| t.0 == "Personal · too large").count()), (2, 2));
    let mut f = preset("account-waiting");
    f.does("Waiting");
    assert_eq!((f.ui.page.clone().as_str(), f.of("item")), ("acc-waiting", vec!["Personal".to_string()]));
}

#[test]
fn a_file() {
    let mut f = preset("import");
    assert!(f.sees("In it") && f.sees("124 events") && !f.of("radio").is_empty());
    assert!(!f.of("radio").iter().any(|r| r.contains("ontact")), "only what takes events");
    f.does("Import");
    assert!(f.sees("120 added, 4 were already there"));
    let mut f = preset("import-bad");
    assert!(f.sees("Nothing was imported") && f.offers("Choose another file"));
    let mut f = Finger::at("accounts");
    f.ui.acc.chooser = false;
    assert!(!f.sees("Import a file"));
}

#[test]
fn a_service_that_lacks_something() {
    let with = |lacks: &[&'static str]| {
        let mut f = Finger::new();
        demo(&mut f).lacks = lacks.to_vec();
        f
    };
    let mut f = with(&["*"]);
    f.ui.go("accounts");
    assert!(f.sees(MISSING));
    demo(&mut f).lacks.clear();
    f.does("Try again");
    assert_eq!(f.of("acct").len(), 2);
    let mut f = with(&["ListReplaced", "GetRemovalInfo", "StartFlow"]);
    f.ui.go("accounts");
    super::preset::preset(&mut f.ui, "versions");
    assert!(f.sees("has no ListReplaced"));
    f.ui.go("account");
    f.does("Remove");
    assert!(f.ui.sheet.is_none() && f.sees("has no GetRemovalInfo"));
    f.does("Wi-Fi").does("Accounts").does("Add an account").does("Nextcloud").types("cloud.example.net").does("Continue");
    assert!(f.ui.page == "acc-address" && f.sees("has no StartFlow"));
    let mut f = with(&["ListCollections"]);
    f.ui.go("accounts");
    assert_eq!(f.of("acct").len(), 2);
}

#[test]
fn a_first_sync_counts_slowly() {
    let mut f = preset("every");
    let id = "nc";
    let at = |n| ("StatusChanged", json!([id, Status { progress_done: n, progress_total: 900, ..super::demo::status("syncing", &format!("Syncing… {n} of 900"), "") }]));
    f.ui.demo_step(|d| d.out.push(at(130)));
    f.ui.demo_step(|d| d.out.extend([at(140), at(150)]));
    assert_eq!(f.ui.acc.get(id).unwrap().status.progress_done, 130);
    assert_eq!(f.ui.acc.shown[id].1.as_ref().map(|s| s.progress_done), Some(150), "the newest waits");
    // the end of it does not
    f.ui.demo_step(|d| d.out.push(("StatusChanged", json!([id, super::demo::status("synced", "Synced just now", "sync-now")]))));
    assert_eq!(f.ui.acc.get(id).unwrap().status.state, "synced");
}

#[test]
fn the_keyboard_in_a_low_window() {
    let mut f = preset("dav-typing");
    f.size = (350.0, 441.0);
    assert_eq!((f.of("field").len(), f.of("acts").len()), (1, 1));
    f.ui.escape();
    assert_eq!((f.of("field").len(), purpose(&f)), (3, None));
}

#[test]
fn typing_with_an_input_method() {
    let mut f = login("example.org", "");
    let c = |text: &str, delete, preedit: &str| Compose { text: text.into(), delete, preedit: preedit.into() };
    assert!(f.ui.compose(c("mantel", 0, "")) && f.ui.compose(c("", 2, "")) && !f.ui.compose(c("", 0, "")));
    assert_eq!(f.ui.acc.pw, "mant");
    f.ui.escape();
    assert!(!f.ui.typing() && !f.ui.compose(c("x", 0, "")));
    assert_eq!((host_of("name@example.org"), host_of("https://a.b/x/")), ("example.org".into(), "a.b".into()));
}
