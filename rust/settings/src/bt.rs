// SPDX-License-Identifier: GPL-2.0-or-later
//! Bluetooth: BlueZ over D-Bus. While something pairs, BlueZ asks this program's agent, which lives
//! in a thread with a main loop of its own; the question becomes a sheet.
use crate::backend::{Backend, Post};
use crate::sys::hhmm;
use crate::ui::{Sheet, Ui};
use gio::glib::{self, prelude::*, variant::ObjectPath, MainContext, MainLoop, Variant};
use gio::{BusType, Cancellable, DBusCallFlags, DBusConnection, DBusMethodInvocation, DBusNodeInfo};
use std::cell::RefCell;
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::thread::sleep;
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dev {
    /// its object's path
    pub id: String,
    pub name: String,
    pub icon: &'static str,
    pub kind: &'static str,
    pub addr: String,
    pub conn: bool,
    pub trusted: bool,
    pub battery: Option<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct Bt {
    pub on: bool,
    pub busy: bool,
    pub scan_at: String,
    /// paired, the connected ones first
    pub devs: Vec<Dev>,
    /// not paired, the nearest first
    pub near: Vec<Dev>,
    adapter: Option<String>,
}

/// what the agent asks: is this the code there (`Confirm`), or type it there (`Show`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask { Confirm, Show }

const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const AGENT_PATH: &str = "/org/glassine/settings/agent";
const AGENT: &str = "<node><interface name='org.bluez.Agent1'>
  <method name='Release'/>
  <method name='RequestPinCode'><arg type='o' direction='in'/><arg type='s' direction='out'/></method>
  <method name='DisplayPinCode'><arg type='o' direction='in'/><arg type='s' direction='in'/></method>
  <method name='RequestPasskey'><arg type='o' direction='in'/><arg type='u' direction='out'/></method>
  <method name='DisplayPasskey'><arg type='o' direction='in'/><arg type='u' direction='in'/><arg type='q' direction='in'/></method>
  <method name='RequestConfirmation'><arg type='o' direction='in'/><arg type='u' direction='in'/></method>
  <method name='RequestAuthorization'><arg type='o' direction='in'/></method>
  <method name='AuthorizeService'><arg type='o' direction='in'/><arg type='s' direction='in'/></method>
  <method name='Cancel'/></interface></node>";

/// BlueZ's icon: ours, and the kind of device
fn kind(icon: &str) -> (&'static str, &'static str) {
    match icon {
        "input-keyboard" => ("keyboard", "Keyboard"),
        "input-mouse" => ("mouse", "Mouse"),
        "input-tablet" => ("draw", "Pen"),
        "input-gaming" => ("gamepad", "Game controller"),
        "audio-headset" => ("headset", "Headset"),
        "audio-headphones" => ("headphones", "Headphones"),
        "audio-card" => ("speaker", "Speaker"),
        "phone" => ("smartphone", "Phone"),
        "computer" => ("computer", "Computer"),
        _ => ("bluetooth", "Device"),
    }
}

// ---- D-Bus ----

type Res<T> = Result<T, String>;

/// the message without the error's name
fn msg(e: glib::Error) -> String {
    let m = e.message();
    if m.starts_with("GDBus.Error") { m.splitn(3, ':').nth(2).unwrap_or(m).trim().into() } else { m.into() }
}

/// The system bus. It is held on to: it would close with its last user, and the agent with it.
fn bus() -> Res<DBusConnection> {
    static BUS: Mutex<Option<DBusConnection>> = Mutex::new(None);
    let mut at = BUS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(b) = at.as_ref().filter(|b| !b.is_closed()) {
        return Ok(b.clone());
    }
    let b = gio::bus_get_sync(BusType::System, Cancellable::NONE).map_err(msg)?;
    b.set_exit_on_close(false);
    Ok(at.insert(b).clone())
}

fn call_on(dest: &str, path: &str, iface: &str, method: &str, args: Option<Variant>, secs: i32) -> Res<Variant> {
    bus()?.call_sync(Some(dest), path, iface, method, args.as_ref(), None, DBusCallFlags::NONE, secs * 1000, Cancellable::NONE).map_err(msg)
}
fn call(path: &str, iface: &str, method: &str, args: Option<Variant>, secs: i32) -> Res<Variant> { call_on("org.bluez", path, iface, method, args, secs) }

fn set(path: &str, iface: &str, name: &str, v: bool) -> Res<Variant> {
    call(path, "org.freedesktop.DBus.Properties", "Set", Some((iface, name, v.to_variant()).to_variant()), 25)
}

fn object(path: &str) -> Res<Variant> { Ok((ObjectPath::try_from(path.to_string()).map_err(|e| e.to_string())?,).to_variant()) }

/// a dictionary's value of that key
fn at(d: &Variant, key: &str) -> Option<Variant> {
    let v = d.iter().find(|e| e.child_value(0).str() == Some(key))?.child_value(1);
    // (each step down is a value itself, or one in a variant)
    if v.is_type(glib::VariantTy::VARIANT) { v.as_variant() } else { Some(v) }
}

impl Bt {
    /// the adapter and the devices from BlueZ's objects: a{oa{sa{sv}}}
    fn take(&mut self, objects: &Variant) {
        (self.adapter, self.on) = (None, false);
        let (mut devs, mut near) = (Vec::new(), Vec::new());
        for o in objects.iter() {
            let (path, faces) = (o.child_value(0).str().unwrap_or("").to_string(), o.child_value(1));
            if let (Some(a), None) = (at(&faces, ADAPTER), &self.adapter) {
                self.on = at(&a, "Powered").and_then(|v| v.get()).unwrap_or(false);
                self.adapter = Some(path.clone());
            }
            let Some(d) = at(&faces, DEVICE) else { continue };
            let text = |k: &str| at(&d, k).and_then(|v| v.get::<String>()).filter(|s| !s.is_empty());
            let yes = |k: &str| at(&d, k).and_then(|v| v.get()).unwrap_or(false);
            let (icon, kind) = kind(&text("Icon").unwrap_or_default());
            let e = Dev {
                id: path, name: text("Alias").or(text("Name")).or(text("Address")).unwrap_or("?".into()), icon, kind, addr: text("Address").unwrap_or_default(),
                conn: yes("Connected"), trusted: yes("Trusted"), battery: at(&faces, "org.bluez.Battery1").and_then(|b| at(&b, "Percentage")?.get()),
            };
            if yes("Paired") {
                devs.push(e);
            } else if text("Name").is_some() {
                // (one without a name is only noise)
                near.push((at(&d, "RSSI").and_then(|v| v.get::<i16>()).unwrap_or(-999), e));
            }
        }
        devs.sort_by_key(|e| (!e.conn, e.name.to_lowercase()));
        near.sort_by_key(|n| std::cmp::Reverse(n.0));
        (self.devs, self.near) = (devs, near.into_iter().map(|n| n.1).collect());
    }

    fn look(&mut self) {
        let none = Variant::parse(None, "@a{oa{sa{sv}}} {}");
        match call("/", "org.freedesktop.DBus.ObjectManager", "GetManagedObjects", None, 25) {
            Ok(r) => self.take(&r.child_value(0)),
            Err(_) => self.take(&none.expect("an empty dictionary")),
        }
    }

    pub fn sample() -> Bt {
        let d = |id: &str, name: &str, icon, kind, addr: &str, conn, battery| Dev { id: id.into(), name: name.into(), icon, kind, addr: addr.into(), conn, trusted: true, battery };
        Bt {
            on: true, scan_at: "20:11".into(), adapter: Some(String::new()), busy: false,
            devs: vec![d("kb", "Logitech K380", "keyboard", "Keyboard", "00:00:5E:00:53:01", true, Some(80)),
                d("hp", "Sony WH-1000XM4", "headphones", "Headset", "00:00:5E:00:53:02", false, None),
                d("pen", "Wacom Bamboo Ink", "draw", "Pen", "00:00:5E:00:53:03", false, None)],
            near: vec![d("mx", "MX Keys Mini", "keyboard", "Keyboard", "", false, None), d("jbl", "JBL Flip 5", "speaker", "Speaker", "", false, None),
                d("px", "Pixel 8", "smartphone", "Phone", "", false, None)],
        }
    }

    fn dev(&mut self, id: &str) -> Option<&mut Dev> { self.devs.iter_mut().find(|d| d.id == id) }
}

fn show(post: &Post) {
    let mut now = Bt::default();
    now.look();
    // what is going on stays: only its own thread ends it
    post.send(move |ui| ui.be.bt = Bt { busy: ui.be.bt.busy, scan_at: std::mem::take(&mut ui.be.bt.scan_at), ..now });
}

impl Backend {
    pub fn read_bt(&mut self) { self.bg(show) }

    /// a change of one device, then the list again
    fn bt_do(&mut self, failed: &'static str, f: impl FnOnce() -> Res<Variant> + Send + 'static) {
        self.bg(move |post| {
            if let Err(e) = f() {
                post.error(failed, e);
            }
            show(post);
        });
    }

    pub fn set_bt(&mut self, on: bool) {
        if self.demo {
            self.bt.on = on;
            return;
        }
        if std::mem::replace(&mut self.bt.busy, true) {
            return;
        }
        self.bg(move |post| {
            // the radio's block first, as the quick settings do it, then BlueZ
            let _ = call_on("org.blueman.Mechanism", "/org/blueman/mechanism", "org.blueman.Mechanism", "SetRfkillState", Some((on,).to_variant()), 10);
            let (mut now, half) = (Bt::default(), Duration::from_millis(500));
            for _ in 0..10 {
                now.look();
                if now.adapter.is_some() {
                    break;
                }
                sleep(half);
            }
            // the chip loads its firmware after the unblock and BlueZ refuses meanwhile: only how it ends counts
            let mut err = None;
            for _ in 0..20 {
                err = now.adapter.as_ref().and_then(|a| set(a, ADAPTER, "Powered", on).err());
                sleep(half);
                now.look();
                if now.on == on {
                    err = None;
                    break;
                }
            }
            if let Some(e) = err {
                post.error("Bluetooth", e);
            }
            post.send(move |ui| ui.be.bt = Bt { scan_at: std::mem::take(&mut ui.be.bt.scan_at), ..now });
        });
    }

    pub fn dev_connect(&mut self, id: &str, on: bool) {
        if self.demo {
            self.bt.dev(id).into_iter().for_each(|d| d.conn = on);
            return;
        }
        let id = id.to_string();
        self.bt_do(if on { "Could not connect" } else { "Could not disconnect" }, move || call(&id, DEVICE, if on { "Connect" } else { "Disconnect" }, None, 30));
    }

    pub fn dev_forget(&mut self, id: &str) {
        if self.demo {
            self.bt.devs.retain(|d| d.id != id);
            return;
        }
        let (id, a) = (id.to_string(), self.bt.adapter.clone().unwrap_or_default());
        self.bt_do("Could not forget the device", move || call(&a, ADAPTER, "RemoveDevice", Some(object(&id)?), 25));
    }

    pub fn set_trusted(&mut self, id: &str, on: bool) {
        self.bt.dev(id).into_iter().for_each(|d| d.trusted = on);
        if !self.demo {
            let id = id.to_string();
            self.bt_do("Could not change the setting", move || set(&id, DEVICE, "Trusted", on));
        }
    }

    /// looks around for 10 s, then the list is drawn once
    pub fn discover(&mut self) {
        if self.demo || std::mem::replace(&mut self.bt.busy, true) {
            return;
        }
        let known = self.bt.adapter.clone();
        self.bg(move |post| {
            // (opened as the first page: the adapter is not known yet)
            let a = known.or_else(|| { let mut b = Bt::default(); b.look(); b.adapter }).unwrap_or_default();
            if !a.is_empty() && call(&a, ADAPTER, "StartDiscovery", None, 25).is_ok() {
                sleep(Duration::from_secs(10));
                let _ = call(&a, ADAPTER, "StopDiscovery", None, 25);
            }
            show(post);
            post.send(|ui| (ui.be.bt.busy, ui.be.bt.scan_at) = (false, hhmm()));
        });
    }

    fn pair(&mut self, id: &str) {
        let id = id.to_string();
        self.bg(move |post| {
            let r = (|| {
                register(post)?;
                match call(&id, DEVICE, "Pair", None, 60) {
                    Err(e) if !e.contains("Already") => return Err(e),
                    _ => {}
                }
                // even when it was paired already: BlueZ refuses one that isn't trusted when it comes back by itself
                set(&id, DEVICE, "Trusted", true)?;
                call(&id, DEVICE, "Connect", None, 30).map(|_| ())
            })();
            show(post);
            post.send(move |ui| ui.paired(&id, r));
        });
    }
}

// ---- the agent ----

/// its thread, and the connection it is on
static LOOP: Mutex<Option<(MainContext, DBusConnection)>> = Mutex::new(None);
thread_local! {
    /// a question that waits for the person (in the agent's thread)
    static ASKED: RefCell<Option<DBusMethodInvocation>> = const { RefCell::new(None) };
}

/// starts the agent once, and tells BlueZ of it each time: that may have been restarted
fn register(post: &Post) -> Res<()> {
    let mut at = LOOP.lock().unwrap_or_else(|e| e.into_inner());
    if at.as_ref().is_none_or(|a| a.1.is_closed()) {
        let ((tx, rx), post) = (channel(), post.clone());
        std::thread::spawn(move || {
            let ctx = MainContext::new();
            let r = ctx.with_thread_default(|| -> Res<DBusConnection> {
                let (node, on) = (DBusNodeInfo::for_xml(AGENT).map_err(msg)?, bus()?);
                let face = node.lookup_interface("org.bluez.Agent1").ok_or("no agent")?;
                on.register_object(AGENT_PATH, &face).method_call(move |_, _, _, _, method, args, call| asked(&post, method, &args, call)).build().map_err(msg)?;
                Ok(on)
            }).map_err(|e| e.to_string()).and_then(|r| r);
            let ok = r.is_ok();
            let _ = tx.send(r.map(|on| (ctx.clone(), on)));
            if ok {
                MainLoop::new(Some(&ctx), false).run();
            }
        });
        *at = Some(rx.recv().map_err(|e| e.to_string())??);
    }
    let path = ObjectPath::try_from(AGENT_PATH.to_string()).map_err(|e| e.to_string())?;
    match call("/org/bluez", "org.bluez.AgentManager1", "RegisterAgent", Some((path, "KeyboardDisplay").to_variant()), 25) {
        Err(e) if !e.contains("Already") => Err(e),
        _ => Ok(()),
    }
}

fn asked(post: &Post, method: &str, args: &Variant, call: DBusMethodInvocation) {
    let id = args.iter().next().and_then(|v| v.str().map(String::from)).unwrap_or_default();
    let code = || { let n = args.child_value(1).get::<u32>().unwrap_or(0); format!("{:03} {:03}", n / 1000, n % 1000) };
    let ask = |a: Ask, code: String| post.send(move |ui| ui.agent(a, &id, code));
    match method {
        "RequestConfirmation" => {
            ask(Ask::Confirm, code());
            ASKED.set(Some(call));
            return;
        }
        "DisplayPasskey" => ask(Ask::Show, code()),
        "DisplayPinCode" => ask(Ask::Show, args.child_value(1).str().unwrap_or("").into()),
        // old devices: most take 0000
        "RequestPinCode" => return call.return_value(Some(&("0000",).to_variant())),
        "RequestPasskey" => return call.return_value(Some(&(0u32,).to_variant())),
        "Cancel" | "Release" => ASKED.set(None),
        _ => {}
    }
    call.return_value(None);
}

/// the person's answer to `Ask::Confirm`
fn answer(yes: bool) {
    if let Some((ctx, _)) = LOOP.lock().ok().and_then(|l| l.clone()) {
        ctx.invoke(move || match ASKED.take() {
            Some(c) if yes => c.return_value(None),
            Some(c) => c.return_dbus_error("org.bluez.Error.Rejected", "rejected"),
            None => {}
        });
    }
}

impl Ui {
    pub fn sheet_forget_dev(&mut self) {
        let Some(d) = self.be.bt.dev(&self.dev).cloned() else { return };
        self.sheet = Some(Sheet::new(format!("Forget {}?", d.name), "The device is unpaired. Pair it again from Add device to use it.").ok("Forget", move |ui| {
            ui.be.dev_forget(&d.id);
            ui.go("bt");
        }));
    }

    pub fn pair(&mut self, id: &str) {
        let Some(d) = self.be.bt.near.iter().find(|d| d.id == id).cloned() else { return };
        self.pairing = Some(d.id.clone());
        if self.be.demo {
            return self.agent(if d.kind == "Keyboard" { Ask::Show } else { Ask::Confirm }, id, "482 916".into());
        }
        self.sheet = Some(Sheet { on_cancel: Some(crate::blocks::act(Ui::unpair)), ..Sheet::new(format!("Pairing with {}", d.name), "Waiting for the device…") });
        self.be.pair(id);
    }

    /// the person changed their mind
    fn unpair(&mut self) {
        if let Some(id) = self.pairing.take().filter(|_| !self.be.demo) {
            answer(false);
            self.be.bg(move |_| { let _ = call(&id, DEVICE, "CancelPairing", None, 25); });
        }
    }

    pub fn sheet_pair(&mut self, name: &str, code: String, show: bool) {
        let body = if show { "Type this code on the keyboard, then press Enter." } else { "Check that the device shows the same code." };
        let s = Sheet { code: Some(code), on_cancel: Some(crate::blocks::act(Ui::unpair)), ..Sheet::new(format!("Pair with {name}?"), body) };
        // a code that is typed there needs no answer here (but for the sample's keyboard, which nobody types on)
        let sample = self.be.demo && self.pairing.is_some();
        self.sheet = Some(if show && !sample { s } else { s.ok("Pair", |ui| if ui.be.demo { ui.sample_paired() } else { answer(true) }) });
    }

    fn agent(&mut self, ask: Ask, id: &str, code: String) {
        if self.pairing.is_none() {
            // (cancelled, or the other side began: nobody here is waiting for it)
            return answer(false);
        }
        let bt = &self.be.bt;
        let name = bt.near.iter().chain(&bt.devs).find(|d| d.id == id).map_or("the device".into(), |d| d.name.clone());
        self.sheet_pair(&name, code, ask == Ask::Show);
    }

    fn sample_paired(&mut self) {
        let Some(id) = self.pairing.take() else { return };
        if let Some(i) = self.be.bt.near.iter().position(|d| d.id == id) {
            let d = self.be.bt.near.remove(i);
            self.be.bt.devs.push(Dev { conn: true, addr: format!("00:00:5E:00:53:{:02X}", 16 + i), ..d });
        }
    }

    fn paired(&mut self, id: &str, r: Res<()>) {
        // (cancelled: that it ended is no news)
        if self.pairing.take_if(|p| p == id).is_none() {
            return;
        }
        self.sheet = None;
        if self.page == "bt-add" {
            self.go("bt");
        }
        if let Err(e) = r {
            self.error("Pairing failed".into(), e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bluez_objects() {
        let v = Variant::parse(None, "@a{oa{sa{sv}}} {
            '/org/bluez': {'org.bluez.AgentManager1': {}},
            '/org/bluez/hci0': {'org.bluez.Adapter1': {'Powered': <true>}},
            '/d/1': {'org.bluez.Device1': {'Alias': <'zeta'>, 'Paired': <true>, 'Trusted': <true>, 'Icon': <'input-mouse'>}},
            '/d/2': {'org.bluez.Device1': {'Alias': <'Keys'>, 'Paired': <true>, 'Connected': <true>, 'Icon': <'input-keyboard'>, 'Address': <'00:00:5E:00:53:09'>},
                     'org.bluez.Battery1': {'Percentage': <byte 55>}},
            '/d/3': {'org.bluez.Device1': {'Alias': <'00-00-5E-00-53-0A'>, 'Address': <'00:00:5E:00:53:0A'>}},
            '/d/4': {'org.bluez.Device1': {'Name': <'far'>, 'RSSI': <int16 -80>}},
            '/d/5': {'org.bluez.Device1': {'Name': <'close'>, 'RSSI': <int16 -40>}}}").unwrap();
        let mut b = Bt::default();
        b.take(&v);
        assert_eq!((b.on, b.adapter.as_deref()), (true, Some("/org/bluez/hci0")));
        assert_eq!(b.devs.iter().map(|d| (d.name.as_str(), d.icon, d.conn, d.battery)).collect::<Vec<_>>(), [("Keys", "keyboard", true, Some(55)), ("zeta", "mouse", false, None)]);
        assert_eq!(b.near.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["close", "far"], "without a name: not shown");
    }

    #[test]
    fn a_failed_pairing_says_so() {
        let mut u = Ui::new(Backend::new(true), "white");
        u.go("bt-add");
        u.pairing = Some("mx".into());
        u.sheet_pair("MX Keys Mini", "1".into(), true);
        u.paired("mx", Err("Authentication Failed".into()));
        assert_eq!((u.page.as_str(), u.sheet.as_ref().map(|s| s.title.as_str())), ("bt", Some("Pairing failed")));
        // cancelled: no message
        u.pairing = Some("mx".into());
        u.sheet_pair("MX Keys Mini", "1".into(), true);
        u.close_sheet();
        u.paired("mx", Err("Authentication Canceled".into()));
        assert!(u.sheet.is_none());
    }
}
