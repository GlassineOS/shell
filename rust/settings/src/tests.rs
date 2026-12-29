// SPDX-License-Identifier: GPL-2.0-or-later
//! The window as a whole: its header and the way a page is made to fit, the keys, the ornaments.
use super::*;
use crate::finger::Finger;
use crate::ui::{ornament, tabs};
use glassine_window::App;

const SIZES: [(f64, f64); 6] = [(702.0, 884.0), (350.0, 884.0), (702.0, 441.0), (350.0, 441.0), (936.0, 650.0), (462.0, 650.0)];

fn at(page: &str, w: f64, h: f64) -> Finger {
    let mut f = Finger::at(page);
    f.size = (w, h);
    f.look();
    f
}

fn mark(f: &Finger, k: &str) -> String { f.ui.marks.as_ref().unwrap()[k].as_str().unwrap_or("").to_string() }

#[test]
fn the_header_and_the_fit() {
    assert_eq!([(702.0, 884.0), (345.0, 884.0), (936.0, 650.0)].map(|s| mark(&at("eink", s.0, s.1), "header")), ["roomy", "compact", "compact"]);
    let mut f = at("apps", 702.0, 884.0);
    assert_eq!((mark(&f, "fit"), f.of("section-link").len()), ("paged".into(), 0), "a list pages, it does not fold");
    let mut f = at("eink", 345.0, 436.0);
    assert!(mark(&f, "fit").contains("collapsed") && f.of("seg").is_empty());
    let mut f = at("app", 702.0, 884.0);
    f.ui.app = "Firefox ESR".into();
    assert!(f.of("section-link").contains(&"E-ink".into()));
}

/// as the window has it
fn window(page: &str) -> Settings {
    let mut s = Settings { ui: Finger::at(page).ui, hits: Vec::new(), pressed: None, z: 1.0 };
    draw(&mut s);
    s
}

fn draw(s: &mut Settings) {
    s.ui.news(true);
    let to = ImageSurface::create(Format::Rgb24, 702, 884).unwrap();
    s.hits = picture(&mut s.ui, &to, 1.0, 0.0).unwrap();
}

#[test]
fn tab_reaches_everything() {
    let mut s = window("about");
    let n = s.hits.len();
    assert!(n > 0);
    s.key(Key::Tab { back: false });
    assert_eq!(s.ui.kfocus, Some(0));
    s.key(Key::Tab { back: true });
    assert_eq!(s.ui.kfocus, Some(n - 1));
    draw(&mut s);                       // (with the ring)
    s.hits[1].tap = Tap::Do(blocks::act(|ui| ui.go("sound")));
    s.ui.kfocus = Some(1);
    assert!(s.key(Key::Enter));
    assert_eq!(s.ui.page, "sound");
    // a slider moves with the arrows
    draw(&mut s);
    let was = s.ui.be.sound.vol;
    s.ui.kfocus = s.hits.iter().position(|h| matches!(h.tap, Tap::At(_, Some(_))));
    assert!(s.ui.kfocus.is_some() && s.key(Key::Arrow { up: false }));
    assert!(s.ui.be.sound.vol < was);
}

#[test]
fn the_search_field() {
    let mut s = window("packages");
    assert!(!s.ui.typing());
    s.ui.pk.kb = true;
    assert!(s.ui.typing());
    for k in [Key::Text("r".into()), Key::Backspace, Key::Text("v".into())] {
        s.key(k);
    }
    assert_eq!(s.ui.pk.q, "v");
    s.key(Key::Escape);
    assert_eq!((s.ui.typing(), s.ui.page.as_str()), (false, "packages"));
    s.key(Key::Escape);
    assert_eq!(s.ui.page, "apps");
    s.ui.net = "x".into();
    s.ui.go("wifi-new");
    assert!(s.ui.typing());
    s.ui.go("wifi");
    assert!(!s.ui.typing());
}

#[test]
fn a_removed_apps_settings_go_too() {
    let mut s = window("wifi");
    s.ui.be.set_app_fluid("Calendar", Some("clear"));
    s.ui.be.set_fav("Calendar", true);
    pages::packages::preset(&mut s.ui, "uninstall-Calendar");
    s.ui.news(true);
    assert_eq!(s.ui.sheet.as_ref().unwrap().title, "Remove Calendar?");
    s.key(Key::Escape);
    assert_eq!((s.ui.sheet.is_none(), s.ui.page.as_str()), (true, "app"));
    pages::packages::preset(&mut s.ui, "uninstall-done-Calendar");
    s.ui.news(true);
    let a = s.ui.be.apps.get("Calendar").unwrap();
    assert!(a.removed && a.fluid.is_none() && !a.fav);
}

/// at most one sticker, over no text and no control, none beside the way back
#[test]
fn the_sticker_covers_nothing() {
    let over = |a: Rect, b: Rect| a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3;
    let mut shown = 0;
    for theme in ["white", "editorial", "stationery", "scrapbook"] {
        for (w, h) in SIZES {
            for page in tabs().iter().map(|t| t.0).chain(["wifi-net", "kb-langs"]) {
                let mut f = at("about", w, h);
                f.ui.theme = theme.into();
                f.ui.net = "Pi-Home".into();
                f.ui.go(page);
                f.look();
                let (st, texts): (Vec<_>, Vec<_>) = f.texts.iter().partition(|t| t.0.is_empty());
                assert!(st.len() <= 1, "{theme} {page} {w}x{h}");
                for s in &st {
                    shown += 1;
                    assert!(!["wifi-net", "kb-langs"].contains(&page), "{theme} {page} {w}x{h}: beside the way back");
                    let t = texts.iter().find(|t| over(s.1, t.1));
                    assert!(t.is_none(), "{theme} {page} {w}x{h}: over {t:?}");
                    assert!(!f.hits.iter().any(|t| over(s.1, t.rect)), "{theme} {page} {w}x{h}: over a control");
                }
            }
        }
    }
    assert!(shown > 0);
    assert!(tabs().windows(2).all(|t| ornament(t[0].0) != ornament(t[1].0)));
}

/// specs/026-device-capabilities FR-016 to FR-018: what a panel with its own controller says it has
#[test]
fn a_panel_with_its_own_controller() {
    // (as GlassineOS/epd's caps_write has it)
    let caps = "backend=mxc-epdc\npages=on,off,N\nmotion=always\ndither=blue,bayer,dizzy\npaint=\ncurve=\n\
                @dither=on\n@dither_pattern=blue\n@dizzy_reuse=off\n@idle_ms=250\n@debounce_ms=0\n@debounce_osk=0\n\
                @settle=melt\n@grey=luminance\n@pointer=on\n@ahead=predict\n";
    let engine = ["Fluidity", "Anti-ghosting", "Rail hammer", "Panel on the GPU", "Full CPU speed while scrolling"];
    let mut f = Finger::at("eink");
    assert!(engine.iter().all(|s| f.sees(s)), "no file: everything");
    f.ui.be.eink.caps = crate::eink::Caps::parse(caps);
    for s in engine {
        assert!(!f.sees(s), "{s}");
    }
    assert!(f.sees("Pattern") && f.sees("Soft refresh") && f.sees("four greys") && f.sees("Colours to grey"));

    f.ui.app = "KOReader".into();
    f.ui.go("app");
    assert!(f.sees("Full flash: Every 30 pages") && !f.sees("Own fluidity"));
    f.does("E-ink");
    assert!(f.sees("Own dithering") && f.sees("Full flash") && !f.sees("Own fluidity") && !f.sees("Fluidity"));
    f.ui.be.set_app_flash("KOReader", 10);
    assert!(f.sees("Every 10 pages"));
    f.does("Normal");
    assert!(!f.sees("Full flash"));
    f.does("Pages");
    assert!(f.sees("Every 10 pages"));
    // without the file the section is the panel daemon's of before: no choice of a count
    f.ui.be.eink.caps = Default::default();
    assert!(f.sees("Own fluidity") && !f.sees("Full flash:") && !f.sees("Clears what page turns leave behind"));
}

#[test]
fn a_font_of_ones_own() {
    let mut f = Finger::at("appearance");
    assert!(f.sees("Text font"));
    f.ui.be.display.has_autograph = false;
    assert!(!f.sees("Text font"));
}
