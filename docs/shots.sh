#!/bin/bash
# Знімки для README, обома мовами: docs/shots.sh. Потрібні Xvfb, openbox, xdotool, imagemagick і зібраний target/debug/klats.
# Завдання в прикладах нічого не змінюють у системі, кожен знімок має власну тимчасову теку.
cd "$(dirname "$0")/.." || exit 1
export LC_ALL=C.UTF-8 DISPLAY=:9 LIBGL_ALWAYS_SOFTWARE=1 KLATS_TEST_ASK=1; unset DBUS_SESSION_BUS_ADDRESS
pgrep -f 'Xvfb :9' >/dev/null || { (setsid Xvfb :9 -screen 0 1920x1280x24 >/dev/null 2>&1 &); sleep 1; (setsid openbox >/dev/null 2>&1 &); sleep 1; }
w() { xdotool search --class klats | tail -1; }
# Клац у порожнє місце, щоб працювали клавіші.
focus() { eval "$(xdotool getwindowgeometry --shell "$(w)")"; xdotool mousemove $((X + 700)) $((Y + 900)); sleep .2; xdotool click 1; sleep .2; xdotool windowfocus "$(w)"; away; }
away() { xdotool mousemove 1915 1275; sleep .4; }
# start <мова> <ширина> <висота> <набір завдань>
start() {
  pkill -x klats; sleep .5
  T=$(mktemp -d); export KLATS_ROOT=$T/Klats KLATS_CONFIG=$T/conf; mkdir -p "$KLATS_ROOT/inbox" "$KLATS_CONFIG"
  printf '{"root":"%s","zoom":2.0,"size":[%s,%s],"lang":"%s","claude":true}' "$KLATS_ROOT" "$2" "$3" "$1" > "$KLATS_CONFIG/settings.json"
  "$4" "$1"; (setsid target/debug/klats >/dev/null 2>&1 </dev/null &); sleep 4; [ -n "$(w)" ] || { echo 'Вікно не відкрилося'; exit 1; }; focus
}
shot() { sleep "${2:-.4}"; import -window "$(w)" "docs/$1"; echo "$1 $(identify -format %wx%h "docs/$1")"; }
others() {
  if [ "$1" = uk ]; then A="Перевірити мережу"; B="Версії програм"; else A="Check the network"; B="Tool versions"; fi
  printf 'title = "%s"\n[[step]]\nshell = "bash"\ncode = "ip -brief address"\n' "$A" > "$KLATS_ROOT/inbox/net.toml"; touch -d '-20 min' "$KLATS_ROOT/inbox/net.toml"
  printf 'title = "%s"\n[[step]]\nshell = "bash"\ncode = "git --version"\n' "$B" > "$KLATS_ROOT/inbox/tools.toml"; touch -d '-2 hour' "$KLATS_ROOT/inbox/tools.toml"
}
sound() {
  others "$1"
  if [ "$1" = uk ]; then A="Повернути звук"; B="Показує звукові пристрої й перезапускає звукову службу."; C="Які пристрої є"; D="Перезапустити звук"; E="Налаштування не змінюються."; F="звук зникне на кілька секунд у всіх програмах"
  else A="Bring the sound back"; B="Shows the sound devices and restarts the sound service."; C="Which devices there are"; D="Restart the sound"; E="Settings are not changed."; F="sound stops for a few seconds in all programs"; fi
  cat > "$KLATS_ROOT/inbox/sound.toml" <<Z
title = "$A"
about = "$B"
[[step]]
title = "$C"
shell = "bash"
code = '''
wpctl status | head -20
systemctl --user is-active pipewire wireplumber
'''
[[step]]
title = "$D"
about = "$E"
danger = "$F"
shell = "bash"
code = "systemctl --user restart pipewire wireplumber"
Z
  touch -d '-1 min' "$KLATS_ROOT/inbox/sound.toml"
}
# Вивід тут справжній лише з вигляду: команди друкують готовий текст.
web() {
  others "$1"
  if [ "$1" = uk ]; then A="Оновити сайт"; B="Що зміниться"; C="Підтвердження"; D="Перевірити сервер"; else A="Update the website"; B="What will change"; C="Confirmation"; D="Check the server"; fi
  cat > "$KLATS_ROOT/inbox/web.toml" <<Z
title = "$A"
[[step]]
title = "$B"
shell = "bash"
code = '''
printf '%s\n' index.html style.css
'''
[[step]]
title = "$C"
shell = "bash"
code = '''
printf 'Upload 2 files? [Y/n] '; read -r a
echo; echo "2 files uploaded"
'''
[[step]]
title = "$D"
shell = "bash"
code = '''
echo "nginx: configuration test failed" >&2
exit 1
'''
Z
  touch -d '-1 min' "$KLATS_ROOT/inbox/web.toml"
}
# Адреси вигадані, з'єднання немає: знімок лише показує вікно.
device() {
  if [ "$1" = uk ]; then A="Перевірити диски"; B="Лише читає стан, нічого не змінює."; C="Вільне місце"; D="Стан масиву"; P="Телефон"; W="Ноутбук"; else A="Check the disks"; B="Only reads the state, changes nothing."; C="Free space"; D="State of the array"; P="Phone"; W="Laptop"; fi
  K="ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl"
  printf '[{"id":"klats-1","name":"NAS","user":"admin","host":"192.168.1.20","system":"Debian GNU/Linux 12","shell":"bash","key":"%s"},{"id":"klats-2","name":"%s","user":"alex","host":"192.168.1.31","system":"Windows 11 Pro 25H2","shell":"powershell","key":"%s"},{"id":"klats-3","name":"%s","user":"shell","host":"X1","via":"adb","system":"Android, Pixel 4","shell":"sh","key":"adb"}]' "$K" "$W" "$K" "$P" > "$KLATS_CONFIG/devices.json"
  cat > "$KLATS_ROOT/inbox/nas.toml" <<Z
title = "$A"
about = "$B"
[[step]]
title = "$C"
device = "NAS"
code = "df -h /volume1"
[[step]]
title = "$D"
device = "NAS"
code = "cat /proc/mdstat"
Z
}
for L in en uk; do
  S=; [ $L = uk ] && S=.uk
  start $L 920 600 sound; shot review$S.png
  # Лише перший дотик: Клац перепитує, нічого не запускаючи.
  xdotool key ctrl+Return; shot danger$S.png .8
  start $L 920 600 web; xdotool key ctrl+Return; shot answer$S.png 3
  xdotool type y; xdotool key Return; sleep 2
  # Наче Claude уже прочитав підсумок.
  sed -n 's/^- updated: //p' "$KLATS_ROOT/results/web.md" > "$KLATS_ROOT/results/.state/web.seen"; shot failed$S.png 1.5
  start $L 920 600 sound; eval "$(xdotool getwindowgeometry --shell "$(w)")"; xdotool mousemove $((X + 900)) $((Y + 1152)) click 1; sleep .3; away
  [ $L = uk ] && Q='А музика не зупиниться?' || Q='Will my music stop?'
  xdotool type --delay 150 "$Q"; shot ask$S.png 1.2
  start $L 460 600 sound; shot small$S.png
  start $L 920 600 device; shot device$S.png
  eval "$(xdotool getwindowgeometry --shell "$(w)")"; xdotool mousemove $((X + 1550)) $((Y + 36)) click 1; sleep .6; xdotool mousemove $((X + 540)) $((Y + $([ $L = uk ] && echo 805 || echo 742))) click 1; away; shot devices$S.png .6
done
pkill -x klats; true
