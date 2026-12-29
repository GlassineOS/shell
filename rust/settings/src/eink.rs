// SPDX-License-Identifier: GPL-2.0-or-later
//! The panel: eink.conf's globals (glassine-epdd-desktop reads them at every change) and what draws,
//! the graphics chip or the processor.
use crate::backend::Backend;
use crate::sys::{exists, read, run, Conf};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const CONF: Conf = Conf::new("/etc/glassine/eink.conf", "@");

/// the paints of a moving picture, slowest first
const LV: [&str; 7] = ["gc16", "du4", "a2", "a2_8", "a2_6", "a2_4", "a2_2"];
/// older keys of what is one switch now
const PAYBACK_KEYS: [&str; 6] = ["matched", "matched_from", "matched_cap", "model", "heal", "heal_from"];
/// the desktop's switch: a second tap within this
const ARMED: Duration = Duration::from_secs(6);

/// a Fluidity's fastest paint
fn paint(fluid: &str) -> &'static str { match fluid { "calm" => "gc16", "clear" => "a2_8", "balanced" => "a2_4", _ => "a2_2" } }

/// the Fluidity a paint shows as
fn fluid_of(lv: &str) -> &'static str {
    match LV.iter().position(|l| *l == lv) { Some(0 | 1) => "calm", Some(2 | 3) => "clear", Some(4 | 5) => "balanced", _ => "fluid" }
}

/// an app's own Fluidity as its line has it: STEP or SLOW-FAST
pub fn app_paint(fluid: &str) -> String { if fluid == "calm" { "gc16".into() } else { format!("gc16-{}", paint(fluid)) } }

pub fn app_fluid(v: &str) -> Option<&'static str> {
    let (lo, hi) = v.split_once('-').filter(|p| !p.1.is_empty()).unwrap_or((v.trim_end_matches('-'), v.trim_end_matches('-')));
    let at = |l: &str| LV.iter().position(|x| *x == l);
    (at(lo)? <= at(hi)?).then(|| fluid_of(hi))
}

/// What the panel program says has an effect on its panel (specs/026-device-capabilities FR-016;
/// GlassineOS/epd writes it): `key=values` per key of an app's line, `@key=DEFAULT` per global.
/// None: it says nothing, everything does.
#[derive(Clone, Debug, Default)]
pub struct Caps(Option<HashMap<String, String>>);

impl Caps {
    pub fn parse(text: &str) -> Caps {
        let m: HashMap<String, String> = text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect();
        Caps((!m.is_empty()).then_some(m))
    }
    pub fn load() -> Caps { Caps::parse(&read(std::env::var("GLASSINE_EPD_CAPS").unwrap_or("/run/glassine-epdd-desktop.caps".into()))) }
    pub fn known(&self) -> bool { self.0.is_some() }
    /// a global of eink.conf, without its "@"; a file that names none is an older program's
    pub fn global(&self, key: &str) -> bool { self.0.as_ref().is_none_or(|m| m.contains_key(&format!("@{key}")) || !m.keys().any(|k| k.starts_with('@'))) }
    /// what holds without a line
    fn default_of(&self, key: &str) -> Option<String> { self.0.as_ref()?.get(&format!("@{key}")).cloned() }
    /// a key of an app's line
    pub fn app(&self, key: &str) -> bool { self.0.as_ref().is_none_or(|m| m.get(key).is_none_or(|v| !v.is_empty())) }
    /// apps' pages can be counted to a flash (only said, never assumed: nothing new without the file)
    pub fn page_count(&self) -> bool { self.0.as_ref().and_then(|m| m.get("pages")).is_some_and(|v| v.split(',').any(|v| v == "N")) }
}

#[derive(Clone, Debug)]
pub struct Eink {
    pub caps: Caps,
    /// how motion is painted: fluid, balanced, clear, calm
    pub fluid: &'static str,
    /// "off", or the pattern
    pub dither: String,
    pattern: String,
    /// dizzy: the dots move with a scroll
    pub reuse: bool,
    /// ms
    pub idle: i32,
    pub debounce: i32,
    pub debounce_osk: bool,
    pub soft: bool,
    pub payback: bool,
    pub hammer: bool,
    pub grey: &'static str,
    pub pointer: bool,
    pub boost: bool,
    pub ahead: String,
    pub gpu_panel: bool,
    pub gpu_desk: bool,
    /// when the desktop fell back to the processor
    pub fallback: String,
    armed: Option<Instant>,
    /// the apps a restart of the desktop closes
    pub closes: Vec<String>,
}

impl Default for Eink {
    fn default() -> Eink {
        Eink {
            caps: Caps::default(), fluid: "fluid", dither: "blue".into(), pattern: "blue".into(), reuse: false, idle: 250, debounce: 150, debounce_osk: false, soft: true, payback: true,
            hammer: true, grey: "luminance", pointer: true, boost: false, ahead: "predict".into(), gpu_panel: false, gpu_desk: false, fallback: String::new(),
            armed: None, closes: Vec::new(),
        }
    }
}

impl Eink {
    pub fn sample() -> Eink {
        // (the tests: GLASSINE_DEMO_DOTS=PATTERN)
        let dots = std::env::var("GLASSINE_DEMO_DOTS").ok().filter(|d| !d.is_empty()).unwrap_or("blue".into());
        // (the tests: GLASSINE_EPD_CAPS=FILE, a panel that says what it has)
        let caps = if std::env::var_os("GLASSINE_EPD_CAPS").is_some() { Caps::load() } else { Caps::default() };
        Eink { caps, idle: 800, dither: dots.clone(), pattern: dots, gpu_panel: true, gpu_desk: true, fallback: "19:42".into(), ..Eink::default() }
    }

    pub fn read(&mut self) {
        self.caps = Caps::load();
        let caps = self.caps.clone();
        let line = |k: &str| CONF.get(k).or_else(|| caps.default_of(k));
        let get = |k: &str, or: &str| line(k).unwrap_or(or.into());
        let one = |k: &str, of: &[&str]| line(k).filter(|v| of.contains(&v.as_str())).unwrap_or(of[0].into());
        let int = |k: &str, or: i32| CONF.int(k, caps.default_of(k).and_then(|v| v.parse().ok()).unwrap_or(or));
        self.pattern = one("dither_pattern", &["blue", "bayer", "dizzy"]);
        self.dither = if get("dither", "on") == "off" { "off".into() } else { self.pattern.clone() };
        self.fluid = fluid_of(&get("mmax", "a2_2"));
        (self.reuse, self.boost, self.debounce_osk) = (get("dizzy_reuse", "") == "on", get("boost_run", "") == "on", get("debounce_osk", "") == "1");
        (self.idle, self.debounce) = (int("idle_ms", 250), int("debounce_ms", 150));
        (self.soft, self.payback, self.pointer) = (get("settle", "") != "gc16", get("payback", "") != "off", get("pointer", "") != "off");
        self.hammer = !matches!(get("hammer_top", "2").as_str(), "0" | "");
        self.grey = if get("grey", "") == "luma" { "luma" } else { "luminance" };
        self.ahead = one("ahead", &["predict", "run", "off"]);
        (self.gpu_panel, self.gpu_desk) = (exists("/etc/glassine/epd-gpu"), exists("/etc/glassine/sway-gpu"));
        self.fallback = read("/run/glassine/gpu-fallback").split(' ').next().unwrap_or("").into();
    }

    /// the first tap was just now
    pub fn armed(&self) -> bool { self.armed.is_some_and(|t| t.elapsed() < ARMED) }
}

/// the apps with a window in this session
fn open_apps() -> Vec<String> {
    fn walk(n: &serde_json::Value, to: &mut Vec<String>) {
        for k in ["nodes", "floating_nodes"].iter().filter_map(|k| n[k].as_array()).flatten() {
            walk(k, to);
        }
        let id = n["app_id"].as_str().or(n["window_properties"]["class"].as_str());
        if let Some(id) = id.filter(|id| !id.is_empty() && n["pid"].as_i64().unwrap_or(0) != 0 && !to.iter().any(|t| t == id)) {
            to.push(id.into());
        }
    }
    let mut to = Vec::new();
    let (rc, out, _) = run(&["swaymsg", "-t", "get_tree"], 5);
    if let (0, Ok(tree)) = (rc, serde_json::from_str(&out)) {
        walk(&tree, &mut to);
    }
    to
}

impl Backend {
    fn eink_set(&mut self, key: &str, val: impl Into<String>) { self.keep(&CONF, &[(key, val.into())]) }
    fn eink_flag(&mut self, key: &str, on: bool) { self.eink_set(key, if on { "on" } else { "off" }) }

    pub fn set_fluid(&mut self, v: &'static str) {
        self.eink.fluid = v;
        // (an older file has a range of its own)
        self.keep(&CONF, &[("motion", "adaptive"), ("still", "range"), ("curve", "off"), ("mmin", "gc16"), ("mmax", paint(v))].map(|(k, v)| (k, v.to_string())));
    }

    /// "off" or a pattern
    pub fn set_dither(&mut self, v: &str) {
        let (was, e) = (self.eink.dither.clone(), &mut self.eink);
        e.dither = v.into();
        let mut kv = Vec::new();
        if v != "off" && v != e.pattern {
            e.pattern = v.into();
            kv.push(("dither_pattern", v.to_string()));
        }
        if (v == "off") != (was == "off") {
            kv.push(("dither", if v == "off" { "off" } else { "on" }.into()));
        }
        self.keep(&CONF, &kv);
    }

    pub fn set_reuse(&mut self, on: bool) { self.eink.reuse = on; self.eink_flag("dizzy_reuse", on) }
    pub fn set_idle(&mut self, ms: i32) { self.eink.idle = ms; self.eink_set("idle_ms", ms.to_string()) }
    pub fn set_debounce(&mut self, ms: i32) { self.eink.debounce = ms; self.eink_set("debounce_ms", ms.to_string()) }
    pub fn set_debounce_osk(&mut self, on: bool) { self.eink.debounce_osk = on; self.eink_set("debounce_osk", if on { "1" } else { "0" }) }
    pub fn set_soft(&mut self, on: bool) { self.eink.soft = on; self.eink_set("settle", if on { "melt" } else { "gc16" }) }
    pub fn set_hammer(&mut self, on: bool) { self.eink.hammer = on; self.eink_set("hammer_top", if on { "2" } else { "0" }) }
    pub fn set_grey(&mut self, v: &'static str) { self.eink.grey = v; self.eink_set("grey", v) }
    pub fn set_pointer(&mut self, on: bool) { self.eink.pointer = on; self.eink_flag("pointer", on) }
    pub fn set_boost(&mut self, on: bool) { self.eink.boost = on; self.eink_flag("boost_run", on) }
    pub fn set_ahead(&mut self, v: &str) { self.eink.ahead = v.into(); self.eink_set("ahead", v) }

    pub fn set_payback(&mut self, on: bool) {
        self.eink.payback = on;
        if !self.demo {
            let r = CONF.unset(&PAYBACK_KEYS);
            self.saved(r);
        }
        self.eink_flag("payback", on);
    }

    pub fn set_gpu_panel(&mut self, on: bool) {
        self.eink.gpu_panel = on;
        self.root(&["gpu", "panel", if on { "on" } else { "off" }]);
    }

    /// It restarts the desktop: the first tap says what that closes, a second soon after does it.
    pub fn tap_gpu_desk(&mut self) {
        if !self.eink.armed() {
            (self.eink.armed, self.eink.closes) = (Some(Instant::now()), if self.demo { vec!["firefox".into(), "foot".into()] } else { open_apps() });
            // the page says so only for as long as it is true
            return self.bg(|_| std::thread::sleep(ARMED));
        }
        let on = !self.eink.gpu_desk;
        (self.eink.gpu_desk, self.eink.armed) = (on, None);
        if on {
            self.eink.fallback.clear();
        }
        self.root(&["gpu", "sway", if on { "on" } else { "off" }]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fluidity_is_a_paint() {
        for f in ["fluid", "balanced", "clear", "calm"] {
            assert_eq!((fluid_of(paint(f)), app_fluid(&app_paint(f))), (f, Some(f)));
        }
        assert_eq!((app_fluid("a2"), app_fluid("a2_2-gc16"), app_fluid("x"), fluid_of("x")), (Some("clear"), None, None, "fluid"));
    }

    #[test]
    fn a_panel_says_what_it_has() {
        let none = Caps::parse("");
        assert!(!none.known() && none.global("mmax") && none.app("paint") && !none.page_count());
        let old = Caps::parse("backend=x\npages=on,off,N\npaint=\n");
        assert!(old.global("mmax") && !old.app("paint") && old.app("dither") && old.page_count());
        let c = Caps::parse("backend=x\n@dither=on\n@debounce_ms=0\n");
        assert!(c.global("dither") && !c.global("mmax") && c.default_of("debounce_ms").as_deref() == Some("0"));
    }

    #[test]
    fn the_desktop_needs_two_taps() {
        let mut b = Backend::new(true);
        b.tap_gpu_desk();
        assert!(b.eink.armed() && b.eink.gpu_desk);
        b.tap_gpu_desk();
        assert!(!b.eink.armed() && !b.eink.gpu_desk);
    }
}
