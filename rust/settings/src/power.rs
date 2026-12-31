// SPDX-License-Identifier: GPL-2.0-or-later
//! Power and sleep: power.conf (glassine-powerd), the power mode (glassine-ddr), the battery.
use crate::backend::Backend;
use crate::sys::{exists, hhmm, read, Conf};
use glassine_text::tr;
use std::os::unix::fs::PermissionsExt;

pub const CONF: Conf = Conf::new("/etc/glassine/power.conf", "");
/// powerd's hibernate_after_min without the key
const HIBERNATE_AFTER: i32 = 4320;

#[derive(Clone, Debug, Default)]
pub struct Battery { pub pct: i32, /** the kernel's word: "Charging" */ pub raw: String, pub status: String, /** "94 %" */ pub health: String, pub at: String }

#[derive(Clone, Debug)]
pub struct Power {
    /// "suspend" or "ignore"
    pub key: String,
    /// closing the cover sleeps
    pub cover: bool,
    /// minutes; 0 never
    pub sleep: i32,
    /// minutes; -1 never
    pub wifi_off: i32,
    /// hibernation is set up; minutes asleep before it, 0 never
    pub hibernates: bool,
    pub hibernate: i32,
    pub mode: String,
    /// the device has power modes
    pub has_mode: bool,
    /// they set what the processor may draw (a PC), not the memory's speed
    pub mode_cpu: bool,
    /// None: no battery
    pub battery: Option<Battery>,
}

impl Default for Power {
    fn default() -> Power {
        Power { key: "suspend".into(), cover: true, sleep: 10, wifi_off: 0, hibernates: false, hibernate: HIBERNATE_AFTER, mode: "performance".into(), has_mode: false, mode_cpu: false, battery: None }
    }
}

/// The power mode from what was saved (/etc/glassine/ddr) and what a PC's glassine-ddr applied at
/// this start (/run/glassine-power-mode: "processor LEVEL"): the mode, and is it the processor's?
fn mode_of(saved: &str, applied: &str) -> (String, bool) {
    let cpu = applied.strip_prefix("processor ").map(str::trim);
    let mode = if !saved.is_empty() { saved } else { cpu.unwrap_or("performance") };
    (mode.into(), cpu.is_some())
}

/// hibernate_after_min as powerd reads it (C's atoi of the first word)
fn minutes(v: &str) -> i32 {
    let Some(w) = v.split_whitespace().next() else { return HIBERNATE_AFTER };
    let (neg, d) = w.strip_prefix('-').map_or((false, w.strip_prefix('+').unwrap_or(w)), |d| (true, d));
    let n: String = d.chars().take_while(char::is_ascii_digit).collect();
    if neg { 0 } else { n.parse().unwrap_or(0) }
}

/// Is hibernation set up? As glassine-shell's Power popup decides it: the helper is there, its size
/// is not 0 and its swap file exists (a folder only root may read counts as there).
fn hibernates(helper: &str, deploy: &str) -> bool {
    if !std::fs::metadata(helper).is_ok_and(|m| m.permissions().mode() & 0o111 != 0) {
        return false;
    }
    let (mut mnt, mut pre) = ("/run/glassine/userdata".to_string(), "media/glassine".to_string());
    for l in read(deploy).lines().filter(|l| !l.starts_with('#')) {
        let Some((k, v)) = l.split_once('=') else { continue };
        let v = v.strip_prefix(['\'', '"']).map_or(v, |v| v.strip_suffix(['\'', '"']).unwrap_or(v));
        match k {
            "HIBERNATE_SIZE_MB" if v == "0" => return false,
            "USERDATA_MNT" if !v.is_empty() => mnt = v.into(),
            "USERDATA_PREFIX" if !v.is_empty() => pre = v.into(),
            _ => {}
        }
    }
    match std::fs::metadata(format!("{mnt}/{pre}/swap/hibernate")) {
        Ok(m) => m.is_file(),
        Err(e) => e.kind() == std::io::ErrorKind::PermissionDenied,
    }
}

/// the kernel's word for what the battery does, as a person reads it
fn state(s: &str) -> String {
    match s {
        "" | "Unknown" => tr!("Unknown"),
        "Charging" => tr!("Charging"),
        "Discharging" => tr!("Discharging"),
        "Not charging" => tr!("Not charging"),
        "Full" => tr!("Full"),
        s => s,
    }.into()
}

fn battery() -> Option<Battery> {
    let mut names: Vec<_> = std::fs::read_dir(crate::device::sysfs().join("class/power_supply")).ok()?.flatten().map(|e| e.path()).collect();
    names.sort();
    // a peripheral's is left alone: reading it waits for Bluetooth
    let p = names.iter().find(|p| read(p.join("type")) == "Battery" && read(p.join("scope")) != "Device")?;
    let n = |keys: [&str; 2]| keys.iter().filter_map(|k| read(p.join(k)).parse::<f64>().ok()).find(|v| *v != 0.0).unwrap_or(0.0);
    let raw = read(p.join("status"));
    let left = n(["time_to_empty_now", "time_to_empty_avg"]);
    let mut status = state(&raw);
    if left != 0.0 && raw == "Discharging" {
        status += " · ";
        status += &if left >= 3600.0 { tr!("about {n} h left", n = (left / 3600.0).round_ties_even()) } else { tr!("about {n} min left", n = (left / 60.0).round_ties_even()) };
    }
    let (full, new) = (n(["charge_full", "energy_full"]), n(["charge_full_design", "energy_full_design"]));
    let health = if full != 0.0 && new != 0.0 { format!("{} %", (full * 100.0 / new).round_ties_even()) } else { String::new() };
    Some(Battery { pct: read(p.join("capacity")).parse().unwrap_or(-1), raw, status, health, at: hhmm() })
}

impl Power {
    pub fn sample() -> Power {
        // (the tests: GLASSINE_DEMO_HIB=off, or the value of hibernate_after_min)
        let hib = std::env::var("GLASSINE_DEMO_HIB").unwrap_or_default();
        Power {
            sleep: 5, wifi_off: 15, hibernates: hib != "off", hibernate: minutes(if hib == "off" { "" } else { &hib }), mode: "balanced".into(), has_mode: true,
            battery: Some(Battery { pct: 69, raw: "Discharging".into(), status: format!("{} · {}", tr!("Discharging"), tr!("about {n} h left", n = 11)), health: "94 %".into(), at: "20:11".into() }), ..Power::default()
        }
    }

    pub fn read(&mut self) {
        self.key = CONF.get("power_key").unwrap_or("suspend".into());
        self.cover = CONF.get("cover").as_deref() != Some("ignore");
        (self.sleep, self.wifi_off) = (CONF.int("idle_sleep_min", 10), CONF.int("wifi_off_after_min", 0));
        (self.hibernates, self.hibernate) = (hibernates("/usr/sbin/glassine-hibernate", "/etc/glassine/deploy.conf"), minutes(&CONF.get("hibernate_after_min").unwrap_or_default()));
        (self.mode, self.mode_cpu) = mode_of(&read("/etc/glassine/ddr"), &read("/run/glassine-power-mode"));
        self.has_mode = self.mode_cpu || exists("/sys/module/qcom_cpufreq_hw/parameters/ddr_min_kbps");
        self.battery = battery();
    }
}

impl Backend {
    /// keeps values in a configuration file, or says why not
    pub fn keep(&mut self, conf: &Conf, kv: &[(&str, String)]) {
        if !self.demo {
            let r = conf.set(kv);
            self.saved(r);
        }
    }

    pub fn set_power_mode(&mut self, v: &str) {
        self.power.mode = v.into();
        self.root(&["ddr", v]);
    }

    pub fn set_power_key(&mut self, v: &str) {
        self.power.key = v.into();
        self.keep(&CONF, &[("power_key", v.into())]);
    }

    pub fn set_cover(&mut self, on: bool) {
        self.power.cover = on;
        self.keep(&CONF, &[("cover", if on { "suspend" } else { "ignore" }.into())]);
    }

    pub fn set_sleep(&mut self, v: i32) {
        self.power.sleep = v;
        self.keep(&CONF, &[("idle_sleep_min", v.to_string())]);
    }

    pub fn set_wifi_off(&mut self, v: i32) {
        self.power.wifi_off = v;
        self.keep(&CONF, &[("wifi_off_after_min", v.to_string())]);
    }

    pub fn set_hibernate(&mut self, v: i32) {
        self.power.hibernate = v;
        self.keep(&CONF, &[("hibernate_after_min", v.to_string())]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_power_mode_and_whose_it_is() {
        let is = |saved, applied, mode: &str, cpu| assert_eq!(mode_of(saved, applied), (mode.to_string(), cpu), "{saved:?} {applied:?}");
        is("", "", "performance", false);
        is("saver", "", "saver", false);
        is("", "processor balanced", "balanced", true);
        is("performance", "processor balanced", "performance", true);
    }

    #[test]
    fn hibernation_reads_as_powerd_does() {
        assert_eq!([minutes(""), minutes("90 # x"), minutes("0"), minutes("-5"), minutes("+7x"), minutes("no")], [4320, 90, 0, 0, 7, 0]);
    }

    #[test]
    fn hibernation_is_set_up() {
        let d = std::env::temp_dir().join(format!("hib-{}", std::process::id()));
        let at = |p: &str| d.join(p).to_str().unwrap().to_string();
        let (helper, conf, base) = (at("helper"), at("deploy.conf"), format!("USERDATA_MNT={}\n", at("mnt")));
        for p in ["media/glassine", "data/os"] {
            std::fs::create_dir_all(d.join("mnt").join(p).join("swap")).unwrap();
        }
        let swap = d.join("mnt/media/glassine/swap/hibernate");
        std::fs::write(&helper, "").unwrap();
        std::fs::write(&swap, "").unwrap();
        let exec = |on: bool| std::fs::set_permissions(&helper, PermissionsExt::from_mode(if on { 0o755 } else { 0o644 })).unwrap();
        let ok = |t: &str| { std::fs::write(&conf, t).unwrap(); hibernates(&helper, &conf) };
        assert!(!ok(&base), "the helper can't be run");
        exec(true);
        for (more, is) in [("", true), ("HIBERNATE_SIZE_MB=3072\n", true), ("HIBERNATE_SIZE_MB=0\n", false), ("HIBERNATE_SIZE_MB='0'\n", false), ("HIBERNATE_SIZE_MB=\"0\"\n", false), ("#HIBERNATE_SIZE_MB=0\n", true)] {
            assert_eq!(ok(&(base.clone() + more)), is, "{more}");
        }
        assert!(!hibernates(&at("none"), &conf));
        let other = format!("USERDATA_MNT='{}'\nUSERDATA_PREFIX=\"data/os\"\n", at("mnt"));
        assert!(!ok(&other), "a swap file under another prefix");
        std::fs::rename(&swap, d.join("mnt/data/os/swap/hibernate")).unwrap();
        assert!(ok(&other) && !ok(&base));
        std::fs::create_dir(&swap).unwrap();
        assert!(!ok(&base), "a folder is no swap file");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
