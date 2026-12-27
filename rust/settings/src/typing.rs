// SPDX-License-Identifier: GPL-2.0-or-later
//! The keyboards: the on-screen one's layout, a connected one's, its shortcuts, and the word
//! suggestions (docs/predictor.md): predict.conf, the languages installed, the learned words, which
//! only `glassine-predict words` reads.
use crate::backend::Backend;
use crate::sys::{at, exists, home, read, remove, replace, run, spawn, why, write};
use glassine_text::{m, tr, trc, trn};
use pango::glib::DateTime;
use std::collections::BTreeMap;

pub const MODEL_PKG: &str = "glassine-predict-model-";
/// the predictor takes no more
pub const MAX_LANGS: usize = 4;
/// the languages' own names; another shows its code
const NAMES: [(&str, &str); 14] = [
    ("en", "English"), ("de", "Deutsch"), ("fr", "Français"), ("es", "Español"), ("it", "Italiano"), ("nl", "Nederlands"), ("pt", "Português"),
    ("pl", "Polski"), ("sv", "Svenska"), ("no", "Norsk"), ("nb", "Norsk"), ("da", "Dansk"), ("fi", "Suomi"), ("cs", "Čeština"),
];
/// layouts of a connected keyboard: code, name, kind
pub const LAYOUTS: &[(&str, &str, &str)] = &[
    ("de", m!("German"), "QWERTZ"),
    ("de nodeadkeys", m!("German, no dead keys"), "QWERTZ"),
    ("us", m!("English (US)"), "QWERTY"),
    ("gb", m!("English (UK)"), "QWERTY"),
    ("fr", m!("French"), "AZERTY"),
    ("no", m!("Norwegian"), "QWERTY"),
];
/// the words of the shipped sway session's keys.conf, and the names of keys
const KEY_WORDS: &[&str] = &[
    m!("Terminal"), m!("Close the window"), m!("End the session (sway exits)"), m!("Home"), m!("Super, Super+Space"),
    m!("Alt+Tab, Super+Tab"), m!("Overview of screens and apps"), m!("Super+arrows"), m!("Focus the window that way"), m!("Super+Shift+arrows"), m!("Swap with the window that way"),
    m!("Workspace 1–9"), m!("Immersive on/off"), m!("Sleep"), m!("Power menu"), m!("Refresh the whole screen (clears ghosting)"), m!("Print"),
    m!("Screenshot to Pictures/Screenshots"), m!("Volume keys"), m!("Louder, quieter, mute"), m!("Mic mute key"), m!("Microphone on/off"), m!("Media keys"),
    m!("Play/pause, next, previous, stop"), m!("Brightness keys"), m!("Front light brighter, darker"), m!("Shift+brightness keys"), m!("Warmer, cooler"),
    m!("Super"), m!("Alt"), m!("Ctrl"), m!("Shift"), m!("Space"), m!("Enter"), m!("Del"),
];

/// a shortcut's words or its keys as shown: what isn't ours stays as it is
pub fn key_words(s: &str) -> String {
    let ours = |s: &str| KEY_WORDS.iter().find(|w| **w == s).map(|w| glassine_text::tr(w));
    ours(s).map_or_else(|| s.split('+').map(|k| ours(k).unwrap_or(k)).collect::<Vec<_>>().join("+"), String::from)
}

fn config(name: &str) -> String { format!("{}/.config/glassine/{name}", home()) }
/// the word suggestions' file, where glassine-predict looks for it
fn predict_conf() -> String { std::env::var("XDG_CONFIG_HOME").ok().filter(|d| d.starts_with('/')).unwrap_or(home() + "/.config") + "/glassine/predict.conf" }

fn is_lang(c: &str) -> bool {
    let (l, r) = c.split_once(['-', '_']).map_or((c, None), |p| (p.0, Some(p.1)));
    (2..=3).contains(&l.len()) && l.chars().all(|c| c.is_ascii_lowercase()) && r.is_none_or(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// the language of a dictionary's package
pub fn model_lang(pkg: &str) -> Option<&str> {
    pkg.strip_prefix(MODEL_PKG).filter(|c| is_lang(c) && !["doc", "dev", "dbg", "lang"].contains(&c.rsplit(['-', '_']).next().unwrap_or("")))
}

pub fn lang_name(code: &str) -> &str {
    let find = |c: &str| NAMES.iter().find(|n| n.0 == c).map(|n| n.1);
    find(code).or_else(|| find(code.split(['-', '_']).next().unwrap_or(""))).unwrap_or(code)
}

/// 2140 -> "2,140"
fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(if glassine_text::german() { '.' } else { ',' });
        }
        out.push(c);
    }
    out
}

pub fn words(n: usize) -> String { trn!(n, "{words} word", "{words} words", words = thousands(n)) }
pub fn count(n: usize) -> String { match n { 0 => trc!("words", "None").into(), n => words(n) } }

fn today() -> i64 { DateTime::now_utc().map_or(0, |t| t.to_unix() / 86400) }

/// a day since 1970 as the page says it
pub fn day(d: i64) -> String {
    match today() - d {
        0 => tr!("Today").into(),
        1 => tr!("Yesterday").into(),
        _ => DateTime::from_unix_utc(d * 86400).and_then(|t| {
            // (the month's name from the 15th: the same day of the calendar in every time zone)
            let month = at(Some((d - i64::from(t.day_of_month()) + 15) * 86400 + 43200), "%B");
            t.format(&tr!("%-d %B %Y").replace("%B", &month))
        }).map(String::from).unwrap_or_default(),
    }
}

/// the last line of each key
fn conf_line(l: &str) -> Option<(&str, &str)> { l.split_once('=').map(|(k, v)| (k.trim_matches([' ', '\t']), v.trim_matches([' ', '\t']))) }

/// a learned word: its language, the day it was last used
pub type Word = (String, Option<i64>);

#[derive(Clone, Debug, Default)]
pub enum Learned {
    #[default]
    Unread,
    /// why they can't be read
    Failed(String),
    Words { words: Vec<Word>, removed: usize },
}

impl Learned {
    pub fn counts(&self) -> (usize, usize) { match self { Learned::Words { words, removed } => (words.len(), *removed), _ => (0, 0) } }
}

#[derive(Clone, Debug, Default)]
pub struct Typing {
    /// the on-screen keyboard is German
    pub german: bool,
    /// it comes up when a text field is tapped
    pub auto: bool,
    /// a connected keyboard's layout; empty: as the on-screen one
    pub layout: String,
    pub suggest: bool,
    pub handwriting: bool,
    pub learn: bool,
    /// email and web addresses: off, suggest, learn
    pub addresses: String,
    /// the languages chosen; None: the predictor's own choice
    langs: Option<Vec<String>>,
    /// installed: the words of each
    pub models: BTreeMap<String, usize>,
    pub learned: Learned,
    /// handwriting samples, and of how many other writers; None: no recognizer
    pub samples: Option<(usize, usize)>,
    /// the learned words' folder, is it there, does something open it
    pub dir: String,
    pub dir_there: bool,
    pub opener: bool,
    /// keys, what they do
    pub shortcuts: Vec<(String, String)>,
}

fn models() -> BTreeMap<String, usize> {
    let d = std::env::var("GLASSINE_PREDICT_MODELS").ok().filter(|d| !d.is_empty()).unwrap_or("/usr/share/glassine/predict".into());
    let size = |p: &std::path::Path| {
        let mut h = [0u8; 20];
        std::io::Read::read_exact(&mut std::fs::File::open(p).ok()?, &mut h).ok()?;
        let n = |i: usize| u32::from_le_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]);
        (&h[..4] == b"GLPM" && n(4) == 1).then(|| n(16) as usize)
    };
    std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| {
        let name = e.file_name().into_string().ok()?;
        let code = name.strip_suffix(".gpm").filter(|c| is_lang(c))?;
        Some((code.to_string(), size(&e.path())?))
    }).collect()
}

fn samples() -> Option<(usize, usize)> {
    let (rc, out, _) = run(&["glassine-handwriting", "samples", "stats"], 15);
    let get = |k: &str| out.lines().filter_map(|l| l.split_once('\t')).find(|l| l.0 == k).and_then(|l| l.1.parse().ok());
    (rc == 0).then(|| get("samples").map(|s| (s, get("writers").unwrap_or(0)))).flatten()
}

/// the sway session's shortcuts: "## WHAT" over a bindsym, or "## KEYS = WHAT" as written
fn shortcuts(text: &str) -> Vec<(String, String)> {
    let (mut out, mut label) = (Vec::new(), None::<String>);
    for l in text.lines().map(str::trim) {
        if let Some(l) = l.strip_prefix("## ") {
            label = match l.split_once(" = ") {
                Some((k, w)) => {
                    out.push((k.trim().into(), w.trim().into()));
                    None
                }
                None => Some(l.trim().into()),
            };
        } else if let (Some(l), Some(what)) = (l.strip_prefix("bindsym "), label.as_ref()) {
            let combo = l.split_whitespace().find(|w| !w.starts_with("--")).unwrap_or("");
            let key = |k: &str| match k {
                "$mod" | "Mod4" | "Super_L" => "Super".into(),
                "Mod1" => "Alt".into(),
                "Control" => "Ctrl".into(),
                "space" => "Space".into(),
                "Return" => "Enter".into(),
                "Delete" => "Del".into(),
                k if k.chars().count() == 1 => k.to_uppercase(),
                k => k.to_string(),
            };
            out.push((combo.split('+').map(key).collect::<Vec<_>>().join("+"), what.clone()));
            label = None;
        } else if !l.is_empty() && !l.starts_with('#') {
            label = None;
        }
    }
    out
}

/// the words command; an error in words for the person
fn predict(verb: &str) -> Result<String, String> {
    let (rc, out, err) = run(&["glassine-predict", "words", verb], 15);
    match rc {
        0 => Ok(out),
        127 if !err.contains("in time") => Err(tr!("Word suggestions aren’t installed on this system.").into()),
        _ => Err(err.lines().last().map(String::from).unwrap_or(tr!("glassine-predict words {verb} stopped with status {status}.", verb = verb, status = rc))),
    }
}

fn learned() -> Learned {
    let get = || {
        let words = predict("list")?.lines().filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            f.get(2)?.parse::<i64>().ok()?;
            Some((f[0].to_string(), f.get(3).and_then(|d| d.parse().ok())))
        }).collect();
        Ok(Learned::Words { words, removed: predict("removed")?.lines().filter(|l| !l.rsplit('\t').next().unwrap_or("").is_empty()).count() })
    };
    get().unwrap_or_else(Learned::Failed)
}

impl Typing {
    pub fn sample() -> Typing {
        let mut t = Typing {
            auto: true, suggest: true, handwriting: true, learn: true, addresses: "suggest".into(), langs: Some(vec!["en".into(), "de".into()]),
            models: [("en".into(), 40000), ("de".into(), 40000)].into(), dir: home() + "/.local/share/glassine/predict", dir_there: true, opener: true, ..Typing::default()
        };
        t.read_shortcuts();
        let now = today();
        let mut words: Vec<Word> = (0..211).map(|i| (if i % 9 == 0 { "de" } else { "en" }.into(), Some(now - 3 - i % 40))).collect();
        words.extend([("en".into(), Some(now)), ("de".into(), Some(now - 1)), ("de".into(), Some(now - 5))]);
        t.learned = Learned::Words { words, removed: 3 };
        let none = Learned::Words { words: Vec::new(), removed: 0 };
        // (the tests' states)
        match std::env::var("GLASSINE_DEMO_KB").unwrap_or_default().as_str() {
            "empty" => (t.learned, t.dir_there) = (none, false),
            "no-opener" => t.opener = false,
            "unreadable" => t.learned = Learned::Failed("glassine-predict: the learned words file can't be read".into()),
            "layout-missing" => {
                (t.german, t.langs) = (true, None);
                t.models.remove("de");
            }
            "missing" => (t.learned, t.dir_there) = (Learned::Failed(tr!("Word suggestions aren’t installed on this system.").into()), false),
            _ => {}
        }
        t
    }

    fn read_shortcuts(&mut self) {
        let p = std::env::var("GLASSINE_KEYS_CONF").unwrap_or("/usr/share/glassine/sway/keys.conf".into());
        self.shortcuts = shortcuts(&read(p));
    }

    /// predict.conf's lines
    fn read_choices(&mut self, text: &str) {
        let get = |k: &str| text.lines().filter_map(conf_line).rfind(|l| l.0 == k).map(|l| l.1);
        let on = |k: &str| !matches!(get(k), Some("off" | "false" | "0"));
        (self.suggest, self.handwriting, self.learn) = (on("suggestions"), on("handwriting"), on("learning"));
        self.addresses = get("addresses").filter(|a| matches!(*a, "off" | "learn")).unwrap_or("suggest").into();
        self.langs = get("languages").map(|v| v.split(',').map(|l| l.trim().to_string()).collect::<Vec<_>>())
            .filter(|l| l.len() <= MAX_LANGS && l.iter().all(|c| is_lang(c)) && (1..l.len()).all(|i| !l[..i].contains(&l[i])));
    }

    pub fn read(&mut self) {
        self.read_choices(&read(predict_conf()));
        let mut layers = read(config("osk-layers"));
        if layers.is_empty() {
            layers = read("/etc/glassine/osk-layers");
        }
        self.german = !layers.is_empty() && layers.split(',').next() != Some("full");
        self.auto = !exists(config("osk-no-auto"));
        let l = read(config("kbd-layout"));
        self.layout = if LAYOUTS.iter().any(|k| k.0 == l) { l } else { String::new() };
        self.models = models();
        if self.shortcuts.is_empty() {
            self.read_shortcuts();
        }
    }

    /// the on-screen layout's language, the predictor's default
    pub fn layout_lang(&self) -> &'static str { if self.german { "de" } else { "en" } }

    /// The languages in use, as glassine-predict takes them: the chosen ones; else the layout's
    /// when it is installed; else the installed ones.
    pub fn active(&self) -> Vec<String> {
        let lay = self.layout_lang().to_string();
        match &self.langs {
            Some(l) => l.clone(),
            None if self.models.contains_key(&lay) || self.models.is_empty() => vec![lay],
            None => self.models.keys().take(MAX_LANGS).cloned().collect(),
        }
    }

    /// those of them with a dictionary
    pub fn dictionaries(&self) -> Vec<String> { self.active().into_iter().filter(|c| self.models.contains_key(c)).collect() }

    fn by_name(a: &str, b: &str) -> std::cmp::Ordering { (lang_name(a).to_lowercase(), a).cmp(&(lang_name(b).to_lowercase(), b)) }

    /// the switches: the installed languages, the layout's first: code, words, on
    pub fn switches(&self) -> Vec<(String, usize, bool)> {
        let (on, lay) = (self.active(), self.layout_lang());
        let mut l: Vec<_> = self.models.iter().map(|(c, n)| (c.clone(), *n, on.contains(c))).collect();
        l.sort_by(|a, b| (a.0 != lay).cmp(&(b.0 != lay)).then(Self::by_name(&a.0, &b.0)));
        l
    }

    /// Languages to install: code, package (None: the lists have none), why it is meant ("" for the
    /// others of the lists).
    pub fn to_add(&self, pkgs: &[String]) -> Vec<(String, Option<String>, &'static str)> {
        let have: BTreeMap<&str, &String> = pkgs.iter().filter_map(|p| Some((model_lang(p)?, p))).filter(|p| !self.models.contains_key(p.0)).collect();
        let (lay, on) = (self.layout_lang().to_string(), self.active());
        let mut codes = Vec::new();
        for c in std::iter::once(&lay).chain(&on) {
            if !self.models.contains_key(c) && !codes.contains(c) {
                codes.push(c.clone());
            }
        }
        let mut rest: Vec<String> = have.keys().map(|c| c.to_string()).filter(|c| !codes.contains(c)).collect();
        rest.sort_by(|a, b| Self::by_name(a, b));
        codes.extend(rest);
        codes.into_iter().map(|c| {
            let why = if c == lay { tr!("Your keyboard layout") } else if on.contains(&c) { tr!("Turned on, not installed") } else { "" };
            (c.clone(), have.get(c.as_str()).map(|p| p.to_string()), why)
        }).collect()
    }

    /// learned words by language: those in use, then the others; and the last day
    pub fn by_lang(&self) -> (Vec<(String, usize)>, Option<i64>) {
        let Learned::Words { words, .. } = &self.learned else { return (Vec::new(), None) };
        let mut per: BTreeMap<&str, usize> = self.models.keys().map(|c| (c.as_str(), 0)).collect();
        for w in words {
            *per.entry(&w.0).or_default() += 1;
        }
        let mut codes = self.active();
        let mut rest: Vec<String> = per.keys().map(|c| c.to_string()).filter(|c| !codes.contains(c)).collect();
        rest.sort_by(|a, b| Self::by_name(a, b));
        codes.extend(rest);
        (codes.into_iter().map(|c| (c.clone(), per.get(c.as_str()).copied().unwrap_or(0))).collect(), words.iter().filter_map(|w| w.1).max())
    }

    pub fn dir_shown(&self) -> String {
        let h = home();
        self.dir.strip_prefix(h.trim_end_matches('/')).filter(|r| r.starts_with('/')).map_or(self.dir.clone(), |r| format!("~{r}"))
    }
}

/// the file with a key's value; its other lines as they are
fn with_key(text: &str, key: &str, val: &str) -> String {
    let mut ls: Vec<String> = text.lines().map(String::from).collect();
    let is = |l: &String| conf_line(l).is_some_and(|c| c.0 == key);
    let line = format!("{key} = {val}");
    match ls.iter().rposition(is) {
        Some(last) => {
            ls[last] = line;
            let mut i = 0;
            ls.retain(|l| { i += 1; i > last || !is(l) });
        }
        None => ls.push(line),
    }
    ls.join("\n") + "\n"
}

impl Backend {
    fn predict_set(&mut self, key: &str, val: &str) {
        if !self.demo {
            let p = predict_conf();
            let old = match std::fs::read(&p) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return self.saved(Err(why(&e))),
                r => match String::from_utf8(r.unwrap_or_default()) { Ok(t) => t, Err(_) => return self.saved(Err(tr!("{file} is not a text file.", file = p))) },
            };
            self.saved(replace(&p, &with_key(&old, key, val)).map_err(|e| why(&e)));
        }
    }

    pub fn set_suggest(&mut self, on: bool) { self.typing.suggest = on; self.predict_set("suggestions", if on { "on" } else { "off" }) }
    pub fn set_handwriting(&mut self, on: bool) { self.typing.handwriting = on; self.predict_set("handwriting", if on { "on" } else { "off" }) }
    pub fn set_learn(&mut self, on: bool) { self.typing.learn = on; self.predict_set("learning", if on { "on" } else { "off" }) }
    pub fn set_addresses(&mut self, v: &str) { self.typing.addresses = v.into(); self.predict_set("addresses", v) }

    /// a language's switch: at least one stays, at most four
    pub fn toggle_lang(&mut self, code: &str) {
        let rows = self.typing.switches();
        let was = rows.iter().any(|r| r.2 && r.0 == code);
        let n = rows.iter().filter(|r| r.2).count();
        let no = |b: &mut Backend, t: &'static str, x: &'static str| b.bg(move |post| post.error(t, x));
        if was && n == 1 {
            return no(self, tr!("At least one language"), tr!("Suggestions need a language. To have none, turn Suggestions off on the Keyboard page."));
        } else if !was && n >= MAX_LANGS {
            return no(self, tr!("At most 4 languages"), tr!("Turn another language off first."));
        }
        let new: Vec<String> = rows.into_iter().filter(|r| r.2 != (r.0 == code)).map(|r| r.0).collect();
        self.predict_set("languages", &new.join(","));
        self.typing.langs = Some(new);
    }

    /// a dictionary was installed
    pub fn lang_installed(&mut self, code: &str) {
        if self.demo {
            self.typing.models.insert(code.into(), 40000);
        } else {
            self.typing.models = models();
        }
    }

    pub fn read_words(&mut self) {
        if self.demo {
            return;
        }
        let data = std::env::var("XDG_DATA_HOME").ok().filter(|d| d.starts_with('/')).unwrap_or(home() + "/.local/share");
        self.bg(move |post| {
            let dir = data + "/glassine/predict";
            let there = std::path::Path::new(&dir).is_dir();
            let (rc, out, _) = run(&["xdg-mime", "query", "default", "inode/directory"], 5);
            let (l, s) = (learned(), samples());
            post.send(move |ui| {
                let t = &mut ui.be.typing;
                (t.dir, t.dir_there, t.opener, t.learned, t.samples) = (dir, there, rc == 0 && !out.trim().is_empty(), l, s);
            });
        });
    }

    /// forgets the learned and removed words; `ink`: and the person's handwriting samples
    pub fn forget_words(&mut self, ink: bool) {
        if self.demo {
            self.typing.learned = Learned::Words { words: Vec::new(), removed: 0 };
            return;
        }
        self.bg(move |post| {
            let title = if ink { tr!("Could not erase what was learned") } else { tr!("Could not forget the learned words") };
            if let Err(e) = predict("erase") {
                post.error(title, e);
            }
            if ink {
                let (rc, _, err) = run(&["glassine-handwriting", "samples", "erase"], 60);
                if rc != 0 && rc != 127 {
                    post.error(title, err.lines().last().map(String::from).unwrap_or(tr!("glassine-handwriting samples erase stopped with status {status}.", status = rc)));
                }
            }
            post.send(|ui| ui.be.read_words());
        });
    }

    pub fn open_words(&self) {
        if !self.demo {
            spawn(&["xdg-open", &self.typing.dir]);
        }
    }

    pub fn set_osk(&mut self, german: bool) {
        self.typing.german = german;
        if !self.demo {
            let r = write(&config("osk-layers"), if german { "german,special\n" } else { "full,special\n" });
            self.saved(r.map_err(|e| why(&e)));
            if self.typing.layout.is_empty() {
                self.apply_layout();
            }
        }
    }

    fn apply_layout(&mut self) { self.bg(|_| { run(&["/usr/bin/glassine-kbd-layout"], 20); }) }

    pub fn set_layout(&mut self, code: &str) {
        self.typing.layout = code.into();
        if !self.demo {
            let p = config("kbd-layout");
            let r = if code.is_empty() { remove(&p) } else { write(&p, &format!("{code}\n")) };
            self.saved(r.map_err(|e| why(&e)));
            self.apply_layout();
        }
    }

    pub fn set_osk_auto(&mut self, on: bool) {
        self.typing.auto = on;
        self.mark(&config("osk-no-auto"), !on);
    }

    /// a setting that is a file's being there
    pub fn mark(&mut self, path: &str, there: bool) {
        if !self.demo {
            let r = if there { write(path, "") } else { remove(path) };
            self.saved(r.map_err(|e| why(&e)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finger::Finger;

    #[test]
    fn languages_and_their_packages() {
        assert_eq!((model_lang("glassine-predict-model-de"), model_lang("glassine-predict-model-de-doc"), model_lang("vim")), (Some("de"), None, None));
        assert_eq!((lang_name("pt_BR"), lang_name("xx"), words(40000), count(1)), ("Português", "xx", "40,000 words".into(), "1 word".into()));
        let mut t = Typing::sample();
        t.models.remove("de");
        let add = t.to_add(&["glassine-predict-model-de".into(), "glassine-predict-model-fr".into(), "glassine-predict-model-cs".into()]);
        assert_eq!(add.iter().map(|a| (a.0.as_str(), a.2)).collect::<Vec<_>>(), [("de", "Turned on, not installed"), ("fr", ""), ("cs", "")]);
        t.langs = None;
        assert_eq!(t.active(), ["en"]);
    }

    #[test]
    fn one_language_stays() {
        let mut b = Backend::new(true);
        b.toggle_lang("de");
        assert_eq!(b.typing.active(), ["en"]);
        b.toggle_lang("en");
        assert_eq!(b.typing.active(), ["en"]);
        b.toggle_lang("de");
        assert_eq!(b.typing.active(), ["en", "de"]);
    }

    #[test]
    fn the_file_keeps_its_other_lines() {
        assert_eq!(with_key("# mine\nlearning = on\nx=1\nlearning=off", "learning", "on"), "# mine\nx=1\nlearning = on\n");
        assert_eq!(with_key("", "languages", "en,de"), "languages = en,de\n");
    }

    #[test]
    fn shortcuts_have_readable_keys() {
        let s = shortcuts("## Close the window\nbindsym --no-repeat $mod+q kill\n## 3 fingers = Swipe\nbindsym x y\n## Lost\nset $a b\nbindsym $mod+z z\n");
        assert_eq!(s, [("Super+Q".into(), "Close the window".into()), ("3 fingers".into(), "Swipe".into())]);
    }

    #[test]
    fn every_shortcut_of_the_session() {
        let conf = include_str!("../../../rootfs/usr/share/glassine/sway/keys.conf");
        let n = conf.lines().filter(|l| l.starts_with("## ")).count();
        assert!(n >= 15);
        assert_eq!(shortcuts(conf).len(), n);
        // each in every language
        let missing: Vec<_> = shortcuts(conf).into_iter().map(|s| s.1).filter(|w| !KEY_WORDS.contains(&w.as_str())).collect();
        assert_eq!(missing, Vec::<String>::new());
    }

    #[test]
    fn the_choices() {
        let mut t = Typing::default();
        t.read_choices("");
        assert_eq!((t.suggest, t.handwriting, t.learn, t.addresses.as_str(), &t.langs), (true, true, true, "suggest", &None));
        t.read_choices("# my settings\n  learning = off  \nlanguagesx = no\nsuggestions = false\nhandwriting=0\naddresses=learn\nlearning = on\nlearningfoo = 1");
        assert_eq!((t.suggest, t.handwriting, t.learn, t.addresses.as_str(), &t.langs), (false, false, true, "learn", &None));
        for (v, l) in [("en, de", Some(vec!["en", "de"])), ("en,en", None), ("", None), ("en,de,fr,es,it", None), ("EN", None), ("pt-BR", Some(vec!["pt-BR"]))] {
            t.read_choices(&format!("languages = {v}\naddresses = x"));
            assert_eq!((t.langs.clone(), t.addresses.as_str()), (l.map(|l| l.iter().map(|c| c.to_string()).collect()), "suggest"), "{v}");
        }
    }

    #[test]
    fn the_languages_in_use() {
        let with = |l: &[&str]| l.iter().map(|c| (c.to_string(), 1000)).collect::<BTreeMap<_, _>>();
        let mut t = Typing { german: true, models: with(&["en"]), ..Typing::default() };
        assert_eq!((t.active(), t.dictionaries()), (vec!["en".to_string()], vec!["en".to_string()]));
        let pkgs = ["fr", "en", "de", "es"].map(|c| format!("{MODEL_PKG}{c}"));
        let add = |t: &Typing, p: &[String]| t.to_add(p).into_iter().map(|a| (a.0, a.1.is_some(), a.2)).collect::<Vec<_>>();
        assert_eq!(add(&t, &pkgs), [("de".into(), true, "Your keyboard layout"), ("es".into(), true, ""), ("fr".into(), true, "")]);
        assert_eq!(add(&t, &[]), [("de".into(), false, "Your keyboard layout")]);
        t.models = with(&["nl", "fr", "en", "es", "it"]);
        assert_eq!(t.active(), ["en", "es", "fr", "it"], "at most four, by code");
        t.models = BTreeMap::new();
        assert_eq!((t.active(), t.dictionaries().len()), (vec!["de".to_string()], 0));
        t.models = with(&["sv", "nl", "it", "es", "en", "de"]);
        assert_eq!(t.switches().into_iter().map(|s| (s.0, s.2)).collect::<Vec<_>>(), [("de", true), ("en", false), ("es", false), ("it", false), ("nl", false), ("sv", false)].map(|s| (s.0.to_string(), s.1)));
        // chosen, one of them not installed any more
        t.langs = Some(vec!["fr".into(), "en".into()]);
        assert_eq!(t.dictionaries(), ["en"]);
        assert_eq!(add(&t, &pkgs)[0], ("fr".into(), true, "Turned on, not installed"));
    }

    #[test]
    fn four_languages_at_most() {
        let mut b = Backend::new(true);
        b.typing.models.extend(["es", "it", "nl"].map(|c| (c.to_string(), 1000)));
        b.typing.langs = Some(vec!["en".into()]);
        ["nl", "es", "it"].iter().for_each(|c| b.toggle_lang(c));
        assert_eq!(b.typing.active(), ["en", "es", "it", "nl"], "as the rows are");
        b.toggle_lang("de");
        assert_eq!(b.typing.active(), ["en", "es", "it", "nl"]);
    }

    #[test]
    fn counted_by_language() {
        let w = |c: &str, d| (c.to_string(), d);
        let mut t = Typing { langs: Some(vec!["en".into(), "de".into()]), models: [("en".into(), 1), ("fr".into(), 1)].into(), ..Typing::default() };
        t.learned = Learned::Words { words: vec![w("en", Some(20406)), w("de", Some(20410)), w("es", None), w("en", Some(20400))], removed: 0 };
        assert_eq!(t.by_lang(), ([("en", 2), ("de", 1), ("es", 1), ("fr", 0)].map(|l| (l.0.to_string(), l.1)).to_vec(), Some(20410)));
        assert_eq!([day(today()), day(today() - 1), day(20404)], ["Today", "Yesterday", "12 November 2025"]);
        assert_eq!([count(0), count(2140)], ["None", "2,140 words"]);
    }

    #[test]
    fn a_file_stays_private() {
        use std::os::unix::fs::PermissionsExt;
        let p = std::env::temp_dir().join(format!("predict-{}.conf", std::process::id()));
        std::fs::write(&p, "a = 1\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
        replace(p.to_str().unwrap(), "a = 2\n").unwrap();
        assert_eq!((std::fs::read_to_string(&p).unwrap().as_str(), std::fs::metadata(&p).unwrap().permissions().mode() & 0o777), ("a = 2\n", 0o600));
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn a_language_is_installed_from_its_page() {
        let mut f = Finger::at("kb-langs");
        assert_eq!(f.of("tog"), ["English", "Deutsch"]);
        assert_eq!(f.of("item"), ["Español", "Français", "All keyboard languages"]);
        assert!(f.sees("Download 2.8 MB"));
        f.ui.be.typing.german = true;
        f.ui.be.typing.models.remove("de");
        f.ui.be.typing.langs = None;
        assert_eq!(f.of("item")[0], "Deutsch");
        assert!(f.sees("Your keyboard layout · Download 3.0 MB") && !f.sees("only from learned words"));
        f.ui.go("keyboard");
        assert!(f.sees("No dictionary for Deutsch") && f.sees("Suggestions in English for now · Download 3.0 MB"));
        f.ui.be.typing.german = false;
        assert!(!f.sees("No dictionary for"));
        f.ui.be.typing.langs = Some(vec!["fr".into()]);
        assert!(f.sees("No dictionary · learned words only"));
        f.ui.go("kb-langs");
        assert!(f.sees("Install one below or turn on an installed one.") && f.sees("Turned on, not installed · Download 2.8 MB"));
        f.does("Install");
        assert!(f.sees("Before your first change"), "{:?}", f.texts);
        f.ui.sheet = None;
        f.does("All keyboard languages");
        assert_eq!((f.ui.page.as_str(), f.ui.pk.q.as_str()), ("pkg-search", "glassine-predict-model"));
    }
}
