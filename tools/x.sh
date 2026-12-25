export DISPLAY=:8
pgrep -f 'Xvfb :8' >/dev/null || { (setsid Xvfb :8 -screen 0 1200x820x24 >/dev/null 2>&1 &); sleep 1; (setsid openbox >/dev/null 2>&1 &); sleep 1; }
win() { timeout 5 xdotool search --onlyvisible --name "$1" 2>/dev/null | tail -1; }
await() { for _ in $(seq 60); do [ -n "$(win "$1")" ] && { sleep 1.5; return 0; }; sleep 0.5; done; echo "немає вікна: $1"; return 1; }
shot() { timeout 10 import -window root /tmp/w/$1.png; }
click() { local w=$(win "$1"); eval $(xdotool getwindowgeometry --shell $w); xdotool mousemove $((X+$2)) $((Y+$3)); sleep 0.25; xdotool click 1; sleep 0.6; }
at() { xdotool mousemove $1 $2; sleep 0.25; xdotool click 1; sleep ${3:-0.6}; }
W() { env -i HOME=/root PATH=/usr/bin:/bin:/usr/sbin WINEPREFIX=/tmp/wp WINEDEBUG=-all DISPLAY=:8 'WINEDLLOVERRIDES=mscoree=;mshtml=' LIBGL_ALWAYS_SOFTWARE=1 LANG=C.UTF-8 USER=root COMPUTERNAME=PROBA KLATS_WINE=1 "$@"; }
app() { pkill -x klats; sleep 0.5; rm -rf /tmp/r /tmp/c; mkdir -p /tmp/r/inbox; export KLATS_ROOT=/tmp/r KLATS_CONFIG=/tmp/c LIBGL_ALWAYS_SOFTWARE=1; (setsid ${BIN:-target/debug/klats} >/tmp/w/run.log 2>&1 </dev/null &); sleep 3.5; }
