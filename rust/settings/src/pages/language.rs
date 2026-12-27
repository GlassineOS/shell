// SPDX-License-Identifier: GPL-2.0-or-later
//! The device's language (specs/028-languages).
use super::choice;
use crate::blocks::*;
use crate::language::Language;
use crate::packages::{Op, Then};
use crate::setup::data::LANGS;
use crate::ui::Ui;
use glassine_text::tr;

/// Alpine's package that brings the translations of the installed ones
const APPS: &str = "lang";

pub fn language(ui: &Ui, b: &mut Blocks) -> String {
    let l = &ui.be.language;
    add!(b, Head { list: true, ..Head::new(tr!("Language"), "") });
    for (code, name, _) in LANGS {
        let sub = if glassine_text::has(code) { "" } else { tr!("Apps only. The desktop stays English") };
        let formats = l.formats.clone();
        add!(b, Radio::new(name, sub, l.code == code, move |ui| ui.be.set_language(code, &formats)));
    }
    if l.changed {
        add!(b, Item::new(tr!("Restart the desktop"), tr!("Open apps and the rest of the desktop change then. Restarting closes the open apps"))
            .icon("restart_alt").button(tr!("Restart"), |ui| ui.be.restart_desktop()));
    }
    let mut opts = vec![["", tr!("As the language"), ""]];
    opts.extend(LANGS.iter().filter(|x| x.0 != l.code).map(|x| [x.0, x.1, ""]));
    let code = l.code.clone();
    add!(b, Head::new(tr!("Apps"), ""), choice(ui, tr!("Formats"), tr!("Formats"), tr!("How apps write dates, numbers and money"), &opts, &l.formats, "formats",
        move |ui, v| ui.be.set_language(&code, v)).icon("schedule"));
    if !l.code.starts_with("en") && !l.code.is_empty() && ui.be.packages.known() {
        if ui.be.packages.installed(APPS) {
            add!(b, Note(tr!("The apps’ own translations are installed. Flatpak apps get theirs with their next update.").into()));
        } else {
            add!(b, Item::new(tr!("Translations for apps"), tr!("Without them many installed apps stay English. Flatpak apps get theirs with their next update"))
                .icon("translate").button(tr!("Get"), |ui| ui.ask_change(Op::Install, APPS, Then::Nothing)));
        }
    }
    let native = Language::name(&l.code);
    if native.is_empty() {
        add!(b, Note(tr!("The language was set by hand to one this list doesn’t have.").into()));
    }
    tr!("Language").into()
}
