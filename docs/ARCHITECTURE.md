# Architecture

Phig is a Blood program that builds to one native executable. The terminal
thread owns application state and rendering. Git work runs in a small worker
pool, and the only machine interface is the `phig/1` JSON protocol.

```text
CLI / config / launch
        │
        ▼
  App state + reducer ──── jobs ────► worker pool ────► Git adapter
        ▲                                  │              (argv, bounds)
        │                                  │
        └──────── Done(slot, ticket) ◄─────┘
        │
        ▼
  view (pure painting over terminal.Grid)
        │
        ▼
    terminal host
```

## Modules

| Namespace | Files | Responsibility |
| --- | --- | --- |
| `phig` | `src/main.blood` | Composition root. Provides system services and calls `phig.run.main`. |
| `phig.run` | `src/run.blood` | Maps one parsed request to browse, snapshot, select, config, completions, manpage, update, or version, and maps failures to exit codes. |
| `phig.cli` | `src/cli.blood` | Argument parsing, help text, command descriptions, completion generation, and suggestions. |
| `phig.config` | `src/config.blood`, `src/config/example.blood` | XDG discovery, strict TOML decoding, defaults, limits, compare settings, theme settings, and key overrides. |
| `phig.launch` | `src/launch.blood` | Resolves CLI starts into an app start using Git: revision validation, ranges, path rebasing, and comparison base inference. |
| `phig.actions`, `phig.keys` | `src/actions.blood`, `src/keys.blood` | Semantic action catalog with default keys, key parsing and labels, and `[keys]` override validation. |
| `phig.domain` | `src/domain.blood` | Byte-preserving repository records and identities. No terminal, Git, or JSON types. |
| `phig.git` | `src/git.blood`, `src/git/{ops,process,parse,patch}.blood` | Repository discovery, Git argument construction, process supervision, output parsers, and patch parsing into typed records. |
| `phig.app` | `src/app.blood`, `src/app/*.blood` | Pure state machine: tabs, lists, documents, focus, overlays, selection mode, search, pickers, hints, effect requests, and stale-answer handling. |
| `phig.doc` | `src/doc.blood`, `src/doc/*.blood` | One-row document model, layout, wrapping, navigation, folds, anchors, search, and place lookup. |
| `phig.filetree`, `phig.graph`, `phig.words`, `phig.fuzzy_rank` | `src/{filetree,graph,words,fuzzy_rank}.blood` | Changed-file tree, commit graph layout, changed-word spans, and fuzzy ranking. |
| `phig.text`, `phig.highlight` | `src/{text,highlight}.blood` | Escaping repository bytes into safe display text, ages, and file-extension language lookup. |
| `phig.pool` | `src/pool.blood` | Three workers, per-slot newest-ticket board, cancellation predicate, and answer channel. |
| `phig.term` | `src/term.blood` | Terminal host lifecycle, input decoding and bursts, timers, signals, resize, job dispatch, answer draining, and frame presentation. |
| `phig.view` | `src/view.blood`, `src/view/{paint,chrome,history,lists,document,overlay}.blood`, `src/view/document/*.blood` | Pure rendering of the header, footer, lists, documents, and overlays into a `terminal.Grid`. |
| `phig.layout`, `phig.theme` | `src/{layout,theme}.blood` | Pane rectangles for a terminal size and resolved colors and glyphs for a theme, color depth, and ASCII choice. |
| `phig.protocol` | `src/protocol.blood`, `src/protocol/encode.blood` | `phig/1` snapshot and selection encoding plus target loading. Encoders are pure. |
| `phig.manpage`, `phig.selfupdate` | `src/{manpage,selfupdate}.blood` | roff manual pages from the shared command docs, and explicit release checks and updates. |

The website in `site/` is a second package that depends on this one. Its
programs record Git's answers about a repository (`capture`), write the page
(`page`), and run `phig.app` and `phig.view` in the browser as WebAssembly
(`demo`), which works because neither needs anything from the outside. `just
site` writes `site/dist`; see [site/README.md](../site/README.md).

The package manifest `package.blood` pins the Blood compiler commit and the
Blood packages it uses: `terminal`, `ui.tokens`, `fuzzy`, `syntax`, and `toml`.
`blood.rev` holds the compiler pin, and `scripts/check-pins.sh` checks that the
manifest pins match it.

## Effects as a boundary proof

Functions that touch the outside world declare it in their signatures with
`needs`. `src/main.blood` provides the system services used by the process:
file system, process, environment snapshot, stdio, live clock, task pool,
terminal host and wake services, libc, exit cleanup, and signals.

- `phig.app`, `phig.doc`, `phig.domain`, `phig.actions`, `phig.keys`,
  `phig.layout`, `phig.theme`, `phig.graph`, `phig.words`, `phig.fuzzy_rank`,
  `phig.filetree`, `phig.text`, `phig.highlight`, and the view modules declare no
  `needs`. They are pure over their arguments and can be tested without a
  repository, terminal, or clock.
- `phig.git` declares `std.sys.Process`, `std.sys.Fs`, and `std.sys.Env`.
- `phig.launch` declares file system, process, and environment needs where it
  asks Git to resolve revisions and paths.
- `phig.term` declares terminal host, wake, clock, signal, task, and libc
  needs. `phig.selfupdate` declares process, file system, environment, and clock
  needs because updates are explicit external actions.
- `phig.protocol.snapshot` declares process, file system, and environment needs
  because it loads a target through the Git client; its encoder,
  `phig.protocol.encode`, is pure.

The compiler enforces these declarations. A pure module that reaches for Git,
files, a clock, or a terminal fails to check instead of silently coupling.

## Data flow

1. `phig.run.main` parses argv with `phig.cli.parse`, loads environment
   configuration (`PHIG_CONFIG`), and dispatches the request.
2. Machine commands and local commands (config, completions, manpage, version,
   update) finish on the main thread. Interactive browsing and selection load
   configuration, create a `phig.git.Client` with configured limits, discover
   the repository, and call `phig.launch.plan` or `phig.launch.selecting` to
   validate the requested start before the screen changes.
3. `App.start` queues the initial requests: history or the active list, status
   when the repository has a worktree, and a document when the start names one.
   `App` never calls Git directly.
4. `App` records work as `Job { slot, ticket, query }`. There are six independent
   slots: History, Refs, Status, Tree, Stashes, and Doc. `App.want` increments
   the slot ticket, drops any queued job for that slot, and pushes the new one.
5. The terminal loop drains `App.take_jobs` and submits them to `phig.pool`.
   Three worker tasks receive jobs, run `phig.git.Client.load` with a stop
   predicate, and post `Done { slot, ticket, result }`. The pool's ticket board
   publishes the newest ticket per slot. Workers skip stale jobs before and
   after running, and the stop predicate cancels a running Git child when a newer
   ticket replaces its slot. Stale answers are dropped before reaching the app.
6. The pool wakes the terminal loop. `App.receive` ignores answers whose ticket
   is no longer current, applies loaded records or failures, and settles cursor
   bounds and page requests. A newer page replaces history; a linked document
   replacement is held in `App.next` and swaps in place when its content arrives,
   so stepping never flashes an empty document.
7. Changed state sets a dirty flag. The loop paints one frame by calling
   `phig.view.frame` into a `terminal.Grid` and presenting it through the
   terminal host. Input and completed jobs are coalesced in a burst of at most
   128 events or 4 milliseconds; a busy application wakes at 100 ms intervals,
   and the wall-clock minute boundary updates relative dates.

`App` also drops stale previews implicitly through the ticket check. Moving
the cursor in a linked list requests a new Doc job; older Doc results carry a
lower ticket and cannot replace the newer document.

## One-row document model

`phig.doc.Doc` represents every open document: a commit, a comparison, working
changes, a file, or a blame. A document holds its `Subject`, typed Git content,
and one `rows: Vec<Row>` vector with one `cursor` and `top`. `RowKind` names
what each row is:

`Title`, `Meta` (indexed by `META_ID`, `META_AUTHOR`, `META_COMMITTER`,
`META_PARENTS`, `META_SIDES`, `META_AHEAD`, `META_PATH`), `Body`, `Stat`,
`FileStat`, `File` banner, `Hunk`, unified `Line`, side-by-side `Pair`, `Note`,
`Hidden`, `Source`, `Blame`, and `Blank`.

- **Layout is data.** `Doc.layout(width, Look)` rebuilds rows when the width,
  look, or content changes. `Look` carries split diff, changes-only, and wrap
  settings. Split rows are used only when the document text width is at least
  `SPLIT_MIN_COLS` (100). Changes-only turns context runs into `Hidden` rows
  with a line count. Wrapping creates continuation rows with `seg > 0`; these
  and blank separators are not cursor stops.
- **Navigation shares one path.** `move_by`, `page`, `scroll`, `go`, `to_start`,
  and `to_end` work on restable rows, skip continuation rows, and keep the
  cursor inside the view. `seek_file` and `seek_hunk` jump between banners and
  hunk headers. `fold` and `fold_all` collapse file patches.
- **Anchors preserve place.** Before relayout or a reload, the document captures
  an anchor describing the cursor's file, hunk, line identity, note text, hidden
  run, metadata id, body offset, source line, or blame line. After rebuilding it
  resolves the anchor back to a row, keeping the reader on the same logical
  content across resize, wrap, split, fold, changes-only, and finished reload.
- **Search and place lookups share rows.** `Doc.find` scans visible rows with
  ASCII case-insensitive matching; hidden rows are not search hits. `Doc.place`
  maps the cursor to a file path and line and whether the line belongs to the
  old side, which drives blame, open-file, file history, and copy. `Doc.file_at`
  and `Doc.hunk_at` drive `select` locators.
- **Painters are dumb.** `view.document.draw` renders the visible slice of rows.
  Patch banners, hunk labels, word emphasis, hidden counts, source lines, blame
  attributions, and sticky file banners are separate small functions. No paint
  function mutates the model or requests Git.
- **Diff records stay structured.** `phig.git.patch.parse` turns Git patch bytes
  into `Diff { files, hunks, lines, text, truncated }`, with file and hunk ranges
  indexed into the lines. File and hunk lookup, row building, search, and
  selection all use those indices instead of rescanning raw text per row.

Lists use the same cursor fitting and paging rules. History, refs, status,
files, stashes, and the changed-file tree each have their own small model with
one cursor. The changed-file tree temporarily replaces the list rows while the
document remains in its pane.

## Git process contract

Phig invokes the installed `git` with explicit argument vectors. It never uses
a shell. `phig.git.process` adds:

- Global arguments `--no-pager --literal-pathspecs`, and `-c` overrides for
  `color.ui=false`, `core.pager=cat`, `core.fsmonitor=false`,
  `core.quotePath=false`, deterministic `diff.mnemonicPrefix/noprefix/srcPrefix/dstPrefix`,
  `diff.external=`, `diff.trustExitCode=false`, `log.showSignature=false`, and
  `fetch.writeCommitGraph=false`.
- A child environment that removes `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`,
  `GIT_OBJECT_DIRECTORY`, alternate object directories, `GIT_CONFIG_COUNT` and
  `0` key/value injection, and pathspec override variables; then sets
  `GIT_PAGER=cat`, `PAGER=cat`, `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`,
  `GIT_NO_LAZY_FETCH=1`, `GIT_LITERAL_PATHSPECS=1`, `GIT_NO_REPLACE_OBJECTS=1`,
  `GIT_EXTERNAL_DIFF=`, and `LC_ALL=C`.
- Command-specific safety: diff commands use `--no-ext-diff --no-textconv
  --color=never --find-renames`, explicit `--unified=N`, `--diff-algorithm=...`,
  and configured whitespace flags; blame adds `--root --no-textconv`; tree and
  ref commands use NUL-delimited machine formats; `log` and diff endpoints pass
  `--end-of-options` and literal paths after `--`. Phig does not override Git's
  `safe.directory` checks.
- Arguments containing NUL are refused. Non-UTF-8 arguments and non-UTF-8
  working directories travel as raw `RawCommand` argv bytes directly (no
  `xargs` or shell), with the same bounded supervision, deadline, cancellation
  and stderr tail as text commands. Repository-local/worktree filter commands
  are neutralised after one conditional bounded `git config --show-scope` read
  (trusted system/global filters still win); hooks, fsmonitor, external diffs,
  textconv, signature checks and submodule worktree inspection are disabled.
- Every child has a deadline (30 seconds by default) and a stop predicate. The
  supervisor reads stdout and stderr together, caps captured output at the
  query limit (32 MiB for structured output, `limits.patch_bytes` for patches,
  `limits.blob_bytes` for blobs), keeps at most 64 KiB of stderr tail, and
  aborts the child on cancellation, timeout, or overflow. Truncation is reported
  in the returned output and eventually in the document and protocol.
- Read-only commands are used throughout: `log`, `diff`, `diff-tree`, `show -s`,
  `status --porcelain=v2 -z --branch`, `for-each-ref`, `ls-tree -z -l`,
  `cat-file`, `blame --line-porcelain`, `rev-parse`, `merge-base`, `rev-list`,
  `ls-files --others`, and `stash list -z`.
- Working-tree file reads walk from the repository root directory descriptor
  component by component with no-follow, reject intermediate symlinks (`..`
  escape and symlinks outside the root are refused), and reject non-regular
  files while preserving bytes for non-UTF-8 roots and paths. Tree and file
  reads bound bytes by configured limits. Parsed diffs are capped at 262,144
  lines and 65,536 files at whole lines, with bounded initial allocations.

Git failures keep a `FailKind` and a safe detail string. `phig.run.git_stop`
maps not-a-repository to exit 3, unsupported Git/platform to 4, and other Git,
parse, IO, timeout, and size failures to 5. Cancellation stays internal.

## Configuration and identity

Configuration precedence is built-in defaults, the XDG file, `PHIG_CONFIG`,
explicit `--config`, then CLI flags, with `--no-config` ignoring all files.
Parsing is strict and reports file and line. `[keys]` names actions from the
single catalog in `phig.actions`; key resolution produces a binding map used for
input, help, pickers, and footer labels.

Object IDs keep their algorithm (SHA-1 or SHA-256) and bytes inline. Paths keep
raw bytes as identity and carry an escaped display string. JSON encodes paths as
`display` plus `bytesBase64`, and object IDs as `algorithm` plus lowercase hex.
TUI coordinates, styles, and layout rectangles stay in view and layout types;
domain and protocol records never carry them. Native Windows is rejected during
discovery as an unsupported platform so path bytes cannot be silently
mangled.

## Testing layers

1. **Unit tests.** Each module has a `*_tests.blood` file beside it. Tests cover
   parser edge cases (NUL records, non-UTF-8 paths, control characters, merge
   parents, SHA-256 IDs, submodules, rename/binary patches, truncation), key
   parsing and config errors, reducer transitions and effect tickets, document
   row layout and navigation, graph rows, ranking, word spans, theme colors, and
   protocol encoding.
2. **Seeded property tests.** Blood's test generator runs seeded cases and
   shrinks failures for parser mutations (`git/parse_tests`, `git/patch_tests`),
   changed-word invariants (`words_tests`), randomized document operations
   (`doc_tests`), and arbitrary action sequences at varying terminal sizes
   (`app_tests`). These assert invariants such as ordered spans, index bounds,
   cursor validity, and equal token text after removing marks.
3. **Pure UI and schema tests.** View tests draw into `terminal.new_grid(cols,
   rows)` and read cells with `terminal.cell_text` and `terminal.cell_style` at
   narrow, normal, and wide widths, including ASCII and monochrome themes.
   Protocol tests compare encoded envelopes to captured fixtures and read
   `docs/schema/phig-1.schema.json` to verify required fields for every kind.
   Pool and self-update tests run under explicit `provide` layers for fake
   services.
4. **Real-terminal end-to-end tests.** `tests/e2e` is a separate Blood package
   driving the built binary through a real pseudo-terminal and emulated screen.
   It covers startup and document layout, dirty rows, tabs, mouse clicks, search,
   palette, help, compare picker, resize, tiny terminals, banner and binary
   repositories, SHA-256 and non-UTF-8 paths, `select` stdout isolation, exit
   codes, terminal restoration, Ctrl-C, and SIGTERM. Tests read `PHIG_BIN` and
   skip when it is unset. Run them with:
   `PHIG_BIN="$PWD/target/release/phig" just e2e`.
5. **Release checks.** `just check` runs pin verification, compiler check, lint,
   and unit tests. `just lint-shell` runs ShellCheck on `install.sh` and
   `scripts/*.sh`. `scripts/benchmark.py` builds and measures the release binary
   for snapshot and first-frame latency; `docs/performance.md` records the method
   and one measured comparison.
