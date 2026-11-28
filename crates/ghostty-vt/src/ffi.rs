//! Manual `libghostty-vt` C ABI. Layouts follow `<ghostty/vt.h>`.
#![allow(dead_code)]

use core::ffi::{c_char, c_void};
use core::marker::{PhantomData, PhantomPinned};

pub const SUCCESS: i32 = 0;
pub const OUT_OF_MEMORY: i32 = -1;
pub const INVALID_VALUE: i32 = -2;
pub const OUT_OF_SPACE: i32 = -3;
pub const NO_VALUE: i32 = -4;
pub const IO_ERROR: i32 = -5;
pub const LIMIT_EXCEEDED: i32 = -6;
pub const REJECTED: i32 = -7;
pub const UNSUPPORTED: i32 = -8;

pub const BUILD_INFO_SIMD: i32 = 1;
pub const BUILD_INFO_VERSION_STRING: i32 = 5;
pub const BUILD_INFO_VERSION_MAJOR: i32 = 6;
pub const BUILD_INFO_VERSION_MINOR: i32 = 7;
pub const BUILD_INFO_VERSION_PATCH: i32 = 8;
pub const BUILD_INFO_VERSION_PRE: i32 = 9;
pub const BUILD_INFO_VERSION_BUILD: i32 = 10;

macro_rules! opaque {
    ($name:ident) => {
        #[repr(C)]
        pub struct $name {
            _data: [u8; 0],
            _marker: PhantomData<(*mut u8, PhantomPinned)>,
        }
    };
}

opaque!(TerminalImpl);
opaque!(RenderStateImpl);
opaque!(RenderStateRowIteratorImpl);
opaque!(RenderStateRowCellsImpl);
opaque!(KeyEventImpl);
opaque!(KeyEncoderImpl);
opaque!(FormatterImpl);
opaque!(SelectionGestureImpl);
opaque!(SelectionGestureEventImpl);
opaque!(SnapshotDecoderImpl);

pub type Terminal = *mut TerminalImpl;
pub type RenderState = *mut RenderStateImpl;
pub type RenderStateRowIterator = *mut RenderStateRowIteratorImpl;
pub type RenderStateRowCells = *mut RenderStateRowCellsImpl;
pub type KeyEvent = *mut KeyEventImpl;
pub type KeyEncoder = *mut KeyEncoderImpl;
pub type Formatter = *mut FormatterImpl;
pub type SelectionGesture = *mut SelectionGestureImpl;
pub type SelectionGestureEvent = *mut SelectionGestureEventImpl;
pub type SnapshotDecoder = *mut SnapshotDecoderImpl;

pub type Cell = u64;
pub type Row = u64;
pub type Mods = u16;
pub type Mode = u16;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct AllocatorVtable {
    pub alloc: Option<unsafe extern "C" fn(*mut c_void, usize, u8, usize) -> *mut c_void>,
    pub resize: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, usize, u8, usize, usize) -> bool>,
    pub remap: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, usize, u8, usize, usize) -> *mut c_void>,
    pub free: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, usize, u8, usize)>,
    pub reserved: [*mut c_void; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Allocator {
    pub ctx: *mut c_void,
    pub vtable: *const AllocatorVtable,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct GhosttyString {
    pub ptr: *const u8,
    pub len: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RenderStateRowSelection {
    pub size: usize,
    pub start_x: u16,
    pub end_x: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Buffer {
    pub ptr: *mut u8,
    pub cap: usize,
    pub len: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ColorRgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SurfacePosition {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PointCoordinate {
    pub x: u16,
    pub y: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union PointValue {
    pub coordinate: PointCoordinate,
    pub _padding: [u64; 2],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Point {
    pub tag: i32,
    pub value: PointValue,
}

pub const POINT_ACTIVE: i32 = 0;
pub const POINT_VIEWPORT: i32 = 1;
pub const POINT_SCREEN: i32 = 2;
pub const POINT_HISTORY: i32 = 3;

#[repr(C)]
#[derive(Clone, Copy)]
pub union StyleColorValue {
    pub palette: u8,
    pub rgb: ColorRgb,
}

impl Default for StyleColorValue {
    fn default() -> Self {
        Self { palette: 0 }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct StyleColor {
    pub tag: u8,
    pub value: StyleColorValue,
}

pub const STYLE_FLAG_BOLD: u16 = 1 << 0;
pub const STYLE_FLAG_INVERSE: u16 = 1 << 4;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Style {
    pub fg_color: StyleColor,
    pub bg_color: StyleColor,
    pub underline_color: StyleColor,
    pub flags: u16,
    pub reserved: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GridRef {
    pub node: *mut c_void,
    pub x: u16,
    pub y: u16,
}

impl Default for GridRef {
    fn default() -> Self {
        Self {
            node: core::ptr::null_mut(),
            x: 0,
            y: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Selection {
    pub start: GridRef,
    pub end: GridRef,
    pub rectangle: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TerminalSelectionFormatOptions {
    pub size: usize,
    pub emit: i32,
    pub unwrap: bool,
    pub trim: bool,
    pub selection: *const Selection,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SelectionGestureGeometry {
    pub columns: u32,
    pub cell_width: u32,
    pub padding_left: u32,
    pub screen_height: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SizeReportSize {
    pub rows: u16,
    pub columns: u16,
    pub cell_width: u32,
    pub cell_height: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct DeviceAttributesPrimary {
    pub conformance_level: u16,
    pub features: [u16; 64],
    pub num_features: usize,
}

impl Default for DeviceAttributesPrimary {
    fn default() -> Self {
        Self {
            conformance_level: 0,
            features: [0; 64],
            num_features: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DeviceAttributesSecondary {
    pub device_type: u16,
    pub firmware_version: u16,
    pub rom_cartridge: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DeviceAttributesTertiary {
    pub unit_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DeviceAttributes {
    pub primary: DeviceAttributesPrimary,
    pub secondary: DeviceAttributesSecondary,
    pub tertiary: DeviceAttributesTertiary,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union TerminalScrollViewportValue {
    pub delta: isize,
    pub row: usize,
    pub delta_prompt: isize,
    pub _padding: [u64; 2],
}

impl Default for TerminalScrollViewportValue {
    fn default() -> Self {
        Self { _padding: [0; 2] }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TerminalScrollViewport {
    pub tag: i32,
    pub value: TerminalScrollViewportValue,
}

pub const SCROLL_TOP: i32 = 0;
pub const SCROLL_BOTTOM: i32 = 1;
pub const SCROLL_DELTA: i32 = 2;
pub const SCROLL_ROW: i32 = 3;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TerminalScrollbar {
    pub total: u64,
    pub offset: u64,
    pub len: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TerminalModeConfig {
    pub mode: Mode,
    pub value: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RenderStateColors {
    pub size: usize,
    pub background: ColorRgb,
    pub foreground: ColorRgb,
    pub cursor: ColorRgb,
    pub cursor_has_value: bool,
    pub palette: [ColorRgb; 256],
}

impl Default for RenderStateColors {
    fn default() -> Self {
        Self {
            size: 0,
            background: ColorRgb::default(),
            foreground: ColorRgb::default(),
            cursor: ColorRgb::default(),
            cursor_has_value: false,
            palette: [ColorRgb { r: 0, g: 0, b: 0 }; 256],
        }
    }
}

pub const OPT_USERDATA: i32 = 1;
pub const OPT_WRITE_PTY: i32 = 2;
pub const OPT_XTVERSION: i32 = 5;
pub const OPT_SIZE: i32 = 7;
pub const OPT_DEVICE_ATTRIBUTES: i32 = 9;
pub const OPT_COLOR_FOREGROUND: i32 = 12;
pub const OPT_COLOR_BACKGROUND: i32 = 13;
pub const OPT_COLOR_CURSOR: i32 = 14;
pub const OPT_COLOR_PALETTE: i32 = 15;
pub const OPT_SELECTION: i32 = 22;
pub const OPT_DEFAULT_CURSOR_BLINK: i32 = 24;
pub const OPT_SCROLLBACK_MAX_LINES: i32 = 29;
pub const OPT_CONTINUATION_MAX_BYTES: i32 = 32;

pub const DATA_SCROLLBAR: i32 = 9;
pub const DATA_TITLE: i32 = 12;
pub const DATA_PWD: i32 = 13;
pub const DATA_COLOR_PALETTE_DEFAULT: i32 = 25;
pub const DATA_SELECTION: i32 = 31;
pub const DATA_MODE: i32 = 37;

pub const FORMATTER_OPT_EMIT: i32 = 1;
pub const FORMATTER_OPT_UNWRAP: i32 = 2;
pub const FORMATTER_OPT_TRIM: i32 = 3;
pub const FORMATTER_OPT_SELECTION: i32 = 4;

pub const CELL_WIDE: i32 = 3;
pub const CELL_HAS_HYPERLINK: i32 = 7;
pub const ROW_WRAP: i32 = 1;

pub const RENDER_ROWS: i32 = 2;
pub const RENDER_DIRTY: i32 = 3;
pub const RENDER_ROW_ITERATOR: i32 = 4;
pub const RENDER_CURSOR_VISIBLE: i32 = 11;
pub const RENDER_CURSOR_VIEWPORT_HAS_VALUE: i32 = 14;
pub const RENDER_CURSOR_VIEWPORT_X: i32 = 15;
pub const RENDER_CURSOR_VIEWPORT_Y: i32 = 16;
pub const RENDER_COLORS: i32 = 19;
pub const RENDER_ROW_RAW: i32 = 2;
pub const RENDER_ROW_CELLS: i32 = 3;
pub const RENDER_ROW_SELECTION: i32 = 4;
pub const RENDER_CELL_RAW: i32 = 1;
pub const RENDER_CELL_STYLE: i32 = 2;
pub const RENDER_CELL_GRAPHEMES_LEN: i32 = 3;
pub const RENDER_CELL_BG_COLOR: i32 = 5;
pub const RENDER_CELL_FG_COLOR: i32 = 6;
pub const RENDER_CELL_SELECTED: i32 = 7;
pub const RENDER_CELL_HAS_STYLING: i32 = 8;
pub const RENDER_CELL_GRAPHEMES_UTF8: i32 = 9;

pub const GESTURE_PRESS: i32 = 0;
pub const GESTURE_RELEASE: i32 = 1;
pub const GESTURE_DRAG: i32 = 2;
pub const GESTURE_OPT_REF: i32 = 1;
pub const GESTURE_OPT_POSITION: i32 = 2;
pub const GESTURE_OPT_REPEAT_DISTANCE: i32 = 3;
pub const GESTURE_OPT_TIME_NS: i32 = 4;
pub const GESTURE_OPT_REPEAT_INTERVAL_NS: i32 = 5;
pub const GESTURE_OPT_RECTANGLE: i32 = 8;
pub const GESTURE_OPT_GEOMETRY: i32 = 9;

pub const KEY_ACTION_PRESS: i32 = 1;

pub type TerminalWritePtyFn = Option<unsafe extern "C" fn(Terminal, *mut c_void, *const u8, usize)>;
pub type TerminalXtversionFn = Option<unsafe extern "C" fn(Terminal, *mut c_void) -> GhosttyString>;
pub type TerminalSizeFn = Option<unsafe extern "C" fn(Terminal, *mut c_void, *mut SizeReportSize) -> bool>;
pub type TerminalDeviceAttributesFn = Option<unsafe extern "C" fn(Terminal, *mut c_void, *mut DeviceAttributes) -> bool>;

pub fn sized<T: Default>(mut value: T) -> T {
    unsafe {
        core::ptr::write((&mut value as *mut T).cast::<usize>(), core::mem::size_of::<T>());
    }
    value
}

unsafe extern "C" {
    pub fn ghostty_version() -> *const c_char;
    pub fn ghostty_build_info(data: i32, out: *mut c_void) -> i32;
    pub fn ghostty_free(allocator: *const Allocator, ptr: *mut u8, len: usize);
    pub fn ghostty_terminal_new(allocator: *const Allocator, terminal: *mut Terminal, cols: u16, rows: u16) -> i32;
    pub fn ghostty_terminal_free(terminal: Terminal);
    pub fn ghostty_terminal_resize(terminal: Terminal, cols: u16, rows: u16, cell_width_px: u32, cell_height_px: u32) -> i32;
    pub fn ghostty_terminal_set(terminal: Terminal, option: i32, value: *const c_void) -> i32;
    pub fn ghostty_terminal_get(terminal: Terminal, data: i32, out: *mut c_void) -> i32;
    pub fn ghostty_terminal_vt_write(terminal: Terminal, data: *const u8, len: usize);
    pub fn ghostty_terminal_scroll_viewport(terminal: Terminal, behavior: TerminalScrollViewport);
    pub fn ghostty_terminal_grid_ref(terminal: Terminal, point: Point, out: *mut GridRef) -> i32;
    pub fn ghostty_terminal_select_all(terminal: Terminal, out: *mut Selection) -> i32;
    pub fn ghostty_formatter_terminal_new(allocator: *const Allocator, formatter: *mut Formatter, terminal: Terminal) -> i32;
    pub fn ghostty_formatter_set(formatter: Formatter, option: i32, value: *const c_void) -> i32;
    pub fn ghostty_formatter_format_alloc(
        formatter: Formatter,
        allocator: *const Allocator,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    pub fn ghostty_formatter_free(formatter: Formatter);
    pub fn ghostty_cell_get(cell: Cell, data: i32, out: *mut c_void) -> i32;
    pub fn ghostty_row_get(row: Row, data: i32, out: *mut c_void) -> i32;
    pub fn ghostty_grid_ref_hyperlink_uri(grid_ref: *const GridRef, buf: *mut u8, buf_len: usize, out_len: *mut usize) -> i32;
    pub fn ghostty_render_state_new(allocator: *const Allocator, state: *mut RenderState) -> i32;
    pub fn ghostty_render_state_free(state: RenderState);
    pub fn ghostty_render_state_update(state: RenderState, terminal: Terminal) -> i32;
    pub fn ghostty_render_state_clean(state: RenderState) -> i32;
    pub fn ghostty_render_state_get(state: RenderState, data: i32, out: *mut c_void) -> i32;
    pub fn ghostty_render_state_row_iterator_new(allocator: *const Allocator, out: *mut RenderStateRowIterator) -> i32;
    pub fn ghostty_render_state_row_iterator_free(iterator: RenderStateRowIterator);
    pub fn ghostty_render_state_row_iterator_next(iterator: RenderStateRowIterator) -> bool;
    pub fn ghostty_render_state_row_iterator_next_dirty(iterator: RenderStateRowIterator, out_y: *mut u16) -> bool;
    pub fn ghostty_render_state_row_get(iterator: RenderStateRowIterator, data: i32, out: *mut c_void) -> i32;
    pub fn ghostty_render_state_row_cells_new(allocator: *const Allocator, out: *mut RenderStateRowCells) -> i32;
    pub fn ghostty_render_state_row_cells_next(cells: RenderStateRowCells) -> bool;
    pub fn ghostty_render_state_row_cells_get(cells: RenderStateRowCells, data: i32, out: *mut c_void) -> i32;
    pub fn ghostty_render_state_row_cells_free(cells: RenderStateRowCells);
    pub fn ghostty_key_event_new(allocator: *const Allocator, event: *mut KeyEvent) -> i32;
    pub fn ghostty_key_event_free(event: KeyEvent);
    pub fn ghostty_key_event_set_action(event: KeyEvent, action: i32);
    pub fn ghostty_key_event_set_key(event: KeyEvent, key: i32);
    pub fn ghostty_key_event_set_mods(event: KeyEvent, mods: Mods);
    pub fn ghostty_key_event_set_consumed_mods(event: KeyEvent, consumed_mods: Mods);
    pub fn ghostty_key_event_set_utf8(event: KeyEvent, utf8: *const core::ffi::c_char, len: usize);
    pub fn ghostty_key_event_set_unshifted_codepoint(event: KeyEvent, codepoint: u32);
    pub fn ghostty_key_encoder_new(allocator: *const Allocator, encoder: *mut KeyEncoder) -> i32;
    pub fn ghostty_key_encoder_free(encoder: KeyEncoder);
    pub fn ghostty_key_encoder_set_from_terminal(encoder: KeyEncoder, terminal: Terminal) -> i32;
    pub fn ghostty_key_encoder_encode(
        encoder: KeyEncoder,
        event: KeyEvent,
        buf: *mut u8,
        buf_len: usize,
        out_written: *mut usize,
    ) -> i32;
    pub fn ghostty_paste_encode(
        data: *mut u8,
        data_len: usize,
        bracketed: bool,
        buf: *mut u8,
        buf_len: usize,
        out_written: *mut usize,
    ) -> i32;
    pub fn ghostty_selection_gesture_new(allocator: *const Allocator, out: *mut SelectionGesture) -> i32;
    pub fn ghostty_selection_gesture_free(gesture: SelectionGesture, terminal: Terminal);
    pub fn ghostty_selection_gesture_reset(gesture: SelectionGesture, terminal: Terminal);
    pub fn ghostty_selection_gesture_event_new(allocator: *const Allocator, out: *mut SelectionGestureEvent, ty: i32) -> i32;
    pub fn ghostty_selection_gesture_event_free(event: SelectionGestureEvent);
    pub fn ghostty_selection_gesture_event_set(event: SelectionGestureEvent, option: i32, value: *const c_void) -> i32;
    pub fn ghostty_selection_gesture_event(
        gesture: SelectionGesture,
        terminal: Terminal,
        event: SelectionGestureEvent,
        out: *mut Selection,
    ) -> i32;
    pub fn ghostty_snapshot_encode_alloc(
        terminal: Terminal,
        allocator: *const Allocator,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    pub fn ghostty_snapshot_decoder_new_buf(
        allocator: *const Allocator,
        decoder: *mut SnapshotDecoder,
        ptr: *const u8,
        len: usize,
    ) -> i32;
    pub fn ghostty_snapshot_decoder_free(decoder: SnapshotDecoder);
    pub fn ghostty_snapshot_decoder_decode(decoder: SnapshotDecoder, terminal: *mut Terminal) -> i32;
}
