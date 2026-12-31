export DISPLAY=:99 NO_AT_BRIDGE=1 GSK_RENDERER=cairo GDK_BACKEND=x11 QT_QPA_PLATFORM=xcb LANG=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1
Xvfb :99 -screen 0 1280x900x24 -nolisten tcp >/tmp/xvfb.log 2>&1 & sleep 1
openbox >/dev/null 2>&1 & sleep 1
. /opt/common.sh
start_app --ozone-platform=x11
M="$XDG_RUNTIME_DIR/fdash-clipboard/1"; mkdir -p -m 700 "$M"
mounted() { grep -c fdash-trial /proc/mounts; }
start_fuse() { trial-fuse "$M" $1 >/tmp/fuse.log 2>&1 & F=$!; sleep 1; }

echo "== needs: $(ldd /usr/local/bin/trial-fuse | grep -ci fuse) libfuse linked; fusermount3 is $(command -v fusermount3) $(stat -c %A $(command -v fusermount3))"
echo "== (without fusermount3: see nofusermount.sh)"
start_fuse
echo "== mounted: $(mounted), $(ls -l "$M" | tail -1)"
uris=$(python3 -c 'import pathlib,sys; print(pathlib.Path(sys.argv[1]).as_uri())' "$M/zpráva 100% z archivu.txt")
for fm in nautilus dolphin; do
    rm -rf /tmp/dest; mkdir /tmp/dest; : >/tmp/fuse.log.mark; before=$(wc -l </tmp/fuse.log)
    put os copy >/dev/null; sleep 2
    echo "== $fm: reads before the paste: $(( $(wc -l </tmp/fuse.log) - before ))"
    open_fm $fm /tmp/dest; keys ctrl+v; sleep 5; close_fm $fm
    echo "  dest: $(ls -l /tmp/dest | tail -1)"
    python3 -c 'import os; d=open("/tmp/dest/"+os.listdir("/tmp/dest")[0],"rb").read(); print("  content ok:", d==bytes(97+i%26 for i in range(5*1024*1024)))'
    echo "  reads: $(( $(wc -l </tmp/fuse.log) - before )) from pids $(tail -n +$((before+1)) /tmp/fuse.log | grep -o 'pid=[0-9]*' | sort -u | tr '\n' ' ')"
done

echo "== killed with SIGKILL"; kill -9 $F; sleep 1
echo "  mounts left: $(mounted); ls: $(ls "$M" 2>&1)"
echo "  mount over it: $(timeout 5 trial-fuse "$M" 2>&1 | head -2)"
fusermount3 -u "$M"; echo "  after fusermount3 -u: exit $?, mounts $(mounted), folder: $(ls -A "$M" | wc -l) entries"
start_fuse; echo "== SIGTERM"; kill $F; sleep 1; echo "  mounts left: $(mounted)"; fusermount3 -u "$M" 2>/dev/null
start_fuse auto; echo "== with AutoUnmount: mounted $(mounted); $(head -3 /tmp/fuse.log)"; kill -9 $F 2>/dev/null; sleep 2; echo "  mounts left after SIGKILL: $(mounted)"
echo "== who brings fuse3 on Ubuntu"
for p in xdg-desktop-portal ubuntu-desktop-minimal; do echo "  $p: $(apt-cache depends $p | grep -E 'fuse3|xdg-desktop-portal|gnome-shell$' | tr -s ' ' | tr '\n' ';')"; done
kill $APP
