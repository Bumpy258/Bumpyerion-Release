#!/usr/bin/env bash
# Builds Bumpyerion on Linux (Ubuntu/Debian) and packages Ferrox-linux-x86_64.tar.gz
set -e
cd "$(dirname "$0")"

if command -v apt-get >/dev/null; then
  need=""
  for p in build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev; do
    dpkg -s "$p" >/dev/null 2>&1 || need="$need $p"
  done
  if [ -n "$need" ]; then
    echo "Installing build packages:$need"
    sudo apt-get update && sudo apt-get install -y $need
  fi
fi
command -v cargo >/dev/null || { echo "Rust is missing. Install it from https://rustup.rs and run this again."; exit 1; }

cargo build --release

OUT="Ferrox-linux-x86_64"
rm -rf "$OUT" "$OUT.tar.gz"
mkdir "$OUT"
cp target/release/bumpyerion "$OUT/ferrox" # the updater looks for this name
strip "$OUT/ferrox" 2>/dev/null || true
cp linux/install.sh linux/uninstall.sh linux/ferrox.desktop linux/ferrox-256.png "$OUT/"
cp linux/README-linux.md "$OUT/README.md"
chmod +x "$OUT/install.sh" "$OUT/uninstall.sh" "$OUT/ferrox"
tar -czf "$OUT.tar.gz" "$OUT"
rm -rf "$OUT"
echo "Done: $OUT.tar.gz"
