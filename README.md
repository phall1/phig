# phig

phig is a terminal Git history and diff browser. It is read-only: it runs your
installed Git and shows history, refs, working changes, revision trees, files,
blame, stashes, and comparisons.

[Project and documentation: https://phig.phall.io](https://phig.phall.io)

![phig showing commit history with a commit and its patch open beside the list](assets/phig-demo.svg)

## Install

```sh
brew install phall1/tap/phig
```

Or use the shell installer:

```sh
curl --proto '=https' --tlsv1.2 -LsSf \
  https://raw.githubusercontent.com/phall1/phig/main/install.sh | sh
```

To build from source with the pinned Blood compiler:

```sh
just setup
just build
just install
```

`just setup` builds the compiler pinned by `blood.rev`; the first run takes
several minutes and is cached. `just build` writes `target/release/phig`, and
`just install` copies it to `~/.local/bin`. See
[docs/installation.md](docs/installation.md) for requirements, updates,
verification, and uninstall.

## Quick tour

Run `phig` inside a repository. Startup shows only the history list.

- `j` and `k` move through commits. `Enter` opens the selected commit and its
  diff. `Esc` goes back to the list.
- `1` `2` `3` `4` `5` switch between History, Branches, Working changes, Files,
  and Stashes. `m` `r` `s` `t` `z` are aliases.
- `?` opens the key sheet. `:` opens the command palette.
- At 120 columns and wider, an open commit sits beside the list. Narrower
  terminals show one pane; `Tab` switches between the list and the document.
- `/` searches the focused list or document, and `n` and `N` step through
  matches. `p` peeks at the selected item without leaving the list. `y` copies
  the selected commit ID or path.
- When the working tree is dirty, the first history row is
  `Uncommitted changes` with its changed-file count; `Enter` opens its diff.
- `f` finds any file: type part of its path. With a diff open it jumps between
  the changed files.
- `F` gives the open document full width. `S` toggles side-by-side patches when
  the document has at least 100 columns. `T` opens the changed-file tree.

## Commands

```sh
phig                         # history from HEAD
phig --all                   # every ref in one graph
phig log main                # history of main
phig show HEAD -- src        # one commit and its diff, path-filtered
phig compare main            # merge-base comparison of main with HEAD
phig diff main HEAD -- docs  # exact endpoints
phig refs                    # branches, remotes, tags, and stash
phig status                  # working tree and index changes
phig tree HEAD -- docs       # revision tree
phig blame HEAD -- README.md # line attribution
phig stash                   # stash entries and patches
```

Paths are literal and follow `--`. `phig log` walks HEAD unless you give a
revision or a scope flag (`--all`, `--branches`, `--remotes`, `--tags`). With no
revision, a scope flag walks exactly that scope.

Bare `phig` is `phig log HEAD`. A bare word is read as a revision or
`A..B`/`A...B` range when Git resolves it, and as a path otherwise; remaining
bare words are paths. An unknown bare word is rejected before the browser opens.
See [docs/reference.md](docs/reference.md) for every command, option, key, and
exit code.

## Scripting

`phig snapshot` writes one compact `phig/1` JSON object and exits:

```sh
phig snapshot status | jq .payload.data
phig snapshot --offset 256 log HEAD | jq .
phig version --json
```

`phig select` opens the browser on `/dev/tty` and writes one selected object to
stdout:

```sh
commit="$(phig select --kind commit --format oid)"
```

Press `Enter` to accept, or `q` to cancel with exit 1 and empty stdout. `Esc`
goes back first (closing open documents or leaving another tab) and cancels
when nothing is left to close. The protocol, schema, and streams are described
in [docs/COMPOSABILITY.md](docs/COMPOSABILITY.md) and
[docs/schema/phig-1.schema.json](docs/schema/phig-1.schema.json).

## Configuration

No configuration is required. `phig config init` writes a documented file to
`$XDG_CONFIG_HOME/phig/config.toml`, or `~/.config/phig/config.toml` when
`XDG_CONFIG_HOME` is unset or empty. `phig config path` prints the effective
path and `phig config check` validates the file. `--config PATH` and
`PHIG_CONFIG` load one exact file; `--no-config` ignores all files.

Configuration controls colors, glyphs, dates, mouse capture, clipboard, diff
options, limits, and key overrides. Set `ui.glyphs = "ascii"` on a terminal
without Unicode line art. Phig 1 configuration files still load; see
[docs/configuration.md](docs/configuration.md).

## Build from source

Building needs Clang 16+, `git`, `curl`, `tar`, and
[`just`](https://github.com/casey/just). `scripts/toolchain.sh` builds the Blood
compiler pinned by `blood.rev` and prints its wrapper. Without `just`:

```sh
B=$(scripts/toolchain.sh)
"$B" check
"$B" lint
"$B" test
"$B" build phig.main -o target/release/phig
```

`just check` runs the pin check, `check`, `lint`, and tests. `just build` runs
the build. `PHIG_BIN="$PWD/target/release/phig" just e2e` runs the real-terminal
tests in [tests/e2e](tests/e2e/README.md).

## Documentation

- [Interaction model](docs/UX.md)
- [Command and key reference](docs/reference.md)
- [Configuration](docs/configuration.md)
- [Installation and updates](docs/installation.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Product boundary](docs/PRODUCT.md)
- [Composability and phig/1](docs/COMPOSABILITY.md)
- [Diff review](docs/diff-review.md)
- [Security model](docs/SECURITY.md)
- [Performance](docs/performance.md)
- [Release process](docs/release.md)
- [Changelog](CHANGELOG.md)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report security issues through
[private vulnerability reporting](https://github.com/phall1/phig/security/advisories/new),
not a public issue.

## License

Licensed under either the [Apache License 2.0](LICENSE-APACHE) or
[MIT](LICENSE-MIT), at your option.
