# Security model

Phig treats repositories, Git configuration, and terminal content as untrusted
inputs. It is read-only by design, but reading a repository can still trigger
helpers or inject terminal controls if implemented carelessly.

## Guarantees

- Git is launched with explicit argument vectors, never through a shell. NUL
  bytes in arguments are refused; non-UTF-8 arguments travel through
  `xargs -0 --` to preserve raw argv without shell parsing.
- Normal browsing performs no network access. Only `phig update --check` and
  `phig update` use the network, and only when explicitly invoked.
- Every Git child runs with:
  - `--no-pager`, `--literal-pathspecs`, and overrides for
    `color.ui=false`, `core.pager=cat`, `core.fsmonitor=false`,
    `core.quotePath=false`, deterministic diff prefixes, `diff.external=`,
    `diff.trustExitCode=false`, `log.showSignature=false`, and
    `fetch.writeCommitGraph=false`;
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
- Phig does not override Git's `safe.directory` checks. If Git refuses a
  repository, phig reports the failure.
- Repository text, ANSI/OSC escapes, C0/C1 controls, DEL, bidirectional
  formatting controls, and malformed UTF-8 are escaped by the visible-text
  helpers before rendering (`\n`, `\r`, `\t`, `\e`, `\u{...}`, `\xHH`).
  Git color is disabled, and phig applies its own patch and diff styles.
- Working-tree file reads reject absolute paths, paths escaping the repository
  through `..` or symlinks, and non-regular files. Reads are bounded by
  `limits.blob_bytes`.
- Captured stdout and stderr, patch bytes, blob bytes, history pages, and child
  lifetimes are bounded. Each Git child has a deadline (30 seconds by default)
  and is aborted on timeout, cancellation, or output overflow. Stderr retention
  is capped at a 64 KiB tail.
- Machine stdout contains only the documented payload: one compact `phig/1`
  JSON object per snapshot or selection, or one object ID for
  `select --format oid`. Terminal rendering never shares stdout with a machine
  result because `select` uses `/dev/tty` for its interface.
- Directories created for update staging are private (`0700`), files are
  created with restrictive modes, and replacements are atomic.
- The shell installer verifies a published SHA-256 sidecar before extraction and
  installs atomically. Release archives also have GitHub build-provenance
  attestations that can be verified independently.

## Explicitly trusted actions

Phig does not open an external editor and does not enable external diff drivers
or textconv filters. `phig update --check` contacts GitHub only when invoked;
`phig update` may run `brew upgrade phig` for a Homebrew-owned installation, or
download a version-tagged `phig-cli-installer.sh` over TLS into a private
staging directory beside the current executable. Non-Homebrew updates verify
the exact tag, run the installer into the staging directory, verify the staged
and replaced executable with `version --json`, sync the file and directory,
and keep `previous-phig` as a hard-link backup until post-install verification
passes. A failed verification restores the backup; if restoration also fails,
the private staging directory is preserved with `ROLLBACK_REQUIRED` and
`previous-phig`.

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
