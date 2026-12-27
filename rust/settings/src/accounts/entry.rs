// SPDX-License-Identifier: GPL-2.0-or-later
//! An entry as text: iCalendar and vCard, for the page that compares two versions.
use crate::sys::at;
use gio::glib::DateTime;
use glassine_text::{m, tr};
use std::collections::HashMap;

/// "today at 20:11", "on 3 Dec at 9:00"
pub fn ago_when(t: i64) -> String {
    let day = |t| crate::sys::at(t, "%Y%m%d");
    crate::sys::at(Some(t), if day(Some(t)) == day(None) { tr!("today at %H:%M") } else { tr!("on %-d %b at %H:%M") })
}

fn unescape(v: &str) -> String {
    let (mut out, mut it) = (String::new(), v.chars());
    while let Some(c) = it.next() {
        match (c, if c == '\\' { it.next() } else { None }) {
            (_, Some('n' | 'N')) => out.push('\n'),
            (_, Some(e @ (',' | ';' | '\\'))) => out.push(e),
            (c, Some(e)) => out.extend([c, e]),
            (c, None) => out.push(c),
        }
    }
    out
}

/// 20261130T100000Z, or a day alone
fn moment(v: &str) -> Option<DateTime> {
    let n = |r: std::ops::Range<usize>| v.get(r).and_then(|s| s.parse::<i32>().ok());
    let time = if v.len() == 8 { (0, 0, 0) } else { (n(9..11)?, n(11..13)?, n(13..15)?) };
    DateTime::from_utc(n(0..4)?, n(4..6)?, n(6..8)?, time.0, time.1, time.2 as f64).ok()
}

fn shown(v: &str) -> String {
    let v = v.trim();
    let f = if v.len() == 8 { tr!("%a %-d %b %Y") } else { tr!("%a %-d %b %Y · %H:%M") };
    let format = |t: DateTime| {
        // (the names from local noon of that day: the same day of the calendar in every time zone)
        let noon = DateTime::from_local(t.year(), t.month(), t.day_of_month(), 12, 0, 0.0).ok()?.to_unix();
        t.format(&f.replace("%a", &at(Some(noon), "%a")).replace("%b", &at(Some(noon), "%b"))).ok()
    };
    match moment(v).and_then(format) { Some(s) => format!("{s}{}", if v.ends_with('Z') { " UTC" } else { "" }), None => v.into() }
}

/// an entry's lines, its title first, and when it was changed (0: it doesn't say)
pub fn item_text(text: &str) -> (Vec<String>, i64) {
    let text = text.replace("\r\n", "\n").replace("\n ", "").replace("\n\t", "");
    let mut props: HashMap<String, String> = HashMap::new();
    let mut inside: Option<String> = None;
    for l in text.lines() {
        let u = l.to_uppercase();
        match &inside {
            None => inside = u.strip_prefix("BEGIN:").filter(|k| matches!(*k, "VEVENT" | "VTODO" | "VJOURNAL" | "VCARD")).map(String::from),
            Some(k) if u.strip_prefix("END:") == Some(k) => break,
            Some(_) => if let Some((k, v)) = l.split_once(':') {
                props.entry(k.split(';').next().unwrap_or(k).to_uppercase()).or_insert_with(|| unescape(v));
            }
        }
    }
    let get = |k: &str| props.get(k).filter(|v| !v.is_empty());
    let mut l = vec![get("SUMMARY").or(get("FN")).map_or(tr!("(no title)"), |s| s).to_string()];
    if let Some(from) = get("DTSTART") {
        let to = match get("DTEND") {
            Some(e) if e.len() > 12 && e.get(..8) == from.get(..8) => format!(" – {}:{}", &e[9..11], &e[11..13]),
            Some(e) => format!(" – {}", shown(e)),
            None => String::new(),
        };
        l.push(shown(from) + &to);
    }
    l.extend(get("DUE").map(|d| tr!("Due {when}", when = shown(d))));
    for (k, name) in [("LOCATION", m!("Place")), ("ORG", m!("Organisation")), ("EMAIL", m!("Email")), ("TEL", m!("Phone")), ("DESCRIPTION", m!("Notes")), ("NOTE", m!("Notes"))] {
        l.extend(get(k).map(|v| format!("{}: {v}", glassine_text::tr(name))));
    }
    let t = ["LAST-MODIFIED", "DTSTAMP", "REV"].iter().filter_map(|k| get(k)).find_map(|v| moment(v)).map_or(0, |t| t.to_unix());
    (l, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_and_a_card() {
        let (l, t) = item_text("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:team call\\, room\r\n  3\r\nDTSTART;TZID=Europe/Berlin:20261130T100000\r\nDTEND:20261130T103000\r\nDESCRIPTION:a\\nb\r\nDTSTAMP:19700102T000000Z\r\nBEGIN:VALARM\r\nEND:VALARM\r\nEND:VEVENT\r\n");
        assert_eq!(l, ["team call, room 3", "Mon 30 Nov 2026 · 10:00 – 10:30", "Notes: a\nb"]);
        assert_eq!(t, 86400);
        assert_eq!(item_text("BEGIN:VCARD\nFN:Ada\nTEL;TYPE=cell:555\nEND:VCARD").0, ["Ada", "Phone: 555"]);
        assert_eq!(item_text("").0, ["(no title)"]);
        assert_eq!((shown("20261130"), shown("20261130T100000Z"), shown("soon")), ("Mon 30 Nov 2026".into(), "Mon 30 Nov 2026 · 10:00 UTC".into(), "soon".into()));
    }
}
