// SPDX-License-Identifier: GPL-2.0-or-later
//! Keyboard: the layouts, the suggestions and what they learned.
use super::{known, packages, words};
use crate::blocks::*;
use crate::packages::{Op, Then};
use crate::typing::{count, day, lang_name, words as n_words, Learned, LAYOUTS, MODEL_PKG};
use crate::ui::{Sheet, Ui};

const ADDRESSES: &[(&str, &str)] = &[("off", "Off"), ("suggest", "Suggest"), ("learn", "Suggest & learn")];

fn s(n: usize) -> &'static str { if n == 1 { "" } else { "s" } }
fn names(codes: &[String]) -> Vec<String> { codes.iter().map(|c| lang_name(c).to_string()).collect() }

/// a language's row with Install; `pkg` None: the package lists have none
fn install(ui: &Ui, label: String, parts: Vec<String>, code: &str, pkg: Option<&str>) -> Item {
    let Some(pkg) = pkg else { return Item::new(label, parts.join(" · ")).button_if("Install", None) };
    packages::button(ui, label, parts.join(" · "), "Install", packages::ask(Op::Install, pkg, Then::Language(code.into())))
}

fn download(ui: &Ui, pkg: Option<&str>) -> Option<String> {
    pkg.map(|p| packages::amount(ui.be.packages.info(p).download)).filter(|d| !d.is_empty()).map(|d| format!("Download {d}"))
}

pub fn keyboard(ui: &Ui, b: &mut Blocks) -> String {
    let t = &ui.be.typing;
    add!(b, Head::new("On-screen keyboard layout", ""), Radio::new("German", "QWERTZ", t.german, |ui| ui.be.set_osk(true)),
        Radio::new("US English", "QWERTY", !t.german, |ui| ui.be.set_osk(false)));
    // the layout's language has no dictionary, but there is one to install
    let (lay, dicts) = (t.layout_lang(), names(&t.dictionaries()));
    if let Some(pkg) = t.to_add(&ui.be.packages.names(MODEL_PKG)).into_iter().find(|a| a.0 == lay).and_then(|a| a.1) {
        let mut sub = vec![if dicts.is_empty() { "Learned words only for now".into() } else { format!("Suggestions in {} for now", dicts.join(" · ")) }];
        sub.extend(download(ui, Some(&pkg)));
        add!(b, install(ui, format!("No dictionary for {}", lang_name(lay)), sub, lay, Some(&pkg)));
    }
    add!(b, Head::new("Hardware keyboard layout", ""),
        Radio::new("As the on-screen keyboard", if t.german { "German" } else { "US English" }, t.layout.is_empty(), |ui| ui.be.set_layout("")));
    for &(code, name, kind) in LAYOUTS {
        add!(b, Radio::new(name, kind, t.layout == code, move |ui| ui.be.set_layout(code)));
    }
    let (auto, suggest, ink, learn) = (t.auto, t.suggest, t.handwriting, t.learn);
    let langs = if dicts.is_empty() { "No dictionary · learned words only".into() } else { dicts.join(" · ") + if dicts.len() > 1 { " · mixed in one row" } else { "" } };
    add!(b, Head::new("Behaviour", ""),
        Toggle::new("Show on text focus", "Opens when a text field is tapped, unless a keyboard is connected", auto, move |ui| ui.be.set_osk_auto(!auto)),
        Head::new("Typing", ""),
        Toggle::new("Suggestions", "Three words above the keys, from the text before the cursor", suggest, move |ui| ui.be.set_suggest(!suggest)),
        Item { sum: Some(if dicts.is_empty() { "Learned words only".into() } else { dicts.join(", ") }), ..Item::new("Suggestion languages", langs).icon("translate").goes("kb-langs") },
        Segments::new("Email & web addresses", match t.addresses.as_str() {
            "off" => "No suggestions in these fields",
            "learn" => "Learned like any other field",
            _ => "Suggestions, but nothing typed there is learned",
        }, words(ADDRESSES), known(ADDRESSES, &t.addresses), |ui, v| ui.be.set_addresses(v)),
        Toggle::new("Handwriting", "A pen tap on an empty field lays a sheet of paper over it", ink, move |ui| ui.be.set_handwriting(!ink)),
        Toggle::new("Learn as I go", "New words and corrected handwriting, kept on this device only", learn, move |ui| ui.be.set_learn(!learn)));
    let ((n, gone), samples) = (t.learned.counts(), t.samples.map_or(0, |s| s.0));
    let bad = matches!(t.learned, Learned::Failed(_));
    let sub = match &t.learned {
        Learned::Failed(e) => e.clone(),
        Learned::Unread => "Reading…".into(),
        _ if n > 0 => count(n) + &if gone > 0 { format!(" · {gone} removed") } else { String::new() },
        _ if gone > 0 => format!("{gone} removed"),
        _ => "None yet".into(),
    };
    let mut what = vec![format!("{n} word{}", s(n))];
    what.extend(t.samples.map(|_| format!("{samples} handwriting sample{}", s(samples))));
    if gone > 0 {
        what.push(format!("{gone} removed"));
    }
    let some = n + gone + samples > 0;
    add!(b, Item::new("Learned words", sub).icon("menu_book").goes("kb-words"),
        Item::new("Erase what was learned", if some { what.join(" · ") } else { "Nothing learned".into() }).button_if("Erase", (some && !bad).then(|| act(|ui| ui.sheet_forget_words(true)))));
    if let Some(n) = t.samples.map(|s| s.1).filter(|n| *n > 0) {
        add!(b, Note(format!("Handwriting of {n} other writer{} is kept in the Handwriting samples app, and removed there.", s(n))));
    }
    if !t.shortcuts.is_empty() {
        add!(b, Head::new("Keyboard shortcuts", "With a connected keyboard"));
        for (keys, what) in &t.shortcuts {
            add!(b, Kv::new(what, keys));
        }
    }
    "Keyboard".into()
}

pub fn languages(ui: &Ui, b: &mut Blocks) -> String {
    let t = &ui.be.typing;
    packages::status(ui, b);
    add!(b, Note("Suggestions come from every language that is on, in one row, leaning to the language you are writing in. A word you pick or type is learned into its language.".into()));
    if t.dictionaries().is_empty() {
        add!(b, Note(format!("No language that is on has a dictionary, so suggestions come only from learned words. Install one below{}.",
            if t.models.is_empty() { "" } else { " or turn on an installed one" })));
    }
    add!(b, Head { list: true, ..Head::new("On the keyboard", "") });
    for (code, n, on) in t.switches() {
        let name = lang_name(&code).to_string();
        add!(b, Toggle::new(name, n_words(n), on, move |ui| ui.be.toggle_lang(&code)));
    }
    if t.models.is_empty() {
        add!(b, Note("No language is installed yet.".into()));
    }
    add!(b, Head { list: true, ..Head::new("Add a language", "") });
    let more = t.to_add(&ui.be.packages.names(MODEL_PKG));
    if more.is_empty() {
        add!(b, Note("No other language in the package lists. Check for updates in Packages to read them again.".into()));
    }
    for (code, pkg, why) in more {
        let mut sub: Vec<String> = (!why.is_empty()).then(|| why.to_string()).into_iter().collect();
        match download(ui, pkg.as_deref()) {
            Some(d) => sub.push(d),
            None if !why.is_empty() => sub.push(if pkg.is_some() { "Install for suggestions" } else { "Not in the package lists" }.into()),
            None => {}
        }
        add!(b, install(ui, lang_name(&code).into(), sub, &code, pkg.as_deref()));
    }
    add!(b, Item::new("All keyboard languages", "In Packages, where installed ones can also be removed").icon("deployed_code")
        .opens(|ui| ui.pkg_search_for(MODEL_PKG.trim_end_matches('-'))));
    "Languages".into()
}

pub fn learned(ui: &Ui, b: &mut Blocks) -> String {
    let t = &ui.be.typing;
    add!(b, Note("Words the keyboard learned from your typing, kept on this device only. Hold a word in the suggestions to remove it. The folder holds them in a plain text file you can edit.".into()));
    let bad = matches!(t.learned, Learned::Failed(_));
    let (n, gone) = t.learned.counts();
    match &t.learned {
        Learned::Failed(e) => {
            add!(b, Head::new("Learned words", ""), Note(e.clone()));
            if t.dir_there {
                add!(b, Note("If the file was edited by hand, its first line must stay as it was: glassine-words, the version and a number.".into()));
            }
        }
        Learned::Unread => add!(b, Head::new("Learned words", ""), Note("Reading the learned words…".into())),
        Learned::Words { .. } => {
            let (rows, last) = t.by_lang();
            add!(b, Head::new("Learned words", if n > 0 { count(n) } else { String::new() }));
            for (code, n) in &rows {
                add!(b, Kv::new(lang_name(code), count(*n)));
            }
            if rows.len() > 1 {
                add!(b, Kv::new("In all", count(n)));
            }
            add!(b, Kv::new("Removed", count(gone)), Kv::new("Last learned", last.map_or("Nothing yet".into(), day)));
        }
    }
    add!(b, Head::new("Word folder", ""));
    if t.dir.is_empty() || !t.dir_there {
        add!(b, Note("No words are learned yet. Their folder is made when the first word is learned.".into()));
    } else if t.opener {
        add!(b, Item::new("Open the word folder", t.dir_shown()).icon("folder").opens(|ui| ui.be.open_words()));
    } else {
        let dir = t.dir.clone();
        add!(b, Item::new("Word folder", &t.dir).button(if ui.copied == t.dir { "Copied" } else { "Copy" }, move |ui| ui.copied = dir.clone()),
            Note("Nothing on this system opens folders. The words are in the file “words” there; a text editor opens it.".into()));
    }
    let some = t.dir_there && !bad && n + gone > 0;
    let sub = if some { "The learned words and the removed list" } else if bad && t.dir_there { "The learned words can’t be read" } else { "Nothing learned" };
    add!(b, Head::new("Forget", ""), Item::new("Forget all learned words", sub).button_if("Forget", some.then(|| act(|ui| ui.sheet_forget_words(false)))));
    "Words".into()
}

impl Ui {
    /// `ink`: the handwriting samples too
    fn sheet_forget_words(&mut self, ink: bool) {
        let (title, ok) = if ink { ("Erase what was learned?", "Erase") } else { ("Forget all learned words?", "Forget") };
        self.sheet = Some(Sheet::new(title, "The learned words and the list of removed words are deleted from this device. Removed words can be suggested again. This can’t be undone.")
            .ok(ok, move |ui| ui.be.forget_words(ink)));
    }
}
