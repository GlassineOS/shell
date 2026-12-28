// SPDX-License-Identifier: GPL-2.0-or-later
//! The first-run setup: a second name of the program, `glassine-setup`. It asks for what is missing
//! (needs.rs) and writes nothing until Install, except the Wi-Fi it joins.
//!
//!   glassine-setup             the setup, on the whole screen
//!   glassine-setup --needs     what is still missing, one per line; nothing: nothing is
//!   glassine-setup --prefill   what it would open with: language=, layout=, steps=
//!   --demo                     sample data; nothing is read or written
//!   --render OUT.png --step S  one step as a picture: --theme --size WxH | --px WxH --factor --density
//!                              --ui-size --text --layout --packs A,B --joined SSID --big --scroll N
pub mod data;
mod draw;
mod needs;
mod steps;
mod system;
mod theme;

use crate::blocks::Rect;
use crate::display::{Display, Monitor};
use crate::Args;
use cairo::{Format, ImageSurface};
use data::{Pack, Place};
use glassine_text::{m, tr};
use glassine_window::{Compose, Field, Frame, Key, Output, Purpose, Waker};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Instant;

pub type Act = Rc<dyn Fn(&mut Setup)>;
fn act(f: impl Fn(&mut Setup) + 'static) -> Act { Rc::new(f) }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step { Welcome, Look, Location, Keyboard, Network, Account, Software, Review, Installing, Done }

/// every step in order, its name and its id
const STEPS: [(Step, &str, &str); 10] = [
    (Step::Welcome, m!("Welcome"), "welcome"), (Step::Look, m!("Look"), "look"), (Step::Location, m!("Location"), "location"), (Step::Keyboard, m!("Keyboard"), "keyboard"),
    (Step::Network, m!("Network"), "network"), (Step::Account, m!("Account"), "account"), (Step::Software, m!("Software"), "software"), (Step::Review, m!("Review"), "review"),
    (Step::Installing, m!("Installing"), "installing"), (Step::Done, m!("Done"), "done"),
];

impl Step {
    fn row(self) -> &'static (Step, &'static str, &'static str) { STEPS.iter().find(|s| s.0 == self).unwrap_or(&STEPS[0]) }
    fn name(self) -> &'static str { glassine_text::tr(self.row().1) }
    /// the name as it stands inside a heading
    fn lower(self) -> &'static str {
        match self {
            Step::Welcome => tr!("welcome"), Step::Look => tr!("look"), Step::Location => tr!("location"), Step::Keyboard => tr!("keyboard"), Step::Network => tr!("network"),
            Step::Account => tr!("account"), Step::Software => tr!("software"), Step::Review => tr!("review"), Step::Installing => tr!("installing"), Step::Done => tr!("done"),
        }
    }
    fn id(self) -> &'static str { self.row().2 }
    fn from(id: &str) -> Option<Step> { STEPS.iter().find(|s| s.2 == id).map(|s| s.0) }
}

/// the steps for what is missing: Welcome first, Review last
fn steps_for(needs: &[&str]) -> Vec<Step> {
    let want = |s: Step| needs.contains(&match s {
        Step::Look => "look",
        Step::Location | Step::Keyboard => "system",
        Step::Network => "network",
        Step::Account => "account",
        Step::Software => "software",
        _ => return matches!(s, Step::Welcome | Step::Review),
    });
    STEPS.iter().map(|s| s.0).filter(|s| want(*s)).collect()
}

/// a field that is typed in
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fld { Query, Tried, Wpw, Name, User, Host, Pw, Pw2, Apw }

#[derive(Clone, Debug, PartialEq)]
pub struct Net { pub ssid: String, /** 1 to 4 */ pub bars: usize, pub line: String, pub icon: &'static str }

/// the choices
pub struct State {
    pub step: Step,
    pub voice: String,
    pub lang: String,
    pub big: bool,
    pub query: String,
    pub city: usize,
    pub ntp: bool,
    pub h24: bool,
    pub layout: String,
    pub osk: bool,
    pub tried: String,
    /// the network that is open, and the one the device is on
    pub net: String,
    pub joined: Option<String>,
    pub wpw: String,
    pub net_err: String,
    pub show_pw: bool,
    pub name: String,
    pub user: String,
    pub host: String,
    pub pw: String,
    pub pw2: String,
    pub admin: bool,
    pub auto: bool,
    /// root's; the image's is "glassine"
    pub apw: String,
    pub chosen: Vec<String>,
    pub focus: Option<Fld>,
    pub kfocus: Option<usize>,
    /// how far the step is moved up, design px
    pub scroll: f64,
    /// the system's own accounts
    pub taken: Vec<String>,
    /// Continue was tapped while the account was not complete: what is missing is said at its field
    pub asked: bool,
}

const COMMON: [&str; 9] = ["password", "12345678", "123456789", "qwertyui", "iloveyou", "sunshine", "princess", "password1", "glassine"];

/// a, then more of a: at most n characters, the first from `first`, the others from there or `rest`
fn word(s: &str, n: usize, first: fn(char) -> bool, rest: &str) -> bool {
    let mut c = s.chars();
    s.len() <= n && c.next().is_some_and(first) && c.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || rest.contains(c))
}

impl State {
    fn sample() -> State {
        let s = String::from;
        State {
            step: Step::Welcome, voice: s("white"), lang: s("en-GB"), big: false, query: s("Dres"), city: 0, ntp: true, h24: true, layout: s("de"), osk: true, tried: s(""),
            net: s("Fernweh"), joined: None, wpw: s("correct-horse-7"), net_err: s(""), show_pw: false, name: s("Anna Krause"), user: s("anna"), host: s("anna-note"),
            pw: s("Sternenstaub!2026"), pw2: s("Sternenstaub!2026"), admin: true, auto: false, apw: s("glassine"), chosen: ["reading", "notes", "containers"].map(s).into(),
            focus: None, kfocus: None, scroll: 0.0, taken: vec![s("root")], asked: false,
        }
    }

    pub fn pw_rules(&self) -> [(bool, &'static str); 3] {
        [(self.pw.chars().count() >= 8, m!("At least 8 characters")), (!self.pw.is_empty() && self.pw == self.pw2, m!("Both entries match")),
         (!COMMON.contains(&self.pw.to_lowercase().as_str()), m!("Not on the list of common passwords"))]
    }

    /// the first field of the account that glassine-setup-apply would refuse, and why
    pub fn account_wrong(&self) -> Option<(Fld, &'static str)> {
        let rules = self.pw_rules();
        [(Fld::Name, self.name.trim().is_empty(), m!("Type your name.")), (Fld::Name, self.name.contains(':'), m!("A name can’t have a colon.")),
         (Fld::User, !word(&self.user, 32, |c| c.is_ascii_lowercase() || c == '_', "_-"), m!("Small letters, digits, - and _ only, and a letter first.")),
         (Fld::User, self.taken.contains(&self.user), m!("The system uses this name. Choose another one.")),
         (Fld::Host, !word(&self.host, 63, |c| c.is_ascii_lowercase() || c.is_ascii_digit(), "-") || self.host.ends_with('-'), m!("Small letters, digits and - only.")),
         (Fld::Pw, !rules[0].0, rules[0].1), (Fld::Pw, !rules[2].0, m!("Too common. Choose another password.")), (Fld::Pw2, !rules[1].0, m!("The two passwords are not the same.")),
         (Fld::Apw, self.apw.chars().count() < 8 || self.apw.contains(':'), m!("At least 8 characters, without a colon."))]
            .into_iter().find(|r| r.1).map(|r| (r.0, r.2))
    }

    pub fn text(&mut self, f: Fld) -> &mut String {
        match f {
            Fld::Query => &mut self.query,
            Fld::Tried => &mut self.tried,
            Fld::Wpw => &mut self.wpw,
            Fld::Name => &mut self.name,
            Fld::User => &mut self.user,
            Fld::Host => &mut self.host,
            Fld::Pw => &mut self.pw,
            Fld::Pw2 => &mut self.pw2,
            Fld::Apw => &mut self.apw,
        }
    }
}

type News = Box<dyn FnOnce(&mut Setup) + Send>;

pub struct Setup {
    pub demo: bool,
    pub s: State,
    /// those that are asked
    pub steps: Vec<Step>,
    pub packs: Vec<Pack>,
    pub places: Vec<Place>,
    pub nets: Vec<Net>,
    /// the setup is on its first screen
    pub display: Display,
    /// the zone the device has
    zone: String,
    zones: Vec<String>,
    scanned: Option<Instant>,
    apply: system::Apply,
    /// what an input method is composing
    preedit: String,
    ended: bool,
    tx: Sender<News>,
    rx: Receiver<News>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Setup {
    pub fn new(demo: bool) -> Setup {
        let (tx, rx) = channel();
        let mut a = Setup {
            demo, s: State::sample(), steps: Vec::new(), packs: data::sample_packs(), places: data::sample_places(), nets: Vec::new(), display: Display::default(), zone: "UTC".into(), zones: Vec::new(),
            scanned: None, apply: Default::default(), preedit: String::new(), ended: false, tx, rx, wake: Arc::new(|| {}),
        };
        a.steps = steps_for(&if demo { needs::sample() } else { needs::from_session().unwrap_or_else(needs::needs) });
        if demo {
            (a.nets, a.display) = (data::sample_nets(), Display::sample());
        } else {
            a.read_device();
            glassine_text::set(&a.s.lang);
            a.read_sizes();
        }
        a
    }

    /// runs in a thread; what it posts is done on the program's own
    fn bg(&self, f: impl FnOnce(&dyn Fn(News)) + Send + 'static) {
        let (tx, wake) = (self.tx.clone(), self.wake.clone());
        std::thread::spawn(move || f(&move |n| {
            let _ = tx.send(n);
            wake();
        }));
    }

    fn at(&self) -> Option<usize> { self.steps.iter().position(|s| *s == self.s.step) }
    /// the step d further on
    fn beside(&self, d: isize) -> Option<Step> { self.steps.get(self.at()?.checked_add_signed(d)?).copied() }
    pub fn chosen(&self) -> impl Iterator<Item = &Pack> { self.packs.iter().filter(|p| self.s.chosen.contains(&p.id)) }
    pub fn place(&self) -> Option<&Place> { self.places.get(self.s.city) }

    pub fn go(&mut self, step: Step) {
        if self.s.focus.is_some() {
            self.show_osk(false);
        }
        let s = &mut self.s;
        (s.step, s.focus, s.kfocus, s.scroll, s.asked) = (step, None, None, 0.0, false);
        self.preedit.clear();
        match step {
            Step::Installing => self.install(),
            Step::Network => self.scan(),
            _ => {}
        }
        self.refresh();
    }

    pub fn focus(&mut self, f: Fld) {
        if self.s.focus != Some(f) {
            self.show_osk(true);
            self.preedit.clear();
        }
        self.s.focus = Some(f);
    }

    /// the field the keys go to: the one tapped last, else the one the step shows as chosen
    pub fn focused(&self) -> Option<Fld> {
        self.s.focus.or(match self.s.step {
            Step::Location => Some(Fld::Query),
            Step::Keyboard => Some(Fld::Tried),
            Step::Network if !self.s.net.is_empty() => Some(Fld::Wpw),
            Step::Account => Some(if self.s.name.is_empty() { Fld::Name } else { Fld::Pw2 }),
            _ => None,
        })
    }

    pub fn toggle_pack(&mut self, id: &str) {
        let c = &mut self.s.chosen;
        match c.iter().position(|p| p == id) { Some(i) => drop(c.remove(i)), None => c.push(id.into()) }
    }

    fn edit(&mut self, f: impl FnOnce(&mut String)) -> bool {
        let Some(at) = self.focused() else { return false };
        // (the first letter settles which field it is)
        self.s.focus = Some(at);
        f(self.s.text(at));
        // (the on-screen keyboard begins with a capital)
        if matches!(at, Fld::User | Fld::Host) {
            self.s.text(at).make_ascii_lowercase();
        }
        if at == Fld::Query {
            self.s.city = 0;
            self.find_places();
        }
        true
    }
}

/// draws the setup for a display of `factor` device px per design px
fn picture(a: &mut Setup, to: &ImageSurface, factor: f64, mm: f64) -> Option<draw::Drawn> {
    let (cr, n) = crate::context(to, factor)?;
    Some(draw::draw(a, &cr, (to.width() as f64 / factor, to.height() as f64 / factor), n, mm))
}

struct Window { a: Setup, d: draw::Drawn, pressed: Option<Rect>, /** a press that may move the step: its y, the scroll then, does it? */ drag: Option<(f64, f64, bool)>, z: f64, /** the field in use and the height it was brought into view for */ seen: Option<(Fld, i32)> }

impl Window {
    fn hit(&self, x: f64, y: f64) -> Option<&(Rect, Act)> {
        self.d.hits.iter().rev().find(|(r, _)| r.0 <= x && x < r.0 + r.2 && r.1 <= y && y < r.1 + r.3)
    }

    fn scroll(&mut self, to: f64) -> bool {
        let to = to.round().clamp(0.0, self.d.max_scroll);
        std::mem::replace(&mut self.a.s.scroll, to) != to
    }

    /// moves the step so that the field in use is seen, with its label and the line under it
    fn show_field(&mut self) -> bool {
        let Some((_, y, h)) = self.a.s.focus.and_then(|f| self.d.fields.iter().find(|p| p.0 == f)).copied() else { return false };
        let (top, end) = self.d.view;
        let off = self.a.s.scroll;
        self.scroll(if y - 34.0 - off < top { y - 34.0 - top } else if y + h + 30.0 - off > end { y + h + 30.0 - end } else { off })
    }
}

impl glassine_window::App for Window {
    fn draw(&mut self, to: &ImageSurface, f: &Frame) {
        let o = f.output.as_ref().and_then(|k| glassine_ui::output_scale_find(None, k));
        let whole = |v: f64| (v + 0.5).floor().max(1.0);
        let factor = o.as_ref().map(|o| o.factor).filter(|v| whole(*v) == whole(f.scale)).unwrap_or(f.scale);
        let density = o.map(|o| o.density).or(self.a.display.screens.first().map(|s| s.density)).unwrap_or(0.0);
        self.z = factor / f.scale;
        if let Some(d) = picture(&mut self.a, to, factor, glassine_ui::mm_per_px(factor, density)) {
            self.d = d;
        }
        // a field that was tapped stays in view when the on-screen keyboard takes its part of the screen
        let seen = self.a.s.focus.map(|f| (f, to.height()));
        if seen != std::mem::replace(&mut self.seen, seen) && self.show_field() {
            if let Some(d) = picture(&mut self.a, to, factor, glassine_ui::mm_per_px(factor, density)) {
                self.d = d;
            }
        }
    }

    fn press(&mut self, x: f64, y: f64) {
        let (x, y) = (x / self.z, y / self.z);
        self.pressed = self.hit(x, y).map(|h| h.0);
        self.drag = (self.d.max_scroll > 0.0).then_some((y, self.a.s.scroll, false));
    }

    /// more than 16 design px move the step, and are no tap
    fn drag(&mut self, _: f64, y: f64) -> bool {
        let Some((from, was, moved)) = self.drag else { return false };
        let up = from - y / self.z;
        if !moved && up.abs() <= 16.0 {
            return false;
        }
        self.drag = Some((from, was, true));
        self.scroll(was + up)
    }

    fn release(&mut self, x: f64, y: f64) -> bool {
        let (down, drag) = (self.pressed.take(), self.drag.take());
        let hit = self.hit(x / self.z, y / self.z).filter(|h| Some(h.0) == down && !drag.is_some_and(|d| d.2)).map(|h| h.1.clone());
        hit.map(|f| f(&mut self.a)).is_some()
    }

    fn wheel(&mut self, down: f64) -> bool { self.scroll(self.a.s.scroll + down * 6.0 / self.z) }

    fn key(&mut self, k: Key) -> bool {
        let (n, a) = (self.d.hits.len(), &mut self.a);
        let press = match &k { Key::Enter => true, Key::Text(t) => t == " " && a.s.focus.is_none(), _ => false };
        if let Some(i) = a.s.kfocus.filter(|_| press && n > 0) {
            self.d.hits[i % n].1.clone()(a);
            return true;
        }
        match k {
            Key::Tab { back } if n > 0 => {
                a.s.kfocus = Some(match (a.s.kfocus, back) { (None, true) => n - 1, (None, false) => 0, (Some(i), true) => (i + n - 1) % n, (Some(i), false) => (i + 1) % n });
                true
            }
            Key::Backspace => a.edit(|t| t.truncate(t.char_indices().last().map_or(0, |i| i.0))),
            Key::Text(s) => a.edit(|t| t.push_str(&s)),
            _ => false,
        }
    }

    fn wake(&mut self) -> bool {
        let l: Vec<News> = self.a.rx.try_iter().collect();
        l.into_iter().map(|n| n(&mut self.a)).count() > 0
    }

    fn outputs(&mut self, all: &[Output]) {
        if self.a.demo {
            return;
        }
        let at = |o: &Output| (o.at.0 as i64, o.at.1 as i64);
        self.a.display.monitors = Some(all.iter().map(|o| Monitor { at: at(o), mm: (o.mm.0 as f64, o.mm.1 as f64) }).collect());
        self.a.display.here = all.iter().find(|o| o.here).map(at);
        self.a.read_display();
    }

    fn field(&self) -> Option<Field> {
        let f = self.a.focused()?;
        let hidden = matches!(f, Fld::Wpw | Fld::Pw | Fld::Pw2 | Fld::Apw);
        let purpose = if hidden { Purpose::Password } else if f == Fld::User { Purpose::User } else { Purpose::Normal };
        Some(Field { id: f as u32, purpose, text: self.a.text_of(f).into() })
    }

    fn compose(&mut self, c: Compose) -> bool {
        self.a.preedit = c.preedit;
        self.a.edit(|t| {
            t.truncate(t.char_indices().rev().take(c.delete).last().map_or(t.len(), |i| i.0));
            t.push_str(&c.text);
        })
    }

    fn done(&self) -> bool { self.a.ended }
}

impl Setup {
    fn text_of(&self, f: Fld) -> &str {
        let s = &self.s;
        match f { Fld::Query => &s.query, Fld::Tried => &s.tried, Fld::Wpw => &s.wpw, Fld::Name => &s.name, Fld::User => &s.user, Fld::Host => &s.host, Fld::Pw => &s.pw, Fld::Pw2 => &s.pw2, Fld::Apw => &s.apw }
    }

    fn read_display(&self) {
        self.bg(|post| {
            let outs = crate::display::outputs();
            post(Box::new(move |a| {
                a.display.kept = crate::display::densities(&crate::sys::read(crate::display::config("output-density")));
                a.display.read(&outs);
            }));
        });
    }
}

fn render(a: &Args) -> Result<(), String> {
    let mut p = Setup::new(a.has("--demo"));
    let density = a.num("--density").unwrap_or(0.0);
    let percent = a.num("--ui-size").map(|v| v as i32);
    let factor = a.num("--factor").unwrap_or(match percent { Some(v) if density > 0.0 => glassine_ui::factor(density, v), _ => 2.0 });
    let (w, h) = a.size("--px").unwrap_or_else(|| {
        let (w, h) = a.size("--size").unwrap_or((702.0, 936.0));
        ((w * factor + 0.5).floor(), (h * factor + 0.5).floor())
    });
    if let (Some(v), Some(d)) = (percent, p.display.screens.first_mut()) {
        (d.percent, d.factor) = (v, factor);
    }
    p.display.text = a.num("--text").unwrap_or(100.0) as i32;
    p.s.voice = a.opt("--theme").unwrap_or("white").into();
    p.s.step = Step::from(a.opt("--step").unwrap_or("welcome")).ok_or("no such step")?;
    p.s.layout = a.opt("--layout").map_or(p.s.layout, String::from);
    p.s.chosen = a.opt("--packs").map_or(p.s.chosen, |l| l.split(',').filter(|i| !i.is_empty()).map(String::from).collect());
    p.s.joined = a.opt("--joined").map(String::from).or(p.s.joined);
    p.s.big = a.has("--big");
    p.s.scroll = a.num("--scroll").unwrap_or(0.0);
    if let (Step::Installing | Step::Done, true) = (p.s.step, p.demo) {
        p.apply.steps = p.sample_steps();
        p.sample_until(if p.s.step == Step::Done { p.apply.steps.len() } else { 4 });
    }
    let s = ImageSurface::create(Format::Rgb24, w as i32, h as i32).map_err(|e| e.to_string())?;
    let mm = glassine_ui::mm_per_px(factor, density);
    if a.has("--texts") {
        crate::css::see();
    }
    let d = picture(&mut p, &s, factor, mm).ok_or("the picture could not be drawn")?;
    if p.s.scroll > d.max_scroll {
        p.s.scroll = d.max_scroll;
        picture(&mut p, &s, factor, mm);
    }
    crate::texts(a)?;
    let mut f = std::fs::File::create(a.opt("--render").unwrap_or("out.png")).map_err(|e| e.to_string())?;
    s.write_to_png(&mut f).map_err(|e| e.to_string())
}

pub fn main(a: &Args) -> Result<(), String> {
    if a.has("--needs") {
        needs::needs().iter().for_each(|n| println!("{n}"));
        return Ok(());
    }
    if a.has("--prefill") {
        let p = Setup::new(false);
        println!("language={}\nlayout={}\nsteps={}", p.s.lang, p.s.layout, p.steps.iter().map(|s| s.id()).collect::<Vec<_>>().join(","));
        return Ok(());
    }
    glassine_ui::init();
    if a.has("--render") {
        return render(a);
    }
    glassine_window::run(tr!("GlassineOS setup"), "glassine-setup", |w: Waker| {
        let mut p = Setup::new(a.has("--demo"));
        p.wake = Arc::new(move || w.wake());
        if !p.demo {
            let (tx, wake) = (p.tx.clone(), p.wake.clone());
            crate::start::watch(system::watched(), move |_| {
                let _ = tx.send(Box::new(|a| {
                    a.read_sizes();
                    a.read_display();
                }));
                wake();
            });
            if p.steps.contains(&Step::Network) {
                p.scan();
            }
        }
        Window { a: p, d: Default::default(), pressed: None, drag: None, z: 1.0, seen: None }
    }).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(a: Setup) -> Window { Window { a, d: Default::default(), pressed: None, drag: None, z: 1.0, seen: None } }
    fn drawn(w: &mut Window, (x, y): (i32, i32), mm: f64) {
        let s = ImageSurface::create(Format::Rgb24, x, y).unwrap();
        w.d = picture(&mut w.a, &s, 1.0, mm).unwrap();
    }
    fn tap(w: &mut Window, x: f64, y: f64) {
        use glassine_window::App;
        drawn(w, (702, 936), 0.0);
        w.press(x, y);
        w.release(x, y);
    }

    #[test]
    fn continue_walks_the_steps() {
        for needs in [&needs::ORDER[..], &["system", "network"], &["network", "software"], &["account", "look"]] {
            let mut w = window(Setup::new(true));
            w.a.steps = steps_for(needs);
            let mut seen = Vec::new();
            while w.a.s.step != Step::Installing && seen.len() < 9 {
                seen.push(w.a.s.step);
                tap(&mut w, 642.0, 894.0);
            }
            assert_eq!(seen, w.a.steps, "{needs:?}");
        }
        assert_eq!(steps_for(&["system", "network"]).len(), 5);
    }

    #[test]
    fn an_account() {
        use glassine_window::App;
        let mut w = window(Setup::new(true));
        w.a.go(Step::Account);
        w.a.s.name.clear();
        for c in ["B", "e", "a"] {
            w.key(Key::Text(c.into()));
        }
        assert_eq!(w.a.s.name, "Bea");
        w.a.s.pw2 = "x".into();
        tap(&mut w, 642.0, 894.0);
        assert_eq!(w.a.s.step, Step::Account);
        w.a.s.pw2 = w.a.s.pw.clone();
        drawn(&mut w, (702, 936), 0.0);
        let eye = w.d.hits.iter().find(|h| (h.0.2, h.0.3) == (48.0, 44.0)).unwrap().0;
        tap(&mut w, eye.0 + 10.0, eye.1 + 10.0);
        assert!(w.a.s.show_pw);
        for (user, host, apw, ok) in [("anna", "a-1", "glassine", true), ("1a", "a", "glassine", false), ("", "a", "glassine", false), ("a b", "a", "glassine", false), ("_a", "-a", "glassine", false),
            ("a", "a", "short", false), ("a", "a", "abc:defgh", false)] {
            (w.a.s.user, w.a.s.host, w.a.s.apw) = (user.into(), host.into(), apw.into());
            assert_eq!(w.a.s.account_wrong().is_none(), ok, "{user} {host} {apw}");
        }
    }

    #[test]
    fn keys() {
        use glassine_window::App;
        let mut w = window(Setup::new(true));
        drawn(&mut w, (702, 936), 0.0);
        w.key(Key::Tab { back: true });
        w.key(Key::Text(" ".into()));
        assert_eq!(w.a.s.step, Step::Look);
        w.a.go(Step::Location);
        w.key(Key::Text("x".into()));
        w.key(Key::Backspace);
        w.key(Key::Backspace);
        assert_eq!(w.a.s.query, "Dre");
        w.compose(Compose { delete: 2, text: "üb".into(), preedit: "e".into() });
        assert_eq!((w.a.s.query.as_str(), w.a.preedit.as_str()), ("Düb", "e"));
    }

    #[test]
    fn a_step_longer_than_the_window() {
        use glassine_window::App;
        for step in [Step::Look, Step::Software, Step::Account] {
            let mut w = window(Setup::new(true));
            w.a.go(step);
            drawn(&mut w, (780, 585), 2.4 / 8.943);
            assert!(w.d.max_scroll > 0.0);
            w.press(300.0, 400.0);
            assert!(!w.drag(300.0, 390.0) && w.drag(300.0, -2000.0));
            let was = w.a.s.voice.clone();
            assert!(!w.release(300.0, -2000.0));
            assert_eq!((w.a.s.scroll, w.a.s.voice.clone()), (w.d.max_scroll, was));
            drawn(&mut w, (780, 585), 0.0);
        }
        let mut w = window(Setup::new(true));
        w.a.go(Step::Look);
        drawn(&mut w, (702, 936), 0.0);
        assert_eq!(w.d.max_scroll, 0.0);
        w.a.set_ui_size(80);
        assert!((w.a.display.screens[0].factor - 8.943 * 0.224 * 0.8).abs() < 0.01);
    }

    /// a reader's screen: 404 x 544 design px, 244 of them left by the on-screen keyboard
    #[test]
    fn a_small_screen() {
        use glassine_window::App;
        let seen = |w: &mut Window, h: i32| {
            drawn(w, (404, h), 0.0);
            if w.show_field() {
                drawn(w, (404, h), 0.0);
            }
            let (f, (top, end)) = (w.a.s.focus.unwrap(), w.d.view);
            let (_, y, fh) = *w.d.fields.iter().find(|p| p.0 == f).unwrap();
            assert!(y - w.a.s.scroll >= top && y + fh - w.a.s.scroll <= end, "{f:?} at {y} in {top} to {end}, moved {}", w.a.s.scroll);
        };
        let mut w = window(Setup::new(true));
        w.a.go(Step::Account);
        for f in [Fld::Name, Fld::User, Fld::Host, Fld::Pw, Fld::Pw2, Fld::Apw, Fld::User] {
            w.a.focus(f);
            for h in [544, 244, 544] {
                seen(&mut w, h);
            }
        }
        // Continue with something missing says what, at its field, and goes on when it is there
        let go = |w: &mut Window| {
            drawn(w, (404, 544), 0.0);
            w.press(340.0, 502.0);
            w.release(340.0, 502.0);
        };
        (w.a.s.pw2, w.a.s.focus) = ("other".into(), None);
        go(&mut w);
        assert_eq!((w.a.s.step, w.a.s.focus, w.a.s.asked), (Step::Account, Some(Fld::Pw2), true));
        seen(&mut w, 244);
        w.a.s.pw2 = w.a.s.pw.clone();
        go(&mut w);
        assert_eq!((w.a.s.step, w.a.s.asked), (Step::Software, false));
        // the keyboard's capital does not end up in the names
        w.a.go(Step::Account);
        w.a.focus(Fld::User);
        w.a.s.user.clear();
        w.key(Key::Text("Anna".into()));
        assert_eq!((w.a.s.user.as_str(), w.a.s.account_wrong()), ("anna", None));
        w.a.s.user = "root".into();
        assert_eq!(w.a.s.account_wrong().map(|r| r.0), Some(Fld::User));
        // what stopped the setup, and the way back, are on the first page of it
        w.a.go(Step::Installing);
        w.a.heard("step 1 system".into());
        w.a.heard("invalid zone no such time zone".into());
        w.a.heard("failed check".into());
        drawn(&mut w, (404, 544), 0.0);
        let back = w.d.hits.iter().map(|h| h.0).filter(|r| r.1 + r.3 <= 544.0).count();
        assert!(back >= 2, "{back}");
        let r = w.d.hits[1].0;
        w.press(r.0 + 5.0, r.1 + 5.0);
        w.release(r.0 + 5.0, r.1 + 5.0);
        assert_eq!(w.a.s.step, Step::Review);
    }
}
