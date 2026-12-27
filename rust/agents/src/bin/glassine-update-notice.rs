// SPDX-License-Identifier: GPL-2.0-or-later
//! glassine-update-notice: one notice when a system update is ready ("Update ready"), and, with the
//! update setting on Notify only, when one is available. The system update job (GlassineOS/boot,
//! glassine-update-check) writes its result to /run/glassine/update-check; a tap on the notice opens
//! Settings on About, where Restart to update is.
//!
//! An update is announced once: which one it was is kept in ~/.local/state/glassine/update-noticed.
//!
//!   glassine-update-notice [-v]     (the session starts it, and again when it ends)
//! For tests: GLASSINE_UPDATE_RESULT, GLASSINE_UPDATE_CONF, GLASSINE_UPDATE_SEEN, GLASSINE_UPDATE_POLL
//! (seconds), GLASSINE_SETTINGS (the command).
use gio::{glib, DBusConnection};
use glassine_agents::{env, follow, follow_language, log, open_settings, session, show, Notice};
use glassine_text::{m, tr};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Policy { Automatic, Notify, Off }

/// as the job reads it: no file is automatic, any other word is notify
fn policy(text: &str) -> Policy {
    match text.lines().next().unwrap_or("").trim() { "" | "automatic" => Policy::Automatic, "off" => Policy::Off, _ => Policy::Notify }
}

/// the notice that is due: a key that names the update, the title, the text
fn due(result: &str, mode: Policy) -> Option<(String, &'static str, &'static str)> {
    let get = |k: &str| result.lines().filter_map(|l| l.split_once('=')).filter(|p| p.0.trim() == k).map(|p| p.1.trim()).next_back().unwrap_or("");
    let (r, why, staged, newest) = (get("result"), get("reason"), get("staged"), get("newest"));
    // this run staged it, or a later one found it staged: it stays ready until the restart
    if (r == "staged" && !staged.is_empty()) || (r == "up-to-date" && why == "staged" && !newest.is_empty()) {
        let text = if get("restore_removed").is_empty() { m!("Restart to update.") }
            else { m!("Restart to update. An old restore point was removed to make room. Your files and apps were not touched.") };
        return Some((format!("staged:{}", if staged.is_empty() { newest } else { staged }), m!("Update ready"), text));
    }
    match (r, why) {
        _ if newest.is_empty() => None,
        ("failed", "no-room") => Some((format!("room:{newest}"), m!("An update needs more space"), m!("Open Settings to see how much."))),
        ("available", _) if mode == Policy::Notify => Some((format!("available:{newest}"), m!("Update available"), m!("Open Settings to download it."))),
        _ => None,
    }
}

fn read(p: impl AsRef<Path>) -> String { std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default() }

fn seen_file() -> PathBuf {
    let state = env("XDG_STATE_HOME", &(env("HOME", "/") + "/.local/state"));
    env("GLASSINE_UPDATE_SEEN", &(state + "/glassine/update-noticed")).into()
}

fn look(bus: &DBusConnection, mine: &RefCell<Vec<u32>>) {
    let result = read(env("GLASSINE_UPDATE_RESULT", "/run/glassine/update-check"));
    let seen = seen_file();
    let Some((key, title, body)) = due(&result, policy(&read(env("GLASSINE_UPDATE_CONF", "/etc/glassine/system-updates")))) else { return };
    if read(&seen).trim() == key {
        return;
    }
    follow_language();
    match show(bus, &Notice { app: tr!("System update"), icon: "system-software-update", title: tr(title), body: tr(body), tap: tr!("Open Settings") }) {
        Ok(id) => mine.borrow_mut().push(id),
        Err(e) => return log(format!("not shown: {}", e.message())), // the shell is not up yet: next time
    }
    log(format!("notice {key}"));
    let new = seen.with_extension("new");
    let kept = seen.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&new, key + "\n")).and_then(|_| std::fs::rename(&new, &seen));
    if let Err(e) = kept {
        log(format!("not kept: {e}"));
    }
}

fn main() {
    glassine_text::init();
    let bus = session();
    let mine: Rc<RefCell<Vec<u32>>> = Rc::default();
    let m = mine.clone();
    follow(&bus, move |id, tapped| {
        let was = m.borrow().len();
        m.borrow_mut().retain(|i| *i != id);
        if tapped && m.borrow().len() < was {
            open_settings(&["about"]);
        }
    });
    let every = Duration::from_secs(env("GLASSINE_UPDATE_POLL", "60").parse().unwrap_or(60).max(1));
    glib::timeout_add_local_once(Duration::from_secs(2), move || {
        look(&bus, &mine);
        glib::timeout_add_local(every, move || {
            look(&bus, &mine);
            glib::ControlFlow::Continue
        });
    });
    glib::MainLoop::new(None, false).run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_notice() {
        let d = |t, m| due(t, m).map(|n| (n.0, n.1));
        let is = |k: &str, t| Some((k.to_string(), t));
        assert_eq!(d("result=staged\nstaged=b2\nnewest=b2\n", Policy::Automatic), is("staged:b2", "Update ready"));
        assert_eq!(d("result=staged\nstaged=b2\n", Policy::Off), is("staged:b2", "Update ready"));
        // a later run that finds it staged: the same key, so no second notice
        assert_eq!(d("result=up-to-date\nreason=staged\nnewest=b2\n", Policy::Automatic), is("staged:b2", "Update ready"));
        assert_eq!(due("result=staged\nstaged=b2\n", Policy::Automatic).unwrap().2, "Restart to update.");
        assert!(due("result=staged\nstaged=b2\nrestore_removed=1\n", Policy::Automatic).unwrap().2.contains("An old restore point was removed"));
        assert_eq!(d("result=failed\nreason=no-room\nnewest=b2\nshort_kib=9\n", Policy::Automatic), is("room:b2", "An update needs more space"));
        assert_eq!(d("result=available\nnewest=b3\n", Policy::Notify), is("available:b3", "Update available"));
        for (t, m) in [("result=up-to-date\nreason=current\nnewest=b2\n", Policy::Automatic), ("result=available\nnewest=b3\n", Policy::Automatic), ("result=available\nnewest=b3\n", Policy::Off),
            ("result=failed\nreason=network\n", Policy::Automatic), ("result=waiting\nreason=metered\n", Policy::Automatic), ("result=skipped\n", Policy::Automatic), ("", Policy::Automatic)] {
            assert_eq!(d(t, m), None, "{t}");
        }
        assert_eq!(["", "automatic\n", "off\n", "notify\n", "daily\n"].map(policy), [Policy::Automatic, Policy::Automatic, Policy::Off, Policy::Notify, Policy::Notify]);
    }
}
