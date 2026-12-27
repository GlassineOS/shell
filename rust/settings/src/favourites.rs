// SPDX-License-Identifier: GPL-2.0-or-later
//! Home's favourite apps: the `favourites` of home.conf (GlassineOS/home docs/home-conf.md), a TOML
//! file of Home's. Settings changes that value only, holding Home's own lock, and leaves a file it
//! can't read, or one of a newer Home, alone.
use crate::sys::{home, why};
use glassine_text::tr;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use toml_edit::{value, Array, DocumentMut};

/// the newest version of the file Settings knows
const VERSION: i64 = 2;

fn file() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME").ok().filter(|x| x.starts_with('/')).unwrap_or_else(|| home() + "/.config");
    Path::new(&base).join("glassine/home.conf")
}

fn parse(text: &str) -> Result<(DocumentMut, Vec<String>), String> {
    let d: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| tr!("Home's layout file can't be read ({why}); not changing it", why = e.message()))?;
    match d.get("version").and_then(|v| v.as_integer()) {
        Some(v) if v > VERSION => return Err(tr!("Home's layout file was written by a newer Home (version {version}); not changing it", version = v)),
        Some(1..) => {}
        _ => return Err(tr!("Home's layout file has no version; not changing it").into()),
    }
    let favs = match d.get("favourites") {
        None => Some(Vec::new()),
        Some(f) => f.as_array().and_then(|a| a.iter().map(|x| x.as_str().map(String::from)).collect()),
    };
    favs.map(|f| (d, f)).ok_or_else(|| tr!("Home's layout file has a favourites that is not a list of apps; not changing it").into())
}

/// the shell's list from before Home had one; Home takes it over once
fn old() -> Vec<String> {
    let t = std::fs::read_to_string(home() + "/.config/glassine-shell/favourites").unwrap_or_default();
    t.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

pub fn read() -> Vec<String> {
    match std::fs::read_to_string(file()) {
        Ok(t) => parse(&t).map(|p| p.1).unwrap_or_default(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => old(),
        Err(_) => Vec::new(),
    }
}

/// the file's text with the app in or out (a new one goes last), and the list
fn change(text: Option<&str>, app: &str, on: bool) -> Result<(String, Vec<String>), String> {
    let (mut d, mut favs) = match text {
        Some(t) => parse(t)?,
        // (version 1 has only this: Home lays the rest out)
        None => ("version = 1\n".parse().map_err(|_| tr!("no document"))?, old()),
    };
    favs.retain(|f| f != app);
    if on {
        favs.push(app.into());
    }
    let mut new = value(favs.iter().collect::<Array>());
    if let (Some(n), Some(was)) = (new.as_value_mut(), d.get("favourites").and_then(|f| f.as_value())) {
        // a comment behind it stays
        *n.decor_mut() = was.decor().clone();
    }
    d["favourites"] = new;
    Ok((d.to_string(), favs))
}

/// -> the list now
pub fn set(app: &str, on: bool) -> Result<Vec<String>, String> { set_in(&file(), app, on) }

fn set_in(path: &Path, app: &str, on: bool) -> Result<Vec<String>, String> {
    let io = |e: std::io::Error| format!("{}: {}", path.display(), why(&e));
    let dir = path.parent().ok_or(tr!("no folder"))?;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir).map_err(io)?;
    let lock = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).mode(0o600).custom_flags(libc::O_NOFOLLOW)
        .open(path.with_extension("conf.lock")).map_err(io)?;
    // SAFETY: the descriptor of the open file; the lock ends when it is closed
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(io(std::io::Error::last_os_error()));
    }
    let text = match std::fs::read_to_string(path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(io(e)),
    };
    let (new, favs) = change(text.as_deref(), app, on)?;
    if text.as_deref() != Some(&new) {
        let tmp = dir.join(format!(".home.conf.{}", std::process::id()));
        let put = || {
            let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
            f.write_all(new.as_bytes())?;
            f.sync_all()?;
            std::fs::rename(&tmp, path)?;
            std::fs::File::open(dir)?.sync_all()
        };
        put().map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            io(e)
        })?;
    }
    Ok(favs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "# mine\nversion = 2\nfavourites = [\n  \"a\",  # first\n  \"b\"\n]  # the apps\n\n[[widget]]\nkind = 'clock' # big\n  size=[1,2]\n";

    #[test]
    fn only_the_favourites_change() {
        let (t, f) = change(Some(HOME), "c", true).unwrap();
        assert_eq!(f, ["a", "b", "c"]);
        assert_eq!(t, "# mine\nversion = 2\nfavourites = [\"a\", \"b\", \"c\"]  # the apps\n\n[[widget]]\nkind = 'clock' # big\n  size=[1,2]\n");
        assert_eq!(change(Some(&t), "a", false).unwrap().1, ["b", "c"]);
        let (t, _) = change(Some("version = 1\n[[page]]\nx = 1\n"), "a", true).unwrap();
        assert_eq!(t, "version = 1\nfavourites = [\"a\"]\n[[page]]\nx = 1\n");
    }

    #[test]
    fn a_file_it_does_not_know_is_left_alone() {
        for t in ["version = 3\n", "favourites = []\n", "version = 1\nfavourites = 3\n", "version = \n", ""] {
            assert!(change(Some(t), "a", true).is_err(), "{t}");
        }
    }

    #[test]
    fn the_file_is_replaced_whole() {
        let d = std::env::temp_dir().join(format!("home-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("home.conf");
        std::fs::write(&p, HOME).unwrap();
        assert_eq!(set_in(&p, "b", false).unwrap(), ["a"]);
        assert!(std::fs::read_to_string(&p).unwrap().contains("favourites = [\"a\"]  # the apps"));
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2, "the file and its lock");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_rest_of_the_file_stays() {
        let add = |t: &str, app: &str| change(Some(t), app, true).unwrap().0;
        let w = "\n[[widget]]\nuuid = \"0b5c3c2e-6a2b-4f0e-9c1d-1f2e3d4c5b6a\"\nwidget = \"home/all-apps\"\nsize = 3\nfavourites = [\"hand\"]\n";
        for (was, is) in [
            // a list over lines, a ] in a name
            ("version = 1\nfavourites = [\n  \"a\",  # one\n  \"b]c\",\n]\nother = 1\n", "version = 1\nfavourites = [\"a\", \"b]c\", \"d\"]\nother = 1\n"),
            // other values with lines that begin with [
            ("version = 1\nmatrix = [\n  [1, 2],\n  [3, 4],\n]\nnote = \"\"\"\n[not a table]\n\"\"\"\nfavourites = [\n  \"a\",\n] # kept\nafter = [\n  [5],\n]\n[[widget]]\nwidget = \"x\"\n",
             "version = 1\nmatrix = [\n  [1, 2],\n  [3, 4],\n]\nnote = \"\"\"\n[not a table]\n\"\"\"\nfavourites = [\"a\", \"d\"] # kept\nafter = [\n  [5],\n]\n[[widget]]\nwidget = \"x\"\n"),
            ("version = 1\nfavourites = [\"a\"]# glued\n", "version = 1\nfavourites = [\"a\", \"d\"]# glued\n"),
        ] {
            assert_eq!(add(was, "d"), is);
        }
        // a widget's own favourites are not Home's
        let t = format!("version = 1\n{w}");
        assert!(parse(&t).unwrap().1.is_empty());
        assert_eq!(add(&t, "foot"), format!("version = 1\nfavourites = [\"foot\"]\n{w}"));
        for t in ["version = 1\nwidget = []\n", "version = 1"] {
            let new = add(t, "foot");
            assert!(new.starts_with("version = 1\n") && new.contains(t.split_once('\n').map_or("", |p| p.1)) && parse(&new).unwrap().1 == ["foot"], "{new}");
        }
        let odd = "q\"uote\\ \ttab\u{7}";
        assert_eq!(parse(&add("version = 1\n", odd)).unwrap().1, [odd]);
        assert!(change(Some("version = 2\n[[node]]\nkind = \"col\n"), "a", true).is_err());
    }

    #[test]
    fn home_is_waited_for() {
        let d = std::env::temp_dir().join(format!("home-lock-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("home.conf");
        std::fs::write(&p, HOME).unwrap();
        let lock = std::fs::File::create(d.join("home.conf.lock")).unwrap();
        // SAFETY: an open file's descriptor
        assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) }, 0);
        let q = p.clone();
        let t = std::thread::spawn(move || set_in(&q, "z", true));
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), HOME);
        drop(lock);
        assert_eq!(t.join().unwrap().unwrap(), ["a", "b", "z"]);
        let was = std::fs::metadata(&p).unwrap().modified().unwrap();
        set_in(&p, "z", true).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), was, "nothing new: not written");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
