# Changelog

Every release is written by hand. The full notes for each release are in
[`.github/release-notes/`](.github/release-notes/) and on the
[releases page](https://github.com/junkerderprovinz/knightsight/releases).

## v1.2.6 (2027-01-01)

KnightSight speaks 42 languages. After the update it starts in the one your system uses, and you can pick another in the settings under Look. There's nothing you have to change.

## ✨ Added

- **42 languages.** The window, the pinboard, the tray menu, the hints on your screen and the notes you save as a file all follow the language you pick, and the Windows installer speaks all 42 too. If a sentence reads odd in yours, please open an issue.
- **Arabic, Hebrew and Persian read from right to left.** The window and the pinboard turn around with them.

## ⚡ Improved

- **Fresh building blocks.** GlimStone 5.5.2.

## v1.2.5 (2027-01-01)

Your assistant can now have a desk of its own on Linux and on the Mac too. It works there while your mouse and keyboard stay yours, and you can look in or take over whenever you like. There's nothing you have to change.

## ✨ Added

- **A desk of its own on Linux.** Open it under Own desk, and your assistant can start programs and web pages there while your screen stays yours. Show puts the desk in a window where you can click and type too, and Hide puts it away again. It works on X11 and Wayland and needs `Xvfb`, and the panel tells you if anything is missing. The Flatpak has no own desk, so use the AppImage or the zip.
- **A desk of its own on the Mac.** It's a second screen that only your assistant uses, and it opens the same way, with Show and Hide. You need macOS 14 or newer and the two permissions KnightSight already asks for when you share. A program may flash up on your screen for a moment as it starts there, and what it copies lands on your clipboard. So far it has only run on test machines, so if something's off on your Mac, please open an issue.
- **`start` on Linux and the Mac.** Both MCP servers can open programs on that desk. If you use `knightsight-mcp.mjs`, download the new file as well.

## 🎨 Design

- **KDE draws the title bar.** On Plasma with Wayland, KnightSight gets the same title bar as your other windows. KDE then also decides where a minimized window goes, so the setting for that is gone there.

## ⚡ Improved

- **Fresh building blocks.** GlimStone 5.5.1.

## 🐛 Fixed

- **The right icon for the Flatpak.** On Wayland, its windows showed up in the taskbar with a plain placeholder.
- **A busy Mac no longer asks for a permission you already gave.** When the Mac was slow to hand over a picture, KnightSight said it wasn't allowed to record the screen. It waits longer now and only says that when the permission is really missing.

## v1.2.4 (2026-12-31)

You can now look at the desk your assistant works on, and use it yourself. That desk stays free of your startup programs, and it tells you what went wrong when it doesn't open. On a Mac, most clicks no longer bring the shared window to the front. There's nothing you have to change.

## ✨ Added

- **See your assistant's own desk (Windows).** Press Show while the desk is open, and it appears in a window where you can click and type too. Hide puts it away again, and your assistant keeps working either way.
- **You choose what the X does.** The X still tucks KnightSight into the tray, and in the settings you can have it quit instead. Minimizing can go to the tray too, if you like your taskbar tidy.

## ⚡ Improved

- **Clicks in the background on a Mac.** Your assistant now presses most buttons, checkboxes, links and tabs without bringing the shared window to the front. When a click opens a menu, your own app comes back to the front once the menu is closed.
- **Dialog buttons in the background on Windows.** Your assistant can press the buttons of a normal Windows dialog without using your mouse.
- **It's clear which password the own desk wants.** Windows asks for the password of your Windows account, and the prompt now says that your PIN won't work there.
- **Fresh building blocks.** GlimStone 5.5.0.

## 🐛 Fixed

- **The own desk opens again after you end it.** Opening it a second time failed until you restarted KnightSight.
- **The own desk ends when you quit KnightSight.** It used to keep running out of sight and take up memory. Save your work on that desk before you quit, because its programs close with it. Closing the panel still leaves everything running, unless you set the X to quit.
- **No startup programs on the own desk.** Programs that start with Windows opened a second time there. Now the desk starts without them.
- **A desk that doesn't open says why.** A wrong password and any other problem each get their own message, with the Open button right below to try again.

## v1.2.3 (2026-12-31)

This release closes a security hole, so please update KnightSight wherever you run it. While you were sharing something or your assistant's own desk was open, a web page in your browser could send commands to KnightSight. The Look page also has all its color settings.

## ✨ Added

- **All the color settings.** On the Look page you can turn the dark theme true black for OLED screens, give the gray surfaces a tone of their own, take over the accent color of your system and mix your own rainbow colors.

## ⚡ Improved

- **Clearer tools for your assistant.** KnightSight tells it to look before it clicks, and every tool explains all its fields. If you use `knightsight-mcp.mjs`, download the new file to get this too.

## 🐛 Fixed

- **Web pages can't send commands to KnightSight.** KnightSight takes your assistant's commands on a port of your own computer, and a web page could reach that port as well. In my tests, Edge, Firefox and Chrome's engine held such a page back by default, but Safari's engine let it through. KnightSight now hangs up on a browser before it reads any command.

## v1.2.2 (2026-12-30)

The Node.js MCP server can open programs on the own desk too, and removing KnightSight quietly on Windows, with winget for example, takes everything away. If you use `knightsight-mcp.mjs`, download the new file as well.

## ✨ Added

- **`start` in the Node.js MCP server (Windows).** Your assistant can open a program or a web page on its own desk with `knightsight-mcp.mjs` too. So far only `knightsight-mcp.exe` could do that.

## 🐛 Fixed

- **Quiet removal works (Windows).** `winget uninstall --silent` reported success while the uninstaller was still waiting for you to pick a language, so KnightSight stayed installed. It now goes without asking.

## v1.2.1 (2026-12-29)

The pinboard has a new look with its bar back at the bottom, the note card stands beside the spot you marked again, and whatever you type right after a new mark goes into the note. Nothing to do after the update.

## 🎨 Design

- **A new look for the pinboard.** The bar sits at the bottom again, every tool shows its name and its key, and the colour you pick fills the whole bar. Drag the bar wherever you like, and a double click on it puts it back. The list of notes opens upwards, so it stays on the screen.
- **Marks you can read at a glance.** Each note shows its number as a small flag, in blue for an element, orange for a pin, violet for an area and pink for a drawing. The text of a pin stands right beside it, and the text of any other note shows up when you point at its flag. A switch in the list hides all marks while you look at the window.
- **The note card sits next to its mark.** It opens beside the first spot of the note, on the right when there is room, otherwise on the left or below, and always on the screen. Outside the card, your clicks still reach the window underneath.
- **Mac key names as printed on the keys.** On a Mac, shortcuts read Ctrl, Option and Cmd, or Ctrl, Alt and Cmd in German, as on a German Mac keyboard.

## 🐛 Fixed

- **You can put a tool down again.** Click the tool you are using once more or press Escape, and your clicks go to the window underneath. Saving a note puts it down too.
- **Typing right after a mark goes into the note.** The first letters used to reach the pinboard's tool keys instead, so a B switched to the area tool and the text was lost.
- **The window's X works every time on Windows.** If you closed KnightSight to the tray and then started it again instead of clicking its tray icon, the window came back but its X did nothing.
- **Each screen gets its own number in the Flatpak on Wayland.** Without X11, every screen used to be called screen 1.

## v1.2.0 (2026-12-27)

KnightSight is rewritten from scratch, with a new panel on Windows, macOS and Linux. It waits in the tray, runs natively on Windows on ARM and comes with an MCP server that needs no Node.js. Your notes and your MCP setup carry over, so there's nothing to do after the update.

## ✨ Added

- **An MCP server without Node.js.** Windows gets `knightsight-mcp.exe` (`knightsight-mcp-arm64.exe` on ARM), and the Linux zip has `knightsight-mcp` inside. It has the same tools as `knightsight-mcp.mjs`, which keeps working, so you only switch if you want to.
- **Windows on ARM.** `KnightSight-arm64.exe` runs natively on ARM PCs.
- **An installer for Windows.** `KnightSight_1.2.0_x64-setup.exe` adds KnightSight to the Start menu for your user. The portable `KnightSight.exe` is still there, and both keep your notes where they always were.
- **A desk of its own for your assistant (Windows).** Set it up once in the settings, and your assistant works in a hidden second Windows session while your mouse and keyboard stay yours.
- **An AppImage for Linux.** Beside the zip and the Flatpak, each release carries `knightsight-linux-amd64.AppImage` and an ARM64 build, one file that runs without installing anything.
- **A pen on the pinboard.** Pen (S) draws freehand on the share. A drawing gets a note like any other mark, and with Shift held you can add one to a note that already has other spots. Undo stroke, or Ctrl+Z (Cmd+Z on a Mac) in the empty note, takes the last stroke back, and drawing never clicks anything in the window underneath.
- **Any stroke width from 1 to 24 px.** While the pen is in hand, a slider beside it sets the width, and KnightSight remembers it. Your assistant gets each drawing with its place, a picture and every stroke with its width and points.
- **Every note keeps its own screen.** Pin one note on a dialog and the next on the settings page behind it, and each note's marks sit on a picture of the screen you pinned it on. Your assistant is told which notes are on which picture. On Windows and on Linux with X11, notes in a shared screen region go on the picture taken when you send them.
- **Uploads through a page's file button (Windows).** A browser opens its file picker only for a click a person made. `click` and `steps` take `foreground`, which brings the shared window forward for a moment, clicks with the real pointer and then hands your window and pointer back.
- **Keys reach an open dialog (Windows).** While the shared window waits on a dialog of its own, such as a file picker, `type` and `key` go to that dialog, and `look` names it.

## 🎨 Design

- **A new panel.** It looks and works the same on Windows, macOS and Linux.
- **Notes have no kind any more.** The Bug, Wish and Question buttons are gone from the note card and from what your assistant reads. Notes pinned with an earlier version still come back.
- **Each sort of mark has its own colour:** a marked element yellow, a pin orange, an area violet and a drawing pink.

## ⚡ Improved

- **KnightSight stays in the tray.** Closing the panel tucks it away, and the share and your notes stay until you quit from the tray. Stop in the tray menu ends the share, just like Ctrl+Alt+Shift+X.
- **The pinboard's tool bar on macOS and Linux.** Mark, Pin, Area and Pen sit in the same bar over the share as on Windows.
- **Flatpak users move over by themselves.** `flatpak update` brings the new version under the same app ID, once the junkerderprovinz Flatpak repository is added as the guide shows.
- **KnightSight comes back after a pick.** Once you click a window or draw a region, the panel returns to the front, so Start sharing is right there.
- **The version is in sight.** The panel's title shows it next to the name, and on Windows the properties of KnightSight.exe list it as file and product version.

## 🐛 Fixed

- **Escape no longer closes the pinboard.** It closes an open note or puts the tool down. With no tool in hand your notes stay on the share and the mouse reaches the window under them. The close button on the bar closes the pinboard.
- **Notes survive a closed KnightSight.** Each note goes to disk the moment you pin or edit it, and after a crash or a restart the panel says how many notes from last time are waiting. A round you send stays on disk until your assistant says it has read it, and rounds sent while it cannot be reached arrive together.
- **A busy port no longer looks like KnightSight is gone.** If another program holds the port the assistant talks to, KnightSight keeps trying until it is free, and the assistant can tell a KnightSight that does not answer from one that is not running.
- **Mark and look reach the page in WebView2 and Chromium windows (Windows).** KnightSight also reads the page from the window Chromium draws it into, so cards, sections, buttons and links can be marked even after Chromium has switched its accessibility off.
- **Typing and scrolling reach the shared Firefox window (Windows).** All Firefox windows share one input thread, so text could land in another Firefox window in front. When the input focus sits outside the shared window, KnightSight brings the shared window forward for a moment and types or scrolls there.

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
