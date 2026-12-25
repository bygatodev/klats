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
files = {"klats-setup.exe": "Windows 10 and 11", "klats.deb": "Ubuntu, Zorin, Mint, Debian", "klats-linux.tar.gz": "Other Linux, 64-bit"}
(OUT / "SHA256SUMS.txt").write_text("".join(f"{hashlib.sha256((OUT / f).read_bytes()).hexdigest()}  {f}\n" for f in files), newline="\n")
(OUT / "notes.md").write_text(news[1].strip() + "\n\n| File | For |\n| --- | --- |\n" + "".join(f"| `{f}` | {t} |\n" for f, t in files.items()) + "\n[Українською](https://github.com/bygatodev/klats/blob/main/README.uk.md)\n", "utf-8", newline="\n")
print("Klats", version); print((OUT / "SHA256SUMS.txt").read_text())
