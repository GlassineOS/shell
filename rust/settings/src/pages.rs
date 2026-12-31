// SPDX-License-Identifier: GPL-2.0-or-later
//! The pages: each builds its title and rows from the state. A page too long is folded or paged
//! when it is drawn, not here.
use crate::blocks::*;
use crate::clock::{city, region, Clock};
use crate::light::Of;
use crate::ui::{Fld, Pick, Ui};
use crate::wifi::{Login, Net};
use glassine_text::{m, tr, trc, trn};

pub struct Page { pub title: String, pub blocks: Blocks, pub back: Back }

/// the button on the way back
pub enum Back {
    /// to the page this one is under
    Up,
    None,
    To(&'static str, Act),
}

pub fn parent(page: &str) -> Option<&'static str> {
    Some(match page {
        "wifi-net" | "wifi-new" => "wifi",
        "light-range" => "light",
        "bt-dev" | "bt-add" => "bt",
        "time-zone" => "time",
        "time-city" => "time-zone",
        "app" | "origins" | "packages" => "apps",
        "developer" => "about",
        "developer-add" => "developer",
        "screen-size" => "appearance",
        "render-apps" => "eink",
        "kb-langs" | "kb-words" => "keyboard",
        "acc-ask" | "acc-versions" | "acc-refused" | "acc-waiting" => "account",
        "accounts" => return None,
        p if crate::accounts::is(p) => "accounts",
        p if packages::is(p) => "packages",
        _ => return None,
    })
}

/// a page's name on the way back to it
pub fn short(page: &str) -> Option<&'static str> {
    Some(match page {
        "keyboard" => tr!("Keyboard"), "apps" => tr!("Apps"), "gestures" => tr!("Gestures"), "wifi" => tr!("Wi-Fi"), "bt" => "Bluetooth", "light" => tr!("Light"), "eink" => tr!("E-ink"),
        "time" => tr!("Date"), "time-zone" => tr!("Regions"), "appearance" => tr!("Appearance"), "pen" => tr!("Pen"), "accounts" => tr!("Accounts"), "account" => tr!("Account"),
        "about" => tr!("About"), "developer" => tr!("Developer"),
        _ => return None,
    })
}

macro_rules! add { ($b:ident, $($x:expr),+ $(,)?) => {{ $($b.push(Box::new($x));)+ }} }

pub mod accounts;
mod appearance;
mod developer;
mod language;
mod apps;
pub mod packages;
mod system;
mod typing;

/// the values of a stepper or segments, with their names
fn opts<V: Copy>(o: &[(V, &'static str)]) -> Vec<(V, String)> { o.iter().map(|o| (o.0, glassine_text::tr(o.1).into())).collect() }
fn words(o: &[(&'static str, &'static str)]) -> Vec<(&'static str, String)> { opts(o) }
/// the value a program's file names, as one of the choices
fn known(o: &[(&'static str, &str)], v: &str) -> &'static str { o.iter().find(|o| o.0 == v).map_or("", |o| o.0) }

/// a choice's name; the languages of `from`'s Formats keep their own
fn name_of(from: &str, o: &[&'static str; 3]) -> &'static str {
    if from.starts_with("language") && !o[0].is_empty() { o[1] } else { glassine_text::tr(o[1]) }
}

/// A row with the current choice, which opens its options as a page.
#[allow(clippy::too_many_arguments)]
fn choice(ui: &Ui, title: &str, label: &str, sub: &str, opts: &[[&'static str; 3]], cur: &str, key: &'static str, set: impl Fn(&mut Ui, &str) + 'static) -> Item {
    let v = opts.iter().find(|o| o[0] == cur).map_or(cur, |o| name_of(&ui.page, o)).to_string();
    let row = if ui.view.cw < 360.0 {
        Item::new(label, if sub.is_empty() { v.clone() } else { format!("{sub}: {v}") })
    } else {
        Item::new(label, sub).val(v.clone())
    };
    let (title, opts, cur, set) = (title.to_string(), opts.to_vec(), cur.to_string(), std::rc::Rc::new(set));
    Item { sum: Some(v), pick_key: Some(key), ..row.opens(move |ui| {
        ui.pick = Some(Pick { title: title.clone(), opts: opts.clone(), cur: cur.clone(), set: set.clone(), from: ui.page.clone() });
        ui.go("pick");
    }) }
}

/// `c`: to measure with, once there is a window
pub fn build(ui: &mut Ui, c: Option<&Ctx>) -> Page {
    let mut b: Blocks = Vec::new();
    let page = ui.page.split('#').next().unwrap_or("").to_string();
    let title = match page.as_str() {
        "wifi" => wifi(ui, &mut b),
        "wifi-net" => wifi_net(ui, &mut b),
        "wifi-new" => wifi_new(ui, &mut b),
        "admin-auth" => admin(ui, &mut b),
        "sound" => sound(ui, &mut b),
        "bt" => bt(ui, &mut b),
        "bt-dev" => bt_dev(ui, &mut b),
        "bt-add" => bt_add(ui, &mut b),
        "light" => light(ui, &mut b),
        "light-range" => light_range(ui, &mut b),
        "power" => power(ui, &mut b),
        "pick" => pick(ui, &mut b),
        "time" => time(ui, &mut b),
        "time-zone" => regions(ui, &mut b),
        "time-city" => cities(ui, &mut b),
        "language" => language::language(ui, &mut b),
        "appearance" => appearance::appearance(ui, &mut b),
        "pen" => appearance::ink(ui, &mut b),
        "screen-size" => appearance::screen_size(ui, &mut b),
        "eink" => apps::eink(ui, &mut b),
        "render-apps" => apps::drawing(ui, &mut b),
        "origins" => apps::origins(&mut b),
        "apps" => apps::apps(ui, &mut b),
        "app" => apps::app(ui, &mut b),
        "keyboard" => typing::keyboard(ui, &mut b),
        "kb-langs" => typing::languages(ui, &mut b),
        "kb-words" => typing::learned(ui, &mut b),
        "gestures" => system::gestures(ui, &mut b),
        "storage" => system::storage(ui, &mut b),
        "about" => system::about(ui, &mut b),
        "developer" => developer::access(ui, &mut b),
        "developer-add" => developer::add(ui, &mut b),
        p if packages::is(p) => return packages::build(ui, p),
        p => return accounts::build(ui, if crate::accounts::is(p) { p } else { "accounts" }, c),
    };
    Page { title, blocks: b, back: Back::Up }
}

// ---- Wi-Fi ----

const SIG: [&str; 5] = ["", "network_wifi_1_bar", "network_wifi_2_bar", "network_wifi_3_bar", "signal_wifi_4_bar"];
const SIG_TXT: [&str; 5] = ["", m!("Weak"), m!("Fair"), m!("Good"), m!("Excellent")];

fn wifi(ui: &Ui, b: &mut Blocks) -> String {
    let w = &ui.be.wifi;
    let on = w.on;
    add!(b, Toggle::new(tr!("Wi-Fi"), if w.busy { tr!("Switching…") } else if on { tr!("Radio on") } else { tr!("Radio off") }, on, move |ui| ui.be.set_wifi(!on)));
    if !on {
        add!(b, Note(tr!("Turn Wi-Fi on to scan for networks.").into()));
        return tr!("Wi-Fi").into();
    }
    add!(b, Head::new(tr!("Networks"), if w.scan_at.is_empty() { tr!("Scanning…").into() } else { tr!("Scanned at {time}, strongest first", time = w.scan_at) }));
    let mut nets: Vec<&Net> = w.nets.iter().collect();
    nets.sort_by_key(|n| (w.conn.as_ref() != Some(&n.ssid), std::cmp::Reverse(n.sig), n.ssid.to_lowercase()));
    for n in nets {
        let on = w.conn.as_ref() == Some(&n.ssid);
        let sub = if on { tr!("Connected") } else if n.known { tr!("Saved") } else if n.lock { tr!("Secured") } else { trc!("network", "Open") };
        let ssid = n.ssid.clone();
        add!(b, Item { lock: n.lock, bold: on, ..Item::new(&n.ssid, sub).icon(SIG[n.sig]).opens(move |ui| ui.open_net(&ssid)) });
    }
    if w.nets.is_empty() && !w.scan_at.is_empty() {
        add!(b, Note(tr!("No networks found. Tap Refresh to scan again.").into()));
    }
    tr!("Wi-Fi").into()
}

fn wifi_net(ui: &Ui, b: &mut Blocks) -> String {
    if let Some(n) = ui.net_obj() {
        let on = ui.be.wifi.conn.as_ref() == Some(&n.ssid);
        let kv = |label: &str, val: &str| Kv::new(label, if val.is_empty() { "–" } else { val });
        // (an open network's word is the program's, the others are technical names)
        let sec = if n.lock { &n.sec } else { trc!("network", "Open") };
        add!(b, Head::new(tr!("Status"), ""), kv(tr!("Connection"), if on { tr!("Connected") } else { tr!("Saved, not connected") }), kv(tr!("Security"), sec),
            kv(tr!("Signal"), glassine_text::tr(SIG_TXT[n.sig])));
        if on {
            add!(b, kv(tr!("IP address"), &ui.info.ip), kv(tr!("MAC address"), &ui.info.mac));
        }
        let auto = ui.info.auto;
        add!(b, Toggle::new(tr!("Connect automatically"), tr!("When this network is in range"), auto, move |ui| ui.set_net_auto(!auto)));
        if !on {
            let ssid = n.ssid.clone();
            add!(b, Button::new(tr!("Connect"), "wifi", true, move |ui| ui.connect(&ssid, Login::default())));
        }
        add!(b, Button::new(tr!("Forget network"), "delete", false, Ui::sheet_forget_net));
    }
    ui.net.clone()
}

/// the password field's text, the hint of an empty field with the caret
fn secret(ui: &Ui) -> String { if ui.show_pw { ui.pw.clone() } else { "•".repeat(ui.pw.chars().count()) } }
fn hint(text: &str, caret: bool) -> &'static str { if text.is_empty() && caret { tr!("Type here") } else { "" } }
fn show_password(ui: &Ui) -> Toggle { Toggle::new(tr!("Show password"), "", ui.show_pw, |ui| ui.show_pw = !ui.show_pw) }

fn wifi_new(ui: &Ui, b: &mut Blocks) -> String {
    add!(b, Head::new(tr!("Secured network"), if ui.eap { "WPA Enterprise" } else { ui.net_obj().map_or("", |n| &n.sec) }));
    if ui.asked {
        let what = if ui.eap { tr!("The network refused the saved login, or none is saved. Connect stores the new one.") } else {
            tr!("The network refused the saved password, or none is saved. Connect stores the new one.")
        };
        add!(b, Note(what.into()));
    }
    let user = ui.eap && ui.fld == Fld::User;
    if ui.eap {
        add!(b, Field { label: tr!("User name").into(), val: ui.user.clone(), hint: hint(&ui.user, user), caret: user, act: Some(act(|ui| ui.fld = Fld::User)) });
    }
    add!(b, Field { label: tr!("Password").into(), val: secret(ui), hint: hint(&ui.pw, !user), caret: !user, act: ui.eap.then(|| act(|ui| ui.fld = Fld::Pw)) },
        show_password(ui), Button::new(tr!("Connect"), "wifi", true, Ui::login).off_if(!ui.secret_ok()));
    ui.net.clone()
}

fn admin(ui: &Ui, b: &mut Blocks) -> String {
    let (why, err, busy) = ui.auth.as_ref().map_or(("", "", false), |a| (&a.why, a.err, a.busy));
    // the field first: in a small window the keyboard leaves room for little else
    add!(b, Field { label: if why.is_empty() { tr!("Administrator password") } else { why }.into(), val: secret(ui), hint: hint(&ui.pw, true), caret: true, act: None },
        Button::new(if busy { tr!("Checking…") } else { tr!("Continue") }, "key", true, Ui::auth_submit).off_if(busy || ui.pw.is_empty()),
        Note(if err.is_empty() { tr!("Enter an administrator’s password. It stays valid for 5 minutes.") } else { err }.into()), show_password(ui));
    tr!("Password").into()
}

// ---- Bluetooth ----

fn bt(ui: &Ui, b: &mut Blocks) -> String {
    let (bt, on) = (&ui.be.bt, ui.be.bt.on);
    let sub = if on { tr!("Visible as “{name}”", name = if ui.be.demo { "glassine".into() } else { crate::sys::read("/proc/sys/kernel/hostname") }) } else { if bt.busy { tr!("Switching…") } else { tr!("Adapter off") }.into() };
    add!(b, Toggle::new("Bluetooth", &sub, on, move |ui| ui.be.set_bt(!on)));
    if on {
        add!(b, Head::new(tr!("Paired devices"), ""));
        for d in &bt.devs {
            let (id, id2, on) = (d.id.clone(), d.id.clone(), d.conn);
            add!(b, Item { bold: on, primary: !on, chev: true, ..Item::new(&d.name, if on { tr!("Connected") } else { tr!("Not connected") }).icon(d.icon)
                .button(if on { tr!("Disconnect") } else { tr!("Connect") }, move |ui| ui.be.dev_connect(&id, !on))
                .opens(move |ui| {
                    ui.dev = id2.clone();
                    ui.go("bt-dev");
                }) });
        }
        if bt.devs.is_empty() {
            add!(b, Note(tr!("No paired devices.").into()));
        }
        add!(b, Button::new(tr!("Add device"), "add", false, |ui| ui.go("bt-add")));
    }
    "Bluetooth".into()
}

fn bt_dev(ui: &Ui, b: &mut Blocks) -> String {
    let Some(d) = ui.be.bt.devs.iter().find(|d| d.id == ui.dev) else { return String::new() };
    add!(b, Head::new(tr!("Device"), ""), Kv::new(tr!("Type"), glassine_text::tr(d.kind)), Kv::new(tr!("Address"), &d.addr),
        Kv::new(tr!("Status"), if d.conn { tr!("Connected") } else { tr!("Not connected") }));
    if let (true, Some(p)) = (d.conn, d.battery) {
        add!(b, Kv::new(tr!("Battery"), format!("{p} %")));
    }
    let (id, on) = (d.id.clone(), d.trusted);
    add!(b, Toggle::new(tr!("Connect automatically"), tr!("When the device is turned on"), on, move |ui| ui.be.set_trusted(&id, !on)),
        Button::new(tr!("Forget device"), "delete", false, Ui::sheet_forget_dev));
    d.name.clone()
}

fn bt_add(ui: &Ui, b: &mut Blocks) -> String {
    let bt = &ui.be.bt;
    add!(b, Head::new(tr!("Nearby"), if bt.busy { tr!("Scanning…").into() } else if bt.scan_at.is_empty() { String::new() } else { tr!("Scanned at {time}", time = bt.scan_at) }));
    for d in &bt.near {
        let (id, id2) = (d.id.clone(), d.id.clone());
        let row = Item::new(&d.name, glassine_text::tr(d.kind)).icon(d.icon).button(tr!("Pair"), move |ui| ui.pair(&id));
        add!(b, Item { tap: Some(act(move |ui| ui.pair(&id2))), ..row });
    }
    if !bt.near.is_empty() {
        add!(b, Note(tr!("Put the device in pairing mode, then tap Refresh if it is missing.").into()));
    } else if !bt.busy {
        add!(b, Note(tr!("No devices found. Put the device in pairing mode, then tap Refresh.").into()));
    }
    tr!("Add device").into()
}

// ---- sound ----

fn sound(ui: &Ui, b: &mut Blocks) -> String {
    let s = &ui.be.sound;
    if !s.ok {
        add!(b, Note(tr!("No sound output (PipeWire is not running).").into()));
    }
    let mute = s.mute;
    add!(b, Slider::percent(tr!("Volume"), s.vol, |ui, v| ui.be.set_vol(v)), Toggle::new(tr!("Mute"), tr!("Silences all output"), mute, move |ui| ui.be.set_mute(!mute)),
        Head::new(tr!("Output"), ""));
    for o in s.outs.iter().take(4) {
        let id = o.id.clone();
        add!(b, Radio { off: !o.ok, ..Radio::new(&o.name, ui.output_kind(o), o.id == s.out, move |ui| ui.be.set_out(&id)) });
    }
    if s.outs.is_empty() {
        add!(b, Note(tr!("No outputs found.").into()));
    }
    add!(b, Head::new(tr!("Input"), ""), Slider::percent(tr!("Microphone"), s.mic, |ui, v| ui.be.set_mic(v)));
    tr!("Sound").into()
}

// ---- light ----

/// hours (may be below 0 or over 24) as HH:MM
fn hm(x: f64) -> String {
    let m = ((x * 60.0).round_ties_even() as i64).rem_euclid(24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}

fn signed(v: i32) -> String { if v == 0 { "±0".into() } else if v > 0 { format!("+{v}") } else { format!("−{}", -v) } }

fn light(ui: &Ui, b: &mut Blocks) -> String {
    let l = &ui.be.light;
    if !crate::device::device().lamp.warm() {
        add!(b, Head::new(tr!("Front light"), ""), Slider::percent(tr!("Brightness"), l.b.now, |ui, v| ui.be.set_light(Of::Light, v)));
        return tr!("Light").into();
    }
    let (on, narrow) = (l.managed, ui.view.narrow);
    add!(b, Toggle::new(if narrow { tr!("Managed light") } else { tr!("Managed brightness & warmth") },
        if narrow { "" } else if on { tr!("Follows the time of day") } else { tr!("Set by hand") }, on, move |ui| ui.be.set_managed(!on)));
    if !on {
        add!(b, Head::new(tr!("Front light"), ""), Slider::percent(tr!("Brightness"), l.b.now, |ui, v| ui.be.set_light(Of::Light, v)),
            Slider::percent(tr!("Warmth"), l.w.now, |ui, v| ui.be.set_light(Of::Warm, v)));
        return tr!("Light").into();
    }
    let x = l.hour();
    let phase = match l.day(x) {
        0.0 if x > 12.0 => tr!("Night since {time}", time = hm(l.sun.1 + 0.75)),
        0.0 => tr!("Night until {time}", time = hm(l.sun.0 - 0.75)),
        1.0 => tr!("Day").into(),
        _ if x < 12.0 => tr!("Morning, brightening").into(),
        _ => tr!("Evening, dimming").into(),
    };
    let (br, wr) = (format!("{}–{} %", l.b.min, l.b.max), format!("{}–{} %", l.w.min, l.w.max));
    let plan: Vec<(i32, i32)> = (0..24).map(|i| l.planned(i as f64 + 0.5)).collect();
    // the curve draws its own title
    add!(b, Head { inline: true, ..Head::new(tr!("Today"), &phase) }, Curve {
        title: tr!("Today").into(), aside: phase, now: x,
        rows: vec![(tr!("Brightness"), br.clone(), plan.iter().map(|p| p.0 as f64).collect()), (tr!("Warmth"), wr.clone(), plan.iter().map(|p| p.1 as f64).collect())],
    }, Head::new(tr!("Now"), tr!("Shifts the schedule up or down")));
    let (plan, cur) = (l.planned(x), l.current());
    for (label, of, plan, cur, off) in [(tr!("Brightness"), Of::Light, plan.0, cur.0, l.b.off), (tr!("Warmth"), Of::Warm, plan.1, cur.1, l.w.off)] {
        let sub = tr!("Schedule {percent} %", percent = plan) + &if off != 0 { format!(" · {}", signed(off)) } else { String::new() };
        add!(b, Offset::new(label, sub, format!("{cur} %"), off, move |ui, v| ui.be.set_shift(of, v)));
    }
    let place = if l.located { tr!("Follows the sun in {city}", city = city(&ui.be.clock.zone.1)) } else { tr!("No location for this time zone").into() };
    add!(b, Head::new(tr!("Schedule"), place), Item::new(tr!("Range & schedule"), tr!("Brightness {brightness} · warmth {warmth}", brightness = br, warmth = wr)).goes("light-range"));
    tr!("Light").into()
}

/// the tens between two values
fn between(lo: i32, hi: i32) -> Vec<(i32, String)> { (0..=100).step_by(10).filter(|v| lo < *v && *v < hi).map(|v| (v, format!("{v} %"))).collect() }

fn light_range(ui: &Ui, b: &mut Blocks) -> String {
    let l = &ui.be.light;
    add!(b, Head::new(tr!("Brightness"), ""),
        Stepper::new(tr!("At night"), tr!("Lowest, after dark"), between(-1, l.b.max), l.b.min, |ui, v| ui.be.set_limit(Of::Light, false, v)),
        Stepper::new(tr!("By day"), tr!("Highest, at midday"), between(l.b.min, 101), l.b.max, |ui, v| ui.be.set_limit(Of::Light, true, v)),
        Head::new(tr!("Warmth"), ""),
        Stepper::new(tr!("By day"), tr!("Coolest, at midday"), between(-1, l.w.max), l.w.min, |ui, v| ui.be.set_limit(Of::Warm, false, v)),
        Stepper::new(tr!("At night"), tr!("Warmest, after dark"), between(l.w.min, 101), l.w.max, |ui, v| ui.be.set_limit(Of::Warm, true, v)));
    let (r, c) = &ui.be.clock.zone;
    let (zone, rise, set) = (format!("{} / {}", region(r), city(c)), hm(l.sun.0), hm(l.sun.1));
    add!(b, Note(if l.located {
        tr!("Day runs from sunrise ({rise}) to sunset ({set}) in {zone}, with a 90-minute fade at each end.", rise = rise, set = set, zone = zone)
    } else {
        tr!("The time zone {zone} has no location, so day runs from {rise} to {set}, with a 90-minute fade at each end.", zone = zone, rise = rise, set = set)
    }));
    tr!("Range & schedule").into()
}

// ---- power ----

const MODES: &[(&str, &str)] = &[("saver", m!("Power saver")), ("balanced", m!("Balanced")), ("performance", m!("Performance"))];
const KEYS: &[[&str; 3]] = &[["suspend", m!("Sleep"), m!("The page stays on screen, a press wakes it")], ["ignore", m!("Nothing"), m!("The key is ignored")]];

/// how long before it hibernates; a value set by hand is one more step at its place
fn hibernate_steps(cur: i32) -> Vec<(i32, String)> {
    let name = |n: i32| match n {
        0 => trc!("time", "Never").into(),
        10080 => tr!("1 week").into(),
        n if n % 1440 == 0 => trn!(n / 1440, "{n} day", "{n} days"),
        n if n % 60 == 0 => tr!("{n} h", n = n / 60),
        n => tr!("{n} min", n = n),
    };
    let mut steps = vec![60, 360, 1440, 4320, 10080];
    if cur > 0 && !steps.contains(&cur) {
        steps.push(cur);
        steps.sort();
    }
    steps.push(0);
    steps.into_iter().map(|n| (n, name(n))).collect()
}

fn power(ui: &Ui, b: &mut Blocks) -> String {
    let p = &ui.be.power;
    match p.battery.as_ref().filter(|b| b.pct >= 0) {
        Some(bt) => {
            let health = if bt.health.is_empty() { String::new() } else { tr!("Health {percent}", percent = bt.health) };
            add!(b, Head::new(tr!("Battery"), tr!("Read at {time}", time = bt.at)), Meter { label: format!("{} %", bt.pct), sub: bt.status.clone(), val: health, pct: bt.pct as f64 });
        }
        None => add!(b, Head::new(tr!("Battery"), ""), Note(tr!("No battery found.").into())),
    }
    add!(b, Head::new(tr!("Power mode"), ""));
    if p.has_mode {
        let sub = match p.mode.as_str() {
            "saver" if p.mode_cpu => tr!("The processor is held back. Coolest, least drain, games may stutter"),
            "balanced" if p.mode_cpu => tr!("Fast when needed. A small processor is held back to stay cooler"),
            "performance" if p.mode_cpu => tr!("As fast as the maker allows. Hottest, drains quickest"),
            "saver" => tr!("Slower memory, no touch boost. Least drain, heavy apps may stutter"),
            "balanced" => tr!("Memory follows the processor: fast when used, slow while reading"),
            "performance" => tr!("Memory always at full speed. Fastest, drains quickest"),
            _ => "",
        };
        add!(b, Segments::new(tr!("Profile"), sub, words(MODES), known(MODES, &p.mode), |ui, v| ui.be.set_power_mode(v)));
    } else {
        add!(b, Note(tr!("This device has no power modes to choose from.").into()));
    }
    let cover = p.cover;
    add!(b, Head::new(tr!("Buttons & cover"), ""), choice(ui, tr!("Power key"), tr!("Power key"), tr!("A short press"), KEYS, &p.key, "pkey", |ui, v| ui.be.set_power_key(v)),
        Toggle::new(tr!("Sleep when the cover closes"), "", cover, move |ui| ui.be.set_cover(!cover)),
        Head::new(tr!("Timers"), ""),
        Stepper::new(tr!("Sleep after"), tr!("Without a touch or key press"),
            opts(&[(0, trc!("time", "Never")), (1, m!("1 min")), (2, m!("2 min")), (5, m!("5 min")), (10, m!("10 min")), (15, m!("15 min")), (30, m!("30 min")), (60, m!("1 h"))]), p.sleep, |ui, v| ui.be.set_sleep(v)),
        Stepper::new(tr!("Wi-Fi off after"), tr!("While asleep"),
            opts(&[(0, m!("At once")), (5, m!("5 min")), (15, m!("15 min")), (30, m!("30 min")), (60, m!("1 h")), (-1, trc!("time", "Never"))]), p.wifi_off, |ui, v| ui.be.set_wifi_off(v)));
    if p.hibernates {
        add!(b, Stepper::new(tr!("Hibernate after"), tr!("While asleep on battery"), hibernate_steps(p.hibernate), p.hibernate, |ui, v| ui.be.set_hibernate(v)),
            Note(tr!("When the device has slept on battery this long, it saves your session and turns off. The power key resumes it.").into()));
    }
    tr!("Power & sleep").into()
}

// ---- a row's choices ----

fn pick(ui: &Ui, b: &mut Blocks) -> String {
    let Some(p) = &ui.pick else { return String::new() };
    for o @ &[v, _, sub] in &p.opts {
        let (label, sub) = (name_of(&p.from, o), glassine_text::tr(sub));
        if v == "#" {
            add!(b, Head::new(label, sub));
        } else {
            add!(b, Radio::new(label, sub, v == p.cur, move |ui| ui.picked(v)));
        }
    }
    p.title.clone()
}

// ---- date & time ----

fn time(ui: &Ui, b: &mut Blocks) -> String {
    let t = &ui.be.clock;
    let (h24, ntp, region) = (t.h24, t.ntp, t.zone.0.clone());
    let synced = if !ntp { tr!("Set by hand").into() } else if t.synced.is_empty() { tr!("When online").into() } else { tr!("Last synced {time}", time = t.synced) };
    add!(b, Head::new(tr!("Clock"), ""),
        Item::new(tr!("Time zone"), format!("{} / {}", crate::clock::region(&region), city(&t.zone.1))).opens(move |ui| { ui.region = region.clone(); ui.go("time-zone") }),
        Toggle::new(tr!("24-hour clock"), Clock::now(h24), h24, move |ui| ui.be.set_h24(!h24)),
        Toggle::new(tr!("Network time"), synced, ntp, move |ui| ui.be.set_ntp(!ntp)));
    tr!("Date & time").into()
}

fn regions(ui: &mut Ui, b: &mut Blocks) -> String {
    add!(b, Head::new(tr!("Region"), ""));
    let (now, c) = ui.be.clock.zone.clone();
    for (r, cities) in ui.be.clock.zones() {
        let (on, to) = (*r == now, r.clone());
        let sub = if on { tr!("Current: {city}", city = city(&c)) } else { trn!(cities.len(), "{n} city", "{n} cities") };
        add!(b, Item { bold: on, ..Item::new(region(r), sub).opens(move |ui| { ui.region = to.clone(); ui.go("time-city") }) });
    }
    tr!("Time zone").into()
}

fn cities(ui: &mut Ui, b: &mut Blocks) -> String {
    add!(b, Head::new(tr!("City"), ""));
    let (region, now) = (ui.region.clone(), ui.be.clock.zone.clone());
    for c in ui.be.clock.zones().get(&region).into_iter().flatten() {
        let (r, to) = (region.clone(), c.clone());
        let sub = c.split_once('/').map_or(String::new(), |c| c.0.replace('_', " "));
        add!(b, Radio::new(city(c), sub, now.0 == region && now.1 == *c, move |ui| { ui.be.set_zone(&r, &to); ui.go("time") }));
    }
    crate::clock::region(&region).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_steps() {
        assert_eq!((hm(-0.5), hm(24.25), hm(6.55)), ("23:30".into(), "00:15".into(), "06:33".into()));
        assert_eq!((signed(-15), signed(0)), ("−15".into(), "±0".into()));
        assert_eq!(hibernate_steps(90).iter().map(|s| s.1.as_str()).collect::<Vec<_>>(), ["1 h", "90 min", "6 h", "1 day", "3 days", "1 week", "Never"]);
        assert_eq!(between(20, 50), [(30, "30 %".into()), (40, "40 %".into())]);
    }

    #[test]
    fn a_hibernation_step_set_by_hand() {
        let l = hibernate_steps(4320);
        assert_eq!(l.iter().map(|s| s.1.as_str()).collect::<Vec<_>>(), ["1 h", "6 h", "1 day", "3 days", "1 week", "Never"]);
        for (cur, label, at) in [(10, "10 min", 0), (90, "90 min", 1), (720, "12 h", 2), (2880, "2 days", 3), (20160, "14 days", 5), (20001, "20001 min", 5)] {
            let s = hibernate_steps(cur);
            assert_eq!((s.len(), &s[at], s[6].0), (7, &(cur, label.to_string()), 0));
        }
    }

    fn rows(ui: &mut Ui, page: &str) -> Vec<(&'static str, String)> {
        ui.page = page.into();
        build(ui, None).blocks.iter().map(|b| b.mark()).map(|(k, l)| (k, l.into_owned())).collect()
    }
    fn labels(ui: &mut Ui, page: &str) -> Vec<String> { rows(ui, page).into_iter().map(|r| r.1).collect() }
    fn demo() -> Ui { Ui::new(crate::backend::Backend::new(true), "white") }

    #[test]
    fn hibernate_after_only_where_it_is_set_up() {
        let mut ui = demo();
        ui.be.power.hibernates = true;
        let l = labels(&mut ui, "power");
        let i = l.iter().position(|l| l == "Wi-Fi off after").unwrap();
        assert_eq!(l[i + 1], "Hibernate after");
        assert!(l[i + 2].starts_with("When the device has slept on battery this long"));
        ui.be.power.hibernates = false;
        assert!(!labels(&mut ui, "power").iter().any(|l| l.contains("Hibernate") || l.starts_with("When the device has slept")));
    }

    #[test]
    fn a_pen_has_its_kinds_rows() {
        use crate::pen::Kind;
        let mut ui = demo();
        for (kind, more) in [(Kind::Pen, vec![]), (Kind::Brush, vec![]), (Kind::Charcoal, vec!["Softness", "Density"]), (Kind::Calligraphy, vec!["Nib", "Angle"])] {
            ui.be.pen.kind = kind;
            let l: Vec<String> = rows(&mut ui, "pen").into_iter().filter(|r| ["seg", "step"].contains(&r.0)).map(|r| r.1).collect();
            assert_eq!(l, ["Kind", "Width"].into_iter().chain(more).collect::<Vec<_>>());
        }
    }

    #[test]
    fn the_system_update_section() {
        use crate::system::Update;
        let mut ui = demo();
        let mut show = |change: &dyn Fn(&mut Update), busy: &'static str| {
            ui.be.system = crate::system::System::sample();
            change(ui.be.system.update.as_mut().unwrap());
            ui.be.system.busy = busy;
            let l = labels(&mut ui, "about");
            let end = l.iter().position(|l| l == "Device").unwrap();
            l[..end].to_vec()
        };
        let res = |u: &mut Update, r: &str| u.res = r.split(' ').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect();
        assert_eq!(show(&|_| {}, ""), ["System update", "System", "Installed", "Your system is up to date", "Updates"]);
        assert_eq!(show(&|_| {}, "check")[3], "Looking for an update…");
        assert_eq!(show(&|u| res(u, "result=available"), "")[3..5], ["An update is available", "Download and prepare it"]);
        assert_eq!(show(&|u| res(u, "result=skipped reason=declined"), "")[4], "Download and prepare it");
        assert_eq!(show(&|u| res(u, "result=failed reason=no-room"), "")[4], "Make room");
        let staged = |u: &mut Update| { res(u, "result=staged restore_removed=1"); (u.staged, u.staged_version) = (true, "2026.12.17".into()) };
        assert_eq!(show(&staged, "")[3..7], ["Update ready (2026.12.17)", "Not now", "The update is ready", "An old restore point was removed to make room. Your files and apps were not touched."]);
        ui.be.system.update = None;
        assert_eq!(labels(&mut ui, "about")[0], "Device");
    }

    #[test]
    fn screen_size_only_where_it_is_not_known() {
        let mut ui = demo();
        let has = |ui: &mut Ui| labels(ui, "appearance").iter().any(|l| l == "Screen size");
        assert!(!has(&mut ui));
        let key = ui.be.display.screens[0].key.clone();
        ui.be.display.unsized_ = vec![crate::display::Unsized { key: key.clone(), name: "A display".into(), scale: 1.0, here: true, density: None }];
        assert!(has(&mut ui));
        ui.screen = key;
        ui.page = "screen-size".into();
        ui.type_ppm();
        ui.ppm = Some(String::new());
        "4,2.5x".chars().for_each(|c| ui.typed(&c.to_string()));
        assert_eq!(ui.ppm.as_deref(), Some("4,25"));
        ui.enter();
        assert_eq!((ui.be.display.unsized_[0].density, ui.typing()), (Some(4.25), false));
        ui.type_ppm();
        ui.ppm = Some("150".into());
        ui.enter();
        assert!(ui.ppm_err && ui.be.display.unsized_[0].density == Some(4.25));
        assert!(rows(&mut ui, "screen-size").iter().any(|r| r.0 == "ruler"));
        ui.be.display.unsized_[0].here = false;
        assert!(!rows(&mut ui, "screen-size").iter().any(|r| r.0 == "ruler"), "a ruler is on the display it measures");
    }
}
