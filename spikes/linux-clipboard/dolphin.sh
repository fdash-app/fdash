# Question 2, one detail: what Electron gets of Dolphin's copy, key by key.
. /opt/safety.sh
exec dbus-run-session -- bash -c '
export DISPLAY=:99 NO_AT_BRIDGE=1 QT_QPA_PLATFORM=xcb LANG=C.UTF-8
Xvfb :99 -screen 0 1280x900x24 -nolisten tcp >/tmp/xvfb.log 2>&1 & sleep 1; openbox >/dev/null 2>&1 & sleep 1
. /opt/common.sh
start_app --ozone-platform=x11
S="$HOME/src dir"; mkdir -p "$S"; printf 1 > "$S/a b.txt"; printf 3 > "$S/100% hotovo %20.txt"; printf 2 > "$S/žluťoučký kůň.txt"
open_fm dolphin "$S"; keys ctrl+a; sleep 0.5; keys ctrl+c; sleep 2
echo "xclip uri-list: $(xclip -o -selection clipboard -t text/uri-list | od -c | head -4)"
for f in text/uri-list "electron application/osclipboard;format=\"text/uri-list\"" "electron application/osclipboard;format=\"application/x-kde4-urilist\""; do
  api read "{\"formats\":[$(python3 -c "import json,sys;print(json.dumps(sys.argv[1]))" "$f")]}" | python3 -c "import json,sys; print(json.load(sys.stdin)[\"data\"])" | cut -c1-300
done
api readmore "{}"; echo
' 2>/tmp/noise.log
