// SPDX-License-Identifier: GPL-2.0-or-later
//! Settings (specs/025-rust-settings).
//!
//!   glassine-settings [PAGE] [--demo]          open the window
//!   glassine-settings wifi-ask SSID [--eap] [--uuid U]
//!   glassine-settings --render OUT.png ...     draw one page into a PNG, with the options of the
//!                                              Python Settings: --page --theme --size WxH | --px WxH
//!                                              --factor --density --text --pp --pw --user --ask --eap --pick --auth-err
//!                                              --sheet forget-net|pair|error
mod apps;
mod backend;
mod blocks;
mod clock;
mod css;
mod dots;
mod draw;
mod eink;
mod favourites;
mod gestures;
mod light;
mod packages;
mod pages;
mod power;
mod sound;
mod sys;
mod system;
mod theme;
mod typing;
mod ui;
mod wifi;

use backend::Backend;
use blocks::{Hit, Rect, Tap};
use cairo::{Context, Format, ImageSurface};
use glassine_window::{Frame, Key, Waker};
use ui::{Fld, Sheet, Ui};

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

fn theme_file() -> String {
    let run = std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into());
    std::fs::read_to_string(run + "/glassine-shell.theme").map_or("white".into(), |t| t.trim().to_string())
}

/// draws the window for a display of `factor` device px per design px; the targets in design px
fn picture(ui: &mut Ui, to: &ImageSurface, factor: f64, mm: f64) -> Option<Vec<Hit>> {
    let n = (factor + 0.5).floor().max(1.0);
    to.set_device_scale(n, n);
    let cr = Context::new(to).ok()?;
    if factor != n {
        cr.scale(factor / n, factor / n);
    }
    Some(draw::draw(ui, &cr, to.width() as f64 / factor, to.height() as f64 / factor, n, mm))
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
    ui.text_size = a.num("--text").unwrap_or(100.0) as i32;
    let page = a.opt("--page").unwrap_or("wifi");
    ui.net = match page { "wifi-new" => "FRITZ!Box 7590 KL", "wifi-net" => "Pi-Home", _ => "" }.into();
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
        let open = pages::build(&mut ui).blocks.iter().filter_map(|b| b.pick()).find(|p| p.0 == key).ok_or("no such choice")?.1;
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
        ui.ask_admin("To change packages", |_| {});
        ui.pw = a.opt("--pw").unwrap_or("").into();
        if let (Some(q), true) = (&mut ui.auth, a.has("--auth-err")) {
            q.err = "That isn’t an administrator’s password.";
        }
    }
    match a.opt("--sheet") {
        Some("forget-net") => {
            ui.net = "Pi-Home".into();
            ui.sheet_forget_net();
        }
        Some("pair") => ui.sheet = Some(Sheet { code: Some("482 916".into()), ..Sheet::new("Pair with MX Keys Mini?", "Type this code on the keyboard, then press Enter.") }),
        Some("error") => ui.error("Could not connect to Bibliothek".into(), "Secrets were required, but not provided.".into()),
        _ => {}
    }
    let s = ImageSurface::create(Format::Rgb24, w as i32, h as i32).map_err(|e| e.to_string())?;
    picture(&mut ui, &s, factor, glassine_ui::mm_per_px(factor, density)).ok_or("the picture could not be drawn")?;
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
        self.ui.theme = theme_file();
        self.ui.text_size = glassine_ui::text_size_read(None);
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
}

fn main() {
    let a = Args(std::env::args().skip(1).collect());
    glassine_ui::init();
    let theme = a.opt("--theme").map_or_else(theme_file, String::from);
    let mut ui = Ui::new(Backend::new(a.has("--demo")), &theme);
    let r = if a.has("--render") {
        render(&a, ui)
    } else {
        glassine_window::run("Settings", "org.glassine.Settings", |w: Waker| {
            ui.be.on_news(move || w.wake());
            match a.0.first().map(String::as_str) {
                Some("wifi-ask") if a.0.len() > 1 => ui.ask(&a.0[1], a.has("--eap"), a.opt("--uuid").map(String::from)),
                Some(p) if ui::tabs().iter().any(|t| t.0 == p) => ui.go(p),
                _ => ui.go("wifi"),
            }
            Settings { ui, hits: Vec::new(), pressed: None, z: 1.0 }
        }).map(|mut s| s.ui.close())
    };
    if let Err(e) = r {
        eprintln!("glassine-settings: {e}");
        std::process::exit(1);
    }
}
