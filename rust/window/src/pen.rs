// SPDX-License-Identifier: GPL-2.0-or-later
//! The pen (tablet-v2: its place and pressure), and the area it writes in (glassine_ink_v1, from
//! src/wayland/protocols: the panel shows a stroke there before the program has drawn it).
use crate::{App, State};
use smithay_client_toolkit::shell::WaylandSurface;
use wayland_client::protocol::{wl_seat::WlSeat, wl_surface::WlSurface};
use wayland_client::{delegate_noop, event_created_child, Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::wp::tablet::zv2::client::{
    zwp_tablet_manager_v2::ZwpTabletManagerV2,
    zwp_tablet_pad_dial_v2::ZwpTabletPadDialV2,
    zwp_tablet_pad_group_v2::{self, ZwpTabletPadGroupV2},
    zwp_tablet_pad_ring_v2::ZwpTabletPadRingV2,
    zwp_tablet_pad_strip_v2::ZwpTabletPadStripV2,
    zwp_tablet_pad_v2::{self, ZwpTabletPadV2},
    zwp_tablet_seat_v2::{self, ZwpTabletSeatV2},
    zwp_tablet_tool_v2::{self, ZwpTabletToolV2},
    zwp_tablet_v2::ZwpTabletV2,
};

#[allow(non_upper_case_globals, non_camel_case_types, unused, clippy::all, missing_docs)]
mod ink {
    use wayland_client;
    use wayland_client::protocol::*;
    pub mod __interfaces {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("../../src/wayland/protocols/glassine-ink-v1.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("../../src/wayland/protocols/glassine-ink-v1.xml");
}
pub(crate) use ink::{glassine_ink_manager_v1::GlassineInkManagerV1, glassine_ink_surface_v1::GlassineInkSurfaceV1};

/// The pen, as its events come in; they count together at `frame`.
#[derive(Default)]
pub(crate) struct Tool {
    /// over the window
    here: bool,
    at: (f64, f64),
    /// 0..1; None: it reports none
    pressure: Option<f64>,
    tip: Option<bool>,
    moved: bool,
}

pub(crate) struct Tablets { manager: Option<ZwpTabletManagerV2>, seat: Option<ZwpTabletSeatV2>, pub tool: Tool }

impl Tablets {
    pub fn new(manager: Option<ZwpTabletManagerV2>) -> Tablets { Tablets { manager, seat: None, tool: Tool::default() } }
    pub fn seat<A: App + 'static>(&mut self, seat: &WlSeat, qh: &QueueHandle<State<A>>) {
        if let (Some(m), None) = (&self.manager, &self.seat) {
            self.seat = Some(m.get_tablet_seat(seat, qh, ()));
        }
    }
}

/// where the pen writes in the window
pub(crate) struct InkArea { surface: Option<GlassineInkSurfaceV1>, last: Option<(i32, i32, i32, i32)> }

impl InkArea {
    pub fn new<A: App + 'static>(m: Option<GlassineInkManagerV1>, s: &WlSurface, qh: &QueueHandle<State<A>>) -> InkArea {
        InkArea { surface: m.map(|m| m.get_ink_surface(s, qh, ())), last: None }
    }
}

impl InkArea {
    /// says that the next commit is a new page
    pub fn page(&self) {
        if let Some(s) = self.surface.as_ref().filter(|s| s.version() >= 4) {
            s.set_content(ink::glassine_ink_surface_v1::Content::Page);
        }
    }
}

impl<A: App + 'static> State<A> {
    /// Tells the compositor of a new area. A window that never had one is left alone; one that has
    /// none any more says so.
    pub(crate) fn sync_ink_area(&mut self) {
        let now = self.app.ink_area().map(|(x, y, w, h)| (x.round() as i32, y.round() as i32, w.round() as i32, h.round() as i32));
        if now == self.ink.last {
            return;
        }
        self.ink.last = now;
        if let (Some(s), Ok(region)) = (&self.ink.surface, smithay_client_toolkit::compositor::Region::new(&self.compositor)) {
            if let Some((x, y, w, h)) = now {
                region.add(x, y, w, h);
            }
            s.set_areas(Some(region.wl_region()));
        }
    }

    /// does a stroke that starts here write?
    pub(crate) fn writes_at(&self, p: (f64, f64)) -> bool {
        self.app.ink_area().is_some_and(|(x, y, w, h)| x <= p.0 && p.0 < x + w && y <= p.1 && p.1 < y + h)
    }

    fn pen_frame(&mut self) {
        const PEN: i32 = -2;
        let t = &mut self.tablets.tool;
        let (tip, moved, at, pressure) = (t.tip.take(), std::mem::take(&mut t.moved), t.at, t.pressure.unwrap_or(1.0));
        match tip {
            Some(true) => self.down_with(PEN, at, Some(pressure)),
            Some(false) => self.up(PEN),
            None if moved => self.moved_with(PEN, at, pressure),
            None => {}
        }
    }
}

impl<A: App + 'static> Dispatch<ZwpTabletToolV2, ()> for State<A> {
    fn event(s: &mut Self, tool: &ZwpTabletToolV2, e: zwp_tablet_tool_v2::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        use zwp_tablet_tool_v2::Event::*;
        let t = &mut s.tablets.tool;
        match e {
            ProximityIn { surface, .. } => *t = Tool { here: &surface == s.window.wl_surface(), ..Tool::default() },
            // (lifted out of reach with its tip down: the stroke ends)
            ProximityOut => (t.tip, t.moved) = (Some(false), false),
            Motion { x, y } => (t.at, t.moved) = ((x, y), true),
            Pressure { pressure } => (t.pressure, t.moved) = (Some(pressure as f64 / 65535.0), true),
            Down { serial } => {
                t.tip = Some(true);
                s.serial = serial;
            }
            Up => t.tip = Some(false),
            Frame { .. } if t.here => s.pen_frame(),
            Removed => tool.destroy(),
            _ => {}
        }
    }
}

impl<A: App + 'static> Dispatch<ZwpTabletSeatV2, ()> for State<A> {
    fn event(_: &mut Self, _: &ZwpTabletSeatV2, _: zwp_tablet_seat_v2::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    event_created_child!(State<A>, ZwpTabletSeatV2, [
        zwp_tablet_seat_v2::EVT_TABLET_ADDED_OPCODE => (ZwpTabletV2, ()),
        zwp_tablet_seat_v2::EVT_TOOL_ADDED_OPCODE => (ZwpTabletToolV2, ()),
        zwp_tablet_seat_v2::EVT_PAD_ADDED_OPCODE => (ZwpTabletPadV2, ()),
    ]);
}
// (the buttons beside a drawing tablet: not used, but they are announced)
impl<A: App + 'static> Dispatch<ZwpTabletPadV2, ()> for State<A> {
    fn event(_: &mut Self, _: &ZwpTabletPadV2, _: zwp_tablet_pad_v2::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    event_created_child!(State<A>, ZwpTabletPadV2, [zwp_tablet_pad_v2::EVT_GROUP_OPCODE => (ZwpTabletPadGroupV2, ())]);
}
impl<A: App + 'static> Dispatch<ZwpTabletPadGroupV2, ()> for State<A> {
    fn event(_: &mut Self, _: &ZwpTabletPadGroupV2, _: zwp_tablet_pad_group_v2::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    event_created_child!(State<A>, ZwpTabletPadGroupV2, [
        zwp_tablet_pad_group_v2::EVT_RING_OPCODE => (ZwpTabletPadRingV2, ()),
        zwp_tablet_pad_group_v2::EVT_STRIP_OPCODE => (ZwpTabletPadStripV2, ()),
        zwp_tablet_pad_group_v2::EVT_DIAL_OPCODE => (ZwpTabletPadDialV2, ()),
    ]);
}
delegate_noop!(@<A: App + 'static> State<A>: ignore ZwpTabletV2);
delegate_noop!(@<A: App + 'static> State<A>: ignore ZwpTabletPadRingV2);
delegate_noop!(@<A: App + 'static> State<A>: ignore ZwpTabletPadStripV2);
delegate_noop!(@<A: App + 'static> State<A>: ignore ZwpTabletPadDialV2);
delegate_noop!(@<A: App + 'static> State<A>: ZwpTabletManagerV2);
delegate_noop!(@<A: App + 'static> State<A>: GlassineInkManagerV1);
delegate_noop!(@<A: App + 'static> State<A>: GlassineInkSurfaceV1);
