#!/usr/bin/env bash
# Installs Bumpyerion for the current user (no sudo needed). Run it from the unpacked folder.
set -e
cd "$(dirname "$0")"
[ -x ./ferrox ] || { echo "Can't find ./ferrox next to install.sh. Unpack the whole archive first."; exit 1; }

BIN="$HOME/.local/bin"
APPS="$HOME/.local/share/applications"
ICONS="$HOME/.local/share/icons/hicolor/256x256/apps"
mkdir -p "$BIN" "$APPS" "$ICONS"

# stop an old copy so the file can be replaced
pkill -x ferrox 2>/dev/null || true
sleep 0.5

install -m 755 ./ferrox "$BIN/ferrox"
install -m 644 ./ferrox-256.png "$ICONS/ferrox.png"
sed "s|@EXEC@|$BIN/ferrox|" ./ferrox.desktop > "$APPS/ferrox.desktop"
chmod 644 "$APPS/ferrox.desktop"

command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" 2>/dev/null || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

# optional desktop shortcut
DESK="$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")"
if [ -d "$DESK" ]; then
  rm -f "$DESK/Ferrox.desktop"
  cp "$APPS/ferrox.desktop" "$DESK/Bumpyerion.desktop"
  chmod +x "$DESK/Bumpyerion.desktop"
  command -v gio >/dev/null && gio set "$DESK/Bumpyerion.desktop" metadata::trusted true 2>/dev/null || true
fi

echo "Bumpyerion is installed. Find it in your app menu, or run: $BIN/ferrox"
case ":$PATH:" in *":$BIN:"*) ;; *) echo "(Add $BIN to your PATH to start it by typing 'ferrox'.)";; esac
echo
echo "Optional extras: sudo apt install imagemagick xclip   (screenshots and copying them)"
echo "To make it your default browser, open Bumpyerion > Settings, or run: xdg-settings set default-web-browser ferrox.desktop"
