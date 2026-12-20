use super::*;
use crate::tui::render::theme::{GlyphMode, RenderConfig};

#[test]
fn clipping_keeps_clusters_and_uses_the_full_width_for_exact_fits() {
    assert_eq!(visible_prefix("a👩‍💻b", 4, 1), ("a👩‍💻b", false));
    assert_eq!(visible_prefix("a👩‍💻bc", 4, 1), ("a👩‍💻", true));
    assert_eq!(visible_prefix("x界界", 3, 1), ("x", true));
    assert_eq!(visible_prefix("e\u{301}xyz", 2, 1), ("e\u{301}", true));
    assert_eq!(visible_prefix("abcdefg", 6, 3), ("abc", true));
}

#[test]
fn source_paint_combines_word_and_search_marks_across_clipped_edge() {
    let context = RenderContext::new(RenderConfig {
        glyph_mode: GlyphMode::Unicode,
        ..Default::default()
    });
    for prefix in ["café", "cafe"] {
        let line = DiffLine {
            kind: DiffLineKind::Removed,
            text: format!("-{prefix} = 100; // old value"),
        };
        let start = line.text.find("100").unwrap();
        let area = Rect::new(1, 0, 16, 1);
        let mut buf = Buffer::empty(Rect::new(0, 0, 18, 1));
        Source {
            line: &line,
            words: &[start..start + 3, start + 8..start + 11],
            numbers: [Some(42)],
            digits: 2,
            selected: true,
            search: "= 100;",
            context: &context,
        }
        .render(area, &mut buf);
        let text = buf
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        assert_eq!(text, format!(" 42 › -{prefix} = 10… "));
        assert!(buf[(12, 0)].modifier.contains(Modifier::REVERSED));
        assert!(
            buf[(15, 0)]
                .modifier
                .contains(Modifier::REVERSED | Modifier::UNDERLINED)
        );
    }
}
