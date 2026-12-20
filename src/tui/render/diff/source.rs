//! Paint one source column directly, without wrapping or measuring the hidden tail.

use ratatui::{buffer::Buffer, widgets::Widget};

use super::super::format::find_ignore_case;
use super::{
    Canvas, DiffLine, DiffLineKind, Modifier, Patch, Range, Rect, RenderContext, Span, Style,
    display_width, gutter_style, line_style,
};

struct Source<'a, const N: usize> {
    line: &'a DiffLine,
    words: &'a [Range<usize>],
    numbers: [Option<usize>; N],
    digits: usize,
    selected: bool,
    search: &'a str,
    context: &'a RenderContext,
}

impl Patch<'_> {
    pub(super) fn source<const N: usize>(
        &self,
        frame: &mut Canvas<'_>,
        row: Rect,
        line: &DiffLine,
        words: &[Range<usize>],
        numbers: [Option<usize>; N],
        selected: bool,
    ) {
        frame.render_widget(
            Source {
                line,
                words,
                numbers,
                digits: self.index.number_width,
                selected,
                search: self.search,
                context: self.context,
            },
            row,
        );
    }
}

impl<const N: usize> Widget for Source<'_, N> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let width = usize::from(area.width);
        let gutter = N * (self.digits + 1) + 2;
        // On tiny previews, prefer the actual change to a row of numbers.
        let offset = if width >= gutter + 4 {
            self.gutter(area, buf);
            gutter
        } else {
            0
        };
        let x = area.x + offset as u16;
        let width = width - offset;
        let text = self.line.text.as_str();
        let marker = self.context.glyphs().ellipsis;
        let (visible, clipped) = visible_prefix(text, width, display_width(marker));
        let style = line_style(self.line, self.context);
        if visible.as_bytes().iter().all(|b| matches!(b, b' '..=b'~')) {
            let hits = self.hits(visible);
            let mut hits = hits.as_slice();
            let mut words = self.words;
            for (offset, byte) in visible.bytes().enumerate() {
                let style = marked_style(style, &mut words, &mut hits, offset, self.context);
                buf[(x + offset as u16, area.y)]
                    .set_char(char::from(byte))
                    .set_style(style);
            }
        } else if self.words.is_empty() && self.search.is_empty() {
            buf.set_stringn(x, area.y, visible, width, style);
        } else {
            self.highlight(buf, x, area.y, visible, style);
        }
        if matches!(visible.as_bytes().first(), Some(b'+' | b'-')) {
            buf[(x, area.y)].set_style(
                self.context
                    .emphasize(Style::default(), Modifier::BOLD | Modifier::REVERSED),
            );
        }
        if clipped {
            let count = display_width(marker).min(width);
            buf.set_stringn(
                area.right() - count as u16,
                area.y,
                marker,
                count,
                self.context.style(self.context.muted()),
            );
        }
    }
}

#[cfg(test)]
mod tests;

impl<const N: usize> Source<'_, N> {
    fn gutter(&self, area: Rect, buf: &mut Buffer) {
        let context = self.context;
        let style = gutter_style(self.line.kind, context);
        let mut x = area.x;
        for number in self.numbers {
            x += self.digits as u16;
            if let Some(mut n) = number {
                let mut pos = x;
                for _ in 0..self.digits {
                    pos -= 1;
                    buf[(pos, area.y)]
                        .set_char(char::from(b'0' + (n % 10) as u8))
                        .set_style(style);
                    n /= 10;
                    if n == 0 {
                        break;
                    }
                }
            }
            x += 1;
        }
        let (symbol, rail) = if self.selected {
            (
                context.glyphs().selected.trim_end(),
                context.strong(context.accent()),
            )
        } else if self.line.kind == DiffLineKind::Context {
            (context.glyphs().vertical, style)
        } else {
            (
                context.glyphs().vertical,
                context.emphasize(line_style(self.line, context), Modifier::BOLD),
            )
        };
        buf[(x, area.y)].set_symbol(symbol).set_style(rail);
    }

    fn hits(&self, visible: &str) -> Vec<Range<usize>> {
        if self.search.is_empty() {
            return Vec::new();
        }
        // A match crossing the edge consumes at most one source character
        // per lowercased query character (including Unicode expansions).
        let text = &self.line.text;
        let count = self.search.chars().flat_map(char::to_lowercase).count();
        let tail = &text[visible.len()..];
        let extra = tail
            .char_indices()
            .nth(count)
            .map_or(tail.len(), |(i, _)| i);
        find_ignore_case(&text[..visible.len() + extra], self.search)
    }

    fn highlight(&self, buf: &mut Buffer, mut x: u16, y: u16, visible: &str, base: Style) {
        let hits = self.hits(visible);
        let mut hits = hits.as_slice();
        let mut words = self.words;
        let span = Span::raw(visible);
        for g in span.styled_graphemes(base) {
            let offset = g.symbol.as_ptr() as usize - visible.as_ptr() as usize;
            let style = marked_style(base, &mut words, &mut hits, offset, self.context);
            x = buf
                .set_stringn(x, y, g.symbol, display_width(g.symbol), style)
                .0;
        }
    }
}

fn marked_style(
    mut style: Style,
    words: &mut &[Range<usize>],
    hits: &mut &[Range<usize>],
    offset: usize,
    context: &RenderContext,
) -> Style {
    if contains(words, offset) {
        style = style.add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    }
    if contains(hits, offset) {
        style = style.patch(context.search_hit());
    }
    style
}

fn contains(ranges: &mut &[Range<usize>], offset: usize) -> bool {
    while ranges.first().is_some_and(|range| range.end <= offset) {
        *ranges = &ranges[1..];
    }
    ranges.first().is_some_and(|range| range.contains(&offset))
}

fn visible_prefix(text: &str, width: usize, marker: usize) -> (&str, bool) {
    if text.len() <= width {
        return (text, false);
    }
    let budget = width.saturating_sub(marker);
    if text.as_bytes()[..=width].is_ascii() {
        return (&text[..budget], true);
    }
    let mut cells = 0;
    let mut end = 0;
    let span = Span::raw(text);
    for g in span.styled_graphemes(Style::default()) {
        cells += display_width(g.symbol);
        if cells > width {
            return (&text[..end], true);
        }
        if cells <= budget {
            end = g.symbol.as_ptr() as usize - text.as_ptr() as usize + g.symbol.len();
        }
    }
    (text, false)
}
