# Command and key reference

This reference describes the phig 2.0 command line and interactive keymap.
Global behavior and layout are in [UX.md](UX.md). Configuration fields are in
[configuration.md](configuration.md), and the JSON protocol is in
[COMPOSABILITY.md](COMPOSABILITY.md).

## Synopsis

```text
phig [OPTIONS] [COMMAND] [ARGS...]
```

With no command, phig browses history from `HEAD` and opens nothing else.

### Global options

Global options are accepted before or after the command name and before a
literal `--`.

| Option | Meaning |
| --- | --- |
| `-C, --repo PATH` | Repository or path inside one. Default `.`. |
| `--config PATH` | Load configuration from exactly this file. Also read from `PHIG_CONFIG` when present. |
| `--no-config` | Ignore all configuration files and use built-in defaults. |
| `--no-alt-screen` | Render on the normal screen and keep terminal scrollback. Mouse capture is off. |
| `-h, --help` | Print help for phig or the current command and exit 0. |
| `-V, --version` | Print `phig <version>` and exit 0. |

### Ref scope flags

History walks one revision by default, so refs outside that revision's
ancestry are invisible. Four flags widen the walk:

| Flag | Walk includes |
| --- | --- |
| `--all` | Every ref: local branches, remote-tracking branches, tags, and HEAD. |
| `--branches` | Every local branch. |
| `--remotes` | Every remote-tracking branch. |
| `--tags` | Every tag. |

The flags combine. They apply only to bare `phig`, `phig log`, and
`phig snapshot log`; every other command rejects them with exit 2.

With a revision, the scope widens that revision's walk. Without a revision, the
scope defines the walk on its own, so `phig --remotes` does not add local HEAD
commits. A non-empty scope also selects Git's topological ordering.

## Commands

| Command | Purpose |
| --- | --- |
| `log [REV] [-- PATH...]` | Browse commit history. The default command. |
| `show [REV] [-- PATH...]` | Open one commit and its diff. |
| `compare [BASE] [HEAD] [-- PATH...]` | Compare a base to its merge base with `HEAD`, or exactly, according to configuration. |
| `diff LEFT RIGHT [-- PATH...]` | Compare two exact revision endpoints. |
| `refs` | Browse local branches, remote-tracking branches, tags, and stash. Alias: `branches`. |
| `status` | Inspect working-tree and index status. Alias: `changes`. |
| `tree [REV] [-- PATH]` | Browse a revision's tree. Alias: `files`. |
| `blame [REV] -- PATH` | Inspect line attribution for one path. |
| `stash` | Inspect stash entries and their patches. Alias: `stashes`. |
| `config path\|init\|check` | Print, create, or validate the configuration. |
| `snapshot ...` | Emit one bounded `phig/1` JSON snapshot. |
| `select ...` | Interactively select one object and write it to stdout. |
| `completions SHELL` | Generate a shell completion script. |
| `manpage [--output-dir DIR]` | Print or write the manual pages. |
| `update [--check]` | Check for or install the latest stable release. |
| `version [--json]` | Print version information. |
| `help [COMMAND...]` | Print the overview or a command's help. |

Aliases map to their canonical command: `branches` to `refs`, `changes` to
`status`, `files` to `tree`, and `stashes` to `stash`.

### Bare words and paths

Bare words let a repository decide what you meant before opening the browser:

- `phig WORD` treats the first word as a revision or `A..B`/`A...B` range when
  Git resolves it or every non-empty side resolves (plus `HEAD`), and as a path
  otherwise. Remaining words are paths that must exist in the worktree or in
  `HEAD`.
- `phig PATH...` walks `HEAD` limited to those literal paths.
- `phig REV PATH...` walks `REV` limited to those paths.
- `phig WORD WORD` where the first word is not a revision is two path filters.
- An unknown bare word exits 2 before any screen opens. A word close to a
  command name gets a "did you mean" suggestion.

In explicit commands, paths are always literal and must follow `--`. Naming a
revision and a scope together is allowed for `log`. A bare-word path is resolved
from the current directory when it exists there, otherwise from the repository
top.

### Revision and path arguments

`REV` arguments accept anything Git resolves as a commit: a branch, tag,
remote-tracking ref, object ID, or rev expression. `HEAD` is the default for
`log`, `show`, `compare`'s head, `tree`, `blame`, and `select`. Interactive
`show`, `log`, `tree`, and `blame` validate the revision before taking over the
screen. A missing revision exits 5 with a message naming it.

`--` ends option parsing. Every operand after it is a literal path or path
pattern. History and diff commands treat a path that matches nothing as an empty
result; tree and blame requests may show a Git failure. Paths may contain
non-UTF-8 bytes, which are preserved for Git.

### `log`

`phig log [REV] [-- PATH...]`

Walks commits newest first, one row per commit. Additional pages load as the
cursor approaches the end. With a ref scope and no `REV`, walks exactly that
scope; with `REV`, widens it. Accepts `--all`, `--branches`, `--remotes`, and
`--tags`.

### `show`

`phig show [REV] [-- PATH...]`

Opens a commit document with metadata, message, file summary, and patch. With
path operands the patch is limited to matching files. Ref scope flags are
rejected.

### `compare`

`phig compare [BASE] [HEAD] [-- PATH...]`

Compares `BASE` to `HEAD` using the configured `compare.mode`, which defaults
to `merge-base` and may be `exact`.

When `BASE` is omitted, phig uses `compare.preferred_base` if configured.
Otherwise it uses the current branch's upstream, then a local `main` or
`master` branch that is not checked out, then the first other local branch. If
no base exists, the command exits 5 with `could not find a base branch: no
local comparison base is available`. `HEAD` defaults to `HEAD`.

### `diff`

`phig diff LEFT RIGHT [-- PATH...]`

Compares two exact revision endpoints (`mode = exact`). Both `LEFT` and `RIGHT`
are required; one argument is a usage error.

### `refs`

`phig refs` (alias `phig branches`)

Lists local branches, remote-tracking branches, tags, and the stash ref from
`git for-each-ref`. Takes no positional arguments. `Enter` on a ref opens its
history and keeps the previous history on the trail.

### `status`

`phig status` (alias `phig changes`)

Shows role-grouped working-tree and index status from `git status
--porcelain=v2 -z --branch`. Takes no positional arguments. In a bare
repository the interactive command exits 4 because there is no working tree.

### `tree`

`phig tree [REV] [-- PATH]` (alias `phig files`)

Lists a revision's tree, directories first and then files sorted
case-insensitively. At most one path after `--` is accepted. A directory opens
the Files tab at that directory; a file opens the file document at that path.

### `blame`

`phig blame [REV] -- PATH`

Requires exactly one path after `--`; zero or more than one path exits 2. Opens
a blame document for that path at `REV` (default `HEAD`).

### `stash`

`phig stash` (alias `phig stashes`)

Lists stash entries from `git stash list` and opens their patches. Takes no
positional arguments.

### `config`

```text
phig config path
phig config init [--force]
phig config check
```

- `path` prints the effective configuration path: the explicit `--config`/
  `PHIG_CONFIG` path when one is set, otherwise the XDG default.
- `init` creates parent directories and writes the documented default file
  atomically. It refuses to overwrite an existing file with exit 2 unless
  `--force` is given. It prints the written path. With `--config PATH` it writes
  to `PATH`. Combining `init` with `--no-config` exits 4.
- `check` parses and validates the effective configuration and prints
  `configuration is valid: <path>` or `configuration is valid: built-in
  defaults`. A syntax, type, unknown-field, enum, color, key, or version error
  exits 2 with file and line information. A missing explicit `--config` or
  `PHIG_CONFIG` file exits 2.

### `snapshot`

`phig snapshot [--format json] [--offset N] TARGET [ARGS...]`

Writes exactly one compact UTF-8 JSON object and a newline to stdout. No
terminal is required. `--format` and `--offset` may appear anywhere within the
`snapshot` arguments.

| Target | Arguments |
| --- | --- |
| `log` | `[REV] [-- PATH...]`, accepts ref scope flags |
| `show` | `[REV] [-- PATH...]` |
| `compare` | `[BASE] [HEAD] [-- PATH...]` |
| `diff` | `LEFT RIGHT [-- PATH...]` |
| `refs` | none |
| `status` | none |
| `tree` | `[REV] [-- PATH]` |
| `blame` | `[REV] -- PATH` |
| `stash` | none |

`--format` accepts only `json`; `--offset` accepts a non-negative whole number.
Nonzero offsets page `log`, `refs`, `status`, `tree`, `blame`, and `stash`. They
are rejected with exit 2 for the singleton targets `show`, `compare`, and
`diff`. A target page size comes from `limits.snapshot_items`.

The envelope is `{"protocol":"phig/1","kind":"snapshot","payload":{...}}`.
See [COMPOSABILITY.md](COMPOSABILITY.md) and
[schema/phig-1.schema.json](schema/phig-1.schema.json).

### `select`

`phig select --kind KIND [--format json|oid] [--base BASE] [REV] [-- PATH...]`

Opens the interactive browser on `/dev/tty` and writes one accepted result to
stdout.

- `--kind KIND` is required: `commit`, `ref`, `file`, `hunk`, `line`, or
  `compare`.
- `--format` is `json` (default) or `oid`.
- `--base BASE` sets the base for `--kind compare`.
- `REV` defaults to `HEAD`. Path operands follow `--`. `line` requires exactly
  one path after `--`; zero or several exit 2.
- `commit` starts on history; `ref` on Branches; `file` and `hunk` on the
  commit's diff; `line` on the path's blame; `compare` on a comparison.
- `Enter` accepts the target under the cursor when one is available; otherwise
  a notice explains what to move to. `q` cancels immediately with exit 1 and
  empty stdout. `Esc` goes back within the view first (for example closing a
  document opened by `--kind file`, or returning from the Branches tab to
  History) and cancels with exit 1 once the history list is at its root. A
  successful selection exits 0.
- `--format json` writes one compact `phig/1` selection envelope plus newline.
  `--format oid` writes the selected full object ID plus newline, or exits 4
  with a notice if the selection has no object ID.
- Without a controlling terminal the command exits 4.

### `completions`

`phig completions SHELL`

Writes a completion script to stdout for `bash`, `zsh`, `fish`, `elvish`, or
`powershell`. Any other shell exits 2.

### `manpage`

`phig manpage [--output-dir DIR]`

Without `--output-dir`, writes the `phig(1)` roff page to stdout. With
`--output-dir DIR`, creates `DIR` and writes `phig.1` plus every subcommand page
(`phig-log.1`, `phig-snapshot-log.1`, and so on). A write failure exits 70.

### `update`

`phig update [--check]`

Uses the network only when invoked. Both forms require `curl`.

- `--check` queries GitHub's latest release and prints either
  `phig <current> is current` or the latest version, current version, and a
  prompt to run `phig update`. It changes nothing.
- `update` does nothing when the current version is current or newer. When a
  newer release exists, it delegates to `brew upgrade phig` if `brew --prefix
  phig` resolves to the running executable; otherwise it downloads the exact
  version-tagged `phig-cli-installer.sh`, stages it in a private `0700`
  directory beside the executable, verifies the candidate's `version --json`
  equals the tag, syncs, backs up with a hard link, replaces the executable, and
  verifies again. A failed post-install check restores the previous executable;
  a failed rollback leaves a private directory marked `ROLLBACK_REQUIRED`.
- Success prints `updated phig <previous> to <installed> with <method>`. Any
  update failure exits 6 with an `update unavailable:` diagnostic on stderr.

### `version`

`phig version [--json]`

Writes `phig 2.0.0` and a newline, or with `--json` writes
`{"protocol":"phig/1","kind":"version","payload":{"gitMinimum":"2.45.1","version":"2.0.0"}}`
plus a newline.

### `help`

`phig help [COMMAND...]`

With no words, prints the one-screen overview. With a command or command path
(`log`, `snapshot log`, `config init`, or an alias such as `branches`), prints
that command's help to stdout and exits 0. An unknown topic exits 2 with a
suggestion when one is close.

## Interactive keys

The sheet opened by `?` and the palette opened by `:` show the effective labels
after `[keys]` overrides. The table below lists the built-in bindings.

### Move and open

| Keys | Config action | Effect |
| --- | --- | --- |
| `j`, `Down` | `move-down` | Next item or line. |
| `k`, `Up` | `move-up` | Previous item or line. |
| `Space`, `PgDn`, `Ctrl+D`, `Ctrl+F` | `page-down` | Page down. |
| `PgUp`, `Ctrl+U`, `Ctrl+B` | `page-up` | Page up. |
| `g`, `Home` | `first` | First item or top of document. |
| `G`, `End` | `last` | Last loaded item or bottom of document. |
| `J` | `next-commit` | Next list item while keeping the open document. |
| `K` | `previous-commit` | Previous list item while keeping the open document. |
| `Enter`, `Right`, `l` | `open` | Open the selected item or activate the document row. |
| `Esc`, `Left`, `h`, `Backspace` | `back` | Close the innermost open thing or go back. |
| `p` | `toggle-preview` | Peek at the selection as a document, or close open documents. |
| `Tab`, `Shift+Tab` | `toggle-focus` | Switch between the list and the open document. |
| `F` | `toggle-diff-fullscreen` | Give the open document full width; with nothing open, open the selection full width. |
| `o` | `open-file` | Open the whole file at the current line. |
| `b` | `view-blame` | Open blame for the target file. |
| `H` | `file-history` | Walk the history of the target file. |
| `q` | `quit` | Close open documents and the history trail, then quit; on a tab or directory with neither, quit immediately. |

`Right` and `l` behave as `open` only on a file row while a document has focus;
on other document rows they do nothing. In a changed-file tree, `Left`/`h`
folds an open directory or goes to its parent and `Right`/`l` unfolds a
directory or opens a file.

### Views

| Keys | Config action | Effect |
| --- | --- | --- |
| `1`, `m` | `view-log` | History tab. |
| `2`, `r` | `view-refs` | Branches and tags tab. |
| `3`, `s` | `view-status` | Working changes tab. |
| `4`, `t` | `view-tree` | Files tab. |
| `5`, `z` | `view-stash` | Stashes tab. |

### Diff and documents

| Keys | Config action | Effect |
| --- | --- | --- |
| `}`, `)` | `next-file` | Next changed file. |
| `{`, `(` | `previous-file` | Previous changed file. |
| `]` | `next-hunk` | Next change. |
| `[` | `previous-hunk` | Previous change. |
| `f` | `file-picker` | With a diff open, jump to a changed file. Otherwise find any file in the revision on screen. |
| `T` | `toggle-diff-tree` | Show or hide the changed-file tree. |
| `a` | `fold` | Fold or unfold the file or tree node at the cursor. |
| `-` | `diff-tree-collapse-all` | Fold everything. |
| `+`, `=` | `diff-tree-expand-all` | Unfold everything. |
| `S`, `\|` | `toggle-diff-style` | Toggle side-by-side patches. |
| `w` | `toggle-diff-context` | Hide or show unchanged lines. |
| `W` | `toggle-wrap` | Wrap or clip long patch, source, and blame lines. |
| `d` | `toggle-status-diff` | Cycle unstaged, staged, and combined patches for a working change. |
| `P` | `next-parent` | Diff a merge commit against its next parent. |

### Find, compare, and other

| Keys | Config action | Effect |
| --- | --- | --- |
| `/` | `search` | Search the focused list or document. |
| `n` | `next-match` | Next search match. |
| `N` | `previous-match` | Previous search match. |
| `:`, `Ctrl+P` | `palette` | Find any command. |
| `c` | `compare` | Compare the marked base to the current item, or choose a base. |
| `v` | `mark` | Mark the current commit or ref as a comparison base. |
| `x` | `swap-compare` | Swap the two sides of a comparison. |
| `M` | `toggle-compare-mode` | Toggle merge-base and exact comparison. |
| `y` | `copy-selection` | Copy the current commit ID or path with OSC 52. |
| `R`, `F5` | `refresh` | Reload the current list and document from Git. |
| `Ctrl+L` | `redraw` | Redraw the screen. |
| `?` | `help` | Open the key sheet. |

### Fixed keys

These keys are handled by overlays and are not configurable:

| Context | Keys | Effect |
| --- | --- | --- |
| Anywhere | `Ctrl+C` | Interrupt the process; exits 130 and restores the terminal. |
| Search prompt | printable keys, `Backspace`, `Ctrl+U`, `Ctrl+W`, paste | Edit the query. |
| Search prompt | `Up`, `Down` | Previous/next match. |
| Search prompt | `Enter` | Keep the query and close the prompt. |
| Search prompt | `Esc` | Clear the query and restore the previous position. |
| Picker | printable keys, `Backspace`, `Ctrl+U`, `Ctrl+W`, paste | Edit the query. |
| Picker | `Down`, `Tab`, `Ctrl+N`, `Ctrl+J` | Next choice. |
| Picker | `Up`, `Shift+Tab`, `Ctrl+P`, `Ctrl+K` | Previous choice. |
| Picker | `PageDown`, `PageUp` | Move ten choices. |
| Picker | `Enter` | Choose the highlighted entry. |
| Picker | `Esc` | Close the picker. |
| Help sheet | `Up`, `Down`, `PageUp`, `PageDown` | Scroll the sheet. |
| Help sheet | `Esc`, `Back`, `Quit` | Close the sheet. |
| Help sheet | any other bound key | Close the sheet and run that action. |
| Help sheet | unbound key | Leave the sheet open. |

### Key names in `[keys]`

A key name is one character, or one of these named keys:

`enter`, `esc` or `escape`, `tab`, `backtab`, `backspace`, `space`, `up`,
`down`, `left`, `right`, `pageup`, `pagedown`, `home`, `end`, and `f1` through
`f35`.

Prefix a key with `ctrl+`, `control+`, `alt+`, or `shift+` to require modifiers.
Names and modifiers are case-insensitive; letter keys are case-sensitive (`g`
and `G` are different keys). Repeating a modifier, using an unknown modifier,
or naming an unknown key is an error. `ctrl+c` is reserved for interrupt and
cannot be bound. See [configuration.md](configuration.md) for `[keys]` override
rules.

## Environment

| Variable | Effect |
| --- | --- |
| `PHIG_CONFIG` | Configuration file to load when `--config` is not given. `--no-config` overrides it. |
| `XDG_CONFIG_HOME` | Base of the default configuration path: `$XDG_CONFIG_HOME/phig/config.toml`. |
| `HOME` | Used as `$HOME/.config/phig/config.toml` when `XDG_CONFIG_HOME` is unset or empty. |
| `NO_COLOR` | Non-empty value forces monochrome when `ui.color = "auto"`. |
| `TERM`, `COLORTERM` | Terminal capability inputs for color depth, glyph set, and `TERM=dumb`. |

## Exit codes

| Code | Meaning |
| ---: | --- |
| 0 | Success, or an accepted selection. |
| 1 | Clean cancellation or no selection (`phig select` cancelled). |
| 2 | Invalid command line, unknown or missing arguments, unknown bare word, invalid configuration, invalid help topic, or a nonzero snapshot offset on `show`/`compare`/`diff`. |
| 3 | Repository unavailable: the path exists but is not a Git repository. |
| 4 | Unsupported Git version or platform (native Windows), interactive use without a controlling terminal, `status` in a bare repository, `config init --no-config`, or an `oid` selection with no object ID. |
| 5 | Git operation failed: bad revision, missing or unusable repository path, Git error, parse failure, timeout, or oversized output. |
| 6 | Update check, package-manager, download, verification, or installer failed. |
| 70 | Internal failure, terminal invariant failure, or failure writing command output/manual pages. |
| 128+N | Terminated by signal N when representable; `Ctrl-C` exits 130 and `SIGTERM` exits 143. |

Errors from the command line or configuration print a diagnostic to stderr and
leave stdout empty. Human diagnostics never appear on stdout in machine modes.
