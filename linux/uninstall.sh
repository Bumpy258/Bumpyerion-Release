#!/usr/bin/env bash
# Removes Bumpyerion. Your settings, bookmarks and passwords in ~/.config/ferrox are kept unless you pass --purge.
pkill -x ferrox 2>/dev/null || true
rm -f "$HOME/.local/bin/ferrox" "$HOME/.local/share/applications/ferrox.desktop" \
      "$HOME/.local/share/icons/hicolor/256x256/apps/ferrox.png"
DESK="$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")"
rm -f "$DESK/Ferrox.desktop" "$DESK/Bumpyerion.desktop"
if [ "$1" = "--purge" ]; then rm -rf "$HOME/.config/ferrox"; echo "Removed Bumpyerion and its data."; else echo "Removed Bumpyerion. Your data in ~/.config/ferrox was kept (use --purge to delete it)."; fi
