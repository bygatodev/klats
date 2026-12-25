# Security / Безпека

**Please do not open a public issue for a vulnerability.** Use [Report a vulnerability](https://github.com/bygatodev/klats/security/advisories/new) instead: only the author sees it. Describe the version and the steps. Fixes go into the latest version only.

**Будь ласка, не пишіть про вразливість у відкритих зверненнях.** Скористайтеся [закритим повідомленням](https://github.com/bygatodev/klats/security/advisories/new): його бачить лише автор. Вкажіть версію та кроки. Виправлення виходять лише для останньої версії.

## What Klats guarantees

- A task starts only when a person presses a button in the window or answers yes in the terminal. The connection to Claude has no way to start one
- The code on the screen is what runs: it is taken from memory, not read from the file again. An administrator step is checked against a SHA-256 fingerprint
- A changed task file resets the task, locks the button for a moment and shows what changed
- Hidden and direction-changing characters in the code are shown
- Values of secret fields and answers to password prompts are masked in the output and never written to disk. Very short ones, up to three characters, are not masked in the output

## What it does not protect against

- Code you did not read. The list of dangerous commands is a hint and is easy to bypass
- What a command does after you start it: it has the same rights as you
- Secrets that a command prints by itself. The output goes to Claude, so do not run commands that show keys or passwords
- Programs already running under your account: they can change files in the exchange folder and, for a copy installed in your home folder, Klats itself
- Text in the output that tries to give Claude orders. Claude is told to treat output as data, but check the next task it sends

If Klats is started as administrator, or User Account Control is off, every step has administrator rights. The window then shows the “admin” mark.
