use core::ops::{BitOr, BitOrAssign};

use crate::{
    error::{Result, from_result, from_result_with_len},
    ffi,
    terminal::Terminal,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mods(u16);

impl Mods {
    pub const SHIFT: Self = Self(1);
    pub const CTRL: Self = Self(2);
    pub const ALT: Self = Self(4);
    pub const SUPER: Self = Self(8);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn bits(self) -> u16 {
        self.0
    }
}

impl BitOr for Mods {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for Mods {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Release = 0,
    Press = 1,
    Repeat = 2,
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Unidentified = 0,
    Backquote = 1,
    Backslash = 2,
    BracketLeft = 3,
    BracketRight = 4,
    Comma = 5,
    Digit0 = 6,
    Digit1 = 7,
    Digit2 = 8,
    Digit3 = 9,
    Digit4 = 10,
    Digit5 = 11,
    Digit6 = 12,
    Digit7 = 13,
    Digit8 = 14,
    Digit9 = 15,
    Equal = 16,
    A = 20,
    B = 21,
    C = 22,
    D = 23,
    E = 24,
    F = 25,
    G = 26,
    H = 27,
    I = 28,
    J = 29,
    K = 30,
    L = 31,
    M = 32,
    N = 33,
    O = 34,
    P = 35,
    Q = 36,
    R = 37,
    S = 38,
    T = 39,
    U = 40,
    V = 41,
    W = 42,
    X = 43,
    Y = 44,
    Z = 45,
    Minus = 46,
    Period = 47,
    Quote = 48,
    Semicolon = 49,
    Slash = 50,
    Backspace = 53,
    Enter = 58,
    Space = 63,
    Tab = 64,
    Delete = 68,
    End = 69,
    Home = 71,
    Insert = 72,
    PageDown = 73,
    PageUp = 74,
    ArrowDown = 75,
    ArrowLeft = 76,
    ArrowRight = 77,
    ArrowUp = 78,
    Escape = 120,
    F1 = 121,
    F2 = 122,
    F3 = 123,
    F4 = 124,
    F5 = 125,
    F6 = 126,
    F7 = 127,
    F8 = 128,
    F9 = 129,
    F10 = 130,
    F11 = 131,
    F12 = 132,
}

pub struct Encoder {
    raw: ffi::KeyEncoder,
}

impl Encoder {
    pub fn new() -> Result<Self> {
        let mut raw = core::ptr::null_mut();
        from_result(unsafe { ffi::ghostty_key_encoder_new(core::ptr::null(), &mut raw) })?;
        Ok(Self { raw })
    }

    pub fn set_options_from_terminal(&mut self, terminal: &Terminal) -> &mut Self {
        let _ = unsafe { ffi::ghostty_key_encoder_set_from_terminal(self.raw, terminal.as_raw()) };
        self
    }

    pub fn encode_to_vec(&mut self, event: &Event, vec: &mut Vec<u8>) -> Result<()> {
        if vec.capacity() < 32 {
            vec.reserve(32);
        }
        loop {
            let spare = vec.spare_capacity_mut();
            let mut written = 0usize;
            let result = unsafe {
                ffi::ghostty_key_encoder_encode(self.raw, event.raw, spare.as_mut_ptr().cast(), spare.len(), &mut written)
            };
            match from_result_with_len(result, written) {
                Ok(n) => {
                    unsafe { vec.set_len(vec.len() + n) };
                    return Ok(());
                }
                Err(crate::Error::OutOfSpace { required }) => {
                    vec.reserve(required.saturating_sub(vec.capacity() - vec.len()).max(1));
                }
                Err(err) => return Err(err),
            }
        }
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe { ffi::ghostty_key_encoder_free(self.raw) };
    }
}

pub struct Event {
    raw: ffi::KeyEvent,
    text: Option<String>,
}

impl Event {
    pub fn new() -> Result<Self> {
        let mut raw = core::ptr::null_mut();
        from_result(unsafe { ffi::ghostty_key_event_new(core::ptr::null(), &mut raw) })?;
        Ok(Self { raw, text: None })
    }

    pub fn set_action(&mut self, action: Action) -> &mut Self {
        unsafe { ffi::ghostty_key_event_set_action(self.raw, action as i32) };
        self
    }

    pub fn set_key(&mut self, key: Key) -> &mut Self {
        unsafe { ffi::ghostty_key_event_set_key(self.raw, key as i32) };
        self
    }

    pub fn set_mods(&mut self, mods: Mods) -> &mut Self {
        unsafe { ffi::ghostty_key_event_set_mods(self.raw, mods.bits()) };
        self
    }

    pub fn set_consumed_mods(&mut self, mods: Mods) -> &mut Self {
        unsafe { ffi::ghostty_key_event_set_consumed_mods(self.raw, mods.bits()) };
        self
    }

    pub fn set_unshifted_codepoint(&mut self, codepoint: char) -> &mut Self {
        unsafe { ffi::ghostty_key_event_set_unshifted_codepoint(self.raw, codepoint as u32) };
        self
    }

    pub fn set_utf8<S: Into<String>>(&mut self, text: Option<S>) -> &mut Self {
        self.text = text.map(Into::into);
        match &self.text {
            Some(text) => unsafe { ffi::ghostty_key_event_set_utf8(self.raw, text.as_ptr().cast(), text.len()) },
            None => unsafe { ffi::ghostty_key_event_set_utf8(self.raw, core::ptr::null(), 0) },
        }
        self
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        unsafe { ffi::ghostty_key_event_free(self.raw) };
    }
}
