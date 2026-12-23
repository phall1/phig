set shell := ["bash", "-euo", "pipefail", "-c"]

default:
    @just --list

setup:
    scripts/toolchain.sh

pins:
    scripts/check-pins.sh

lint-shell:
    shellcheck install.sh scripts/*.sh site/*.sh

check: pins
    blood=$(scripts/toolchain.sh); "$blood" check && "$blood" lint && "$blood" test

test *args:
    blood=$(scripts/toolchain.sh); "$blood" test {{args}}

e2e:
    blood=$(scripts/toolchain.sh); cd tests/e2e && "$blood" check && "$blood" test

build:
    blood=$(scripts/toolchain.sh); mkdir -p target/release; "$blood" build phig.main -o target/release/phig

run *args: build
    ./target/release/phig {{args}}

bench *args: build
    scripts/benchmark.sh "${TMPDIR:-/tmp}/phig-benchmark" 1000 --binary "blood=$PWD/target/release/phig" {{args}}

# Write the website to site/dist.
site:
    site/build.sh

install prefix="${HOME}/.local": build
    install -d "{{prefix}}/bin"
    install -m 0755 target/release/phig "{{prefix}}/bin/phig"
