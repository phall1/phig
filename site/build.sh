#!/bin/sh
# Builds the site into site/dist: `site/build.sh [REPOSITORY-TO-RECORD]`.
# Without an argument it records a fresh clone of this repository with a little uncommitted work.
set -eu
cd "$(dirname "$0")"
blood=${BLOOD:-$(../scripts/toolchain.sh)}
work=$(mktemp -d "${TMPDIR:-/tmp}/phig-site.XXXXXX")
trap 'rm -rf "$work"' EXIT

repo=${1:-}
if [ -z "$repo" ]; then
  repo=$work/phig
  git clone --quiet --no-hardlinks "$(git rev-parse --show-toplevel)" "$repo"
  git -C "$repo" checkout --quiet -B main
  sed 's/^# phig$/# phig, a Git browser/' "$repo/README.md" > "$work/readme"
  cat "$work/readme" > "$repo/README.md"
  git -C "$repo" add README.md
  printf '\nTry it in the page: https://phig.phall.io\n' >> "$repo/README.md"
  printf 'Things to try\n\n- press ? for every key\n- press c on a branch to compare with it\n' > "$repo/notes.md"
fi

rm -rf dist
mkdir -p dist
cp -R static/. dist/
cp ../install.sh dist/install.sh
"$blood" build phig_site.capture.main -o "$work/capture"
"$blood" build phig_site.page.main -o "$work/page"
"$blood" build phig_site.demo --target wasm32-unknown-unknown --emit cdylib --opt s -o dist/phig.wasm
"$work/capture" "$repo" dist/data
"$work/page" dist/data dist
echo "site/dist: $(find dist -type f | wc -l | tr -d ' ') files, $(du -sh dist | cut -f1)"
