// SPDX-License-Identifier: GPL-2.0-or-later
//! What the device has, by what the kernel offers (specs/026-device-capabilities; the quick settings
//! ask the same): a topic it has nothing for gets no tab.
use crate::eink::Caps;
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
    /// a panel daemon of ours draws the e-ink panel: its settings have an effect
    pub panel: bool,
    pub pen: bool,
    /// a graphics chip, or a kernel that may not say so: only a panel of the kernel's without a render node has none
    pub gpu: bool,
    /// apps from Flathub
    pub flatpak: bool,
    /// Android apps (Waydroid)
    pub android: bool,
    /// a screen that can't be read with its light off
    pub selflit: bool,
    /// an accelerometer the screen could follow
    pub turns: bool,
    /// how many fingers its touch surfaces tell apart; no limit where that isn't known
    pub fingers: usize,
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

/// an input device that knows a pen (BTN_TOOL_PEN; the kernel writes the keys as words of its own size, the highest first)
fn pen(sys: &Path) -> bool {
    const PEN: usize = 0x140;
    names(sys.join("class/input")).iter().filter(|n| n.starts_with("input")).any(|n| {
        let keys = read(sys.join("class/input").join(n).join("capabilities/key"));
        // (a word may lack its leading zeros; the running program's words are the kernel's: no 32-bit program on a 64-bit kernel)
        let bits = usize::BITS as usize;
        keys.split_whitespace().rev().nth(PEN / bits).and_then(|w| u64::from_str_radix(w, 16).ok()).is_some_and(|w| w >> (PEN % bits) & 1 == 1)
    })
}

/// an accelerometer, by its raw values or by its buffer's (glassine-rotd reads either)
fn accelerometer(sys: &Path) -> bool {
    let dir = sys.join("bus/iio/devices");
    names(dir.clone()).iter().any(|n| exists(dir.join(n).join("in_accel_x_raw")) || exists(dir.join(n).join("scan_elements/in_accel_x_en")))
}

/// the contacts an input device tells apart (the last of its ABS_MT_SLOTs, from 0); none: no such device, or it doesn't say
fn slots(dev: &Path) -> Option<usize> {
    use std::os::fd::AsRawFd;
    const EVIOCGABS_MT_SLOT: u32 = 0x8018_456f; // _IOR('E', 0x40 + ABS_MT_SLOT, struct input_absinfo)
    let f = std::fs::File::open(dev).ok()?;
    let mut abs = [0i32; 6]; // value, minimum, maximum, fuzz, flat, resolution
    // SAFETY: the request writes one input_absinfo, six 32-bit numbers
    let r = unsafe { libc::ioctl(f.as_raw_fd(), EVIOCGABS_MT_SLOT as _, abs.as_mut_ptr()) };
    (r >= 0 && abs[2] > 0).then_some(abs[2] as usize + 1)
}

/// the most fingers any touchscreen or touchpad of several contacts reports: a multi-touch device that doesn't say is no limit
fn fingers(sys: &Path, dev: &Path) -> usize {
    const MT_X: usize = 0x35;
    let bits = usize::BITS as usize;
    let dir = sys.join("class/input");
    let multi = names(dir.clone()).into_iter().filter(|n| n.starts_with("event")).filter(|n| {
        let abs = read(dir.join(n).join("device/capabilities/abs"));
        abs.split_whitespace().rev().nth(MT_X / bits).and_then(|w| u64::from_str_radix(w, 16).ok()).is_some_and(|w| w >> (MT_X % bits) & 1 == 1)
    });
    multi.map(|n| slots(&dev.join(n)).unwrap_or(usize::MAX)).max().unwrap_or(usize::MAX)
}

/// where a program could be
fn program(name: &str) -> bool { std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| exists(d.join(name)))) }

impl Device {
    /// `caps`: the panel program says what it has (a panel with its own controller, eink.rs)
    fn find(sys: &Path, display_conf: &str, caps: bool) -> Device {
        let radio = |n: &String| { let n = read(sys.join("class/rfkill").join(n).join("name")); n == "bt_power" || n.starts_with("hci") };
        let bluetooth = names(sys.join("class/rfkill")).iter().any(radio);
        let says = |k: &str| display_conf.lines().any(|l| l.trim() == k);
        let drm = says("kind=drm");
        let gpu = !(says("panel=kernel") || caps) || names(sys.join("class/drm")).iter().any(|n| n.starts_with("renderD"));
        Device { turns: accelerometer(sys), fingers: fingers(sys, Path::new("/dev/input")), gpu, lamp: lamp(sys), bluetooth, sound: bluetooth || names(sys.join("class/sound")).iter().any(|n| n.starts_with("card")), panel: !drm && !says("panel=kernel"), selflit: drm, pen: pen(sys), flatpak: program("flatpak"), android: program("waydroid") }
    }

    /// is there anything for this tab?
    pub fn has(&self, tab: &str) -> bool {
        match tab {
            "eink" => self.panel,
            "light" => self.lamp != Lamp::None,
            "bt" => self.bluetooth,
            "sound" => self.sound,
            "pen" => self.pen,
            _ => true,
        }
    }
}

static DEVICE: OnceLock<Device> = OnceLock::new();

pub fn sysfs() -> PathBuf { std::env::var("GLASSINE_SYSFS").ok().filter(|d| !d.is_empty()).unwrap_or("/sys".into()).into() }
fn display_conf() -> String { read(std::env::var("GLASSINE_DISPLAY_CONF").unwrap_or("/etc/glassine/display.conf".into())) }

pub fn device() -> &'static Device { DEVICE.get_or_init(|| Device::find(&sysfs(), &display_conf(), Caps::load().known())) }

/// the sample's device has everything
pub fn sample() {
    DEVICE.get_or_init(|| Device { lamp: Lamp::BrCt("".into(), "".into()), bluetooth: true, sound: true, pen: true, gpu: std::env::var_os("GLASSINE_EPD_CAPS").is_none(), flatpak: true, android: true, selflit: false, turns: true, fingers: usize::MAX, ..Device::find(Path::new("/nonexistent"), &display_conf(), false) });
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
        let look = |conf| Device::find(&d, conf, false);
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
        // the kernel draws its e-ink panel; a touchscreen (BTN_TOUCH alone) is no pen
        assert!(!look("kind=epd\npanel=kernel\n").has("eink") && !look("kind=epd\npanel=kernel\n").selflit);
        assert!(look("").gpu && !look("panel=kernel\n").gpu && !Device::find(&d, "kind=epd\n", true).gpu);
        let words = |bit: usize| {
            let (n, r) = (bit / usize::BITS as usize, bit % usize::BITS as usize);
            format!("{:x}{}\n", 1u64 << r, " 0".repeat(n))
        };
        put("class/input/input1/capabilities/key", &words(0x14a));
        put("class/input/event1/dev", "13:65\n");
        assert!(!look("").has("pen"));
        put("class/input/input2/capabilities/key", &words(0x140));
        assert!(look("").has("pen"));
        // a sensor to turn the screen by; a touchscreen that can't be asked is no limit
        assert!(!look("").turns);
        put("bus/iio/devices/iio:device0/in_voltage1_raw", "1\n");
        assert!(!look("").turns);
        put("bus/iio/devices/iio:device1/scan_elements/in_accel_x_en", "0\n");
        assert!(look("").turns);
        put("class/input/event7/device/capabilities/abs", &words(0x35));
        assert_eq!(fingers(&d, &d), usize::MAX);
        put("class/rfkill/rfkill1/name", "hci0\n");
        put("class/backlight/frontlight-a/brightness", "0\n");
        let l = look("kind=drm\n");
        assert!(l.lamp.warm() && l.selflit && l.bluetooth && l.sound && !l.has("eink"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
