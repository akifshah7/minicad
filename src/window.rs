//! The real window: opens it, copies a canvas onto it and turns SDL's input
//! into the program's own events.

use crate::app::{Button, Event};
use crate::canvas::Canvas;
use crate::sdl;
use std::ffi::{CStr, CString, c_int, c_void};

/// What the window reports: input for the program, or something about the
/// window itself.
pub enum WindowEvent {
    Input(Event),
    /// The window's contents were lost and must be shown again.
    Exposed,
    CloseRequested,
}

pub struct Window {
    handle: *mut c_void,
    cursor_shown: bool,
}

fn last_error() -> String {
    // SAFETY: SDL_GetError always returns a valid, NUL-terminated string.
    unsafe { CStr::from_ptr(sdl::SDL_GetError()).to_string_lossy().into_owned() }
}

impl Window {
    pub fn open(title: &str, w: usize, h: usize) -> Result<Window, String> {
        let title = CString::new(title).map_err(|e| e.to_string())?;
        // SAFETY: plain calls into SDL with valid arguments; the window
        // handle is checked before use and owned by the returned value.
        unsafe {
            if sdl::SDL_Init(sdl::INIT_VIDEO) != 0 {
                return Err(last_error());
            }
            let handle = sdl::SDL_CreateWindow(
                title.as_ptr(),
                sdl::WINDOWPOS_CENTERED,
                sdl::WINDOWPOS_CENTERED,
                w as c_int,
                h as c_int,
                sdl::WINDOW_SHOWN | sdl::WINDOW_RESIZABLE,
            );
            if handle.is_null() {
                let error = last_error();
                sdl::SDL_Quit();
                return Err(error);
            }
            sdl::SDL_SetWindowMinimumSize(handle, 320, 240);
            sdl::SDL_StartTextInput();
            Ok(Window { handle, cursor_shown: true })
        }
    }

    /// False when SDL found no screen and fell back to a window nobody can
    /// see or type into.
    pub fn on_a_screen(&self) -> bool {
        // SAFETY: after SDL_Init the driver name is a valid static string or null.
        let driver = unsafe {
            let name = sdl::SDL_GetCurrentVideoDriver();
            if name.is_null() { String::new() } else { CStr::from_ptr(name).to_string_lossy().into_owned() }
        };
        driver != "offscreen" && driver != "dummy"
    }

    pub fn size(&self) -> (usize, usize) {
        let (mut w, mut h) = (0, 0);
        // SAFETY: the handle is a live window and both pointers are valid.
        unsafe { sdl::SDL_GetWindowSize(self.handle, &mut w, &mut h) };
        (w.max(1) as usize, h.max(1) as usize)
    }

    /// Copies the canvas to the window.
    pub fn present(&mut self, canvas: &Canvas) -> Result<(), String> {
        // SAFETY: the temporary surface only borrows `canvas.px`, which is
        // `w * h` 32-bit pixels and outlives it; SDL only reads from it. The
        // window surface belongs to SDL and is fetched anew each time because
        // a resize replaces it.
        unsafe {
            let target = sdl::SDL_GetWindowSurface(self.handle);
            if target.is_null() {
                return Err(last_error());
            }
            let source = sdl::SDL_CreateRGBSurfaceWithFormatFrom(
                canvas.px.as_ptr() as *mut c_void,
                canvas.w as c_int,
                canvas.h as c_int,
                32,
                (canvas.w * 4) as c_int,
                sdl::PIXELFORMAT_RGB888,
            );
            if source.is_null() {
                return Err(last_error());
            }
            let copied = sdl::SDL_UpperBlit(source, std::ptr::null(), target, std::ptr::null_mut());
            sdl::SDL_FreeSurface(source);
            if copied != 0 || sdl::SDL_UpdateWindowSurface(self.handle) != 0 {
                return Err(last_error());
            }
        }
        Ok(())
    }

    /// Shows or hides the system mouse pointer over the window.
    pub fn show_cursor(&mut self, show: bool) {
        if show != self.cursor_shown {
            self.cursor_shown = show;
            // SAFETY: a plain SDL call.
            unsafe { sdl::SDL_ShowCursor(show as c_int) };
        }
    }

    /// Waits up to `timeout_ms` for the next event.
    pub fn wait_event(&mut self, timeout_ms: i32) -> Option<WindowEvent> {
        let mut raw = sdl::Event::new();
        // SAFETY: `raw` is the size and alignment of SDL_Event.
        if unsafe { sdl::SDL_WaitEventTimeout(&mut raw, timeout_ms) } == 0 {
            return None;
        }
        // An event the program has no use for ends the wait early.
        translate(&raw, shift_held()).or_else(|| self.poll_event())
    }

    /// The next event already waiting, if any.
    pub fn poll_event(&mut self) -> Option<WindowEvent> {
        let mut raw = sdl::Event::new();
        // SAFETY: as in `wait_event`.
        while unsafe { sdl::SDL_PollEvent(&mut raw) } != 0 {
            if let Some(event) = translate(&raw, shift_held()) {
                return Some(event);
            }
        }
        None
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: the handle is live and not used after this.
        unsafe {
            sdl::SDL_DestroyWindow(self.handle);
            sdl::SDL_Quit();
        }
    }
}

/// Whether a Shift key is down, as far as SDL has seen the keyboard.
fn shift_held() -> bool {
    // SAFETY: a plain SDL call that reads SDL's own record of the keys.
    unsafe { sdl::SDL_GetModState() & sdl::KMOD_SHIFT != 0 }
}

/// The program's event for one of SDL's. `shift` is whether a Shift key is
/// held, which SDL does not put in a mouse event.
fn translate(raw: &sdl::Event, shift: bool) -> Option<WindowEvent> {
    use sdl::at;
    let input = |event| Some(WindowEvent::Input(event));
    match raw.kind() {
        sdl::QUIT => Some(WindowEvent::CloseRequested),
        sdl::WINDOWEVENT => match raw.u8_at(at::WINDOW_EVENT) {
            sdl::WINDOWEVENT_EXPOSED => Some(WindowEvent::Exposed),
            sdl::WINDOWEVENT_SIZE_CHANGED => {
                let (w, h) = (raw.i32_at(16).max(1), raw.i32_at(20).max(1));
                input(Event::Resize { w: w as usize, h: h as usize })
            }
            sdl::WINDOWEVENT_LEAVE => input(Event::MouseLeave),
            _ => None,
        },
        sdl::KEYDOWN => match raw.i32_at(at::KEY_SYM) {
            sdl::K_RETURN | sdl::K_KP_ENTER => input(Event::Enter),
            sdl::K_BACKSPACE => input(Event::Backspace),
            sdl::K_ESCAPE => input(Event::Escape),
            sdl::K_DELETE => input(Event::Delete),
            sdl::K_PAGEUP => input(Event::PageUp),
            sdl::K_PAGEDOWN => input(Event::PageDown),
            _ => None,
        },
        sdl::TEXTINPUT => {
            let bytes = &raw.0[at::TEXT..at::TEXT + at::TEXT_LEN];
            let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
            let text = String::from_utf8_lossy(&bytes[..len]).into_owned();
            input(Event::Text(text))
        }
        sdl::MOUSEMOTION => input(Event::MouseMove { x: raw.i32_at(at::MOTION_X), y: raw.i32_at(at::MOTION_Y) }),
        kind @ (sdl::MOUSEBUTTONDOWN | sdl::MOUSEBUTTONUP) => {
            let button = match raw.u8_at(at::BUTTON) {
                sdl::BUTTON_LEFT => Button::Left,
                sdl::BUTTON_MIDDLE => Button::Middle,
                sdl::BUTTON_RIGHT => Button::Right,
                _ => return None,
            };
            if kind == sdl::MOUSEBUTTONDOWN {
                input(Event::MouseDown { button, x: raw.i32_at(at::BUTTON_X), y: raw.i32_at(at::BUTTON_Y), shift })
            } else {
                input(Event::MouseUp { button })
            }
        }
        sdl::MOUSEWHEEL => {
            let mut notches = raw.f32_at(at::WHEEL_PRECISE_Y) as f64;
            if raw.u32_at(at::WHEEL_DIRECTION) == sdl::MOUSEWHEEL_FLIPPED {
                notches = -notches;
            }
            (notches != 0.0 && notches.is_finite()).then_some(WindowEvent::Input(Event::Wheel { notches }))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(kind: u32, fill: impl Fn(&mut sdl::Event)) -> sdl::Event {
        let mut e = sdl::Event::new();
        e.0[..4].copy_from_slice(&kind.to_ne_bytes());
        fill(&mut e);
        e
    }

    fn put(e: &mut sdl::Event, at: usize, v: i32) {
        e.0[at..at + 4].copy_from_slice(&v.to_ne_bytes());
    }

    fn input(e: sdl::Event) -> Option<Event> {
        match translate(&e, false) {
            Some(WindowEvent::Input(event)) => Some(event),
            _ => None,
        }
    }

    #[test]
    fn sdl_events_become_program_events() {
        assert_eq!(std::mem::size_of::<sdl::Event>(), 56);
        assert!(matches!(translate(&raw(sdl::QUIT, |_| {}), false), Some(WindowEvent::CloseRequested)));
        assert_eq!(
            input(raw(sdl::TEXTINPUT, |e| e.0[12..17].copy_from_slice(b"@5,0\0"))),
            Some(Event::Text("@5,0".into()))
        );
        // what a keyboard sends for a sign with more than one byte, and a space, as they are
        let signs = "\u{d8}8 \u{b1}0.1 45\u{b0}";
        assert_eq!(
            input(raw(sdl::TEXTINPUT, |e| e.0[12..12 + signs.len()].copy_from_slice(signs.as_bytes()))),
            Some(Event::Text(signs.into()))
        );
        assert_eq!(input(raw(sdl::KEYDOWN, |e| put(e, 20, 13))), Some(Event::Enter));
        assert_eq!(input(raw(sdl::KEYDOWN, |e| put(e, 20, 0x4000_0058))), Some(Event::Enter));
        assert_eq!(input(raw(sdl::KEYDOWN, |e| put(e, 20, 8))), Some(Event::Backspace));
        assert_eq!(input(raw(sdl::KEYDOWN, |e| put(e, 20, 27))), Some(Event::Escape));
        assert_eq!(input(raw(sdl::KEYDOWN, |e| put(e, 20, 127))), Some(Event::Delete));
        assert_eq!(input(raw(sdl::KEYDOWN, |e| put(e, 20, 0x4000_004b))), Some(Event::PageUp));
        assert_eq!(input(raw(sdl::KEYDOWN, |e| put(e, 20, 0x4000_004e))), Some(Event::PageDown));
        assert_eq!(input(raw(sdl::KEYDOWN, |e| put(e, 20, 'a' as i32))), None);
        assert_eq!(
            input(raw(sdl::MOUSEMOTION, |e| {
                put(e, 20, 300);
                put(e, 24, -4);
            })),
            Some(Event::MouseMove { x: 300, y: -4 })
        );
        assert_eq!(
            input(raw(sdl::MOUSEBUTTONDOWN, |e| {
                e.0[16] = 2;
                put(e, 20, 7);
                put(e, 24, 9);
            })),
            Some(Event::MouseDown { button: Button::Middle, x: 7, y: 9, shift: false })
        );
        // Shift is not in SDL's mouse event; it is passed in beside it
        let down = raw(sdl::MOUSEBUTTONDOWN, |e| {
            e.0[16] = 1;
            put(e, 20, 7);
            put(e, 24, 9);
        });
        assert!(matches!(
            translate(&down, true),
            Some(WindowEvent::Input(Event::MouseDown { button: Button::Left, x: 7, y: 9, shift: true }))
        ));
        assert_eq!(input(raw(sdl::MOUSEBUTTONUP, |e| e.0[16] = 3)), Some(Event::MouseUp { button: Button::Right }));
        assert_eq!(input(raw(sdl::MOUSEBUTTONDOWN, |e| e.0[16] = 8)), None);
        let wheel = |y: f32, flipped: i32| {
            input(raw(sdl::MOUSEWHEEL, |e| {
                e.0[32..36].copy_from_slice(&y.to_ne_bytes());
                put(e, 24, flipped);
            }))
        };
        assert_eq!(wheel(1.0, 0), Some(Event::Wheel { notches: 1.0 }));
        assert_eq!(wheel(-2.0, 0), Some(Event::Wheel { notches: -2.0 }));
        assert_eq!(wheel(1.0, 1), Some(Event::Wheel { notches: -1.0 }));
        assert_eq!(wheel(0.0, 0), None);
        assert_eq!(
            input(raw(sdl::WINDOWEVENT, |e| {
                e.0[12] = 6;
                put(e, 16, 1000);
                put(e, 20, 700);
            })),
            Some(Event::Resize { w: 1000, h: 700 })
        );
        assert_eq!(input(raw(sdl::WINDOWEVENT, |e| e.0[12] = 11)), Some(Event::MouseLeave));
        assert!(matches!(translate(&raw(sdl::WINDOWEVENT, |e| e.0[12] = 3), false), Some(WindowEvent::Exposed)));
        assert!(translate(&raw(0x7777, |_| {}), false).is_none());
    }
}
