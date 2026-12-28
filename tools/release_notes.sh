#!/usr/bin/env bash
# Prints the text of one version from CHANGELOG.md.   tools/release_notes.sh v1.0.0
# Stops if the version is not the one in Cargo.toml or has no text.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION="${1#v}"
BUILT="$(sed -n 's/^version = "\([^"]*\)".*/\1/p' Cargo.toml | head -n1)"
[[ "$VERSION" == "$BUILT" ]] || { echo "The tag says $VERSION, but Cargo.toml says $BUILT." >&2; exit 1; }
NOTES="$(awk -v v="$VERSION" '/^## /{on = ($2 == v); next} on' CHANGELOG.md)"
[[ -n "${NOTES//[[:space:]]/}" ]] || { echo "CHANGELOG.md has no text for $VERSION." >&2; exit 1; }
printf '%s\n' "$NOTES" | sed '/./,$!d'
