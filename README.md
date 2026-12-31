# Bumpyerion

**A fast, lightweight gaming browser built with Rust, for Windows and Linux.**

[**Download for Windows**](https://github.com/Bumpy258/Bumpyerion-Release/releases/latest/download/Bumpyerion-Setup.exe) · [**Download for Linux**](https://github.com/Bumpy258/Bumpyerion-Release/releases/latest/download/Bumpyerion-linux-x86_64.tar.gz) · [All versions](https://github.com/Bumpy258/Bumpyerion-Release/releases)

## Why I made it

It started with one question: *what if there was a browser like Opera GX, but made with Rust?*

I like what gaming browsers do. You can cap the memory, put your apps in the sidebar and make it look the way you want. I wanted that in something small, that I could change myself whenever an idea came up. So Bumpyerion began as a window with tabs, and grew one feature and one bug at a time. My friends use it now too, one of them on Linux.

It was called Ferrox until December 2026. The new name comes from mine, Bumpy.

## What it does

**For gaming**
- Steam sales and events on the start page, with a countdown
- Alerts when a game you follow goes on sale, or a new game is free to keep
- Game mode: when a Steam game starts, background tabs sleep and Bumpyerion uses less internet
- Price history, reviews and Steam Deck links on Steam game pages
- Limits for memory and network use

**For every day**
- Sidebar apps: Discord, Twitch, YouTube and any site you add
- Ad and tracker blocker, cookie banner hiding, HTTPS-only mode
- Password vault that is locked with your own master password
- Picture-in-picture, split view, workspaces, notes and a reading list
- Bookmarks import from Opera, Opera GX, Chrome, Edge, Brave and Vivaldi

**To make it yours**
- Animated themes such as Neon City, Code Rain and Frutiger Aero, or make your own
- A start page you can rearrange
- 🙏 *Pray to Gabe. The discounts will come.*

## Install

**Windows 10 or 11:** download and run `Bumpyerion-Setup.exe`. Windows may show a blue "Windows protected your PC" warning, because the installer isn't signed. If you got it from this page, choose **More info**, then **Run anyway**.

**Linux (64-bit, made on Ubuntu 24.04):**
```
tar -xzf Bumpyerion-linux-x86_64.tar.gz
cd Ferrox-linux-x86_64
./install.sh
```

The files still have the old name, Ferrox, so that older versions can find their updates.

After that, Bumpyerion updates itself. If a new version has a problem, **Settings > Updates > Go back one version** puts the last one back.

## Privacy

Your bookmarks, history, passwords and notes stay on your computer. Bumpyerion has no account and collects nothing about you. The start page asks Steam, GamerPower and the news sites you pick for their public lists. Search suggestions send what you type in the address bar to Google; you can turn that off in Settings.

## Found a bug?

In Bumpyerion, open **Settings > Updates > Make a problem report**, read the file, and add it to a [new issue](https://github.com/Bumpy258/Bumpyerion-Release/issues).

## For developers

[How it works and how to build it](docs/TECHNICAL.md). Websites are shown by the engine your system already has (WebView2 on Windows, WebKitGTK on Linux), so Bumpyerion stays small.

## License

[MIT](LICENSE). Bumpyerion is a hobby project. It isn't connected to Opera, Valve, Epic Games or any other company named here.
