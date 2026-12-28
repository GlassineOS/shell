// SPDX-License-Identifier: GPL-2.0-or-later
//! Draws the setup: the header, the step in the middle and the footer, and the parts the steps are
//! made of (steps.rs).
use super::theme::{On, Theme, EINK, PAPER};
use super::{act, data, Act, Fld, Setup, Step};
use crate::blocks::Rect;
use crate::css::{self, border_w, ls_em, px, T};
use cairo::Context;
use glassine_text::tr;
use glassine_ui::{decoration_size, DecorationUse, Draw, Metrics, Paint, UnderlayPlace};

#[derive(Default)]
pub struct Drawn { /** the last on top */ pub hits: Vec<(Rect, Act)>, /** how far the step can move up; 0: it fits */ pub max_scroll: f64, /** the fields: their top and height before the step was moved */ pub fields: Vec<(Fld, f64, f64)>, /** the edges between which the step is seen */ pub view: (f64, f64) }

/// a step this narrow puts below each other what else stands side by side
pub const NARROW: f64 = 560.0;

pub fn themes() -> &'static [Theme] { if glassine_ui::scheme() == "paper" { PAPER } else { EINK } }
fn theme(name: &str) -> &'static Theme { themes().iter().find(|t| t.name == name).unwrap_or(&themes()[0]) }

/// the CSS font f, its size as many times as large
pub fn times(f: &str, by: f64) -> String { if by == 1.0 { f.into() } else { css::font_at(f, &format!("{}px", css::six(css::font_px(f) * by))) } }

/// the CSS font f in another size and line height: "40px/1"
pub fn sized(f: &str, size: &str) -> String {
    f.split(' ').map(|w| if w.starts_with(|c: char| c.is_ascii_digit()) && w.contains("px") { size } else { w }).collect::<Vec<_>>().join(" ")
}

/// a step's title and what it is for
fn heading(a: &Setup) -> (&'static str, String) {
    let (t, l) = match a.s.step {
        Step::Welcome => (tr!("Welcome to GlassineOS"), tr!("A Linux system for reading, writing and notes. Setup takes about five minutes, and nothing is written until the last step.")),
        Step::Look => (tr!("Choose a look"), tr!("The voice sets type, edges and words. This page already follows your choice.")),
        Step::Location => (tr!("Where are you?"), tr!("Sets the time zone, the clock and how dates and numbers are written.")),
        Step::Keyboard => (tr!("Keyboard layout"), tr!("For an attached keyboard and the on-screen one. Keys you type light up below.")),
        Step::Network => (tr!("Connect to Wi-Fi"), tr!("Needed for software packs and the time. You can skip this and connect later.")),
        Step::Account => (tr!("Your account"), tr!("The only account on the tablet. Its password guards your files.")),
        Step::Software => return (tr!("Software packs"), tr!("Pick what you want installed now. {count} selected.", count = a.s.chosen.len())),
        Step::Review => (tr!("Set up this tablet?"), tr!("Nothing changes until you tap Install. Tap a row to change it.")),
        Step::Installing | Step::Done => (tr!("Setting up"), tr!("About six minutes. Keep the tablet on charge or above 30 %.")),
    };
    (t, l.into())
}

pub struct Pen<'a> {
    pub cr: &'a Context,
    pub a: &'a Setup,
    pub k: &'static Theme,
    /// Larger text
    pub scale: f64,
    /// the surface's device scale
    pub device: f64,
    pub hits: Vec<(Rect, Act)>,
    /// the lowest edge drawn so far
    pub low: f64,
    pub fields: Vec<(Fld, f64, f64)>,
}

pub fn draw(a: &mut Setup, cr: &Context, (w, h): (f64, f64), device: f64, mm: f64) -> Drawn {
    let k = theme(&a.s.voice);
    let (v, s) = (glassine_ui::voice(k.name), crate::css::theme(k.name));
    glassine_ui::metrics_set(Metrics { mm_per_px: mm, text_factor: a.display.text as f64 / 100.0, body_px: px(s.bodyPx), row_px: px(s.rowPx) });
    css::set_autograph(a.display.autograph && glassine_ui::font_installed());
    let a = &*a;
    let mut p = Pen { cr, a, k, scale: if a.s.big && a.s.step != Step::Welcome { 1.15 } else { 1.0 }, device, hits: Vec::new(), low: 0.0, fields: Vec::new() };
    css::fill(cr, 0.0, 0.0, w, h, k.paper);
    // with the on-screen keyboard on a small screen, what is left is for the fields
    let typing = h < 400.0;
    let head = if typing { 0.0 } else { px(k.headH) };
    if !typing {
        p.header(w, head);
    }
    let status = p.status();
    let line = !typing && w - 64.0 < NARROW && !status.is_empty();
    let foot = if a.s.step == Step::Installing { 0.0 } else if typing { 60.0 } else if line { 108.0 } else { 84.0 };
    let _ = cr.save();
    cr.rectangle(0.0, head, w, h - head - foot);
    cr.clip();
    Paint::new(cr, v).underlay(UnderlayPlace::Corner, a.at().unwrap_or(0) as u32, 0.0, head, w, h - head - foot, 0.0);
    let off = a.s.scroll;
    if off != 0.0 {
        cr.translate(0.0, -off);
    }
    let first = p.hits.len();
    p.low = 0.0;
    let (x, mut y, bw) = (32.0, head + border_w(k.headRule) + 26.0, w - 64.0);
    if a.s.step != Step::Done {
        y = p.page_head(x, y, bw);
    }
    p.step(x, y, bw, h - foot - 18.0);
    let _ = cr.restore();
    let max_scroll = (p.low + 18.0 - (h - foot)).ceil().max(0.0);
    if off != 0.0 {
        // the targets where they are seen, cut to the step's place
        let (top, end) = (head, h - foot);
        let body = p.hits.split_off(first);
        p.hits.extend(body.into_iter().filter_map(|((x, y, w, h), f)| {
            let (y0, y1) = ((y - off).max(top), (y - off + h).min(end));
            (y1 > y0).then_some(((x, y0, w, y1 - y0), f))
        }));
    }
    if foot > 0.0 {
        p.footer(h - foot, w, foot, &status, line);
    }
    let min = glassine_ui::min_tap();
    for (r, _) in p.hits.iter_mut().filter(|h| h.0.2 < min || h.0.3 < min) {
        let (w, h) = (r.2.max(min), r.3.max(min));
        *r = (r.0 - (w - r.2) / 2.0, r.1 - (h - r.3) / 2.0, w, h);
    }
    if let Some(i) = a.s.kfocus.filter(|_| !p.hits.is_empty()) {
        let (x, y, w, h) = p.hits[i % p.hits.len()].0;
        let col = if y < head && k.name == "stationery" { k.focusHead } else { k.focusCol };
        let o = px(k.focusOff) + px(k.focusW);
        css::boxed(cr, x - o, y - o, w + 2.0 * o, h + 2.0 * o, k.focusR, "", &format!("inset 0 0 0 {} {col}", k.focusW), "");
    }
    Drawn { hits: p.hits, max_scroll, fields: p.fields, view: (head, h - foot) }
}

/// what a field shows, and where
pub struct Input<'a> { pub at: Rect, pub is: Fld, pub text: &'a str, pub hidden: bool, pub icon: &'a str, pub ls: f64, pub bg: &'static str }

impl Pen<'_> {
    pub fn f(&self, f: &str) -> String { times(f, self.scale) }

    pub fn hit(&mut self, r: Rect, f: Act) {
        self.low = self.low.max(r.1 + r.3);
        self.hits.push((r, f));
    }

    pub fn txt(&mut self, s: &str, f: &str, x: f64, y: f64, col: &str, o: T) -> (f64, f64) {
        let r = css::text(self.cr, s, f, x, y, col, o);
        self.low = self.low.max(y + r.1);
        r
    }
    pub fn size(&self, s: &str, f: &str, o: T) -> (f64, f64) { css::measure(self.cr, s, f, o) }
    /// centred on cy
    pub fn mid(&mut self, s: &str, f: &str, x: f64, cy: f64, col: &str, o: T) {
        let h = self.size(s, f, o).1;
        self.txt(s, f, x, cy - h / 2.0, col, o);
    }
    pub fn icon(&self, name: &str, sz: f64, cx: f64, cy: f64, col: &str) { css::icon(self.cr, name, sz, cx, cy, col, self.device) }
    pub fn boxed(&self, r: Rect, radius: &str, bg: &str, sh: &str) {
        let bg = if bg == "transparent" { self.k.paper } else { bg };
        css::boxed(self.cr, r.0, r.1, r.2, r.3, radius, bg, if sh == "none" { "" } else { sh }, "");
    }
    pub fn rule(&self, x: f64, y: f64, w: f64, bd: &str) { css::rule(self.cr, x, y, w, bd) }
    pub fn caps(&self) -> Option<(&'static str, &'static str)> { Some((self.k.lblVar, self.k.lblCase)) }

    /// a small heading, over a rule when `rule` is its width; its height
    pub fn label(&mut self, s: &str, x: f64, y: f64, rule: Option<f64>) -> f64 {
        let (k, f, caps) = (self.k, self.f(self.k.lbl), self.caps());
        let h = self.size(s, &f, T { caps, ..T::default() }).1;
        self.txt(s, &f, x, y, k.lblC, T { caps, ls: ls_em(k.lblLs), ..T::default() });
        let Some(w) = rule else { return h };
        self.rule(x, y + h + 6.0, w, k.sepStrong);
        h + 6.0 + border_w(k.sepStrong)
    }

    /// its right edge at rx
    pub fn toggle(&mut self, rx: f64, cy: f64, on: bool, f: impl Fn(&mut Setup) + 'static) {
        let (k, x) = (self.k, rx - 56.0);
        self.boxed((x, cy - 16.0, 56.0, 32.0), "16px", if on { k.accent } else { k.paper }, &format!("{}{}", k.keyring, k.ink));
        self.boxed((x + if on { 27.0 } else { 3.0 }, cy - 13.0, 26.0, 26.0), "13px", if on { k.onAccent } else { k.ink }, "");
        self.hit((x - 8.0, cy - 24.0, 72.0, 48.0), act(f));
    }

    /// a row with a toggle; on a narrow screen its words go on the next line before they meet it
    pub fn switch(&mut self, (x, y, w, h): Rect, label: &str, sub: &str, last: bool, on: bool, set: impl Fn(&mut Setup) + 'static) -> f64 {
        if w >= NARROW {
            return self.row((x, y, w, h), label, sub, last, |p, rx, cy| p.toggle(rx, cy, on, set));
        }
        let (k, f, sf, o) = (self.k, self.f(self.k.row), self.f(self.k.sub), T { maxw: Some(w - 72.0), wrap: true, ..T::default() });
        let (lh, sh) = (self.size(label, &f, o).1, self.size(sub, &sf, o).1);
        let h = h.max(lh + sh + 18.0);
        let ty = y + (h - lh - sh - 2.0) / 2.0;
        self.txt(label, &f, x, ty, k.ink, o);
        self.txt(sub, &sf, x, ty + lh + 2.0, k.soft, o);
        self.toggle(x + w, y + h / 2.0, on, set);
        if last {
            return y + h;
        }
        self.rule(x, y + h, w, k.sep);
        y + h + border_w(k.sep)
    }

    pub fn button_w(&self, label: &str, icon: bool, primary: bool) -> f64 {
        self.size(label, &self.f(self.k.btnF), T::default()).0 + if primary { 38.0 } else if icon { 30.0 } else { 28.0 } + if icon { 28.0 } else { 0.0 }
    }

    /// a button with its icon in front; its width
    pub fn button(&mut self, x: f64, y: f64, label: &str, icon: Option<&str>, f: impl Fn(&mut Setup) + 'static) -> f64 {
        let (k, w, h) = (self.k, self.button_w(label, icon.is_some(), false), if icon.is_some() { 48.0 } else { 40.0 });
        self.boxed((x, y, w, h), k.btnR, k.btnBg, k.btnSh);
        let mut tx = x + if icon.is_some() { 12.0 } else { 14.0 };
        if let Some(i) = icon {
            self.icon(i, 22.0, tx + 11.0, y + h / 2.0, k.ink);
            tx += 28.0;
        }
        let bf = self.f(k.btnF);
        self.mid(label, &bf, tx, y + h / 2.0, k.ink, T::default());
        self.hit((x, y, w, h), act(f));
        w
    }

    /// the button for what comes next, its icon behind; grey without something to do; its width
    pub fn primary(&mut self, x: f64, y: f64, label: &str, icon: Option<&str>, f: Option<Act>) -> f64 {
        let (k, w, bf) = (self.k, self.button_w(label, icon.is_some(), true), self.f(self.k.btnF));
        let fg = if f.is_some() { k.priFg } else { k.dim };
        if f.is_some() {
            self.boxed((x, y, w, 48.0), k.btnR, k.priBg, k.priSh);
        } else {
            self.boxed((x, y, w, 48.0), k.btnR, "", &format!("{}{}", k.keyring, k.dim));
        }
        self.mid(label, &bf, x + 22.0, y + 24.0, fg, T::default());
        if let Some(i) = icon {
            self.icon(i, 22.0, x + w - 27.0, y + 24.0, fg);
        }
        if let Some(f) = f {
            self.hit((x, y, w, 48.0), f);
        }
        w
    }

    /// the ground of a row in a list; its text's colour
    pub fn row_bg(&self, r: Rect, on: bool) -> &'static str {
        let On { bg, fg, sh } = &self.k.sel;
        if !on {
            return self.k.ink;
        }
        self.boxed(r, self.k.rowR, bg, sh);
        fg
    }

    pub fn input(&mut self, i: Input) {
        let (k, (x, y, w, h), f) = (self.k, i.at, self.f(self.k.row));
        let focus = self.a.focused() == Some(i.is);
        self.boxed(i.at, k.fieldR, if i.bg.is_empty() { k.fieldBg } else { i.bg }, if focus { k.fieldFocus } else { k.field });
        let mut tx = x + 14.0;
        if !i.icon.is_empty() {
            self.icon(i.icon, 20.0, tx + 10.0, y + h / 2.0, k.ink);
            tx += 30.0;
        }
        let shown = i.text.to_string() + if focus { &self.a.preedit } else { "" };
        let shown = if i.hidden && !self.a.s.show_pw { "•".repeat(shown.chars().count()) } else { shown };
        let ls = if i.hidden && self.a.s.show_pw { 0.0 } else { i.ls };
        self.mid(&shown, &f, tx, y + h / 2.0, k.ink, T { ls, maxw: Some(w - (tx - x) - 50.0), ..T::default() });
        if focus {
            let tw = if shown.is_empty() { 0.0 } else { self.size(&shown, &f, T::default()).0 + shown.chars().count() as f64 * ls * css::drawn_px(&f) };
            css::fill(self.cr, (tx + tw + 2.0).min(x + w - 50.0), y + h / 2.0 - 11.0, 2.0, 22.0, k.pen);
        }
        let is = i.is;
        self.fields.push((is, y, h));
        self.hit(i.at, act(move |a| a.focus(is)));
    }

    /// the eye at a password's right end
    pub fn eye(&mut self, rx: f64, y: f64, h: f64) {
        self.icon(if self.a.s.show_pw { "visibility_off" } else { "visibility" }, 22.0, rx - 25.0, y + h / 2.0, self.k.ink);
        self.hit((rx - 48.0, y, 48.0, h), act(|a| a.s.show_pw = !a.s.show_pw));
    }

    /// a row: a label, a line under it, and what stands at its right end; the y below
    pub fn row(&mut self, (x, y, w, h): Rect, label: &str, sub: &str, last: bool, right: impl FnOnce(&mut Self, f64, f64)) -> f64 {
        let (k, f, sf) = (self.k, self.f(self.k.row), self.f(self.k.sub));
        let lh = self.size(label, &f, T::default()).1;
        let sh = if sub.is_empty() { 0.0 } else { 2.0 + self.size(sub, &sf, T::default()).1 };
        let ty = y + (h - lh - sh) / 2.0;
        self.txt(label, &f, x, ty, k.ink, T::default());
        if !sub.is_empty() {
            self.txt(sub, &sf, x, ty + lh + 2.0, k.soft, T::default());
        }
        right(self, x + w, y + h / 2.0);
        if last {
            return y + h;
        }
        self.rule(x, y + h, w, k.sep);
        y + h + border_w(k.sep)
    }

    /// choices side by side, their right edge at rx
    pub fn choices<V: Copy + PartialEq + 'static>(&mut self, rx: f64, cy: f64, opts: &[(V, &str)], cur: V, f: fn(&mut Setup, V)) {
        let (k, font) = (self.k, self.f(self.k.row));
        let bold = |on: bool| T { weight: on.then_some(600), ..T::default() };
        let tw = self.choices_w(opts, cur);
        self.boxed((rx - tw, cy - 23.0, tw, 46.0), k.btnR, k.paper, k.traySh);
        let mut x = rx - tw + 3.0;
        for &(v, label) in opts {
            let on = v == cur;
            let w = self.size(label, &font, bold(on)).0 + 32.0;
            let (bg, fg, sh) = if on { (k.segOn.bg, k.segOn.fg, k.segOn.sh) } else { (k.paper, k.ink, "") };
            self.boxed((x, cy - 20.0, w, 40.0), k.segR, bg, sh);
            self.mid(label, &font, x + 16.0, cy, fg, bold(on));
            self.hit((x, cy - 24.0, w, 48.0), act(move |a| f(a, v)));
            x += w + 3.0;
        }
    }
    pub fn choices_w<V: PartialEq>(&self, opts: &[(V, &str)], cur: V) -> f64 {
        let f = self.f(self.k.row);
        opts.iter().map(|(v, l)| self.size(l, &f, T { weight: (*v == cur).then_some(600), ..T::default() }).0 + 32.0).sum::<f64>() + 3.0 * (opts.len() + 1) as f64
    }

    /// the mark: a sheet, a highlighted one over it, a stroke of the pen
    pub fn logo(&self, x: f64, y: f64, size: f64, fg: &str) {
        let (cr, k, large) = (self.cr, self.k, size >= 60.0);
        let col = |c: &str| if let Some((r, g, b, a)) = css::color(c) { cr.set_source_rgba(r, g, b, a) };
        let _ = cr.save();
        cr.translate(x, y);
        cr.scale(size / 48.0, size / 48.0);
        css::rrect(cr, 2.0, 4.0, 30.0, 34.0, [5.0; 4]);
        col(fg);
        cr.set_line_width(if large { 2.0 } else { 2.5 });
        let _ = cr.stroke();
        cr.translate(29.0, 27.0);
        cr.rotate(6f64.to_radians());
        cr.translate(-29.0, -27.0);
        css::rrect(cr, 14.0, 10.0, 30.0, 34.0, [5.0; 4]);
        col(k.highlight);
        let _ = cr.fill_preserve();
        if large {
            col(k.ink);
            cr.set_line_width(1.0);
            let _ = cr.stroke();
        }
        cr.new_path();
        cr.move_to(20.0, 30.0);
        cr.curve_to(26.0, 24.0, 30.0, 34.0, 38.0, 26.0);
        col(k.pen);
        cr.set_line_width(if large { 2.5 } else { 3.0 });
        cr.set_line_cap(cairo::LineCap::Round);
        let _ = cr.stroke();
        let _ = cr.restore();
    }

    fn header(&mut self, w: f64, h: f64) {
        let (k, a) = (self.k, self.a);
        css::fill(self.cr, 0.0, 0.0, w, h, k.headBg);
        if k.headRule != "none" {
            self.rule(0.0, h, w, k.headRule);
        }
        if k.stitch != "none" {
            for y in [7.0, h - 8.5] {
                self.rule(7.0, y, w - 14.0, &format!("1.5px dashed {}", k.gilt));
            }
        }
        self.logo(24.0, (h - 34.0) / 2.0, 34.0, k.headFg);
        let caps = Some((k.brandVar, "none"));
        let sub = match (self.a.at(), a.s.step) {
            (Some(_), _) => if k.name == "white" { tr!("First-run setup") } else { tr!("first-run setup") },
            (_, Step::Installing) => tr!("Installing"),
            _ => tr!("Setup complete"),
        };
        let (bh, sh) = (self.size("GlassineOS", k.brand, T { caps, ..T::default() }).1, self.size(sub, k.hsub, T::default()).1);
        let ty = (h - bh - 1.0 - sh) / 2.0;
        let (right, cy) = (w - 24.0, h / 2.0);
        let brand = |p: &mut Self| {
            p.txt("GlassineOS", k.brand, 72.0, ty, k.brandC, T { caps, ls: ls_em(k.brandLs), ..T::default() });
            p.txt(sub, k.hsub, 72.0, ty + bh + 1.0, k.headFg, T::default());
        };
        let Some(at) = a.at() else {
            brand(self);
            let b = a.battery();
            if !b.is_empty() {
                let bw = self.size(&b, k.mono, T::default()).0;
                self.mid(&b, k.mono, right - bw, cy, k.headFg, T::default());
                self.icon("battery_5_bar", 20.0, right - bw - 16.0, cy, k.headFg);
            }
            return;
        };
        let nums = &k.nums[..a.steps.len().min(k.nums.len())];
        let ws: Vec<f64> = nums.iter().map(|n| (self.size(n, k.stepFont, T::default()).0 + 8.0).max(px(k.stepW))).collect();
        let mut x = right - ws.iter().sum::<f64>() - 6.0 * 7.0;
        // the steps' numbers go before the words, where both don't fit
        let bw = self.size("GlassineOS", k.brand, T { caps, ls: ls_em(k.brandLs), ..T::default() }).0.max(self.size(sub, k.hsub, T::default()).0);
        if 72.0 + bw + 12.0 <= x {
            brand(self);
        }
        for (i, (n, nw)) in nums.iter().zip(ws).enumerate() {
            let st = if i == at { &k.stepOn } else if i < at { &k.stepDone } else { &k.stepTodo };
            self.boxed((x, cy - 16.0, nw, 32.0), k.stepR, if st.bg == "transparent" { k.headBg } else { st.bg }, st.sh);
            self.mid(n, k.stepFont, x + nw / 2.0, cy, st.fg, T { align: 1, ..T::default() });
            if i <= at {
                let to = a.steps[i];
                self.hit((x - 3.0, cy - 24.0, nw + 6.0, 48.0), act(move |a| a.go(to)));
            }
            x += nw + 6.0;
        }
    }

    fn page_head(&mut self, x: f64, mut y: f64, w: f64) -> f64 {
        let (k, a, at) = (self.k, self.a, self.a.at());
        let name = a.s.step.lower();
        let over = match (at, k.name) {
            (None, "white") => tr!("Installing").into(),
            (None, _) => tr!("installing").into(),
            (Some(i), "editorial") => format!("§ {} · {}", i + 1, name),
            (Some(i), "stationery") => format!("{}. {}", ["I", "II", "III", "IV", "V", "VI", "VII", "VIII"][i.min(7)], name),
            (Some(i), _) => tr!("Step {n} of {count} · {name}", n = i + 1, count = a.steps.len(), name = a.s.step.name()),
        };
        y += self.label(&over, x, y, None) + 8.0;
        let (title, lead) = heading(a);
        let (f, ls, v, pick) = (self.f(k.display), ls_em(k.displayLs), glassine_ui::voice(k.name), at.unwrap_or(0) as u32);
        // a small sticker after a title that leaves it room
        let (tw, th) = self.size(title, &f, T { ls, ..T::default() });
        if let Some((dw, dh)) = decoration_size(v, DecorationUse::AccentSmall, pick).filter(|d| tw + 16.0 + d.0 <= w) {
            let _ = dw;
            Paint::new(self.cr, v).decoration(DecorationUse::AccentSmall, pick, x + tw + 16.0, y + (th - dh) / 2.0);
        }
        y += self.txt(title, &f, x, y, k.ink, T { maxw: Some(w), wrap: true, ls, ..T::default() }).1 + 8.0;
        let lf = self.f(k.lead);
        y + self.txt(&lead, &lf, x, y, k.soft, T { maxw: Some(w.min(600.0)), wrap: true, ..T::default() }).1 + 16.0
    }

    /// the line in the bottom bar
    fn status(&self) -> String {
        let a = self.a;
        let mb: u64 = a.chosen().map(|p| p.mb as u64).sum();
        match a.s.step {
            Step::Software => format!("{} · {} · {}", data::count(a.s.chosen.len()), tr!("{size} download", size = data::size(mb)), tr!("{size} free", size = a.free())),
            Step::Network => match &a.s.joined {
                Some(n) => tr!("Connected to {network}", network = n),
                None => if a.s.net_err.is_empty() { tr!("Not connected").into() } else { a.s.net_err.clone() },
            },
            Step::Review => {
                let steps = a.sample_steps().len();
                let download = if a.chosen().next().is_some() { tr!("{size} download", size = data::size(mb)) } else { tr!("nothing to download").into() };
                format!("{} · {download}", glassine_text::trn!(steps, "{n} step", "{n} steps"))
            }
            Step::Done => tr!("Restart is not needed").into(),
            _ => String::new(),
        }
    }

    /// line: the status has a line of its own above the buttons
    fn footer(&mut self, y: f64, w: f64, h: f64, status: &str, line: bool) {
        let (k, a) = (self.k, self.a);
        css::fill(self.cr, 0.0, y, w, h, k.paper);
        self.rule(0.0, y, w, k.footRule);
        let narrow = w - 64.0 < NARROW;
        let (by, mut lx, mut rx) = (y + if line { h - 60.0 } else { (h - 48.0) / 2.0 }, 32.0, w - 32.0);
        let skip = matches!(a.s.step, Step::Network | Step::Software);
        if let Some(to) = a.beside(-1) {
            if narrow && skip {
                // (the way past the step needs the room of the word)
                self.boxed((lx, by, 48.0, 48.0), k.btnR, k.btnBg, k.btnSh);
                self.icon("arrow_back", 22.0, lx + 24.0, by + 24.0, k.ink);
                self.hit((lx, by, 48.0, 48.0), act(move |a| a.go(to)));
                lx += 62.0;
            } else {
                lx += self.button(lx, by, tr!("Back"), Some("arrow_back"), move |a| a.go(to)) + 14.0;
            }
        }
        let next = a.beside(1).map(|to| act(move |a| match a.s.account_wrong().filter(|_| a.s.step == Step::Account) {
            Some((f, _)) => {
                a.s.asked = true;
                a.focus(f);
            }
            None => a.go(to),
        }));
        let (label, icon, f) = match a.s.step {
            Step::Review => (tr!("Install"), "download", Some(act(|a| a.go(Step::Installing)))),
            Step::Done => (tr!("Start"), "arrow_forward", Some(act(|a| a.ended = true))),
            Step::Welcome => (tr!("Begin"), "arrow_forward", next.clone()),
            _ => (tr!("Continue"), "arrow_forward", next.clone()),
        };
        rx -= self.button_w(label, true, true);
        self.primary(rx, by, label, Some(icon), f);
        rx -= 14.0;
        if let (Step::Network | Step::Software, Some(next)) = (a.s.step, next) {
            let (none, f) = (a.s.step == Step::Software, self.f(k.btnF));
            let label = if none { tr!("None for now") } else { tr!("Skip") };
            let (tw, th) = self.size(label, &f, T::default());
            let x = rx - tw - 28.0;
            self.txt(label, &f, x + 14.0, by + (48.0 - th) / 2.0, k.ink, T::default());
            css::fill(self.cr, x + 14.0, by + (48.0 + th) / 2.0 + 1.0, tw, 1.0, k.ink);
            self.hit((x, by, tw + 28.0, 48.0), act(move |a| {
                if none {
                    a.s.chosen.clear();
                }
                next(a);
            }));
            rx = x - 14.0;
        }
        let f = self.f(k.sub);
        if line {
            self.txt(status, &f, 32.0, y + 12.0, k.soft, T { maxw: Some(w - 64.0), ..T::default() });
            return;
        }
        let o = T { maxw: Some(rx - lx), ..T::default() };
        // (cut to a few letters it says nothing)
        if status.is_empty() || (narrow && self.size(status, &f, T::default()).0 > rx - lx) {
            return;
        }
        let (tw, th) = self.size(status, &f, o);
        self.txt(status, &f, lx + (rx - lx - tw) / 2.0, by + (48.0 - th) / 2.0, k.soft, o);
    }
}
