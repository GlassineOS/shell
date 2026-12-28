// SPDX-License-Identifier: GPL-2.0-or-later
//! The settings the assistant can read and change (specs/027-settings-tools): the tool provider
//! org.glassine.Settings of /usr/share/glassine/tools. The contract is GlassineOS/assistant
//! docs/tools.md, version 1: one call, a JSON request on stdin and a JSON answer on stdout. A change
//! is made by the code the pages use, so Settings shows it, and it counts only once it is read back.
//! What the person is asked (summary) is in the device's language; the rest is for the model, in English.
use crate::backend::Backend;
use crate::device::{device, Lamp};
use crate::wifi;
use glassine_text::tr;
use serde_json::{json, Map, Value};
use std::time::{Duration, Instant};

/// percent of light_brighter and light_darker
const LIGHT_STEP: i32 = 20;
const TEXT: (i32, i32, i32) = (100, 150, 5);

/// what the model is told when a call can't be done
type Answer<T = Value> = Result<T, String>;

fn bad<T>() -> Answer<T> { Err("Bad arguments.".into()) }

// ---- the guards: the person's own words against the tool the model picked ----

const NEGATIONS: &[&str] = &["not", "don't", "dont", "never", "nicht", "nie", "kein", "keine", "keinen"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way { On, Off, Brighter, Darker, Bigger, Smaller }

/// words that say a direction wherever they stand
const WORDS: &[(Way, &[&str])] = &[
    (Way::On, &["einschalten", "anschalten", "anmachen", "einschalte", "anschalte", "aktiviere", "aktivieren", "enable", "activate"]),
    (Way::Off, &["ausschalten", "abschalten", "ausmachen", "ausschalte", "abschalte", "deaktiviere", "deaktivieren", "disable", "deactivate"]),
    (Way::Brighter, &["brighter", "heller", "hellere"]),
    (Way::Darker, &["darker", "dimmer", "dim", "dunkler", "dunklere", "abdunkeln", "abdunkle"]),
    (Way::Bigger, &["bigger", "larger", "größer", "grösser", "groesser", "größere", "vergrößern", "vergrößere"]),
    (Way::Smaller, &["smaller", "kleiner", "kleinere", "verkleinern", "verkleinere"]),
];
/// particles that are articles and prepositions too: a direction only after one of BEFORE, before
/// one of AFTER, or at the end of a clause
const PARTICLES: &[(Way, &[&str])] = &[(Way::On, &["on", "an", "ein"]), (Way::Off, &["off", "aus", "ab"])];
const BEFORE: &[&str] = &["wlan", "wifi", "licht", "light", "lights", "turn", "switch"];
const AFTER: &[&str] = &["wlan", "wifi", "bitte", "please", "now", "again", "wieder"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum About { Light, Text, Wifi }

const SUBJECTS: &[(About, &str, &[&str])] = &[
    (About::Light, "the screen light", &["licht", "helligkeit", "light", "lights", "brightness", "bildschirmlicht", "bildschirmhelligkeit"]),
    (About::Text, "the text size", &["schrift", "text", "font", "schriftgröße", "schriftgrösse", "textgröße", "textgrösse"]),
    (About::Wifi, "Wi-Fi", &["wlan", "wifi", "internet"]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool { Status, SetLight, Brighter, Darker, LightOff, Bigger, Smaller, WifiOn, WifiOff }

const TOOLS: [(&str, Tool); 9] = [("device_status", Tool::Status), ("set_light", Tool::SetLight), ("light_brighter", Tool::Brighter), ("light_darker", Tool::Darker),
    ("light_off", Tool::LightOff), ("text_bigger", Tool::Bigger), ("text_smaller", Tool::Smaller), ("wifi_on", Tool::WifiOn), ("wifi_off", Tool::WifiOff)];

impl Tool {
    fn about(self) -> Option<About> {
        match self {
            Tool::Status => None,
            Tool::SetLight | Tool::Brighter | Tool::Darker | Tool::LightOff => Some(About::Light),
            Tool::Bigger | Tool::Smaller => Some(About::Text),
            Tool::WifiOn | Tool::WifiOff => Some(About::Wifi),
        }
    }

    /// its direction, the other one, and what that would be
    fn way(self) -> Option<(Way, Way, &'static str)> {
        Some(match self {
            Tool::WifiOn => (Way::On, Way::Off, "Wi-Fi off"),
            Tool::WifiOff => (Way::Off, Way::On, "Wi-Fi on"),
            Tool::LightOff => (Way::Off, Way::On, "the screen light on"),
            Tool::Brighter => (Way::Brighter, Way::Darker, "a darker screen light"),
            Tool::Darker => (Way::Darker, Way::Brighter, "a brighter screen light"),
            Tool::Bigger => (Way::Bigger, Way::Smaller, "smaller text"),
            Tool::Smaller => (Way::Smaller, Way::Bigger, "bigger text"),
            Tool::Status | Tool::SetLight => return None,
        })
    }
}

/// the person's words and clause ends, in lower case
fn words(said: &str) -> Vec<String> {
    let s: Vec<char> = said.to_lowercase().replace('’', "'").replace("wi-fi", "wifi").replace("w-lan", "wlan").chars().collect();
    let mut all = vec![String::new()];
    for (i, &c) in s.iter().enumerate() {
        let inside = c == '\'' && i > 0 && s[i - 1].is_alphabetic() && s.get(i + 1).is_some_and(|n| n.is_alphabetic());
        if c.is_alphabetic() || inside {
            all.last_mut().unwrap().push(c);
        } else if ".,;:!?".contains(c) {
            all.extend([c.to_string(), String::new()]);
        } else {
            all.push(String::new());
        }
    }
    all.retain(|w| !w.is_empty());
    all
}

/// the direction words, one entry each
fn ways(said: &str) -> Vec<Way> {
    let t = words(said);
    let is = |l: &[&str], w: &str| l.contains(&w);
    if t.iter().any(|w| is(NEGATIONS, w)) {
        return vec![];
    }
    let mut found = vec![];
    for (i, w) in t.iter().enumerate() {
        found.extend(WORDS.iter().filter(|(_, l)| is(l, w)).map(|x| x.0));
        let (before, after) = (if i > 0 { t[i - 1].as_str() } else { "" }, t.get(i + 1).map_or(".", String::as_str));
        if is(BEFORE, before) || is(AFTER, after) || ".,;:!?".contains(after) {
            found.extend(PARTICLES.iter().filter(|(_, l)| is(l, w)).map(|x| x.0));
        }
    }
    found
}

/// refused when there is exactly one direction word and it is the other one
fn check_way(tool: Tool, said: &str) -> Answer<()> {
    match tool.way() {
        Some((_, other, what)) if ways(said) == [other] => Err(format!("The person asked for the opposite: {what}.")),
        _ => Ok(()),
    }
}

/// refused when the words name one of the light, the text and the Wi-Fi, and the tool is for another
fn check_about(tool: Tool, said: &str) -> Answer<()> {
    let Some(own) = tool.about() else { return Ok(()) };
    let t = words(said);
    let has = |l: &[&str]| t.iter().any(|w| l.contains(&w.as_str()));
    let named: Vec<_> = SUBJECTS.iter().filter(|s| has(s.2)).collect();
    // ("I can't read the text, brighter please": the tool's own direction is in the words)
    let way = tool.way().map(|w| w.0).filter(|w| !matches!(w, Way::On | Way::Off));
    match named[..] {
        [s] if s.0 != own && !WORDS.iter().any(|(w, l)| Some(*w) == way && has(l)) => {
            let own = SUBJECTS.iter().find(|s| s.0 == own).map_or("", |s| s.1);
            Err(format!("The person asked about {}, not {own}.", s.1))
        }
        _ => Ok(()),
    }
}

/// the one percentage in the words, when it names a level and not a change
fn said_percent(said: &str) -> Option<i32> {
    let s: Vec<char> = said.to_lowercase().chars().collect();
    let text = |r: &[char]| r.iter().collect::<String>();
    // does the rest begin with one of these, as a whole word?
    let begins = |r: &str, l: &[&str]| l.iter().find(|w| r.strip_prefix(**w).is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'))).map(|w| w.len());
    let (mut found, mut i) = (vec![], 0);
    while i < s.len() {
        let n = s[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        if n == 0 {
            i += 1;
            continue;
        }
        let rest = text(&s[i + n..]);
        let rest = rest.trim_start();
        let sign = if rest.starts_with('%') { Some(1) } else { begins(rest, &["percent", "per cent", "prozent"]) };
        if let (1..=3, Some(len), false) = (n, sign, i > 0 && ".,-".contains(s[i - 1])) {
            found.push((text(&s[i..i + n]).parse::<i32>().ok()?, text(&s[..i]), rest[len..].trim_start().to_string()));
        }
        i += n;
    }
    let [(v, before, after)] = &found[..] else { return None };
    let by = before.ends_with(char::is_whitespace) && matches!(before.split_whitespace().last(), Some("um" | "by"));
    let more = begins(after, &["heller", "dunkler", "brighter", "darker", "dimmer", "more", "less", "mehr", "weniger"]).is_some();
    (*v <= 100 && !by && !more).then_some(*v)
}

// ---- the settings ----

fn level(v: i32) -> String { if v == 0 { "off".into() } else { format!("{v} %") } }

/// light_off, or light_darker where the words say off rather than darker
fn turns_off(tool: Tool, said: &str) -> bool {
    let w = ways(said);
    tool == Tool::LightOff || tool == Tool::Darker && !w.is_empty() && w.iter().all(|w| *w == Way::Off)
}

fn light(be: &mut Backend, tool: Tool, run: Option<i32>, asked: i32, said: &str) -> Answer {
    if device().lamp == Lamp::None {
        return Err("This device has no screen light.".into());
    }
    // (one time for the whole call: the schedule moves)
    be.light.hold();
    let l = &be.light;
    let (now, (low, high)) = (l.exact(), l.range());
    if let Some(v) = run {
        if tool == Tool::LightOff && v != l.reachable(0) {
            return bad();
        }
        if l.reachable(v) != v {
            return Err(format!("The screen light can't be set to {} now.", level(v)));
        }
        return if be.set_brightness(v) { Ok(json!({"result": format!("The screen light is now {}.", level(v))})) } else { Err("The screen light couldn't be set.".into()) };
    }
    let off = turns_off(tool, said);
    let v = l.reachable(match tool {
        _ if off => 0,
        Tool::Brighter => (now + LIGHT_STEP).min(100),
        Tool::Darker => (now - LIGHT_STEP).max(0),
        _ => said_percent(said).unwrap_or(asked),
    });
    let end = if v == low { "lowest" } else { "highest" };
    let at_end = l.managed && (v == low || v == high);
    if l.is(v) || tool == Tool::Brighter && v <= now || tool == Tool::Darker && v >= now {
        return Err(if at_end {
            format!("The screen light is at {}, the {end} it goes while it follows the time of day (Settings, Light).", level(now))
        } else {
            format!("The screen light is already {}.", level(now))
        });
    }
    let shown = |v| if v == 0 { tr!("off").to_string() } else { format!("{v} %") };
    let (from, to) = (shown(now), shown(v));
    let summary = if v == 0 && off { tr!("Screen light off").into() } else if !at_end { tr!("Screen light from {from} to {to}", from = from, to = to) }
        else if v == low { tr!("Screen light from {from} to {to} (the lowest while it follows the time of day)", from = from, to = to) }
        else { tr!("Screen light from {from} to {to} (the highest while it follows the time of day)", from = from, to = to) };
    Ok(json!({"summary": summary, "arguments": {"percent": v}}))
}

fn text(be: &Backend, tool: Tool, run: Option<i32>) -> Answer {
    let (now, (low, high, step)) = (be.display.text, TEXT);
    if let Some(v) = run {
        if (v - low) % step != 0 {
            return bad();
        }
        if glassine_ui::text_size_write(None, v).is_err() || glassine_ui::text_size_read(None) != v {
            return Err("The text size couldn't be kept.".into());
        }
        // (it takes longer than a call may, and goes on by itself)
        crate::sys::spawn(&["glassine-theme-apply", &crate::start::theme().unwrap_or("white".into())]);
        return Ok(json!({"result": format!("The text size is now {v} %.")}));
    }
    let bigger = tool == Tool::Bigger;
    let v = (now + if bigger { step } else { -step }).clamp(low, high);
    if v == now {
        return Err(format!("The text is already at its {} size ({v} %).", if bigger { "largest" } else { "smallest" }));
    }
    Ok(json!({"summary": tr!("Text size from {from} % to {to} %", from = now, to = v), "arguments": {"percent": v}}))
}

fn wifi(on: bool, run: bool) -> Answer {
    let word = if on { "on" } else { "off" };
    let is = || wifi::radio(4).ok_or("NetworkManager didn't answer.".to_string());
    if !run {
        return if is()? == on { Err(format!("Wi-Fi is already {word}.")) } else { Ok(json!({"summary": if on { tr!("Turn Wi-Fi on") } else { tr!("Turn Wi-Fi off") }, "arguments": {}})) };
    }
    let end = Instant::now() + Duration::from_secs(8);
    if !wifi::switch(on, 7) {
        return Err(format!("Wi-Fi couldn't be turned {word}."));
    }
    while is()? != on {
        if Instant::now() > end {
            return Err(format!("Wi-Fi didn't turn {word}."));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    Ok(json!({"result": format!("Wi-Fi is now {word}.")}))
}

fn status(be: &Backend) -> Value {
    let battery = be.power.battery.as_ref().filter(|b| b.pct >= 0).map_or("none".into(), |b| {
        let state = match b.raw.as_str() { "Charging" => "charging", "Full" => "full", "Discharging" | "Not charging" => "not charging", _ => "charging state unknown" };
        format!("{} %, {state}", b.pct)
    });
    let light = if device().lamp == Lamp::None { "none on this device".into() } else {
        level(be.light.exact()) + if be.light.managed { " (follows the time of day)" } else { "" }
    };
    let wifi = match wifi::radio(4) {
        None => "unknown".into(),
        Some(false) => "off".into(),
        Some(true) => match wifi::connected(5) {
            None => "on".into(),
            Some(None) => "on, not connected".into(),
            Some(Some(s)) => format!("on, connected to {}", s.chars().filter(|c| !c.is_control()).take(64).collect::<String>()),
        },
    };
    json!({"result": format!("Battery: {battery}\nScreen light: {light}\nText size: {} %\nWi-Fi: {wifi}", be.display.text)})
}

// ---- the contract ----

/// the percent argument: the declared one for prepare, the resolved one for run
fn percent(tool: Tool, run: bool, args: &Map<String, Value>) -> Answer<Option<i32>> {
    let takes = match tool.about() {
        Some(About::Light) if run || tool == Tool::SetLight => (0, 100),
        Some(About::Text) if run => (TEXT.0, TEXT.1),
        _ => return if args.is_empty() { Ok(None) } else { bad() },
    };
    let (1, Some(v)) = (args.len(), args.get("percent")) else { return bad() };
    match v.as_i64() {
        Some(v) if (takes.0..=takes.1).contains(&(v.clamp(-1, 1000) as i32)) => Ok(Some(v as i32)),
        _ => Err(format!("percent must be a whole number from {} to {}.", takes.0, takes.1)),
    }
}

fn call(req: &Value) -> Answer {
    let none = Value::Object(Map::new());
    let str = |k: &str| req[k].as_str();
    let tool = str("tool").and_then(|n| TOOLS.iter().find(|t| t.0 == n));
    let run = match str("op") { Some("run") => Some(true), Some("prepare") => Some(false), _ => None };
    let said = match &req["said"] { Value::Null => Some(""), v => v.as_str() };
    let (Some(1), Some(&(_, tool)), Some(run), Some(said)) = (req["version"].as_i64(), tool, run, said) else { return Err("Bad request.".into()) };
    let Some(args) = req.get("arguments").unwrap_or(&none).as_object() else { return bad() };
    let v = percent(tool, run, args)?;
    if !run {
        check_about(tool, said)?;
        check_way(tool, said)?;
    }
    let to = v.filter(|_| run);
    match tool.about() {
        None if !run => Ok(json!({"summary": tr!("Read the device's status"), "arguments": {}})),
        None => Ok(status(&Backend::new(false))),
        Some(About::Light) => light(&mut Backend::new(false), tool, to, v.unwrap_or(0), said),
        Some(About::Text) => text(&Backend::new(false), tool, to),
        Some(About::Wifi) => wifi(tool == Tool::WifiOn, run),
    }
}

pub fn main() {
    let answer = match serde_json::from_reader(std::io::stdin().lock()) { Ok(req) => call(&req), Err(_) => Err("Bad request.".into()) };
    let mut a = answer.unwrap_or_else(|e| json!({"error": e}));
    a["ok"] = a.get("error").is_none().into();
    println!("{a}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(n: &str) -> Tool { TOOLS.iter().find(|t| t.0 == n).unwrap().1 }

    #[test]
    fn a_percentage_in_the_words() {
        for (said, want) in [("Licht auf 70 Prozent", Some(70)), ("70% please", Some(70)), ("set it to 70 percent", Some(70)), ("auf 70 %", Some(70)), ("70 per cent", Some(70)),
            ("20 % heller", None), ("um 20 % erhöhen", None), ("by 20 percent", None), ("between 20% and 30%", None), ("150 %", None), ("1,5 %", None), ("1000 %", None),
            ("70 percentage", None), ("-5 %", None), ("seventy", None), ("", None), ("100 %!", Some(100)), ("Größe 0 %", Some(0))] {
            assert_eq!(said_percent(said), want, "{said}");
        }
    }

    #[test]
    fn the_opposite_is_refused() {
        for (t, all) in [
            ("wifi_on", &["WLAN aus", "wifi off", "turn off the Wi-Fi", "turn the wifi off now", "schalte das WLAN bitte aus", "Mach das WLAN aus.", "disable wifi", "WLAN ausschalten"][..]),
            ("wifi_off", &["WLAN an", "wifi on please", "turn on the wifi", "Schalte das WLAN ein", "WLAN einschalten"]),
            ("light_brighter", &["make it darker", "Mach das Licht dunkler"]), ("light_darker", &["brighter please", "Etwas heller"]),
            ("light_off", &["Mach das Licht an", "turn on the light"]),
            ("text_bigger", &["smaller text", "Schrift kleiner"]), ("text_smaller", &["make the text bigger", "Die Schrift größer bitte"])] {
            all.iter().for_each(|s| assert!(check_way(tool(t), s).is_err(), "{t}: {s}"));
        }
        for (t, s) in [("wifi_on", "WLAN an"), ("wifi_on", ""), ("wifi_on", "the wifi is off, turn it on"), ("wifi_on", "Nicht das WLAN aus"), ("wifi_off", "I have an exam, kill the wifi"),
            ("wifi_off", "Ich brauche ein Buch, kein WLAN"), ("wifi_off", "Ich lese ein Buch, weg mit dem WLAN"), ("wifi_on", "Hol das aus der Cloud, ich brauche Netz"),
            ("light_brighter", "not darker, brighter"), ("light_darker", "heller oder dunkler? dunkler"), ("text_bigger", "Die Schrift ist zu klein"), ("wifi_on", "don’t turn the wifi off"),
            ("set_light", "Licht aus"), ("device_status", "WLAN aus?")] {
            assert!(check_way(tool(t), s).is_ok(), "{t}: {s}");
        }
    }

    #[test]
    fn another_subject_is_refused() {
        for (t, s, says) in [("wifi_off", "Turn the light off", "the screen light, not Wi-Fi"), ("wifi_off", "Mach das Licht aus", "the screen light, not Wi-Fi"),
            ("light_darker", "WLAN aus", "Wi-Fi, not the screen light"), ("light_off", "turn off the Wi-Fi", "Wi-Fi, not the screen light"), ("light_off", "Internet aus", "Wi-Fi, not the screen light"),
            ("set_light", "Schrift auf 120 %", "the text size, not the screen light"), ("text_bigger", "Mehr Helligkeit bitte", "the screen light, not the text size"), ("wifi_on", "a bigger font", "the text size, not Wi-Fi")] {
            assert_eq!(check_about(tool(t), s), Err(format!("The person asked about {says}.")), "{t}: {s}");
        }
        for (t, s) in [("light_brighter", "Mach das Licht heller, ich kann den Text nicht lesen"), ("light_brighter", "I can't read the text, brighter please"),
            ("text_bigger", "Bei dem Licht kann ich nichts lesen, mach die Schrift größer"), ("text_bigger", "größer bitte, das Licht blendet"), ("wifi_off", "Turn off the wifi, the light is fine"),
            ("wifi_on", "W-LAN an"), ("wifi_off", "kein Internet mehr"), ("light_off", "aus damit"), ("light_darker", "that is too much"), ("text_smaller", ""), ("device_status", "WLAN an?")] {
            assert_eq!(check_about(tool(t), s), Ok(()), "{t}: {s}");
        }
    }

    #[test]
    fn darker_can_mean_off() {
        for s in ["Mach das Licht aus", "Licht aus bitte", "Mach das Licht aus, ich will schlafen", "Turn the light off", "turn off the light", "lights off", "ausschalten"] {
            assert!(turns_off(Tool::Darker, s), "{s}");
        }
        for s in ["Mach das Licht dunkler", "make it darker", "not so bright", "Licht aus? Nein, nur dunkler", ""] {
            assert!(!turns_off(Tool::Darker, s), "{s}");
        }
        assert!(turns_off(Tool::LightOff, "") && !turns_off(Tool::Brighter, "Licht aus"));
    }
}
