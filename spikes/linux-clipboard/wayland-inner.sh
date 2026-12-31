export NO_AT_BRIDGE=1 LANG=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1
. /opt/common.sh
globals() { wayland-info 2>/dev/null | grep -oE "interface: '[a-z0-9_]*(data_control|data_device_manager|data_offer|primary_selection)[a-z0-9_]*', +version: +[0-9]+" | tr -s ' ' | sed 's/^/  /'; }
wait_socket() { for _ in $(seq 40); do [ -S "$XDG_RUNTIME_DIR/$1" ] && return; sleep 0.5; done; echo "no socket $1"; return 1; }
paste_types() { echo "  wl-paste types: $(timeout 4 wl-paste -l 2>&1 | tr '\n' ' ')"; }
uris="file:///home/trial/a%20b.txt"

echo "== control for Q2 on X11: a source with text/uri-list alone"
Xvfb :99 -screen 0 800x600x24 -nolisten tcp >/tmp/xvfb.log 2>&1 & X=$!; sleep 1
DISPLAY=:99 start_app --ozone-platform=x11
printf '%s\r\n' "$uris" | DISPLAY=:99 xclip -selection clipboard -t text/uri-list -i >/dev/null 2>&1; sleep 1
api read '{"formats":["text/uri-list"]}'; echo
kill $APP $X; wait $APP $X 2>/dev/null

echo "== sway (wlroots)"
printf 'xwayland disable\n' > /tmp/sway.conf
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman sway -c /tmp/sway.conf >/tmp/sway.log 2>&1 & C=$!
wait_socket wayland-1; export WAYLAND_DISPLAY=wayland-1; globals
echo "- windowless helper (wl-copy, data-control)"
printf '%s\r\n' "$uris" | wl-copy -t text/uri-list; sleep 1; paste_types; wl-copy --clear
start_app --ozone-platform=wayland
echo "- Electron without any window: $(api write '{"formats":{"application/x-fdash-clipboard":"no-window"},"plain":false}')"; sleep 1; paste_types
api show '{}' >/dev/null; sleep 3
echo "- Electron with a focused window, no key pressed: $(api write "{\"formats\":{\"text/uri-list\":\"$uris\",\"x-special/gnome-copied-files\":\"copy\\n$uris\"},\"plain\":false}")"; sleep 1; paste_types
wl-copy --clear; sleep 0.5
api arm "{\"formats\":{\"text/uri-list\":\"$uris\",\"x-special/gnome-copied-files\":\"cut\\n$uris\",\"application/x-kde-cutselection\":\"1\"},\"plain\":false}" >/dev/null
wtype -M ctrl -k c -m ctrl; sleep 2
echo "- Electron, on a real Ctrl+C (virtual keyboard):"; paste_types
echo "  gnome: $(timeout 4 wl-paste -n -t x-special/gnome-copied-files 2>&1 | tr '\n' '|')"
kill $APP; wait $APP 2>/dev/null; sleep 1
echo "- after Electron ended:"; paste_types
kill $C; wait $C 2>/dev/null; unset WAYLAND_DISPLAY; rm -f "$XDG_RUNTIME_DIR"/wayland-*

for compositor in mutter kwin; do
    echo "== $compositor"
    case $compositor in
        mutter) mutter --headless --virtual-monitor 1280x800 --wayland-display wayland-7 >/tmp/c.log 2>&1 & C=$! ;;
        kwin) cp /usr/bin/kwin_wayland /tmp/kwin_wayland; /tmp/kwin_wayland --virtual --socket wayland-7 >/tmp/c.log 2>&1 & C=$! ;;
    esac
    wait_socket wayland-7 || { tail -5 /tmp/c.log; continue; }
    sleep 2; export WAYLAND_DISPLAY=wayland-7; globals
    echo "- windowless helper (wl-copy)"
    printf '%s' "$uris" | timeout 8 wl-copy -t text/uri-list; echo "  wl-copy exit $?"; paste_types
    LOG=/tmp/owner.log start_app --ozone-platform=wayland
    api show '{}' >/dev/null; sleep 3
    echo "- Electron with a window, no key pressed: $(api write "{\"formats\":{\"x-special/gnome-copied-files\":\"copy\\n$uris\",\"application/x-fdash-clipboard\":\"mine\"},\"plain\":false}")"
    OWNER=$APP
    XDG_CONFIG_HOME=/tmp/second-$compositor PORT=8124 start_app --ozone-platform=wayland
    PORT=8124 api show '{}' >/dev/null; sleep 3
    echo "- read by a second, focused Electron: $(PORT=8124 api read '{"formats":["x-special/gnome-copied-files","application/x-fdash-clipboard"]}')"
    if [ $compositor = mutter ]; then
        kill $APP; wait $APP 2>/dev/null; APP=$OWNER; sleep 2
        api arm "{\"formats\":{\"x-special/gnome-copied-files\":\"copy\\n$uris\",\"application/x-fdash-clipboard\":\"mine\"},\"plain\":false}" >/dev/null
        python3 /opt/mutterkey.py 2>&1 | tail -3; sleep 2
        echo "- after an injected Ctrl+C, the owner saw: $(grep -E "^(key|written)" /tmp/owner.log | tr "\n" ",")"
        XDG_CONFIG_HOME=/tmp/third PORT=8124 start_app --ozone-platform=wayland
        PORT=8124 api show "{}" >/dev/null; sleep 3
        echo "- read by a second, focused Electron: $(PORT=8124 api read "{\"formats\":[\"x-special/gnome-copied-files\",\"application/x-fdash-clipboard\"]}")"
    fi
    kill $APP $OWNER 2>/dev/null; wait $APP $OWNER 2>/dev/null
    kill $C; wait $C 2>/dev/null; unset WAYLAND_DISPLAY; rm -f "$XDG_RUNTIME_DIR"/wayland-*
done
