# Shared by the trials: the Electron owner and the two file managers.
start_app() {
    /opt/electron/electron --no-sandbox --disable-gpu "$@" /opt/app >"${LOG:-/tmp/electron.log}" 2>&1 &
    APP=$!
    for _ in $(seq 60); do grep -q ready "${LOG:-/tmp/electron.log}" && return; sleep 0.5; done
    echo "electron did not start"; cat "${LOG:-/tmp/electron.log}"; exit 1
}
api() { curl -sS --max-time 15 -d "$2" http://127.0.0.1:${PORT:-8123}/$1; }
# put plain|os copy|cut, of the files in $uris
put() {
    api write "$(python3 - "$1" "$2" "$uris" <<'PY'
import json, sys
mode, op, uris = sys.argv[1], sys.argv[2], sys.argv[3].split("\n")
formats = {"text/uri-list": "\r\n".join(uris) + "\r\n",
           "x-special/gnome-copied-files": "\n".join([op, *uris]),
           "application/x-fdash-clipboard": '{"run":"trial"}'}
if op == "cut":
    formats["application/x-kde-cutselection"] = "1"
print(json.dumps({"formats": formats, "plain": mode == "plain"}))
PY
)"; echo
}
targets() { echo "targets: $(timeout 5 xclip -o -selection clipboard -t TARGETS 2>&1 | tr '\n' ' ')"; }
open_fm() {
    case $1 in
        nautilus) nautilus --new-window "$2" >/tmp/$1.log 2>&1 & class=nautilus ;;
        dolphin) dolphin --new-window "$2" >/tmp/$1.log 2>&1 & class=dolphin ;;
    esac
    FM=$!
    for _ in $(seq 40); do WIN=$(xdotool search --onlyvisible --class $class 2>/dev/null | tail -1); [ -n "$WIN" ] && break; sleep 0.5; done
    sleep 4
    [ -n "$WIN" ] || { echo "no window of $1"; tail -5 /tmp/$1.log; return 1; }
    xdotool windowactivate --sync $WIN 2>/dev/null
}
keys() { xdotool key --clearmodifiers "$@"; }
close_fm() { [ "$1" = nautilus ] && nautilus -q 2>/dev/null; kill $FM 2>/dev/null; sleep 2; }
shot() { import -window root /tmp/shot-$1.png 2>/dev/null; }
# What another program offers, as Electron reads it.
dump() {
    api read '{"formats":["text/uri-list","x-special/gnome-copied-files","application/x-kde-cutselection"]}' |
        python3 -c 'import json,sys
for k,v in json.load(sys.stdin)["data"].items(): print("  electron reads", k, "=", repr(v[:400]))'
}
