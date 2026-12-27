// SPDX-License-Identifier: GPL-2.0-or-later
//! The displays with their sizes, the text size and font, the theme, the way up and where apps open.
//! The files are the session's (README "Runtime interfaces"); the size rules are glassine-ui's.
use crate::backend::Backend;
use crate::sys::{exists, home, read, remove, replace, run, why, write, Conf};
use glassine_text::{m, number, tr};
use glassine_ui::{DensitySource, FontChoice};
use serde_json::Value;
use std::collections::HashMap;

pub const STEPS: [(i32, &str); 4] = [(80, m!("Smaller")), (90, m!("Small")), (100, m!("Default")), (120, m!("Large"))];
/// the ruler before the first measurement: 96 pixels per inch
pub const START: f64 = 96.0 / 25.4;
/// a bank card's long edge
const CARD_MM: f64 = 85.6;
const TAP_MM: f64 = 7.0;
/// a kept density's limits, px per mm
const LIMITS: std::ops::RangeInclusive<f64> = 1.0..=100.0;

/// a display as the compositor describes it to a window
#[derive(Clone, Debug, PartialEq)]
pub struct Monitor { pub at: (i64, i64), pub mm: (f64, f64) }

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub key: String,
    pub name: String,
    pub at: (i64, i64),
    /// Settings is on it
    pub here: bool,
    pub percent: i32,
    /// px per mm, and where that is from
    pub density: f64,
    pub source: DensitySource,
    pub factor: f64,
    /// by the session; else it is worked out here
    applied: bool,
}

/// a display whose size nobody knows, or that was measured
#[derive(Clone, Debug, PartialEq)]
pub struct Unsized { pub key: String, pub name: String, pub scale: f64, pub here: bool, pub density: Option<f64> }

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub screens: Vec<Screen>,
    pub unsized_: Vec<Unsized>,
    pub text: i32,
    pub autograph: bool,
    /// is there an Autograph to choose?
    pub has_autograph: bool,
    /// apps open on a screen of their own
    pub own_ws: bool,
    pub auto: bool,
    /// degrees
    pub lock: i32,
    pub now: i32,
    pub kept: HashMap<String, f64>,
    pub monitors: Option<Vec<Monitor>>,
    pub here: Option<(i64, i64)>,
}

impl Default for Display {
    fn default() -> Display {
        Display { screens: Vec::new(), unsized_: Vec::new(), text: 100, autograph: false, has_autograph: false, own_ws: true, auto: true, lock: 0, now: 0, kept: HashMap::new(), monitors: None, here: None }
    }
}

pub fn config(name: &str) -> String {
    let d = std::env::var("XDG_CONFIG_HOME").ok().filter(|d| !d.is_empty()).unwrap_or(home() + "/.config");
    format!("{d}/glassine/{name}")
}

fn word<'a>(o: &'a Value, k: &str) -> &'a str { o[k].as_str().unwrap_or("") }
fn known(s: &&str) -> bool { !matches!(*s, "" | "Unknown") }

/// an output's key: "MAKE MODEL SERIAL", or its connector when all three are unknown
fn key(o: &Value) -> String {
    let part = |k| Some(word(o, k)).filter(|s| !s.is_empty()).unwrap_or("Unknown");
    let l = ["make", "model", "serial"].map(part);
    if l.iter().any(known) { l.join(" ") } else { word(o, "name").into() }
}

fn make_model(o: &Value) -> String {
    let n = [word(o, "make"), word(o, "model")].into_iter().filter(known).collect::<Vec<_>>().join(" ");
    if !n.is_empty() { n } else if !word(o, "name").is_empty() { word(o, "name").into() } else { key(o) }
}

fn place(o: &Value) -> (i64, i64) { (o["rect"]["x"].as_i64().unwrap_or(0), o["rect"]["y"].as_i64().unwrap_or(0)) }
fn scale(o: &Value) -> f64 { o["scale"].as_f64().filter(|s| *s != 0.0).unwrap_or(1.0) }

/// the pixels of an output's mode, not turned, not scaled
fn mode_px(o: &Value) -> (i32, i32) {
    let n = |v: &Value| v.as_f64().unwrap_or(0.0);
    let (w, h) = (n(&o["current_mode"]["width"]), n(&o["current_mode"]["height"]));
    if w > 0.0 && h > 0.0 {
        return (w as i32, h as i32);
    }
    let s = scale(o);
    let (w, h) = ((n(&o["rect"]["width"]) * s).round_ties_even() as i32, (n(&o["rect"]["height"]) * s).round_ties_even() as i32);
    if word(o, "transform").ends_with("90") || word(o, "transform").ends_with("270") { (h, w) } else { (w, h) }
}

/// "3.7795" -> "3.78", "12.50" -> "12.5"
pub fn fmt(v: f64) -> String { trim(number(v, 2)) }
fn trim(s: String) -> String { s.trim_end_matches('0').trim_end_matches(['.', ',']).into() }

/// a typed density
pub fn parse(s: &str) -> Option<f64> {
    let s = s.trim().replace(',', ".");
    let digits = s.chars().all(|c| c.is_ascii_digit() || c == '.') && s.chars().any(|c| c.is_ascii_digit());
    s.parse().ok().filter(|v| digits && LIMITS.contains(v))
}

/// longer (1) or shorter (-1) by 1 %
pub fn longer(v: f64, d: i32) -> f64 { milli((v * (1.0 + 0.01 * d as f64)).clamp(*LIMITS.start(), *LIMITS.end())) }
pub fn milli(v: f64) -> f64 { format!("{v:.3}").parse().unwrap_or(v) }

/// The ruler for a page `avail` wide: mm, design px per mm, is it the bank card? The card when it
/// fits, else the most whole centimetres that do, at least 2.
pub fn ruler(density: f64, scale: f64, avail: f64) -> (f64, f64, bool) {
    let per = density / scale;
    if CARD_MM * per <= avail { (CARD_MM, per, true) } else { ((avail / per / 10.0).floor().max(2.0) * 10.0, per, false) }
}

/// the kept densities: DENSITY KEY; of two lines for one display the later counts
pub fn densities(text: &str) -> HashMap<String, f64> {
    text.lines().filter(|l| !l.trim_start().starts_with('#')).filter_map(|l| {
        let (v, k) = l.trim().split_once(' ')?;
        let v: f64 = v.parse().ok()?;
        (LIMITS.contains(&v) && !k.trim().is_empty()).then(|| (k.trim().to_string(), v))
    }).collect()
}

/// the file with the display's line set, or without it; every other line stays
fn with_density(text: &str, key: &str, v: Option<f64>) -> String {
    let other = |l: &&str| l.trim_start().starts_with('#') || l.trim().split_once(' ').is_none_or(|p| p.1.trim() != key);
    let mut out: String = text.lines().filter(other).map(|l| format!("{l}\n")).collect();
    if let Some(v) = v {
        out += &format!("{} {key}\n", trim(format!("{v:.3}")));
    }
    out
}

impl Screen {
    /// another interface size: with a line of the session's, the session answers with the new factor
    pub fn resize(&mut self, percent: i32) {
        self.percent = percent;
        if !self.applied {
            self.factor = glassine_ui::factor(self.density, percent);
        }
    }

    pub fn dens_text(&self) -> String {
        match self.source {
            DensitySource::Fallback => tr!("not measured").into(),
            DensitySource::Reported => tr!("{density} px per mm, reported", density = fmt(self.density)),
            DensitySource::Measured => tr!("{density} px per mm, measured", density = fmt(self.density)),
        }
    }

    /// its line in the Display row
    pub fn row_text(&self) -> String {
        let text = match self.source {
            DensitySource::Fallback if self.here => tr!("not measured · drawn at one pixel per design pixel").into(),
            DensitySource::Fallback => tr!("Not measured · drawn at one pixel per design pixel").into(),
            _ => self.dens_text(),
        };
        if self.here { format!("{} · {text}", tr!("Settings is here")) } else { text }
    }

    /// the millimetres of the row text and of a button at a step; body, row: the voice's sizes
    pub fn step_mm(&self, percent: i32, body: f64, row: f64, text: i32) -> (f64, f64) {
        let mm = glassine_ui::mm_per_px(glassine_ui::factor(self.density, percent), self.density);
        let tp = glassine_ui::text_px_at(row, text as f64 / 100.0, body, row, mm);
        let btn = (48.0 + 1.3 * (tp - row)).max(if mm > 0.0 { TAP_MM / mm } else { 0.0 });
        (tp * mm, btn * mm)
    }
}

/// sway's outputs
pub fn outputs() -> Vec<Value> {
    let (rc, out, _) = run(&["swaymsg", "-r", "-t", "get_outputs"], 3);
    if rc == 0 { serde_json::from_str(&out).unwrap_or_default() } else { Vec::new() }
}

impl Display {
    /// the displays, at the sizes that are kept for them
    pub fn read(&mut self, outs: &[Value]) {
        let sizes = outs.iter().map(key).map(|k| (k.clone(), glassine_ui::size_read(None, &k))).collect();
        self.list(outs, &sizes);
    }

    pub fn sample() -> Display {
        let panel = serde_json::json!({"name": "EPD-1", "make": "Glassine", "model": "Panel", "serial": "Unknown", "scale": 2.0, "rect": {"x": 0, "y": 0, "width": 702, "height": 936}});
        let paper = |x| Monitor { at: (x, 0), mm: (157.0, 209.0) };
        let mut d = Display { has_autograph: true, here: Some((0, 0)), monitors: Some(vec![paper(0)]), ..Display::default() };
        // (the tests: a second display of unknown size)
        match std::env::var("GLASSINE_DEMO_SCREEN").unwrap_or_default().as_str() {
            "" => d.list(&[panel], &HashMap::new()),
            s => {
                let mut panel = panel;
                panel["rect"]["x"] = 1280.into();
                let beamer = serde_json::json!({"name": "HDMI-A-1", "make": "Optoma", "model": "HD146X", "serial": "Unknown", "scale": 1.0, "rect": {"x": 0, "y": 0, "width": 1280, "height": 720}});
                d.monitors = Some(vec![Monitor { at: (0, 0), mm: (0.0, 0.0) }, paper(1280)]);
                if s == "set" {
                    d.kept.insert("Optoma HD146X Unknown".into(), 4.25);
                }
                if s == "elsewhere" {
                    d.here = Some((1280, 0));
                }
                d.list(&[beamer, panel], &HashMap::new());
            }
        }
        d
    }

    /// The displays from sway's outputs. One the session has a line for has that line's density and
    /// factor. The one Settings is on comes first.
    fn list(&mut self, outs: &[Value], sizes: &HashMap<String, i32>) {
        let applied = if self.monitors.is_some() { glassine_ui::output_scale_read(None) } else { Vec::new() };
        (self.screens, self.unsized_) = (Vec::new(), Vec::new());
        for o in outs.iter().filter(|o| o["active"].as_bool().unwrap_or(true)) {
            let (key, at, px) = (key(o), place(o), mode_px(o));
            let m = self.monitors.iter().flatten().find(|m| m.at == at);
            let (mut w, mut h) = m.map_or((0.0, 0.0), |m| m.mm);
            let no_size = m.is_some() && (w <= 0.0 || h <= 0.0);
            // the way up the mode is
            if w > 0.0 && h > 0.0 && (px.0 >= px.1) != (w >= h) {
                (w, h) = (h, w);
            }
            let (kept, here) = (self.kept.get(&key).copied(), self.here == Some(at));
            let percent = sizes.get(&key).copied().unwrap_or(100);
            let line = applied.iter().find(|a| a.key == key);
            let (density, source, factor) = line.map_or_else(|| {
                let (d, s) = glassine_ui::density(px.0, px.1, w, h, kept.unwrap_or(0.0));
                (d, s, glassine_ui::factor(d, percent))
            }, |a| (a.density, a.source, a.factor));
            if no_size || kept.is_some() {
                self.unsized_.push(Unsized { key: key.clone(), name: make_model(o), scale: scale(o), here, density: kept });
            }
            let built_in = ["eDP", "LVDS", "DSI", "EPD"].iter().any(|b| word(o, "name").starts_with(b));
            self.screens.push(Screen { key, name: if built_in { tr!("Built-in panel").into() } else { make_model(o) }, at, here, percent, density, source, factor, applied: line.is_some() });
        }
        self.screens.sort_by_key(|s| !s.here);
    }

    /// the display with this key, else the one Settings is on, else the first
    pub fn screen(&self, key: &str) -> Option<&Screen> {
        self.screens.iter().find(|s| s.key == key).or(self.screens.first())
    }
}

const SHARED: &str = "/.config/glassine/app-shared-workspace";
const ROTATION: Conf = Conf::new("/etc/glassine/rotation", "");

impl Backend {
    /// what the quick settings and other programs can change too
    pub fn read_sizes(&mut self) {
        self.display.text = glassine_ui::text_size_read(None);
        self.display.autograph = glassine_ui::font_read(None) == FontChoice::Autograph;
    }

    pub fn read_display(&mut self) {
        let turn = |s: Option<&str>| s.and_then(|v| v.parse::<i32>().ok()).unwrap_or(0).rem_euclid(360) / 90 * 90;
        let d = &mut self.display;
        let rot = ROTATION.text();
        let mut rot = rot.split_whitespace();
        d.auto = rot.next() != Some("lock");
        d.lock = turn(rot.next());
        d.now = turn(Some(&read("/run/glassine-rotation")));
        d.own_ws = !exists(home() + SHARED);
        self.read_sizes();
        let d = &mut self.display;
        d.has_autograph = glassine_ui::font_installed();
        d.kept = densities(&read(config("output-density")));
    }

    /// sway's outputs, in a thread
    pub fn read_screens(&mut self) {
        if self.demo {
            return;
        }
        self.bg(|post| {
            let outs = outputs();
            post.send(move |ui| ui.be.display.read(&outs));
        });
    }

    /// the window says which displays there are, and which it is on
    pub fn seen(&mut self, monitors: Vec<Monitor>, here: Option<(i64, i64)>) {
        if !self.demo && (self.display.monitors.as_ref() != Some(&monitors) || self.display.here != here) {
            (self.display.monitors, self.display.here) = (Some(monitors), here);
            self.read_screens();
        }
    }

    /// what was to be kept; did it work? The person is told when it did not
    fn kept(&mut self, title: &'static str, what: &'static str, r: Result<(), String>) -> bool {
        r.map_err(|e| {
            let text = if what == "font" { tr!("The font couldn’t be kept: {why}", why = e) } else { tr!("The size couldn’t be kept: {why}", why = e) };
            self.bg(move |post| post.error(title, text))
        }).is_ok()
    }

    pub fn set_density(&mut self, key: &str, v: Option<f64>) {
        let file = config("output-density");
        let r = if self.demo { Ok(()) } else { replace(&file, &with_density(&std::fs::read_to_string(&file).unwrap_or_default(), key, v)) };
        if self.kept(tr!("Screen size"), "size", r.map_err(|e| why(&e))) {
            match v { Some(v) => drop(self.display.kept.insert(key.into(), v)), None => drop(self.display.kept.remove(key)) }
            self.display.unsized_.iter_mut().filter(|s| s.key == key).for_each(|s| s.density = v);
        }
    }

    /// The session applies it.
    pub fn set_ui_size(&mut self, key: &str, percent: i32) -> bool {
        let r = if self.demo { Ok(()) } else { glassine_ui::size_write(None, key, percent).map_err(|e| e.to_string()) };
        let ok = self.kept(tr!("Interface size"), "size", r);
        for s in self.display.screens.iter_mut().filter(|s| ok && s.key == key) {
            s.resize(percent);
        }
        ok
    }

    pub fn set_text_size(&mut self, percent: i32, theme: &str) -> bool {
        let r = if self.demo { Ok(()) } else { glassine_ui::text_size_write(None, percent).map_err(|e| e.to_string()) };
        let ok = self.kept(tr!("Text size"), "size", r);
        if ok {
            self.display.text = percent;
            self.apply_theme(theme);
        }
        ok
    }

    pub fn set_font(&mut self, autograph: bool, theme: &str) {
        let c = if autograph { FontChoice::Autograph } else { FontChoice::Voice };
        let r = if self.demo { Ok(()) } else { glassine_ui::font_write(None, c).map_err(|e| e.to_string()) };
        if self.kept(tr!("Font"), "font", r) {
            self.display.autograph = autograph;
            self.apply_theme(theme);
        }
    }

    /// the desktop's apps follow the text size and the font
    fn apply_theme(&mut self, theme: &str) {
        if !self.demo {
            let t = theme.to_string();
            self.bg(move |_| drop(run(&["glassine-theme-apply", &t], 60)));
        }
    }

    pub fn set_theme(&mut self, theme: &str) {
        if !self.demo {
            let t = theme.to_string();
            self.bg(move |_| drop(run(&["glassine-shell", "theme", &t], 60)));
        }
    }

    /// off locks the way up the screen has now
    pub fn set_rot_auto(&mut self, on: bool) {
        let d = &mut self.display;
        d.auto = on;
        if !on {
            d.lock = d.now;
        }
        let v = if on { "auto".into() } else { d.lock.to_string() };
        self.root(&["rotation", &v]);
    }

    pub fn set_rot_lock(&mut self, deg: i32) {
        (self.display.auto, self.display.lock) = (false, deg);
        self.root(&["rotation", &deg.to_string()]);
    }

    pub fn set_own_ws(&mut self, on: bool) {
        self.display.own_ws = on;
        if !self.demo {
            let r = if on { remove(&(home() + SHARED)) } else { write(&(home() + SHARED), "") };
            // (an older name of the same choice)
            let r = r.and(remove(&(home() + "/.config/glassine/app-own-workspace")));
            self.saved(r.map_err(|e| why(&e)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_density() {
        assert_eq!((parse("3,78"), parse(" 12.5 "), parse("0.5"), parse("1.2.3"), parse("."), parse("1e1"), parse("+5")), (Some(3.78), Some(12.5), None, None, None, None, None));
        assert_eq!((fmt(3.7795), fmt(12.5), fmt(100.0)), ("3.78".into(), "12.5".into(), "100".into()));
        assert_eq!((longer(4.0, 1), longer(4.0, -1), longer(100.0, 1)), (4.04, 3.96, 100.0));
    }

    #[test]
    fn the_file_keeps_its_other_lines() {
        let t = "# measured\n4.25 Optoma HD146X Unknown\n9 X Y Z\n0.2 Bad B B\n";
        assert_eq!(densities(t), HashMap::from([("Optoma HD146X Unknown".into(), 4.25), ("X Y Z".into(), 9.0)]));
        assert_eq!(with_density(t, "X Y Z", Some(9.5)), "# measured\n4.25 Optoma HD146X Unknown\n0.2 Bad B B\n9.5 X Y Z\n");
        assert_eq!(with_density(t, "Optoma HD146X Unknown", None), "# measured\n9 X Y Z\n0.2 Bad B B\n");
    }

    #[test]
    fn the_ruler_fits() {
        assert_eq!(ruler(4.0, 1.0, 400.0), (CARD_MM, 4.0, true));
        assert_eq!(ruler(9.0, 1.0, 300.0), (30.0, 9.0, false));
        assert_eq!(ruler(20.0, 1.0, 300.0).0, 20.0);
    }

    #[test]
    fn displays_from_sway() {
        let out = |name: &str, make: &str, x: i64, t: &str| serde_json::json!({"name": name, "make": make, "model": make, "serial": "Unknown", "scale": 2.0, "transform": t, "rect": {"x": x, "y": 0, "width": 702, "height": 936}});
        let mut d = Display { here: Some((702, 0)), monitors: Some(vec![Monitor { at: (0, 0), mm: (0.0, 0.0) }, Monitor { at: (702, 0), mm: (157.0, 209.0) }]), ..Display::default() };
        d.list(&[out("DP-1", "Unknown", 0, "normal"), out("EPD-1", "Glassine", 702, "90")], &HashMap::from([("DP-1".into(), 120)]));
        assert_eq!(d.screens.iter().map(|s| (s.key.as_str(), s.name.as_str(), s.here, s.percent)).collect::<Vec<_>>(),
            [("Glassine Glassine Unknown", "Built-in panel", true, 100), ("DP-1", "DP-1", false, 120)]);
        assert_eq!(d.unsized_.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), ["DP-1"]);
        assert_eq!(mode_px(&out("a", "b", 0, "270")), (1872, 1404));
    }

    #[test]
    fn a_displays_key() {
        let o = |make: &str, model: &str, serial: &str| serde_json::json!({"name": "HDMI-A-1", "make": make, "model": model, "serial": serial});
        assert_eq!([key(&o("Optoma", "HD146X", "Unknown")), key(&o("Unknown", "Unknown", "Unknown")), key(&o("Acme", "", "")), key(&serde_json::json!({"name": "VIRTUAL-1"}))],
            ["Optoma HD146X Unknown", "HDMI-A-1", "Acme Unknown Unknown", "VIRTUAL-1"]);
    }

    #[test]
    fn damaged_lines_stay_and_do_not_count() {
        let t = "# kept by hand\n\n4.25 Optoma HD146X Unknown\nabc Bad Line\n0.5 Too Small\n120 Too Big\nnan Not A Number\n3 HDMI-A-2\n3.5 HDMI-A-2\n7\n";
        assert_eq!(densities(t), HashMap::from([("Optoma HD146X Unknown".into(), 4.25), ("HDMI-A-2".into(), 3.5)]));
        let new = with_density(t, "Optoma HD146X Unknown", Some(4.31234));
        assert_eq!(new, t.replace("4.25 Optoma HD146X Unknown\n", "") + "4.312 Optoma HD146X Unknown\n");
        assert_eq!(densities(&with_density(&new, "HDMI-A-2", None)).len(), 1);
    }

    #[test]
    fn displays_whose_size_is_known_are_not_listed() {
        let o = |name: &str, model: &str, serial: &str, x: i64, on: bool| serde_json::json!({"name": name, "make": if model == "Unknown" { model } else { "Make" }, "model": model, "serial": serial, "scale": 1.5, "rect": {"x": x, "y": 0}, "active": on});
        let outs = [o("A-1", "Unknown", "Unknown", 0, true), o("B-1", "Known", "S1", 1000, true), o("C-1", "Kept", "S2", 2000, true), o("D-1", "Unknown", "Unknown", 0, false)];
        let m = |x: i64, w: f64| Monitor { at: (x, 0), mm: (w, w * 0.7) };
        let mut d = Display { monitors: Some(vec![m(0, 0.0), m(1000, 300.0), m(2000, 300.0)]), kept: HashMap::from([("Make Kept S2".into(), 6.0)]), here: Some((0, 0)), ..Display::default() };
        d.list(&outs, &HashMap::new());
        assert_eq!(d.unsized_.iter().map(|u| (u.key.as_str(), u.name.as_str(), u.here, u.density)).collect::<Vec<_>>(), [("A-1", "A-1", true, None), ("Make Kept S2", "Make Kept", false, Some(6.0))]);
        (d.monitors, d.kept) = (None, HashMap::new());
        d.list(&outs, &HashMap::new());
        assert!(d.unsized_.is_empty(), "no display server: nothing is unknown");
        assert_eq!(ruler(20.0, 1.0, 100.0), (20.0, 20.0, false));
    }
}
