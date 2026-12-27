// SPDX-License-Identifier: GPL-2.0-or-later
//! The design's CSS values on cairo and pango: boxes, rules, fills, text and icons, call for call
//! what GlassineOS/ui's Python drawing (`glassine_ui.paint`) does, so that a page is the same
//! picture. Ornaments, hand-drawn lines and icon files come from libglassine-ui.
use crate::theme::ICONS;
use cairo::{Context, FillRule, Format, ImageSurface, LineCap};
use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

pub type Rgba = (f64, f64, f64, f64);

mod hand {
    use std::os::raw::{c_double, c_void};
    // glassine-ui-hand.h: "these four are called by name, their arguments stay as they are"
    #[link(name = "glassine-ui")]
    extern "C" {
        pub fn ui_hand_seed(x: c_double, w: c_double, h: c_double) -> u32;
        pub fn ui_hand_outline(cr: *mut c_void, x: c_double, y: c_double, w: c_double, h: c_double, r: *const c_double, lw: c_double, seed: u32);
        pub fn ui_hand_line(cr: *mut c_void, x: c_double, y: c_double, w: c_double, lw: c_double, seed: u32);
        pub fn ui_hand_squiggle(cr: *mut c_void, x: c_double, y: c_double, w: c_double, lw: c_double, seed: u32);
    }
}

// ---- values ----

/// the voices, in the colours of this machine's screen
pub fn themes() -> &'static [crate::theme::Theme] { if glassine_ui::scheme() == "paper" { crate::theme::PAPER } else { crate::theme::EINK } }
pub fn theme(name: &str) -> &'static crate::theme::Theme { themes().iter().find(|t| t.name == name).unwrap_or(&themes()[0]) }

pub fn color(s: &str) -> Option<Rgba> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('#') {
        let h: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.into() };
        let v = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).map(|x| x as f64 / 255.0);
        return Some((v(0)?, v(2)?, v(4)?, if h.len() == 8 { v(6)? } else { 1.0 }));
    }
    let p = s.strip_prefix("rgba(").or_else(|| s.strip_prefix("rgb("))?.strip_suffix(')')?;
    let p: Vec<f64> = p.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (p.len() >= 3).then(|| (p[0] / 255.0, p[1] / 255.0, p[2] / 255.0, p.get(3).copied().unwrap_or(1.0)))
}

pub fn px(s: &str) -> f64 {
    let s = s.trim();
    s.strip_suffix("px").unwrap_or(s).parse().unwrap_or(0.0)
}

fn radii(s: &str, w: f64, h: f64) -> [f64; 4] {
    let m = w.min(h);
    let v: Vec<f64> = s.split_whitespace().map(|p| p.strip_suffix('%').map_or_else(|| px(p), |q| q.parse::<f64>().unwrap_or(0.0) / 100.0 * m)).collect();
    let r = match v[..] {
        [] => [0.0; 4],
        [a] => [a; 4],
        [a, b] => [a, b, a, b],
        [a, b, c] => [a, b, c, b],
        [a, b, c, d, ..] => [a, b, c, d],
    };
    r.map(|x| x.min(m / 2.0))
}

#[derive(Clone, Copy, PartialEq)]
enum Ring { Outer, Inset, Pencil }

/// a box-shadow list, first on top: (kind, x, y, spread, colour)
fn shadows(s: &str) -> Vec<(Ring, f64, f64, f64, Option<Rgba>)> {
    let (mut parts, mut depth, mut from) = (Vec::new(), 0, 0);
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&s[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&s[from..]);
    let mut out = Vec::new();
    for p in parts {
        let mut p = p.trim();
        if p.is_empty() || p == "none" {
            continue;
        }
        let mut kind = Ring::Outer;
        if let Some(q) = p.strip_prefix("inset") {
            (kind, p) = (Ring::Inset, q.trim());
            if let Some(q) = p.strip_prefix("pencil") {
                (kind, p) = (Ring::Pencil, q.trim());
            }
        }
        let at = p.find('#').or_else(|| p.find("rgb")).unwrap_or(p.len());
        let n: Vec<f64> = p[..at].split_whitespace().map(px).collect();
        let g = |i: usize| n.get(i).copied().unwrap_or(0.0);
        out.push((kind, g(0), g(1), g(3), color(if at < p.len() { &p[at..] } else { "#000" })));
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
enum Line { Solid, Dashed, Dotted, Double, Wavy, Pencil }

/// "1.5px solid #111": (width, style, colour)
fn border(s: &str) -> Option<(f64, Line, Rgba)> {
    let s = s.trim();
    if s.is_empty() || s == "none" {
        return None;
    }
    let (mut w, mut style, mut col) = (1.0, Line::Solid, "#000");
    for p in s.split_whitespace() {
        match p {
            "solid" => style = Line::Solid,
            "dashed" => style = Line::Dashed,
            "dotted" => style = Line::Dotted,
            "double" => style = Line::Double,
            "wavy" => style = Line::Wavy,
            "pencil" => style = Line::Pencil,
            _ if p.ends_with("px") || p.parse::<f64>().is_ok() => w = px(p),
            _ => col = p,
        }
    }
    Some((w, style, color(col)?))
}

/// the width of a border (0: none)
pub fn border_w(s: &str) -> f64 {
    border(s).map_or(0.0, |b| b.0)
}

pub fn ls_em(s: &str) -> f64 {
    s.trim().strip_suffix("em").and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

/// A CSS font shorthand, taken apart. Design px: the size it is drawn at follows the text size.
#[derive(Clone, Debug)]
struct FontSpec { italic: bool, weight: i32, px: f64, lh: Option<f64>, family: String }

fn spec(f: &str) -> FontSpec {
    let mut s = FontSpec { italic: false, weight: 400, px: 0.0, lh: None, family: String::new() };
    let mut rest = f.trim();
    while let Some((w, r)) = rest.split_once(char::is_whitespace) {
        rest = r.trim_start();
        if w == "italic" {
            s.italic = true;
        } else if let Some((size, tail)) = w.split_once("px") {
            s.px = size.parse().unwrap_or(0.0);
            s.lh = tail.strip_prefix('/').and_then(|l| match l.strip_suffix("px") {
                Some(l) => l.parse::<f64>().ok().map(|v| v / s.px),
                None => l.parse().ok(),
            });
            break;
        } else {
            s.weight = w.parse().unwrap_or(400);
        }
    }
    s.family = rest.split(',').next().unwrap_or("").trim().trim_matches(['\'', '"']).to_string();
    s
}

/// the CSS font f at another size
pub fn font_at(f: &str, size: &str) -> String {
    let Some(e) = f.find("px") else { return f.into() };
    let b = f[..e].rfind(|c: char| !c.is_ascii_digit() && c != '.').map_or(0, |i| i + 1);
    format!("{}{}{}", &f[..b], size, &f[e + 2..])
}

/// a number as the design's strings hold it: six digits
pub fn six(v: f64) -> f64 { format!("{v:.5e}").parse().unwrap_or(v) }

pub fn font_px(f: &str) -> f64 { spec(f).px }

/// the size f is drawn at, with the text size
pub fn drawn_px(f: &str) -> f64 { glassine_ui::grown_px(spec(f).px) }

pub fn font_lh(f: &str) -> Option<f64> { spec(f).lh }

/// the CSS font f at p px, without its line height
pub fn font_only(f: &str, p: f64) -> String {
    let Some(e) = f.find("px") else { return f.into() };
    let to = f[e..].find(' ').map_or(f.len(), |i| e + i);
    font_at(&format!("{}{}", &f[..e + 2], &f[to..]), &format!("{}px", six(p)))
}

/// the height of a box h high that holds a line of text in f, at the text size
pub fn gh(h: f64, f: &str) -> f64 {
    let s = spec(f);
    let g = h + s.lh.filter(|l| *l > 0.0).unwrap_or(1.0) * (glassine_ui::grown_px(s.px) - s.px);
    if g <= h { h } else { g.ceil() }
}

/// the width of a box w wide of which tw holds text in f, at the text size
pub fn gw(w: f64, f: &str, tw: f64) -> f64 {
    let p = spec(f).px;
    let g = if p > 0.0 { glassine_ui::grown_px(p) / p } else { 1.0 };
    if g <= 1.0 { w } else { (w + tw * (g - 1.0)).ceil() }
}

// ---- device pixels ----

#[derive(Clone, Copy)]
struct Snap { s: f64, tx: f64, ty: f64 }

fn device_scale(cr: &Context) -> (f64, f64) {
    cr.target().device_scale()
}

/// device px = logical px x s + t; None at a whole scale (values are drawn as given)
fn snap(cr: &Context) -> Option<Snap> {
    let m = cr.matrix();
    let (dx, dy) = device_scale(cr);
    if m.xy() != 0.0 || m.yx() != 0.0 || m.xx() <= 0.0 || m.xx() != m.yy() || dx != dy || dx <= 0.0 {
        return None;
    }
    let s = m.xx() * dx;
    ((s - (s + 0.5).floor()).abs() > 1e-6).then(|| Snap { s, tx: m.x0() * dx, ty: m.y0() * dy })
}

impl Snap {
    fn x(&self, x: f64) -> f64 { ((x * self.s + self.tx + 0.5).floor() - self.tx) / self.s }
    fn y(&self, y: f64) -> f64 { ((y * self.s + self.ty + 0.5).floor() - self.ty) / self.s }
    fn len(&self, v: f64) -> f64 {
        if v == 0.0 { 0.0 } else { ((v.abs() * self.s + 0.5).floor().max(1.0) / self.s).copysign(v) }
    }
    fn rect(&self, x: f64, y: f64, w: f64, h: f64) -> (f64, f64, f64, f64) {
        let (x0, mut x1, y0, mut y1) = (self.x(x), self.x(x + w), self.y(y), self.y(y + h));
        if w > 0.0 && x1 - x0 < 0.5 / self.s {
            x1 = x0 + 1.0 / self.s;
        }
        if h > 0.0 && y1 - y0 < 0.5 / self.s {
            y1 = y0 + 1.0 / self.s;
        }
        (x0, y0, x1 - x0, y1 - y0)
    }
}

// ---- shapes ----

fn src(cr: &Context, c: Rgba) {
    cr.set_source_rgba(c.0, c.1, c.2, c.3);
}

pub fn rrect(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: [f64; 4]) {
    let c = |v: f64| if w > 0.0 && h > 0.0 { v.min(w / 2.0).min(h / 2.0).max(0.0) } else { 0.0 };
    let [tl, tr, br, bl] = r.map(c);
    cr.new_sub_path();
    cr.move_to(x + tl, y);
    cr.line_to(x + w - tr, y);
    if tr != 0.0 { cr.arc(x + w - tr, y + tr, tr, -PI / 2.0, 0.0); }
    cr.line_to(x + w, y + h - br);
    if br != 0.0 { cr.arc(x + w - br, y + h - br, br, 0.0, PI / 2.0); }
    cr.line_to(x + bl, y + h);
    if bl != 0.0 { cr.arc(x + bl, y + h - bl, bl, PI / 2.0, PI); }
    cr.line_to(x, y + tl);
    if tl != 0.0 { cr.arc(x + tl, y + tl, tl, PI, 1.5 * PI); }
    cr.close_path();
}

fn grow(r: [f64; 4], d: f64) -> [f64; 4] {
    r.map(|v| if v > 0.0 { (v + d).max(0.0) } else { 0.0 })
}

fn raw(cr: &Context) -> *mut std::os::raw::c_void {
    cr.to_raw_none() as *mut _
}

#[allow(clippy::too_many_arguments)]
fn pencil(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: [f64; 4], lw: f64) {
    // SAFETY: a live cairo context and four radii
    unsafe { hand::ui_hand_outline(raw(cr), x, y, w, h, r.as_ptr(), lw, hand::ui_hand_seed(x, w, h)) }
}

fn dash(cr: &Context, style: Line, w: f64) {
    match style {
        Line::Dashed => cr.set_dash(&[3.0 * w, 3.0 * w], 0.0),
        Line::Dotted => {
            cr.set_line_cap(LineCap::Round);
            cr.set_dash(&[0.0, 2.0 * w + 1.0], 0.0)
        }
        _ => {
            cr.set_line_cap(LineCap::Butt);
            cr.set_dash(&[], 0.0)
        }
    }
}

/// a CSS element: outer shadows, background, inset shadows, border ("" = none of it)
#[allow(clippy::too_many_arguments)]
pub fn boxed(cr: &Context, x: f64, y: f64, w: f64, h: f64, radius: &str, bg: &str, shadow: &str, bd: &str) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let n = snap(cr);
    let (x, y, w, h) = n.map_or((x, y, w, h), |n| n.rect(x, y, w, h));
    let r = radii(radius, w, h);
    let l = |v: f64| n.map_or(v, |n| n.len(v));
    let sh: Vec<_> = shadows(shadow).into_iter().map(|(k, dx, dy, sp, c)| (k, l(dx), l(dy), l(sp), c)).collect();
    for &(k, dx, dy, sp, c) in sh.iter().rev() {
        let (Ring::Outer, Some(c)) = (k, c) else { continue };
        src(cr, c);
        rrect(cr, x + dx - sp, y + dy - sp, w + 2.0 * sp, h + 2.0 * sp, grow(r, sp));
        let _ = cr.fill();
    }
    if let Some(c) = color(bg) {
        src(cr, c);
        rrect(cr, x, y, w, h, r);
        let _ = cr.fill();
    }
    if sh.iter().any(|s| s.0 != Ring::Outer && s.4.is_some()) {
        let _ = cr.save();
        rrect(cr, x, y, w, h, r);
        cr.clip();
        for &(k, dx, dy, sp, c) in sh.iter().rev() {
            let (Ring::Inset, Some(c)) = (k, c) else { continue };
            src(cr, c);
            cr.set_fill_rule(FillRule::EvenOdd);
            rrect(cr, x - 50.0, y - 50.0, w + 100.0, h + 100.0, [0.0; 4]);
            rrect(cr, x + dx + sp, y + dy + sp, w - 2.0 * sp, h - 2.0 * sp, grow(r, -sp));
            let _ = cr.fill();
        }
        let _ = cr.restore();
        for &(k, _, _, sp, c) in sh.iter().rev() {
            if let (Ring::Pencil, Some(c)) = (k, c) {
                src(cr, c);
                pencil(cr, x, y, w, h, r, sp);
            }
        }
    }
    let Some((bw, style, c)) = border(bd) else { return };
    let _ = cr.save();
    src(cr, c);
    let bw = l(bw);
    match style {
        Line::Pencil => pencil(cr, x, y, w, h, r, bw),
        Line::Double => {
            let t = n.map_or((bw / 3.0).round_ties_even().max(1.0), |n| n.len(bw / 3.0));
            for i in [0.0, bw - t] {
                cr.set_line_width(t);
                rrect(cr, x + i + t / 2.0, y + i + t / 2.0, w - 2.0 * i - t, h - 2.0 * i - t, grow(r, -i - t / 2.0));
                let _ = cr.stroke();
            }
        }
        _ => {
            cr.set_line_width(bw);
            dash(cr, style, bw);
            rrect(cr, x + bw / 2.0, y + bw / 2.0, w - bw, h - bw, grow(r, -bw / 2.0));
            let _ = cr.stroke();
        }
    }
    let _ = cr.restore();
}

/// a border-bottom whose lower edge is at y
pub fn rule(cr: &Context, x: f64, y: f64, w: f64, bd: &str) {
    let Some((bw, style, c)) = border(bd) else { return };
    src(cr, c);
    let n = snap(cr);
    let (mut x, mut y, mut w, mut bw) = (x, y, w, bw);
    if let Some(n) = n {
        let x1 = n.x(x + w);
        (x, y, bw) = (n.x(x), n.y(y), n.len(bw));
        w = if w > 0.0 { (x1 - x).max(1.0 / n.s) } else { w };
    }
    match style {
        Line::Double => {
            let t = n.map_or((bw / 3.0).round_ties_even().max(1.0), |n| n.len(bw / 3.0));
            cr.rectangle(x, y - bw, w, t);
            cr.rectangle(x, y - t, w, t);
            let _ = cr.fill();
        }
        Line::Solid => {
            cr.rectangle(x, y - bw, w, bw);
            let _ = cr.fill();
        }
        Line::Wavy | Line::Pencil => {
            if w > 0.0 {
                // SAFETY: a live cairo context
                unsafe {
                    let s = hand::ui_hand_seed(x, w, bw);
                    if style == Line::Wavy {
                        hand::ui_hand_squiggle(raw(cr), x, y - bw / 2.0, w, bw, s)
                    } else {
                        hand::ui_hand_line(raw(cr), x, y - bw / 2.0, w, bw, s)
                    }
                }
            }
        }
        Line::Dashed | Line::Dotted => {
            let _ = cr.save();
            cr.set_line_width(bw);
            dash(cr, style, bw);
            cr.move_to(x + if style == Line::Dotted { bw / 2.0 } else { 0.0 }, y - bw / 2.0);
            cr.line_to(x + w, y - bw / 2.0);
            let _ = cr.stroke();
            let _ = cr.restore();
        }
    }
}

pub fn fill(cr: &Context, x: f64, y: f64, w: f64, h: f64, col: &str) {
    let Some(c) = color(col) else { return };
    let (x, y, w, h) = snap(cr).map_or((x, y, w, h), |n| n.rect(x, y, w, h));
    src(cr, c);
    cr.rectangle(x, y, w, h);
    let _ = cr.fill();
}

/// fills the path that is there
pub fn fill_path(cr: &Context, col: &str) {
    if let Some(c) = color(col) {
        src(cr, c);
        let _ = cr.fill();
    }
}

// ---- text ----

/// How a text is set. `caps`: (variant, case) of the design; `align` 0 left of x, 1 centred, 2 right.
#[derive(Clone, Copy, Default)]
pub struct T<'a> {
    pub weight: Option<i32>,
    pub caps: Option<(&'a str, &'a str)>,
    pub align: u8,
    pub maxw: Option<f64>,
    pub wrap: bool,
    pub ls: f64,
    pub lh: Option<f64>,
}

struct Laid { lo: pango::Layout, lh: Option<f64>, size: i32 }

thread_local! {
    /// is text set in the person's own handwriting, and how large it is where it stands in for a family
    static AUTOGRAPH: std::cell::RefCell<Option<std::collections::HashMap<String, f64>>> = const { std::cell::RefCell::new(None) };
}

/// before every picture: the font may be made anew at any time
pub fn set_autograph(on: bool) { AUTOGRAPH.set(on.then(Default::default)) }

/// the mean height of five small letters at 100 px
fn small_height(cr: &Context, family: &str) -> f64 {
    let lo = pangocairo::functions::create_layout(cr);
    let mut d = pango::FontDescription::new();
    d.set_family(family);
    d.set_absolute_size(100.0 * pango::SCALE as f64);
    lo.set_font_description(Some(&d));
    ["x", "n", "o", "e", "a"].iter().map(|c| { lo.set_text(c); lo.extents().0.height() as f64 }).sum::<f64>() / 5.0
}

/// Autograph's size for a text in `family`: its small letters as high as the family's. None: the
/// text keeps its family, as one of a fixed width always does.
fn autograph(cr: &Context, family: &str) -> Option<f64> {
    AUTOGRAPH.with_borrow_mut(|a| {
        let m = a.as_mut().filter(|_| !family.to_lowercase().contains("mono"))?;
        Some(*m.entry(family.into()).or_insert_with(|| {
            let (a, b) = (small_height(cr, "Autograph"), small_height(cr, family));
            if a > 0.0 && b > 0.0 { (b / a).clamp(0.8, 1.5) } else { 1.0 }
        }))
    })
}

fn layout(cr: &Context, s: &str, f: &str, o: &T) -> Laid {
    let sp = spec(f);
    let mut d = pango::FontDescription::new();
    let own = autograph(cr, &sp.family);
    d.set_family(if own.is_some() { "Autograph" } else { &sp.family });
    d.set_absolute_size(glassine_ui::grown_px(sp.px) * own.unwrap_or(1.0) * pango::SCALE as f64);
    // it has one weight, thickened from bold on, and no italic: a hand's slant is its own
    let w = o.weight.unwrap_or(sp.weight);
    d.set_weight(weight(if own.is_some() && w > 500 { 700 } else { w }));
    if sp.italic && own.is_none() {
        d.set_style(pango::Style::Italic);
    }
    let size = d.size();
    let lo = pangocairo::functions::create_layout(cr);
    lo.set_font_description(Some(&d));
    let (variant, case) = o.caps.unwrap_or(("normal", "none"));
    match case {
        "uppercase" => lo.set_text(&s.to_uppercase()),
        "lowercase" => lo.set_text(&s.to_lowercase()),
        _ => lo.set_text(s),
    }
    let al = pango::AttrList::new();
    al.insert(pango::AttrFontFeatures::new(match variant {
        "small-caps" => "lnum, smcp",
        "all-small-caps" => "lnum, smcp, c2sc",
        _ => "lnum",
    }));
    if o.ls != 0.0 {
        al.insert(pango::AttrInt::new_letter_spacing((o.ls * size as f64) as i32));
    }
    lo.set_attributes(Some(&al));
    if let Some(w) = o.maxw {
        lo.set_width((w.max(1.0) * pango::SCALE as f64) as i32);
        if o.wrap {
            lo.set_wrap(pango::WrapMode::WordChar);
        } else {
            lo.set_ellipsize(pango::EllipsizeMode::End);
        }
    }
    Laid { lo, lh: o.lh.or(sp.lh), size }
}

fn weight(w: i32) -> pango::Weight {
    match w {
        100 => pango::Weight::Thin,
        200 => pango::Weight::Ultralight,
        300 => pango::Weight::Light,
        500 => pango::Weight::Medium,
        600 => pango::Weight::Semibold,
        700 => pango::Weight::Bold,
        800 => pango::Weight::Ultrabold,
        900 => pango::Weight::Heavy,
        _ => pango::Weight::Normal,
    }
}

/// the lines in their CSS line boxes: (line, width, baseline below the top), the height
fn line_boxes(l: &Laid, lh: f64) -> (Vec<(pango::LayoutLine, f64, f64)>, f64) {
    let k = pango::SCALE as f64;
    let pitch = lh * l.size as f64 / k;
    let (mut out, mut it) = (Vec::new(), l.lo.iter());
    loop {
        let (_, log) = it.line_extents();
        let (top, h, base) = (log.y() as f64 / k, log.height() as f64 / k, it.baseline() as f64 / k);
        if let Some(line) = it.line_readonly() {
            out.push((line, log.width() as f64 / k, out.len() as f64 * pitch + (pitch - h) / 2.0 + (base - top)));
        }
        if !it.next_line() {
            break;
        }
    }
    let n = out.len() as f64;
    (out, n * pitch)
}

thread_local!(static SEEN: std::cell::RefCell<Option<Vec<(String, bool)>>> = const { std::cell::RefCell::new(None) });
/// from now on every text drawn is kept, and was it cut off? (`--texts`)
pub fn see() { SEEN.set(Some(vec![])) }
pub fn seen() -> Vec<(String, bool)> { SEEN.take().unwrap_or_default() }

/// draws s with its top at y; "" as the colour only measures
pub fn text(cr: &Context, s: &str, f: &str, x: f64, y: f64, col: &str, o: T) -> (f64, f64) {
    let l = layout(cr, s, f, &o);
    let c = color(col);
    if let Some(c) = c {
        SEEN.with_borrow_mut(|v| if let Some(v) = v { v.push((s.into(), l.lo.is_ellipsized())) });
        src(cr, c);
    }
    let left = |w: f64| x - match o.align { 1 => w / 2.0, 2 => w, _ => 0.0 };
    if let Some(lh) = l.lh.filter(|v| *v != 0.0) {
        let (lines, h) = line_boxes(&l, lh);
        if c.is_some() {
            for (line, w, base) in &lines {
                cr.move_to(left(*w), y + base);
                pangocairo::functions::show_layout_line(cr, line);
            }
            #[cfg(test)]
            {
                let w = lines.iter().map(|l| l.1).fold(0.0, f64::max);
                crate::finger::drawn(cr, s, left(w), y, w, h);
            }
        }
        return (lines.iter().map(|l| l.1).fold(0.0, f64::max), h);
    }
    let (_, log) = l.lo.pixel_extents();
    let (mut w, h) = (log.width() as f64, log.height() as f64);
    if let (Some(m), false) = (o.maxw, o.wrap) {
        w = w.min(m);
    }
    if c.is_some() {
        cr.move_to(left(w), y);
        pangocairo::functions::show_layout(cr, &l.lo);
        #[cfg(test)]
        crate::finger::drawn(cr, s, left(w), y, w, h);
    }
    (w, h)
}

pub fn measure(cr: &Context, s: &str, f: &str, o: T) -> (f64, f64) {
    let l = layout(cr, s, f, &o);
    if let Some(lh) = l.lh.filter(|v| *v != 0.0) {
        let (lines, h) = line_boxes(&l, lh);
        let w = lines.iter().map(|l| l.1).fold(0.0, f64::max);
        return (if let (Some(m), false) = (o.maxw, o.wrap) { w.min(m) } else { w }, h);
    }
    let (_, log) = l.lo.pixel_extents();
    (log.width() as f64, log.height() as f64)
}

/// the first line's baseline below the top of the text
pub fn baseline(cr: &Context, s: &str, f: &str, caps: (&str, &str)) -> f64 {
    let l = layout(cr, if s.is_empty() { "x" } else { s }, f, &T { caps: Some(caps), ..T::default() });
    l.lo.baseline() as f64 / pango::SCALE as f64
}

/// the same with a CSS line height: in its line box
pub fn baseline_lh(cr: &Context, s: &str, f: &str, lh: f64) -> f64 {
    let l = layout(cr, if s.is_empty() { "x" } else { s }, f, &T::default());
    let k = pango::SCALE as f64;
    l.lo.baseline() as f64 / k + (lh * l.size as f64 / k - l.lo.pixel_size().1 as f64) / 2.0
}

// ---- pictures ----

/// clips to a rounded rectangle, in the units given
pub fn clip_round(cr: &Context, (x, y, w, h): (f64, f64, f64, f64), r: f64) {
    rrect(cr, x, y, w, h, [r; 4]);
    cr.clip();
}

/// a small picture, its pixels as squares
pub fn picture(cr: &Context, s: &ImageSurface, r: (f64, f64, f64, f64), radius: f64) {
    let _ = cr.save();
    clip_round(cr, r, radius);
    cr.translate(r.0, r.1);
    cr.scale(r.2 / s.width() as f64, r.3 / s.height() as f64);
    if cr.set_source_surface(s, 0.0, 0.0).is_ok() {
        cr.source().set_filter(cairo::Filter::Nearest);
        let _ = cr.paint();
    }
    let _ = cr.restore();
}

// ---- icons ----

/// by name and size in device px; None: no icon theme has it
type Icons = HashMap<(String, i32), Option<Rc<ImageSurface>>>;
thread_local! {
    static KEPT: RefCell<Icons> = RefCell::new(HashMap::new());
}

/// an icon's picture n device px high, from the first of its names the icon themes have
fn icon_surface(name: &str, names: &[&str], n: i32) -> Option<Rc<ImageSurface>> {
    let key = (name.to_string(), n);
    if let Some(s) = KEPT.with(|k| k.borrow().get(&key).cloned()) {
        return s;
    }
    use glassine_ui::{voice_in, Draw, Paint};
    let made = names.iter().find_map(|name| {
        let s = ImageSurface::create(Format::ARgb32, n, n).ok()?;
        let cr = Context::new(&s).ok()?;
        let p = Paint::new(&cr, voice_in("white", "eink"));
        p.icon(name, n as f64, n as f64 / 2.0, n as f64 / 2.0, 0xff00_0000).then(|| Rc::new(s))
    });
    KEPT.with(|k| k.borrow_mut().insert(key, made.clone()));
    made
}

/// a one-colour icon named as the design names it, centred on cx, cy. `scale`: the surface's device scale
pub fn icon(cr: &Context, name: &str, sz: f64, cx: f64, cy: f64, col: &str, scale: f64) {
    let Some(c) = color(col) else { return };
    let (mut sz, mut name) = (sz, name);
    if let "arrow_forward" | "arrow_back" = name {
        // the icon themes only have chevrons
        let (d, h, w) = (if name == "arrow_forward" { 1.0 } else { -1.0 }, sz * 0.31, sz * 0.27);
        let _ = cr.save();
        src(cr, c);
        cr.set_line_width((sz / 11.0).max(1.5));
        cr.set_line_cap(cairo::LineCap::Square);
        cr.move_to(cx - d * h, cy);
        cr.line_to(cx + d * h, cy);
        cr.move_to(cx + d * (h - w), cy - w);
        cr.line_to(cx + d * h, cy);
        cr.line_to(cx + d * (h - w), cy + w);
        let _ = cr.stroke();
        let _ = cr.restore();
        return;
    }
    if ["check_circle", "pending", "error", "radio_button_unchecked"].contains(&name) {
        // a ring around the glyph
        src(cr, c);
        cr.set_line_width((sz / 12.0).max(1.5));
        cr.new_sub_path();
        // (a little more than once around, as the design's: cairo divides it otherwise)
        cr.arc(cx, cy, sz * 0.40, 0.0, std::f64::consts::TAU + 1.5e-5);
        let _ = cr.stroke();
        match name {
            "radio_button_unchecked" => return,
            "error" => {
                let w = (sz / 11.0).max(1.5);
                cr.rectangle(cx - w / 2.0, cy - sz * 0.22, w, sz * 0.27);
                cr.rectangle(cx - w / 2.0, cy + sz * 0.12, w, w);
                let _ = cr.fill();
                return;
            }
            _ => (sz, name) = (sz * 0.6, if name == "check_circle" { "check" } else { name }),
        }
    }
    // (an app's own icon is not in the list)
    let own = [name];
    let (fills, names) = ICONS.iter().find(|i| i.0 == name).map_or((0.86, &own[..]), |i| (i.1, i.2));
    let sz = (sz * fills).round_ties_even();
    if let Some(sn) = snap(cr) {
        let ds = device_scale(cr).0;
        let n = (sz * sn.s + 0.5).floor().max(1.0);
        let Some(s) = icon_surface(name, names, n as i32) else { return };
        let _ = cr.save();
        let (dx, dy) = cr.user_to_device(cx - sz / 2.0, cy - sz / 2.0);
        cr.identity_matrix();
        src(cr, c);
        s.set_device_scale(ds, ds);
        let _ = cr.mask_surface(&*s, (dx * ds + 0.5).floor() / ds, (dy * ds + 0.5).floor() / ds);
        let _ = cr.restore();
        return;
    }
    let Some(s) = icon_surface(name, names, (sz * scale).round_ties_even() as i32) else { return };
    s.set_device_scale(scale, scale);
    src(cr, c);
    let _ = cr.mask_surface(&*s, cx - sz / 2.0, cy - sz / 2.0);
}
