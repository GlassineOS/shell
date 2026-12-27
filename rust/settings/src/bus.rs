// SPDX-License-Identifier: GPL-2.0-or-later
//! D-Bus: the two buses, and one thread with GLib's main loop for what comes back later: answers,
//! signals, calls to this program.
use gio::glib::{self, prelude::*, variant::ObjectPath, MainContext, MainLoop, Variant, VariantTy};
use gio::{BusType, Cancellable, DBusCallFlags, DBusConnection};
use serde_json::Value;
use std::sync::{Mutex, OnceLock};

pub type Res<T> = Result<T, String>;

/// A connection is held on to: it would close with its last user, and the names and objects on it with it.
pub fn connect(kind: BusType) -> Result<DBusConnection, glib::Error> {
    static BUSES: [Mutex<Option<DBusConnection>>; 2] = [const { Mutex::new(None) }; 2];
    let mut at = BUSES[usize::from(kind == BusType::Session)].lock().unwrap_or_else(|e| e.into_inner());
    if let Some(b) = at.as_ref().filter(|b| !b.is_closed()) {
        return Ok(b.clone());
    }
    let b = gio::bus_get_sync(kind, Cancellable::NONE)?;
    b.set_exit_on_close(false);
    Ok(at.insert(b).clone())
}
pub fn system() -> Res<DBusConnection> { connect(BusType::System).map_err(msg) }
pub fn session() -> Result<DBusConnection, glib::Error> { connect(BusType::Session) }

/// runs `f` in the loop's thread
pub fn on_loop(f: impl FnOnce() + Send + 'static) {
    static LOOP: OnceLock<MainContext> = OnceLock::new();
    LOOP.get_or_init(|| {
        let ctx = MainContext::new();
        let c = ctx.clone();
        std::thread::spawn(move || c.with_thread_default(|| MainLoop::new(Some(&c), false).run()));
        ctx
    }).invoke(f);
}

/// the message without the error's name
pub fn msg(e: glib::Error) -> String {
    let m = e.message();
    if m.starts_with("GDBus.Error") { m.splitn(3, ':').nth(2).unwrap_or(m).trim().into() } else { m.into() }
}

/// a call on the system bus that is waited for (in a thread)
pub fn call(dest: &str, path: &str, iface: &str, method: &str, args: Option<Variant>, secs: i32) -> Res<Variant> {
    system()?.call_sync(Some(dest), path, iface, method, args.as_ref(), None, DBusCallFlags::NONE, secs * 1000, Cancellable::NONE).map_err(msg)
}

pub fn object(path: &str) -> Res<ObjectPath> { ObjectPath::try_from(path.to_string()).map_err(|e| e.to_string()) }

/// a value as JSON: a tuple is an array, a whole number is one whatever its type
pub fn json(v: &Variant) -> Value {
    let t = v.type_();
    if t.is_variant() {
        return v.as_variant().map_or(Value::Null, |v| json(&v));
    }
    if t.is_array() && t.element().is_dict_entry() {
        return v.iter().map(|e| (match json(&e.child_value(0)) { Value::String(s) => s, k => k.to_string() }, json(&e.child_value(1)))).collect::<serde_json::Map<_, _>>().into();
    }
    if v.is_container() {
        return v.iter().map(|v| json(&v)).collect();
    }
    if let Some(s) = v.str() {
        return s.into();
    }
    let int = v.get::<i32>().map(i64::from).or(v.get::<i64>()).or(v.get::<u32>().map(i64::from)).or(v.get::<u64>().and_then(|n| n.try_into().ok()))
        .or(v.get::<i16>().map(i64::from)).or(v.get::<u16>().map(i64::from)).or(v.get::<u8>().map(i64::from))
        .or(v.get::<f64>().filter(|f| f.fract() == 0.0).map(|f| f as i64));
    int.map(Value::from).or(v.get::<bool>().map(Value::from)).or(v.get::<f64>().map(Value::from)).unwrap_or(Value::Null)
}

/// a call's arguments from a JSON array: text, yes or no, a list of texts, texts by name
pub fn args(a: &Value) -> Option<Variant> {
    let one = |v: &Value| match v {
        Value::Bool(b) => b.to_variant(),
        Value::Array(l) => l.iter().map(|s| s.as_str().unwrap_or("")).collect::<Vec<_>>().to_variant(),
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect::<std::collections::BTreeMap<_, _>>().to_variant(),
        v => v.as_str().unwrap_or("").to_variant(),
    };
    a.as_array().filter(|a| !a.is_empty()).map(|a| Variant::tuple_from_iter(a.iter().map(one)))
}

/// is it a dictionary's value, itself or in a variant?
pub fn at(d: &Variant, key: &str) -> Option<Variant> {
    let v = d.iter().find(|e| e.child_value(0).str() == Some(key))?.child_value(1);
    if v.is_type(VariantTy::VARIANT) { v.as_variant() } else { Some(v) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn values() {
        let v = Variant::parse(None, "('x', @a{sv} {'n': <uint64 3>, 'l': <['a', 'b']>, 'on': <true>, 't': <12.0>, 'd': <{'k': 'v'}>}, @aa{sv} [])").unwrap();
        assert_eq!(super::json(&v), json!(["x", {"n": 3, "l": ["a", "b"], "on": true, "t": 12, "d": {"k": "v"}}, []]));
        let a = args(&json!([["a"], {"k": "v"}, true, "s"])).unwrap();
        assert_eq!(a.type_().as_str(), "(asa{ss}bs)");
        assert_eq!(args(&json!([[], {}])).unwrap().type_().as_str(), "(asa{ss})");
        assert!(args(&json!([])).is_none());
    }
}
