# Questions 1, 2, 3 and 6 on X11: an own Xvfb, Electron as the owner, Nautilus and Dolphin as the other programs.
. /opt/safety.sh
exec dbus-run-session -- bash /opt/x11-inner.sh 2>/tmp/noise.log
