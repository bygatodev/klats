#!/bin/sh
# Installs Klats for the current user, no root needed. Remove: ./install.sh --remove
set -e
cd "$(dirname "$0")"
B="$HOME/.local/bin"; D="${XDG_DATA_HOME:-$HOME/.local/share}"
if [ "$1" = "--remove" ]; then "$B/klats" disconnect 2>/dev/null || true; rm -f "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/gato.klats.desktop" "$B/klats" "$D/applications/gato.klats.desktop" "$D/icons/hicolor/256x256/apps/gato.klats.png"; echo "Removed, the folder with tasks stays. / Видалено, тека з завданнями залишилася."; exit 0; fi
mkdir -p "$B" "$D/applications" "$D/icons/hicolor/256x256/apps"
cp klats "$B/klats.new"; chmod 755 "$B/klats.new"; mv "$B/klats.new" "$B/klats"
# The program used to be called Pult.
rm -f "$B/pult" "$D/applications/gato.pult.desktop" "$D/icons/hicolor/256x256/apps/gato.pult.png"
cp icon.png "$D/icons/hicolor/256x256/apps/gato.klats.png"
cat > "$D/applications/gato.klats.desktop" <<Z
[Desktop Entry]
Type=Application
Name=Klats
Name[uk]=Клац
Comment=Commands from Claude, your click
Comment[uk]=Команди Claude, ваш клац
Exec="$B/klats"
Icon=gato.klats
Categories=Utility;Development;
StartupWMClass=gato.klats
Z
echo "Done / Готово: $B/klats"
case ":$PATH:" in *":$B:"*) ;; *) echo "$B is not in PATH: use the full path in a terminal. / Теки $B немає в PATH: у терміналі запускайте повним шляхом.";; esac
