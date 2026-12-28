// SPDX-License-Identifier: GPL-2.0-or-later
//! Developer access (specs/030-developer-access): what glassine-devmode (GlassineOS/boot) says, and its
//! switches. Nothing of it is kept here.
use crate::backend::{Backend, Post};
use crate::sys::{run, spawn, AUTH_REFUSED, ROOT};
use glassine_text::tr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

/// the wait for a computer that is on; another number ends the one before
static WAIT: AtomicUsize = AtomicUsize::new(0);
/// is one on?
static ON: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Computer { pub finger: String, pub name: String }

/// where Wi-Fi access stands in the network it is on
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Here { #[default] Offline, Open, Other, Ok }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Developer {
    /// this system has it
    pub here: bool,
    /// None: not on this board
    pub usb: Option<bool>,
    pub usb_addr: String,
    pub wifi: bool,
    pub keep: bool,
    pub place: Here,
    pub network: String,
    pub wifi_addr: String,
    /// this device's own fingerprint
    pub device: String,
    pub computers: Vec<Computer>,
    /// computers that try to connect (name: their address)
    pub offers: Vec<Computer>,
    pub waiting: bool,
    pub busy: bool,
}

impl Developer {
    /// what `glassine-devmode state` printed
    fn parse(text: &str) -> Developer {
        let mut d = Developer { here: true, ..Default::default() };
        for l in text.lines() {
            // FINGERPRINT TYPE NAME
            let who = |s: &str| { let mut p = s.splitn(3, ' '); Computer { finger: p.next().unwrap_or("").into(), name: p.nth(1).unwrap_or("").into() } };
            if let Some(c) = l.strip_prefix("computer ") {
                d.computers.push(who(c));
            } else if let Some(c) = l.strip_prefix("offer ") {
                d.offers.push(who(c));
            } else if let Some((k, v)) = l.split_once('=') {
                match k {
                    "usb" => d.usb = (v != "none").then_some(v == "on"),
                    "usb_addr" => d.usb_addr = v.into(),
                    "wifi" => d.wifi = v == "on",
                    "keep" => d.keep = v == "1",
                    "here" => d.place = match v { "ok" => Here::Ok, "other" => Here::Other, "open" => Here::Open, _ => Here::Offline },
                    "network" => d.network = v.into(),
                    "wifi_addr" => d.wifi_addr = v.into(),
                    "device" => d.device = v.into(),
                    "pairing" => d.waiting = true,
                    _ => {}
                }
            }
        }
        d
    }

    pub fn sample() -> Developer {
        let text = "usb=on\nusb_addr=172.16.42.1\nwifi=on\nkeep=0\nhere=ok\nnetwork=Fernweh\nwifi_addr=192.168.178.42\n\
            device=SHA256:3nS1mQv0c7m1rZk8yB5uJ0dWf2xT9hLqPzRg6aEoYtU\ncomputer SHA256:dgvpqzwmpL4Jkwc8R0OEq/xJiBIoAggsU5HVWKBIJlQ ED25519 192.168.178.20 2026-12-28\n\
            offer SHA256:Kq7TzB2nW8vXc4LrE1sYj6UoPf0GmHd9iAa5Nb3Ce+Q ssh-ed25519 192.168.178.31";
        let mut d = Developer::parse(text);
        match std::env::var("GLASSINE_DEMO_DEVELOPER").as_deref() {
            Ok("off") => (d.usb, d.wifi, d.wifi_addr, d.usb_addr, d.computers, d.offers) = (Some(false), false, String::new(), String::new(), vec![], vec![]),
            Ok("other") => (d.place, d.usb, d.wifi_addr, d.offers) = (Here::Other, None, String::new(), vec![]),
            Ok("open") => (d.place, d.keep, d.wifi_addr, d.offers) = (Here::Open, true, String::new(), vec![]),
            Ok("none") => d.here = false,
            _ => {}
        }
        d
    }

    pub fn on(&self) -> bool { self.usb == Some(true) || self.wifi }
    /// how to connect: Wi-Fi first, no cable needed
    pub fn addr(&self) -> &str { if self.wifi_addr.is_empty() { &self.usb_addr } else { &self.wifi_addr } }
}

fn read() -> Developer {
    let (rc, text, _) = run(&["doas", ROOT, "devmode", "state"], 20);
    if rc == 0 { Developer::parse(&text) } else { Developer::default() }
}

fn post_state(post: &Post) {
    let d = read();
    post.send(move |ui| ui.be.dev = d);
}

impl Backend {
    pub fn read_dev(&mut self) {
        if !self.demo {
            self.bg(post_state);
        }
    }

    /// one of the tool's commands, with the password where it is asked for
    pub fn dev_do(&mut self, args: &str) {
        if self.demo {
            return self.dev_sample(args);
        }
        self.dev.busy = true;
        let args = args.to_string();
        self.bg(move |post| {
            let cmd: Vec<&str> = ["doas", ROOT, "devmode"].into_iter().chain(args.split(' ')).collect();
            let (rc, _, err) = run(&cmd, 60);
            if rc == AUTH_REFUSED {
                post.send(move |ui| ui.ask_admin(tr!("To change developer access"), move |ui| ui.be.dev_do(&args)));
            } else if rc != 0 {
                post.error(tr!("Could not change developer access"), err.lines().last().unwrap_or("").trim_start_matches("glassine-devmode: ").to_string());
            } else {
                spawn(&["glassine-shell", "devmode"]);
            }
            post_state(post);
        });
    }

    /// waits for computers, and shows them as they come, until the page is left
    pub fn dev_wait(&mut self) {
        if self.demo {
            self.dev.waiting = true;
            return;
        }
        let me = WAIT.fetch_add(1, Ordering::SeqCst) + 1;
        ON.store(true, Ordering::SeqCst);
        let post = self.post();
        std::thread::spawn(move || {
            let mut last = None;
            let mut n = 0;
            while WAIT.load(Ordering::SeqCst) == me {
                // (the tool waits two minutes: said again before they are over)
                if n % 60 == 0 {
                    let (rc, _, err) = run(&["doas", ROOT, "devmode", "pair"], 20);
                    if WAIT.load(Ordering::SeqCst) != me {
                        // (left meanwhile: its "off" may have come before this)
                        if !ON.load(Ordering::SeqCst) {
                            run(&["doas", ROOT, "devmode", "pair", "off"], 20);
                        }
                        return;
                    }
                    if rc == AUTH_REFUSED {
                        return post.send(|ui| if ui.page == "developer-add" { ui.ask_admin(tr!("To add a computer"), |ui| ui.go("developer-add")) });
                    } else if rc != 0 {
                        return post.error(tr!("Could not wait for a computer"), err);
                    }
                }
                n += 1;
                let d = read();
                if last.as_ref() != Some(&d) {
                    last = Some(d.clone());
                    post.send(move |ui| ui.be.dev = d);
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
    }

    pub fn dev_wait_over(&mut self) {
        if self.demo {
            self.dev.waiting = false;
        } else if ON.swap(false, Ordering::SeqCst) {
            WAIT.fetch_add(1, Ordering::SeqCst);
            spawn(&["doas", ROOT, "devmode", "pair", "off"]);
        }
    }

    fn dev_sample(&mut self, args: &str) {
        let d = &mut self.dev;
        let take = |l: &mut Vec<Computer>, f: &str| l.iter().position(|c| c.finger == f).map(|i| l.remove(i));
        match args.split_once(' ').unwrap_or((args, "")) {
            ("usb", v) => (d.usb, d.usb_addr) = (Some(v == "on"), if v == "on" { "172.16.42.1".into() } else { String::new() }),
            ("wifi", "keep on") => d.keep = true,
            ("wifi", "keep off") => d.keep = false,
            ("wifi", "off") => (d.wifi, d.keep, d.wifi_addr) = (false, false, String::new()),
            ("wifi", _) => (d.wifi, d.place, d.wifi_addr) = (true, Here::Ok, "192.168.178.42".into()),
            ("allow", f) => if let Some(c) = take(&mut d.offers, f) { d.computers.push(c) },
            ("deny", f) => drop(take(&mut d.offers, f)),
            ("remove", f) => drop(take(&mut d.computers, f)),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finger::Finger;

    #[test]
    fn what_the_tool_says() {
        let d = Developer::parse("usb=none\nwifi=on\nkeep=1\nhere=other\nnetwork=A = b\ncomputer SHA256:a ED25519 my own pc\nnew=thing\n");
        assert_eq!((d.usb, d.wifi, d.keep, d.place, d.network.as_str(), d.on(), d.addr()), (None, true, true, Here::Other, "A = b", true, ""));
        assert_eq!(d.computers, [Computer { finger: "SHA256:a".into(), name: "my own pc".into() }]);
    }

    #[test]
    fn a_computer_is_added_and_removed() {
        let mut f = Finger::at("about");
        f.does("Developer access");
        assert_eq!(f.ui.page, "developer");
        assert!(f.sees("ssh root@172.16.42.1") && f.sees("ssh root@192.168.178.42"));
        f.does("Add a computer");
        assert!(f.ui.be.dev.waiting && f.sees("SHA256:Kq7T") && f.sees("192.168.178.31"));
        f.does("Allow");
        assert!(!f.sees("SHA256:Kq7T") && f.ui.be.dev.computers.len() == 2);
        f.ui.escape();
        assert!(!f.ui.be.dev.waiting && f.ui.page == "developer");
        f.does("Remove");
        assert_eq!((f.ui.be.dev.computers.len(), f.ui.sheet.is_some()), (2, true));
        f.does("Remove");
        assert_eq!(f.ui.be.dev.computers.len(), 1);
    }

    #[test]
    fn the_switches() {
        let mut f = Finger::at("developer");
        f.does("Stay on after a restart");
        assert!(f.ui.be.dev.keep);
        f.does("Over Wi-Fi").does("Over USB");
        assert!(!f.ui.be.dev.on() && !f.offers("Add a computer") && !f.sees("Stay on"));
        f.does("Over Wi-Fi");
        assert!(f.ui.be.dev.wifi && !f.ui.be.dev.keep);
        f.ui.be.dev.place = Here::Other;
        f.ui.be.dev.wifi_addr.clear();
        f.does("Allow here");
        assert_eq!(f.ui.be.dev.place, Here::Ok);
        f.ui.be.dev.usb = None;
        assert!(!f.sees("Over USB"));
        f.ui.be.dev.here = false;
        f.ui.go("about");
        assert!(!f.sees("Developer access"));
    }
}
