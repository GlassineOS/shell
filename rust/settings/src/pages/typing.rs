// SPDX-License-Identifier: GPL-2.0-or-later
//! Keyboard: the layouts, the suggestions and what they learned.
use super::{known, packages, words};
use crate::blocks::*;
use crate::packages::{Op, Then};
use crate::typing::{count, day, key_words, lang_name, words as n_words, Learned, LAYOUTS, MODEL_PKG};
use crate::ui::{Sheet, Ui};
use glassine_text::{m, tr, trn};

const ADDRESSES: &[(&str, &str)] = &[("off", m!("Off")), ("suggest", m!("Suggest")), ("learn", m!("Suggest & learn"))];

fn names(codes: &[String]) -> Vec<String> { codes.iter().map(|c| lang_name(c).to_string()).collect() }

/// a language's row with Install; `pkg` None: the package lists have none
fn install(ui: &Ui, label: String, parts: Vec<String>, code: &str, pkg: Option<&str>) -> Item {
    let Some(pkg) = pkg else { return Item::new(label, parts.join(" · ")).button_if(tr!("Install"), None) };
    packages::button(ui, label, parts.join(" · "), tr!("Install"), packages::ask(Op::Install, pkg, Then::Language(code.into())))
}

fn download(ui: &Ui, pkg: Option<&str>) -> Option<String> {
    pkg.map(|p| packages::amount(ui.be.packages.info(p).download)).filter(|d| !d.is_empty()).map(|d| tr!("Download {size}", size = d))
}

pub fn keyboard(ui: &Ui, b: &mut Blocks) -> String {
    let t = &ui.be.typing;
    add!(b, Head::new(tr!("On-screen keyboard layout"), ""), Radio::new(tr!("German"), "QWERTZ", t.german, |ui| ui.be.set_osk(true)),
        Radio::new(tr!("US English"), "QWERTY", !t.german, |ui| ui.be.set_osk(false)));
    // the layout's language has no dictionary, but there is one to install
    let (lay, dicts) = (t.layout_lang(), names(&t.dictionaries()));
    if let Some(pkg) = t.to_add(&ui.be.packages.names(MODEL_PKG)).into_iter().find(|a| a.0 == lay).and_then(|a| a.1) {
        let mut sub = vec![if dicts.is_empty() { tr!("Learned words only for now").into() } else { tr!("Suggestions in {languages} for now", languages = dicts.join(" · ")) }];
        sub.extend(download(ui, Some(&pkg)));
        add!(b, install(ui, tr!("No dictionary for {language}", language = lang_name(lay)), sub, lay, Some(&pkg)));
    }
    add!(b, Head::new(tr!("Hardware keyboard layout"), ""),
        Radio::new(tr!("As the on-screen keyboard"), if t.german { tr!("German") } else { tr!("US English") }, t.layout.is_empty(), |ui| ui.be.set_layout("")));
    for &(code, name, kind) in LAYOUTS {
        add!(b, Radio::new(glassine_text::tr(name), kind, t.layout == code, move |ui| ui.be.set_layout(code)));
    }
    let (auto, suggest, ink, learn) = (t.auto, t.suggest, t.handwriting, t.learn);
    let langs = if dicts.is_empty() { tr!("No dictionary · learned words only").into() } else { dicts.join(" · ") + &if dicts.len() > 1 { format!(" · {}", tr!("mixed in one row")) } else { String::new() } };
    add!(b, Head::new(tr!("Behaviour"), ""),
        Toggle::new(tr!("Show on text focus"), tr!("Opens when a text field is tapped, unless a keyboard is connected"), auto, move |ui| ui.be.set_osk_auto(!auto)),
        Head::new(tr!("Typing"), ""),
        Toggle::new(tr!("Suggestions"), tr!("Three words above the keys, from the text before the cursor"), suggest, move |ui| ui.be.set_suggest(!suggest)),
        Item { sum: Some(if dicts.is_empty() { tr!("Learned words only").into() } else { dicts.join(", ") }), ..Item::new(tr!("Suggestion languages"), langs).icon("translate").goes("kb-langs") },
        Segments::new(tr!("Email & web addresses"), match t.addresses.as_str() {
            "off" => tr!("No suggestions in these fields"),
            "learn" => tr!("Learned like any other field"),
            _ => tr!("Suggestions, but nothing typed there is learned"),
        }, words(ADDRESSES), known(ADDRESSES, &t.addresses), |ui, v| ui.be.set_addresses(v)),
        Toggle::new(tr!("Handwriting"), tr!("A pen tap on an empty field lays a sheet of paper over it"), ink, move |ui| ui.be.set_handwriting(!ink)),
        Toggle::new(tr!("Learn as I go"), tr!("New words and corrected handwriting, kept on this device only"), learn, move |ui| ui.be.set_learn(!learn)));
    let ((n, gone), samples) = (t.learned.counts(), t.samples.map_or(0, |s| s.0));
    let bad = matches!(t.learned, Learned::Failed(_));
    let sub = match &t.learned {
        Learned::Failed(e) => e.clone(),
        Learned::Unread => tr!("Reading…").into(),
        _ if n > 0 => count(n) + &if gone > 0 { format!(" · {}", tr!("{n} removed", n = gone)) } else { String::new() },
        _ if gone > 0 => tr!("{n} removed", n = gone),
        _ => tr!("None yet").into(),
    };
    let mut what = vec![trn!(n, "{n} word", "{n} words")];
    what.extend(t.samples.map(|_| trn!(samples, "{n} handwriting sample", "{n} handwriting samples")));
    if gone > 0 {
        what.push(tr!("{n} removed", n = gone));
    }
    let some = n + gone + samples > 0;
    add!(b, Item::new(tr!("Learned words"), sub).icon("menu_book").goes("kb-words"),
        Item::new(tr!("Erase what was learned"), if some { what.join(" · ") } else { tr!("Nothing learned").into() }).button_if(tr!("Erase"), (some && !bad).then(|| act(|ui| ui.sheet_forget_words(true)))));
    if let Some(n) = t.samples.map(|s| s.1).filter(|n| *n > 0) {
        add!(b, Note(trn!(n, "Handwriting of {n} other writer is kept in the Handwriting samples app, and removed there.", "Handwriting of {n} other writers is kept in the Handwriting samples app, and removed there.")));
    }
    if !t.shortcuts.is_empty() {
        add!(b, Head::new(tr!("Keyboard shortcuts"), tr!("With a connected keyboard")));
        for (keys, what) in &t.shortcuts {
            add!(b, Kv::new(key_words(what), key_words(keys)));
        }
    }
    tr!("Keyboard").into()
}

pub fn languages(ui: &Ui, b: &mut Blocks) -> String {
    let t = &ui.be.typing;
    packages::status(ui, b);
    add!(b, Note(tr!("Suggestions come from every language that is on, in one row, leaning to the language you are writing in. A word you pick or type is learned into its language.").into()));
    if t.dictionaries().is_empty() {
        add!(b, Note(if t.models.is_empty() {
            tr!("No language that is on has a dictionary, so suggestions come only from learned words. Install one below.")
        } else {
            tr!("No language that is on has a dictionary, so suggestions come only from learned words. Install one below or turn on an installed one.")
        }.into()));
    }
    add!(b, Head { list: true, ..Head::new(tr!("On the keyboard"), "") });
    for (code, n, on) in t.switches() {
        let name = lang_name(&code).to_string();
        add!(b, Toggle::new(name, n_words(n), on, move |ui| ui.be.toggle_lang(&code)));
    }
    if t.models.is_empty() {
        add!(b, Note(tr!("No language is installed yet.").into()));
    }
    add!(b, Head { list: true, ..Head::new(tr!("Add a language"), "") });
    let more = t.to_add(&ui.be.packages.names(MODEL_PKG));
    if more.is_empty() {
        add!(b, Note(tr!("No other language in the package lists. Check for updates in Packages to read them again.").into()));
    }
    for (code, pkg, why) in more {
        let mut sub: Vec<String> = (!why.is_empty()).then(|| why.to_string()).into_iter().collect();
        match download(ui, pkg.as_deref()) {
            Some(d) => sub.push(d),
            None if !why.is_empty() => sub.push(if pkg.is_some() { tr!("Install for suggestions") } else { tr!("Not in the package lists") }.into()),
            None => {}
        }
        add!(b, install(ui, lang_name(&code).into(), sub, &code, pkg.as_deref()));
    }
    add!(b, Item::new(tr!("All keyboard languages"), tr!("In Packages, where installed ones can also be removed")).icon("deployed_code")
        .opens(|ui| ui.pkg_search_for(MODEL_PKG.trim_end_matches('-'))));
    tr!("Languages").into()
}

pub fn learned(ui: &Ui, b: &mut Blocks) -> String {
    let t = &ui.be.typing;
    add!(b, Note(tr!("Words the keyboard learned from your typing, kept on this device only. Hold a word in the suggestions to remove it. The folder holds them in a plain text file you can edit.").into()));
    let bad = matches!(t.learned, Learned::Failed(_));
    let (n, gone) = t.learned.counts();
    match &t.learned {
        Learned::Failed(e) => {
            add!(b, Head::new(tr!("Learned words"), ""), Note(e.clone()));
            if t.dir_there {
                add!(b, Note(tr!("If the file was edited by hand, its first line must stay as it was: glassine-words, the version and a number.").into()));
            }
        }
        Learned::Unread => add!(b, Head::new(tr!("Learned words"), ""), Note(tr!("Reading the learned words…").into())),
        Learned::Words { .. } => {
            let (rows, last) = t.by_lang();
            add!(b, Head::new(tr!("Learned words"), if n > 0 { count(n) } else { String::new() }));
            for (code, n) in &rows {
                add!(b, Kv::new(lang_name(code), count(*n)));
            }
            if rows.len() > 1 {
                add!(b, Kv::new(tr!("In all"), count(n)));
            }
            add!(b, Kv::new(tr!("Removed"), count(gone)), Kv::new(tr!("Last learned"), last.map_or(tr!("Nothing yet").into(), day)));
        }
    }
    add!(b, Head::new(tr!("Word folder"), ""));
    if t.dir.is_empty() || !t.dir_there {
        add!(b, Note(tr!("No words are learned yet. Their folder is made when the first word is learned.").into()));
    } else if t.opener {
        add!(b, Item::new(tr!("Open the word folder"), t.dir_shown()).icon("folder").opens(|ui| ui.be.open_words()));
    } else {
        let dir = t.dir.clone();
        add!(b, Item::new(tr!("Word folder"), &t.dir).button(if ui.copied == t.dir { tr!("Copied") } else { tr!("Copy") }, move |ui| ui.put(&dir)),
            Note(tr!("Nothing on this system opens folders. The words are in the file “words” there; a text editor opens it.").into()));
    }
    let some = t.dir_there && !bad && n + gone > 0;
    let sub = if some { tr!("The learned words and the removed list") } else if bad && t.dir_there { tr!("The learned words can’t be read") } else { tr!("Nothing learned") };
    add!(b, Head::new(tr!("Forget"), ""), Item::new(tr!("Forget all learned words"), sub).button_if(tr!("Forget"), some.then(|| act(|ui| ui.sheet_forget_words(false)))));
    tr!("Words").into()
}

impl Ui {
    /// `ink`: the handwriting samples too
    fn sheet_forget_words(&mut self, ink: bool) {
        let (title, ok) = if ink { (tr!("Erase what was learned?"), tr!("Erase")) } else { (tr!("Forget all learned words?"), tr!("Forget")) };
        self.sheet = Some(Sheet::new(title, tr!("The learned words and the list of removed words are deleted from this device. Removed words can be suggested again. This can’t be undone."))
            .ok(ok, move |ui| ui.be.forget_words(ink)));
    }
}
