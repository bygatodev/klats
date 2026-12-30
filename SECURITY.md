# Security / Безпека

**Please do not open a public issue for a vulnerability.** Use [Report a vulnerability](https://github.com/bygatodev/klats/security/advisories/new) instead: only the author sees it. Describe the version and the steps. Fixes go into the latest version only.

**Будь ласка, не пишіть про вразливість у відкритих зверненнях.** Скористайтеся [закритим повідомленням](https://github.com/bygatodev/klats/security/advisories/new): його бачить лише автор. Вкажіть версію та кроки. Виправлення виходять лише для останньої версії.

## What Klats guarantees

- A task starts only when a person presses a button in the window or answers yes in the terminal. The connection to Claude has no way to start one
- The code on the screen is what runs: it is taken from memory, not read from the file again. An administrator step is checked against a SHA-256 fingerprint
- A changed task file resets the task, locks the button for a moment and shows what changed
- Hidden and direction-changing characters in the code are shown
- The list of other devices and the key for them are kept in the settings of Klats, outside the exchange folder. Claude sees only the names and systems, and a task cannot change where a name leads
- The network search runs only when you press the button. It looks at ports 22 and 8022 in your own private networks, reads the SSH greeting and sends nothing
- Claude can see which boards, programmers and phones are connected by cable: the kind, the name and the port, without serial numbers
- Klats connects only to a device whose key you have confirmed. If another device answers at that address, the code is not sent
- The phone and the computer remember each other's keys from the pairing code. The connection is TLS 1.3 with both keys checked, the computer answers only to private addresses, and an unknown phone is refused
- A run from the phone needs a signature. Its key stays in the secure storage of the phone and works only after a fingerprint or PIN. The signature covers the task text you saw, so a task that changed meanwhile does not start. A captured message cannot be repeated
- The pairing code works for five minutes, once, and is dropped after five wrong attempts
- The password of a device and of `sudo` is typed in the Klats window, stays in memory and is never written to disk or shown to Claude. It is needed once, then Klats uses its own key. If you prefer, type it in a separate SSH window, then Klats does not see it
- Values of secret fields and answers to password prompts are masked in the output and never written to disk. Very short ones, up to three characters, are not masked in the output
- A fake update: the installer is checked against an Ed25519 signature, older versions are refused. The private key is not on GitHub
- A fake phone app: the computer passes `klats.apk` to the phone only if its size and SHA-256 match the signed list of the release and it carries the author's certificate. The phone checks the package, the certificate and the version again, and Android asks you before installing. The phone starts this only after you press Update

## What it does not protect against

- Whoever can read your files can use the Klats key and enter your devices as you. The key has no password. To take the access away, delete the line that ends with `klats-<computer>` from `~/.ssh/authorized_keys` on the device
- Whoever unlocks your phone with your fingerprint or PIN can approve tasks as you. If the phone is lost, remove it in Settings → Klats on the phone: the connection closes at once
- Code you did not read. The list of dangerous commands is a hint and is easy to bypass
- What a command does after you start it: it has the same rights as you
- Secrets that a command prints by itself. The output goes to Claude, so do not run commands that show keys or passwords
- Programs already running under your account: they can change files in the exchange folder and, for a copy installed in your home folder, Klats itself
- Text in the output that tries to give Claude orders. Claude is told to treat output as data, but check the next task it sends

If Klats is started as administrator, or User Account Control is off, every step has administrator rights. The window then shows the “admin” mark.
