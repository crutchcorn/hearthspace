"""Real Wayland client recording button phases and a right-click context menu."""

import json
import sys
from pathlib import Path

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, GLib, Gtk

GLib.set_prgname("hearthspace-touchpad-click")
state_path = Path(sys.argv[1])
events = []
scrolls = []
window = Gtk.Window(title="Touchpad click fixture")
window.set_default_size(500, 350)
area = Gtk.EventBox()
label = Gtk.Label(label="Click with one, two, or three fingers")
area.add(label)
area.add_events(Gdk.EventMask.BUTTON_PRESS_MASK | Gdk.EventMask.BUTTON_RELEASE_MASK)
area.add_events(Gdk.EventMask.SCROLL_MASK | Gdk.EventMask.SMOOTH_SCROLL_MASK)
window.add(area)
menu = Gtk.Menu()
menu.append(Gtk.MenuItem(label="Touchpad context menu"))
menu.show_all()


def save(*_):
    temporary = state_path.with_suffix(".tmp")
    temporary.write_text(
        json.dumps({"events": events, "scrolls": scrolls, "menu": menu.get_mapped()})
    )
    temporary.replace(state_path)


def button(_area, event):
    if event.type not in (Gdk.EventType.BUTTON_PRESS, Gdk.EventType.BUTTON_RELEASE):
        return False
    pressed = event.type == Gdk.EventType.BUTTON_PRESS
    events.append({"button": event.button, "pressed": pressed})
    label.set_text(f"Button {event.button}: {'pressed' if pressed else 'released'}")
    if event.button == 3 and not pressed:
        menu.popup_at_pointer(event)
    save()
    return True


def scroll(_area, event):
    if event.direction == Gdk.ScrollDirection.SMOOTH:
        _, dx, dy = event.get_scroll_deltas()
    else:
        dx = 0
        dy = -1 if event.direction == Gdk.ScrollDirection.UP else 1
    if dx or dy:
        scrolls.append({"x": dx, "y": dy})
        label.set_text(f"Scroll: {dy:g}")
        save()
    return True


area.connect("button-press-event", button)
area.connect("button-release-event", button)
area.connect("scroll-event", scroll)
menu.connect("map", save)
menu.connect("unmap", save)
window.connect("destroy", Gtk.main_quit)
window.show_all()
save()
Gtk.main()
