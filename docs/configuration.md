# Configuration

Phig works without configuration. `phig config init` writes the complete
commented file and refuses to overwrite an existing file unless `--force` is
given. The text written is identical to
[`assets/config.example.toml`](../assets/config.example.toml).

## Location and precedence

The default path is `$XDG_CONFIG_HOME/phig/config.toml` when
`XDG_CONFIG_HOME` is non-empty, otherwise `$HOME/.config/phig/config.toml`.
Phig does not substitute a macOS-specific directory for this XDG path.

```sh
phig config path
phig config init
phig config check
phig --config ./project-phig.toml config check
phig --no-config log
```

- `phig config path` prints the effective path. With `--config PATH` or
  `PHIG_CONFIG` it prints that path.
- `phig config init [--force]` creates the file and its parent directories
  atomically, then prints the path. An existing file exits 2 without `--force`.
  `--no-config` is rejected with exit 4 because `init` writes a file.
- `phig config check` validates the effective configuration and prints
  `configuration is valid: <path>` or `configuration is valid: built-in
  defaults`.

Configuration sources, weakest to strongest:

1. built-in defaults
2. the default XDG file
3. `PHIG_CONFIG`
4. `--config PATH`
5. CLI flags

`--config PATH` loads exactly that file and fails when it is missing.
`PHIG_CONFIG` is used when `--config` is absent. `--no-config` overrides both
and ignores every file, using built-in defaults. A missing default file is
silently ignored. `--no-alt-screen` overrides `ui.alternate_screen = true`.

Parsing is strict. Unknown fields or sections, wrong types, unsupported enum
values, invalid colors, duplicate key assignments, invalid key names, unknown
semantic actions, conflicting key bindings, and a version other than `1` exit 2
and name the file and line where possible. To recover from a broken file, run
`phig --no-config`, fix the file, and run `phig config check`.

The document must be a table and must contain `version = 1`. Other top-level
entries are the tables `[ui]`, `[diff]`, `[compare]`, `[limits]`, `[theme]`,
and `[keys]`.

## `[ui]`

| Setting | Default | Accepted values | Meaning |
| --- | --- | --- | --- |
| `preview` | `true` | `true`, `false` | Accepted for phig 1 files and ignored. Phig 2 never opens a preview automatically. |
| `alternate_screen` | `true` | `true`, `false` | Use the alternate screen. `false` renders on the normal screen and keeps scrollback. It also disables mouse capture. |
| `mouse` | `true` | `true`, `false` | Capture clicks and wheel events when the alternate screen is active. |
| `date` | `"relative"` | `"relative"`, `"local"`, `"iso"`, `"unix"` | Date display. `relative` uses ages like `5m` and `3y`; `local` and `iso` use `YYYY-MM-DD HH:MM` in local time and UTC; `unix` prints seconds. |
| `color` | `"auto"` | `"auto"`, `"always"`, `"never"` | Color policy. `auto` honors a non-empty `NO_COLOR`; `always` tries to recover a color depth unless `TERM=dumb`; `never` forces the monochrome theme. |
| `glyphs` | `"auto"` | `"auto"`, `"unicode"`, `"ascii"` | Glyph set. `auto` uses ASCII when the terminal reports ASCII capabilities, such as `TERM=dumb`, and Unicode otherwise. `unicode` and `ascii` force the set. |
| `clipboard` | `true` | `true`, `false`, `"osc52"`, `"off"` | Whether `y` sends a clipboard sequence. `true` and `"osc52"` enable it; `false` and `"off"` disable it, and `y` then reports that copying is turned off. |
| `syntax` | `true` | `true`, `false` | Color source files and patches by language. |

## `[diff]`

| Setting | Default | Accepted values | Meaning |
| --- | --- | --- | --- |
| `context` | `3` | integer `0` through `999` | Unchanged context lines Git includes in diffs (`--unified=N`). |
| `algorithm` | `"histogram"` | `"myers"`, `"minimal"`, `"patience"`, `"histogram"` | Git diff algorithm. |
| `whitespace` | `"show"` | `"show"`, `"ignore-all"`, `"ignore-space-change"`, `"ignore-eol"` | Whitespace handling. The ignore values pass Git's matching flag and keep patch rows aligned with the filtered diff. |
| `view` | `"unified"` | `"unified"`, `"split"` | Initial patch layout. `S` toggles it at runtime. Side-by-side is used only when the document text area is at least 100 columns wide; otherwise it stays unified until there is room or `F` gives the document full width. |
| `wrap` | `true` | `true`, `false` | Wrap long patch, source, and blame lines into continuation rows. `W` toggles it at runtime. With wrapping off, long lines clip with an ellipsis. Commit message bodies always soft-wrap. |

## `[compare]`

| Setting | Default | Accepted values | Meaning |
| --- | --- | --- | --- |
| `mode` | `"merge-base"` | `"merge-base"`, `"exact"` | Mode for comparisons started by `c` in the browser, by `phig compare`, and by `phig select --kind compare`. `M` toggles it at runtime. `phig diff` is always exact. `phig snapshot compare` is always merge-base and `phig snapshot diff` is always exact. |
| `preferred_base` | unset | any revision string | Base used when `phig compare` or `phig select --kind compare` is given no base. Without it, phig uses the current branch's upstream, then a local `main` or `master` branch, then another local branch. |

## `[limits]`

| Setting | Default | Accepted values | Meaning |
| --- | --- | --- | --- |
| `history_page` | `256` | integer `1` through `4096` | Initial history page size. Later pages grow with loaded history up to the same 4096 limit. |
| `patch_bytes` | `16777216` | positive integer | Maximum captured bytes for a diff, comparison, or working-tree patch. Reaching it sets the truncated flag and shows a truncation notice. |
| `blob_bytes` | `8388608` | positive integer | Maximum bytes read for a file document or blob. Reaching it marks the file truncated. |
| `snapshot_items` | `256` | integer `1` through `4096` | Items per `phig snapshot` page. |

Values outside these ranges exit 2. `patch_bytes` and `blob_bytes` have no
upper bound beyond the integer range TOML and the program can hold.

## `[theme]`

Colors only affect non-monochrome themes. When `ui.color = "never"`, `NO_COLOR`
is set under `auto`, or the terminal has no color, color settings are ignored
and the monochrome theme uses bold, dim, underline, and reverse video instead.

| Setting | Default | Accepted values | Meaning |
| --- | --- | --- | --- |
| `accent` | `""` | color or `""` | Accent for active elements, links, and prompts. |
| `muted` | `""` | color or `""` | Secondary text such as dates, authors, paths, and metadata. |
| `added` | `""` | color or `""` | Additions and additions badges. |
| `removed` | `""` | color or `""` | Removals and deletions badges. |
| `warning` | `""` | color or `""` | Warnings, untracked badges, and the foreground of search hits. |
| `error` | `""` | color or `""` | Errors and conflict badges. |
| `selection_fg` | `""` | color or `""` | Sets the accent foreground when `accent` is not set. |
| `selection_bg` | `""` | color or `""` | Background of the selected row. `"reset"` returns it to the terminal background. |
| `graph_lanes` | `[]` | array of 1 to 16 colors, or empty | Colors the commit graph lanes cycle through. Empty keeps the built-in palette; a branch keeps its color as it moves between columns. |

An empty string keeps the built-in color. A color is one of these names, case
insensitive: `reset`, `black`, `red`, `green`, `yellow`, `blue`, `magenta`,
`cyan`, `gray` or `grey`, `dark-gray` or `dark-grey`, `light-red`,
`light-green`, `light-yellow`, `light-blue`, `light-magenta`, `light-cyan`,
`white`; or `#rrggbb` with six hexadecimal digits. `reset` maps to the terminal
default. Invalid colors exit 2 with the setting name. `graph_lanes` rejects more
than 16 entries; empty is valid and uses the built-in lane colors.

The built-in palette is selected from the terminal's color depth (truecolor,
256-color, 16-color, or monochrome) and its reported dark or light background.

## `[keys]`

`[keys]` maps semantic action names to key names:

```toml
[keys]
open = "enter"
view-refs = "ctrl+r"
```

The action names are the configuration names in the key tables of
[reference.md](reference.md#interactive-keys), for example `move-down`,
`next-commit`, `open`, `back`, `toggle-preview`, `toggle-focus`,
`toggle-diff-fullscreen`, `view-refs`, `file-picker`, `toggle-diff-tree`,
`toggle-diff-style`, `toggle-diff-context`, `toggle-status-diff`, `compare`,
`mark`, `swap-compare`, `toggle-compare-mode`, `copy-selection`, `refresh`,
`redraw`, `help`, and `quit`.

Key names accept one character, or one of `enter`, `esc` or `escape`, `tab`,
`backtab`, `backspace`, `space`, `up`, `down`, `left`, `right`, `pageup`,
`pagedown`, `home`, `end`, and `f1` through `f35`. Prefix with `ctrl+`,
`control+`, `alt+`, or `shift+`. Names and modifiers are case-insensitive;
letter keys are case-sensitive. Unknown names, unknown modifiers, repeated
modifiers, and empty parts are errors. `ctrl+c` is reserved for interrupt and
cannot be bound.

Assignments are remaps, not aliases:

- Assigning an action removes all of its default keys and gives it the new key.
  For example, `help = "h"` disables `?`.
- If the new key was another action's default, that other action loses it and,
  when its advertised key is gone, is shown as unbound rather than advertising
  a key it no longer owns.
- An action may appear only once and a key may be claimed by only one override;
  conflicts exit 2 and name the action and key.
- Overlay editing keys such as `Esc` to close an overlay, `Enter` to accept a
  picker, `Backspace`, `Ctrl+U`, `Ctrl+W`, picker movement keys, and `Ctrl+C`
  are fixed. `Esc` always closes an overlay when one is open.

Rendering, hints, help, and the palette use the effective labels from the
resolved binding map, so a remapped key is what you see advertised.

## Phig 1 files

A phig 1 configuration with `version = 1` loads without a format change. The
differences to know:

- `ui.preview` is accepted as a boolean and ignored. Startup no longer opens a
  diff automatically; use `Enter`, `p`, or `F`.
- `ui.clipboard` accepts booleans as well as `"osc52"` and `"off"`. `"osc52"` and
  `true` enable copying; `"off"` and `false` disable it.
- `ui.mouse` now defaults to `true`. Set `ui.mouse = false` if you relied on
  mouse capture being off. Mouse capture also turns off when the alternate
  screen is off.
- The removed action name `ascend` is ignored in `[keys]`. Other removed action
  names from phig 1 (`diff-tree-collapse`, `diff-tree-expand`, and `retry`) are
  not recognized in `[keys]`; remove those lines if present. Current names are
  listed in [reference.md](reference.md#interactive-keys).
- `"reset"` is accepted in theme color fields such as `theme.selection_bg`.
- Unknown fields, unknown action names other than `ascend`, invalid values, and
  key conflicts still fail validation with exit 2.

Configuration never enables Git mutation, repository-controlled helpers,
network access, an embedded agent, or a daemon.
