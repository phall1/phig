# Security model

Phig treats repositories, Git configuration, and terminal content as untrusted
inputs. It is read-only by design, but reading a repository can still trigger
helpers or inject terminal controls if implemented carelessly.

## Guarantees

- Git is launched with explicit argument vectors, never through a shell. NUL
  bytes in arguments are refused. Raw OS bytes (non-UTF-8 paths and `-C`
  directories) are passed through Blood's raw `RawCommand` argv directly; no
  `xargs` or shell is involved.
- Normal browsing performs no network access. Only `phig update --check` and
  `phig update` use the network, and only when explicitly invoked.
- Repository configuration is treated as untrusted. Discovery first checks the
  repository-local and worktree config files; when they may define a filter or
  an include, it makes one bounded `git config --show-scope -z --get-regexp` call covering
  `filter.*.{clean,smudge,process,required}` (including included files). Any key
  defined in `local` or `worktree` scope is neutralised on every later Git call
  through `-c`: when a system or global value exists (for example Git LFS),
  that trusted value is restored so the global command wins; otherwise the key
  is set empty. Repository-local or worktree `filter.lfs.*` installs are
  therefore ignored: status and diffs see raw files and LFS pointer text, while
  a global/system LFS install continues to work. A config read that cannot be
  completed fails closed rather than running status or a diff.
- Submodule worktree inspection is disabled (`git status --ignore-submodules=dirty`),
  so a submodule's own untrusted `.git/config` cannot launch filters through
  the superproject's status call. Status still reports submodule commit changes.
- Every Git child runs with:
  - `--no-pager`, `--literal-pathspecs`, and overrides for
    `color.ui=false`, `core.pager=cat`, `core.fsmonitor=false`,
    `core.hooksPath=/dev/null`, `core.quotePath=false`, deterministic diff
    prefixes, `diff.external=`, `diff.trustExitCode=false`,
    `log.showSignature=false`, and `fetch.writeCommitGraph=false`;
  - a cleaned environment that removes `GIT_DIR`, `GIT_WORK_TREE`,
    `GIT_INDEX_FILE`, object directory overrides, config injection variables,
    and pathspec override variables, and sets `GIT_PAGER=cat`, `PAGER=cat`,
    `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `GIT_NO_LAZY_FETCH=1`,
    `GIT_LITERAL_PATHSPECS=1`, `GIT_NO_REPLACE_OBJECTS=1`, `GIT_EXTERNAL_DIFF=`,
    and `LC_ALL=C`.
- Diff commands add `--no-ext-diff`, `--no-textconv`, `--color=never`,
  `--find-renames`, explicit `--unified`, `--diff-algorithm`, and configured
  whitespace flags. Blame uses `blame --line-porcelain --root --no-textconv`.
  Log, show, and diff endpoints pass revisions after `--end-of-options` and
  literal paths after `--`.
- Git calls in phig do not reach network or mutation-only config hooks:
  `core.sshCommand`, credential helpers, `uploadpack.*`, and remote URLs are
  unused because there is no network operation; merge drivers only run during a
  merge; `gpg.program` is not invoked because `log.showSignature=false` and no
  signature verification flag is passed; `core.alternateRefsCommand` is not
  reached by the ref/history commands phig runs; partial-clone promisor fetches
  are disabled by `GIT_NO_LAZY_FETCH=1`. `core.hooksPath`, `core.fsmonitor`,
  filters, and diff commands are covered by the overrides above.
- Phig does not override Git's `safe.directory` checks. If Git refuses a
  repository, phig reports the failure.
- Repository text, ANSI/OSC escapes, C0/C1 controls, DEL, bidirectional
  formatting controls, and malformed UTF-8 are escaped by the visible-text
  helpers before rendering (`\n`, `\r`, `\t`, `\e`, `\u{...}`, `\xHH`).
  Git color is disabled, and phig applies its own patch and diff styles.
- Working-tree file reads walk from the repository root directory descriptor
  component by component with no-follow, never following a symbolic link in an
  intermediate position. A final symlink is resolved by hand beneath the root
  (absolute and `..` targets cannot escape), and non-regular files are refused.
  Non-UTF-8 repository roots and file names are handled as bytes. Reads are
  bounded by `limits.blob_bytes`.
- Captured stdout and stderr, patch bytes, blob bytes, history pages, and child
  lifetimes are bounded. Each Git child has a deadline (30 seconds by default)
  and is aborted on timeout, cancellation, or output overflow. Stderr retention
  is capped at a 64 KiB tail. Parsed diffs keep at most 262,144 lines and
  65,536 files, truncating at a whole line and marking `truncated`; the first
  line index allocation is bounded by the line cap.
- Machine stdout contains only the documented payload: one compact `phig/1`
  JSON object per snapshot or selection, or one object ID for
  `select --format oid`. Terminal rendering never shares stdout with a machine
  result because `select` uses `/dev/tty` for its interface.
- Directories created for update staging are private (`0700`), files are
  created with restrictive modes, and replacements are atomic. `phig config
  init` without `--force` creates the file exclusively and never replaces a
  file that appeared concurrently. The installer creates its temporary copy in
  the install directory exclusively with an unpredictable `mktemp` name.
- The shell installer verifies a published SHA-256 sidecar before extraction and
  installs atomically. Release archives also have GitHub build-provenance
  attestations that can be verified independently. `phig update` clears
  `PHIG_CLI_DOWNLOAD_URL` from the installer's environment and verifies the
  installer's published `.sha256` sidecar when the release provides one;
  release workflows validate tags with the same strict SemVer rules as
  `install.sh`, never accepting leading `-` or `@`.

## Explicitly trusted actions

Phig does not open an external editor and does not enable external diff drivers
or textconv filters. `phig update --check` contacts GitHub only when invoked;
`phig update` may run `brew upgrade phig` for a Homebrew-owned installation, or
download a version-tagged `phig-cli-installer.sh` over TLS into a private
staging directory beside the current executable. Non-Homebrew updates verify
the exact tag and the published installer SHA-256 sidecar when present, run the
installer into the staging directory, verify the staged and replaced executable
with `version --json`, sync the file and directory, and keep `previous-phig` as
a hard-link backup until post-install verification passes. A failed verification
restores the backup; if restoration also fails, the private staging directory is
preserved with `ROLLBACK_REQUIRED` (or its `previous-phig` backup alone) and the
stale-staging scavenger only removes private directories owned by the current
user that contain neither marker nor backup.

The update path trusts GitHub's TLS-delivered installer and the release's
checksum sidecar. Those provide same-authority integrity, not an independent
signature. Verifying GitHub attestations with `gh attestation verify` is a
separate documented user action. None of these actions run from opening a
repository.

Copying with `y` emits a terminal clipboard sequence (OSC 52 or the detected
multiplexer's form) when `ui.clipboard` is enabled. It writes no file and makes
no network request. With clipboard disabled, `y` reports that copying is turned
off.

## Bounds

Default limits come from configuration and are enforced in the Git adapter:
32 MiB for structured Git output, 16 MiB for patches, 8 MiB for blobs, 256
history and snapshot items, and 30 seconds per Git operation. The terminal loop
coalesces at most 128 input or result events, or 4 ms of events, into one frame
and keeps one newest job per slot across three workers.

## Supported boundary

Phig inherits the security of the installed Git executable and operating
system. It does not sandbox Git object parsing. Repositories suspected of
exploiting Git itself should be inspected with an appropriately patched Git and
an external sandbox. Native Windows is unsupported in this release; phig
rejects it during discovery rather than converting path bytes lossily.

## Reporting

Do not open a public issue for an undisclosed vulnerability. Use
[GitHub private vulnerability reporting](https://github.com/phall1/phig/security/advisories/new)
for `phall1/phig`. Include the phig and Git versions, platform, reproduction
repository or fixture, impact, and whether terminal restoration or command
execution is involved.
