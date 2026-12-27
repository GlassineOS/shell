// SPDX-License-Identifier: GPL-2.0-or-later
//! Gestures, Storage and About with the system's updates.
use super::{choice, known, words};
use crate::blocks::*;
use crate::gestures::{tap_actions, ACTIONS};
use crate::system::{gb, size};
use crate::ui::{Sheet, Ui};

pub fn gestures(ui: &Ui, b: &mut Blocks) -> String {
    let row = |label: &str, sub: &str, opts: &[[&'static str; 3]], g: &'static str, icon: &'static str, title: String, key: &'static str|
        choice(ui, &title, label, sub, opts, ui.be.gestures.get(g), key, move |ui, v| ui.be.set_gesture(g, v)).icon(icon);
    add!(b, row("Two-finger tap", "Both fingers down and up together", &tap_actions(), "2 tap", "mouse", "Two fingers · tap".into(), "g2Tap"));
    let swipes = [
        ("Three fingers", [("up", "3 up", "swipe_up", "g3Up"), ("down", "3 down", "swipe_down", "g3Down"), ("left", "3 left", "swipe_left", "g3Left"), ("right", "3 right", "swipe_right", "g3Right")]),
        ("Four fingers", [("up", "4 up", "swipe_up", "g4Up"), ("down", "4 down", "swipe_down", "g4Down"), ("left", "4 left", "swipe_left", "g4Left"), ("right", "4 right", "swipe_right", "g4Right")]),
    ];
    for (fingers, l) in swipes {
        add!(b, Head::new(fingers, ""));
        for (way, g, icon, key) in l {
            let label = format!("Swipe {way}");
            let title = if ui.view.cw < 360.0 { label.clone() } else { format!("{fingers} · {way}") };
            add!(b, row(&label, "", &ACTIONS, g, icon, title, key));
        }
    }
    // an edge that does nothing leaves its touches to the apps; the icon shows the finger's way
    add!(b, Head::new("Edges", "One finger from the edge of the screen inward"));
    for (label, g, icon, key) in [("Top edge", "edge top", "swipe_down", "gEdgeTop"), ("Bottom edge", "edge bottom", "swipe_up", "gEdgeBottom"),
        ("Left edge", "edge left", "swipe_right", "gEdgeLeft"), ("Right edge", "edge right", "swipe_left", "gEdgeRight")] {
        add!(b, row(label, "", &ACTIONS, g, icon, label.into(), key));
    }
    "Gestures".into()
}

pub fn storage(ui: &Ui, b: &mut Blocks) -> String {
    let y = &ui.be.system;
    add!(b, Head::new("Space", if y.measured.is_empty() { "Measuring…".into() } else { format!("Measured at {}", y.measured) }));
    for (name, used, all) in &y.space {
        let pct = if *all > 0.0 { (used * 100.0 / all).round_ties_even() } else { 0.0 };
        add!(b, Meter { label: name.to_string(), sub: format!("{} used of {}", gb(*used), gb(*all)), val: format!("{pct} %"), pct });
    }
    if let Some(r) = y.update.as_ref().and_then(|u| u.restore.as_ref()) {
        let room = if r.bytes > 0.0 { size(r.bytes) } else { String::new() };
        add!(b, Head::new("Restore point", ""), Item { val: Some(room.clone()).filter(|r| !r.is_empty()),
            ..Item::new(format!("From {}", r.day), "The system, your added packages and settings as they were then. Your files are not part of it.").icon("history") });
        if r.usable {
            add!(b, Item::new(format!("Go back to {}", r.day), "Packages and system settings you changed since then are undone. Your files stay as they are now.")
                .button("Go back", |ui| ui.sheet_restore(true)));
        }
        if !r.pinned {
            let frees = if room.is_empty() { room } else { format!("Frees {room}. ") };
            add!(b, Item::new("Remove it", frees + "The next update makes a new one").button("Remove", |ui| ui.sheet_restore(false)));
        }
    }
    add!(b, Head::new("Largest folders in /home", ""));
    match &y.folders {
        None => add!(b, Note("Measuring the folders…".into())),
        Some(l) => for (name, bytes) in l {
            add!(b, Kv::new(name, gb(*bytes)));
        },
    }
    "Storage".into()
}

pub fn about(ui: &Ui, b: &mut Blocks) -> String {
    let y = &ui.be.system;
    if let Some(u) = &y.update {
        add!(b, Head::new("System update", ""), Kv::new("System", if u.version.is_empty() { "–" } else { &u.version }));
        if !u.since.is_empty() {
            add!(b, Kv::new("Installed", &u.since));
        }
        if u.staged {
            let v = if u.staged_version.is_empty() { String::new() } else { format!(" ({})", u.staged_version) };
            let how = if u.soft { "The apps close and the system starts again." } else { "The device restarts." };
            add!(b, Item { primary: true, ..Item::new(format!("Update ready{v}"), format!("Restart to install it. {how}")).icon("system_update").button("Restart to update", |ui| ui.be.restart()) },
                Item::new("Not now", "Removes the prepared update. You can get it again later").button("Don't install", |ui| ui.be.drop_update()));
        }
        let idle = y.busy.is_empty();
        let (words_, more) = u.status(y.busy);
        add!(b, Item::new(words_, more).icon("refresh").button_if("Check now", idle.then(|| act(|ui| ui.be.update("check")))));
        if u.lost_restore() {
            add!(b, Note("An old restore point was removed to make room. Your files and apps were not touched.".into()));
        }
        if idle && u.needs_room() {
            add!(b, Item::new("Make room", "See what takes the space").icon("hard_drive").button("Storage", |ui| ui.go("storage")));
        } else if idle && u.can_download() {
            add!(b, Item::new("Download and prepare it", "It installs the next time you restart").icon("download").button("Download", |ui| ui.be.update("install")));
        }
        add!(b, Segments::new("Updates", match y.mode.as_str() {
            "notify" => "The system looks for an update and tells you. Nothing downloads until you ask",
            "off" => "The system never looks by itself. You can check here",
            _ => "The system looks for an update by itself and prepares it. It installs the next time you restart",
        }, words(super::apps::UPDATES), known(super::apps::UPDATES, &y.mode), |ui, v| ui.be.set_update_mode(v)));
    }
    add!(b, Head::new("Device", ""));
    for (k, v) in &y.about {
        add!(b, Kv::new(*k, v));
    }
    "About".into()
}

impl Ui {
    /// back to the restore point, or without it
    fn sheet_restore(&mut self, back: bool) {
        let Some(day) = self.be.system.update.as_ref().and_then(|u| u.restore.as_ref()).map(|r| r.day.clone()) else { return };
        self.sheet = Some(if back {
            Sheet::new(format!("Go back to {day}?"), format!("The device restarts with the system, your added packages and settings as they were on {day}. What you changed since then is undone. Your files stay as they are now."))
                .ok("Go back and restart", |ui| ui.be.restore_back())
        } else {
            Sheet::new("Remove the restore point?", format!("You can’t go back to {day} after that. Your files, apps and settings are not touched.")).ok("Remove", |ui| ui.be.restore_remove())
        });
    }
}
