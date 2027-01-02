# Bumpyerion: technical notes

A gaming-flavoured browser shell written in Rust, with a focus on speed and resource control.
It uses the system webview (WebView2 on Windows) through `wry` + `tao`, so it renders
real websites; the browser UI and all the "Bumpy" features are Rust + a little HTML/JS.

## Build (Windows)

1. Install Rust (https://rustup.rs) and the Microsoft C++ Build Tools.
2. WebView2 runtime ships with Windows 10/11.
3. `cargo run --release`

## Features

| Feature | How it works |
|---|---|
| Tabs, address bar, sidebar | Chrome UI in `src/ui.html`; each tab is a child webview |
| Bumpy Control: RAM limiter | Samples Bumpyerion + webview child processes; over the cap, sleeps the least-recently-used background tab |
| Bumpy Control: network limiter | Shared token bucket in the local proxy (`src/proxy.rs`) |
| Hot tabs killer | Sleep idle tabs after N minutes, or sleep all background tabs now |
| Bumpy Cleaner | `clear_all_browsing_data()` on the webview profile |
| Ad / tracker blocker | Domain blocklist in the local proxy, also covers HTTPS (CONNECT) |
| Themes | 5 accent themes, saved to `%APPDATA%\ferrox\settings.json` |
| Downloads | Saved to your Downloads folder (no overwrite), list in the sidebar; program files can only be revealed, never launched, from the list |
| Bookmarks, history | Star button / Ctrl+D; searchable history (last 3000 pages); stored in `%APPDATA%\ferrox` |
| Restore tabs | Reopens last session on start; only the active tab loads, the rest wait asleep |
| Shortcuts that work inside pages | Ctrl+T/W/L/F/D/H/J/R, Ctrl+/-/0 zoom, Ctrl+Tab, Alt+Left/Right, F5 |
| Find in page, zoom, tab icons, Back/Forward greying | Ctrl+F, per-tab zoom, `/favicon.ico`, Navigation API |
| Address bar suggestions | History/bookmark matches, finish-the-address-as-you-type, search suggestions (Google, falling back to DuckDuckGo), and a free "Google AI Mode" shortcut. Each part has its own switch in Settings |
| AI assist (optional, off by default) | Quick answers from Anthropic's API with *your own* key; daily question limit and token counter; see the warning below |
| Layout switches | Sidebar, tab bar and bookmarks bar can each be hidden in Settings |
| Password memory | Offers to save logins after you sign in; stored in an encrypted vault (`vault.json`) opened with a master password; fill with one click; auto-locks when idle |
| Installer | `build-installer.ps1` + `installer.iss` (Inno Setup) -> `installer\Ferrox-Setup.exe` |
| Corner (start page) | Search box, store links, free-game giveaways feed, synthesised ambient sound |

## Password vault: how it works

* Saved logins live in `%APPDATA%\ferrox\vault.json`, encrypted with AES-256-GCM. The key is derived from your
  master password with Argon2id and a random salt. The master password is never stored, so it can't be recovered.
* Bumpyerion only offers to save and fill on HTTPS sites (and localhost). A login is filled only when you click Fill,
  and only into the exact site it was saved for.
* Not included yet: password generator, import/export, changing the master password, sync.

## AI assist: usage and privacy

Off by default. When you turn it on, each question is sent to Anthropic's API with your own API key,
so it uses your Anthropic API credits (not a Claude chat subscription). Only the text you type is sent.
Answers are capped at about 400 tokens and there is a daily question limit (default 20). Real charges are
shown only in the Anthropic Console. The key is stored unencrypted in `%APPDATA%\ferrox\settings.json`.

## Updates

Bumpyerion updates itself on Windows and Linux (`src/update.rs`). It looks at the newest GitHub release of the repo in `update-repo.txt` 12 seconds after starting and every four hours, downloads the file for its system, checks it (size, GitHub's SHA-256 when given, file type; on Linux also that the program starts) and installs it when Bumpyerion closes, or at once with the **Update** button. Settings > Updates: Automatic, Ask me first, Off.

Only a normally installed copy replaces itself, not one started from `target/`. After three failed installs of the same version it is only offered as a download. Whoever can publish releases in that repo can update every copy, so protect the GitHub account with two-factor login.

To ship an update:

1. Raise the number in `revision.txt` (and, for a major update only, `version` in `Cargo.toml` and `AppVersion` in `installer.iss`), and rewrite `WHATS_NEW` in `src/ui.html`.
2. Run `build-installer.ps1`.
3. On GitHub, create a **new** release tagged with the full number, like `v0.2.0.13`, and attach `Ferrox-Setup.exe` and `Ferrox-linux-x86_64.tar.gz`. Keep those names: the updater looks for them.

## Sidebar sites and the side panel

- Click the **+** under the sidebar icons to add, remove and reorder sites (Facebook, Messenger, Instagram, X, TikTok, WhatsApp, Telegram, Spotify, Netflix, Discord, Twitch, YouTube, Reddit, Gmail, Pinterest, LinkedIn, Claude, or any address). Icons are each site's own favicon; a letter shows if it can't load.
- A click opens the site in a **resizable side panel** on the left (drag the divider; the width is remembered). The header has reload, open in current tab, open in new tab and close. Clicking the same icon again closes it. The pin button docks the panel (page shifts right) or lets it float over the page (it closes when you click the page or switch tabs); the home button returns to the site's start page. A number on the icon shows unread "(N)" counts from the page title.
- Settings > "Sidebar icons open in" switches between side panel, current tab and new tab. Ctrl+click or middle-click always opens a new tab.

## Privacy and security

Open it from the padlock in the address bar.
- **Private tab** (Ctrl+Shift+N): own in-private session, no history, no saved passwords, never put to sleep, not restored next start.
- **HTTPS-only mode**, **tracking-link cleaner** (utm_, fbclid, gclid...), **Do-Not-Track / Global Privacy Control** signal, **pop-up blocker**.
- **Permission blocks** for camera, microphone, location and notifications; everything else asks the normal Windows way.
- **Clear data on exit**: history and tabs are cleared when you close; cookies and cache are cleared at the next start.
- **App lock** (Ctrl+Shift+L): needs the password vault; Bumpyerion asks for the master password at start.
- **Picture-in-picture**: hover a video and press the PiP button, or press Alt+P.

Honest limits: Bumpyerion cannot block all third-party cookies or stop fingerprinting (the Windows web view doesn't allow it). The Do-Not-Track/GPC signal is set by script on the page, so a few sites may not see it. Changes to pop-up, signal and PiP settings apply to pages opened afterwards.

## Picture-in-picture, side panel options (v3.1)

- **PiP** (button over a video, or Alt+P; press again or Esc to close): Windows' web view has no built-in picture-in-picture, so Bumpyerion opens its own small always-on-top window. It reopens the page there at the same moment, showing only the player (on YouTube and Twitch the whole player, so the site's own CC and controls work). Move the mouse over the window for see-through buttons (100/75/50/30%). The original video is paused. Videos that need you to be on the page (some live streams, DRM) may not carry over.
- **Unpinned side panel** can be resized: drag its right edge.
- **Keep panels loaded after closing** (Settings > Side panel, off by default, with a usage warning): closed panels stay running hidden, so chats and music continue and reopening is instant. They use extra memory and CPU; Bumpyerion unloads them if you hit your RAM limit or after the idle-sleep time, and there is an "Unload all" button.

## Bookmarks: right-click and folders

Right-click a bookmark (on the bar or in the Bookmarks panel, or click its pencil) to open it, open in a new tab, rename, move it to another or a new folder, or delete it. Right-click a folder to rename it, delete it and keep its bookmarks, or delete it with its bookmarks (asks twice). "Speed Dial" can't be renamed.

## Default browser

The installer registers Bumpyerion with Windows. In Settings > Default browser, click **Make Bumpyerion my default browser**; Windows opens its Default apps page and you pick Bumpyerion for web links (http/https) and .html files. After that, links from other programs open in a tab of the Bumpyerion that is already running (or start it). Windows doesn't let any app set this silently.

## v4 features

- **Menu** opens as an overlay on top of the page (the page keeps its size, like the floating side panel). Esc, a click on the page or a click on the toolbar closes it.
- **Search open tabs** (Ctrl+Shift+A): finds tabs by title or address, sleeping ones too.
- **Tab hover card**: hover a tab for its full title, site and state (sleeping, playing, pinned). It is text only, with no page screenshot.
- **Workspaces** (Menu > Workspaces): save the open pages as a named set, switch to it (replaces your tabs) or add it.
- **Downloads**: a spinner on the toolbar button while something downloads, and **Retry** on failed ones. The web view gives no pause or cancel, so those aren't offered.
- **Find in page** (Ctrl+F): match count (3 of 12), highlight all, match case.
- **Site settings** (Menu): your per-site zoom/dark/ad choices with Reset, the global permission state, and the "never sleep" list.
- **Password health** (Passwords, vault unlocked): flags reused and weak passwords. Checked locally in the app; passwords never reach the page.
- **Clear history by time**: last hour, day, 7 days or all. Cookies and cache can only be cleared all at once (Bumpy Cleaner).
- **Bumpy Control presets**: Gaming, Work, Battery saver set RAM cap, network cap and idle sleep together.
- **Never sleep sites**: right-click a tab > Never sleep this site (a bell shows on the tab).
- **Start page background**: a colour or your own picture (Settings).
- **Zoom badge** in the address bar (click to reset), **Ctrl+click** a link to open it in a background tab, and **Move to side panel** in the tab menu.
- **Look**: Dark, Light, Match Windows, or Light by day. This changes Bumpyerion's toolbar and panels; websites and the start page keep their own look.

## Drag and drop

- **Tabs**: drag to reorder (a pinned tab stays in the pinned area; dropping next to a grouped tab joins its group).
- **Sidebar icons**: drag up or down to reorder.
- **Bookmarks**: on the bar or in the Bookmarks panel, drag a bookmark onto a folder to file it, drop it before or after another bookmark to reorder, or drop it on the empty bar (or the "No folder" chip) to take it out of a folder. Esc cancels a drag.

## Everyday features (v3)

- **Menu button** (top right): one button that holds New tab, zoom, find, split view, screenshot, reader and dark mode, History, Downloads, Bookmarks, Passwords, AI assist, Bumpy Control, Bumpy Cleaner, Privacy, Sidebar sites, Settings, Update and Exit. Settings > Layout can show the old toolbar icons next to it.

- **F logo** (top-left): home, opens Bumpy Corner. Bumpy Corner shows a **Speed Dial** of tiles: bookmarks in a folder named "Speed Dial" (or all bookmarks), then your most visited sites.
- **Bookmark folders**: pick a folder for each bookmark in the Bookmarks panel; folders show as chips on the bookmarks bar.
- **Tabs**: right-click a tab for pin, mute, duplicate, split view and a colour group. Pinned tabs are small and kept at the left; click a group label to collapse it. **Ctrl+Shift+T** reopens a closed tab. A speaker icon shows a tab playing sound (click to mute); tabs playing sound are never put to sleep.
- **Split view**: right-click another tab and choose "Show next to the current tab". Click the other half's tab to swap.
- **Command palette** (Ctrl+K): type a command, a sidebar site or an open tab. Settings > Custom shortcuts lets you bind your own keys.
- **Per-site settings** (padlock panel): zoom (also remembered when you press Ctrl +/-), pause the ad blocker for the site's own addresses, dark look (Alt+D).
- **Reader mode** (Alt+R) and **screenshots** (command palette; saved to Pictures\Bumpyerion).
- **Import** bookmarks (HTML) and passwords (CSV) from Chrome, Edge or Opera in Settings.
- **Update**: after "Check now" finds a release with an .exe, "Install now" downloads it from your update repo, runs it and closes Bumpyerion. The installer isn't code-signed, so only point it at a repo you control.

Limits: mute works by muting the page's own audio/video elements (some players can fight it, and sound inside embedded frames isn't detected). Pausing the ad blocker for a site doesn't unblock third-party ads on it. Screenshots capture what's on screen, so keep the window uncovered. Split view is two pages side by side, not a tiling system.

## Known limits

* No CPU limiter: the CPU number is shown but not enforced.
* No extensions or profiles yet; no bookmarks bar or folders.
* Download progress is shown as Downloading/Done (no percentage), and there is no pause or cancel.
* Proxy and settings code have unit tests (`cargo test`); the window code was written
  against the wry 0.58 / tao 0.38 APIs but has not been compiled or run yet.


## What's new (v5)

- **Import from other browsers**: Settings > "Switch from another browser" finds Opera, Opera GX, Chrome, Edge, Brave and Vivaldi and copies their bookmarks. History and saved passwords are not imported (they are stored in protected formats); use the password CSV import for passwords.
- **Ctrl+Tab recent tabs**: Ctrl+Tab jumps to the tab you used before; keep pressing to go further back. Ctrl+PageDown / Ctrl+PageUp move left to right. Turn the recent-tab behaviour off in Settings.
- **Page scripts** (Menu > Page scripts): small CSS or JavaScript snippets that run on the sites you choose. Only add code you trust.
- **Cookie banner blocker**: hides common "accept cookies" pop-ups (Settings, on by default).
- **Screenshot an area** (Ctrl+Shift+S): drag to select, then copy and/or save to Pictures\Bumpyerion.
- **Side panel floats over the page**: the page no longer shrinks when a side panel is open. Pin keeps the panel open when you click the page or switch tabs.

## Bumpy Notes (optional)

Settings > "Learn my habits (Bumpy Notes)", or Menu > Bumpy Notes. Bumpyerion counts which sites and features you use (site names only, on this computer, never in private tabs). Simple rules, with no AI, turn the counts into suggestions: add a favourite site to the sidebar, save a morning workspace, switch to follow-the-time appearance, and so on. You can dismiss a suggestion for good, stop tracking a site, export the data (Downloads\ferrox-habits.json) or clear everything. An optional "Summarize with AI" button sends about 500 characters of counts to your AI key, only when you press it, and counts as one AI question.

## Panels float over the page

Settings, Sidebar sites, History, Downloads, Bookmarks, Bumpy Notes and the other right-hand panels now open as an overlay (like Menu), so the page no longer shrinks. Small right-click menus for bookmarks and tabs still dock at the side. Dragging a bookmark from the Bookmarks panel onto the bookmarks bar no longer works across the two (drag within the bar still does).

## Customizable Bumpy Corner

Open a new tab and press **Customize** (top right of the Corner).

- Remove or reorder any section (Speed Dial, Game stores, Steam specials, Giveaways, News, Game news, Ambient sound) and bring them back from the "Removed" list. Remove individual store tiles and Speed Dial sites too.
- Add your own stores or sites, with a colour (Steam is gold and pinned first by default) and your own RSS/Atom feeds (https only).
- News (BBC topics) and Game news (PC Gamer, GameSpot, Polygon, Rock Paper Shotgun) and Steam specials/top sellers are off by default. Turn them on from "Removed". When on, Bumpyerion downloads the feeds (cached 15 minutes); it only shows titles, sources and links.
- Look: accent colour, number of columns, compact spacing.
- Backup: Export gives text you can copy; Import applies it (it is checked before use). Reset restores the defaults.

## Downloads, panel lock, thinner sidebar

- **Downloads** now show cards with a file icon, size so far, speed, percentage and time left when the server reports the size (otherwise a moving bar). Finished downloads can be opened, shown in their folder or removed one by one. If Windows never reports a download as finished, Bumpyerion marks it done once the file stops growing. Note: the Bumpy Control network limiter also slows downloads, so set it to Off if downloads feel slow.
- **Panels** (Settings, History, Downloads...) have a lock button next to the close button. Unlocked (default), a panel closes when you click anywhere outside it. Locked, it stays open.
- The left sidebar is thinner (46 px instead of 58 px).

- **Cancel a download**: running downloads have a Cancel button. Windows' browser engine gives apps no direct way to stop a download, so Bumpyerion closes the download's network connection through its own proxy, refuses that server for about 12 seconds so the browser can't quietly resume, and deletes the partial file. Other connections that were busy at the same moment (for example a video playing in another tab) can be cut too and will reconnect.

## Top bar size

Settings → Theme → **Top bar size** has 7 steps: Super Thinnier, Thinnier, Thin (default), Medium, Thick, Thickier, Super Thick. It scales the tab bar and the address bar row together (buttons, text and the address box too).

## Version

Settings shows `v<version>.<revision>` (for example v0.2.0.1). The updater compares the full number with the newest GitHub release tag. `revision.txt` is a build counter that is bumped for every new zip and reset on a major version.

## Pin and lock on panels

Every panel has two buttons next to the close button. **Lock** (🔒/🔓) decides auto-close: unlocked panels close when you click the page, locked ones stay open. **Pin** (📌) decides shrinking: a pinned panel docks and the page shrinks to make room, an unpinned one floats over the page. This works for the right-hand panels and for the sidebar-site side panel.

An unlocked panel now closes when you click the top bar, a tab, the page, or another app. The app itself decides this, so it no longer depends on what the page script thinks is open.

Unlocked panels are also watched natively on Windows: if another app takes the foreground, or you click anywhere in the Bumpyerion window outside the panel, the panel closes, even if the page scripts missed it. Coming back to Bumpyerion re-syncs every view.

## Panels: one Pin button (replaces Lock)

Every panel has a single 📌 button, like Opera GX. **Pinned:** the panel docks, the page shrinks to make room, and the panel stays open. **Unpinned:** it floats over the page and closes when you click the page, the top bar or another app. The old Lock button is gone; panels you had locked start out pinned.

## v0.2.0.6 additions

- **Mute all tabs:** Menu > "Mute or unmute all tabs" (or Ctrl+K). Right-click a tab > "Always mute <site>" keeps a site muted; the list is in Settings.
- **Address bar shortcuts:** type `yt funny cats`, `g`, `w`, `gh`, `r`, `a` or `steam`, a space, then your words. Edit the list in Settings > Browsing.
- **Print or save as PDF:** Ctrl+P or Menu. Pick "Microsoft Print to PDF" in the print window to save a PDF.
- **Reading list:** Menu > Reading list, or "Add to reading list". Stored in `reading.json` next to your settings.
- **Right-click menus** for tabs and bookmarks now float over the page like every other panel and return to the panel they came from.

## Windows and Linux (v0.2.0.7)

One source tree, two packages.

- **Windows:** `build-installer.ps1` builds `installer\Ferrox-Setup.exe` (WebView2).
- **Linux (Ubuntu/Debian, x86_64):** `build-linux.sh` builds `Ferrox-linux-x86_64.tar.gz` (WebKitGTK). It holds the app, `install.sh`, `uninstall.sh`, a `.desktop` file and an icon. See `linux/README-linux.md`.

Both go on the same GitHub release. Each system's Update button picks its own file: `.exe` on Windows, `.tar.gz` on Linux. 

    gh release upload v0.2.0 installer\Ferrox-Setup.exe --repo Bumpy258/Ferrox-Release --clobber
    gh release upload v0.2.0 Ferrox-linux-x86_64.tar.gz --repo Bumpy258/Ferrox-Release --clobber

Linux differences: runs through X11/XWayland; panels do not close when you switch to another app; PiP opacity is a no-op; screenshots need ImageMagick (or maim/scrot) and copying them needs xclip or wl-clipboard; unshowable files (zips, installers) are saved as downloads.

## v0.2.0.11 additions

- **Big ad list:** about 90,000 hosts from [StevenBlack/hosts](https://github.com/StevenBlack/hosts) (MIT), downloaded to `blocklist.txt` in the settings folder and refreshed weekly. Switch in Bumpy Cleaner.
- **Suggested passwords** on sign-up forms (follows the "offer to save passwords" setting).
- **Backup and restore** in Settings. A restore is applied at the next start; replaced files are kept as `.old`.
- **History search** covers everything saved (3,000 visits).
- **What's new** opens once after an update. Rewrite `WHATS_NEW` in `src/ui.html` for every release.
- **Volume per tab** in the tab's right-click menu. Works on video and audio elements, not on sites that mix sound themselves (some games).
- **Heaviest tabs** in Bumpy Control (Windows): script memory as reported by the page.
- **Extensions** (Windows, experimental, off by default): unzipped Chrome extensions in `extensions` in the settings folder.

## v0.2.0.12 additions

- **Themes** (Menu > Themes): nine themes, eight of them animated, plus the five colours. A theme is a `Look` (8 colours and an animation) in `settings.json`; the list is `THEMES` in `src/ui.html`, and the animations are `FX` in `src/corner.html`.
- **Theme maker:** four colours and an animation. Share a theme as a `.ferrox-theme.json` file. Files from others are reduced to plain colours and a known animation name.
- **Animations** (Off, Calm, Full) run on the start page only, at about 30 pictures a second. They pause when the tab is hidden, Bumpyerion is minimised or (Windows) another app is in front, and respect the system's "reduce motion" setting.
- **Side panels stay awake** after closing (`awake_panels`). Right-click an icon, or the moon on the panel: Sleep. Replaces the memory button.
- **Bookmarks bar:** folders open as dropdowns with site icons, icon-only bookmarks, a >> button for what doesn't fit, and the star opens an editor for name and folder.

## v0.2.0.14 additions

- **Shorter Menu and Settings:** the Menu keeps the everyday things and has two lists, This page and More tools. Settings has groups (`SET_CATS` in `src/ui.html`, by card title) and a search box. A new settings card must be added to a group; a test checks this.
- **Update pop-up** (`TOAST_HTML`), once per version, never while Bumpyerion is not in front.
- **Linux:** X11 errors about windows that just closed no longer end the program (`survive_x_errors`).

## v0.2.0.15: Steam

- **Game mode** (Bumpy Control): while a Steam game runs, background tabs sleep, animations stop, the network cap applies and updates wait. `NOT_GAMES` lists Steam apps that don't count.
- **Helper buttons** on Steam game pages: SteamDB, IsThereAnyDeal, Steam reviews, ProtonDB, PCGamingWiki. Switch in Settings > Browsing.
- **Linux:** the RAM number no longer counts threads as programs.

## v0.2.0.16: Steam events and calmer news

- **Steam events banner** on the start page (`EVENTS` in `src/corner.html`): dates come from Valve's public calendar. Add the next ones there when Valve announces them. The meme messages (`MEMES`) can be switched off in Customize.
- **Game news** replaced My Steam games: official Steam news of the four games you played last, or of a few popular games without Steam. Other sites are off until picked in Customize. "Hide drama headlines" (`DRAMA`) and your own blocked words go by whole words in the headline; they cannot judge what an article says.
- An older start page setup is changed once (`v: 3` in the setup).
- **Dots in the Menu** (`news()` in `src/ui.html`): update, password to save, downloads. Update and download dots go away once that panel was opened, the password dot when it was saved or dismissed.
- **Settings group** is stored as `set_cat`, because the Menu and the floating panel are separate web views.

## v0.2.0.17: sign-in windows

- Popups with a size (Sign in with Google and similar) open as a small window that stays linked to the page, instead of a tab that could never report back (`is_popup`, on Linux `linux_popups`). Links and windows without a size still open as tabs. On Windows it is WebView2's own popup window; pages can only open one shortly after a click or key press.

## v0.2.0.18: alerts, going back, problem reports

- **Alerts** (`src/alerts.rs`, `alerts.json`): prices of followed games from Steam's `appdetails`, free games from GamerPower, every three hours. The first look only remembers what is there. The bell on a Steam page can only follow the game of that tab's address.
- **Steam events** are in `events.json` at the top of the repo. Bumpyerion has a copy inside and reads the newer one from `main`, so new dates need no new version.
- **Go back one version** (`update::go_back`): installs the newest release before this one, never older than `OLDEST`, and sets updates to "ask" because the older version would otherwise update itself again at once.
- **Problem report** (`src/problems.rs`): `problems.log` keeps errors without web addresses or the home folder. The file `running` tells whether the last run closed normally.
- **Faster downloads on Windows:** feeds and checks use the `curl.exe` that comes with Windows, and PowerShell only when that can't connect.

## v0.2.0.19: downloads

- **Same file name** (`same_name`, `store::same_name`): the web engine renames "a.zip" to "a (1).zip" before Bumpyerion hears about it, so the original name is worked out first. The older file is replaced in one step after the new one is complete; if that fails, both stay.
- **Deleted** in the list means the file isn't at its place any more. It is checked while the Downloads panel is open.
- **No empty tab** (`leave_empty_tab`): pages report that they are on screen (`shown`). A tab that never did and starts a download is closed. Its hidden page lives on until the download ends.
- `tests/windows/downloads.ps1` checks this with the real program on GitHub.

## v0.2.0.20: side panels in front

- Every page and panel is its own window, and a new one starts in front of the others. `restack()` puts them back in order (page, side panel, its header, panels, menu, pop-up) after a page is created, shown or focused and when a kept panel comes back. A new floating view must be added to its list.
- `tests/windows/panel_order.ps1` checks the order with the real program on GitHub.

## v0.2.0.21: What's new and the welcome tour

- **`news.json`** is the one list of changes: Bumpyerion shows it (`"__NEWS__"` in `src/ui.html`) and GitHub makes the release notes from its first entry. Each line: label (new, better, fixed), icon, title, text, and where "Try it" goes (a panel, or `settings:Group`).
- `BIG_PANELS` open as a card in the middle: What's new, and the welcome tour on the very first start.
- **Mute** on a side panel uses the web engine's own mute, so it also covers sounds that aren't a player on the page. Remembered in `muted_panels`.
- **Games you follow** is a start page section (`v: 4` in the setup adds it once).

## v0.2.0.22: download folder, Back and Forward

- **Download folder** (`download_dir`, `store::download_folder`): when it isn't there (a drive that is out), Downloads is used. Only the folder window can set it. "Ask for each file" downloads first and moves the finished file (`store::move_into`), also to another drive, never over another file.
- **Back and Forward** ask the web engine (`can_go`). The page's own `navigation.canGoBack` only knows its own site, so the buttons went grey after changing sites.
- `tests/windows/back_forward.ps1` checks both on GitHub.

## v0.2.0.23: several windows

- All windows run in one program and share settings, passwords, history and downloads. `Win` holds what each window has for itself (tabs, panels, menu, toolbar); `App::enter` swaps one window's parts into `App`, so all other code works on "the" window as before.
- Every event carries the window it came from (`Events`). Events about a page go to the window that has the page **now** (`window_of`). `settle` runs after each event: it opens and closes windows and refreshes the other ones.
- Something that must reach all windows needs `each_window`. A new per-window field must be added to `Win`, to `swap!` and to `open_window`.
- On Windows a page moves live (`move_view`). On Linux it loads again in the new window.
- `session.json` keeps extra windows in `more`; older versions only see the first window.
- `tests/windows/tab_windows.ps1` drags tabs with a real mouse on GitHub.

## v0.2.0.24: the floating tab

- `Ghost` is a tiny window beside the mouse that never takes the keyboard (GTK pop-up on Linux, a web view on Windows). The toolbar runs the drag and tells Rust with `tab_drag`, `tab_drag_move`, `tab_drag_end` and `tab_out`; Rust reads the mouse position itself.
- `join_target` finds the window under the mouse, `mark_target` lights up its tab bar.
- `snap_at` and `fill`: half a screen, without the taskbar (`work_area`).
- `session.json` keeps the place of every window; `Place::on_screen` ignores it when that screen is gone.

## v0.2.0.25: less memory

- **Hidden pages** (`Rest`, `rest_pages`, `save_memory`): 15 seconds after a tab, kept panel or minimised window goes out of sight, WebView2 is asked for its low memory level. Scripts keep running. Pages that play sound are left alone. Nothing like it exists on Linux.
- Measured on GitHub's Windows machine against v0.2.0.24 (`tests/windows/memory.ps1`, two runs each, private working set): YouTube, Steam and Wikipedia 403 → 231 MB; with a kept Discord panel and one small page 526 → 252 MB; three windows 558 → 386 MB. Windows may move part of it to disk instead of freeing it. `wake.ps1` checks that hidden pages run on and come back (33 to 110 ms, same as before).
- **Memory number** (`own_memory`): only what belongs to each program, as Task Manager shows. Before Windows 10 22H2 the old way of counting is used.
- **App lock**: `focus_lock` gives the lock screen the keyboard. Nothing may float over it.
- `SIDE_KEYS`: the shortcuts that also work from a side panel.

## v0.2.0.26: alerts

- `Note.kind` is one of `alerts::KINDS` (free, sale, update, new) or empty: empty ones (crash, download questions) always show. `wants(kind)` decides, with `alerts_off` and `alerts_quiet`.
- `alert_hours` (0, 3 or 24) and `Alerts::checked` decide when to ask again, also across restarts. Offline it tries again after ten minutes.
- `Alerts::past` in `alerts.json`: the last 40 sales and free games. The page opens one by its number, never by an address.
- Free alerts switched off forget what was seen, so switching them on again doesn't bring a flood.

## v0.2.0.27: pause and resume

- `dlop` (Windows) keeps WebView2's `DownloadOperation` of each running download, found by its file path. WebKitGTK has no pause, so there is no button on Linux.
- WebView2 reports a paused download as stopped: `DlDone` is ignored while `dlop::alive`.
- The operation dies with its page. `park` keeps the page of a closed tab, panel or window, hidden and silent, until its downloads end. A tab that downloads isn't put to sleep.
- Tested by `tests/windows/pause.ps1`.

## v0.2.0.28: Ferrox became Bumpyerion

These keep the old name on purpose:

- The settings folder `ferrox`, the program file `ferrox.exe`/`ferrox` and its folder on computers that had Ferrox. WebView2 keeps cookies and logins in `ferrox.exe.WebView2` beside the program.
- `Ferrox-Setup.exe` and `Ferrox-linux-x86_64.tar.gz`, the folder in that archive, the repo name, and the answer to `--version`. Versions before this one only accept updates that match them. **Don't rename the repo** before everyone has v0.2.0.29.
- The registry keys and `ferrox.desktop`: the default browser choice points to them.

The installer removes the old shortcuts. On Linux `update::new_name` gives the menu entry, its icon and the desktop icon the new name at the first start.

## v0.2.0.29: download box, both repo names

- `dlbox` is a panel that never docks (`never_docks`). The floating copy of the page reports how tall it is (`dlbox_h`). `dlState`, `dlClick` and `dlRun` are shared with the big list.
- `update::names`: for our own repo both the old and the new name are asked and trusted in download links. GitHub forwards the old name, but the links carry the current one.
- The installer sets `ChangesAssociations`, which makes Windows reload icons, and gives the shortcuts their own `bumpyerion.ico`.

## v0.2.0.30: passwords and Google

- **Capture**: `submit` and Enter count as sent. A click on any other button only remembers the login (`maybe`), and `page_moved` offers it once the page goes on, before the address changes. The name from a first step is kept for ten minutes (`first_step`, same site only).
- **Fill on the page**: the page only reports where a login box was clicked (`login_at`, real clicks only). The list is the app's own menu over the page (`menu_quiet`: the page keeps the keyboard), so the page never sees the names. `fill_login` still checks the exact site.
- **Show and copy**: `vault_show` sends one password to the open panel when asked. It is hidden again after 20 seconds. All other states carry names only.
- `SMALL_BOXES`: `dlbox`, `pwbox`, `google` report their height with `box_h`.
- Google links use `/u/<n>/`: the app can't see which accounts are signed in.
- **Tests** run side by side in GitHub (`try` in release.yml).

## v0.2.0.31: junk tabs

- **In the page** (`TAB_SCRIPT`, `CFG.popups`): `window.open`, script clicks and links that cover the page may open the page's own site, the site of the link just clicked, or a sign-in address. Anything else is stopped and sent as `junk_tab`. New frames get the same `window.open`.
- **In the app** (`is_junk_tab`): sites on the ad list, and a second tab from one click.
- Always allowed: sites with `tabs_ok` (the shield) and your sidebar sites. Limit: an ad that is a plain link you click still opens, unless its site is on the ad list.
- **Vault**: `commit` takes a change back when it can't be written.

## v0.2.0.32: stopped boxes

- The page asks about every iframe (`box`); the app answers when its address is on the ad list. On Windows `watch_boxes` also reports boxes the site refused (`X-Frame-Options`, CSP) or that did not load. Those have HTTP code 200 or 0: an answer of 400 and up is the site's own page and is left alone.
- `__ferBox` puts a dark box (closed shadow root) in place of a player. Other blocked iframes are made invisible. Limit: boxes inside another site's box are not covered, and Linux only knows about the ad list.
- `box_allow` needs a real click, on a box that was really stopped in that tab. It adds the address to `allow_hosts` (Bumpy Cleaner removes it).

## v0.2.0.33: clicks on videos, start time

- `JUNK_SCRIPT` is its own script now and runs in every frame (`TAB_SCRIPT` only in the page itself). Frames can't reach the app, so they send `__ferJunkTab` to the page around them.
- A stopped `window.open` gives back a dummy window, and a stopped link click still reaches the page: pages keep their layer until they think the ad opened. See-through layers over a box (or links over a video) lose their clicks. A see-through layer over a plain video is left alone, because it can be the player's own.
- Start: holding `IPC_PORT` tells that no other Bumpyerion runs (asking a closed port takes 300 ms on Windows). `Monitor` reads nothing until its first sample. `step` keeps the times.
- `tests/windows/video.ps1` clicks videos under eleven kinds of layers and prints the start times.

## v0.2.0.34: Settings pages, Windows Hello

- Settings: `SET_GROUPS` lists groups, pages and the titles of their cards. `set_cat` is the open page, empty is the first page; it is cleared when Settings closes. `tidyCards` puts the rows in a rounded box and moves help longer than 45 letters behind "?". Texts with class `keep` (warnings) always show.
- `ICONS` (main.rs) is shared by the menu and ui.html.
- Closed tabs carry `win`, the number of the window they were closed with.
- **Windows Hello** (`hello.rs`): a `KeyCredentialManager` key signs a fixed random text. RSA PKCS#1 gives the same answer each time; its SHA-256 locks a copy of the vault key in `hello.json` (not in backups). Turning it off or deleting the vault removes the file and the key. The GitHub computers have no PIN, so signing itself is only tested by hand.

## v0.2.0.35: lists beside the menu

- `sub_view` is a second small web view with the same page as the menu (`fly`). The menu sends `sub` with the row; the toolbar makes the rows (`openSub`) and the view tells its height (`h`). It is hidden, not closed, between lists. On Linux it is made anew, because one that starts hidden stays black.
- An item with `sub` opens a list, `sw` is a switch that keeps the menu open.
- `edit_page`: Windows sends the engine an editing command (`Input.dispatchKeyEvent`); Linux uses WebKit's editing commands.
- Full screen keeps the toolbar. The size of the window is not remembered while it is on.

## v0.2.0.36

- **Side panels**: `leaving` holds the panel before this one. It stays in front of the new one until that has loaded, or after 1.5 seconds (`SideReady`). `tests/windows/blink.ps1` films one pixel while switching.
- `VIDEO_SCRIPT` runs in every frame. Louder uses Web Audio, only when the sound comes from the same site (or a blob), because other sound would go silent. Autoplay: `play()` is refused like browsers do until the page was used; `PLAYERS` and sites with `play_ok` are free.
- **Groups**: names in `group_names`; kept groups are workspaces with a `group` colour.
- **Wishlist**: account number from Steam's `loginusers.vdf`, then `IWishlistService/GetWishlist` and `IStoreBrowseService/GetItems` (no key, undocumented).
- **Game timer**: `play.json`, 30 days, seconds per game. The break reminder uses the dragged-tab window (`Ghost`).

## v0.2.0.37: two side panels, right-click menu

- `low` and `low_head` are the lower panel and its header. `with_low` swaps them with `side` and `head_view` for one action (`flipped`), so all code for one panel works for both. When the upper one closes, the lower one moves up (`one_side`).
- Right-click: `TAB_SCRIPT` sends `ctx` with what was clicked; the toolbar makes the menu (`ctxMenu`). The app only listens right after real input, for a page that is on screen. Text boxes, frames of other sites, videos and pages with a menu of their own keep the usual menu, and so does Shift.
- Save picture: the page fetches it with its login; if it may not read it, `curl` gets it, only for the address that was picked.

## Mini player (v0.2.0.38)

`pip_button.js` runs in every page and box: the button, Alt+P, and `__bumpPip({pause|back})` from the app. `pip.rs` makes the
window (no frame, always on top, square corners) and loads the page again with `pip.js`, which shows only the video. A box
with a video tells its parent `__bumpHere`; the page answers `__bumpGo` to the biggest one, and that one draws the controls.
Dragging and resizing go through the system (`drag_window`), and `pip_drop` afterwards snaps, takes the video's shape and
saves `pip_place`. Every half second `pip_at` tells where the video is, so the tab can go on from there.

`nag.js` closes layers that only talk about the ad blocker (`hide_nags`). Text about paying, subscribing or signing in is
left alone on purpose. Right-click or hold on Back and Forward: `nav_list` asks the engine, `navMenu` shows it.

The PiP button (v0.2.0.39) shows on `pip::SITES` and on sites with `pip_ok` (shield); `pip_all` shows it everywhere. The site
in the address bar decides, also for boxes. Alt+P does not look at the list.

## Address bar list (v0.2.0.40)

The toolbar (`ui.html`) decides what is in the list and sends it with `sug_show`; `suggest.html` only draws it, in its own
view over the page (`sug_view`), so the page is no longer hidden while typing. A press comes back as `SugMsg` with the number
of the list it was in (`v`), so a late click on an old list does nothing. `get_omni` sends every page once with a count
(`store::pages`). Past searches are read from Google result pages in the history. Private tabs ask nothing from the web.

## Music and tab pictures (v0.2.0.41)

`music.js` runs on music sites only and reports the song (`k: music`); the tab's real address must be a music site too.
`music.rs` asks Windows (`GlobalSystemMediaTransportControlsSessionManager`) once a second, in its own thread, what plays in
other apps. Known music apps count by themselves, others after "This is music" (`music_yes`, `music_no`). What our own tabs
play is also in that list, so songs with the title of one of our tabs are left out.

`pops` holds two small views over the page: the list under the address bar and the picture of a tab. A picture is taken when
the mouse reaches the tab bar (`thumb_take`), kept small and only in memory.

A side panel that stays loaded is woken outside the window. The page reports `drawn` after two frames, then it is moved in and
the old one goes at once. Behind the old one Windows drops its picture and shows white for a frame.

## Looking for updates (v0.2.0.42)

Every `update_every` minutes `update::newest` only looks where `releases/latest` on github.com leads: GitHub limits questions to
its API (60 an hour for one address), not this. The API is asked when there is a newer version, when somebody presses Check now,
and again after a failed download (five minutes later at the earliest). A game delays it, it doesn't skip it.

`music::Auto` gets, once a second, if a page that is not for music makes sound (the web engine knows, also for boxes) and which
songs play. Two seconds of sound pause the music, two seconds of silence start what it paused itself.

## Releases

GitHub Actions also starts Bumpyerion on Windows and installs the new version over the last release and back. Branches named `try/...` are built and tested without making a release.


Change `revision.txt` and add the version on top of `news.json` on `main`. GitHub Actions (`.github/workflows/release.yml`) tests and builds both systems and makes a draft release. Publish the draft to send it to everyone. If that version is already out, it makes a `-test` draft instead.

## Tests

    cargo test
    cd tests/ui && npm install && npm test

The first runs the Rust tests, the second clicks through the UI pages in a simulated browser.

## Pages that swap, full screen and Copy image (v0.2.0.42)

- `watch_address`: sites that change page with `history.pushState` never fire a page load, so the address comes from the engine's own "source changed" event (`InPage`). The history gets its row when the new title arrives.
- `watch_fullscreen` / `set_cinema`: the engine only fills its own part of the window. When a page asks for full screen, the window goes full screen and that page covers all of it. Esc, F11, another tab or closing the tab ends it.
- Copy image: the page gives the picture (else it is downloaded), the toolbar turns it into a PNG and `copy_picture` puts it on the clipboard.

## Not secure, same spot, music fade (v0.2.0.43)

- `tls.rs`, `badpage.js`: a page without a good certificate gets our own page. "Continue anyway" is kept in `site_prefs.<host>.cert_ok` as the SHA-256 of that certificate, or `http` when the site has no secure connection at all. Another certificate asks again. Private tabs keep it in memory only. The buttons go to `https://bumpyerion.invalid/`, which is caught before anything loads and only counts while our page is there. Saved passwords are not offered on such a site.
- `spot.js`: tells the second of the video and the scroll position every 5 seconds; kept in `session.json` (`at`, `down`), written at most every 30 seconds and at the end. The first video start after a restart is stopped until you click.
- Fading: `music.js` for sites; for apps `music.rs` moves the app's slider in the Windows volume mixer and always puts it back, also when Bumpyerion closes in the middle.
- Kept panels: WebView2 can show a panel empty for two frames after a move. `BACK_JS` tells the colour of the page, and the empty panel gets that colour.

## Side panels (v0.2.0.44)

- A closed panel goes to `kept` and runs on. The last 3 (`WARM`) stay drawn outside the window, older ones are hidden. `to_sleep` drops the page and remembers its address in `slept` (until Bumpyerion closes). `nap_sites` sleep when closed. The RAM limit sleeps the oldest first; "sleep after x minutes" is only for tabs.
- The top bar (`head_view`) is made once and waits outside the window. It shows the name of the panel that is on the screen, not the one on its way.
- Opening: the next panel draws itself outside, then panel, bar and page change together (`side_drawn`). Closing a pinned panel: the page first draws its new width, then the panel goes (`close_one`, `side_left`).
- `tests/windows/panels.ps1` films all three parts (`swap.ps1`): each may change once, and together.
- Music: when an app has no slider at the moment it is told to play, `fade` waits for it. `known` remembers the program of an app that Windows gives another name.

## Ad blocker (v0.2.0.45)

- Two parts. The proxy stops whole sites by name. `ads.rs` stops single addresses and hides ad boxes, with EasyList and EasyPrivacy in the `adblock` crate (MPL-2.0). The lists are not part of Bumpyerion: it downloads them from easylist.to every 4 days and keeps them ready in `ads.dat`.
- Windows: every request of a page goes through `ads::watch` (about 0.01 ms each). `hide.js` tells the classes and ids of a page, and gets the style that hides the ad ones.
- Linux: WebKit does both itself, from the same lists as content rules (`ad-rules` folder).
- `paid_click`: an address with two or more ad codes, one of them only used by ad networks (`cost_cpc`, `zone_id`, ...), can't open a tab, a box, or replace a page. What you type or choose with "Open it" always opens.
- Pausing the blocker for a site pauses all of `ads.rs` there. Whole ad sites stay stopped by the proxy, which doesn't know the page.
- Not done: scriptlets and procedural rules, so video ads inside players like YouTube's are not promised.

## Right-click menu and the order of views (v0.2.0.46)

- `restack` goes from the front to the back and puts each view right behind the one before it. The other way round, every view was in front of all the others for a moment.
- On Windows a menu waits outside the window until it says it is drawn (`up`), or 0.6 seconds.
- `tests/windows/right_films.ps1` films the menu coming and going, in a panel and in a page.

## Search suggestions (v0.2.0.47)

- `suggest.rs` asks Google (`web_suggest` -> `gotWeb`). Before, the toolbar asked with `fetch`, but neither Google nor DuckDuckGo lets a web page read the answer (no `Access-Control-Allow-Origin`), so nothing ever came.
- Each suggestion can have a short line and a picture, packed by Google in `google:entityinfo` (a protocol buffer). Pictures only from `encrypted-tbn*.gstatic.com`.
- `live_google_answers` asks the real Google on every release build.
- The grey part (`#ghost`) is drawn over the bar; the bar itself keeps what was typed.

## Typing help on websites (v0.2.0.48)

- `type.js` runs in every page that is not private: grey words (`predict`, on) and lines under mistakes (`grammar`, off). `typing.rs` has the answers.
- Text boxes only (`textarea` and editable parts). Not in search boxes, code editors, or boxes named like a password, a key or a recovery phrase.
- A page must not learn what you type elsewhere: messages carry a key per run that only our script knows, it only reacts to real keys, and it draws in a closed shadow root.
- `words.txt`: 20,000 words from wordfreq 3.1 (data CC BY-SA 4.0, https://github.com/rspeer/wordfreq) and what often follows from wordsegment (Apache 2.0, from Peter Norvig's lists), plus everyday phrases of our own, without rude words. The file `words.txt` itself is therefore under CC BY-SA 4.0.
- Your own words are in `words.json` (max. 5000): letters only, so no numbers or addresses. Suggested after 3 times.
- The check is `harper-core` (Apache 2.0). It loads when the first text is checked and takes about 150 MB. Style and capitals are left out: people chat in small letters.
- Text goes in with a `beforeinput` event first (Discord's kind of box listens to that), then `execCommand`.
- `tests/windows/words.ps1` types with real keys.

## Tabs and page swaps (v0.2.0.49)

- `renderTabs` keeps one element per tab and only changes what is different. Before, every state update threw the whole bar away: icons loaded again, and a click between press and release was lost.
- Windows: a page that was hidden, or is new, has no picture yet. `activate` puts it outside the window (`away_rect`, `coming`), the page tells when it has painted (`tell_drawn` -> `here`, waits for a paint entry), then `page_ready` moves it in front and hides the old one (`showing`, or `gone` when its tab was closed). At most 0.2 seconds for a loaded page, 0.65 for one that loads.
- `put` doesn't move a view that is already in its place, and `raise_under` leaves views alone that are in the right order.
- Icons come from the engine (`FaviconChanged`), per origin in `icons.json`. They go with the history, and private tabs add none.
- `tell_moved`: child views must be told when the window moves (`NotifyParentWindowPositionChanged`). wry only does that for views that fill a window.
- `tests/windows/tab_films.ps1` films it all and counts lost clicks.

## Downloads (v0.2.0.49)

- `downloads.json` keeps the last 500 finished downloads, not from private tabs. It goes with the history.
- `dlRow` draws a row for the small box and the page; `dlLive` fills in what moves, so the list isn't drawn again every second.
- Small pictures: image files directly, else the icon Windows shows (`file_pics`). Programs are never started from the list.
- Deleting goes to the Recycle Bin. Dragging a file out is not there yet: `SHDoDragDrop` did nothing in the test (branch `try/drag`).

## The program's name (v0.2.0.49)

- The program is `bumpyerion.exe`. A tiny `ferrox.exe` (`old_name.rs`) stays and opens it: updaters of older versions start that name.
- `WEBVIEW2_USER_DATA_FOLDER` points to the old `ferrox.exe.WebView2`, where the logins are.
- The settings folder, registry keys, installer file and Linux program file keep the old name.

## Themes with a picture (v0.2.0.50)

- `Look` has `pic` (the first 16 letters of the picture's SHA-256), `wide`, `blur`, `dark`, `glass`, `font`, `round`, `tab`. `Look::clean` limits all of them, because themes come from friends.
- The picture is a data: address in `themes/<pic>.txt`. It goes to our pages once (`themePic`, `__pic`), not with every update. Pictures no theme uses are deleted when Bumpyerion closes. Backups and shared theme files hold them.
- `coloursOf` in ui.html picks colours from a 48x48 copy.

## Warnings on websites (v0.2.0.51)

- `warn.js` counts words in the title and the text of an article (not on front pages, chats or shops) and shows a small note. Off by default, everything happens on the computer.
- Left, right and general politics have lists of political words (parties, movements, laws), as many for one side as for the other. A side is only named when it clearly outweighs the other.
- The lists hold no words for who people are (religion, race, origin, sex). `tests/ui/warn.js` checks that, and that everyday stories about people get no note.
- "Not on this site" needs the key of this run and a real click, so a page can't turn it off.
- The files of a release are `Bumpyerion-Setup.exe` and `Bumpyerion-linux-x86_64.tar.gz` (since v0.2.0.49). The updater takes any `*setup*.exe` and `*linux*x86_64*.tar.gz`; the folder inside the archive keeps its old name.

## Block this, media ads, games, backups (v0.2.1.1)

- `block.js` asks `boxes` at page start; the app answers with the selectors you blocked there and if media ads are to go. The address comes from the engine, so a page can't ask about other sites. A page can only name a box right after you chose "Block this" (`block_want`). Selectors are in `site_prefs.<host>.blocks`, at most 60, checked by `control::valid_block`. Private tabs: nothing is kept.
- The app talks to `hide.js` and `block.js` with web messages (`tell_page`), never with a script: on Windows that counts as a click, and paused videos would start.
- Media ads: a picture with exactly an ad size (also doubled) or a video or canvas of that size that links to another site, anything alone in a box with the word "Advertisement", or a stuck box with a picture link to another site. Not in search engines, and not when the link has a real text. Ads inside a video stream (YouTube, Twitch) can't be seen this way.
- `games.rs`: Steam's number first, then the program in front (Windows): a folder that only holds games, Windows' own list (`GameConfigStore`), or a Java window named Minecraft. It lasts until that program ends. Our programs of normal priority go one lower and back again.
- Junk tabs: a link that changes when pressed is put back, hidden forms and loose links count too, and a page that opened a tab can't go to another site itself within 1.2 s.
- `seen_rev` holds patch * 1000 + revision, so "What's new" also shows when the last number starts at 1 again.
- Backups hold theme pictures and your words. Weekly ones are in Documents, the last four.

## Page tools (v0.2.1.2)

- Mouse gestures are in `TAB_SCRIPT` (`swipe`). Not when the page stops `mousedown` itself, and not on a canvas (maps, games). Linux asks for the menu when the button goes down, so there the menu waits (`held`) until it is let go.
- Whole page: on Windows `Page.captureScreenshot` with `captureBeyondViewport` (at most 16000 high), after going down the page once for late pictures. On Linux the snapshot of the full document.
- Send to phone: the `qrcodegen` crate makes the code in the program; nothing is sent.
- Dragging a download out: `SHDoDragDrop` with a drop source that asks the mouse itself if the button is down, because the press went to the web engine's window (another process).

## Translate, leaks, picture themes (v0.2.1.3)

- Translate opens `translate.google.com/translate?u=…`, which shows the page on `*.translate.goog`. `privacy::original` turns that address back. Addresses inside your own network are refused. The panel `translate` tells what goes to Google before the first time.
- Leak check: `vault::leaked` sends the first 5 of the 40 letters of the SHA-1 to api.pwnedpasswords.com and compares the rest here. Without a real answer it says so, never "all good".
- `GALLERY` in ui.html draws the eight pictures on a canvas with fixed random numbers, so the program doesn't grow by the pictures. Themes from friends are the files in `gallery/` of the GitHub page, and go through the same checks as an opened file.
