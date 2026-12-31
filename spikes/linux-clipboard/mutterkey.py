# Types Ctrl+C into mutter through its RemoteDesktop interface (the only input a headless mutter has).
import time
from gi.repository import Gio, GLib

bus = Gio.bus_get_sync(Gio.BusType.SESSION)


def call(path, interface, method, arguments=None):
    return bus.call_sync("org.gnome.Mutter.RemoteDesktop", path, interface, method, arguments, None, 0, 5000, None)


session = call("/org/gnome/Mutter/RemoteDesktop", "org.gnome.Mutter.RemoteDesktop", "CreateSession").unpack()[0]
name = "org.gnome.Mutter.RemoteDesktop.Session"
call(session, name, "Start")
time.sleep(1)
# The first key only brings the virtual keyboard into being and may be lost.
for code, down in ((42, True), (42, False)):
    call(session, name, "NotifyKeyboardKeycode", GLib.Variant("(ub)", (code, down)))
time.sleep(2)
for code, down in ((29, True), (46, True), (46, False), (29, False)):
    call(session, name, "NotifyKeyboardKeycode", GLib.Variant("(ub)", (code, down)))
    time.sleep(0.1)
time.sleep(1)
