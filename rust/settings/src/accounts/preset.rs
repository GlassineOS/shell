// SPDX-License-Identifier: GPL-2.0-or-later
//! `--acc NAME`: Accounts in one of the states of the design's boards, with the sample's service.
use super::demo::Demo;
use super::{Ask, What, F};
use crate::ui::Ui;

fn typed(ui: &mut Ui, other: bool, addr: &str, login: Option<(&str, &str)>, focus: Option<F>) {
    let (user, pw) = login.unwrap_or_default();
    (ui.acc.other, ui.acc.addr, ui.acc.user, ui.acc.pw) = (other, addr.into(), user.into(), pw.into());
    ui.go("acc-address");
    ui.acc.focus = focus;
}

fn flow(ui: &mut Ui, other: bool, addr: &str, pw: &str) {
    typed(ui, other, addr, other.then_some(("club", pw)), None);
    ui.acc_proceed();
}

/// only the main account, in that status
fn one(ui: &mut Ui, state: &str) {
    ui.demo_step(|d| d.one(state));
    ui.acc_load();
    ui.acc_open("nc");
}

pub fn preset(ui: &mut Ui, name: &str) {
    const PW: &str = "mantel-ruby-4";
    ui.acc_ensure();
    let step = |ui: &mut Ui| ui.demo_step(Demo::advance);
    let steps = |ui: &mut Ui, addr: &str| {
        flow(ui, false, addr, "");
        step(ui);
        ui.demo_step(Demo::grant);
        step(ui);
    };
    match name {
        "none" | "every" => {
            ui.demo_step(|d| if name == "every" { d.every() } else { ["nc", "club"].iter().for_each(|a| d.drop(a, false)) });
            ui.acc_load();
            ui.go("accounts");
        }
        "removed" => {
            ui.acc.ask = Some(Ask { aid: "nc".into(), name: "reader@cloud.example.org".into(), what: What::Remove { waiting: 0 } });
            ui.acc_answer(false);
        }
        "kind" => ui.acc_add(),
        "nc" => typed(ui, false, "", None, None),
        "nc-typing" => typed(ui, false, "cloud.example.org", None, Some(F::Addr)),
        "exists" => steps(ui, "cloud.example.org"),
        "dav" => typed(ui, true, "", None, None),
        "dav-typing" => typed(ui, true, "example.org", Some(("club", PW)), Some(F::Pw)),
        "dav-addr-typing" => typed(ui, true, "example.org", None, Some(F::Addr)),
        "http" => flow(ui, true, "http://example.org", PW),
        "finding" => flow(ui, true, "example.org", PW),
        "notfound" | "other-host" | "cert" => {
            flow(ui, true, match name { "notfound" => "nothing.example.org", "cert" => "self.example.org", _ => "example.net" }, PW);
            step(ui);
        }
        "refused" => {
            flow(ui, true, "example.org", "wrong");
            step(ui);
            step(ui);
            ui.acc.pw = PW.into();
        }
        "browser" | "browser-link" | "browser-timeout" | "browser-none" => {
            ui.demo_step(|d| d.browser = name != "browser-none");
            flow(ui, false, "cloud.example.net", "");
            step(ui);
            ui.acc.link |= name == "browser-link";
            if name == "browser-timeout" {
                ui.demo_step(|d| d.put("timed-out", "Nobody signed in within 20 minutes."));
            }
        }
        "choose" | "leaves" | "leaves-copy" | "adding" => {
            steps(ui, "cloud.example.net");
            if name != "choose" {
                ui.acc_choose();
                ui.acc.copy = name == "leaves-copy";
            }
            if name == "adding" {
                ui.acc_confirm();
            }
        }
        "failed" => {
            flow(ui, true, "example.org", PW);
            ui.demo_step(|d| d.put("failed", "The account couldn't be added: the store didn't make the collection (507)."));
        }
        "password" => {
            ui.demo_step(|d| {
                d.one("signin");
                d.accounts[0].kind = "other".into();
            });
            ui.acc_load();
            ui.acc_sign_in("nc", "accounts");
            step(ui);
        }
        "remove" | "remove-waiting" | "turn-off" => {
            one(ui, if name == "remove-waiting" { "waiting" } else { "synced" });
            match ui.acc.one().and_then(|a| a.remote_collections.iter().find(|r| r.name == "Work")).cloned() {
                Some(r) if name == "turn-off" => ui.acc_toggle(&r),
                _ => ui.acc_ask_remove(),
            }
        }
        "versions" | "refused-list" | "waiting-list" => {
            let (state, page) = match name { "versions" => ("two", "acc-versions"), "refused-list" => ("notkept", "acc-refused"), _ => ("waiting", "acc-waiting") };
            one(ui, state);
            ui.acc_list(page);
        }
        "import" | "import-done" | "import-bad" => {
            if name == "import-bad" {
                ui.demo_step(|d| d.next_file = "/tmp/demo/members-bad.vcf".into());
            }
            ui.acc_import();
            if name == "import-done" {
                ui.acc_do_import();
            }
        }
        _ => match name.strip_prefix("account-") { Some(state) => one(ui, state), None => ui.go("accounts") },
    }
}
