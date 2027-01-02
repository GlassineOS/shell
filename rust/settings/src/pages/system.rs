// SPDX-License-Identifier: GPL-2.0-or-later
//! Gestures, Storage and About with the system's updates.
use super::{choice, known, words};
use crate::blocks::*;
use crate::gestures::{tap_actions, ACTIONS};
use crate::system::{gb, size};
use crate::ui::{Sheet, Ui};
use glassine_text::{m, tr};

pub fn gestures(ui: &Ui, b: &mut Blocks) -> String {
    let row = |label: &str, sub: &str, opts: &[[&'static str; 3]], g: &'static str, icon: &'static str, title: String, key: &'static str|
        choice(ui, &title, label, sub, opts, ui.be.gestures.get(g), key, move |ui, v| ui.be.set_gesture(g, v)).icon(icon);
    add!(b, row(tr!("Two-finger tap"), tr!("Both fingers down and up together"), &tap_actions(2), "2 tap", "mouse", tr!("Two fingers · tap").into(), "g2Tap"));
    // (only what its touchscreen or touchpad can tell apart)
    let most = crate::device::device().fingers;
    if most >= 5 {
        add!(b, row(tr!("Five-finger tap"), tr!("The whole hand down and up together"), &tap_actions(5), "5 tap", "touch_app", tr!("Five fingers · tap").into(), "g5Tap"));
    }
    let swipes = [
        (m!("Three fingers"), [(m!("Swipe up"), m!("Three fingers · up"), "3 up", "swipe_up", "g3Up"), (m!("Swipe down"), m!("Three fingers · down"), "3 down", "swipe_down", "g3Down"),
            (m!("Swipe left"), m!("Three fingers · left"), "3 left", "swipe_left", "g3Left"), (m!("Swipe right"), m!("Three fingers · right"), "3 right", "swipe_right", "g3Right")]),
        (m!("Four fingers"), [(m!("Swipe up"), m!("Four fingers · up"), "4 up", "swipe_up", "g4Up"), (m!("Swipe down"), m!("Four fingers · down"), "4 down", "swipe_down", "g4Down"),
            (m!("Swipe left"), m!("Four fingers · left"), "4 left", "swipe_left", "g4Left"), (m!("Swipe right"), m!("Four fingers · right"), "4 right", "swipe_right", "g4Right")]),
    ];
    for (_, (fingers, l)) in (3..).zip(swipes).filter(|s| s.0 <= most) {
        add!(b, Head::new(tr(fingers), ""));
        for (label, title, g, icon, key) in l {
            let title = tr(if ui.view.cw < 360.0 { label } else { title }).to_string();
            add!(b, row(tr(label), "", &ACTIONS, g, icon, title, key));
        }
    }
    // an edge that does nothing leaves its touches to the apps; the icon shows the finger's way
    add!(b, Head::new(tr!("Edges"), tr!("One finger from the edge of the screen inward")));
    for (label, g, icon, key) in [(m!("Top edge"), "edge top", "swipe_down", "gEdgeTop"), (m!("Bottom edge"), "edge bottom", "swipe_up", "gEdgeBottom"),
        (m!("Left edge"), "edge left", "swipe_right", "gEdgeLeft"), (m!("Right edge"), "edge right", "swipe_left", "gEdgeRight")] {
        add!(b, row(tr(label), "", &ACTIONS, g, icon, tr(label).into(), key));
    }
    tr!("Gestures").into()
}

pub fn storage(ui: &Ui, b: &mut Blocks) -> String {
    let y = &ui.be.system;
    add!(b, Head::new(tr!("Space"), if y.measured.is_empty() { tr!("Measuring…").into() } else { tr!("Measured at {time}", time = y.measured) }));
    for (name, used, all) in &y.space {
        let pct = if *all > 0.0 { (used * 100.0 / all).round_ties_even() } else { 0.0 };
        add!(b, Meter { label: tr(name).to_string(), sub: tr!("{used} used of {all}", used = gb(*used), all = gb(*all)), val: format!("{pct} %"), pct });
    }
    if let Some(r) = y.update.as_ref().and_then(|u| u.restore.as_ref()) {
        let room = if r.bytes > 0.0 { size(r.bytes) } else { String::new() };
        // (no day: the records don't say when it was in use)
        let from = if r.day.is_empty() { tr!("From the last update").into() } else { tr!("From {day}", day = r.day) };
        add!(b, Head::new(tr!("Restore point"), ""), Item { val: Some(room.clone()).filter(|r| !r.is_empty()),
            ..Item::new(from, tr!("The system, your added packages and settings as they were then. Your files are not part of it.")).icon("history") });
        if r.usable {
            let back = if r.day.is_empty() { tr!("Go back to the last update").into() } else { tr!("Go back to {day}", day = r.day) };
            add!(b, Item::new(back, tr!("Packages and system settings you changed since then are undone. Your files stay as they are now."))
                .button(tr!("Go back"), |ui| ui.sheet_restore(true)));
        }
        if !r.pinned {
            let frees = if room.is_empty() { tr!("The next update makes a new one").into() } else { tr!("Frees {room}. The next update makes a new one", room = room) };
            add!(b, Item::new(tr!("Remove it"), frees).button(tr!("Remove"), |ui| ui.sheet_restore(false)));
        }
    }
    add!(b, Head::new(tr!("Largest folders in /home"), ""));
    match &y.folders {
        None => add!(b, Note(tr!("Measuring the folders…").into())),
        Some(l) => for (name, bytes) in l {
            add!(b, Kv::new(name, gb(*bytes)));
        },
    }
    tr!("Storage").into()
}

pub fn about(ui: &Ui, b: &mut Blocks) -> String {
    let y = &ui.be.system;
    if let Some(u) = &y.update {
        add!(b, Head::new(tr!("System update"), ""), Kv::new(tr!("System"), if u.version.is_empty() { "–" } else { &u.version }));
        if !u.since.is_empty() {
            add!(b, Kv::new(tr!("Installed"), &u.since));
        }
        if u.staged {
            let ready = if u.staged_version.is_empty() { tr!("Update ready").into() } else { tr!("Update ready ({version})", version = u.staged_version) };
            let how = if u.soft { tr!("Restart to install it. The apps close and the system starts again.") } else { tr!("Restart to install it. The device restarts.") };
            add!(b, Item { primary: true, ..Item::new(ready, how).icon("system_update").button(tr!("Restart to update"), |ui| ui.be.restart()) },
                Item::new(tr!("Not now"), tr!("Removes the prepared update. You can get it again later")).button(tr!("Don't install"), |ui| ui.be.drop_update()));
        }
        let idle = y.busy.is_empty();
        let (words_, more) = u.status(y.busy);
        add!(b, Item::new(words_, more).icon("refresh").button_if(tr!("Check now"), idle.then(|| act(|ui| ui.be.update("check")))));
        if u.lost_restore() {
            add!(b, Note(tr!("An old restore point was removed to make room. Your files and apps were not touched.").into()));
        }
        if idle && u.needs_room() {
            add!(b, Item::new(tr!("Make room"), tr!("See what takes the space")).icon("hard_drive").button(tr!("Storage"), |ui| ui.go("storage")));
        } else if idle && u.can_download() {
            add!(b, Item::new(tr!("Download and prepare it"), tr!("It installs the next time you restart")).icon("download").button(tr!("Download"), |ui| ui.be.update("install")));
        }
        add!(b, Segments::new(tr!("Updates"), match y.mode.as_str() {
            "notify" => tr!("The system looks for an update and tells you. Nothing downloads until you ask"),
            "off" => tr!("The system never looks by itself. You can check here"),
            _ => tr!("The system looks for an update by itself and prepares it. It installs the next time you restart"),
        }, words(super::apps::UPDATES), known(super::apps::UPDATES, &y.mode), |ui, v| ui.be.set_update_mode(v)));
    }
    add!(b, Head::new(tr!("Device"), ""));
    for (k, v) in &y.about {
        add!(b, Kv::new(tr(k), v));
    }
    if ui.be.dev.here {
        let d = &ui.be.dev;
        let now = match (d.usb == Some(true), d.wifi) { (true, true) => tr!("On, over USB and Wi-Fi"), (true, false) => tr!("On, over USB"), (false, true) => tr!("On, over Wi-Fi"), _ => tr!("Off") };
        add!(b, Item::new(tr!("Developer access"), now).icon("terminal").goes("developer"));
    }
    tr!("About").into()
}

impl Ui {
    /// back to the restore point, or without it
    fn sheet_restore(&mut self, back: bool) {
        let Some(day) = self.be.system.update.as_ref().and_then(|u| u.restore.as_ref()).map(|r| r.day.clone()) else { return };
        self.sheet = Some(if back {
            let (title, body) = if day.is_empty() {
                (tr!("Go back to the last update?").into(), tr!("The device restarts with the system, your added packages and settings as they were on the last update. What you changed since then is undone. Your files stay as they are now.").into())
            } else {
                (tr!("Go back to {day}?", day = day), tr!("The device restarts with the system, your added packages and settings as they were on {day}. What you changed since then is undone. Your files stay as they are now.", day = day))
            };
            Sheet::new(title, body).ok(tr!("Go back and restart"), |ui| ui.be.restore_back())
        } else {
            let body = if day.is_empty() {
                tr!("You can’t go back to the last update after that. Your files, apps and settings are not touched.").into()
            } else {
                tr!("You can’t go back to {day} after that. Your files, apps and settings are not touched.", day = day)
            };
            Sheet::new(tr!("Remove the restore point?"), body).ok(tr!("Remove"), |ui| ui.be.restore_remove())
        });
    }
}
