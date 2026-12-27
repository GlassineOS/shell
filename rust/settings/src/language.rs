// SPDX-License-Identifier: GPL-2.0-or-later
//! The device's language and formats (specs/028-languages): one file, which every session starts with.
use crate::backend::Backend;
use crate::setup::data::LANGS;
use crate::sys::read;

/// what the setup writes too; the session's login shell reads it
const FILE: &str = "/etc/profile.d/glassine-locale.sh";
/// the bar and the apps opened from now on
const SHELL: &[&str] = &["glassine-shell", "locale"];

/// (its code, its locale)
pub const LOCALES: [(&str, &str); 8] = [("en-GB", "en_GB.UTF-8"), ("en-US", "en_US.UTF-8"), ("de", "de_DE.UTF-8"), ("fr", "fr_FR.UTF-8"),
    ("es", "es_ES.UTF-8"), ("nb", "nb_NO.UTF-8"), ("nl", "nl_NL.UTF-8"), ("pl", "pl_PL.UTF-8")];

fn locale(code: &str) -> &'static str { LOCALES.iter().find(|l| l.0 == code).map_or("en_GB.UTF-8", |l| l.1) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Language {
    /// one of LANGS, or "": another one, set by hand
    pub code: String,
    /// another language's formats, or "": the language's own
    pub formats: String,
    /// it was changed: a word about open apps
    pub changed: bool,
}

/// (language, formats) of the file's text
fn parse(text: &str) -> (String, String) {
    let get = |k: &str| text.lines().filter_map(|l| l.trim().strip_prefix("export ")?.strip_prefix(k)?.strip_prefix('=')).next_back().map(|v| v.trim_matches(['"', '\'']).to_string());
    let code = |v: Option<String>| v.and_then(|v| LOCALES.iter().find(|l| l.1 == v)).map_or(String::new(), |l| l.0.to_string());
    let (lang, formats) = (code(get("LANG")), code(get("LC_TIME")));
    let formats = if formats == lang { String::new() } else { formats };
    (lang, formats)
}

impl Language {
    pub fn read(&mut self) {
        let text = read(FILE);
        let env = std::env::var("LANG").unwrap_or_default();
        let (code, formats) = parse(&if text.contains("export LANG=") { text } else { format!("export LANG={env}") });
        if !code.is_empty() && code != self.code {
            glassine_text::set(&code);
        }
        (self.code, self.formats) = (code, formats);
    }
    /// the language by its own name
    pub fn name(code: &str) -> &'static str { LANGS.iter().find(|l| l.0 == code).map_or("", |l| l.1) }
}

impl Backend {
    pub fn set_language(&mut self, code: &str, formats: &str) {
        let formats = if formats == code { "" } else { formats };
        self.language.changed = true;
        if self.demo {
            (self.language.code, self.language.formats) = (code.into(), formats.into());
            glassine_text::set(code);
            return;
        }
        // (the words follow once the file is written: an administrator may be needed)
        self.root_then(&["language", locale(code), locale(if formats.is_empty() { code } else { formats })], SHELL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finger::Finger;

    /// (alone in its process: the language is the whole program's)
    #[test]
    #[ignore = "run by test/settings/test.sh languages, with the catalogues"]
    fn chosen_on_its_page() {
        let mut f = Finger::at("language");
        assert!(f.sees("Apps only") && !f.offers("Restart"));
        f.does("Deutsch");
        assert!(f.offers("Sprache") && f.offers("Neu starten") && !f.sees("Language"), "{:?}", f.texts);
        f.does("Formate").does("English (UK)");
        assert_eq!((f.ui.be.language.code.as_str(), f.ui.be.language.formats.as_str()), ("de", "en-GB"));
        f.ui.go("time");
        assert!(f.sees("Zeitzone") && f.sees("Europa / Berlin"));
        // a language the desktop isn't translated into, and back
        f.ui.go("language");
        f.does("Français");
        assert!(f.offers("Language"));
        f.does("English (UK)");
        assert_eq!((f.ui.be.language.code.as_str(), f.ui.be.language.formats.as_str()), ("en-GB", ""));
        assert!(f.offers("Restart"));
    }

    #[test]
    fn what_the_file_says() {
        let of = |s: &str| parse(s);
        assert_eq!(of("# the setup\nexport LANG=de_DE.UTF-8\n"), ("de".into(), "".into()));
        assert_eq!(of("export LANG=en_GB.UTF-8\nexport LC_TIME=de_DE.UTF-8\nexport LC_NUMERIC=de_DE.UTF-8\n"), ("en-GB".into(), "de".into()));
        assert_eq!(of("export LANG=\"de_DE.UTF-8\"\nexport LC_TIME=de_DE.UTF-8"), ("de".into(), "".into()));
        assert_eq!((of("export LANG=C.UTF-8"), of("")), (("".into(), "".into()), ("".into(), "".into())));
        assert!(LANGS.iter().zip(LOCALES).all(|(a, b)| a.0 == b.0));
    }
}
