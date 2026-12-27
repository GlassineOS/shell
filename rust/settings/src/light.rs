// SPDX-License-Identifier: GPL-2.0-or-later
//! The front light: by hand, or managed by glassine-powerd, which follows the sun. Its values are in
//! power.conf; the light itself is set at once, with the numbers powerd computes.
use crate::backend::Backend;
use crate::power::CONF;
use crate::device::{device, Lamp};
use crate::sys::read;
use std::path::Path;

/// a managed light never goes below this: in the dark the screen must stay readable
const FLOOR: i32 = 5;

/// brightness or warmth
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of { Light, Warm }

/// Percent. The schedule goes from `min` to `max`; `off` is the person's shift of it.
#[derive(Clone, Copy, Debug)]
pub struct Level { pub now: i32, pub min: i32, pub max: i32, pub off: i32 }

#[derive(Clone, Debug)]
pub struct Light {
    pub managed: bool,
    pub b: Level,
    pub w: Level,
    /// today's sunrise and sunset in hours, and are they this place's
    pub sun: (f64, f64),
    pub located: bool,
    /// a time of day that stays: the sample's, or a tool's during its call
    fixed_hour: Option<f64>,
}

impl Default for Light {
    fn default() -> Light {
        Light { managed: false, b: Level { now: 0, min: 20, max: 80, off: 0 }, w: Level { now: 50, min: 10, max: 90, off: 0 }, sun: (7.0, 19.0), located: false, fixed_hour: None }
    }
}

/// The saved values: brightness 0 to 28 and warmth 0 to 24 on every device, but for one whose own
/// two controls say otherwise.
fn steps(of: Of) -> i32 {
    let own = match (&device().lamp, of) { (Lamp::BrCt(br, _), Of::Light) => number(br, "max_brightness"), (Lamp::BrCt(_, ct), Of::Warm) => number(ct, "max_brightness"), _ => None };
    own.unwrap_or(if of == Of::Light { 28 } else { 24 })
}

fn number(dir: &Path, file: &str) -> Option<i32> { read(dir.join(file)).parse().ok() }

/// Linux calls a scale that the eye sees as even "non-linear"
fn even(dir: &Path) -> bool { read(dir.join("scale")) == "non-linear" }

/// one backlight's own step for a saved brightness: along a curve, unless its scale is even already
fn own_step(br: i32, max: i32, even: bool) -> i32 {
    let v = br as f64 / 28.0;
    if br <= 0 { 0 } else if br >= 28 { max } else { ((max as f64 * if even { v } else { v * v }).round() as i32).max(1) }
}

/// what one backlight is at, as a saved brightness
fn is_at(dir: &Path) -> i32 {
    let v = number(dir, "brightness").unwrap_or(0) as f64 / number(dir, "max_brightness").unwrap_or(1).max(1) as f64;
    (28.0 * if even(dir) { v } else { v.sqrt() }).round() as i32
}

/// the saved brightness; nothing saved yet: what it is at
fn saved() -> i32 {
    match &device().lamp { Lamp::One(dir) if CONF.get("light_br").is_none() => is_at(dir), _ => CONF.int("light_br", 0) }
}

/// percent as a saved step, of `max`
fn step(v: i32, max: i32) -> i32 { (v as f64 * max as f64 / 100.0).round_ties_even() as i32 }

fn ten(v: i32, max: i32) -> i32 { if max == 0 { 0 } else { (v as f64 * 100.0 / max as f64 / 10.0).round_ties_even() as i32 * 10 } }

fn half_up(v: f64) -> i32 { (v + 0.5).floor() as i32 }

/// what each light gets for a saved brightness and warmth
fn values(br: i32, ct: i32) -> Vec<(&'static Path, i32)> {
    match &device().lamp {
        Lamp::Banks(warm, cool) => {
            let ct = ct.clamp(0, 24);
            let total = if br <= 0 { 0 } else if br >= 28 { 255 } else { 1 + 254 * br * br / (28 * 28) };
            vec![(warm.as_path(), total * ct / 24), (cool, total * (24 - ct) / 24)]
        }
        Lamp::BrCt(dir_br, dir_ct) => vec![(dir_ct, ct), (dir_br, br)],
        Lamp::One(dir) => vec![(dir, own_step(br, number(dir, "max_brightness").unwrap_or(1), even(dir)))],
        Lamp::None => vec![],
    }
}

fn write(br: i32, ct: i32) {
    for (dir, v) in values(br, ct) {
        if let Ok(mut f) = std::fs::OpenOptions::new().write(true).open(dir.join("brightness")) {
            let _ = std::io::Write::write_all(&mut f, format!("{v}\n").as_bytes());
        }
    }
}

/// did the lights take it?
fn lit(br: i32, ct: i32) -> bool { values(br, ct).iter().all(|(dir, v)| number(dir, "brightness") == Some(*v)) }

impl Light {
    pub fn sample() -> Light {
        let mut l = Light { managed: true, sun: (7.3, 18.95), located: true, fixed_hour: Some(20.0 + 11.0 / 60.0), ..Light::default() };
        (l.b.now, l.w.now) = (60, 100);
        l
    }

    pub fn read(&mut self) {
        let (lamp, br) = (&device().lamp, saved());
        (self.b.now, self.w.now) = (ten(br, steps(Of::Light)), ten(CONF.int("light_ct", 12), steps(Of::Warm)));
        // (glassine-powerd follows the sun with two colours only)
        self.managed = lamp.warm() && !matches!(CONF.get("light_managed").as_deref(), None | Some("" | "0"));
        for (k, l) in [("b", &mut self.b), ("w", &mut self.w)] {
            l.min = CONF.int(&format!("light_{k}_min"), l.min).clamp(0, 100);
            l.max = CONF.int(&format!("light_{k}_max"), l.max).clamp(0, 100);
            l.off = CONF.int(&format!("light_{k}_off"), 0).clamp(-50, 50);
        }
        let run = read("/run/glassine-light");
        let get = |key: &str| run.lines().filter_map(|l| l.split_once('=')).find(|l| l.0 == key).map(|l| l.1);
        let hour = |key| get(key).and_then(|v| v.trim().parse::<f64>().ok());
        (self.sun, self.located) = match (hour("sunrise"), hour("sunset")) {
            (Some(rise), Some(set)) => ((rise, set), get("located") == Some("1")),
            _ => ((7.0, 19.0), false),
        };
    }

    pub fn hour(&self) -> f64 {
        self.fixed_hour.unwrap_or_else(|| {
            let t = crate::sys::at(None, "%H %M %S");
            t.split(' ').zip([1.0, 60.0, 3600.0]).map(|(v, d)| v.parse::<f64>().unwrap_or(0.0) / d).sum()
        })
    }

    /// 0 at night, 1 by day; 90-minute fades centred on sunrise and sunset
    pub fn day(&self, x: f64) -> f64 {
        let (rise, set) = self.sun;
        ((x - (rise - 0.75)) / 1.5).clamp(0.0, 1.0) * ((set + 0.75 - x) / 1.5).clamp(0.0, 1.0)
    }

    /// the schedule's brightness and warmth at hour x
    pub fn planned(&self, x: f64) -> (i32, i32) {
        let f = self.day(x);
        (half_up(self.b.min as f64 + (self.b.max - self.b.min) as f64 * f), half_up(self.w.max as f64 - (self.w.max - self.w.min) as f64 * f))
    }

    /// what is on now
    pub fn current(&self) -> (i32, i32) {
        if !self.managed {
            return (self.b.now, self.w.now);
        }
        let (b, w) = self.planned(self.hour());
        ((b + self.b.off).clamp(0, 100).max(FLOOR), (w + self.w.off).clamp(0, 100))
    }

    /// the time of day stays what it is now
    pub fn hold(&mut self) { self.fixed_hour = Some(self.hour()) }

    /// the lowest and the highest brightness it can be set to: by hand, or as a shift of the schedule
    pub fn range(&self) -> (i32, i32) {
        if !self.managed {
            return (if device().selflit { FLOOR } else { 0 }, 100);
        }
        let b = self.planned(self.hour()).0;
        let low = (b - 50).max(FLOOR);
        (low, (b + 50).clamp(low, 100))
    }

    /// the brightness that is on, exactly (the slider shows steps of 10)
    pub fn exact(&self) -> i32 {
        let (now, max) = (self.current().0, steps(Of::Light));
        if self.managed || step(now, max) == saved() { now } else { ((saved() as f64 * 100.0 / max as f64).round() as i32).max(self.range().0) }
    }

    /// `v` as this light can be set to it: above 0 is on
    pub fn reachable(&self, v: i32) -> i32 {
        let (low, high) = self.range();
        let max = steps(Of::Light);
        let v = if !self.managed && v > 0 && step(v, max) == 0 { (100 + max - 1) / max } else { v };
        v.clamp(low, high)
    }

    /// is this the brightness it has?
    pub fn is(&self, v: i32) -> bool { if self.managed { v == self.current().0 } else { step(v, steps(Of::Light)) == saved() } }

    pub fn level(&mut self, of: Of) -> &mut Level { if of == Of::Light { &mut self.b } else { &mut self.w } }
}

impl Backend {
    fn light_now(&self) {
        if !self.demo {
            let (b, w) = self.light.current();
            write(half_up((b * steps(Of::Light)) as f64 / 100.0), half_up((w * steps(Of::Warm)) as f64 / 100.0));
        }
    }

    pub fn set_light(&mut self, of: Of, v: i32) {
        // a screen that shines by itself can't be read with its light off
        let v = if of == Of::Light && device().selflit { v.max(FLOOR) } else { v };
        self.light.level(of).now = v;
        if !self.demo {
            let (br, ct) = (step(self.light.b.now, steps(Of::Light)), step(self.light.w.now, steps(Of::Warm)));
            write(br, ct);
            let kv = [("light_br", br.to_string()), ("light_ct", ct.to_string())];
            self.keep(&CONF, if device().lamp.warm() { &kv } else { &kv[..1] });
        }
    }

    /// The brightness to exactly `v`, by hand or as a shift of the schedule: is it kept, and on?
    pub fn set_brightness(&mut self, v: i32) -> bool {
        if self.light.managed {
            let off = (v - self.light.planned(self.light.hour()).0).clamp(-50, 50);
            self.set_shift(Of::Light, off);
            let (b, w) = self.light.current();
            let at = |v: i32, of| half_up((v * steps(of)) as f64 / 100.0);
            b == v && CONF.int("light_b_off", 0) == off && lit(at(b, Of::Light), at(w, Of::Warm))
        } else {
            self.set_light(Of::Light, v);
            let (br, ct) = (step(self.light.b.now, steps(Of::Light)), step(self.light.w.now, steps(Of::Warm)));
            CONF.int("light_br", -1) == br && lit(br, ct)
        }
    }

    pub fn set_managed(&mut self, on: bool) {
        let (b, w) = self.light.current();
        self.light.managed = on;
        self.keep(&CONF, &[("light_managed", i32::from(on).to_string())]);
        if on {
            self.light_now();
        } else {
            // by hand from what is on now
            let near = |v: i32| (v as f64 / 10.0).round_ties_even() as i32 * 10;
            self.light.w.now = near(w);
            self.set_light(Of::Light, near(b));
        }
    }

    pub fn set_shift(&mut self, of: Of, v: i32) {
        self.light.level(of).off = v;
        self.light_now();
        self.keep(&CONF, &[(if of == Of::Light { "light_b_off" } else { "light_w_off" }, v.to_string())]);
    }

    pub fn set_limit(&mut self, of: Of, max: bool, v: i32) {
        let l = self.light.level(of);
        *if max { &mut l.max } else { &mut l.min } = v;
        self.light_now();
        let key = match (of, max) { (Of::Light, false) => "light_b_min", (Of::Light, true) => "light_b_max", (Of::Warm, false) => "light_w_min", _ => "light_w_max" };
        self.keep(&CONF, &[(key, v.to_string())]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_backlight_looks_even() {
        assert_eq!([0, 1, 14, 28].map(|v| own_step(v, 1000, false)), [0, 1, 250, 1000]);
        assert_eq!([0, 1, 14, 28].map(|v| own_step(v, 1000, true)), [0, 36, 500, 1000]);
        assert_eq!(own_step(1, 7, false), 1, "above 0 is on");
    }

    #[test]
    fn the_schedule_follows_the_sun() {
        let mut l = Light::sample();
        assert_eq!((l.planned(0.0), l.planned(12.0), l.planned(7.3)), ((20, 90), (80, 10), (50, 50)));
        l.b.off = -50;
        assert_eq!(l.current(), (FLOOR, 90));
    }
}
