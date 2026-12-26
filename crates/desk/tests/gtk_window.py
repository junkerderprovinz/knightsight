"""A GTK window with a few named controls for the accessibility test. It prints each press."""

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk  # noqa: E402

window = Gtk.Window(title="KnightSight controls test")
window.set_default_size(320, 200)
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, margin=12)
button = Gtk.Button(label="Press me")
button.connect("clicked", lambda _: print("pressed", flush=True))
box.add(button)
box.add(Gtk.Entry())
box.add(Gtk.CheckButton(label="Remember"))
box.add(Gtk.Label(label="A plain line"))
window.add(box)
window.connect("destroy", Gtk.main_quit)
window.show_all()
Gtk.main()
