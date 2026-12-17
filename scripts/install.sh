#!/bin/sh
# Test, build, smoke-test, then install fishlock atomically with a rollback copy.
# Any failing step aborts before the install (set -e).
set -eu

cd "$(dirname "$0")/.."
BIN_DIR="${FISHLOCK_BIN_DIR:-$HOME/.cargo/bin}"
DEST="$BIN_DIR/fishlock"
TMP="$BIN_DIR/.fishlock.new"

cargo test
cargo build --release
cargo test --release
# Invisible windows: safe while working, fails if a saver dies or never draws.
target/release/fishlock smoke --secs 10

old_size=none
if [ -e "$DEST" ]; then
  old_size=$(wc -c <"$DEST")
  # The pre-project version, kept forever: never overwritten once it exists.
  [ -e "$DEST.v1" ] || cp -p "$DEST" "$DEST.v1"
  cp -p "$DEST" "$DEST.prev"
fi

# Copy beside the target, then rename: the screen may be locking right now, and
# rename never exposes a half-written binary or hits "Text file busy".
cp target/release/fishlock "$TMP"
mv -f "$TMP" "$DEST"

echo "fishlock installed: previous $old_size bytes, new $(wc -c <"$DEST") bytes"
echo "rollback (atomic, works while a saver runs):"
echo "  cp -p $DEST.prev $TMP && mv -f $TMP $DEST"
