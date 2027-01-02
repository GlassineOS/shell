// SPDX-License-Identifier: GPL-2.0-or-later
//! What a swipe of several fingers, a tap of two or five and a swipe from an edge do: a file the sway
//! session reads at each one.
use crate::backend::Backend;
use crate::sys::{home, read, replace, why};
use glassine_text::m;
use std::collections::BTreeMap;

/// a gesture as its file names it ("3 up", "2 tap", "edge top") and what it does at first
const ALL: [(&str, &str); 14] = [
    ("2 tap", "right-click"), ("5 tap", "refresh"), ("3 up", "fullscreen"), ("3 down", "minimize"), ("3 left", "screen-next"), ("3 right", "screen-prev"), ("4 up", "home"),
    ("4 down", "refresh"), ("4 left", "move-next"), ("4 right", "move-prev"), ("edge top", "show-bar"), ("edge bottom", "nothing"), ("edge left", "nothing"),
    ("edge right", "nothing"),
];

/// what a swipe can do: id, name, what that is ("#": a group's head)
pub const ACTIONS: [[&str; 3]; 22] = [
    ["nothing", m!("Nothing"), m!("The swipe is ignored")], ["refresh", m!("Full refresh"), m!("Flashes the panel to clear ghosting")],
    ["#", m!("Screens"), ""],
    ["screen-next", m!("Next screen"), m!("Shows the screen to the right")], ["screen-prev", m!("Previous screen"), m!("Shows the screen to the left")],
    ["move-next", m!("Window to next screen"), m!("Moves the window under your fingers and follows it")],
    ["move-prev", m!("Window to previous screen"), m!("Moves the window under your fingers and follows it")], ["overview", m!("Overview"), m!("Opens the screen switcher")],
    ["#", m!("Window"), ""],
    ["minimize", m!("Minimize window"), m!("Hides it until you reopen it. An immersive window leaves immersive first")],
    ["fullscreen", m!("Immersive"), m!("The window covers the whole screen, the top bar too")],
    ["unfullscreen", m!("Leave immersive"), m!("Brings the top bar and the other windows of the screen back")],
    ["show-bar", m!("Show bar"), m!("The top bar over an immersive app for a few seconds")], ["swap", m!("Swap tiled windows"), m!("Trades places with its neighbour")],
    ["close", m!("Close app"), m!("Closes the window under your fingers")],
    ["#", m!("Keys"), ""],
    ["page-up", m!("Page up"), m!("Scrolls the window under your fingers up a page")], ["page-down", m!("Page down"), m!("Scrolls the window under your fingers down a page")],
    ["#", m!("Open"), ""],
    ["home", m!("Home"), m!("Shows or hides Home")], ["quick", m!("Quick settings"), m!("The quick settings popup")], ["notices", m!("Notifications"), m!("Your notices")],
];

/// what a tap can do; one of two fingers can also be a right click
pub fn tap_actions(fingers: u8) -> Vec<[&'static str; 3]> {
    let mut l = Vec::new();
    if fingers == 2 {
        l.push(["right-click", m!("Right click"), m!("Opens the menu an app shows on a mouse right click")]);
    }
    l.extend(ACTIONS.map(|a| if a[0] == "nothing" { [a[0], a[1], m!("The tap is ignored")] } else { a }));
    l
}

#[derive(Clone, Debug)]
pub struct Gestures(BTreeMap<&'static str, String>);

impl Default for Gestures {
    fn default() -> Gestures { Gestures(ALL.map(|(g, a)| (g, a.into())).into()) }
}

fn parse(text: &str) -> Gestures {
    let mut g = Gestures::default();
    for l in text.lines() {
        let w: Vec<&str> = l.split('#').next().unwrap_or("").split_whitespace().collect();
        let &[a, b, act] = w.as_slice() else { continue };
        // names of older files
        let act = match act { "maximize" => "fullscreen", "launcher" => "home", "ws-next" => "screen-next", "ws-prev" => "screen-prev", a => a };
        let known = ACTIONS.iter().any(|x| x[0] == act && act != "#") || (act == "right-click" && a == "2");
        if let Some(k) = ALL.iter().find(|k| known && k.0 == format!("{a} {b}")) {
            g.0.insert(k.0, act.into());
        }
    }
    g
}

impl Gestures {
    pub fn read(&mut self) { *self = parse(&read(path())) }
    pub fn get(&self, g: &str) -> &str { self.0.get(g).map_or("nothing", String::as_str) }
    fn text(&self) -> String {
        let head = "# glassine-settings > Gestures: FINGERS DIRECTION ACTION, edge EDGE ACTION (the sway session reads it at each swipe)\n";
        head.to_string() + &ALL.map(|(g, _)| format!("{g} {}\n", self.get(g))).concat()
    }
}

fn path() -> String { home() + "/.config/glassine/gestures" }

impl Backend {
    pub fn set_gesture(&mut self, g: &'static str, act: &str) {
        self.gestures.0.insert(g, act.into());
        if !self.demo {
            self.saved(replace(&path(), &self.gestures.text()).map_err(|e| why(&e)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_and_older_names() {
        let g = parse("3 up maximize # old\n2 tap refresh\nedge top right-click\n4 up dance\n5 up home\n");
        assert_eq!([g.get("3 up"), g.get("2 tap"), g.get("edge top"), g.get("4 up")], ["fullscreen", "refresh", "show-bar", "home"]);
        assert_eq!(parse(&g.text()).0, g.0);
        assert_eq!(g.text().lines().count(), 15);
        let g = parse("5 tap home\n");
        assert_eq!((g.get("5 tap"), parse("5 tap right-click\n").get("5 tap")), ("home", "refresh"));
    }

    #[test]
    fn older_names_and_edges() {
        let g = parse("# old\n2 tap launcher\n3 up maximize\n3 left ws-prev\n3 right ws-next\n4 up launcher\n4 down overview\n4 left bogus\n");
        assert_eq!(["2 tap", "3 up", "3 left", "3 right", "4 up", "4 down", "4 left"].map(|k| g.get(k)), ["home", "fullscreen", "screen-prev", "screen-next", "home", "overview", "move-next"]);
        assert!(!["maximize", "launcher", "ws-next", "ws-prev"].iter().any(|o| g.text().contains(o)));
        assert_eq!(["top", "bottom", "left", "right"].map(|e| g.get(&format!("edge {e}")).to_string()), ["show-bar", "nothing", "nothing", "nothing"]);
        let g = parse(&(g.text() + "edge left screen-prev\nedge top nothing\nedge middle home\nedge top bogus\n"));
        assert_eq!(g.text().lines().filter(|l| l.starts_with("edge")).collect::<Vec<_>>(), ["edge top nothing", "edge bottom nothing", "edge left screen-prev", "edge right nothing"]);
        assert!(g.text().lines().nth(1).unwrap().starts_with("2 tap"));
    }
}
