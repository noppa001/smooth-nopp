# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Smooth: what they will notice, in plain words.

## 0.7.0-light.9+v12.1

- The settings stay open behind the pill, Start and the other panels, and are there again when those are closed. A click on them brings them
  forward. Settings, Bar, "Keep Settings open".

## 0.7.0-light.9+v12

A build of one's own: Smooth Light 0.6.1-light.9 by RuslanAdyghe, with the changes of Smooth 0.7.0 that fit to it, and these:

- Temperatures and the load of the graphics card in the processor island, which comes and goes with an animation. The load is the one the
  driver of NVIDIA tells.
- A light for the drives, calm or live, for all of them or for each.
- The islands of the processor and the disks can wait for a load, in percent.
- A turning ring in the place of the button while a Bluetooth device or a VPN connects or leaves.
- Speeds in MB/s, Start above its button and files by Everything from the start. "Clean memory" is left out.

## 0.6.1-light.9

### Fixed

- The accent colour you choose is used again. In light.8 Smooth ignored it and took one from the wallpaper. Your choice was kept, so it is
  back as soon as you update.

### New

- Shadows can wait until something is open: "Shadow only when expanded", under Settings → Appearance. The pills on the bar have no shadow
  then, and it fades in with the panel. Off at first.
- The processor and the graphics card have circles in the shared stats pill, like the memory and the disk.

## 0.6.1-light.8

### Music and lyrics

- Lyrics show line by line in the pill, and all of them in Home, where a click jumps to a line. If you had them on, they stay on.
- With Spotify's DJ, songs that are cut short get their lyrics too. This is new: if the words run ahead or behind, please say so.
- When the lyrics site does not answer, Smooth asks again after a few seconds instead of a minute.
- The player shows its own volume, and it is there as soon as the panel opens.
- The pill can show how far the song is with a thin line, and leave out players you choose.

### Liquid Glass and updates

- "Reset Liquid Glass" puts its sliders and the tint back to the defaults. It is at the end of "Liquid Glass options".
- The window about a new version shows what has changed, and nothing else.

### From the original Smooth

With everything new by fursonek and contributors up to 29 December 2026, except what is listed further down.

- **Start**: drag pinned apps into order and make folders, see all apps as a list, choose its size and where it opens.
- **The pill**: choose what it shows at rest. It can show Caps Lock, brightness and finished downloads.
- **The bar**: what an app offers in its menu, badges, a recycle bin, an island for virtual desktops, and use with a finger.
- **Notifications**: a card in a corner, reminders before events, and quiet while your screen is shared.
- **More**: seven days of weather, a calendar behind the clock, a stopwatch, copying the text in a picture, and QR codes for links.
- **Settings**: any page, or all of them, can be put back. New sliders for shadows and corners, and contrast themes are followed.

### Fixed

- A timer goes on after a restart of Smooth or Windows.
- File dialogs no longer leave an empty icon on the bar.
- Store games in full screen are on the bar, and Alt+Tab gets out of them.
- A second click on the button that opened Start or a panel closes it.

### Different from before

- Your settings are taken over. Three are gone: the fixed width of the pill with lyrics, the shuffle and repeat buttons on the music card
  (they are still in the pill when you point at it, if there is room), and "Open Start above the logo", which is now "Where Start opens".
- This edition keeps its own stats pill, graphics card panel and animations. So these parts of the original are not in it: "End task" in
  the lists of programs, choosing a drive or a network adapter, and its correction of the processor load before Windows 11 24H2.

## 0.6.1-light.7

### Better

- Moving games in the Steam panel is calmer. The others stay where they are, a line shows the gap your game will go into, and they make
  room once, when you let go.
- The game you hold is a little smaller, so that it does not hide the line. It stays under the pointer, and glides to its place however
  fast you moved it.
- **From the original Smooth**, with everything by fursonek and contributors up to 29 December 2026:
  - Win+E and folders open with the file manager you use, if it has registered itself for folders.
  - A right click on another app goes straight to its menu, without a click to close the first one.
  - The glow at the edge of the screen that calls a hidden bar can be switched off.

### Fixed

- Windows' question whether a program may make changes comes to the front, instead of waiting behind other windows.
- Smooth starts with Windows again after its file was moved.
- White tray icons turn dark on light glass, so that they can be seen.
- An app has its own icon again when the picture you chose for it is gone.
- The sound after changing the volume plays at the new volume, and not at all while the sound is off.
- Events in calendars that write the time with a small "z" are at the right hour.
- With Blur, the glass of the bar no longer flashes when something opens above it.

### Your settings

- **Your settings stay as they are.** Only light.6 put its own look in place of them, once. If you skipped it, nothing of yours is
  changed.
- If light.6 did change yours, you can still go back: *Settings* → *Privacy* → *Settings from a file* → *Load…*, and choose
  `config-before-light-6.toml` in `%LOCALAPPDATA%\Smooth`.

## 0.6.1-light.6

### Read this first

- **This version changes your settings, once.** Look, layout and most other choices are set to the new standard of this edition the first
  time it starts. Later versions leave your settings alone. Kept: your pins, icons and hidden apps, what is set for single screens, your
  weather town, accounts, calendars, order of games, language, shortcuts, lyrics on or off, and whether you use Liquid Glass or Blur.
- **To get your old settings back**: *Settings* → *Privacy* → *Settings from a file* → *Load…*, and choose `config-before-light-6.toml` in
  `%LOCALAPPDATA%\Smooth`.

### New

- New standard settings: a dark look with a blue accent and calm animations, slightly smaller; computer stats in one pill; Start above
  its logo; Steam and the graphics card on the bar; notifications at the top of the screen; a clock with seconds. The bar makes
  room for windows that cover it. Liquid Glass is clearer and deeper. A first start still begins with Blur.

### Better

- The size slider works live: the bar, the panels and the settings grow and shrink while you drag it.
- The buttons that come to the song under the pointer, and the colour picker, move with every frame of the monitor.
- Games in the Steam panel glide aside while you move one, and it stays under the pointer the way you took it.

### Fixed

- The accent colour you choose is shown as it is. On dark glass, blues and dark colours became pale.
- The Steam pill stays away on a computer without Steam.

## 0.6.1-light.5

### New

- **Your Steam games on the bar.** The Steam island opens your installed games as covers: click one to play, drag it to its place,
  right-click it for more. A download is on top of them, with its speed, graph and pause.
- **The graphics card**: how busy it is on the bar, the programs that use it most, and a second tab with its memory, temperatures,
  clocks, power and fan, as the driver of AMD or NVIDIA tells them.
- **Notifications at the top of the screen**, in glass, with a countdown ring and stacking. By ChamathSadaru.
- **New animations**, by Darkmuzishn0001. Islands open, close and switch along drawn curves, content slides instead of fading, app
  icons grow together with their island, and windows minimise into their icon. Springs can be switched off.
- **The search is at the bottom of Start**, and with several screens you choose which islands the others show.
- **Updates of this edition**: Smooth now looks for new versions of this edition, betas included, and no longer offers the original in
  its place.
- **Chat with T3 Code** in the panel of the AI limits, by adame: your threads, new ones, dictation and pictures of the screen. It needs
  T3 Code on the same PC, and can be switched off under *AI and T3 Code*.
- **Choose what stands beside the song**: the sound wave, whose place the buttons take under the pointer, buttons that are always
  there, or those with a progress bar you can drag.
- **A music player in quick settings** (Win+A). Off at first: *Music* → *Player in quick settings*.
- **Lyrics can keep the pill at one width**, which you set.
- **Settings in groups.** Music, Steam, devices and the AI have pages of their own. Every setting is still there.
- **Speeds in MB/s or Mbps**, and a button to close a window in Alt+Tab.

### Better

- Moving glass is drawn once for every frame of the monitor. Before, it could not keep up above 60 Hz.
- The programs in the panels of the memory and the processor are there at once.
- The covers in the Steam panel are there at once, and take less memory.
- Liquid Glass looks clearer when you switch it on for the first time. Settings you already have stay.

### Fixed

- Notifications could make Windows write to the disk without end. Based on work by avram-florin.
- A click on a notification opens what it is about, such as the chat, when its app listens for clicks. Before, it mostly only
  brought the app forward.
- A Steam download that was called off stayed on the bar as paused.
- Window previews flickered, most of all while a video was playing.
- From the previews of one app to the next, whole panels slid past each other and pictures stood out at the sides. Now the panel
  goes over to the next app, and nothing shows outside of it.
- The colour picker flickered and could show the window underneath.
- A hidden bar came back, and Alt+Tab began, with an old picture in the glass.
- Memory kept growing while you used it. Windows keeps a part of every magnifier that is closed, so those behind the
  live glass are now used again.
- The fog symbol in the weather was a white box.
- A wireless mouse that answers late could bring Smooth down while it read the battery.

## 0.6.0-fork.3.3

### New

- **Live Liquid Glass performance overhaul** adapted from **[smooth-light](https://github.com/RuslanAdyghe/smooth-light)** by **RuslanAdyghe**: region-based Windows Magnification API (`MW_FILTERMODE_EXCLUDE`) capture, dirty-rect D3D11 GPU patching, adaptive pacing, and magnifier reuse.
- **Fast Windows Search Indexing (`SYSTEMINDEX`)**: direct `Search.CollatorDSO` SQL queries over a persistent warm COM worker (`4.5 ms` warm avg, `43.9 ms` cold), `System.Search.Rank` + stem relevance scoring (`80..=460`), `FREETEXT` content search (`65`), strict dot/hidden/system-folder & `AppData` filtering, SQL/wildcard escaping, `45 ms` debounce, and a cancellable bounded user-folder fallback (`44.7 ms`).
- **Interactive accent colour wheel**: replaces the 8 fixed presets with **Automatic** (`A`), **As in Windows** (`W`), and an expandable HSV colour wheel with **Brightness** slider, live swatch preview, and editable `#RRGGBB` hex input.
- **Explorer drag-and-drop & live pin sync**: elevated-safe `WM_DROPFILES` drag-and-drop pinning across UIPI to the taskbar or Start (resolving `.lnk` shortcuts), live Explorer right-click *Pin to taskbar* sync (`Taskband\Favorites` + `User Pinned\TaskBar`), and live Windows 11 right-click *Pin to Start* sync (`start2.bin` watcher + `Export-StartLayout`).

### Better

- Fixed live apps disappearing behind glass menus (replaced the broken `mag_scaling_cb` HWND check with `MAG_ACTIVE` + exact `(width, height)` matching).
- Fixed top-band flickering on still glass menus over acrylic/GPU-accelerated windows with a 1-frame `DwmFlush()` anti-tear confirmation guard for torn horizontal Magnification API tiles.
- Reset glass epochs cleanly on live-mode/wallpaper changes, kept `MagCapture` `DOUBT = 4`, and added an accent-only fast path so colour edits no longer tear down glass layers.

## 0.6.0-fork.3.2

### Better

- Removed the leftover dark backing border rectangle around loaded taskbar hover app previews (dark backing now renders only when DWM thumbnail creation fails).

## 0.6.0-fork.3.1

### Better

- Fixed `Alt+Tab` after `Win+D` or minimizing an app reopening a different window: Smooth now tracks true most-recently-used (MRU) activation order across `Win+D`, ignores desktop/shell overlay activations, and selects the last active app first when switching from the desktop.
- Updated README to the `35fe96c` base with Liquid Glass, Spotify, Wallpaper Engine, Device batteries (PR #808), and `Win+X` system tools menu (PR #1091) previews.

## 0.6.0-fork.3

### New

- Liquid Glass material (`Material::Glass`) with D3D11 HLSL bevel refraction, RGB chromatic dispersion, directional specular light, splay sheen, adjustable border hairline, linear zero-tint frost diffusion, collapsible options, resource warning, and `games.blur_in_fullscreen` fallback/prune.
- Backdrop blur radius (`0–24`) and shadow toggle, radius (`0–64`), and opacity (`0.0–1.0`) controls.
- App icon press animation styles (`Bubbly`, `macOS`, `Windows`) and a custom Smooth logo picker (`look.logo`).
- Wallpaper Engine integration with `All` / `Wallpaper Engine` / `Windows` tabs, Active/Recent badges, preview thumbnails, CLI switching, Pause/Play + open footer, and a toggle under **Settings → Bar → Islands**.
- Local Spotify SMTC integration with Shuffle/Repeat controls, `home.prefer_spotify`, and fallback accent colour.
- Dedicated toggleable **Device batteries** island and popover panel (PR #808) with BatteryHub snapshot/CLI support and identity-matched Windows Bluetooth battery readings, refreshed every 30 seconds.
- **Win+X** and right-click Start system tools menu (PR #1091) with Terminal / Terminal (Admin), Task Manager, Device Manager, Event Viewer, Disk/Computer Management, Run, Settings, Power, and Show desktop.
- Community PR features: synced LRCLIB lyrics (`home.lyrics`), custom JSON metric widgets (`Island::Custom`, `[[widgets]]`), search unit conversions, AI provider logos, `Detail::Accounts`, dual rings (`Ring::Dual`), `claude_keep`, and Antigravity CLI support.
- Elevated Task Scheduler logon task autostart (`\Smooth`, with `HKCU\...\Run` fallback) and UIPI message filters for shell hooks and AppBar messages.

### Better

- All widget islands (`Memory`, `CPU`, `Disk`, `Network`, `AI limits`, `GitHub`, `Screen time`, `Wallpaper`, `Custom widgets`, `Device batteries`) and `Weather` now morph smoothly open and closed out of their own bar pills like Home, Start, and Quick Settings.
- Live cached DWM thumbnails for minimized / `Win+D` windows in both the bar hover popover and Alt+Tab.
- App icon shown in the top-left corner of taskbar hover previews, with smooth cross-fades and animated glass tracking when switching between apps.
- Alt+Tab after `Win+D` or minimizing an app now selects the top recent window instead of skipping to the second app, and removes the leftover backing border rectangle around loaded previews.
- Fixed pinned app tooltips showing stale wallpaper behind them in live Liquid Glass mode (`Overlay::update_glass` / `update_liquid` now update tooltips and `style.raw_wall`).
- Fixed pinned app tooltip clearance and smooth glide between adjacent icons.
- Centered **Device batteries** island icons and labels symmetrically with clean spacing.
- Elevated tray right-click focus handoff, `SPI_SETWORKAREA` loop guard, and `Win+D` desktop coverage checks.
- Clean `GlassOptions` constructor for `GlassStyle::new` (passes strict `RUSTFLAGS=-Dwarnings` clippy checks).

## 0.7.0

Not released yet. This is what is in so far; more is on its way.

### New

- The settings have a search field, and what stood on long pages has pages of its own.
- Settings can be kept in a file and loaded from one, under Settings → Privacy. A change you make to `config.toml` yourself is taken over at
  once.
- Smooth can be installed from Settings → General, so that it is in Start and under Installed apps.
- There is a version for PCs with an ARM processor, `smooth-arm64.exe`. It updates itself like the other one.
- Pointing at the preview of a window can show the window whole. Switch it on under Settings → Apps and windows → "Peek at windows".
- Drag a file onto an app and rest there: its window comes forward, or its windows to choose from, so that you can drop the file.
- The pill can show every new song for a moment, also while the bar is hidden. Switch it on under Settings → Home panel → Music.
- Windows that ask to be left out of the taskbar can be shown on the bar and in Alt+Tab, one by one, under Settings → Apps and windows.
- Start finds programs that are only on your desktop, the tools of Windows such as Device Manager and Services, and programs by the name of
  their file, such as `regedit`. What you chose for the same letters before comes first the next time.
- In Start, the right arrow reaches what can be done with a result, such as running it as administrator.
- Dates work when you add an event or a to-do, in every language: "Dentist 5 January", "Trip May 5, 2028", "Zahnarzt am 5. Januar um 15 Uhr".
- The wheel turns the calendar of the home panel, by weeks or by months.
- AI limits: accounts of T3 Code are found when it works in WSL, too, and a click on a notification of the Claude app opens the session it came
  from.
- The bar has a left and a right end now. Drag any island there, also the pill and the clock, or choose its place under Settings → Islands.
  What stays in the middle is still centred.
- A layout "As in Windows" under Settings → Bar puts Start and the apps on the left, and the clock and the rest on the right. "Reset the
  layout" brings the old one back, and "Lock the layout" keeps everything from being dragged by accident.
- With several screens, each one can have a bar or not, hide it by itself or not, and leave out islands. Choose the screen at the top of the
  pages Bar and Islands.
- Choose how far the bar is from the edge of the screen, down to touching it.
- A strip of glass behind the bar, from side to side: always, or only while a window is maximised. Off by default, under Settings → Bar.
- A thin line can show where a hidden bar comes out. It turns amber when a program wants you. Off by default.
- Hibernate is in the power menu and in search, on computers where Windows can do it.
- Hold Shift while you click Restart, and Windows starts into its recovery options.
- Paired headphones and speakers can be connected and disconnected in quick settings. The list says when that is under way and when it did
  not work.
- A new page in the settings, "Quick settings", chooses the tiles and puts them in order.
- New tiles, off until you want them: dark mode of Windows, airplane mode, hotspot, VPN, battery saver, and one that mutes all microphones.
- The night light tile switches night light itself.
- A Wi-Fi network can be forgotten.
- Percentages on the sliders for volume and brightness (off until you switch them on).
- One brightness slider for all screens, for those who want it (off).
- A sound after changing the volume, as in Windows (off).
- The language of the keyboard stands next to the clock as soon as there is more than one, for the window you are typing in. A click lists
  all of them, the wheel goes through them, and Japanese, Chinese and Korean show their input mode. It is under Settings → Islands.
- The pill names the new language for a moment when it changes; this can be switched off.
- Seconds on the clock, the date in three forms or none at all, and the date below the time, all under Settings → Islands.
- Choose which symbols the island with the clock shows: clock, weather, network, sound, battery, microphone and camera.
- Batteries of Bluetooth devices: levels for headphones, mice, keyboards and controllers in the quick settings, and, if you like, up to
  three small rings next to the clock that turn orange and red when a battery runs low.
- Airplane mode has its own symbol in the bar.
- The glow at the edge of the screen that shows when you call a hidden bar with the mouse can be switched off.
- Choose what the pill shows while nothing is going on: a greeting, the date, the weather, words of your own, only a dot, or nothing at all.
  With nothing it leaves the bar and comes back when there is something to say.
- The brightness keys of a laptop show in the pill, like the volume, and the Windows bubble stays away.
- The pill can show Caps Lock, Num Lock and another sound output for a moment (Settings → Islands, off by default).
- Point at the music in the pill and it offers previous, pause and next. Can be switched off (Settings → Islands).
- Choose whether the pill shows music at all, and leave out single players, such as the browser. Such a player also makes way for another
  one that plays.
- The pill can show how far the song is, with a thin line (Settings → Islands, off by default).
- The music card in Home has the volume of the player, and a dot for each player, so that you can go straight to the right one.
- A click on the song in Home brings the browser window forward in which it plays.
- The words of the song in the pill, line by line, and all of them in Home, where a click jumps to a line. They come from lrclib.net, which
  gets title and artist, so this is off until you switch it on (Settings → Islands).
- A click on the music can open just the player, a small panel with its volume, instead of all of Home (Settings → Islands, off by default).
- A finished download waits in the pill: click to open it, show it in its folder or drag it away. Programs are only shown in their folder
  (Settings → Notifications, off by default).
- Drag the pinned apps of Start into the order you like. Drop one on another and they become a folder, which you can name, open and take
  apart again. Ctrl with an arrow moves one from the keyboard, and the menu of an app makes folders too.
- All apps can be shown as a list with letters, if you like with the folders of the Windows menu. "A–Z" takes you to a letter, in the list
  and among the tiles.
- Choose where Start opens: out of the pill, at its button, or in the middle of the screen. It comes in three sizes, and pinned apps, recent
  files and all apps can each be left out.
- Win+X, or a right click on the Start button, opens a menu with the tools of Windows, a terminal, and shutting down.
- "Take over" in the settings brings the pins of the Windows Start menu into Start, once.
- More search engines for the web, and any other one by its address.
- If the program Everything is running, it can find the files, on all disks (off until you switch it on).
- The Start button can show four squares or a picture of your own, or not be there at all.
- A right click on an app on the bar lists what the app offers itself, such as recent folders.
- Count with days in the search: "today + 90" or "24.12. - today".
- Buttons for your documents, downloads and pictures beside the power button of Start (off).
- An app you never use can be hidden from Start. The search still finds it.
- If you prefer them, the Start menu of Windows and its search can stay in use while Smooth does the rest (off).
- Copy the text in a picture: from the card of a screenshot, or from the menu of a picture in the clipboard list. Windows reads it on your
  computer.
- A copied link can be shown as a QR code for your phone, and a copied colour can be copied as rgb or hsl from its menu.
- Forget copied things after a day, a week or a month, and choose how many are remembered: 50, 150 or 500 (Settings → Privacy).
- New notifications can show on a card in a corner of the screen instead of in the pill, and with several screens you choose which one tells
  (Settings → Notifications).
- Smooth can hide the banners of Windows, so that nothing shows twice. Calls, alarms and reminders keep theirs. Off by default.
- Notifications and login codes can also show over a video or a game in full screen. Off by default.
- The pill can say so when a window flashes, for messengers that do nothing else when somebody writes. Off by default.
- A stopwatch, next to the timer in Home.
- A timer can ring when the time is up, and offers five more minutes. Choose which quick timers Home has, and whether a break follows focus.
- Smooth can remind you 5 to 60 minutes before an event. When the event has a video call, the pill has a button to join it.
- A click on the clock can open a calendar of its own, with the whole month and the events of the day (Settings → Islands).
- The weather shows seven days with the chance of rain, the hours of the day you click, the UV index and the next sunrise or sunset. Air
  quality can be switched on.
- Windows in Alt+Tab have a button to close them: point at one and click the ×. Ctrl+W closes the chosen one, like Delete.
- The bar and its panels work with a finger: tap, hold for the menu, push lists with momentum, and drag islands and apps along the bar. The
  keyboard on the screen comes when you tap a field, and the panel makes room for it.
- An island for your virtual desktops, as dots or numbers. Click one to go there, turn the wheel for the next, click the one you are on for
  Task View, or right-click to add or close one. Off by default, under Settings → Islands.
- The mouse wheel over the bar can switch virtual desktops instead of changing the volume, under Settings → Bar.
- Alt+Tab can show only the windows of the screen you are on, choose windows only by click, and open at the bar instead of in the middle.
  All off by default, under Settings → Apps and windows.
- Alt and the key above Tab can go through the windows of the app in front. Off by default, under Settings → Shortcuts.
- Apps on the bar show their badges, such as the number of unread messages, and how far they are with a copy or a download. Can be switched
  off under Settings → Apps and windows.
- Drop files on an app to open them with it. Drop a program or a shortcut between the apps to pin it there. Files held over the button for
  the desktop bring the desktop out.
- Choose what a click on an app with several windows does: go to the next one, as before, or show all of them. Or give every window an icon
  of its own, if you like with its title.
- Every open profile of a browser has an icon of its own, with its picture, and can be pinned.
- Shift and a click on an app opens a new window.
- The wheel over an app can go through its windows, or change how loud that app is (off).
- With "Peek at windows" switched on, pointing at the button for the desktop shows the desktop.
- Choose which apps show their windows while you point at them: all, only those with several windows, or none.
- The apps you used last can stay at the end of the bar, up to five of them (off).
- Under open apps there can be lines instead of dots, or nothing at all.
- Choose how much the icons grow under the pointer, and whether they hop. Square icons, as many games have them, can be rounded off (off).
- Drag the icons of programs in the background from quick settings onto the bar, put them in the order you like, and drag them off again.
- Icons in the background that you never need can be hidden, under Settings → Islands → "Tray icons".
- A small arrow on the bar can open the other icons in the background, instead of quick settings (Settings → Islands, off).
- A slider for the shadows under Settings → Appearance, from as they were down to none at all.
- A slider for the corners, from round to square, and a choice for the border of the glass: off, normal or clearer.
- Animations can be on or off in Smooth, whatever Windows is set to.
- While Windows saves energy, Smooth does too: the glass is made from the wallpaper, movements are calmer, and nothing keeps moving. Can be
  switched to always or never.
- Contrast themes of Windows are followed: their colours, plain backgrounds, and outlines around cards, buttons and fields.
- A window that is minimised goes to its icon on the bar, and comes back out of it.
- The typeface is picked from a list of those installed.
- White is among the accent colours.
- Live glass on Windows 10, from version 2004 on.
- An island for the graphics card, whoever made it: its load with a small curve, its video memory or its temperature. The panel shows the
  model, all three, and which apps use it most. With two cards it shows the one that is busier. (Settings → Islands, off)
- Choose how much memory, processor, graphics card, disks and network show on the bar: everything, a compact form, or only the number.
- Choose which drive the disk island is about, or all of them together.
- Choose which network adapter the network island measures, and see speeds in Mbps instead of MB/s.
- End a program from the lists in the panels of memory, processor and graphics card: click it, choose "End task" and confirm. The same menu
  shows it in its folder.
- A button in the panels of memory, processor, graphics card, disks and network opens the Task Manager.
- A recycle bin at the end of the apps: click to open it, drop files on it, empty it from its menu. (Settings → Apps and windows, off)
- A page of the settings, or all of them, can be put back to how they were at first. What you pinned, hid or named stays.
- AI limits can show the session and the week of each account together: one ring around the other, two numbers beside them (Settings → AI
  limits, off by default).
- On the bar, choose between one ring, a ring for each account, numbers, numbers with the symbol of the service, or its name. A right click
  on the island changes it too.
- Smooth can ask Claude Code and Codex themselves how much is left, so the numbers stay right without a terminal. It starts them hidden, for
  a moment, now and then, and never touches your sign-in (off by default).
- Several accounts of Claude Code each show their own limits, named after the folder they are kept in.
- The spending limit of Claude Enterprise shows with the sum that is left.
- Services you pay by use can show what is left in money, such as "$12.40 left". The answers of DeepSeek and OpenRouter to a question for
  the balance work as they are; the key stays with your own script.
- Limits that Orca keeps on this PC can be shown (off by default).
- What `agy usage --json` of Antigravity prints can be saved to a file and shown. Smooth does not start it, because Google does not want
  other programs to.
- With many accounts, the panel can put those of one service together in short lines (off by default).
- The pill can tell when a session of GitHub Copilot or OpenCode is done or has a question, and a click opens it. OpenChamber is included
  (Settings → Notifications, off by default).

### Better

- The previews of windows and the pictures in Alt+Tab are sharp enough to read. Those on the bar come sooner, and minimized windows have one,
  too.
- Alt+Tab lists windows by when you used them. A video that stays on top is no longer always first.
- On a touchpad lists follow your fingers exactly, a wheel moves as many lines as you set in Windows, and long lists can be dragged by the mark
  at their edge.
- The icons of packaged apps have no square plate behind them any more, and those of Steam games keep their transparency.
- With several screens, each bar shows the wallpaper of its own screen and follows a slideshow, an app moves to the other bar with its window,
  and during a game the numbers go on on your other screens, where the bars take clicks.
- Icons in the background: all of them are there, with a name and with the preview some programs show while you point at them. Their messages
  carry the picture of their program, and a click goes to it.
- The search forgives one slip of the fingers, finds names with accents when you type them without, and knows what was typed on the English
  layout instead of the Russian one. Pages of the settings are found by many more words.
- `localhost:3000`, `192.168.1.1` and addresses of more countries open right from the search, and `wiki …` opens the Wikipedia of your
  language.
- Adding an event understands more ways to say it: "3 p.m.", "tomorrow at 5", "this Friday", "the day after tomorrow". Turkish knows many
  more days and times.
- The home panel grows with your notifications and to-dos where the screen has the room, and the list of a day scrolls.
- The song stays in the pill until the next one begins, without a jump in between.
- Small grey text is easier to read, and black icons in the background are light on dark glass.
- "Close" is the last line in the menu of an app, where Windows has it.
- Times, sums and dates are written the way your language does it.
- The town search takes a state or a country after the name.
- A calendar can be up to 32 MB. One that is larger says so instead of staying empty.
- A calendar can also be a file on this PC, such as one exported from Outlook.
- Smooth does less while nothing changes, during a game and while the screen is off.
- Smooth starts on a fresh Windows, without anything else to install. In the Xbox mode of Windows the bar stays off the screen.
- The size is a slider now, from 70 to 150 %, instead of four steps.
- The settings say so when an island finds no room on your screen.
- Islands can be dragged while the settings are open.
- A click on the Wi-Fi network in use asks before it disconnects.
- The Wi-Fi list says which network is being joined, stays complete meanwhile, and the password can be shown while you type it.
- The wheel turns the volume and the brightness up and down over their sliders in quick settings.
- A right click on a tile opens the page Windows has for it, and on the volume slider the choice of the output.
- The sound page has buttons to the pages of Windows for spatial sound and for an output of its own for each app.
- Mice, keyboards and other devices in the Bluetooth list lead to their page in Windows.
- The battery of a laptop is green while it charges, orange with the energy saver and red when it runs out. Its percentage can always be
  there, only at 20 % or less, or never.
- The symbols next to the clock say what they mean when the pointer rests on them: the name of the network, the volume, the time the battery
  lasts.
- The search in the settings says in which section a result is.
- With floating panels switched off, the panels of the islands grow out of them, too.
- Win+E and the folders in Smooth open with the file manager you use, if it has registered itself for folders.
- A right click on another app goes straight to its menu, without a click to close the first one.
- The highlight glides over the gaps between two rows instead of going out and coming back.
- The pill keeps its width while it shows the volume, so the islands beside it stay where they are.
- Dragging the brightness of an external monitor is quicker.
- Start shows the picture of your account.
- The search also finds the services of Windows, the Run window and "Show desktop".
- What you pin to the Windows taskbar shows up on the bar at once.
- In a menu, typing a letter goes to the next entry that begins with it.
- The program file is smaller than that of 0.6, although there is a lot more in it.
- Text that looks like an access key or a private key is no longer remembered when you copy it. Can be switched off under Settings →
  Privacy.
- The space key, or a click on the picture, shows a copied thing with all the room there is.
- Smooth stays quiet while your screen is shared, recorded or shown by a projector. Can be switched off under Settings → Notifications.
- The notifications of one app are together in Home: the newest shows, and a click on the number lists the rest.
- An app that wants your attention is much easier to spot on the bar.
- When focus ends, Smooth says who wrote in the meantime.
- A file can be taken off the recent ones with a right click. The file itself stays.
- The settings say how to add holidays to the calendar.
- A click beside Alt+Tab closes it without switching.
- Alt+Tab opens a little faster.
- Windows on all desktops are on the bar and in Alt+Tab when Windows is set that way.
- The settings for the icons of the apps have a group of their own.
- Scrolling over an icon in the background goes to its program, some of which change the volume that way, and no longer to the volume of
  Windows.
- The settings say why the glass is solid when transparency is switched off in Windows.
- Buttons with nothing but an icon say what they do when you point at them.
- The lists of the hungriest programs count the helpers of an app to that app, so a browser is one line with all it really uses. Programs
  Windows keeps closed to others, such as the virus scanner, are counted now too.
- The panel of the processor tells how long Windows has been running.
- The GitHub panel shows what you did in the last 7 and the last 30 days.
- A file with limits of your own is read again as soon as it changes, not only every few minutes.
- A click on a notification goes where the program wants it to, such as to the conversation, and not only to its window. Programs that name
  nobody to tell are brought forward as before.

### Fixed

- Smooth no longer keeps Windows writing to the disk while there are notifications. That could be gigabytes within minutes.
- The taskbar of Windows should no longer flash on a second screen, and it comes back in full, whatever happened to Smooth. If it still flashes
  for you, tell us how your screens are set up.
- Pressing Win over a game or a program that runs as administrator opens our Start instead of the one of Windows, or both.
- Games that take the whole screen for themselves no longer minimize right after they start.
- The bar comes back when Win+D shows the desktop over a game. Overlays of other tools no longer make it go away.
- The bar goes back into place after the screen was off. We could not see this one for ourselves, so tell us if it still happens.
- Two apps with the same launcher no longer share a button, and a pinned app no longer gets a second one when it is opened.
- With a hidden bar at the top, the close button of a maximized window can be clicked again.
- Maximized windows no longer end up below the bar after Explorer was restarted.
- Panels and menus open where their island is going to be, not where it was a moment ago.
- After a menu of the bar closes you can go on typing in the window you were in, and a click on an app brings its window back also when it was
  minimized a moment ago.
- The first letter after Win+Space is no longer lost in Telegram, and programs that listen for Ctrl+Win hear it again. Alt+Shift+Tab goes
  backwards every time.
- The power mode in quick settings is the one Windows uses, and changing it works.
- "Sleep" works on computers with Modern Standby. We could not try this one ourselves, so tell us if it still does nothing.
- Smooth looks at the microphones far less often, so security programs should stop asking about it. The camera icon works again on newer
  versions of Windows.
- Covers that were missing, such as those of Amazon Music, are shown, and a click on a song opens its player also when that only sits in the
  tray.
- Settings, to-dos and the clipboard list are no longer lost when another program holds their file, and one damaged entry no longer costs the
  whole list.
- What is copied while another program keeps the clipboard busy is no longer missed, and Ctrl+V right after choosing something from the list no
  longer pastes it twice.
- Login codes you copy are kept out of the clipboard history of Windows. What you copy from Google Password Manager is not kept in the list.
  Codes that look like a year are found, and a phone number is not taken for one.
- Notifications you cleared stay away after the next start. Those that showed "{title}" show their words, and a click no longer opens a
  different one.
- Events that repeat are on the right days, also around the change to summer or winter time, and a very full calendar no longer makes Smooth
  slow.
- A timer of ".5h" takes half an hour and not five.
- "1h 30" and "1:30:00" work as timers too, and a button starts what you typed.
- Networks whose key has 64 hexadecimal digits can be joined, and a second attempt to join is no longer undone by the first.
- The memory of programs is counted as in Task Manager, and the network shows no false peak after it was away.
- AI limits: the limits of Claude are right when the Claude app comes as a package of Windows, the newest reading of Codex counts, and readings
  that make no sense are left out.
- The calculator takes capital letters and `ln(e)`, and gives no answer to sums that divide by zero on the way.
- The colours and the wallpaper in the pill follow at once when the wallpaper changes.
- The last two icons missing on Windows 10 are there.
- Smooth goes on looking for updates after you switched that on. It looked only once.
- The date and the clock stand on one line. At 100 % the clock could be a pixel lower.
- Wi-Fi networks with other than plain English letters in their name can be joined.
- The switches for Wi-Fi and Bluetooth no longer jump back for a moment after a click.
- Headphones count as connected only when sound can reach them.
- The glass of the bar no longer flashes when something opens above it.
- Windows' question whether a program may make changes comes to the front, instead of waiting behind other windows.
- Smooth starts with Windows again after its file was moved.
- White tray icons turn dark on light glass, so that they can be seen.
- When the picture you chose as the icon of an app is gone, the app has its own icon again, and shortcuts to programs without an icon show
  that of their window.
- The sound after changing the volume plays at the new volume, and not at all while the sound is off.
- Events in calendars that write the time with a small "z" are at the right hour.
- The bars beside the music also dance on headphones and sound cards with many channels.
- A date typed into the search is no longer taken for a sum.
- Store games in full screen are on the bar, and Alt+Tab gets out of them.
- File dialogs no longer leave an empty icon on the bar behind.
- After minimising a window, Alt+Tab goes back to it first.
- Win+← and Win+→ also move windows while a game keeps other shortcuts from working.
- A second click on the button that opened Start or a panel closes it, also when the panel has grown over that button.
- An app that is hidden from the bar shows again when you pin it from Start or the search.
- File Explorer can be pinned and started also where Windows leaves it out of its list of apps.
- On versions of Windows before 24H2 the load of the processor was a few percent below what the Task Manager shows.
- A timer goes on after you sign out, restart Windows or Smooth ends in another way.
- The words next to the pointer follow what they tell about, such as the speed in the tray icon of a VPN.

## 0.6.0

### New

- Smooth speaks 16 languages: English, Czech, German, Spanish, French, Italian, Hungarian, Polish, Portuguese, Vietnamese, Turkish,
  Russian, Japanese, Korean, and Chinese in both ways of writing. It follows the language of Windows, or the one you choose under
  Settings → General.
- "Dentist tomorrow 3pm" works in all of them, and so does a timer. Smooth also understands the languages of the keyboards you have
  installed.
- A button in the corner shows the desktop, and a second click brings your windows back. Turn on "Show desktop" under Settings → Bar →
  Islands. It can be dragged along the bar like the others.
- Win and Alt+Tab can open Smooth in full-screen games too. They follow what you chose under Settings → Shortcuts.
- Win+N opens the notifications, Win+Ctrl+V the volume of each app, and Ctrl+Esc opens Start.
- The clipboard list has a button that clears everything you did not keep, and buttons to copy, keep and delete on the chosen row.
- The limits of Claude can come from the Claude app, without Claude Code. Choose it under Settings → AI limits.
- A click on the cover or the title of a song opens its player.
- Alt+Tab shows a picture of minimized windows.
- Your own events count down in the pill, not only those from calendar links.
- The list of Wi-Fi networks has a button to look again.
- Every download comes with a checksum and a proof that it was built from the public code.

### Better

- The settings stay open next to other windows, so you can look something up while you change them.
- Login codes from notifications are not written to the disk, unless you keep one. Those that older versions kept there are removed.
- Notifications are read only while something shows them, and only when there are new ones.
- The bars of the player follow the music, also when it is quiet or plays on another output.
- Live wallpapers keep moving while a panel is open.
- Panels leave the disks and the power settings alone until something shows them, so they open faster.
- Search finds names with more accents without typing them, and knows more kinds of web addresses.
- Chinese, Japanese and Korean text is drawn inside the field while you compose it.
- Removing Smooth leaves nothing behind that it added elsewhere.
- The language no longer depends on your region. With Windows in English, Smooth is in English.

### Fixed

- The Start menu of Windows should no longer open together with ours. That happened with games like Counter-Strike 2, on a busy PC, and
  next to PowerToys. If it still does for you, tell us in which game.
- Start opens only when Win was pressed alone, not after a longer shortcut.
- The taskbar of Windows hides also when Smooth starts before it. A restart of Explorer is no longer held up, and icons in the background
  come back after it.
- With space reserved for the bar, windows end where it begins again.
- The bar stays while the menu of an icon in the background is open. Their menus open next to them, and a double click reaches them.
- Notifications of Windows make their sound again.
- Smooth joins WPA3 and older WPA networks, and keeps a saved network when joining fails.
- The brightness of a laptop screen is right on battery, and quick settings notice the charger and waking up.
- Previews of windows come back after the graphics driver was reset.
- A window closed in Alt+Tab no longer leaves a gap, and a last row that is not full stands in the middle.
- "Draw on it" opens the picture in newer versions of the Snipping Tool.
- Space on a button no longer types a space into the search field as well.
- Cleared notifications stay cleared.
- The pill names only programs that really use the microphone.
- The limits of Codex come from the newest session of the account you use.
- Events that repeat once a quarter, every two weeks or on extra dates show on the right days.
- Login codes that look like a year are found, and telephone numbers are not taken for one.
- The calculator reads 5,000 as five thousand, and a price is no longer taken for a time.
- A copy of more than 500 files is kept whole.
- "Run as administrator" keeps what a shortcut hands to its program.
- Steam games are in Start once, not twice.

More than fifty people made this version. For the languages, thank you @AlexBrin, @ltwpzhg3794-cmyk, @NikolaJyun, @giorno3247, @nazunamoe,
@networkchannel, @pavelsiller, @ardakrt, @aquirozdev, @DeadforKen, @miguepaintball, @VitorAf0nso, @luh3o, @recn1, @23xjzjdfqif123175,
@Carpethuret and @Taekominami! For everything else, thank you @4i8, @9050nasser, @AakashMutum, @adityasinha-4real, @akashsaladi,
@benoitzelsmann, @BlackSoul1337, @CJKaufman, @cremedebacuri, @Danielxpj, @daviddimi, @demacrook, @DizaDesire, @dxrk666, @fransobral,
@GOLDSTEALTH, @Hasher95, @Incognito391, @Istiak-ahamed, @lemon079, @lunar-me, @mirpri, @MMETehrani, @Normolo, @p4c1f1cu5, @pyrosensei,
@RevKM, @rudycelekli, @saltlake002, @ssh-gaurav, @uqruu8, @vijaydotin, @vladimirdeynichenko, @VoolFI71, @webtools-dotcom, @X1nDi, @Xiasts,
@yrCodem, @yuvrajsarvaiya505-lgtm, @damian5602, @melkor2193 and @brnmadalena, and everyone who wrote down what went wrong!

## 0.5.0

### New

- Icons of programs in the background can be pinned to the bar. Choose "Pin icons" in quick settings, or go to Settings → Bar → Tray
  icons.
- With a bar on every screen, each can show only the apps that have a window there. It is "Open apps" under Settings → Bar.
- Panels can float beside the bar, so nothing on it moves when they open. Turn on "Floating panels" under Settings → Bar.
- The preview of a player has buttons for previous, pause and next, and they reach that player and no other.
- The volume of each app is one click away: the arrow next to the volume in quick settings.
- The size of the app icons on the bar can be chosen, from 16 to 32 pixels.
- A middle click can close an app instead of opening a new window. There is a switch for it under Settings → Bar.
- The disk island can show how busy the disk is instead of the free space.
- The accent can be the one of Windows. That also follows programs with moving wallpapers when they set it.
- The brightness of a screen that shows HDR can be changed.

### Better

- Search finds files on all disks when Windows is set to index them.
- New programs show up in Start within seconds, and uninstalled ones leave it.
- A click on a notification opens what it is about when the program says where that is.
- The bar steps aside for more games, not only those from Steam.
- Another tab or another page of the settings changes only what is new, and the rest no longer blinks. Changing a colour or a size no
  longer takes you back to the top of the page.
- Icons in the notification area are sharp.
- A picture of the wallpaper stands in for the glass on Windows 10, and the icons there are no longer empty boxes. Smooth is still made
  for Windows 11.

### Fixed

- SourceTree and other programs that show their progress on the taskbar no longer crash at their start.
- Menus of icons in the background stay open, and the bar no longer covers their last entries.
- Pinned profiles of Chrome and Brave have their own icon, open, and keep their windows to themselves.
- The bar comes back over maximized windows that draw their own title bar.
- Programs that dim the screen or draw on it no longer make the bar go away.
- Alt+Tab goes to the previous window even when the pointer lies over another one.
- Turning off the bar on other screens no longer crashes Smooth when the settings are open on one of them.
- A laptop beside a bigger screen has its brightness back, and a screen that cannot be dimmed no longer dims another one.
- Events made in other time zones show at the right time. Events on weekdays stay away from the weekend, and those that give their length
  have one.
- "timer 1.5h" runs for an hour and a half, not for fifteen hours.
- A screenshot flies into the pill once, not twice.
- The preview of a colour stays in sight while you pick it.

Most of this was made by people who joined in since the last version. Thank you @yanexx01, @W4L0KI, @marotherwise, @ardakrt, @till-tus,
@AetherLapse, @usopp-sama, @VitorAf0nso, @desmonub, @juminai, @MihCWats, @samu-el, @Kukzze, @yrCodem, @uqruu8, @arex6240,
@Jnyananjan, @dlndaii, @n3vzery, @electr0x0 and everyone who wrote down what went wrong!

## 0.4.1

### Fixed

- Maximized windows end where the bar begins. The space for the bar was not kept before, so it covered their edge.
- Pinned programs like Steam and Proton VPN have their icon back, and open with a click.
- Icons of programs in the background stay in the list. Some of them, Proton VPN for one, were gone after a moment.
- Windows of programs that run as administrator come back when you click them on the bar.
- Pins keep the order they have on the Windows taskbar, also when some of the programs are open already.
- Smooth no longer closes right after its start on some versions of Windows when there are a few notifications.
- The bar no longer waits for the Windows taskbar to answer. That could make it hang, most of all on older versions of Windows 11.
- Events that repeat every month show all their dates, and "the second Tuesday" or "the last working day" are understood.

### Better

- Win+B goes to the icons of programs in the background. The arrow keys move between them, and Shift+F10 or the menu key opens their
  menu.

Most of this comes from people who found the cause or sent the fix. Thank you @sakazux, @sh-ayu, @pyrosensei, @pabloescobar-reborn,
@sivasaiboggu and @MortezaFp!

## 0.4.0

### New

- Win+V opens what you copied: texts, links, colours, files, and pictures large enough to see. Type to search, and Enter puts it
  right where you were typing. What you need often can be kept for good.
- A screenshot flies into the pill and waits there for a few seconds. Drag it into a chat or a folder, or point at it for a closer
  look and draw on it. It goes away by itself and stays in the list. If you would rather not see it, there is a switch under
  *Settings → Notifications*.
- Everything in the list can be dragged out into any program.

### Better

- The bar no longer comes out over a game or a video in full screen when the pointer gets to the edge of the screen.

## 0.3.1

### Better

- A program started from Start, from search or from the bar has the keyboard at once. Before, you often had to click into it first,
  most of all with browsers.

## 0.3.0

### New

- The menu of an app in Start and in search opens the location of its file, and uninstalls it after a question. Apps from the Store
  also have a way to their settings there.
- The menu of an app on the bar opens the location of its file too.

### Better

- Menus over a panel are frosted, so that the text under them no longer shines through.

## 0.2.0

The first version to download, and the first that can replace itself with the next one.

### New

- Smooth looks for new versions. The pill says when there is one, a click shows what is new, and one more click brings it. If the
  new version does not start, the old one takes its place again.
- Windows can be moved by dragging their preview out of the bar, also to another screen.
- The agents of T3 Code can speak up in the pill when they need an answer. It is off until you switch it on under Notifications.
- Apps found by searching can be pinned to Start.

### Better

- Alt+Tab lays windows out wider than tall, so two or three of them are next to each other.
- A bar that hides comes back faster, and spreads out from where the pointer is.
- AI limits take less room: small rings on the bar, everything else after a click.
