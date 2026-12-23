#!/bin/sh
# Verify blood.rev matches every pinned package dependency commit.
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
rev_file=$root/blood.rev
package_file=$root/package.blood

[ -f "$rev_file" ] || { echo "check-pins: missing $rev_file" >&2; exit 1; }
[ -f "$package_file" ] || { echo "check-pins: missing $package_file" >&2; exit 1; }

rev=$(tr -d ' \t\r\n' < "$rev_file")
case "$rev" in
  ''|*[!0-9a-f]*)
    echo "check-pins: blood.rev is not a lowercase hexadecimal commit: $rev" >&2
    exit 1
    ;;
esac
if [ "${#rev}" -ne 40 ]; then
  echo "check-pins: blood.rev must be a 40-character commit, got ${#rev}" >&2
  exit 1
fi

revs=$(sed -n 's/.*rev:[[:space:]]*"\([^"]*\)".*/\1/p' "$package_file" "$root/site/package.blood" "$root/tests/e2e/package.blood" | sort -u)
if [ -z "$revs" ]; then
  echo "check-pins: package.blood has no rev: pins" >&2
  exit 1
fi
if [ "$revs" != "$rev" ]; then
  echo "check-pins: package revs do not match blood.rev ($rev):" >&2
  printf '%s\n' "$revs" >&2
  exit 1
fi

check_lock_commits() {
  lock=$1
  if [ ! -f "$lock" ]; then
    echo "check-pins: missing $lock" >&2
    exit 1
  fi
  commits=$(sed -n 's/.*commit:[[:space:]]*"\([^"]*\)".*/\1/p' "$lock")
  if [ -z "$commits" ]; then
    echo "check-pins: $lock has no commit: pins" >&2
    exit 1
  fi
  unique=$(printf '%s\n' "$commits" | sort -u)
  if [ "$unique" != "$rev" ]; then
    echo "check-pins: $lock commits do not match blood.rev ($rev):" >&2
    printf '%s\n' "$unique" >&2
    exit 1
  fi
}

check_lock_commits "$root/package.lock"
check_lock_commits "$root/tests/e2e/package.lock"
