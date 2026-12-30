#!/usr/bin/env python3
"""Складає теку випуску out/release для програми «Підпис» і текст випуску out/notes.md. Після ./build.sh і збірки APK: python3 tools/release.py [vX.Y.Z]"""
import hashlib, json, pathlib, re, shutil, sys
ROOT = pathlib.Path(__file__).resolve().parent.parent; OUT = ROOT / "out"
ver = lambda p: re.search(r'^version = "([\d.]+)"', (ROOT / p).read_text("utf-8"), re.M)[1]
version = ver("Cargo.toml")
if version != ver("crates/setup/Cargo.toml"): sys.exit("Версії програми й інсталятора різні")
if len(sys.argv) > 1 and sys.argv[1] != "v" + version: sys.exit(f"Мітка {sys.argv[1]}, а версія програми {version}")
news = re.search(rf"^## {re.escape(version)}\n(.*?)(?=^## |\Z)", (ROOT / "CHANGELOG.md").read_text("utf-8"), re.M | re.S)
if not news: sys.exit(f"У CHANGELOG.md немає розділу {version}")
if len((ROOT / "assets/update.pub").read_text().split()) != 2: sys.exit("Немає assets/update.pub: така версія не вміла б оновлюватись")
lines = (ROOT / "assets/news.txt").read_text("utf-8").replace("\r", "").strip()
if not re.fullmatch(r"((uk|en) .+\n?)+", lines): sys.exit("assets/news.txt: кожен рядок має починатися з uk або en")
# Одна тека для «Підпису»: автор перетягує її у вікно й вводить один пароль. З'являться klats.apk, Klats.sig, Klats-files.sig і SHA256SUMS.txt.
apk = ROOT / "android/app/build/outputs/apk/release/app-release-unsigned.apk"
meta = json.loads((apk.parent / "output-metadata.json").read_text("utf-8")) if apk.exists() else sys.exit("Немає APK: cd android && gradle :app:assembleRelease")
if meta["elements"][0]["versionName"] != version: sys.exit(f"APK має версію {meta['elements'][0]['versionName']}, а програма {version}")
files = {"klats-setup.exe": "Windows 10 and 11", "klats.deb": "Ubuntu, Zorin, Mint, Debian", "klats-linux.tar.gz": "Other Linux, 64-bit"}
box = OUT / "release"; shutil.rmtree(box, ignore_errors=True); box.mkdir()
for f in files: shutil.copyfile(OUT / f, box / f)
shutil.copyfile(apk, box / "klats-unsigned.apk")
(box / "release.txt").write_text(f"app Klats\nversion {version}\n{lines}\n", "utf-8", newline="\n")
rest = {"klats.apk": "Android 10 and newer, approve tasks from the phone", "Klats.sig": "Signed description, installed copies use it to update", "Klats-files.sig": "Signed list of all files, the phone app is updated by it", "SHA256SUMS.txt": "Checksums"}
(OUT / "notes.md").write_text(news[1].strip() + "\n\n| File | For |\n| --- | --- |\n" + "".join(f"| `{f}` | {t} |\n" for f, t in (files | rest).items()) + "\n[Українською](https://github.com/bygatodev/klats/blob/main/README.uk.md)\n", "utf-8", newline="\n")
print("Klats", version); print("\n".join(f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}" for p in sorted(box.iterdir())))
