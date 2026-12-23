# Interaction model

Phig is one terminal surface with a header, a body, and a footer. The body is
usually a list, a document, or both side by side. Documents and overlays appear
on demand.

## Screen layout

- **Header.** The left side holds the five tabs: `1 History`, `2 Branches`,
  `3 Changes`, `4 Files`, `5 Stashes`. `Changes` includes the changed-file count
  when there are changes. The active tab is emphasized. The right side holds the
  repository name, current branch or detached HEAD, ahead/behind counts,
  explicit history label, path filter, and a loading spinner while work is in
  flight. When space runs out, tabs shorten to their numbers and lower-priority
  right-side fields are dropped.
- **Body.** With no document open, the active list uses the whole body. At 120
  columns and wider, an open document sits to the right of the list, separated
  by a one-column divider. The list keeps `clamp(36% of columns, 44, 72)`
  columns. Below 120 columns the list and document share the body one at a
  time: the focused pane is the visible one. `F` gives the document the whole
  body even on wide terminals.
- **Footer.** The left side shows key hints for the current view, a short notice
  after an action, or the active search prompt and query. The right side shows
  position: `current/total` for a list (`+` when more history can load), or
  `file n/total  percent%` while a document is focused. The hint line ends with
  the help key (`? help` by default) when room permits and drops whole hint
  pairs as the footer narrows.

Focus has two values: the list or the open document. The focused pane's cursor
marker and selection are emphasized. `Tab` and `Shift-Tab` switch focus when a
document is open; with nothing open they show a notice.

## Starting, opening, and going back

Startup shows only the history list with the newest commit selected. Nothing
else is fetched or opened until asked for.

- `Enter` opens the item under the cursor in the list, or activates the row
  under the cursor in a document.
- `Esc` goes back one step: clears the search query, closes a changed-file tree,
  leaves full width, closes the top document, leaves a Files directory, or
  returns along the history trail. At the root of the history list, `Esc` does
  not quit.
- `q` closes open documents and steps back along the history trail, then quits.
  From a tab or a Files directory with no document or trail open, `q` quits
  immediately; use `Esc` to leave those first.
- `p` peeks: it opens the selected item as a document without moving the list
  cursor when the terminal is wide, or closes the open documents. Pressing `p`
  again closes them.
- `F` gives the open document the full body. With nothing open, `F` opens the
  selected item in full width.
- `1` through `5` switch tabs. Switching tabs closes open documents and clears
  the history trail. `m`, `r`, `s`, `t`, `z` are aliases for tabs 1 through 5.

A document opened from the list is linked to it when it is the only open
document and the tab can supply its content: a commit in History or Stashes,
working changes in History or Changes, or a file in Files. Moving in the linked
list updates the document. `j` and `k` move in whichever pane has focus. `J`
and `K` move the list selection while keeping the current document open; if the
open document was not opened from the current list, they show a notice asking
you to go back first.

Documents opened from another document stack. For example, pressing `Enter` on
a blame line opens that commit above the blame; `Esc` returns to the blame and
its cursor position. Opening a branch from the Branches view replaces the
history walk with that branch's history and keeps the previous walk on a trail;
`Esc` or `q` returns to it.

## History

Each history row is a grid: a two-column marker gutter, the commit graph, inline
ref labels, subject, then right-aligned age or date, author, and eight-digit
object ID. Column widths are planned across all loaded commits, so rows stay
aligned while scrolling within a page.

- Below 40 columns, rows show the graph and subject. From 40 to 72 columns they
  add the age. Wider rows add the author (up to 18 columns) and then the ID;
  when space gets tight the ID drops before the author.
- The graph draws one row per commit with connecting edges. Merges open a lane
  and use a merge glyph, joins close lanes, crossings are drawn, and root
  commits end their lane. Lanes use up to 24 cells or a quarter of the row
  width; lanes beyond the budget fold into a `~` column. Colors cycle
  `theme.graph_lanes`, and the selected branch's lane is emphasized.
- History ref labels are compact and distinguishable without color: the
  checked-out branch is `main*`, local branches are bare names, remotes keep
  their remote prefix, and tags are `#v1.0`. A remote with the same name as the
  local branch collapses into `main ⇄ origin` (`main <-> origin` in ASCII).
  `refs/remotes/*/HEAD` is omitted. Labels use at most two fifths of the text
  area and end in `+N` when more do not fit. When a branch tip has scrolled off
  screen, the first visible commit of that lane, and the selected commit when
  it has no labels of its own, show the lane name in parentheses.
- When the working tree has changes, row 0 is `Uncommitted changes` with a
  warning-colored hollow root node and the changed-file count on the right.
  `Enter` opens the combined working-tree diff.
- Relative dates are `now`, `5m`, `3h`, `2d`, `6w`, `4mo`, or `3y` and update at
  the next minute. `local` and `iso` use `YYYY-MM-DD HH:MM` (local time and UTC
  respectively); `unix` shows the commit timestamp in seconds.
- While more history exists and the last loaded row is near the view, a quiet
  `Loading more…` row appears and the next page is requested. An empty history
  explains itself: loading, `No commits yet`, `No commits touch PATH`, or the
  Git failure. Relative ages tick on the minute.

## Documents

Every document is a single list of rows with one cursor, one scroll position,
and one search. Rows come from the document model described in
[ARCHITECTURE.md](ARCHITECTURE.md). Wrapped continuation rows cannot hold the
cursor; moving down or up skips them.

### Commit

A commit document shows, in order:

1. Subject in bold. When opened from a stash, the stash selector appears muted
   before the subject.
2. Full object ID and named refs (`HEAD→main`, local branches, remotes,
   `tag:v1.0`). `P` cycles the diff parent on merges and updates this row's
   selected parent.
3. Author row with name, email, age, and absolute date. A committer row appears
   when the committer name differs from the author name or the dates are more
   than a day apart. On merges, a parents row lists every parent and marks the
   selected parent, followed by `P next`.
4. Commit message body, trimmed of trailing blank lines. Paragraphs wrap at
   words up to the document width and at most 96 columns. Trailer lines such as
   `Signed-off-by:` are muted.
5. A summary such as `2 files changed  +10 −2`. With more than one file, each
   file gets a stat row with its change badge, path, counts, and a ten-cell
   change bar scaled to the largest change in the document.
6. The patch. Each file opens with a banner row containing a fold glyph, change
   badge, the path (or `old → new` for a rename), and right-aligned `+N −M`
   counts. `Enter` on a banner folds or unfolds that file. `a` folds the file at
   the cursor; `-` folds every file and `+` or `=` unfolds every file.
7. When the cursor is inside a file and its banner scrolls off the top, the
   banner stays as a sticky first row.

Empty commit diffs show `No changes`. Truncated patches and files say so on the
bottom row: `diff truncated at configured limit` or
`file truncated at configured limit`.

### Patch rows

- Unified patches have old and new line-number gutters, a sign column, and the
  line text without Git's `+`/`-`/space sign. Hunk headers show `line N` and
  the enclosing scope parsed from Git's `@@ ... @@` header. Context lines, added
  lines, and removed lines use text styles and quiet row backgrounds.
- `w` hides unchanged context. Each hidden run becomes one row such as
  `… 12 unchanged lines`. Search does not look inside hidden runs until context
  is shown again.
- `S` toggles side-by-side patches. Side-by-side needs at least 100 columns in
  the document text area; below that the patch stays unified and `S` shows a
  notice. Removed lines are paired with the following added lines by position
  on the left and right sides, with empty space where one side has no line.
- Replaced lines emphasize changed word spans on both sides when the lines are
  similar enough. Very long lines fall back to whole-line emphasis.
- Mode changes, rename similarity, binary markers, and `\ No newline at end of
  file` remain as muted note rows. Binary files, empty files, and empty diffs
  explain themselves in words.
- `W` toggles wrapping for patch, source, and blame lines. Wrapped lines become
  continuation rows with a continuation arrow. With wrapping off, long lines
  are clipped with an ellipsis.
- `]` and `[` jump to the next and previous hunk. `}` and `{` (also `)` and `(`)
  jump to the next and previous file. `f` opens a fuzzy picker of changed files
  and jumps to the chosen file's banner.

### Compare

`v` marks the commit or branch under the cursor as a comparison base. Move to
another commit or branch and press `c` to compare marked with current. With no
mark, `c` opens a picker of branches, remotes, tags, and stashes: choosing one
uses it as the base, or entering a query with no matches and pressing `Enter`
uses that text as the base. The current commit is the head; from the top row of
history the head is `HEAD`.

A comparison document starts with `BASE → HEAD` followed by
`since they split (merge-base)` or `exactly`. Below it are `base <short>` and
`head <short>`, ahead and behind counts (plus the merge-base short ID in
merge-base mode), the file summary, stat rows, and the patch. `x` swaps the two
sides. `M` toggles merge-base and exact comparison and reloads the patch.
Comparisons are read-only and never check anything out.

### Working changes

The `Changes` tab is a grouped status list. Entries are ordered by group:
Conflicts, Staged, Partly staged, Unstaged, then Untracked. A group name is
printed once on its first row. Each row then shows a single change code (`M`,
`A`, `D`, `R`, `C`, `T`, `U`, `?`) and the path with its directory muted.
Renames show `old → new`. The working tree clean state reads
`Nothing to commit` / `The working tree is clean`.

`Enter` opens the selected change as a working-changes document. Its title
names the side shown: `Unstaged changes`, `Staged changes`, or
`Uncommitted changes`, plus the path when one entry is open. For a mixed entry,
`d` cycles between unstaged, staged, and combined patches. `y` copies the path.

### Branches and tags

The `Branches` tab lists refs from `git for-each-ref`: name, optional upstream
`→ origin/name`, subject, age, and short target ID. The checked-out branch is
prefixed `* `. Local, remote, tag, and stash rows use distinct label styles.
Remote symbolic `HEAD` refs are omitted.

`Enter` on a ref replaces the history view with that ref's history and keeps
the previous history on the trail. `Esc` returns to it. `y` copies the ref
name.

### Files

The `Files` tab lists a revision's tree, directories first and then files, each
sorted case-insensitively by name. Directories end in `/`. Files show their
size right-aligned (`912 B`, `4.2 KiB`); unusual modes are marked `exec` or
`link`, and submodule entries `submodule`.

`Enter` descends into a directory or opens a blob. `Back`/`Esc`/`Left`/`h`
goes up one directory; at the root it returns to History. Opening a directory
submodule explains that its files live in another repository.

A file document is titled `path at rev` (or the working-tree file when opened
from a working change) and shows line-numbered source. Long lines wrap when
wrapping is on and clip otherwise. Syntax coloring follows the file extension.
Binary files show `Binary file, <size>` and empty files show `Empty file`.
`o` opens the whole file at the current line from a patch or blame row, `b`
opens blame for the target file, and `H` walks the history of that file.

### Blame

A blame document is titled `path at rev` and shows each line with source
coloring and line numbers. To the left is an attribution column: short commit
ID, age, and author. The attribution is printed once for a run of consecutive
lines from the same commit. The column is 30 columns wide, narrowing to 18
columns when the document has fewer than 80 columns.

`Enter` on an attributed line opens that commit with the file position kept.
An uncommitted line says `This line is not committed yet`. `o` opens the file
itself; `H` opens the file's history; `b` on a blame document does nothing.

### Stashes

The `Stashes` tab lists `stash@{n}`, the stash message, and its age. `Enter`
opens the stash as a commit document whose title shows the selector before the
commit subject and whose body is the stashed patch. `y` copies the stash commit
ID. Phig never applies or drops a stash.

### Changed-file tree

`T` in any document with a diff replaces the list pane with a changed-file tree
while keeping the document open on wide terminals. On narrow terminals the tree
takes the body and the document returns when a file opens or the tree closes.

Directories sort before files at each level, and a directory chain with one
child is joined (`src/app`). Guides show nesting, directories have fold glyphs,
files carry their `A`/`D`/`M`/`R` badge, and directory rows aggregate `+N −M`
counts right-aligned. The current file is revealed and selected when the tree
opens. Moving in the tree moves the document to that file on wide terminals.

`Enter` toggles a directory or opens a file. `Left`/`h` folds an open directory
or moves to its parent; `Right`/`l` unfolds a directory or steps into it. `-`
folds every directory, and `+`/`=` unfolds every directory. `Esc` closes the
tree and returns focus to the document with its position intact. `T` closes it
as well.

## Search and pickers

### Search

`/` opens an incremental search for the focused list or document. Typing moves
to the first match from where the search started. Matching is a case-insensitive
substring search (ASCII folding) over the displayed text of rows: subjects,
authors, IDs, refs, paths, patch text, file content, and blame text. Hidden
context rows and separators are skipped.

Hits are highlighted with the found style. The footer shows `/query` and
`no match` when the current query has no hit. `Enter` keeps the query and its
highlights and closes the search prompt. `Esc` cancels the search, clears the
highlights, and restores the original position. `n` and `N` move to the next
and previous match, wrapping around and announcing the wrap. If a history
search reaches the end of loaded history and more pages exist, phig loads older
commits, shows `Searching older commits…`, and continues from the new rows.

While the prompt is open, printable keys edit it, `Backspace` deletes a
character, `Ctrl+U` clears it, `Ctrl+W` deletes the last word, `Up`/`Down` step
matches, and pasted text is inserted.

### Command palette

`:` or `Ctrl+P` opens the command palette. The prompt reads `Type a command`,
with a live `shown of total` count. Commands from the current view's hints come
first, followed by the rest of the catalog in help order. Each choice shows its
label and effective key label on the right when bound.

The query is a ranked fuzzy subsequence match against command labels. Matching
characters are highlighted. Empty queries keep context-first order; exact,
contiguous, and word-boundary matches rank ahead of gapped abbreviations.
`Enter` runs the chosen action and closes the palette; `Esc` closes it without
running anything. Long queries keep the insertion point visible; an empty
result list shows `Nothing matches “query”` and a hint that `Ctrl+U` clears.

### Changed-file picker

`f` in a document with a diff opens a picker of changed files. Rows show the
path and `+N −M` counts. `Enter` unfolds the file if needed, jumps to its
banner, and moves focus to the document. If the document has no diff, `f`
shows a notice.

### File finder

`f` with no diff open lists every file in the revision on screen: the one the
Files tab shows, the highlighted commit's, or HEAD for uncommitted changes. Type
part of a path and press `Enter` to open that file. The picker opens at once and
fills when Git answers; the list is kept until `R` reloads.

### Compare picker

`c` without a mark opens a picker of refs. Rows show the ref name and kind
(`branch`, `remote`, `tag`, `stash`, or `ref`). `Enter` compares the chosen ref
as base against the current commit or `HEAD`. When a non-empty query matches
nothing, `Enter` uses the typed text as the base.

### Picker keys and geometry

All pickers share one layout. On terminals at least 10 columns by 9 rows the
picker is a centered framed overlay up to 90 columns wide, showing at least two
and at most 12 choices. Smaller terminals get a full-screen picker.

- Printable keys edit the query; `Backspace` deletes; `Ctrl+U` clears;
  `Ctrl+W` deletes the last word; paste inserts.
- `Down` and `Tab` move down; `Up` and `Shift-Tab` move up; `Ctrl+N`/`Ctrl+J`
  and `Ctrl+P`/`Ctrl+K` do the same; `PageDown`/`PageUp` move ten rows. Terminals without
  the Kitty keyboard protocol send `Ctrl+J` as `Enter`; use `Ctrl+N` there.
- The mouse wheel scrolls the list; clicking a row chooses it.
- `Esc` closes without changing the view.

The same picker also powers command selection; the data and ranking live in
the application core, and the overlay only paints it.

## Help sheet

`?` opens a key sheet built from the same action catalog as the palette and
footers, with sections: Move, Open, Views, Diff, Find, Compare, and Other. Each
row shows the effective key or keys and the action label. The sheet uses up to
three aligned columns in a centered framed overlay, or fills the screen on
small terminals. Its last row reads `Any key runs it · Esc closes`.

`Up`/`Down` and page keys scroll the sheet. `Esc`, `Back`, and `Quit` close it.
Any other key bound to an action closes the sheet and runs that action. An
unbound key leaves the sheet open.

## Loading, empty, and error states

The header shows a spinner while any job is in flight or any list or document
is loading. Lists with no rows show a centered title and detail: loading
messages while queued, specific empty messages (`No refs`, `Nothing to commit`
/ `The working tree is clean`, `No files` / `This tree is empty`, `No stashes`,
`No commits yet`, `No commits touch PATH`), or `Could not <operation>` with
Git's diagnostic. Documents show `Loading` until their content arrives and
`Could not <operation>` with the diagnostic when the request fails. The footer
notice reports actions that are unavailable, such as opening a change when the
cursor is not on one. `R` or `F5` reloads the current list and document from
Git; `Ctrl-L` redraws the terminal.

## Selection mode

`phig select --kind ...` opens the same interface on `/dev/tty`. The header
replaces the tabs with a prompt such as `Select a commit` or `Select a hunk`.
Navigation, search, tabs, and pickers work as usual so you can reach the exact
target. The footer leads with `Enter choose`, `Esc cancel`, and `/ search`.

`Enter` accepts only when the cursor is on a valid target for the requested
kind; otherwise a notice explains what is missing. Accepting exits 0 and writes
the result to stdout. `q` cancels immediately, exits 1, and leaves stdout
empty. `Esc` follows the normal back behavior first, such as closing a document
opened by `--kind file` or leaving the Branches tab, and cancels with exit 1 and
empty stdout once the history list is back at its root.

## Mouse

Mouse reporting is captured by default when the alternate screen is active.
`ui.mouse = false`, `ui.alternate_screen = false`, or `--no-alt-screen` turns it
off.

- Clicking a header tab switches tabs.
- Clicking a list row focuses the list and moves the cursor; on a linked
  document that updates the document. Clicking the already selected row opens
  it. In the changed-file tree a single click selects and opens or toggles the
  row.
- Clicking a document row focuses the document and moves the cursor there.
  Clicking a file banner folds or unfolds it; clicking a file stat row jumps to
  the file's banner.
- The wheel scrolls the pane under the pointer without moving keyboard focus.
  Scrolling a list keeps the cursor inside the view and updates a linked
  document when the scroll moves it. Scrolling a document moves the view and
  drags the cursor only when the view would leave it behind.
- In the picker, the wheel moves the selection and a click chooses the row. In
  the help sheet, the wheel scrolls. Search ignores the mouse.

## Monochrome and ASCII

- Meaning is never carried by color alone. Change badges use letters, refs use
  distinct text forms (`main*`, `#tag`, remote prefixes, `⇄`), selection uses a
  cursor marker, and diff changes use signs and gutters.
- `color = "never"` or `NO_COLOR` with the default `color = "auto"` resolves a
  monochrome theme that uses bold, dim, underline, and reverse video. Syntax
  coloring still uses the monochrome tones when enabled.
- `glyphs = "ascii"` switches every symbol: cursor `>`, divider `|`, horizontal
  rule `-`, ellipsis `~`, graph root `o`, merge `M`, commit `*`, folded `>`,
  unfolded `v`, tree guides `|` and `` ` ``, arrows `>` and `<->`, minus `-`,
  and change bars `#`. `glyphs = "auto"` uses ASCII when the terminal reports
  ASCII capabilities, such as `TERM=dumb`, and Unicode otherwise; `unicode`
  forces the Unicode set.
- Overlays draw a plain ASCII box frame in ASCII mode and rounded Unicode
  corners otherwise.

## Small terminals and resizing

Phig is usable at 60 by 16, comfortable around 100 by 28, and denser at larger
sizes. Below 120 columns only one body pane is visible; `Tab` switches panes
and the focused pane draws the cursor. Below 100 document columns side-by-side
patches fall back to unified until the pane is wide enough or `F` gives the
document the body. The history list drops optional columns as width shrinks,
dividers stay single purpose, and overlays use the full screen on tiny
terminals.

Resizing reflows the document at the new width while keeping its logical cursor
position, and preserves list selections, tab, focus, and scroll state. The
visible document stays on screen while a linked replacement is fetched, so
stepping does not flash empty; resizing only relayouts.

## Terminal behavior

Every exit path restores cursor visibility, raw mode, mouse and focus reporting,
and the alternate screen. `Ctrl-C` interrupts with exit status 130; `SIGTERM`,
`SIGHUP`, and other signals exit with the matching `128+N` status. `--no-alt-screen`
renders on the normal screen and keeps scrollback; it also disables mouse
capture. Terminal capability replies update color depth, glyph set, light or
dark background, and cursor placement on the next frame.
