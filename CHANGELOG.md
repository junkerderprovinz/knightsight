# Changelog

Every release is written by hand. The full notes for each release are in
[`.github/release-notes/`](.github/release-notes/) and on the
[releases page](https://github.com/junkerderprovinz/knightsight/releases).

## v1.2.0 (2026-12-27)

KnightSight is rewritten from scratch, with a new panel on Windows, macOS and Linux. It waits in the tray, runs natively on Windows on ARM and comes with an MCP server that needs no Node.js. Your notes and your MCP setup carry over, so there's nothing to do after the update.

## ✨ Added

- **An MCP server without Node.js.** Windows gets `knightsight-mcp.exe` (`knightsight-mcp-arm64.exe` on ARM), and the Linux zip has `knightsight-mcp` inside. It has the same tools as `knightsight-mcp.mjs`, which keeps working, so you only switch if you want to.
- **Windows on ARM.** `KnightSight-arm64.exe` runs natively on ARM PCs.
- **An installer for Windows.** `KnightSight_1.2.0_x64-setup.exe` adds KnightSight to the Start menu for your user. The portable `KnightSight.exe` is still there, and both keep your notes where they always were.
- **A desk of its own for your assistant (Windows).** Set it up once in the settings, and your assistant works in a hidden second Windows session while your mouse and keyboard stay yours.

## 🎨 Design

- **A new panel.** It looks and works the same on Windows, macOS and Linux.

## ⚡ Improved

- **KnightSight stays in the tray.** Closing the panel tucks it away, and the share and your notes stay until you quit from the tray. Stop in the tray menu ends the share, just like Ctrl+Alt+Shift+X.
- **The pinboard's tool bar on macOS and Linux.** Mark, Pin, Area and Pen sit in the same bar over the share as on Windows.
- **Flatpak users move over by themselves.** `flatpak update` brings the new version under the same app ID.

## v1.1.8 (2026-12-26)

On Windows, text your assistant types lands in the shared Firefox window, even when another Firefox window is in front.

## 🐛 Fixed

- **Typing and scrolling reached the wrong Firefox window (Windows).** All Firefox windows share one input thread. With one Firefox window shared and another in front, typed text and scrolling with the arrow keys could land in the one in front. When the input focus sits outside the shared window, KnightSight brings the shared window forward for a moment and types or scrolls there.

## ⚡ Improved

- **Flatpak updates.** The guide shows how to add the junkerderprovinz Flatpak repository, so new versions come with `flatpak update`.

## v1.1.7 (2026-12-09)

On Windows, Mark reaches the page inside WebView2 and Chromium windows again, even after Chromium has switched its accessibility off.

## 🐛 Fixed

- **Mark and look reach the page in WebView2 and Chromium windows (Windows).** Chromium links a page into its window's list of controls only while its accessibility is on, and it turns that off again after a while. From then on, Mark found the window but nothing on the page. KnightSight also reads the page from the window Chromium draws it into, so you can mark its cards, buttons and links, and your assistant sees them in a look.

## v1.1.6 (2026-12-08)

Notes you pin while clicking through an app each keep the screen they were pinned on. On Windows the pinboard holds still over desktop apps, and Mark reaches the cards and sections of a page inside a WebView2 window.

## ✨ Added

- **Every note keeps its own screen.** Pin one note on a dialog and the next on the settings page behind it, and each note's marks sit on a picture of the screen you pinned it on. Until now they all landed on the one picture taken when you sent the notes. Your assistant gets one picture per screen and is told which notes are on which, and the saved HTML page shows each picture with its notes. On Windows and on Linux with X11, notes in a shared screen region still go on the picture taken when you send them.

## 🐛 Fixed

- **The pinboard flickered over desktop apps (Windows).** Selecting something in a shared app window made the pinboard and the note card flicker, because KnightSight took one of its own hidden windows for another program's and kept restacking the marks. The marks stay put over the share.
- **Cards and sections in WebView2 and Chromium windows can be marked (Windows).** Windows leaves these parts of a page out of its list of controls, so Mark could only reach the buttons, links and text inside them.

## v1.1.5 (2026-12-07)

The pinboard has a pen now: circle a spot or strike something out on the share, and your assistant gets every stroke. Notes no longer ask whether they are a bug, a wish or a question.

## ✨ Added

- **A pen on the pinboard.** Pen (S) draws freehand on the share, on Windows, macOS and Linux. A drawing gets a note like any other mark, and with Shift held you can add one to a note that already has other spots. Undo stroke, or Ctrl+Z (Cmd+Z on a Mac) in the empty note, takes the last stroke back. Drawing never clicks anything in the window underneath.
- **Any stroke width from 1 to 24 px.** While the pen is in hand, a small menu beside it has a slider and a sample line in the width you pick. KnightSight remembers the width.
- **Your assistant gets the whole drawing.** Each drawing arrives with its place, a picture and every stroke with its width and points. The saved HTML page lists the widths under the picture.

## 🎨 Changed

- **Notes have no kind any more.** The Bug, Wish and Question buttons are gone from the note card, and so is the label in the saved page and in what your assistant reads. Notes you pinned with an earlier version still come back.
- **Each sort of mark has its own colour,** as on the web pinboard: a marked element yellow, a pin orange, an area violet and a drawing pink. On Windows the pen wears GlimStone's pencil glyph and Mark its note glyph.

## v1.1.4 (2026-11-29)

Your assistant can upload files now: on Windows a click can come from the real pointer, and keys reach the file picker it opens.

## ✨ Added

- **Uploads through a page's file button (Windows).** A browser opens its file picker only for a click a person made. `click` and `steps` take `foreground`, which brings the shared window forward for a moment, clicks with the real pointer and then hands your window and pointer back.
- **Keys reach an open dialog (Windows).** While the shared window waits on a dialog of its own, such as a file picker, `type` and `key` go to that dialog, and `look` names it. The assistant types a path, presses Enter and the file is on the page.

## v1.1.3 (2026-11-29)

KnightSight holds on to every note now, the ones on the pinboard as well as the ones you sent, until your assistant has them. Linux gets an AppImage, and the taskbar shows the logo wherever KnightSight starts from.

## ✨ Added

- **An AppImage for Linux.** Beside the zip and the Flatpak, each release carries `knightsight-linux-amd64.AppImage` and an ARM64 build, one file that runs without installing anything. The panel also runs on GTK 4.6, so Ubuntu 22.04 works.

## 🐛 Fixed

- **Pinned notes survive a closed KnightSight.** Each note goes to disk the moment you pin or edit it. After a crash, a restart or a sleep that KnightSight did not wake up from, the panel says how many notes from last time are waiting, and they are back on the pinboard as soon as you share the same window or region again.
- **Sent notes wait until your assistant confirms them.** A round stays on disk until the assistant says it has read it, so an answer lost on the way comes again. Rounds you send while the assistant cannot be reached wait in turn and arrive together, where a newer one used to replace the one before.
- **A busy port no longer looks like KnightSight is gone.** If another program holds the port the assistant talks to, KnightSight keeps trying until it is free. The assistant can now tell a KnightSight that runs but does not answer from one that is not running.
- **The taskbar shows the logo when KnightSight runs from a network drive.** Started from a share, the taskbar button showed a blank icon, because Windows could not read the icon from the file there. The window now tells the taskbar its own app id, icon and how to start it again.

## v1.1.2 (2026-11-19)

KnightSight keeps the notes you send until they are picked up, tells you which version you are running, and its icon sits a little smaller.

## 🎨 Design

- **The app icon has room to breathe.** It keeps a little transparent margin, so it no longer looks larger than the icons beside it.

## ⚡ Improved

- **The version is in sight.** On Windows the panel's title bar shows it next to the name, and the properties of KnightSight.exe list it as file and product version.

## 🐛 Fixed

- **Sent notes survive a closed KnightSight.** A round you sent stays on disk until the assistant fetches it, so quitting KnightSight or a crash no longer loses it. It comes back with the next start.

## v1.1.1 (2026-11-18)

The pinboard stays put when you stop marking, and KnightSight comes back to the front once you pick what to share.

## 🎨 Design

- **The stop button breathes while you share.** A soft pulse in the accent colour shows the share is open. With reduced motion it keeps a steady tint.
- **The note card and the note list have no edge line**, only their shadow.

## ⚡ Improved

- **KnightSight comes back after a pick.** Once you click a window or draw a region, the panel returns to the front, so Start sharing is right there.

## 🐛 Fixed

- **Escape no longer closes the pinboard on Windows.** It closes an open note or puts the tool down, the same as clicking the chosen tool again. With no tool in hand your notes stay on the share and the mouse reaches the window under them, so you can click around and scroll between notes. A click on a note's badge still opens it, and a tool on the bar picks up where you left off. The close button on the bar closes the pinboard.

## v1.1.0 (2026-11-18)

A pinboard to mark spots for your assistant, controls in every look and a pointer that shows where it acts.

## ✨ Added

- **The pinboard.** While you share, Ctrl+Shift+A (Cmd+Shift+A on a Mac) or the pinboard button opens it over the share, and the same key closes it again. Write what you noticed, mark it as a bug, a wish or a question, and hold Shift to give one note more spots. The notes stay on their spots when the window moves or changes its size.
- **Three ways to mark, from one bar.** On Windows a bar over the share holds Mark (N), Pin (P) and Area (B). Mark lights up the control under the pointer and marks exactly that one, scroll up or press the up arrow for the part around it. Pin sets a pin anywhere, Area takes a frame you drag. The bar can be moved, and its colour is yours to pick from seven.
- **Send or approve.** Send hands the notes to your assistant. All good tells it you looked at the preview and everything fits, with or without notes. The new `pinboard` tool returns each note with its kind, text and author, the place of every spot, the control a mark names, a picture of each spot and the whole share with labelled markers. With `wait` it waits for you to send.
- **Save as file** keeps the notes as one HTML page with the pictures inside, for when no assistant is there to fetch them.
- **Controls in every look.** A look lists the buttons, fields, links and other controls the system reports inside the share, each with a ref such as e12, and click and scroll take that ref instead of a point. What someone typed into a field and anything in a password field stay out.
- **Wait for a control.** The new `wait` tool waits until a control with a given name shows up in the share and then returns a look, instead of looking again and again.
- **Share a whole screen.** A Screen button shares one monitor. On Wayland the system dialog chooses it. Clicks of the assistant on KnightSight itself are refused.
- **See where your assistant acts.** A yellow pointer of its own glides to each spot before a click, a scroll or typing, with a small ripple on every click, and fades out when the work pauses. Your own pointer never moves for it, and the pictures your assistant gets leave it out. Wayland has no room for it, there the dot in the finder shows the last click.
- **On Linux** the pinboard lies over the share on X11 with a compositor. On Wayland, which lets no program draw over other windows, it opens as a window with a picture of the share instead.

## 🎨 Design

- **A new panel with a finder.** The left side of the panel shows the share as a small live picture. It turns from grey to colour when the share starts and its corners snap in yellow. While your assistant works, a line sweeps over it and a dot marks where it just clicked. The window is roomier, with a larger title, more space between the rows and taller buttons, and the blacks and whites are a little warmer in both themes.

## ⚡ Improved

- **Minimized windows come back.** When your assistant asks for a minimized window, KnightSight restores it behind your other windows without taking the focus and gives it a moment to draw before the picture. This works on Windows, on macOS and on Linux with X11. Wayland offers no way to do it.
- **Refusals say whether anything arrived.** When an action is refused after input went out, the reply says so, and your assistant looks before it tries again instead of clicking twice.
- **The share stays with its window.** KnightSight remembers which program a shared window belongs to and when it started, so a window number the system hands on to another program never takes over the share.
- **Starting KnightSight again brings the open window to the front** instead of doing nothing.
- **The shortcut is only taken while you share.** Other programs use Ctrl+Shift+A too, and they get it back as soon as the share ends.

## 🐛 Fixed

- **On macOS, minimizing the shared window keeps the share.** The window server leaves a minimized window out when asked for it alone, and KnightSight took that for a closed window.

## v1.0.0 (2026-11-13)

The first release of KnightSight: one window or one screen region, shared with a coding assistant and nothing else, on Windows, macOS and Linux.

## ✨ Added

- **Pick a window with a click or a region with a dragged rectangle.** A grey frame marks the pick, a yellow one shows it is shared, and Ctrl+Alt+Shift+X or closing the program ends the share.
- **An MCP server with six tools:** `look`, `click`, `scroll`, `type`, `key` and `steps`, the same for every system.
- **Nothing outside the share.** A point outside it is refused, and so are the Windows and Super keys.
- **Windows on x64 and ARM**, one EXE that sends input straight to the shared window.
- **macOS 13 and newer**, one app for Apple silicon and Intel.
- **Linux on x64 and ARM**, as a zip and as a Flatpak, on X11 and Wayland.
- **Reach it from another machine over SSH** with `KNIGHTSIGHT_SSH`.
- **English and German,** following the language your system is set to.
