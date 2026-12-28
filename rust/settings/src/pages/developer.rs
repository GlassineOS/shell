// SPDX-License-Identifier: GPL-2.0-or-later
//! Developer access: other computers that may log in (specs/031-developer-access).
use crate::blocks::*;
use crate::developer::Here;
use crate::ui::{Sheet, Ui};
use glassine_text::tr;

/// the key a computer usually has
const KEY: &str = "~/.ssh/id_ed25519";

fn command(addr: &str) -> String { format!("ssh root@{addr}") }

pub fn access(ui: &Ui, b: &mut Blocks) -> String {
    let d = &ui.be.dev;
    if let Some(on) = d.usb {
        let sub = if !on { tr!("With a cable to the computer").into() } else if d.usb_addr.is_empty() { tr!("Starting…").into() } else { command(&d.usb_addr) };
        add!(b, Toggle::new(tr!("Over USB"), sub, on, move |ui| ui.be.dev_do(if on { "usb off" } else { "usb on" })));
    }
    let on = d.wifi;
    let sub = match d.place {
        Here::Offline => tr!("Not connected to Wi-Fi").into(),
        Here::Open => tr!("Not in an open network: anyone can imitate it").into(),
        _ if !on => tr!("Only in the network you turn it on in").into(),
        Here::Other => tr!("Off in {network}", network = d.network),
        Here::Ok if d.wifi_addr.is_empty() => tr!("Starting…").into(),
        Here::Ok => command(&d.wifi_addr),
    };
    add!(b, Toggle::new(tr!("Over Wi-Fi"), sub, on, move |ui| ui.be.dev_do(if on { "wifi off" } else { "wifi on" })));
    if on {
        if d.place == Here::Other {
            add!(b, Item::new(tr!("A new network"), tr!("You turned it on in another network")).icon("wifi").button(tr!("Allow here"), |ui| ui.be.dev_do("wifi here")));
        }
        let keep = d.keep;
        add!(b, Toggle::new(tr!("Stay on after a restart"), tr!("Otherwise Wi-Fi access ends with the next restart"), keep, move |ui| ui.be.dev_do(if keep { "wifi keep off" } else { "wifi keep on" })));
    }
    if d.on() || !d.computers.is_empty() {
        add!(b, Head::new(tr!("Approved computers"), ""));
        for c in &d.computers {
            let (finger, name) = (c.finger.clone(), c.name.clone());
            let label = if name.is_empty() { tr!("Computer").to_string() } else { name.clone() };
            add!(b, Item::new(label, &c.finger).icon("computer").button(tr!("Remove"), move |ui| ui.sheet_remove_computer(&finger, &name)));
        }
        if d.computers.is_empty() {
            add!(b, Note(tr!("None yet. Nobody can log in.").into()));
        }
    }
    if d.on() {
        add!(b, Button::new(tr!("Add a computer"), "add", false, |ui| ui.go("developer-add")));
    }
    add!(b, Note(tr!("An approved computer has full control of this device and can read everything on it. It can’t connect while the device sleeps.").into()));
    if d.on() && !d.device.is_empty() {
        add!(b, Head::new(tr!("This device’s fingerprint"), ""), Note(d.device.clone()));
    }
    tr!("Developer").into()
}

pub fn add(ui: &Ui, b: &mut Blocks) -> String {
    let d = &ui.be.dev;
    for c in &d.offers {
        let (yes, no) = (c.finger.clone(), c.finger.clone());
        add!(b, Head::new(tr!("A new computer"), ""), Note(format!("{}\n{}", c.name, c.finger)),
            Button::new(tr!("Allow"), "check", true, move |ui| ui.be.dev_do(&format!("allow {yes}"))),
            Button::new(tr!("Don’t allow"), "remove", false, move |ui| ui.be.dev_do(&format!("deny {no}"))));
    }
    if d.offers.is_empty() {
        add!(b, Head::new(tr!("Connect from the computer"), if d.waiting { tr!("Waiting…") } else { "" }));
        if !d.addr().is_empty() {
            // (this key and no other: an agent would offer all it has, and the first one would show up here)
            add!(b, Note(format!("ssh -i {KEY} -o IdentitiesOnly=yes root@{}", d.addr())));
        }
        add!(b, Note(tr!("The computer appears here when it connects. Leave this page open.").into()));
    } else {
        add!(b, Note(tr!("Allow it only if the computer shows the same fingerprint. This command shows it there:").into()));
    }
    add!(b, Note(format!("ssh-keygen -lf {KEY}.pub")));
    tr!("Add a computer").into()
}

impl Ui {
    fn sheet_remove_computer(&mut self, finger: &str, name: &str) {
        let args = format!("remove {finger}");
        self.sheet = Some(Sheet::new(tr!("Remove this computer?"), tr!("{name} can’t log in any more. Open connections end.", name = if name.is_empty() { finger } else { name }))
            .ok(tr!("Remove"), move |ui| ui.be.dev_do(&args)));
    }
}
