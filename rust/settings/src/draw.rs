// SPDX-License-Identifier: GPL-2.0-or-later
//! The whole window: the card, its header, the index tabs, a page of rows and a sheet.
use crate::blocks::{act, Act, Block, Blocks, Ctx, Hit, Item, Pager, Rect};
use crate::css::{self, border_w, font_at, gh, gw, ls_em, px, T};
use crate::css::theme;
use crate::theme::Theme;
use crate::pages;
use crate::ui::{ornament, tabs, Ui, View, FOCUS};
use cairo::Context;
use glassine_text::{tr, trn};
use serde_json::json;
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

/// A row of the shown page: one of its blocks, or a section folded into a row.
#[derive(Clone, Copy, PartialEq)]
enum Row { Block(usize), Fold(usize) }

struct Section { head: usize, items: std::ops::Range<usize>, link: bool, row: Item, tall: f64, fold: f64 }

/// a folded section's sub line: what its rows say, at most three, then "+N more"
fn summary(items: &[Box<dyn Block>]) -> String {
    let parts: Vec<String> = items.iter().filter_map(|b| b.summ()).filter(|s| !s.is_empty()).collect();
    let more = parts.len().saturating_sub(3);
    parts[..parts.len() - more].join(" · ") + &if more > 0 { format!(" · {}", trn!(more, "+{n} more", "+{n} more")) } else { String::new() }
}

/// what a page came to: its rows, the pager, the title of the section shown
struct Fit { rows: Blocks, pager: Option<Pager>, title: Option<String>, mode: &'static str, /** of each row: its section's label and index (-1: before the first) */ of: Vec<(String, i32)> }

/// Makes a page fit the card. One too tall folds its tallest sections first: each becomes a row
/// that opens it as a page of its own ("power#1"). A section of one link row stays as it is, a list
/// is never folded, and when one row or none would be left nothing is. What is still too tall is
/// paged, and a head never ends a page.
fn fit(ui: &mut Ui, blocks: Blocks, c: &Ctx, l: &Layout) -> Fit {
    let (topic, at) = match ui.page.split_once('#') { Some((p, i)) => (p.to_string(), i.parse::<usize>().ok()), None => (ui.page.clone(), None) };
    let hs: Vec<f64> = blocks.iter().map(|b| b.height(c, l.cw) + 1.0).collect();
    let heads: Vec<usize> = (0..blocks.len()).filter(|&i| blocks[i].as_head().is_some()).collect();
    let lead = heads.first().copied().unwrap_or(blocks.len());
    let head = |i: usize| blocks[i].as_head().unwrap();
    let mut secs: Vec<Section> = heads.iter().enumerate().map(|(k, &h)| {
        let items = h + 1..heads.get(k + 1).copied().unwrap_or(blocks.len());
        let (hd, topic) = (head(h), topic.clone());
        let sub = [&hd.as_row, &hd.summary].into_iter().find(|s| !s.is_empty()).cloned().unwrap_or_else(|| summary(&blocks[items.clone()]));
        let mut row = Item::new(&hd.label, sub).opens(move |ui| ui.go(&format!("{topic}#{k}")));
        (row.min_h, row.section) = (if l.compact { 64.0 } else { 80.0 }, true);
        let tall = hs[items.clone()].iter().sum::<f64>() + if hd.inline { 0.0 } else { hs[h] };
        Section { head: h, link: items.len() == 1 && blocks[h + 1].chev(), items, fold: row.height(c, l.cw) + 1.0, row, tall }
    }).collect();
    let one = at.filter(|&i| i < secs.len());
    let title = one.map(|i| head(secs[i].head).label.clone());
    let list = |folded: &[bool]| -> Vec<Row> {
        if let Some(i) = one {
            return secs[i].items.clone().map(Row::Block).collect();
        }
        let mut r: Vec<Row> = (0..lead).map(Row::Block).collect();
        for (i, s) in secs.iter().enumerate() {
            if folded[i] && !s.link {
                r.push(Row::Fold(i));
                continue;
            }
            if !s.link && !head(s.head).inline {
                r.push(Row::Block(s.head));
            }
            r.extend(s.items.clone().map(Row::Block));
        }
        r
    };
    let high = |r: &Row| match *r { Row::Block(i) => hs[i], Row::Fold(i) => secs[i].fold };
    let sum = |r: &[Row]| r.iter().map(high).sum::<f64>();
    let is_head = |r: &Row| matches!(*r, Row::Block(i) if blocks[i].as_head().is_some());
    let mut folded: Vec<bool> = secs.iter().map(|s| !head(s.head).as_row.is_empty()).collect();
    let mut rows = list(&folded);
    if one.is_none() && !secs.is_empty() {
        let groups = secs.len() + usize::from(lead > 0);
        // with three titled sections or more every one may fold, with fewer one stays open
        let most = groups - usize::from(secs.len() < 3);
        let mut order: Vec<usize> = (0..secs.len()).filter(|&i| groups > 2 && !secs[i].link && !head(secs[i].head).list).collect();
        order.sort_by(|&a, &b| (secs[b].tall - secs[b].fold).total_cmp(&(secs[a].tall - secs[a].fold)).then(b.cmp(&a)));
        for i in order {
            if sum(&rows) <= l.avail || folded.iter().filter(|f| **f).count() >= most {
                break;
            }
            if !folded[i] {
                folded[i] = true;
                rows = list(&folded);
            }
        }
        if rows.iter().filter(|r| !is_head(r)).count() <= 1 {
            folded = vec![false; secs.len()];
            rows = list(&folded);
        }
    }
    let some = one.is_none() && secs.iter().zip(&folded).any(|(s, f)| *f && !s.link && head(s.head).as_row.is_empty());
    let mut mode = if some { "collapsed" } else { "open" };
    let mut pager = None;
    if sum(&rows) > l.avail {
        let budget = l.avail - if l.compact { 0.0 } else { PAGER_PAD + 52.0 };
        let (mut pgs, mut used) = (vec![Vec::new()], 0.0);
        for r in rows {
            if used + high(&r) > budget && pgs.last().is_some_and(|p: &Vec<Row>| !p.is_empty()) {
                pgs.push(Vec::new());
                used = 0.0;
            }
            used += high(&r);
            pgs.last_mut().unwrap().push(r);
        }
        for i in 0..pgs.len() - 1 {
            while pgs[i].last().is_some_and(is_head) {
                let r = pgs[i].pop().unwrap();
                pgs[i + 1].insert(0, r);
            }
        }
        pgs.retain(|p| !p.is_empty());
        let mut n = ui.pp.get(&ui.page).copied().unwrap_or(0);
        if n == FOCUS {
            n = pgs.iter().position(|p| p.iter().any(|r| matches!(*r, Row::Block(i) if blocks[i].focus()))).unwrap_or(0);
        }
        n = n.min(pgs.len() - 1);
        ui.pp.insert(ui.page.clone(), n);
        mode = if some { "collapsed+paged" } else { "paged" };
        pager = Some(Pager { n, of: pgs.len() });
        rows = pgs.swap_remove(n);
    }
    let of = rows.iter().map(|r| {
        let i = match *r { Row::Block(i) => heads.iter().rposition(|h| *h <= i), Row::Fold(i) => Some(i) };
        i.map_or((String::new(), -1), |i| (head(heads[i]).label.clone(), i as i32))
    }).collect();
    let mut blocks: Vec<Option<Box<dyn Block>>> = blocks.into_iter().map(Some).collect();
    let rows = rows.into_iter().filter_map(|r| match r {
        Row::Block(i) => blocks[i].take(),
        Row::Fold(i) => Some(Box::new(std::mem::take(&mut secs[i].row)) as Box<dyn Block>),
    }).collect();
    Fit { rows, pager, title, mode, of }
}

/// a pill: 48 high, an ink outline, [icon] [label]
#[derive(Clone, Copy)]
struct Pill<'a> { label: &'a str, icon: Option<&'a str>, isz: f64, pad: (f64, f64), show: bool, bold: bool }

impl Pill<'_> {
    fn width(&self, c: &Ctx) -> f64 {
        let lw = if self.show { c.m(self.label, c.t.rowFont, T { weight: self.bold.then_some(600), ..T::default() }).0 } else { 0.0 };
        self.pad.0 + if self.icon.is_some() { self.isz } else { 0.0 } + if self.icon.is_some() && lw > 0.0 { 6.0 } else { 0.0 } + lw + self.pad.1
    }

    fn draw(&self, c: &mut Ctx, x: f64, y: f64, h: f64, primary: bool, tap: &Act) {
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
        c.hit((x, y, bw, h), tap);
    }
}

/// Draws the window; the tap targets, the last on top. `scale`: the surface's device scale;
/// `mm`: the millimetres of a design px (0: unknown).
pub fn draw(ui: &mut Ui, cr: &Context, w: f64, h: f64, scale: f64, mm: f64) -> Vec<Hit> {
    let set = css::themes();
    let t = theme(&ui.theme);
    let v = glassine_ui::voice(t.name);
    glassine_ui::metrics_set(Metrics { mm_per_px: mm, text_factor: ui.be.display.text as f64 / 100.0, body_px: px(t.bodyPx), row_px: px(t.rowPx) });
    css::set_autograph(ui.be.display.autograph && glassine_ui::font_installed());
    let l = Layout::new(w, h, t);
    let mut c = Ctx { cr, t, off: set[0].dim, scale, hits: Vec::new(), narrow: l.cw < 400.0, short: h < 600.0, tray: None };
    ui.view = View { cw: l.cw, avail: l.avail, narrow: c.narrow, low: h < 700.0 };
    let c = &mut c;
    css::fill(cr, 0.0, 0.0, w, h, t.screenBg);
    let card = (l.m, l.m, w - l.m - l.card_r, l.card_h);
    let (cx, cy, cw, ch) = card;
    c.boxed(card, t.cardR, t.cardBg, t.cardSh, t.cardBorder);
    Paint::new(cr, v).underlay(UnderlayPlace::Corner, ornament(&ui.page), cx, cy, cw, ch, 13.0);
    if t.emboss != "none" {
        c.boxed((cx + 7.0, cy + 7.0, cw - 14.0, ch - 14.0), "3px", "", "", &format!("1px solid {}", t.frameCol));
    }
    let page = pages::build(ui, Some(c));
    let Fit { rows, pager, title, mode, of } = fit(ui, page.blocks, c, &l);
    let mut marks = Vec::new();
    let topic = ui.page.split('#').next().unwrap_or("").to_string();
    let (title, back) = match title {
        Some(t) => (t, Some((pages::short(&topic).map_or(page.title, String::from), act(move |ui| ui.go(&topic))))),
        None => (page.title, match page.back {
            pages::Back::None => None,
            pages::Back::To(name, f) => Some((name.to_string(), f)),
            pages::Back::Up => ui.parent(&topic).map(|p| {
                let name = pages::packages::back(ui, &topic).or(pages::short(p.split('#').next().unwrap_or(""))).unwrap_or(tr!("Back"));
                (name.into(), act(move |ui| ui.go(&p)))
            }),
        }),
    };
    header(ui, c, &l, v, &title, back, card, pager.filter(|_| l.compact));
    let two = |v: f64| (v * 100.0).round() / 100.0;
    let (x, mut y) = (cx + l.pad_x, cy + l.head_h + 2.0);
    let _ = cr.save();
    cr.rectangle(cx, cy + l.head_h, cw, ch - l.head_h);
    cr.clip();
    for (b, (section, index)) in rows.iter().zip(of) {
        let h = b.height(c, l.cw);
        b.draw(c, x, y, l.cw);
        if ui.marks.is_some() {
            let (kind, label) = b.mark();
            marks.push(json!({"kind": kind, "label": label, "section": section, "index": index, "x": x, "y": two(y), "w": l.cw, "h": two(h)}));
        }
        y += h;
    }
    if let Some(p) = pager {
        let (label, py, h) = if l.compact { (format!("{}/{}", p.n + 1, p.of), cy, l.head_h) } else { (tr!("Page {n} of {of}", n = p.n + 1, of = p.of), cy + ch - 1.5 - Pager::H, Pager::H) };
        if !l.compact {
            p.draw(c, x, py, l.cw, &ui.page);
        }
        marks.push(json!({"kind": "pager", "label": label, "section": "", "index": -1, "x": x, "y": two(py), "w": l.cw, "h": h}));
    }
    let _ = cr.restore();
    draw_tabs(ui, c, &l, cx + cw, cy + 15.0);
    match c.tray.filter(|_| ui.sheet.is_none()) {
        Some((r, ppm)) => {
            (ui.tryout.rect, ui.tryout.ppm) = (Some(r), ppm);
            tray(ui, cr, scale, false);
        }
        None => ui.tryout.leave(),
    }
    if ui.sheet.is_some() {
        c.hits.clear();
        sheet(ui, c, &l, card);
    }
    let min = glassine_ui::min_tap();
    for r in c.hits.iter_mut().map(|h| &mut h.rect).filter(|r| r.2 < min || r.3 < min) {
        let (nw, nh) = (r.2.max(min), r.3.max(min));
        *r = (r.0 - (nw - r.2) / 2.0, r.1 - (nh - r.3) / 2.0, nw, nh);
    }
    if let Some(m) = &mut ui.marks {
        *m = json!({"page": ui.page, "fit": mode, "cap_px": l.avail, "avail": l.avail, "cw": l.cw, "header": if l.compact { "compact" } else { "roomy" }, "widgets": marks, "sheet": ui.sheet.is_some(),
            "card": [cx, cy, cw, ch], "taps": c.hits.iter().map(|h| [h.rect.0, h.rect.1, h.rect.2, h.rect.3]).collect::<Vec<_>>()});
    }
    if let (Some(i), false) = (ui.kfocus, c.hits.is_empty()) {
        let (x, y, w, h) = c.hits[i % c.hits.len()].rect;
        let o = px(t.focusOff) + px(t.focusW);
        c.boxed((x - o, y - o, w + 2.0 * o, h + 2.0 * o), t.focusR, "", &format!("inset 0 0 0 {} {}", t.focusW, t.focusCol), "");
    }
    std::mem::take(&mut c.hits)
}

/// what is written in the pen's area; `again`: over the last picture, else over a new one
pub fn tray(ui: &mut Ui, cr: &Context, scale: f64, again: bool) {
    let _ = ui.tryout.draw(cr, &ui.be.pen, theme(&ui.theme).ink, scale, again);
}

/// `back`: the name of the page behind this one, and the way there
#[allow(clippy::too_many_arguments)]
fn header(ui: &Ui, c: &mut Ctx, l: &Layout, v: Voice, title: &str, back: Option<(String, Act)>, (x, y, w, _): Rect, pager: Option<Pager>) {
    let t = c.t;
    let hh = l.head_h;
    let (mut hx, mut right) = (x + l.pad_x, x + w - l.pad_x);
    let gap = if l.labels { 22.0 } else { 8.0 };
    let by = y + (hh - l.pill) / 2.0;
    let caps = Some((t.headVar, "none"));
    let mut f = if l.compact { font_at(t.headFont, if l.labels { "22px" } else { "19px" }) } else { t.headFont.into() };
    let ls = ls_em(t.headLs);
    let shown = if title.is_empty() { " " } else { title };
    let mut tw = c.m(shown, &f, T { caps, ls, ..T::default() }).0;
    let back = back.map(|(name, go)| {
        let p = Pill { label: "", icon: Some("chevron_left"), isz: 24.0, pad: if l.labels { (12.0, 20.0) } else { (12.0, 12.0) }, show: l.labels, bold: false };
        // (its name isn't cut off: the arrow alone says it too)
        let p = Pill { label: &name, ..p };
        let show = l.labels && p.width(c) <= 0.45 * (w - 2.0 * l.pad_x);
        let bw = Pill { show, pad: if show { p.pad } else { (12.0, 12.0) }, ..p }.width(c);
        (name, go, bw, show)
    });
    if !l.compact {
        let mut p = Pill { label: tr!("Refresh"), icon: Some("refresh"), isz: 22.0, pad: if l.labels { (14.0, 18.0) } else { (12.0, 12.0) }, show: l.labels, bold: false };
        // its icon alone where the page's title would be cut off beside its label
        let rest = right - hx - back.as_ref().map_or(0.0, |b| b.2 + gap) - pager.as_ref().map_or(0.0, |_| 150.0);
        if l.labels && tw > rest - p.width(c) - gap {
            (p.pad, p.show) = ((12.0, 12.0), false);
        }
        let rw = p.width(c);
        p.draw(c, right - rw, by, l.pill, false, &act(Ui::refresh));
        right -= rw + gap;
    }
    if let Some(p) = pager {
        // (its number goes before the title is cut off)
        let least = c.m(shown, &font_at(&f, "13px"), T { caps, ls, ..T::default() }).0;
        let number = least <= right - hx - back.as_ref().map_or(0.0, |b| b.2 + gap) - p.small_w(c, true) - gap;
        right -= p.small(c, right, y + (hh - 48.0) / 2.0, &ui.page, number) + gap;
    }
    if let Some((name, go, bw, show)) = &back {
        Pill { label: name, icon: Some("chevron_left"), isz: 24.0, pad: if *show { (12.0, 20.0) } else { (12.0, 12.0) }, show: *show, bold: false }
            .draw(c, hx, by, l.pill, false, go);
        hx += bw + gap;
    }
    // a long title gets smaller before it is cut off
    let mut size = css::font_px(&f);
    while tw > right - hx && size > 12.0 {
        size -= 1.0;
        f = font_at(&f, &format!("{size}px"));
        tw = c.m(shown, &f, T { caps, ls, ..T::default() }).0;
    }
    // (and takes two lines in the narrowest window)
    let two = T { caps, ls, maxw: Some(right - hx), wrap: true, ..T::default() };
    let fits = tw <= right - hx;
    let tall = c.m(shown, &f, two).1;
    if !fits && title.contains([' ', '-']) && tall <= hh - 8.0 {
        c.txt(title, &f, hx, y + (hh - tall) / 2.0, t.ink, two);
    } else {
        let th = c.m(shown, &f, T { caps, ..T::default() }).1;
        c.txt(title, &f, hx, y + (hh - th) / 2.0, t.ink, T { caps, ls, maxw: Some(right - hx), ..T::default() });
    }
    if let (Some((dw, dh)), None, false) = (decoration_size(v, DecorationUse::AccentSmall, ornament(&ui.page)), &back, l.compact) {
        if hx + tw + 16.0 + dw <= right {
            Paint::new(c.cr, v).decoration(DecorationUse::AccentSmall, ornament(&ui.page), hx + tw + 16.0, y + (hh - dh) / 2.0);
            #[cfg(test)]
            crate::finger::drawn(c.cr, "", hx + tw + 16.0, y + (hh - dh) / 2.0, dw, dh);
        }
    }
    c.rule(x, y + hh, w, t.headRule);
}

fn draw_tabs(ui: &mut Ui, c: &mut Ctx, l: &Layout, x: f64, y: f64) {
    let t = c.t;
    let top = ui.top_of(&ui.page);
    let all = tabs();
    let mut tl: Vec<(&str, &str, String, Act)> = all.iter().map(|&(p, i, n)| (p, i, glassine_text::tr(n).to_string(), act(move |ui| ui.go(p)))).collect();
    let mut sub = String::new();
    if tl.len() > l.tab_cap {
        let per = l.tab_cap.saturating_sub(1).max(1);
        let np = tl.len().div_ceil(per);
        let at = tl.iter().position(|t| t.0 == top).unwrap_or(0);
        let tp = ui.tp.unwrap_or(at / per).min(np - 1);
        ui.tp = Some(tp);
        sub = format!("{}/{}", tp + 1, np);
        tl = tl.into_iter().skip(tp * per).take(per).collect();
        tl.push(("", "more_vert", tr!("More · {page}", page = sub), act(move |ui| ui.tp = Some((ui.tp.unwrap_or(0) + 1) % np))));
    }
    let th = l.tab_h;
    for (i, (pid, icon, label, tap)) in tl.into_iter().enumerate() {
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
        c.hit((tx, ty, tw, th), &tap);
    }
}

/// a sheet lies on the card under its header: title, text, then the buttons at the right over a rule
fn sheet(ui: &Ui, c: &mut Ctx, l: &Layout, card: Rect) {
    let Some(sh) = &ui.sheet else { return };
    let t = c.t;
    let (x, y, w, h) = (card.0, card.1 + l.head_h, card.2, card.3 - l.head_h);
    c.boxed((x + 1.5, y, w - 3.0, h - 1.5), &format!("0 0 {} {}", t.cardR, t.cardR), t.paper, "", "");
    c.rule(x + 1.5, y + border_w(t.sheetTop), w - 3.0, t.sheetTop);
    c.hit(card, &act(|_| {}));
    let (x0, iw) = (x + l.pad_x, w - 2.0 * l.pad_x);
    let mut yy = y + 24.0;
    let wrap = T { maxw: Some(iw), wrap: true, ..T::default() };
    let ix = if sh.icon.is_some() { 30.0 + 14.0 } else { 0.0 };
    if let Some(i) = sh.icon {
        c.icon(i, 30.0, x0 + 15.0, yy + 15.0, t.ink);
    }
    let th = c.txt(&sh.title, t.headFont, x0 + ix, yy, t.ink, T { caps: Some((t.headVar, "none")), ls: ls_em(t.headLs), maxw: Some(iw - ix), ..wrap }).1;
    yy += th.max(if ix > 0.0 { 30.0 } else { 0.0 }) + 14.0;
    if !sh.body.is_empty() {
        yy += c.txt(&sh.body, t.dateFont, x0, yy, t.sub, wrap).1 + 14.0;
    }
    for p in &sh.parts {
        yy += p.draw(c, x0, yy, iw) + 14.0;
    }
    if let Some(code) = &sh.code {
        let (tw, th) = c.m(code, t.bigFont, T::default());
        let (bw, bh) = (tw + 60.0, th + 28.0);
        c.boxed((x0 + (iw - bw) / 2.0, yy, bw, bh), t.trayR, t.paper, &format!("{}{}", t.keyring, t.ink), "");
        c.txt(code, t.bigFont, x0 + iw / 2.0, yy + 14.0, t.ink, T { align: 1, ls: 0.12, ..T::default() });
    }
    // more than fit in a row: rows, the primary one in the bottom row
    let pill = |label, pad, bold| Pill { label, icon: None, isz: 22.0, pad: (pad, pad), show: true, bold };
    let mut btns = Vec::new();
    if let Some((label, tap)) = &sh.ok {
        btns.push((pill(label.as_str(), 26.0, true), tap.clone(), true));
    }
    if let Some((label, tap)) = &sh.extra {
        btns.push((pill(label, 24.0, false), tap.clone(), false));
    }
    if !sh.cancel.is_empty() {
        btns.push((pill(sh.cancel, 24.0, false), sh.other.clone().unwrap_or_else(|| act(Ui::close_sheet)), false));
    }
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
    let top = by - (rows.len() - 1) as f64 * (l.pill + 12.0);
    if !sh.size.is_empty() {
        let f = "400 15px/1.3 'IBM Plex Mono',monospace";
        c.txt(&sh.size, f, x0, top - 14.0 - 14.0 - c.m(&sh.size, f, T::default()).1, t.ink, T::default());
    }
    c.rule(x0, top - 14.0, iw, t.sepSoft);
    for (k, row) in rows.into_iter().enumerate() {
        let mut bx = x0 + iw;
        for ((p, tap, primary), bw) in row {
            bx -= bw;
            p.draw(c, bx, by - k as f64 * (l.pill + 12.0), l.pill, primary, &tap);
            bx -= 12.0;
        }
    }
}
