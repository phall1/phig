//! Shared patch rendering for detail and inspection views.

mod source;
mod split;

use std::ops::Range;

use super::Canvas;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{
    app::patch::PatchIndex,
    app::{App, Focus, TreeStatus, View},
    domain::{Diff, DiffLine, DiffLineKind},
};

use super::{
    format::display_width,
    history::render_preview,
    layout::{can_split_patch, diff_content_rows},
    theme::RenderContext,
};

pub(super) fn render_detail(
    frame: &mut Canvas<'_>,
    app: &App,
    area: Rect,
    context: &RenderContext,
) {
    render_preview(frame, app, area, context);
}

pub(super) fn render_diff(frame: &mut Canvas<'_>, app: &App, area: Rect, context: &RenderContext) {
    render_diff_value(
        frame,
        app,
        area,
        app.focus == Focus::Preview || app.view == View::Detail,
        context,
    );
}

pub(super) fn render_diff_value(
    frame: &mut Canvas<'_>,
    app: &App,
    area: Rect,
    active: bool,
    context: &RenderContext,
) {
    let Some(diff) = app.active_diff() else {
        return;
    };
    if area.is_empty() {
        return;
    }
    let content = Rect::new(
        area.x,
        area.y,
        area.width,
        diff_content_rows(area.height, diff.truncated),
    );
    let index = app.patch_index();
    let painter = Patch {
        diff,
        index: &index,
        search: &app.search_query,
        context,
    };
    painter.viewport(frame, app, content, active);
    if diff.truncated && area.height > 1 {
        let warning_area = Rect::new(area.x, area.bottom().saturating_sub(1), area.width, 1);
        frame.render_widget(
            Paragraph::new("diff truncated at configured limit")
                .style(context.style(context.warning())),
            warning_area,
        );
    }
}

struct Patch<'a> {
    diff: &'a Diff,
    index: &'a PatchIndex,
    search: &'a str,
    context: &'a RenderContext,
}

impl Patch<'_> {
    fn viewport(&self, frame: &mut Canvas<'_>, app: &App, area: Rect, active: bool) {
        let split = app.diff_split && can_split_patch(area.width);
        let map = self.index.rows(split, app.diff_changes_only);
        let start = map.first_row(app.diff_scroll, usize::from(area.height));
        let target = active.then(|| map.position(app.diff_scroll));
        for (row, &raw) in area.rows().zip(&map.rows[start..]) {
            let selected = target == Some(start + usize::from(row.y - area.y));
            if let Some(anchor) = anchor_line(self.diff, self.index, raw, row.width, self.context) {
                frame.render_widget(anchor, row);
            } else if split {
                self.split(frame, raw, row, selected);
            } else {
                self.unified(frame, raw, row, selected);
            }
        }
    }

    fn unified(&self, frame: &mut Canvas<'_>, raw: usize, row: Rect, selected: bool) {
        let line = &self.diff.lines[raw];
        let source = &self.index.lines[raw];
        let changes = self.index.word_changes(self.diff, raw);
        let words = changes.as_ref().map_or(&[][..], |changes| match line.kind {
            DiffLineKind::Removed => changes.old.as_slice(),
            _ => changes.new.as_slice(),
        });
        self.source(frame, row, line, words, [source.old, source.new], selected);
    }
}

/// Rows that are not source lines: file banners, hunk headers, and Git's
/// notes such as mode changes or a missing final newline.
fn anchor_line<'a>(
    diff: &'a Diff,
    index: &PatchIndex,
    raw: usize,
    width: u16,
    context: &RenderContext,
) -> Option<Line<'a>> {
    let line = &diff.lines[raw];
    match line.kind {
        DiffLineKind::FileHeader => Some(file_banner(diff, index, raw, width, context)),
        DiffLineKind::HunkHeader => Some(hunk_header(line, index, context)),
        DiffLineKind::Metadata => Some(Line::from(vec![
            Span::raw(gutter_blank(index)),
            Span::styled(
                format!("{} ", context.glyphs().vertical),
                context.style(context.muted()),
            ),
            Span::styled(line.text.as_str(), context.style(context.muted())),
        ])),
        _ => None,
    }
}

fn gutter_blank(index: &PatchIndex) -> String {
    " ".repeat(index.number_width * 2 + 2)
}

/// `M path/to/file ──────────── +3 -1`: change kind, path (with the source
/// of a rename), a quiet rule, and the file's line counts.
fn file_banner(
    diff: &Diff,
    index: &PatchIndex,
    raw: usize,
    width: u16,
    context: &RenderContext,
) -> Line<'static> {
    let line = &diff.lines[raw];
    // Files are in patch order, so their header lines are sorted.
    let Ok(ordinal) = diff
        .files
        .binary_search_by_key(&raw, |file| file.header_line)
    else {
        return Line::styled(line.text.clone(), context.style(context.muted()));
    };
    let file = &diff.files[ordinal];
    let stats = index.file_stats.get(ordinal).copied().unwrap_or_default();
    let status = TreeStatus::of(file);
    let glyphs = context.glyphs();
    let mut path_spans = Vec::new();
    match (&file.old_path, &file.new_path) {
        (Some(old), Some(new)) if old != new => {
            path_spans.push(Span::styled(
                format!("{} {} ", old.display, glyphs.arrow),
                context.style(context.muted()),
            ));
            path_spans.push(Span::styled(
                new.display.clone(),
                context.strong(Color::Reset),
            ));
        }
        (old, new) => {
            let path = new
                .as_ref()
                .or(old.as_ref())
                .map_or("", |path| path.display.as_str());
            path_spans.push(Span::styled(path.to_owned(), context.strong(Color::Reset)));
        }
    }
    let counts = format!(" +{} -{}", stats.added, stats.removed);
    let letter = status.map_or(' ', TreeStatus::letter);
    let width = usize::from(width);
    let fixed = 2 + display_width(&counts) + 1;
    let path_width = super::decorate::spans_width(&path_spans);
    let path_budget = width.saturating_sub(fixed + 2);
    if path_width > path_budget {
        // Keep the tail of a long path: the file name matters most.
        let full: String = path_spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        path_spans = vec![Span::styled(
            truncate_start(&full, path_budget, glyphs.ellipsis),
            context.strong(Color::Reset),
        )];
    }
    let rule = width.saturating_sub(fixed + super::decorate::spans_width(&path_spans) + 1);
    let mut spans = vec![Span::styled(
        format!("{letter} "),
        status.map_or_else(Style::reset, |status| {
            context.emphasize(status_style(status, context), Modifier::BOLD)
        }),
    )];
    spans.extend(path_spans);
    spans.push(Span::styled(
        format!(" {}", glyphs.horizontal.repeat(rule)),
        context.style(context.muted()),
    ));
    spans.push(Span::styled(
        format!(" +{}", stats.added),
        context.style(context.added()),
    ));
    spans.push(Span::styled(
        format!(" -{}", stats.removed),
        context.style(context.removed()),
    ));
    Line::from(spans)
}

pub(super) fn status_style(status: TreeStatus, context: &RenderContext) -> Style {
    let color = match status {
        TreeStatus::Added => context.added(),
        TreeStatus::Deleted => context.removed(),
        TreeStatus::Renamed => context.accent(),
        TreeStatus::Modified => context.warning(),
    };
    context.style(color)
}

/// `@@ -21,6 +21,7 @@ fn name` with the range quiet and the enclosing
/// function name, when Git found one, kept readable.
pub(super) fn hunk_parts(line: &DiffLine) -> (&str, &str) {
    let text = line.text.as_str();
    text.strip_prefix("@@")
        .and_then(|rest| rest.find("@@").map(|end| end + 4))
        .and_then(|end| text.get(..end).zip(text.get(end..)))
        .unwrap_or((text, ""))
}

fn hunk_header<'a>(line: &'a DiffLine, index: &PatchIndex, context: &RenderContext) -> Line<'a> {
    let (range, scope) = hunk_parts(line);
    Line::from(vec![
        Span::styled(
            format!(
                "{} ",
                context
                    .glyphs()
                    .horizontal
                    .repeat(index.number_width * 2 + 3)
            ),
            context.style(context.accent()),
        ),
        Span::styled(range, context.style(context.muted())),
        Span::styled(scope, context.strong(context.accent())),
    ])
}

pub(super) fn truncate_start(value: &str, width: usize, ellipsis: &str) -> String {
    if display_width(value) <= width {
        return value.to_owned();
    }
    let Some(mut remaining) = width.checked_sub(display_width(ellipsis)) else {
        return String::new();
    };
    let span = Span::raw(value);
    let graphemes: Vec<_> = span.styled_graphemes(Style::default()).collect();
    let mut suffix = graphemes.len();
    for grapheme in graphemes.iter().rev() {
        let Some(room) = remaining.checked_sub(display_width(grapheme.symbol)) else {
            break;
        };
        remaining = room;
        suffix -= 1;
    }
    let mut clipped = ellipsis.to_owned();
    clipped.extend(graphemes[suffix..].iter().map(|item| item.symbol));
    clipped
}

fn gutter_style(kind: DiffLineKind, context: &RenderContext) -> Style {
    match kind {
        DiffLineKind::Added => context.emphasize(context.style(context.added()), Modifier::DIM),
        DiffLineKind::Removed => context.emphasize(context.style(context.removed()), Modifier::DIM),
        _ => context.style(context.muted()),
    }
}

fn line_style(line: &DiffLine, context: &RenderContext) -> Style {
    match line.kind {
        DiffLineKind::Added => context.style(context.added()),
        DiffLineKind::Removed => context.style(context.removed()),
        DiffLineKind::HunkHeader => context.strong(context.accent()),
        DiffLineKind::FileHeader => context.strong(context.warning()),
        DiffLineKind::Context => Style::reset(),
        DiffLineKind::Metadata => context.style(context.muted()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_replacement_clips_each_side_without_crossing_the_divider() {
        use ratatui::buffer::Buffer;
        let mut diff = crate::app::patch::fixture();
        diff.lines[5].text = format!("-old {}", "界".repeat(60));
        diff.lines[6].text = format!("+new {}", "x".repeat(120));
        let context = RenderContext::new(Default::default());
        let patch = Patch {
            diff: &diff,
            index: &PatchIndex::new(&diff),
            search: "",
            context: &context,
        };
        let area = Rect::new(4, 3, 100, 1);
        let mut buf = Buffer::empty(area);
        let cursor = Default::default();
        let mut frame = Canvas::new(&mut buf, &cursor);
        patch.split(&mut frame, 5, area, true);
        let text = buf
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        let glyphs = context.glyphs();
        assert_eq!(text.matches(glyphs.selected).count(), 2);
        assert!(text.contains("-old "));
        assert!(text.contains("+new "));
        assert!(text.contains(&format!("{}{}", glyphs.ellipsis, glyphs.vertical)));
        assert!(text.ends_with(glyphs.ellipsis));
    }

    #[test]
    fn file_label_suffix_keeps_graphemes_intact_and_fits() {
        assert_eq!(truncate_start("src/long/👩‍💻.rs", 6, "…"), "…👩‍💻.rs");
        assert_eq!(truncate_start("src/cafe\u{301}", 2, "…"), "…e\u{301}");
        assert_eq!(truncate_start("src/path", 2, "..."), "");
    }
}
