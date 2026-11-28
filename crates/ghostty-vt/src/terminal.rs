use core::ffi::c_void;
use core::mem::{ManuallyDrop, MaybeUninit};
use core::ptr::NonNull;

use crate::{
    error::{Result, copy_alloced, from_optional_result, from_result},
    ffi,
    screen::GridRef,
    style::{Palette, RgbColor},
};

pub use ffi::{SizeReportSize, TerminalScrollbar as Scrollbar};

pub struct Terminal {
    raw: NonNull<ffi::TerminalImpl>,
    vtable: *mut VTable,
}

struct VTable {
    pty_write: Option<Box<dyn FnMut(&Terminal, &[u8])>>,
    size: Option<Box<dyn FnMut(&Terminal) -> Option<SizeReportSize>>>,
    device_attributes: Option<Box<dyn FnMut(&Terminal) -> Option<DeviceAttributes>>>,
    xtversion: Option<Box<dyn FnMut(&Terminal) -> Option<&'static str>>>,
}

impl Default for VTable {
    fn default() -> Self {
        Self {
            pty_write: None,
            size: None,
            device_attributes: None,
            xtversion: None,
        }
    }
}

impl Terminal {
    pub fn new(cols: u16, rows: u16) -> Result<Self> {
        let mut raw = core::ptr::null_mut();
        from_result(unsafe { ffi::ghostty_terminal_new(core::ptr::null(), &mut raw, cols, rows) })?;
        unsafe { Self::from_raw(raw) }
    }

    pub(crate) unsafe fn from_raw(raw: ffi::Terminal) -> Result<Self> {
        let raw = NonNull::new(raw).ok_or(crate::Error::OutOfMemory)?;
        Ok(Self {
            raw,
            vtable: Box::into_raw(Box::new(VTable::default())),
        })
    }

    pub(crate) fn as_raw(&self) -> ffi::Terminal {
        self.raw.as_ptr()
    }

    pub fn vt_write(&mut self, data: &[u8]) {
        unsafe { ffi::ghostty_terminal_vt_write(self.as_raw(), data.as_ptr(), data.len()) };
    }

    pub fn resize(&mut self, cols: u16, rows: u16, cell_width_px: u32, cell_height_px: u32) -> Result<()> {
        from_result(unsafe { ffi::ghostty_terminal_resize(self.as_raw(), cols, rows, cell_width_px, cell_height_px) })
    }

    pub fn scroll_viewport(&mut self, scroll: ScrollViewport) {
        unsafe { ffi::ghostty_terminal_scroll_viewport(self.as_raw(), scroll.into()) };
    }

    pub fn grid_ref(&self, point: Point) -> Result<GridRef<'_>> {
        let mut grid_ref = ffi::GridRef::default();
        from_result(unsafe { ffi::ghostty_terminal_grid_ref(self.as_raw(), point.into(), &mut grid_ref) })?;
        Ok(unsafe { GridRef::from_raw(grid_ref) })
    }

    fn set_ptr(&mut self, opt: i32, value: *const c_void) -> Result<()> {
        from_result(unsafe { ffi::ghostty_terminal_set(self.as_raw(), opt, value) })
    }

    fn set_value<T>(&mut self, opt: i32, value: Option<&T>) -> Result<&mut Self> {
        let ptr = value.map_or(core::ptr::null(), |v| core::ptr::from_ref(v).cast());
        self.set_ptr(opt, ptr)?;
        Ok(self)
    }

    fn get<T>(&self, data: i32) -> Result<T> {
        let mut value = MaybeUninit::<T>::zeroed();
        from_result(unsafe { ffi::ghostty_terminal_get(self.as_raw(), data, value.as_mut_ptr().cast()) })?;
        Ok(unsafe { value.assume_init() })
    }

    pub fn set_continuation_max_bytes(&mut self, v: usize) -> Result<&mut Self> {
        self.set_value(ffi::OPT_CONTINUATION_MAX_BYTES, Some(&v))
    }

    pub fn set_scrollback_max_lines(&mut self, v: Option<usize>) -> Result<&mut Self> {
        self.set_value(ffi::OPT_SCROLLBACK_MAX_LINES, v.as_ref())
    }

    pub fn set_default_fg_color(&mut self, v: Option<RgbColor>) -> Result<&mut Self> {
        let color = v.map(ffi::ColorRgb::from);
        self.set_value(ffi::OPT_COLOR_FOREGROUND, color.as_ref())
    }

    pub fn set_default_bg_color(&mut self, v: Option<RgbColor>) -> Result<&mut Self> {
        let color = v.map(ffi::ColorRgb::from);
        self.set_value(ffi::OPT_COLOR_BACKGROUND, color.as_ref())
    }

    pub fn set_default_cursor_color(&mut self, v: Option<RgbColor>) -> Result<&mut Self> {
        let color = v.map(ffi::ColorRgb::from);
        self.set_value(ffi::OPT_COLOR_CURSOR, color.as_ref())
    }

    pub fn set_default_cursor_blink(&mut self, v: Option<bool>) -> Result<&mut Self> {
        self.set_value(ffi::OPT_DEFAULT_CURSOR_BLINK, v.as_ref())
    }

    pub fn default_color_palette(&self) -> Result<Palette> {
        let mut raw = [ffi::ColorRgb::default(); 256];
        from_result(unsafe {
            ffi::ghostty_terminal_get(self.as_raw(), ffi::DATA_COLOR_PALETTE_DEFAULT, raw.as_mut_ptr().cast())
        })?;
        Ok(Palette(raw.map(RgbColor::from)))
    }

    pub fn set_default_color_palette(&mut self, v: Option<Palette>) -> Result<&mut Self> {
        let raw = v.map(|palette| palette.0.map(ffi::ColorRgb::from));
        self.set_value(ffi::OPT_COLOR_PALETTE, raw.as_ref())
    }

    pub fn scrollbar(&self) -> Result<Scrollbar> {
        self.get(ffi::DATA_SCROLLBAR)
    }

    pub fn title(&self) -> Result<&[u8]> {
        let s: ffi::GhosttyString = self.get(ffi::DATA_TITLE)?;
        if s.ptr.is_null() {
            Ok(&[])
        } else {
            Ok(unsafe { core::slice::from_raw_parts(s.ptr, s.len) })
        }
    }

    pub fn pwd(&self) -> Result<&[u8]> {
        let s: ffi::GhosttyString = self.get(ffi::DATA_PWD)?;
        if s.ptr.is_null() {
            Ok(&[])
        } else {
            Ok(unsafe { core::slice::from_raw_parts(s.ptr, s.len) })
        }
    }

    pub fn mode(&self, mode: Mode) -> Result<bool> {
        let mut config = ffi::TerminalModeConfig {
            mode: mode.0,
            value: false,
        };
        from_result(unsafe {
            ffi::ghostty_terminal_get(self.as_raw(), ffi::DATA_MODE, core::ptr::from_mut(&mut config).cast())
        })?;
        Ok(config.value)
    }

    pub fn encode_snapshot_alloc(&self, _alloc: Option<()>) -> Result<Option<Vec<u8>>> {
        let mut out = core::ptr::null_mut();
        let mut out_len = 0usize;
        let result = unsafe { ffi::ghostty_snapshot_encode_alloc(self.as_raw(), core::ptr::null(), &mut out, &mut out_len) };
        Ok(from_optional_result(result, out)?.map(|ptr| copy_alloced(ptr, out_len)))
    }

    fn bind_userdata(&mut self) -> Result<()> {
        self.set_ptr(ffi::OPT_USERDATA, self.vtable.cast())
    }

    fn borrowed(raw: ffi::Terminal, vtable: *mut VTable) -> ManuallyDrop<Self> {
        ManuallyDrop::new(Self {
            raw: NonNull::new(raw).expect("null terminal in callback"),
            vtable,
        })
    }

    pub fn on_pty_write<F>(&mut self, f: F) -> Result<&mut Self>
    where
        F: FnMut(&Terminal, &[u8]) + 'static,
    {
        unsafe extern "C" fn callback(t: ffi::Terminal, ud: *mut c_void, ptr: *const u8, len: usize) {
            let vtable = unsafe { &mut *ud.cast::<VTable>() };
            let term = Terminal::borrowed(t, ud.cast());
            if let Some(func) = vtable.pty_write.as_mut() {
                func(&term, unsafe { core::slice::from_raw_parts(ptr, len) });
            }
        }
        unsafe { (*self.vtable).pty_write = Some(Box::new(f)) };
        self.bind_userdata()?;
        self.set_ptr(ffi::OPT_WRITE_PTY, callback as *const c_void)?;
        Ok(self)
    }

    pub fn on_size<F>(&mut self, f: F) -> Result<&mut Self>
    where
        F: FnMut(&Terminal) -> Option<SizeReportSize> + 'static,
    {
        unsafe extern "C" fn callback(t: ffi::Terminal, ud: *mut c_void, out: *mut ffi::SizeReportSize) -> bool {
            let vtable = unsafe { &mut *ud.cast::<VTable>() };
            let term = Terminal::borrowed(t, ud.cast());
            if let Some(func) = vtable.size.as_mut() {
                if let Some(size) = func(&term) {
                    unsafe { *out = size };
                    return true;
                }
            }
            false
        }
        unsafe { (*self.vtable).size = Some(Box::new(f)) };
        self.bind_userdata()?;
        self.set_ptr(ffi::OPT_SIZE, callback as *const c_void)?;
        Ok(self)
    }

    pub fn on_device_attributes<F>(&mut self, f: F) -> Result<&mut Self>
    where
        F: FnMut(&Terminal) -> Option<DeviceAttributes> + 'static,
    {
        unsafe extern "C" fn callback(t: ffi::Terminal, ud: *mut c_void, out: *mut ffi::DeviceAttributes) -> bool {
            let vtable = unsafe { &mut *ud.cast::<VTable>() };
            let term = Terminal::borrowed(t, ud.cast());
            if let Some(func) = vtable.device_attributes.as_mut() {
                if let Some(attrs) = func(&term) {
                    unsafe { *out = attrs.into() };
                    return true;
                }
            }
            false
        }
        unsafe { (*self.vtable).device_attributes = Some(Box::new(f)) };
        self.bind_userdata()?;
        self.set_ptr(ffi::OPT_DEVICE_ATTRIBUTES, callback as *const c_void)?;
        Ok(self)
    }

    pub fn on_xtversion<F>(&mut self, f: F) -> Result<&mut Self>
    where
        F: FnMut(&Terminal) -> Option<&'static str> + 'static,
    {
        unsafe extern "C" fn callback(t: ffi::Terminal, ud: *mut c_void) -> ffi::GhosttyString {
            let vtable = unsafe { &mut *ud.cast::<VTable>() };
            let term = Terminal::borrowed(t, ud.cast());
            vtable
                .xtversion
                .as_mut()
                .and_then(|func| func(&term))
                .map(|s| ffi::GhosttyString {
                    ptr: s.as_ptr(),
                    len: s.len(),
                })
                .unwrap_or_default()
        }
        unsafe { (*self.vtable).xtversion = Some(Box::new(f)) };
        self.bind_userdata()?;
        self.set_ptr(ffi::OPT_XTVERSION, callback as *const c_void)?;
        Ok(self)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        unsafe {
            ffi::ghostty_terminal_free(self.as_raw());
            drop(Box::from_raw(self.vtable));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Point {
    Active(PointCoordinate),
    Viewport(PointCoordinate),
    Screen(PointCoordinate),
    History(PointCoordinate),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PointCoordinate {
    pub x: u16,
    pub y: u32,
}

impl From<PointCoordinate> for ffi::PointCoordinate {
    fn from(value: PointCoordinate) -> Self {
        Self { x: value.x, y: value.y }
    }
}

impl From<Point> for ffi::Point {
    fn from(value: Point) -> Self {
        let (tag, coordinate) = match value {
            Point::Active(c) => (ffi::POINT_ACTIVE, c),
            Point::Viewport(c) => (ffi::POINT_VIEWPORT, c),
            Point::Screen(c) => (ffi::POINT_SCREEN, c),
            Point::History(c) => (ffi::POINT_HISTORY, c),
        };
        Self {
            tag,
            value: ffi::PointValue {
                coordinate: coordinate.into(),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollViewport {
    Top,
    Bottom,
    Delta(isize),
    Row(usize),
    DeltaPrompt(isize),
}

impl From<ScrollViewport> for ffi::TerminalScrollViewport {
    fn from(value: ScrollViewport) -> Self {
        match value {
            ScrollViewport::Top => Self {
                tag: ffi::SCROLL_TOP,
                value: ffi::TerminalScrollViewportValue::default(),
            },
            ScrollViewport::Bottom => Self {
                tag: ffi::SCROLL_BOTTOM,
                value: ffi::TerminalScrollViewportValue::default(),
            },
            ScrollViewport::Delta(delta) => Self {
                tag: ffi::SCROLL_DELTA,
                value: ffi::TerminalScrollViewportValue { delta },
            },
            ScrollViewport::Row(row) => Self {
                tag: ffi::SCROLL_ROW,
                value: ffi::TerminalScrollViewportValue { row },
            },
            ScrollViewport::DeltaPrompt(delta_prompt) => Self {
                tag: 4,
                value: ffi::TerminalScrollViewportValue { delta_prompt },
            },
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Mode(pub u16);

impl Mode {
    const ANSI_BIT: u16 = 1 << 15;

    pub const fn new(v: u16, kind: ModeKind) -> Self {
        match kind {
            ModeKind::Ansi => Self(v | Self::ANSI_BIT),
            ModeKind::Dec => Self(v),
        }
    }

    pub const BRACKETED_PASTE: Self = Self::new(2004, ModeKind::Dec);
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ModeKind {
    Dec,
    Ansi,
}

#[derive(Debug, Clone, Copy)]
pub struct DeviceAttributes {
    pub primary: PrimaryDeviceAttributes,
    pub secondary: SecondaryDeviceAttributes,
    pub tertiary: TertiaryDeviceAttributes,
}

impl From<DeviceAttributes> for ffi::DeviceAttributes {
    fn from(value: DeviceAttributes) -> Self {
        Self {
            primary: value.primary.0,
            secondary: value.secondary.into(),
            tertiary: ffi::DeviceAttributesTertiary {
                unit_id: value.tertiary.unit_id,
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PrimaryDeviceAttributes(ffi::DeviceAttributesPrimary);

impl PrimaryDeviceAttributes {
    pub const fn new(conformance_level: ConformanceLevel, features: &[DeviceAttributeFeature]) -> Self {
        assert!(features.len() <= 64);
        let mut f = [0u16; 64];
        let mut i = 0;
        while i < features.len() {
            f[i] = features[i].0;
            i += 1;
        }
        Self(ffi::DeviceAttributesPrimary {
            conformance_level: conformance_level.0,
            features: f,
            num_features: features.len(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConformanceLevel(pub u16);

impl ConformanceLevel {
    pub const VT220: Self = Self(62);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceAttributeFeature(pub u16);

impl DeviceAttributeFeature {
    pub const COLUMNS_132: Self = Self(1);
    pub const SELECTIVE_ERASE: Self = Self(6);
    pub const ANSI_COLOR: Self = Self(22);
}

#[derive(Debug, Copy, Clone)]
pub struct SecondaryDeviceAttributes {
    pub device_type: DeviceType,
    pub firmware_version: u16,
    pub rom_cartridge: u16,
}

impl From<SecondaryDeviceAttributes> for ffi::DeviceAttributesSecondary {
    fn from(value: SecondaryDeviceAttributes) -> Self {
        Self {
            device_type: value.device_type.0,
            firmware_version: value.firmware_version,
            rom_cartridge: value.rom_cartridge,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceType(pub u16);

impl DeviceType {
    pub const VT220: Self = Self(1);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct TertiaryDeviceAttributes {
    pub unit_id: u32,
}
