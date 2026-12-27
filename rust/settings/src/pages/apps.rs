// SPDX-License-Identifier: GPL-2.0-or-later
//! E-ink, Apps and an app's own page.
use super::{known, packages, words};
use crate::apps::{App, From};
use crate::blocks::*;
use crate::packages::{Op, Then};
use crate::ui::Ui;

const FLUID: &[(&str, &str)] = &[("fluid", "Fluid"), ("balanced", "Balanced"), ("clear", "Clear"), ("calm", "Calm")];
const DITHER: &[(&str, &str)] = &[("off", "Off"), ("bayer", "Bayer"), ("blue", "Blue"), ("dizzy", "Dizzy")];
const GREY: &[(&str, &str)] = &[("luminance", "Luminance"), ("luma", "Luma")];
const AHEAD: &[(&str, &str)] = &[("predict", "Predict"), ("run", "Early"), ("off", "After read")];
const RENDER: &[(&str, &str)] = &[("gpu", "GPU"), ("short", "GPU, short jobs"), ("l3", "GPU, chunked"), ("cpu", "CPU")];
const CONTENT: &[(&str, &str)] = &[("normal", "Normal"), ("pages", "Pages"), ("moving", "Moving")];
const FREEZE: &[(&str, &str)] = &[("off", "Off"), ("auto", "Auto"), ("always", "Always")];
pub const UPDATES: &[(&str, &str)] = &[("automatic", "Automatic"), ("notify", "Notify only"), ("off", "Off")];
const RENDER_NOTE: &str = "Changes apply the next time the app starts. Apps started from a terminal keep the default.";

fn name(o: &[(&'static str, &'static str)], v: &str) -> &'static str { o.iter().find(|o| o.0 == v).map_or("", |o| o.1) }
fn own(o: &[(&str, &str)]) -> Vec<(String, String)> { o.iter().map(|o| (o.0.into(), o.1.into())).collect() }

/// HOW motion is painted; an app's Content says WHAT is motion
fn fluid_sub(v: &str) -> &'static str {
    match v {
        "balanced" => "How motion is drawn: up to 21 firmer updates a second. A fainter trail behind moving content",
        "clear" => "How motion is drawn: up to 10 full updates a second. Crisp, but scrolling moves in steps",
        "calm" => "How motion is drawn: in full quality, one refresh at a time. Slow, but never faint",
        _ => "How motion is drawn: up to 42 light updates a second. Smoothest scrolling and video",
    }
}

fn dither_sub(v: &str) -> &'static str {
    match v {
        "off" => "Images show in flat greys, with visible banding",
        "bayer" => "Regular grid pattern; steady while things move",
        "blue" => "Fine, even grain; best for photos",
        _ => "Diffused grain; sharpest detail, may shimmer in motion",
    }
}

fn render_sub(v: &str) -> &'static str {
    match v {
        "short" => "The graphics chip, never chunked, even when chunking is on for all apps",
        "l3" => "The graphics chip in small chunks: the panel keeps up beside a heavy game, the app runs a little slower",
        "cpu" => "The processor: about one core while the app draws",
        _ => "The graphics chip, as the desktop",
    }
}

/// a time, as %g has it: "800 ms", "1.5 s"
fn ms(v: i32) -> String { if v >= 1000 { format!("{} s", v as f64 / 1000.0) } else { format!("{v} ms") } }
fn steps(o: &[i32]) -> Vec<(i32, String)> { o.iter().map(|&v| (v, if v == 0 { "Off".into() } else { ms(v) })).collect() }

pub fn eink(ui: &Ui, b: &mut Blocks) -> String {
    let (e, apps) = (&ui.be.eink, &ui.be.apps.all);
    add!(b, Head::new("Motion", "Scrolling, video, games"), Segments::new("Fluidity", fluid_sub(e.fluid), words(FLUID), e.fluid, |ui, v| ui.be.set_fluid(v)),
        Head::new("Dithering", "For images and video"), Dither::new("Pattern", dither_sub(&e.dither), own(DITHER), e.dither.clone(), |ui, v| ui.be.set_dither(&v)));
    let on = e.reuse;
    if e.dither == "dizzy" || apps.iter().any(|a| a.dither.as_deref() == Some("dizzy")) {
        add!(b, Toggle::new("Dots follow scrolling", "Dizzy: moved content keeps its dots instead of new ones (experimental)", on, move |ui| ui.be.set_reuse(!on)));
    }
    let (osk, soft, payback, hammer) = (e.debounce_osk, e.soft, e.payback, e.hammer);
    add!(b, Head { summary: format!("After {} idle · Anti-ghosting {}", ms(e.idle), if payback { "on" } else { "off" }), ..Head::new("Refresh", "") },
        Stepper::new("Idle before full refresh", "Clears ghosting after typing stops", steps(&[150, 250, 400, 600, 800, 1000, 1500, 2000]), e.idle, |ui, v| ui.be.set_idle(v)),
        Stepper::new("Wait for animations to settle", "Paints a short transition once, not its first frame", steps(&[0, 40, 70, 100, 150]), e.debounce, |ui, v| ui.be.set_debounce(v)));
    if e.debounce != 0 {
        add!(b, Toggle::new("Also with the keyboard up", "Letters you type appear a little later", osk, move |ui| ui.be.set_debounce_osk(!osk)));
    }
    let (pointer, boost, panel) = (e.pointer, e.boost, e.gpu_panel);
    add!(b, Toggle::new("Soft refresh", "Changes settle into their greys without a black flash; faint traces can stay a little longer", soft, move |ui| ui.be.set_soft(!soft)),
        Toggle::new("Anti-ghosting", "Predicts and cancels the ghosting fast paints leave", payback, move |ui| ui.be.set_payback(!payback)),
        Toggle::new("Rail hammer", "Black and white get a little extra drive when they land: less ghosting while scrolling", hammer, move |ui| ui.be.set_hammer(!hammer)),
        Head::new("Advanced", ""),
        Segments::new("Colours to grey", if e.grey == "luma" { "The old formula: strong colours turn dark" } else { "Colours keep their lightness: green stays light, blue dark" },
            words(GREY), e.grey, |ui, v| ui.be.set_grey(v)),
        Toggle::new("Mouse pointer", "Shows the pointer of a mouse or touchpad on the panel (the pen and touch hide it)", pointer, move |ui| ui.be.set_pointer(!pointer)),
        Toggle::new("Full CPU speed while scrolling", "The CPU stays at its top clock while a scroll glides on: a little smoother (24 instead of 22 fps), more power",
            boost, move |ui| ui.be.set_boost(!boost)),
        Segments::new("Next frame", match e.ahead.as_str() {
            "run" => "Sway draws the next frame as soon as one arrives",
            "off" => "Sway draws after the panel took its frame. Less GPU contention",
            _ => "Sway draws so its frame lands just before the panel needs it",
        }, words(AHEAD), known(AHEAD, &e.ahead), |ui, v| ui.be.set_ahead(v)),
        Head::new("Rendering", ""),
        Toggle::new("Panel on the GPU", "Graphics chip draws the panel; less CPU", panel, move |ui| ui.be.set_gpu_panel(!panel)));
    let (armed, fell) = (e.armed(), !e.fallback.is_empty() && e.gpu_desk);
    let sub = if armed {
        let open: Vec<String> = e.closes.iter().map(|a| ui.be.apps.name(a)).collect();
        "Tap again to restart. ".to_string() + &if open.is_empty() { "No apps open".into() } else { format!("Closes {}", open.join(", ")) }
    } else if fell {
        format!("On the CPU since a GPU crash at {}. Back on the GPU after a reboot", e.fallback)
    } else {
        "Apps use the graphics chip. Restarts the desktop".into()
    };
    let n = apps.iter().filter(|a| a.render != "gpu").count();
    add!(b, Toggle { armed, sub_ink: !armed && fell, ..Toggle::new("Desktop on the GPU", sub, e.gpu_desk, |ui| ui.be.tap_gpu_desk()) },
        Item::new("Apps' drawing", if n > 0 { format!("{n} app{} not on the plain GPU", if n == 1 { "" } else { "s" }) } else { "All on the GPU".into() }).goes("render-apps"));
    "E-ink".into()
}

fn render(label: &str, a: &App) -> Segments {
    let id = a.id.clone();
    Segments::new(label, render_sub(&a.render), words(RENDER), known(RENDER, &a.render), move |ui, v| ui.be.set_app_render(&id, v))
}

pub fn drawing(ui: &Ui, b: &mut Blocks) -> String {
    add!(b, Note(RENDER_NOTE.into()));
    for a in ui.be.apps.all.iter().filter(|a| a.desk) {
        add!(b, render(&a.name, a));
    }
    "Drawing".into()
}

struct Source { label: &'static str, icon: &'static str, means: &'static str, updates: &'static str, removable: bool }

const SOURCES: [From; 5] = [From::Core, From::System, From::Package, From::Flatpak, From::Android];

/// the sources this device has
fn sources() -> Vec<Source> {
    let d = crate::device::device();
    SOURCES.into_iter().filter(|f| match f { From::Flatpak => d.flatpak, From::Android => d.android, _ => true }).map(source).collect()
}

fn source(f: From) -> Source {
    let s = |label, icon, means, updates| Source { label, icon, means, updates, removable: f != From::Core };
    match f {
        From::Core => s("Core", "lock", "Runs the tablet", "With the system"),
        From::System => s("System", "inventory_2", "Comes with GlassineOS", "With the system"),
        From::Package => s("Package", "package_2", "Added by you from Packages or a pack", "Packages › Updates"),
        From::Flatpak => s("Flatpak", "storefront", "From Software (Flathub)", "In Software"),
        From::Android => s("Android", "android", "Inside Android apps (Waydroid)", "In Android"),
    }
}

pub fn origins(b: &mut Blocks) -> String {
    for s in sources() {
        let how = if s.removable { format!("updates {}", s.updates.to_lowercase()) } else { "can’t be removed".into() };
        add!(b, Item::new(s.label, format!("{} · {how}", s.means)).icon(s.icon));
    }
    "App sources".into()
}

pub fn apps(ui: &mut Ui, b: &mut Blocks) -> String {
    let a = &ui.be.apps;
    let sub = match a.updates.as_str() {
        "notify" if a.pending == 1 => "1 app has an update. Update them in your app store".into(),
        "notify" if a.pending > 0 => format!("{} apps have an update. Update them in your app store", a.pending),
        "notify" => "Nothing installs by itself; the apps with an update are listed here".into(),
        "off" => "Flatpak apps stay as they are until you update them".into(),
        _ => "Flatpak apps for everyone update on their own, about once a day while online".to_string(),
    };
    add!(b, Item { sum: Some("Packages".into()), ..Item::new("Packages", "Alpine packages, also software without a store page").icon("deployed_code").goes("packages") });
    if crate::device::device().flatpak {
        add!(b, Segments::new("Flatpak updates", sub, words(UPDATES), known(UPDATES, &a.updates), |ui, v| ui.be.set_updates(v)));
    }
    add!(b, Item::new("Where apps come from", sources().iter().map(|s| s.label).collect::<Vec<_>>().join(" · ")).icon("help").goes("origins"));
    let shown: Vec<App> = a.all.iter().filter(|a| !a.removed).cloned().collect();
    let n = shown.len();
    let (custom, rest): (Vec<App>, Vec<App>) = shown.into_iter().partition(|a| a.changes() > 0);
    for (l, head, aside) in [(custom, "Customised", String::new()), (rest, "All apps", format!("{n} installed"))] {
        if !l.is_empty() {
            add!(b, Head { list: true, ..Head::new(head, aside) });
        }
        for a in l {
            let org = ui.be.origin(&a);
            let s = source(org.from);
            let mut sub = match a.changes() { 0 => "Follows the defaults".into(), 1 => "1 setting changed".into(), n => format!("{n} settings changed") };
            if ui.be.packages.newer.iter().any(|n| n.0 == org.id) {
                sub = format!("Newer than the system · {sub}");
            }
            if ui.view.cw < 380.0 {
                sub = format!("{} · {sub}", s.label);
            }
            let id = a.id.clone();
            add!(b, Item { frame: true, badge: Some((s.label, s.icon)), ..Item::new(a.name, sub).icon(a.icon).opens(move |ui| { ui.app = id.clone(); ui.go("app") }) });
        }
    }
    if ui.be.apps.all.is_empty() {
        add!(b, Note("No apps found.".into()));
    }
    "Apps".into()
}

/// An "Own ..." switch: on shows the control, still at the default; off puts the default back.
fn own_switch(ui: &Ui, a: &App, label: &str, default: &str, key: &'static str, differs: bool, off: fn(&mut Ui, &str)) -> (bool, Toggle) {
    let k = (a.id.clone(), key);
    let on = differs || ui.own.contains(&k);
    (on, Toggle::new(label, format!("{}{default}", if on { "Default is " } else { "Follows the default: " }), on, move |ui| {
        if on {
            ui.own.remove(&k);
            off(ui, &k.0);
        } else {
            ui.own.insert(k.clone());
        }
    }))
}

/// an app's own choices for the panel daemon
fn app_eink(ui: &Ui, b: &mut Blocks, a: &App) {
    let id = || a.id.clone();
    let (gd, gf) = (ui.be.eink.dither.clone(), ui.be.eink.fluid);
    let (default, dither, gname) = (name(FLUID, gf), a.dither.as_deref(), name(DITHER, &gd));
    let is = |v: Option<&str>| v.map_or("off".to_string(), |v| format!("on · {v}"));
    add!(b, Head { as_row: format!("Own fluidity {} · Own dithering {}", is(a.fluid.map(|f| name(FLUID, f))), is(dither.map(|d| name(DITHER, d)))), ..Head::new("E-ink", "") });
    // on starts as a copy of the default
    let follows = |on: bool, d: &str| format!("{}{d}", if on { "Default is " } else { "Follows the default: " });
    let (i, on) = (id(), a.fluid.is_some());
    add!(b, Toggle::new("Own fluidity", follows(on, default), on, move |ui| ui.be.set_app_fluid(&i, (!on).then_some(gf))));
    if let Some(f) = a.fluid {
        let i = id();
        add!(b, Segments::new("Fluidity", fluid_sub(f), words(FLUID), f, move |ui, v| ui.be.set_app_fluid(&i, Some(v))));
    }
    // (where the default is off, a copy of it would change nothing)
    let (i, on) = (id(), dither.is_some());
    add!(b, Toggle::new("Own dithering", follows(on, gname), on, move |ui| {
        let d = if gd == "off" { "blue" } else { gd.as_str() };
        ui.be.set_app_dither(&i, (!on).then_some(d));
    }));
    if let Some(d) = dither {
        let i = id();
        add!(b, Dither::new("Pattern", dither_sub(d), own(DITHER), d.into(), move |ui, v| ui.be.set_app_dither(&i, Some(&v))));
    }
    let i = id();
    let calm = a.fluid.unwrap_or(gf) == "calm" && a.content == "moving";
    add!(b, Segments::new("Content", match a.content {
        "pages" => "For readers. A new page is not motion: one full-quality refresh, a full flash every 6th page. Only real scrolling uses Fluidity",
        "moving" => "For games and video. Every change is motion, even slow ones with no finger down. Sharpens once the app pauses",
        _ => "What counts as motion: scrolling, dragging and fast changes. Everything else gets one full-quality refresh",
    }, words(CONTENT), a.content, move |ui, v| ui.be.set_app_content(&i, v)),
        Note("Fluidity says how motion is drawn. Content says what counts as motion.".to_string()
            + if calm { " With Calm, motion is drawn in full quality anyway, so Moving changes little." } else { "" }));
}

pub fn app(ui: &mut Ui, b: &mut Blocks) -> String {
    let Some(a) = ui.be.apps.get(&ui.app).cloned() else {
        add!(b, Note("This app has been removed.".into()));
        return "Apps".into();
    };
    let org = ui.be.origin(&a);
    let id = || a.id.clone();
    packages::status(ui, b);
    let d = crate::device::device();
    if d.panel {
        app_eink(ui, b, &a);
    }
    if a.desk {
        let (on, sw) = own_switch(ui, &a, "Own rendering", "GPU", "render", a.render != "gpu", |ui, id| ui.be.set_app_render(id, "gpu"));
        if d.gpu {
            add!(b, Head::new("Rendering", ""), sw);
            if on {
                add!(b, render("Draws with", &a));
            }
            add!(b, Note(RENDER_NOTE.into()));
        }
        let (i, m) = (id(), a.immersive);
        add!(b, Head::new("Window", ""),
            Segments::new("Opens", if m { "Its windows open over the whole screen, the top bar too; its dialogs stay as they are" } else { "Its windows open in a tile of the screen, under the top bar" },
                vec![(false, "Tiled".into()), (true, "Immersive".into())], m, move |ui, v| ui.be.set_app_mode(&i, v)));
    }
    if !a.proc.is_empty() {
        let (on, sw) = own_switch(ui, &a, "Own freezing", "Auto", "freeze", a.freeze != "auto", |ui, id| ui.be.set_app_freeze(id, "auto"));
        add!(b, Head::new("Background", ""), sw);
        if on {
            let i = id();
            add!(b, Segments::new("Freeze in background", match a.freeze.as_str() {
                "off" => "Keeps running on other screens",
                "always" => "Frozen as soon as its screen is hidden. Thawed when you return",
                _ => "Frozen when idle on another screen, but not while it plays audio",
            }, words(FREEZE), known(FREEZE, &a.freeze), move |ui, v| ui.be.set_app_freeze(&i, v)));
        }
    }
    if a.desk {
        let (s, i, fav) = (source(org.from), id(), a.fav);
        add!(b, Head::new("Home", ""), Toggle::new("Favourite", "Listed under Favourite apps on Home", fav, move |ui| ui.be.set_fav(&i, !fav)));
        let i = id();
        add!(b, Item::new("Reset to defaults", "Clear every setting for this app").button_if("Reset", (a.changes() > 0 || fav).then(|| act(move |ui| {
            ui.be.reset_app(&i);
            if fav {
                ui.be.set_fav(&i, false);
            }
            ui.own.retain(|k| k.0 != i);
        }))));
        add!(b, Head { summary: format!("{} · {}{}", s.label, org.id, if a.removed { " · removed" } else { "" }), ..Head::new("Source", "") },
            Kv::new("Comes from", format!("{} · {}", s.label, s.means)), Kv::new(if matches!(org.from, From::Flatpak | From::Android) { "App id" } else { "Package" }, org.id));
        if let Some(p) = org.pack {
            add!(b, Kv::new("Pack", p));
        }
        add!(b, Kv::new("Updates", s.updates));
        let label = format!("Remove {}", a.name);
        if a.removed {
            add!(b, Kv::new("Status", "Removed"));
        } else if s.removable {
            add!(b, packages::button(ui, label, "Shows what goes with it before anything changes", "Remove", packages::ask(Op::Uninstall, &a.id, Then::Nothing)));
        } else {
            add!(b, Item::new(label, "Runs the tablet; can’t be removed").button_if("Remove", None));
        }
    }
    a.name
}
