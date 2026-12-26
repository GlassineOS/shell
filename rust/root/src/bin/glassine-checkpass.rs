// SPDX-License-Identifier: GPL-2.0-or-later
//! glassine-checkpass: is the password on stdin an administrator's? Those are the members of group
//! wheel, also by their primary group, and root while root has a password.
//! Exit 0 yes, 1 no, 2 can't tell (a file can't be read). Root only: it reads /etc/shadow.
use std::ffi::{c_char, CStr, CString};
use std::io::Read;
use std::process::ExitCode;

extern "C" {
    fn crypt(key: *const c_char, salt: *const c_char) -> *mut c_char;
}

fn admins(group: &str, passwd: &str) -> Vec<String> {
    let mut names = vec!["root".to_string()];
    for g in group.lines().map(|l| l.split(':').collect::<Vec<_>>()).filter(|g| g.len() >= 4 && g[0] == "wheel") {
        names.extend(g[3].split(',').filter(|n| !n.is_empty()).map(String::from));
        names.extend(passwd.lines().map(|l| l.split(':').collect::<Vec<_>>()).filter(|p| p.len() >= 4 && p[3] == g[2]).map(|p| p[0].to_string()));
    }
    names
}

/// their password hashes; "!...", "*" and "" are locked accounts or no password
fn hashes(shadow: &str, names: &[String]) -> Vec<String> {
    let of = |l: &str| {
        let mut f = l.split(':');
        let (name, hash) = (f.next()?, f.next()?);
        (hash.starts_with('$') && names.iter().any(|n| n == name)).then(|| hash.to_string())
    };
    shadow.lines().filter_map(of).collect()
}

/// takes as long wherever they differ
fn same(a: &[u8], b: &[u8]) -> bool { a.len() == b.len() && a.iter().zip(b).fold(0, |d, (a, b)| std::hint::black_box(d | (a ^ b))) == 0 }

fn matches(pw: &CStr, hash: &str) -> bool {
    let Ok(h) = CString::new(hash) else { return false };
    // SAFETY: two C strings that outlive the call; what it returns is libc's until the next call
    let c = unsafe {
        let c = crypt(pw.as_ptr(), h.as_ptr());
        if c.is_null() { return false } else { CStr::from_ptr(c) }
    };
    same(c.to_bytes(), h.as_bytes())
}

fn main() -> ExitCode {
    let mut pw = Vec::new();
    if std::io::stdin().take(4097).read_to_end(&mut pw).is_err() {
        return ExitCode::from(1);
    }
    while pw.last() == Some(&b'\n') {
        pw.pop();
    }
    let Some(pw) = CString::new(pw).ok().filter(|p| (1..=4096).contains(&p.as_bytes().len())) else { return ExitCode::from(1) };
    let read = |p: &str| std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(|e| eprintln!("glassine-checkpass: {p}: {e}"));
    let (Ok(group), Ok(passwd), Ok(shadow)) = (read("/etc/group"), read("/etc/passwd"), read("/etc/shadow")) else { return ExitCode::from(2) };
    // all of them, so that the time says nothing about which one it was
    let n = hashes(&shadow, &admins(&group, &passwd)).iter().filter(|h| matches(&pw, h)).count();
    ExitCode::from(u8::from(n == 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_asked() {
        let a = admins("root:x:0:\nwheel:x:10:anna,ben\nvideo:x:27:kid\n", "root:x:0:0::/:\ncara:x:1003:10::/:\nkid:x:1002:1002::/:\n");
        assert_eq!(a, ["root", "anna", "ben", "cara"]);
        assert_eq!(hashes("root::1::\nanna:$6$x:1\nben:!$6$y:1\nkid:$6$z:1\ncara:*:1\n", &a), ["$6$x"]);
        assert!(same(b"ab", b"ab") && !same(b"ab", b"ac") && !same(b"ab", b"abc"));
    }
}
