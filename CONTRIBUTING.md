# Contributing to phig

## Before changing code

1. Search existing issues and open a focused issue for behavior or product
   changes.
2. Read `docs/PRODUCT.md`, `docs/ARCHITECTURE.md`, and `docs/UX.md`.
3. Preserve the read-only inspection boundary. Git mutation and embedded-agent
   proposals require an approved design before implementation.

Small bug fixes and documentation corrections can go directly to a pull
request. Report security vulnerabilities through
[private vulnerability reporting](https://github.com/phall1/phig/security/advisories/new).

## Development

Install Clang 16+, Git 2.45.1 or newer, `curl`, `tar`, and
[`just`](https://github.com/casey/just); `just lint-shell` also needs
ShellCheck. Then:

```sh
just setup
just check
just lint-shell
just build
PHIG_BIN="$PWD/target/release/phig" just e2e
```

`just setup` builds the Blood compiler pinned by `blood.rev`; the first build
takes several minutes and is cached. `just check` runs the pin check, compiler
check, lint, and unit tests. `just e2e` runs the separate real-terminal package
in `tests/e2e`; its tests read `PHIG_BIN` and skip when it is unset. If you do
not have `just`, run `scripts/toolchain.sh` to get the pinned compiler wrapper
and call it with `check`, `lint`, `test`, and `build phig.main -o <path>`.

Changes to parsers, the reducer, or document layout need focused unit tests in
the matching `*_tests.blood` file. User-visible behavior also needs an
integration or UI-path test; real-terminal behavior belongs in `tests/e2e`.
Machine-mode stdout must stay byte-clean, and changes to `phig/1` output must
update the schema and fixture tests. Prefer the standard library or an existing
Blood package before adding a dependency.

For performance work, use `scripts/make-benchmark-repo.sh` and
`scripts/benchmark.sh` (or `just bench`). Release workflow changes must pass
`just lint-shell` and the checks in `docs/release.md`.

## Pull requests

Keep commits reviewable and use conventional summaries such as
`fix(view): restore terminal after suspend`. A pull request should explain the
user problem, scope, tests, and remaining risk. Do not include generated editor
state or unrelated formatting.

By contributing, you agree that your contribution is licensed under the
project's MIT OR Apache-2.0 terms and that you will follow the code of conduct.
