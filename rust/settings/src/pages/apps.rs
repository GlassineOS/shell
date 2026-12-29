// SPDX-License-Identifier: GPL-2.0-or-later
//! E-ink, Apps and an app's own page.
use super::{known, packages, words};
use crate::apps::{App, From};
use crate::blocks::*;
use crate::packages::{Op, Then};
use crate::ui::Ui;
use glassine_text::{m, number, tr, trc, trn};

const FLUID: &[(&str, &str)] = &[("fluid", m!("Fluid")), ("balanced", m!("Balanced")), ("clear", m!("Clear")), ("calm", m!("Calm"))];
const DITHER: &[(&str, &str)] = &[("off", m!("Off")), ("bayer", m!("Bayer")), ("blue", m!("Blue")), ("dizzy", m!("Dizzy"))];
const GREY: &[(&str, &str)] = &[("luminance", m!("Luminance")), ("luma", m!("Luma"))];
const AHEAD: &[(&str, &str)] = &[("predict", m!("Predict")), ("run", m!("Early")), ("off", m!("After read"))];
const RENDER: &[(&str, &str)] = &[("gpu", m!("GPU")), ("short", m!("GPU, short jobs")), ("l3", m!("GPU, chunked")), ("cpu", m!("CPU"))];
const CONTENT: &[(&str, &str)] = &[("normal", m!("Normal")), ("pages", m!("Pages")), ("moving", m!("Moving"))];
const FREEZE: &[(&str, &str)] = &[("off", m!("Off")), ("auto", m!("Auto")), ("always", m!("Always"))];
pub const UPDATES: &[(&str, &str)] = &[("automatic", m!("Automatic")), ("notify", m!("Notify only")), ("off", m!("Off"))];
const RENDER_NOTE: &str = m!("Changes apply the next time the app starts. Apps started from a terminal keep the default.");

fn name(o: &[(&'static str, &'static str)], v: &str) -> &'static str { o.iter().find(|o| o.0 == v).map_or("", |o| o.1) }
fn own(o: &[(&str, &'static str)]) -> Vec<(String, String)> { o.iter().map(|o| (o.0.into(), tr(o.1).into())).collect() }

/// HOW motion is painted; an app's Content says WHAT is motion
fn fluid_sub(v: &str) -> &'static str {
    match v {
        "balanced" => tr!("How motion is drawn: up to 21 firmer updates a second. A fainter trail behind moving content"),
        "clear" => tr!("How motion is drawn: up to 10 full updates a second. Crisp, but scrolling moves in steps"),
        "calm" => tr!("How motion is drawn: in full quality, one refresh at a time. Slow, but never faint"),
        _ => tr!("How motion is drawn: up to 42 light updates a second. Smoothest scrolling and video"),
    }
}

fn dither_sub(v: &str) -> &'static str {
    match v {
        "off" => tr!("Images show in flat greys, with visible banding"),
        "bayer" => tr!("Regular grid pattern; steady while things move"),
        "blue" => tr!("Fine, even grain; best for photos"),
        _ => tr!("Diffused grain; sharpest detail, may shimmer in motion"),
    }
}

fn render_sub(v: &str) -> &'static str {
    match v {
        "short" => tr!("The graphics chip, never chunked, even when chunking is on for all apps"),
        "l3" => tr!("The graphics chip in small chunks: the panel keeps up beside a heavy game, the app runs a little slower"),
        "cpu" => tr!("The processor: about one core while the app draws"),
        _ => tr!("The graphics chip, as the desktop"),
    }
}

/// a time, as %g has it: "800 ms", "1.5 s"
fn ms(v: i32) -> String {
    let digits = if v % 1000 == 0 { 0 } else if v % 100 == 0 { 1 } else if v % 10 == 0 { 2 } else { 3 };
    if v >= 1000 { format!("{} s", number(v as f64 / 1000.0, digits)) } else { format!("{v} ms") }
}
fn steps(o: &[i32]) -> Vec<(i32, String)> { o.iter().map(|&v| (v, if v == 0 { tr!("Off").into() } else { ms(v) })).collect() }

pub fn eink(ui: &Ui, b: &mut Blocks) -> String {
    let (e, apps) = (&ui.be.eink, &ui.be.apps.all);
    // (only what has an effect on this panel, specs/026-device-capabilities FR-016)
    let (has, says, gpu) = (|k: &str| e.caps.global(k), e.caps.known(), crate::device::device().gpu);
    if has("mmax") {
        add!(b, Head::new(tr!("Motion"), tr!("Scrolling, video, games")), Segments::new(tr!("Fluidity"), fluid_sub(e.fluid), words(FLUID), e.fluid, |ui, v| ui.be.set_fluid(v)));
    }
    if has("dither") {
        add!(b, Head::new(tr!("Dithering"), tr!("For images and video")), Dither::new(tr!("Pattern"), dither_sub(&e.dither), own(DITHER), e.dither.clone(), |ui, v| ui.be.set_dither(&v)));
    }
    let on = e.reuse;
    if has("dizzy_reuse") && (e.dither == "dizzy" || apps.iter().any(|a| a.dither.as_deref() == Some("dizzy"))) {
        add!(b, Toggle::new(tr!("Dots follow scrolling"), tr!("Dizzy: moved content keeps its dots instead of new ones (experimental)"), on, move |ui| ui.be.set_reuse(!on)));
    }
    let (osk, soft, payback, hammer) = (e.debounce_osk, e.soft, e.payback, e.hammer);
    let mut summary = tr!("After {time} idle", time = ms(e.idle));
    if has("payback") {
        summary = format!("{summary} · {}", if payback { tr!("Anti-ghosting on") } else { tr!("Anti-ghosting off") });
    }
    add!(b, Head { summary, ..Head::new(trc!("panel", "Refresh"), "") });
    if has("idle_ms") {
        add!(b, Stepper::new(tr!("Idle before full refresh"), tr!("Clears ghosting after typing stops"), steps(&[150, 250, 400, 600, 800, 1000, 1500, 2000]), e.idle, |ui, v| ui.be.set_idle(v)));
    }
    if has("debounce_ms") {
        add!(b, Stepper::new(tr!("Wait for animations to settle"), tr!("Paints a short transition once, not its first frame"), steps(&[0, 40, 70, 100, 150]), e.debounce, |ui, v| ui.be.set_debounce(v)));
    }
    if has("debounce_osk") && e.debounce != 0 {
        add!(b, Toggle::new(tr!("Also with the keyboard up"), tr!("Letters you type appear a little later"), osk, move |ui| ui.be.set_debounce_osk(!osk)));
    }
    let (pointer, boost, panel) = (e.pointer, e.boost, e.gpu_panel);
    if has("settle") {
        let sub = if says { tr!("Changes settle into four greys without a black flash; switched off, into all sixteen") }
            else { tr!("Changes settle into their greys without a black flash; faint traces can stay a little longer") };
        add!(b, Toggle::new(tr!("Soft refresh"), sub, soft, move |ui| ui.be.set_soft(!soft)));
    }
    if has("payback") {
        add!(b, Toggle::new(tr!("Anti-ghosting"), tr!("Predicts and cancels the ghosting fast paints leave"), payback, move |ui| ui.be.set_payback(!payback)));
    }
    if has("hammer_top") {
        add!(b, Toggle::new(tr!("Rail hammer"), tr!("Black and white get a little extra drive when they land: less ghosting while scrolling"), hammer, move |ui| ui.be.set_hammer(!hammer)));
    }
    if ["grey", "pointer", "boost_run", "ahead"].iter().any(|k| has(k)) {
        add!(b, Head::new(tr!("Advanced"), ""));
    }
    if has("grey") {
        add!(b, Segments::new(tr!("Colours to grey"), if e.grey == "luma" { tr!("The old formula: strong colours turn dark") } else { tr!("Colours keep their lightness: green stays light, blue dark") },
            words(GREY), e.grey, |ui, v| ui.be.set_grey(v)));
    }
    if has("pointer") {
        add!(b, Toggle::new(tr!("Mouse pointer"), tr!("Shows the pointer of a mouse or touchpad on the panel (the pen and touch hide it)"), pointer, move |ui| ui.be.set_pointer(!pointer)));
    }
    if has("boost_run") {
        // (the frame rates are one panel's)
        let sub = if says { tr!("The CPU stays at its top clock while a scroll glides on: a little smoother, more power") }
            else { tr!("The CPU stays at its top clock while a scroll glides on: a little smoother (24 instead of 22 fps), more power") };
        add!(b, Toggle::new(tr!("Full CPU speed while scrolling"), sub, boost, move |ui| ui.be.set_boost(!boost)));
    }
    if has("ahead") {
        add!(b, Segments::new(tr!("Next frame"), match e.ahead.as_str() {
            "run" => tr!("Sway draws the next frame as soon as one arrives"),
            "off" if gpu => tr!("Sway draws after the panel took its frame. Less GPU contention"),
            "off" => tr!("Sway draws after the panel took its frame"),
            _ => tr!("Sway draws so its frame lands just before the panel needs it"),
        }, words(AHEAD), known(AHEAD, &e.ahead), |ui, v| ui.be.set_ahead(v)));
    }
    if has("gpu") || gpu {
        add!(b, Head::new(tr!("Rendering"), ""));
    }
    if has("gpu") {
        add!(b, Toggle::new(tr!("Panel on the GPU"), tr!("Graphics chip draws the panel; less CPU"), panel, move |ui| ui.be.set_gpu_panel(!panel)));
    }
    if gpu {
        let (armed, fell) = (e.armed(), !e.fallback.is_empty() && e.gpu_desk);
        let sub = if armed {
            let open: Vec<String> = e.closes.iter().map(|a| ui.be.apps.name(a)).collect();
            if open.is_empty() { tr!("Tap again to restart. No apps open").into() } else { tr!("Tap again to restart. Closes {apps}", apps = open.join(", ")) }
        } else if fell {
            tr!("On the CPU since a GPU crash at {time}. Back on the GPU after a reboot", time = e.fallback)
        } else {
            tr!("Apps use the graphics chip. Restarts the desktop").into()
        };
        let n = apps.iter().filter(|a| a.render != "gpu").count();
        add!(b, Toggle { armed, sub_ink: !armed && fell, ..Toggle::new(tr!("Desktop on the GPU"), sub, e.gpu_desk, |ui| ui.be.tap_gpu_desk()) },
            Item::new(tr!("Apps' drawing"), if n > 0 { trn!(n, "{n} app not on the plain GPU", "{n} apps not on the plain GPU") } else { tr!("All on the GPU").into() }).goes("render-apps"));
    }
    tr!("E-ink").into()
}

fn render(label: &str, a: &App) -> Segments {
    let id = a.id.clone();
    Segments::new(label, render_sub(&a.render), words(RENDER), known(RENDER, &a.render), move |ui, v| ui.be.set_app_render(&id, v))
}

pub fn drawing(ui: &Ui, b: &mut Blocks) -> String {
    add!(b, Note(tr(RENDER_NOTE).into()));
    for a in ui.be.apps.all.iter().filter(|a| a.desk) {
        add!(b, render(&a.name, a));
    }
    tr!("Drawing").into()
}

/// how: its line's end in App sources
struct Source { label: &'static str, icon: &'static str, means: &'static str, updates: &'static str, how: &'static str, removable: bool }

const SOURCES: [From; 5] = [From::Core, From::System, From::Package, From::Flatpak, From::Android];

/// the sources this device has
fn sources() -> Vec<Source> {
    let d = crate::device::device();
    SOURCES.into_iter().filter(|f| match f { From::Flatpak => d.flatpak, From::Android => d.android, _ => true }).map(source).collect()
}

fn source(f: From) -> Source {
    let s = |label, icon, means, updates, how| Source { label, icon, means, updates, how, removable: f != From::Core };
    match f {
        From::Core => s(m!("Core"), "lock", m!("Runs the tablet"), m!("With the system"), m!("can’t be removed")),
        From::System => s(m!("System"), "inventory_2", m!("Comes with GlassineOS"), m!("With the system"), m!("updates with the system")),
        From::Package => s(m!("Package"), "package_2", m!("Added by you from Packages or a pack"), m!("Packages › Updates"), m!("updates packages › updates")),
        From::Flatpak => s("Flatpak", "storefront", m!("From Software (Flathub)"), m!("In Software"), m!("updates in software")),
        From::Android => s("Android", "android", m!("Inside Android apps (Waydroid)"), m!("In Android"), m!("updates in android")),
    }
}

pub fn origins(b: &mut Blocks) -> String {
    for s in sources() {
        add!(b, Item::new(tr(s.label), format!("{} · {}", tr(s.means), tr(s.how))).icon(s.icon));
    }
    tr!("App sources").into()
}

pub fn apps(ui: &mut Ui, b: &mut Blocks) -> String {
    let a = &ui.be.apps;
    let sub = match a.updates.as_str() {
        "notify" if a.pending > 0 => trn!(a.pending, "{n} app has an update. Update them in your app store", "{n} apps have an update. Update them in your app store"),
        "notify" => tr!("Nothing installs by itself; the apps with an update are listed here").into(),
        "off" => tr!("Flatpak apps stay as they are until you update them").into(),
        _ => tr!("Flatpak apps for everyone update on their own, about once a day while online").to_string(),
    };
    add!(b, Item { sum: Some(tr!("Packages").into()), ..Item::new(tr!("Packages"), tr!("Alpine packages, also software without a store page")).icon("deployed_code").goes("packages") });
    if crate::device::device().flatpak {
        add!(b, Segments::new(tr!("Flatpak updates"), sub, words(UPDATES), known(UPDATES, &a.updates), |ui, v| ui.be.set_updates(v)));
    }
    add!(b, Item::new(tr!("Where apps come from"), sources().iter().map(|s| tr(s.label)).collect::<Vec<_>>().join(" · ")).icon("help").goes("origins"));
    let shown: Vec<App> = a.all.iter().filter(|a| !a.removed).cloned().collect();
    let n = shown.len();
    let (custom, rest): (Vec<App>, Vec<App>) = shown.into_iter().partition(|a| a.changes() > 0);
    for (l, head, aside) in [(custom, tr!("Customised"), String::new()), (rest, tr!("All apps"), trn!(n, "{n} installed", "{n} installed"))] {
        if !l.is_empty() {
            add!(b, Head { list: true, ..Head::new(head, aside) });
        }
        for a in l {
            let org = ui.be.origin(&a);
            let s = source(org.from);
            let mut sub = match a.changes() { 0 => tr!("Follows the defaults").into(), n => trn!(n, "{n} setting changed", "{n} settings changed") };
            if ui.be.packages.newer.iter().any(|n| n.0 == org.id) {
                sub = format!("{} · {sub}", tr!("Newer than the system"));
            }
            if ui.view.cw < 380.0 {
                sub = format!("{} · {sub}", tr(s.label));
            }
            let id = a.id.clone();
            add!(b, Item { frame: true, badge: Some((tr(s.label), s.icon)), ..Item::new(a.name, sub).icon(a.icon).opens(move |ui| { ui.app = id.clone(); ui.go("app") }) });
        }
    }
    if ui.be.apps.all.is_empty() {
        add!(b, Note(tr!("No apps found.").into()));
    }
    tr!("Apps").into()
}

fn follows(on: bool, value: &str) -> String { if on { tr!("Default is {value}", value = value) } else { tr!("Follows the default: {value}", value = value) } }

/// An "Own ..." switch: on shows the control, still at the default; off puts the default back.
fn own_switch(ui: &Ui, a: &App, label: &str, default: &str, key: &'static str, differs: bool, off: fn(&mut Ui, &str)) -> (bool, Toggle) {
    let k = (a.id.clone(), key);
    let on = differs || ui.own.contains(&k);
    (on, Toggle::new(label, follows(on, default), on, move |ui| {
        if on {
            ui.own.remove(&k);
            off(ui, &k.0);
        } else {
            ui.own.insert(k.clone());
        }
    }))
}

/// an app's own choices for the panel daemon: those that have an effect on this panel
fn app_eink(ui: &Ui, b: &mut Blocks, a: &App) {
    let id = || a.id.clone();
    let caps = &ui.be.eink.caps;
    let (fluidity, dithering, moving, pages) = (caps.app("paint"), caps.app("dither"), caps.app("motion"), caps.app("pages"));
    if !(fluidity || dithering || moving || pages) {
        return;
    }
    let (gd, gf) = (ui.be.eink.dither.clone(), ui.be.eink.fluid);
    let (default, dither, gname) = (name(FLUID, gf), a.dither.as_deref(), name(DITHER, &gd));
    let own_fluid = a.fluid.map_or(tr!("Own fluidity off").into(), |f| tr!("Own fluidity on · {value}", value = tr(name(FLUID, f))));
    let own_dither = dither.map_or(tr!("Own dithering off").into(), |d| tr!("Own dithering on · {value}", value = tr(name(DITHER, d))));
    // (the pages between two flashes: the panel program's own count is 6)
    let flash = a.flash.unwrap_or(6);
    let count = |n: u32| trn!(n as usize, "Every {n} page", "Every {n} pages");
    let counted = a.content == "pages" && caps.page_count();
    let mut row = Vec::new();
    if fluidity {
        row.push(own_fluid);
    } else if moving || pages {
        row.push(tr(name(CONTENT, a.content)).to_string());
        if counted {
            row.push(format!("{}: {}", tr!("Full flash"), count(flash)));
        }
    }
    if dithering {
        row.push(own_dither);
    }
    add!(b, Head { as_row: row.join(" · "), ..Head::new(tr!("E-ink"), "") });
    if fluidity {
        // on starts as a copy of the default
        let (i, on) = (id(), a.fluid.is_some());
        add!(b, Toggle::new(tr!("Own fluidity"), follows(on, tr(default)), on, move |ui| ui.be.set_app_fluid(&i, (!on).then_some(gf))));
        if let Some(f) = a.fluid {
            let i = id();
            add!(b, Segments::new(tr!("Fluidity"), fluid_sub(f), words(FLUID), f, move |ui, v| ui.be.set_app_fluid(&i, Some(v))));
        }
    }
    if dithering {
        // (where the default is off, a copy of it would change nothing)
        let (i, on) = (id(), dither.is_some());
        add!(b, Toggle::new(tr!("Own dithering"), follows(on, tr(gname)), on, move |ui| {
            let d = if gd == "off" { "blue" } else { gd.as_str() };
            ui.be.set_app_dither(&i, (!on).then_some(d));
        }));
        if let Some(d) = dither {
            let i = id();
            add!(b, Dither::new(tr!("Pattern"), dither_sub(d), own(DITHER), d.into(), move |ui, v| ui.be.set_app_dither(&i, Some(&v))));
        }
    }
    if !(moving || pages) {
        return;
    }
    let i = id();
    let opts: Vec<(&str, &str)> = CONTENT.iter().copied().filter(|o| (o.0 != "pages" || pages) && (o.0 != "moving" || moving)).collect();
    add!(b, Segments::new(tr!("Content"), match a.content {
        "pages" if fluidity => tr!("For readers. A new page is not motion: one full-quality refresh, a full flash every 6th page. Only real scrolling uses Fluidity"),
        "pages" => tr!("For readers. A new page shows in black and white at once; its greys follow once you stop turning"),
        "moving" => tr!("For games and video. Every change is motion, even slow ones with no finger down. Sharpens once the app pauses"),
        _ if fluidity => tr!("What counts as motion: scrolling, dragging and fast changes. Everything else gets one full-quality refresh"),
        _ => tr!("Scrolling, dragging and fast changes count as motion and show in black and white at once. The rest settles into greys"),
    }, words(&opts), a.content, move |ui, v| ui.be.set_app_content(&i, v)));
    if counted {
        let (i, mut of) = (id(), vec![6, 10, 20, 30, 50]);
        if !of.contains(&flash) {
            of.push(flash);
            of.sort();
        }
        add!(b, Stepper::new(tr!("Full flash"), tr!("Clears what page turns leave behind"), of.into_iter().map(|n| (n, count(n))).collect(), flash,
            move |ui, v| ui.be.set_app_flash(&i, v)));
    }
    if fluidity {
        add!(b, Note({
            let mut note = tr!("Fluidity says how motion is drawn. Content says what counts as motion.").to_string();
            if a.fluid.unwrap_or(gf) == "calm" && a.content == "moving" {
                note = note + " " + tr!("With Calm, motion is drawn in full quality anyway, so Moving changes little.");
            }
            note
        }));
    }
}

pub fn app(ui: &mut Ui, b: &mut Blocks) -> String {
    let Some(a) = ui.be.apps.get(&ui.app).cloned() else {
        add!(b, Note(tr!("This app has been removed.").into()));
        return tr!("Apps").into();
    };
    let org = ui.be.origin(&a);
    let id = || a.id.clone();
    packages::status(ui, b);
    let d = crate::device::device();
    if d.panel {
        app_eink(ui, b, &a);
    }
    if a.desk {
        let (on, sw) = own_switch(ui, &a, tr!("Own rendering"), tr!("GPU"), "render", a.render != "gpu", |ui, id| ui.be.set_app_render(id, "gpu"));
        if d.gpu {
            add!(b, Head::new(tr!("Rendering"), ""), sw);
            if on {
                add!(b, render(tr!("Draws with"), &a));
            }
            add!(b, Note(tr(RENDER_NOTE).into()));
        }
        let (i, m) = (id(), a.immersive);
        add!(b, Head::new(tr!("Window"), ""),
            Segments::new(tr!("Opens"), if m { tr!("Its windows open over the whole screen, the top bar too; its dialogs stay as they are") } else { tr!("Its windows open in a tile of the screen, under the top bar") },
                vec![(false, tr!("Tiled").into()), (true, tr!("Immersive").into())], m, move |ui, v| ui.be.set_app_mode(&i, v)));
    }
    if !a.proc.is_empty() {
        let (on, sw) = own_switch(ui, &a, tr!("Own freezing"), tr!("Auto"), "freeze", a.freeze != "auto", |ui, id| ui.be.set_app_freeze(id, "auto"));
        add!(b, Head::new(tr!("Background"), ""), sw);
        if on {
            let i = id();
            add!(b, Segments::new(tr!("Freeze in background"), match a.freeze.as_str() {
                "off" => tr!("Keeps running on other screens"),
                "always" => tr!("Frozen as soon as its screen is hidden. Thawed when you return"),
                _ => tr!("Frozen when idle on another screen, but not while it plays audio"),
            }, words(FREEZE), known(FREEZE, &a.freeze), move |ui, v| ui.be.set_app_freeze(&i, v)));
        }
    }
    if a.desk {
        let (s, i, fav) = (source(org.from), id(), a.fav);
        add!(b, Head::new(tr!("Home"), ""), Toggle::new(tr!("Favourite"), tr!("Listed under Favourite apps on Home"), fav, move |ui| ui.be.set_fav(&i, !fav)));
        let i = id();
        add!(b, Item::new(tr!("Reset to defaults"), tr!("Clear every setting for this app")).button_if(tr!("Reset"), (a.changes() > 0 || fav).then(|| act(move |ui| {
            ui.be.reset_app(&i);
            if fav {
                ui.be.set_fav(&i, false);
            }
            ui.own.retain(|k| k.0 != i);
        }))));
        let removed = if a.removed { format!(" · {}", tr!("removed")) } else { String::new() };
        add!(b, Head { summary: format!("{} · {}{removed}", tr(s.label), org.id), ..Head::new(tr!("Source"), "") },
            Kv::new(tr!("Comes from"), format!("{} · {}", tr(s.label), tr(s.means))), Kv::new(if matches!(org.from, From::Flatpak | From::Android) { tr!("App id") } else { tr!("Package") }, org.id));
        if let Some(p) = org.pack {
            add!(b, Kv::new(tr!("Pack"), p));
        }
        add!(b, Kv::new(tr!("Updates"), tr(s.updates)));
        let label = tr!("Remove {name}", name = a.name);
        if a.removed {
            add!(b, Kv::new(tr!("Status"), tr!("Removed")));
        } else if s.removable {
            add!(b, packages::button(ui, label, tr!("Shows what goes with it before anything changes"), tr!("Remove"), packages::ask(Op::Uninstall, &a.id, Then::Nothing)));
        } else {
            add!(b, Item::new(label, tr!("Runs the tablet; can’t be removed")).button_if(tr!("Remove"), None));
        }
    }
    a.name
}
