// SPDX-License-Identifier: GPL-2.0-or-later
//! What the device has, by what the kernel offers (specs/026-device-capabilities; the quick settings
//! ask the same): a topic it has nothing for gets no tab.
use crate::sys::{exists, read};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lamp {
    None,
    /// a warm and a cool bank
    Banks(PathBuf, PathBuf),
    /// a brightness and a colour control
    BrCt(PathBuf, PathBuf),
    /// one backlight of one colour
    One(PathBuf),
}

impl Lamp {
    pub fn warm(&self) -> bool { matches!(self, Lamp::Banks(..) | Lamp::BrCt(..)) }
}

#[derive(Clone, Debug)]
pub struct Device {
    pub lamp: Lamp,
    pub bluetooth: bool,
    pub sound: bool,
    pub panel: bool,
    /// a screen that can't be read with its light off
    pub selflit: bool,
}

fn names(dir: PathBuf) -> Vec<String> {
    let mut l: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    l.sort();
    l
}

fn lamp(sys: &Path) -> Lamp {
    let bl = |n: &str| sys.join("class/backlight").join(n);
    let pair = |a: &str, b: &str| exists(bl(a).join("brightness")).then(|| (bl(a), bl(b)));
    if let Some((warm, cool)) = pair("frontlight-a", "frontlight-b") {
        return Lamp::Banks(warm, cool);
    }
    if let Some((br, ct)) = pair("onyx_bl_br", "onyx_bl_ct") {
        return Lamp::BrCt(br, ct);
    }
    let rank = |p: &PathBuf| match read(p.join("type")).as_str() { "firmware" => 0, "platform" => 1, _ => 2 };
    // (of two alike the first by name)
    let one = names(sys.join("class/backlight")).iter().map(|n| bl(n)).filter(|p| read(p.join("max_brightness")).parse().is_ok_and(|m: i32| m > 0)).min_by_key(rank);
    one.map_or(Lamp::None, Lamp::One)
}

impl Device {
    fn find(sys: &Path, display_conf: &str) -> Device {
        let radio = |n: &String| { let n = read(sys.join("class/rfkill").join(n).join("name")); n == "bt_power" || n.starts_with("hci") };
        let bluetooth = names(sys.join("class/rfkill")).iter().any(radio);
        let drm = display_conf.lines().any(|l| l.trim() == "kind=drm");
        Device { lamp: lamp(sys), bluetooth, sound: bluetooth || names(sys.join("class/sound")).iter().any(|n| n.starts_with("card")), panel: !drm, selflit: drm }
    }

    /// is there anything for this tab?
    pub fn has(&self, tab: &str) -> bool {
        match tab {
            "eink" => self.panel,
            "light" => self.lamp != Lamp::None,
            "bt" => self.bluetooth,
            "sound" => self.sound,
            _ => true,
        }
    }
}

static DEVICE: OnceLock<Device> = OnceLock::new();

pub fn sysfs() -> PathBuf { std::env::var("GLASSINE_SYSFS").ok().filter(|d| !d.is_empty()).unwrap_or("/sys".into()).into() }
fn display_conf() -> String { read(std::env::var("GLASSINE_DISPLAY_CONF").unwrap_or("/etc/glassine/display.conf".into())) }

pub fn device() -> &'static Device { DEVICE.get_or_init(|| Device::find(&sysfs(), &display_conf())) }

/// the sample's device has everything
pub fn sample() {
    DEVICE.get_or_init(|| Device { lamp: Lamp::BrCt("".into(), "".into()), bluetooth: true, sound: true, selflit: false, ..Device::find(Path::new("/nonexistent"), &display_conf()) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reader_with_one_light() {
        let d = std::env::temp_dir().join(format!("glassine-device-{}", std::process::id()));
        let put = |p: &str, v: &str| {
            let p = d.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, v).unwrap();
        };
        let look = |conf| Device::find(&d, conf);
        assert_eq!(look("").lamp, Lamp::None);
        for (n, kind) in [("a", "raw"), ("c", "platform"), ("b", "platform")] {
            put(&format!("class/backlight/{n}/type"), kind);
            put(&format!("class/backlight/{n}/max_brightness"), "255\n");
        }
        put("class/rfkill/rfkill0/name", "phy0\n");
        let l = look("kind=epd\n");
        assert_eq!(l.lamp, Lamp::One(d.join("class/backlight/b")));
        assert_eq!(["eink", "light", "bt", "sound", "wifi"].map(|t| l.has(t)), [true, true, false, false, true]);
        assert!(!l.lamp.warm() && !l.selflit);
        put("class/rfkill/rfkill1/name", "hci0\n");
        put("class/backlight/frontlight-a/brightness", "0\n");
        let l = look("kind=drm\n");
        assert!(l.lamp.warm() && l.selflit && l.bluetooth && l.sound && !l.has("eink"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
