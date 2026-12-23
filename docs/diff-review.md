# Diff review

Patches are the main reading surface in phig. The goal is to keep changed files
scannable and the current hunk readable without losing the commit, file, or
position you came from.

## What a patch shows

- Every changed file opens with a banner row. It has a fold glyph (`▾` or `▸`,
  `v` or `>` in ASCII), a change badge (`A`, `D`, `M`, `R`, `C`, `T`), the path
  (renames show `old → new`), and right-aligned `+N −M` counts. Git's `index`,
  `---`, and `+++` headers are replaced by this banner.
- A commit or comparison with more than one file lists file stat rows before
  the patch: change badge, path, counts, and a ten-cell bar scaled to the
  largest change in the document. The summary row above reads
  `N files changed  +X −Y` (singular for one file).
- Unified patches have old and new line-number gutters, sized to the largest
  line number in the diff, then a sign column with `+` or `-`, then the line
  text without Git's leading patch sign. Context lines have no sign. Hunk
  headers read `line N` followed by the enclosing scope parsed from Git's
  `@@ ... @@` header.
- Mode changes, rename similarity, binary markers, and `\ No newline at end of
  file` stay visible as muted note rows.
- Removed and added lines in a replaced run get changed-word emphasis when the
  two lines are similar enough. Unrelated additions and deletions keep
  whole-line styling. Emphasis works in unified and side-by-side layouts and in
  monochrome themes.
- Side-by-side layout puts removed and context on the left and added and
  context on the right, with one divider column. Removed lines pair with the
  following added lines by position; either side is blank when the run lengths
  differ. Added and removed sides keep quiet row backgrounds, and changed words
  get a stronger background in color themes or bold/underline in monochrome.
- While the cursor is inside a file and its banner scrolls off the top, the
  banner remains as a sticky first row.
- Binary files, empty files, empty diffs, and truncated output explain
  themselves in words: `Binary file, <size>`, `Empty file`, `No changes`, `No
  changed files`, `diff truncated at configured limit`, or `file truncated at
  configured limit`.

## Moving around a patch

- `j`/`k`, arrows, paging, `g`/`G`, `Home`/`End` move the cursor. Wrapped
  continuation rows are skipped as cursor stops.
- `]` and `[` jump to the next and previous hunk. `}` and `{` (also `)` and
  `(`) jump to the next and previous file banner. `f` opens a fuzzy picker of
  changed files and jumps to the chosen file.
- `Enter` on a file banner folds or unfolds that file. `a` folds the file at the
  cursor. `-` folds every file and `+` or `=` unfolds every file. Folding keeps
  the logical cursor anchored in the patch.
- `T` opens the changed-file tree in the list pane. Directories sort before
  files, a single-child directory chain is joined (`src/app`), guides show
  nesting, directories have fold glyphs, and file rows carry change badges.
  Directory rows show aggregated `+N −M` counts. On wide terminals moving in
  the tree previews the matching file; `Enter` toggles a directory or opens a
  file. `Esc` closes the tree and restores the patch position. The tree is
  available from any document with a diff and performs no Git requests.
- `S` or `|` toggles side-by-side layout. It stays unified when the document
  text area has fewer than 100 columns; widening the document or pressing `F`
  for full width enables it. Changing layout preserves the source anchor.
- `w` hides unchanged context lines. Each hidden context run becomes one row
  such as `… 12 unchanged lines`. Showing context again preserves position.
  Search does not match inside hidden runs until context is shown.
- `W` toggles wrapping. Wrapped lines become continuation rows with a
  continuation arrow before the text. With wrapping off, long lines clip with
  an ellipsis. Layout changes keep the cursor on the same logical line.
- `F` gives the document full width so the patch can use the whole terminal.
  `Esc` or `F` restores the side-by-side layout at 120 columns and wider.
- `o` opens the whole file at the current line. `b` opens blame for the target
  file. `H` walks the history of that file. `y` copies the path on a file row or
  the commit ID elsewhere. `R`/`F5` reloads the document from Git.
- `/` searches patch text, file paths, hunk headers, notes, metadata, and the
  commit message in the active document. Hits are highlighted; `n`/`N` move
  between them. Search state survives movement inside the document.

Comparing two revisions uses the same patch surface. A comparison document
shows its endpoints, mode (`since they split (merge-base)` or `exactly`), ahead
and behind counts, merge-base short ID when applicable, file summary, and
patch. `x` swaps sides; `M` toggles merge-base and exact mode and reloads the
patch. Working-changes documents reuse the same patch rows; `d` cycles a mixed
status entry through unstaged, staged, and combined patches.

## Implementation

- `src/git/patch.blood` parses Git's unified patch bytes into `Diff` records:
  files with change kind, old/new paths and modes, hunk and line ranges, added
  and removed counts; hunks with header position and line counts; lines tagged
  as file header, hunk header, added, removed, context, or metadata. The parser
  never fails: unknown text becomes metadata rows. A patch cut by the byte limit
  drops a partial final line and sets `truncated`.
- `src/doc.blood` turns `Diff` into document rows. `build_diff_rows` walks files
  and hunks once and emits banners, stats, notes, hunk rows, unified lines,
  side-by-side pairs, hidden-context rows, and wrapped continuations. It uses
  the same indices for `file_at`, `hunk_at`, `place`, fold ranges, and anchor
  resolution, so navigation and selection never rescan the raw patch per row.
- `src/words.blood` computes changed byte ranges for two lines. It tokenizes into
  word, whitespace, and single-punctuation runs, checks common prefix and
  suffix, and uses an LCS table only for the middle. Lines longer than 2000
  bytes or whose LCS table would exceed 250,000 cells get no word marks. If
  fewer than 30% of non-space bytes are shared, it returns no marks.
- `src/view/document.blood` is a pure painter over the document rows and a
  `terminal.Grid`. Word marks are computed only for a line that belongs to an
  equal-length removed/added pair within the 400-line run cap; longer runs get
  whole-line styling instead. Syntax spans come from the `syntax` package
  through `src/highlight.blood`, with a 256-line bounded lookback to keep
  multi-line lexer state consistent. Unified, split, source, and blame painting
  share one text painter for clipping, wrapping, syntax tones, word
  backgrounds, and search hits.
- `src/view/lists.blood` paints the changed-file tree from the preorder index in
  `src/filetree.blood`, so folding a directory hides one contiguous range and
  redraws use the visible index rather than walking the whole tree.

## Verification

- `src/git/patch_tests.blood` covers banners, deletions, additions, renames,
  copies, modes, binary and quoted paths, no-newline notes, truncation,
  malformed input, monotonic spans, and seeded random mutations.
- `src/words_tests.blood` covers token boundaries, whitespace gaps, word merges,
  similarity fallback, length and cell limits, and seeded invariants that marks
  are ordered and removing marked ranges leaves equal token text.
- `src/doc_tests.blood` covers unified and split row building, changes-only,
  folding, wrapping, anchors across relayout, search, places, and seeded random
  document operations.
- `src/view/document_tests.blood` asserts exact grid cells and styles for
  banners, gutters, word marks, split pairs, monochrome, ASCII, wrapping,
  sticky banners, truncation notices, and search highlights.
- `tests/e2e/history_tests.blood` drives the real binary in a pseudo-terminal:
  opening a commit, moving hunks and files, side-by-side at 200 columns,
  changes-only, full width, file picker, changed-file tree, open-file, blame,
  and resize.

Run the relevant checks with:

```sh
just check
PHIG_BIN="$PWD/target/release/phig" just e2e
```
