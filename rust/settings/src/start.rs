// SPDX-License-Identifier: GPL-2.0-or-later
//! The command line, and what the window follows while it is open. Settings runs once: a second start
//! hands its command line to the window that is there, which turns its page and comes forward.
use crate::backend::Post;
use crate::bus;
use crate::ui::{tabs, Ui};
use gio::glib::{prelude::*, Variant};
use gio::{prelude::*, BusType, Cancellable, DBusCallFlags, DBusNodeInfo, FileMonitor, FileMonitorFlags};
use std::cell::RefCell;
use std::path::PathBuf;

const NAME: &str = "org.glassine.Settings";
const PATH: &str = "/org/glassine/Settings";
const FACE: &str = "<node><interface name='org.glassine.Settings'><method name='Open'><arg type='as' name='arguments' direction='in'/><arg type='s' name='token' direction='in'/></method></interface></node>";
/// the pages besides the tabs that need nothing chosen first
const PAGES: [&str; 12] = ["developer", "kb-langs", "kb-words", "packages", "pkg-updates", "pkg-changes", "origins", "render-apps", "light-range", "time-zone", "bt-add", "accounts"];

/// the page for a command line's PAGE; None: not one, or this device has nothing for it
pub fn page(p: &str) -> Option<String> {
    let (base, section) = p.split_once('#').map_or((p, None), |(b, s)| (b, Some(s)));
    let base = match base { "network" => "wifi", "bluetooth" => "bt", "display" => tabs()[0].0, "clock" => "time", "locale" => "language", "updates" => "pkg-updates", b => b };
    let tab = |p: &str| tabs().iter().any(|t| t.0 == p);
    let under = crate::pages::parent(base).unwrap_or(base);
    match section {
        Some(s) => (tab(base) && !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())).then(|| format!("{base}#{s}")),
        None => (tab(base) || PAGES.contains(&base) && (tab(under) || crate::pages::parent(under).is_some_and(tab))).then(|| base.into()),
    }
}

/// the desktop id of an "app:ID" page
fn app_id(p: &str) -> Option<&str> {
    let id = p.strip_prefix("app:")?;
    (id.len() <= 200 && id.starts_with(|c: char| c.is_ascii_alphanumeric()) && id.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))).then_some(id)
}

impl Ui {
    /// Opens what a command line asks for; `first`: the window's first page then, else it stays as it is.
    pub fn open(&mut self, args: &[String], first: bool) {
        let uuid = args.iter().position(|a| a == "--uuid").and_then(|i| args.get(i + 1));
        let words: Vec<&str> = args.iter().filter(|a| !a.starts_with('-') && Some(*a) != uuid).map(String::as_str).collect();
        let app = match words[..] { ["app", id, ..] => Some(id), [p, ..] => app_id(p), _ => None };
        let to = words.first().and_then(|p| page(p));
        if first || to.is_some() && app.is_none() {
            self.go(to.as_deref().unwrap_or(tabs()[0].0));
        }
        if let Some(id) = app {
            self.app = id.into();
            self.be.apps.read();
            let known = self.be.apps.get(id).is_some();
            self.go(if known { "app" } else { "apps" });
        }
        if let ["wifi-ask", ssid, ..] = words[..] {
            self.ask(ssid, args.iter().any(|a| a == "--eap"), uuid.cloned());
        }
    }
}

/// Is a window open already? It has got the command line then. Without a session bus there may be two.
pub fn elsewhere(args: &[String], post: Post) -> bool {
    let Ok(conn) = bus::connect(BusType::Session) else { return false };
    let c = conn.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    bus::on_loop(move || {
        let face = DBusNodeInfo::for_xml(FACE).ok().and_then(|n| n.lookup_interface(NAME));
        let id = face.map(|f| c.register_object(PATH, &f).method_call(move |_, _, _, _, _, args, call| {
            if let Some((args, token)) = args.get::<(Vec<String>, String)>() {
                post.send(move |ui| {
                    ui.open(&args, false);
                    ui.raise = Some(token).filter(|t| !t.is_empty());
                });
            }
            call.return_value(None);
        }).build());
        let _ = tx.send(id.is_some_and(|r| r.is_ok()));
    });
    let _ = rx.recv();
    let call = |dest: &str, path: &str, method: &str, args: Variant| conn.call_sync(Some(dest), path, dest, method, Some(&args), None, DBusCallFlags::NONE, 5000, Cancellable::NONE);
    const DO_NOT_QUEUE: u32 = 4;
    const EXISTS: u32 = 3;
    let r = call("org.freedesktop.DBus", "/org/freedesktop/DBus", "RequestName", (NAME, DO_NOT_QUEUE).to_variant());
    if r.ok().and_then(|v| v.get::<(u32,)>()) != Some((EXISTS,)) {
        return false;
    }
    call(NAME, PATH, "Open", (args, token().unwrap_or_default()).to_variant()).is_ok()
}

/// what the shell started this program with, to come forward
pub fn token() -> Option<String> { std::env::var("XDG_ACTIVATION_TOKEN").ok().filter(|t| !t.is_empty()) }

pub fn theme_file() -> PathBuf { PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into())).join("glassine-shell.theme") }
pub fn theme() -> Option<String> { Some(crate::sys::read(theme_file())).filter(|t| crate::css::themes().iter().any(|x| x.name == t)) }

/// The theme, and the sizes and the font the person chose, also in the quick settings: a change is
/// drawn once.
pub fn follow(post: Post) {
    let config = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| crate::sys::home() + "/.config") + "/glassine/";
    let sizes = ["text-size", "font", "ui-size"].map(|f| PathBuf::from(config.clone() + f));
    let scale = glassine_ui::output_scale_file().map(PathBuf::from);
    watch(sizes.into_iter().chain(scale).chain([theme_file()]).collect(), move |f| if f != theme_file() {
        post.send(|ui| ui.be.read_sizes());
    } else if let Some(t) = theme() {
        post.send(|ui| ui.theme = t);
    });
}

/// calls f, on the bus loop's thread, when one of the files changes
pub fn watch(files: Vec<PathBuf>, f: impl Fn(&std::path::Path) + Clone + Send + 'static) {
    thread_local!(static KEPT: RefCell<Vec<FileMonitor>> = const { RefCell::new(vec![]) });
    bus::on_loop(move || for path in files {
        let Ok(m) = gio::File::for_path(&path).monitor_file(FileMonitorFlags::NONE, Cancellable::NONE) else { continue };
        let f = f.clone();
        m.connect_changed(move |_, _, _, _| f(&path));
        KEPT.with_borrow_mut(|k| k.push(m));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_of_a_command_line() {
        crate::device::sample();
        for (p, to) in [("wifi", Some("wifi")), ("network", Some("wifi")), ("updates", Some("pkg-updates")), ("power#2", Some("power#2")), ("light-range", Some("light-range")), ("power#x", None), ("power#", None),
            ("packages#1", None), ("wifi-net", None), ("nonsense", None), ("", None)] {
            assert_eq!(page(p).as_deref(), to, "{p}");
        }
        assert_eq!(app_id("app:org.example.App"), Some("org.example.App"));
        assert_eq!([app_id("app:"), app_id("app:.x"), app_id("app:a b"), app_id("power")], [None; 4]);
    }

    /// glassine-shell checks a page's name before it starts Settings: its lists are copies of these
    #[test]
    fn the_shell_knows_the_pages() {
        crate::device::sample();
        let src = include_str!("../../../src/glassine-shell.c");
        let list = |name: &str| -> Vec<&str> { src.split_once(name).unwrap().1.split_once("};").unwrap().0.split('"').skip(1).step_by(2).collect() };
        for p in list("SETTINGS_TABS[]").into_iter().chain(list("SETTINGS_SUBS[]")) {
            assert_eq!(page(p).as_deref(), Some(p));
        }
        assert!(tabs().iter().all(|t| list("SETTINGS_TABS[]").contains(&t.0)));
        // (the keyboard's two are for a command line only: the shell opens none of them)
        let more: Vec<&str> = PAGES.into_iter().filter(|p| !list("SETTINGS_SUBS[]").contains(p) && !tabs().iter().any(|t| t.0 == *p)).collect();
        assert_eq!(more, ["kb-langs", "kb-words"]);
        for a in list("SETTINGS_ALIAS[][2]").chunks(2) {
            assert_eq!(page(a[0]).as_deref(), Some(a[1]), "{}", a[0]);
        }
        assert_eq!(app_id(&format!("app:{}", "a".repeat(201))), None);
    }
}
