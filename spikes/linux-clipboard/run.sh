# Run in WSL: one trial script in a container that sees nothing of the host. Usage: run.sh x11.sh|wayland.sh|fusetrial.sh|nofusermount.sh
set -u
extra=""
case "$1" in fusetrial.sh | nofusermount.sh) extra="--device /dev/fuse --cap-add SYS_ADMIN --security-opt apparmor=unconfined" ;; esac
[ "$1" = nofusermount.sh ] && extra="$extra --user root"
# shellcheck disable=SC2086
timeout 900 docker run --init --rm --name fdash-clip-trial --network none --shm-size 512m $extra fdash-clip-trial bash "/opt/$1"
