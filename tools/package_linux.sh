#!/usr/bin/env bash
# Builds the Linux release binary (without local paths embedded) and packs it as a tar.gz.
#
# Usage:  ./tools/package_linux.sh [output_dir] [settings.txt]
#
# With your own settings.txt the result is for your computers only: do not publish that one.
#
# Produces <output_dir>/wazuh-aquarium-<version>-linux-<arch>.tar.gz (defaults to target/release)
# holding the program, the installers for the desktop and the servers, and the license texts.
#
# The program needs a C library (glibc) at least as new as the one on the machine it was built
# on, so build on the oldest distribution you want it to run on.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
OUT_DIR="${1:-$TARGET_DIR/release}"
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
SETTINGS="$(realpath "${2:-$ROOT/desktop/settings.txt}")"

# When several prefixes match a path, the last one given wins: general ones first.
SEP=$'\x1f'
MAPS=("$HOME=home")
if [[ -n "${CARGO_HOME:-}" ]]; then MAPS+=("$CARGO_HOME=tools"); fi
if [[ -n "${RUSTUP_HOME:-}" ]]; then MAPS+=("$RUSTUP_HOME=tools"); fi
MAPS+=("$ROOT=.")
if [[ -n "${CARGO_TARGET_DIR:-}" ]]; then MAPS+=("$CARGO_TARGET_DIR=target"); fi

RUSTFLAGS_JOINED=""
for m in "${MAPS[@]}"; do
    flag="--remap-path-prefix=$m"
    if [[ -z "$RUSTFLAGS_JOINED" ]]; then
        RUSTFLAGS_JOINED="$flag"
    else
        RUSTFLAGS_JOINED="${RUSTFLAGS_JOINED}${SEP}${flag}"
    fi
done
export CARGO_ENCODED_RUSTFLAGS="$RUSTFLAGS_JOINED"

cargo build --release --locked --manifest-path "$ROOT/Cargo.toml"

BIN="$TARGET_DIR/release/wazuh-aquarium"
VERSION="$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$ROOT/Cargo.toml" | head -n1)"
NAME="wazuh-aquarium-$VERSION-linux-$(uname -m)"
[[ -z "${2:-}" ]] || NAME="$NAME-private"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$STAGE/$NAME"

install -m 755 "$BIN" "$STAGE/$NAME/wazuh-aquarium"
"$BIN" --size 256x256 --icon "$STAGE/$NAME/wazuh-aquarium.png"
install -m 644 "$ROOT/LICENSE" "$ROOT/THIRD-PARTY.md" "$STAGE/$NAME/"

install -m 755 "$ROOT/desktop/install.sh" "$STAGE/$NAME/"
install -m 644 "$ROOT"/desktop/*.desktop "$STAGE/$NAME/"
install -m 644 "$SETTINGS" "$STAGE/$NAME/settings.txt"
install -d "$STAGE/$NAME/server"
install -m 644 "$ROOT"/server/{aquarium_feed.py,install_feed.sh,aquarium-collect.service,aquarium-feed.service,example-server.json,example-wazuh.json} "$STAGE/$NAME/server/"

# Owner and group are written as root so that the archive does not carry the builder's name.
tar -C "$STAGE" --owner=0 --group=0 --numeric-owner -czf "$OUT_DIR/$NAME.tar.gz" "$NAME"

echo "Built $OUT_DIR/$NAME.tar.gz"
