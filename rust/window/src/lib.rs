// SPDX-License-Identifier: GPL-2.0-or-later
//! One Wayland window that a program draws itself with cairo: xdg-shell, shared-memory buffers,
//! touch, pointer, keyboard and the output's fractional scale. The program draws every device
//! pixel; only what changed between two pictures is reported to the compositor, and nothing is
//! when nothing did (on e-ink every report is a refresh). Touch is enough for everything.
mod clipboard;
mod front;
mod pen;
mod text;

use smithay_client_toolkit::reexports::calloop::{
    ping,
    timer::{TimeoutAction, Timer},
    EventLoop, LoopHandle, RegistrationToken,
};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    data_device_manager::DataDeviceManagerState,
    delegate_compositor, delegate_keyboard, delegate_output, delegate_pointer, delegate_registry, delegate_seat, delegate_shm,
    delegate_touch, delegate_xdg_shell, delegate_xdg_window,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers, RepeatInfo},
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
        touch::TouchHandler,
        Capability, SeatHandler, SeatState,
    },
    shell::{
        xdg::{
            window::{Window as XdgWindow, WindowConfigure, WindowDecorations, WindowHandler},
            XdgShell,
        },
        WaylandSurface,
    },
    shm::{
        slot::{Buffer, SlotPool},
        Shm, ShmHandler,
    },
};
use std::time::{Duration, Instant};
use wayland_client::{
    delegate_noop,
    globals::{registry_queue_init, GlobalList},
    protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface, wl_touch},
    Connection, Dispatch, QueueHandle,
};
use wayland_protocols::wp::{
    fractional_scale::v1::client::{
        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        wp_fractional_scale_v1::{self, WpFractionalScaleV1},
    },
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};

/// A key of a hardware keyboard or of the on-screen one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key { Text(String), Enter, Backspace, Escape, Tab { back: bool }, /** right or up, else left or down */ Arrow { up: bool } }

/// What a picture is drawn for.
#[derive(Clone, Debug)]
pub struct Frame {
    /// device pixels per window unit (the unit of the touches)
    pub scale: f64,
    /// "MAKE MODEL SERIAL" of the output the window is on
    pub output: Option<String>,
}

/// The program. What returns a bool says whether the window is to be drawn again.
pub trait App {
    /// draws the whole picture; the surface is as large as the window, in device pixels
    fn draw(&mut self, to: &cairo::ImageSurface, f: &Frame);
    /// a finger, the pen or the pointer went down at x, y (window units)
    fn press(&mut self, x: f64, y: f64);
    fn release(&mut self, x: f64, y: f64) -> bool;
    /// what went down is now at x, y
    fn drag(&mut self, _x: f64, _y: f64) -> bool { false }
    /// the wheel or two fingers, window units down
    fn wheel(&mut self, _down: f64) -> bool { false }
    /// asks for the whole screen
    fn fullscreen(&self) -> bool { false }
    /// the program is done: the window closes
    fn done(&self) -> bool { false }
    fn key(&mut self, k: Key) -> bool;
    /// [`Waker::wake`] was called
    fn wake(&mut self) -> bool;
    /// the outputs, before the first picture and when they change
    fn outputs(&mut self, _: &[Output]) {}
    /// a text to put on the clipboard, after a tap or a key
    fn copied(&mut self) -> Option<String> { None }
    /// where the pen writes on the picture drawn last (window units): there it gives strokes, not taps
    fn ink_area(&self) -> Option<(f64, f64, f64, f64)> { None }
    fn ink(&mut self, _: Ink) {}
    /// comes forward, with the activation token of the one who asks
    fn raise(&mut self) -> Option<String> { None }
    /// the field that is typed in, for an input method
    fn field(&self) -> Option<Field> { None }
    /// what an input method composed for it
    fn compose(&mut self, _: Compose) -> bool { false }
    /// draws only the ink again, over the last picture
    fn draw_ink(&mut self, _: &cairo::ImageSurface, _: &Frame) {}
}

/// A field that is typed in. The caret is at its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field { /** tells one field from another */ pub id: u32, pub purpose: Purpose, pub text: String }

/// What a field is for: a keyboard chooses its keys by it, and keeps nothing of a password.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose { Normal, Url, /** a user name */ User, Password }

/// An input method's step: takes `delete` characters off the end, adds `text`, and `preedit` is what
/// is still being composed after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compose { pub delete: usize, pub text: String, pub preedit: String }

/// The pen in the ink area: x, y (window units) and pressure (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink { Down(f64, f64, f64), Move(f64, f64, f64), Up }

#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    /// its place among the others, logical px
    pub at: (i32, i32),
    /// 0: not known
    pub mm: (i32, i32),
    /// the window is on it
    pub here: bool,
}

/// Wakes the program from another thread.
#[derive(Clone)]
pub struct Waker(ping::Ping);

impl Waker {
    pub fn wake(&self) { self.0.ping() }
}

struct State<A: App> {
    app: A,
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    shm: Shm,
    window: XdgWindow,
    pool: SlotPool,
    bufs: Vec<Buffer>,
    /// the buffer shown last
    shown: Option<usize>,
    /// a buffer's size in device px
    px: (i32, i32),
    qh: QueueHandle<State<A>>,
    loop_handle: LoopHandle<'static, State<A>>,
    exit: bool,
    size: Option<(u32, u32)>,
    output: Option<wl_output::WlOutput>,
    viewport: Option<WpViewport>,
    frac: u32,
    int_scale: i32,
    dirty: bool,
    /// only the ink is
    dirty_ink: bool,
    frame_pending: bool,
    /// the last tap's or key's, which the clipboard asks for
    serial: u32,
    compositor: CompositorState,
    clipboard: clipboard::Clipboard,
    text: text::TextInput,
    front: front::Front,
    /// when a tap was handled whose answer is still to be drawn
    tapped: Option<Instant>,
    tablets: pen::Tablets,
    ink: pen::InkArea,
    /// the stroke is ink
    writing: bool,
    outputs: Vec<Output>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    touch: Option<wl_touch::WlTouch>,
    /// the finger that is down, and where it is
    finger: Option<(i32, (f64, f64))>,
    ctrl: bool,
    /// the held key: its code and the timer that repeats it
    held: Option<(u32, RegistrationToken)>,
    /// before the first repeat, between two
    repeat: Option<(Duration, Duration)>,
}

const DEFAULT_SIZE: (u32, u32) = (702, 884);

/// the rows and columns in which two pictures differ: x, y, w, h
fn changed(a: &[u8], b: &[u8], stride: usize) -> Option<(i32, i32, i32, i32)> {
    let row = |i: usize| (&a[i * stride..(i + 1) * stride], &b[i * stride..(i + 1) * stride]);
    let rows = a.len().min(b.len()) / stride.max(1);
    let differs = |i: &usize| row(*i).0 != row(*i).1;
    let (y0, y1) = ((0..rows).find(differs)?, (0..rows).rfind(differs)?);
    let (mut x0, mut x1) = (stride, 0);
    for i in y0..=y1 {
        let (p, q) = row(i);
        if let Some(l) = p.iter().zip(q).position(|(p, q)| p != q) {
            x0 = x0.min(l);
            x1 = x1.max(p.iter().zip(q).rposition(|(p, q)| p != q).unwrap_or(l));
        }
    }
    let (x0, x1) = (x0 / 4, x1 / 4);
    Some((x0 as i32, y0 as i32, (x1 - x0 + 1) as i32, (y1 - y0 + 1) as i32))
}

impl<A: App + 'static> State<A> {
    fn scale(&self) -> f64 {
        if self.viewport.is_none() {
            return self.int_scale.max(1) as f64;
        }
        if self.frac > 0 {
            return self.frac as f64 / 120.0;
        }
        // before the compositor has said: the output's own, so that the first picture is right
        let o = self.output.clone().or_else(|| self.output_state.outputs().next()).and_then(|o| self.output_state.info(&o));
        o.and_then(|i| {
            let mode = i.modes.iter().find(|m| m.current)?.dimensions;
            let l = i.logical_size?;
            let s = mode.0.max(mode.1) as f64 / l.0.max(l.1).max(1) as f64;
            Some((s * 120.0).round() / 120.0)
        }).filter(|s| *s >= 0.5).unwrap_or(1.0)
    }

    /// wlroots describes an output as "MAKE MODEL SERIAL (CONNECTOR)"
    fn output_key(&self) -> Option<String> {
        let o = self.output.clone().or_else(|| self.output_state.outputs().next())?;
        let d = self.output_state.info(&o)?.description?;
        Some(d.rsplit_once(" (").map_or(d.as_str(), |s| s.0).to_string())
    }

    fn redraw(&mut self) {
        self.dirty = true;
        if !self.frame_pending {
            self.draw();
        }
    }
    fn redraw_ink(&mut self) {
        self.dirty_ink = true;
        if !self.frame_pending {
            self.draw();
        }
    }

    fn tell_outputs(&mut self) {
        let on = self.output.clone().or_else(|| self.output_state.outputs().next());
        let l: Vec<Output> = self.output_state.outputs().filter_map(|o| {
            let i = self.output_state.info(&o)?;
            Some(Output { at: i.logical_position.unwrap_or(i.location), mm: i.physical_size, here: on.as_ref() == Some(&o) })
        }).collect();
        if l != self.outputs {
            self.app.outputs(&l);
            self.outputs = l;
        }
    }

    /// after a tap or a key
    fn acted(&mut self, again: bool) {
        if let Some(t) = self.app.copied() {
            self.clipboard.copy(t, self.serial, &self.qh);
        }
        self.tell_field();
        self.come_forward();
        self.exit |= self.app.done();
        if again {
            self.redraw();
        }
    }

    fn free_buffer(&mut self, w: i32, h: i32) -> Option<usize> {
        if self.px != (w, h) {
            (self.px, self.shown) = ((w, h), None);
            self.bufs.clear();
        }
        if let Some(i) = (0..self.bufs.len()).find(|&i| Some(i) != self.shown && self.bufs[i].canvas(&mut self.pool).is_some()) {
            return Some(i);
        }
        if self.bufs.len() >= 3 {
            return None;
        }
        self.bufs.push(self.pool.create_buffer(w, h, w * 4, wl_shm::Format::Xrgb8888).ok()?.0);
        Some(self.bufs.len() - 1)
    }

    fn draw(&mut self) {
        let Some((lw, lh)) = self.size else { return };
        let s = self.scale();
        let (w, h) = (((lw as f64 * s).round() as i32).max(1), ((lh as f64 * s).round() as i32).max(1));
        let Some(i) = self.free_buffer(w, h) else { return };
        // with the last picture there, ink alone is drawn over a copy of it
        let only_ink = !std::mem::take(&mut self.dirty) && self.shown.is_some();
        self.dirty_ink = false;
        let frame = Frame { scale: s, output: self.output_key() };
        let stride = w as usize * 4;
        let len = stride * h as usize;
        let old = self.shown.map(|j| self.pool.raw_data_mut(&self.bufs[j].slot()).as_ptr());
        let Some(px) = self.bufs[i].canvas(&mut self.pool) else { return };
        if let (true, Some(p)) = (only_ink, old) {
            // SAFETY: another slot of the same mapping, which nothing writes to while it is shown
            px[..len].copy_from_slice(unsafe { std::slice::from_raw_parts(p, len) });
        }
        {
            // SAFETY: the surface is gone before the pool's memory moves or is used again
            let Ok(to) = (unsafe { cairo::ImageSurface::create_for_data_unsafe(px.as_mut_ptr(), cairo::Format::Rgb24, w, h, stride as i32) }) else { return };
            if only_ink { self.app.draw_ink(&to, &frame) } else { self.app.draw(&to, &frame) }
            to.finish();
        }
        // SAFETY: another slot of the same mapping, which nothing writes to while it is shown
        let part = match old.map(|p| unsafe { std::slice::from_raw_parts(p, len) }) {
            None => Some((0, 0, w, h)),
            Some(o) => changed(o, &px[..len], stride),
        };
        self.sync_ink_area();
        let tapped = self.tapped.take();
        let Some((dx, dy, dw, dh)) = part else { return };
        // the answer to a tap is a whole new picture: the panel shows it at once, in one refresh
        if !only_ink && tapped.is_some_and(|t| t.elapsed() < Duration::from_millis(150)) {
            self.ink.page();
        }
        let surface = self.window.wl_surface().clone();
        if let Some(v) = &self.viewport {
            v.set_destination(lw as i32, lh as i32);
        } else {
            surface.set_buffer_scale(s as i32);
        }
        surface.damage_buffer(dx, dy, dw, dh);
        if self.bufs[i].attach_to(&surface).is_err() {
            return;
        }
        surface.frame(&self.qh, surface.clone());
        (self.frame_pending, self.shown) = (true, Some(i));
        self.window.commit();
        self.come_forward();
    }

    fn key(&mut self, e: KeyEvent) {
        let k = match e.keysym {
            Keysym::Return | Keysym::KP_Enter => Key::Enter,
            Keysym::BackSpace => Key::Backspace,
            Keysym::Escape => Key::Escape,
            Keysym::Right | Keysym::Up => Key::Arrow { up: true },
            Keysym::Left | Keysym::Down => Key::Arrow { up: false },
            Keysym::Tab => Key::Tab { back: false },
            Keysym::ISO_Left_Tab => Key::Tab { back: true },
            _ => match e.utf8.filter(|s| !self.ctrl && !s.is_empty() && !s.chars().any(char::is_control)) {
                Some(s) => Key::Text(s),
                None => return,
            },
        };
        let again = self.app.key(k);
        self.acted(again);
    }

    // The toolkit's own repeat panics when a keyboard goes away while one of its keys is held (the
    // on-screen one can), so the timer is ours.
    fn let_go(&mut self) {
        if let Some((_, t)) = self.held.take() {
            self.loop_handle.remove(t);
        }
    }
    fn hold(&mut self, e: &KeyEvent) {
        self.let_go();
        let Some((delay, every)) = self.repeat else { return };
        let ev = e.clone();
        let timer = self.loop_handle.insert_source(Timer::from_duration(delay), move |_, _, s: &mut Self| {
            s.key(ev.clone());
            TimeoutAction::ToDuration(every)
        });
        self.held = timer.ok().map(|t| (e.raw_code, t));
    }

    fn down(&mut self, id: i32, p: (f64, f64)) { self.down_with(id, p, None) }
    /// `ink`: the pressure of what can write
    fn down_with(&mut self, id: i32, p: (f64, f64), ink: Option<f64>) {
        if self.finger.is_some() {
            return;
        }
        self.finger = Some((id, p));
        match ink.filter(|_| self.writes_at(p)) {
            Some(pr) => {
                self.writing = true;
                self.app.ink(Ink::Down(p.0, p.1, pr));
                self.redraw_ink();
            }
            None => self.app.press(p.0, p.1),
        }
    }
    fn moved(&mut self, id: i32, p: (f64, f64)) { self.moved_with(id, p, 1.0) }
    fn moved_with(&mut self, id: i32, p: (f64, f64), pressure: f64) {
        if let Some(f) = self.finger.as_mut().filter(|f| f.0 == id) {
            f.1 = p;
            if self.writing {
                self.app.ink(Ink::Move(p.0, p.1, pressure));
                self.redraw_ink();
            } else if self.app.drag(p.0, p.1) {
                self.redraw();
            }
        }
    }
    fn up(&mut self, id: i32) {
        if let Some((_, p)) = self.finger.filter(|f| f.0 == id) {
            self.finger = None;
            if std::mem::take(&mut self.writing) {
                self.app.ink(Ink::Up);
                self.redraw_ink();
            } else {
                let again = self.app.release(p.0, p.1);
                self.tapped = Some(Instant::now());
                self.acted(again);
            }
        }
    }
}

impl<A: App + 'static> CompositorHandler for State<A> {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, f: i32) {
        if std::mem::replace(&mut self.int_scale, f) != f && self.viewport.is_none() {
            self.redraw();
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {
        self.frame_pending = false;
        if self.dirty || self.dirty_ink {
            self.draw();
        }
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, o: &wl_output::WlOutput) {
        let before = self.output_key();
        self.output = Some(o.clone());
        self.tell_outputs();
        if self.output_key() != before {
            self.redraw();
        }
    }
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl<A: App + 'static> OutputHandler for State<A> {
    fn output_state(&mut self) -> &mut OutputState { &mut self.output_state }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) { self.tell_outputs() }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) { self.tell_outputs() }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, o: wl_output::WlOutput) {
        if self.output.as_ref() == Some(&o) {
            self.output = None;
        }
    }
}

impl<A: App + 'static> WindowHandler for State<A> {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &XdgWindow) { self.exit = true }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &XdgWindow, c: WindowConfigure, _: u32) {
        let size = (c.new_size.0.map_or(DEFAULT_SIZE.0, |v| v.get()), c.new_size.1.map_or(DEFAULT_SIZE.1, |v| v.get()));
        // only the state changed (focus): the acknowledgement still needs a commit
        if self.size.replace(size) == Some(size) {
            self.window.commit();
        } else {
            self.redraw();
        }
    }
}

impl<A: App + 'static> SeatHandler for State<A> {
    fn seat_state(&mut self) -> &mut SeatState { &mut self.seat_state }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, cap: Capability) {
        // (here, not in new_seat: that is not called for a seat which was there before the window)
        self.tablets.seat(&seat, qh);
        if self.clipboard.device.is_none() {
            self.clipboard.device = self.clipboard.manager.as_ref().map(|m| m.get_data_device(qh, &seat));
        }
        if self.text.input.is_none() {
            self.text.input = self.text.manager.as_ref().map(|m| m.get_text_input(&seat, qh, ()));
        }
        match cap {
            Capability::Keyboard if self.keyboard.is_none() => {
                self.keyboard = self.seat_state.get_keyboard(qh, &seat, None).ok();
            }
            Capability::Pointer if self.pointer.is_none() => self.pointer = self.seat_state.get_pointer(qh, &seat).ok(),
            Capability::Touch if self.touch.is_none() => self.touch = self.seat_state.get_touch(qh, &seat).ok(),
            _ => {}
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, cap: Capability) {
        match cap {
            Capability::Keyboard => {
                self.let_go();
                self.keyboard.take().into_iter().for_each(|k| k.release());
            }
            Capability::Pointer => self.pointer.take().into_iter().for_each(|p| p.release()),
            Capability::Touch => self.touch.take().into_iter().for_each(|t| t.release()),
            _ => {}
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl<A: App + 'static> KeyboardHandler for State<A> {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32, _: &[u32], _: &[Keysym]) {}
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) { self.let_go() }
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, serial: u32, e: KeyEvent) {
        self.serial = serial;
        self.hold(&e);
        self.key(e);
    }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, e: KeyEvent) {
        if self.held.as_ref().is_some_and(|h| h.0 == e.raw_code) {
            self.let_go();
        }
    }
    fn update_repeat_info(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, i: RepeatInfo) {
        self.repeat = match i {
            RepeatInfo::Repeat { rate, delay } => Some((Duration::from_millis(delay.into()), Duration::from_millis(1000 / u64::from(rate.get())))),
            RepeatInfo::Disable => None,
        };
    }
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, m: Modifiers, _: RawModifiers, _: u32) {
        self.ctrl = m.ctrl;
    }
}

impl<A: App + 'static> TouchHandler for State<A> {
    fn down(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_touch::WlTouch, serial: u32, _: u32, _: wl_surface::WlSurface, id: i32, p: (f64, f64)) {
        self.serial = serial;
        self.down(id, p)
    }
    fn up(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_touch::WlTouch, _: u32, _: u32, id: i32) { self.up(id) }
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_touch::WlTouch, _: u32, id: i32, p: (f64, f64)) { self.moved(id, p) }
    fn shape(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_touch::WlTouch, _: i32, _: f64, _: f64) {}
    fn orientation(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_touch::WlTouch, _: i32, _: f64) {}
    fn cancel(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_touch::WlTouch) { self.finger = None }
}

impl<A: App + 'static> PointerHandler for State<A> {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        const LEFT: u32 = 0x110;
        for e in events.iter().filter(|e| &e.surface == self.window.wl_surface()).cloned().collect::<Vec<_>>() {
            match e.kind {
                PointerEventKind::Press { button: LEFT, serial, .. } => {
                    self.serial = serial;
                    self.down_with(-1, e.position, Some(1.0));
                }
                PointerEventKind::Motion { .. } => self.moved(-1, e.position),
                PointerEventKind::Release { button: LEFT, .. } => self.up(-1),
                PointerEventKind::Axis { vertical, .. } if vertical.absolute != 0.0 && self.app.wheel(vertical.absolute) => self.redraw(),
                _ => {}
            }
        }
    }
}

impl<A: App + 'static> ShmHandler for State<A> {
    fn shm_state(&mut self) -> &mut Shm { &mut self.shm }
}

impl<A: App + 'static> ProvidesRegistryState for State<A> {
    fn registry(&mut self) -> &mut RegistryState { &mut self.registry_state }
    registry_handlers![OutputState, SeatState];
}

impl<A: App + 'static> Dispatch<WpFractionalScaleV1, ()> for State<A> {
    fn event(s: &mut Self, _: &WpFractionalScaleV1, e: wp_fractional_scale_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = e {
            let before = s.scale();
            s.frac = scale;
            if s.scale() != before {
                s.redraw();
            }
        }
    }
}

delegate_noop!(@<A: App + 'static> State<A>: WpFractionalScaleManagerV1);
delegate_noop!(@<A: App + 'static> State<A>: WpViewporter);
delegate_noop!(@<A: App + 'static> State<A>: WpViewport);
delegate_compositor!(@<A: App + 'static> State<A>);
delegate_output!(@<A: App + 'static> State<A>);
delegate_shm!(@<A: App + 'static> State<A>);
delegate_seat!(@<A: App + 'static> State<A>);
delegate_keyboard!(@<A: App + 'static> State<A>);
delegate_pointer!(@<A: App + 'static> State<A>);
delegate_touch!(@<A: App + 'static> State<A>);
delegate_xdg_shell!(@<A: App + 'static> State<A>);
delegate_xdg_window!(@<A: App + 'static> State<A>);
delegate_registry!(@<A: App + 'static> State<A>);

fn bind<I, D>(globals: &GlobalList, qh: &QueueHandle<D>) -> Option<I>
where
    I: wayland_client::Proxy + 'static,
    D: Dispatch<I, ()> + 'static,
{
    globals.bind::<I, D, ()>(qh, 1..=1, ()).ok()
}

/// Shows the window until it is closed; gives the program back. `make` gets the program's [`Waker`].
pub fn run<A: App + 'static>(title: &str, app_id: &str, make: impl FnOnce(Waker) -> A) -> Result<A, String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("no Wayland display: {e}"))?;
    let (globals, mut queue) = registry_queue_init(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let mut event_loop: EventLoop<State<A>> = EventLoop::try_new().map_err(|e| e.to_string())?;
    let handle = event_loop.handle();
    let (ping, source) = ping::make_ping().map_err(|e| e.to_string())?;
    handle.insert_source(source, |_, _, s: &mut State<A>| {
        let again = s.app.wake();
        s.acted(again);
    }).map_err(|e| e.to_string())?;
    let compositor = CompositorState::bind(&globals, &qh).map_err(|e| format!("no wl_compositor: {e}"))?;
    let xdg = XdgShell::bind(&globals, &qh).map_err(|e| format!("no xdg-shell: {e}"))?;
    let shm = Shm::bind(&globals, &qh).map_err(|e| format!("no wl_shm: {e}"))?;
    let surface = compositor.create_surface(&qh);
    let fractional: Option<WpFractionalScaleManagerV1> = bind(&globals, &qh);
    let viewport = fractional.and_then(|m| {
        let v: WpViewporter = bind(&globals, &qh)?;
        m.get_fractional_scale(&surface, &qh, ());
        Some(v.get_viewport(&surface, &qh, ()))
    });
    let window = xdg.create_window(surface, WindowDecorations::RequestServer, &qh);
    window.set_title(title);
    window.set_app_id(app_id);
    let mut s = State {
        app: make(Waker(ping)),
        dirty_ink: false,
        serial: 0,
        clipboard: clipboard::Clipboard::new(DataDeviceManagerState::bind(&globals, &qh).ok()),
        text: text::TextInput::new(bind(&globals, &qh)),
        front: front::Front::new(bind(&globals, &qh)),
        tapped: None,
        tablets: pen::Tablets::new(bind(&globals, &qh)),
        ink: pen::InkArea::new(globals.bind(&qh, 1..=4, ()).ok(), window.wl_surface(), &qh),
        writing: false,
        outputs: Vec::new(),
        compositor,
        registry_state: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        pool: SlotPool::new(4096, &shm).map_err(|e| e.to_string())?,
        shm,
        window,
        bufs: Vec::new(),
        shown: None,
        px: (0, 0),
        qh: qh.clone(),
        loop_handle: event_loop.handle(),
        exit: false,
        size: None,
        output: None,
        viewport,
        frac: 0,
        int_scale: 1,
        dirty: false,
        frame_pending: false,
        keyboard: None,
        pointer: None,
        touch: None,
        finger: None,
        ctrl: false,
        held: None,
        repeat: None,
    };
    // the outputs first: their scale is the first picture's
    queue.roundtrip(&mut s).map_err(|e| e.to_string())?;
    // a pen may be all there is
    for seat in s.seat_state.seats().collect::<Vec<_>>() {
        s.tablets.seat(&seat, &qh);
    }
    s.tell_outputs();
    if s.app.fullscreen() {
        s.window.set_fullscreen(None);
    }
    s.window.commit();
    WaylandSource::new(conn, queue).insert(handle).map_err(|e| e.to_string())?;
    while !s.exit {
        event_loop.dispatch(None, &mut s).map_err(|e| e.to_string())?;
    }
    Ok(s.app)
}

#[cfg(test)]
mod tests {
    use super::changed;

    #[test]
    fn only_what_changed() {
        let a = vec![0u8; 4 * 8 * 5];
        let mut b = a.clone();
        assert_eq!(changed(&a, &b, 32), None);
        b[32 + 4 * 2 + 1] = 9;
        b[3 * 32 + 4 * 6] = 9;
        assert_eq!(changed(&a, &b, 32), Some((2, 1, 5, 3)));
    }
}
