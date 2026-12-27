// SPDX-License-Identifier: GPL-2.0-or-later
//! The rows of a page: each lays itself out for a width and draws itself; its height includes the
//! rule under it. The sizes are the design's, in design pixels.
use crate::css::{self, border_w, font_at, font_only, gh, ls_em, px, T};
use crate::theme::Theme;
use crate::ui::Ui;
use cairo::Context;
use glassine_text::{m, tr, trc};
use std::borrow::Cow;
use std::rc::Rc;

pub type Rect = (f64, f64, f64, f64);

/// what a tap does
pub type Act = Rc<dyn Fn(&mut Ui)>;
pub type At = Rc<dyn Fn(&mut Ui, f64, f64)>;
pub type Arrow = Rc<dyn Fn(&mut Ui, i32)>;
/// takes a new value, or a step
type Set = Rc<dyn Fn(&mut Ui, i32)>;
/// sets the choice with this index
type Pick = Rc<dyn Fn(&mut Ui, usize)>;

pub fn act(f: impl Fn(&mut Ui) + 'static) -> Act { Rc::new(f) }

#[derive(Clone)]
pub enum Tap {
    Do(Act),
    /// wants the place of the tap; the arrow keys move it by steps
    At(At, Option<Arrow>),
}

#[derive(Clone)]
pub struct Hit { pub rect: Rect, pub tap: Tap }

/// what rows draw with
pub struct Ctx<'a> {
    pub cr: &'a Context,
    pub t: &'static Theme,
    /// White's "dim": what can't be used
    pub off: &'static str,
    /// the surface's device scale
    pub scale: f64,
    pub hits: Vec<Hit>,
    /// a narrow page, a low window
    pub narrow: bool,
    pub short: bool,
    /// the pen's area on the page, and design px per mm
    pub tray: Option<(Rect, f64)>,
}

impl Ctx<'_> {
    pub fn txt(&self, s: &str, f: &str, x: f64, y: f64, col: &str, o: T) -> (f64, f64) { css::text(self.cr, s, f, x, y, col, o) }
    pub fn m(&self, s: &str, f: &str, o: T) -> (f64, f64) { css::measure(self.cr, s, f, o) }
    pub fn icon(&self, name: &str, sz: f64, cx: f64, cy: f64, col: &str) { css::icon(self.cr, name, sz, cx, cy, col, self.scale) }
    pub fn boxed(&self, r: Rect, radius: &str, bg: &str, sh: &str, bd: &str) { css::boxed(self.cr, r.0, r.1, r.2, r.3, radius, bg, sh, bd) }
    pub fn fill(&self, x: f64, y: f64, w: f64, h: f64, col: &str) { css::fill(self.cr, x, y, w, h, col) }
    pub fn rule(&self, x: f64, y: f64, w: f64, bd: &str) { css::rule(self.cr, x, y, w, bd) }
    pub fn hit(&mut self, rect: Rect, a: &Act) { self.hits.push(Hit { rect, tap: Tap::Do(a.clone()) }) }
    fn hit_at(&mut self, rect: Rect, at: At, arrow: Option<Arrow>) { self.hits.push(Hit { rect, tap: Tap::At(at, arrow) }) }
    /// one of several choices
    fn hit_pick(&mut self, rect: Rect, set: &Pick, i: usize) {
        let set = set.clone();
        self.hit(rect, &act(move |ui| set(ui, i)));
    }
    fn caps(&self) -> (&'static str, &'static str) { (self.t.lblVar, self.t.lblCase) }
    fn lbl(&self) -> T<'static> { T { caps: Some(self.caps()), ..T::default() } }
    fn base(&self, s: &str, f: &str) -> f64 { css::baseline(self.cr, s, f, ("normal", "none")) }
    fn base_lh(&self, s: &str, f: &str, lh: f64) -> f64 { css::baseline_lh(self.cr, s, f, lh) }
    fn sep(&self) -> f64 { border_w(self.t.sep) }
}

pub fn wrap<'a>(w: f64) -> T<'a> { T { maxw: Some(w), wrap: true, ..T::default() } }
fn weight<'a>(w: Option<i32>) -> T<'a> { T { weight: w, ..T::default() } }
fn right<'a>() -> T<'a> { T { align: 2, ..T::default() } }
fn centred<'a>() -> T<'a> { T { align: 1, ..T::default() } }

/// how a label stands over its sub line
#[derive(Clone, Copy)]
struct Col<'a> { weight: Option<i32>, sub_w: Option<f64>, gap: f64, col: Option<&'a str>, sub_col: Option<&'a str>, sub_weight: Option<i32> }
const COL: Col = Col { weight: None, sub_w: None, gap: 6.0, col: None, sub_col: None, sub_weight: None };

fn col_h(c: &Ctx, label: &str, sub: &str, w: f64, o: Col) -> f64 {
    let mut h = if label.is_empty() { 0.0 } else { c.m(label, c.t.rowFont, T { weight: o.weight, ..wrap(w) }).1 };
    if !sub.is_empty() {
        h += o.gap + c.m(sub, c.t.dateFont, wrap(o.sub_w.unwrap_or(w))).1;
    }
    h
}

/// draws it with its top at y; the label's width
#[allow(clippy::too_many_arguments)]
fn col(c: &Ctx, label: &str, sub: &str, x: f64, y: f64, w: f64, o: Col) -> f64 {
    let t = c.t;
    let (lw, lh) = if label.is_empty() { (0.0, 0.0) } else { c.txt(label, t.rowFont, x, y, o.col.unwrap_or(t.ink), T { weight: o.weight, ..wrap(w) }) };
    if !sub.is_empty() {
        c.txt(sub, t.dateFont, x, y + lh + o.gap, o.sub_col.unwrap_or(t.sub), T { weight: o.sub_weight, ..wrap(o.sub_w.unwrap_or(w)) });
    }
    lw
}

/// two things on one baseline, each (its baseline, its height): their tops, the row's height
fn brow(a: (f64, f64), b: (f64, f64)) -> (f64, f64, f64) {
    let m = a.0.max(b.0);
    (m - a.0, m - b.0, (m - a.0 + a.1).max(m - b.0 + b.1))
}

/// a round 48 px button with an icon; without `ok` it is dimmed and takes no tap
fn round_btn(c: &Ctx, x: f64, y: f64, glyph: &str, sz: f64, ok: bool) {
    c.boxed((x, y, 48.0, 48.0), "999px", c.t.btnBg, c.t.btnSh, "");
    c.icon(glyph, sz, x + 24.0, y + 24.0, if ok { c.t.ink } else { c.off });
}

fn groove(c: &Ctx, x: f64, ty: f64, w: f64, pct: f64) {
    let t = c.t;
    c.boxed((x, ty + px(t.grooveTop), w, px(t.grooveH)), t.grooveR, t.grooveBg, t.grooveSh, "");
    if pct > 0.0 {
        c.fill(x, ty + px(t.fillTop), w * pct / 100.0, px(t.fillH), t.fill);
    }
}

fn knob(c: &Ctx, x: f64, ty: f64) {
    let t = c.t;
    c.boxed((x + px(t.knobML), ty + px(t.knobTop), px(t.knobW), px(t.knobH)), t.knobR, t.knobBg, "", t.knobBd);
}

/// one row (or tile row) of a page
pub trait Block {
    /// the design's name of the widget, and its label: for `--markers`
    fn mark(&self) -> (&'static str, Cow<'_, str>);
    fn height(&self, c: &Ctx, w: f64) -> f64;
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64);
    /// what a folded section's row says of it
    fn summ(&self) -> Option<String> { None }
    /// the head itself, where this is one
    fn as_head(&self) -> Option<&Head> { None }
    /// a row with a chevron: alone in its section it needs no head
    fn chev(&self) -> bool { false }
    /// the page opens where this row is
    fn focus(&self) -> bool { false }
    /// the choice a row opens: the key `--pick` names, and its tap
    fn pick(&self) -> Option<(&'static str, Act)> { None }
}

pub type Blocks = Vec<Box<dyn Block>>;

/// a part of a sheet; the height it took
pub trait Part {
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) -> f64;
}

// ---- a section's head ----

#[derive(Default)]
pub struct Head {
    pub label: String,
    pub aside: String,
    /// the section's widget draws its own title
    pub inline: bool,
    /// a list pages and never folds
    pub list: bool,
    /// the folded row's text
    pub summary: String,
    /// always a row, with this text
    pub as_row: String,
}

struct HeadLay { label: f64, aside: Option<f64>, aside_w: f64, rh: f64 }

impl Head {
    pub fn new(label: impl Into<String>, aside: impl Into<String>) -> Head { Head { label: label.into(), aside: aside.into(), ..Head::default() } }

    fn lay(&self, c: &Ctx, w: f64) -> HeadLay {
        let t = c.t;
        let (lw, lh) = c.m(&self.label, t.lblFont, c.lbl());
        let aw = w - lw - 12.0;
        if self.aside.is_empty() || w <= 380.0 || aw < 20.0 {
            return HeadLay { label: 0.0, aside: None, aside_w: aw, rh: lh };
        }
        let ah = c.m(&self.aside, t.dateFont, T { maxw: Some(aw), ..T::default() }).1;
        let (lo, ao, rh) = brow((css::baseline(c.cr, &self.label, t.lblFont, c.caps()), lh), (c.base(&self.aside, t.dateFont), ah));
        HeadLay { label: lo, aside: Some(ao), aside_w: aw, rh }
    }
}

impl Block for Head {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("section-head", (&self.label).into()) }
    fn as_head(&self) -> Option<&Head> { Some(self) }
    fn height(&self, c: &Ctx, w: f64) -> f64 { 20.0 + self.lay(c, w).rh + 9.0 + border_w(c.t.sepSoft) }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let (t, l) = (c.t, self.lay(c, w));
        c.txt(&self.label, t.lblFont, x, y + 20.0 + l.label, t.lblCol, T { ls: ls_em(t.lblLs), maxw: Some(w), ..c.lbl() });
        if let Some(a) = l.aside {
            c.txt(&self.aside, t.dateFont, x + w, y + 20.0 + a, t.sub, T { maxw: Some(l.aside_w), ..right() });
        }
        c.rule(x, y + self.height(c, w), w, t.sepSoft);
    }
}

// ---- a switch ----

pub struct Toggle {
    pub label: String,
    pub sub: String,
    pub on: bool,
    pub act: Act,
    /// the first tap of a switch that needs a second
    pub armed: bool,
    /// the sub line is news
    pub sub_ink: bool,
}

impl Toggle {
    pub fn new(label: impl Into<String>, sub: impl Into<String>, on: bool, f: impl Fn(&mut Ui) + 'static) -> Toggle {
        Toggle { label: label.into(), sub: sub.into(), on, act: act(f), armed: false, sub_ink: false }
    }
    fn state(&self) -> &'static str { if self.armed { tr!("Sure?") } else if self.on { trc!("switch", "On") } else { trc!("switch", "Off") } }
    /// the width the switch leaves for the words
    fn tw(&self, c: &Ctx, w: f64) -> f64 {
        w - 14.0 - if w > 300.0 { c.m(self.state(), c.t.onLblFont, c.lbl()).0 + 14.0 } else { 0.0 } - 64.0
    }
}

impl Block for Toggle {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("tog", (&self.label).into()) }
    fn summ(&self) -> Option<String> {
        Some(if self.armed { tr!("{label} sure?", label = self.label) } else if self.on { tr!("{label} on", label = self.label) } else { tr!("{label} off", label = self.label) })
    }
    fn height(&self, c: &Ctx, w: f64) -> f64 {
        (12.0 + col_h(c, &self.label, &self.sub, self.tw(c, w), COL).max(36.0) + 14.0).max(58.0) + c.sep()
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let (h, tw) = (self.height(c, w), self.tw(c, w));
        let mid = y + 12.0 + (h - 26.0 - c.sep()) / 2.0;
        let o = Col { sub_col: (self.armed || self.sub_ink).then_some(t.ink), sub_weight: self.armed.then_some(600), ..COL };
        col(c, &self.label, &self.sub, x, mid - col_h(c, &self.label, &self.sub, tw, COL) / 2.0, tw, o);
        let (sx, sy) = (x + w - 64.0, mid - 18.0);
        if w > 300.0 {
            let sh = c.m(self.state(), t.onLblFont, c.lbl()).1;
            c.txt(self.state(), t.onLblFont, sx - 14.0, mid - sh / 2.0, t.ink, T { align: 2, ls: 0.16, ..c.lbl() });
        }
        let (bg, sh, kn, kx) = if self.on { (t.swOnBg, t.swOnSh, t.swKOn, sx + 64.0 - 5.5 - 25.0) } else { (t.swOffBg, t.swOffSh, t.swKOff, sx + 5.5) };
        c.boxed((sx, sy, 64.0, 36.0), "999px", bg, sh, "");
        if self.armed {
            c.boxed((sx - 6.0, sy - 6.0, 76.0, 48.0), "999px", "", "", &format!("2px dashed {}", t.ink));
        }
        c.boxed((kx, sy + 5.5, 25.0, 25.0), "50%", kn, "", t.swKBd);
        c.rule(x, y + h, w, t.sep);
        c.hit((x, y, w, h), &self.act);
    }
}

// ---- a value with − and + ----

pub struct Stepper { label: String, sub: String, opts: Vec<String>, i: usize, set: Pick }

impl Stepper {
    /// a value set by hand shows as the nearest step
    pub fn new<V: Copy + Into<f64> + 'static>(label: impl Into<String>, sub: impl Into<String>, opts: Vec<(V, String)>, cur: V, set: impl Fn(&mut Ui, V) + 'static) -> Stepper {
        let vals: Vec<V> = opts.iter().map(|o| o.0).collect();
        let cur: f64 = cur.into();
        let i = (0..vals.len()).min_by(|&a, &b| (vals[a].into() - cur).abs().total_cmp(&(vals[b].into() - cur).abs())).unwrap_or(0);
        Stepper { label: label.into(), sub: sub.into(), opts: opts.into_iter().map(|o| o.1).collect(), i, set: Rc::new(move |ui, j| set(ui, vals[j])) }
    }
    fn vw(&self, c: &Ctx) -> f64 { c.m(&self.opts[self.i], c.t.valFont, T::default()).0.max(96.0) }
    fn ctl(&self, c: &Ctx) -> f64 { 48.0 + 14.0 + self.vw(c) + 14.0 + 48.0 }
    /// the controls go under a label that would get less than 200
    fn wraps(&self, c: &Ctx, w: f64) -> bool { 200.0 + 14.0 + self.ctl(c) > w }
}

impl Block for Stepper {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("step", (&self.label).into()) }
    fn summ(&self) -> Option<String> { Some(self.opts[self.i].clone()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 {
        let h = if self.wraps(c, w) {
            col_h(c, &self.label, &self.sub, w, COL) + 10.0 + 48.0
        } else {
            col_h(c, &self.label, &self.sub, w - 14.0 - self.ctl(c), COL).max(48.0)
        };
        (12.0 + h + c.sep()).max(64.0)
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let (t, i, h) = (c.t, self.i, self.height(c, w));
        let (bx, by) = if self.wraps(c, w) {
            col(c, &self.label, &self.sub, x, y + 6.0, w, COL);
            (x, y + 6.0 + col_h(c, &self.label, &self.sub, w, COL) + 10.0)
        } else {
            let (ch, tw) = (h - 12.0 - c.sep(), w - 14.0 - self.ctl(c));
            col(c, &self.label, &self.sub, x, y + 6.0 + (ch - col_h(c, &self.label, &self.sub, tw, COL)) / 2.0, tw, COL);
            (x + w - self.ctl(c), y + 6.0 + (ch - 48.0) / 2.0)
        };
        let vw = self.vw(c);
        for (ix, glyph, to) in [(bx, "remove", i.checked_sub(1)), (bx + 48.0 + 14.0 + vw + 14.0, "add", Some(i + 1).filter(|j| *j < self.opts.len()))] {
            round_btn(c, ix, by, glyph, 24.0, to.is_some());
            if let Some(j) = to {
                c.hit_pick((ix, by, 48.0, 48.0), &self.set, j);
            }
        }
        let v = &self.opts[i];
        let vh = c.m(v, t.valFont, T::default()).1;
        c.txt(v, t.valFont, bx + 48.0 + 14.0 + vw / 2.0, by + (48.0 - vh) / 2.0, t.ink, centred());
        c.rule(x, y + h, w, t.sep);
    }
}

// ---- a slider ----

/// 0 to 100 in steps of 10; a tap sets it
pub struct Slider { label: String, val: i32, text: String, set: Set }

impl Slider {
    /// `text`: the value as shown
    pub fn new(label: impl Into<String>, val: i32, text: impl Into<String>, set: impl Fn(&mut Ui, i32) + 'static) -> Slider {
        Slider { label: label.into(), val, text: text.into(), set: Rc::new(set) }
    }
    pub fn percent(label: &str, val: i32, set: impl Fn(&mut Ui, i32) + 'static) -> Slider { Slider::new(label, val, format!("{val} %"), set) }
    /// value width, the tops of label and value, the row's height
    fn row(&self, c: &Ctx, w: f64) -> (f64, f64, f64, f64) {
        let t = c.t;
        let (vw, vh) = c.m(&self.text, t.valFont, T::default());
        let lh = c.m(&self.label, t.rowFont, wrap(w - vw - 12.0)).1;
        let (lo, vo, rh) = brow((c.base(&self.label, t.rowFont), lh), (c.base(&self.text, t.valFont), vh));
        (vw, lo, vo, rh)
    }
}

impl Block for Slider {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("slider", (&self.label).into()) }
    fn summ(&self) -> Option<String> { Some(self.text.clone()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 { 14.0 + self.row(c, w).3 + 4.0 + 44.0 + 10.0 + c.sep() }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let (vw, lo, vo, rh) = self.row(c, w);
        c.txt(&self.label, t.rowFont, x, y + 14.0 + lo, t.ink, wrap(w - vw - 12.0));
        c.txt(&self.text, t.valFont, x + w, y + 14.0 + vo, t.ink, right());
        let ty = y + 14.0 + rh + 4.0;
        groove(c, x, ty, w, self.val as f64);
        knob(c, x + w * self.val as f64 / 100.0, ty);
        c.rule(x, y + self.height(c, w), w, t.sep);
        let (set, set2, val) = (self.set.clone(), self.set.clone(), self.val);
        c.hit_at((x - 10.0, ty, w + 20.0, 44.0), Rc::new(move |ui, ex, _| set(ui, ((ex - x) / w * 10.0).round_ties_even().clamp(0.0, 10.0) as i32 * 10)),
            Some(Rc::new(move |ui, d| set2(ui, (val + d * 10).clamp(0, 100)))));
    }
}

/// how full something is
pub struct Meter { pub label: String, pub sub: String, pub val: String, pub pct: f64 }

impl Meter {
    fn row(&self, c: &Ctx, w: f64) -> (f64, (f64, f64, f64)) {
        let t = c.t;
        let (vw, vh) = c.m(&self.val, t.valFont, T::default());
        let cw = w - vw - 12.0;
        let ch = col_h(c, &self.label, &self.sub, cw, Col { gap: 2.0, ..COL });
        (cw, brow((c.base(&self.label, t.rowFont), ch), (c.base(&self.val, t.valFont), vh)))
    }
}

impl Block for Meter {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("meter", (&self.label).into()) }
    fn summ(&self) -> Option<String> { Some(self.label.clone()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 { 16.0 + self.row(c, w).1 .2 + 40.0 + 4.0 + c.sep() }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let (cw, (lo, vo, rh)) = self.row(c, w);
        col(c, &self.label, &self.sub, x, y + 16.0 + lo, cw, Col { gap: 2.0, ..COL });
        c.txt(&self.val, t.valFont, x + w, y + 16.0 + vo, t.ink, right());
        groove(c, x, y + 16.0 + rh, w, self.pct.clamp(0.0, 100.0));
        c.rule(x, y + self.height(c, w), w, t.sep);
    }
}

// ---- one of a few ----

pub struct Segments { label: String, sub: String, opts: Vec<String>, cur: Option<usize>, set: Pick }

fn choices<V: Clone + PartialEq + 'static>(opts: Vec<(V, String)>, cur: &V, set: impl Fn(&mut Ui, V) + 'static) -> (Vec<String>, Option<usize>, Pick) {
    let at = opts.iter().position(|o| o.0 == *cur);
    let (vals, names): (Vec<V>, Vec<String>) = opts.into_iter().unzip();
    (names, at, Rc::new(move |ui, i| set(ui, vals[i].clone())))
}

impl Segments {
    pub fn new<V: Clone + PartialEq + 'static>(label: impl Into<String>, sub: impl Into<String>, opts: Vec<(V, String)>, cur: V, set: impl Fn(&mut Ui, V) + 'static) -> Segments {
        let (opts, cur, set) = choices(opts, &cur, set);
        Segments { label: label.into(), sub: sub.into(), opts, cur, set }
    }
    /// one row if the labels fit (0.56 em a letter), else two to a row
    fn cols(&self, c: &Ctx, w: f64) -> usize {
        let p = css::drawn_px(c.t.segFont);
        let need: f64 = self.opts.iter().map(|l| l.chars().count() as f64 * p * 0.56 + 16.0).sum();
        if need + 9.0 <= w { self.opts.len() } else { 2 }
    }
}

impl Block for Segments {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("seg", (&self.label).into()) }
    fn summ(&self) -> Option<String> { self.cur.map(|i| self.opts[i].clone()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 {
        let (rows, sh) = (self.opts.len().div_ceil(self.cols(c, w)), gh(48.0, c.t.segFont));
        12.0 + col_h(c, &self.label, &self.sub, w, COL) + 10.0 + 3.0 + sh + 3.0 + 3.0 + 16.0 + c.sep() + (sh + 3.0) * (rows as f64 - 1.0)
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        col(c, &self.label, &self.sub, x, y + 12.0, w, COL);
        let ty = y + 12.0 + col_h(c, &self.label, &self.sub, w, COL) + 10.0;
        let cols = self.cols(c, w);
        let (rows, sg) = (self.opts.len().div_ceil(cols), gh(48.0, t.segFont));
        c.boxed((x, ty, w, sg + 6.0 + 3.0 + (sg + 3.0) * (rows as f64 - 1.0)), t.trayR, "", "", &format!("{}{}", t.keyline, t.ink));
        let sw = (w - 3.0 - 6.0) / cols as f64;
        // a label wider than its segment even so: every label smaller, down to 70 %
        let mut f = t.segFont.to_string();
        let widest = self.opts.iter().map(|l| c.m(l, &f, T::default()).0).fold(0.0, f64::max);
        if widest > sw - 12.0 {
            let p = css::font_px(&f);
            f = font_only(&f, (p * 0.7).max(p * (sw - 12.0) / widest));
        }
        for (i, label) in self.opts.iter().enumerate() {
            let r = (x + 1.5 + 3.0 + (i % cols) as f64 * sw, ty + 4.5 + (i / cols) as f64 * (sg + 3.0), sw, sg);
            let on = self.cur == Some(i);
            if on {
                c.boxed(r, t.segR, t.segOnBg, t.segOnSh, t.segOnBd);
            }
            let sh = c.m(label, &f, T::default()).1;
            c.txt(label, &f, r.0 + sw / 2.0, r.1 + (sg - sh) / 2.0, if on { t.segOnFg } else { t.ink }, T { maxw: Some(sw - 4.0), ..centred() });
            c.hit_pick(r, &self.set, i);
        }
        c.rule(x, y + self.height(c, w), w, t.sep);
    }
}

/// a dither pattern, each on a tile with its preview; the first is "off"
pub struct Dither { label: String, sub: String, opts: Vec<String>, cur: Option<usize>, set: Pick }

impl Dither {
    /// opts: ("off" | "bayer" | "blue" | "dizzy", name) in this order
    pub fn new(label: &str, sub: impl Into<String>, opts: Vec<(String, String)>, cur: String, set: impl Fn(&mut Ui, String) + 'static) -> Dither {
        let (opts, cur, set) = choices(opts, &cur, set);
        Dither { label: label.into(), sub: sub.into(), opts, cur, set }
    }
    /// a tile's width, its picture's height, its height, how many in a row
    fn tile(&self, c: &Ctx, w: f64) -> (f64, f64, f64, usize) {
        let n = if w < 400.0 { 2 } else { self.opts.len() };
        let tw = (w - 8.0 - 8.0 * (n as f64 - 1.0)) / n as f64;
        let ih = ((tw - 12.0) * 0.56).clamp(40.0, 64.0);
        (tw, ih, 6.0 + ih + 6.0 + gh(22.0, c.t.rowFont) + 6.0, n)
    }
    fn tray(&self, c: &Ctx, w: f64) -> f64 {
        let (_, _, th, n) = self.tile(c, w);
        let rows = self.opts.len().div_ceil(n) as f64;
        rows * th + (rows - 1.0) * 8.0
    }
}

impl Block for Dither {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("dither-pattern", (&self.label).into()) }
    fn summ(&self) -> Option<String> {
        self.cur.map(|i| if i == 0 { tr!("No dithering").into() } else { tr!("{pattern} dithering", pattern = self.opts[i]) })
    }
    fn height(&self, c: &Ctx, w: f64) -> f64 { 12.0 + col_h(c, &self.label, &self.sub, w, COL) + 14.0 + 8.0 + self.tray(c, w) + 16.0 + c.sep() }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        col(c, &self.label, &self.sub, x, y + 12.0, w, COL);
        let ty = y + 12.0 + col_h(c, &self.label, &self.sub, w, COL) + 14.0;
        let ((tw, ih, th, n), lh) = (self.tile(c, w), gh(22.0, t.rowFont));
        c.boxed((x, ty, w, self.tray(c, w) + 8.0), t.trayR, "", "", &format!("{}{}", t.keyline, t.ink));
        let prev = crate::dots::previews();
        for (i, label) in self.opts.iter().enumerate() {
            let (sx, sy) = (x + 4.0 + (i % n) as f64 * (tw + 8.0), ty + 4.0 + (i / n) as f64 * (th + 8.0));
            let on = self.cur == Some(i);
            if on {
                c.boxed((sx, sy, tw, th), t.segR, "", t.segOnSh, t.segOnBd);
            }
            let iw = tw - 12.0;
            c.boxed((sx + 6.0, sy + 6.0, iw, ih), "3px", "", &format!("0 0 0 1px {}", t.ink), "");
            if let Some(p) = prev.get(i) {
                css::picture(c.cr, p, (sx + 6.0, sy + 6.0, iw, ih), 2.0);
            }
            let fw = weight(Some(if on { 600 } else { 400 }));
            let h = c.m(label, t.rowFont, fw).1;
            c.txt(label, t.rowFont, sx + tw / 2.0, sy + 6.0 + ih + 6.0 + (lh - h) / 2.0, t.ink, T { align: 1, maxw: Some(tw - 4.0), ..fw });
            c.hit_pick((sx, sy, tw, th), &self.set, i);
        }
        c.rule(x, y + self.height(c, w), w, t.sep);
    }
}

pub struct Radio { pub label: String, pub sub: String, pub on: bool, pub off: bool, pub act: Act }

impl Radio {
    pub fn new(label: impl Into<String>, sub: impl Into<String>, on: bool, f: impl Fn(&mut Ui) + 'static) -> Radio {
        Radio { label: label.into(), sub: sub.into(), on, off: false, act: act(f) }
    }
    fn o(&self) -> Col<'static> { Col { weight: Some(if self.on { 600 } else { 400 }), ..COL } }
}

impl Block for Radio {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("radio", (&self.label).into()) }
    fn summ(&self) -> Option<String> { self.on.then(|| self.label.clone()) }
    fn focus(&self) -> bool { self.on }
    fn height(&self, c: &Ctx, w: f64) -> f64 { (26.0 + col_h(c, &self.label, &self.sub, w - 40.0, self.o())).max(54.0) + c.sep() }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let ink = if self.off { c.off } else { t.ink };
        let h = self.height(c, w);
        let ch = h - c.sep();
        let (cy, rx) = (y + ch / 2.0, x + w - 26.0);
        c.boxed((rx, cy - 13.0, 26.0, 26.0), "50%", "", "", &format!("{}{}", t.keyline, ink));
        if self.on {
            c.boxed((rx + 6.0, cy - 7.0, 14.0, 14.0), "50%", ink, "", "");
        }
        let top = y + (ch - col_h(c, &self.label, &self.sub, w - 40.0, self.o())) / 2.0;
        col(c, &self.label, &self.sub, x, top, w - 40.0, Col { col: Some(ink), ..self.o() });
        c.rule(x, y + h, w, t.sep);
        if !self.off {
            c.hit((x, y, w, h), &self.act);
        }
    }
}

// ---- a row ----

/// [icon] label (lock) / sub ... [value] [button] [chevron]
#[derive(Default)]
pub struct Item {
    pub label: String,
    pub sub: String,
    pub icon: Option<Cow<'static, str>>,
    pub tap: Option<Act>,
    pub val: Option<String>,
    /// the button's word; without `on_act` it is dimmed
    pub act: Option<String>,
    pub on_act: Option<Act>,
    pub primary: bool,
    pub chev: bool,
    pub lock: bool,
    pub bold: bool,
    /// what a folded section says of it
    pub sum: Option<String>,
    /// an app's icon in a box
    pub frame: bool,
    /// (word, icon) in an outlined pill
    pub badge: Option<(&'static str, &'static str)>,
    pub min_h: f64,
    pub pick_key: Option<&'static str>,
    /// a folded section's row
    pub section: bool,
}

const BADGE: &str = "500 12.5px 'IBM Plex Sans'";
const VAL: f64 = 1.3;

struct ItemLay { x: f64, w: f64, val: f64, btn: f64, under: bool }

impl Item {
    pub fn new(label: impl Into<String>, sub: impl Into<String>) -> Item { Item { label: label.into(), sub: sub.into(), min_h: 58.0, ..Item::default() } }
    pub fn icon(self, i: impl Into<Cow<'static, str>>) -> Item { Item { icon: Some(i.into()), ..self } }
    pub fn val(self, v: impl Into<String>) -> Item { Item { val: Some(v.into()), ..self } }
    /// opens something: a chevron
    pub fn opens(self, f: impl Fn(&mut Ui) + 'static) -> Item { Item { chev: true, tap: Some(act(f)), ..self } }
    pub fn goes(self, page: &'static str) -> Item { self.opens(move |ui| ui.go(page)) }
    pub fn button(self, word: impl Into<String>, f: impl Fn(&mut Ui) + 'static) -> Item { self.button_if(word, Some(act(f))) }
    pub fn button_if(self, word: impl Into<String>, f: Option<Act>) -> Item { Item { act: Some(word.into()), on_act: f, ..self } }

    fn badge_w(&self, c: &Ctx, w: f64) -> f64 {
        // in a narrow row it is in the sub line
        self.badge.filter(|_| w >= 380.0).map_or(0.0, |b| 8.0 + 16.0 + 4.0 + c.m(b.0, BADGE, T::default()).0 + 10.0)
    }
    fn lay(&self, c: &Ctx, w: f64) -> ItemLay {
        let mut right = w;
        if self.chev {
            right -= 26.0 + 14.0;
        }
        let b = self.badge_w(c, w);
        if b > 0.0 {
            right -= b + 12.0;
        }
        let val = self.val.as_ref().map_or(0.0, |v| (c.m(v, c.t.valFont, T::default()).0 + 1.0).min(0.46 * w));
        if self.val.is_some() {
            right -= val + 14.0;
        }
        let x = match (&self.icon, self.frame) { (None, _) => 0.0, (_, true) => 44.0 + 14.0, _ => 24.0 + 14.0 };
        let Some(a) = &self.act else { return ItemLay { x, w: right - x, val, btn: 0.0, under: false } };
        let btn = c.m(a, c.t.btnFont, T::default()).0 + 52.0;
        if right - x - btn - 16.0 < 64.0 {
            return ItemLay { x, w: right - x, val, btn, under: true };
        }
        ItemLay { x, w: right - btn - 16.0 - x, val, btn, under: false }
    }
    fn o(&self, lw: f64) -> Col<'static> {
        Col { weight: Some(if self.bold { 600 } else { 400 }), sub_w: Some(lw), gap: if self.frame { 5.0 } else { 6.0 }, ..COL }
    }
    fn lock_w(&self) -> f64 { if self.lock { 22.0 } else { 0.0 } }
    fn th(&self, c: &Ctx, lw: f64) -> f64 { col_h(c, &self.label, &self.sub, lw - self.lock_w(), self.o(lw)) }
    fn vh(&self, c: &Ctx, vw: f64) -> f64 { self.val.as_ref().map_or(0.0, |v| c.m(v, c.t.valFont, T { lh: Some(VAL), ..wrap(vw) }).1) }
}

impl Block for Item {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { (if self.section { "section-link" } else { "item" }, (&self.label).into()) }
    fn chev(&self) -> bool { self.chev }
    fn summ(&self) -> Option<String> { self.sum.clone().or_else(|| self.val.clone()).or_else(|| Some(self.label.clone())) }
    fn pick(&self) -> Option<(&'static str, Act)> { Some((self.pick_key?, self.tap.clone()?)) }
    fn height(&self, c: &Ctx, w: f64) -> f64 {
        let l = self.lay(c, w);
        let bh = gh(48.0, c.t.btnFont);
        let inner = if l.under {
            (self.th(c, l.w) + 8.0 + bh).max(self.vh(c, l.val)).max(26.0)
        } else {
            self.th(c, l.w).max(self.vh(c, l.val)).max(if self.act.is_some() { bh } else { 0.0 }).max(if self.frame { 44.0 } else { 26.0 })
        };
        (if self.frame { 22.0 } else { 26.0 } + inner + c.sep()).max(self.min_h)
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let h = self.height(c, w);
        let (pt, pb) = if self.frame { (10.0, 12.0) } else { (12.0, 14.0) };
        let mid = y + pt + (h - pt - pb - c.sep()) / 2.0;
        let l = self.lay(c, w);
        let (th, bh) = (self.th(c, l.w), gh(48.0, t.btnFont));
        let mut right = x + w;
        if self.chev {
            c.icon("chevron_right", 26.0, right - 13.0, mid, t.ink);
            right -= 26.0 + 14.0;
        }
        let b = self.badge_w(c, w);
        if let (Some((word, icon)), true) = (self.badge, b > 0.0) {
            let (bx, bbh) = (right - b, gh(26.0, BADGE));
            c.boxed((bx, mid - bbh / 2.0, b, bbh), "999px", "", "", &format!("1px solid {}", t.ink));
            c.icon(icon, 16.0, bx + 16.0, mid, t.ink);
            c.txt(word, BADGE, bx + 28.0, mid - c.m(word, BADGE, T::default()).1 / 2.0, t.ink, T::default());
            right -= b + 12.0;
        }
        if let Some(a) = &self.act {
            let (ax, ay) = if l.under { (x + l.x, mid - (th + 8.0 + bh) / 2.0 + th + 8.0) } else { (right - l.btn, mid - bh / 2.0) };
            if !l.under {
                right = ax - 14.0;
            }
            let prim = self.primary && self.on_act.is_some();
            let (bg, fg, sh) = if prim { (t.pwrBg, t.pwrFg, t.pwrSh) } else { (t.btnBg, if self.on_act.is_some() { t.ink } else { c.off }, t.btnSh) };
            c.boxed((ax, ay, l.btn, bh), "999px", bg, sh, "");
            let o = weight(prim.then_some(600));
            let wh = c.m(a, t.btnFont, o).1;
            c.txt(a, t.btnFont, ax + l.btn / 2.0, ay + bh / 2.0 - wh / 2.0, fg, T { align: 1, ..o });
            if let Some(f) = &self.on_act {
                c.hit((ax, ay, l.btn, bh), f);
            }
        }
        if let Some(v) = &self.val {
            c.txt(v, t.valFont, right, mid - self.vh(c, l.val) / 2.0, t.ink, T { align: 2, lh: Some(VAL), ..wrap(l.val) });
        }
        if let Some(i) = &self.icon {
            if self.frame {
                c.boxed((x, mid - 22.0, 44.0, 44.0), "10px", "", "", &format!("{}{}", t.keyline, t.ink));
                c.icon(i, 24.0, x + 22.0, mid, t.ink);
            } else {
                c.icon(i, 22.0, x + 12.0, mid, t.ink);
            }
        }
        let top = mid - if l.under { th + 8.0 + bh - 2.0 } else { th } / 2.0;
        let tw = col(c, &self.label, &self.sub, x + l.x, top, l.w - self.lock_w(), self.o(l.w));
        if self.lock {
            let lh = c.m(&self.label, t.rowFont, T { weight: self.o(l.w).weight, ..wrap(l.w - 22.0) }).1;
            c.icon("lock", 16.0, x + l.x + tw + 6.0 + 8.0, top + lh / 2.0, t.sub);
        }
        c.rule(x, y + h, w, t.sep);
        // under the button's: the last hit wins
        if let Some(f) = &self.tap {
            c.hits.insert(0, Hit { rect: (x, y, w, h), tap: Tap::Do(f.clone()) });
        }
    }
}

pub struct Kv { pub label: String, pub val: String }

impl Kv {
    pub fn new(label: impl Into<String>, val: impl Into<String>) -> Kv { Kv { label: label.into(), val: val.into() } }
    /// value width, value height, label height
    fn lay(&self, c: &Ctx, w: f64) -> (f64, f64, f64) {
        let (vw, vh) = c.m(&self.val, c.t.valFont, T::default());
        let vw = vw.min(0.6 * w);
        (vw, vh, c.m(&self.label, c.t.rowFont, wrap(w - vw - 16.0)).1)
    }
}

impl Block for Kv {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("kv", (&self.label).into()) }
    fn summ(&self) -> Option<String> { Some(self.val.clone()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 {
        let (_, vh, lh) = self.lay(c, w);
        (26.0 + lh.max(vh)).max(52.0) + c.sep()
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let (vw, vh, lh) = self.lay(c, w);
        let h = self.height(c, w);
        let ch = h - c.sep();
        c.txt(&self.label, t.rowFont, x, y + (ch - lh) / 2.0, t.ink, wrap(w - vw - 16.0));
        c.txt(&self.val, t.valFont, x + w, y + (ch - vh) / 2.0, t.ink, T { maxw: Some(vw), ..right() });
        c.rule(x, y + h, w, t.sep);
    }
}

pub struct Button { pub label: String, pub icon: &'static str, pub primary: bool, pub off: bool, pub act: Act }

impl Button {
    pub fn new(label: impl Into<String>, icon: &'static str, primary: bool, f: impl Fn(&mut Ui) + 'static) -> Button {
        Button { label: label.into(), icon, primary, off: false, act: act(f) }
    }
    pub fn off_if(self, off: bool) -> Button { Button { off, ..self } }
}

impl Block for Button {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("btn", (&self.label).into()) }
    fn height(&self, c: &Ctx, _: f64) -> f64 { 22.0 + gh(48.0, c.t.btnFont) + 6.0 }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, _: f64) {
        let t = c.t;
        let bh = gh(48.0, t.btnFont);
        let prim = self.primary && !self.off;
        let (bg, sh) = if prim { (t.pwrBg, t.pwrSh) } else { (t.btnBg, t.btnSh) };
        let fg = if self.off { c.off } else if prim { t.pwrFg } else { t.ink };
        let o = weight(prim.then_some(600));
        let (lw, lh) = c.m(&self.label, t.btnFont, o);
        let r = (x, y + 22.0, 14.0 + 22.0 + 6.0 + lw + 22.0, bh);
        c.boxed(r, "999px", bg, sh, "");
        c.icon(self.icon, 22.0, x + 14.0 + 11.0, r.1 + bh / 2.0, fg);
        c.txt(&self.label, t.btnFont, x + 14.0 + 22.0 + 6.0, r.1 + (bh - lh) / 2.0, fg, o);
        if !self.off {
            c.hit(r, &self.act);
        }
    }
}

/// a text field; the caret shows where the keys go
pub struct Field { pub label: String, pub val: String, pub hint: &'static str, pub caret: bool, pub act: Option<Act> }

impl Block for Field {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("block", (&self.label).into()) }
    fn height(&self, c: &Ctx, _: f64) -> f64 { 18.0 + c.m(&self.label, c.t.lblFont, c.lbl()).1 + 10.0 + gh(52.0, c.t.fieldFont) + 8.0 }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let lh = c.m(&self.label, t.lblFont, c.lbl()).1;
        c.txt(&self.label, t.lblFont, x, y + 18.0, t.lblCol, T { ls: ls_em(t.lblLs), ..c.lbl() });
        let (fy, fh) = (y + 18.0 + lh + 10.0, gh(52.0, t.fieldFont));
        let mut ring = format!("{}{}", t.keyring, t.ink);
        if self.caret {
            ring += &format!(",0 0 0 2px {},0 0 0 4px {}", t.paper, t.ink);
        }
        c.boxed((x, fy, w, fh), t.trayR, t.paper, &ring, "");
        let one = T { maxw: Some(w - 60.0), ..T::default() };
        let mut vw = 0.0;
        if !self.val.is_empty() {
            let m = c.m(&self.val, t.fieldFont, one);
            vw = m.0;
            c.txt(&self.val, t.fieldFont, x + 14.0, fy + (fh - m.1) / 2.0, t.ink, one);
        }
        if let Some(a) = &self.act {
            c.hit((x, fy, w, fh), a);
        }
        if self.caret {
            let cx = x + 14.0 + vw + 2.0;
            c.fill(cx, fy + (fh - 24.0) / 2.0, 2.0, 24.0, t.ink);
            if !self.hint.is_empty() && self.val.is_empty() {
                let ph = c.m(self.hint, t.dateFont, T::default()).1;
                c.txt(self.hint, t.dateFont, cx + 2.0 + 8.0, fy + (fh - ph) / 2.0, t.sub, T::default());
            }
        }
    }
}

pub struct Note(pub String);

impl Block for Note {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("note", (&self.0).into()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 { 16.0 + c.m(&self.0, c.t.dateFont, wrap(w)).1 + 10.0 }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        c.txt(&self.0, c.t.dateFont, x, y + 16.0, c.t.sub, wrap(w));
    }
}

/// the pager of a page too tall for the card
#[derive(Clone, Copy)]
pub struct Pager { pub n: usize, pub of: usize }

impl Pager {
    pub const H: f64 = 66.0;

    fn arrows(&self, c: &mut Ctx, left: f64, right: f64, by: f64, page: &str) {
        for (bx, glyph, to) in [(left, "chevron_left", self.n.checked_sub(1)), (right, "chevron_right", Some(self.n + 1).filter(|j| *j < self.of))] {
            round_btn(c, bx, by, glyph, 26.0, to.is_some());
            if let Some(j) = to {
                let page = page.to_string();
                c.hit((bx, by, 48.0, 48.0), &act(move |ui| ui.set_pp(&page, j)));
            }
        }
    }

    /// at the card's bottom
    pub fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64, page: &str) {
        c.rule(x, y + 1.0, w, &format!("1px solid {}", c.t.ink));
        let by = y + 1.0 + (65.0 - 48.0) / 2.0;
        self.arrows(c, x, x + w - 48.0, by, page);
        let s = tr!("Page {n} of {of}", n = self.n + 1, of = self.of);
        let sh = c.m(&s, c.t.pageFont, T::default()).1;
        c.txt(&s, c.t.pageFont, x + w / 2.0, by + (48.0 - sh) / 2.0, c.t.ink, centred());
    }

    /// the width `small` takes
    pub fn small_w(&self, c: &Ctx, number: bool) -> f64 {
        if number { 104.0 + c.m(&format!("{}/{}", self.n + 1, self.of), Self::SMALL, T::default()).0 } else { 100.0 }
    }
    const SMALL: &str = "500 13px 'IBM Plex Mono',monospace";
    /// in the compact header, its right edge at `right`, with the page's number or the arrows alone:
    /// the width it takes
    pub fn small(&self, c: &mut Ctx, right: f64, by: f64, page: &str, number: bool) -> f64 {
        let f = Self::SMALL;
        let s = format!("{}/{}", self.n + 1, self.of);
        let th = c.m(&s, f, T::default()).1;
        let total = self.small_w(c, number);
        self.arrows(c, right - total, right - 48.0, by, page);
        if !number {
            return total;
        }
        c.txt(&s, f, right - total + 48.0 + 4.0, by + (48.0 - th) / 2.0, c.t.ink, T::default());
        total
    }
}

// ---- the topics' own ----

/// a ruler `mm` long at `per` design px a millimetre: its length is the measurement, nothing scales it
pub struct Ruler { pub mm: f64, pub per: f64, pub card: bool, label: String, set: Set }

impl Ruler {
    const BAND: f64 = 46.0;
    /// set: -1 shorter, +1 longer
    pub fn new(mm: f64, per: f64, card: bool, set: impl Fn(&mut Ui, i32) + 'static) -> Ruler {
        let label = if card { tr!("A bank card · {width} mm", width = glassine_text::number(85.6, 1)) } else { tr!("{n} cm", n = (mm / 10.0).round_ties_even()) };
        Ruler { mm, per, card, label, set: Rc::new(set) }
    }
}

impl Block for Ruler {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("ruler", (&self.label).into()) }
    fn summ(&self) -> Option<String> { Some(self.label.clone()) }
    fn height(&self, c: &Ctx, _: f64) -> f64 {
        14.0 + c.m(&self.label, c.t.dateFont, T::default()).1 + 10.0 + Self::BAND + 14.0 + gh(48.0, c.t.btnFont) + 14.0 + c.sep()
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let lh = c.txt(&self.label, t.dateFont, x, y + 14.0, t.sub, T::default()).1;
        let (ry, len) = (y + 14.0 + lh + 10.0, self.mm * self.per);
        c.fill(x, ry, len, 1.5, t.ink);
        let nf = font_at(t.dateFont, "11px");
        for i in 0..=self.mm as i32 {
            let mx = x + i as f64 * self.per;
            c.fill(mx - 0.5, ry, 1.0, if i % 10 == 0 { 22.0 } else if i % 5 == 0 { 14.0 } else { 8.0 }, t.ink);
            if i % 10 == 0 && i > 0 && self.per * 10.0 >= 18.0 {
                c.txt(&(i / 10).to_string(), &nf, mx, ry + 24.0, t.ink, centred());
            }
        }
        c.fill(x - 0.75, ry, 1.5, 34.0, t.ink);
        if self.card {
            c.fill(x + len - 0.75, ry, 1.5, 34.0, t.ink);
        }
        let (by, bh, mut bx) = (ry + Self::BAND + 14.0, gh(48.0, t.btnFont), x);
        for (d, glyph, word) in [(-1, "remove", tr!("Shorter")), (1, "add", tr!("Longer"))] {
            let (lw, th) = c.m(word, t.btnFont, T::default());
            let bw = if w < 400.0 { 48.0 } else { 14.0 + 22.0 + 6.0 + lw + 18.0 };
            c.boxed((bx, by, bw, bh), "999px", t.btnBg, t.btnSh, "");
            c.icon(glyph, 22.0, bx + if w < 400.0 { 24.0 } else { 14.0 + 11.0 }, by + bh / 2.0, t.ink);
            if w >= 400.0 {
                c.txt(word, t.btnFont, bx + 14.0 + 22.0 + 6.0, by + (bh - th) / 2.0, t.ink, T::default());
            }
            let set = self.set.clone();
            c.hit((bx, by, bw, bh), &act(move |ui| set(ui, d)));
            bx += bw + 12.0;
        }
        c.rule(x, y + self.height(c, w), w, t.sep);
    }
}

/// the four ways up, as cells. Degrees.
pub struct Rotation { pub auto: bool, pub lock: i32, pub sensor: i32, set: Set }

impl Rotation {
    const NAMES: [&'static str; 4] = [m!("Upright"), m!("Turned right"), m!("Upside down"), m!("Turned left")];
    const SIDES: [&'static str; 4] = [m!("Top at the top"), m!("Top at the right"), m!("Top at the bottom"), m!("Top at the left")];
    pub fn new(auto: bool, lock: i32, sensor: i32, set: impl Fn(&mut Ui, i32) + 'static) -> Rotation { Rotation { auto, lock, sensor, set: Rc::new(set) } }
    fn grid(w: f64) -> (usize, f64) {
        let n = (((w + 8.0) / 92.0).floor() as i32).clamp(1, 4) as usize;
        (n, (w - 8.0 * (n as f64 - 1.0)) / n as f64)
    }
    fn cell_h(c: &Ctx) -> f64 {
        let o = T { lh: Some(1.2), ..T::default() };
        let nh = c.m(tr!("Upright"), &font_at(c.t.dateFont, "13px"), o).1;
        8.0 + 38.0 + 5.0 + 6.0 + nh + 6.0 + c.m(tr!("Top at the top"), &font_at(c.t.dateFont, "11px"), o).1 + 6.0
    }
}

impl Block for Rotation {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("rot", "".into()) }
    fn summ(&self) -> Option<String> {
        let (word, cur) = if self.auto { (tr!("Auto"), self.sensor) } else { (tr!("Locked"), self.lock) };
        Some(format!("{word} · {}", glassine_text::tr(Self::NAMES[(cur / 90).rem_euclid(4) as usize])))
    }
    fn height(&self, c: &Ctx, w: f64) -> f64 {
        let rows = 4usize.div_ceil(Self::grid(w).0) as f64;
        8.0 + rows * Self::cell_h(c) + (rows - 1.0) * 8.0 + 12.0 + c.sep()
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let ((n, cw), ch) = (Self::grid(w), Self::cell_h(c));
        for i in 0..4usize {
            let d = i as i32 * 90;
            let (sel, now) = (!self.auto && self.lock == d, self.auto && self.sensor == d);
            let (cx, cy) = (x + (i % n) as f64 * (cw + 8.0), y + 8.0 + (i / n) as f64 * (ch + 8.0));
            let fg = if sel { t.cardBg } else { t.ink };
            let bd = if now { format!("2px dashed {}", t.ink) } else if sel { format!("{}{}", t.keyline2, t.ink) } else { format!("1px solid {}", t.sub) };
            c.boxed((cx, cy, cw, ch), t.segR, if sel { t.ink } else { "" }, "", &bd);
            // the device, with a T turned to where the screen's top will be
            let (dx, dy) = (cx + (cw - 28.0) / 2.0, cy + 8.0);
            c.boxed((dx, dy, 28.0, 38.0), "4px", "", "", &format!("{}{}", t.keyline, fg));
            c.boxed((dx + 9.0, dy + 38.0 + 6.0 - 2.5, 10.0, 2.5), "1px", fg, "", "");
            let f = font_at(t.rowFont, "16px");
            let (tw, th) = c.m("T", &f, weight(Some(700)));
            let _ = c.cr.save();
            c.cr.translate(dx + 14.0, dy + 19.0);
            c.cr.rotate((d as f64).to_radians());
            c.txt("T", &f, -tw / 2.0, -th / 2.0, fg, weight(Some(700)));
            let _ = c.cr.restore();
            let ny = dy + 38.0 + 5.0 + 6.0;
            let o = T { lh: Some(1.2), maxw: Some(cw - 8.0), ..centred() };
            let nh = c.txt(glassine_text::tr(Self::NAMES[i]), &font_at(t.dateFont, "13px"), cx + cw / 2.0, ny, fg, T { weight: Some(if sel || now { 600 } else { 400 }), ..o }).1;
            if w >= 480.0 || now || sel {
                let tag = if now { tr!("Now") } else if sel { tr!("Locked") } else { glassine_text::tr(Self::SIDES[i]) };
                c.txt(tag, &font_at(t.dateFont, "11px"), cx + cw / 2.0, ny + nh + 6.0, fg, o);
            }
            let set = self.set.clone();
            c.hit((cx, cy, cw, ch), &act(move |ui| set(ui, d)));
        }
        c.rule(x, y + self.height(c, w), w, t.sep);
    }
}

fn byline(name: &str) -> &'static str {
    match name {
        "white" => tr!("Bright paper, crisp ink, nothing in the way"),
        "editorial" => tr!("Serif type and fine rules, set like a good magazine"),
        "stationery" => tr!("Cloth, cardstock and Garamond from the writing desk"),
        _ => tr!("Pencil outlines, a felt marker and washi tape"),
    }
}

/// a theme to choose
#[derive(Clone)]
pub struct Tile { pub name: String, pub t: &'static Theme, pub on: bool, pub act: Act }

impl Tile {
    fn state(&self) -> &'static str { if self.on { tr!("In use") } else { tr!("Tap to use") } }
    fn text_h(&self, c: &Ctx, by: bool, w: f64, gap: f64) -> f64 {
        let mut h = c.m(&self.name, self.t.nameFont, wrap(w)).1;
        if by {
            h += gap + c.m(byline(self.t.name), c.t.dateFont, T { lh: Some(1.35), ..wrap(w) }).1;
        }
        h + gap + c.m(tr!("Tap to use"), c.t.dateFont, wrap(w)).1
    }
    fn text(&self, c: &Ctx, by: bool, x: f64, mut y: f64, w: f64, gap: f64) {
        let t = c.t;
        y += c.txt(&self.name, self.t.nameFont, x, y, t.ink, wrap(w)).1 + gap;
        if by {
            y += c.txt(byline(self.t.name), t.dateFont, x, y, t.ink, T { lh: Some(1.35), ..wrap(w) }).1 + gap;
        }
        c.txt(self.state(), t.dateFont, x, y, t.sub, wrap(w));
    }
}

/// the themes side by side, each with a small bar, card and button of its own
pub struct Themes(pub Vec<Tile>);

const TILE_GAP: f64 = 16.0;

impl Themes {
    fn tw(&self, w: f64) -> f64 { (w - (self.0.len() as f64 - 1.0) * TILE_GAP) / self.0.len() as f64 }
    fn th(c: &Ctx) -> f64 { if c.narrow { 120.0 } else { 250.0 } }
}

impl Block for Themes {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("themes", "".into()) }
    fn summ(&self) -> Option<String> { self.0.iter().find(|t| t.on).map(|t| t.name.clone()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 {
        20.0 + Self::th(c) + 12.0 + self.0.iter().map(|t| t.text_h(c, true, self.tw(w), 2.0)).fold(0.0, f64::max)
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let (th, tw, h) = (Self::th(c), self.tw(w), self.height(c, w));
        for (i, tile) in self.0.iter().enumerate() {
            let (tx, ty, v) = (x + i as f64 * (tw + TILE_GAP), y + 20.0, tile.t);
            let ring = if tile.on { format!("0 0 0 3px {0},0 0 0 6px {1},0 0 0 7px {0}", t.ink, t.paper) } else { format!("0 0 0 1px {}", t.ink) };
            c.boxed((tx, ty, tw, th), "4px", v.paper, &ring, "");
            let _ = c.cr.save();
            css::clip_round(c.cr, (tx, ty, tw, th), 4.0);
            c.fill(tx, ty, tw, 30.0, v.barBg);
            c.rule(tx, ty + 30.0 + border_w(v.barBorder), tw, v.barBorder);
            if v.stitch != "none" {
                for sy in [ty + 4.0, ty + 26.0 - 1.0] {
                    c.rule(tx + 4.0, sy + 1.0, tw - 8.0, &format!("1px dashed {}", v.stitchColor));
                }
            }
            c.boxed((tx + 14.0, ty + 52.0, tw - 28.0, 120.0), v.cardR, v.cardBg, v.cardSh, v.cardBorder);
            let ah = c.txt("Aa", v.headFont, tx + 26.0, ty + 64.0, v.ink, T::default()).1;
            c.fill(tx + 26.0, ty + 64.0 + ah + 9.0, (tw - 52.0) * 0.8, 2.0, v.ink);
            c.fill(tx + 26.0, ty + 64.0 + ah + 20.0, (tw - 52.0) * 0.55, 2.0, v.ink);
            c.boxed((tx + 14.0, ty + th - 22.0 - 22.0, 48.0, 22.0), v.btnR, v.btnBg, v.btnSh, "");
            let _ = c.cr.restore();
            tile.text(c, true, tx, ty + th + 12.0, tw, 2.0);
            c.hit((tx, ty, tw, h - 20.0), &tile.act);
        }
    }
}

/// one theme as a row, for a narrow or low page
pub struct ThemeRow(pub Tile);

impl ThemeRow {
    /// the preview's size, the padding, the text's width, with the byline?
    fn lay(c: &Ctx, w: f64) -> (f64, f64, f64, f64, bool) {
        let pw = if w < 300.0 { 64.0 } else if c.short { 72.0 } else { 92.0 };
        let (ph, rp) = if c.short { (44.0, 8.0) } else { (60.0, 12.0) };
        (pw, ph, rp, w - pw - 16.0 - 16.0 - 26.0, w >= 300.0 && !c.short)
    }
}

impl Block for ThemeRow {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("themes", "".into()) }
    fn summ(&self) -> Option<String> { self.0.on.then(|| self.0.name.clone()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 {
        let (_, ph, rp, tw, by) = Self::lay(c, w);
        6.0 + rp + ph.max(self.0.text_h(c, by, tw, 4.0)).max(26.0) + rp + c.sep()
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let (t, v) = (c.t, self.0.t);
        let (pw, ph, _, tw, by) = Self::lay(c, w);
        let (h, ry) = (self.height(c, w), y + 6.0);
        let mid = ry + (h - 6.0 - c.sep()) / 2.0;
        let py = mid - ph / 2.0;
        c.boxed((x, py, pw, ph), "3px", v.paper, &format!("0 0 0 1px {}", t.ink), "");
        let _ = c.cr.save();
        css::clip_round(c.cr, (x, py, pw, ph), 3.0);
        c.fill(x, py, pw, 12.0, v.barBg);
        c.rule(x, py + 12.0 + border_w(v.barBorder), pw, v.barBorder);
        c.boxed((x + 8.0, py + 17.0, pw - 16.0, ph - 17.0 - 6.0), "3px", v.cardBg, "", v.cardBorder);
        let af = font_only(v.headFont, 15.0);
        let ah = c.m("Aa", &af, T::default()).1;
        c.txt("Aa", &af, x + 8.0 + 6.0, py + 17.0 + (ph - 23.0 - ah) / 2.0, v.ink, T::default());
        let _ = c.cr.restore();
        self.0.text(c, by, x + pw + 16.0, mid - self.0.text_h(c, by, tw, 4.0) / 2.0, tw, 4.0);
        let rx = x + w - 26.0;
        c.boxed((rx, mid - 13.0, 26.0, 26.0), "50%", "", "", &format!("{}{}", t.keyline2, t.ink));
        if self.0.on {
            c.boxed((rx + 7.0, mid - 6.0, 12.0, 12.0), "50%", t.fill, "", "");
        }
        c.rule(x, y + h, w, t.sep);
        c.hit((x, ry, w, h - 6.0), &self.0.act);
    }
}

/// a day's schedule: per row a label, its range and 24 bars, those of the past hours filled
pub struct Curve { pub title: String, pub aside: String, pub rows: Vec<(&'static str, String, Vec<f64>)>, pub now: f64 }

impl Curve {
    fn bar_h(c: &Ctx) -> f64 { if c.short { 22.0 } else { 36.0 } }
    fn top(&self, c: &Ctx) -> (f64, f64, f64) {
        let t = c.t;
        let a = if self.aside.is_empty() { "x" } else { &self.aside };
        brow((css::baseline(c.cr, &self.title, t.lblFont, c.caps()), c.m(&self.title, t.lblFont, c.lbl()).1),
            (c.base(a, t.dateFont), c.m(a, t.dateFont, T::default()).1))
    }
    fn row(c: &Ctx, label: &str, range: &str) -> (f64, f64, f64) {
        let (l, v) = (c.t.rowFont, c.t.valFont);
        brow((c.base(label, l), c.m(label, l, T::default()).1), (c.base(range, v), c.m(range, v, T::default()).1))
    }
}

impl Block for Curve {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("curve", (&self.title).into()) }
    fn summ(&self) -> Option<String> { Some(self.aside.clone()) }
    fn height(&self, c: &Ctx, _: f64) -> f64 {
        let rows: f64 = self.rows.iter().map(|r| Self::row(c, r.0, &r.1).2 + 6.0 + Self::bar_h(c) + 10.0).sum();
        14.0 + self.top(c).2 + 10.0 + rows + c.m("00", c.t.pageFont, T::default()).1 + 12.0 + border_w(c.t.sepSoft)
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let (to, ao, th) = self.top(c);
        c.txt(&self.title, t.lblFont, x, y + 14.0 + to, t.sub, T { ls: ls_em(t.lblLs), ..c.lbl() });
        if !self.aside.is_empty() {
            c.txt(&self.aside, t.dateFont, x + w, y + 14.0 + ao, t.sub, right());
        }
        let mut yy = y + 14.0 + th + 10.0;
        let (bh, bw) = (Self::bar_h(c), (w - 23.0 * 2.0) / 24.0);
        for (label, range, vals) in &self.rows {
            let (lo, vo, rh) = Self::row(c, label, range);
            c.txt(label, t.rowFont, x, yy + lo, t.ink, T::default());
            c.txt(range, t.valFont, x + w, yy + vo, t.ink, right());
            yy += rh + 6.0;
            for (i, v) in vals.iter().enumerate() {
                let h = (v * bh / 100.0).round_ties_even().max(3.0);
                let r = (x + i as f64 * (bw + 2.0), yy + bh - h, bw, h);
                if i as f64 <= self.now.trunc() {
                    c.fill(r.0, r.1, r.2, r.3, t.fill);
                } else {
                    c.boxed(r, "0", "", &format!("inset 0 0 0 1px {}", t.ink), "");
                }
            }
            yy += bh + 10.0;
        }
        let hours = ["00", "06", "12", "18", "24"].map(|s| (s, c.m(s, t.pageFont, T::default()).0));
        let gap = (w - hours.iter().map(|h| h.1).sum::<f64>()) / 4.0;
        let mut ax = x;
        for (s, sw) in hours {
            c.txt(s, t.pageFont, ax, yy, t.sub, T::default());
            ax += sw + gap;
        }
        c.rule(x, y + self.height(c, w), w, t.sepSoft);
    }
}

/// the person's shift of a schedule, -50 to 50 in steps of 5, with Reset
pub struct Offset { label: &'static str, sub: String, val: String, off: i32, set: Set }

impl Offset {
    pub fn new(label: &'static str, sub: String, val: String, off: i32, set: impl Fn(&mut Ui, i32) + 'static) -> Offset { Offset { label, sub, val, off, set: Rc::new(set) } }
    fn top(&self, c: &Ctx, w: f64) -> (f64, (f64, f64, f64)) {
        let t = c.t;
        let (vw, vh) = c.m(&self.val, t.bigFont, T::default());
        let cw = w - vw - 12.0;
        let ch = col_h(c, self.label, &self.sub, cw, Col { gap: 2.0, ..COL });
        let vb = css::font_lh(t.bigFont).map_or_else(|| c.base(&self.val, t.bigFont), |lh| c.base_lh(&self.val, t.bigFont, lh));
        (cw, brow((c.base(self.label, t.rowFont), ch), (vb, vh)))
    }
}

impl Block for Offset {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("offset", self.label.into()) }
    fn summ(&self) -> Option<String> { Some(self.val.clone()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 { 10.0 + self.top(c, w).1 .2 + 4.0 + 48.0 + 6.0 + c.sep() }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let (cw, (lo, vo, top_h)) = self.top(c, w);
        col(c, self.label, &self.sub, x, y + 10.0 + lo, cw, Col { gap: 2.0, ..COL });
        c.txt(&self.val, t.bigFont, x + w, y + 10.0 + vo, t.ink, right());
        let gy = y + 10.0 + top_h + 4.0;
        let reset = tr!("Reset");
        let (rw, rh) = c.m(reset, t.btnFont, T::default());
        let rw = rw + 48.0;
        let (gw, v) = (w - 14.0 - rw, self.off as f64);
        c.boxed((x, gy + px(t.grooveTop), gw, px(t.grooveH)), t.grooveR, t.grooveBg, t.grooveSh, "");
        c.fill(x + gw / 2.0 - 1.0, gy + 8.0, 2.0, 30.0, t.ink);
        if v != 0.0 {
            c.fill(x + gw * (50.0 + v).min(50.0) / 100.0, gy + px(t.fillTop), gw * v.abs() / 100.0, px(t.fillH), t.fill);
        }
        knob(c, x + gw * (50.0 + v) / 100.0, gy);
        let bx = x + w - rw;
        c.boxed((bx, gy, rw, 48.0), "999px", t.btnBg, t.btnSh, "");
        c.txt(reset, t.btnFont, bx + 24.0, gy + (48.0 - rh) / 2.0, if v != 0.0 { t.ink } else { c.off }, T::default());
        if v != 0.0 {
            let set = self.set.clone();
            c.hit((bx, gy, rw, 48.0), &act(move |ui| set(ui, 0)));
        }
        c.rule(x, y + self.height(c, w), w, t.sep);
        let set = self.set.clone();
        c.hit_at((x - 10.0, gy, gw + 20.0, 48.0),
            Rc::new(move |ui, ex, _| set(ui, (((ex - x) / gw * 100.0 - 50.0) / 5.0).round_ties_even().clamp(-10.0, 10.0) as i32 * 5)), None);
    }
}
