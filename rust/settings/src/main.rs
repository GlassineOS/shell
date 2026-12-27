// SPDX-License-Identifier: GPL-2.0-or-later
//! Settings (specs/025-rust-settings).
//!
//!   glassine-settings [PAGE] [--demo]          open the window, or turn the open one to PAGE (start.rs)
//!   glassine-settings app ID | app:ID          an app's page
//!   glassine-settings wifi-ask SSID [--eap] [--uuid U]
//!   glassine-settings --render OUT.png ...     draw one page into a PNG, with the options of the
//!                                              Python Settings: --page --theme --size WxH | --px WxH
//!                                              --factor --density --text --pp --pw --user --ask --eap --pick --auth-err
//!                                              --sheet forget-net|forget-dev|pair|error
//!   glassine-settings tools                    one call of an assistant's tool, JSON in and out (tools.rs)
//!   glassine-setup, or: glassine-settings setup   the first-run setup (setup.rs)
mod accounts;
mod apps;
mod backend;
mod blocks;
mod bt;
mod bus;
mod clock;
mod css;
mod device;
mod display;
mod dots;
mod draw;
mod eink;
mod favourites;
#[cfg(test)]
mod finger;
mod gestures;
mod language;
mod light;
mod packages;
mod pages;
mod pen;
mod power;
mod setup;
mod sound;
mod start;
mod sys;
mod system;
mod theme;
mod tools;
mod typing;
#[cfg(test)]
mod tests;
mod ui;
mod wifi;

use backend::Backend;
use blocks::{Hit, Rect, Tap};
use cairo::{Context, Format, ImageSurface};
use glassine_window::{Compose, Field, Frame, Ink, Key, Output, Waker};
use ui::{Fld, Ui};

struct Args(Vec<String>);

impl Args {
    fn has(&self, name: &str) -> bool { self.0.iter().any(|a| a == name) }
    fn opt(&self, name: &str) -> Option<&str> {
        self.0.iter().position(|a| a == name).and_then(|i| self.0.get(i + 1)).map(String::as_str)
    }
    fn num(&self, name: &str) -> Option<f64> { self.opt(name)?.parse().ok() }
    fn size(&self, name: &str) -> Option<(f64, f64)> {
        let (w, h) = self.opt(name)?.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    }
}

/// design px on a surface, and its device scale
fn context(to: &ImageSurface, factor: f64) -> Option<(Context, f64)> {
    let n = (factor + 0.5).floor().max(1.0);
    to.set_device_scale(n, n);
    let cr = Context::new(to).ok()?;
    if factor != n {
        cr.scale(factor / n, factor / n);
    }
    Some((cr, n))
}

/// draws the window for a display of `factor` device px per design px; the targets in design px
fn picture(ui: &mut Ui, to: &ImageSurface, factor: f64, mm: f64) -> Option<Vec<Hit>> {
    let (cr, n) = context(to, factor)?;
    Some(draw::draw(ui, &cr, to.width() as f64 / factor, to.height() as f64 / factor, n, mm))
}

/// --texts FILE: what is written on the picture, as [text, was it cut off]
pub(crate) fn texts(a: &Args) -> Result<(), String> {
    let Some(to) = a.opt("--texts") else { return Ok(()) };
    std::fs::write(to, serde_json::to_string(&css::seen()).unwrap_or_default()).map_err(|e| e.to_string())
}

fn render(a: &Args, mut ui: Ui) -> Result<(), String> {
    let density = a.num("--density").unwrap_or(0.0);
    let factor = a.num("--factor").unwrap_or(2.0);
    let (w, h) = match a.size("--px") {
        Some(s) => s,
        None => {
            let (w, h) = a.size("--size").unwrap_or((702.0, 884.0));
            ((w * factor + 0.5).floor(), (h * factor + 0.5).floor())
        }
    };
    let d = &mut ui.be.display;
    d.text = a.num("--text").unwrap_or(d.text as f64) as i32;
    d.autograph = a.opt("--font").map_or(d.autograph, |f| f == "autograph");
    if let (Some(p), Some(s)) = (a.num("--ui-size"), d.screens.first_mut()) {
        (s.percent, s.factor) = (p as i32, factor);
    }
    ui.screen = d.unsized_.first().map_or(String::new(), |x| x.key.clone());
    for (k, v) in a.opt("--pen").iter().flat_map(|p| p.split(',')).filter_map(|p| p.split_once('=')) {
        ui.be.sample_pen(k, v);
    }
    let page = a.opt("--page").unwrap_or("wifi");
    ui.net = match page { "wifi-new" => "FRITZ!Box 7590 KL", "wifi-net" => "Pi-Home", _ => "" }.into();
    ui.dev = "kb".into();
    ui.region = "Europe".into();
    ui.app = a.opt("--app").unwrap_or("Firefox ESR").into();
    ui.go(page);
    ui.news(true);
    if let Some(n) = a.num("--pp") {
        ui.pp.insert(page.into(), n as usize);
    }
    if let Some(key) = a.opt("--pick") {
        // (the page lays its choices out for the window's width)
        let s = ImageSurface::create(Format::Rgb24, w as i32, h as i32).map_err(|e| e.to_string())?;
        picture(&mut ui, &s, factor, glassine_ui::mm_per_px(factor, density));
        let open = pages::build(&mut ui, None).blocks.iter().filter_map(|b| b.pick()).find(|p| p.0 == key).ok_or("no such choice")?.1;
        open(&mut ui);
    }
    if let Some(p) = a.opt("--pk") {
        pages::packages::preset(&mut ui, p);
        ui.news(true);
    }
    if let Some(ssid) = a.opt("--ask") {
        ui.ask(ssid, a.has("--eap"), a.opt("--uuid").map(String::from));
    }
    if let Some(u) = a.opt("--user") {
        (ui.user, ui.fld) = (u.into(), Fld::Pw);
    }
    if ui.page == "wifi-new" {
        ui.pw = a.opt("--pw").unwrap_or("").into();
    }
    if page == "wifi-net" {
        ui.info = ui.be.net_info(&ui.net);
    }
    if page == "admin-auth" {
        ui.page = "apps".into();
        ui.ask_admin(glassine_text::tr!("To change packages"), |_| {});
        ui.pw = a.opt("--pw").unwrap_or("").into();
        if let (Some(q), true) = (&mut ui.auth, a.has("--auth-err")) {
            q.err = glassine_text::tr!("That isn’t an administrator’s password.");
        }
    }
    if let (Some(s), "screen-size") = (a.opt("--ppm"), page) {
        ui.type_ppm();
        ui.ppm = Some(String::new());
        ui.typed(s);
        if a.has("--done") {
            ui.enter();
        }
    }
    if let Some(p) = a.opt("--acc") {
        // (a question is a sheet or a page, by the window's size)
        let s = ImageSurface::create(Format::Rgb24, w as i32, h as i32).map_err(|e| e.to_string())?;
        picture(&mut ui, &s, factor, glassine_ui::mm_per_px(factor, density));
        accounts::preset(&mut ui, p);
    }
    if let Some(f) = a.opt("--import") {
        ui.acc_file(f.into());
        ui.news(true);
    }
    match a.opt("--sheet") {
        Some("forget-net") => {
            ui.net = "Pi-Home".into();
            ui.sheet_forget_net();
        }
        Some("forget-dev") => ui.sheet_forget_dev(),
        Some("pair") => ui.sheet_pair("MX Keys Mini", "482 916".into(), true),
        Some("error") => ui.error(glassine_text::tr!("Could not connect to {name}", name = "Bibliothek"), "Secrets were required, but not provided.".into()),
        _ => {}
    }
    let s = ImageSurface::create(Format::Rgb24, w as i32, h as i32).map_err(|e| e.to_string())?;
    if a.has("--try") {
        picture(&mut ui, &s, factor, glassine_ui::mm_per_px(factor, density));
        ui.tryout.scribble();
    }
    if a.has("--texts") {
        css::see();
    }
    ui.marks = a.has("--markers").then_some(serde_json::Value::Null);
    picture(&mut ui, &s, factor, glassine_ui::mm_per_px(factor, density)).ok_or("the picture could not be drawn")?;
    if let (Some(m), Some(to)) = (&ui.marks, a.opt("--markers")) {
        std::fs::write(to, format!("{m:#}\n")).map_err(|e| e.to_string())?;
    }
    texts(a)?;
    let mut f = std::fs::File::create(a.opt("--render").unwrap_or("out.png")).map_err(|e| e.to_string())?;
    s.write_to_png(&mut f).map_err(|e| e.to_string())
}

struct Settings { ui: Ui, hits: Vec<Hit>, pressed: Option<Rect>, z: f64 }

impl Settings {
    fn hit(&self, x: f64, y: f64) -> Option<&Hit> {
        self.hits.iter().rev().find(|h| { let r = h.rect; r.0 <= x && x < r.0 + r.2 && r.1 <= y && y < r.1 + r.3 })
    }
}

impl glassine_window::App for Settings {
    fn draw(&mut self, to: &ImageSurface, f: &Frame) {
        // the session's factor for this display, when the surface's scale belongs to it
        let o = f.output.as_ref().and_then(|k| glassine_ui::output_scale_find(None, k));
        let whole = |v: f64| (v + 0.5).floor().max(1.0);
        let factor = o.as_ref().map(|o| o.factor).filter(|v| whole(*v) == whole(f.scale)).unwrap_or(f.scale);
        self.z = factor / f.scale;
        if let Some(h) = picture(&mut self.ui, to, factor, o.map_or(0.0, |o| glassine_ui::mm_per_px(factor, o.density))) {
            self.hits = h;
        }
    }

    // the target's place, not its action: a picture can come between press and release
    fn press(&mut self, x: f64, y: f64) { self.pressed = self.hit(x / self.z, y / self.z).map(|h| h.rect) }

    fn release(&mut self, x: f64, y: f64) -> bool {
        let Some(down) = self.pressed.take() else { return false };
        let (x, y) = (x / self.z, y / self.z);
        let Some(h) = self.hit(x, y).filter(|h| h.rect == down).cloned() else { return false };
        match h.tap {
            Tap::Do(f) => f(&mut self.ui),
            Tap::At(f, _) => f(&mut self.ui, x, y),
        }
        true
    }

    fn key(&mut self, k: Key) -> bool {
        let (ui, n) = (&mut self.ui, self.hits.len());
        match k {
            Key::Tab { back } if n > 0 => {
                ui.kfocus = Some(match (ui.kfocus, back) { (None, true) => n - 1, (None, false) => 0, (Some(i), true) => (i + n - 1) % n, (Some(i), false) => (i + 1) % n });
            }
            Key::Tab { .. } => return false,
            Key::Escape => ui.escape(),
            Key::Backspace if ui.typing() => ui.backspace(),
            Key::Enter if ui.typing() => ui.enter(),
            Key::Text(s) if ui.typing() => ui.typed(&s),
            Key::Enter | Key::Text(_) | Key::Arrow { .. } => {
                let Some(h) = ui.kfocus.filter(|_| n > 0 && !ui.typing()).map(|i| self.hits[i % n].tap.clone()) else { return false };
                match (k, h) {
                    (Key::Enter, Tap::Do(f)) => f(ui),
                    (Key::Text(s), Tap::Do(f)) if s == " " => f(ui),
                    (Key::Arrow { up }, Tap::At(_, Some(f))) => f(ui, if up { 1 } else { -1 }),
                    _ => return false,
                }
            }
            Key::Backspace => return false,
        }
        true
    }

    fn wake(&mut self) -> bool {
        self.ui.news(false)
    }

    fn outputs(&mut self, all: &[Output]) {
        let at = |o: &Output| (o.at.0 as i64, o.at.1 as i64);
        let m = all.iter().map(|o| display::Monitor { at: at(o), mm: (o.mm.0 as f64, o.mm.1 as f64) }).collect();
        self.ui.be.seen(m, all.iter().find(|o| o.here).map(at));
    }

    fn raise(&mut self) -> Option<String> { self.ui.raise.take() }

    fn field(&self) -> Option<Field> { self.ui.im_field() }

    fn compose(&mut self, c: Compose) -> bool { self.ui.compose(c) }

    fn copied(&mut self) -> Option<String> { self.ui.copy.take() }

    fn ink_area(&self) -> Option<Rect> { self.ui.tryout.rect.map(|(x, y, w, h)| (x * self.z, y * self.z, w * self.z, h * self.z)) }

    fn ink(&mut self, e: Ink) {
        let Some((ax, ay, ..)) = self.ui.tryout.rect else { return };
        let at = |x: f64, y: f64, p: f64| (x / self.z - ax, y / self.z - ay, p);
        match e {
            Ink::Down(x, y, p) => self.ui.tryout.down(at(x, y, p)),
            Ink::Move(x, y, p) => self.ui.tryout.moved(at(x, y, p)),
            Ink::Up => self.ui.tryout.up(),
        }
    }

    fn draw_ink(&mut self, to: &ImageSurface, f: &Frame) {
        let factor = self.z * f.scale;
        if let Some((cr, n)) = context(to, factor) {
            draw::tray(&mut self.ui, &cr, n, true);
        }
    }
}

fn main() {
    let a = Args(std::env::args().skip(1).collect());
    let called = std::env::args().next().unwrap_or_default();
    // (the tools' answers are a program's, and stay English)
    if a.0.first().is_none_or(|s| s != "tools") {
        glassine_text::init();
    }
    if called.ends_with("glassine-setup") || a.0.first().is_some_and(|s| s == "setup") {
        if let Err(e) = setup::main(&a) {
            eprintln!("glassine-setup: {e}");
            std::process::exit(1);
        }
        return;
    }
    glassine_ui::init();
    if a.0.first().is_some_and(|s| s == "tools") {
        return tools::main();
    }
    let theme = a.opt("--theme").map(String::from).or_else(start::theme).unwrap_or("white".into());
    let mut ui = Ui::new(Backend::new(a.has("--demo")), &theme);
    let r = if a.has("--render") {
        render(&a, ui)
    } else {
        glassine_window::run(glassine_text::tr!("Settings"), "glassine-settings", |w: Waker| {
            ui.be.on_news(move || w.wake());
            // (the sample is its own program)
            if !ui.be.demo && start::elsewhere(&a.0, ui.be.post()) {
                std::process::exit(0);
            }
            start::follow(ui.be.post());
            ui.raise = start::token();
            std::env::remove_var("XDG_ACTIVATION_TOKEN");
            ui.open(&a.0, true);
            Settings { ui, hits: Vec::new(), pressed: None, z: 1.0 }
        }).map(|mut s| s.ui.close())
    };
    if let Err(e) = r {
        eprintln!("glassine-settings: {e}");
        std::process::exit(1);
    }
}
