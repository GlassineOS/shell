// SPDX-License-Identifier: GPL-2.0-or-later
//! Text input: tells the input method (the on-screen keyboard, or one for another script) about the
//! field that is typed in, and takes what it composes. Without one the keys do it all.
use crate::{App, Compose, Field, Purpose, State};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::wp::text_input::zv3::client::{
    zwp_text_input_manager_v3::ZwpTextInputManagerV3,
    zwp_text_input_v3::{self as ti, ChangeCause, ContentHint, ContentPurpose, ZwpTextInputV3},
};

pub(crate) struct TextInput {
    pub manager: Option<ZwpTextInputManagerV3>,
    pub input: Option<ZwpTextInputV3>,
    /// the window has the input method's focus
    here: bool,
    /// the field as the input method knows it
    told: Option<Field>,
    commits: u32,
    /// what comes until `done`: characters to take away, a text, what is still composed
    delete: usize,
    text: Option<String>,
    preedit: String,
}

/// The end of a text, as much as the protocol takes.
fn tail(s: &str) -> &str {
    let mut i = s.len().saturating_sub(4000);
    while !s.is_char_boundary(i) {
        i += 1;
    }
    &s[i..]
}

impl TextInput {
    pub fn new(manager: Option<ZwpTextInputManagerV3>) -> TextInput {
        TextInput { manager, input: None, here: false, told: None, commits: 0, delete: 0, text: None, preedit: String::new() }
    }

    /// says what changed about the field
    pub fn tell(&mut self, field: Option<Field>, cause: ChangeCause) {
        let Some(i) = self.input.as_ref().filter(|_| self.here && field != self.told) else { return };
        match &field {
            Some(f) => {
                if self.told.as_ref().map(|t| (t.id, t.purpose)) != Some((f.id, f.purpose)) {
                    i.enable();
                    let private = ContentHint::HiddenText | ContentHint::SensitiveData;
                    let (hint, purpose) = match f.purpose {
                        Purpose::Normal => (ContentHint::None, ContentPurpose::Normal),
                        Purpose::Url => (ContentHint::Lowercase, ContentPurpose::Url),
                        Purpose::User => (ContentHint::Lowercase, ContentPurpose::Normal),
                        Purpose::Password => (private, ContentPurpose::Password),
                    };
                    i.set_content_type(hint, purpose);
                }
                // of a password nothing is given out
                if f.purpose != Purpose::Password {
                    let s = tail(&f.text);
                    i.set_surrounding_text(s.into(), s.len() as i32, s.len() as i32);
                    i.set_text_change_cause(cause);
                }
            }
            None => i.disable(),
        }
        i.commit();
        self.commits = self.commits.wrapping_add(1);
        self.told = field;
    }
}

impl<A: App + 'static> State<A> {
    pub(crate) fn tell_field(&mut self) { self.text.tell(self.app.field(), ChangeCause::Other) }
}

impl<A: App + 'static> Dispatch<ZwpTextInputV3, ()> for State<A> {
    fn event(s: &mut Self, _: &ZwpTextInputV3, e: ti::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            ti::Event::Enter { .. } => {
                (s.text.here, s.text.told) = (true, None);
                s.tell_field();
            }
            ti::Event::Leave { .. } => {
                s.text.tell(None, ChangeCause::Other);
                (s.text.here, s.text.told) = (false, None);
                if s.app.compose(Compose { delete: 0, text: String::new(), preedit: String::new() }) {
                    s.redraw();
                }
            }
            ti::Event::PreeditString { text, .. } => s.text.preedit = text.unwrap_or_default(),
            ti::Event::CommitString { text } => s.text.text = text,
            ti::Event::DeleteSurroundingText { before_length, .. } => {
                // bytes before the caret, which is at the end; of a password only their number is known
                let t = s.app.field().map(|f| f.text).unwrap_or_default();
                let from = t.len().saturating_sub(before_length as usize);
                s.text.delete = t.char_indices().filter(|c| c.0 >= from).count();
            }
            ti::Event::Done { serial } => {
                let c = Compose { delete: std::mem::take(&mut s.text.delete), text: s.text.text.take().unwrap_or_default(), preedit: std::mem::take(&mut s.text.preedit) };
                if s.text.told.is_some() && s.app.compose(c) {
                    s.redraw();
                }
                // (an answer to an older state: the one to the newest is still to come)
                if serial == s.text.commits {
                    s.text.tell(s.app.field(), ChangeCause::InputMethod);
                }
            }
            _ => {}
        }
    }
}
wayland_client::delegate_noop!(@<A: App + 'static> State<A>: ignore ZwpTextInputManagerV3);

#[cfg(test)]
mod tests {
    #[test]
    fn the_end_of_a_long_text() {
        assert_eq!(super::tail("abc"), "abc");
        let l = "ä".repeat(3000) + "x";
        assert_eq!(super::tail(&l).len(), 3999);
    }
}
