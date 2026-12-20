//! Pure adaptive geometry shared by drawing and navigation page sizing.

use ratatui::layout::Rect;

use crate::app::{App, Focus, View};

use super::history::metadata_height;

pub(super) const COMPARE_HEADER_ROWS: u16 = 3;
pub(super) const STATUS_DIFF_HEADER_ROWS: u16 = 1;
/// At this width a list and its preview sit side by side.
const SIDE_BY_SIDE_WIDTH: u16 = 110;

pub(super) struct Screen {
    pub header: Rect,
    pub body: Rect,
    pub footer: Rect,
}

impl Screen {
    pub(super) fn new(area: Rect) -> Self {
        let header = area.height.min(1);
        let footer = area.height.saturating_sub(header).min(1);
        let body = area.height - header - footer;
        Self {
            header: Rect::new(area.x, area.y, area.width, header),
            body: Rect::new(area.x, area.y + header, area.width, body),
            footer: Rect::new(area.x, area.y + header + body, area.width, footer),
        }
    }
}

/// Rows available to patch content after reserving the truncation notice.
pub(super) fn diff_content_rows(height: u16, truncated: bool) -> u16 {
    height - u16::from(truncated && height > 1)
}

pub(super) fn can_split_patch(width: u16) -> bool {
    width >= 100
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SplitDirection {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PaneLayout {
    pub primary: Rect,
    pub divider: Option<Rect>,
    pub secondary: Option<Rect>,
    pub direction: Option<SplitDirection>,
}

impl PaneLayout {
    fn single(area: Rect) -> Self {
        Self {
            primary: area,
            divider: None,
            secondary: None,
            direction: None,
        }
    }
}

pub(crate) fn preview_focus_available(app: &App, width: u16, height: u16) -> bool {
    let body = Screen::new(Rect::new(0, 0, width, height)).body;
    log_layout(app, body).secondary.is_some()
}

pub(super) fn preview_fits(area: Rect) -> bool {
    area.height >= 16 && area.width >= 72
}

pub(super) fn pane_layout(app: &App, area: Rect, stacked_percent: u16) -> PaneLayout {
    pane_layout_with(app, area, stacked_percent, 48)
}

/// `side_percent` is the list's share of a side-by-side split.
pub(super) fn pane_layout_with(
    app: &App,
    area: Rect,
    stacked_percent: u16,
    side_percent: u16,
) -> PaneLayout {
    if !app.show_preview || !preview_fits(area) {
        return PaneLayout::single(area);
    }
    if area.width >= SIDE_BY_SIDE_WIDTH {
        // The list keeps about half the width so subjects stay readable; the
        // preview gets one cell of breathing room after the divider.
        let content = area.width.saturating_sub(2);
        let primary_width = content.saturating_mul(side_percent) / 100;
        let secondary_width = content.saturating_sub(primary_width);
        PaneLayout {
            primary: Rect::new(area.x, area.y, primary_width, area.height),
            divider: Some(Rect::new(area.x + primary_width, area.y, 1, area.height)),
            secondary: Some(Rect::new(
                area.x + primary_width + 2,
                area.y,
                secondary_width,
                area.height,
            )),
            direction: Some(SplitDirection::Vertical),
        }
    } else {
        let content = area.height.saturating_sub(1);
        let primary_height = content.saturating_mul(stacked_percent) / 100;
        let secondary_height = content.saturating_sub(primary_height);
        PaneLayout {
            primary: Rect::new(area.x, area.y, area.width, primary_height),
            divider: Some(Rect::new(area.x, area.y + primary_height, area.width, 1)),
            secondary: Some(Rect::new(
                area.x,
                area.y + primary_height + 1,
                area.width,
                secondary_height,
            )),
            direction: Some(SplitDirection::Horizontal),
        }
    }
}

/// History is the dominant surface; its preview is a glance, so the list
/// keeps a little more than half the width.
pub(super) fn log_layout(app: &App, area: Rect) -> PaneLayout {
    if app.commits.is_empty() {
        return PaneLayout::single(area);
    }
    pane_layout_with(app, area, 45, 55)
}

pub(super) fn list_preview_layout(app: &App, area: Rect) -> PaneLayout {
    if app.view == View::Blame {
        // Blame is read as source; its lines need most of the width.
        return pane_layout_with(app, area, 50, 62);
    }
    pane_layout(app, area, 50)
}

pub(crate) fn page_rows(app: &App, width: u16, height: u16) -> usize {
    let body = Screen::new(Rect::new(0, 0, width, height)).body;
    if matches!(app.overlay, crate::app::Overlay::DiffTree(_)) {
        return usize::from(body.height.saturating_sub(1).max(1));
    }
    if app.diff_fullscreen {
        return fullscreen_page_rows(app, body.height);
    }
    if app.view == View::Log && app.focus == Focus::List {
        return usize::from(log_layout(app, body).primary.height.max(1));
    }
    if matches!(
        app.view,
        View::Refs | View::Status | View::Blame | View::Stash
    ) {
        return usize::from(list_preview_layout(app, body).primary.height.max(1));
    }
    if app.view == View::Tree {
        return usize::from(body.height.max(1));
    }
    let preview = if matches!(
        app.view,
        View::Detail | View::Compare | View::StatusDiff | View::Blob
    ) {
        body
    } else {
        log_layout(app, body).secondary.unwrap_or(body)
    };
    let persistent_header = match app.view {
        View::Compare => COMPARE_HEADER_ROWS,
        View::StatusDiff => STATUS_DIFF_HEADER_ROWS,
        _ => metadata_height(app, preview.width, preview.height),
    };
    let content_height = preview.height.saturating_sub(persistent_header);
    let truncated = app.active_diff().is_some_and(|diff| diff.truncated);
    usize::from(diff_content_rows(content_height, truncated).max(1))
}

fn fullscreen_page_rows(app: &App, height: u16) -> usize {
    let header = if app.view == View::Compare {
        COMPARE_HEADER_ROWS
    } else {
        1
    };
    let truncated = app.active_diff().is_some_and(|diff| diff.truncated);
    usize::from(diff_content_rows(height.saturating_sub(header), truncated).max(1))
}

pub(crate) fn diff_split_available(app: &App, width: u16, height: u16) -> bool {
    if app.diff_fullscreen || matches!(app.view, View::Detail | View::Compare | View::StatusDiff) {
        return can_split_patch(width);
    }
    let body = Screen::new(Rect::new(0, 0, width, height)).body;
    // The same geometry the renderer draws with, or the reducer would step
    // through split rows while unified rows are on screen.
    let layout = match app.view {
        View::Log => log_layout(app, body),
        _ => list_preview_layout(app, body),
    };
    layout
        .secondary
        .is_some_and(|pane| can_split_patch(pane.width))
}

pub(super) fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let width = width.max(1).min(area.width);
    let height = height.max(1).min(area.height);
    Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    )
}
