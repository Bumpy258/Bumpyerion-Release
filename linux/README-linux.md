# Bumpyerion for Linux

A fast, lightweight browser built with Rust. It uses the system WebKitGTK engine, so it is a small download.

## Install

Needs Ubuntu 22.04+/Debian 12+ (x86_64) with these packages (most desktops already have them):

    sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0 libxdo3

Then:

    tar -xzf Bumpyerion-linux-x86_64.tar.gz
    cd Ferrox-linux-x86_64
    ./install.sh

Bumpyerion appears in your app menu (and on the Desktop if you have one). Remove it with `./uninstall.sh`.

Optional: `sudo apt install imagemagick xclip` for screenshots and copying them to the clipboard.

## Notes

- Bumpyerion runs through X11 (XWayland on Wayland desktops).
- Panels that are not pinned close when you click the page or top bar. Closing them when you switch to another app is Windows-only.
- Picture-in-Picture opacity is Windows-only.
- Bumpyerion updates itself when you close it (Settings > Updates). Versions before 0.2.0.13 have to be updated once by hand.
- Settings, bookmarks and the password vault live in `~/.config/ferrox`.

## Build it yourself

    ./build-linux.sh

This installs the build packages (asks for sudo), builds, and writes `Ferrox-linux-x86_64.tar.gz`.
