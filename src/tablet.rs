//! Native Wayland tablet (`zwp_tablet_v2`) stylus support for Linux.
//!
//! `winit` 0.30 does not bind `zwp_tablet_manager_v2`, so on Wayland compositors
//! such as KDE Plasma (KWin) a stylus moves the cursor without delivering tip
//! down/up or pressure events. We attach a dedicated `wl_event_queue` to winit's
//! `wl_display` and drain it on every event-loop wake.

use std::collections::HashMap;
use std::ffi::c_void;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_backend::sys::client::Backend;
use wayland_client::backend::ObjectId;
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{delegate_noop, event_created_child, Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols::wp::tablet::zv2::client::{
    zwp_tablet_manager_v2::ZwpTabletManagerV2,
    zwp_tablet_pad_dial_v2::ZwpTabletPadDialV2,
    zwp_tablet_pad_group_v2::{self, ZwpTabletPadGroupV2},
    zwp_tablet_pad_ring_v2::ZwpTabletPadRingV2,
    zwp_tablet_pad_strip_v2::ZwpTabletPadStripV2,
    zwp_tablet_pad_v2::{self, ZwpTabletPadV2},
    zwp_tablet_seat_v2::{self, ZwpTabletSeatV2},
    zwp_tablet_tool_v2::{self, ZwpTabletToolV2},
    zwp_tablet_v2::{self, ZwpTabletV2},
};
use winit::window::Window;

#[derive(Clone, Copy, Debug)]
pub enum TabletEvent {
    Move { x: f32, y: f32, pressure: Option<f32> },
    Down { x: f32, y: f32, pressure: Option<f32>, eraser: bool },
    Up,
}

#[derive(Default)]
struct ToolState {
    on_our_surface: bool,
    is_eraser: bool,
    pos: Option<(f32, f32)>,
    pressure: Option<f32>,
    moved: bool,
    pending_down: bool,
    pending_up: bool,
    tip_down: bool,
}

struct State {
    surface_ptr: *mut c_void,
    manager: Option<ZwpTabletManagerV2>,
    seats: Vec<wl_seat::WlSeat>,
    tablet_seats: Vec<ZwpTabletSeatV2>,
    tablets: Vec<ZwpTabletV2>,
    tools: HashMap<ObjectId, (ZwpTabletToolV2, ToolState)>,
    pads: Vec<ZwpTabletPadV2>,
    pad_groups: Vec<ZwpTabletPadGroupV2>,
    pad_rings: Vec<ZwpTabletPadRingV2>,
    pad_strips: Vec<ZwpTabletPadStripV2>,
    pad_dials: Vec<ZwpTabletPadDialV2>,
    events: Vec<TabletEvent>,
}

impl State {
    fn new(surface_ptr: *mut c_void) -> Self {
        Self {
            surface_ptr,
            manager: None,
            seats: Vec::new(),
            tablet_seats: Vec::new(),
            tablets: Vec::new(),
            tools: HashMap::new(),
            pads: Vec::new(),
            pad_groups: Vec::new(),
            pad_rings: Vec::new(),
            pad_strips: Vec::new(),
            pad_dials: Vec::new(),
            events: Vec::new(),
        }
    }

    fn bind_seat(&mut self, seat: &wl_seat::WlSeat, qh: &QueueHandle<Self>) {
        if let Some(mgr) = &self.manager {
            let ts = mgr.get_tablet_seat(seat, qh, ());
            self.tablet_seats.push(ts);
        }
    }
}

pub struct WaylandTablet {
    queue: EventQueue<State>,
    state: State,
    _registry: wl_registry::WlRegistry,
}

impl WaylandTablet {
    pub fn new(window: &Window) -> Option<Self> {
        let RawDisplayHandle::Wayland(dh) = window.display_handle().ok()?.as_raw() else {
            return None;
        };
        let RawWindowHandle::Wayland(wh) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: `window` keeps the Wayland display alive for the lifetime of `Runner`.
        let backend = unsafe { Backend::from_foreign_display(dh.display.as_ptr() as *mut _) };
        let conn = Connection::from_backend(backend);
        let mut queue = conn.new_event_queue::<State>();
        let qh = queue.handle();
        let registry = conn.display().get_registry(&qh, ());
        let mut state = State::new(wh.surface.as_ptr());

        // First roundtrip receives globals and binds `wl_seat` + `zwp_tablet_manager_v2`.
        if queue.roundtrip(&mut state).is_err() {
            return None;
        }
        state.manager.as_ref()?;
        // Second roundtrip receives initial `tablet_added` / `tool_added` events.
        let _ = queue.roundtrip(&mut state);
        state.events.clear();
        Some(Self { queue, state, _registry: registry })
    }

    /// Dispatches any tablet events already read from the Wayland socket by winit.
    pub fn poll(&mut self) -> Vec<TabletEvent> {
        loop {
            match self.queue.dispatch_pending(&mut self.state) {
                Ok(0) | Err(_) => break,
                Ok(_) => continue,
            }
        }
        let _ = self.queue.flush();
        std::mem::take(&mut self.state.events)
    }

    /// True while a stylus is hovering over or touching this window's surface.
    pub fn in_proximity(&self) -> bool {
        self.state.tools.values().any(|(_, t)| t.on_our_surface)
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global { name, interface, version } = event {
            if interface == "zwp_tablet_manager_v2" && state.manager.is_none() {
                let mgr: ZwpTabletManagerV2 = registry.bind(name, version.min(1), qh, ());
                state.manager = Some(mgr);
                let seats = state.seats.clone();
                for s in &seats {
                    state.bind_seat(s, qh);
                }
            } else if interface == "wl_seat" {
                let seat: wl_seat::WlSeat = registry.bind(name, version.min(7), qh, ());
                state.bind_seat(&seat, qh);
                state.seats.push(seat);
            }
        }
    }
}

delegate_noop!(State: ignore wl_seat::WlSeat);
delegate_noop!(State: ignore ZwpTabletManagerV2);
delegate_noop!(State: ignore ZwpTabletPadRingV2);
delegate_noop!(State: ignore ZwpTabletPadStripV2);
delegate_noop!(State: ignore ZwpTabletPadDialV2);

impl Dispatch<ZwpTabletSeatV2, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwpTabletSeatV2,
        event: zwp_tablet_seat_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_tablet_seat_v2::Event::TabletAdded { id } => state.tablets.push(id),
            zwp_tablet_seat_v2::Event::ToolAdded { id } => {
                state.tools.insert(id.id(), (id, ToolState::default()));
            }
            zwp_tablet_seat_v2::Event::PadAdded { id } => state.pads.push(id),
            _ => {}
        }
    }

    event_created_child!(State, ZwpTabletSeatV2, [
        zwp_tablet_seat_v2::EVT_TABLET_ADDED_OPCODE => (ZwpTabletV2, ()),
        zwp_tablet_seat_v2::EVT_TOOL_ADDED_OPCODE => (ZwpTabletToolV2, ()),
        zwp_tablet_seat_v2::EVT_PAD_ADDED_OPCODE => (ZwpTabletPadV2, ()),
    ]);
}

impl Dispatch<ZwpTabletV2, ()> for State {
    fn event(
        state: &mut Self,
        tablet: &ZwpTabletV2,
        event: zwp_tablet_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwp_tablet_v2::Event::Removed = event {
            state.tablets.retain(|t| t != tablet);
            tablet.destroy();
        }
    }
}

impl Dispatch<ZwpTabletPadV2, ()> for State {
    fn event(
        state: &mut Self,
        pad: &ZwpTabletPadV2,
        event: zwp_tablet_pad_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_tablet_pad_v2::Event::Group { pad_group } => state.pad_groups.push(pad_group),
            zwp_tablet_pad_v2::Event::Removed => {
                state.pads.retain(|p| p != pad);
                pad.destroy();
            }
            _ => {}
        }
    }

    event_created_child!(State, ZwpTabletPadV2, [
        zwp_tablet_pad_v2::EVT_GROUP_OPCODE => (ZwpTabletPadGroupV2, ()),
    ]);
}

impl Dispatch<ZwpTabletPadGroupV2, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwpTabletPadGroupV2,
        event: zwp_tablet_pad_group_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_tablet_pad_group_v2::Event::Ring { ring } => state.pad_rings.push(ring),
            zwp_tablet_pad_group_v2::Event::Strip { strip } => state.pad_strips.push(strip),
            zwp_tablet_pad_group_v2::Event::Dial { dial } => state.pad_dials.push(dial),
            _ => {}
        }
    }

    event_created_child!(State, ZwpTabletPadGroupV2, [
        zwp_tablet_pad_group_v2::EVT_RING_OPCODE => (ZwpTabletPadRingV2, ()),
        zwp_tablet_pad_group_v2::EVT_STRIP_OPCODE => (ZwpTabletPadStripV2, ()),
        zwp_tablet_pad_group_v2::EVT_DIAL_OPCODE => (ZwpTabletPadDialV2, ()),
    ]);
}

impl Dispatch<ZwpTabletToolV2, ()> for State {
    fn event(
        state: &mut Self,
        tool: &ZwpTabletToolV2,
        event: zwp_tablet_tool_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let id = tool.id();
        if let zwp_tablet_tool_v2::Event::Removed = event {
            if let Some((_, t)) = state.tools.remove(&id) {
                if t.tip_down && t.on_our_surface {
                    state.events.push(TabletEvent::Up);
                }
            }
            tool.destroy();
            return;
        }
        let Some((_, t)) = state.tools.get_mut(&id) else { return };
        match event {
            zwp_tablet_tool_v2::Event::Type { tool_type } => {
                t.is_eraser = matches!(tool_type, WEnum::Value(zwp_tablet_tool_v2::Type::Eraser));
            }
            zwp_tablet_tool_v2::Event::ProximityIn { surface, .. } => {
                t.on_our_surface = surface.id().as_ptr() as *mut c_void == state.surface_ptr;
                t.moved = false;
                t.pending_down = false;
                t.pending_up = false;
            }
            zwp_tablet_tool_v2::Event::ProximityOut => {
                if t.tip_down && t.on_our_surface {
                    state.events.push(TabletEvent::Up);
                }
                t.tip_down = false;
                t.on_our_surface = false;
                t.pressure = None;
                t.moved = false;
                t.pending_down = false;
                t.pending_up = false;
            }
            zwp_tablet_tool_v2::Event::Motion { x, y } => {
                t.pos = Some((x as f32, y as f32));
                t.moved = true;
            }
            zwp_tablet_tool_v2::Event::Pressure { pressure } => {
                t.pressure = Some((pressure as f32 / 65535.0).clamp(0.0, 1.0));
            }
            zwp_tablet_tool_v2::Event::Down { .. } => {
                t.pending_down = true;
                t.tip_down = true;
            }
            zwp_tablet_tool_v2::Event::Up => {
                t.pending_up = true;
                t.tip_down = false;
            }
            zwp_tablet_tool_v2::Event::Frame { .. } => {
                if t.on_our_surface {
                    if t.pending_down {
                        if let Some((x, y)) = t.pos {
                            state.events.push(TabletEvent::Down { x, y, pressure: t.pressure, eraser: t.is_eraser });
                        }
                    } else if t.moved {
                        if let Some((x, y)) = t.pos {
                            state.events.push(TabletEvent::Move { x, y, pressure: t.pressure });
                        }
                    }
                    if t.pending_up {
                        state.events.push(TabletEvent::Up);
                    }
                }
                t.moved = false;
                t.pending_down = false;
                t.pending_up = false;
            }
            _ => {}
        }
    }
}
