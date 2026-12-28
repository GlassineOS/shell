// SPDX-License-Identifier: GPL-2.0-or-later
//! What Settings reads and changes: the device, or the design's sample data (`--demo`). Each topic
//! has its values and its changes in a file of its own. What takes time runs in a thread and posts
//! what it found, to be put in place on the program's own thread.
use crate::sys::{run, run_with, spawn, AUTH_REFUSED, ROOT};
use crate::ui::Ui;
use glassine_text::tr;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// something to do with the program's state, from a thread
type News = Box<dyn FnOnce(&mut Ui) + Send>;

/// a thread's way back
#[derive(Clone)]
pub struct Post { tx: Sender<Option<News>>, wake: Arc<dyn Fn() + Send + Sync> }

impl Post {
    pub fn send(&self, f: impl FnOnce(&mut Ui) + Send + 'static) { self.put(Some(Box::new(f))) }
    pub fn error(&self, title: impl Into<String>, text: impl Into<String>) {
        let (t, x) = (title.into(), text.into());
        self.send(move |ui| ui.error(t, x));
    }
    /// the last news of a job begun with [`Backend::later`]
    pub fn end(&self, f: impl FnOnce(&mut Ui) + Send + 'static) {
        self.send(f);
        self.put(None);
    }
    fn put(&self, n: Option<News>) {
        let _ = self.tx.send(n);
        (self.wake)();
    }
}

pub struct Backend {
    pub demo: bool,
    pub wifi: crate::wifi::Wifi,
    pub sound: crate::sound::Sound,
    pub bt: crate::bt::Bt,
    pub light: crate::light::Light,
    pub power: crate::power::Power,
    pub clock: crate::clock::Clock,
    pub language: crate::language::Language,
    pub display: crate::display::Display,
    pub pen: crate::pen::Pen,
    pub eink: crate::eink::Eink,
    pub apps: crate::apps::Apps,
    pub packages: crate::packages::Packages,
    pub typing: crate::typing::Typing,
    pub gestures: crate::gestures::Gestures,
    pub system: crate::system::System,
    pub dev: crate::developer::Developer,
    post: Post,
    rx: Receiver<Option<News>>,
    running: usize,
}

impl Backend {
    pub fn new(demo: bool) -> Backend {
        let (tx, rx) = channel();
        let mut b = Backend {
            demo, wifi: Default::default(), sound: Default::default(), bt: Default::default(), light: Default::default(), power: Default::default(),
            clock: Default::default(), language: Default::default(), display: Default::default(), pen: Default::default(), eink: Default::default(), apps: Default::default(), packages: crate::packages::Packages::new(),
            typing: Default::default(), gestures: Default::default(), system: Default::default(), dev: Default::default(), post: Post { tx, wake: Arc::new(|| {}) }, rx, running: 0,
        };
        if demo {
            crate::device::sample();
            (b.wifi, b.sound, b.light) = (crate::wifi::Wifi::sample(), crate::sound::Sound::sample(), crate::light::Light::sample());
            (b.power, b.clock) = (crate::power::Power::sample(), crate::clock::Clock::sample());
            (b.eink, b.apps, b.packages) = (crate::eink::Eink::sample(), crate::apps::Apps::sample(), crate::packages::Packages::sample());
            (b.typing, b.system) = (crate::typing::Typing::sample(), crate::system::System::sample());
            b.display = crate::display::Display::sample();
            b.language.code = if glassine_text::german() { "de" } else { "en-GB" }.into();
            b.bt = crate::bt::Bt::sample();
            b.dev = crate::developer::Developer::sample();
        } else {
            b.read_local();
        }
        b
    }

    /// called from a thread when news wait
    /// to send to the window from elsewhere
    pub fn post(&self) -> Post { self.post.clone() }
    pub fn on_news(&mut self, f: impl Fn() + Send + Sync + 'static) { self.post.wake = Arc::new(f) }

    /// runs the job in a thread
    pub fn bg(&mut self, job: impl FnOnce(&Post) + Send + 'static) {
        self.running += 1;
        let post = self.post.clone();
        std::thread::spawn(move || {
            job(&post);
            post.put(None);
        });
    }

    /// begins a job whose answer comes by itself, with [`Post::end`]
    pub fn later(&mut self, begin: impl FnOnce(Post)) {
        self.running += 1;
        begin(self.post.clone());
    }

    /// the news that have arrived; `wait`: all of them, until every thread is done
    pub fn news(&mut self, wait: bool) -> Option<News> {
        loop {
            let n = if wait && self.running > 0 { self.rx.recv().ok()? } else { self.rx.try_recv().ok()? };
            match n {
                Some(n) => return Some(n),
                None => self.running -= 1,
            }
        }
    }

    /// the files the pages show: cheap, read whenever a page opens
    fn read_local(&mut self) {
        self.light.read();
        self.power.read();
        self.clock.read();
        self.language.read();
        self.eink.read();
        self.pen = crate::pen::Pen::of(|k| crate::eink::CONF.get(k));
        self.read_display();
        self.typing.read();
        self.gestures.read();
        self.system.read();
    }

    /// a page opens or its Refresh is tapped: read again what it shows
    pub fn refresh(&mut self, page: &str) {
        if self.demo {
            return;
        }
        self.read_local();
        match page.split('-').next() {
            Some("wifi") => self.scan_wifi(page == "wifi"),
            Some("bt") => {
                self.read_bt();
                if page == "bt-add" {
                    self.discover();
                }
            }
            Some("sound") => {
                self.read_bt();
                self.read_sound();
            }
            Some("apps" | "app" | "render" | "eink" | "origins") => self.apps.read(),
            Some("packages" | "pkg" | "language") => self.ensure_packages(),
            Some("appearance" | "pen" | "screen") => self.read_screens(),
            Some("keyboard" | "kb") => {
                self.ensure_packages();
                self.read_words();
            }
            Some("storage") => {
                self.read_updates();
                self.measure();
            }
            Some("about") => {
                self.read_updates();
                self.read_about();
                self.read_dev();
            }
            Some("developer") => self.read_dev(),
            _ => {}
        }
    }

    /// one full refresh of the panel, once the redrawn page is on it
    pub fn refresh_screen(&self) {
        if !self.demo {
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(250));
                run(&["glassine-refresh"], 20);
            });
        }
    }

    /// a change only the root helper may make
    pub fn root(&mut self, args: &[&str]) { self.root_then(args, &[]) }

    /// and then a command that shows it
    pub fn root_then(&mut self, args: &[&str], then: &'static [&'static str]) {
        if self.demo {
            return;
        }
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        self.bg(move |post| {
            let mut cmd = vec!["doas", ROOT];
            cmd.extend(args.iter().map(String::as_str));
            let (rc, _, err) = run(&cmd, 60);
            if rc == AUTH_REFUSED {
                post.send(move |ui| ui.ask_admin(tr!("To change this setting"), move |ui| {
                    let args: Vec<&str> = args.iter().map(String::as_str).collect();
                    ui.be.root_then(&args, then);
                }));
            } else if rc != 0 {
                post.error(tr!("Could not change the setting"), if err.is_empty() { tr!("{program} failed", program = "glassine-settings-root") } else { err });
            } else if !then.is_empty() {
                run(then, 20);
            }
            post.send(|ui| ui.be.read_local());
        });
    }

    /// an administrator's password: is it right? None: it couldn't be checked
    pub fn admin_auth(&mut self, pw: String, then: impl FnOnce(&mut Ui, Option<bool>) + Send + 'static) {
        let demo = self.demo;
        self.bg(move |post| {
            let good = if demo { Some(pw == "glassine") } else {
                match run_with(&["doas", ROOT, "auth"], 30, Some(&pw)).0 { 0 => Some(true), 1 => Some(false), _ => None }
            };
            post.send(move |ui| then(ui, good));
        });
    }

    /// asks the system's keyboard for a drawn text field
    pub fn osk(&self, on: bool) {
        if !self.demo && !(on && crate::sys::exists(crate::sys::home() + "/.config/glassine/osk-no-auto")) {
            spawn(&["/usr/bin/glassine-osk", "field", if on { "show" } else { "hide" }]);
        }
    }
}
