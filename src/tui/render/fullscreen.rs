//! An expanded patch with a sticky file/hunk location and the original view intact.

use super::Canvas;
use ratatui::{
    layout::Rect,
    text::{Line, Span},
};

use crate::{
    app::{App, View},
    domain::Diff,
};

use super::{
    diff::{hunk_parts, render_diff_value, truncate_start},
    format::{display_width, truncate_with},
    inspect::render_compare,
    layout::can_split_patch,
    theme::RenderContext,
};

pub(super) fn render(frame: &mut Canvas<'_>, app: &App, area: Rect, context: &RenderContext) {
    // Comparison endpoints and merge-base semantics remain visible when expanded.
    if app.view == View::Compare {
        render_compare(frame, app, area, context);
        return;
    }
    let Some(diff) = app.active_diff() else {
        let message = if app.preview_loading || app.inspect.loading {
            format!("Loading diff{}", context.glyphs().ellipsis)
        } else {
            "No diff available".into()
        };
        super::render_notice(frame, area, &message, context);
        return;
    };
    let mut rows = area.rows();
    let Some(header) = rows.next() else {
        return;
    };
    let prefix = prefix(app, area.width);
    let location_width = usize::from(area.width).saturating_sub(display_width(&prefix));
    let mut line = Line::styled(prefix, context.style(context.muted()));
    line.spans
        .extend(location(diff, app.diff_scroll, location_width, context));
    frame.render_widget(line, header);
    render_diff_value(
        frame,
        app,
        Rect::new(area.x, header.bottom(), area.width, area.height - 1),
        true,
        context,
    );
}

fn prefix(app: &App, width: u16) -> String {
    let id = match app.view {
        View::Status | View::StatusDiff => {
            if app.inspect.status_diff_staged {
                "staged  ".into()
            } else {
                "unstaged  ".into()
            }
        }
        _ => app.preview.as_ref().map_or_else(String::new, |detail| {
            format!("{}  ", detail.commit.id.short(10))
        }),
    };
    let style = if !can_split_patch(width) {
        ""
    } else if app.diff_split {
        "split  "
    } else {
        "unified  "
    };
    format!("DIFF {id}{style}")
}

fn location(
    diff: &Diff,
    scroll: usize,
    width: usize,
    context: &RenderContext,
) -> Vec<Span<'static>> {
    let Some((index, file)) = diff
        .file_at(scroll)
        .or_else(|| diff.files.first().map(|file| (0, file)))
    else {
        return vec![Span::raw("Patch")];
    };
    let path = file.path().map_or("patch", |path| path.display.as_str());
    let separator = context.glyphs().separator;
    let mut ordinal = format!("  {separator}  file {}/{}", index + 1, diff.files.len());
    // Above the first hunk there is no current hunk to count.
    let mut scope = "";
    if let Some((hunk, info)) = file.hunk_at(scroll) {
        scope = diff
            .lines
            .get(info.header_line)
            .map_or("", |line| hunk_parts(line).1.trim());
        ordinal.push_str(&format!(
            "  {separator}  hunk {}/{}",
            hunk + 1,
            file.hunks.len()
        ));
    }
    let path_width = width.saturating_sub(display_width(&ordinal));
    let path = truncate_start(path, path_width, context.glyphs().ellipsis);
    let spare = path_width.saturating_sub(display_width(&path));
    let mut spans = vec![Span::styled(path, context.strong(context.accent()))];
    if !scope.is_empty() && spare >= 14 {
        spans.push(Span::raw(format!("  {separator}  ")));
        spans.push(Span::styled(
            truncate_with(scope, spare - 5, context.glyphs().ellipsis),
            context.strong(ratatui::style::Color::Reset),
        ));
    }
    spans.push(Span::styled(ordinal, context.style(context.muted())));
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sticky_header_keeps_scope_when_space_allows_and_filename_when_tight() {
        let mut diff = crate::app::patch::fixture();
        let context = RenderContext::new(Default::default());
        let header =
            |diff: &Diff, width| Line::from(location(diff, 5, width, &context)).to_string();
        let wide = header(&diff, 80);
        assert!(wide.contains("src/main.rs"));
        assert!(wide.contains("fn main()"));
        assert!(wide.contains("hunk 1/1"));
        diff.files[0].new_path.as_mut().unwrap().display = format!("{}main.rs", "long/".repeat(12));
        let narrow = header(&diff, 40);
        assert!(narrow.contains("main.rs"));
        assert!(narrow.contains("file 1/3"));
        assert!(!narrow.contains("fn main()"));
        assert!(display_width(&narrow) <= 40);
    }
}
