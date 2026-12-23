#!/bin/sh
# Build the pinned Blood compiler from source and print the repo-local wrapper.
#
# The compiler is built from the commit in blood.rev, bootstrapped with the
# v0.0.19 release binary. The built compiler and its sealed std store live in
# a cache keyed by the pin, so repeat runs print the wrapper path without doing
# any work.
#
# Usage: scripts/toolchain.sh [--dry-run] [--print]
#
# Environment:
#   PHIG_CACHE_DIR  cache root (default: ${XDG_CACHE_HOME:-$HOME/.cache}/phig)
set -eu
LC_ALL=C
export LC_ALL

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
rev_file=$root/blood.rev
cache_root=${PHIG_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/phig}
toolchains=$cache_root/toolchains
sources=$cache_root/sources

seed_version=0.0.19
dry_run=0
print_only=0

usage() {
  cat <<'EOF'
Usage: scripts/toolchain.sh [--dry-run] [--print]

Builds the Blood compiler pinned by blood.rev (if needed) and prints the path
of the wrapper that runs it with BLOOD_TOOLCHAIN=local and the std store.

  --dry-run  validate inputs and print the plan without downloading or building
  --print    print the wrapper path without building
  --help     show this help
EOF
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --dry-run) dry_run=1 ;;
    --print) print_only=1 ;;
    --help|-h) usage; exit 0 ;;
    *)
      echo "toolchain: unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
  shift
done

[ -f "$rev_file" ] || { echo "toolchain: missing $rev_file" >&2; exit 1; }
rev=$(tr -d ' \t\r\n' < "$rev_file")
case "$rev" in
  ''|*[!0-9a-f]*)
    echo "toolchain: blood.rev is not a lowercase hexadecimal commit: $rev" >&2
    exit 1
    ;;
esac
if [ "${#rev}" -ne 40 ]; then
  echo "toolchain: blood.rev must be a 40-character commit, got ${#rev}" >&2
  exit 1
fi

case "$(uname -sm 2>/dev/null || :)" in
  "Linux x86_64")
    host=linux-x86_64
    seed_sha=1ed9c1a22f26a5de04901a0cd2ac4e5dc86fc74dc1151231d30cc01f88a1b9c8
    ;;
  "Linux aarch64"|"Linux arm64")
    host=linux-arm64
    seed_sha=248d179c4d42c238a05ab8508b5de2c9ee32782290532274e8056393e46d1e90
    ;;
  "Darwin arm64")
    host=macos-arm64
    seed_sha=7cbb55dae59d7224e2d1fb1c6a204a4d360105c258f7a8a0e463637ced922128
    ;;
  *)
    echo "toolchain: no pinned Blood seed for $(uname -sm 2>/dev/null || echo unknown)" >&2
    exit 1
    ;;
esac

dir=$toolchains/$rev
wrapper=$dir/bin/blood
src=$sources/blood-$rev

is_complete() {
  [ -x "$1/blood" ] && [ -x "$1/bin/blood" ] && [ -s "$1/std-store/sysroot.k2" ] &&
    [ -f "$1/.complete" ] && [ "$(cat "$1/.complete" 2>/dev/null || :)" = "$2" ]
}

if [ "$print_only" -eq 1 ]; then
  printf '%s\n' "$wrapper"
  exit 0
fi

if [ "$dry_run" -eq 1 ]; then
  printf '%s\n' "$wrapper"
  printf 'toolchain: rev=%s host=%s cache=%s\n' "$rev" "$host" "$dir" >&2
  printf 'toolchain: seed=blood-%s-%s.tar.gz sha256=%s\n' "$seed_version" "$host" "$seed_sha" >&2
  if is_complete "$dir" "$rev"; then
    printf 'toolchain: cached compiler is complete; nothing to build\n' >&2
  else
    printf 'toolchain: would fetch %s and build blood.drive.main + std-store\n' "$src" >&2
  fi
  exit 0
fi

# Prints the wrapper once the packages the lock files name are in place, as a fresh clone needs.
finish() {
  for package in "$root" "$root/tests/e2e"; do
    (cd "$package" && "$wrapper" pkg fetch >/dev/null) || {
      echo "toolchain: could not fetch the packages of $package" >&2
      exit 1
    }
  done
  printf '%s\n' "$wrapper"
}

if is_complete "$dir" "$rev"; then
  finish
  exit 0
fi

need() {
  command -v "$1" >/dev/null 2>&1 || {
    echo "toolchain: $1 is required" >&2
    exit 1
  }
}

need curl
need git
need tar
need clang

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    echo "toolchain: sha256sum or shasum is required" >&2
    exit 1
  fi
}

work=$(mktemp -d "${TMPDIR:-/tmp}/phig-toolchain.XXXXXX")
staging=
cleanup() {
  status=$?
  if [ -n "$staging" ]; then
    rm -rf "$staging" || :
  fi
  rm -rf "$work" || :
  exit "$status"
}
trap cleanup EXIT HUP INT TERM
umask 022

seed_tar=$work/seed.tar.gz
seed_url="https://github.com/anomalyco/blood/releases/download/v${seed_version}/blood-${seed_version}-${host}.tar.gz"
seed_dir=$work/seed
mkdir -p "$seed_dir"
printf 'toolchain: downloading Blood %s seed for %s\n' "$seed_version" "$host" >&2
curl --proto '=https' --tlsv1.2 --fail --silent --show-error --location \
  --connect-timeout 20 --max-time 300 --max-filesize 134217728 \
  --output "$seed_tar" "$seed_url"
actual_sha=$(sha256_file "$seed_tar")
if [ "$actual_sha" != "$seed_sha" ]; then
  echo "toolchain: Blood seed SHA-256 mismatch: expected $seed_sha, got $actual_sha" >&2
  exit 1
fi
tar -xzf "$seed_tar" -C "$seed_dir"
[ -x "$seed_dir/blood" ] || {
  echo "toolchain: Blood seed archive had no blood executable" >&2
  exit 1
}

printf 'toolchain: fetching Blood %s\n' "$rev" >&2
if ! [ -d "$src/.git" ] || [ "$(git -C "$src" rev-parse HEAD 2>/dev/null || :)" != "$rev" ]; then
  rm -rf "$src"
  mkdir -p "$src"
  git -C "$src" init --quiet
  git -C "$src" remote add origin https://github.com/anomalyco/blood.git
  git -C "$src" fetch --quiet --depth 1 origin "$rev"
  git -C "$src" checkout --quiet --detach FETCH_HEAD
fi
got_sha=$(git -C "$src" rev-parse HEAD)
if [ "$got_sha" != "$rev" ]; then
  echo "toolchain: fetched Blood commit $got_sha, expected $rev" >&2
  exit 1
fi

mkdir -p "$toolchains"
staging=$toolchains/.tmp-$rev-$$
rm -rf "$staging"
mkdir -p "$staging"

boot=$work/bootstrap
sh "$src/tools/stage-bootstrap-ws.sh" "$boot" "$src"
printf 'toolchain: building compiler and std store (this can take several minutes)\n' >&2
build_log=$work/build.log
if ! (
  cd "$boot" &&
    BLOOD_TOOLCHAIN=local BLOOD_STD_STORE=0 "$seed_dir/blood" build blood.drive.main -o "$work/stage1"
) >>"$build_log" 2>&1; then
  tail -n 40 "$build_log" >&2
  echo "toolchain: compiler build failed" >&2
  exit 1
fi
cp -f "$work/stage1" "$staging/blood"
chmod 0755 "$staging/blood"
if ! (
  cd "$boot" &&
    BLOOD_TOOLCHAIN=local BLOOD_STD_STORE=0 "$staging/blood" build --std-store "$staging/std-store"
) >>"$build_log" 2>&1; then
  tail -n 40 "$build_log" >&2
  echo "toolchain: std-store build failed" >&2
  exit 1
fi
[ -s "$staging/std-store/sysroot.k2" ] || {
  echo "toolchain: std-store build produced no sysroot.k2" >&2
  exit 1
}

mkdir -p "$staging/bin"
cat >"$staging/bin/blood" <<'EOF'
#!/bin/sh
# Generated by scripts/toolchain.sh.
dir=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd) || exit 1
export BLOOD_TOOLCHAIN=local
export BLOOD_TOOLCHAIN_AUTO=0
export BLOOD_STD_STORE="$dir/std-store"
exec "$dir/blood" "$@"
EOF
chmod 0755 "$staging/bin/blood"
printf '%s\n' "$rev" >"$staging/.complete"

rm -rf "$dir"
mv "$staging" "$dir"
staging=
finish
