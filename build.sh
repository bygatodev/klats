#!/bin/bash
# Збірка на Linux для обох систем, результат у out/. Потрібні: rustup target add x86_64-pc-windows-gnu, mingw-w64, pip install ziglang cargo-zigbuild.
set -e
cd "$(dirname "$0")"; V="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"; T=x86_64-pc-windows-gnu; L=x86_64-unknown-linux-gnu
cargo build --release --locked --target $T -p klats
(cd crates/setup && cargo build --release --locked --target $T)
# Стара glibc 2.31: програма запуститься на Debian 11, Ubuntu 20.04 і новіших.
cargo zigbuild --release --locked --target $L.2.31 -p klats
rm -rf out; mkdir -p out/klats-linux
cp crates/setup/target/$T/release/klats-setup.exe out/klats-setup.exe
cp target/$T/release/klats.exe out/Klats.exe
cp target/$L/release/klats assets/icon.png tools/install.sh LICENSE NOTICE LICENSES.txt out/klats-linux/; chmod 755 out/klats-linux/install.sh out/klats-linux/klats
tar czf out/klats-linux.tar.gz -C out klats-linux
# Пакет для Debian, Ubuntu, Mint: ставиться подвійним клацом, оновлюється поверх.
R="$(mktemp -d)/deb"; mkdir -p $R/DEBIAN $R/usr/bin $R/usr/share/applications $R/usr/share/doc/klats $R/usr/share/icons/hicolor/256x256/apps
cp out/klats-linux/klats $R/usr/bin/; cp LICENSES.txt $R/usr/share/doc/klats/; cat NOTICE LICENSE > $R/usr/share/doc/klats/copyright; cp assets/icon.png $R/usr/share/icons/hicolor/256x256/apps/gato.klats.png
printf '[Desktop Entry]\nType=Application\nName=Klats\nName[uk]=Клац\nComment=Commands from Claude, your click\nComment[uk]=Команди Claude, ваш клац\nExec=/usr/bin/klats\nIcon=gato.klats\nCategories=Utility;Development;\nStartupWMClass=gato.klats\n' > $R/usr/share/applications/gato.klats.desktop
printf 'Package: klats\nVersion: %s\nArchitecture: amd64\nMaintainer: gato <100528819+bygatodev@users.noreply.github.com>\nInstalled-Size: %s\nDepends: libc6 (>= 2.31), libgcc-s1, libgl1, libegl1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0\nConflicts: pult\nReplaces: pult\nRecommends: libnotify-bin, openssh-client, xdg-utils, policykit-1 | pkexec\nSection: utils\nPriority: optional\nHomepage: https://github.com/bygatodev/klats\nDescription: queue of commands from Claude, run with your button\n Claude sends a task, you see the code and press Run, the output goes back.\n' "$V" $(du -sk $R/usr | cut -f1) > $R/DEBIAN/control
find $R -type d -exec chmod 755 {} +; find $R -type f -exec chmod 644 {} +; chmod 755 $R/usr/bin/klats
dpkg-deb --root-owner-group -Zxz --build $R out/klats.deb >/dev/null
ls -l out
