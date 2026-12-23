#!/bin/sh
# Install phig from checksummed GitHub Release archives.
set -eu

usage() {
  cat <<'EOF'
Install phig from checksummed GitHub Release archives.

Usage: install.sh [--prefix DIR] [--yes] [--help]

Options:
  --prefix DIR  install phig into DIR/bin
  --yes         accepted for non-interactive scripts (installation never prompts)
  --help        show this help

Environment:
  PHIG_VERSION  release to install, for example 1.0.0 (default: latest stable)
EOF
}

prefix=
while [ "$#" -gt 0 ]; do
  case "$1" in
    --prefix)
      [ "$#" -ge 2 ] || { echo "install.sh: --prefix requires a directory" >&2; exit 2; }
      prefix=$2
      shift 2
      ;;
    --yes)
      shift
      ;;
    --help|-h)
      usage
      exit 0
      ;;
    *)
      echo "install.sh: unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

command -v curl >/dev/null 2>&1 || {
  echo "install.sh: curl is required" >&2
  exit 1
}
command -v tar >/dev/null 2>&1 || {
  echo "install.sh: tar is required" >&2
  exit 1
}

valid_identifiers() {
  identifiers=$1
  prerelease=$2
  case "$identifiers" in ''|.*|*.|*..*) return 1 ;; esac
  saved_ifs=$IFS
  IFS=.
  # Deliberate field splitting walks each dot-separated identifier.
  # shellcheck disable=SC2086
  set -- $identifiers
  IFS=$saved_ifs
  for identifier do
    case "$identifier" in *[!0-9A-Za-z-]*) return 1 ;; esac
    if [ "$prerelease" = yes ]; then
      case "$identifier" in
        *[!0-9]*) ;;
        0) ;;
        0*) return 1 ;;
      esac
    fi
  done
}

version=${PHIG_VERSION-latest}
case "$version" in
  latest)
    release_base=https://github.com/phall1/phig/releases/latest/download
    ;;
  v*|[0-9]*)
    version=${version#v}
    case "$version" in
      *[!0-9A-Za-z.+-]*) echo "install.sh: invalid PHIG_VERSION" >&2; exit 2 ;;
    esac
    core=${version%%[-+]*}
    old_ifs=$IFS
    IFS=.
    # Deliberate field splitting validates exactly three numeric components.
    # shellcheck disable=SC2086
    set -- $core
    IFS=$old_ifs
    if [ "$#" -ne 3 ]; then
      echo "install.sh: invalid PHIG_VERSION" >&2
      exit 2
    fi
    for number do
      case "$number" in
        ''|*[!0-9]*) echo "install.sh: invalid PHIG_VERSION" >&2; exit 2 ;;
        0) ;;
        0*) echo "install.sh: invalid PHIG_VERSION" >&2; exit 2 ;;
      esac
    done
    suffix=${version#"$core"}
    case "$suffix" in
      '') ;;
      -*)
        prerelease=${suffix#-}
        case "$prerelease" in
          *+*)
            build=${prerelease#*+}
            prerelease=${prerelease%%+*}
            case "$build" in *+*) echo "install.sh: invalid PHIG_VERSION" >&2; exit 2 ;; esac
            valid_identifiers "$build" no || { echo "install.sh: invalid PHIG_VERSION" >&2; exit 2; }
            ;;
        esac
        valid_identifiers "$prerelease" yes || { echo "install.sh: invalid PHIG_VERSION" >&2; exit 2; }
        ;;
      +*)
        build=${suffix#+}
        case "$build" in *+*) echo "install.sh: invalid PHIG_VERSION" >&2; exit 2 ;; esac
        valid_identifiers "$build" no || { echo "install.sh: invalid PHIG_VERSION" >&2; exit 2; }
        ;;
      *) echo "install.sh: invalid PHIG_VERSION" >&2; exit 2 ;;
    esac
    release_base="https://github.com/phall1/phig/releases/download/v${version}"
    ;;
  *)
    echo "install.sh: invalid PHIG_VERSION (expected latest or a semantic version)" >&2
    exit 2
    ;;
esac

if [ -n "${PHIG_CLI_DOWNLOAD_URL-}" ]; then
  release_base=${PHIG_CLI_DOWNLOAD_URL%/}
fi
case "$release_base" in
  https://*) ;;
  file://*) ;;
  *)
    echo "install.sh: download URL must be https:// or file://" >&2
    exit 2
    ;;
esac

platform=$(uname -sm) || exit 1
case "$platform" in
  "Linux x86_64") target=x86_64-unknown-linux-gnu ;;
  "Linux aarch64"|"Linux arm64") target=aarch64-unknown-linux-gnu ;;
  "Darwin arm64") target=aarch64-apple-darwin ;;
  "Darwin x86_64") target=x86_64-apple-darwin ;;
  *)
    echo "install.sh: no prebuilt phig for $platform" >&2
    exit 1
    ;;
esac
archive="phig-cli-$target.tar.xz"

if [ -n "$prefix" ]; then
  install_dir=$prefix/bin
elif [ -n "${PHIG_CLI_UNMANAGED_INSTALL-}" ]; then
  install_dir=$PHIG_CLI_UNMANAGED_INSTALL
elif [ -n "${CARGO_HOME-}" ] && [ -x "$CARGO_HOME/bin/phig" ]; then
  install_dir=$CARGO_HOME/bin # where earlier installers put it
elif [ -n "${HOME-}" ] && [ -x "$HOME/.cargo/bin/phig" ]; then
  install_dir=$HOME/.cargo/bin
elif [ -n "${HOME-}" ]; then
  install_dir=$HOME/.local/bin
else
  echo "install.sh: HOME is unset; pass --prefix DIR" >&2
  exit 1
fi

temporary=$(umask 077; mktemp -d "${TMPDIR:-/tmp}/phig-install.XXXXXXXX") || {
  echo "install.sh: could not create a temporary directory" >&2
  exit 1
}
installed_tmp=
cleanup() {
  if [ -n "$installed_tmp" ]; then
    rm -f "$installed_tmp" 2>/dev/null || :
    installed_tmp=
  fi
  rm -rf "$temporary"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

download() {
  url=$1
  output=$2
  max_bytes=$3
  case "$url" in
    https://*)
      curl --proto '=https' --tlsv1.2 --fail --silent --show-error --location \
        --connect-timeout 10 --max-time 120 --max-filesize "$max_bytes" \
        --output "$output" "$url"
      ;;
    file://*)
      curl --fail --silent --show-error --location \
        --connect-timeout 10 --max-time 120 --max-filesize "$max_bytes" \
        --output "$output" "$url"
      ;;
    *)
      echo "install.sh: refusing download URL: $url" >&2
      exit 1
      ;;
  esac
}

umask 077
download "$release_base/$archive" "$temporary/$archive" 67108864
download "$release_base/$archive.sha256" "$temporary/$archive.sha256" 4096

checksum=$(awk 'NR == 1 { print $1 }' "$temporary/$archive.sha256")
if [ "${#checksum}" -ne 64 ]; then
  echo "install.sh: invalid SHA-256 file for $archive" >&2
  exit 1
fi
case "$checksum" in
  *[!0-9a-f]*)
    echo "install.sh: invalid SHA-256 file for $archive" >&2
    exit 1
    ;;
esac
if command -v sha256sum >/dev/null 2>&1; then
  actual=$(sha256sum "$temporary/$archive" | awk '{ print $1 }')
elif command -v shasum >/dev/null 2>&1; then
  actual=$(shasum -a 256 "$temporary/$archive" | awk '{ print $1 }')
else
  echo "install.sh: sha256sum or shasum is required" >&2
  exit 1
fi
if [ "$actual" != "$checksum" ]; then
  echo "install.sh: SHA-256 mismatch for $archive" >&2
  exit 1
fi

mkdir "$temporary/extract"
member=phig
if tar -tJf "$temporary/$archive" | grep -qxF "phig-cli-$target/phig"; then
  member=phig-cli-$target/phig # phig 1 archives have a top directory
fi
tar -xJf "$temporary/$archive" -C "$temporary/extract" "$member" || {
  echo "install.sh: could not extract $archive" >&2
  exit 1
}
source_bin=$temporary/extract/$member
if [ -L "$source_bin" ] || [ ! -f "$source_bin" ] || [ ! -x "$source_bin" ]; then
  echo "install.sh: archive did not contain an executable phig" >&2
  exit 1
fi

(umask 022; mkdir -p -- "$install_dir") || exit 1
installed_tmp=$(umask 077; mktemp "$install_dir/.phig-install.XXXXXX") || {
  echo "install.sh: could not create a temporary file in $install_dir" >&2
  exit 1
}
cp -f "$source_bin" "$installed_tmp" || exit 1
chmod 0755 "$installed_tmp" || exit 1
mv -f "$installed_tmp" "$install_dir/phig" || exit 1
installed_tmp=

if [ -n "$prefix" ] || [ -n "${PHIG_CLI_UNMANAGED_INSTALL-}" ]; then
  printf '%s\n' "phig installed in $install_dir"
fi
printf '%s\n' 'Verify with: phig version'
