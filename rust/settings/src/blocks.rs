// SPDX-License-Identifier: GPL-2.0-or-later
//! The rows of a page: each lays itself out for a width and draws itself; its height includes the
//! rule under it. The sizes are the design's, in design pixels.
use crate::css::{self, border_w, gh, ls_em, T};
use crate::theme::Theme;
use crate::ui::Action;
use cairo::Context;

pub type Rect = (f64, f64, f64, f64);

/// what rows draw with
pub struct Ctx<'a> {
    pub cr: &'a Context,
    pub t: &'static Theme,
    /// White's "dim": what can't be used
    pub off: &'static str,
    /// the surface's device scale
    pub scale: f64,
    pub hits: Vec<(Rect, Action)>,
}

impl Ctx<'_> {
    pub fn txt(&self, s: &str, f: &str, x: f64, y: f64, col: &str, o: T) -> (f64, f64) { css::text(self.cr, s, f, x, y, col, o) }
    pub fn m(&self, s: &str, f: &str, o: T) -> (f64, f64) { css::measure(self.cr, s, f, o) }
    pub fn icon(&self, name: &str, sz: f64, cx: f64, cy: f64, col: &str) { css::icon(self.cr, name, sz, cx, cy, col, self.scale) }
    pub fn boxed(&self, r: Rect, radius: &str, bg: &str, sh: &str, bd: &str) { css::boxed(self.cr, r.0, r.1, r.2, r.3, radius, bg, sh, bd) }
    pub fn rule(&self, x: f64, y: f64, w: f64, bd: &str) { css::rule(self.cr, x, y, w, bd) }
    fn caps(&self) -> (&'static str, &'static str) { (self.t.lblVar, self.t.lblCase) }
    fn lbl(&self) -> T<'static> { T { caps: Some(self.caps()), ..T::default() } }
}

fn wrap<'a>(w: f64) -> T<'a> { T { maxw: Some(w), wrap: true, ..T::default() } }

/// how a label stands over its sub line
#[derive(Clone, Copy)]
struct Col { weight: Option<i32>, sub_w: Option<f64> }
const GAP: f64 = 6.0;

fn col_h(c: &Ctx, label: &str, sub: &str, w: f64, o: Col) -> f64 {
    let mut h = if label.is_empty() { 0.0 } else { c.m(label, c.t.rowFont, T { weight: o.weight, ..wrap(w) }).1 };
    if !sub.is_empty() {
        h += GAP + c.m(sub, c.t.dateFont, wrap(o.sub_w.unwrap_or(w))).1;
    }
    h
}

/// draws it with its top at y; the label's width
#[allow(clippy::too_many_arguments)]
fn col(c: &Ctx, label: &str, sub: &str, x: f64, y: f64, w: f64, o: Col) -> f64 {
    let (lw, lh) = if label.is_empty() { (0.0, 0.0) } else { c.txt(label, c.t.rowFont, x, y, c.t.ink, T { weight: o.weight, ..wrap(w) }) };
    if !sub.is_empty() {
        c.txt(sub, c.t.dateFont, x, y + lh + GAP, c.t.sub, wrap(o.sub_w.unwrap_or(w)));
    }
    lw
}

pub enum Block {
    Head { label: String, aside: String },
    Toggle { label: String, sub: String, on: bool, act: Action },
    /// a row that opens something: icon, label (with a lock), sub line, chevron
    Item { label: String, sub: String, icon: &'static str, lock: bool, bold: bool, act: Action },
    Kv { label: String, val: String },
    Button { label: String, icon: &'static str, primary: bool, off: bool, act: Action },
    Field { label: String, val: String, hint: &'static str, caret: bool, act: Option<Action> },
    Note(String),
}

/// the pager of a page too tall for the card
#[derive(Clone, Copy)]
pub struct Pager { pub n: usize, pub of: usize }

impl Block {
    pub fn is_head(&self) -> bool { matches!(self, Block::Head { .. }) }
    /// a row with a chevron: alone in its section it needs no head
    pub fn is_link(&self) -> bool { matches!(self, Block::Item { .. }) }

    pub fn height(&self, c: &Ctx, w: f64) -> f64 {
        let t = c.t;
        let sep = border_w(t.sep);
        match self {
            Block::Head { label, aside } => 20.0 + head(c, label, aside, w).rh + 9.0 + border_w(t.sepSoft),
            Block::Toggle { label, sub, on, .. } => {
                (12.0 + col_h(c, label, sub, toggle_w(c, *on, w), Col { weight: None, sub_w: None }).max(36.0) + 14.0).max(58.0) + sep
            }
            Block::Item { label, sub, lock, bold, .. } => (26.0 + item_h(c, label, sub, *lock, *bold, w).max(26.0) + sep).max(58.0),
            Block::Kv { label, val } => {
                let (_, vh, lh) = kv(c, label, val, w);
                (26.0 + lh.max(vh)).max(52.0) + sep
            }
            Block::Button { .. } => 22.0 + gh(48.0, t.btnFont) + 6.0,
            Block::Field { label, .. } => 18.0 + c.m(label, t.lblFont, c.lbl()).1 + 10.0 + gh(52.0, t.fieldFont) + 8.0,
            Block::Note(s) => 16.0 + c.m(s, t.dateFont, wrap(w)).1 + 10.0,
        }
    }

    pub fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let sep = border_w(t.sep);
        let h = self.height(c, w);
        match self {
            Block::Head { label, aside } => {
                let l = head(c, label, aside, w);
                c.txt(label, t.lblFont, x, y + 20.0 + l.label, t.lblCol, T { ls: ls_em(t.lblLs), maxw: Some(w), ..c.lbl() });
                if let Some(a) = l.aside {
                    c.txt(aside, t.dateFont, x + w, y + 20.0 + a, t.sub, T { align: 2, maxw: Some(l.aside_w), ..T::default() });
                }
                c.rule(x, y + h, w, t.sepSoft);
            }
            Block::Toggle { label, sub, on, act } => {
                let mid = y + 12.0 + (h - 26.0 - sep) / 2.0;
                let (tw, o) = (toggle_w(c, *on, w), Col { weight: None, sub_w: None });
                col(c, label, sub, x, mid - col_h(c, label, sub, tw, o) / 2.0, tw, o);
                let (sx, sy) = (x + w - 64.0, mid - 18.0);
                if w > 300.0 {
                    let s = state(*on);
                    let sh = c.m(s, t.onLblFont, c.lbl()).1;
                    c.txt(s, t.onLblFont, sx - 14.0, mid - sh / 2.0, t.ink, T { align: 2, ls: 0.16, ..c.lbl() });
                }
                let (bg, sh, knob, kx) = if *on { (t.swOnBg, t.swOnSh, t.swKOn, sx + 64.0 - 5.5 - 25.0) } else { (t.swOffBg, t.swOffSh, t.swKOff, sx + 5.5) };
                c.boxed((sx, sy, 64.0, 36.0), "999px", bg, sh, "");
                c.boxed((kx, sy + 5.5, 25.0, 25.0), "50%", knob, "", t.swKBd);
                c.rule(x, y + h, w, t.sep);
                c.hits.push(((x, y, w, h), act.clone()));
            }
            Block::Item { label, sub, icon, lock, bold, act } => {
                let mid = y + 12.0 + (h - 26.0 - sep) / 2.0;
                c.icon("chevron_right", 26.0, x + w - 13.0, mid, t.ink);
                c.icon(icon, 22.0, x + 12.0, mid, t.ink);
                let (lw, o) = item_w(*bold, w);
                let lbl_w = lw - if *lock { 22.0 } else { 0.0 };
                let top = mid - item_h(c, label, sub, *lock, *bold, w) / 2.0;
                let tw = col(c, label, sub, x + ITEM_X, top, lbl_w, o);
                if *lock {
                    let lh = c.m(label, t.rowFont, T { weight: o.weight, ..wrap(lw - 22.0) }).1;
                    c.icon("lock", 16.0, x + ITEM_X + tw + 6.0 + 8.0, top + lh / 2.0, t.sub);
                }
                c.rule(x, y + h, w, t.sep);
                c.hits.insert(0, ((x, y, w, h), act.clone()));
            }
            Block::Kv { label, val } => {
                let (vw, vh, lh) = kv(c, label, val, w);
                let ch = h - sep;
                c.txt(label, t.rowFont, x, y + (ch - lh) / 2.0, t.ink, wrap(w - vw - 16.0));
                c.txt(val, t.valFont, x + w, y + (ch - vh) / 2.0, t.ink, T { align: 2, maxw: Some(vw), ..T::default() });
                c.rule(x, y + h, w, t.sep);
            }
            Block::Button { label, icon, primary, off, act } => {
                let bh = gh(48.0, t.btnFont);
                let prim = *primary && !off;
                let (bg, sh) = if prim { (t.pwrBg, t.pwrSh) } else { (t.btnBg, t.btnSh) };
                let fg = if *off { c.off } else if prim { t.pwrFg } else { t.ink };
                let o = T { weight: prim.then_some(600), ..T::default() };
                let (lw, lh) = c.m(label, t.btnFont, o);
                let r = (x, y + 22.0, 14.0 + 22.0 + 6.0 + lw + 22.0, bh);
                c.boxed(r, "999px", bg, sh, "");
                c.icon(icon, 22.0, x + 14.0 + 11.0, r.1 + bh / 2.0, fg);
                c.txt(label, t.btnFont, x + 14.0 + 22.0 + 6.0, r.1 + (bh - lh) / 2.0, fg, o);
                if !off {
                    c.hits.push((r, act.clone()));
                }
            }
            Block::Field { label, val, hint, caret, act } => {
                let lh = c.m(label, t.lblFont, c.lbl()).1;
                c.txt(label, t.lblFont, x, y + 18.0, t.lblCol, T { ls: ls_em(t.lblLs), ..c.lbl() });
                let (fy, fh) = (y + 18.0 + lh + 10.0, gh(52.0, t.fieldFont));
                let mut ring = format!("{}{}", t.keyring, t.ink);
                if *caret {
                    ring += &format!(",0 0 0 2px {},0 0 0 4px {}", t.paper, t.ink);
                }
                c.boxed((x, fy, w, fh), t.trayR, t.paper, &ring, "");
                let one = T { maxw: Some(w - 60.0), ..T::default() };
                let mut vw = 0.0;
                if !val.is_empty() {
                    let m = c.m(val, t.fieldFont, one);
                    vw = m.0;
                    c.txt(val, t.fieldFont, x + 14.0, fy + (fh - m.1) / 2.0, t.ink, one);
                }
                if let Some(a) = act {
                    c.hits.push(((x, fy, w, fh), a.clone()));
                }
                if *caret {
                    let cx = x + 14.0 + vw + 2.0;
                    css::fill(c.cr, cx, fy + (fh - 24.0) / 2.0, 2.0, 24.0, t.ink);
                    if !hint.is_empty() && val.is_empty() {
                        let ph = c.m(hint, t.dateFont, T::default()).1;
                        c.txt(hint, t.dateFont, cx + 2.0 + 8.0, fy + (fh - ph) / 2.0, t.sub, T::default());
                    }
                }
            }
            Block::Note(s) => {
                c.txt(s, t.dateFont, x, y + 16.0, t.sub, wrap(w));
            }
        }
    }
}

fn state(on: bool) -> &'static str { if on { "On" } else { "Off" } }

/// the width a switch leaves for its words
fn toggle_w(c: &Ctx, on: bool, w: f64) -> f64 {
    let s = if w > 300.0 { c.m(state(on), c.t.onLblFont, c.lbl()).0 + 14.0 } else { 0.0 };
    w - 14.0 - s - 64.0
}

const ITEM_X: f64 = 24.0 + 14.0;

fn item_w(bold: bool, w: f64) -> (f64, Col) {
    let lw = w - (26.0 + 14.0) - ITEM_X;
    (lw, Col { weight: Some(if bold { 600 } else { 400 }), sub_w: Some(lw) })
}

fn item_h(c: &Ctx, label: &str, sub: &str, lock: bool, bold: bool, w: f64) -> f64 {
    let (lw, o) = item_w(bold, w);
    col_h(c, label, sub, lw - if lock { 22.0 } else { 0.0 }, o)
}

/// value width, value height, label height
fn kv(c: &Ctx, label: &str, val: &str, w: f64) -> (f64, f64, f64) {
    let (vw, vh) = c.m(val, c.t.valFont, T::default());
    let vw = vw.min(0.6 * w);
    (vw, vh, c.m(label, c.t.rowFont, wrap(w - vw - 16.0)).1)
}

struct HeadLay { label: f64, aside: Option<f64>, aside_w: f64, rh: f64 }

/// the label and what stands at its right, on one baseline
fn head(c: &Ctx, label: &str, aside: &str, w: f64) -> HeadLay {
    let t = c.t;
    let (lw, lh) = c.m(label, t.lblFont, c.lbl());
    let aw = w - lw - 12.0;
    if aside.is_empty() || w <= 380.0 || aw < 20.0 {
        return HeadLay { label: 0.0, aside: None, aside_w: aw, rh: lh };
    }
    let lb = css::baseline(c.cr, label, t.lblFont, c.caps());
    let ab = css::baseline(c.cr, aside, t.dateFont, ("normal", "none"));
    let ah = c.m(aside, t.dateFont, T { maxw: Some(aw), ..T::default() }).1;
    let m = lb.max(ab);
    HeadLay { label: m - lb, aside: Some(m - ab), aside_w: aw, rh: (m - lb + lh).max(m - ab + ah) }
}

impl Pager {
    pub const H: f64 = 66.0;

    fn arrows(&self, c: &mut Ctx, left: f64, right: f64, by: f64, page: &str) {
        let t = c.t;
        for (bx, glyph, ok, back) in [(left, "chevron_left", self.n > 0, true), (right, "chevron_right", self.n + 1 < self.of, false)] {
            c.boxed((bx, by, 48.0, 48.0), "999px", t.btnBg, t.btnSh, "");
            c.icon(glyph, 26.0, bx + 24.0, by + 24.0, if ok { t.ink } else { c.off });
            if ok {
                c.hits.push(((bx, by, 48.0, 48.0), Action::Page(page.into(), if back { self.n - 1 } else { self.n + 1 })));
            }
        }
    }

    /// at the card's bottom
    pub fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64, page: &str) {
        c.rule(x, y + 1.0, w, &format!("1px solid {}", c.t.ink));
        let by = y + 1.0 + (65.0 - 48.0) / 2.0;
        self.arrows(c, x, x + w - 48.0, by, page);
        let s = format!("Page {} of {}", self.n + 1, self.of);
        let sh = c.m(&s, c.t.pageFont, T::default()).1;
        c.txt(&s, c.t.pageFont, x + w / 2.0, by + (48.0 - sh) / 2.0, c.t.ink, T { align: 1, ..T::default() });
    }

    /// in the compact header, its right edge at `right`: the width it takes
    pub fn small(&self, c: &mut Ctx, right: f64, by: f64, page: &str) -> f64 {
        let f = "500 13px 'IBM Plex Mono',monospace";
        let s = format!("{}/{}", self.n + 1, self.of);
        let (tw, th) = c.m(&s, f, T::default());
        let total = 48.0 + 4.0 + tw + 4.0 + 48.0;
        self.arrows(c, right - total, right - 48.0, by, page);
        c.txt(&s, f, right - total + 48.0 + 4.0, by + (48.0 - th) / 2.0, c.t.ink, T::default());
        total
    }
}
