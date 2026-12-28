#!/usr/bin/env python3
"""Готує в out/ контрольні суми й текст випуску з CHANGELOG.md. Після ./build.sh: python3 tools/release.py [vX.Y.Z]"""
import hashlib, pathlib, re, sys
ROOT = pathlib.Path(__file__).resolve().parent.parent; OUT = ROOT / "out"
ver = lambda p: re.search(r'^version = "([\d.]+)"', (ROOT / p).read_text("utf-8"), re.M)[1]
version = ver("Cargo.toml")
if version != ver("crates/setup/Cargo.toml"): sys.exit("Версії програми й інсталятора різні")
if len(sys.argv) > 1 and sys.argv[1] != "v" + version: sys.exit(f"Мітка {sys.argv[1]}, а версія програми {version}")
news = re.search(rf"^## {re.escape(version)}\n(.*?)(?=^## |\Z)", (ROOT / "CHANGELOG.md").read_text("utf-8"), re.M | re.S)
if not news: sys.exit(f"У CHANGELOG.md немає розділу {version}")
if not (ROOT / "assets/update.pub").read_text().strip(): sys.exit("Немає assets/update.pub: така версія не вміла б оновлюватись")
lines = (ROOT / "assets/news.txt").read_text("utf-8").replace("\r", "").strip()
if not re.fullmatch(r"((uk|en) .+\n?)+", lines): sys.exit("assets/news.txt: кожен рядок має починатися з uk або en")
exe = (OUT / "klats-setup.exe").read_bytes()
# Опис для підпису: автор перетягує klats-setup.exe на klats-key.exe, і поруч з'являється klats-setup.sig.
(OUT / "klats-setup.txt").write_text(f"klats-update 1\nversion {version}\nsize {len(exe)}\nsha256 {hashlib.sha256(exe).hexdigest()}\n{lines}\n", "utf-8", newline="\n")
files = {"klats-setup.exe": "Windows 10 and 11", "klats.deb": "Ubuntu, Zorin, Mint, Debian", "klats-linux.tar.gz": "Other Linux, 64-bit"}
EXTRA = "| `klats.apk` | Android 10 and newer, approve tasks from the phone |\n"
(OUT / "SHA256SUMS.txt").write_text("".join(f"{hashlib.sha256((OUT / f).read_bytes()).hexdigest()}  {f}\n" for f in files), newline="\n")
(OUT / "notes.md").write_text(news[1].strip() + "\n\n| File | For |\n| --- | --- |\n" + "".join(f"| `{f}` | {t} |\n" for f, t in files.items()) + EXTRA + "| `klats-setup.sig` | Signed description, installed copies use it to update |\n\n[Українською](https://github.com/bygatodev/klats/blob/main/README.uk.md)\n", "utf-8", newline="\n")
print("Klats", version); print((OUT / "SHA256SUMS.txt").read_text())
