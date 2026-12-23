#!/bin/sh
# Strict Semantic Version check, matching install.sh's PHIG_VERSION parser.
# Usage: semver.sh [--tag] VERSION
set -eu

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

semver_valid() {
  version=$1
  case "$version" in ''|*[!0-9A-Za-z.+-]*) return 1 ;; esac
  core=${version%%[-+]*}
  old_ifs=$IFS
  IFS=.
  # Deliberate field splitting validates exactly three numeric components.
  # shellcheck disable=SC2086
  set -- $core
  IFS=$old_ifs
  if [ "$#" -ne 3 ]; then return 1; fi
  for number do
    case "$number" in
      ''|*[!0-9]*) return 1 ;;
      0) ;;
      0*) return 1 ;;
    esac
  done
  suffix=${version#"$core"}
  case "$suffix" in
    '') return 0 ;;
    -*)
      prerelease=${suffix#-}
      case "$prerelease" in
        *+*)
          build=${prerelease#*+}
          prerelease=${prerelease%%+*}
          case "$build" in *+*) return 1 ;; esac
          valid_identifiers "$build" no || return 1
          ;;
      esac
      valid_identifiers "$prerelease" yes || return 1
      ;;
    +*)
      build=${suffix#+}
      case "$build" in *+*) return 1 ;; esac
      valid_identifiers "$build" no || return 1
      ;;
    *) return 1 ;;
  esac
}

if [ "$#" -eq 2 ] && [ "$1" = "--tag" ]; then
  case "$2" in
    v*) semver_valid "${2#v}" ;;
    *) exit 1 ;;
  esac
elif [ "$#" -eq 1 ]; then
  semver_valid "$1"
else
  echo "usage: semver.sh [--tag] VERSION" >&2
  exit 2
fi
