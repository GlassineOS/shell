// SPDX-License-Identifier: GPL-2.0-or-later
//! The pages of Accounts (spec 014), and the rows only they have.
use std::borrow::Cow;
use super::packages::{Lines, Mono, Para, Status as Running};
use super::{Back, Page};
use crate::accounts::service::said;
use crate::accounts::{ago_when, host_of, item_text, join, kinds_words, Account, Asked, At, Info, Status, What, F};
use crate::blocks::*;
use crate::css::{self, border_w, gh, ls_em, T};
use crate::ui::{Sheet, Ui};
use glassine_text::{m, tr, trn, trc};

const ASKING: &str = m!("Asking the calendar and contacts service…");
const MONO: &str = "400 14.5px/1.45 'IBM Plex Mono',monospace";

// ---- the rows ----

fn bold<'a>(on: bool) -> T<'a> { T { weight: on.then_some(600), ..T::default() } }
fn bold_wrap<'a>(on: bool, w: f64) -> T<'a> { T { weight: on.then_some(600), ..wrap(w) } }
fn pill_h(c: &Ctx) -> f64 { gh(48.0, c.t.btnFont) }
fn pill_w(c: &Ctx, label: &str, primary: bool) -> f64 { c.m(label, c.t.btnFont, bold(primary)).0 + 48.0 }

/// without `tap` it is dimmed
fn pill(c: &mut Ctx, (x, y, w, h): Rect, label: &str, primary: bool, tap: Option<&Act>) {
    let (t, primary) = (c.t, primary && tap.is_some());
    let (bg, sh) = if primary { (t.pwrBg, t.pwrSh) } else { (t.btnBg, t.btnSh) };
    let fg = if tap.is_none() { c.off } else if primary { t.pwrFg } else { t.ink };
    c.boxed((x, y, w, h), "999px", bg, sh, "");
    let o = T { maxw: Some(w - 48.0), ..bold(primary) };
    let (lw, lh) = c.m(label, t.btnFont, o);
    c.txt(label, t.btnFont, x + (w - lw) / 2.0, y + (h - lh) / 2.0, fg, o);
    if let Some(f) = tap {
        c.hit((x, y, w, h), f);
    }
}

struct Button { label: String, primary: bool, tap: Option<Act> }

fn plain(label: &str, f: impl Fn(&mut Ui) + 'static) -> Button { Button { label: label.into(), primary: false, tap: Some(act(f)) } }
fn main(label: &str, f: impl Fn(&mut Ui) + 'static) -> Button { Button { primary: true, ..plain(label, f) } }
fn cancel() -> Button { plain(tr!("Cancel"), Ui::acc_cancel) }
impl Button { fn when(self, on: bool) -> Button { Button { tap: self.tap.filter(|_| on), ..self } } }

/// the page's buttons at the right, the main one last; more rows when they don't fit
struct Buttons { l: Vec<Button>, pad: (f64, f64) }

fn buttons(l: impl IntoIterator<Item = Button>) -> Buttons { Buttons { l: l.into_iter().collect(), pad: (16.0, 14.0) } }

impl Buttons {
    fn rows(&self, c: &Ctx, w: f64) -> Vec<Vec<(&Button, f64)>> {
        let (mut rows, mut used) = (vec![Vec::new()], 0.0);
        for b in &self.l {
            let bw = pill_w(c, &b.label, b.primary).min(w);
            if used > 0.0 && used + 12.0 + bw > w {
                rows.push(Vec::new());
                used = 0.0;
            }
            used += bw + if used > 0.0 { 12.0 } else { 0.0 };
            rows.last_mut().unwrap().push((b, bw));
        }
        rows
    }
}

impl Block for Buttons {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("acts", self.l.iter().map(|b| b.label.as_str()).collect::<Vec<_>>().join(" · ").into()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 {
        let n = self.rows(c, w).len() as f64;
        self.pad.0 + n * pill_h(c) + (n - 1.0) * 12.0 + self.pad.1
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let (h, mut yy) = (pill_h(c), y + self.pad.0);
        for row in self.rows(c, w) {
            let mut rx = x + w - row.iter().map(|b| b.1).sum::<f64>() - 12.0 * (row.len() - 1) as f64;
            for (b, bw) in row {
                pill(c, (rx, yy, bw, h), &b.label, b.primary, b.tap.as_ref());
                rx += bw + 12.0;
            }
            yy += h + 12.0;
        }
    }
}

/// a typed field: its label, the value with the caret, an example while it is empty, an error under it
struct Entry { f: F, label: &'static str, val: String, example: String, focus: bool, err: String, pending: String }

impl Entry {
    fn err_h(&self, c: &Ctx, w: f64) -> f64 { c.m(&self.err, c.t.dateFont, wrap(w - 32.0)).1.max(22.0) }
}

impl Block for Entry {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("field", self.label.into()) }
    fn summ(&self) -> Option<String> { Some(self.val.clone()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 {
        12.0 + c.m(self.label, c.t.rowFont, T::default()).1 + 8.0 + gh(52.0, c.t.fieldFont) + 12.0 + if self.err.is_empty() { 0.0 } else { 8.0 + self.err_h(c, w) } + 2.0
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let lh = c.txt(self.label, t.rowFont, x, y + 12.0, t.ink, T { maxw: Some(w), ..T::default() }).1;
        let (fy, fh) = (y + 12.0 + lh + 8.0, gh(52.0, t.fieldFont));
        c.boxed((x, fy, w, fh), t.trayR, t.paper, &format!("inset 0 0 0 {} {}", if self.focus || !self.err.is_empty() { "2.5px" } else { "1.5px" }, t.ink), "");
        let (tx, tw, mut vw) = (x + 14.0, w - 28.0, 0.0);
        let text = |c: &Ctx, s: &str, at: f64, room: f64, col: &str| {
            let o = T { maxw: Some(room), ..T::default() };
            let (sw, sh) = c.m(s, t.fieldFont, o);
            c.txt(s, t.fieldFont, at, fy + (fh - sh) / 2.0, col, o);
            (sw, sh)
        };
        if !self.val.is_empty() {
            vw = text(c, &self.val, tx, tw, t.ink).0;
        }
        if !self.pending.is_empty() {
            let (pw, ph) = text(c, &self.pending, tx + vw, (tw - vw).max(10.0), t.ink);
            c.fill(tx + vw, fy + (fh + ph) / 2.0 - 1.0, pw, 1.5, t.ink);
            vw += pw;
        } else if self.val.is_empty() && !self.example.is_empty() {
            text(c, &self.example, tx, tw, t.sub);
        }
        if self.focus {
            c.fill((tx + vw + 1.0).min(x + w - 12.0), fy + (fh - 26.0) / 2.0, 2.0, 26.0, t.ink);
        }
        let f = self.f;
        c.hit((x, fy, w, fh), &act(move |ui| ui.acc_focus(f)));
        if !self.err.is_empty() {
            let ey = fy + fh + 12.0 + 8.0;
            c.icon("error", 22.0, x + 11.0, ey + 11.0, t.ink);
            c.txt(&self.err, t.dateFont, x + 32.0, ey + ((22.0 - c.m("x", t.dateFont, T::default()).1) / 2.0).max(0.0), t.ink, wrap(w - 32.0));
        }
    }
}

/// an error of the page, not of one field
struct Alert(String);

impl Block for Alert {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("alert", (&self.0).into()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 { 4.0 + c.m(&self.0, c.t.dateFont, wrap(w - 32.0)).1.max(22.0) + 12.0 }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        c.icon("error", 22.0, x + 11.0, y + 4.0 + 11.0, c.t.ink);
        c.txt(&self.0, c.t.dateFont, x + 32.0, y + 4.0, c.t.ink, wrap(w - 32.0));
    }
}

/// an account: its name and status (bold when it needs the person), and what can be done about it
struct Row { id: String, name: String, words: String, icon: &'static str, need: bool, act: Option<(&'static str, Act)> }

struct RowLay { aw: f64, under: bool, tw: f64, name: f64, body: f64, h: f64 }

impl Row {
    fn lay(&self, c: &Ctx, w: f64) -> RowLay {
        let aw = self.act.as_ref().map_or(0.0, |a| pill_w(c, a.0, false));
        let under = self.act.is_some() && w - 38.0 - 40.0 - 14.0 - aw < 190.0;
        let tw = w - 38.0 - 40.0 - if self.act.is_some() && !under { aw + 14.0 } else { 0.0 };
        let name = c.m(&self.name, c.t.rowFont, T { maxw: Some(tw), ..T::default() }).1;
        let body = name + 5.0 + c.m(&self.words, c.t.dateFont, bold_wrap(self.need, tw)).1;
        let h = if under { body } else { body.max(if self.act.is_some() { pill_h(c) } else { 0.0 }).max(26.0) };
        RowLay { aw, under, tw, name, body, h }
    }
}

impl Block for Row {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("acct", (&self.name).into()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 {
        let l = self.lay(c, w);
        26.0 + l.h + if l.under { 10.0 + pill_h(c) } else { 0.0 } + border_w(c.t.sep)
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let (t, l, h, ph) = (c.t, self.lay(c, w), self.height(c, w), pill_h(c));
        let top = y + 12.0;
        let (mid, by) = (top + l.h / 2.0, top + (l.h - l.body) / 2.0);
        c.icon(self.icon, 22.0, x + 12.0, if l.under { by + l.name / 2.0 } else { mid }, t.ink);
        c.txt(&self.name, t.rowFont, x + 38.0, by, t.ink, T { maxw: Some(l.tw), ..T::default() });
        c.txt(&self.words, t.dateFont, x + 38.0, by + l.name + 5.0, if self.need { t.ink } else { t.sub }, bold_wrap(self.need, l.tw));
        c.icon("chevron_right", 26.0, x + w - 13.0, mid, t.ink);
        let id = self.id.clone();
        c.hit((x, y, w, h), &act(move |ui| ui.acc_open(&id)));
        if let Some((label, f)) = &self.act {
            let r = if l.under { (x + 38.0, top + l.body + 10.0, l.aw.min(w - 38.0 - 40.0), ph) } else { (x + w - 40.0 - l.aw, mid - ph / 2.0, l.aw, ph) };
            pill(c, r, label, false, Some(f));
        }
        c.rule(x, y + h, w, t.sep);
    }
}

/// a frame with an icon, bold words and what follows from them: its height without the frame's edges
fn framed(c: &Ctx, (x, y, w): (f64, f64, f64), (icon, sz): (&str, f64), (edge, side, gap): (f64, f64, f64), (title, more): (&str, &str), draw: bool) -> f64 {
    let t = c.t;
    let (tx, tw) = (x + 16.0 + sz + side, w - 32.0 - sz - side);
    let th = c.m(title, t.rowFont, bold_wrap(true, tw)).1;
    if draw {
        c.icon(icon, sz, x + 16.0 + sz / 2.0, y + edge + sz / 2.0, t.ink);
        c.txt(title, t.rowFont, tx, y + edge, t.ink, bold_wrap(true, tw));
        if !more.is_empty() {
            c.txt(more, t.dateFont, tx, y + edge + th + gap, t.sub, wrap(tw));
        }
    }
    th + if more.is_empty() { 0.0 } else { gap + c.m(more, t.dateFont, wrap(tw)).1 }
}

/// an account's status on top of its page
struct StatusBox { icon: &'static str, words: String, more: String, acts: Option<Buttons> }

impl StatusBox {
    const GAPS: (f64, f64, f64) = (14.0, 14.0, 5.0);
    fn words_h(&self, c: &Ctx, w: f64) -> f64 { framed(c, (0.0, 0.0, w), (self.icon, 26.0), Self::GAPS, (&self.words, &self.more), false).max(26.0) }
}

impl Block for StatusBox {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("status-box", (&self.words).into()) }
    fn summ(&self) -> Option<String> { Some(self.words.clone()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 { 14.0 + 14.0 + self.words_h(c, w) + self.acts.as_ref().map_or(0.0, |a| a.height(c, w - 32.0)) + 14.0 + 8.0 }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        c.boxed((x, y + 14.0, w, self.height(c, w) - 14.0 - 8.0), c.t.trayR, "", "", &format!("{}{}", c.t.keyline2, c.t.ink));
        framed(c, (x, y + 14.0, w), (self.icon, 26.0), Self::GAPS, (&self.words, &self.more), true);
        if let Some(a) = &self.acts {
            a.draw(c, x + 16.0, y + 28.0 + self.words_h(c, w), w - 32.0);
        }
    }
}

/// a sheet's warning
struct Warn { title: String, more: &'static str }

impl Part for Warn {
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) -> f64 {
        let f = |draw| framed(c, (x, y, w), ("warning", 24.0), (12.0, 12.0, 4.0), (&self.title, self.more), draw);
        let h = 24.0 + f(false);
        c.boxed((x, y, w, h), c.t.trayR, "", "", &format!("{}{}", c.t.keyline2, c.t.ink));
        f(true);
        h
    }
}

/// the sign-in link as a code to scan with another device, and as text beside it or under it
struct Code { link: String, qr: Option<qrcodegen::QrCode> }

impl Code {
    fn label(&self) -> &'static str { if self.qr.is_some() { tr!("The link, as text") } else { tr!("The link, as text (no code: this system can’t draw one)") } }
    /// the code's side, is the text under it?, the text's width and height
    fn lay(&self, c: &Ctx, w: f64) -> (f64, bool, f64, f64) {
        let side = if self.qr.is_some() { (w * 0.36).round_ties_even().clamp(140.0, 184.0) } else { 0.0 };
        let under = w < 430.0 || self.qr.is_none();
        let tw = if under { w } else { w - side - 16.0 };
        (side, under, tw, c.m(self.label(), c.t.dateFont, wrap(tw)).1 + 8.0 + c.m(&self.link, MONO, wrap(tw)).1)
    }
}

impl Block for Code {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("code", self.label().into()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 {
        let (side, under, _, th) = self.lay(c, w);
        14.0 + if under { side + if side > 0.0 { 16.0 } else { 0.0 } + th } else { side.max(th) } + 16.0
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let (t, (side, under, tw, _), yy) = (c.t, self.lay(c, w), y + 14.0);
        if let Some(q) = &self.qr {
            c.boxed((x, yy, side, side), "0", t.paper, "", &format!("{}{}", t.keyline, t.ink));
            let n = q.size();
            // whole device pixels a module
            let cell = ((side - 24.0) * c.scale / n as f64).floor().max(1.0) / c.scale;
            let off = (side - cell * n as f64) / 2.0;
            for (j, i) in (0..n).flat_map(|j| (0..n).map(move |i| (j, i))).filter(|&(j, i)| q.get_module(i, j)) {
                c.cr.rectangle(x + off + i as f64 * cell, yy + off + j as f64 * cell, cell, cell);
            }
            css::fill_path(c.cr, t.ink);
        }
        let (tx, ty) = if under { (x, yy + side + if side > 0.0 { 16.0 } else { 0.0 }) } else { (x + side + 16.0, yy) };
        let lh = c.txt(self.label(), t.dateFont, tx, ty, t.sub, wrap(tw)).1;
        c.txt(&self.link, MONO, tx, ty + lh + 8.0, t.ink, wrap(tw));
    }
}

/// one version of an entry
struct Side { head: String, when: String, lines: Vec<String>, note: &'static str, restore: Option<String> }

/// an entry changed in two places: the version in use outlined, the other one dashed
struct Versions { title: String, sides: [Side; 2] }

impl Versions {
    /// draws one with its top left at x, y, or only measures it
    fn side(c: &mut Ctx, v: &Side, x: f64, y: f64, w: f64, draw: bool) -> f64 {
        let t = c.t;
        let caps = T { caps: Some((t.lblVar, t.lblCase)), ..T::default() };
        let mut rows: Vec<(&str, &str, &str, T, f64)> = vec![(&v.head, t.lblFont, t.lblCol, T { ls: if draw { ls_em(t.lblLs) } else { 0.0 }, maxw: Some(w), ..caps }, 6.0), (&v.when, t.dateFont, t.sub, wrap(w), 0.0)];
        rows.extend(v.lines.iter().enumerate().map(|(i, l)| (l.as_str(), t.rowFont, t.ink, bold_wrap(i == 0, w), 0.0)));
        if !v.note.is_empty() {
            rows.push((v.note, t.dateFont, t.sub, wrap(w), 0.0));
        }
        let mut yy = y;
        for (i, (s, f, col, o, after)) in rows.into_iter().enumerate() {
            yy += if i > 1 { 6.0 } else { 0.0 };
            let h = if draw { c.txt(s, f, x, yy, col, o) } else { c.m(s, f, o) }.1;
            yy += h + after;
        }
        yy - y
    }
    /// side by side?, a side's inner width, their heights
    fn lay(&self, c: &mut Ctx, w: f64) -> (bool, f64, [f64; 2]) {
        let two = w >= 440.0;
        let sw = if two { (w - 12.0) / 2.0 } else { w } - 28.0;
        let hs = [0, 1].map(|i| 24.0 + Self::side(c, &self.sides[i], 0.0, 0.0, sw, false) + if self.sides[i].restore.is_some() { 12.0 + pill_h(c) } else { 0.0 });
        (two, sw, hs)
    }
}

impl Block for Versions {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("versions", (&self.title).into()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 {
        let mut m = Ctx { cr: c.cr, t: c.t, off: c.off, scale: c.scale, hits: Vec::new(), narrow: c.narrow, short: c.short, tray: None };
        let (two, _, hs) = self.lay(&mut m, w);
        14.0 + c.m(&self.title, c.t.rowFont, T { maxw: Some(w), ..bold(true) }).1 + 10.0 + if two { hs[0].max(hs[1]) } else { hs[0] + 12.0 + hs[1] } + 16.0
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let (t, (two, sw, hs)) = (c.t, self.lay(c, w));
        let yy = y + 14.0 + c.txt(&self.title, t.rowFont, x, y + 14.0, t.ink, T { maxw: Some(w), ..bold(true) }).1 + 10.0;
        for (k, v) in self.sides.iter().enumerate() {
            let (bx, by) = if two { (x + k as f64 * (sw + 28.0 + 12.0), yy) } else { (x, yy + k as f64 * (hs[0] + 12.0)) };
            let h = if two { hs[0].max(hs[1]) } else { hs[k] };
            c.boxed((bx, by, sw + 28.0, h), t.segR, "", "", &format!("{}{}", if v.restore.is_none() { "2px solid " } else { "1.5px dashed " }, t.ink));
            Self::side(c, v, bx + 14.0, by + 12.0, sw, true);
            if let Some(id) = v.restore.clone() {
                let (ph, use_it) = (pill_h(c), tr!("Use this one"));
                pill(c, (bx + 14.0, by + h - 12.0 - ph, pill_w(c, use_it, true).min(sw), ph), use_it, true, Some(&act(move |ui| ui.acc_restore(&id))));
            }
        }
    }
}

// ---- the words ----

fn icon(state: &str) -> &'static str {
    match state {
        "synced" => "check",
        "waiting" | "unreachable" => "network-offline-symbolic",
        "sign-in" => "key",
        "certificate" => "security-low-symbolic",
        "conflict" => "view-dual-symbolic",
        "not-kept" => "error",
        "paused" => "media-playback-pause-symbolic",
        _ => "sync",
    }
}

fn words(s: &Status) -> String { if s.words.is_empty() { tr!("Status unknown").into() } else { said(&s.words) } }

/// what can be done about a status: (the word, the action)
fn actions(s: &Status) -> Vec<(&'static str, &'static str)> {
    let first = match s.action.as_str() {
        "sync-now" => Some((tr!("Sync now"), "sync-now")),
        "sign-in" => Some((tr!("Sign in again"), "sign-in")),
        "trust" => Some((tr!("Trust the new one"), "trust")),
        "resume" => Some((tr!("Resume"), "resume")),
        "show-versions" => Some((tr!("Compare"), "show-versions")),
        "show-refused" => Some((tr!("Show them"), "show-refused")),
        _ => None,
    };
    first.into_iter().chain((s.state == "certificate").then(|| (tr!("Remove"), "remove"))).collect()
}

fn row(a: &Account) -> Row {
    let s = &a.status;
    let act = actions(s).first().map(|&(label, what)| {
        let id = a.id.clone();
        (label, act(move |ui| ui.acc_act(&id, what, "accounts")))
    });
    Row { id: a.id.clone(), name: a.name.clone(), words: words(s), icon: icon(&s.state), need: matches!(s.state.as_str(), "sign-in" | "certificate"), act }
}

fn status_box(a: &Account) -> StatusBox {
    let s = &a.status;
    let mut more: Vec<String> = Vec::new();
    more.extend(match s.state.as_str() {
        "syncing" if s.progress_total > 0 => Some(tr!("The first sync. Every app can be used meanwhile.")),
        "waiting" => Some(tr!("They go out when the network is back.")),
        "paused" => Some(tr!("Nothing syncs. Changes made here wait until you resume.")),
        "sign-in" => Some(tr!("The server no longer accepts this device’s password. Changes wait until you sign in.")),
        "certificate" => Some(tr!("Syncing stopped. Trust the new certificate only if your provider confirms the change.")),
        "not-kept" => Some(tr!("They stay on this device unchanged and are tried again when they change.")),
        "conflict" => Some(tr!("The later change is in use; the other is kept for 30 days.")),
        _ => None,
    }.map(String::from));
    more.extend(s.notes.iter().map(|n| said(n)));
    if s.last_sync > 0 && matches!(s.state.as_str(), "waiting" | "sign-in" | "unreachable" | "certificate") {
        more.push(tr!("Last synced {when}.", when = ago_when(s.last_sync)));
    }
    // (Sync now and Resume have rows of their own on the page)
    let acts: Vec<Button> = actions(s).into_iter().filter(|a| !matches!(a.1, "sync-now" | "resume")).map(|(label, what)| {
        let id = a.id.clone();
        plain(label, move |ui| ui.acc_act(&id, what, "account"))
    }).collect();
    StatusBox { icon: icon(&s.state), words: words(s), more: more.join(" "), acts: (!acts.is_empty()).then_some(Buttons { l: acts, pad: (12.0, 0.0) }) }
}

/// a SHA-256 fingerprint: lines of 8 bytes, two groups of 4
fn grouped(fp: &str) -> String {
    let hex: Vec<char> = fp.to_uppercase().chars().filter(char::is_ascii_hexdigit).collect();
    let bytes: Vec<String> = hex.chunks(2).map(|b| b.iter().collect()).collect();
    bytes.chunks(8).map(|l| l.chunks(4).map(|g| g.join(" ")).collect::<Vec<_>>().join("  ")).collect::<Vec<_>>().join("\n")
}

/// what a file holds: "124 events", "12 entries: events and to-dos"
fn holds(i: &Info) -> String {
    let n = i.count;
    match i.kinds.as_slice() {
        [k] if k == "event" => trn!(n, "{n} event", "{n} events"),
        [k] if k == "todo" => trn!(n, "{n} to-do", "{n} to-dos"),
        [k] if k == "journal" => trn!(n, "{n} note", "{n} notes"),
        [k] if k == "contact" => trn!(n, "{n} contact", "{n} contacts"),
        kinds => {
            let k = kinds_words(kinds);
            trn!(n, "{n} entry", "{n} entries") + &if k.is_empty() { k } else { format!(": {k}") }
        }
    }
}

fn kinds_note(kinds: &[String], read_only: bool) -> String { kinds_words(kinds) + &if read_only { format!(" · {}", tr!("read-only")) } else { String::new() } }

/// a section without a title: its rows stand on their own
fn bare() -> Head { Head { inline: true, ..list("", "") } }
fn list(label: &str, aside: impl Into<String>) -> Head { Head { list: true, ..Head::new(label, aside) } }

// ---- the pages ----

fn page(title: impl Into<String>, blocks: Blocks, back: Back) -> Page { Page { title: title.into(), blocks, back } }
fn step() -> Back { Back::To(tr!("Back"), act(Ui::acc_back)) }
fn to(name: &'static str, page: &'static str) -> Back { Back::To(name, act(move |ui| ui.go(page))) }

/// what a list's page shows while there is none, or it is empty
fn asked<'a, T>(b: &mut Blocks, l: &'a Asked<T>, none: &str) -> &'a [T] {
    match l {
        None => add!(b, Para(glassine_text::tr(ASKING).into())),
        Some(Err(e)) => add!(b, Alert(e.words.clone())),
        Some(Ok(l)) if l.is_empty() => add!(b, Para(none.into())),
        Some(Ok(l)) => return l,
    }
    &[]
}

pub fn build(ui: &mut Ui, p: &str, c: Option<&Ctx>) -> Page {
    let mut b: Blocks = Vec::new();
    let st = &ui.acc;
    b.extend(st.msg.clone().map(|m| Box::new(Alert(m)) as Box<dyn Block>));
    let typed = [&st.fs.address, &st.addr].into_iter().find(|a| !a.is_empty()).map(|a| host_of(a)).unwrap_or_default();
    // (None: nothing typed, the sentences say "the server")
    let named = (!typed.is_empty()).then_some(typed.as_str());
    let host = named.unwrap_or(tr!("the server"));
    match p {
        "accounts" => accounts(ui, b),
        "acc-kind" => {
            add!(b, Item::new("Nextcloud", tr!("Sign in with your Nextcloud server’s own page")).icon("web-browser-symbolic").opens(|ui| ui.acc_kind(false)),
                Item::new(tr!("Other server"), tr!("Any calendar and contacts server (CalDAV, CardDAV)")).icon("network-server-symbolic").opens(|ui| ui.acc_kind(true)));
            page(tr!("Add an account"), b, to(tr!("Accounts"), "accounts"))
        }
        "acc-address" | "acc-password" => sign_in(ui, b, p, host, c),
        "acc-finding" => {
            let doing = match (st.submitted, named) {
                (true, Some(host)) => tr!("Signing in at {host}…", host = host),
                (true, None) => tr!("Signing in at the server…").into(),
                (false, Some(host)) => tr!("Looking for the calendar at {host}…", host = host),
                (false, None) => tr!("Looking for the calendar at the server…").into(),
            };
            add!(b, Para(doing), Note(tr!("This takes up to a minute. Nothing is added yet.").into()), buttons([cancel()]));
            page(tr!("Finding"), b, step())
        }
        "acc-host" => {
            let other = &st.fs.host;
            add!(b, Para(if st.fs.words.is_empty() { tr!("The service for this address is at {host}.", host = other) } else { st.fs.words.clone() }),
                Note(tr!("Settings goes on with {host} only if you agree. Your user name and password go there next.", host = other)), Kv::new(tr!("You typed"), host), Kv::new(tr!("Found"), other),
                buttons([plain(tr!("Back"), Ui::acc_back), main(tr!("Continue"), |ui| ui.flow_do("AcceptHost", serde_json::json!([])))]));
            page(tr!("Another server"), b, step())
        }
        "acc-cert" => {
            let of = if st.fs.host.is_empty() { named } else { Some(st.fs.host.as_str()) };
            let said = match of {
                _ if !st.fs.words.is_empty() => st.fs.words.clone(),
                Some(host) => tr!("This system doesn’t trust the certificate of {host}.", host = host),
                None => tr!("This system doesn’t trust the certificate of the server.").into(),
            };
            add!(b, Para(said),
                Note(tr!("Compare this fingerprint with the one your provider shows. Trust it only if every group matches; Settings then trusts this one certificate for this account only.").into()),
                Head::new(tr!("SHA-256 fingerprint"), ""), Mono(grouped(&st.fs.fingerprint)), bare(),
                buttons([plain(tr!("Back"), Ui::acc_back), main(tr!("Trust this certificate"), |ui| ui.flow_do("TrustCertificate", serde_json::json!([])))]));
            page(tr!("Certificate"), b, step())
        }
        "acc-browser" => browser(ui, b, named),
        "acc-choose" => {
            let found = if st.fs.host.is_empty() { host.to_string() } else { host_of(&st.fs.host) };
            for (typ, head, aside) in [("calendar", tr!("Calendars"), found.as_str()), ("addressbook", tr!("Address books"), "")] {
                let its: Vec<_> = st.fs.collections.iter().filter(|r| r.typ == typ).collect();
                if !its.is_empty() {
                    add!(b, list(head, aside));
                }
                for r in its {
                    let id = r.remote.clone();
                    add!(b, Toggle::new(&r.name, kinds_note(&r.kinds, r.read_only), st.on.contains(&r.remote), move |ui| if !ui.acc.on.remove(&id) { ui.acc.on.insert(id.clone()); }));
                }
            }
            add!(b, bare(), buttons([cancel(), main(tr!("Continue"), Ui::acc_choose).when(!st.on.is_empty())]));
            page(tr!("Calendars"), b, step())
        }
        "acc-leaves" => {
            let found = if st.fs.host.is_empty() { named } else { Some(st.fs.host.as_str()) };
            add!(b, Para(match found {
                Some(host) => tr!("Everything written in these calendars and address books, from now on and by any app, handwriting included, goes to {host}.", host = host),
                None => tr!("Everything written in these calendars and address books, from now on and by any app, handwriting included, goes to the server.").into(),
            }));
            let n = st.fs.copy_count;
            if n > 0 {
                let names: Vec<&str> = st.fs.collections.iter().filter(|r| st.fs.defaults.values().any(|d| *d == r.remote)).map(|r| r.name.as_str()).collect();
                let sub = match found {
                    _ if !st.copy || names.is_empty() => tr!("They stay on this device only").into(),
                    Some(host) => tr!("Into {names} on {host}", names = join(&names), host = host),
                    None => tr!("Into {names} on the server", names = join(&names)),
                };
                let label = trn!(n, "Also copy the {n} entry already on this device", "Also copy the {n} entries already on this device");
                add!(b, Toggle::new(label, sub, st.copy, |ui| ui.acc.copy ^= true));
            }
            if !st.fs.words.is_empty() {
                add!(b, Note(st.fs.words.clone()));
            }
            add!(b, Note(tr!("Nothing has been added yet. Cancel leaves no account and no password behind.").into()), buttons([cancel(), main(tr!("Start syncing"), Ui::acc_confirm)]));
            page(tr!("Before syncing"), b, step())
        }
        "acc-adding" => {
            add!(b, Para(tr!("Adding the account…").into()), Note(tr!("Its calendars and address books are linked; the first sync starts next.").into()));
            page(tr!("Adding"), b, Back::None)
        }
        "acc-failed" => {
            add!(b, Para(if st.fs.words.is_empty() { tr!("The account couldn’t be added.").into() } else { st.fs.words.clone() }), Note(tr!("Nothing was added.").into()),
                buttons([cancel(), main(tr!("Back"), Ui::acc_back)]));
            page(tr!("Not added"), b, step())
        }
        "acc-import" => import(ui, b),
        _ => match st.one().cloned() {
            Some(a) => of_one(ui, b, p, &a),
            None => {
                add!(b, Note(if st.loaded { tr!("This account isn’t on this device any more.") } else { glassine_text::tr(ASKING) }.into()));
                page(tr!("Account"), b, to(tr!("Accounts"), "accounts"))
            }
        },
    }
}

fn accounts(ui: &Ui, mut b: Blocks) -> Page {
    let st = &ui.acc;
    let done = |b| page(tr!("Accounts"), b, Back::None);
    if let Some(e) = &st.down {
        add!(b, Para(e.words.clone()), buttons([main(tr!("Try again"), |ui| { ui.acc.down = None; ui.acc_load() })]));
        return done(b);
    }
    if let Some(n) = &st.note {
        add!(b, Note(n.clone()));
    }
    if !st.loaded {
        add!(b, Para(glassine_text::tr(ASKING).into()));
        return done(b);
    }
    if st.list.is_empty() {
        add!(b, Para(tr!("Your calendars and contacts are kept on this device only.").into()));
    } else {
        add!(b, list(tr!("Accounts"), ""));
        b.extend(st.list.iter().map(|a| Box::new(row(a)) as Box<dyn Block>));
    }
    add!(b, bare(), Item::new(tr!("Add an account"), tr!("Nextcloud, or any calendar and contacts server")).icon("add").opens(Ui::acc_add));
    let local: Vec<_> = st.colls.iter().filter(|c| c.on_this_device).collect();
    if !local.is_empty() {
        add!(b, list(tr!("On this device"), ""));
    }
    for c in local {
        let (what, n) = if c.typ == "calendar" { (tr!("Calendar"), trn!(c.count, "{n} entry", "{n} entries")) } else { (tr!("Address book"), trn!(c.count, "{n} contact", "{n} contacts")) };
        add!(b, Kv::new(what, n));
    }
    if st.chooser {
        add!(b, bare(), Item::new(tr!("Import a file"), tr!("An iCalendar (.ics) or vCard (.vcf) file")).icon("document-open-symbolic").opens(Ui::acc_import));
    }
    done(b)
}

/// the address page and the password page
fn sign_in(ui: &Ui, mut b: Blocks, p: &str, host: &str, c: Option<&Ctx>) -> Page {
    let st = &ui.acc;
    let err = |at: At| st.err.as_ref().filter(|e| e.0 == at).map(|e| e.1.clone());
    let entry = |f: F, label, example: &str| Entry {
        f, label, example: example.into(), focus: st.focus == Some(f), pending: if st.focus == Some(f) { st.preedit.clone() } else { String::new() },
        val: if f == F::Pw && !st.show_pw { "•".repeat(st.pw.chars().count()) } else { st.value(f).into() },
        err: if f == F::Addr { err(At::Addr).or(err(At::Exists)).unwrap_or_default() } else { String::new() },
    };
    let mut rows: Blocks = Vec::new();
    // the fields' places in the rows, and the switch's
    let (mut at, mut switch) = (Vec::new(), None);
    let title = if p == "acc-address" {
        at.push((F::Addr, rows.len()));
        add!(rows, if st.other { entry(F::Addr, tr!("Address"), tr!("example.org, or name@example.org")) } else { entry(F::Addr, tr!("Server address"), "cloud.example.org") });
        if err(At::Exists).is_some() && !st.exists.is_empty() {
            add!(rows, buttons([plain(tr!("Open that account"), |ui| { let id = ui.acc.exists.clone(); ui.acc_open(&id) })]));
        }
        if st.other { tr!("Other server") } else { "Nextcloud" }
    } else {
        add!(rows, Kv::new(tr!("Server"), host));
        rows.extend(err(At::Addr).or(err(At::Exists)).map(|e| Box::new(Alert(e)) as Box<dyn Block>));
        tr!("Sign in")
    };
    if p == "acc-password" || st.other {
        at.extend([(F::User, rows.len()), (F::Pw, rows.len() + 1)]);
        switch = Some(rows.len() + 2);
        add!(rows, entry(F::User, tr!("User name"), tr!("As your provider gives it")), entry(F::Pw, tr!("Password"), ""), Toggle::new(tr!("Show password"), "", st.show_pw, |ui| ui.acc.show_pw ^= true));
        rows.extend(err(At::Pw).map(|e| Box::new(Alert(e)) as Box<dyn Block>));
        add!(rows, Note(tr!("An app password from your provider is better than your main password, where they offer one.").into()));
    } else if err(At::Exists).is_none() {
        add!(rows, Note(tr!("Next, your server’s own sign-in page opens in the browser. Your password is typed there, not here.").into()));
    }
    let end = buttons([cancel(), main(tr!("Continue"), Ui::acc_proceed).when(st.can_go(p))]);
    // With the keyboard open the focused field and Continue stay above it: when the page doesn't fit,
    // they are shown on their own.
    if let (Some(f), Some(c)) = (st.focus, c) {
        let (w, room) = (ui.view.cw, ui.view.avail);
        let h = |b: &dyn Block| b.height(c, w) + 1.0;
        let end_h = end.height(c, w);
        if let (true, Some(i)) = (rows.iter().map(|b| h(&**b)).sum::<f64>() + end_h + 1.0 > room, at.iter().find(|x| x.0 == f).map(|x| x.1)) {
            let mut keep = vec![i];
            keep.extend(switch.filter(|s| f == F::Pw && h(&*rows[i]) + h(&*rows[*s]) + end_h + 1.0 <= room));
            let note = at.len() > 1 && keep.iter().map(|i| h(&*rows[*i])).sum::<f64>() + end_h + 60.0 <= room;
            let mut n = 0..;
            rows.retain(|_| keep.contains(&n.next().unwrap()));
            if note {
                add!(rows, Note(tr!("The other fields are kept; they show again when the keyboard closes.").into()));
            }
        }
    }
    b.append(&mut rows);
    add!(b, end);
    page(title, b, step())
}

fn browser(ui: &Ui, mut b: Blocks, host: Option<&str>) -> Page {
    let st = &ui.acc;
    if st.fs.state == "timed-out" {
        let said = if st.fs.words.is_empty() { String::new() } else { format!("{} ", st.fs.words) };
        add!(b, Para(tr!("The sign-in waited 20 minutes without an answer, so it stopped.").into()),
            Note(said + tr!("Nothing was added. Try again to open the sign-in page once more.")), buttons([cancel(), main(tr!("Try again"), Ui::acc_again)]));
    } else if st.link {
        let link = st.fs.login_url.clone();
        let qr = Some(&link).filter(|l| !l.is_empty()).and_then(|l| qrcodegen::QrCode::encode_text(l, qrcodegen::QrCodeEcc::Medium).ok());
        let allows = match host { Some(host) => tr!("Settings goes on by itself once {host} allows this device.", host = host), None => tr!("Settings goes on by itself once the server allows this device.").into() };
        add!(b, Para(if st.has_browser() { tr!("Sign in on another device: open this link there, or scan the code with a phone.") }
                else { tr!("There is no web browser on this system. Sign in on another device: open this link there, or scan the code.") }.into()),
            Code { link, qr }, Note(allows), buttons([cancel()]));
    } else {
        let open = match host {
            Some(host) => tr!("The sign-in page of {host} is open in the browser. Your password is typed there, never in Settings.", host = host),
            None => tr!("The sign-in page of the server is open in the browser. Your password is typed there, never in Settings.").into(),
        };
        add!(b, Para(tr!("Sign in in the browser. Settings goes on when you’re done.").into()),
            Note(open), buttons([cancel(), plain(tr!("Show link"), |ui| ui.acc.link = true)]));
    }
    page(tr!("Sign in"), b, step())
}

fn of_one(ui: &Ui, mut b: Blocks, p: &str, a: &Account) -> Page {
    let (st, back) = (&ui.acc, to(tr!("Account"), "account"));
    let server = (!a.host.is_empty()).then_some(a.host.as_str());
    match p {
        "acc-ask" => {
            let Some(q) = st.question() else {
                add!(b, Note(tr!("Nothing to answer.").into()));
                return page(tr!("Account"), b, back);
            };
            add!(b, Para(q.title.clone()));
            for (s, quiet) in q.lines {
                if quiet { add!(b, Note(s)) } else { add!(b, Para(s)) }
            }
            if let Some((w, more)) = &q.warn {
                add!(b, Alert(format!("{w}. {more}")));
            }
            add!(b, buttons([plain(tr!("Cancel"), Ui::acc_back), plain(tr!("Remove from this device"), |ui| ui.acc_answer(false)), main(tr!("Keep a copy on this device"), |ui| ui.acc_answer(true))]));
            let remove = st.ask.as_ref().is_some_and(|q| matches!(q.what, What::Remove { .. }));
            page(if remove { tr!("Remove account") } else { tr!("Stop syncing") }, b, Back::To(tr!("Account"), act(Ui::acc_back)))
        }
        "acc-versions" => {
            add!(b, Note(match server {
                Some(host) => tr!("Each entry here was changed on this device and on {host} before they synced; the later change is in use. Settings shows each version’s text; handwriting and other app data go with the version you choose.", host = host),
                None => tr!("Each entry here was changed on this device and on the server before they synced; the later change is in use. Settings shows each version’s text; handwriting and other app data go with the version you choose.").into(),
            }));
            let l = asked(&mut b, &st.versions, tr!("Nothing was changed in two places."));
            if !l.is_empty() {
                add!(b, list(&trn!(l.len(), "{n} entry", "{n} entries"), tr!("Kept for 30 days")));
            }
            for v in l {
                let (lines, t) = item_text(&v.text);
                let (used, kept) = if v.side == "device" { (tr!("On the server"), tr!("On this device")) } else { (tr!("On this device"), tr!("On the server")) };
                let title = if v.title.is_empty() { lines[0].clone() } else { v.title.clone() };
                let changed = tr!("Changed {when}", when = ago_when(if t > 0 { t } else { v.saved }));
                add!(b, Versions { title, sides: [
                    Side { head: format!("{used} · {}", tr!("in use")), when: tr!("The version your apps show now").into(), lines: vec![], note: tr!("Its text isn’t given by the calendar service; open the entry in its app."), restore: None },
                    Side { head: kept.into(), when: changed, lines, note: "", restore: Some(v.id.clone()) }] });
            }
            page(tr!("Versions"), b, back)
        }
        "acc-refused" => {
            add!(b, Note(tr!("The server didn’t accept these entries. They stay on this device unchanged and are tried again when they change.").into()));
            let l = asked(&mut b, &st.refused, tr!("Every entry was accepted."));
            if !l.is_empty() {
                add!(b, list(tr!("Not accepted"), l.len().to_string()));
            }
            let or = |a: &str, b: &str| if a.is_empty() { b.to_string() } else { a.into() };
            for e in l {
                add!(b, Item::new(or(&e.title, tr!("(no title)")), format!("{} · {}", or(&e.collection_name, "—"), said(&or(&e.words, &e.reason)))));
            }
            page(tr!("Not accepted"), b, back)
        }
        "acc-waiting" => {
            add!(b, Note(match server {
                Some(host) => tr!("Changes made on this device that haven’t reached {host} yet. They go out with the next sync.", host = host),
                None => tr!("Changes made on this device that haven’t reached the server yet. They go out with the next sync.").into(),
            }));
            let l = asked(&mut b, &st.waiting, tr!("Nothing is waiting."));
            if !l.is_empty() {
                add!(b, list(tr!("Waiting"), trn!(l.len(), "{n} change", "{n} changes")));
            }
            let mut by: Vec<(&str, i64, i64)> = Vec::new();
            for w in l {
                match by.iter_mut().find(|x| x.0 == w.collection) { Some(x) => (x.1, x.2) = (x.1 + 1, x.2.max(w.time)), None => by.push((&w.collection, 1, w.time)) }
            }
            for (c, n, last) in by {
                add!(b, Item::new(st.coll_name(c), trn!(n, "{n} change, the last {when}", "{n} changes, the last {when}", when = ago_when(last))));
            }
            page(tr!("Waiting"), b, back)
        }
        _ => account(ui, b, a),
    }
}

fn account(ui: &Ui, mut b: Blocks, a: &Account) -> Page {
    let (st, s) = (&ui.acc, &a.status);
    let typing = st.focus == Some(F::Name);
    add!(b, status_box(a), Head { summary: format!("{} · {}", a.name, a.host), ..Head::new(tr!("Account"), "") }, Entry {
        f: F::Name, label: tr!("Name"), val: st.name.as_ref().unwrap_or(&a.name).clone(), example: a.name.clone(), focus: typing, err: String::new(),
        pending: if typing { st.preedit.clone() } else { String::new() },
    });
    if typing {
        add!(b, buttons([plain(tr!("Cancel"), Ui::acc_escape), main(tr!("Rename"), Ui::acc_rename).when(!st.value(F::Name).trim().is_empty())]));
    }
    let (paused, busy) = (a.paused || s.state == "paused", s.state == "syncing");
    let last = if s.last_sync > 0 { tr!("Last synced {when}", when = ago_when(s.last_sync)) } else { tr!("Not synced yet").into() };
    let id = a.id.clone();
    add!(b, Kv::new(tr!("Server"), &a.host), Kv::new(tr!("Kind"), if a.kind == "nextcloud" { "Nextcloud" } else { tr!("Other server") }), list(tr!("Sync"), ""),
        Toggle::new(tr!("Sync"), if paused { tr!("Paused: apps keep working on this device") } else { tr!("Every 15 minutes, and when something changes") }, !paused, move |ui| ui.acc_pause(!paused)),
        Item::new(tr!("Sync now"), if paused { tr!("Turn on Sync first") } else if busy { tr!("Syncing now") } else { &last })
            .button_if(tr!("Sync now"), (!paused && !busy).then(|| act(move |ui| ui.acc_act(&id, "sync-now", "account")))));
    for (typ, head) in [("calendar", tr!("Calendars")), ("addressbook", tr!("Address books"))] {
        let its: Vec<_> = a.remote_collections.iter().filter(|r| r.typ == typ).cloned().collect();
        if !its.is_empty() {
            add!(b, list(head, ""));
        }
        for r in its {
            add!(b, Toggle::new(r.name.clone(), kinds_note(&r.kinds, r.read_only), r.linked, move |ui| ui.acc_toggle(&r)));
        }
    }
    let opens = |i: Item, page, on| if on { i.opens(move |ui| ui.acc_list(page)) } else { i };
    let (w, r, two) = (s.waiting, s.refused, s.conflicts);
    let both = Item::new(tr!("Changed in two places"), if two > 0 { tr!("Compare the two versions") } else { tr!("The versions kept for 30 days") });
    let summary = format!("{} · {}", tr!("{n} waiting", n = w), tr!("{n} not accepted", n = r));
    add!(b, Head { summary, ..Head::new(tr!("Changes"), "") },
        opens(Item::new(tr!("Waiting"), if w > 0 { tr!("Not on the server yet") } else { tr!("Nothing waiting") }).val(w.to_string()), "acc-waiting", w > 0),
        opens(Item::new(tr!("Not accepted"), if r > 0 { tr!("Kept on this device") } else { trc!("entries", "None") }).val(r.to_string()), "acc-refused", r > 0),
        opens(if two > 0 { both.val(two.to_string()) } else { both }, "acc-versions", true),
        bare(), Item::new(tr!("Remove account"), tr!("Asks first; the server isn’t changed")).button(tr!("Remove"), Ui::acc_ask_remove));
    page(st.name.clone().filter(|n| typing && !n.is_empty()).unwrap_or(a.name.clone()), b, to(tr!("Accounts"), "accounts"))
}

fn import(ui: &Ui, mut b: Blocks) -> Page {
    let (st, i) = (&ui.acc, &ui.acc.imp);
    let name = i.path.rsplit('/').next().unwrap_or("");
    let done = |ui: &mut Ui| {
        ui.acc.imp = Default::default();
        ui.go("accounts");
    };
    let running = |label: String, val: String, icon| Running { label, val, icon };
    let failed = match (&i.result, &i.info) { (Some(Err(e)), _) | (_, Some(Err(e))) => Some(e), _ => None };
    if let Some(e) = failed {
        add!(b, running(tr!("Nothing was imported").into(), name.into(), "error"), Para(e.words.clone()), buttons([plain(tr!("Back"), done), main(tr!("Choose another file"), Ui::acc_import)]));
    } else if let Some(Ok((added, there))) = i.result {
        add!(b, running(trn!(there, "{added} added, {n} was already there", "{added} added, {n} were already there", added = added), format!("{name} → {}", st.coll_name(i.to.as_deref().unwrap_or(""))), "check_circle"),
            Note(tr!("The file wasn’t changed. Entries that were already there were left as they are.").into()), buttons([main(tr!("Done"), done)]));
    } else if let Some(Ok(info)) = &i.info {
        add!(b, Kv::new(tr!("File"), name), Kv::new(tr!("In it"), holds(info)));
        let (to, takes) = (st.targets(info), kinds_words(&info.kinds));
        if to.is_empty() {
            let none = if takes.is_empty() { tr!("No calendar or address book here takes these entries.").into() } else { tr!("No calendar or address book here takes {kinds}.", kinds = takes) };
            add!(b, Para(none), buttons([plain(tr!("Back"), done)]));
        } else {
            add!(b, list(tr!("Import into"), if takes.is_empty() { tr!("Takes them").into() } else { tr!("Takes {kinds}", kinds = takes) }));
            for c in to {
                let on = st.get(&c.account).filter(|_| !c.on_this_device).map_or(tr!("On this device").into(), |a| tr!("On {host}", host = a.host));
                let now = i.to.as_ref() == Some(&c.href);
                add!(b, Radio::new(&c.name, &on, now, move |ui| ui.acc.imp.to = Some(c.href.clone())));
            }
            add!(b, bare(), Note(tr!("Entries already in your calendars are left as they are.").into()),
                buttons([plain(tr!("Cancel"), done), main(if i.busy { tr!("Importing…") } else { tr!("Import") }, Ui::acc_do_import).when(!i.busy)]));
        }
    } else {
        add!(b, Kv::new(tr!("File"), name), Para(tr!("Reading the file…").into()));
    }
    page(tr!("Import a file"), b, Back::To(tr!("Accounts"), act(done)))
}

/// remove an account, or stop syncing a collection: the question over the page
pub fn ask_sheet(ui: &mut Ui) {
    let Some(q) = ui.acc.question() else { return };
    let mut parts: Vec<Box<dyn Part>> = vec![Box::new(Lines(q.lines))];
    parts.extend(q.warn.map(|(title, more)| Box::new(Warn { title, more }) as Box<dyn Part>));
    ui.sheet = Some(Sheet {
        icon: Some("delete"), parts, extra: Some((tr!("Remove from this device"), act(|ui| ui.acc_answer(false)))), on_cancel: Some(act(|ui| ui.acc.ask = None)), ..Sheet::new(q.title, "")
    }.ok(tr!("Keep a copy on this device"), |ui| ui.acc_answer(true)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_of_the_pages() {
        assert_eq!(grouped("3f:9a:1c:07:b2:44:e8:5d:70"), "3F 9A 1C 07  B2 44 E8 5D\n70");
        let info = |k: &[&str], count| holds(&Info { kinds: k.iter().map(|k| k.to_string()).collect(), count });
        assert_eq!([info(&["event"], 124), info(&["contact"], 1), info(&["todo", "event"], 12), info(&[], 1)], ["124 events", "1 contact", "12 entries: events and to-dos", "1 entry"]);
    }
}
