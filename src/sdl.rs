//! The handful of SDL2 functions and constants the window needs, declared by
//! hand (there is no SDL crate here). Values and field offsets are those of
//! SDL 2.30's headers on 64-bit Linux.

#![allow(non_snake_case)]

use std::ffi::{c_char, c_int, c_void};

pub const INIT_VIDEO: u32 = 0x20;
pub const WINDOWPOS_CENTERED: c_int = 0x2fff_0000;
pub const WINDOW_SHOWN: u32 = 0x4;
pub const WINDOW_RESIZABLE: u32 = 0x20;
/// 32 bits per pixel, 0x00RRGGBB.
pub const PIXELFORMAT_RGB888: u32 = 0x1616_1804;

pub const QUIT: u32 = 0x100;
pub const WINDOWEVENT: u32 = 0x200;
pub const KEYDOWN: u32 = 0x300;
pub const TEXTINPUT: u32 = 0x303;
pub const MOUSEMOTION: u32 = 0x400;
pub const MOUSEBUTTONDOWN: u32 = 0x401;
pub const MOUSEBUTTONUP: u32 = 0x402;
pub const MOUSEWHEEL: u32 = 0x403;

pub const WINDOWEVENT_EXPOSED: u8 = 3;
pub const WINDOWEVENT_SIZE_CHANGED: u8 = 6;
pub const WINDOWEVENT_LEAVE: u8 = 11;

pub const K_BACKSPACE: i32 = 8;
pub const K_RETURN: i32 = 13;
pub const K_ESCAPE: i32 = 27;
pub const K_DELETE: i32 = 127;
pub const K_KP_ENTER: i32 = 0x4000_0058;
pub const K_PAGEUP: i32 = 0x4000_004b;
pub const K_PAGEDOWN: i32 = 0x4000_004e;

pub const BUTTON_LEFT: u8 = 1;
pub const BUTTON_MIDDLE: u8 = 2;
pub const BUTTON_RIGHT: u8 = 3;

pub const MOUSEWHEEL_FLIPPED: u32 = 1;

/// Either Shift key, in what `SDL_GetModState` returns.
pub const KMOD_SHIFT: c_int = 0x0003;

/// `SDL_Event`: a 56-byte union whose first field is the event type. The
/// fields used are read by offset.
#[repr(C, align(8))]
pub struct Event(pub [u8; 56]);

impl Event {
    pub fn new() -> Event {
        Event([0; 56])
    }

    pub fn u8_at(&self, at: usize) -> u8 {
        self.0[at]
    }

    pub fn u32_at(&self, at: usize) -> u32 {
        u32::from_ne_bytes(self.0[at..at + 4].try_into().unwrap())
    }

    pub fn i32_at(&self, at: usize) -> i32 {
        self.u32_at(at) as i32
    }

    pub fn f32_at(&self, at: usize) -> f32 {
        f32::from_bits(self.u32_at(at))
    }

    pub fn kind(&self) -> u32 {
        self.u32_at(0)
    }
}

/// Offsets into `Event` for each kind of event.
pub mod at {
    pub const WINDOW_EVENT: usize = 12;
    pub const KEY_SYM: usize = 20;
    pub const TEXT: usize = 12;
    pub const TEXT_LEN: usize = 32;
    pub const MOTION_X: usize = 20;
    pub const MOTION_Y: usize = 24;
    pub const BUTTON: usize = 16;
    pub const BUTTON_X: usize = 20;
    pub const BUTTON_Y: usize = 24;
    pub const WHEEL_DIRECTION: usize = 24;
    pub const WHEEL_PRECISE_Y: usize = 32;
}

#[link(name = "SDL2")]
unsafe extern "C" {
    pub fn SDL_Init(flags: u32) -> c_int;
    pub fn SDL_Quit();
    pub fn SDL_GetError() -> *const c_char;
    pub fn SDL_GetCurrentVideoDriver() -> *const c_char;
    pub fn SDL_CreateWindow(title: *const c_char, x: c_int, y: c_int, w: c_int, h: c_int, flags: u32) -> *mut c_void;
    pub fn SDL_DestroyWindow(window: *mut c_void);
    pub fn SDL_SetWindowMinimumSize(window: *mut c_void, w: c_int, h: c_int);
    pub fn SDL_GetWindowSize(window: *mut c_void, w: *mut c_int, h: *mut c_int);
    pub fn SDL_GetWindowSurface(window: *mut c_void) -> *mut c_void;
    pub fn SDL_UpdateWindowSurface(window: *mut c_void) -> c_int;
    pub fn SDL_CreateRGBSurfaceWithFormatFrom(
        pixels: *mut c_void,
        w: c_int,
        h: c_int,
        depth: c_int,
        pitch: c_int,
        format: u32,
    ) -> *mut c_void;
    pub fn SDL_FreeSurface(surface: *mut c_void);
    /// `SDL_BlitSurface` in the headers is a macro for this.
    pub fn SDL_UpperBlit(src: *mut c_void, src_rect: *const c_void, dst: *mut c_void, dst_rect: *mut c_void) -> c_int;
    pub fn SDL_PollEvent(event: *mut Event) -> c_int;
    pub fn SDL_WaitEventTimeout(event: *mut Event, timeout_ms: c_int) -> c_int;
    pub fn SDL_StartTextInput();
    pub fn SDL_ShowCursor(toggle: c_int) -> c_int;
    pub fn SDL_GetModState() -> c_int;
}
