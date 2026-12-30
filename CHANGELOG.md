# Changes

## 0.11.3

- The phone app updates with a button. Klats on the computer downloads `klats.apk`, checks it against the signed list of the release and the author's certificate, and passes it to the phone. The phone checks it once more, and Android asks you before installing
- It works from the next release on: 0.11.2 on the phone does not have the button yet and opens the browser as before. The browser also stays for a computer that is off or has an older Klats
- One signature covers all files of a release: `Klats-files.sig`
- The daily check for a new version also works while the window is hidden next to the clock. Before it could wait until something moved in the window

## 0.11.2

- The phone app tells you about a new version. It learns about it from Klats on the computer, a button opens the download, and Android accepts only an update signed with the same key
- The same words in the phone app and on the computer

## 0.11.1

- Taking a picture of the screen no longer makes the Klats window vanish behind other windows. It stays in place and is simply not in the picture, and a switch puts it in when needed
- A click on a notification brings Klats in front of other windows and opens that very task
- Deleting a task from history deletes its results, output and attachments too. Settings show how much space the folder takes, clear the whole history and remove leftovers of tasks that are gone
- Scale: Ctrl with + and - or the wheel changes it, Ctrl+0 brings back 100%. The window keeps a usable size and stays on the screen, and long texts in a narrow window wrap instead of being cut
- History can be opened in a narrow window
- The language can be chosen in the phone app too: system, Ukrainian or English. On a computer or phone in Ukrainian or Russian Klats starts in Ukrainian, in any other language in English
- Several computers on one phone: those with waiting tasks come first, each can get its own name, and two with the same name differ by address
- The phone app can be switched off: no connection, no notifications, nothing in the background. A button in the app and in its notification
- With background work off, the phone connects only while the app is open
- The mark "only reads" is stricter: a program started through a variable in PowerShell, and options of `sort` and `ss` that run or close something, are no longer marked as reading. `systemctl --user is-active` and the like no longer look like a change of the system
- Switching phone approval off and on again quickly no longer leaves it silent
- Linux: D-Bus library updated, two known vulnerabilities in it are closed

## 0.11.0

- Klats on an Android phone: read the code and approve tasks when you are away from the computer. The connection is direct and encrypted, each run is confirmed with a fingerprint or PIN
- A failed step says what happened, whether anything was changed and what to do next
- Each task and step is marked: only reads, changes files, changes the system
- A summary at the top: how many steps are done, which one waits for you, and a button to it
- Code without warnings is folded to its description, a click opens it
- Drop files on the window: give them to Claude, add to a task or send to a device
- File transfers show progress, speed and time left. Transfers to a phone over the cable are much faster
- History search also looks in the output. A task from history repeats with one button
- Report to a file without passwords, addresses and names
- The list of devices shows which are connected
- A one-minute tour for the first start

## 0.10.0

- Show Claude a window or a part of the screen: choose it, look at the picture, press Send. Claude can also ask for a window in a step
- Administrator steps on Linux devices: the `sudo` password is typed in Klats and stays in memory
- The device password is typed in Klats too, a separate window is no longer needed
- Files on a device are copied before a step and returned with one button, with their owner and rights
- Steps on a COM port: see what a board writes and answer it
- One step for several devices
- Reminders: a saved task appears in the queue every day, week or month, you still run it yourself
- Claude can attach small text files to a task, their text is shown before the run
- Ready tasks for a first try: free space, internet, errors, autostart
- A console window closed too early is reported as stopped, not as a strange error code
- Claude is reminded of an unread result three times, not in every answer

## 0.9.0

- Windows computers work as other devices: steps run there in PowerShell over SSH, the form copies the command that switches SSH on
- An Android phone works over the cable, without Termux: USB debugging and `adb` are enough
- Steps can copy files to a device and back
- Boards and phones on a cable are described in the language of Klats, not in the language of the Windows driver, and with the name they give themselves

## 0.8.0

- Claude sees errors and results it has not read yet the next time it uses Klats
- The Hand over to Claude button copies the result and opens the Claude window
- The list width and the height of code and output can be changed with the mouse
- Klats finds new versions by itself and checks their signature
- Tasks in the queue have a color: new is white, done is green, partly done is orange, failed is red
- In a narrow window the queue turns into small tiles
- Steps in a shared console no longer lose variables when only some of them use the old `PULT_` names, and Klats says when a console had to start anew
- The Find devices button shows routers, NAS and computers on the network, and ESP, STM, Arduino boards and phones on a cable. Claude sees their ports
- Routers with OpenWrt accept the Klats key: it goes where Dropbear looks for it
- The old Pult window no longer comes back while Claude Desktop still runs its old connection

## 0.7.0

- Other devices: add a Linux computer, NAS, Mac or Android phone with Termux, and Claude can suggest commands for it. The button says where the task runs
- The device key is confirmed once. If another device answers at the same address, nothing is sent to it
- Stop, a time limit and a lost connection stop the work on the device too
- SSH steps report the real reason when a connection fails, and keep the order of output and errors
- Long scripts no longer slow the window down
- Tasks sent at the same moment no longer replace one another
- Leftover temporary folders are cleaned when Klats runs as administrator
- `cwd` in SSH steps is a folder on the other computer; `backup` is refused there, it only copied local files

## 0.6.0

- Claude Desktop connects without a restart: Klats opens its extension, you press Install
- After a Klats update Claude keeps working with the new version by itself
- Select the whole history with one button or Ctrl+A, then copy or delete it
- A program that redraws the screen leaves only its last frame in the report

## 0.5.0

First public version.

- Tasks from Claude Desktop and Claude Code through a direct connection, or through a shared folder
- PowerShell, CMD, Bash, Python, WSL and SSH steps, manual steps, fields to fill in
- All code is shown before it runs, risky commands need a second click
- Answers to programs right under the output, Yes and No buttons, hidden passwords
- Files are copied before a step and can be restored
- Questions to Claude before a run, and a mark that Claude has received the result
- Risky commands are highlighted in the code
- History, saved tasks, search
- Icon next to the clock, notifications and start with the system on Windows and Linux
- Terminal mode for Linux servers
- English and Ukrainian interface
