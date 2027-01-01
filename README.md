<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/knightsight-banner-dark.png">
    <img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/knightsight-banner.png" alt="KnightSight" width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/junkerderprovinz/knightsight/actions/workflows/rust.yml"><img src="https://img.shields.io/github/actions/workflow/status/junkerderprovinz/knightsight/rust.yml?branch=main&label=Build&style=for-the-badge&logo=githubactions&logoColor=white" alt="Build" height="36"></a>&nbsp;
  <a href="https://github.com/junkerderprovinz/knightsight/releases/latest"><img src="https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux-0078d4?style=for-the-badge" alt="Windows, macOS and Linux" height="36"></a>&nbsp;
  <a href="https://modelcontextprotocol.io"><img src="https://img.shields.io/badge/MCP-Server-6e56cf?style=for-the-badge" alt="MCP server" height="36"></a>&nbsp;
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/Language-Rust-000000?style=for-the-badge&logo=rust&logoColor=white" alt="Rust" height="36"></a>&nbsp;
  <a href="https://svelte.dev"><img src="https://img.shields.io/badge/Framework-Svelte-FF3E00?style=for-the-badge&logo=svelte&logoColor=white" alt="Svelte" height="36"></a>&nbsp;
  <a href="https://tauri.app"><img src="https://img.shields.io/badge/Desktop-Tauri-24C8DB?style=for-the-badge&logo=tauri&logoColor=white" alt="Tauri" height="36"></a>&nbsp;
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-AGPL--3.0-blue?style=for-the-badge&logo=gnu&logoColor=white" alt="License: AGPL-3.0" height="36"></a>
</p>

<br>

<p align="center">
<b>Hand your agent the clicking and get on with your day.</b><br>
<br>
KnightSight is a small program for Windows, macOS and Linux that lets an assistant that speaks MCP work in desktop apps by itself. You say what you want done, and it looks, clicks and types its way through. It gets a hidden desk of its own to work on, so your mouse and keyboard stay free. You can also point it at a window you already have open, or at a part of the screen, and it sees nothing outside that frame.
</p>

<br>

<p><a id="table-of-contents" href="#table-of-contents"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/table-of-contents-dark.svg"><img src=".github/assets/sections/table-of-contents.svg" alt="Table of Contents" width="100%"></picture></a></p>

1. [Download](#1-download)
2. [Support](#2-support)
3. [What it looks like](#3-what-it-looks-like)
4. [What it does](#4-what-it-does)
5. [Getting started](#5-getting-started)
6. [Building from source](#6-building-from-source)
7. [How AI is used here](#7-how-ai-is-used-here)

<br>

<p><a id="1-download" href="#1-download"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/1-download-dark.svg"><img src=".github/assets/sections/1-download.svg" alt="1. Download" width="100%"></picture></a></p>

<!-- download-buttons: written by scripts/gen_download_buttons.py -->
<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/group-desktop-dark.svg"><img src=".github/assets/sections/group-desktop.svg" alt="Desktop" width="100%"></picture>
</p>
<p align="center">
  <a href="https://github.com/junkerderprovinz/knightsight/releases/latest/download/KnightSight.exe"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/download-buttons/buttons.svg?v=b5648f6d0bc7#svgView(viewBox(-23.082,-20.153,864.982,285.606))" alt="Download for Windows" width="164.387" height="54.278"></a><a href="https://github.com/junkerderprovinz/knightsight/releases/latest/download/KnightSight-arm64.exe"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/download-buttons/buttons.svg?v=b5648f6d0bc7#svgView(viewBox(914,-20.153,480.865,285.606))" alt="Download for Windows on ARM" width="91.387" height="54.278"></a>
  <a href="https://github.com/junkerderprovinz/knightsight/releases/latest/download/knightsight-macos-universal.zip"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/download-buttons/buttons.svg?v=b5648f6d0bc7#svgView(viewBox(1420.918,-20.153,888.064,285.606))" alt="Download for macOS on Apple silicon or Intel" width="168.773" height="54.278"></a>
  <a href="https://github.com/junkerderprovinz/knightsight/releases/latest/download/knightsight-linux-amd64.zip"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/download-buttons/buttons.svg?v=b5648f6d0bc7#svgView(viewBox(2334.918,-20.153,864.982,285.606))" alt="Download for Linux" width="164.387" height="54.278"></a><a href="https://github.com/junkerderprovinz/knightsight/releases/latest/download/knightsight-linux-arm64.zip"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/download-buttons/buttons.svg?v=b5648f6d0bc7#svgView(viewBox(3272,-20.153,480.865,285.606))" alt="Download for Linux on ARM" width="91.387" height="54.278"></a>
  <br>
  <a href="https://github.com/junkerderprovinz/knightsight/releases/latest/download/knightsight-linux-amd64.AppImage"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/download-buttons/buttons.svg?v=b5648f6d0bc7#svgView(viewBox(3778.918,-20.153,864.982,285.606))" alt="Download the AppImage" width="164.387" height="54.278"></a><a href="https://github.com/junkerderprovinz/knightsight/releases/latest/download/knightsight-linux-arm64.AppImage"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/download-buttons/buttons.svg?v=b5648f6d0bc7#svgView(viewBox(4716,-20.153,480.865,285.606))" alt="Download the AppImage for ARM" width="91.387" height="54.278"></a>
  <a href="https://github.com/junkerderprovinz/knightsight/releases/latest/download/knightsight-linux-amd64.flatpak"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/download-buttons/buttons.svg?v=b5648f6d0bc7#svgView(viewBox(5222.918,-20.153,864.982,285.606))" alt="Download the Flatpak" width="164.387" height="54.278"></a><a href="https://github.com/junkerderprovinz/knightsight/releases/latest/download/knightsight-linux-arm64.flatpak"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/download-buttons/buttons.svg?v=b5648f6d0bc7#svgView(viewBox(6160,-20.153,480.865,285.606))" alt="Download the Flatpak for ARM" width="91.387" height="54.278"></a>
</p>
<!-- /download-buttons -->

<br>

<p><a id="2-support" href="#2-support"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/2-support-dark.svg"><img src=".github/assets/sections/2-support.svg" alt="2. Support" width="100%"></picture></a></p>

<p align="center">
A one-knight job: I build it, keep it running, work through the issues and add what people ask for, until nothing is missing. It is free, with no accounts, no telemetry, no ads and no paid tier. No asterisk anywhere. Forged on evenings and weekends, with heart and stubbornness.
</p>

<p align="center">
If it has earned a place on your computer, toss a coin to your knight: it helps cover the costs and keeps the project alive. It also makes this knight's heart beat a little faster. Three ways below, whichever suits you.
</p>

<!-- give-buttons: written by scripts/gen_download_buttons.py -->
<p align="center">
  <a href="https://buymeacoffee.com/junkerderprovinz"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/download-buttons/buttons.svg?v=b5648f6d0bc7#svgView(viewBox(6666.918,-20.153,888.064,285.606))" alt="Buy me a coffee" width="168.773" height="54.278"></a>
  <a href="https://www.paypal.com/donate/?hosted_button_id=76FVV52TKXTUS"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/download-buttons/buttons.svg?v=b5648f6d0bc7#svgView(viewBox(7580.918,-20.153,888.064,285.606))" alt="PayPal" width="168.773" height="54.278"></a>
  <a href="https://junkerderprovinz.github.io/junkerderprovinz/"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/download-buttons/buttons.svg?v=b5648f6d0bc7#svgView(viewBox(8494.918,-20.153,888.064,285.606))" alt="Donate with crypto" width="168.773" height="54.278"></a>
</p>
<!-- /give-buttons -->

<br>

<p><a id="3-what-it-looks-like" href="#3-what-it-looks-like"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/3-what-it-looks-like-dark.svg"><img src=".github/assets/sections/3-what-it-looks-like.svg" alt="3. What it looks like" width="100%"></picture></a></p>

The app and the quests in these pictures are made up.

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/screenshots/pick.png"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/screenshots/pick-light.png" alt="A made-up quest log in a grey frame next to the KnightSight panel, which names the chosen window and says it is not shared yet" width="100%"></picture><br>
  A grey frame marks the window you picked, and nothing is shared until you click Start sharing.
</p>

<br><br>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/screenshots/share.png"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/screenshots/share-light.png" alt="The same app in a yellow frame with a label reading Taking a screenshot, and the panel showing Working: Looking next to a Stop sharing button" width="100%"></picture><br>
  While your assistant works, the frame lights up and a label at its corner says what it's doing.
</p>

<br><br>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/screenshots/region.png"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/screenshots/region-light.png" alt="A frame around part of the quest log while text appears in its input field, and the panel showing Region 480 x 302" width="100%"></picture><br>
  Drag a box to share just part of the screen, like the field the assistant is typing into here.
</p>

<br><br>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/screenshots/pinboard.png"><img src="https://raw.githubusercontent.com/junkerderprovinz/knightsight/main/.github/assets/screenshots/pinboard-light.png" alt="The quest log under the pinboard, with a boxed card and a new pin whose note is being written" width="100%"></picture><br>
  Ctrl+Shift+A opens the pinboard, where you can box an element or set a pin and leave your assistant a note.
</p>

<br>

<p><a id="4-what-it-does" href="#4-what-it-does"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/4-what-it-does-dark.svg"><img src=".github/assets/sections/4-what-it-does.svg" alt="4. What it does" width="100%"></picture></a></p>

- **You pick what it sees.** Click a window, drag a rectangle over part of the screen or share a whole screen. A grey frame marks your pick, and it turns yellow once you start sharing.
- **Nine tools for the assistant.** `look` takes a picture and lists the controls inside the share, `click`, `scroll`, `type` and `key` act inside it, by point or by a control from the last look, `steps` runs several of them in one go with a picture at the end if asked, `wait` waits for a control to show up, `pinboard` reads what you pinned to the share, and `start` opens a program or a web page on the own desk. On Windows and macOS a click can come from the real pointer as well, which a page's file button needs. On Windows, keys then go to the file picker it opens.
- **A desk of its own.** Your assistant can also work on a hidden desk, while you carry on with your own mouse and keyboard. On Windows that is a second Windows session. Set it up once under Own desk, where Windows asks for admin rights, then open it whenever you want. On Linux and macOS it is a second screen, and you can open it right away. Press Show to see it in a window and use it yourself, for example to sign in somewhere. Hide puts the window away and your assistant carries on. The desk is in use only while nothing on your screen is shared. End closes it with everything that runs there, and so does quitting KnightSight, so save your work on it first.
- **Notes right where you mean them.** While you share, Ctrl+Shift+A or the Pinboard button opens the pinboard over the share, and your clicks go to the pinboard until you close it the same way. A tool bar along the bottom holds four ways to point at something. Mark (N) picks out one element of the window: point at it, and once it lights up, click. If you mean the part around it, scroll up or press the up arrow first. Pin (P) sets a pin anywhere, Area (B) lets you drag a box around any spot, and Pen (S) draws freehand on the share, say a circle around something, in a stroke width from 1 to 24 px that you set on a slider above the bar. Undo stroke or Ctrl+Z in the empty note takes the last stroke back. Click the tool you are using once more, or press Escape, to put it down and work in the window itself. In a window that shows no elements, such as a game or a remote desktop, Mark lets you drag a box instead. Then write what you noticed. Hold Shift to give the same note more spots. The notes move with the window. Notes lists them all, takes you to each one, and has a switch that hides the marks for a while. Send hands them all to your assistant, each spot with its place and a picture, a marked element also with its name and where it sits in the window, and a drawing with every stroke and its width. In a shared window each note keeps a picture of the window as it looked when you pinned it, so notes from different screens of an app each come with the screen they belong to. All good tells your assistant you looked it over and everything fits. If notes are still on the pinboard, it asks once whether they should go along. Save as file keeps them as one HTML page instead. Ctrl+Shift+A belongs to KnightSight only while you share, so the rest of the time it stays with your other programs.
- **Your pointer stays where you left it.** Clicks and keys go straight to the shared window, even when it sits behind other windows. Store apps only listen to real input, so they come to the front for a moment once mouse and keyboard have rested for about a second.
- **Nothing outside the frame.** A click outside the share is refused, and so are the Windows and Super keys. A picture of a shared window shows that window alone, whatever lies on top of it.
- **You can see when it works.** The frame pulses while the assistant is busy, and a small label at its top right corner says what it is doing, such as "Typing" or "Taking a screenshot". The panel shows the share as a small live picture, where a line sweeps over it during the work and a dot marks the last click, and a yellow pointer of the assistant glides to every spot it acts on.
- **One shortcut to stop.** Ctrl+Alt+Shift+X ends the share at once, and so does Stop in the tray menu. Closing the panel tucks it into the tray, so the share and your notes stay until you quit from there. If you'd rather have the X quit KnightSight, or have minimizing go to the tray too, change it in the settings under General.
- **Minimized is fine.** When your assistant asks for a minimized window, it comes back behind your other windows without taking the focus, so you keep working where you are.
- **One thing stays out of reach.** A window running as administrator takes no input from KnightSight.
- **Small and quiet.** One EXE on Windows, one app on macOS, a zip or a Flatpak on Linux. It speaks 42 languages and starts in the one your system uses. You can pick another in the settings under Look.

### On macOS and Linux

A few things work a little differently there.

- **macOS 13 or newer:** the pinboard opens with Cmd+Shift+A. KnightSight asks for Screen Recording and Accessibility the first time you share. It types into the shared window in the background, even while it is covered, and most clicks on buttons, checkboxes, links and tabs work that way too. For any other click, a scroll or a shortcut with Cmd, it waits until mouse and keyboard have rested for about a second, brings the window to the front for a moment and then puts your pointer and your previous app back. If a click opens a menu, the window stays in front until the menu closes. A minimized window comes back behind the others, while one that is hidden or on another desktop stays out of reach.
- **The own desk on macOS** needs macOS 14 or newer and, like sharing, the permissions for Screen Recording and Accessibility. A program may flash up on your screen for a moment as it starts there, and what it copies lands on your clipboard. While the desk is open, System Settings lists it as another display. Don't change it there, KnightSight takes it away again when the desk ends.
- **Linux on X11:** the frame, the label and pictures of covered windows work as on Windows. For a click or a key, KnightSight waits until you have rested for about a second, brings the shared window forward for a moment and then hands your window and pointer back.
- **Linux on Wayland:** your desktop asks which window or screen to share and shows its own sharing indicator. KnightSight can't draw on top of other apps there, so the frame goes around its own card instead. Clicks move your real pointer and land on whatever is visible at that spot, so keep the shared window uncovered. Keys go where the keyboard focus is.
- **The own desk on Linux** works on X11 and Wayland, and you need `Xvfb` for it. The package is called `xvfb` on Debian and Ubuntu, `xorg-x11-server-Xvfb` on Fedora and `xorg-server-xvfb` on Arch. If something is missing, the panel tells you what to install. The Flatpak has no own desk, so take the AppImage or the zip for that.
- **A minimized window on Linux** comes back behind the others on X11, as on Windows. On Wayland it stays out of reach.
- **The pinboard on Linux** lies over the share on X11, as on Windows, when the desktop runs a compositor. On Wayland, and on X11 without one, it opens as a window of its own with a picture of the share, and you pin your notes onto that picture. **Take a new picture** brings it up to date.

<br>

<p><a id="5-getting-started" href="#5-getting-started"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/5-getting-started-dark.svg"><img src=".github/assets/sections/5-getting-started.svg" alt="5. Getting started" width="100%"></picture></a></p>

1. Download KnightSight for your system and the MCP server from the [latest release](https://github.com/junkerderprovinz/knightsight/releases/latest).
2. Start KnightSight, choose a window or a region and click **Start sharing**.
3. Add the MCP server to your assistant. Most clients read a config like this one:

```json
{
  "mcpServers": {
    "knightsight": {
      "command": "C:\\Tools\\knightsight-mcp.exe"
    }
  }
}
```

Windows gets `knightsight-mcp.exe`, or `knightsight-mcp-arm64.exe` on an ARM PC, and the Linux zip has `knightsight-mcp` inside. Neither needs anything else. On macOS, or wherever you'd rather keep your old entry, `knightsight-mcp.mjs` does the same job on [Node.js](https://nodejs.org) 18 or newer:

```json
{
  "mcpServers": {
    "knightsight": {
      "command": "node",
      "args": ["C:\\Tools\\knightsight-mcp.mjs"]
    }
  }
}
```

Both servers offer the same tools and work with any KnightSight from 1.0 on. Clients with a command line usually have an `mcp add` command that takes the same name and command in one line.

Then ask your assistant to take a look. While nothing is shared, it gets a short note saying so and nothing else.

### Portable or installed on Windows

`KnightSight.exe` (`KnightSight-arm64.exe` on ARM) runs from any folder you put it in. If you'd rather have a Start menu entry, `KnightSight_<version>_x64-setup.exe` (or `_arm64-setup.exe`) installs it for your user into `%LOCALAPPDATA%\Programs\KnightSight`, and uninstalling it leaves your notes alone. Both keep their notes in `%LOCALAPPDATA%\KnightSight`, where earlier versions kept them too. Windows 10 and 11 bring the WebView2 runtime the window needs. If it is missing, KnightSight says so and offers Microsoft's download page.

### First start on macOS and Linux

- **macOS:** the app isn't notarized, so the first start needs a nudge. On macOS 13 and 14, Control-click `KnightSight.app` in Finder and choose **Open**. On macOS 15 and newer, open it once, close the warning, then click **Open Anyway** under **System Settings > Privacy & Security**. Allow Screen Recording and Accessibility when you start sharing. After an update macOS may ask for both again.
- **Linux zip:** unzip it and run `knightsight/KnightSight`. It needs WebKitGTK 4.1 and GStreamer with PipeWire from your system, on Debian and Ubuntu `libwebkit2gtk-4.1-0 gstreamer1.0-pipewire`. The tray icon also needs `libayatana-appindicator3-1`. Without it KnightSight runs without a tray, and closing the panel quits it.
- **Flatpak:** add the Flatpak repository once with `flatpak remote-add --user --if-not-exists junkerderprovinz https://junkerderprovinz.github.io/flatpak/junkerderprovinz.flatpakrepo` and `flatpak install junkerderprovinz io.github.junkerderprovinz.knightsight`, and new versions come with `flatpak update`. The single file works too: `flatpak install --user knightsight-linux-amd64.flatpak` (or the ARM file), then `flatpak run io.github.junkerderprovinz.knightsight`. The runtime comes from Flathub.

### From another machine

The assistant can also run somewhere else, in a VM or on a server, and reach KnightSight over SSH. KnightSight listens on `127.0.0.1:47613` only, never on the network, so the MCP server opens one SSH tunnel to it and keeps it open. Set `KNIGHTSIGHT_SSH` to the machine KnightSight runs on, the way `ssh` takes it, as `me@desktop` or an alias from `~/.ssh/config`:

```json
{
  "mcpServers": {
    "knightsight": {
      "command": "node",
      "args": ["/opt/knightsight/knightsight-mcp.mjs"],
      "env": { "KNIGHTSIGHT_SSH": "me@desktop" }
    }
  }
}
```

That machine needs an SSH server, and the login has to work with a key, since the MCP server cannot type a password. If you switch between several machines, `KNIGHTSIGHT_SSH_MODULE` can name a module of your own instead. Its `desk()` returns `{ host, user }` or `null` and is asked before every call.

### On Glama

KnightSight is also [listed on Glama](https://glama.ai/mcp/servers/junkerderprovinz/knightsight).

<br>

<p><a id="6-building-from-source" href="#6-building-from-source"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/6-building-from-source-dark.svg"><img src=".github/assets/sections/6-building-from-source.svg" alt="6. Building from source" width="100%"></picture></a></p>

```powershell
cd app; npm ci; npm run tauri build
cargo build --release --locked -p knightsight-mcp
```

This needs Rust and Node.js on every system. On Windows it also needs the Visual Studio C++ build tools, and it writes `target\release\KnightSight.exe` with the desk helper inside, the installer into `target\release\bundle\nsis\` and `target\release\knightsight-mcp.exe`. For ARM, add `-- --target aarch64-pc-windows-msvc` to `npm run tauri build` and `--target aarch64-pc-windows-msvc` to the cargo command. The files then land in `target\aarch64-pc-windows-msvc\release\`.

On a Mac with the Xcode command line tools, `rustup target add aarch64-apple-darwin x86_64-apple-darwin` once, then `npm run tauri build -- --target universal-apple-darwin --bundles app` builds `KnightSight.app` for Apple silicon and Intel into `target/universal-apple-darwin/release/bundle/macos/`.

On Linux the build needs the development packages of WebKitGTK 4.1, GTK 3, libayatana-appindicator and GStreamer, and it writes the AppImage and a Debian package into `target/release/bundle/`. The Flatpak manifest `linux/flatpak/io.github.junkerderprovinz.knightsight.yml` wraps that package.

`cargo test` runs the tests of the core crates, `npm test` in `app` those of the panel.

<br>

<p><a id="7-how-ai-is-used-here" href="#7-how-ai-is-used-here"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/7-how-ai-is-used-here-dark.svg"><img src=".github/assets/sections/7-how-ai-is-used-here.svg" alt="7. How AI is used here" width="100%"></picture></a></p>

One knight builds this, and AI is one of the tools I work with, the same way I work with an editor or a compiler. It helps me write code and documentation and it checks my work, and that saves me a good many evenings. It does not make the decisions, though. I read and understand everything before it ships, and if something here breaks, that is on me and not on the tool.

You do not have to take my word for it. The code is open and every release note is written by hand. The issue tracker shows how problems actually get handled, including the ones I got wrong the first time. If you find something that is not right, open an issue and I will look at it.

<br>

Bugs, ideas or feature requests? Please [open a GitHub issue](https://github.com/junkerderprovinz/knightsight/issues).

KnightSight is released under the [GNU Affero General Public License v3.0](LICENSE). It embeds [Noto Sans](https://notofonts.github.io), which is under the SIL Open Font License 1.1. The name KnightSight and its logo are not part of the licence, so a fork needs a name of its own.
