//! Nour Sketch V1.0 — a sketch-only app with a rotating Tool Knob.
//! Written in Rust: winit opens the window, wgpu (through `pixels`) shows the
//! frame, and everything on screen is drawn by this app's own code.

mod app;
mod colours;
mod doc;
mod draw;
mod icons;
mod inkfx;
mod inputlog;
mod knob;
mod script;
mod store;
mod stroke;
#[cfg(target_os = "linux")]
mod tablet;
mod text;
mod theme;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pixels::{Pixels, PixelsBuilder, SurfaceTexture};
use tiny_skia::PixmapMut;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key as WKey, NamedKey};
use winit::window::{CursorIcon, Window, WindowId};

use app::{App, Cursor, Key, Request, TouchPhase};

struct Opts {
    data_dir: PathBuf,
    snapshot: bool,
    size: (f32, f32),
    scale: f32,
    script: String,
    test_window: bool,
    quit_after: Option<f32>,
    log_input: Option<String>,
}

fn parse_args() -> Opts {
    let args: Vec<String> = std::env::args().collect();
    let mut o = Opts {
        data_dir: dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("Nour Sketch"),
        snapshot: false,
        size: (1440.0, 900.0),
        scale: 2.0,
        script: String::new(),
        test_window: false,
        quit_after: None,
        log_input: None,
    };
    let mut i = 1;
    while i < args.len() {
        let next = args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--data-dir" => {
                o.data_dir = PathBuf::from(&next);
                i += 1;
            }
            "--snapshot" => o.snapshot = true,
            "--size" => {
                if let Some((a, b)) = next.split_once('x') {
                    o.size = (a.parse().unwrap_or(1440.0), b.parse().unwrap_or(900.0));
                }
                i += 1;
            }
            "--scale" => {
                o.scale = next.parse().unwrap_or(2.0);
                i += 1;
            }
            "--script" => {
                o.script = next;
                i += 1;
            }
            "--test-window" => o.test_window = true,
            "--log-input" => {
                o.log_input = Some(next.clone());
                i += 1;
            }
            "--quit-after" => {
                o.quit_after = next.parse().ok();
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    o
}

#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Clone, Copy)]
struct CGSize {
    width: f64,
    height: f64,
}

#[cfg(target_os = "macos")]
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGDisplayIsBuiltin(display: u32) -> u32;
    fn CGDisplayScreenSize(display: u32) -> CGSize;
}

/// How much larger to draw the interface on the window's screen, so it has a
/// comfortable physical size: a small screen set to a high resolution (the 13-inch
/// Wacom at 2560 × 1440 points packs about 8.7 points per millimetre) gets everything
/// enlarged, up to 1.5 ×. Ordinary screens stay at 1: a MacBook at its default (about
/// 5) or at "more space" (about 6), or a 27-inch monitor (about 4.3).
/// NOUR_SKETCH_UI_SCALE overrides it (for trying other sizes).
fn ui_scale(win: &Window) -> f32 {
    if let Some(v) = std::env::var("NOUR_SKETCH_UI_SCALE").ok().and_then(|v| v.parse::<f32>().ok()) {
        return v.clamp(0.75, 2.0);
    }
    #[cfg(target_os = "macos")]
    if let Some(m) = win.current_monitor() {
        use winit::platform::macos::MonitorHandleExtMacOS;
        let mm = unsafe { CGDisplayScreenSize(m.native_id()) }.width as f32;
        if mm > 50.0 {
            let points = m.size().width as f32 / m.scale_factor() as f32;
            return ((points / mm) / 6.0).clamp(1.0, 1.5);
        }
    }
    let _ = win;
    1.0
}

/// True for the laptop's own screen (test windows go there, never on an external monitor).
#[cfg(target_os = "macos")]
fn is_builtin(m: &winit::monitor::MonitorHandle) -> bool {
    use winit::platform::macos::MonitorHandleExtMacOS;
    unsafe { CGDisplayIsBuiltin(m.native_id()) != 0 }
}

#[cfg(not(target_os = "macos"))]
fn is_builtin(m: &winit::monitor::MonitorHandle) -> bool {
    m.name().is_some_and(|n| n.to_lowercase().contains("built-in") || n.starts_with("eDP"))
}

/// The pen pressure of the mouse event macOS is delivering right now, when it comes
/// from a drawing tablet such as a Wacom (winit does not pass it on). None for a mouse.
#[cfg(target_os = "macos")]
fn mac_pen_pressure() -> Option<f32> {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if app.is_null() {
            return None;
        }
        let ev: *mut AnyObject = msg_send![app, currentEvent];
        if ev.is_null() {
            return None;
        }
        // left mouse down / up, mouse moved, left mouse dragged
        let kind: usize = msg_send![ev, type];
        if !matches!(kind, 1 | 2 | 5 | 6) {
            return None;
        }
        // NSEventSubtypeTabletPoint
        let sub: i16 = msg_send![ev, subtype];
        if sub != 1 {
            return None;
        }
        let p: f32 = msg_send![ev, pressure];
        Some(p.clamp(0.0, 1.0))
    }
}

#[cfg(not(target_os = "macos"))]
fn mac_pen_pressure() -> Option<f32> {
    None
}

struct Runner {
    opts: Opts,
    window: Option<Arc<Window>>,
    pixels: Option<Pixels<'static>>,
    app: Option<App>,
    #[cfg(target_os = "linux")]
    tablet: Option<tablet::WaylandTablet>,
    cursor: Cursor,
    quit_at: Option<Instant>,
    /// The interface scale for the window's screen (see ui_scale).
    ui: f32,
}

fn cursor_icon(c: Cursor) -> CursorIcon {
    match c {
        Cursor::Default => CursorIcon::Default,
        Cursor::Pointer => CursorIcon::Pointer,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::Grabbing => CursorIcon::Grabbing,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::Hidden => CursorIcon::Default,
        Cursor::Text => CursorIcon::Text,
        Cursor::Move => CursorIcon::Move,
        Cursor::Scrub => CursorIcon::EwResize,
        Cursor::ResizeNwse => CursorIcon::NwseResize,
        Cursor::ResizeNesw => CursorIcon::NeswResize,
    }
}

impl Runner {
    fn after_event(&mut self, el: &ActiveEventLoop) {
        let (Some(app), Some(win)) = (self.app.as_mut(), self.window.as_ref()) else { return };
        match app.request.take() {
            Some(Request::Paste) => {
                let mut done = false;
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    if let Ok(img) = cb.get_image() {
                        done = app.paste_rgba(img.width as u32, img.height as u32, &img.bytes, None);
                    }
                    if !done {
                        if let Ok(files) = cb.get().file_list() {
                            for f in files {
                                match app.paste_file(&f, None) {
                                    Ok(()) => {
                                        done = true;
                                        break;
                                    }
                                    Err(e) => app.status = e,
                                }
                            }
                        }
                    }
                }
                if !done && app.status.is_empty() {
                    app.status = app::key(
                        "Nothing to paste. Take a screenshot with ⌃⇧⌘4 (copies it), or drop a picture on the sheet.",
                        "Nothing to paste. Copy a screenshot to the clipboard first, or drop a picture on the sheet.",
                    )
                    .into();
                }
                app.dirty = true;
            }
            Some(Request::PickFolder) => {
                let picked = rfd::FileDialog::new().set_title("Folder for saved sketches").set_directory(&app.save_dir).pick_folder();
                if let Some(dir) = picked {
                    app.set_save_dir(dir);
                }
                app.dirty = true;
            }
            None => {}
        }
        if app.quit_now {
            el.exit();
            return;
        }
        let c = app.cursor();
        if c != self.cursor {
            // the Qalam draws its own nib pointer, so the system one hides meanwhile
            if c == Cursor::Hidden || self.cursor == Cursor::Hidden {
                win.set_cursor_visible(c != Cursor::Hidden);
            }
            self.cursor = c;
            if c != Cursor::Hidden {
                win.set_cursor(cursor_icon(c));
            }
        }
        if app.dirty {
            win.request_redraw();
        }
    }

    #[cfg(target_os = "linux")]
    fn poll_tablet(&mut self, el: &ActiveEventLoop) {
        let ui = self.ui;
        let Some(tab) = self.tablet.as_mut() else { return };
        let events = tab.poll();
        if events.is_empty() {
            return;
        }
        if let Some(app) = self.app.as_mut() {
            for ev in events {
                match ev {
                    // (positions in window points; the interface scale applies here too)
                    tablet::TabletEvent::Move { x, y, pressure } => app.pen_move(x / ui, y / ui, pressure),
                    tablet::TabletEvent::Down { x, y, pressure, eraser } => app.pen_down(x / ui, y / ui, pressure, eraser),
                    tablet::TabletEvent::Up => app.pen_up(),
                }
            }
        }
        self.after_event(el);
    }

    fn tablet_in_proximity(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.tablet.as_ref().is_some_and(|t| t.in_proximity())
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }
}

impl ApplicationHandler for Runner {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes()
            .with_title("Nour Sketch")
            .with_inner_size(LogicalSize::new(1440.0, 900.0))
            .with_min_inner_size(LogicalSize::new(1240.0, 720.0));
        if self.opts.test_window {
            // Tests open on the Mac's own screen and never take the keyboard.
            let builtin = el.available_monitors().find(is_builtin);
            match builtin {
                Some(m) => {
                    let p = m.position();
                    let sf = m.scale_factor();
                    let pos = LogicalPosition::new(p.x as f64 / sf + 40.0, p.y as f64 / sf + 60.0);
                    attrs = attrs.with_position(pos).with_inner_size(LogicalSize::new(1300.0, 820.0));
                }
                None => eprintln!("no built-in screen found; opening where the system puts it"),
            }
            attrs = attrs.with_active(false);
        }
        #[cfg(target_os = "linux")]
        {
            // the name the Linux desktop uses to match the menu entry and its icon
            use winit::platform::wayland::WindowAttributesExtWayland;
            use winit::platform::x11::WindowAttributesExtX11;
            attrs = WindowAttributesExtWayland::with_name(attrs, "nour-sketch", "nour-sketch");
            attrs = WindowAttributesExtX11::with_name(attrs, "nour-sketch", "Nour Sketch");
            if let Ok(img) = image::load_from_memory(include_bytes!("../assets/icon-256.png")) {
                let img = img.to_rgba8();
                let (w, h) = img.dimensions();
                if let Ok(icon) = winit::window::Icon::from_rgba(img.into_raw(), w, h) {
                    attrs = attrs.with_window_icon(Some(icon));
                }
            }
        }
        let window = Arc::new(el.create_window(attrs).expect("window"));
        self.ui = ui_scale(&window);
        if self.ui > 1.01 && !self.opts.test_window {
            // a larger interface needs a larger window to keep the same room
            if let Some(m) = window.current_monitor() {
                let msf = m.scale_factor();
                let (mw, mh) = (m.size().width as f64 / msf, m.size().height as f64 / msf);
                let ui = self.ui as f64;
                let _ = window.request_inner_size(LogicalSize::new((1440.0 * ui).min(mw - 40.0), (900.0 * ui).min(mh - 80.0)));
            }
        }
        let size = window.inner_size();
        let sf = window.scale_factor() as f32 * self.ui;
        let surface = SurfaceTexture::new(size.width.max(1), size.height.max(1), window.clone());
        // Metal on the Mac, Vulkan on Linux; OpenGL as a fallback where Vulkan is missing.
        let pixels = PixelsBuilder::new(size.width.max(1), size.height.max(1), surface)
            .wgpu_backend(pixels::wgpu::Backends::PRIMARY | pixels::wgpu::Backends::GL)
            // show each frame as soon as it is ready (the system compositor prevents tearing):
            // the pen line follows the pen more closely
            .enable_vsync(false)
            .build()
            .expect("could not start the graphics (Metal / Vulkan / OpenGL)");
        let app = App::new(self.opts.data_dir.clone(), size.width as f32 / sf, size.height as f32 / sf, sf);
        if let Some(path) = &self.opts.log_input {
            inputlog::start(path);
        }
        #[cfg(target_os = "linux")]
        {
            self.tablet = tablet::WaylandTablet::new(&window);
        }
        self.pixels = Some(pixels);
        self.app = Some(app);
        self.window = Some(window.clone());
        if let Some(secs) = self.opts.quit_after {
            self.quit_at = Some(Instant::now() + Duration::from_secs_f32(secs));
        }
        window.request_redraw();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if inputlog::on() && !matches!(event, WindowEvent::CursorMoved { .. } | WindowEvent::RedrawRequested) {
            inputlog::line(&format!("winit {:?}", event));
        }
        let Some(win) = self.window.clone() else { return };
        // the window may have moved to another screen: measure again
        if matches!(event, WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. } | WindowEvent::Resized(_)) {
            let ui = ui_scale(&win);
            if (ui - self.ui).abs() > 0.01 {
                self.ui = ui;
                let sz = win.inner_size();
                if let Some(app) = self.app.as_mut() {
                    let es = win.scale_factor() as f32 * ui;
                    app.resize(sz.width as f32 / es, sz.height as f32 / es, es);
                    app.dirty = true;
                }
                win.request_redraw();
            }
        }
        let sf = win.scale_factor() as f32 * self.ui;
        match event {
            WindowEvent::CloseRequested => {
                if let Some(app) = self.app.as_mut() {
                    if app.begin_close() {
                        el.exit();
                        return;
                    }
                }
            }
            WindowEvent::DroppedFile(path) => {
                if let Some(app) = self.app.as_mut() {
                    let at = app.ptr;
                    if let Err(e) = app.paste_file(&path, Some(at)) {
                        app.status = e;
                    }
                    app.dirty = true;
                }
            }
            WindowEvent::Resized(sz) => {
                if sz.width > 0 && sz.height > 0 {
                    if let Some(px) = self.pixels.as_mut() {
                        let _ = px.resize_surface(sz.width, sz.height);
                        let _ = px.resize_buffer(sz.width, sz.height);
                    }
                    if let Some(app) = self.app.as_mut() {
                        app.resize(sz.width as f32 / sf, sz.height as f32 / sf, sf);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                #[cfg(target_os = "linux")]
                self.poll_tablet(el);
                if let (Some(app), Some(px)) = (self.app.as_mut(), self.pixels.as_mut()) {
                    let busy = app.tick();
                    let tex = px.texture();
                    let (w, h) = (tex.width(), tex.height());
                    if let Some(mut pm) = PixmapMut::from_bytes(px.frame_mut(), w, h) {
                        app.render(&mut pm);
                    }
                    if let Err(e) = px.render() {
                        eprintln!("render: {e}");
                    }
                    if busy {
                        win.request_redraw();
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if !self.tablet_in_proximity() {
                    if let Some(app) = self.app.as_mut() {
                        let (x, y) = (position.x as f32 / sf, position.y as f32 / sf);
                        match mac_pen_pressure() {
                            Some(p) => app.pen_move(x, y, Some(p)),
                            None => app.pointer_move(x, y),
                        }
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if !self.tablet_in_proximity() {
                    if let Some(app) = self.app.as_mut() {
                        let (x, y) = app.ptr;
                        match (button, state) {
                            (MouseButton::Left | MouseButton::Other(0x14a), ElementState::Pressed) => match mac_pen_pressure() {
                                Some(p) => app.pen_down(x, y, Some(p), false),
                                None => app.pointer_down(x, y),
                            },
                            (MouseButton::Left | MouseButton::Other(0x14a), ElementState::Released) => app.pen_up(),
                            (MouseButton::Right, ElementState::Pressed) => app.pointer_down_right(x, y),
                            _ => {}
                        }
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if let Some(app) = self.app.as_mut() {
                    match delta {
                        MouseScrollDelta::LineDelta(x, y) => app.wheel(x, y, false),
                        MouseScrollDelta::PixelDelta(p) => app.wheel(p.x as f32 / sf, p.y as f32 / sf, true),
                    }
                }
            }
            WindowEvent::Touch(t) => {
                let pen_hovering = self.tablet_in_proximity();
                if let Some(app) = self.app.as_mut() {
                    let phase = match t.phase {
                        winit::event::TouchPhase::Started => TouchPhase::Start,
                        winit::event::TouchPhase::Moved => TouchPhase::Move,
                        winit::event::TouchPhase::Ended => TouchPhase::End,
                        winit::event::TouchPhase::Cancelled => TouchPhase::Cancel,
                    };
                    // the pen is hovering over the screen: a touch now is the writing hand
                    if pen_hovering && phase == TouchPhase::Start {
                        app.note_pen_near();
                    }
                    app.touch(t.id, phase, t.location.x as f32 / sf, t.location.y as f32 / sf);
                }
            }
            WindowEvent::PinchGesture { delta, .. } => {
                if let Some(app) = self.app.as_mut() {
                    app.pinch(delta as f32);
                }
            }
            WindowEvent::ModifiersChanged(m) => {
                if let Some(app) = self.app.as_mut() {
                    let st = m.state();
                    app.shift = st.shift_key();
                    app.cmd = st.super_key() || (cfg!(not(target_os = "macos")) && st.control_key());
                    app.zoom_key = st.control_key() || st.alt_key();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let Some(app) = self.app.as_mut() {
                    let down = event.state == ElementState::Pressed;
                    let k = match &event.logical_key {
                        WKey::Named(NamedKey::ArrowLeft) => Some(Key::Left),
                        WKey::Named(NamedKey::ArrowRight) => Some(Key::Right),
                        WKey::Named(NamedKey::ArrowUp) => Some(Key::Up),
                        WKey::Named(NamedKey::ArrowDown) => Some(Key::Down),
                        WKey::Named(NamedKey::Backspace) => Some(Key::Backspace),
                        WKey::Named(NamedKey::Delete) => Some(Key::Delete),
                        WKey::Named(NamedKey::Escape) => Some(Key::Escape),
                        WKey::Named(NamedKey::Enter) => Some(Key::Enter),
                        WKey::Named(NamedKey::Space) => Some(Key::Space),
                        WKey::Character(c) => c.chars().next().map(Key::Char),
                        _ => None,
                    };
                    if let Some(k) = k {
                        app.key(k, down);
                    }
                    if down {
                        if let Some(t) = &event.text {
                            if !t.chars().any(|c| c.is_control()) {
                                app.text(t);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        self.after_event(el);
    }

    fn exiting(&mut self, _el: &ActiveEventLoop) {
        // Quit from the Dock: no question possible, but the sheet is always kept.
        if let Some(app) = self.app.as_mut() {
            app.flush_save();
        }
        // Let go of the Wayland pen connection while the display still exists.
        #[cfg(target_os = "linux")]
        {
            self.tablet = None;
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        #[cfg(target_os = "linux")]
        self.poll_tablet(el);
        if let Some(app) = self.app.as_mut() {
            app.maybe_save();
        }
        if let Some(t) = self.quit_at {
            if Instant::now() >= t {
                if let Some(app) = self.app.as_mut() {
                    app.flush_save();
                }
                el.exit();
                return;
            }
            el.set_control_flow(ControlFlow::WaitUntil(t.min(Instant::now() + Duration::from_secs(2))));
        } else {
            el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_secs(2)));
        }
    }
}

fn main() {
    let opts = parse_args();
    if opts.snapshot {
        let (w, h) = opts.size;
        if let Err(e) = script::run(opts.data_dir.clone(), w, h, opts.scale, &opts.script) {
            eprintln!("script failed: {e}");
            std::process::exit(1);
        }
        return;
    }
    // Every pointer movement, not one per screen refresh: smoother strokes.
    #[cfg(target_os = "macos")]
    unsafe {
        let _: () = objc2::msg_send![objc2::class!(NSEvent), setMouseCoalescingEnabled: false];
    }
    #[cfg(target_os = "macos")]
    let event_loop = {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        let mut b = EventLoop::builder();
        // No standard menu: its Quit item would close the app without asking to save.
        // ⌘Q and ⌘W are handled by the app itself.
        b.with_default_menu(false);
        if opts.test_window {
            b.with_activate_ignoring_other_apps(false);
        }
        b.build().expect("event loop")
    };
    #[cfg(not(target_os = "macos"))]
    let event_loop = EventLoop::new().expect("event loop");
    let mut runner = Runner {
        opts,
        window: None,
        pixels: None,
        app: None,
        #[cfg(target_os = "linux")]
        tablet: None,
        ui: 1.0,
        cursor: Cursor::Default,
        quit_at: None,
    };
    if let Err(e) = event_loop.run_app(&mut runner) {
        eprintln!("Nour Sketch stopped: {e}");
    }
}
