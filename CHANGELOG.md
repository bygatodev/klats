# Changes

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
