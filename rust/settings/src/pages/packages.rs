// SPDX-License-Identifier: GPL-2.0-or-later
//! Apps > Packages: the search, a package's page, what was changed, the updates; and how a change
//! goes: a note before the first one, the plan, the run, the result.
use super::Page;
use crate::apps::Origin;
use crate::blocks::*;
use crate::css::{self, border_w, ls_em, T};
use crate::packages::{mb, pretty, sample_notes, when, End, Op, Output, Plan, Run, Then, Updates, LIMIT};
use crate::ui::{Sheet, Stage, Ui};
use std::borrow::Cow;
use std::rc::Rc;
use std::sync::Arc;

pub const BUSY: &str = "Another change is running";
const MONO: &str = "400 13px/21px 'IBM Plex Mono',monospace";
const NAMES: &str = "400 13.5px/1.4 'IBM Plex Mono',monospace";
/// a plan's packages on one page of its sheet
const PER: usize = 6;

type AfterPlan = Rc<dyn Fn(&mut Ui, Arc<Plan>)>;

/// what the pages keep
#[derive(Default)]
pub struct State {
    pub q: String,
    /// the search field takes the keys
    pub kb: bool,
    pub sel: String,
    from: String,
    plan_pg: usize,
    /// the last search: its words, how many match, the best
    found: (String, usize, Vec<String>),
}

pub fn is(page: &str) -> bool { page == "packages" || page.split('-').next() == Some("pkg") }

// ---- the rows ----

struct Search { val: String, focus: bool }

impl Block for Search {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("search", "Search".into()) }
    fn height(&self, _: &Ctx, _: f64) -> f64 { 14.0 + 52.0 + 14.0 }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let (t, fy) = (c.t, y + 14.0);
        let (sw, sh) = c.m("Search", t.rowFont, T::default());
        let bw = sw + 40.0;
        c.boxed((x + w - bw, fy, bw, 52.0), t.trayR, "", "", &format!("{}{}", t.keyline, t.ink));
        c.txt("Search", t.rowFont, x + w - bw + 20.0, fy + (52.0 - sh) / 2.0, t.ink, T::default());
        c.hit((x + w - bw, fy, bw, 52.0), &act(Ui::pkg_search));
        let w = w - bw - 10.0;
        let ring = if self.focus { format!(",0 0 0 2px {},0 0 0 4px {}", t.paper, t.ink) } else { String::new() };
        c.boxed((x, fy, w, 52.0), t.trayR, t.paper, &format!("{}{}{ring}", t.keyring, t.ink), "");
        c.icon("search", 22.0, x + 14.0 + 11.0, fy + 26.0, t.ink);
        let tx = x + 14.0 + 22.0 + 10.0;
        let o = T { maxw: Some(w - (tx - x) - 20.0), ..T::default() };
        let (s, col) = if self.val.is_empty() { ("Package name or words from its description", t.sub) } else { (self.val.as_str(), t.ink) };
        let (tw, th) = c.m(s, t.rowFont, o);
        c.txt(s, t.rowFont, tx, fy + (52.0 - th) / 2.0, col, o);
        if self.focus {
            c.fill(tx + if self.val.is_empty() { 0.0 } else { tw + 2.0 }, fy + 14.0, 2.0, 24.0, t.ink);
        }
        c.hit((x, fy, w, 52.0), &act(|ui| { ui.pk.kb = true; ui.sync_osk() }));
    }
}

/// a found package: name, version, an Installed pill, the description
struct Pkg { name: String, version: String, text: String, installed: bool }

impl Pkg {
    fn top(&self, c: &Ctx) -> f64 { c.m(&self.name, c.t.rowFont, T::default()).1.max(if self.installed { 24.0 } else { 0.0 }) }
}

impl Block for Pkg {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("pkg", (&self.name).into()) }
    fn height(&self, c: &Ctx, _: f64) -> f64 {
        let sub = c.m(if self.text.is_empty() { " " } else { &self.text }, c.t.dateFont, T::default()).1;
        (12.0 + self.top(c) + 5.0 + sub + 13.0).max(48.0) + border_w(c.t.sep)
    }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        const VER: &str = "400 12.5px/1 'IBM Plex Mono',monospace";
        let t = c.t;
        let (h, h1, tw) = (self.height(c, w), self.top(c), w - 26.0 - 14.0);
        c.icon("chevron_right", 26.0, x + w - 13.0, y + (h - border_w(t.sep)) / 2.0, t.ink);
        let mut pill = 0.0;
        if self.installed {
            let lbl = T { caps: Some((t.lblVar, t.lblCase)), ..T::default() };
            let (lw, lh) = c.m("Installed", t.onLblFont, lbl);
            pill = 5.0 + 16.0 + 3.0 + lw + 9.0 * 0.08 * css::drawn_px(t.onLblFont) + 9.0;
            let px = x + tw - pill;
            c.boxed((px, y + 12.0 + (h1 - 24.0) / 2.0, pill, 24.0), "999px", "", "", &format!("{}{}", t.keyline, t.ink));
            c.icon("check", 16.0, px + 5.0 + 8.0, y + 12.0 + h1 / 2.0, t.ink);
            c.txt("Installed", t.onLblFont, px + 5.0 + 16.0 + 3.0, y + 12.0 + (h1 - lh) / 2.0, t.ink, T { ls: 0.08, ..lbl });
            pill += 10.0;
        }
        let (vw, vh) = if self.version.is_empty() { (0.0, 0.0) } else { c.m(&self.version, VER, T::default()) };
        let most = tw - pill - if vw > 0.0 { vw + 10.0 } else { 0.0 };
        let o = T { maxw: Some(most), ..T::default() };
        let (nw, nh) = c.m(&self.name, t.rowFont, o);
        c.txt(&self.name, t.rowFont, x, y + 12.0 + (h1 - nh) / 2.0, t.ink, o);
        if vw > 0.0 {
            c.txt(&self.version, VER, x + nw.min(most) + 10.0, y + 12.0 + (h1 - vh) / 2.0 + 1.0, t.sub, T::default());
        }
        if !self.text.is_empty() {
            c.txt(&self.text, t.dateFont, x, y + 12.0 + h1 + 5.0, t.sub, T { maxw: Some(tw), ..T::default() });
        }
        c.rule(x, y + h, w, t.sep);
        let name = self.name.clone();
        c.hit((x, y, w, h), &act(move |ui| ui.open_pkg(&name)));
    }
}

/// the running change, on top of every page about packages
pub struct Status { pub label: String, pub val: String, pub icon: &'static str }

impl Status {
    const VAL: &'static str = "400 13.5px/1.2 'IBM Plex Mono',monospace";
    fn vh(&self, c: &Ctx) -> f64 { c.m(if self.val.is_empty() { " " } else { &self.val }, Self::VAL, T::default()).1 }
}

impl Block for Status {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("status", (&self.label).into()) }
    fn height(&self, c: &Ctx, _: f64) -> f64 { 14.0 + 12.0 + (c.m(&self.label, c.t.rowFont, T::default()).1 + 5.0 + self.vh(c)).max(26.0) + 12.0 + 8.0 }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let t = c.t;
        let h = self.height(c, w) - 14.0 - 8.0;
        c.boxed((x, y + 14.0, w, h), t.trayR, "", "", &format!("{}{}", t.keyline2, t.ink));
        c.icon(self.icon, 26.0, x + 16.0 + 13.0, y + 14.0 + h / 2.0, t.ink);
        let tx = x + 16.0 + 26.0 + 14.0;
        let lh = c.m(&self.label, t.rowFont, T::default()).1;
        let ty = y + 14.0 + (h - lh - 5.0 - self.vh(c)) / 2.0;
        let o = T { maxw: Some(w - (tx - x) - 16.0), ..T::default() };
        c.txt(&self.label, t.rowFont, tx, ty, t.ink, o);
        c.txt(&self.val, Self::VAL, tx, ty + lh + 5.0, t.sub, o);
    }
}

pub struct Para(pub String);

impl Block for Para {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("para", (&self.0).into()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 { 16.0 + c.m(if self.0.is_empty() { " " } else { &self.0 }, c.t.rowFont, wrap(w)).1 + 12.0 }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) { c.txt(&self.0, c.t.rowFont, x, y + 16.0, c.t.ink, wrap(w)); }
}

/// apk's own words, a few lines of them
pub struct Mono(pub String);

impl Block for Mono {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("mono", (&self.0).into()) }
    fn height(&self, c: &Ctx, w: f64) -> f64 { 6.0 + 10.0 + c.m(if self.0.is_empty() { " " } else { &self.0 }, MONO, wrap(w - 28.0)).1 + 10.0 + 6.0 }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        c.boxed((x, y + 6.0, w, self.height(c, w) - 12.0), c.t.segR, c.t.sheet, "", "");
        c.txt(&self.0, MONO, x + 14.0, y + 16.0, c.t.ink, wrap(w - 28.0));
    }
}

// ---- the parts of the sheets ----

/// lines, the quiet ones smaller
pub struct Lines(pub Vec<(String, bool)>);

fn line(s: impl Into<String>) -> Box<dyn Part> { Box::new(Lines(vec![(s.into(), false)])) }
fn quiet(s: &str) -> Box<dyn Part> { Box::new(Lines(vec![(s.into(), true)])) }

impl Part for Lines {
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) -> f64 {
        let (t, mut yy) = (c.t, y);
        for (i, (s, quiet)) in self.0.iter().enumerate() {
            yy += if i > 0 { 14.0 } else { 0.0 };
            yy += c.txt(s, if *quiet { t.dateFont } else { t.rowFont }, x, yy, if *quiet { t.sub } else { t.ink }, wrap(w)).1;
        }
        yy - y
    }
}

struct Warn { title: String, names: String }

impl Part for Warn {
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) -> f64 {
        let t = c.t;
        let (o, tx) = (wrap(w - 32.0 - 24.0 - 12.0), x + 16.0 + 24.0 + 12.0);
        let b = T { weight: Some(600), ..o };
        let th = c.m(&self.title, t.rowFont, b).1;
        let h = 12.0 + th + 4.0 + c.m(&self.names, NAMES, o).1 + 12.0;
        c.boxed((x, y, w, h), t.trayR, "", "", &format!("{}{}", t.keyline2, t.ink));
        c.icon("warning", 24.0, x + 16.0 + 12.0, y + 12.0 + 12.0, t.ink);
        c.txt(&self.title, t.rowFont, tx, y + 12.0, t.ink, b);
        c.txt(&self.names, NAMES, tx, y + 12.0 + th + 4.0, t.ink, o);
        h
    }
}

/// a plan's packages, a page of them; the system's bold
struct PlanList { plan: Arc<Plan>, pg: usize }

impl Part for PlanList {
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) -> f64 {
        const NAME: &str = "400 14.5px/1.3 'IBM Plex Mono',monospace";
        let (t, p) = (c.t, &self.plan);
        let head = if p.removes() { "Removed" } else { "What comes along" };
        let of = p.items.len().div_ceil(PER);
        c.rule(x, y, w, t.sepSoft);
        let mut yy = y + border_w(t.sepSoft);
        let lbl = T { caps: Some((t.lblVar, t.lblCase)), ..T::default() };
        let (mut hw, lh) = c.m(head, t.lblFont, lbl);
        hw += head.chars().count() as f64 * ls_em(t.lblLs) * css::drawn_px(t.lblFont);
        c.txt(head, t.lblFont, x, yy + (48.0 - lh) / 2.0, t.ink, T { ls: ls_em(t.lblLs), ..lbl });
        if of > 1 {
            let s = format!("{}/{of}", self.pg + 1);
            let (sw, sh) = c.m(&s, t.dateFont, T::default());
            let lw = sw.max(34.0);
            // a narrow window: the pager under the head
            let under = hw + 12.0 + 48.0 + 10.0 + lw + 10.0 + 48.0 > w;
            yy += if under { 48.0 } else { 0.0 };
            let bx = x + w - 48.0;
            for (gx, glyph, to) in [(bx - 10.0 - lw - 10.0 - 48.0, "chevron_left", self.pg.checked_sub(1)), (bx, "chevron_right", Some(self.pg + 1).filter(|j| *j < of))] {
                c.boxed((gx, yy, 48.0, 48.0), "999px", "", "", &format!("{}{}", t.keyline, t.ink));
                c.icon(glyph, 24.0, gx + 24.0, yy + 24.0, if to.is_some() { t.ink } else { c.off });
                if let Some(j) = to {
                    let p = p.clone();
                    c.hit((gx, yy, 48.0, 48.0), &act(move |ui| { ui.pk.plan_pg = j; ui.show_plan(p.clone()) }));
                }
            }
            c.txt(&s, t.dateFont, bx - 10.0 - lw / 2.0, yy + (48.0 - sh) / 2.0, t.ink, T { align: 1, ..T::default() });
            yy += if under { 8.0 } else { 0.0 };
        }
        yy += 48.0;
        for (n, tag) in p.items.iter().skip(self.pg * PER).take(PER) {
            c.rule(x, yy, w, t.sep);
            yy += border_w(t.sep);
            let (tw, th) = c.m(tag, t.dateFont, T::default());
            let o = T { weight: Some(if p.sys.contains(n) { 600 } else { 400 }), ..T::default() };
            let nh = c.m(n, NAME, o).1;
            let rh = nh.max(th);
            c.txt(n, NAME, x, yy + 9.0 + (rh - nh) / 2.0, t.ink, T { maxw: Some(w - tw - 12.0), ..o });
            c.txt(tag, t.dateFont, x + w, yy + 9.0 + (rh - th) / 2.0, t.sub, T { align: 2, ..T::default() });
            yy += 9.0 + rh + 9.0;
        }
        yy - y
    }
}

/// the settings files a change kept
struct Files(Vec<String>);

impl Part for Files {
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) -> f64 {
        const FILE: &str = "400 13.5px/1.5 'IBM Plex Mono',monospace";
        let (t, o) = (c.t, wrap(w - 32.0));
        let head = format!("{} settings file{} kept", self.0.len(), if self.0.len() == 1 { "" } else { "s" });
        let text = "Your version stays; the new default was saved next to it as …apk-new.";
        let b = T { weight: Some(600), ..T::default() };
        let (hh, th) = (c.m(&head, t.rowFont, b).1, c.m(text, t.dateFont, o).1);
        let h = 12.0 + hh + 6.0 + th + self.0.iter().map(|f| 6.0 + c.m(f, FILE, o).1).sum::<f64>() + 12.0;
        c.boxed((x, y, w, h), t.segR, t.sheet, "", "");
        c.txt(&head, t.rowFont, x + 16.0, y + 12.0, t.ink, b);
        c.txt(text, t.dateFont, x + 16.0, y + 12.0 + hh + 6.0, t.sub, o);
        let mut yy = y + 12.0 + hh + 6.0 + th;
        for f in &self.0 {
            yy += 6.0;
            yy += c.txt(f, FILE, x + 16.0, yy, t.ink, o).1;
        }
        h
    }
}

/// an outlined line with an icon
struct Boxed(&'static str, String);

impl Part for Boxed {
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) -> f64 {
        let (t, o) = (c.t, wrap(w - 32.0 - 24.0 - 12.0));
        let th = c.m(&self.1, t.rowFont, o).1;
        let h = 12.0 + th.max(24.0) + 12.0;
        c.boxed((x, y, w, h), t.segR, "", "", &format!("{}{}", t.keyline, t.ink));
        c.icon(self.0, 24.0, x + 16.0 + 12.0, y + h / 2.0, t.ink);
        c.txt(&self.1, t.rowFont, x + 16.0 + 24.0 + 12.0, y + (h - th) / 2.0, t.ink, o);
        h
    }
}

struct MonoBox(String);

impl Part for MonoBox {
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) -> f64 {
        let h = 12.0 + c.m(&self.0, MONO, wrap(w - 28.0)).1 + 12.0;
        c.boxed((x, y, w, h), c.t.segR, c.t.sheet, "", "");
        c.txt(&self.0, MONO, x + 14.0, y + 12.0, c.t.ink, wrap(w - 28.0));
        h
    }
}

// ---- a change ----

fn done_word(op: Op) -> &'static str { match op { Op::Remove | Op::Uninstall => "removed", Op::Update => "updated", _ => "installed" } }
fn subject(p: &Plan) -> String { if p.name == "*" { "The updates".into() } else { pretty(&p.name) } }
/// the end of a long message
fn tail(s: &str, n: usize) -> String { s.chars().skip(s.chars().count().saturating_sub(n)).collect() }

/// the running change's row
pub fn status(ui: &Ui, b: &mut Blocks) {
    if let Some(r) = &ui.be.packages.run {
        let what = format!("{} {}", r.verb, r.item);
        add!(b, Status { label: if r.plan.is_some() { format!("({}/{}) {what}", r.i, r.n) } else { what }, val: r.note.clone(), icon: "pending" });
    }
}

/// a row whose button changes a package; none while another change runs
pub fn button(ui: &Ui, label: impl Into<String>, sub: impl Into<String>, word: &str, f: impl Fn(&mut Ui) + 'static) -> Item {
    let busy = ui.be.packages.run.is_some();
    Item::new(label, if busy { BUSY.into() } else { sub.into() }).button_if(word, (!busy).then(|| act(f)))
}

/// what such a button does
pub fn ask(op: Op, name: &str, then: Then) -> impl Fn(&mut Ui) + 'static {
    let name = name.to_string();
    move |ui| ui.ask_change(op, &name, then.clone())
}

impl Ui {
    fn open_pkg(&mut self, name: &str) {
        (self.pk.sel, self.pk.from) = (name.into(), self.page.split('#').next().unwrap_or("").into());
        self.go("pkg");
    }

    pub fn pkg_search(&mut self) {
        let (n, names) = self.be.packages.search(&self.pk.q, self.be.demo);
        self.pk.found = (self.pk.q.clone(), n, names);
        self.set_pp("pkg-search", 0);
        self.go("pkg-search");
    }

    /// as if typed there
    pub fn pkg_search_for(&mut self, q: &str) {
        self.pk.q = q.into();
        self.pkg_search();
    }

    /// Works a change out and shows it; `name`: the package, for Uninstall the app.
    pub fn ask_change(&mut self, op: Op, name: &str, then: Then) {
        if self.be.packages.run.is_some() {
            return;
        }
        if !self.be.packages.acked() {
            let name = name.to_string();
            self.sheet = Some(Sheet { icon: Some("info"), parts: vec![Box::new(Lines(vec![
                ("Packages you add or remove are kept when the system updates. Manual edits of the system are not.".into(), false),
                ("This note appears only once.".into(), true)]))], ..Sheet::new("Before your first change", "") }.ok("OK", move |ui| {
                ui.be.ack_packages();
                ui.ask_change(op, &name, then.clone());
            }));
            return;
        }
        self.pk.plan_pg = 0;
        self.sheet = Some(Sheet { icon: Some("pending"), stage: Stage::Wait, parts: vec![quiet("apk is reading the package lists.")], ..Sheet::new("Working out what changes…", "") });
        let show = |ui: &mut Ui, p: Plan| if ui.sheet.as_ref().is_some_and(|s| s.stage == Stage::Wait) { ui.show_plan(Arc::new(p)) };
        if op != Op::Uninstall {
            return self.be.plan(op, name, move |ui, p| show(ui, Plan { then, ..p }));
        }
        let Some(a) = self.be.apps.get(name).cloned() else { return self.close_sheet() };
        let org: Origin = self.be.origin(&a);
        let id = a.id.clone();
        self.be.plan_uninstall(&a, org, move |ui, p| show(ui, Plan { then: Then::AppRemoved(id), ..p }));
    }

    fn show_plan(&mut self, p: Arc<Plan>) {
        if p.err.is_some() || p.items.is_empty() {
            let mut parts = vec![line(if p.err.is_some() { "apk said:" } else { "Nothing would change." })];
            parts.extend(p.err.as_ref().map(|e| Box::new(MonoBox(tail(e, 700))) as Box<dyn Part>));
            self.sheet = Some(Sheet { icon: Some("error"), cancel: "Close", parts, ..Sheet::new(format!("{} can’t be {}", subject(&p), done_word(p.op)), "") });
            return;
        }
        let mut parts = vec![line(&p.what)];
        if let Some((title, names)) = &p.warn {
            parts.push(Box::new(Warn { title: title.clone(), names: names.clone() }));
        } else if !p.sys.is_empty() {
            let (s, are) = if p.sys.len() == 1 { ("", "is") } else { ("s", "are") };
            parts.push(Box::new(Warn { title: format!("Also removes {} package{s} that {are} part of the system", p.sys.len()), names: p.sys.join(", ") }));
        }
        parts.push(Box::new(PlanList { plan: p.clone(), pg: self.pk.plan_pg.min(p.items.len().div_ceil(PER) - 1) }));
        let icon = if p.removes() { "delete" } else { "download" };
        let cta = p.cta.clone();
        self.sheet = Some(Sheet { icon: Some(icon), parts, size: p.size.clone(), ..Sheet::new(&p.title, "") }.ok(&cta, move |ui| ui.start_change(p.clone())));
    }

    fn start_change(&mut self, p: Arc<Plan>) {
        // another program's change asks for the password itself, when it needs one
        if !p.cmd.is_empty() {
            return self.be.change((*p).clone());
        }
        self.be.admin_ok(move |ui, ok| if ok { ui.be.change((*p).clone()) } else { ui.ask_admin("To change packages", move |ui| ui.be.change((*p).clone())) });
    }

    /// a change ended; without a plan: the check for updates
    pub fn pkg_end(&mut self, p: Option<Arc<Plan>>, end: End) {
        if let (Some(p), false) = (&p, matches!(end, End::Failed(_))) {
            match &p.then {
                Then::Nothing => {}
                Then::AppRemoved(id) => self.be.app_removed(id),
                Then::Language(code) => self.be.lang_installed(code),
            }
        }
        let title = p.as_ref().map_or(String::new(), |p| p.done.clone());
        let done = |parts| Sheet { icon: Some("check_circle"), cancel: "", parts, ..Sheet::new(&title, "") }.ok("Done", |_| {});
        self.sheet = Some(match end {
            End::Ok => done(p.iter().filter(|p| !p.after.is_empty()).map(|p| line(&p.after)).collect()),
            End::Notes { files, restart } => {
                let two = !files.is_empty() && !restart.is_empty();
                let mut parts = vec![line(format!("Done, with {} to know.", if two { "two things" } else { "one thing" }))];
                if !files.is_empty() {
                    parts.push(Box::new(Files(files)));
                }
                if restart.is_empty() { done(parts) } else {
                    parts.push(Box::new(Boxed("restart_alt", restart)));
                    Sheet { cancel: "Later", ..done(parts) }.ok("Restart desktop", |ui| ui.be.restart_desktop())
                }
            }
            End::Failed(said) => {
                let who = p.as_ref().and_then(|p| p.cmd.first()).map_or("apk", |c| if c == "waydroid" { "Waydroid" } else { "Flatpak" });
                let title = p.map_or("Checking for updates failed".into(), |p| format!("{} wasn’t {}", subject(&p), done_word(p.op)));
                let parts = vec![line(format!("{who} stopped with this message. Nothing was changed.")), Box::new(MonoBox(if said.is_empty() { "(no message)".into() } else { said }))];
                Sheet { icon: Some("error"), cancel: "Details", other: Some(act(|ui| { ui.sheet = None; ui.go("pkg-output") })), parts, ..Sheet::new(title, "") }.ok("Close", |_| {})
            }
        });
        self.sync_osk();
    }
}

// ---- the pages ----

/// the name of the page behind one of these
pub fn back<'a>(ui: &'a Ui, page: &str) -> Option<&'a str> {
    Some(match page {
        "pkg" => match ui.pk.from.as_str() { "pkg-changes" => "Your changes", "pkg-updates" => "Updates", _ => "Results" },
        "packages" => "Apps",
        "pkg-output" if !ui.pk.sel.is_empty() => &ui.pk.sel,
        p if is(p) => "Packages",
        _ => return None,
    })
}

/// the page behind one of these, when it depends on the way there
pub fn parent(ui: &Ui, page: &str) -> Option<&'static str> {
    match (page, ui.pk.from.as_str()) {
        ("pkg", "pkg-changes") => Some("pkg-changes"),
        ("pkg", "pkg-updates") => Some("pkg-updates"),
        ("pkg", _) => Some("pkg-search"),
        ("pkg-output", _) if !ui.pk.sel.is_empty() => Some("pkg"),
        _ => None,
    }
}

fn or_dash(s: String) -> String { if s.is_empty() { "–".into() } else { s } }
/// a size, when it is known
pub fn amount(b: f64) -> String { if b > 0.0 { mb(b) } else { String::new() } }

pub fn build(ui: &Ui, page: &str) -> Page {
    let (d, mut b): (_, Blocks) = (&ui.be.packages, Vec::new());
    status(ui, &mut b);
    let b = &mut b;
    let title = match page {
        "packages" => {
            add!(b, Head::new("Search", ""), Search { val: ui.pk.q.clone(), focus: ui.pk.kb },
                Note("Alpine packages, including software without a store page, such as RetroArch. Flatpaks are in Software.".into()), Head::new("Your changes", ""));
            let newer: Vec<String> = d.newer.iter().map(|n| n.0.clone()).collect();
            for (label, l) in [("Added by you", &d.added), ("Removed by you", &d.removed), ("Newer than the system", &newer)] {
                add!(b, Item::new(label, if l.is_empty() { "None".into() } else { l.join(", ") }).val(l.len().to_string()).goes("pkg-changes"));
            }
            add!(b, Head::new("Updates", ""));
            if d.state == Updates::List {
                add!(b, Item::new(format!("{} updates available", d.updates.len()), format!("Last checked {}", when(d.checked))).icon("system_update").goes("pkg-updates"));
            } else {
                let sub = if d.state == Updates::None { format!("Up to date · last checked {}", when(d.checked)) } else { "Never checked. Nothing is fetched until you tap Check.".into() };
                add!(b, button(ui, "Check for updates", sub, "Check", |ui| { ui.be.check_updates(); ui.go("pkg-updates") }));
            }
            "Packages".into()
        }
        "pkg-search" => {
            let (q, total, names) = &ui.pk.found;
            let many = *total > LIMIT;
            add!(b, Head::new(format!("{total} result{}", if *total == 1 { "" } else { "s" }), if many { format!("Showing {LIMIT}") } else { "Alpine packages".into() }));
            if many {
                add!(b, Note(format!("More than {LIMIT} results; the first {LIMIT} are shown. Refine your search to see the rest.")));
            }
            if names.is_empty() {
                add!(b, Note("No package matches. Try part of the name, or a word from its description.".into()));
            }
            for n in names {
                let i = d.info(n);
                add!(b, Pkg { name: n.clone(), version: i.version, text: i.text, installed: d.installed(n) });
            }
            format!("“{q}”")
        }
        "pkg" => {
            let n = &ui.pk.sel;
            let (i, inst) = (d.info(n), d.installed(n));
            let status = if !inst { "Not installed" } else if d.added.contains(n) { "Installed · added by you" } else { "Installed" };
            let (word, op, goes) = if inst { ("Remove", Op::Remove, "goes with it") } else { ("Install", Op::Install, "comes along") };
            add!(b, Para(i.text), Head::new("Package", ""), Kv::new("Version", or_dash(i.version)), Kv::new("Status", status),
                Kv::new("Download", or_dash(amount(i.download))), Kv::new("Installed size", or_dash(amount(i.size))), Kv::new("Homepage", or_dash(i.url)),
                button(ui, format!("{word} {}", pretty(n)), format!("Shows what {goes} before anything changes"), word, ask(op, n, Then::Nothing)));
            n.clone()
        }
        "pkg-changes" => {
            let nothing = || Kv::new("Nothing yet", "");
            add!(b, Note(if d.no_base { "This system was not started from a deployment: there is no system to compare with." } else { "Kept when the system updates. Manual edits of the system are not." }.into()),
                Head::new("Added by you", format!("{} packages", d.added.len())));
            for n in &d.added {
                let i = d.info(n);
                add!(b, button(ui, n, format!("{} · {}", i.version, i.text), "Remove", ask(Op::Remove, n, Then::Nothing)));
            }
            if d.added.is_empty() {
                add!(b, nothing());
            }
            add!(b, Head::new("Removed by you", ""));
            for n in &d.removed {
                add!(b, button(ui, n, "Part of the system · removed by you", "Restore", ask(Op::Restore, n, Then::Nothing)));
            }
            if d.removed.is_empty() {
                add!(b, nothing());
            }
            add!(b, Head::new("Newer than the system", ""));
            for (n, v, base, how) in &d.newer {
                let sub = if how == "lowered" { format!("{v} · older than the system’s {base}") } else { format!("{v} · the system has {base}") };
                add!(b, button(ui, n, sub, "Restore", ask(Op::Downgrade, n, Then::Nothing)));
            }
            if d.newer.is_empty() {
                add!(b, nothing());
            }
            "Your changes".into()
        }
        "pkg-updates" => {
            let check = |label: &str, sub: &str| button(ui, label, sub, "Check", |ui| ui.be.check_updates());
            match d.state {
                Updates::Never => add!(b, Note("GlassineOS never checks on its own. Checking fetches the package lists, about 2 MB; nothing is installed.".into()),
                    check("Check for updates", "Never checked")),
                Updates::None => {
                    let w = when(d.checked);
                    let first: String = w.chars().take(1).flat_map(char::to_uppercase).chain(w.chars().skip(1)).collect();
                    add!(b, Kv::new("Status", "Up to date"), Kv::new("Last checked", first), check("Check again", "Fetches the package lists, about 2 MB"));
                }
                Updates::List => {
                    add!(b, button(ui, format!("{} updates", d.updates.len()), format!("Download {} · last checked {}", mb(d.updates_size), when(d.checked)), "Update all",
                        ask(Op::Update, "*", Then::Nothing)), Head::new("Available", ""));
                    for (n, from, to) in &d.updates {
                        add!(b, button(ui, n, format!("{from} → {to}"), "Update", ask(Op::Update, n, Then::Nothing)));
                    }
                }
            }
            "Updates".into()
        }
        _ => {
            if let Some(o) = &d.output {
                add!(b, Note(format!("{} · {} · exit status {}", o.cmd, when(o.when), o.code)));
                for l in o.lines.chunks(6) {
                    add!(b, Mono(l.join("\n")));
                }
            } else {
                add!(b, Note("No output yet: a failed change shows its full apk output here.".into()));
            }
            "apk output".into()
        }
    };
    Page { title, blocks: std::mem::take(b), back: super::Back::Up }
}

// ---- the tests' states (`--pk`) ----

const ERR: &str = "ERROR: unable to select packages:\n  retroarch-1.21.0-r0:\n    conflicts: retroarch-git-1.21.0_git20261028-r0\n      [cmd:retroarch=1.21.0-r0]\n    satisfies: world[retroarch]";

pub fn preset(ui: &mut Ui, name: &str) {
    let show = |ui: &mut Ui, sel: &str, from: &str| {
        (ui.pk.sel, ui.pk.from) = (sel.into(), from.into());
        ui.go("pkg");
    };
    let plan = |ui: &mut Ui, op, n: &str, end: AfterPlan| {
        let p = Arc::new(ui.be.packages.sample_plan(op, n));
        end(ui, p);
    };
    if name != "ack" {
        ui.be.ack_packages();
    }
    match name {
        "search" | "search-lib" => ui.pkg_search_for(if name == "search" { "retroarch" } else { "lib" }),
        "kb" => {
            (ui.pk.q, ui.pk.kb) = ("retro".into(), true);
            ui.go("packages");
        }
        "detail" | "ack" | "install" | "install-p2" | "error" | "ok" => {
            show(ui, "retroarch", "pkg-search");
            match name {
                "detail" => {}
                "ok" => plan(ui, Op::Install, "retroarch", Rc::new(|ui, p| {
                    ui.be.packages.sample_done(&p);
                    ui.pkg_end(Some(p), End::Ok);
                })),
                "error" => plan(ui, Op::Install, "retroarch", Rc::new(|ui, p| ui.pkg_end(Some(p), End::Failed(ERR.into())))),
                _ => {
                    ui.ask_change(Op::Install, "retroarch", Then::Nothing);
                    if name == "install-p2" {
                        ui.pk.plan_pg = 1;
                    }
                }
            }
        }
        "detail-installed" => show(ui, "htop", "pkg-changes"),
        "remove" => {
            show(ui, "sdl2", "pkg-search");
            ui.ask_change(Op::Remove, "sdl2", Then::Nothing);
        }
        "progress" => {
            show(ui, "vim", "pkg-changes");
            plan(ui, Op::Install, "retroarch", Rc::new(|ui, p| {
                let item = p.items[2].0.clone();
                ui.be.packages.run = Some(Run { plan: Some(p), i: 3, n: 12, verb: "Installing".into(), item, note: "12.4 of 48 MB".into() });
            }));
        }
        "notes" => {
            ui.be.packages.sample_updates();
            plan(ui, Op::Update, "*", Rc::new(|ui, p| {
                ui.be.packages.state = Updates::None;
                ui.go("pkg-updates");
                ui.pkg_end(Some(p), sample_notes());
            }));
        }
        "output" => {
            ui.pk.sel = "retroarch".into();
            let head = ["main", "community"].map(|r| format!("fetch https://dl-cdn.alpinelinux.org/alpine/v3.21/{r}/aarch64/APKINDEX.tar.gz"));
            let rest = ["  retroarch-git-1.21.0_git20261028-r0:", "    conflicts: retroarch-1.21.0-r0", "      [cmd:retroarch=1.21.0_git20261028-r0]",
                "    satisfies: world[retroarch-git]", "", "apk add retroarch: exit status 1", "Nothing was changed."];
            let lines = head.into_iter().chain(["fetch https://repo.glassine.org/v3.21/aarch64/APKINDEX.tar.gz".into()]).chain(ERR.lines().map(String::from)).chain(rest.map(String::from));
            ui.be.packages.output = Some(Output { cmd: "apk add retroarch".into(), when: crate::sys::at(None, "%s").parse().ok(), code: 1, lines: lines.collect() });
            ui.go("pkg-output");
        }
        "changes" => ui.go("pkg-changes"),
        "upd-list" => {
            ui.be.packages.sample_updates();
            ui.go("pkg-updates");
        }
        "upd-none" | "upd-never" => {
            ui.be.packages.state = if name == "upd-none" { Updates::None } else { Updates::Never };
            ui.go("pkg-updates");
        }
        n if n.starts_with("uninstall-done-") => {
            ui.app = n["uninstall-done-".len()..].into();
            ui.go("app");
            if let Some(a) = ui.be.apps.get(&ui.app).cloned() {
                let (org, id) = (ui.be.origin(&a), a.id.clone());
                ui.be.plan_uninstall(&a, org, move |ui, p| ui.pkg_end(Some(Arc::new(Plan { then: Then::AppRemoved(id), ..p })), End::Ok));
            }
        }
        n if n.starts_with("uninstall-") => {
            ui.app = n["uninstall-".len()..].into();
            ui.go("app");
            let app = ui.app.clone();
            ui.ask_change(Op::Uninstall, &app, Then::Nothing);
        }
        _ => ui.go("packages"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Backend;

    fn ok(ui: &mut Ui) {
        let f = ui.sheet.as_ref().and_then(|s| s.ok.clone()).expect("a button").1;
        f(ui);
    }

    #[test]
    fn an_install_from_the_note_to_its_end() {
        let mut ui = Ui::new(Backend::new(true), "white");
        ui.pkg_search_for("vim");
        ui.open_pkg("nano");
        ui.ask_change(Op::Install, "nano", Then::Nothing);
        assert_eq!(ui.sheet.as_ref().unwrap().title, "Before your first change");
        ok(&mut ui);
        ui.news(true);
        assert_eq!(ui.sheet.as_ref().unwrap().title, "Install nano?");
        ok(&mut ui);
        ui.news(true);
        assert_eq!(ui.sheet.as_ref().unwrap().title, "Installed nano");
        assert!(ui.be.packages.installed("nano") && ui.be.packages.run.is_none());
        ok(&mut ui);
        assert!(ui.sheet.is_none());
        ui.escape();
        assert_eq!(ui.page, "pkg-search");
    }

    #[test]
    fn a_plan_nobody_waits_for_is_not_shown() {
        let mut ui = Ui::new(Backend::new(true), "white");
        ui.be.ack_packages();
        ui.ask_change(Op::Remove, "vim", Then::Nothing);
        ui.escape();
        ui.news(true);
        assert!(ui.sheet.is_none());
    }
}
