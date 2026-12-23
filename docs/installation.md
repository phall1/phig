# Installation and updates

## Requirements

- Linux x86-64 or arm64 with glibc. Release archives are built on Ubuntu 24.04.
- macOS 15 or newer on Apple silicon or Intel.
- Git 2.45.1 or newer.

Building from source needs Clang 16+, `git`, `curl`, `tar`, and
[`just`](https://github.com/casey/just). `just setup` builds the pinned Blood
compiler from `blood.rev`; the first build takes several minutes and is cached.
`just lint-shell` also needs ShellCheck.

## Homebrew

```sh
brew install phall1/tap/phig
phig version
```

Homebrew owns this installation. Upgrade or remove it with `brew upgrade phig`
and `brew uninstall phig`. `phig update` runs `brew upgrade phig` only when
`brew --prefix phig` canonicalizes to the formula's `bin/phig`, and only when
that file is the running executable. After the upgrade it checks that
`version --json` reports the expected version.

## Shell installer

```sh
curl --proto '=https' --tlsv1.2 -LsSf \
  https://raw.githubusercontent.com/phall1/phig/main/install.sh | sh
```

For an auditable install, download `install.sh` first and run it with an
explicit version and prefix:

```sh
PHIG_VERSION=2.0.0 sh install.sh --prefix "$HOME/.local" --yes
```

`PHIG_VERSION` defaults to `latest` and also accepts an explicit semantic
version such as `2.0.0` or `v2.0.0`. The installer validates the version,
downloads `phig-cli-<target>.tar.xz` and its `.sha256` sidecar over TLS, verifies
the SHA-256 checksum, extracts only `phig`, and atomically replaces
`$install_dir/phig`. `--prefix DIR` installs into `DIR/bin`. Without `--prefix`,
the installer uses its built-in user bin directory; pass `--prefix` when you
want a fixed destination. `--yes` is accepted for non-interactive scripts; the
installer never prompts. It never uses sudo and is safe to rerun to update.
`install.sh --help` has no side effects.

The installer refuses platforms without a prebuilt archive (Linux x86-64,
Linux arm64, macOS arm64, and macOS x86-64 are recognized) and supports
`PHIG_CLI_DOWNLOAD_URL` to point at another HTTPS or `file://` download base.

To uninstall, remove the installed binary reported by `command -v phig`.

## Build from source

```sh
just setup     # build the pinned Blood compiler and print its wrapper
just build     # target/release/phig
just check     # pins, Blood check, lint, unit tests
just install   # install into ~/.local/bin (or: just install prefix=/usr/local)
```

Without `just`, the compiler wrapper can be called directly:

```sh
B=$(scripts/toolchain.sh)
"$B" check
"$B" lint
"$B" test
"$B" build phig.main -o target/release/phig
```

`just e2e` runs the separate real-terminal package in `tests/e2e`; set
`PHIG_BIN` to the binary under test:

```sh
PHIG_BIN="$PWD/target/release/phig" just e2e
```

`just bench` measures startup-to-first-frame and `snapshot` timings for the
built binary. Add another binary to compare against with
`just bench --binary baseline=/path/to/other/phig`. See
[performance.md](performance.md) for the method and a measured comparison.

## Explicit updates

Normal browsing is offline. Only these commands use the network:

```sh
phig update --check
phig update
```

Both require `curl`. `--check` queries GitHub's latest release through `curl`,
requires a `v<semver>` tag, compares versions, and changes nothing. `update`
does nothing when the current version is current or newer. For a newer release:

- A Homebrew-owned executable delegates to `brew upgrade phig` and verifies the
  installed version.
- Any other executable downloads the exact version-tagged
  `phig-cli-installer.sh` into a private `0700` staging directory beside the
  current executable, runs it with a flat unmanaged install destination,
  verifies the candidate's `version --json` matches the selected tag exactly,
  syncs the file and directory, hard-links `previous-phig` as a backup,
  atomically renames the candidate over the current executable, and verifies
  again.
- A failed post-install check restores the previous executable from the backup.
  If rollback itself fails, the private staging directory is preserved with a
  `ROLLBACK_REQUIRED` marker and `previous-phig`.

Normal exits remove staging immediately. A hard interruption can leave only a
private `.phig-update-*` directory, and the old binary is never replaced before
the candidate verifies. Later updates remove owned `0700` staging directories
older than 24 hours; marked recovery directories and non-private lookalikes are
left alone. Failures exit 6 without reporting success. Phig never updates itself
in the background.

## Independent verification

Every release publishes per-archive `.sha256` files, a unified `sha256.sum`,
and GitHub artifact attestations:

```sh
sha256sum --check phig-cli-x86_64-unknown-linux-gnu.tar.xz.sha256
# macOS: shasum -a 256 -c phig-cli-aarch64-apple-darwin.tar.xz.sha256
gh attestation verify phig-cli-aarch64-apple-darwin.tar.xz --repo phall1/phig
```

The checksum sidecar comes from the same release authority as the archive, so
it protects transport integrity. Attestations tie an artifact to the public
GitHub Actions build identity and are verified separately.

## Completions and manuals

Generate them from the installed binary:

```sh
phig completions bash > ~/.local/share/bash-completion/completions/phig
phig completions zsh > ~/.zfunc/_phig
phig completions fish > ~/.config/fish/completions/phig.fish
phig completions elvish > phig.elv
phig completions powershell > phig.ps1
phig manpage > phig.1
```

Release assets also include `phig-cli-completions.tar.xz` (bash, zsh, fish) and
`phig-cli-manpages.tar.xz`, generated by the released binary.
