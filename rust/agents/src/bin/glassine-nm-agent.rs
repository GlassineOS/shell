// SPDX-License-Identifier: GPL-2.0-or-later
//! glassine-nm-agent: NetworkManager's secret agent for the session. Without one, a network whose
//! password NetworkManager needs (the router has a new one, an 802.1X login) fails without a word.
//!
//! It asks nothing itself and keeps no request: when NetworkManager may ask the person, it answers
//! "no secrets" at once and shows one notice for that network. A tap on it opens Settings on the
//! network's password page, whose Connect stores the new secret and connects. Other requests (VPN,
//! tries in the background) get "no secrets" and no notice.
//!
//!   glassine-nm-agent [-v]     (the session starts it, and again when it ends)
//! For tests: GLASSINE_NM_BUS=session (a stand-in on the session bus), GLASSINE_SETTINGS (the command).
use gio::glib::{self, prelude::*, Variant};
use gio::{BusNameWatcherFlags, BusType, Cancellable, DBusCallFlags, DBusError, DBusNodeInfo};
use glassine_agents::{env, follow, follow_language, log, open_settings, session, show, Notice};
use glassine_text::tr;
use std::cell::RefCell;
use std::rc::Rc;

const NM: &str = "org.freedesktop.NetworkManager";
const NO_SECRETS: &str = "org.freedesktop.NetworkManager.SecretAgent.NoSecrets";
const MAY_ASK: u32 = 1;
const REFUSED: u32 = 2;
const XML: &str = "<node><interface name='org.freedesktop.NetworkManager.SecretAgent'>
<method name='GetSecrets'><arg type='a{sa{sv}}' direction='in'/><arg type='o' direction='in'/><arg type='s' direction='in'/>
 <arg type='as' direction='in'/><arg type='u' direction='in'/><arg type='a{sa{sv}}' direction='out'/></method>
<method name='CancelGetSecrets'><arg type='o' direction='in'/><arg type='s' direction='in'/></method>
<method name='SaveSecrets'><arg type='a{sa{sv}}' direction='in'/><arg type='o' direction='in'/></method>
<method name='DeleteSecrets'><arg type='a{sa{sv}}' direction='in'/><arg type='o' direction='in'/></method>
</interface></node>";

/// a notice on the screen
struct Shown { id: u32, uuid: String, ssid: String, login: bool }

/// the network of a request that the person can answer: (uuid, ssid, is it a login?)
fn asked(v: &Variant) -> Option<(String, String, bool)> {
    let (con, setting, flags) = (v.child_value(0), v.child_value(2), v.child_value(4).get::<u32>()?);
    let get = |section: &str, key: &str| {
        let s = con.iter().find(|e| e.child_value(0).str() == Some(section))?.child_value(1);
        let e = s.iter().find(|e| e.child_value(0).str() == Some(key))?;
        e.child_value(1).as_variant()
    };
    let text = |s: &str, k: &str| get(s, k).and_then(|v| v.str().map(String::from)).unwrap_or_default();
    let ssid = String::from_utf8_lossy(&get("802-11-wireless", "ssid")?.get::<Vec<u8>>()?).into_owned();
    let setting = setting.str()?;
    log(format!("GetSecrets {} setting={setting} flags={flags:#x}", text("connection", "id")));
    let wifi = text("connection", "type") == "802-11-wireless" && matches!(setting, "802-11-wireless-security" | "802-1x");
    let login = setting == "802-1x" || matches!(text("802-11-wireless-security", "key-mgmt").as_str(), "wpa-eap" | "wpa-eap-suite-b-192");
    (wifi && !ssid.is_empty() && flags & MAY_ASK != 0).then(|| (text("connection", "uuid"), ssid, login))
}

fn main() {
    glassine_text::init();
    let ses = session();
    let kind = if env("GLASSINE_NM_BUS", "") == "session" { BusType::Session } else { BusType::System };
    let bus = gio::bus_get_sync(kind, Cancellable::NONE).unwrap_or_else(|e| {
        eprintln!("glassine-nm-agent: {}", e.message());
        std::process::exit(1)
    });
    let shown: Rc<RefCell<Vec<Shown>>> = Rc::default();
    let owner: Rc<RefCell<String>> = Rc::default();

    let (s, o, b) = (shown.clone(), owner.clone(), ses.clone());
    let node = DBusNodeInfo::for_xml(XML).ok().and_then(|n| n.lookup_interface("org.freedesktop.NetworkManager.SecretAgent"));
    let Some(node) = node else { return };
    let object = bus.register_object("/org/freedesktop/NetworkManager/SecretAgent", &node).method_call(move |_, sender, _, _, method, v, inv| {
        // only NetworkManager asks us anything
        if sender != Some(o.borrow().as_str()) {
            return inv.return_error(DBusError::AccessDenied, "not NetworkManager");
        }
        if method != "GetSecrets" {
            return inv.return_value(None); // nothing is stored, nothing waits
        }
        inv.return_dbus_error(NO_SECRETS, "glassine-nm-agent never answers; its notice leads to Settings");
        let Some((uuid, ssid, login)) = asked(&v).filter(|a| !s.borrow().iter().any(|n| n.uuid == a.0)) else { return };
        let refused = v.child_value(4).get::<u32>().unwrap_or(0) & REFUSED != 0;
        follow_language();
        let (title, body) = if login {
            (tr!("{network} needs your login", network = ssid), tr!("Tap to enter the user name and password."))
        } else if refused {
            (tr!("{network} refused the password", network = ssid), tr!("Tap to enter the new one."))
        } else {
            (tr!("{network} needs its password", network = ssid), tr!("Tap to enter it."))
        };
        match show(&b, &Notice { app: "Wi-Fi", icon: "network-wireless-symbolic", title: &title, body, tap: tr!("Enter password") }) {
            Ok(id) => {
                log(format!("notice {id} for {ssid}"));
                s.borrow_mut().push(Shown { id, uuid, ssid, login });
            }
            Err(e) => log(format!("no notice: {}", e.message())),
        }
    }).build();
    if let Err(e) = object {
        eprintln!("glassine-nm-agent: {}", e.message());
        std::process::exit(1);
    }
    follow(&ses, move |id, tapped| {
        let at = shown.borrow().iter().position(|n| n.id == id);
        let Some(n) = at.map(|i| shown.borrow_mut().remove(i)).filter(|_| tapped) else { return };
        let mut args = vec!["wifi-ask", &n.ssid];
        args.extend(n.login.then_some("--eap"));
        if !n.uuid.is_empty() {
            args.extend(["--uuid", &n.uuid]);
        }
        log(format!("open {args:?}"));
        open_settings(&args);
    });
    // it registers each time NetworkManager comes
    let gone = owner.clone();
    let _watch = gio::bus_watch_name_on_connection(&bus, NM, BusNameWatcherFlags::NONE, move |bus, _, name| {
        owner.replace(name.into());
        let r = bus.call_sync(Some(NM), "/org/freedesktop/NetworkManager/AgentManager", "org.freedesktop.NetworkManager.AgentManager", "RegisterWithCapabilities",
            Some(&("org.glassine.nm-agent", 0u32).to_variant()), None, DBusCallFlags::NONE, 10_000, Cancellable::NONE);
        log(r.map_or_else(|e| format!("not registered: {}", e.message()), |_| format!("registered with {name}")));
    }, move |_, _| {
        gone.replace(String::new());
        log("NetworkManager gone");
    });
    glib::MainLoop::new(None, false).run();
}
