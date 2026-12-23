# phig end-to-end tests (Blood)

This directory is its own Blood package (`package.blood`), separate from the `phig`
application package at the repository root. It drives the **real** `phig` binary
through a pseudo-terminal with an emulated screen (`pkg/pty` and `pkg/vt`, pinned to
the same Blood Git revision as the root `package.blood`; see `package.lock`).

## Running

Set `PHIG_BIN` to the binary to exercise. Every test skips (returns early and prints
a notice) when `PHIG_BIN` is unset or empty; run with `--show-output` to see the skip
notice:

```sh
cd tests/e2e

# Compiler pinned for this workspace's Blood sources.
B=/home/phall/.cache/phig-blood/b

$B check
$B pkg lock          # only here, inside tests/e2e
PHIG_BIN=/path/to/phig $B test
PHIG_BIN=/path/to/phig $B test smoke_tests.blood
PHIG_BIN=/path/to/phig $B test history_tests.blood -k 'Ctrl-C'
PHIG_BIN=/path/to/phig $B test --show-output   # show per-test output / skip notices
```

`smoke_tests.blood` is version-neutral (opens, sees a subject, quits, checks terminal
restoration) and passes against the old Rust binary as well:

```sh
PHIG_BIN=/home/phall/.cache/phig-blood/rust-target/release/phig $B test smoke_tests.blood
```

The remaining files target the phig 2 specification and expect a phig 2 binary.

## Layout

| File | What it covers |
| --- | --- |
| `harness.blood` | `Session.open`/`open_env`/`open_captured`, terminal pump & query replies, keys/click/resize, screen access, waits, `wait_exit`, restoration check, `run_cli` |
| `repo.blood` | Git repository fixtures in `std.r#test.TempDir` with fixed identity/dates and `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_CONFIG_NOSYSTEM=1` |
| `smoke_tests.blood` | Version-neutral open / subject / quit / restore |
| `history_tests.blood` | Startup list only, open/close at 140 and 80 columns, dirty first row, J/K commit stepping, hunks/files, S, w, F, f, T, o/b, resize, 20x5, Ctrl-C, SIGTERM |
| `tabs_tests.blood` | Number keys 1-5, branches Enter/Esc (+ mouse click), changes Enter/d, files descend/open/up, stashes |
| `overlay_tests.blood` | `/` search with n/N, `:` palette, `?` help, `c` compare picker |
| `repo_tests.blood` | Unicode subject, rename/binary, empty, bare, detached HEAD, SHA-256, non-UTF-8 path |
| `cli_tests.blood` | `select` oid accept/cancel, `snapshot log`, exit codes 2/3, `--version`, `config path/init/check` |

## Harness notes

- Coordinates are `(x, y)` = column, row, both 0-based. `resize(cols, rows)` takes
  columns first. Timeouts are milliseconds.
- `wait_text` / `wait_any` / `wait_gone` / `wait_changed` poll the emulated screen
  and pump PTY output; terminal queries (`DA1`, cursor position, colours, etc.) are
  answered automatically from `vt.Terminal.drain_events`.
- Failures call `std.test.fail_msg` with the whole current screen and then abort the
  test via a `Failure` error.
- `Session.open_captured` runs the binary through `/bin/sh` with stdout and stderr
  redirected to files while `/dev/tty` stays the pseudo-terminal, so `select` output
  stays byte-clean and separate from the UI stream.
- Default child environment is isolated (`EnvPolicy.Clear`): inherited `PATH` only,
  fake `HOME`/`XDG_CONFIG_HOME`, `TERM=xterm-256color`, `GIT_CONFIG_NOSYSTEM=1`,
  `GIT_CONFIG_GLOBAL=/dev/null`. Tests may override entries; CLI tests do so for
  XDG config paths.

## Fixtures

`Repo` owns a temp directory and runs Git with explicit argv and fixed dates.
Constructors: `Repo.empty`, `Repo.linear`, `Repo.history(n)`, `Repo.search`,
`Repo.fileview`, `Repo.navigation`, `Repo.workspace` (branches + merge + tag +
stash + mixed/unstaged/untracked status), `Repo.dirty` (merge conflict + mixed +
staged-only + unstaged + untracked), `Repo.sha256`, `Repo.detached`, `Repo.bare`,
`Repo.unicode`, `Repo.renamed_binary`, `Repo.non_utf8`.
All commit as author/committer `E2E Author <e2e@example.invalid>`.

## Expected wording / behavior points

These assertions follow the docs and contracts but may need wording confirmation once
phig 2 UI text lands:

- Help sheet shows action labels from `src/actions.blood` (`Move down`,
  `Go to the top`).
- Compare header contains `merge-base` in default merge-base mode.
- Branches view shows ref subjects (so Esc back can be observed via
  `merge side branch`); ref tree labels directories with a trailing `/` (`src/`).
- Stash list renders `stash@{0}` and the stash message; Enter shows the stashed line.
- Blame renders the author column (`E2E Author`).
- Non-UTF-8 path escaping renders the `\x` prefix (e.g. `\xFF`).
- `select --kind commit --format oid` writes the full OID followed by a newline.
- `--version` starts with `phig` and contains a version number.

## Lint note

`blood lint` reports `conditional_assert` on each test because every test returns
early when `PHIG_BIN` is unset. That is deliberate dynamic skipping; other findings
in `tests/e2e` are fixed.
