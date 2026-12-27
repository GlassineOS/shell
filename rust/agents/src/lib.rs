// SPDX-License-Identifier: GPL-2.0-or-later
//! What the session's two agents share: a notice that opens Settings when it is tapped.
use gio::glib::{self, prelude::*, Variant};
use gio::{BusType, Cancellable, DBusCallFlags, DBusConnection, DBusSignalFlags};
use std::process::{Command, Stdio};

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

pub fn env(name: &str, or: &str) -> String { std::env::var(name).ok().filter(|v| !v.is_empty()).unwrap_or(or.into()) }

/// says what it does with -v
pub fn log(text: impl AsRef<str>) {
    if std::env::args().any(|a| a == "-v") {
        eprintln!("{}: {}", std::env::args().next().unwrap_or_default().rsplit('/').next().unwrap_or(""), text.as_ref());
    }
}

/// a language chosen since the session started counts: it is read again before a notice is built
pub fn follow_language() {
    let file = std::fs::read_to_string("/etc/profile.d/glassine-locale.sh").unwrap_or_default();
    if let Some(lang) = file.lines().find_map(|l| l.trim().strip_prefix("export LANG=")) {
        let lang = lang.trim_matches(['"', '\'']);
        // (set keeps each catalogue it reads for good: only on a change)
        if lang.split(['_', '-', '.', '@']).next() != Some(glassine_text::language().as_str()) {
            glassine_text::set(lang);
        }
    }
}

pub fn session() -> DBusConnection {
    gio::bus_get_sync(BusType::Session, Cancellable::NONE).unwrap_or_else(|e| {
        eprintln!("no session bus: {}", e.message());
        std::process::exit(1)
    })
}

pub struct Notice<'a> { pub app: &'a str, pub icon: &'a str, pub title: &'a str, pub body: &'a str, /** what a tap does */ pub tap: &'a str }

/// shows it until it is tapped or put away; its number
pub fn show(bus: &DBusConnection, n: &Notice) -> Result<u32, glib::Error> {
    let hints = glib::VariantDict::new(None);
    hints.insert("desktop-entry", "org.glassine.Settings");
    let args = Variant::tuple_from_iter([n.app.to_variant(), 0u32.to_variant(), n.icon.to_variant(), n.title.to_variant(), n.body.to_variant(),
        ["default", n.tap].to_variant(), hints.end(), 0i32.to_variant()]);
    let r = bus.call_sync(Some(NAME), PATH, NAME, "Notify", Some(&args), None, DBusCallFlags::NONE, 5000, Cancellable::NONE)?;
    Ok(r.child_value(0).get().unwrap_or(0))
}

/// calls `f` with a notice's number when it is tapped (true) or gone (false)
#[allow(deprecated)] // (its successor ends with the value it returns)
pub fn follow(bus: &DBusConnection, f: impl Fn(u32, bool) + Clone + 'static) {
    for (signal, tapped) in [("ActionInvoked", true), ("NotificationClosed", false)] {
        let f = f.clone();
        bus.signal_subscribe(None, Some(NAME), Some(signal), Some(PATH), None, DBusSignalFlags::NONE, move |_, _, _, _, _, v| {
            if let Some(id) = v.child_value(0).get::<u32>().filter(|_| !tapped || v.child_value(1).str() == Some("default")) {
                f(id, tapped);
            }
        });
    }
}

pub fn open_settings(args: &[&str]) {
    let c = Command::new(env("GLASSINE_SETTINGS", "/usr/bin/glassine-settings")).args(args).stdin(Stdio::null()).spawn();
    match c {
        // (waited for, or it would stay as a zombie)
        Ok(mut c) => drop(std::thread::spawn(move || c.wait())),
        Err(e) => log(format!("Settings: {e}")),
    }
}
