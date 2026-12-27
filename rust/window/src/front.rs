// SPDX-License-Identifier: GPL-2.0-or-later
//! Coming forward (xdg-activation), with the token of the program that asks.
use crate::{App, State};
use smithay_client_toolkit::shell::WaylandSurface;
use wayland_client::delegate_noop;
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;

pub(crate) struct Front(Option<XdgActivationV1>);

impl Front { pub fn new(a: Option<XdgActivationV1>) -> Front { Front(a) } }

impl<A: App + 'static> State<A> {
    /// (a window that isn't shown yet can't)
    pub(crate) fn come_forward(&mut self) {
        if let (Some(a), true) = (&self.front.0, self.shown.is_some()) {
            if let Some(t) = self.app.raise() {
                a.activate(t, self.window.wl_surface());
            }
        }
    }
}
delegate_noop!(@<A: App + 'static> State<A>: ignore XdgActivationV1);
