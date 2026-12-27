// SPDX-License-Identifier: GPL-2.0-or-later
//! The default ink of the pen: eink.conf's @pen... (the panel daemon previews with it), and the
//! painter of a finished stroke. It has the daemon's numbers (epd-penstyle.c), as
//! glassine_ui.penstyle has, so that what is shown here is what a stroke will be.
use crate::backend::Backend;
use crate::css::{color, Rgba};
use crate::eink::CONF;
use cairo::{Antialias, Context, Filter, Format, ImageSurface, SurfacePattern};
use glassine_text::{m, number, tr};
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Pen, Brush, Charcoal, Calligraphy }

pub const KINDS: [(Kind, &str, &str); 4] = [(Kind::Pen, "pen", m!("Pen")), (Kind::Brush, "brush", m!("Brush")), (Kind::Charcoal, "charcoal", m!("Charcoal")), (Kind::Calligraphy, "calligraphy", m!("Calligraphy"))];

/// one of its numbers
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Num { Width, Soft, Density, Nib, Angle }

/// width: mm at full pressure; soft, density, nib: percent; angle: the nib's slope on the page,
/// degrees from horizontal, rising to the right
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pen { pub kind: Kind, pub width: f64, pub soft: f64, pub density: f64, pub nib: f64, pub angle: f64 }

impl Default for Pen {
    fn default() -> Pen { Pen { kind: Kind::Pen, width: 0.8, soft: 50.0, density: 100.0, nib: 35.0, angle: 45.0 } }
}

const NUMS: [(Num, &str, f64, f64); 5] = [(Num::Width, "pen_width", 0.3, 3.0), (Num::Soft, "pen_soft", 0.0, 100.0), (Num::Density, "pen_density", 20.0, 100.0),
    (Num::Nib, "pen_nib", 10.0, 100.0), (Num::Angle, "pen_angle", 0.0, 180.0)];

impl Pen {
    fn num(&mut self, n: Num) -> &mut f64 {
        match n { Num::Width => &mut self.width, Num::Soft => &mut self.soft, Num::Density => &mut self.density, Num::Nib => &mut self.nib, Num::Angle => &mut self.angle }
    }

    /// what is missing or damaged has its default
    pub fn of(get: impl Fn(&str) -> Option<String>) -> Pen {
        let mut p = Pen::default();
        if let Some(k) = get("pen").and_then(|v| KINDS.iter().find(|k| k.1 == v)) {
            p.kind = k.0;
        }
        for (n, key, lo, hi) in NUMS {
            if let Some(v) = get(key).and_then(|v| v.parse::<f64>().ok()).filter(|v| !v.is_nan()) {
                let v = v.clamp(lo, hi);
                *p.num(n) = if n == Num::Width { (v * 100.0).round_ties_even() / 100.0 } else { v.round_ties_even() };
            }
        }
        p
    }

    pub fn word(&self) -> &'static str { tr(KINDS.iter().find(|k| k.0 == self.kind).map_or("", |k| k.2)) }
    pub fn summary(&self) -> String { format!("{} · {} mm", self.word(), number(self.width, 1)) }
}

impl Backend {
    fn keep_pen(&mut self, more: Option<(&str, f64)>) {
        let kind = KINDS.iter().find(|k| k.0 == self.pen.kind).map_or("pen", |k| k.1);
        let mut kv = vec![("pen", kind.to_string())];
        // "0.8", "50"
        kv.extend(more.map(|(k, v)| (k, format!("{v}"))));
        self.keep(&CONF, &kv);
    }
    /// for the pictures: brush, or width=1.4
    pub fn sample_pen(&mut self, key: &str, v: &str) {
        let key = if key == "kind" { "pen".into() } else { format!("pen_{key}") };
        let p = self.pen;
        let kind = KINDS.iter().find(|k| k.0 == p.kind).map_or("", |k| k.1);
        self.pen = Pen::of(|k| if k == key { Some(v.into()) } else if k == "pen" { Some(kind.into()) } else { NUMS.iter().find(|n| n.1 == k).map(|n| p.clone().num(n.0).to_string()) });
    }
    pub fn set_pen_kind(&mut self, k: Kind) {
        self.pen.kind = k;
        self.keep_pen(None);
    }
    /// the first change also names the kind
    pub fn set_pen(&mut self, n: Num, v: f64) {
        *self.pen.num(n) = v;
        self.keep_pen(NUMS.iter().find(|x| x.0 == n).map(|x| (x.1, v)));
    }
}

// ---- a stroke ----

/// where the pen was, and how firmly (0..1)
pub type Point = (f64, f64, f64);

/// a brush's taper, in widths of path, and the size it starts at
const TAPER: f64 = 2.5;
const FLOOR: f64 = 0.1;
/// charcoal's masks: S x S px, V of them
const S: usize = 32;
const V: usize = 8;
const SEED: u32 = 0x2545_F491;
const CHARCOAL_SPACING: f64 = 0.2;

/// a dab at no and at full pressure (px), the distance between two (in diameters), a nib's thickness and slope
struct Shape { min: f64, max: f64, spacing: f64, taper: f64, thin: f64, angle: f64 }

fn shape(p: &Pen, ppm: f64) -> Shape {
    let w = (p.width * ppm).clamp(1.0, 60.0 * (ppm / 9.0).max(1.0));
    let round = Shape { min: w, max: w, spacing: 0.25, taper: 0.0, thin: 1.0, angle: 0.0 };
    match p.kind {
        Kind::Pen => Shape { min: (w * 3.0 / 7.0).clamp(1.0, w), ..round },
        Kind::Brush => Shape { min: (w / 7.0).max(1.5), spacing: 0.1, taper: TAPER, ..round },
        Kind::Charcoal => Shape { min: (w * 0.35).max(1.5), spacing: CHARCOAL_SPACING, ..round },
        Kind::Calligraphy => {
            let thin = (p.nib / 100.0).clamp(0.1, 1.0);
            Shape { min: w * 0.8, spacing: (0.2 * thin).clamp(0.04, 0.25), thin, angle: p.angle, ..round }
        }
    }
}

/// the size at u, the distance run as a part of the taper
fn gain(u: f64) -> f64 { FLOOR + (1.0 - FLOOR) * (1.0 - (1.0 - u.clamp(0.0, 1.0)).powi(2)) }

/// The dabs along the path: x, y, diameter. `done`: the stroke has its end, which tapers too; one
/// shorter than two tapers does so over half its length.
fn dabs(p: &Pen, ppm: f64, pts: &[Point], done: bool) -> Vec<Point> {
    let s = shape(p, ppm);
    let Some(&(mut x0, mut y0, p0)) = pts.first() else { return Vec::new() };
    let far = |a: Point, b: Point| (b.0 - a.0).hypot(b.1 - a.1);
    let total: f64 = pts.windows(2).map(|w| far(w[0], w[1])).sum();
    let mut tl = s.taper * s.max;
    if done && tl > 0.0 && total < 2.0 * tl {
        tl = total / 2.0;
    }
    let size = |pr: f64, run: f64| {
        let d = s.min + (s.max - s.min) * pr.clamp(0.0, 1.0);
        let g = if tl <= 0.0 { 1.0 } else if done { gain(run / tl).min(gain((total - run) / tl)) } else { gain(run / tl) };
        (d * g).max(0.5)
    };
    let mut out = vec![(x0, y0, size(p0, 0.0))];
    let (mut run, mut carry) = (0.0, 0.0);
    for &(x1, y1, p1) in &pts[1..] {
        let seg = (x1 - x0).hypot(y1 - y0);
        if seg <= 0.0 {
            continue;
        }
        let step = (s.spacing * (s.min + (s.max - s.min) * p1.clamp(0.0, 1.0))).max(1.0);
        let mut pos = step - carry;
        while pos <= seg {
            let f = pos / seg;
            out.push((x0 + (x1 - x0) * f, y0 + (y1 - y0) * f, size(p1, run + pos)));
            pos += step;
        }
        carry = seg - (pos - step);
        run += seg;
        (x0, y0) = (x1, y1);
    }
    let last = out[out.len() - 1];
    if done && pts.len() > 1 && (x0, y0) != (last.0, last.1) {
        out.push((x0, y0, size(pts[pts.len() - 1].2, total)));
    }
    out
}

fn xorshift(x: &mut u32) -> u32 {
    *x ^= *x << 13;
    *x ^= *x >> 17;
    *x ^= *x << 5;
    *x
}

fn edge(r: f64, soft: f64) -> f64 {
    let rc = 1.0 - 0.85 * soft;
    if r <= rc { 1.0 } else if r >= 1.0 { 0.0 } else { (1.0 - r) / (1.0 - rc) }
}

/// how likely a pixel of a dab is ink, for this density in the middle of a line
fn likely(density: f64, soft: f64) -> f64 {
    if density >= 0.999 {
        return 1.0;
    }
    let n = (1.0 / CHARCOAL_SPACING + 0.5) as i32;
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..30 {
        let pd = (lo + hi) / 2.0;
        let none: f64 = (0..n).map(|i| 1.0 - pd * edge(((i as f64 + 0.5) / n as f64 * 2.0 - 1.0).abs(), soft)).product();
        if 1.0 - none < density { lo = pd } else { hi = pd }
    }
    (lo + hi) / 2.0
}

/// charcoal's masks, each pixel ink or not
fn grain(pd: f64, soft: f64) -> Vec<Vec<u8>> {
    let mut x = SEED;
    let at = |i: usize| (i as f64 + 0.5) / S as f64 * 2.0 - 1.0;
    (0..V).map(|_| (0..S * S).map(|i| {
        let r = at(i % S).hypot(at(i / S));
        let q = (xorshift(&mut x) >> 8) as f64 / 16777216.0;
        if r < 1.0 && q < pd * edge(r, soft) { 255 } else { 0 }
    }).collect()).collect()
}

fn masks(p: &Pen) -> Option<Vec<SurfacePattern>> {
    let (density, soft) = (p.density / 100.0, p.soft / 100.0);
    grain(likely(density, soft), soft).iter().map(|m| {
        let mut s = ImageSurface::create(Format::A8, S as i32, S as i32).ok()?;
        let stride = s.stride() as usize;
        let mut to = s.data().ok()?;
        for (j, row) in m.chunks(S).enumerate() {
            to[j * stride..j * stride + S].copy_from_slice(row);
        }
        drop(to);
        let pat = SurfacePattern::create(&s);
        pat.set_filter(Filter::Nearest);
        Some(pat)
    }).collect()
}

/// draws one stroke; ppm: the context's units per mm. Like the panel's preview every pixel is ink or paper.
pub fn stroke(cr: &Context, p: &Pen, ppm: f64, pts: &[Point], ink: Rgba, done: bool) -> Result<(), cairo::Error> {
    let s = shape(p, ppm);
    let (cx0, cy0, cx1, cy1) = cr.clip_extents()?;
    cr.save()?;
    cr.set_source_rgb(ink.0, ink.1, ink.2);
    cr.set_antialias(Antialias::None);
    let grain = if p.kind == Kind::Charcoal { masks(p) } else { None };
    let mut seed = SEED;
    for (x, y, d) in dabs(p, ppm, pts, done) {
        let r = d / 2.0;
        if x + r < cx0 || x - r > cx1 || y + r < cy0 || y - r > cy1 {
            continue;
        }
        if let Some(m) = &grain {
            cr.save()?;
            cr.translate(x - r, y - r);
            cr.scale(d / S as f64, d / S as f64);
            cr.mask(&m[xorshift(&mut seed) as usize % V])?;
            cr.restore()?;
        } else if s.thin < 0.9999 {
            cr.save()?;
            cr.translate(x, y);
            cr.rotate(-s.angle.to_radians());
            cr.scale(1.0, s.thin);
            cr.arc(0.0, 0.0, r, 0.0, TAU);
            cr.fill()?;
            cr.restore()?;
        } else {
            cr.arc(x, y, r, 0.0, TAU);
            cr.fill()?;
        }
    }
    cr.restore()
}

/// the sample: a wave and a half, so that the direction takes every slope; light, firm, lighter
pub fn sample(x0: f64, x1: f64, cy: f64, amp: f64) -> Vec<Point> {
    (0..=240).map(|i| {
        let t = i as f64 / 240.0;
        (x0 + (x1 - x0) * i as f64 / 240.0, cy - amp * (3.0 * PI * i as f64 / 240.0).sin(), 0.2 + 0.8 * (PI * t).sin().max(0.0).powf(0.8))
    }).collect()
}

// ---- the page's area to try it in ----

/// What is written there while the page is open, in design px of the area. Kept nowhere.
#[derive(Default)]
pub struct TryOut {
    pub strokes: Vec<Vec<Point>>,
    /// the last one is not lifted yet
    pub live: bool,
    /// the area on the page as last drawn, design px of the window
    pub rect: Option<(f64, f64, f64, f64)>,
    pub ppm: f64,
    /// the lifted strokes as a picture: for how many, which pen and size
    layer: Option<(usize, Pen, (i32, i32), ImageSurface)>,
    /// the area as the page has it, without strokes
    empty: Option<ImageSurface>,
}

impl TryOut {
    pub fn clear(&mut self) { (self.strokes, self.live, self.layer) = (Vec::new(), false, None) }
    pub fn leave(&mut self) { *self = TryOut::default() }

    pub fn down(&mut self, p: Point) {
        self.strokes.push(vec![p]);
        self.live = true;
    }
    pub fn moved(&mut self, p: Point) {
        if let Some(s) = self.strokes.last_mut().filter(|_| self.live) {
            s.push(p);
        }
    }
    /// lifted: drawn again with its end tapered
    pub fn up(&mut self) { self.live = false }

    /// Draws the strokes. `n`: the surface's device scale; `again`: over a picture that has some
    /// already, so the empty area is put back first. Lifted strokes are drawn once and kept as a
    /// picture: writing stays quick.
    pub fn draw(&mut self, cr: &Context, pen: &Pen, ink: &str, n: f64, again: bool) -> Result<(), cairo::Error> {
        let (Some((x, y, w, h)), Some(ink)) = (self.rect, color(ink)) else { return Ok(()) };
        // on whole device pixels; f: device px per design px
        let f = n * cr.matrix().xx();
        let (px, py, size) = ((x * f).round(), (y * f).round(), ((w * f).round() as i32, (h * f).round() as i32));
        let (ox, oy) = (px / f, py / f);
        if size.0 <= 0 || size.1 <= 0 {
            return Ok(());
        }
        let copy = |to: &Context, from: &cairo::Surface, x: f64, y: f64| {
            to.set_source_surface(from, x / n, y / n)?;
            to.source().set_filter(Filter::Nearest);
            to.rectangle(x.max(0.0) / n, y.max(0.0) / n, size.0 as f64 / n, size.1 as f64 / n);
            to.fill()
        };
        if let (true, Some(e)) = (again, &self.empty) {
            cr.save()?;
            cr.identity_matrix();
            copy(cr, e, px, py)?;
            cr.restore()?;
        } else {
            let e = ImageSurface::create(Format::Rgb24, size.0, size.1)?;
            e.set_device_scale(n, n);
            copy(&Context::new(&e)?, &cr.target(), -px, -py)?;
            self.empty = Some(e);
        }
        let n = self.strokes.len() - usize::from(self.live && !self.strokes.is_empty());
        let from = match &self.layer {
            Some((k, p, s, _)) if *k <= n && p == pen && *s == size => *k,
            _ => {
                self.layer = Some((0, *pen, size, ImageSurface::create(Format::ARgb32, size.0, size.1)?));
                0
            }
        };
        let Some((k, _, _, layer)) = &mut self.layer else { return Ok(()) };
        if from < n {
            let c = Context::new(&*layer)?;
            c.scale(f, f);
            for s in &self.strokes[from..n] {
                stroke(&c, pen, self.ppm, s, ink, true)?;
            }
            *k = n;
        }
        cr.save()?;
        cr.translate(ox, oy);
        cr.rectangle(0.0, 0.0, size.0 as f64 / f, size.1 as f64 / f);
        cr.clip();
        cr.save()?;
        cr.scale(1.0 / f, 1.0 / f);
        cr.set_source_surface(&*layer, 0.0, 0.0)?;
        cr.source().set_filter(Filter::Nearest);
        cr.paint()?;
        cr.restore()?;
        if let Some(s) = self.strokes.get(n) {
            stroke(cr, pen, self.ppm, s, ink, false)?;
        }
        cr.restore()
    }

    /// a made-up hand for the pictures: a loop, a zigzag, a long stroke
    pub fn scribble(&mut self) {
        let Some((_, _, w, h)) = self.rect else { return };
        let i = |n: i32| (0..n).map(f64::from);
        self.strokes = vec![
            i(41).map(|a| (w * 0.08 + 22.0 * (a / 20.0 * TAU).cos() + a * 1.9, h * 0.35 - 18.0 * (a / 20.0 * TAU).sin(), 0.3 + 0.6 * (PI * a / 40.0).sin().max(0.0).powf(0.7))).collect(),
            i(25).map(|a| (w * 0.4 + a * w * 0.2 / 24.0, h * 0.35 + (if (a as i32 / 4) % 2 == 0 { 16.0 } else { -16.0 }) * ((a % 4.0) / 3.0 - 0.5) * 2.0, 0.35 + 0.5 * (PI * a / 24.0).sin())).collect(),
            i(81).map(|a| (w * 0.08 + w * 0.84 * a / 80.0, h * 0.74 + 12.0 * (a / 80.0 * 2.0 * TAU).sin(), 0.15 + 0.85 * (PI * a / 80.0).sin().max(0.0).powf(0.8))).collect(),
        ];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_read_with_its_limits() {
        let p = Pen::of(|k| Some(match k { "pen" => "brush", "pen_width" => "9", "pen_soft" => "x", "pen_nib" => "33.6", _ => return None }.into()));
        assert_eq!(p, Pen { kind: Kind::Brush, width: 3.0, nib: 34.0, ..Pen::default() });
        assert_eq!(p.summary(), "Brush · 3.0 mm");
    }

    #[test]
    fn a_brush_tapers_at_both_ends() {
        let p = Pen { kind: Kind::Brush, width: 2.0, ..Pen::default() };
        let pts: Vec<Point> = (0..=100).map(|i| (i as f64 * 3.0, 0.0, 1.0)).collect();
        let (live, done) = (dabs(&p, 4.5, &pts, false), dabs(&p, 4.5, &pts, true));
        assert!(live[0].2 < 2.0 && live[live.len() - 1].2 == 9.0);
        assert!(done[done.len() - 1].2 < 2.0 && done.iter().any(|d| d.2 == 9.0));
    }

    #[test]
    fn an_area_forgets_what_was_written() {
        let mut t = TryOut::default();
        t.down((1.0, 1.0, 0.5));
        t.moved((2.0, 2.0, 0.5));
        t.up();
        t.moved((3.0, 3.0, 0.5));
        assert_eq!((t.strokes.len(), t.strokes[0].len()), (1, 2));
        t.leave();
        assert!(t.strokes.is_empty());
    }

    #[test]
    fn damaged_and_too_much() {
        let of = |t: &str| Pen::of(|k| t.split(' ').filter_map(|l| l.split_once('=')).find(|l| l.0 == k).map(|l| l.1.to_string()));
        assert_eq!([of(""), of("pen=chisel pen_width=wide pen_angle= pen_nib=nan")], [Pen::default(); 2]);
        assert_eq!(of("pen_width=99 pen_soft=-5 pen_angle=720 pen_nib=1 pen_density=3"), Pen { width: 3.0, soft: 0.0, angle: 180.0, nib: 10.0, density: 20.0, ..Pen::default() });
        assert_eq!(of("pen=calligraphy pen_width=1.2 pen_nib=20 pen_angle=130 pen_soft=80"), Pen { kind: Kind::Calligraphy, width: 1.2, soft: 80.0, density: 100.0, nib: 20.0, angle: 130.0 });
    }

    /// (the panel daemon's numbers, epd-penstyle.c, at 9 px per mm)
    #[test]
    fn the_shapes() {
        let s = |kind: Kind, width: f64, nib: f64| shape(&Pen { kind, width, nib, ..Pen::default() }, 9.0);
        let r = |v: f64| (v * 100.0).round() / 100.0;
        let p = s(Kind::Pen, 0.8, 35.0);
        assert_eq!((r(p.min), r(p.max)), (3.09, 7.2));
        let b = s(Kind::Brush, 1.5, 35.0);
        assert_eq!((b.taper, r(b.min)), (2.5, 1.93));
        assert_eq!(s(Kind::Charcoal, 0.8, 35.0).taper, 0.0);
        let c = s(Kind::Calligraphy, 0.8, 20.0);
        assert_eq!((c.thin, r(c.spacing)), (0.2, 0.04));
    }
}
