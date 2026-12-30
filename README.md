<p align="center"><img src="assets/logo.svg" width="128" alt=""></p>
<h1 align="center">Klats</h1>
<p align="center">A queue of commands from Claude. You see the code and press Run, the output goes back by itself.<br><a href="README.uk.md">Українською</a></p>
<p align="center"><a href="https://github.com/bygatodev/klats/releases/latest/download/klats-setup.exe"><img src="docs/download.png" width="380" alt="Download Klats for Windows"></a> <a href="https://github.com/bygatodev/klats/releases/latest/download/klats.apk"><img src="docs/get-android.png" width="380" alt="Download for Android"></a></p>
<p align="center"><a href="https://github.com/bygatodev/klats/releases/latest/download/klats.deb"><img src="docs/get-deb.png" width="380" alt="Download the .deb package"></a> <a href="https://github.com/bygatodev/klats/releases/latest/download/klats-linux.tar.gz"><img src="docs/get-linux.png" width="380" alt="Download for other Linux"></a></p>
<p align="center"><a href="#install">How to install</a> · <a href="https://github.com/bygatodev/klats/releases">What's new and all versions</a></p>

![A task waiting in Klats](docs/review.png)

| **A second question before a risky step** | **Answer a program right under its output** |
| --- | --- |
| ![](docs/danger.png) | ![](docs/answer.png) |
| **What went wrong and what to do next** | **Ask Claude before you run anything** |
| ![](docs/failed.png) | ![](docs/ask.png) |
| **Commands for a NAS or a phone, and the button says where** | **Your devices** |
| ![](docs/device.png) | ![](docs/devices.png) |

*Klats* (клац) is the Ukrainian word for a click: Claude suggests, your click runs it.

The interface is in English and Ukrainian, on the phone too. It follows the system language and can be switched in settings.

## Why

Claude often asks you to paste commands into a terminal and copy the output back. With Klats it puts them in a queue instead. You read the code, press one button, and Claude sees the result in the same chat.

**Nothing runs by itself.** Claude can only add tasks and read results. Every run starts with your click.

## What it does

- Shows all the code before it runs and highlights the commands that delete, overwrite or switch something off
- Lets you ask Claude about a task before running it, the answer comes to the chat
- Tells you whether Claude has received the result
- Runs PowerShell, CMD, Bash, Python, WSL and SSH, one step at a time or all in a row
- Runs commands on your other devices: Windows and Linux computers, a NAS, a router, a Mac over SSH, an Android phone over the cable. Nothing is installed there
- Copies files between this computer and your devices
- Shows Claude a window when the error is not in the console: you choose the window and see the picture before it is sent
- Listens to boards on a COM port and sends your answers
- Reminds you of saved tasks every day, week or month. They wait in the queue, you still press the button
- Asks for administrator rights only for the steps that need them, on devices too: the `sudo` password stays in memory
- Notices when a program waits for an answer, offers Yes and No, hides passwords
- Copies files before a step, on this computer or on a device, so you can restore them with one button
- Lets you edit the code, skip a step or decline the task
- Runs from an Android phone too: the same code on its screen, confirmed with a fingerprint, for one computer or several
- Keeps history and saves tasks you want to run again
- Sits next to the clock and tells you about new tasks and finished work
- Works without a window on Linux servers: `klats list`, `klats run`, `klats watch`, `klats devices`

## Install

All files are in the [latest release](https://github.com/bygatodev/klats/releases/latest), for 64-bit x86 computers and Android phones.

| System | File | How |
| --- | --- | --- |
| Windows 10 and 11 | [klats-setup.exe](https://github.com/bygatodev/klats/releases/latest/download/klats-setup.exe) | Run it. Administrator rights are not needed |
| Ubuntu, Zorin, Mint, Debian | [klats.deb](https://github.com/bygatodev/klats/releases/latest/download/klats.deb) | `sudo apt install ./klats.deb` |
| Other Linux | [klats-linux.tar.gz](https://github.com/bygatodev/klats/releases/latest/download/klats-linux.tar.gz) | Unpack and run `./install.sh`. Remove with `./install.sh --remove` |
| Android 10 and newer | [klats.apk](https://github.com/bygatodev/klats/releases/latest/download/klats.apk) | Open the file on the phone and allow the installation. It works together with Klats on the computer, see [below](#approve-from-the-phone) |

The program is not signed with a paid certificate, so SmartScreen may show a warning. If you would rather not trust a ready-made file, build it from source as described below. Checksums are in `SHA256SUMS.txt`.

Tested on Windows 11, on a Pixel phone and in test environments for Linux. If the icon next to the clock or anything else does not work on your desktop, please [open an issue](https://github.com/bygatodev/klats/issues).

## Connect Claude

**Claude Desktop.** Press **Connect Claude** in Klats, then **Install** in the Claude window that opens. If Claude cannot open extensions, Klats adds one entry to its settings file, keeps a copy of that file and asks you to restart Claude once. After Klats updates Claude does not need a restart.

**Claude Code.** Settings → **Command for Claude Code** copies a command, run it in a terminal.

**Other programs with MCP support.** Settings → **For other programs** copies the settings in the common `mcpServers` form. Klats is tested with Claude only.

**Without a connection.** Settings → **Phrase for the chat**: Claude works through the `Documents/Klats` folder if it has access to it. Or press **+** and paste any answer from Claude, the code blocks become steps.

Then just ask, for example: "Show free disk space through Klats".

## Other devices

1. Turn SSH on the device on. Linux: `sudo apt install openssh-server`. NAS: a switch in its settings. Windows: the **Switch SSH on in Windows** button in the form of a new device copies the command for it. The **Find devices** button lists devices that already have SSH on, and boards, programmers and phones connected by cable: Claude sees their ports and can suggest how to flash them.
2. In Klats open **Settings → Devices → Add a device**, enter a name and the address, press **Check**.
3. Type the device password once, or run the copied command on the device. After that Klats logs in with its own key.

An Android phone is easier: switch USB debugging on, connect the cable, press **Find devices** and **Add**. Klats needs `adb` for this: `winget install Google.PlatformTools` or `sudo apt install adb`. Without a cable there is Termux: `pkg install openssh`, then `passwd` and `sshd`, port 8022.

Then ask: "Through Klats check the disks on the NAS". The task waits in Klats as usual, and the button says **Run on “NAS”**. If you press **Stop** or the connection is lost, the step stops on the device too. On a Windows computer the steps run in PowerShell.

## Approve from the phone

![Tasks from two computers on the phone, and a task with its code](docs/phone.png)

Klats for Android shows the same tasks with the same code, so you can approve them away from the computer.

1. Install `klats.apk` from the [latest release](https://github.com/bygatodev/klats/releases/latest) on a phone with Android 10 or newer. The phone needs a screen lock.
2. On the computer open **Settings → Klats on the phone**, switch it on and press **Add a phone**.
3. In the app press **Scan the code**.

A notification comes with each new task. Read it, press **Run** and confirm with your fingerprint or PIN. You can also stop a task, decline it, answer a program or write to Claude.

To keep the app from working in the background, press its power button: the connection closes, and tasks are seen only when you open the app yourself.

The phone talks to the computer directly, without anyone's server, so both must be in the same network. Away from home use a VPN such as Tailscale or WireGuard on both. Do not open a port on the router: Klats answers only to private addresses.

## Updates

Once a day Klats asks GitHub whether there is a new version. Nothing about you or your tasks is sent, and the check can be switched off in settings. On Windows a button downloads and installs the update, and the installer runs only if it is signed with the author's key, which is not kept on GitHub. On Linux the button opens the page of the release. The phone app learns about a new version from Klats on the computer. When you press Update on the phone, the computer downloads the app from GitHub, checks its signature and passes it to the phone, and Android asks you before installing. If the computer is off or its Klats is older than 0.11.3, the browser downloads the file. Android accepts only an update signed with the same key.

## Security

- Tasks never start by themselves, and there is no setting that allows it
- A run from the phone is signed with a key that the phone releases only after your fingerprint or PIN, for exactly the text you saw
- The code that runs is the code on the screen. If the task file changes, the button is locked for a moment and the change is shown
- Hidden characters in the code are made visible
- Files that Claude attaches to a task are shown with their text
- Klats takes no pictures by itself. A picture of a window goes to Claude only after you have seen it and pressed Send
- Passwords from task fields and password prompts are masked in the output and not written to disk
- Klats connects only to the devices you added and checks their keys. Claude does not see their addresses
- No telemetry. Klats itself connects only to your devices and to GitHub, see [Updates](#updates). Your commands may connect anywhere, and Claude receives their output

The list of dangerous commands is a hint, not protection: read the code.

Found a hole? See [SECURITY.md](SECURITY.md).

## Keys

| Action | Keys |
| --- | --- |
| Run | Ctrl+Enter |
| Paste a command | Ctrl+V |
| Next and previous task | Down, Up |
| Search | Ctrl+F |
| Select the whole history | Ctrl+A |
| Bigger, smaller, normal size | Ctrl and +, -, 0, or Ctrl and the wheel |
| Back | Esc |

## Build

On Linux (Ubuntu, Debian or WSL) you need Rust (rustup.rs), mingw-w64 and zig:

    rustup target add x86_64-pc-windows-gnu
    sudo apt install gcc-mingw-w64-x86-64
    pip install ziglang cargo-zigbuild
    bash build.sh

The result for both systems is in `out`. Tests: `cargo test --workspace`.

The Android app needs a JDK, the Android SDK and Gradle:

    cd android && gradle :app:assembleRelease

## Code

| Folder | What is inside |
| --- | --- |
| `app` | The window, the icon next to the clock, the terminal mode |
| `crates/core` | Tasks, running, administrator rights, results, the connection to Claude (MCP) |
| `crates/ui` | Shared look |
| `crates/setup` | Windows installer |
| `android` | Klats for Android: Java without extra frameworks |
| `assets/CLAUDE.md` | Task format, Claude reads it |
| `tools`, `docs` | Icons, third-party licences, release files, pictures |
| `vendor/eframe` | eframe with [two small changes](vendor/eframe/CHANGES.md) |

All interface text is in `crates/core/src/words.rs`; a test checks that nothing is left untranslated. Steps for a new version are in [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

Copyright 2026 gato. Licensed under the [Apache License 2.0](LICENSE). If you redistribute Klats or a modified version, keep the attribution in [NOTICE](NOTICE). Third-party licences are in [LICENSES.txt](LICENSES.txt).

Klats is an independent project, not affiliated with Anthropic. Claude is a trademark of Anthropic.
