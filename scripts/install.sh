#!/bin/sh
# Test, build, smoke-test, then install fishlock atomically with a rollback copy.
# Any failing step aborts before the install (set -e).
set -eu

cd "$(dirname "$0")/.."
BIN_DIR="${FISHLOCK_BIN_DIR:-$HOME/.cargo/bin}"
DEST="$BIN_DIR/fishlock"
TMP="$BIN_DIR/.fishlock.new"

# Always build into ./target: the smoke test and the copy below read target/release, never a CARGO_TARGET_DIR or config target-dir.
unset CARGO_TARGET_DIR CARGO_BUILD_TARGET
cargo test --target-dir target
# If cargo still puts the binary elsewhere, the smoke test must fail instead of passing an old one.
rm -f target/release/fishlock
cargo build --release --target-dir target
cargo test --release --target-dir target
# Invisible windows: safe while working, fails if a saver dies or never draws.
target/release/fishlock smoke --secs 10

old_size=none
if [ -e "$DEST" ]; then
  old_size=$(wc -c <"$DEST")
  if cmp -s target/release/fishlock "$DEST"; then
    # Same binary: keep the existing rollback copy (.prev) instead of overwriting it with this one.
    echo "fishlock is already installed ($old_size bytes, identical); nothing to do"
    exit 0
  fi
  # Copies go through a temp name + rename, so an interrupted copy is never kept as a rollback.
  # The pre-project version, kept forever: never overwritten once it exists.
  if [ ! -e "$DEST.v1" ]; then
    cp -p "$DEST" "$BIN_DIR/.fishlock.v1.tmp"
    mv -f "$BIN_DIR/.fishlock.v1.tmp" "$DEST.v1"
  fi
  cp -p "$DEST" "$BIN_DIR/.fishlock.prev.tmp"
  mv -f "$BIN_DIR/.fishlock.prev.tmp" "$DEST.prev"
fi

# Copy beside the target, then rename: the screen may be locking right now, and
# rename never exposes a half-written binary or hits "Text file busy".
cp target/release/fishlock "$TMP"
mv -f "$TMP" "$DEST"

echo "fishlock installed: previous $old_size bytes, new $(wc -c <"$DEST") bytes"
echo "rollback (atomic, works while a saver runs):"
echo "  cp -p $DEST.prev $TMP && mv -f $TMP $DEST"
