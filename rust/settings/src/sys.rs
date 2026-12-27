// SPDX-License-Identifier: GPL-2.0-or-later
//! Commands, files and the time, as every page needs them.
use glassine_text::{m, tr};
use pango::glib::DateTime;
use std::io::{Read, Seek, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const ROOT: &str = "/usr/sbin/glassine-settings-root";
/// the root helpers' "needs an administrator's password"
pub const AUTH_REFUSED: i32 = 77;

/// runs a command, with `input` for it to read: its exit code (127: it did not run or answer), output, errors
pub fn run_with(cmd: &[&str], timeout: u64, input: Option<&str>) -> (i32, String, String) {
    let child = Command::new(cmd[0]).args(&cmd[1..]).stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return (127, String::new(), e.to_string()),
    };
    // the pipes are read in threads of their own, so that a long answer can't block the command
    fn all(mut r: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = r.read_to_end(&mut b);
            String::from_utf8_lossy(&b).into_owned()
        })
    }
    let (o, e) = (child.stdout.take().map(all), child.stderr.take().map(all));
    if let (Some(s), Some(mut to)) = (input, child.stdin.take()) {
        let _ = to.write_all(s.as_bytes());
    }
    let end = Instant::now() + Duration::from_secs(timeout);
    let code = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s.code().unwrap_or(1),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return (127, String::new(), tr!("{program} did not answer in time.", program = cmd[0]));
            }
        }
    };
    let get = |h: Option<std::thread::JoinHandle<String>>| h.and_then(|h| h.join().ok()).unwrap_or_default();
    (code, get(o), get(e).trim().to_string())
}

pub fn run(cmd: &[&str], timeout: u64) -> (i32, String, String) { run_with(cmd, timeout, None) }

pub fn out(cmd: &[&str]) -> String { run(cmd, 20).1 }

/// starts a program and lets it go
pub fn spawn(cmd: &[&str]) {
    if let Ok(mut c) = Command::new(cmd[0]).args(&cmd[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        std::thread::spawn(move || c.wait());
    }
}

/// a file's text without the white space around it; "" when it can't be read
pub fn read(path: impl AsRef<std::path::Path>) -> String {
    std::fs::read(path).map(|b| String::from_utf8_lossy(&b).trim().to_string()).unwrap_or_default()
}

pub fn exists(path: impl AsRef<std::path::Path>) -> bool { path.as_ref().exists() }

/// writes a small file of the person's, with its folder
pub fn write(path: &str, text: &str) -> std::io::Result<()> {
    if let Some(d) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(path, text)
}

/// the same for a file others read at any time: it is replaced whole
pub fn replace(path: &str, text: &str) -> std::io::Result<()> {
    let tmp = format!("{path}.tmp");
    match std::fs::metadata(path) {
        // (who may read it stays, also while it is written)
        Ok(m) => {
            let _ = std::fs::remove_file(&tmp);
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
            f.set_permissions(m.permissions())?;
            std::io::Write::write_all(&mut f, text.as_bytes())?;
        }
        Err(_) => write(&tmp, text)?,
    }
    std::fs::rename(tmp, path)
}

/// removes a file; one that is not there is fine
pub fn remove(path: &str) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

pub fn home() -> String { std::env::var("HOME").unwrap_or("/home/user".into()) }

const DAYS: [(&str, &str); 7] = [(m!("Mon"), m!("Monday")), (m!("Tue"), m!("Tuesday")), (m!("Wed"), m!("Wednesday")), (m!("Thu"), m!("Thursday")), (m!("Fri"), m!("Friday")),
    (m!("Sat"), m!("Saturday")), (m!("Sun"), m!("Sunday"))];
const MONTHS: [(&str, &str); 12] = [(m!("Jan"), m!("January")), (m!("Feb"), m!("February")), (m!("Mar"), m!("March")), (m!("Apr"), m!("April")), (m!("May"), m!("May")), (m!("Jun"), m!("June")),
    (m!("Jul"), m!("July")), (m!("Aug"), m!("August")), (m!("Sep"), m!("September")), (m!("Oct"), m!("October")), (m!("Nov"), m!("November")), (m!("Dec"), m!("December"))];

/// a local time (now, or seconds since 1970) in `format` (a text of the interface when it has a
/// date in it: tr!("%-d %b")); the days' and months' names are the interface's language's
pub fn at(secs: Option<i64>, format: &str) -> String {
    let Ok(t) = secs.map_or_else(DateTime::now_local, DateTime::from_unix_local) else { return String::new() };
    let (d, m) = (DAYS[t.day_of_week() as usize - 1], MONTHS[t.month() as usize - 1]);
    let f = [("%a", d.0), ("%A", d.1), ("%b", m.0), ("%B", m.1)].iter().fold(format.to_string(), |f, (k, name)| f.replace(k, glassine_text::tr(name)));
    t.format(&f).map(String::from).unwrap_or_default()
}

pub fn now() -> i64 { DateTime::now_utc().map_or(0, |t| t.to_unix()) }
pub fn hhmm() -> String { at(None, "%H:%M") }

/// one error of the system in its own words, without the program's
pub fn why(e: &std::io::Error) -> String {
    let s = e.to_string();
    s.split(" (os error").next().unwrap_or(&s).to_string()
}

/// A key=value file (or @key=value) edited in place: comments, order and the other lines stay
/// (the files in /etc/glassine are group-writable, their folder is not). An edit holds an exclusive
/// lock from the read to the write, as glassine-shell does, and never truncates first: a reader
/// never sees an empty file, and a full disk fails the edit before anything changes.
pub struct Conf { path: &'static str, prefix: &'static str }

impl Conf {
    pub const fn new(path: &'static str, prefix: &'static str) -> Conf { Conf { path, prefix } }

    pub fn text(&self) -> String { read(self.path) }

    fn is(&self, line: &str, key: &str) -> bool {
        line.split_once('=').is_some_and(|(k, _)| k.trim().strip_prefix(self.prefix) == Some(key))
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.text().lines().find(|l| self.is(l, key)).and_then(|l| l.split_once('=')).map(|l| l.1.trim().to_string())
    }

    /// a number; a missing, empty or damaged one is `or`
    pub fn int(&self, key: &str, or: i32) -> i32 { self.get(key).and_then(|v| v.parse().ok()).unwrap_or(or) }

    /// several keys in one write: a reader never sees half of them
    pub fn set(&self, kv: &[(&str, String)]) -> Result<(), String> {
        self.edit(|ls| for (key, val) in kv {
            let line = format!("{}{}={}", self.prefix, key, val);
            let mut done = false;
            for l in ls.iter_mut().filter(|l| self.is(l, key)) {
                (*l, done) = (line.clone(), true);
            }
            if !done {
                // a global goes above the app lines
                let at = ls.iter().position(|l| !self.prefix.is_empty() && !l.is_empty() && !l.starts_with(['#', '@'])).unwrap_or(ls.len());
                ls.insert(at, line);
            }
        })
    }

    pub fn unset(&self, keys: &[&str]) -> Result<(), String> { self.edit(|ls| ls.retain(|l| !keys.iter().any(|k| self.is(l, k)))) }

    /// An app's line, `NAME key=value ...`: a value on it, or off it (None). A line without values goes.
    pub fn set_word(&self, name: &str, key: &str, val: Option<&str>) -> Result<(), String> {
        self.edit(|ls| {
            let word = val.map(|v| format!("{key}={v}"));
            let Some(i) = ls.iter().position(|l| l.split_whitespace().next() == Some(name)) else {
                ls.extend(word.map(|w| format!("{name} {w}")));
                return;
            };
            let mut t: Vec<&str> = ls[i].split_whitespace().filter(|t| t.split_once('=').is_none_or(|t| t.0 != key)).collect();
            t.extend(word.as_deref());
            if t.len() == 1 { drop(ls.remove(i)) } else { ls[i] = t.join(" ") }
        })
    }

    /// the lines of the apps: name, values
    pub fn words(&self) -> Vec<(String, Vec<(String, String)>)> {
        self.text().lines().filter_map(|l| {
            let mut t = l.split_whitespace();
            let name = t.next().filter(|n| !n.starts_with(['#', '@']) && *n != "*")?;
            Some((name.to_string(), t.map(|t| t.split_once('=').unwrap_or((t, ""))).map(|(k, v)| (k.into(), v.into())).collect()))
        }).collect()
    }

    /// The globals and the `*` line of a file with app lines are never lost on the way: one that
    /// reads empty is damaged, and is not built up again from an app's line alone.
    fn guard(&self, old: &[String], new: &[String], was: bool) -> Result<(), String> {
        let globals = |ls: &[String]| ls.iter().any(|l| l.starts_with(['#', '@']) || l.split_whitespace().next() == Some("*"));
        if self.prefix.is_empty() {
            Ok(())
        } else if was && old.is_empty() {
            Err(tr!("{path} is empty: not editing it (restore it first)", path = self.path))
        } else if globals(old) && !globals(new) {
            Err(tr!("{path}: the edit would drop every global and the '*' line: refused", path = self.path))
        } else {
            Ok(())
        }
    }

    /// `f` changes the lines, under the lock
    pub fn edit(&self, f: impl FnOnce(&mut Vec<String>)) -> Result<(), String> {
        let bad = |e: std::io::Error| format!("{}: {}", self.path, why(&e));
        let was = exists(self.path);
        let mut file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(self.path).map_err(bad)?;
        // SAFETY: the descriptor of the open file; the lock ends when it is closed
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err(bad(std::io::Error::last_os_error()));
        }
        let mut data = Vec::new();
        file.read_to_end(&mut data).map_err(bad)?;
        let old: Vec<String> = String::from_utf8_lossy(&data).lines().map(String::from).collect();
        let mut new = old.clone();
        f(&mut new);
        if new == old {
            return Ok(());
        }
        self.guard(&old, &new, was)?;
        let text = if new.is_empty() { String::new() } else { new.join("\n") + "\n" };
        if text.len() > data.len() {
            // SAFETY: as above. No room left: nothing has changed yet
            let e = unsafe { libc::posix_fallocate(file.as_raw_fd(), 0, text.len() as libc::off_t) };
            if e != 0 {
                return Err(bad(std::io::Error::from_raw_os_error(e)));
            }
        }
        file.rewind().and_then(|_| file.write_all(text.as_bytes())).and_then(|_| file.set_len(text.len() as u64)).and_then(|_| file.sync_all()).map_err(bad)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_configuration_keeps_what_it_does_not_know() {
        let p: &'static str = Box::leak(format!("{}/conf-{}", std::env::temp_dir().display(), std::process::id()).into_boxed_str());
        std::fs::write(p, "# note\n@a=1\n\nfoot paint=a2\n").unwrap();
        let c = Conf::new(p, "@");
        c.set(&[("a", "2".into()), ("b", "3".into())]).unwrap();
        assert_eq!(std::fs::read_to_string(p).unwrap(), "# note\n@a=2\n\n@b=3\nfoot paint=a2\n");
        assert_eq!((c.get("b").as_deref(), c.int("a", 0), c.int("c", 7)), (Some("3"), 2, 7));
        c.set(&[("b", String::new())]).unwrap();
        assert_eq!(std::fs::read_to_string(p).unwrap(), "# note\n@a=2\n\n@b=\nfoot paint=a2\n");
        c.set_word("foot", "motion", Some("always")).unwrap();
        c.set_word("foot", "paint", None).unwrap();
        c.set_word("luajit", "pages", Some("on")).unwrap();
        assert_eq!(c.words(), [("foot".into(), vec![("motion".into(), "always".into())]), ("luajit".into(), vec![("pages".into(), "on".into())])]);
        c.set_word("foot", "motion", None).unwrap();
        c.unset(&["a", "b"]).unwrap();
        assert_eq!(std::fs::read_to_string(p).unwrap(), "# note\n\nluajit pages=on\n");
        std::fs::write(p, "").unwrap();
        assert!(c.set_word("foot", "motion", Some("always")).is_err(), "a damaged file");
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn a_command_gets_its_input() {
        assert_eq!(run_with(&["cat"], 5, Some("x\n")), (0, "x\n".into(), String::new()));
        assert_eq!(run(&["/nowhere/x"], 5).0, 127);
    }
}
