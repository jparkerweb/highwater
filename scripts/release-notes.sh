#!/usr/bin/env bash
# Prints the top CHANGELOG.md entry, without its heading, for use as release notes.
# Fails if CHANGELOG.md, Cargo.toml, Cargo.lock and version.json disagree on the version, or if a tag
# is given and doesn't match them.
#
#   scripts/release-notes.sh [vX.Y.Z]
set -euo pipefail
cd "$(dirname "$0")/.."

fail() { echo "release-notes: $*" >&2; exit 1; }

changelog=$(tr -d '\r' < CHANGELOG.md | sed -nE 's/^## v([0-9]+\.[0-9]+\.[0-9]+)( .*)?$/\1/p' | sed -n 1p)
manifest=$(tr -d '\r' < Cargo.toml | sed -nE 's/^version = "([^"]+)"$/\1/p' | sed -n 1p)
lock=$(tr -d '\r' < Cargo.lock | sed -nE '/^name = "highwater"$/{n;s/^version = "([^"]+)"$/\1/p;}')
file=$(tr -d '\r' < version.json | sed -nE 's/^ *"version": "([^"]+)",?$/\1/p')

[ -n "$changelog" ] || fail "no '## vX.Y.Z' entry in CHANGELOG.md"
[ "$changelog" = "$manifest" ] && [ "$changelog" = "$lock" ] && [ "$changelog" = "$file" ] ||
  fail "versions differ: CHANGELOG.md $changelog, Cargo.toml $manifest, Cargo.lock $lock, version.json $file"
[ -z "${1:-}" ] || [ "$1" = "v$changelog" ] || fail "tag $1 doesn't match version $changelog"

notes=$(tr -d '\r' < CHANGELOG.md | awk '/^## v/ { if (seen++) exit; next } seen')
[ -n "${notes//[[:space:]]/}" ] || fail "the entry for v$changelog is empty"
printf '%s\n' "$notes" | sed '/./,$!d'
