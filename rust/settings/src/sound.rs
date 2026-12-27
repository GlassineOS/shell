// SPDX-License-Identifier: GPL-2.0-or-later
//! Sound: PipeWire through wpctl.
use crate::backend::Backend;
use crate::sys::{out, run};
use glassine_text::tr;

const SINK: &str = "@DEFAULT_AUDIO_SINK@";
const SOURCE: &str = "@DEFAULT_AUDIO_SOURCE@";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Out { pub id: String, pub name: String, pub sub: String, pub ok: bool }

#[derive(Clone, Debug)]
pub struct Sound { pub ok: bool, pub vol: i32, pub mute: bool, pub mic: i32, pub outs: Vec<Out>, pub out: String }

impl Default for Sound {
    fn default() -> Sound { Sound { ok: false, vol: 50, mute: false, mic: 50, outs: Vec::new(), out: String::new() } }
}

impl Sound {
    pub fn sample() -> Sound {
        let o = |id: &str, name: &str, sub: &str, ok| Out { id: id.into(), name: name.into(), sub: sub.into(), ok };
        Sound { ok: true, vol: 50, mute: false, mic: 60, out: "spk".into(), outs: vec![o("spk", tr!("Speaker"), tr!("Built in"), true), o("hp", "Sony WH-1000XM4", tr!("Not connected"), false)] }
    }
}

/// "Volume: 0.45 [MUTED]" in steps of 10 %
fn volume(s: &str) -> Option<i32> {
    let v = s.split_once("Volume:")?.1.split_whitespace().next()?;
    Some((v.parse::<f64>().ok()? * 10.0).round_ties_even() as i32 * 10)
}

/// `wpctl status`: the sinks under Audio, and the default one
fn sinks(status: &str) -> (Vec<Out>, String) {
    let (mut top, mut sub, mut outs, mut now) = ("", "", Vec::new(), String::new());
    for l in status.lines() {
        let s = l.trim().trim_start_matches(['│', '├', '└', '─', ' ']).trim_end();
        if s.is_empty() {
            continue;
        }
        if !l.starts_with(|c: char| c.is_whitespace() || "│├└".contains(c)) {
            (top, sub) = (s.split_whitespace().next().unwrap_or(""), "");
            continue;
        }
        if let Some(head) = s.strip_suffix(':') {
            sub = head;
            continue;
        }
        if (top, sub) != ("Audio", "Sinks") {
            continue;
        }
        let (on, s) = s.strip_prefix('*').map_or((false, s), |s| (true, s.trim_start()));
        let Some((id, name)) = s.split_once('.').filter(|(id, n)| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) && n.starts_with(' ')) else { continue };
        let name = name.split(" [vol:").next().unwrap_or(name).trim();
        if on && now.is_empty() {
            now = id.into();
        }
        outs.push(Out { id: id.into(), name: name.into(), sub: String::new(), ok: true });
    }
    if now.is_empty() {
        now = outs.first().map(|o| o.id.clone()).unwrap_or_default();
    }
    (outs, now)
}

fn read(s: &mut Sound) {
    let (rc, o, _) = run(&["wpctl", "get-volume", SINK], 20);
    s.ok = rc == 0 && o.contains("Volume:");
    if s.ok {
        s.vol = volume(&o).unwrap_or(s.vol);
        s.mute = o.contains("MUTED");
    }
    s.mic = volume(&out(&["wpctl", "get-volume", SOURCE])).unwrap_or(s.mic);
    (s.outs, s.out) = sinks(&out(&["wpctl", "status"]));
}

impl crate::ui::Ui {
    /// an output's sub line: one of the paired devices, or the device's own
    pub fn output_kind<'a>(&self, o: &'a Out) -> &'a str {
        let n = o.name.to_lowercase();
        if !o.sub.is_empty() { &o.sub } else if n.contains("bluez") || self.be.bt.devs.iter().any(|d| n.contains(&d.name.to_lowercase())) { "Bluetooth" } else { tr!("Built in") }
    }
}

impl Backend {
    pub fn read_sound(&mut self) {
        let mut s = self.sound.clone();
        self.bg(move |post| {
            read(&mut s);
            post.send(move |ui| ui.be.sound = s);
        });
    }

    fn wpctl(&mut self, args: [&'static str; 2], v: String) {
        if !self.demo {
            self.bg(move |_| { run(&["wpctl", args[0], args[1], &v], 20); });
        }
    }

    pub fn set_vol(&mut self, v: i32) {
        self.sound.vol = v;
        self.wpctl(["set-volume", SINK], format!("{:.2}", v as f64 / 100.0));
    }

    pub fn set_mute(&mut self, on: bool) {
        self.sound.mute = on;
        self.wpctl(["set-mute", SINK], if on { "1" } else { "0" }.into());
    }

    pub fn set_mic(&mut self, v: i32) {
        self.sound.mic = v;
        self.wpctl(["set-volume", SOURCE], format!("{:.2}", v as f64 / 100.0));
    }

    pub fn set_out(&mut self, id: &str) {
        self.sound.out = id.into();
        if self.demo {
            return;
        }
        let (id, mut s) = (id.to_string(), self.sound.clone());
        self.bg(move |post| {
            run(&["wpctl", "set-default", &id], 20);
            read(&mut s);
            post.send(move |ui| ui.be.sound = s);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sinks_of_wpctl() {
        let s = "PipeWire 'pipewire-0'\n └─ Clients:\n\nAudio\n ├─ Devices:\n │      40. Built-in Audio [alsa]\n ├─ Sinks:\n │      46. Built-in Audio Speaker [vol: 0.40]\n │  *   51. bluez_output 5.1 set [vol: 0.55 MUTED]\n ├─ Sources:\n │  *   47. Microphone [vol: 1.00]\n\nVideo\n ├─ Sinks:\n │      60. Screen\n";
        let (o, now) = sinks(s);
        assert_eq!(o.iter().map(|o| (o.id.as_str(), o.name.as_str())).collect::<Vec<_>>(), [("46", "Built-in Audio Speaker"), ("51", "bluez_output 5.1 set")]);
        assert_eq!(now, "51");
        assert_eq!((volume("Volume: 0.45 [MUTED]"), volume("x")), (Some(40), None));
    }
}
