# Sourced first by every trial script: refuse to run where a clipboard of the host could be reached.
bad=0
for v in DISPLAY WAYLAND_DISPLAY XDG_RUNTIME_DIR PULSE_SERVER DBUS_SESSION_BUS_ADDRESS; do
    [ -n "${!v:-}" ] && { echo "REFUSE: $v is set"; bad=1; }
done
for p in /tmp/.X11-unix/X* /mnt/wslg /mnt/c /mnt/d /var/run/docker.sock /run/user/*/wayland-*; do
    [ -e "$p" ] && { echo "REFUSE: $p exists"; bad=1; }
done
ifs=$(ls /sys/class/net | tr '\n' ' ')
[ "$ifs" = "lo " ] || { echo "REFUSE: network interfaces: $ifs"; bad=1; }
[ "$bad" = 0 ] || exit 9
echo "safety: no display, socket, host mount or network of the host"
export XDG_RUNTIME_DIR=/tmp/run-trial
mkdir -p -m 700 "$XDG_RUNTIME_DIR"
