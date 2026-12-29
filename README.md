<p align="center"><img src="docs/images/banner.webp" width="100%" alt="The bar over three wallpapers: its glass takes their colours while the pill shows music, a message and the volume"></p>
<h1 align="center">Smooth Light</h1>
<p align="center">A lighter Liquid Glass edition of <a href="https://github.com/fursonek/smooth">Smooth</a>, a taskbar and Start replacement for Windows 11.</p>
<p align="center"><a href="RELEASE_NOTES.md">What is new and how to get it</a> · <a href="CREDITS.md">Credits</a></p>

> **Unofficial, and a beta.** This is a modified version of [fursonek/smooth](https://github.com/fursonek/smooth) as of 29 December 2026, by way of
> [123gg456atonix/smooth](https://github.com/123gg456atonix/smooth) v0.6.0-fork.3.3, changed in December 2026. Please do not take problems
> with it to those projects. It has been tested on one computer. `smooth --try` starts it next to the normal taskbar and changes nothing. Big credit to [123gg456atonix/smooth](https://github.com/123gg456atonix/smooth) 
This fork is mainly just a combination of a lot of wonderful work by the community that hasnt made it into the main furson build. 

**Only in this edition:** live glass at a fraction of the cost, new animations, Steam downloads and the graphics card on the bar,
notifications at the top of the screen, a choice of what stands beside the song, a music player in quick settings, a chat with T3 Code,
a button to close windows in Alt+Tab, and settings in groups. [RELEASE_NOTES.md](RELEASE_NOTES.md) has the whole list and the measurements.

![New in light.5: Steam games, a bar with a left and a right end, the graphics card in detail, choosable quick settings](docs/images/light-5.webp)

![New in light.3: settings in groups, the graphics card on the bar and its panel, closing windows from Alt+Tab, the T3 Code chat](docs/images/light-3.webp)

![Steam downloads, notifications at the top, the player in quick settings and three kinds of music pill](docs/images/light-features.webp)

*Drawn by Smooth itself with sample content; the live glass looks different on a real desktop.*

![Dark theme: quick settings, home panel and Start above the bar](docs/images/dark.jpg)

Smooth takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one native program
written in Rust, drawn by the compositor that Windows itself uses. No browser engine, no background service, no account.

> **State: 0.6, early.** It runs, and it is careful with your taskbar, but it is young, so expect
> rough edges. `smooth --try` starts it next to the normal taskbar and changes nothing.

<p align="center"><a href="https://discord.gg/ypYdthMUR6"><img src="docs/images/discord.webp" width="100%" alt="Join us on Discord: get help, show your desktop, talk to the people who build it"></a></p>

## What it does

**The bar** has one island per thing: apps, date and weather, memory, processor, graphics card, disks, network, AI plan
limits, GitHub activity, screen time, wallpaper. Drag islands and apps to reorder them, within the middle of the bar or to one of its
ends, or put them all on one strip of glass from side to side. Icons grow under the pointer, windows show live previews
that can be dragged to where the window should go, a program that wants you turns amber. It appears on every screen, at
the bottom or at the top. It can hide by itself, always or only while a window reaches it: touch the edge of the screen
and it comes out from under the pointer, spreading to both sides.

Hover over a player on the bar to play, pause or skip tracks from its window preview. Smooth shows the controls the
player offers to Windows when it can match the app to a single media session. Turn off *Settings → Music*
to hide these controls.

**It answers to the touch.** Icons give way when pressed and hop when they open something, until its window is there. Buttons
light up from the point of the click, islands rise to meet the pointer. The springs can be switched off, and there
are three speeds.

**The pill** in the middle shows what matters now: the music with a live sound wave, a running timer, the next event, a
notification, a volume change, a microphone or camera in use, a login code to copy. Click it and it becomes the home panel:

- player with seeking, a volume of its own and, if you switch them on, the words of the song; timer, stopwatch and focus mode;
- stash: the last things you copied, and files you dropped on the pill, ready to be dragged out again into any program;
- to-do list, notifications, calendar. “Dentist at 3 pm tomorrow” is enough to add an event. The pill can remind you a few
  minutes before one, and when it is a video call, a click joins it.

**What you copied** opens with <kbd>Win</kbd>+<kbd>V</kbd>: texts, links, colours, files, and pictures you can actually see.
Type to search, arrows to choose, and <kbd>Enter</kbd> puts it right where you were typing. What you use often can be kept for good.
The text in a picture can be copied, and a link becomes a QR code for your phone. How many things stay, and for how long, is up to you.

**A screenshot** flies into the pill and waits there for a few seconds. Drag it straight into a chat or a folder, or point at it for a
closer look and draw on it. If you do nothing, it goes away by itself, and is in the list if you need it later.
A finished download can wait there in the same way, if you switch that on under *Settings → Notifications*.

![The clipboard list and a screenshot in the pill](docs/images/clipboard.jpg)

**Start and search** open with the Windows key: apps, Steam games, programs on your desktop, settings, the tools of Windows such as
the Device Manager, files, sums (`today + 90` too), a few words with a meaning of their own (`timer 10`, `yt lo-fi`, `gh rust`), and the web. A right click on an app pins it, runs it as administrator, shows where
its file is, or uninstalls it. One slip of the fingers does no harm, nor does Russian typed on the English layout or the other way round.
What you chose for the same letters before comes first. Pinned apps can be dragged into order, and onto one another to make a folder.
Below them are all apps, as tiles or as a list with letters. Start opens out of the pill, at its button or in the middle of the screen, and the web is
searched with the engine you like, or with an address of your own.

**Alt+Tab** shows live windows. Type to filter, press a number to jump, Delete or the button on a window to close it. Previews stay available for
minimized windows (including after <kbd>Win</kbd>+<kbd>D</kbd>) in both the bar hover popover and Alt+Tab, open
immediately on frame 0 with a dark backing tile, show the app icon in the top-left corner of bar previews, cross-fade
and track the moving glass as you switch between apps, and fall back to the app icon (or album art for minimized media
players) only when DWM cannot provide a thumbnail.

**On a touch screen** a tap is a click, a finger that rests opens the menu, and lists scroll with it and go on when they are pushed.
Tapping a text field calls the keyboard of Windows, and the bar and its panels move above it.

**AI plan limits** of all your accounts are one small mark on the bar, a ring for each that empties as the plan is used,
quiet until little is left. A click shows how much of every limit is left, when it starts over, and whether it will last at
this pace. The numbers come from what other programs keep on your computer: [T3 Code](https://github.com/pingdotgg/t3code)
(every account you use in it, also when it works in WSL), the Claude app, Claude Code, Codex, or [any file or address of your own](#limits-from-anywhere).

**Agents.** If you let several of them work in T3 Code, the pill can tell you when one is done, has a question or needs your
permission, and a click opens that thread. Off until you switch it on under *Notifications*.

**Quick settings** hold Wi-Fi, Bluetooth with the batteries of your devices, sound output, a volume for every app, brightness
(external monitors too), power mode, colour picker, night light, and the icons other programs keep in the notification area.
The tiles can be chosen and put in order under *Settings → Quick settings*, where more of them wait: dark mode, airplane mode,
hotspot, VPN, battery saver, muting the microphones, and what a second screen shows, as with <kbd>Win</kbd>+<kbd>P</kbd>.

**The language of the keyboard** stands next to them as soon as you have more than one: a click opens the list, the wheel
goes to the next. The clock can have seconds and other dates, the batteries of your Bluetooth devices can be small rings, and what
you do not need can be hidden, all under *Settings → Islands*.

![Light theme: weather, home panel and Start](docs/images/light.jpg)

Colours follow the wallpaper. There is a dark and a light theme, keyboard control everywhere, names and values for screen readers,
and no movement when Windows is told to show no animations, or when you switch them off in Smooth alone.
While Windows saves energy, Smooth does too: calmer, with glass made from the wallpaper and nothing that keeps moving.
If you use a contrast theme in Windows, Smooth takes on its colours, with plain backgrounds instead of glass and outlines around cards,
buttons and fields.

**Languages:** English, Bahasa Indonesia, Català, Čeština, Dansk, Deutsch, Eesti, Español, Français, Hrvatski, Italiano, Latviešu, Lietuvių,
Magyar, Nederlands, Norsk bokmål, Polski, Português, Română, Slovenčina, Slovenščina, Srpski, Suomi, Svenska, Tiếng Việt, Türkçe, Ελληνικά,
Български, Қазақша, Русский, Українська, हिन्दी, বাংলা, ไทย, 日本語, 简体中文, 繁體中文 and 한국어. Smooth follows the display language of Windows, or the
one you choose under *Settings → General*. A better word or another language is [a small change](CONTRIBUTING.md#languages).

| Keys | |
|---|---|
| <kbd>Win</kbd> or <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Start and search; <kbd>→</kbd> at the end of what you typed reaches the buttons of the chosen result |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | that app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>X</kbd> or right-click Start | system tools menu (Terminal, Task Manager, Device Manager, Run, settings, power, show desktop) |
| <kbd>Win</kbd>+<kbd>A</kbd> | quick settings |
| <kbd>Win</kbd>+<kbd>X</kbd>, or a right click on Start | the tools of Windows, a terminal, and shutting down |
| <kbd>Win</kbd>+<kbd>N</kbd> | notifications in the home panel |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | volume of each app, and where the sound goes |
| <kbd>Win</kbd>+<kbd>B</kbd> | focus the first notification-area icon in quick settings, or behind the arrow of the tray icons. Use the arrows to choose one and <kbd>Shift</kbd>+<kbd>F10</kbd> or the Menu key to open its menu |
| <kbd>Win</kbd>+<kbd>V</kbd> | what you copied; <kbd>Ctrl</kbd>+<kbd>Enter</kbd> copies it without pasting, <kbd>Ctrl</kbd>+<kbd>P</kbd> keeps it, <kbd>Ctrl</kbd>+<kbd>Tab</kbd> shows only pictures, texts or files |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | windows |
| wheel over the pill or the status | volume. *Settings → Bar → Mouse wheel over the bar* makes it switch virtual desktops instead, over every island |
| middle click on an app | new window by default. Turn on *Settings → Apps and windows → Middle-click to close an app* to close all its windows instead |
| drag a pinned app in Start | put it where you like; dropped on another app it makes a folder. <kbd>Ctrl</kbd> with an arrow does the same without a mouse |
| <kbd>Shift</kbd>+click on an app | new window |
| wheel over an app | goes through its windows or changes its volume, once *Settings → Apps and windows → Scrolling over an app* says so |
| click on an app with several windows | the next one. *Settings → Apps and windows → Several windows of an app* can show all of them instead, or give each an icon |
| drag a window's preview | move the window there, also to another screen; <kbd>Esc</kbd> puts it back |
| drop a file on an app | the app opens it. Wait instead, and its window comes forward, or its windows to choose from; over *Show desktop* the desktop does |
| drop a program or a shortcut between the apps | it is pinned there |
| right click | menu; <kbd>Shift</kbd>+right click on a notification-area icon to pin it, unpin it or end its program |
| <kbd>Shift</kbd>+*Restart* | restart into the recovery options of Windows |

Each of these can be handed back to Windows in the settings.

Turn on *Settings → Bar → Floating panels* to open Start, search, quick settings and other panels above the bar without moving its icons.
If the bar is at the top, panels open below it. Turn the switch off to let the islands expand again.

To show the bar on the main monitor alone, turn off *Settings → Bar → On every screen*. With a bar on every screen, *Open apps* below it chooses
whether each shows all open apps or only those with a window on that screen. With several monitors, *Settings for* at the top of the pages *Bar*
and *Islands* chooses one of them: whether it has a bar, when that hides, and which islands are left out there.

Turn on *Settings → Islands → Show desktop* for a button in the corner that works like <kbd>Win</kbd>+<kbd>D</kbd>.
Click it to show the desktop and click again to bring your windows back. Drag it along the bar to move it.

*Settings → Islands → Virtual desktops* shows them as dots or numbers. Click one to go there, or the one you are on for Task View. The wheel
goes to the next, and a right click opens a menu to add or close one.

If an open window is missing from the bar and Alt+Tab, look under *Settings → Apps and windows → Always show*. Apps that ask to be left out are listed
there, and so are overlays that let clicks through. Switch one on to see its windows.

To keep a notification-area icon on the bar, open quick settings and drag it there, or choose *Pin icons* beside *In the background*.
You can also use *Settings → Islands → Tray icons*, where icons you never need can be hidden. Pinned icons appear together while their
apps are running. Drag them to change their order or to take one off the bar, and the rim of the group to move it. When space runs out,
select the count to see the rest in quick settings. Switch on *An arrow for the other tray icons* there to open all that are not pinned
in a small panel at the bar instead.

Turn on *Settings → Steam and network → Steam* for your installed games as covers. Click a cover to play, and drag it to put the games in your own order;
until then the favourites come first. A game being downloaded shows how far it is, on its cover and on the bar.
What you played in the last two months has a row of its own below them. Right-click a game for its store page, files and properties, to hide it or to uninstall it.
On the same page you can switch that row off, bring hidden games back, choose to see only your favourites, and whether your own Steam status is shown.
The buttons at the top of the panel open Steam's downloads, Big Picture and the library.
Programs you have added to Steam yourself are there too. Click your status to change it. The game that is running is marked, and a click goes back to it; pointing at a game tells how long you have played it.
Smooth reads all of this from Steam's own files on this computer. It does not sign in, and Steam decides how often it writes them.

If a message shows twice, as a banner of Windows and in the pill, choose one of them under *Settings → Notifications*. To keep the pill,
switch on *Hide the banners of Windows*. To keep the banners, set *Show new ones* to *Off*. If you turn off the banners of an app in Windows itself,
leave its notifications in the notification center on: Smooth reads them there.

## Your taskbar always comes back

Replacing a part of the system is only acceptable if it can never leave you without one.

- What the taskbar was like is written down **before** it is hidden.
- A second, tiny process waits for the first. When Smooth quits, crashes or is killed, even together with its process tree, that one
  puts the taskbar back. After a crash it also starts Smooth again, unless it had been running for less than a minute.
- No system file is touched, nothing is injected into other programs, no administrator rights are needed.
- If all else fails: `smooth --restore`.

## Getting it

`smooth.exe` comes with each release of this edition. It is one file:

```
smooth.exe --try        beside the Windows taskbar, no keys taken
smooth.exe              the real thing
smooth.exe --install    copies it to your programs, with a shortcut
```

The last one is also a button under *Settings → General* while Smooth is not installed.

The file is not signed, so Windows may warn about it the first time. To build it yourself, get [Rust](https://rustup.rs) and the
Visual Studio C++ build tools, and run `cargo build --release`; the program is then in `target\release`.

**If Microsoft Defender calls it a trojan**, first check that your file is the published one. In PowerShell, this should print the sum
that the [release page](https://github.com/fursonek/smooth/releases) shows next to the file:

```
(Get-FileHash .\smooth.exe -Algorithm SHA256).Hash
```

If it differs, do not run the file. If it is the same, you have the published file, and Microsoft can look at it again: send it as
a [suspected false alarm](https://www.microsoft.com/wdsi/filesubmission), with the name Defender gave. Names that end in `!ml` come from
machine learning and not from a known virus, but only Microsoft can take the detection back. Please leave Defender switched on.

From 0.6.0 on, each release also carries a proof that GitHub built it from this source:
`gh attestation verify smooth.exe -R fursonek/smooth`.

`--quit` ends it, and `--uninstall` (or *Installed apps* in Windows) removes it, with everything it added elsewhere. Settings, to-dos and the rest live in
`%LOCALAPPDATA%\Smooth`; `config.toml` can be edited by hand, and a change counts as soon as the file is saved. They are only deleted if you say so.
*Settings → Privacy* writes the settings into a file for another PC, and reads them from one.

Needs Windows 11, on x64 or ARM64. So far it has run on one build of Windows, 26300.

**Updates** come from the releases of this repository. Smooth asks GitHub a few times a day, and nothing is installed by itself.

It uses the same settings and the same place in Windows as the official Smooth, so only one of them runs at a time.

## Privacy

There is no telemetry and no account. Nothing talks to the network until you switch it on:

| | |
|---|---|
| Weather, and the air if you ask for it | what you type to find your town, then its coordinates, to [Open-Meteo](https://open-meteo.com) |
| GitHub activity | your public contributions page, once you enter a user name |
| Calendars | the `.ics` addresses you add |
| Lyrics | title and artist of each song you play, once, only if switched on, to [LRCLIB](https://lrclib.net) |
| AI plan limits | the `https://` addresses you add, and `agy usage --json` if you switch Antigravity on |
| Custom widgets | the JSON files or `https://` addresses you add, if any |

Login codes are found by looking at notifications on your computer, stay there, and are never written to the disk unless you
pin one. The clipboard list, pictures included, is a folder on your computer and nothing else. It can be switched off, and
leaves out what password managers mark as private, and text that looks like an access key. AI plan limits come from files T3 Code, the Claude app and Codex keep on
your computer and from the status line of Claude Code, which you can connect and disconnect in the settings; Smooth never
signs in anywhere for them. The pictures of people in notifications come from the list of notifications Windows keeps, which
is only read while the home panel, the pill or login codes need it.

## Limits from anywhere

*Settings → AI limits → Something else* takes the path of a JSON file or an `https://` address. Whatever can write this
can put a limit on the bar:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless there is an `of`. `resets_at` is a date or Unix seconds, `minutes` is how long the limit runs; both
may be left out. For several accounts, give a list of these, or `{"accounts": [...]}`. The file is read again every few minutes.

## Known limits

- Virtual desktops and Win+Tab stay with Windows. The island for them presses its shortcuts, which does nothing while a program that runs as
  administrator is in front.
- Night light has no public interface. Its tile switches it as long as Windows writes it down the way it does today, and
  otherwise opens the page Windows has for it. Casting has none either, so that tile always opens the page.
- While a program that runs as administrator is in front, Windows keeps its keys from normal programs, and some games do the same. The Start
  menu of Windows may be seen there for a moment before the one of Smooth takes its place, and Alt+Tab is the one of Windows.
- Some parts have only been tested with made-up data, because the computer they were written on does not have the hardware:
  battery, laptop brightness, joining a Wi-Fi network.
- Touch screens have been tried on one computer only. Not tried at all: input method editors, games in exclusive full screen.

## The code

| | |
|---|---|
| [`crates/motion`](crates/motion) | springs that can be interrupted at any moment |
| [`crates/shapes`](crates/shapes) | colours, palettes from a wallpaper, rectangles |
| [`crates/compose`](crates/compose) | glass, shadows, text and springs on the Windows compositor |
| [`crates/core`](crates/core) | everything decided without asking Windows; fully unit-tested |
| [`crates/platform`](crates/platform) | windows, sound, media, notifications, network, taskbar |
| [`crates/shell`](crates/shell) | the program |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why. [CONTRIBUTING.md](CONTRIBUTING.md) says how to change it.
The film and the banner above are code too: see [`film`](film).

## Appearance, Liquid Glass & New Features

<p align="center"><img src="docs/images/liquid-glass-demo.webp" width="100%" alt="Spring-accurate Liquid Glass showcase: center Pill morphing into Home as bar islands part aside, followed by Appearance settings popping in and out over a static wallpaper"></p>

<p align="center"><img src="docs/images/liquid-glass-bar.jpg" width="100%" alt="Floating Smooth bar showing custom Start logo, apps, live music pill, weather, AI ring, wallpaper thumbnail and memory island"></p>

<p align="center"><img src="docs/images/liquid-glass-clear.jpg" width="100%" alt="Clear Liquid Glass without frost showing curved bevel refraction and RGB dispersion along the corners"></p>

| Liquid Glass Appearance Settings | Local Spotify Integration | Wallpaper Engine Panel |
|---|---|---|
| ![Settings Appearance with Liquid Glass options expanded](docs/images/liquid-glass-settings.jpg) | ![Home panel with Spotify playback, Shuffle and Repeat controls](docs/images/spotify-player.jpg) | ![Wallpaper Engine panel with Active and Recent badges and CLI controls](docs/images/wallpaper-engine.jpg) |

*(In the current build the Wallpaper Engine panel uses a 2-button Pause/Play + Wallpaper Engine footer without the Next button, and can be toggled under Settings → Islands.)*

#### Device Batteries & System Tools Menu (`Win+X`)

<p align="center"><img src="docs/images/device-batteries-bar.png" width="100%" alt="Floating bar showing the centered Device batteries island with mouse, charging headset, and low keyboard levels"></p>

| Device Batteries Popover (PR #808) | System Tools Menu (`Win+X`, PR #1091) |
|---|---|
| ![Device batteries popover showing MX Master 3S, AirPods Pro with L/R detail, and Keychron K2](docs/images/device-batteries.png) | ![Smooth Win+X system tools menu with management tools, Terminal, Task Manager, Run, and power options](docs/images/system-menu.png) |

### What was added from upstream Smooth (`v0.6.0`)

| Area | Upstream Smooth (`v0.6.0`) | This build |
|---|---|---|
| **Appearance modes** | Classic frosted blur | **Blur** (live `0–24` blur slider, `0` disables blur) + hardware-accelerated **D3D11 HLSL Liquid Glass** (lazily created, GPU warning popup, collapsible options, `games.blur_in_fullscreen` auto-fallback & memory prune) |
| **Liquid Glass optics** | — | Snell's-law **Refraction**, **Depth**, neutral-balanced **Dispersion** (adapted from `SaMaili/liquid-glass-renderer`), linear zero-tint **Frost**, **Light angle/intensity**, **Splay**, **Border** (default `0`), configured cleanly via `GlassOptions` |
| **Capture & visibility** | — | `Glass + Live` uses region-based **Windows Magnification API** (`MW_FILTERMODE_EXCLUDE`) capture, dirty-rect D3D11 patching, adaptive pacing, and magnifier reuse (adapted from **[RuslanAdyghe/smooth-light](https://github.com/RuslanAdyghe/smooth-light)**) — cutting GPU usage **24×** (`19.55% → 0.81%`) and CPU **10×** (`33.08% → 3.32%` of one core) while keeping Smooth visible in screenshots; see [PERFORMANCE.md](PERFORMANCE.md) |
| **Shadow & branding** | Fixed shadow, built-in 4-drop mark | Toggle backdrop shadow, adjust **Shadow radius** (`0–64`) and **Shadow opacity** (`0.0–1.0`); upload a **Custom Smooth logo** (`look.logo`) for Start, Welcome, and Settings |
| **App press animations** | Single default animation | Choose **Bubbly**, **macOS**, or **Windows** press animation style (`look.press`) |
| **Local Spotify integration** | Generic SMTC controls | Spotify detection, **Prefer Spotify** toggle (`home.prefer_spotify`), Spotify green fallback accent, **Shuffle** & **Repeat** (`Off` / `All` / `One`), synced LRCLIB lyrics (`pill.lyrics`, off by default) |
| **Wallpaper Engine** | Windows wallpapers only | `All` / `Wallpaper Engine` / `Windows` tabs (engine-only when running), Active/Recent badges from `config.json` (assets filtered out), CLI switching, **Pause/Play** + **Open Wallpaper Engine** footer, toggle under *Settings → Islands* (`bar.wallpaper_engine`) |
| **Device batteries** | — | Dedicated toggleable **Device batteries** island (`Island::Batteries`) & popover panel (**PR #808**): BatteryHub snapshot/CLI support, identity-matched Windows Bluetooth readings, 30 s refresh, read-only accessibility spots, symmetrically centered icon/label alignment, single toggle under *Settings → Islands* |
| **System tools (`Win+X`)** | Power menu only | **`Win+X`** (press again to dismiss) and right-click Start open Smooth's system tools menu (**PR #1091**): Installed apps, Power settings, Event Viewer, System, Device Manager, Network settings, Disk/Computer Management, Terminal / Terminal (Admin) with PowerShell fallback, Task Manager, Windows settings, File Explorer, Search, Run, Power, and Show desktop; adaptive row height for small screens |
| **Bar animations & tooltips** | Widget islands pop open above bar | All widget islands (`Memory`, `CPU`, `Disk`, `Network`, `AI limits`, `GitHub`, `Screen time`, `Wallpaper`, `Custom widgets`, `Device batteries`) and **Weather** morph smoothly open/closed out of their own pills (while keeping *Floating panels* support). Pinned app tooltips respect `bar.labels`, scale clearance with icon size, glide smoothly between apps, and fix stale wallpaper behind tooltips in live Liquid Glass mode |
| **Previews & Alt+Tab** | Static swap, `1..9` badges, skips minimized bar previews | Live cached DWM previews for minimized / `Win+D` windows in both bar hover popover and Alt+Tab, top-left app icon on bar previews, animated glass tracking & smooth cross-fade (`IDCompositionVisual3::SetOpacity2`), frame-0 Alt+Tab reveal with dark backing tile (no leftover border rectangle around loaded previews), fallback icon/album art only on DWM failure, removed `1..9` Alt+Tab badges, and fixed `Alt+Tab` after `Win+D`/minimize to select the top recent window instead of skipping to the second app |
| **Autostart, tray & Win+D** | `HKCU\...\Run` only | Elevated Task Scheduler logon task (`\Smooth`, `HighestAvailable`, `HKCU\...\Run` fallback), UIPI message filters & elevated tray right-click focus handoff, `SPI_SETWORKAREA` loop guard, `Win+D` desktop coverage checks |
| **Windows Search Indexing** | WinRT `StorageFolder` query (`DateModified` sort, flat score `60`) | Direct **`SYSTEMINDEX` SQL** via `Search.CollatorDSO` with a persistent warm COM worker (`4.5 ms` warm avg, `43.9 ms` cold), `System.Search.Rank` + stem relevance scoring (`80..=460`), `FREETEXT` content search (`65`), strict dot/hidden/system-folder & `AppData` filtering, SQL/wildcard escaping, `45 ms` debounce, and a cancellable bounded user-folder fallback (`44.7 ms`, `120 ms` cap) |
| **Accent colour wheel** | 8 fixed preset swatches + Auto + Windows | Clean **Automatic** (`A`), **As in Windows** (`W`), and expandable **interactive HSV colour wheel** with **Brightness** slider, live swatch preview, and editable **`#RRGGBB` hex field**; updates Smooth's palette live via an accent-only fast path without rebuilding glass layers |
| **Explorer pinning** | Manual pinning inside Smooth only | Elevated-safe **`WM_DROPFILES` drag-and-drop pinning** (works across UIPI from Explorer to taskbar apps or Start button/panel, resolving `.lnk` shortcuts cleanly), live **Explorer right-click *Pin to taskbar* sync** (`Taskband\Favorites` with `REG_NOTIFY_CHANGE_LAST_SET` + `User Pinned\TaskBar`), and live **Windows 11 right-click *Pin to Start* sync** (`start2.bin` watcher + `Export-StartLayout`) |
| **Glass flicker fixes** | Cross-magnifier callback, torn tiles & resize flashes | Guards `mag_scaling_cb` with `MAG_ACTIVE` and exact `(width, height)` so stale or cross-slot magnifier callbacks never drop live app captures or overwrite another slot; adds a 1-frame `DwmFlush` anti-tear confirmation guard for `69 px` Magnification API horizontal tiles on still menus; keeps `MagCapture` `DOUBT = 4`; avoids full `restyle()` when changing only the accent colour |

### What came with Smooth Light

The changes of [Smooth Light](https://github.com/RuslanAdyghe/smooth-liquid-glass) by **[RuslanAdyghe](https://github.com/RuslanAdyghe)** are part of this build:

- **Glass** that is drawn once for every frame of the monitor while it moves, also behind notifications at the top of the screen.
- **Steam on the bar**: installed games as covers, what was played last, the own status, and downloads with speed, graph and pause.
- **The graphics card**: how busy it is and which programs use it, and its memory, temperatures, clocks and power as the driver of AMD or NVIDIA tells them.
- **Notifications at the top of the screen**, with a countdown ring and stacking.
- **New animations** for islands and panels, the search at the bottom of Start, and a choice of islands for each screen.
- **T3 Code chat** in the panel of the AI limits, with dictation and pictures of the screen.
- **Music**: a choice of what stands beside the song, a playback bar that can be dragged, a player in quick settings, and lyrics line by line in the pill.
- **Settings in groups**, speeds in MB/s or Mbps, and a button to close windows in Alt+Tab.

![Settings in groups, the graphics card on the bar and its panel, closing windows from Alt+Tab, the T3 Code chat](docs/images/light-3.webp)

![Steam downloads, notifications at the top, the player in quick settings and three kinds of music pill](docs/images/light-features.webp)

*Drawn by Smooth itself with sample content.*

### Features merged from upstream PRs

- **[PR #11](https://github.com/fursonek/smooth/pull/11)** — Optional synced **lyrics** from LRCLIB, **custom JSON widgets** (`Island::Custom`, `[[widgets]]` in `config.toml`), and **unit conversions** in search *(its wireless dongle mouse battery toggle was replaced by PR #808 below)*.
- **[PR #52](https://github.com/fursonek/smooth/pull/52)** — Per-app **volume mixer** beside the main volume slider *(already included in `v0.6.0`)*.
- **[PR #75](https://github.com/fursonek/smooth/pull/75)** — Waits for actual **cursor movement** before changing selection in Alt+Tab *(already included in `v0.6.0`)*.
- **[PR #119](https://github.com/fursonek/smooth/pull/119)** — **AI plan limits** upgrades: provider logos (`claude.png`, `openai-dark.png`, `openai-light.png`, `antigravity.png`), `Detail::Accounts`, dual-ring bar view (`Ring::{Single, Dual, Off}`), `claude_keep` window preservation, and **Antigravity** (`agy`) CLI support.
- **[PR #808](https://github.com/fursonek/smooth/pull/808)** — Dedicated toggleable **Device batteries** island (`Island::Batteries`) & popover panel with BatteryHub snapshot/CLI support and identity-matched Windows Bluetooth battery readings, refreshed every 30 seconds.
- **[PR #1091](https://github.com/fursonek/smooth/pull/1091)** — **`Win+X`** and right-click Start **system tools menu** with Terminal / Terminal (Admin), Task Manager, management consoles, Run, settings, power, and Show desktop.

## Credits & Licence

**Smooth** was originally created by **[fursonek](https://github.com/fursonek/smooth)** and Smooth contributors. This build is based on `v0.6.0` (`f8599a8`, current fork release `v0.6.0-fork.3.3`) and adds the features and PR integrations listed above under the GNU General Public License v3.0.

[CREDITS.md](CREDITS.md) says who made what. The program is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes` and `compose` can be used in anything, under
MIT or Apache 2.0. Liquid Glass refraction and dispersion shader model adapted from **[SaMaili/liquid-glass-renderer](https://github.com/SaMaili/liquid-glass-renderer)**.
Live Liquid Glass performance improvements (region-based capture, dirty-rect GPU patching, adaptive pacing, and magnifier reuse) adapted from **[smooth-light](https://github.com/RuslanAdyghe/smooth-light)** by **[RuslanAdyghe](https://github.com/RuslanAdyghe)**.
Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0. Synced lyrics (when enabled) by [LRCLIB](https://lrclib.net).

Smooth is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
