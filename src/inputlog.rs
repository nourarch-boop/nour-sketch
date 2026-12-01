//! Input recorder for finding out what a device really sends (e.g. a Wacom's
//! touch gestures). Started with `--log-input FILE`: every input event is written
//! to FILE, one line each. On the Mac it also records the raw macOS events,
//! including gesture types the window library does not pass on.

use std::fs::File;
use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static LOG: OnceLock<(Mutex<File>, Instant)> = OnceLock::new();

pub fn start(path: &str) {
    if let Ok(f) = File::create(path) {
        let _ = LOG.set((Mutex::new(f), Instant::now()));
        line("recording input");
        #[cfg(target_os = "macos")]
        mac::monitor();
    }
}

pub fn on() -> bool {
    LOG.get().is_some()
}

pub fn line(text: &str) {
    if let Some((f, t0)) = LOG.get() {
        if let Ok(mut f) = f.lock() {
            let _ = writeln!(f, "{:8.3}  {}", t0.elapsed().as_secs_f32(), text);
            let _ = f.flush();
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use block2::RcBlock;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send};

    fn name(t: usize) -> &'static str {
        match t {
            1 => "leftMouseDown",
            2 => "leftMouseUp",
            3 => "rightMouseDown",
            4 => "rightMouseUp",
            5 => "mouseMoved",
            6 => "leftMouseDragged",
            7 => "rightMouseDragged",
            10 => "keyDown",
            11 => "keyUp",
            12 => "flagsChanged",
            18 => "rotate",
            19 => "beginGesture",
            20 => "endGesture",
            22 => "scrollWheel",
            23 => "tabletPoint",
            24 => "tabletProximity",
            25 => "otherMouseDown",
            26 => "otherMouseUp",
            27 => "otherMouseDragged",
            29 => "gesture",
            30 => "magnify",
            31 => "swipe",
            32 => "smartMagnify",
            34 => "pressure",
            37 => "directTouch",
            38 => "changeMode",
            _ => "other",
        }
    }

    /// Writes one line per macOS event the app receives, then lets it carry on as usual.
    pub fn monitor() {
        let block = RcBlock::new(|ev: *mut AnyObject| -> *mut AnyObject {
            if ev.is_null() {
                return ev;
            }
            unsafe {
                let t: usize = msg_send![ev, type];
                let mut text = format!("NSEvent {:2} {}", t, name(t));
                match t {
                    1..=7 | 25..=27 => {
                        let sub: i16 = msg_send![ev, subtype];
                        text += &format!(" subtype={}", sub);
                        if sub == 1 {
                            let p: f32 = msg_send![ev, pressure];
                            text += &format!(" pressure={:.3}", p);
                        }
                    }
                    22 => {
                        let dx: f64 = msg_send![ev, scrollingDeltaX];
                        let dy: f64 = msg_send![ev, scrollingDeltaY];
                        let precise: Bool = msg_send![ev, hasPreciseScrollingDeltas];
                        let phase: usize = msg_send![ev, phase];
                        let momentum: usize = msg_send![ev, momentumPhase];
                        let flags: usize = msg_send![ev, modifierFlags];
                        text += &format!(" dx={:.2} dy={:.2} precise={} phase={} momentum={} flags={:#x}", dx, dy, precise.as_bool(), phase, momentum, flags);
                    }
                    30 => {
                        let m: f64 = msg_send![ev, magnification];
                        let phase: usize = msg_send![ev, phase];
                        text += &format!(" magnification={:.4} phase={}", m, phase);
                    }
                    18 => {
                        let r: f32 = msg_send![ev, rotation];
                        text += &format!(" rotation={:.3}", r);
                    }
                    29 | 31 | 32 | 19 | 20 => {
                        let phase: usize = msg_send![ev, phase];
                        text += &format!(" phase={}", phase);
                    }
                    23 => {
                        let p: f32 = msg_send![ev, pressure];
                        text += &format!(" pressure={:.3}", p);
                    }
                    24 => {
                        let kind: usize = msg_send![ev, pointingDeviceType];
                        let entering: Bool = msg_send![ev, isEnteringProximity];
                        text += &format!(" device={} entering={}", kind, entering.as_bool());
                    }
                    10 | 11 => {
                        let code: u16 = msg_send![ev, keyCode];
                        let flags: usize = msg_send![ev, modifierFlags];
                        text += &format!(" keyCode={} flags={:#x}", code, flags);
                    }
                    12 => {
                        let flags: usize = msg_send![ev, modifierFlags];
                        text += &format!(" flags={:#x}", flags);
                    }
                    _ => {}
                }
                super::line(&text);
            }
            ev
        });
        unsafe {
            let mask: u64 = u64::MAX; // every kind of event
            let _: *mut AnyObject = msg_send![class!(NSEvent), addLocalMonitorForEventsMatchingMask: mask, handler: &*block];
        }
        std::mem::forget(block);
    }
}
