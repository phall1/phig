# Product contract

Phig is a read-only terminal Git history and diff browser. It opens on the
history list, opens commits and other inspection documents on demand, and
treats the installed Git as the authority for repository data.

## Product boundary

Phig inspects repositories. It does not change them.

- No staging, committing, checkout, reset, rebase, merge, push, fetch, or
  conflict resolution.
- No hosted-service pull request, issue, or review API.
- No embedded agent, chat, model provider, or generated summary.
- No daemon, database, semantic index, or background network access.
- No plugins, embedded scripting language, or tig configuration compatibility.

Commands that never mutate a repository may be added when they support
inspection. Any mutation command requires a separate design covering authority,
recovery, and conflicts before implementation.

The explicit exceptions to offline observation are `phig update --check` and
`phig update`, which use the network only when invoked. `y` sends a clipboard
sequence to the terminal when clipboard support is enabled. Opening a repository
never triggers either action.

## Interaction contract

- Startup shows only the history list. Nothing opens until the reader asks for
  it.
- Every document is one list of rows with one cursor. Commit, comparison,
  working changes, file, and blame share the same navigation, search, and
  scrolling model.
- At 120 columns and wider, a document opened from a list can sit beside that
  list. Narrower terminals show one pane at a time, and `Tab` switches panes.
- A working tree with changes adds an `Uncommitted changes` row at the top of
  history, with the changed-file count.
- One header tab strip covers History, Branches, Working changes, Files, and
  Stashes (`1` through `5`). Opening a ref replaces the history walk and keeps a
  trail for `Esc` and `q`.
- `phig select` reserves stdout for one selected result and runs its interface
  on `/dev/tty`. Cancellation exits 1 with empty stdout.
- Keyboard actions are named semantic actions. Users can remap them in
  configuration without changing the application model.

## Machine interface

- `phig snapshot` emits one compact `phig/1` JSON snapshot per invocation.
- `phig select` emits one `phig/1` selection or one object ID.
- `phig version --json` emits the `phig/1` version envelope.
- Envelopes, exit codes, and stream rules are specified in
  [COMPOSABILITY.md](COMPOSABILITY.md) and
  [schema/phig-1.schema.json](schema/phig-1.schema.json).

Machine output stays byte-clean: JSON and object IDs go to stdout, and
diagnostics go to stderr. Machine modes do not infer themselves from redirected
stdout.

## Supported environments

- Linux x86-64 (x86-64-v3) and arm64 with glibc; release archives are built on
  Ubuntu 24.04.
- macOS 15 or newer on Apple silicon and Intel.
- Git 2.45.1 or newer. This minimum is required for `GIT_NO_LAZY_FETCH=1`.
- Terminals with standard ANSI escape support. Truecolor is optional, and no
  patched or Nerd Font is required.

Native Windows is unsupported. Phig rejects it during repository discovery and
tells the user to run under WSL rather than converting path bytes lossily.

Building from source requires Clang 16+, `git`, `curl`, `tar`, and `just`.

## Non-goals

- A visual or feature-equivalent clone of tig, lazygit, or a web forge.
- A permanent multi-pane dashboard. Lists and documents are alternate views
  with on-demand detail.
- Editing, applying, or dropping stashes, or manipulating the index through
  interactive hunks.
- Configuring repository-controlled programs such as external diff drivers,
  textconv filters, pagers, or hooks. These stay disabled for inspection.
- Claiming Git semantics that phig does not implement. Comparisons show whether
  they use the merge base or exact endpoints, and Git performs the diff.

## Success test

A new user can install phig, enter a repository, see history, open a commit and
read its diff, compare a branch to its base, discover keys and commands through
`?` and `:`, emit a selection for another program, and leave the terminal
restored on every exit path.
