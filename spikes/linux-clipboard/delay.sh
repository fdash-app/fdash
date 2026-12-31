# Question 4, one detail: does the clipboard still take a write made some seconds after the key press?
. /opt/safety.sh
exec dbus-run-session -- bash -c '
export NO_AT_BRIDGE=1 LANG=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 DELAY=4000
. /opt/common.sh; mkdir -m 1777 /tmp/.X11-unix
body="{\"formats\":{\"x-special/gnome-copied-files\":\"copy\\nfile:///x\"},\"plain\":false}"
printf "xwayland disable\n" > /tmp/sway.conf
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman sway -c /tmp/sway.conf >/tmp/sway.log 2>&1 & C=$!; sleep 3
export WAYLAND_DISPLAY=wayland-1
start_app --ozone-platform=wayland; api show "{}" >/dev/null; sleep 3
api arm "$body" >/dev/null; wtype -M ctrl -k c -m ctrl; sleep 6
echo "sway, written 4 s after Ctrl+C: $(timeout 4 wl-paste -l 2>&1 | tr "\n" " ")"
kill $APP $C; wait $APP $C 2>/dev/null; rm -f $XDG_RUNTIME_DIR/wayland-*; unset WAYLAND_DISPLAY
mutter --headless --virtual-monitor 1280x800 --wayland-display wayland-7 >/tmp/c.log 2>&1 & C=$!; for _ in $(seq 40); do [ -S $XDG_RUNTIME_DIR/wayland-7 ] && break; sleep 0.5; done; sleep 2; [ -S $XDG_RUNTIME_DIR/wayland-7 ] || tail -4 /tmp/c.log
export WAYLAND_DISPLAY=wayland-7
LOG=/tmp/owner.log start_app --ozone-platform=wayland; OWNER=$APP; api show "{}" >/dev/null; sleep 3
api arm "$body" >/dev/null; python3 /opt/mutterkey.py; sleep 6
XDG_CONFIG_HOME=/tmp/second DELAY=0 PORT=8124 start_app --ozone-platform=wayland; PORT=8124 api show "{}" >/dev/null; sleep 3
echo "mutter, written 4 s after Ctrl+C: $(PORT=8124 api read "{\"formats\":[\"x-special/gnome-copied-files\"]}")"
kill $APP $OWNER $C
' 2>/tmp/noise.log
