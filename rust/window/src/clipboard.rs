// SPDX-License-Identifier: GPL-2.0-or-later
//! The clipboard, to copy to.
use crate::{App, State};
use smithay_client_toolkit::data_device_manager::{
    data_device::{DataDevice, DataDeviceHandler},
    data_offer::{DataOfferHandler, DragOffer},
    data_source::{CopyPasteSource, DataSourceHandler},
    DataDeviceManagerState, WritePipe,
};
use smithay_client_toolkit::delegate_data_device;
use std::io::Write;
use wayland_client::protocol::{wl_data_device::WlDataDevice, wl_data_device_manager::DndAction, wl_data_source::WlDataSource, wl_surface::WlSurface};
use wayland_client::{Connection, QueueHandle};

pub(crate) struct Clipboard { pub manager: Option<DataDeviceManagerState>, pub device: Option<DataDevice>, copied: Option<(CopyPasteSource, String)> }

impl Clipboard {
    pub fn new(manager: Option<DataDeviceManagerState>) -> Clipboard { Clipboard { manager, device: None, copied: None } }

    pub fn copy<A: App + 'static>(&mut self, text: String, serial: u32, qh: &QueueHandle<State<A>>) {
        if let (Some(m), Some(d)) = (&self.manager, &self.device) {
            let s = m.create_copy_paste_source(qh, ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"]);
            s.set_selection(d, serial);
            self.copied = Some((s, text));
        }
    }
}

type Qh<A> = QueueHandle<State<A>>;

impl<A: App + 'static> DataSourceHandler for State<A> {
    fn accept_mime(&mut self, _: &Connection, _: &Qh<A>, _: &WlDataSource, _: Option<String>) {}
    fn send_request(&mut self, _: &Connection, _: &Qh<A>, s: &WlDataSource, _: String, mut to: WritePipe) {
        if let Some((_, text)) = self.clipboard.copied.as_ref().filter(|c| c.0.inner() == s) {
            let text = text.clone();
            // (the reader may take its time)
            std::thread::spawn(move || to.write_all(text.as_bytes()));
        }
    }
    fn cancelled(&mut self, _: &Connection, _: &Qh<A>, s: &WlDataSource) { self.clipboard.copied.take_if(|c| c.0.inner() == s); }
    fn dnd_dropped(&mut self, _: &Connection, _: &Qh<A>, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &Qh<A>, _: &WlDataSource) {}
    fn action(&mut self, _: &Connection, _: &Qh<A>, _: &WlDataSource, _: DndAction) {}
}
// nothing is pasted or dropped here
impl<A: App + 'static> DataDeviceHandler for State<A> {
    fn enter(&mut self, _: &Connection, _: &Qh<A>, _: &WlDataDevice, _: f64, _: f64, _: &WlSurface) {}
    fn leave(&mut self, _: &Connection, _: &Qh<A>, _: &WlDataDevice) {}
    fn motion(&mut self, _: &Connection, _: &Qh<A>, _: &WlDataDevice, _: f64, _: f64) {}
    fn selection(&mut self, _: &Connection, _: &Qh<A>, _: &WlDataDevice) {}
    fn drop_performed(&mut self, _: &Connection, _: &Qh<A>, _: &WlDataDevice) {}
}
impl<A: App + 'static> DataOfferHandler for State<A> {
    fn source_actions(&mut self, _: &Connection, _: &Qh<A>, _: &mut DragOffer, _: DndAction) {}
    fn selected_action(&mut self, _: &Connection, _: &Qh<A>, _: &mut DragOffer, _: DndAction) {}
}
delegate_data_device!(@<A: App + 'static> State<A>);
