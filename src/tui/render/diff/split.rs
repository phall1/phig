//! Left/right source columns; structural rows span the full patch.

use super::{Canvas, DiffLineKind, Patch, Rect, Span};

impl Patch<'_> {
    pub(super) fn split(&self, frame: &mut Canvas<'_>, raw: usize, row: Rect, selected: bool) {
        let source = &self.index.lines[raw];
        if source.old.is_none() && source.new.is_none() {
            // An incomplete hunk may have source text without coordinates.
            return self.unified(frame, raw, row, selected);
        }
        let left = Rect::new(row.x, row.y, (row.width - 1) / 2, 1);
        let right = Rect::new(left.right() + 1, row.y, row.width - left.width - 1, 1);
        frame.render_widget(
            Span::styled(
                self.context.glyphs().vertical,
                self.context.style(self.context.muted()),
            ),
            Rect::new(left.right(), row.y, 1, 1),
        );
        let line = &self.diff.lines[raw];
        let changes = self.index.word_changes(self.diff, raw);
        if let Some(n) = source.old {
            let words = changes
                .as_ref()
                .map_or(&[][..], |words| words.old.as_slice());
            self.source(frame, left, line, words, [Some(n)], selected);
        }
        let new = if line.kind == DiffLineKind::Removed {
            source.pair
        } else {
            Some(raw)
        };
        if let Some((new, n)) = new.and_then(|i| self.index.lines[i].new.map(|n| (i, n))) {
            let words = changes
                .as_ref()
                .map_or(&[][..], |words| words.new.as_slice());
            self.source(
                frame,
                right,
                &self.diff.lines[new],
                words,
                [Some(n)],
                selected,
            );
        }
    }
}
