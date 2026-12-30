// SPDX-License-Identifier: GPL-2.0-or-later
//! glassine-setup-apply: writes the first-run setup's choices, as root (doas from the setup user,
//! /etc/doas.d/glassine-setup.conf). The plan comes as JSON on stdin (the password inside it, never
//! on the command line or on disk):
//!
//!   {"language": "de", "voice": "white", "zone": "Europe/Berlin", "ntp": true,
//!    "clock24": true, "layout": "de", "osk": true, "hostname": "anna-note",
//!    "user": {"name": "anna", "fullname": "Anna Krause", "password": "…",
//!             "admin": true, "autologin": false},
//!    "admin_password": "glassine", "packs": ["web", "containers"], "network": "skipped",
//!    "ui_size": {"key": "MAKE MODEL SERIAL", "percent": 90}}
//!
//! Only what the setup asked is in it: without "user" the account exists (its home gets the
//! profile), without "voice" the look stays, without "packs" the recorded ones, without
//! "admin_password" root's. "ui_size" is the interface size of the display the setup ran on, kept in
//! the account's ~/.config/glassine/ui-size. "network": "skipped" is recorded: it is not asked again.
//!
//!   glassine-setup-apply --check     only checks the plan
//!   glassine-setup-apply --dry-run   prints the steps, changes nothing
//!   glassine-setup-apply             applies it
//!
//! One line per event (the Installing screen reads them):
//!   steps N | step I ID LABEL (from 1) | ok ID | fail ID REASON | done | done-with-skips | failed ID
//! A plan that is refused: "invalid FIELD REASON" lines, exit 1.
//!
//! Doing it again is safe: locale, then the account (again: its password and groups), the profile,
//! a step per pack, cleanup. A pack that fails is reported and the rest go on; setup.conf moves it
//! from packs= to packs-failed=, so that it never makes the setup run again. What a pack installs is
//! in packs.conf, not in the plan, and only packs with status=offered install.
//!
//! For tests: GLASSINE_SETUP_APK, GLASSINE_SETUP_FLATPAK (the commands), GLASSINE_SETUP_PACKS
//! (packs.conf), GLASSINE_SETUP_NOLIVE=1 (no hostname or service calls), GLASSINE_SETUP_NOSLEEP,
//! GLASSINE_SETUP_RECORD (the accounts record), GLASSINE_SETUP_ARLIB (accounts-record.sh).
use serde_json::Value;
use std::io::{Read, Write};
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

/// (what the setup calls it, its locale)
const LANGS: [(&str, &str); 8] = [("en-GB", "en_GB.UTF-8"), ("en-US", "en_US.UTF-8"), ("de", "de_DE.UTF-8"), ("fr", "fr_FR.UTF-8"),
    ("es", "es_ES.UTF-8"), ("nb", "nb_NO.UTF-8"), ("nl", "nl_NL.UTF-8"), ("pl", "pl_PL.UTF-8")];
/// (id, xkb's "LAYOUT [VARIANT]", the on-screen keyboard's layers)
const LAYOUTS: [(&str, &str, &str); 6] = [("en-gb", "gb", "full,special"), ("en-us", "us", "full,special"), ("de", "de", "german,special"),
    ("de-nd", "de nodeadkeys", "german,special"), ("fr", "fr", "full,special"), ("no", "no", "full,special")];
const VOICES: [&str; 4] = ["white", "editorial", "stationery", "scrapbook"];
const UI_STEPS: [i64; 4] = [80, 90, 100, 120];
const GROUPS: [&str; 6] = ["input", "video", "audio", "aid_inet", "aid_net_raw", "desktop"];
const COMMON: [&str; 9] = ["password", "12345678", "123456789", "qwertyui", "iloveyou", "sunshine", "princess", "password1", "glassine"];
const CONF: &str = "/etc/glassine/setup.conf";

type Res = Result<(), String>;

fn env(name: &str, or: &str) -> String { std::env::var(name).ok().filter(|v| !v.is_empty()).unwrap_or(or.into()) }
fn live() -> bool { env("GLASSINE_SETUP_NOLIVE", "").is_empty() }
fn read(p: impl AsRef<Path>) -> String { std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default() }
fn text<'a>(p: &'a Value, k: &str) -> &'a str { p[k].as_str().unwrap_or("") }
fn list(p: &Value) -> Vec<&str> { p["packs"].as_array().into_iter().flatten().filter_map(Value::as_str).collect() }
fn layout(p: &Value) -> Option<&'static (&'static str, &'static str, &'static str)> { LAYOUTS.iter().find(|l| l.0 == text(p, "layout")) }
fn locale(p: &Value) -> Option<&'static str> { LANGS.iter().find(|l| l.0 == text(p, "language")).map(|l| l.1) }
/// the account the plan makes
fn user(p: &Value) -> Option<&Value> { Some(&p["user"]).filter(|u| !u.is_null()) }

#[derive(Default)]
struct Pack { id: String, name: String, offered: bool, apk: Vec<String>, flatpak: Vec<String> }

fn packs() -> Vec<Pack> {
    let mut out: Vec<Pack> = Vec::new();
    for l in read(env("GLASSINE_SETUP_PACKS", "/usr/share/glassine/setup/packs.conf")).lines().map(str::trim).filter(|l| !l.starts_with('#')) {
        if let Some(id) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            out.push(Pack { id: id.into(), name: id.into(), ..Pack::default() });
        } else if let (Some(p), Some((k, v))) = (out.last_mut(), l.split_once('=')) {
            let words = || v.split_whitespace().map(String::from).collect();
            match k.trim() { "name" => p.name = v.trim().into(), "status" => p.offered = v.trim() == "offered", "apk" => p.apk = words(), "flatpak" => p.flatpak = words(), _ => {} }
        }
    }
    out
}

struct Account { name: String, uid: u32, home: String }

fn accounts() -> Vec<Account> {
    read("/etc/passwd").lines().filter_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.len() >= 7).then(|| Some(Account { name: f[0].into(), uid: f[2].parse().ok()?, home: f[5].into() }))?
    }).collect()
}
impl Account {
    fn desktop(&self) -> bool { (1000..65534).contains(&self.uid) }
}

/// the account the profile goes to: the plan's, else the one there is
fn target(plan: &Value) -> Option<Account> {
    let name = user(plan).map(|u| text(u, "name"));
    accounts().into_iter().find(|a| name.map_or(a.desktop(), |n| a.name == n))
}

/// setup.conf in its order
fn conf() -> Vec<(String, String)> {
    read(CONF).lines().map(str::trim).filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().into(), v.trim().into())).collect()
}
fn set(c: &mut Vec<(String, String)>, k: &str, v: &str) {
    match c.iter_mut().find(|p| p.0 == k) { Some(p) => p.1 = v.into(), None => c.push((k.into(), v.into())) }
}
fn save(c: &[(String, String)]) -> Res {
    write(CONF, &c.iter().fold("# glassine-setup (no secrets)\n".to_string(), |t, (k, v)| t + k + "=" + v + "\n"))
}

// ---- the check ----

fn all(s: &str, ok: impl Fn(char) -> bool) -> bool { s.chars().all(ok) }
fn small(c: char) -> bool { c.is_ascii_lowercase() || c.is_ascii_digit() }

fn check(plan: &Value) -> Vec<(&'static str, String)> {
    let mut bad: Vec<(&'static str, String)> = Vec::new();
    let mut no = |refused: bool, field, why: &str| if refused { bad.push((field, why.into())) };
    if let Some(u) = user(plan) {
        let name = text(u, "name");
        let shape = name.len() <= 32 && name.starts_with(|c: char| c.is_ascii_lowercase() || c == '_') && all(name, |c| small(c) || c == '_' || c == '-');
        no(!shape, "user.name", "lower-case letters, digits, - and _, starting with a letter");
        no(shape && accounts().iter().any(|a| a.name == name && !a.desktop()), "user.name", "a system account has this name");
        no(text(u, "fullname").trim().is_empty() || text(u, "fullname").contains([':', '\n']), "user.fullname", "needed, without ':'");
        let pw = text(u, "password");
        let short = pw.chars().count() < 8 || pw.contains('\n');
        no(short, "user.password", "at least 8 characters");
        no(!short && COMMON.contains(&pw.to_lowercase().as_str()), "user.password", "a common password");
    } else {
        no(!accounts().iter().any(Account::desktop), "user", "no account yet: the plan needs one");
    }
    let ap = text(plan, "admin_password");
    no(!plan["admin_password"].is_null() && (ap.chars().count() < 8 || ap.contains(['\n', ':'])), "admin_password", "at least 8 characters");
    let h = text(plan, "hostname");
    no(!(1..=63).contains(&h.len()) || h.starts_with('-') || h.ends_with('-') || !all(h, |c| small(c) || c == '-'), "hostname", "letters, digits and -");
    let z = text(plan, "zone");
    // (UTC: nobody chose a city)
    let zone = (z == "UTC" || z.contains('/')) && z.split('/').all(|p| !p.is_empty() && all(p, |c| c.is_ascii_alphanumeric() || "_+-".contains(c)));
    no(!zone || !Path::new("/usr/share/zoneinfo").join(z).is_file(), "zone", "no such time zone");
    no(layout(plan).is_none(), "layout", "unknown");
    no(locale(plan).is_none(), "language", "unknown");
    no(!plan["voice"].is_null() && !VOICES.contains(&text(plan, "voice")), "voice", "unknown");
    let (us, key) = (&plan["ui_size"], text(&plan["ui_size"], "key"));
    no(!us.is_null() && (!us["percent"].as_i64().is_some_and(|p| UI_STEPS.contains(&p)) || key.trim().is_empty() || key.contains(['\n', '\r'])), "ui_size", "not a step for an output");
    let known = packs();
    for p in plan["packs"].as_array().into_iter().flatten() {
        let id = p.as_str().unwrap_or("?");
        no(!known.iter().any(|k| k.offered && k.id == id), "packs", &format!("not offered: {id}"));
    }
    bad
}

// ---- the steps ----

/// runs a command; its last line when it fails
fn run(cmd: &[&str], input: Option<&str>) -> Res {
    let of = |e: std::io::Error| format!("{}: {e}", cmd[0]);
    let mut c = Command::new(cmd[0]).args(&cmd[1..]).env("GLASSINE_APK_ACK", "1").stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(of)?;
    if let (Some(t), Some(mut i)) = (input, c.stdin.take()) {
        i.write_all(t.as_bytes()).map_err(of)?;
    }
    let o = c.wait_with_output().map_err(of)?;
    if o.status.success() {
        return Ok(());
    }
    let said = if o.stderr.is_empty() { o.stdout } else { o.stderr };
    Err(String::from_utf8_lossy(&said).trim().lines().last().map_or(format!("{} failed", cmd[0]), String::from))
}
/// one whose failure changes nothing here
fn may(cmd: &[&str]) { let _ = run(cmd, None); }

fn why(p: &str) -> impl Fn(std::io::Error) -> String + '_ { move |e| format!("{p}: {e}") }

fn write(path: &str, t: &str) -> Res {
    if let Some(d) = Path::new(path).parent() {
        std::fs::create_dir_all(d).map_err(why(path))?;
    }
    let tmp = format!("{path}.setup");
    std::fs::write(&tmp, t).map_err(why(path))?;
    std::fs::set_permissions(&tmp, PermissionsExt::from_mode(0o644)).map_err(why(path))?;
    match std::fs::rename(&tmp, path) {
        // mounted on its own (a container's hosts): in place
        Err(e) if matches!(e.kind(), std::io::ErrorKind::ResourceBusy | std::io::ErrorKind::CrossesDevices) => {
            std::fs::write(path, t).map_err(why(path))?;
            std::fs::remove_file(&tmp).map_err(why(path))
        }
        r => r.map_err(why(path)),
    }
}
fn remove(path: &str) -> Res {
    match std::fs::remove_file(path) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(why(path)(e)), _ => Ok(()) }
}
fn marker(path: &str, there: bool) -> Res { if there { write(path, "") } else { remove(path) } }

/// the accounts' record in the home: glassine-home restores them from it after a full reset
fn save_record() {
    let lib = env("GLASSINE_SETUP_ARLIB", "/usr/lib/glassine/accounts-record.sh");
    if Path::new(&lib).exists() {
        may(&["sh", "-c", ". \"$1\" && ar_save \"$2\"", "sh", &lib, &env("GLASSINE_SETUP_RECORD", "/home/.glassine/accounts")]);
    }
}

fn system(plan: &Value) -> Res {
    let (zone, h) = (text(plan, "zone"), text(plan, "hostname"));
    let (Some(l), Some(lang)) = (layout(plan), locale(plan)) else { return Err("an unknown layout or language".into()) };
    remove("/etc/localtime.setup")?;
    symlink(format!("/usr/share/zoneinfo/{zone}"), "/etc/localtime.setup").map_err(why("/etc/localtime"))?;
    std::fs::rename("/etc/localtime.setup", "/etc/localtime").map_err(why("/etc/localtime"))?;
    write("/etc/timezone", &format!("{zone}\n"))?;
    marker("/etc/glassine/ntp-off", plan["ntp"] == false)?;
    write("/etc/hostname", &format!("{h}\n"))?;
    let hosts: String = read("/etc/hosts").lines().filter(|l| !l.starts_with("127.0.1.1")).map(|l| format!("{l}\n")).collect();
    write("/etc/hosts", &format!("{hosts}127.0.1.1\t{h}\n"))?;
    if live() {
        may(&["hostname", h]);
    }
    write("/etc/profile.d/glassine-locale.sh", &format!("# glassine-setup: the language chosen at first start\nexport LANG={lang}\n"))?;
    write("/etc/glassine/osk-layers", &format!("{}\n", l.2))?;
    // the record of the answers; what was not asked again stays
    let mut c = conf();
    c.retain(|p| p.0 != "adopted");
    for k in ["language", "zone", "layout", "voice"] {
        if plan[k].is_string() {
            set(&mut c, k, text(plan, k));
        }
    }
    if let Some(u) = user(plan) {
        let yes = |k: &str| if u[k] == true { "yes" } else { "no" };
        set(&mut c, "user", text(u, "name"));
        set(&mut c, "admin", yes("admin"));
        set(&mut c, "autologin", yes("autologin"));
    }
    if plan["packs"].is_array() {
        set(&mut c, "packs", &list(plan).join(" "));
        // a new choice: earlier failures are forgotten
        c.retain(|p| p.0 != "packs-failed");
    }
    if !c.iter().any(|p| p.0 == "packs") {
        set(&mut c, "packs", "");
    }
    if plan["network"].is_string() {
        set(&mut c, "network", text(plan, "network"));
    }
    save(&c)
}

fn account(plan: &Value) -> Res {
    let Some(u) = user(plan) else { return Ok(()) };
    let (name, admin) = (text(u, "name"), u["admin"] == true);
    let home = format!("/home/{name}");
    let skel = Path::new("/etc/skel").is_dir();
    // desktop accounts whose home is gone (it was wiped, /etc kept) make room
    for a in accounts().iter().filter(|a| a.name != name && a.desktop() && !Path::new(&a.home).is_dir()) {
        may(&["deluser", &a.name]);
    }
    if !accounts().iter().any(|a| a.name == name) {
        let mut cmd = vec!["adduser", "-D", "-g", text(u, "fullname"), "-s", "/bin/sh", "-h", &home];
        if Path::new(&home).is_dir() {
            cmd.push("-H"); // kept from before a full reset: adopted
        } else if skel {
            cmd.extend(["-k", "/etc/skel"]);
        }
        cmd.push(name);
        run(&cmd, None)?;
    }
    run(&["chpasswd", "-c", "sha512"], Some(&format!("{name}:{}\n", text(u, "password"))))?;
    let groups = read("/etc/group");
    let there = |g: &str| groups.lines().any(|l| l.split(':').next() == Some(g));
    for g in GROUPS.into_iter().chain(admin.then_some("wheel")).filter(|g| there(g)) {
        may(&["addgroup", name, g]);
    }
    if !admin && there("wheel") {
        may(&["delgroup", name, "wheel"]);
    }
    if !Path::new(&home).is_dir() {
        // the account was kept, its home wiped
        if skel {
            may(&["cp", "-a", "/etc/skel", &home]);
        }
        std::fs::create_dir_all(&home).map_err(why(&home))?;
    }
    std::fs::set_permissions(&home, PermissionsExt::from_mode(0o750)).map_err(why(&home))?;
    may(&["chown", "-R", &format!("{name}:{name}"), &home]);
    save_record();
    Ok(())
}

/// ui-size with the display's line set (100: without it); every other line stays
fn ui_size(old: &str, key: &str, percent: i64) -> String {
    let other = |l: &&str| l.trim_start().starts_with('#') || l.split_once(' ').map_or("", |p| p.1).trim_matches([' ', '\t']) != key;
    let mut out: String = old.lines().filter(other).map(|l| format!("{l}\n")).collect();
    if percent != 100 {
        out += &format!("{percent} {key}\n");
    }
    out
}

fn profile(plan: &Value) -> Res {
    let (a, l) = (target(plan).ok_or("no account for the profile")?, layout(plan).ok_or("an unknown layout")?);
    let at = |f: &str| format!("{}/.config/{f}", a.home);
    if plan["voice"].is_string() {
        write(&at("glassine-shell/theme"), &format!("{}\n", text(plan, "voice")))?;
    }
    write(&at("glassine/kbd-layout"), &format!("{}\n", l.1))?;
    write(&at("glassine/osk-layers"), &format!("{}\n", l.2))?;
    if let Some(p) = plan["ui_size"]["percent"].as_i64() {
        let f = at("glassine/ui-size");
        write(&f, &ui_size(&read(&f), text(&plan["ui_size"], "key"), p))?;
    }
    marker(&at("glassine-shell/clock12"), plan["clock24"] == false)?;
    marker(&at("glassine/osk-no-auto"), plan["osk"] == false)?;
    may(&["chown", "-R", &format!("{0}:{0}", a.name), &format!("{}/.config", a.home)]);
    Ok(())
}

/// glassine wraps apk where the system has it
fn apk() -> String {
    let own = "/usr/sbin/glassine";
    let there = std::fs::metadata(own).is_ok_and(|m| m.permissions().mode() & 0o111 != 0);
    env("GLASSINE_SETUP_APK", if there { own } else { "apk" })
}

fn pack(p: &Pack) -> Res {
    let (apk, flatpak) = (apk(), env("GLASSINE_SETUP_FLATPAK", "flatpak"));
    let words = |first: &[&'static str], l: &[String]| first.iter().map(|w| w.to_string()).chain(l.iter().cloned()).collect::<Vec<_>>();
    let go = |cmd: &str, args: Vec<String>| run(&std::iter::once(cmd).chain(args.iter().map(String::as_str)).collect::<Vec<_>>(), None);
    if !p.apk.is_empty() {
        go(&apk, words(if apk.ends_with("/glassine") { &["apk", "--no-progress", "add"] } else { &["--no-progress", "add"] }, &p.apk))?;
    }
    if !p.flatpak.is_empty() {
        go(&flatpak, words(&["install", "--system", "-y", "--noninteractive", "flathub"], &p.flatpak))?;
    }
    Ok(())
}

/// the setup asks for software again when nothing chosen is installed: not because of this one
fn record_failed(id: &str) {
    let mut c = conf();
    let get = |k: &str| c.iter().find(|p| p.0 == k).map_or(String::new(), |p| p.1.clone());
    let (left, failed) = (get("packs"), get("packs-failed"));
    set(&mut c, "packs", &left.split_whitespace().filter(|p| *p != id).collect::<Vec<_>>().join(" "));
    set(&mut c, "packs-failed", format!("{failed} {id}").trim());
    let _ = save(&c);
}

/// /etc/subuid or /etc/subgid with a range for the account, None when it has one. Rootless containers
/// (the Containers pack's Podman) map their users into it. The range follows from the uid, so an
/// account that comes back after a full reset gets the one its containers' files belong to; when that
/// one is taken, the first free one after all others.
fn subids(old: &str, name: &str, uid: u32) -> Option<String> {
    const COUNT: u64 = 65536;
    let mut taken = Vec::new();
    for l in old.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
        let mut f = l.split(':');
        let (who, first, count) = (f.next()?, f.next().and_then(|n| n.parse::<u64>().ok()), f.next().and_then(|n| n.parse::<u64>().ok()));
        let (Some(first), Some(count)) = (first, count) else { continue };
        if who == name || who == uid.to_string() {
            return None;
        }
        taken.push((first, first.saturating_add(count)));
    }
    let own = 100_000 + u64::from(uid.saturating_sub(1000)) * COUNT;
    let free = taken.iter().all(|t| own + COUNT <= t.0 || t.1 <= own);
    let first = if free { own } else { taken.iter().map(|t| t.1).max().unwrap_or(own).max(100_000) };
    // uid_t is 32 bits, and its last value means "none"
    if first + COUNT > u64::from(u32::MAX) {
        return None;
    }
    let gap = if old.is_empty() || old.ends_with('\n') { "" } else { "\n" };
    Some(format!("{old}{gap}{name}:{first}:{COUNT}\n"))
}

fn cleanup(plan: &Value) -> Res {
    if let Some(a) = target(plan) {
        for f in ["/etc/subuid", "/etc/subgid"] {
            if let Some(t) = subids(&read(f), &a.name, a.uid) {
                write(f, &t)?;
            }
        }
    }
    if apk().ends_with("/glassine") && live() {
        may(&[&apk(), "lock"]);
    }
    write("/etc/glassine/setup-done", "")?;
    save_record();
    Ok(())
}

type Do<'a> = Box<dyn Fn() -> Res + 'a>;

fn apply(plan: &Value, dry: bool) -> bool {
    let known = packs();
    let mut steps: Vec<(String, String, Do)> = vec![("locale".into(), "Language, time zone and keyboard".into(), Box::new(|| system(plan)))];
    if user(plan).is_some() {
        steps.push(("account".into(), "Creating your account".into(), Box::new(|| account(plan))));
    }
    if plan["admin_password"].is_string() {
        steps.push(("admin".into(), "Setting the administrator password".into(), Box::new(|| run(&["chpasswd", "-c", "sha512"], Some(&format!("root:{}\n", text(plan, "admin_password")))))));
    }
    steps.push(("profile".into(), "Writing the look and screen settings".into(), Box::new(|| profile(plan))));
    for p in list(plan).into_iter().filter_map(|id| known.iter().find(|p| p.id == id)) {
        steps.push((format!("pack-{}", p.id), format!("Installing {}", p.name), Box::new(|| pack(p))));
    }
    steps.push(("cleanup".into(), "Cleaning up".into(), Box::new(|| cleanup(plan))));
    println!("steps {}", steps.len());
    let mut skipped = false;
    for (i, (id, label, f)) in steps.iter().enumerate() {
        println!("step {} {id} {label}", i + 1);
        let Err(e) = (if dry { Ok(()) } else { f() }) else {
            println!("ok {id}");
            continue;
        };
        println!("fail {id} {}", e.replace('\n', " ").chars().take(200).collect::<String>());
        let Some(p) = id.strip_prefix("pack-") else {
            println!("failed {id}");
            return false;
        };
        skipped = true;
        record_failed(p);
    }
    println!("{}", if skipped { "done-with-skips" } else { "done" });
    true
}

fn main() -> ExitCode {
    let mode = std::env::args().nth(1).unwrap_or_default();
    if !matches!(mode.as_str(), "" | "--check" | "--dry-run") {
        println!("usage: glassine-setup-apply [--check|--dry-run] < plan.json");
        return ExitCode::from(2);
    }
    // (the owner of what belongs to this process: root or not)
    if mode.is_empty() && !std::fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0) {
        println!("failed not-root");
        return ExitCode::from(1);
    }
    let mut t = String::new();
    let read = std::io::stdin().read_to_string(&mut t);
    let plan = serde_json::from_str::<Value>(&t).ok().filter(|p| read.is_ok() && p.is_object() && (p["user"].is_null() || p["user"].is_object()));
    let Some(plan) = plan else {
        println!("invalid plan not-json");
        return ExitCode::from(1);
    };
    let bad = check(&plan);
    bad.iter().for_each(|(field, why)| println!("invalid {field} {why}"));
    if !bad.is_empty() {
        return ExitCode::from(1);
    }
    if mode == "--check" {
        println!("ok check");
        return ExitCode::SUCCESS;
    }
    // glassine-powerd: the device does not go to sleep meanwhile
    let awake = env("GLASSINE_SETUP_NOSLEEP", "/run/glassine-no-sleep");
    if mode.is_empty() {
        let _ = write(&awake, "glassine-setup-apply\n");
    }
    let ok = apply(&plan, !mode.is_empty());
    if mode.is_empty() {
        let _ = remove(&awake);
    }
    ExitCode::from(u8::from(!ok))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_size() {
        assert_eq!(ui_size("# mine\n120 Other Monitor 7\n80 Panel A", "Panel A", 90), "# mine\n120 Other Monitor 7\n90 Panel A\n");
        assert_eq!(ui_size("80 Panel A\n", "Panel A", 100), "");
    }

    #[test]
    fn the_sub_ids() {
        assert_eq!(subids("", "anna", 1000).unwrap(), "anna:100000:65536\n");
        assert_eq!(subids("", "ben", 1001).unwrap(), "ben:165536:65536\n");
        // one she has stays, by name or by number
        assert_eq!(subids("anna:500000:1000\n", "anna", 1000), None);
        assert_eq!(subids("1000:500000:1000\n", "anna", 1000), None);
        // hers is taken, in part: after all others; the rest of the file stays, a last line without its end too
        assert_eq!(subids("# mine\nold:150000:65536", "anna", 1000).unwrap(), "# mine\nold:150000:65536\nanna:215536:65536\n");
        // no room below the last id
        assert_eq!(subids("old:100000:4294867295\n", "anna", 1000), None);
    }

    #[test]
    fn a_plan() {
        let p = |t: &str| check(&serde_json::from_str(t).unwrap()).into_iter().map(|b| b.0).collect::<Vec<_>>();
        assert_eq!(p(r#"{"user":{"name":"1a","fullname":"a:b","password":"Password"},"admin_password":"a:bcdefgh","hostname":"-a","zone":"../x","layout":"x","language":"x","voice":3,"ui_size":{"key":"a","percent":85},"packs":["nothing"]}"#),
            ["user.name", "user.fullname", "user.password", "admin_password", "hostname", "zone", "layout", "language", "voice", "ui_size", "packs"]);
        let zone = |z: &str| p(&format!(r#"{{"zone":"{z}"}}"#)).contains(&"zone");
        assert_eq!(["", "zone1970.tab", "/etc/passwd", "../UTC"].map(zone), [true; 4]);
        if Path::new("/usr/share/zoneinfo/UTC").is_file() {
            assert!(!zone("UTC"));
        }
    }
}
