//! Zero-dependency Rust bindings for `libghostty-vt`.

mod ffi;

pub mod error;
pub mod fmt;
pub mod key;
pub mod paste;
pub mod render;
pub mod screen;
pub mod selection;
pub mod snapshot;
pub mod style;
pub mod terminal;
pub mod version;

pub use crate::{error::Error, render::RenderState, terminal::Terminal, version::version};

pub use ffi::{Allocator, AllocatorVtable, sized as sized_init};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::RgbColor;

    #[test]
    fn abi_layouts() {
        assert_eq!(core::mem::size_of::<ffi::GridRef>(), 16);
        assert_eq!(core::mem::size_of::<ffi::Selection>(), 40);
        assert_eq!(core::mem::size_of::<ffi::Style>(), 16);
        assert_eq!(core::mem::size_of::<ffi::StyleColor>(), 4);
    }

    #[test]
    fn library_is_release_1_0_2() {
        assert_eq!(version(), "1.0.2");
        assert_eq!(version::version_major(), 1);
        assert_eq!(version::version_minor(), 0);
        assert_eq!(version::version_patch(), 2);
        assert!(version::version_pre().is_empty());
        assert!(!version().contains("-dev"));
    }

    #[test]
    fn terminal_lifecycle() {
        let mut terminal = Terminal::new(80, 24).expect("ghostty_terminal_new");
        terminal.vt_write(b"Hello, \x1b[1;32mworld\x1b[0m!\r\n");
    }

    #[test]
    fn terminal_options_match_this_abi() {
        let mut terminal = Terminal::new(80, 24).expect("ghostty_terminal_new");
        terminal.set_continuation_max_bytes(64 * 1024).expect("continuation");
        terminal.set_scrollback_max_lines(Some(10_000)).expect("scrollback");
        terminal
            .set_default_fg_color(Some(RgbColor { r: 1, g: 2, b: 3 }))
            .expect("fg");
        terminal
            .on_pty_write(|_, _| {})
            .expect("write_pty")
            .on_size(|_| None)
            .expect("size")
            .on_xtversion(|_| Some("ursa"))
            .expect("xtversion");
        terminal.vt_write(b"hello\r\n");
        let mut state = RenderState::new().expect("render");
        let snapshot = state.update(&terminal).expect("update");
        assert!(snapshot.rows().expect("rows") > 0);
    }
}
