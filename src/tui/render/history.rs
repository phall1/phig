//! Commit history, graph lanes, metadata, and preview rendering.

use std::collections::HashSet;

use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{
    app::{App, Focus, View},
    domain::Commit,
    sanitize::sanitize_str,
};

use super::{
    Canvas,
    decorate::{decoration_spans, spans_width},
    diff::render_diff,
    format::{
        display_width, highlight_matches, list_date, pad_left, pad_right, truncate_with, wrap_words,
    },
    graph::{GraphCache, GraphRow, lane_limit},
    layout::log_layout,
    list::Window,
    render_divider, render_notice,
    theme::RenderContext,
};

pub(super) fn render_log(
    frame: &mut Canvas<'_>,
    app: &App,
    area: Rect,
    context: &RenderContext,
    cache: &mut GraphCache,
) {
    let layout = log_layout(app, area);
    render_history(frame, app, layout.primary, context, cache);
    render_divider(frame, layout, context);
    if let Some(preview) = layout.secondary {
        render_preview(frame, app, preview, context);
    }
}

fn render_history(
    frame: &mut Canvas<'_>,
    app: &App,
    area: Rect,
    context: &RenderContext,
    cache: &mut GraphCache,
) {
    if app.commits.is_empty() {
        let ellipsis = context.glyphs().ellipsis;
        let message = if app.history_loading {
            format!("Loading history{ellipsis}")
        } else if app.history_error.is_some() {
            format!(
                "History unavailable {} retry or dismiss",
                context.glyphs().dash
            )
        } else {
            "No commits in this history".to_owned()
        };
        render_notice(frame, area, &message, context);
        return;
    }

    let window = Window::new(app.commits.len(), app.selected, area);
    let start = window.rows.start;
    let end = window.rows.end;
    cache.rows(
        &app.commits,
        app.commits.len(),
        lane_limit(area.width),
        context.glyphs().graph,
    );
    // Cache a loaded-history grid: navigation neither replans columns nor
    // rescans author names within a clock tick. Pages, resize and relative-age
    // ticks may change the budget.
    let columns = cache.columns(&app.commits, area.width, context);
    let rows = cache.computed_rows();
    let named_in_view: HashSet<usize> = app.commits[start..end]
        .iter()
        .zip(&rows[start..end])
        .filter(|(commit, _)| !commit.decorations.is_empty())
        .map(|(_, row)| row.color())
        .collect();
    let mut seen_colors = HashSet::new();
    let selected_branch = rows.get(app.selected).map(GraphRow::color);
    let items = window.rows.clone().map(|index| {
        let commit = &app.commits[index];
        let row = &rows[index];
        let first_visible = seen_colors.insert(row.color());
        history_line(
            commit,
            row,
            HistoryLineOpts {
                width: area.width,
                columns,
                marked: app.marked_oid.as_ref() == Some(&commit.id),
                selected: index == app.selected,
                selected_branch,
                search: &app.search_query,
                inherited_label: inherited_lane_label(
                    commit,
                    row.color(),
                    index == app.selected,
                    first_visible,
                    &named_in_view,
                    cache.lane_name(row.color(), end),
                ),
            },
            context,
        )
    });
    let active = app.focus == Focus::List;
    window.paint_rows(
        frame,
        area,
        context,
        "",
        log_highlight_style(context, active),
        items,
    );
}

fn inherited_lane_label<'a>(
    commit: &Commit,
    color: usize,
    selected: bool,
    first_visible: bool,
    named_in_view: &HashSet<usize>,
    lane_name: Option<&'a str>,
) -> Option<&'a str> {
    if !commit.decorations.is_empty() {
        return None;
    }
    if selected || (first_visible && !named_in_view.contains(&color)) {
        lane_name
    } else {
        None
    }
}

fn log_highlight_style(context: &RenderContext, active: bool) -> Style {
    if context.is_monochrome() {
        return Style::reset();
    }
    if context.config().theme.selection_bg != ratatui::style::Color::Reset {
        return context.selection_style(active);
    }
    if !active {
        return Style::default();
    }
    // Marker-led: keep graph and decoration colors, emphasize with bold.
    Style::default().add_modifier(Modifier::BOLD)
}

/// Hash cells: eight hex digits plus the gap before the next column.
const HASH_WIDTH: usize = 9;
/// On very narrow graphs give the two divider cells back to refs and subjects.
fn metadata_rule(width: u16, context: &RenderContext) -> String {
    if width < 50 {
        return String::new();
    }
    format!("{} ", context.glyphs().vertical)
}
/// Author names beyond this are truncated; the subject deserves the room.
const AUTHOR_MAX: usize = 16;
const AUTHOR_COMPACT: usize = 8;
/// Subject cells each optional column must leave behind to be shown.
const SUBJECT_WITH_AUTHOR: usize = 30;
const SUBJECT_WITH_DATE: usize = 16;
/// Narrowest room worth giving a named ref.
const MIN_REF_CELLS: usize = 7;

/// Column widths shared by every row on screen, so hash, date, author, and
/// subject start at the same cell on every row regardless of named refs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LogColumns {
    pub graph: usize,
    pub date: usize,
    pub author: usize,
}

impl LogColumns {
    pub(super) fn plan(
        commits: &[Commit],
        graph: usize,
        width: u16,
        context: &RenderContext,
    ) -> Self {
        let gutter = display_width(context.glyphs().selected);
        let rule_width = display_width(&metadata_rule(width, context));
        let available = usize::from(width).saturating_sub(gutter + graph + HASH_WIDTH + rule_width);
        let date = commits
            .iter()
            .map(|commit| display_width(&commit_date(commit, context)))
            .max()
            .unwrap_or(0);
        let names = || {
            commits
                .iter()
                .map(|commit| sanitize_str(&commit.author.name))
        };
        let author = names()
            .map(|name| display_width(&name))
            .max()
            .unwrap_or(0)
            .min(AUTHOR_MAX);
        let short = names()
            .map(|name| {
                display_width(&short_name(
                    &name,
                    AUTHOR_COMPACT,
                    context.glyphs().ellipsis,
                ))
            })
            .max()
            .unwrap_or(0);
        let fits = |used: usize, subject: usize| used + subject <= available;
        let (date, author) = if fits(date + 1 + author + 1, SUBJECT_WITH_AUTHOR) {
            (date, author)
        } else if fits(date + 1 + short + 1, SUBJECT_WITH_AUTHOR) {
            (date, short)
        } else if fits(date + 1, SUBJECT_WITH_DATE) {
            (date, 0)
        } else {
            (0, 0)
        };
        Self {
            graph,
            date,
            author,
        }
    }

    fn fixed_width(self, gutter: usize) -> usize {
        gutter
            + self.graph
            + HASH_WIDTH
            + if self.date > 0 { self.date + 1 } else { 0 }
            + if self.author > 0 { self.author + 1 } else { 0 }
    }
}

/// A name that fits `width`: the whole name, else the first name, else a
/// clipped first name. `Maya` reads better than `Maya Ch…`.
fn short_name(name: &str, width: usize, ellipsis: &str) -> String {
    if display_width(name) <= width {
        return name.to_owned();
    }
    let first = name.split_whitespace().next().unwrap_or(name);
    truncate_with(first, width, ellipsis)
}

fn commit_date(commit: &Commit, context: &RenderContext) -> String {
    if context.config().date_mode == super::DateMode::Relative {
        return context.relative_age(commit.author.timestamp);
    }
    list_date(
        commit.author.timestamp,
        &commit.author.timezone,
        context.config().date_mode,
    )
}

pub(super) struct HistoryLineOpts<'a> {
    pub width: u16,
    pub columns: LogColumns,
    pub marked: bool,
    pub selected: bool,
    pub selected_branch: Option<usize>,
    pub inherited_label: Option<&'a str>,
    /// Active search query, highlighted where it matches.
    pub search: &'a str,
}

fn history_marker(opts: &HistoryLineOpts<'_>, context: &RenderContext) -> Span<'static> {
    let glyphs = context.glyphs();
    let marker = match (opts.selected, opts.marked) {
        (true, true) => format!("{}{}", glyphs.selected.trim_end(), glyphs.marked.trim_end()),
        (true, false) => glyphs.selected.to_owned(),
        (false, true) => glyphs.marked.to_owned(),
        (false, false) => return Span::raw(" ".repeat(display_width(glyphs.selected))),
    };
    Span::styled(marker, context.strong(context.accent()))
}

/// One log row: `gutter graph hash date author │ [refs] subject`.
///
/// The selection marker lives in the row so it can stay accent-colored
/// without List highlight replacing graph and decoration colors. Named refs
/// sit inline before the subject, where they cannot shift the aligned
/// metadata columns.
pub(super) fn history_line(
    commit: &Commit,
    graph: &GraphRow,
    opts: HistoryLineOpts<'_>,
    context: &RenderContext,
) -> Line<'static> {
    let glyphs = context.glyphs();
    let gutter_width = display_width(glyphs.selected);
    let columns = LogColumns {
        graph: opts.columns.graph.max(graph.width()),
        ..opts.columns
    };
    let muted = context.style(context.muted());
    let mut spans = vec![history_marker(&opts, context)];
    spans.extend(match opts.selected_branch {
        Some(color) => graph.spans_with_highlight(context, Some(color)),
        None => graph.spans(context),
    });
    spans.push(Span::raw(
        " ".repeat(columns.graph.saturating_sub(graph.width())),
    ));
    let hash_style = if opts.marked {
        context.emphasize(context.strong(context.accent()), Modifier::UNDERLINED)
    } else if opts.selected {
        context.style(context.warning())
    } else {
        muted
    };
    // Search hits are marked in the fields log search reads: id, author,
    // and subject.
    let hit =
        |span: Span<'static>| highlight_matches(vec![span], opts.search, context.search_hit());
    spans.extend(hit(Span::styled(commit.id.short(8).to_owned(), hash_style)));
    spans.push(Span::raw(" "));
    if columns.date > 0 {
        spans.push(Span::styled(
            format!("{} ", pad_left(&commit_date(commit, context), columns.date)),
            muted,
        ));
    }
    if columns.author > 0 {
        let name = short_name(
            &sanitize_str(&commit.author.name),
            columns.author,
            glyphs.ellipsis,
        );
        spans.extend(hit(Span::raw(format!(
            "{} ",
            pad_right(&name, columns.author)
        ))));
    }
    let rule = metadata_rule(opts.width, context);
    let remaining = usize::from(opts.width)
        .saturating_sub(columns.fixed_width(gutter_width) + display_width(&rule));
    spans.push(Span::styled(rule, muted));
    let subject = sanitize_str(&commit.subject);
    let refs = history_refs(commit, graph, &opts, remaining, &subject, context);
    let subject_width = remaining.saturating_sub(spans_width(&refs));
    spans.extend(refs);
    spans.extend(hit(Span::raw(truncate_with(
        &subject,
        subject_width,
        glyphs.ellipsis,
    ))));
    Line::from(spans)
}

fn history_refs(
    commit: &Commit,
    graph: &GraphRow,
    opts: &HistoryLineOpts<'_>,
    remaining: usize,
    subject: &str,
    context: &RenderContext,
) -> Vec<Span<'static>> {
    // Reserve at least half the line for longer subjects. Brackets mark
    // actual tips; parentheses denote lane context even without color.
    let minimum_subject = display_width(subject).min((remaining / 2).max(16));
    let budget = remaining.saturating_sub(minimum_subject + 3);
    if budget < MIN_REF_CELLS {
        return Vec::new();
    }
    let decorations = decoration_spans(
        &commit.decorations,
        opts.inherited_label,
        budget,
        Some(graph.color()),
        context,
    );
    if decorations.is_empty() {
        return decorations;
    }
    let (open, close) = if opts.inherited_label.is_some() {
        ("(", ") ")
    } else {
        ("[", "] ")
    };
    let muted = context.style(context.muted());
    let mut spans = vec![Span::styled(open, muted)];
    spans.extend(decorations);
    spans.push(Span::styled(close, muted));
    spans
}

pub(super) fn render_preview(
    frame: &mut Canvas<'_>,
    app: &App,
    area: Rect,
    context: &RenderContext,
) {
    let Some(plan) = MetadataPlan::new(app, area.width, area.height) else {
        let message = if app.preview_loading {
            format!("Loading diff{}", context.glyphs().ellipsis)
        } else if app.preview_error.is_some() {
            format!(
                "Commit detail unavailable {} retry or dismiss",
                context.glyphs().dash
            )
        } else {
            "Select a commit to preview its diff".to_owned()
        };
        render_notice(frame, area, &message, context);
        return;
    };
    let height = plan.visible_height(area.height);
    let header = Rect { height, ..area };
    let patch = Rect::new(area.x, header.bottom(), area.width, area.height - height);
    let metadata = detail_metadata(app, area, context, &plan);
    frame.render_widget(Paragraph::new(metadata), header);
    render_diff(frame, app, patch, context);
}

/// Commit metadata above a patch, pre-wrapped so height and paint agree.
struct MetadataPlan<'a> {
    commit: &'a Commit,
    subject: Vec<String>,
    body: Vec<String>,
    hidden_body: usize,
}

/// Fixed rows around the wrapped subject: ids, byline, and stats.
const METADATA_FIXED_ROWS: usize = 3;
/// Patch rows the header must always leave visible.
const METADATA_MIN_PATCH_ROWS: usize = 3;

impl<'a> MetadataPlan<'a> {
    fn new(app: &'a App, width: u16, available: u16) -> Option<Self> {
        if !matches!(
            app.view,
            View::Detail | View::Log | View::Refs | View::Blame | View::Stash
        ) {
            return None;
        }
        let commit = preview_commit(app)?;
        let width = usize::from(width.max(1));
        let available = usize::from(available);
        let detail_view = app.view == View::Detail;
        let mut subject = wrap_words(&sanitize_str(&commit.subject), width);
        subject.truncate(if detail_view { 3 } else { 2 });
        let fixed = METADATA_FIXED_ROWS + subject.len() + 1;
        let wanted = if detail_view {
            (available * 2 / 5).max(4)
        } else {
            3
        };
        // One blank row separates body from the stats line.
        let budget = wanted.min(
            available
                .saturating_sub(fixed + METADATA_MIN_PATCH_ROWS)
                .saturating_sub(1),
        );
        let mut body = body_rows(&commit.body, width);
        let hidden_body = body.len().saturating_sub(budget);
        body.truncate(budget);
        Some(Self {
            commit,
            subject,
            body,
            hidden_body,
        })
    }

    fn visible_height(&self, available: u16) -> u16 {
        let body = if self.body.is_empty() {
            0
        } else {
            self.body.len() + 1
        };
        let total = METADATA_FIXED_ROWS + self.subject.len() + body + 1;
        total.min(usize::from(available).saturating_sub(METADATA_MIN_PATCH_ROWS)) as u16
    }
}

// The history page already contains the new heading. Keep it stable while
// Git reads the patch, without showing a previous commit's diff or stats.
fn preview_commit(app: &App) -> Option<&Commit> {
    if let Some(detail) = &app.preview {
        return Some(&detail.commit);
    }
    if !app.preview_loading {
        return None;
    }
    app.selected_commit().filter(|_| app.browsing_history())
}

/// Wrap a commit body for a pane. Hard-wrapped paragraphs are reflowed only
/// when the pane is narrower than their lines; lists, indented blocks, and
/// trailers keep their own lines.
fn body_rows(body: &str, width: usize) -> Vec<String> {
    let lines: Vec<String> = body
        .lines()
        .map(|line| sanitize_str(line.trim_end()))
        .collect();
    let reflow = lines.iter().any(|line| display_width(line) > width);
    let mut paragraphs: Vec<String> = Vec::new();
    let mut joinable = false;
    for line in lines {
        if line.trim().is_empty() {
            if paragraphs.last().is_some_and(|last| !last.is_empty()) {
                paragraphs.push(String::new());
            }
            joinable = false;
            continue;
        }
        let structural = line.starts_with([' ', '\t', '-', '*', '•', '>'])
            || line.split_once(": ").is_some_and(|(key, _)| {
                !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            })
            || line
                .split_once(". ")
                .is_some_and(|(number, _)| number.chars().all(|c| c.is_ascii_digit()));
        let trailer = line.contains(": ");
        match paragraphs.last_mut() {
            Some(last) if reflow && joinable && !structural => {
                last.push(' ');
                last.push_str(line.trim_start());
            }
            _ => paragraphs.push(line),
        }
        joinable = !structural || !trailer;
    }
    while paragraphs.last().is_some_and(String::is_empty) {
        paragraphs.pop();
    }
    paragraphs
        .iter()
        .flat_map(|paragraph| wrap_words(paragraph, width))
        .collect()
}

pub(super) fn metadata_height(app: &App, width: u16, available: u16) -> u16 {
    MetadataPlan::new(app, width, available).map_or(0, |plan| plan.visible_height(available))
}

fn detail_metadata(
    app: &App,
    area: Rect,
    context: &RenderContext,
    plan: &MetadataPlan<'_>,
) -> Vec<Line<'static>> {
    let glyphs = context.glyphs();
    let separator = format!(" {} ", glyphs.separator);
    let muted = context.style(context.muted());
    let width = usize::from(area.width);
    let commit = plan.commit;

    let mut ids = vec![Span::styled(
        commit.id.short(12).to_owned(),
        context.strong(context.warning()),
    )];
    let decorations = decoration_spans(
        &commit.decorations,
        None,
        width.saturating_sub(14),
        None,
        context,
    );
    if !decorations.is_empty() {
        ids.push(Span::raw("  "));
        ids.extend(decorations);
    }

    let subject_style = if context.is_monochrome() {
        Style::reset()
    } else {
        Style::default().bold()
    };
    let byline = format!(
        "{}{separator}{} ago{separator}{} {}{separator}{}",
        sanitize_str(&commit.author.name),
        context.relative_age(commit.author.timestamp),
        list_date(
            commit.author.timestamp,
            &commit.author.timezone,
            crate::tui::render::DateMode::Local
        ),
        sanitize_str(&commit.author.timezone),
        sanitize_str(&commit.author.email),
    );

    let mut lines = vec![Line::from(ids)];
    lines.extend(
        plan.subject
            .iter()
            .map(|row| Line::styled(row.clone(), subject_style)),
    );
    lines.push(Line::styled(
        truncate_with(&byline, width, glyphs.ellipsis),
        muted,
    ));
    lines.push(match &app.preview {
        Some(detail) => stats_line(app, detail, (&separator, width), context),
        None => Line::styled(format!("Loading diff{}", glyphs.ellipsis), muted),
    });
    if !plan.body.is_empty() {
        lines.push(Line::raw(""));
        let last = plan.body.len() - 1;
        for (index, row) in plan.body.iter().enumerate() {
            if index == last && plan.hidden_body > 0 {
                lines.push(Line::styled(
                    format!("{} {} more lines", glyphs.ellipsis, plan.hidden_body + 1),
                    muted,
                ));
            } else {
                lines.push(Line::raw(row.clone()));
            }
        }
    }
    lines
}

fn stats_line(
    app: &App,
    detail: &crate::domain::CommitDetail,
    (separator, width): (&str, usize),
    context: &RenderContext,
) -> Line<'static> {
    let muted = context.style(context.muted());
    let crate::app::patch::FileStats { added, removed } = app.patch_index().totals;
    let files = detail.diff.files.len();
    let mut totals = vec![
        Span::styled(
            format!(
                "{separator}{files} file{}{separator}",
                if files == 1 { "" } else { "s" }
            ),
            muted,
        ),
        Span::styled(format!("+{added}"), context.style(context.added())),
        Span::raw(" "),
        Span::styled(format!("-{removed}"), context.style(context.removed())),
    ];
    // Totals always fit; the parent description gives way from its least
    // useful part when the pane is narrow.
    let room = width.saturating_sub(spans_width(&totals));
    let mut spans = parent_spans(app, &detail.commit.parents, room, context);
    spans.append(&mut totals);
    Line::from(spans)
}

fn parent_spans(
    app: &App,
    parents: &[crate::domain::Oid],
    room: usize,
    context: &RenderContext,
) -> Vec<Span<'static>> {
    let muted = context.style(context.muted());
    let oid = context.style(context.warning());
    match parents.len() {
        0 => return vec![Span::styled("root commit".to_owned(), muted)],
        1 => {
            return vec![
                Span::styled("parent ".to_owned(), muted),
                Span::styled(parents[0].short(8).to_owned(), oid),
            ];
        }
        _ => {}
    }
    let count = parents.len();
    let mut spans = vec![Span::styled("merge ".to_owned(), muted)];
    for (index, parent) in parents.iter().enumerate() {
        let style = if index == app.parent_index {
            context.emphasize(context.strong(context.warning()), Modifier::UNDERLINED)
        } else {
            oid
        };
        if index > 0 {
            spans.push(Span::raw(" "));
        }
        spans.push(Span::styled(parent.short(8).to_owned(), style));
    }
    let hint = Span::styled(
        format!(
            "  parent {}/{count} ({})",
            app.parent_index.saturating_add(1),
            context.key(&crate::app::Action::NextParent)
        ),
        muted,
    );
    if spans_width(&spans) + spans_width(std::slice::from_ref(&hint)) <= room {
        spans.push(hint);
        return spans;
    }
    if spans_width(&spans) <= room {
        return spans;
    }
    vec![Span::styled(
        format!(
            "merge, parent {}/{count}",
            app.parent_index.saturating_add(1)
        ),
        muted,
    )]
}
