// SPDX-License-Identifier: GPL-2.0-or-later
//! Appearance, the pen's ink and the measuring of a display.
use std::borrow::Cow;
use super::opts;
use crate::blocks::*;
use crate::css::{color, border_w, T};
use crate::device::device;
use crate::display::{fmt, longer, milli, parse, ruler, START, STEPS};
use crate::pen::{self, Kind, Num, Pen, KINDS};
use crate::css::{theme, themes};
use crate::ui::Ui;
use glassine_text::{m, number, tr, trc};

pub fn appearance(ui: &Ui, b: &mut Blocks) -> String {
    let d = &ui.be.display;
    let compact = ui.view.cw < 560.0 || ui.view.avail < 520.0;
    let tiles = themes().iter().map(|t| Tile {
        name: glassine_ui::voice(t.name).title().into(), t, on: t.name == ui.theme, act: act(move |ui| { ui.theme = t.name.into(); ui.be.set_theme(t.name) }),
    });
    add!(b, Head::new(tr!("Theme"), if compact { "" } else { tr!("The screen refreshes once on change") }));
    if compact {
        tiles.for_each(|t| b.push(Box::new(ThemeRow(t))));
        add!(b, Note(tr!("Applies to the top bar, popups and GTK apps. The screen refreshes once.").into()));
    } else {
        add!(b, Themes(tiles.collect()), Note(tr!("The theme applies to the top bar, popups and every GTK app.").into()));
    }
    if d.has_autograph {
        let sub = if d.autograph { tr!("The whole desktop in your own handwriting. Autograph grows with what you write") } else { tr!("The theme’s own, or Autograph, your handwriting as a font") };
        add!(b, Head::new(tr!("Font"), ""), Segments::new(tr!("Text font"), sub, vec![(false, tr!("The theme’s own").into()), (true, "Autograph".into())], d.autograph,
            |ui, v| if ui.be.display.autograph != v { ui.be.set_font(v, &ui.theme) }));
    }
    sizes(ui, b);
    let dev = device();
    // (without a sensor the screen turns only by hand)
    let (auto, own) = (d.auto && dev.turns, d.own_ws);
    add!(b, Head::new(tr!("Rotation"), if !dev.turns { "" } else if auto { tr!("Auto") } else { tr!("Locked") }));
    if dev.turns {
        add!(b, Toggle::new(tr!("Auto-rotate"), if auto { tr!("Follows the sensor. Tap an orientation to lock it") } else { tr!("Locked. The T marks the top of the screen") }, auto, move |ui| ui.be.set_rot_auto(!auto)));
    }
    add!(b, Rotation::new(auto, d.lock, d.now, |ui, v| ui.be.set_rot_lock(v)),
        Head::new(tr!("Windows"), ""),
        Toggle::new(tr!("Open apps on their own screen"), if own { tr!("An app opened from the drawer gets a new screen") } else { tr!("An app opened from the drawer joins the current screen (up to 4 windows)") },
            own, move |ui| ui.be.set_own_ws(!own)));
    if dev.pen {
        add!(b, Head::new(tr!("Pen"), ""), Item::new(tr!("Pen"), tr!("The default ink of the pen")).icon("draw").val(ui.be.pen.summary()).goes("pen"));
    }
    if !d.unsized_.is_empty() {
        add!(b, Head::new(tr!("Screen size"), tr!("For handwriting")));
    }
    for x in &d.unsized_ {
        let st = x.density.map_or(tr!("Not measured").into(), |v| tr!("{density} pixels per mm", density = fmt(v)));
        // a lone display's row stands without its head
        let row = if d.unsized_.len() == 1 { Item::new(tr!("Screen size"), format!("{} · {st}", x.name)) } else { Item::new(&x.name, st) };
        let key = x.key.clone();
        add!(b, row.opens(move |ui| { ui.screen = key.clone(); ui.go("screen-size") }));
    }
    tr!("Appearance").into()
}

/// the interface size of the chosen display, the text size of every one
fn sizes(ui: &Ui, b: &mut Blocks) {
    let d = &ui.be.display;
    let s = d.screen(&ui.ui_disp);
    let pct = s.map_or(100, |s| s.percent);
    let step = STEPS.iter().find(|p| p.0 == pct).map_or("", |p| p.1);
    add!(b, Head { summary: format!("{} · {}", tr(step), tr!("text {percent} %", percent = d.text)), ..Head::new(tr!("Size and text"), s.map_or(String::new(), |s| format!("{} · {}", s.name, s.dens_text()))) });
    if let Some(s) = s {
        if d.screens.len() > 1 {
            add!(b, Segments::new(tr!("Display"), s.row_text(), d.screens.iter().map(|x| (x.key.clone(), x.name.clone())).collect(), s.key.clone(), |ui, k| ui.ui_disp = k));
        }
        let t = theme(&ui.theme);
        let (text, button) = s.step_mm(pct, crate::css::px(t.bodyPx), crate::css::px(t.rowPx), d.text);
        let key = s.key.clone();
        add!(b, Segments::new(tr!("Interface size · {name}", name = s.name), tr!("Text {text} mm · buttons {button} mm", text = number(text, 1), button = number(button, 1)), opts(&STEPS), pct, move |ui, v| ui.set_ui_size(&key, v)));
    }
    // 100 to 150 in steps of 5, as a slider's 0 to 100
    add!(b, Slider::new(tr!("Text size · every display"), (d.text - 100) * 2, format!("{} %", d.text),
        |ui, v| ui.set_text_size((100 + (v as f64 / 10.0).round_ties_even() as i32 * 5).clamp(100, 150))));
    if ui.size_note {
        add!(b, Note(tr!("Apps that are already open may follow the new size only when they next start.").into()));
    }
}

// ---- the pen ----

/// design px per mm without a display that says it
const PPM: f64 = 4.5;
const SOFT: [(i32, &str, &str); 3] = [(20, m!("Firm"), m!("A crisp edge with a little fade")), (50, m!("Medium"), m!("The edge fades over half the line")), (80, m!("Soft"), m!("Mostly fade: a spray-like line"))];
const NIBS: [(i32, &str, &str); 3] = [(20, m!("Broad"), m!("A wide, flat nib: the line along it is a fifth as thick")), (35, m!("Medium"), m!("A flat nib: a third")), (60, m!("Round"), m!("A nearly round nib: little contrast"))];

pub fn ink(ui: &Ui, b: &mut Blocks) -> String {
    let p = ui.be.pen;
    let ppm = ui.be.display.screen("").filter(|s| s.density > 0.0 && s.factor > 0.0).map_or(PPM, |s| s.density / s.factor);
    let sub = match p.kind {
        Kind::Pen => tr!("A hard, round line, thinner when you press lightly"),
        Kind::Brush => tr!("A fine point that swells and fades out, as a brush's hairs touch and leave the paper"),
        Kind::Charcoal => tr!("A grainy line with a soft, speckled edge"),
        Kind::Calligraphy => tr!("A flat nib: thick across it, thin along it"),
    };
    // tenths of a mm
    let widths = (4..13).chain([14, 16, 18, 20]).map(|v| (v as f64 / 10.0, format!("{} mm", number(v as f64 / 10.0, 1)))).collect();
    add!(b, Note(tr!("The ink for apps that set no pen of their own, from the next stroke on.").into()), Sample(p, ppm), Tray(ppm),
        Segments::new(tr!("Kind"), sub, KINDS.iter().map(|k| (k.0, tr(k.2).into())).collect(), p.kind, |ui, v| ui.be.set_pen_kind(v)),
        Stepper::new(tr!("Width"), tr!("The line at full pressure"), widths, p.width, |ui, v| ui.be.set_pen(Num::Width, v)));
    // the file may hold any number: the nearest choice
    let near = |l: &[(i32, &'static str, &'static str); 3], v: f64| *l.iter().min_by(|a, b| (a.0 as f64 - v).abs().total_cmp(&(b.0 as f64 - v).abs())).unwrap_or(&l[0]);
    let choices = |l: &[(i32, &'static str, &'static str); 3]| l.iter().map(|o| (o.0, tr(o.1).to_string())).collect::<Vec<_>>();
    match p.kind {
        Kind::Charcoal => {
            let v = near(&SOFT, p.soft);
            add!(b, Segments::new(tr!("Softness"), tr(v.2), choices(&SOFT), v.0, |ui, v| ui.be.set_pen(Num::Soft, v.into())),
                Stepper::new(tr!("Density"), tr!("How much of the line is ink: the rest is grain"), (2..=10).map(|v| (v as f64 * 10.0, format!("{} %", v * 10))).collect(), p.density,
                    |ui, v| ui.be.set_pen(Num::Density, v)));
        }
        Kind::Calligraphy => {
            let v = near(&NIBS, p.nib);
            add!(b, Segments::new(tr!("Nib"), tr(v.2), choices(&NIBS), v.0, |ui, v| ui.be.set_pen(Num::Nib, v.into())),
                Stepper::new(tr!("Angle"), tr!("The nib’s slope on the page, from horizontal, rising to the right"), (0..12).map(|a| (a as f64 * 15.0, format!("{}°", a * 15))).collect(), p.angle,
                    |ui, v| ui.be.set_pen(Num::Angle, v)));
        }
        _ => {}
    }
    tr!("Pen").into()
}

/// a stroke of the pen as it is set; design px per mm
struct Sample(Pen, f64);

fn frame(c: &Ctx, x: f64, y: f64, w: f64, h: f64) { c.boxed((x, y, w, h), c.t.trayR, c.t.cardBg, "", &format!("1.5px solid {}", c.t.ink)) }

impl Block for Sample {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("pensample", "".into()) }
    fn height(&self, c: &Ctx, _: f64) -> f64 { 10.0 + 84.0 + 10.0 + border_w(c.t.sep) }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let ty = y + 10.0;
        frame(c, x, ty, w, 84.0);
        let _ = c.cr.save();
        c.cr.rectangle(x + 2.0, ty + 2.0, w - 4.0, 80.0);
        c.cr.clip();
        if let Some(ink) = color(c.t.ink) {
            let _ = pen::stroke(c.cr, &self.0, self.1, &pen::sample(x + 28.0, x + w - 28.0, ty + 42.0, 22.0), ink, true);
        }
        let _ = c.cr.restore();
        c.rule(x, y + self.height(c, w), w, c.t.sep);
    }
}

/// the area to try it in: its frame and Clear; what is written is drawn over it (pen::TryOut)
struct Tray(f64);

impl Block for Tray {
    fn mark(&self) -> (&'static str, Cow<'_, str>) { ("pentray", "".into()) }
    fn height(&self, c: &Ctx, _: f64) -> f64 { 10.0 + 124.0 + 10.0 + border_w(c.t.sep) }
    fn draw(&self, c: &mut Ctx, x: f64, y: f64, w: f64) {
        let (t, ty) = (c.t, y + 10.0);
        frame(c, x, ty, w, 124.0);
        c.txt(tr!("Try it here"), t.dateFont, x + 16.0, ty + 9.0, t.sub, T::default());
        let clear = trc!("pen try-out", "Clear");
        let tw = c.m(clear, t.dateFont, T::default()).0;
        c.txt(clear, t.dateFont, x + w - 16.0 - tw, ty + 9.0, t.ink, T::default());
        c.hit((x + w - 16.0 - tw - 22.0, ty, tw + 44.0, 36.0), &act(|ui| ui.tryout.clear()));
        c.rule(x + 10.0, ty + 30.0, w - 20.0, t.sep);
        c.tray = Some(((x + 3.0, ty + 31.0, w - 6.0, 90.0), self.0));
        c.rule(x, y + self.height(c, w), w, t.sep);
    }
}

// ---- a display of unknown size ----

pub fn screen_size(ui: &Ui, b: &mut Blocks) -> String {
    let Some(x) = ui.be.display.unsized_.iter().find(|x| x.key == ui.screen) else { return tr!("Screen size").into() };
    let (v, key) = (x.density, x.key.clone());
    let cur = v.unwrap_or(START);
    add!(b, Head::new(tr!("Ruler"), if v.is_some() { tr!("Measured") } else { tr!("Not measured") }));
    if x.here {
        let (mm, per, card) = ruler(cur, x.scale, ui.view.cw);
        let key = key.clone();
        add!(b, Note(if card {
            tr!("Hold a bank card against the screen at the line’s left end, or a ruler at its 0, and make the line as long as the card’s long edge.").into()
        } else {
            tr!("Hold a ruler against the screen at the line’s 0 and make the line as long as {length} cm on it.", length = mm / 10.0)
        }), Ruler::new(mm, per, card, move |ui, d| ui.be.set_density(&key, Some(longer(cur, d)))));
    } else {
        add!(b, Note(tr!("Settings is on another display. Move it to {display} to measure there, or type the number.", display = x.name)));
    }
    let edit = ui.ppm.as_ref();
    add!(b, Field { label: tr!("Pixels per millimetre").into(), val: edit.cloned().or(v.map(fmt)).unwrap_or_default(), hint: if edit.is_some() { tr!("Type here") } else { "" }, caret: edit.is_some(), act: Some(act(Ui::type_ppm)) });
    if let Some(s) = edit {
        add!(b, Button::new(tr!("Keep"), "check", true, Ui::enter).off_if(parse(s).is_none()));
    }
    let note = match v {
        _ if ui.ppm_err => tr!("Type a number from 1 to 100, like 3.78.").into(),
        Some(v) => tr!("About {ppi} pixels per inch. Handwriting uses it on this display.", ppi = (v * 25.4).round_ties_even()),
        None => tr!("Until it is measured, handwriting assumes a typical size here.").into(),
    };
    add!(b, Note(note), Button::new(tr!("Forget"), "delete", false, move |ui| ui.be.set_density(&key, None)).off_if(v.is_none()));
    x.name.clone()
}

impl Ui {
    /// a size changed: it is said once that open apps may not follow
    fn note_size(&mut self) {
        let mark = std::env::var("XDG_STATE_HOME").ok().filter(|d| !d.is_empty()).unwrap_or(crate::sys::home() + "/.local/state") + "/glassine/settings-size-note";
        if self.be.demo {
            self.size_note = true;
        } else if !crate::sys::exists(&mark) {
            self.size_note = true;
            let _ = crate::sys::write(&mark, "");
        }
    }

    pub fn set_ui_size(&mut self, key: &str, percent: i32) {
        if self.be.display.screens.iter().any(|s| s.key == key && s.percent != percent) && self.be.set_ui_size(key, percent) {
            self.note_size();
        }
    }

    pub fn set_text_size(&mut self, percent: i32) {
        if self.be.display.text != percent && self.be.set_text_size(percent, &self.theme) {
            self.note_size();
        }
    }

    /// the number field takes the keys
    pub fn type_ppm(&mut self) {
        if self.ppm.is_none() {
            let v = self.be.display.unsized_.iter().find(|x| x.key == self.screen).and_then(|x| x.density);
            (self.ppm, self.ppm_err) = (Some(v.map(fmt).unwrap_or_default()), false);
            self.sync_osk();
        }
    }

    pub fn keep_ppm(&mut self) {
        match self.ppm.as_deref().and_then(parse) {
            Some(v) => {
                self.ppm = None;
                self.sync_osk();
                self.be.set_density(&self.screen.clone(), Some(milli(v)));
            }
            None => self.ppm_err = true,
        }
    }
}
