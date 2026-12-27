// SPDX-License-Identifier: GPL-2.0-or-later
//! The calendar and contacts service speaks English; its sentences in the device's language. One
//! that isn't here (a newer service's) is shown as it came.
use glassine_text::{fill, m, tr};

const SAID: [&str; 53] = [
    // an account's status
    m!("Synced just now"), m!("Synced {n} minute ago"), m!("Synced {n} minutes ago"), m!("Synced {n} hour ago"), m!("Synced {n} hours ago"),
    m!("Synced {n} day ago"), m!("Synced {n} days ago"), m!("Syncing…"), m!("Syncing… {done} of {total}"), m!("Not synced yet"),
    m!("Sign in again"), m!("The server's certificate changed"), m!("Paused"), m!("Offline: nothing waiting"), m!("Offline: {n} change waiting"),
    m!("Offline: {n} changes waiting"), m!("Can't reach {host}. Trying again later."), m!("Syncing with {host} didn't work. Trying again later."),
    m!("{n} entry was changed in two places"), m!("{n} entries were changed in two places"), m!("{n} entry wasn't accepted: {why}"),
    m!("{n} entries weren't accepted: {why}"),
    // why an entry wasn't accepted
    m!("too large"), m!("the server's storage is full"), m!("this calendar doesn't take this kind of entry"), m!("the server says they aren't valid"),
    m!("the server refused them"), m!("for several reasons"),
    m!("This server doesn't keep app data, such as handwriting, so other devices syncing with it won't get it."),
    m!("A calendar or address book was removed on the server; its entries stay on this device."),
    // adding an account
    m!("This address isn't encrypted (http). Only https addresses can be used."), m!("That isn't an address. Type the server's address, such as example.org."),
    m!("Type the user name and the password."), m!("Turn on at least one calendar or address book."), m!("The account couldn't be added: {why}."),
    m!("Can't reach {host}."), m!("No calendar or contacts service was found at this address. Type the service's full address."),
    m!("Something went wrong: {why}."), m!("An app password is better than your main password, where your provider offers one."),
    m!("This doesn't look like a Nextcloud server. Choose “Other server” for other servers."), m!("Nobody signed in within 20 minutes."),
    m!("The server refused the app password it gave."), m!("The server refused the sign-in. Check the user name and the password."),
    m!("This account is already there."), m!("This account has no calendars or address books."),
    // a change, a file
    m!("There's no such account."), m!("The name can't be empty."), m!("That collection doesn't take this kind of entry."),
    m!("That version isn't kept any more."), m!("The file holds no entries."), m!("The file can't be read: {why}."),
    m!("The file isn't an iCalendar or vCard file (not UTF-8 text)."), m!("The file isn't an iCalendar or vCard file ({why})."),
];

/// what stands in the sentence's gaps, when it is this one
fn gaps<'a>(form: &'static str, said: &'a str) -> Option<Vec<(&'static str, &'a str)>> {
    let mut l = vec![];
    let (mut form, mut said) = (form, said);
    while let Some((head, rest)) = form.split_once('{') {
        let (name, tail) = rest.split_once('}')?;
        said = said.strip_prefix(head)?;
        let next = tail.split('{').next()?;
        let end = if next.is_empty() { said.len() } else if next.len() == tail.len() { said.len().checked_sub(next.len())? } else { said.find(next)? };
        let v = said.get(..end)?;
        if v.is_empty() || (matches!(name, "n" | "done" | "total") && !v.bytes().all(|b| b.is_ascii_digit())) {
            return None;
        }
        l.push((name, v));
        (form, said) = (tail, &said[end..]);
    }
    (form == said).then_some(l)
}

pub fn said(s: &str) -> String {
    // (the sentences without a gap first: "just now" is not a time)
    if let Some(t) = SAID.iter().find(|t| **t == s) {
        return tr(t).into();
    }
    let Some((form, l)) = SAID.iter().filter(|f| f.contains('{')).find_map(|f| Some((f, gaps(f, s)?))) else { return s.into() };
    let l: Vec<(&str, String)> = l.into_iter().map(|(k, v)| (k, if k == "why" { said(v) } else { v.into() })).collect();
    fill(tr(form), &l.iter().map(|(k, v)| (*k, v as &dyn std::fmt::Display)).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_services_sentences() {
        assert_eq!(gaps("Synced {n} minutes ago", "Synced 12 minutes ago"), Some(vec![("n", "12")]));
        assert_eq!(gaps("Syncing… {done} of {total}", "Syncing… 3 of 40"), Some(vec![("done", "3"), ("total", "40")]));
        assert_eq!(gaps("{n} entries weren't accepted: {why}", "2 entries weren't accepted: too large"), Some(vec![("n", "2"), ("why", "too large")]));
        assert_eq!(gaps("Can't reach {host}.", "Can't reach a.example.org."), Some(vec![("host", "a.example.org")]));
        for no in ["Synced a few minutes ago", "Synced  minutes ago", "12 minutes ago", "Synced 12 minutes ago.", "", "Can't reach ."] {
            assert!(SAID.iter().all(|f| *f == no || gaps(f, no).is_none()), "{no}");
        }
        // in English everything is as it came
        for s in ["Synced 5 minutes ago", "Something went wrong: {x} é.", "A newer service's words"] {
            assert_eq!(said(s), s);
        }
    }
}
