<p align="center"><img src="docs/images/banner.webp" width="100%" alt="The bar over three wallpapers: its glass takes their colours while the pill shows music, a message and the volume"></p>
<h1 align="center">Winbar</h1>
<p align="center">A shell and tiling window manager for Windows 11: a floating bar of glass islands, one pill that grows into whatever you need, and modular extensions.</p>
<p align="center"><a href="https://github.com/pruinkai/winbar/releases/latest">Download</a> · <a href="https://discord.gg/ypYdthMUR6">Discord</a> · <a href="CHANGELOG.md">What is new</a></p>

![Dark theme: quick settings, home panel and Start above the bar](docs/images/dark.jpg)

Winbar takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings, and adds Dwindle window tiling,
workspaces, a scratchpad and modular extensions. It is one native program written in Rust, drawn by the compositor that Windows
itself uses. No browser engine, no background service, no account.

> **State: 0.7.4, early.** It runs, and it is careful with your taskbar, but it is young, so expect
> rough edges. `winbar --try` starts it next to the normal taskbar and changes nothing.

<p align="center"><a href="https://discord.gg/ypYdthMUR6"><img src="docs/images/discord.webp" width="100%" alt="Join us on Discord: get help, show your desktop, talk to the people who build it"></a></p>

## Window tiling

Winbar includes a Hyprland-style **Dwindle (BSP) tiling window manager** built right into the shell. Leave it on for automatic,
keyboard-driven layouts, or press <kbd>Win</kbd>+<kbd>T</kbd> to toggle tiling off and return to standard Windows window
management at any time.

- **Automatic Dwindle layouts:** New windows split the focused area automatically with spring animations, configurable inner and
  outer gaps, and per-app floating rules.
- **Workspaces & multi-monitor:** Press <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> to jump between workspaces (new ones are created
  as needed) and <kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>1</kbd>…<kbd>9</kbd> or <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>1</kbd>…<kbd>9</kbd>
  to move the focused window there. Directional focus (<kbd>Win</kbd>+arrows) and swaps (<kbd>Win</kbd>+<kbd>Shift</kbd>+arrows)
  cross monitor boundaries, and <kbd>Win</kbd>+<kbd>Ctrl</kbd>+arrows resize splits.
- **Mouse & focus helpers:** <kbd>Win</kbd>+left-drag swaps two tiles, and <kbd>Win</kbd>+right-drag resizes splits from anywhere
  inside a tiled window. Optional focus-follows-mouse, cursor warping, and hiding the cursor while typing are available under
  *Settings*.
- **Scratchpad & pinning:** <kbd>Win</kbd>+<kbd>S</kbd> drops down a floating scratchpad overlay (with optional backdrop dim and
  blur), and <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>S</kbd> moves the focused window into or out of it. <kbd>Win</kbd>+<kbd>P</kbd>
  pins a floating window on top across all workspaces.
- **Window styling:** Customize active and inactive window borders (accent colour, custom `#rrggbb` hex, subtle, or hidden),
  window corner rounding, active and inactive opacity, and backdrop blur.
- **Tiling controls:** <kbd>Win</kbd>+<kbd>Q</kbd> closes the focused window, <kbd>Win</kbd>+<kbd>F</kbd> floats or re-tiles it,
  <kbd>Win</kbd>+<kbd>M</kbd> toggles monocle mode to fill the work area, <kbd>Win</kbd>+<kbd>J</kbd> flips the split direction,
  and <kbd>Win</kbd>+<kbd>R</kbd> retiles the desktop.
- **Layout presets & searchable shortcuts:** Automatic US (ANSI) and German (QWERTZ) keyboard layout detection and presets,
  every binding rebindable, plus custom app launch shortcuts and built-in quick launches for your terminal
  (<kbd>Win</kbd>+<kbd>Enter</kbd>), browser (<kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>B</kbd>), file manager
  (<kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd>), colour picker (<kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd>), screenshot
  (<kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd>), and MP4 screen recording (<kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd>).
  Press <kbd>Win</kbd>+<kbd>/</kbd> (<kbd>Win</kbd>+<kbd>-</kbd> on German layouts) to open the searchable shortcut reference.

## Extensions

Extend Winbar with custom bar chips, interactive native glass panels, pill toast notifications, and Start search commands
without modifying the repository or binary.

- **Folder-based & update-safe:** Extensions live in `%LOCALAPPDATA%\Winbar\extensions\<id>\` with a `manifest.toml`, any
  runnable script or executable, and an auto-created `data\` folder (`WINBAR_EXT_DATA`). They sit outside the installer and
  survive Winbar auto-updates.
- **Bring your own language:** Winbar runs `.ps1` (PowerShell), `.py` (Python), `.js`/`.mjs` (Node.js), `.cmd`/`.bat`, or `.exe`
  files out-of-process with a configurable timeout and no console window.
- **Declarative JSON-UI:** Print JSON to `stdout` to render bar chips (label, detail, colour, progress bar, tooltip), native
  Direct2D glass panels (`heading`, `text`, `stat`, `progress`, `row`, `buttons`, `input`, `divider`, and `empty` blocks), toast
  notifications, and Start search actions/keywords.
- **Hot-reload:** Saving changes to `manifest.toml` or a script reloads the extension automatically without restarting Winbar.
- **Starter example & agent skill:** Check [`docs/examples/hello-extension`](docs/examples/hello-extension) for a working
  template. Winbar also bundles and syncs [`skills/winbar-extension/SKILL.md`](skills/winbar-extension/SKILL.md) for coding
  agents so you can describe what you want and have an agent build, test, and install an extension for you.

## What it does

**The bar** has one island per thing: apps, date and weather, memory, processor, graphics card, disks, network, AI plan
limits, GitHub activity, screen time, wallpaper. Drag islands and apps to reorder them, within the middle of the bar or to one of its
ends, or put them all on one strip of glass from side to side. Icons grow under the pointer, windows show live previews
that can be dragged to where the window should go, a program that wants you turns amber. It appears on every screen, at
the bottom, at the top or upright at one of the sides. It can hide by itself, always or only while a window reaches it:
touch the edge of the screen and it comes out from under the pointer, spreading to both sides. If you like, it also comes out
when a program wants you.

Hover over a player on the bar to play, pause or skip tracks from its window preview. Winbar shows the controls the
player offers to Windows when it can match the app to a single media session. Turn off *Settings → Home panel → Music*
to hide these controls.

**It answers to the touch.** Icons give way when pressed and hop when they open something, until its window is there. Buttons
light up from the point of the click, islands rise to meet the pointer. There is a calm style without the bounces, and
three speeds.

**The pill** in the middle shows what matters now: the music with a live sound wave, a running timer, the next event, a
notification, a volume change, a microphone or camera in use, a login code to copy. Click it and it becomes the home panel:

- player with seeking, a volume of its own and, if you switch them on, the words of the song; timer, stopwatch and focus mode;
- stash: the last things you copied, and files you dropped on the pill, ready to be dragged out again into any program;
- to-do list, notifications, calendar. “Dentist at 3 pm tomorrow” is enough to add an event. The pill can remind you a few
  minutes before one, and when it is a video call, a click joins it. The days of a second calendar can stand below those of the
  month: the Persian, Islamic or Hebrew one, or the lunar one of China, Vietnam or Korea. The first three can also count the months.

**What you copied** opens with <kbd>Win</kbd>+<kbd>V</kbd>: texts, links, colours, files, and pictures you can actually see.
Type to search, arrows to choose, and <kbd>Enter</kbd> puts it right where you were typing. What you use often can be kept for good.
The text in a picture can be copied, and a link becomes a QR code for your phone. How many things stay, and for how long, is up to you.

**A screenshot** flies into the pill and waits there for a few seconds. Drag it straight into a chat or a folder, or point at it for a
closer look and draw on it. If you do nothing, it goes away by itself, and is in the list if you need it later.
A finished download can wait there in the same way, if you switch that on under *Settings → Notifications*.
**Screen recording** (<kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd>) starts or stops recording the focused monitor to MP4.

![The clipboard list and a screenshot in the pill](docs/images/clipboard.jpg)

**Start and search** open with the Windows key: apps, Steam games, programs on your desktop, settings, the tools of Windows such as
the Device Manager, files, sums (`today + 90` too), a few words with a meaning of their own (`timer 10`, `yt lo-fi`, `gh rust`), and the web. A right click on an app pins it, runs it as administrator, shows where
its file is, or uninstalls it. One slip of the fingers does no harm, nor does Russian typed on the English layout or the other way round.
What you chose for the same letters before comes first. Pinned apps can be dragged into order, and onto one another to make a folder.
Below them are all apps, as tiles or as a list with letters. Start opens out of the pill, at its button or in the middle of the screen, and the web is
searched with the engine you like, or with an address of your own.

**Web apps.** Create chromeless web app shortcuts directly in Winbar; they appear alongside your regular apps in Start and can be
pinned to the bar.

**Alt+Tab** shows live windows. Type to filter, press a number to jump, Delete or Ctrl+W to close.

**On a touch screen** a tap is a click, a finger that rests opens the menu, and lists scroll with it and go on when they are pushed.
Tapping a text field calls the keyboard of Windows, and the bar and its panels move above it.

**AI plan limits** of all your accounts are one small mark on the bar, a ring for each that empties as the plan is used,
quiet until little is left. A click shows how much of every limit is left, when it starts over, and whether it will last at
this pace. Those who want more on the bar can have a ring with the symbol of the service for each account, numbers, names, and the session together
with the week. With many accounts the panel can put those of one service together. The numbers come from what other programs keep on your computer: [T3 Code](https://github.com/pingdotgg/t3code)
(every account you use in it, also when it works in WSL), the Claude app, Claude Code, Codex, Orca, or [any file or address of your own](#limits-from-anywhere).

**Agents.** If you let several of them work in T3 Code, the pill can tell you when one is done, has a question or needs your
permission, and a click opens that thread. Sessions of GitHub Copilot, in its app or in a terminal, and those of OpenCode or OpenChamber can do the same. Off until you switch it on
under *Notifications*.

**Quick settings** hold Wi-Fi, Bluetooth with the batteries of your devices, sound output, a volume for every app, brightness
(external monitors too), power mode, colour picker, night light, and the icons other programs keep in the notification area.
The tiles can be chosen and put in order under *Settings → Quick settings*, where more of them wait: dark mode, airplane mode,
hotspot, VPN, battery saver, muting the microphones, and what a second screen shows, as with <kbd>Win</kbd>+<kbd>P</kbd>.
While a USB stick, a card or an external disk is plugged in, it has a line there to open or eject it.

**The language of the keyboard** stands next to them as soon as you have more than one: a click opens the list, the wheel
goes to the next. The clock can have seconds and other dates, the batteries of your Bluetooth devices can be small rings, and what
you do not need can be hidden, all under *Settings → Islands*.

![Light theme: weather, home panel and Start](docs/images/light.jpg)

Colours follow the wallpaper. There is a dark and a light theme, keyboard control everywhere, names and values for screen readers,
and no movement when Windows is told to show no animations, or when you switch them off in Winbar alone.
While Windows saves energy, Winbar does too: calmer, with glass made from the wallpaper and nothing that keeps moving.
If you use a contrast theme in Windows, Winbar takes on its colours, with plain backgrounds instead of glass and outlines around cards,
buttons and fields.

**Languages:** English, Bahasa Indonesia, Català, Čeština, Dansk, Deutsch, Eesti, Español, Français, Hrvatski, Italiano, Latviešu, Lietuvių,
Magyar, Nederlands, Norsk bokmål, Polski, Português, Română, Slovenčina, Slovenščina, Srpski, Suomi, Svenska, Tiếng Việt, Türkçe, Ελληνικά,
Български, Қазақша, Русский, Українська, العربية, فارسی, हिन्दी, বাংলা, ไทย, 日本語, 简体中文, 繁體中文 and 한국어. Arabic and Persian turn the layout around,
from right to left. Winbar follows the display language of Windows, or the one you choose under *Settings → General*. A better word or another
language is [a small change](CONTRIBUTING.md#languages).

| Keys | |
|---|---|
| <kbd>Win</kbd> or <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Start and search; <kbd>→</kbd> at the end of what you typed reaches the buttons of the chosen result |
| <kbd>Win</kbd>+<kbd>/</kbd> (<kbd>Win</kbd>+<kbd>-</kbd> on German) | searchable keyboard shortcuts reference |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | switch workspace (when tiling is on), or focus that app on the bar (when tiling is off); with <kbd>Shift</kbd> or <kbd>Ctrl</kbd> move the focused window to that workspace, or open a new window of the app |
| <kbd>Win</kbd>+arrows / <kbd>Shift</kbd>+arrows / <kbd>Ctrl</kbd>+arrows | focus tiled window / swap tiled window / resize split (crosses monitors) |
| <kbd>Win</kbd>+<kbd>Q</kbd> / <kbd>F</kbd> / <kbd>M</kbd> / <kbd>J</kbd> / <kbd>R</kbd> / <kbd>T</kbd> | close / float / monocle / flip split / retile desktop / toggle tiling |
| <kbd>Win</kbd>+<kbd>S</kbd> / <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>S</kbd> / <kbd>Win</kbd>+<kbd>P</kbd> | toggle scratchpad / send window to scratchpad / pin window across workspaces |
| <kbd>Win</kbd>+left-drag / <kbd>Win</kbd>+right-drag | swap tiled windows / resize split from anywhere on a tile |
| <kbd>Win</kbd>+<kbd>Enter</kbd>, <kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>B</kbd> / <kbd>F</kbd> | open terminal, browser, or file manager |
| <kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd> / <kbd>S</kbd> / <kbd>R</kbd> | colour picker / screenshot / record focused monitor to MP4 |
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
select the count to see the rest in quick settings. If a click on an app that only runs in the notification area starts a second one, choose
*Open by its tray icon* in its menu on the bar. Switch on *An arrow for the other tray icons* there to open all that are not pinned
in a small panel at the bar instead.

If a message shows twice, as a banner of Windows and in the pill, choose one of them under *Settings → Notifications*. To keep the pill,
switch on *Hide the banners of Windows*. To keep the banners, set *Show new ones* to *Off*. If you turn off the banners of an app in Windows itself,
leave its notifications in the notification center on: Winbar reads them there.

A right click on a message, in the pill or in the home panel, keeps its app quiet from then on. If it only said that a window or an icon flashes, that
alone can be ignored. *Settings → Notifications* lists both.

## Your taskbar always comes back

Replacing a part of the system is only acceptable if it can never leave you without one.

- What the taskbar was like is written down **before** it is hidden.
- A second, tiny process waits for the first. When Winbar quits, crashes or is killed, even together with its process tree, that one
  puts the taskbar back. After a crash it also starts Winbar again, unless it had been running for less than a minute.
- No system file is touched, nothing is injected into other programs, no administrator rights are needed.
- If all else fails: `winbar --restore`.

## Getting it

Download `winbar.exe` from the [latest release](https://github.com/pruinkai/winbar/releases/latest), or `winbar-arm64.exe` for a PC with
an ARM processor. It is one file:

```
winbar.exe --try        beside the Windows taskbar, no keys taken
winbar.exe              the real thing
winbar.exe --install    copies it to your programs, with a shortcut
```

The last one is also a button under *Settings → General* while Winbar is not installed.

The file is not signed, so Windows may warn about it the first time. To build it yourself, get [Rust](https://rustup.rs) and the
Visual Studio C++ build tools, and run `cargo build --release`; the program is then in `target\release`.

**If Microsoft Defender calls it a trojan**, first check that your file is the published one. In PowerShell, this should print the sum
that the [release page](https://github.com/pruinkai/winbar/releases) shows next to the file:

```
(Get-FileHash .\winbar.exe -Algorithm SHA256).Hash
```

If it differs, do not run the file. If it is the same, you have the published file, and Microsoft can look at it again: send it as
a [suspected false alarm](https://www.microsoft.com/wdsi/filesubmission), with the name Defender gave. Names that end in `!ml` come from
machine learning and not from a known virus, but only Microsoft can take the detection back. Please leave Defender switched on.

From 0.6.0 on, each release also carries a proof that GitHub built it from this source:
`gh attestation verify winbar.exe -R pruinkai/winbar`.

`--quit` ends it, and `--uninstall` (or *Installed apps* in Windows) removes it, with everything it added elsewhere. Settings, to-dos and the rest live in
`%LOCALAPPDATA%\Winbar`; `config.toml` can be edited by hand, and a change counts as soon as the file is saved. They are only deleted if you say so.
*Settings → Privacy* writes the settings into a file for another PC, and reads them from one.

Needs Windows 11, on x64 or ARM64. It is made on build 26300 and used on others.

**Updates** come from inside. When there is a new version, the pill says so; a click shows what is new, and *Update now* brings
it. Winbar is back within a second or two, with the timer still running. If the new version does not start, the old one takes its place
again. Nothing is installed without that click, and *Settings → About* has a switch to stop looking.

## What it costs

Release build, Ryzen 7 9800X3D, Radeon RX 7900 XTX, Windows 11 build 26300, December 2026:

| | |
|---|---|
| Program file | 4 MB, nothing beside it |
| From starting it to seeing the bar | 120–150 ms |
| Private memory, one 1080p screen | 20 MB; 44 MB after Start has shown its apps |
| Private memory, three screens | 26 MB |
| Processor while nothing is touched | 0.2–0.4 % of one core (of sixteen), with the memory, processor and disk islands on |
| The guard process | under 1 MB |

The interface sleeps between events, and the compositor moves things at the refresh rate of each screen without it. Processor
time at rest comes from reading the load for the islands every two seconds, and from the sound wave while music plays.

## Privacy

There is no telemetry and no account. One thing is on from the start, and can be switched off under *Settings → About*: a few times a
day Winbar asks GitHub whether there is a new version. GitHub sees what it sees of every visitor, an address and the name of the program. Everything
else talks to the network only once you switch it on:

| | |
|---|---|
| New versions | nothing about you or your computer, to [GitHub](https://github.com/pruinkai/winbar/releases) |
| Weather, and the air if you ask for it | what you type to find your town, then its coordinates (or those of where you are, to about a kilometre, if you choose that), to [Open-Meteo](https://open-meteo.com) |
| GitHub activity | your public contributions page, once you enter a user name |
| Calendars | the `.ics` addresses you add |
| Lyrics | title and artist of each song you play, once, to [LRCLIB](https://lrclib.net) |
| AI plan limits | the `https://` addresses you add, if any; Claude Code and Codex ask their own makers when you let Winbar start them |

Login codes are found by looking at notifications on your computer, stay there, and are never written to the disk unless you
pin one. The clipboard list, pictures included, is a folder on your computer and nothing else, encrypted for your Windows account; a picture
you drag out or open is an ordinary file from then on. The list can be switched off, and
leaves out what password managers mark as private, and text that looks like an access key. AI plan limits come from files T3 Code, the Claude app, Codex and, if you
switch it on, Orca keep on your computer and from the status line of Claude Code, which you can connect and disconnect in the settings. If you allow it there, Winbar
also starts Claude Code and Codex now and then, hidden, to ask them how much is left. They use their own sign-in; Winbar never signs in anywhere,
and never reads the keys of another program. The pictures of people in notifications come from the list of notifications Windows keeps, which
is only read while the home panel, the pill or login codes need it.

A program in the place of the taskbar sees more than most. None of this leaves your computer:

- **Keys.** To answer <kbd>Win</kbd>, <kbd>Alt</kbd>+<kbd>Tab</kbd>, <kbd>Win</kbd>+<kbd>V</kbd> and the volume keys before Windows does, every key passes through
  [a hook](crates/platform/src/keys.rs), which some virus scanners warn about. It knows which keys are down, picks out its shortcuts and lets the rest through;
  only while the window switcher is open it takes what you type there. It is gone once the Windows key, Alt+Tab, the volume keys, Win+V and *Small changes*
  are switched off. The colour picker has one of its own while you choose.
- **Sound.** While the wave of the music is on the screen, Winbar measures what the speakers play. Nothing is kept but the height of five bars. It never
  records a microphone or a camera, and only asks Windows which programs do.
- **Screen.** Windows draws the previews of windows itself, without giving Winbar the pictures. Only the colour picker looks at the screen, at the one point
  under the pointer.
- **Files of others.** The list of notifications of Windows, the recent files, the names of new downloads if you want to be told, the lists of games of Steam, and
  what T3 Code, the Claude app, Codex, Copilot, OpenCode and Orca keep about limits and sessions. Changed are only the status line of Claude Code when you connect it, with a copy of the old
  file beside it, and the shortcut to a recent file that you take off the list.

## Several accounts of Claude Code

If you keep them apart with `CLAUDE_CONFIG_DIR`, each account shows up on its own, named after its folder: `.claude-work` is *Claude work*.
Winbar connects one folder by itself. For the others, copy the `statusLine` part of that `settings.json` into theirs. Claude Code inside
WSL can use the same command, with the path of Linux and `WSLENV=CLAUDE_CONFIG_DIR` in front of it.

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
may be left out. For several accounts, give a list of these, or `{"accounts": [...]}`. The file is read again as soon as it changes, an address every five minutes.

Where you pay by use there is no share, only what is left. Give that instead, or next to the windows:

```json
[
  { "name": "API", "balance": 12.40, "currency": "USD" },
  { "name": "Work", "maker": "Claude", "windows": [{ "label": "Spending", "used": 250, "of": 1000, "currency": "USD" }] }
]
```

`currency` is a code of three letters, or a word such as `credits`. `maker` names the service an account belongs to, so that accounts of one
service stand together. What [DeepSeek](https://api-docs.deepseek.com/api/get-user-balance/) and
[OpenRouter](https://openrouter.ai/docs/api/api-reference/credits/get-remaining-credits) answer to a question for the balance is understood as
it is: a script that asks them every now and then and saves the answer is enough. The key stays with that script; Winbar has no place for one,
and it does not belong into an address either. What `agy usage --json` of Antigravity prints is understood in the same way. Winbar does not start
that one, because Google does not want other programs to.

## Known limits

- Virtual desktops and Win+Tab stay with Windows. The island for them presses its shortcuts, which does nothing while a program that runs as
  administrator is in front.
- Night light has no public interface. Its tile switches it as long as Windows writes it down the way it does today, and
  otherwise opens the page Windows has for it. Casting has none either, so that tile always opens the page.
- While a program that runs as administrator is in front, Windows keeps its keys from normal programs, and some games do the same. The Start
  menu of Windows may be seen there for a moment before the one of Winbar takes its place, and Alt+Tab is the one of Windows.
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

## Licence

The program is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes` and `compose` can be used in anything, under
MIT or Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

Winbar is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
