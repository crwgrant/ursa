use core::marker::PhantomData;
use core::time::Duration;

use crate::{
    error::{Result, copy_alloced, from_optional_result, from_result},
    ffi,
    fmt::Format,
    screen::GridRef,
    terminal::Terminal,
};

pub mod gesture {
    pub use super::{DragEvent, Geometry, Gesture, PressEvent, ReleaseEvent};
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Geometry {
    pub columns: u32,
    pub cell_width: u32,
    pub padding_left: u32,
    pub screen_height: u32,
}

impl From<Geometry> for ffi::SelectionGestureGeometry {
    fn from(value: Geometry) -> Self {
        Self {
            columns: value.columns,
            cell_width: value.cell_width,
            padding_left: value.padding_left,
            screen_height: value.screen_height,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Selection<'t> {
    pub(crate) inner: ffi::Selection,
    _phan: PhantomData<&'t ffi::TerminalImpl>,
}

impl<'t> Selection<'t> {
    pub(crate) unsafe fn from_raw(inner: ffi::Selection) -> Self {
        Self {
            inner,
            _phan: PhantomData,
        }
    }
}

#[derive(Debug)]
pub struct FormatOptions<'t, 's> {
    inner: ffi::TerminalSelectionFormatOptions,
    _phan: PhantomData<&'s Selection<'t>>,
}

impl FormatOptions<'_, '_> {
    pub fn new() -> Self {
        Self {
            inner: ffi::sized(ffi::TerminalSelectionFormatOptions::default()),
            _phan: PhantomData,
        }
    }

    pub fn with_emit_format(mut self, value: Format) -> Self {
        self.inner.emit = value as i32;
        self
    }

    pub fn with_unwrap(mut self, value: bool) -> Self {
        self.inner.unwrap = value;
        self
    }

    pub fn with_trim(mut self, value: bool) -> Self {
        self.inner.trim = value;
        self
    }
}

impl Default for FormatOptions<'_, '_> {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Gesture {
    raw: ffi::SelectionGesture,
}

impl Gesture {
    pub fn new() -> Result<Self> {
        let mut raw = core::ptr::null_mut();
        from_result(unsafe { ffi::ghostty_selection_gesture_new(core::ptr::null(), &mut raw) })?;
        Ok(Self { raw })
    }

    pub fn reset(&mut self, terminal: &Terminal) {
        unsafe { ffi::ghostty_selection_gesture_reset(self.raw, terminal.as_raw()) };
    }
}

impl Drop for Gesture {
    fn drop(&mut self) {
        unsafe { ffi::ghostty_selection_gesture_free(self.raw, core::ptr::null_mut()) };
    }
}

struct GestureEvent {
    raw: ffi::SelectionGestureEvent,
}

impl GestureEvent {
    fn new(ty: i32) -> Result<Self> {
        let mut raw = core::ptr::null_mut();
        from_result(unsafe { ffi::ghostty_selection_gesture_event_new(core::ptr::null(), &mut raw, ty) })?;
        Ok(Self { raw })
    }

    fn set<T>(&mut self, option: i32, value: &T) -> Result<()> {
        from_result(unsafe { ffi::ghostty_selection_gesture_event_set(self.raw, option, core::ptr::from_ref(value).cast()) })
    }

    fn unset(&mut self, option: i32) -> Result<()> {
        from_result(unsafe { ffi::ghostty_selection_gesture_event_set(self.raw, option, core::ptr::null()) })
    }

    fn apply<'t>(&mut self, gesture: &mut Gesture, terminal: &'t Terminal) -> Result<Option<Selection<'t>>> {
        let mut selection = ffi::Selection::default();
        let result = unsafe { ffi::ghostty_selection_gesture_event(gesture.raw, terminal.as_raw(), self.raw, &mut selection) };
        from_optional_result(result, selection).map(|sel| sel.map(|inner| unsafe { Selection::from_raw(inner) }))
    }
}

impl Drop for GestureEvent {
    fn drop(&mut self) {
        unsafe { ffi::ghostty_selection_gesture_event_free(self.raw) };
    }
}

pub struct PressEvent {
    base: GestureEvent,
}

impl PressEvent {
    pub fn new() -> Result<Self> {
        Ok(Self {
            base: GestureEvent::new(ffi::GESTURE_PRESS)?,
        })
    }

    pub fn set_position(&mut self, x: f64, y: f64) -> Result<&mut Self> {
        self.base.set(ffi::GESTURE_OPT_POSITION, &ffi::SurfacePosition { x, y })?;
        Ok(self)
    }

    pub fn set_repeat_distance(&mut self, value: f64) -> Result<&mut Self> {
        self.base.set(ffi::GESTURE_OPT_REPEAT_DISTANCE, &value)?;
        Ok(self)
    }

    pub fn set_time(&mut self, value: Duration) -> Result<&mut Self> {
        let nanos = u64::try_from(value.as_nanos()).unwrap_or(u64::MAX);
        self.base.set(ffi::GESTURE_OPT_TIME_NS, &nanos)?;
        Ok(self)
    }

    pub fn set_repeat_interval(&mut self, value: Duration) -> Result<&mut Self> {
        let nanos = u64::try_from(value.as_nanos()).unwrap_or(u64::MAX);
        self.base.set(ffi::GESTURE_OPT_REPEAT_INTERVAL_NS, &nanos)?;
        Ok(self)
    }

    pub fn apply<'t>(
        &mut self,
        gesture: &mut Gesture,
        terminal: &'t Terminal,
        grid_ref: GridRef<'t>,
    ) -> Result<Option<Selection<'t>>> {
        self.base.set(ffi::GESTURE_OPT_REF, &grid_ref.inner)?;
        self.base.apply(gesture, terminal)
    }
}

pub struct DragEvent {
    base: GestureEvent,
}

impl DragEvent {
    pub fn new() -> Result<Self> {
        Ok(Self {
            base: GestureEvent::new(ffi::GESTURE_DRAG)?,
        })
    }

    pub fn set_position(&mut self, x: f64, y: f64) -> Result<&mut Self> {
        self.base.set(ffi::GESTURE_OPT_POSITION, &ffi::SurfacePosition { x, y })?;
        Ok(self)
    }

    pub fn set_rectangle(&mut self, value: bool) -> Result<&mut Self> {
        self.base.set(ffi::GESTURE_OPT_RECTANGLE, &value)?;
        Ok(self)
    }

    pub fn apply<'t>(
        &mut self,
        gesture: &mut Gesture,
        terminal: &'t Terminal,
        grid_ref: GridRef<'t>,
        geometry: Geometry,
    ) -> Result<Option<Selection<'t>>> {
        self.base.set(ffi::GESTURE_OPT_REF, &grid_ref.inner)?;
        let geometry = ffi::SelectionGestureGeometry::from(geometry);
        self.base.set(ffi::GESTURE_OPT_GEOMETRY, &geometry)?;
        self.base.apply(gesture, terminal)
    }
}

pub struct ReleaseEvent {
    base: GestureEvent,
}

impl ReleaseEvent {
    pub fn new() -> Result<Self> {
        Ok(Self {
            base: GestureEvent::new(ffi::GESTURE_RELEASE)?,
        })
    }

    pub fn apply<'t>(&mut self, gesture: &mut Gesture, terminal: &'t Terminal, grid_ref: Option<GridRef<'t>>) -> Result<()> {
        match grid_ref {
            Some(grid) => self.base.set(ffi::GESTURE_OPT_REF, &grid.inner)?,
            None => self.base.unset(ffi::GESTURE_OPT_REF)?,
        }
        let _ = self.base.apply(gesture, terminal)?;
        Ok(())
    }
}

impl Terminal {
    pub fn set_selection(&self, selection: Option<&Selection<'_>>) -> Result<&Self> {
        let ptr = selection.map_or(core::ptr::null(), |sel| core::ptr::from_ref(&sel.inner).cast());
        from_result(unsafe { ffi::ghostty_terminal_set(self.as_raw(), ffi::OPT_SELECTION, ptr) })?;
        Ok(self)
    }

    pub fn select_all(&self) -> Result<Option<Selection<'_>>> {
        let mut value = ffi::Selection::default();
        let result = unsafe { ffi::ghostty_terminal_select_all(self.as_raw(), &mut value) };
        from_optional_result(result, value).map(|sel| sel.map(|inner| unsafe { Selection::from_raw(inner) }))
    }

    pub fn format_selection_alloc(&self, _alloc: Option<()>, options: FormatOptions<'_, '_>) -> Result<Option<Vec<u8>>> {
        let owned_selection;
        let selection = if options.inner.selection.is_null() {
            let mut value = ffi::Selection::default();
            let result =
                unsafe { ffi::ghostty_terminal_get(self.as_raw(), ffi::DATA_SELECTION, core::ptr::from_mut(&mut value).cast()) };
            match from_optional_result(result, value)? {
                Some(value) => {
                    owned_selection = value;
                    core::ptr::from_ref(&owned_selection)
                }
                None => return Ok(None),
            }
        } else {
            options.inner.selection
        };

        let mut formatter = core::ptr::null_mut();
        from_result(unsafe { ffi::ghostty_formatter_terminal_new(core::ptr::null(), &mut formatter, self.as_raw()) })?;
        struct Guard(ffi::Formatter);
        impl Drop for Guard {
            fn drop(&mut self) {
                unsafe { ffi::ghostty_formatter_free(self.0) };
            }
        }
        let formatter = Guard(formatter);

        from_result(unsafe {
            ffi::ghostty_formatter_set(formatter.0, ffi::FORMATTER_OPT_EMIT, core::ptr::from_ref(&options.inner.emit).cast())
        })?;
        from_result(unsafe {
            ffi::ghostty_formatter_set(formatter.0, ffi::FORMATTER_OPT_UNWRAP, core::ptr::from_ref(&options.inner.unwrap).cast())
        })?;
        from_result(unsafe {
            ffi::ghostty_formatter_set(formatter.0, ffi::FORMATTER_OPT_TRIM, core::ptr::from_ref(&options.inner.trim).cast())
        })?;
        from_result(unsafe { ffi::ghostty_formatter_set(formatter.0, ffi::FORMATTER_OPT_SELECTION, selection.cast()) })?;

        let mut out = core::ptr::null_mut();
        let mut out_len = 0usize;
        let result = unsafe { ffi::ghostty_formatter_format_alloc(formatter.0, core::ptr::null(), &mut out, &mut out_len) };
        Ok(from_optional_result(result, out)?.map(|ptr| copy_alloced(ptr, out_len)))
    }
}
