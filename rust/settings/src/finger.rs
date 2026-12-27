// SPDX-License-Identifier: GPL-2.0-or-later
//! For the tests: Settings used by hand. A page is drawn, a text on it is found and tapped where it
//! is, as the window does it. `drive` is the same for a test in another language (test/rust-settings/real_pim.py).
use crate::backend::Backend;
use crate::blocks::{Hit, Rect, Tap};
use crate::ui::Ui;
use cairo::{Format, ImageSurface};
use serde_json::{json, Value};
use std::cell::RefCell;

thread_local!(static DRAWN: RefCell<Vec<(String, Rect)>> = const { RefCell::new(vec![]) });

/// something was drawn there (a text; css.rs, or the header's sticker as ""; draw.rs)
pub fn drawn(cr: &cairo::Context, s: &str, x: f64, y: f64, w: f64, h: f64) {
    let ((x, y), (w, h)) = (cr.user_to_device(x, y), cr.user_to_device_distance(w, h).unwrap_or((w, h)));
    DRAWN.with_borrow_mut(|d| d.push((s.into(), (x, y, w, h))));
}

pub struct Finger { pub ui: Ui, pub size: (f64, f64), pub texts: Vec<(String, Rect)>, pub hits: Vec<Hit> }

fn inside(r: Rect, x: f64, y: f64) -> bool { r.0 <= x && x < r.0 + r.2 && r.1 <= y && y < r.1 + r.3 }

impl Finger {
    /// with sample data, in a window high enough for every page
    pub fn new() -> Finger { Finger::on(true) }
    pub fn on(demo: bool) -> Finger {
        let mut ui = Ui::new(Backend::new(demo), "white");
        ui.marks = Some(Value::Null);
        ui.go(crate::ui::tabs()[0].0);
        Finger { ui, size: (702.0, 3000.0), texts: vec![], hits: vec![] }
    }
    pub fn at(page: &str) -> Finger {
        let mut f = Finger::new();
        f.ui.go(page);
        f
    }

    /// draws the page as it is now
    pub fn look(&mut self) -> &mut Finger {
        self.ui.news(false);
        let (w, h) = self.size;
        let s = ImageSurface::create(Format::Rgb24, w as i32, h as i32).unwrap();
        DRAWN.take();
        self.hits = crate::picture(&mut self.ui, &s, 1.0, 2.0 / 8.943).unwrap();
        self.texts = DRAWN.take();
        self
    }
    fn hit(&self, r: Rect) -> Option<&Hit> { self.hits.iter().rev().find(|h| inside(h.rect, r.0 + r.2 / 2.0, r.1 + r.3 / 2.0)) }
    /// is a text on the page that holds `s`?
    pub fn sees(&mut self, s: &str) -> bool { self.look().texts.iter().any(|t| t.0.contains(s)) }
    /// is there that text, and something to tap under it?
    pub fn offers(&mut self, s: &str) -> bool {
        self.look();
        self.texts.iter().any(|t| t.0 == s && self.hit(t.1).is_some())
    }
    /// taps a text; false: there is none, or nothing happens there
    pub fn tap(&mut self, s: &str) -> bool {
        self.look();
        let mut there: Vec<_> = self.texts.iter().filter(|t| t.0 == s).collect();
        if self.ui.sheet.is_some() {
            there.reverse();        // (the question lies over the page)
        }
        let Some((r, tap)) = there.into_iter().find_map(|t| Some((t.1, self.hit(t.1)?.tap.clone()))) else { return false };
        match tap { Tap::Do(f) => f(&mut self.ui), Tap::At(f, _) => f(&mut self.ui, r.0 + r.2 / 2.0, r.1 + r.3 / 2.0) }
        true
    }
    pub fn does(&mut self, s: &str) -> &mut Finger {
        assert!(self.tap(s), "nothing to tap at {s:?} on {}: {:?}", self.ui.page, self.texts.iter().map(|t| &t.0).collect::<Vec<_>>());
        self
    }
    pub fn types(&mut self, s: &str) -> &mut Finger {
        s.chars().for_each(|c| self.ui.typed(&c.to_string()));
        self
    }
    pub fn wipes(&mut self) -> &mut Finger {
        (0..80).for_each(|_| self.ui.backspace());
        self
    }
    /// the page's rows: kind and label
    pub fn rows(&mut self) -> Vec<(String, String)> {
        self.look();
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        self.ui.marks.as_ref().and_then(|m| m["widgets"].as_array()).into_iter().flatten().map(|r| (text(&r["kind"]), text(&r["label"]))).collect()
    }
    /// the labels of the rows of a kind
    pub fn of(&mut self, kind: &str) -> Vec<String> { self.rows().into_iter().filter(|r| r.0 == kind).map(|r| r.1).collect() }
}

/// One command a line from stdin, the page after it as a line of JSON on stdout.
#[test]
#[ignore = "run by test/rust-settings/real_pim.py"]
fn drive() {
    let mut f = Finger::on(false);
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let (cmd, arg) = line.split_once(' ').unwrap_or((&line, ""));
        let mut ok = true;
        match cmd {
            "new" => f = Finger::on(false),
            "go" => f.ui.go(arg),
            "tap" => ok = f.tap(arg),
            "type" => drop(f.types(arg)),
            "wipe" => drop(f.wipes()),
            "enter" => f.ui.enter(),
            "escape" => f.ui.escape(),
            "password" => f.ui.acc_focus(crate::accounts::F::Pw),
            "list" => f.ui.acc_list(if arg == "refused" { "acc-refused" } else { "acc-waiting" }),
            "file" => f.ui.acc_file(arg.into()),
            _ => {}
        }
        let rows = f.rows();
        let texts: Vec<Value> = f.texts.iter().map(|t| json!([t.0, f.hit(t.1).is_some()])).collect();
        println!("\nDRIVE {}", json!({"ok": ok, "page": f.ui.page, "sheet": f.ui.sheet.as_ref().map(|s| &s.title), "rows": rows, "texts": texts, "loaded": f.ui.acc.loaded, "account": f.ui.acc.sel, "user": f.ui.acc.user, "pw": f.ui.acc.pw}));
    }
}
