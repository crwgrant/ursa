use core::marker::PhantomData;
use core::mem::MaybeUninit;

use crate::{
    error::{Result, from_optional_result, from_result},
    ffi,
    screen::{Cell, Row},
    style::{RgbColor, Style},
    terminal::Terminal,
};

pub struct RenderState {
    raw: ffi::RenderState,
}

impl RenderState {
    pub fn new() -> Result<Self> {
        let mut raw = core::ptr::null_mut();
        from_result(unsafe { ffi::ghostty_render_state_new(core::ptr::null(), &mut raw) })?;
        Ok(Self { raw })
    }

    pub fn update<'a>(&'a mut self, terminal: &Terminal) -> Result<Snapshot<'a>> {
        from_result(unsafe { ffi::ghostty_render_state_update(self.raw, terminal.as_raw()) })?;
        Ok(Snapshot { state: self })
    }

    pub fn clean(&mut self) {
        let _ = unsafe { ffi::ghostty_render_state_clean(self.raw) };
    }

    fn get<T>(&self, tag: i32) -> Result<T> {
        let mut value = MaybeUninit::<T>::zeroed();
        from_result(unsafe { ffi::ghostty_render_state_get(self.raw, tag, value.as_mut_ptr().cast()) })?;
        Ok(unsafe { value.assume_init() })
    }
}

impl Drop for RenderState {
    fn drop(&mut self) {
        unsafe { ffi::ghostty_render_state_free(self.raw) };
    }
}

pub struct Snapshot<'a> {
    state: &'a mut RenderState,
}

#[derive(Clone, Copy, Debug)]
pub struct Colors {
    pub background: RgbColor,
    pub foreground: RgbColor,
}

#[derive(Clone, Copy, Debug)]
pub struct CursorViewport {
    pub x: u16,
    pub y: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dirty {
    False,
    Partial,
    Full,
}

impl Snapshot<'_> {
    pub fn rows(&self) -> Result<u16> {
        self.state.get(ffi::RENDER_ROWS)
    }

    pub fn dirty(&self) -> Result<Dirty> {
        Ok(match self.state.get::<i32>(ffi::RENDER_DIRTY)? {
            0 => Dirty::False,
            1 => Dirty::Partial,
            _ => Dirty::Full,
        })
    }

    pub fn cursor_visible(&self) -> Result<bool> {
        self.state.get(ffi::RENDER_CURSOR_VISIBLE)
    }

    pub fn cursor_viewport(&self) -> Result<Option<CursorViewport>> {
        if !self.state.get::<bool>(ffi::RENDER_CURSOR_VIEWPORT_HAS_VALUE)? {
            return Ok(None);
        }
        Ok(Some(CursorViewport {
            x: self.state.get(ffi::RENDER_CURSOR_VIEWPORT_X)?,
            y: self.state.get(ffi::RENDER_CURSOR_VIEWPORT_Y)?,
        }))
    }

    pub fn colors(&self) -> Result<Colors> {
        let mut colors = ffi::sized(ffi::RenderStateColors::default());
        from_result(unsafe {
            ffi::ghostty_render_state_get(self.state.raw, ffi::RENDER_COLORS, core::ptr::from_mut(&mut colors).cast())
        })?;
        Ok(Colors {
            background: colors.background.into(),
            foreground: colors.foreground.into(),
        })
    }
}

pub struct RowIterator {
    raw: ffi::RenderStateRowIterator,
}

impl RowIterator {
    pub fn new() -> Result<Self> {
        let mut raw = core::ptr::null_mut();
        from_result(unsafe { ffi::ghostty_render_state_row_iterator_new(core::ptr::null(), &mut raw) })?;
        Ok(Self { raw })
    }

    pub fn update<'s>(&'s mut self, snapshot: &'s Snapshot<'_>) -> Result<RowIteration<'s>> {
        from_result(unsafe {
            ffi::ghostty_render_state_get(snapshot.state.raw, ffi::RENDER_ROW_ITERATOR, core::ptr::from_mut(&mut self.raw).cast())
        })?;
        Ok(RowIteration {
            iter: self,
            _phan: PhantomData,
        })
    }
}

impl Drop for RowIterator {
    fn drop(&mut self) {
        unsafe { ffi::ghostty_render_state_row_iterator_free(self.raw) };
    }
}

pub struct RowIteration<'s> {
    iter: &'s mut RowIterator,
    _phan: PhantomData<&'s Snapshot<'s>>,
}

impl RowIteration<'_> {
    pub fn next(&mut self) -> Option<&Self> {
        if unsafe { ffi::ghostty_render_state_row_iterator_next(self.iter.raw) } {
            Some(self)
        } else {
            None
        }
    }

    pub fn next_dirty(&mut self) -> Option<u16> {
        let mut y = 0u16;
        if unsafe { ffi::ghostty_render_state_row_iterator_next_dirty(self.iter.raw, &mut y) } {
            Some(y)
        } else {
            None
        }
    }

    pub fn selection(&self) -> Result<Option<(u16, u16)>> {
        let mut value = ffi::sized(ffi::RenderStateRowSelection::default());
        let code = unsafe {
            ffi::ghostty_render_state_row_get(self.iter.raw, ffi::RENDER_ROW_SELECTION, core::ptr::from_mut(&mut value).cast())
        };
        Ok(from_optional_result(code, value)?.map(|range| (range.start_x, range.end_x)))
    }

    pub fn raw_row(&self) -> Result<Row> {
        let mut value = MaybeUninit::<ffi::Row>::zeroed();
        from_result(unsafe { ffi::ghostty_render_state_row_get(self.iter.raw, ffi::RENDER_ROW_RAW, value.as_mut_ptr().cast()) })?;
        Ok(Row(unsafe { value.assume_init() }))
    }
}

pub struct CellIterator {
    raw: ffi::RenderStateRowCells,
}

impl CellIterator {
    pub fn new() -> Result<Self> {
        let mut raw = core::ptr::null_mut();
        from_result(unsafe { ffi::ghostty_render_state_row_cells_new(core::ptr::null(), &mut raw) })?;
        Ok(Self { raw })
    }

    pub fn update<'s>(&'s mut self, row: &'s RowIteration<'_>) -> Result<CellIteration<'s>> {
        from_result(unsafe {
            ffi::ghostty_render_state_row_get(row.iter.raw, ffi::RENDER_ROW_CELLS, core::ptr::from_mut(&mut self.raw).cast())
        })?;
        Ok(CellIteration {
            iter: self,
            _phan: PhantomData,
        })
    }
}

impl Drop for CellIterator {
    fn drop(&mut self) {
        unsafe { ffi::ghostty_render_state_row_cells_free(self.raw) };
    }
}

pub struct CellIteration<'s> {
    iter: &'s mut CellIterator,
    _phan: PhantomData<&'s RowIteration<'s>>,
}

impl CellIteration<'_> {
    pub fn next(&mut self) -> Option<&Self> {
        if unsafe { ffi::ghostty_render_state_row_cells_next(self.iter.raw) } {
            Some(self)
        } else {
            None
        }
    }

    fn get<T>(&self, tag: i32) -> Result<T> {
        let mut value = MaybeUninit::<T>::zeroed();
        from_result(unsafe { ffi::ghostty_render_state_row_cells_get(self.iter.raw, tag, value.as_mut_ptr().cast()) })?;
        Ok(unsafe { value.assume_init() })
    }

    pub fn raw_cell(&self) -> Result<Cell> {
        self.get(ffi::RENDER_CELL_RAW).map(Cell)
    }

    pub fn style(&self) -> Result<Style> {
        let mut value = ffi::Style::default();
        from_result(unsafe {
            ffi::ghostty_render_state_row_cells_get(self.iter.raw, ffi::RENDER_CELL_STYLE, core::ptr::from_mut(&mut value).cast())
        })?;
        Ok(Style::from(value))
    }

    pub fn fg_color(&self) -> Result<Option<RgbColor>> {
        match self.get::<ffi::ColorRgb>(ffi::RENDER_CELL_FG_COLOR) {
            Ok(color) => Ok(Some(color.into())),
            Err(crate::Error::InvalidValue) => Ok(None),
            Err(err) => Err(err),
        }
    }

    pub fn bg_color(&self) -> Result<Option<RgbColor>> {
        match self.get::<ffi::ColorRgb>(ffi::RENDER_CELL_BG_COLOR) {
            Ok(color) => Ok(Some(color.into())),
            Err(crate::Error::InvalidValue) => Ok(None),
            Err(err) => Err(err),
        }
    }

    pub fn graphemes_len(&self) -> Result<u32> {
        self.get(ffi::RENDER_CELL_GRAPHEMES_LEN)
    }

    pub fn graphemes_utf8(&self, buf: &mut String) -> Result<()> {
        buf.clear();
        let bytes = unsafe { buf.as_mut_vec() };
        loop {
            let mut cbuf = ffi::Buffer {
                ptr: bytes.as_mut_ptr(),
                cap: bytes.capacity(),
                len: 0,
            };
            let result = unsafe {
                ffi::ghostty_render_state_row_cells_get(
                    self.iter.raw,
                    ffi::RENDER_CELL_GRAPHEMES_UTF8,
                    core::ptr::from_mut(&mut cbuf).cast(),
                )
            };
            match result {
                ffi::SUCCESS => {
                    unsafe { bytes.set_len(cbuf.len) };
                    return Ok(());
                }
                ffi::OUT_OF_SPACE => bytes.reserve(cbuf.len.max(1)),
                ffi::OUT_OF_MEMORY => return Err(crate::Error::OutOfMemory),
                _ => return Err(crate::Error::InvalidValue),
            }
        }
    }

    pub fn is_selected(&self) -> Result<bool> {
        self.get(ffi::RENDER_CELL_SELECTED)
    }

    pub fn has_styling(&self) -> Result<bool> {
        self.get(ffi::RENDER_CELL_HAS_STYLING)
    }
}
