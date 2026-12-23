# Composability contract

Phig composes as a conventional local process. It needs no phux, multiplexer,
agent runtime, daemon, or network service.

## Modes

```text
phig
phig log [REV] [-- PATH...]
phig show [REV] [-- PATH...]
phig compare [BASE] [HEAD] [-- PATH...]
phig diff LEFT RIGHT [-- PATH...]
phig refs
phig status
phig tree [REV] [-- PATH]
phig blame [REV] -- PATH
phig stash
phig config path|init|check
phig select --kind commit|ref|file|hunk|line|compare [--format json|oid] [--base BASE] [REV] [-- PATH...]
phig snapshot [--format json] [--offset N] TARGET [ARGS...]
phig completions SHELL
phig manpage [--output-dir DIR]
phig update [--check]
phig version [--json]
phig help [COMMAND...]
```

Bare `phig` is identical to `phig log HEAD`. UI and machine modes are explicit;
phig never changes mode merely because stdout is redirected.

## Streams

| Mode | stdin | stdout | stderr |
| --- | --- | --- | --- |
| interactive UI | terminal input | terminal rendering on the controlling terminal | fatal diagnostics before or after the UI |
| `select` | unused | exactly one selection result | diagnostics |
| `snapshot` | unused | exactly one compact JSON object plus LF | diagnostics |
| `version --json` | unused | exactly one compact JSON object plus LF | diagnostics |
| `version`, `help` | unused | text | diagnostics |
| `config path\|init\|check` | unused | path, written path, or validation line | diagnostics |
| `completions`, `manpage` | unused | generated script or roff | diagnostics |
| `update --check` | unused | one status line | diagnostics |
| `update` | unused | installer or package-manager output and final status | diagnostics |

Machine result modes (`snapshot`, the accepted result of `select`,
`version --json`, completions, and manual pages) never prompt, invoke a
pager or editor, emit ANSI terminal sequences on stdout, perform network access,
or execute repository-controlled helpers. A failure before a result leaves
stdout empty. Diagnostics go to stderr. `phig select` runs its interface on
`/dev/tty`, so its stdout is clean for command substitution. `phig update` uses
the network only when explicitly invoked.

## `phig/1` JSON

The `phig/1` protocol and envelope layouts are unchanged from phig 1. The
envelope shape is:

```json
{"protocol":"phig/1","kind":"selection","payload":{}}
```

The three kinds are `snapshot`, `selection`, and `version`. Output is one
compact UTF-8 object followed by a newline. Consumers must ignore unknown
fields. Breaking changes require a new protocol identifier. The checked-in
schema is [`schema/phig-1.schema.json`](schema/phig-1.schema.json), and the
encoder tests in `src/protocol_tests.blood` compare captured phig 1 fixtures
byte for byte.

Common value forms:

- **Object ID**: `{"algorithm":"sha1"|"sha256"|"unknown","hex":"..."}`.
  `hex` is lowercase. SHA-1 is 40 digits, SHA-256 is 64 digits.
- **Path**: `{"bytesBase64":"...","display":"..."}`. `bytesBase64` is the
  authoritative raw path bytes; `display` is a safe display string and is never
  authoritative identity.
- **Nullable OID**: an object ID or `null`.

### Snapshot payload

```json
{
  "repository": {
    "root": {"bytesBase64": "...", "display": "..."},
    "generation": null,
    "objectFormat": "sha1"
  },
  "target": "status",
  "request": {},
  "offset": 0,
  "data": {},
  "truncated": false,
  "continuation": null
}
```

- `repository` names the repository root, the current `HEAD` generation if
  known, and the object format (`sha1`, `sha256`, or `unknown`).
- `target` is `log`, `show`, `compare`, `diff`, `refs`, `status`, `tree`,
  `blame`, or `stash`.
- `request` repeats the target's arguments in normalized form: paths,
  revision, scope flags, base/head/mode, or left/right.
- `offset` is the starting item offset. `data` carries the typed snapshot
  records for the requested page. `truncated` is true when patch or blob bytes
  were cut off, or when a paged target has more items. `continuation` is the
  next item offset, or `null` when the snapshot is complete.
- `phig snapshot` accepts `--format json` (the only format) and `--offset N`
  anywhere in its arguments. Nonzero offsets are accepted for `log`, `refs`,
  `status`, `tree`, `blame`, and `stash`, and rejected with exit 2 for the
  singleton targets `show`, `compare`, and `diff`.
- Page size is `limits.snapshot_items`.

### Selection payload

```json
{
  "repository": {"bytesBase64": "...", "display": "..."},
  "generation": null,
  "kind": "commit",
  "oid": {"algorithm": "sha1", "hex": "..."},
  "parent": null
}
```

Selection payloads always include `repository` (the root path), `generation`
(nullable), and `kind`. Optional fields appear only when applicable:

- `oid`, `parent` for commits;
- `oid`, `reference` for refs;
- `oid`, `parent`, `path`, `oldPath` for files;
- `oid`, `parent`, `path`, `oldPath`, `hunk` for hunks, where `hunk` has
  `oldStart`, `oldLines`, `newStart`, `newLines`;
- `oid`, `path`, `sourcePath`, `line` for lines, where `line` has `number` and
  `originalNumber`;
- `oid`, `compare` for comparisons, where `compare` has `mode` (`exact` or
  `merge-base`), `base`, `head`, and `mergeBase`.

`--format oid` writes one full object ID plus LF instead of JSON.

### Version payload

```json
{"protocol":"phig/1","kind":"version","payload":{"gitMinimum":"2.45.1","version":"2.0.0"}}
```

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Success |
| `1` | Clean cancellation or no selection |
| `2` | Invalid command line, input, help topic, or configuration |
| `3` | Repository unavailable |
| `4` | Unsupported capability or context, including no controlling terminal |
| `5` | Git operation failed |
| `6` | Update check, package manager, download, verification, or installer failed |
| `70` | Internal invariant failure or output write failure |
| `128+N` | Terminated by signal where representable |

A failure before a machine result leaves stdout empty. Diagnostics are
human-readable on stderr.

## Multiplexers and scrollback

`--no-alt-screen` (or `ui.alternate_screen = false`) renders on the normal
screen and keeps output in scrollback; it also disables mouse capture. Phig
responds to resize, interrupt (`Ctrl-C`, exit 130), and termination signals
(`128+N`, for example `SIGTERM` gives 143) and restores terminal state on every
exit path. It does not require or read any `PHUX_*` variables, so a phux pane,
tmux pane, or ordinary terminal can launch, resize, signal, or close it as a
normal foreground process.

## Stability

The `phig/1` envelopes, command names and options, exit codes, and semantic
action names used by `[keys]` are the compatibility contract within the 2.x
series. Interactive layout and default key bindings may change between major
versions while keeping documented commands and semantic actions available.
Breaking automation changes require a new major version or a new protocol
identifier.
