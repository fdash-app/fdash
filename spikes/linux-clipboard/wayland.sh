# Questions 1b and 4: which compositors let whom set the clipboard. All headless, inside the container.
. /opt/safety.sh
exec dbus-run-session -- bash /opt/wayland-inner.sh 2>/tmp/noise.log
