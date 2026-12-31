export DISPLAY=:99 NO_AT_BRIDGE=1 GSK_RENDERER=cairo LIBGL_ALWAYS_SOFTWARE=1 GDK_BACKEND=x11 QT_QPA_PLATFORM=xcb LANG=C.UTF-8
Xvfb :99 -screen 0 1280x900x24 -nolisten tcp >/tmp/xvfb.log 2>&1 &
sleep 1
openbox >/tmp/openbox.log 2>&1 &
sleep 1
. /opt/common.sh

start_app --ozone-platform=x11
S="$HOME/src dir"; mkdir -p "$S"
printf 1 > "$S/a b.txt"; printf 2 > "$S/žluťoučký kůň.txt"; printf 3 > "$S/100% hotovo %20.txt"
uris=$(python3 -c 'import pathlib,sys; print("\n".join(pathlib.Path(p).as_uri() for p in sys.argv[1:]))' "$S"/*)

echo "== Q1 plain mime names"; put plain "copy"; targets
echo "== Q1 osclipboard formats"; put os "copy"; targets
for t in text/uri-list x-special/gnome-copied-files application/x-kde-cutselection application/x-fdash-clipboard; do
    echo "-- $t: $(timeout 5 xclip -o -selection clipboard -t $t | od -c | head -3)"
done

for fm in nautilus dolphin; do
    for op in copy cut; do
        echo "== Q2/Q6 paste $op in $fm"
        rm -rf "$S" /tmp/dest; mkdir -p "$S" /tmp/dest
        printf 1 > "$S/a b.txt"; printf 2 > "$S/žluťoučký kůň.txt"; printf 3 > "$S/100% hotovo %20.txt"
        put os $op
        open_fm $fm /tmp/dest; keys ctrl+v; sleep 4; shot paste-$fm-$op
        echo "dest: $(ls -1 /tmp/dest | tr '\n' '|')"; echo "src: $(ls -1 "$S" | tr '\n' '|')"
        echo "clipboard after paste:"; targets; echo "  uri-list: $(timeout 3 xclip -o -selection clipboard -t text/uri-list 2>&1 | tr "\r\n" " |")"; echo "  kde-cut: $(timeout 3 xclip -o -selection clipboard -t application/x-kde-cutselection 2>&1)"; echo "  gnome-copied-files: $(timeout 3 xclip -o -selection clipboard -t x-special/gnome-copied-files 2>&1 | head -4 | tr '\n' '|')"
        close_fm $fm
    done
    for op in c x; do
        echo "== Q2 ctrl+$op in $fm, read by Electron"
        rm -rf "$S"; mkdir -p "$S"; printf 1 > "$S/a b.txt"; printf 2 > "$S/žluťoučký kůň.txt"; printf 3 > "$S/100% hotovo %20.txt"
        echo nothing | xclip -selection clipboard -i >/dev/null 2>&1
        open_fm $fm "$S"; [ $fm = nautilus ] && { xdotool mousemove --window $WIN 500 350 click 1; sleep 0.5; }; keys ctrl+a; sleep 0.5; keys ctrl+$op; sleep 2; shot copy-$fm-$op
        targets
        dump
        echo "== Q3 after $fm ended"; close_fm $fm; targets
    done
done

echo "== Q3 after the Electron owner ended"
put os copy; kill $APP; sleep 2; targets
