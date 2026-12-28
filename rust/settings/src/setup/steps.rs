// SPDX-License-Identifier: GPL-2.0-or-later
//! What the steps show. x, y, w: the room under the title; what is drawn lower than the window can
//! be moved up.
use super::data::{self, LANGS, LAYOUTS};
use super::draw::{sized, themes, times, Input, Pen, NARROW};
use super::system::At;
use super::{act, Fld, Setup, Step};
use crate::css::{self, border_w, ls_em, px, T};
use glassine_text::{given, m, number, tr, trc, trn};

const SIZES: [(i32, &str); 4] = [(80, m!("Smaller")), (90, m!("Small")), (100, m!("Default")), (120, m!("Large"))];
const BARS: [&str; 5] = ["", "network_wifi_1_bar", "network_wifi_2_bar", "network_wifi_3_bar", "network_wifi"];
const TIPS: [(&str, &str); 3] = [
    ("swipe_up", m!("Swipe three fingers up for the overview of your screens")), ("touch_app", m!("Hold an app in the drawer for its menu and settings")),
    ("palette", m!("Settings › Appearance changes the voice")),
];

fn about(voice: &str) -> &'static str {
    match voice {
        "editorial" => m!("The journal. Source Serif, double rules, rubricated labels, square corners."),
        "stationery" => m!("The desk. Garamond on laid paper, a leather bar with gilt stitching."),
        "scrapbook" => m!("The journal. Rounded letters, pencil outlines, washi tape and a felt marker."),
        _ => m!("The instrument. Plex Sans, ink keylines, a highlighter for what is current."),
    }
}

/// the themes' words, for tools/i18n (theme.rs is generated)
const _: [&str; 9] = [m!("White"), m!("Editorial"), m!("Stationery"), m!("Scrapbook"), m!("Label"), m!("label"), m!("Suggested"), m!("suggested"), m!("My pick for you")];

/// a part of a network's line ("WPA2 · strong"); what is not the program's word stays
fn net_word(word: &str) -> &str {
    match word {
        "strong" => tr!("strong"), "good" => tr!("good"), "fair" => tr!("fair"), "weak" => tr!("weak"), "Enterprise" => tr!("Enterprise"), "sign-in page" => tr!("sign-in page"),
        "Open" => trc!("network without a password", "Open"),
        other => other,
    }
}

fn plain() -> T<'static> { T::default() }
fn right() -> T<'static> { T { align: 2, ..T::default() } }
fn wrap(w: f64) -> T<'static> { T { maxw: Some(w), wrap: true, ..T::default() } }
fn cut(w: f64) -> T<'static> { T { maxw: Some(w), ..T::default() } }

impl Pen<'_> {
    pub fn step(&mut self, x: f64, y: f64, w: f64, bottom: f64) {
        match self.a.s.step {
            Step::Welcome => self.welcome(x, y, w),
            Step::Look => self.look(x, y, w),
            Step::Location => self.location(x, y, w),
            Step::Keyboard => self.keyboard(x, y, w),
            Step::Network => self.network(x, y, w),
            Step::Account => self.account(x, y, w),
            Step::Software => self.software(x, y, w),
            Step::Review => self.review(x, y, w),
            Step::Installing => self.installing(x, y, w),
            Step::Done => self.done(x + 12.0, y, w - 24.0, bottom),
        }
    }

    fn welcome(&mut self, x: f64, mut y: f64, w: f64) {
        let (k, s, f, sf) = (self.k, &self.a.s, self.f(self.k.row), self.f(self.k.sub));
        y += self.label(tr!("Language"), x, y, Some(w)) + 14.0;
        for (code, native, en) in LANGS {
            let on = code == s.lang;
            let fg = self.row_bg((x, y, w, 54.0), on);
            self.mid(native, &f, x + 16.0, y + 27.0, fg, plain());
            if on {
                self.icon("check", 22.0, x + w - 28.0, y + 27.0, fg);
            } else {
                self.mid(tr(en), &sf, x + w - 54.0, y + 27.0, k.soft, right());
            }
            self.hit((x, y, w, 54.0), act(move |a| { a.s.lang = code.into(); glassine_text::set(code); a.read_display() }));
            y += 58.0;
        }
        y += 10.0;
        self.rule(x, y, w, k.sep);
        let cy = y + 28.0;
        self.icon("accessibility_new", 22.0, x + 11.0, cy, k.ink);
        self.mid(tr!("Larger text"), &f, x + 34.0, cy, k.ink, plain());
        self.mid(tr!("Applies from the next page"), &sf, x + w - 68.0, cy, k.soft, right());
        self.toggle(x + w, cy, s.big, |a| a.s.big = !a.s.big);
    }

    fn look(&mut self, x: f64, mut y: f64, w: f64) {
        let (k, s, sf) = (self.k, &self.a.s, self.f(self.k.sub));
        // (half as large beside the words on a narrow screen, which then have the room for them)
        let (narrow, side) = (w < NARROW, if w < NARROW { 126.0 } else { 230.0 });
        for v in themes() {
            let on = v.name == s.voice;
            let (title, text) = (tr(v.title), tr(about(v.name)));
            let (tx, caps) = (x + side, Some((v.packVar, "none")));
            let nf = times(v.packF, 22.0 / css::drawn_px(v.packF));
            let dw = w - side - if narrow { 14.0 } else { 54.0 };
            let (nh, dh) = (self.size(title, &nf, T { caps, ..plain() }).1, self.size(text, &sf, wrap(dw)).1);
            let h = if narrow { (nh + dh + 24.0).max(72.0) } else { 112.0 };
            self.boxed((x, y, w, h), k.cardR, if on { k.cardOnBg } else { k.paper }, if on { k.cardOnSh } else { k.cardFlat });
            if narrow {
                let _ = self.cr.save();
                self.cr.translate(x + 12.0, y + 12.0);
                self.cr.scale(0.5, 0.5);
                self.mini(v, 0.0, 0.0);
                let _ = self.cr.restore();
            } else {
                self.mini(v, x + 12.0, y + 8.0);
            }
            let ty = y + (h - nh - 4.0 - dh) / 2.0;
            self.txt(title, &nf, tx, ty, k.ink, T { caps, ls: ls_em(v.packLs), ..plain() });
            self.txt(text, &sf, tx, ty + nh + 4.0, k.soft, wrap(dw));
            if on {
                self.icon("check_circle", 24.0, x + w - 24.0, if narrow { ty + nh / 2.0 } else { y + h / 2.0 }, k.ink);
            }
            self.hit((x, y, w, h), act(|a| a.s.voice = v.name.into()));
            y += h + 9.0;
        }
        y = self.ui_size(x, y, w);
        self.txt(tr!("Everything here can be changed later in Settings › Appearance."), &sf, x, y + 4.0, k.soft, wrap(w));
    }

    /// the interface size of the display the setup is on, with a step's sizes in millimetres; the y below
    fn ui_size(&mut self, x: f64, y: f64, w: f64) -> f64 {
        let Some(d) = self.a.display.screens.first() else { return y };
        let t = css::theme(self.k.name);
        let (text, button) = d.step_mm(d.percent, px(t.bodyPx), px(t.rowPx), self.a.display.text);
        let label = format!("{} · {}", tr!("Interface size"), d.name);
        let sub = format!("{} · {}", tr!("Text {size} mm", size = number(text, 1)), tr!("buttons {size} mm", size = number(button, 1)));
        let (l, u) = (self.size(&label, &self.f(self.k.row), plain()), self.size(&sub, &self.f(self.k.sub), plain()));
        let (th, cur) = (l.1 + 2.0 + u.1, d.percent);
        let set: fn(&mut Setup, i32) = |a, v| a.set_ui_size(v);
        let sizes = SIZES.map(|(v, l)| (v, tr(l)));
        if l.0.max(u.0) + 16.0 + self.choices_w(&sizes, cur) <= w {
            return self.row((x, y, w, 76f64.max(th + 24.0)), &label, &sub, true, |p, rx, cy| p.choices(rx, cy, &sizes, cur, set)) + 6.0;
        }
        self.row((x, y, w, th + 16.0), &label, &sub, true, |_, _, _| {});
        self.choices(x + w, y + th + 42.0, &sizes, cur, set);
        y + th + 74.0
    }

    /// a voice in small, 200 x 96: its bar, a letter, a label, a highlight and a button
    fn mini(&mut self, v: &'static super::theme::Theme, x: f64, y: f64) {
        let (cr, edge) = (self.cr, format!("inset 0 0 0 1px {}", v.ink));
        self.boxed((x, y, 200.0, 96.0), v.miniR, v.paper, &edge);
        let _ = cr.save();
        css::clip_round(cr, (x, y, 200.0, 96.0), px(v.miniR));
        css::fill(cr, x, y, 200.0, 24.0, v.miniBarBg);
        if v.miniBarRule != "none" {
            self.rule(x, y + 24.0, 200.0, v.miniBarRule);
        }
        if v.miniStitch != "none" {
            for at in [3.0, 20.0] {
                self.rule(x + 3.0, y + at, 194.0, v.miniStitch);
            }
        }
        let _ = cr.restore();
        self.boxed((x, y, 200.0, 96.0), v.miniR, "", &edge);
        let (tf, lf) = (sized(v.display, "40px/1"), sized(v.lbl, v.miniLblPx));
        self.txt("Aa", &tf, x + 12.0, y + 28.0, v.ink, plain());
        let lx = x + (22.0 + self.size("Aa", &tf, plain()).0).max(62.0);
        self.txt(tr(v.miniLbl), &lf, lx, y + 36.0, v.lblC, T { caps: Some((v.lblVar, v.lblCase)), ls: 0.08, ..plain() });
        self.boxed((lx, y + 54.0, 62.0, 10.0), v.miniHlR, v.highlight, "");
        self.boxed((x + 148.0, y + 64.0, 42.0, 22.0), v.btnR, v.accent, v.miniBtnSh);
    }

    fn location(&mut self, x: f64, mut y: f64, w: f64) {
        let (k, a, f, sf) = (self.k, self.a, self.f(self.k.row), self.f(self.k.sub));
        self.input(Input { at: (x, y, w, 52.0), is: Fld::Query, text: &a.s.query, hidden: false, icon: "search", ls: 0.0, bg: "" });
        // (English says "places" for one too)
        let n = a.places.len();
        let count = if n == 1 { glassine_text::fill(trc!("one place", "{n} places"), &[("n", &n)]) } else { tr!("{n} places", n = n) };
        self.mid(&count, &sf, x + w - 16.0, y + 26.0, k.soft, right());
        y += 66.0;
        for (i, c) in a.places.iter().take(4).enumerate() {
            let fg = self.row_bg((x, y, w, 60.0), i == a.s.city);
            self.icon("location_on", 22.0, x + 27.0, y + 30.0, fg);
            let (nh, zh) = (self.size(&c.name, &f, plain()).1, self.size(&c.line, &sf, plain()).1);
            let ty = y + (60.0 - nh - 2.0 - zh) / 2.0;
            self.txt(&c.name, &f, x + 52.0, ty, fg, cut(w - 160.0));
            self.txt(&c.line, &sf, x + 52.0, ty + nh + 2.0, k.soft, cut(w - 160.0));
            let h12 = match c.h12.rsplit_once(' ') {
                Some((time, "am")) => tr!("{time} am", time = time),
                Some((time, "pm")) => tr!("{time} pm", time = time),
                _ => c.h12.clone(),
            };
            self.mid(if a.s.h24 { &c.h24 } else { &h12 }, k.mono, x + w - 16.0, y + 30.0, fg, right());
            self.hit((x, y, w, 60.0), act(move |a| a.s.city = i));
            y += 64.0;
        }
        y += 10.0;
        let n = tr!("Suggested from your network’s address. No location service is used.");
        let nh = self.size(n, &sf, plain()).1;
        self.icon("wifi_find", 18.0, x + 9.0, y + nh / 2.0, k.soft);
        self.txt(n, &sf, x + 26.0, y, k.soft, cut(w - 26.0));
        y += nh + 20.0;
        y += self.label(tr!("Time and formats"), x, y, Some(w));
        let zone = a.place().map_or("UTC", |p| &p.zone);
        y = self.row((x, y, w, 58.0), tr!("Time zone"), "", false, |p, rx, cy| p.mid(zone, k.mono, rx, cy, k.ink, right()));
        y = self.switch((x, y, w, 58.0), tr!("Set time automatically"), tr!("From the network once it is connected"), false, a.s.ntp, |a| a.s.ntp = !a.s.ntp);
        y = self.row((x, y, w, 62.0), tr!("Clock"), "", false, |p, rx, cy| p.choices(rx, cy, &[(true, tr!("24-hour")), (false, tr!("12-hour"))], a.s.h24, |a, v| a.s.h24 = v));
        let formats = if zone.starts_with("Europe/") { "31.10.2026 · 1.234,56" } else { "10/31/2026 · 1,234.56" };
        self.row((x, y, w, 58.0), tr!("Formats"), tr!("Dates, numbers and the first day of the week"), true, |p, rx, cy| {
            p.icon("chevron_right", 22.0, rx - 11.0, cy, k.ink);
            p.mid(formats, k.mono, rx - 34.0, cy, k.ink, right());
        });
    }

    fn keyboard(&mut self, x: f64, mut y: f64, w: f64) {
        let (k, a, f) = (self.k, self.a, self.f(self.k.row));
        for l in &LAYOUTS {
            let on = l.id == a.s.layout;
            let fg = self.row_bg((x, y, w, 48.0), on);
            self.mid(tr(l.name), &f, x + 16.0, y + 24.0, fg, plain());
            if self.size(tr(l.name), &f, plain()).0 + self.size(l.xkb, k.mono, plain()).0 + 86.0 <= w {
                self.mid(l.xkb, k.mono, x + w - 54.0, y + 24.0, k.soft, right());
            }
            if on {
                self.icon("check", 22.0, x + w - 28.0, y + 24.0, fg);
            }
            self.hit((x, y, w, 48.0), act(|a| {
                a.s.layout = l.id.into();
                a.s.tried.clear();
            }));
            y += 51.0;
        }
        y += 13.0;
        y += self.label(tr!("Try it"), x, y, None) + 12.0;
        let l = LAYOUTS.iter().find(|l| l.id == a.s.layout).unwrap_or(&LAYOUTS[1]);
        let text = if a.s.tried.is_empty() { l.test } else { &a.s.tried };
        self.input(Input { at: (x, y, w, 48.0), is: Fld::Tried, text, hidden: false, icon: "", ls: 0.0, bg: "" });
        y += 60.0;
        let (typed, h, kf) = (text.to_lowercase(), 156.0, self.f(k.keyF));
        self.boxed((x, y, w, h), k.cardR, k.sheet, k.cardFlat);
        let kw = ((w - 24.0 - 36.0 - 50.0) / 11.0).min(44.0);
        for ((row, inset), i) in l.rows.iter().zip([0.0, 14.0, 36.0]).zip(0..) {
            let (mut kx, ky) = (x + 12.0 + inset, y + 12.0 + 46.0 * i as f64);
            for ch in row.chars() {
                self.boxed((kx, ky, kw, 40.0), k.keyR, if typed.contains(ch) { k.highlight } else { k.paper }, k.keySh);
                self.mid(&ch.to_string(), &kf, kx + kw / 2.0, ky + 20.0, k.ink, T { align: 1, ..plain() });
                kx += kw + 5.0;
            }
        }
        y += h + 12.0;
        self.switch((x, y, w, 56.0), tr!("On-screen keyboard"), tr!("Opens in text fields when no keyboard is attached"), true, a.s.osk, |a| a.s.osk = !a.s.osk);
    }

    fn network(&mut self, x: f64, mut y: f64, w: f64) {
        let (k, a, f, sf) = (self.k, self.a, self.f(self.k.row), self.f(self.k.sub));
        for n in &a.nets {
            let (on, joined) = (n.ssid == a.s.net, a.s.joined.as_ref() == Some(&n.ssid));
            let open = on && !joined && n.icon != "badge";
            let h = if open { 136.0 + 2.0 * self.size("x", &sf, wrap(w - 32.0)).1 } else { 58.0 };
            if on {
                self.boxed((x, y, w, h), k.rowR, k.netOnBg, k.cardFlat);
            }
            self.icon(BARS[n.bars.min(4)], 24.0, x + 28.0, y + 29.0, k.ink);
            let mut line = n.line.split(" · ").map(net_word);
            let sub = if joined { format!("{} · {}", tr!("Connected"), line.next().unwrap_or("")) } else { line.collect::<Vec<_>>().join(" · ") };
            let (nh, sh) = (self.size(&n.ssid, &f, plain()).1, self.size(&sub, &sf, plain()).1);
            let ty = y + (58.0 - nh - 1.0 - sh) / 2.0;
            self.txt(&n.ssid, &f, x + 54.0, ty, k.ink, plain());
            self.txt(&sub, &sf, x + 54.0, ty + nh + 1.0, k.soft, plain());
            let icon = if joined { "check" } else { n.icon };
            if !icon.is_empty() {
                self.icon(icon, 20.0, x + w - 26.0, y + 29.0, k.soft);
            }
            let ssid = n.ssid.clone();
            self.hit((x, y, w, 58.0), act(move |a| {
                a.s.net = ssid.clone();
                a.focus(Fld::Wpw);
            }));
            if open {
                let (fy, cw) = (y + 62.0, self.button_w(tr!("Connect"), false, true));
                let fw = w - 42.0 - cw;
                self.input(Input { at: (x + 16.0, fy, fw, 48.0), is: Fld::Wpw, text: &a.s.wpw, hidden: true, icon: "key", ls: 0.18, bg: k.paper });
                self.eye(x + 16.0 + fw, fy, 48.0);
                let ssid = n.ssid.clone();
                self.primary(x + w - 16.0 - cw, fy, tr!("Connect"), None, Some(act(move |a| a.connect(&ssid))));
                self.txt(tr!("Only used to fetch software packs and the time. The password is kept in the system keyring."), &sf, x + 16.0, fy + 58.0, k.soft, wrap(w - 32.0));
            }
            y += h + 6.0;
        }
        self.rule(x, y + 6.0, w, k.sep);
        let hidden = tr!("Hidden network…");
        let h = self.size(hidden, &f, plain()).1;
        self.icon("add", 22.0, x + 27.0, y + 18.0 + h / 2.0, k.ink);
        self.txt(hidden, &f, x + 50.0, y + 18.0, k.ink, plain());
    }

    fn account(&mut self, x: f64, mut y: f64, w: f64) {
        let (k, s, f, sf) = (self.k, &self.a.s, self.f(self.k.row), self.f(self.k.sub));
        // (on a narrow screen the labels stand above the fields)
        let narrow = w < NARROW;
        let (fx, fw) = if narrow { (x, w) } else { (x + 148.0, w - 148.0) };
        // a name that can't be used is said at once, what is missing once Continue was tapped
        let wrong = s.account_wrong().filter(|(f, _)| s.asked || match f { Fld::User => !s.user.is_empty(), Fld::Host => !s.host.is_empty(), _ => false });
        let label_at = |p: &mut Self, label: &str, y: &mut f64| {
            if narrow {
                *y += p.txt(label, &f, x, *y, k.ink, plain()).1 + 4.0;
            } else {
                p.mid(label, &f, x, *y + 22.0, k.ink, plain());
            }
        };
        let home = tr!("Your home folder: /home/{user}", user = s.user);
        for (label, is, text, hint) in [(tr!("Your name"), Fld::Name, &s.name, tr!("Shown on the lock screen")), (tr!("Username"), Fld::User, &s.user, &home), (tr!("Device name"), Fld::Host, &s.host, ""),
            (tr!("Password"), Fld::Pw, &s.pw, ""), (tr!("Confirm"), Fld::Pw2, &s.pw2, "")] {
            label_at(self, label, &mut y);
            let hidden = matches!(is, Fld::Pw | Fld::Pw2);
            self.input(Input { at: (fx, y, fw, 44.0), is, text, hidden, icon: "", ls: if hidden { 0.12 } else { 0.0 }, bg: "" });
            if is == Fld::Pw {
                self.eye(fx + fw, y, 44.0);
            }
            y += 44.0;
            if let Some((_, why)) = wrong.filter(|r| r.0 == is) {
                y += 4.0 + self.wrong(tr(why), fx, y + 4.0, fw);
            } else if !hint.is_empty() {
                y += 4.0 + self.txt(hint, &sf, fx, y + 4.0, k.soft, plain()).1;
            }
            y += if narrow { 14.0 } else { 8.0 };
        }
        let rules = s.pw_rules().map(|(ok, t)| (ok, tr(t)));
        let h = rules.iter().map(|r| self.size(r.1, &sf, plain()).1).sum::<f64>() + 26.0;
        self.boxed((fx, y + 2.0, fw, h), k.cardR, k.sheet, "");
        let mut ry = y + 12.0;
        for (ok, t) in rules {
            let th = self.size(t, &sf, plain()).1;
            self.icon(if ok { "check_circle" } else { "radio_button_unchecked" }, 20.0, fx + 26.0, ry + th / 2.0, k.ink);
            self.txt(t, &sf, fx + 46.0, ry, if ok { k.ink } else { k.soft }, plain());
            ry += th + 3.0;
        }
        y += h + 14.0;
        self.rule(x, y, w, k.sep);
        y += border_w(k.sep);
        y = self.switch((x, y, w, 56.0), tr!("Use it for administrator tasks"), tr!("Software updates and system settings ask for it"), false, s.admin, |a| a.s.admin = !a.s.admin);
        y = self.switch((x, y, w, 56.0), tr!("Log in without the password"), tr!("Anyone who wakes the tablet gets to your files"), false, s.auto, |a| a.s.auto = !a.s.auto);
        y += 12.0;
        label_at(self, tr!("Admin password"), &mut y);
        self.input(Input { at: (fx, y, fw, 44.0), is: Fld::Apw, text: &s.apw, hidden: true, icon: "", ls: 0.12, bg: "" });
        self.eye(fx + fw, y, 44.0);
        if let Some((_, why)) = wrong.filter(|r| r.0 == Fld::Apw) {
            y += 4.0 + self.wrong(tr(why), fx, y + 48.0, fw);
        }
        let now = if s.apw == "glassine" { tr!("Still the default, glassine.") } else if s.apw.chars().count() < 8 { tr!("At least 8 characters.") } else { tr!("Changed from the default.") };
        self.txt(&format!("{} {now}", tr!("The system account's (root), for system tasks and the recovery.")), &sf, fx, y + 48.0, k.soft, wrap(fw));
    }

    fn software(&mut self, x: f64, y: f64, w: f64) {
        // (one below the other on a narrow screen)
        let cols = if w < 560.0 { 1 } else { 2 };
        let (k, a, cw) = (self.k, self.a, (w - 12.0 * (cols - 1) as f64) / cols as f64);
        let (pf, sf, af, caps) = (self.f(k.packF), self.f(k.sub), self.f(k.appsF), Some((k.packVar, "none")));
        for (i, p) in a.packs.iter().enumerate() {
            let (cx, cy) = (x + (i % cols) as f64 * (cw + 12.0), y + (i / cols) as f64 * 112.0);
            let on = a.s.chosen.contains(&p.id);
            let (name, desc) = (given(&p.name), given(&p.desc));
            self.boxed((cx, cy, cw, 100.0), k.cardR, if on { k.cardOnBg } else { k.paper }, if on { k.cardOnSh } else { k.cardFlat });
            let (ix, iy, nh) = (cx + 14.0, cy + 12.0, self.size(&name, &pf, T { caps, ..plain() }).1);
            let rh = nh.max(24.0);
            let my = iy + rh / 2.0;
            self.icon(&p.icon, 22.0, ix + 11.0, my, k.ink);
            let mut rx = cx + cw - 14.0;
            self.boxed((rx - 24.0, my - 12.0, 24.0, 24.0), k.cbR, if on { k.accent } else { "" }, &if on { String::new() } else { format!("{}{}", k.keyring, k.ink) });
            if on {
                self.icon("check", 18.0, rx - 12.0, my, k.onAccent);
            }
            rx -= 34.0;
            if p.rec {
                let caps = self.caps();
                let rec = tr(k.rec);
                let (tw, th) = self.size(rec, k.tagF, T { caps, ..plain() });
                let tw = tw + rec.chars().count() as f64 * 0.06 * css::drawn_px(k.tagF);
                self.boxed((rx - tw - 12.0, my - th / 2.0 - 2.0, tw + 12.0, th + 4.0), k.tagR, k.highlight, "");
                self.txt(rec, k.tagF, rx - tw - 6.0, my - th / 2.0, k.ink, T { caps, ls: 0.06, ..plain() });
                rx -= tw + 22.0;
            }
            self.txt(&name, &pf, ix + 32.0, iy + (rh - nh) / 2.0, k.ink, T { caps, ls: ls_em(k.packLs), ..cut(rx - ix - 32.0) });
            self.txt(&desc, &sf, ix, iy + rh + 5.0, k.ink, cut(cw - 28.0));
            let sz = data::size1(p.mb);
            let (zw, zh) = self.size(&sz, k.mono, plain());
            self.txt(&sz, k.mono, cx + cw - 14.0, cy + 88.0 - zh, k.ink, right());
            let apps = given(&p.apps);
            let ah = self.size(&apps, &af, plain()).1;
            self.txt(&apps, &af, ix, cy + 88.0 - ah, k.soft, cut(cw - 36.0 - zw));
            let id = p.id.clone();
            self.hit((cx, cy, cw, 100.0), act(move |a| a.toggle_pack(&id)));
        }
        let y = y + a.packs.len().div_ceil(cols) as f64 * 112.0 + 4.0;
        self.txt(tr!("Packs install after setup and can be added or removed any time in Software. Containers start only when you use them, so they don’t cost battery while the tablet sleeps."), &sf, x, y, k.soft, wrap(w));
    }

    /// a line that is important: an icon and a text in a box; the y below
    /// why a field can't stay as it is; its height
    fn wrong(&mut self, why: &str, x: f64, y: f64, w: f64) -> f64 {
        let sf = self.f(self.k.sub);
        self.icon("error", 18.0, x + 9.0, y + self.size("x", &sf, plain()).1 / 2.0, self.k.ink);
        self.txt(why, &sf, x + 24.0, y, self.k.ink, T { weight: Some(600), ..wrap(w - 24.0) }).1
    }

    fn notice(&mut self, (x, y, w): (f64, f64, f64), icon: &str, text: &str, bg: &str, sh: &str) -> f64 {
        let (k, sf) = (self.k, self.f(self.k.sub));
        let h = self.size(text, &sf, wrap(w - 70.0)).1 + 28.0;
        self.boxed((x, y, w, h), k.cardR, bg, sh);
        self.icon(icon, 24.0, x + 28.0, y + 26.0, k.ink);
        self.txt(text, &sf, x + 54.0, y + 14.0, k.ink, wrap(w - 70.0));
        y + h
    }

    fn review(&mut self, x: f64, mut y: f64, w: f64) {
        let (k, a, s, f, lf, caps) = (self.k, self.a, &self.a.s, self.f(self.k.row), self.f(self.k.lbl), self.caps());
        self.rule(x, y, w, k.sepStrong);
        y += border_w(k.sepStrong);
        let packs: Vec<String> = a.chosen().map(|p| given(&p.name)).collect();
        let mb = a.chosen().map(|p| p.mb as u64).sum();
        let bw = self.button_w(tr!("Change"), false, false);
        // (the value under its label on a narrow screen)
        let narrow = w < NARROW;
        let vw = if narrow { w - 54.0 - bw } else { w - 188.0 - bw };
        for step in a.steps.iter().copied() {
            let (icon, label, val) = match step {
                Step::Welcome => ("translate", tr!("Language"), LANGS.iter().find(|l| l.0 == s.lang).map_or("", |l| l.1).to_string()),
                Step::Look => ("palette", tr!("Look"), tr(k.title).into()),
                Step::Location => ("schedule", tr!("Location"), a.place().map_or("UTC".into(), |c| format!("{} · {} · {}", c.name.split(',').next().unwrap_or(""), c.zone, if s.h24 { tr!("24-hour") } else { tr!("12-hour") }))),
                Step::Keyboard => ("keyboard", tr!("Keyboard"), LAYOUTS.iter().find(|l| l.id == s.layout).map_or("", |l| tr(l.name)).into()),
                Step::Network => ("wifi", tr!("Network"), s.joined.clone().unwrap_or(tr!("Not connected — packs install later").into())),
                Step::Account => {
                    let mut l = vec![format!("{} ({})", s.name, s.user)];
                    l.extend(s.admin.then(|| tr!("administrator").into()));
                    l.extend(s.auto.then(|| tr!("no password at login").into()));
                    l.push(if s.apw == "glassine" { tr!("admin password glassine (default)") } else { tr!("admin password changed") }.into());
                    ("person", tr!("Account"), l.join(" · "))
                }
                Step::Software => ("deployed_code", tr!("Software"), if packs.is_empty() { trc!("software packs", "None").into() } else { format!("{} · {}", packs.join(", "), data::size(mb)) }),
                _ => continue,
            };
            let (lh, vh) = (self.size(label, &lf, T { caps, ..plain() }).1, self.size(&val, &f, wrap(vw)).1);
            let h = (16.0 + vh + if narrow { lh + 6.0 } else { 0.0 }).max(58.0);
            let cy = y + h / 2.0;
            self.icon(icon, 22.0, x + 11.0, cy, k.ink);
            let (lt, vx, vy) = if narrow { (cy - (lh + 4.0 + vh) / 2.0, x + 40.0, cy + (lh + 4.0) / 2.0) } else { (cy - lh / 2.0, x + 174.0, cy) };
            self.txt(label, &lf, x + 40.0, lt, k.lblC, T { caps, ls: ls_em(k.lblLs), ..plain() });
            self.mid(&val, &f, vx, vy, k.ink, wrap(vw));
            self.button(x + w - bw, cy - 20.0, tr!("Change"), None, move |a| a.go(step));
            self.rule(x, y + h, w, k.sep);
            y += h + border_w(k.sep);
        }
        self.notice((x, y + 16.0, w), "info", tr!("Setup writes only to the GlassineOS partition. Android and TWRP stay where they are: Power › Restart into Android still works afterwards."), k.paper, k.noteSh);
    }

    fn installing(&mut self, x: f64, mut y: f64, w: f64) {
        let (k, f, st) = (self.k, self.f(self.k.row), self.a.progress());
        // what went wrong comes before the list, which may be longer than the screen
        if let Some(why) = &st.failed {
            y = self.notice((x, y, w), "warning", &tr!("Setup stopped: {why}", why = why), k.paper, k.noteSh) + 18.0;
            let made = self.a.apply.account_made();
            let mut bx = x;
            // doing it again is safe; with the account there the desktop can start
            for n in 0..if made { 3 } else { 2 } {
                let (label, icon) = [(tr!("Try again"), "restart_alt"), (tr!("Change something"), "arrow_back"), (tr!("Start anyway"), "arrow_forward")][n];
                if bx > x && bx + self.button_w(label, true, false) > x + w {
                    (bx, y) = (x, y + 60.0);
                }
                bx += 14.0 + self.button(bx, y, label, Some(icon), move |a| match n {
                    0 => a.go(Step::Installing),
                    1 => a.go(Step::Review),
                    _ => a.ended = true,
                });
            }
            y += 48.0 + 24.0;
        }
        let th = self.txt(&st.now, k.mono, x, y, k.ink, plain()).1;
        self.txt(&st.mb, k.mono, x + w, y, k.ink, right());
        y += th + 18.0;
        self.rule(x, y, w, k.sepStrong);
        y += border_w(k.sepStrong);
        for (label, at, note) in &st.steps {
            let icon = match at { At::Done => "check_circle", At::Now => "pending", At::Failed => "error", At::Todo => "radio_button_unchecked" };
            let fg = if *at == At::Todo { k.soft } else { k.ink };
            self.icon(icon, 22.0, x + 11.0, y + 26.0, fg);
            self.mid(label, &f, x + 36.0, y + 26.0, fg, T { weight: (*at == At::Now).then_some(600), ..plain() });
            if !note.is_empty() {
                self.mid(note, k.mono, x + w, y + 26.0, fg, right());
            }
            self.rule(x, y + 52.0, w, k.sep);
            y += 52.0 + border_w(k.sep);
        }
        y += 18.0;
        if st.failed.is_none() {
            self.notice((x, y, w), "contrast", tr!("The screen redraws once per step, not continuously. You can put the tablet down; it won’t sleep until setup is done."), k.sheet, "");
        }
    }

    fn done(&mut self, x: f64, y: f64, w: f64, bottom: f64) {
        let (k, s, caps) = (self.k, &self.a.s, self.caps());
        let over = match k.name { "editorial" => tr!("finis"), "stationery" => tr!("the desk is laid"), "scrapbook" => tr!("All stuck in!"), _ => tr!("Ready") };
        let title = tr!("All set, {name}.", name = s.name.split_whitespace().next().unwrap_or(&s.user));
        let (n, bad) = self.a.installed();
        let mut lead = if n > 0 { trn!(n, "{n} pack installed.", "{n} packs installed.") + " " } else { String::new() };
        if !bad.is_empty() {
            let names = bad.iter().map(|b| given(b)).collect::<Vec<_>>().join(", ");
            lead += &trn!(bad.len(), "Could not install {names}: add it later in Software.", "Could not install {names}: add them later in Software.", names = names);
            lead += " ";
        }
        lead += tr!("Your tablet is ready to read, write and work on.");
        let (f, lf, df, sf) = (self.f(k.row), self.f(k.lbl), self.f(k.display), self.f(k.lead));
        let (oh, th, lh) = (self.size(over, &lf, T { caps, ..plain() }).1, self.size(&title, &df, plain()).1, self.size(&lead, &sf, wrap(w)).1);
        let mut y = y + ((bottom - y - (96.0 + oh + th + lh + 177.0 + 88.0)) / 2.0).max(0.0);
        self.logo(x, y, 96.0, k.ink);
        y += 118.0;
        self.txt(over, &lf, x, y, k.lblC, T { caps, ls: ls_em(k.lblLs), ..plain() });
        y += oh + 22.0;
        self.txt(&title, &df, x, y, k.ink, T { ls: ls_em(k.displayLs), ..plain() });
        y += th + 22.0;
        self.txt(&lead, &sf, x, y, k.soft, wrap(w));
        y += lh + 22.0;
        self.rule(x, y, w, k.sep);
        // (the first needs three fingers)
        for (icon, label) in TIPS.into_iter().skip(usize::from(crate::device::device().fingers < 3)) {
            let o = if w < NARROW { wrap(w - 38.0) } else { cut(w - 38.0) };
            let h = (self.size(tr(label), &f, o).1 + 20.0).max(58.0);
            self.icon(icon, 24.0, x + 12.0, y + h / 2.0, k.ink);
            self.mid(tr(label), &f, x + 38.0, y + h / 2.0, k.ink, o);
            y += h;
            self.rule(x, y, w, k.sep);
        }
    }
}
