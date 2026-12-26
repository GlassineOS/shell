// SPDX-License-Identifier: GPL-2.0-or-later
//! The whole window: the card, its header, the index tabs, a page of rows and a sheet.
use crate::blocks::{Block, Ctx, Pager, Rect};
use crate::css::{self, border_w, font_at, gh, gw, ls_em, px, T};
use crate::theme::{Theme, EINK, PAPER};
use crate::ui::{ornament, parent, tabs, top_of, Action, Ui};
use cairo::Context;
use glassine_ui::{decoration_size, DecorationUse, Draw, Metrics, Paint, UnderlayPlace, Voice};

/// The card, the tabs and the page for a window of W x H design px.
struct Layout {
    labels: bool, m: f64, pill: f64, tab_w: f64, compact: bool, head_h: f64, pad_x: f64, card_r: f64, card_h: f64,
    /// the page's width and height
    cw: f64, avail: f64,
    tab_h: f64, tab_cap: usize,
}

const PAGER_PAD: f64 = 14.0;

impl Layout {
    fn new(w: f64, h: f64, t: &Theme) -> Layout {
        let labels = w >= 560.0;
        let m = if labels { 15.0 } else { 10.0 };
        let pill = gh(48.0, t.rowFont);
        let tab_w = if labels { gw(158.0, t.tabFont, 98.0) } else { 56.0 };
        let compact = !labels || h < 700.0;
        let mut head_h = if compact { 60.0 } else { px(t.headH) };
        head_h += (pill - 48.0).max(gh(head_h, t.headFont) - head_h);
        let pad_x = if labels { 28.0 } else { 18.0 };
        let card_r = tab_w + if labels { 22.0 } else { 8.0 };
        let card_h = h - 2.0 * m - 8.0;
        let tab_h = if labels { gh(64.0, t.tabFont) } else { 54.0 };
        Layout {
            labels, m, pill, tab_w, compact, head_h, pad_x, card_r, card_h, tab_h,
            cw: w - m - card_r - 2.0 * pad_x,
            avail: card_h - 3.0 - head_h - 4.0,
            tab_cap: ((card_h - 15.0 + 5.0) / (tab_h + 5.0)).floor().max(0.0) as usize,
        }
    }
}

/// The rows of the shown page and its pager. A page too tall for the card is paged, and a head
/// never ends a page; a head over a single link row is left out. (Folding sections into rows needs
/// more than two sections, which no Wi-Fi page has.)
fn fit(ui: &mut Ui, blocks: Vec<Block>, c: &Ctx, l: &Layout) -> (Vec<Block>, Option<Pager>) {
    let drop: Vec<bool> = (0..blocks.len()).map(|i| {
        blocks[i].is_head() && blocks.get(i + 1).is_some_and(Block::is_link) && blocks.get(i + 2).map_or(true, Block::is_head)
    }).collect();
    let v: Vec<Block> = blocks.into_iter().zip(drop).filter(|b| !b.1).map(|b| b.0).collect();
    let hs: Vec<f64> = v.iter().map(|b| b.height(c, l.cw) + 1.0).collect();
    if hs.iter().sum::<f64>() <= l.avail {
        return (v, None);
    }
    let budget = l.avail - if l.compact { 0.0 } else { PAGER_PAD + 52.0 };
    let (mut pgs, mut used) = (vec![Vec::new()], 0.0);
    for (b, h) in v.into_iter().zip(hs) {
        if used + h > budget && pgs.last().is_some_and(|p| !p.is_empty()) {
            pgs.push(Vec::new());
            used = 0.0;
        }
        used += h;
        pgs.last_mut().unwrap().push(b);
    }
    for i in 0..pgs.len() - 1 {
        while pgs[i].last().is_some_and(Block::is_head) {
            let b = pgs[i].pop().unwrap();
            pgs[i + 1].insert(0, b);
        }
    }
    pgs.retain(|p| !p.is_empty());
    let of = pgs.len();
    let n = ui.pp.get(&ui.page).copied().unwrap_or(0).min(of - 1);
    ui.pp.insert(ui.page.clone(), n);
    (pgs.swap_remove(n), Some(Pager { n, of }))
}

/// a pill: 48 high, an ink outline, [icon] [label]
#[derive(Clone, Copy)]
struct Pill<'a> { label: &'a str, icon: Option<&'a str>, isz: f64, pad: (f64, f64), show: bool, bold: bool }

impl Pill<'_> {
    fn width(&self, c: &Ctx) -> f64 {
        let lw = if self.show { c.m(self.label, c.t.rowFont, T { weight: self.bold.then_some(600), ..T::default() }).0 } else { 0.0 };
        self.pad.0 + if self.icon.is_some() { self.isz } else { 0.0 } + if self.icon.is_some() && lw > 0.0 { 6.0 } else { 0.0 } + lw + self.pad.1
    }

    fn draw(&self, c: &mut Ctx, x: f64, y: f64, h: f64, primary: bool, act: Action) {
        let t = c.t;
        let o = T { weight: (self.bold || primary).then_some(600), ..T::default() };
        let (lw, lh) = if self.show { c.m(self.label, t.rowFont, o) } else { (0.0, 0.0) };
        let gap = if self.icon.is_some() && lw > 0.0 { 6.0 } else { 0.0 };
        let bw = self.pad.0 + if self.icon.is_some() { self.isz } else { 0.0 } + gap + lw + self.pad.1;
        let (bg, sh, fg) = if primary { (t.pwrBg, t.pwrSh, t.pwrFg) } else { (t.btnBg, t.btnSh, t.ink) };
        c.boxed((x, y, bw, h), "999px", bg, sh, "");
        let mut ix = x + self.pad.0;
        if let Some(i) = self.icon {
            c.icon(i, self.isz, ix + self.isz / 2.0, y + h / 2.0, fg);
            ix += self.isz + 6.0;
        }
        if lw > 0.0 {
            c.txt(self.label, t.rowFont, ix, y + (h - lh) / 2.0, fg, o);
        }
        c.hits.push(((x, y, bw, h), act));
    }
}

/// Draws the window; the tap targets, the last on top. `scale`: the surface's device scale;
/// `mm`: the millimetres of a design px (0: unknown).
pub fn draw(ui: &mut Ui, cr: &Context, w: f64, h: f64, scale: f64, mm: f64) -> Vec<(Rect, Action)> {
    let set = if glassine_ui::scheme() == "paper" { PAPER } else { EINK };
    let t = set.iter().find(|t| t.name == ui.theme).unwrap_or(&set[0]);
    let v = glassine_ui::voice(t.name);
    glassine_ui::metrics_set(Metrics { mm_per_px: mm, text_factor: ui.text_size as f64 / 100.0, body_px: px(t.bodyPx), row_px: px(t.rowPx) });
    let l = Layout::new(w, h, t);
    let mut c = Ctx { cr, t, off: set[0].dim, scale, hits: Vec::new() };
    let c = &mut c;
    css::fill(cr, 0.0, 0.0, w, h, t.screenBg);
    let card = (l.m, l.m, w - l.m - l.card_r, l.card_h);
    let (cx, cy, cw, ch) = card;
    c.boxed(card, t.cardR, t.cardBg, t.cardSh, t.cardBorder);
    Paint::new(cr, v).underlay(UnderlayPlace::Corner, ornament(&ui.page), cx, cy, cw, ch, 13.0);
    if t.emboss != "none" {
        c.boxed((cx + 7.0, cy + 7.0, cw - 14.0, ch - 14.0), "3px", "", "", &format!("1px solid {}", t.frameCol));
    }
    let (title, blocks) = ui.build();
    let (blocks, pager) = fit(ui, blocks, c, &l);
    header(ui, c, &l, v, &title, card, pager.filter(|_| l.compact));
    let (x, mut y) = (cx + l.pad_x, cy + l.head_h + 2.0);
    let _ = cr.save();
    cr.rectangle(cx, cy + l.head_h, cw, ch - l.head_h);
    cr.clip();
    for b in &blocks {
        b.draw(c, x, y, l.cw);
        y += b.height(c, l.cw);
    }
    if let Some(p) = pager.filter(|_| !l.compact) {
        p.draw(c, x, cy + ch - 1.5 - Pager::H, l.cw, &ui.page);
    }
    let _ = cr.restore();
    draw_tabs(ui, c, &l, cx + cw, cy + 15.0);
    if ui.sheet.is_some() {
        c.hits.clear();
        sheet(ui, c, &l, card);
    }
    let min = glassine_ui::min_tap();
    for (r, _) in c.hits.iter_mut().filter(|h| h.0 .2 < min || h.0 .3 < min) {
        let (nw, nh) = (r.2.max(min), r.3.max(min));
        *r = (r.0 - (nw - r.2) / 2.0, r.1 - (nh - r.3) / 2.0, nw, nh);
    }
    if let (Some(i), false) = (ui.kfocus, c.hits.is_empty()) {
        let (x, y, w, h) = c.hits[i % c.hits.len()].0;
        let o = px(t.focusOff) + px(t.focusW);
        c.boxed((x - o, y - o, w + 2.0 * o, h + 2.0 * o), t.focusR, "", &format!("inset 0 0 0 {} {}", t.focusW, t.focusCol), "");
    }
    std::mem::take(&mut c.hits)
}

fn header(ui: &Ui, c: &mut Ctx, l: &Layout, v: Voice, title: &str, (x, y, w, _): Rect, pager: Option<Pager>) {
    let t = c.t;
    let hh = l.head_h;
    let (mut hx, mut right) = (x + l.pad_x, x + w - l.pad_x);
    let gap = if l.labels { 22.0 } else { 8.0 };
    let by = y + (hh - l.pill) / 2.0;
    if !l.compact {
        let p = Pill { label: "Refresh", icon: Some("refresh"), isz: 22.0, pad: if l.labels { (14.0, 18.0) } else { (12.0, 12.0) }, show: l.labels, bold: false };
        let rw = p.width(c);
        p.draw(c, right - rw, by, l.pill, false, Action::Refresh);
        right -= rw + gap;
    }
    if let Some(p) = pager {
        right -= p.small(c, right, y + (hh - 48.0) / 2.0, &ui.page) + gap;
    }
    let back = parent(&ui.page);
    if let Some(to) = back {
        // the only parent so far
        let p = Pill { label: "Wi-Fi", icon: Some("chevron_left"), isz: 24.0, pad: if l.labels { (12.0, 20.0) } else { (12.0, 12.0) }, show: l.labels, bold: false };
        p.draw(c, hx, by, l.pill, false, Action::Go(to.into()));
        hx += p.width(c) + gap;
    }
    let caps = Some((t.headVar, "none"));
    let f = if l.compact { font_at(t.headFont, if l.labels { "22px" } else { "19px" }) } else { t.headFont.into() };
    let ls = ls_em(t.headLs);
    let shown = if title.is_empty() { " " } else { title };
    let th = c.m(shown, &f, T { caps, ..T::default() }).1;
    c.txt(title, &f, hx, y + (hh - th) / 2.0, t.ink, T { caps, ls, maxw: Some(right - hx), ..T::default() });
    if let (Some((dw, dh)), None, false) = (decoration_size(v, DecorationUse::AccentSmall, ornament(&ui.page)), back, l.compact) {
        let tw = c.m(shown, &f, T { caps, ls, ..T::default() }).0;
        if hx + tw + 16.0 + dw <= right {
            Paint::new(c.cr, v).decoration(DecorationUse::AccentSmall, ornament(&ui.page), hx + tw + 16.0, y + (hh - dh) / 2.0);
        }
    }
    c.rule(x, y + hh, w, t.headRule);
}

fn draw_tabs(ui: &mut Ui, c: &mut Ctx, l: &Layout, x: f64, y: f64) {
    let t = c.t;
    let top = top_of(&ui.page).to_string();
    let all = tabs();
    let mut tl: Vec<(&str, &str, String, Action)> = all.iter().map(|&(p, i, n)| (p, i, n.to_string(), Action::Go(p.into()))).collect();
    let mut sub = String::new();
    if tl.len() > l.tab_cap {
        let per = l.tab_cap.saturating_sub(1).max(1);
        let np = tl.len().div_ceil(per);
        let at = tl.iter().position(|t| t.0 == top).unwrap_or(0);
        let tp = ui.tp.unwrap_or(at / per).min(np - 1);
        ui.tp = Some(tp);
        sub = format!("{}/{}", tp + 1, np);
        tl = tl.into_iter().skip(tp * per).take(per).collect();
        tl.push(("", "more_vert", format!("More · {sub}"), Action::MoreTabs(np)));
    }
    let th = l.tab_h;
    for (i, (pid, icon, label, act)) in tl.into_iter().enumerate() {
        let on = pid == top;
        let (tw, ml) = if on { (l.tab_w + 12.0, -4.0) } else { (l.tab_w, 0.0) };
        let (tx, ty) = (x + ml, y + i as f64 * (th + 5.0));
        let (bg, fg, sh) = if on { (t.tabOnBg, t.tabOnFg, t.tabOnSh) } else { (t.paper, t.ink, t.tabOffSh) };
        if sh != "none" {
            c.boxed((tx, ty, tw, th), t.tabR, "", sh, "");
        }
        c.boxed((tx, ty, tw, th), t.tabR, bg, "", &format!("{}{}", t.keyline, t.ink));
        if on {
            css::fill(c.cr, tx - 1.0, ty + 1.5, 3.0, th - 3.0, bg);
        }
        if l.labels {
            c.icon(icon, 23.0, tx + 13.0 + 11.5, ty + th / 2.0, fg);
            let lh = c.m(&label, t.tabFont, T::default()).1;
            c.txt(&label, t.tabFont, tx + 13.0 + 23.0 + 11.0, ty + (th - lh) / 2.0, fg,
                T { ls: ls_em(t.tabLs), maxw: Some(tw - 13.0 - 23.0 - 11.0 - 13.0), ..T::default() });
        } else if pid.is_empty() {
            let f = "500 10px 'IBM Plex Mono'";
            let top_y = ty + (th - 23.0 - 3.0 - c.m(&sub, f, T::default()).1) / 2.0;
            c.icon(icon, 23.0, tx + tw / 2.0, top_y + 11.5, fg);
            c.txt(&sub, f, tx + tw / 2.0, top_y + 23.0 + 3.0, fg, T { align: 1, ..T::default() });
        } else {
            c.icon(icon, 23.0, tx + tw / 2.0, ty + th / 2.0, fg);
        }
        c.hits.push(((tx, ty, tw, th), act));
    }
}

/// a sheet lies on the card under its header: title, text, then the buttons at the right over a rule
fn sheet(ui: &Ui, c: &mut Ctx, l: &Layout, card: Rect) {
    let Some(sh) = &ui.sheet else { return };
    let t = c.t;
    let (x, y, w, h) = (card.0, card.1 + l.head_h, card.2, card.3 - l.head_h);
    c.boxed((x + 1.5, y, w - 3.0, h - 1.5), &format!("0 0 {} {}", t.cardR, t.cardR), t.paper, "", "");
    c.rule(x + 1.5, y + border_w(t.sheetTop), w - 3.0, t.sheetTop);
    c.hits.push((card, Action::Nothing));
    let (x0, iw) = (x + l.pad_x, w - 2.0 * l.pad_x);
    let mut yy = y + 24.0;
    let wrap = T { maxw: Some(iw), wrap: true, ..T::default() };
    yy += c.txt(&sh.title, t.headFont, x0, yy, t.ink, T { caps: Some((t.headVar, "none")), ls: ls_em(t.headLs), ..wrap }).1 + 14.0;
    if !sh.body.is_empty() {
        c.txt(&sh.body, t.dateFont, x0, yy, t.sub, wrap);
    }
    // more than fit in a row: rows, the primary one in the bottom row
    let pill = |label, pad, bold| Pill { label, icon: None, isz: 22.0, pad: (pad, pad), show: true, bold };
    let mut btns = Vec::new();
    if let Some((label, act)) = &sh.ok {
        btns.push((pill(label.as_str(), 26.0, true), act.clone(), true));
    }
    btns.push((pill(sh.cancel, 24.0, false), Action::CloseSheet, false));
    let (mut rows, mut used) = (vec![Vec::new()], 0.0);
    for b in btns {
        let bw = b.0.width(c).min(iw);
        if used > 0.0 && used + 12.0 + bw > iw {
            rows.push(Vec::new());
            used = 0.0;
        }
        used += bw + if used > 0.0 { 12.0 } else { 0.0 };
        rows.last_mut().unwrap().push((b, bw));
    }
    let by = y + h - 1.5 - 20.0 - l.pill;
    c.rule(x0, by - (rows.len() - 1) as f64 * (l.pill + 12.0) - 14.0, iw, t.sepSoft);
    for (k, row) in rows.into_iter().enumerate() {
        let mut bx = x0 + iw;
        for ((p, act, primary), bw) in row {
            bx -= bw;
            p.draw(c, bx, by - k as f64 * (l.pill + 12.0), l.pill, primary, act);
            bx -= 12.0;
        }
    }
}
