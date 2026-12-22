#!/usr/bin/env bash
# Sets the release version in Cargo.toml, version.json (version and date) and Cargo.lock, then checks
# that they agree with the top CHANGELOG.md entry. Write the CHANGELOG entry yourself first.
#
#   scripts/set-version.sh X.Y.Z [YYYY-MM-DD]     (the date defaults to today)
set -euo pipefail
cd "$(dirname "$0")/.."

fail() { echo "set-version: $*" >&2; exit 1; }

version=${1:-}
date=${2:-$(date +%Y-%m-%d)}
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "usage: scripts/set-version.sh X.Y.Z [YYYY-MM-DD]"
[[ "$date" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}$ ]] || fail "the date must look like YYYY-MM-DD"

sed -i -E '0,/^version = "[^"]+"/s//version = "'"$version"'"/' Cargo.toml
sed -i -E 's/^( *"version": ")[^"]+(",?)$/\1'"$version"'\2/; s/^( *"date": ")[^"]+(",?)$/\1'"$date"'\2/' version.json
cargo update -p highwater --offline

bash scripts/release-notes.sh "v$version" > /dev/null
echo "set-version: Cargo.toml, Cargo.lock and version.json are at $version ($date)."
