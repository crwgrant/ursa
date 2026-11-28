use std::{cell::RefCell, path::PathBuf, sync::Arc};

use ghostty_vt::{
    Terminal,
    error::Error,
    render::{CellIterator, RenderState, RowIterator},
    screen::CellWide,
    style::RgbColor,
    terminal::{Point as TermPoint, PointCoordinate},
};
use gpui::{
    Bounds, ContentMask, Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Hsla, Pixels, Point, SharedString, TextAlign,
    TextRun, UnderlineStyle, Window, fill, point, px, rgb, size,
};

use crate::theme;

#[derive(Clone, Debug)]
pub struct Frame {
    pub background: Rgb,
    pub _foreground: Rgb,
    pub rows: Vec<Arc<FrameRow>>,
    pub cursor: Option<CursorCell>,
    pub has_selection: bool,
    pub scrollbar: Scrollbar,
}

/// Ghostty viewport scrollbar, in rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scrollbar {
    pub total: u64,
    pub offset: u64,
    pub len: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollbarThumb {
    pub top: f32,
    pub height: f32,
}

impl Scrollbar {
    pub fn overflow(&self) -> bool {
        self.total > self.len && self.len > 0
    }

    pub fn max_offset(&self) -> u64 {
        self.total.saturating_sub(self.len)
    }

    pub fn thumb(&self, track: f32) -> ScrollbarThumb {
        let track = track.max(1.0);
        if !self.overflow() {
            return ScrollbarThumb { top: 0.0, height: track };
        }
        let min_thumb = (track * 0.12).clamp(18.0, 48.0);
        let height = ((self.len as f32 / self.total as f32) * track).max(min_thumb).min(track);
        let travel = (track - height).max(0.0);
        let t = if self.max_offset() == 0 {
            0.0
        } else {
            self.offset as f32 / self.max_offset() as f32
        };
        ScrollbarThumb {
            top: t.clamp(0.0, 1.0) * travel,
            height,
        }
    }

    pub fn offset_at(&self, thumb_top: f32, track: f32) -> u64 {
        let thumb = self.thumb(track);
        let travel = (track - thumb.height).max(0.0);
        if travel <= 0.0 || self.max_offset() == 0 {
            return 0;
        }
        let t = (thumb_top / travel).clamp(0.0, 1.0);
        (t * self.max_offset() as f32).round() as u64
    }
}

impl From<ghostty_vt::terminal::Scrollbar> for Scrollbar {
    fn from(value: ghostty_vt::terminal::Scrollbar) -> Self {
        Self {
            total: value.total,
            offset: value.offset,
            len: value.len,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FrameRow {
    pub spans: Vec<FrameSpan>,
    pub wrapped: bool,
    selected: bool,
}

#[derive(Clone, Debug)]
pub struct FrameSpan {
    pub text: String,
    pub columns: u16,
    pub fg: Rgb,
    pub bg: Option<Rgb>,
    pub bold: bool,
    pub link: Option<String>,
    /// Byte length of each grapheme cluster in `text`.
    cluster_bytes: Vec<u16>,
    /// Grid columns occupied by each cluster. Sum equals `columns` for text spans.
    cluster_cols: Vec<u16>,
}

#[derive(Clone, Copy, Debug)]
pub struct CursorCell {
    pub x: u16,
    pub y: u16,
}

/// A clickable link and the viewport cells it occupies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkHit {
    pub action: LinkAction,
    pub ranges: Vec<LinkRange>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkAction {
    OpenUrl(String),
    OpenFolder(PathBuf),
}

impl LinkAction {
    pub fn clipboard_text(&self) -> String {
        match self {
            Self::OpenUrl(url) => url.clone(),
            Self::OpenFolder(path) => path.to_string_lossy().into_owned(),
        }
    }

    pub fn open(&self, cx: &mut gpui::App) {
        match self {
            Self::OpenUrl(url) => cx.open_url(url),
            Self::OpenFolder(path) => cx.open_with_system(path),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkRange {
    pub row: u32,
    pub start_col: u16,
    pub end_col: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub fn from_ghostty(color: RgbColor) -> Self {
        Self {
            r: color.r,
            g: color.g,
            b: color.b,
        }
    }

    pub fn to_hsla(self) -> Hsla {
        rgb(((self.r as u32) << 16) | ((self.g as u32) << 8) | self.b as u32).into()
    }
}

pub fn capture(
    terminal: &Terminal,
    render_state: &mut RenderState,
    row_it: &mut RowIterator,
    cell_it: &mut CellIterator,
    previous: Option<&Frame>,
) -> ghostty_vt::error::Result<Option<Frame>> {
    let snapshot = render_state.update(terminal)?;
    let dirty = snapshot.dirty()?;
    if dirty == ghostty_vt::render::Dirty::False {
        return Ok(None);
    }

    let colors = snapshot.colors()?;
    let row_count = snapshot.rows()? as usize;
    let mut text = String::with_capacity(16);
    let mut row_iter = row_it.update(&snapshot)?;
    let reuse = previous.filter(|frame| dirty == ghostty_vt::render::Dirty::Partial && frame.rows.len() == row_count);

    let rows = if let Some(previous) = reuse {
        let mut rows = previous.rows.clone();
        while let Some(y) = row_iter.next_dirty() {
            let index = y as usize;
            if index >= rows.len() {
                continue;
            }
            rows[index] = Arc::new(capture_row(terminal, &row_iter, cell_it, colors, y as u32, &mut text)?);
        }
        rows
    } else {
        let mut rows = Vec::with_capacity(row_count);
        let mut row_idx = 0u32;
        while row_iter.next().is_some() {
            rows.push(Arc::new(capture_row(terminal, &row_iter, cell_it, colors, row_idx, &mut text)?));
            row_idx += 1;
        }
        rows
    };
    let has_selection = rows.iter().any(|row| row.selected);

    let cursor = if snapshot.cursor_visible()? {
        snapshot.cursor_viewport()?.map(|vp| CursorCell { x: vp.x, y: vp.y })
    } else {
        None
    };

    let scrollbar = terminal.scrollbar().ok().map(Scrollbar::from).unwrap_or_default();

    let frame = Frame {
        background: Rgb::from_ghostty(colors.background),
        _foreground: Rgb::from_ghostty(colors.foreground),
        rows,
        cursor,
        has_selection,
        scrollbar,
    };
    drop(row_iter);
    drop(snapshot);
    render_state.clean();
    Ok(Some(frame))
}

fn capture_row(
    terminal: &Terminal,
    row: &ghostty_vt::render::RowIteration<'_>,
    cell_it: &mut CellIterator,
    colors: ghostty_vt::render::Colors,
    row_idx: u32,
    text: &mut String,
) -> ghostty_vt::error::Result<FrameRow> {
    let wrapped = row.raw_row()?.is_wrapped().unwrap_or(false);
    let selected_range = row.selection().ok().flatten();
    let mut spans = Vec::new();
    let mut current: Option<FrameSpan> = None;
    let mut cell_iter = cell_it.update(row)?;
    let mut col = 0u16;

    while let Some(cell) = cell_iter.next() {
        let raw = cell.raw_cell().ok();
        let wide = raw.and_then(|cell| cell.wide().ok()).unwrap_or(CellWide::Narrow);
        let Some(columns) = display_columns(wide) else {
            continue;
        };

        let mut fg = cell.fg_color()?.unwrap_or(colors.foreground);
        let mut bg = cell.bg_color()?;
        let mut bold = false;

        if cell.has_styling()? {
            let style = cell.style()?;
            if style.inverse {
                let default_bg = bg.unwrap_or(colors.background);
                bg = Some(fg);
                fg = default_bg;
            }
            bold = style.bold;
        }

        let selected =
            selected_range.is_some_and(|(start, end)| col <= end && col.saturating_add(columns.saturating_sub(1)) >= start);
        if selected {
            let selected_bg = bg.unwrap_or(colors.background);
            bg = Some(fg);
            fg = selected_bg;
        }

        let link = if raw.is_some_and(|cell| cell.has_hyperlink().ok().unwrap_or(false)) {
            hyperlink_uri(terminal, col, row_idx)
        } else {
            None
        };

        text.clear();
        cell.graphemes_utf8(text)?;
        if text.is_empty() {
            flush_span(&mut spans, &mut current);
            spans.push(empty_span(columns, fg, bg, bold, link));
            col = col.saturating_add(columns);
            continue;
        }
        let next = text_span(text.clone(), columns, fg, bg, bold, link);

        match current.as_mut() {
            Some(span) if can_merge(span, &next) => {
                span.text.push_str(&next.text);
                span.columns = span.columns.saturating_add(next.columns);
                span.cluster_bytes.extend_from_slice(&next.cluster_bytes);
                span.cluster_cols.extend_from_slice(&next.cluster_cols);
            }
            Some(_) => {
                flush_span(&mut spans, &mut current);
                current = Some(next);
            }
            None => current = Some(next),
        }
        col = col.saturating_add(columns);
    }

    flush_span(&mut spans, &mut current);
    Ok(FrameRow {
        spans,
        wrapped,
        selected: selected_range.is_some(),
    })
}

fn flush_span(spans: &mut Vec<FrameSpan>, current: &mut Option<FrameSpan>) {
    if let Some(span) = current.take() {
        spans.push(span);
    }
}

fn display_columns(wide: CellWide) -> Option<u16> {
    match wide {
        CellWide::Narrow => Some(1),
        CellWide::Wide => Some(2),
        CellWide::SpacerTail | CellWide::SpacerHead => None,
    }
}

fn empty_span(columns: u16, fg: RgbColor, bg: Option<RgbColor>, bold: bool, link: Option<String>) -> FrameSpan {
    FrameSpan {
        text: String::new(),
        columns,
        fg: Rgb::from_ghostty(fg),
        bg: bg.map(Rgb::from_ghostty),
        bold,
        link,
        cluster_bytes: Vec::new(),
        cluster_cols: Vec::new(),
    }
}

fn text_span(text: String, columns: u16, fg: RgbColor, bg: Option<RgbColor>, bold: bool, link: Option<String>) -> FrameSpan {
    let bytes = text.len() as u16;
    FrameSpan {
        text,
        columns,
        fg: Rgb::from_ghostty(fg),
        bg: bg.map(Rgb::from_ghostty),
        bold,
        link,
        cluster_bytes: vec![bytes],
        cluster_cols: vec![columns],
    }
}

fn can_merge(current: &FrameSpan, next: &FrameSpan) -> bool {
    next.columns == 1
        && current.cluster_cols.iter().all(|&width| width == 1)
        && current.fg == next.fg
        && current.bg == next.bg
        && current.bold == next.bold
        && current.link == next.link
}

fn span_clusters(span: &FrameSpan) -> Vec<(&str, u16)> {
    let mut clusters = Vec::with_capacity(span.cluster_cols.len());
    let mut offset = 0usize;
    for (&bytes, &cols) in span.cluster_bytes.iter().zip(&span.cluster_cols) {
        let next = offset.saturating_add(bytes as usize);
        if next <= span.text.len() && offset <= next {
            clusters.push((&span.text[offset..next], cols));
        }
        offset = next;
    }
    if clusters.is_empty() && !span.text.is_empty() {
        clusters.push((span.text.as_str(), span.columns.max(1)));
    }
    clusters
}

fn text_for_column_range(span: &FrameSpan, rel_start: u16, rel_end: u16) -> String {
    let mut col = 0u16;
    let mut out = String::new();
    for (text, width) in span_clusters(span) {
        let next = col.saturating_add(width);
        if next > rel_start && col < rel_end {
            out.push_str(text);
        }
        col = next;
    }
    out
}

fn is_wide_glyph(span: &FrameSpan) -> bool {
    !span.text.is_empty() && span.cluster_cols.iter().any(|&width| width > 1)
}

fn cursor_cover(frame: &Frame) -> Option<(u16, u16, u16)> {
    let cursor = frame.cursor?;
    let row = frame.rows.get(cursor.y as usize)?;
    let mut col = 0u16;
    for span in &row.spans {
        let end = col.saturating_add(span.columns);
        if cursor.x >= col && cursor.x < end {
            return Some((col, cursor.y, span.columns.max(1)));
        }
        col = end;
    }
    Some((cursor.x, cursor.y, 1))
}

fn hyperlink_uri(terminal: &Terminal, col: u16, row: u32) -> Option<String> {
    let grid_ref = terminal
        .grid_ref(TermPoint::Viewport(PointCoordinate { x: col, y: row }))
        .ok()?;
    let mut buf = vec![0u8; 256];
    loop {
        match grid_ref.hyperlink_uri(&mut buf) {
            Ok(0) => return None,
            Ok(len) => return String::from_utf8(buf[..len].to_vec()).ok(),
            Err(Error::OutOfSpace { required }) if required > buf.len() => {
                buf.resize(required.max(buf.len().saturating_mul(2)), 0);
            }
            Err(_) => return None,
        }
    }
}

impl Frame {
    pub fn link_at(&self, row: u32, col: u16) -> Option<LinkHit> {
        let row = row as usize;
        if let Some(uri) = hyperlink_at_cell(self, row, col) {
            if let Some(action) = action_from_osc8(&uri) {
                return osc8_hit(self, row, col, &uri, action);
            }
        }
        regex_hit(self, row, col)
    }
}

fn hyperlink_at_cell(frame: &Frame, row: usize, col: u16) -> Option<String> {
    let row = frame.rows.get(row)?;
    let mut x = 0u16;
    for span in &row.spans {
        if col < x.saturating_add(span.columns) {
            return span.link.clone();
        }
        x = x.saturating_add(span.columns);
    }
    None
}

fn paragraph_at(frame: &Frame, row: usize, col: u16) -> Option<(String, Vec<(usize, u16, u16, usize)>, usize)> {
    if row >= frame.rows.len() {
        return None;
    }
    let (start, end) = wrapped_range(&frame.rows, row);
    let mut text = String::new();
    let mut cells = Vec::new();
    let mut click_at = None;
    for r in start..=end {
        let mut x = 0u16;
        for span in &frame.rows[r].spans {
            if span.text.is_empty() {
                if r == row && col >= x && col < x.saturating_add(span.columns) && click_at.is_none() {
                    click_at = Some(text.len().saturating_sub(1));
                }
                x = x.saturating_add(span.columns);
                continue;
            }
            let mut local = 0u16;
            for (cluster, width) in span_clusters(span) {
                let cell_col = x.saturating_add(local);
                if r == row && col >= cell_col && col < cell_col.saturating_add(width) && click_at.is_none() {
                    click_at = Some(text.len());
                }
                text.push_str(cluster);
                cells.push((r, cell_col, width, cluster.len()));
                local = local.saturating_add(width);
            }
            if r == row && click_at.is_none() && col >= x && col < x.saturating_add(span.columns) {
                click_at = Some(text.len().saturating_sub(1));
            }
            x = x.saturating_add(span.columns);
        }
    }
    let at = click_at.filter(|_| !text.is_empty())?;
    let at = at.min(text.len().saturating_sub(1));
    Some((text, cells, at))
}

fn osc8_hit(frame: &Frame, row: usize, col: u16, uri: &str, action: LinkAction) -> Option<LinkHit> {
    let (start, end) = wrapped_range(&frame.rows, row);
    let mut cells = Vec::new();
    let mut found = false;
    let mut in_run = false;
    for r in start..=end {
        let mut x = 0u16;
        for span in &frame.rows[r].spans {
            let matches = span.link.as_deref() == Some(uri);
            for _ in 0..span.columns {
                if matches {
                    if r == row && x == col {
                        found = true;
                    }
                    in_run = true;
                    cells.push((r, x));
                } else if in_run {
                    if found {
                        return Some(LinkHit {
                            action,
                            ranges: coalesce_ranges(&cells),
                        });
                    }
                    cells.clear();
                    in_run = false;
                }
                x = x.saturating_add(1);
            }
        }
    }
    if found && !cells.is_empty() {
        Some(LinkHit {
            action,
            ranges: coalesce_ranges(&cells),
        })
    } else {
        None
    }
}

fn regex_hit(frame: &Frame, row: usize, col: u16) -> Option<LinkHit> {
    let (text, cells, at) = paragraph_at(frame, row, col)?;
    if let Some((start, end, url)) = find_web_url_at(&text, at) {
        return hit_from_span(&text, &cells, start, end, LinkAction::OpenUrl(url));
    }
    if let Some((start, end, folder)) = find_path_at(&text, at) {
        return hit_from_span(&text, &cells, start, end, LinkAction::OpenFolder(folder));
    }
    None
}

fn hit_from_span(
    _text: &str,
    cells: &[(usize, u16, u16, usize)],
    start: usize,
    end: usize,
    action: LinkAction,
) -> Option<LinkHit> {
    let mut covered = Vec::new();
    let mut offset = 0usize;
    for &(row, col, width, bytes) in cells {
        let next = offset.saturating_add(bytes);
        if offset < end && next > start {
            for extra in 0..width {
                covered.push((row, col.saturating_add(extra)));
            }
        }
        offset = next;
    }
    if covered.is_empty() {
        return None;
    }
    Some(LinkHit {
        action,
        ranges: coalesce_ranges(&covered),
    })
}

fn coalesce_ranges(cells: &[(usize, u16)]) -> Vec<LinkRange> {
    let mut ranges: Vec<LinkRange> = Vec::new();
    for &(row, col) in cells {
        match ranges.last_mut() {
            Some(range) if range.row == row as u32 && range.end_col == col => {
                range.end_col = col.saturating_add(1);
            }
            _ => ranges.push(LinkRange {
                row: row as u32,
                start_col: col,
                end_col: col.saturating_add(1),
            }),
        }
    }
    ranges
}

fn wrapped_range(rows: &[Arc<FrameRow>], row: usize) -> (usize, usize) {
    let mut start = row;
    while start > 0 && rows[start - 1].wrapped {
        start -= 1;
    }
    let mut end = row;
    while end + 1 < rows.len() && rows[end].wrapped {
        end += 1;
    }
    (start, end)
}

fn find_web_url_at(text: &str, at: usize) -> Option<(usize, usize, String)> {
    if text.is_empty() {
        return None;
    }
    let at = at.min(text.len().saturating_sub(1));
    let lower = text.to_ascii_lowercase();
    for prefix in ["https://", "http://", "www."] {
        let mut search = 0;
        while let Some(rel) = lower[search..].find(prefix) {
            let start = search + rel;
            let after = start + prefix.len();
            let extra = lower.as_bytes()[after..]
                .iter()
                .copied()
                .take_while(|&b| is_url_byte(b))
                .count();
            let end = trim_url_end(&lower, start, after + extra);
            if end > after && at >= start && at < end {
                let mut url = text[start..end].to_string();
                if url.to_ascii_lowercase().starts_with("www.") {
                    url.insert_str(0, "https://");
                }
                if is_web_url(&url) {
                    return Some((start, end, url));
                }
            }
            search = start + prefix.len();
        }
    }
    None
}

fn is_url_byte(byte: u8) -> bool {
    matches!(
        byte,
        b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'.'
            | b'_'
            | b'~'
            | b':'
            | b'/'
            | b'?'
            | b'#'
            | b'['
            | b']'
            | b'@'
            | b'!'
            | b'$'
            | b'&'
            | b'\''
            | b'('
            | b')'
            | b'*'
            | b'+'
            | b','
            | b';'
            | b'='
            | b'%'
    )
}

fn trim_url_end(lower: &str, start: usize, mut end: usize) -> usize {
    let bytes = lower.as_bytes();
    while end > start {
        match bytes[end - 1] {
            b'.' | b',' | b';' | b':' | b'?' | b'!' => end -= 1,
            b')' if unmatched(&bytes[start..end], b'(', b')') => end -= 1,
            b']' if unmatched(&bytes[start..end], b'[', b']') => end -= 1,
            b'}' if unmatched(&bytes[start..end], b'{', b'}') => end -= 1,
            b'>' if unmatched(&bytes[start..end], b'<', b'>') => end -= 1,
            b'\'' | b'"' => end -= 1,
            _ => break,
        }
    }
    end
}

fn unmatched(bytes: &[u8], open: u8, close: u8) -> bool {
    let mut depth = 0i32;
    for &byte in bytes {
        if byte == open {
            depth += 1;
        } else if byte == close {
            depth -= 1;
        }
    }
    depth < 0
}

fn is_web_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://"))
        && lower.len() > 8
        && lower.bytes().any(|b| b != b'/' && b != b':')
}

fn action_from_osc8(uri: &str) -> Option<LinkAction> {
    if is_web_url(uri) {
        return Some(LinkAction::OpenUrl(uri.to_string()));
    }
    folder_from_raw(uri).map(LinkAction::OpenFolder)
}

fn find_path_at(text: &str, at: usize) -> Option<(usize, usize, PathBuf)> {
    if text.is_empty() {
        return None;
    }
    let mut at = at.min(text.len().saturating_sub(1));
    while at > 0 && !text.is_char_boundary(at) {
        at -= 1;
    }
    if !text[at..].chars().next().is_some_and(is_path_char) {
        return None;
    }

    let mut start = at;
    for (idx, ch) in text[..at].char_indices().rev() {
        if is_path_char(ch) {
            start = idx;
        } else {
            break;
        }
    }

    let mut end = at;
    for (rel, ch) in text[at..].char_indices() {
        if is_path_char(ch) {
            end = at + rel + ch.len_utf8();
        } else {
            break;
        }
    }

    let span = &text[start..end];
    let trimmed = trim_path_span(span);
    if trimmed.is_empty() {
        return None;
    }
    let end = start + trimmed.len();
    let folder = folder_from_raw(trimmed)?;
    Some((start, end, folder))
}

fn is_path_char(ch: char) -> bool {
    if ch.is_ascii() {
        matches!(
            ch as u8,
            b'A'..=b'Z'
                | b'a'..=b'z'
                | b'0'..=b'9'
                | b'/'
                | b'.'
                | b'_'
                | b'-'
                | b'~'
                | b'+'
                | b'@'
                | b'%'
                | b':'
        )
    } else {
        !ch.is_whitespace() && !matches!(ch, '<' | '>' | '|' | '"' | '\'')
    }
}

fn trim_path_span(span: &str) -> &str {
    let mut trimmed = span;
    loop {
        if trimmed.len() > 1 {
            let last = trimmed.as_bytes()[trimmed.len() - 1];
            if matches!(last, b'.' | b',' | b';' | b'!' | b'?' | b')' | b']' | b'\'' | b'"') {
                trimmed = &trimmed[..trimmed.len() - 1];
                continue;
            }
        }
        if let Some((head, tail)) = trimmed.rsplit_once(':') {
            if !head.is_empty()
                && !tail.is_empty()
                && tail.bytes().all(|b| b.is_ascii_digit())
                && !head.eq_ignore_ascii_case("file")
            {
                trimmed = head;
                continue;
            }
        }
        break;
    }
    trimmed
}

fn looks_like_path(raw: &str) -> bool {
    if raw == "~" || raw.starts_with("~/") || raw.starts_with("file:") {
        return true;
    }
    if raw.starts_with('/') {
        return raw.len() > 1;
    }
    if is_windows_drive_path(raw) {
        return true;
    }
    let has_separator = raw.contains('/') || raw.contains('\\');
    (raw.starts_with("./") || raw.starts_with(".\\") || raw.starts_with("../") || raw.starts_with("..\\") || has_separator)
        && !raw.starts_with("http:")
        && !raw.starts_with("https:")
}

fn is_windows_drive_path(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/')
}

fn folder_from_raw(raw: &str) -> Option<PathBuf> {
    if !looks_like_path(raw) {
        return None;
    }
    let path = expand_user_path(raw)?;
    if path.is_dir() {
        return Some(path);
    }
    if path.is_file() {
        return path.parent().filter(|parent| parent.is_dir()).map(PathBuf::from);
    }
    None
}

fn expand_user_path(raw: &str) -> Option<PathBuf> {
    if raw.starts_with("file:") {
        return crate::cwd::parse_pwd(raw).filter(|cwd| !cwd.is_remote()).map(|cwd| cwd.path);
    }
    if raw == "~" {
        return crate::pty::home_dir();
    }
    if let Some(rest) = raw.strip_prefix("~/") {
        let mut home = crate::pty::home_dir()?;
        home.push(rest);
        return Some(home);
    }
    if raw.starts_with('/') || is_windows_drive_path(raw) {
        return Some(PathBuf::from(raw));
    }
    std::env::current_dir().ok().map(|cwd| cwd.join(raw))
}

pub fn paint(
    frame: &Frame,
    bounds: Bounds<Pixels>,
    cell: Point<Pixels>,
    font: &Font,
    font_size: Pixels,
    hovered: Option<&LinkHit>,
    focused: bool,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    window.paint_quad(fill(bounds, frame.background.to_hsla()));

    let colors = theme::colors(cx);
    let mut wash: Hsla = rgb(colors.accent).into();
    wash.a = 0.22;
    let link_color: Hsla = rgb(colors.accent).into();
    let cursor_color = rgb(colors.cursor);
    let underline = UnderlineStyle {
        thickness: px(1.0),
        color: Some(link_color),
        wavy: false,
    };

    let mut y = bounds.origin.y + theme::TERMINAL_PAD;
    for (row_idx, row) in frame.rows.iter().enumerate() {
        let highlights = row_highlights(hovered, row_idx);

        let mut x = bounds.origin.x + theme::TERMINAL_PAD;
        for span in &row.spans {
            let width = cell.x * span.columns as f32;
            if let Some(bg) = span.bg {
                window.paint_quad(fill(
                    Bounds {
                        origin: point(x, y),
                        size: size(width, cell.y),
                    },
                    bg.to_hsla(),
                ));
            }
            x += width;
        }

        for &(start_col, end_col) in &highlights {
            let width = cell.x * (end_col.saturating_sub(start_col)) as f32;
            if width > px(0.0) {
                window.paint_quad(fill(
                    Bounds {
                        origin: point(bounds.origin.x + theme::TERMINAL_PAD + cell.x * start_col as f32, y),
                        size: size(width, cell.y),
                    },
                    wash,
                ));
            }
        }

        // A block cursor is painted under glyphs so the current cell stays
        // readable and lines up with the same grid used for text.
        if focused && crate::config::cursor_shape(cx) == crate::config::CursorShape::Block {
            if let Some((x_col, _, columns)) = cursor_cover(frame).filter(|&(_, y_row, _)| y_row as usize == row_idx) {
                window.paint_quad(fill(
                    Bounds {
                        origin: point(bounds.origin.x + theme::TERMINAL_PAD + cell.x * x_col as f32, y),
                        size: size(cell.x * columns as f32, cell.y),
                    },
                    cursor_color,
                ));
            }
        }

        x = bounds.origin.x + theme::TERMINAL_PAD;
        let mut col = 0u16;
        for span in &row.spans {
            paint_span_text(span, col, x, y, cell, font, font_size, &highlights, link_color, underline, window, cx);
            x += cell.x * span.columns as f32;
            col = col.saturating_add(span.columns);
        }

        // A bar cursor sits on top of the glyph so it stays visible.
        if focused && crate::config::cursor_shape(cx) == crate::config::CursorShape::Bar {
            if let Some(cursor) = frame.cursor.filter(|cursor| cursor.y as usize == row_idx) {
                let width = (cell.x * 0.12).max(px(1.5));
                window.paint_quad(fill(
                    Bounds {
                        origin: point(bounds.origin.x + theme::TERMINAL_PAD + cell.x * cursor.x as f32, y),
                        size: size(width, cell.y),
                    },
                    cursor_color,
                ));
            }
        }

        y += cell.y;
    }
}

fn row_highlights(hovered: Option<&LinkHit>, row: usize) -> Vec<(u16, u16)> {
    let Some(hit) = hovered else {
        return Vec::new();
    };
    hit.ranges
        .iter()
        .filter(|range| range.row as usize == row)
        .map(|range| (range.start_col, range.end_col))
        .collect()
}

fn paint_span_text(
    span: &FrameSpan,
    span_col: u16,
    x: Pixels,
    y: Pixels,
    cell: Point<Pixels>,
    font: &Font,
    font_size: Pixels,
    highlights: &[(u16, u16)],
    link_color: Hsla,
    underline: UnderlineStyle,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    if span.text.is_empty() {
        return;
    }

    if is_wide_glyph(span) {
        let highlighted = range_overlaps(span_col, span_col.saturating_add(span.columns), highlights);
        paint_shaped_run(
            &span.text,
            x,
            y,
            cell.x * span.columns as f32,
            cell.y,
            1,
            span.bold,
            highlighted,
            span.fg,
            font,
            font_size,
            link_color,
            underline,
            true,
            window,
            cx,
        );
        return;
    }

    let span_end = span_col.saturating_add(span.columns);
    let mut cursor = span_col;
    let mut origin_x = x;
    let mut cuts: Vec<(u16, u16, bool)> = Vec::new();
    for &(h0, h1) in highlights {
        let start = h0.max(span_col);
        let end = h1.min(span_end);
        if start >= end {
            continue;
        }
        if cursor < start {
            cuts.push((cursor, start, false));
        }
        cuts.push((start, end, true));
        cursor = end;
    }
    if cursor < span_end {
        cuts.push((cursor, span_end, false));
    }
    if cuts.is_empty() {
        cuts.push((span_col, span_end, false));
    }

    for (from, to, highlighted) in cuts {
        let columns = to.saturating_sub(from);
        let width = cell.x * columns as f32;
        let text = text_for_column_range(span, from.saturating_sub(span_col), to.saturating_sub(span_col));
        if !text.is_empty() {
            paint_shaped_run(
                &text,
                origin_x,
                y,
                width,
                cell.y,
                columns,
                span.bold,
                highlighted,
                span.fg,
                font,
                font_size,
                link_color,
                underline,
                false,
                window,
                cx,
            );
        }
        origin_x += width;
    }
}

fn range_overlaps(start: u16, end: u16, highlights: &[(u16, u16)]) -> bool {
    highlights.iter().any(|&(h0, h1)| h0 < end && h1 > start)
}

fn paint_shaped_run(
    text: &str,
    x: Pixels,
    y: Pixels,
    width: Pixels,
    height: Pixels,
    force_cells: u16,
    bold: bool,
    highlighted: bool,
    fg: Rgb,
    font: &Font,
    font_size: Pixels,
    link_color: Hsla,
    underline: UnderlineStyle,
    clip: bool,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let run_font = if bold || highlighted {
        font.clone().bold()
    } else {
        font.clone()
    };
    let force_width = if force_cells == 0 {
        None
    } else {
        Some(width / force_cells as f32)
    };
    let line = window.text_system().shape_line(
        SharedString::from(text),
        font_size,
        &[TextRun {
            len: text.len(),
            font: run_font,
            color: if highlighted { link_color } else { fg.to_hsla() },
            background_color: None,
            underline: highlighted.then_some(underline),
            strikethrough: None,
        }],
        force_width,
    );
    if clip {
        let bounds = Bounds {
            origin: point(x, y),
            size: size(width, height),
        };
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let _ = line.paint(point(x, y), height, TextAlign::Left, None, window, cx);
        });
    } else {
        let _ = line.paint(point(x, y), height, TextAlign::Left, None, window, cx);
    }
}

pub fn terminal_font(cx: &gpui::App) -> Font {
    let family = crate::config::font_family(cx);
    thread_local! {
        static CACHED: RefCell<Option<(SharedString, Font)>> = const { RefCell::new(None) };
    }
    CACHED.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some((cached_family, font)) = slot.as_ref() {
            if *cached_family == family {
                return font.clone();
            }
        }
        let font = Font {
            family: family.clone(),
            features: terminal_font_features(),
            fallbacks: terminal_font_fallbacks(family.as_ref()),
            weight: FontWeight::NORMAL,
            style: FontStyle::Normal,
        };
        *slot = Some((family, font.clone()));
        font
    })
}

/// DirectWrite turns `liga` / `clig` / `calt` on unless they are explicitly
/// disabled. Fonts such as JetBrains Mono then fold pairs like `!=` into one
/// glyph, and GPUI's per-glyph `force_width` snap no longer matches the
/// character grid.
fn terminal_font_features() -> FontFeatures {
    FontFeatures(std::sync::Arc::new(vec![("calt".into(), 0), ("liga".into(), 0), ("clig".into(), 0)]))
}

fn terminal_font_fallbacks(primary: &str) -> Option<FontFallbacks> {
    let mut fonts = Vec::new();
    let mut push = |name: &str| {
        if name.eq_ignore_ascii_case(primary) {
            return;
        }
        if fonts.iter().any(|existing: &String| existing.eq_ignore_ascii_case(name)) {
            return;
        }
        fonts.push(name.to_string());
    };
    for name in crate::config::default_font_candidates() {
        push(name);
    }
    #[cfg(target_os = "macos")]
    {
        push("Menlo");
        push("Apple Color Emoji");
    }
    #[cfg(target_os = "windows")]
    {
        push("Cascadia Mono");
        push("Consolas");
        push("Courier New");
        push("Segoe UI Emoji");
    }
    if fonts.is_empty() {
        None
    } else {
        Some(FontFallbacks::from_fonts(fonts))
    }
}

pub fn measure_cell(window: &mut Window, cx: &gpui::App) -> Point<Pixels> {
    let font = terminal_font(cx);
    let font_size = px(crate::config::font_size(cx));
    // Average a run of identical glyphs so rounding in the shaper does not
    // inflate a single "M" into a too-wide cell.
    const SAMPLE: &str = "MMMMMMMM";
    let line = window.text_system().shape_line(
        SharedString::from(SAMPLE),
        font_size,
        &[TextRun {
            len: SAMPLE.len(),
            font,
            color: rgb(theme::colors(cx).text).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        }],
        None,
    );
    let width = (line.width / SAMPLE.len() as f32).max(px(1.0));
    point(width, px(crate::config::font_size(cx) * theme::LINE_HEIGHT))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb_black() -> Rgb {
        Rgb { r: 0, g: 0, b: 0 }
    }

    fn test_span(text: &str, columns: u16) -> FrameSpan {
        FrameSpan {
            text: text.to_string(),
            columns,
            fg: rgb_black(),
            bg: None,
            bold: false,
            link: None,
            cluster_bytes: vec![text.len() as u16],
            cluster_cols: vec![columns],
        }
    }

    fn merge_narrow(parts: &[&str]) -> FrameSpan {
        let mut span = test_span(parts[0], 1);
        for part in &parts[1..] {
            let next = test_span(part, 1);
            assert!(can_merge(&span, &next));
            span.text.push_str(&next.text);
            span.columns = span.columns.saturating_add(next.columns);
            span.cluster_bytes.extend_from_slice(&next.cluster_bytes);
            span.cluster_cols.extend_from_slice(&next.cluster_cols);
        }
        span
    }

    #[test]
    fn spacers_are_not_painted() {
        assert_eq!(display_columns(CellWide::Narrow), Some(1));
        assert_eq!(display_columns(CellWide::Wide), Some(2));
        assert_eq!(display_columns(CellWide::SpacerTail), None);
        assert_eq!(display_columns(CellWide::SpacerHead), None);
    }

    #[test]
    fn wide_clusters_do_not_merge_into_ascii() {
        let ascii = test_span("a", 1);
        let emoji = test_span("📦", 2);
        assert!(!can_merge(&ascii, &emoji));
        assert!(!can_merge(&emoji, &ascii));
        assert!(can_merge(&ascii, &test_span("b", 1)));
    }

    #[test]
    fn column_range_keeps_whole_clusters() {
        let mixed = merge_narrow(&["h", "i"]);
        let emoji = test_span("📦", 2);
        assert!(!can_merge(&mixed, &emoji));
        assert_eq!(text_for_column_range(&mixed, 0, 1), "h");
        assert_eq!(text_for_column_range(&mixed, 1, 2), "i");
        assert_eq!(text_for_column_range(&emoji, 0, 2), "📦");
        assert_eq!(text_for_column_range(&emoji, 0, 1), "📦");
    }

    #[test]
    fn cursor_covers_the_whole_wide_glyph() {
        let frame = Frame {
            background: rgb_black(),
            _foreground: rgb_black(),
            rows: vec![Arc::new(FrameRow {
                spans: vec![test_span("a", 1), test_span("📦", 2), test_span("b", 1)],
                wrapped: false,
                selected: false,
            })],
            cursor: Some(CursorCell { x: 2, y: 0 }),
            has_selection: false,
            scrollbar: Scrollbar::default(),
        };
        assert_eq!(cursor_cover(&frame), Some((1, 0, 2)));
        let mut on_ascii = frame.clone();
        on_ascii.cursor = Some(CursorCell { x: 0, y: 0 });
        assert_eq!(cursor_cover(&on_ascii), Some((0, 0, 1)));
    }

    #[test]
    fn link_hit_covers_both_columns_of_a_wide_cluster() {
        let cells = vec![(0usize, 0u16, 1u16, 1usize), (0, 1, 2, "📦".len())];
        let text = "a📦";
        let start = text.find('📦').unwrap();
        let hit = hit_from_span(text, &cells, start, text.len(), LinkAction::OpenUrl("https://ex".into())).unwrap();
        assert_eq!(
            hit.ranges,
            vec![LinkRange {
                row: 0,
                start_col: 1,
                end_col: 3,
            }]
        );
    }

    #[test]
    fn scrollbar_thumb_tracks_offset() {
        let scroll = Scrollbar {
            total: 200,
            offset: 0,
            len: 40,
        };
        let top = scroll.thumb(100.0);
        assert!(scroll.overflow());
        assert_eq!(top.top, 0.0);
        assert!(top.height < 100.0);

        let bottom = Scrollbar { offset: 160, ..scroll }.thumb(100.0);
        assert!((bottom.top + bottom.height - 100.0).abs() < 0.01);

        let mid = Scrollbar { offset: 80, ..scroll };
        let thumb = mid.thumb(100.0);
        assert_eq!(mid.offset_at(thumb.top, 100.0), 80);
    }

    #[test]
    fn scrollbar_hidden_without_overflow() {
        let scroll = Scrollbar {
            total: 24,
            offset: 0,
            len: 24,
        };
        assert!(!scroll.overflow());
        assert_eq!(scroll.offset_at(50.0, 100.0), 0);
    }
}
