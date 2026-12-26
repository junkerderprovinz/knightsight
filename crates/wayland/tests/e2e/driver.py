"""Starts a headless GNOME Shell with a text editor, runs the portal test against it, answers
the desktop's dialog the way a person would and checks that the typed line was saved.

tests/e2e/run.sh gives it a session bus and a runtime folder of its own.
"""

import json
import os
import subprocess
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, Gio, GLib  # noqa: E402

OUT = os.environ["E2E_OUT"]
REPO = os.environ["E2E_REPO"]
EDITOR = "org.gnome.TextEditor"
LINE = "A line typed through the portal."
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
started = []


def start(name, *args):
    log = open(os.path.join(OUT, name + ".log"), "w")
    p = subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT, cwd=REPO)
    started.append(p)
    return p


def wait_for(check, what, seconds=15):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        value = check()
        if value:
            return value
        time.sleep(0.1)
    raise AssertionError("timed out waiting for " + what)


def shell(code):
    ok, value = bus.call_sync("org.gnome.Shell", "/org/gnome/Shell", "org.gnome.Shell", "Eval",
                              GLib.Variant("(s)", (code,)), GLib.VariantType("(bs)"), Gio.DBusCallFlags.NONE,
                              10000, None).unpack()
    if not ok:
        raise AssertionError(f"the shell could not run {code}: {value}")
    return json.loads(value) if value else None


def shell_ready():
    try:
        return shell("globalThis.smoke !== undefined && smoke.ready()")
    except (AssertionError, GLib.Error):
        return False


def window(app):
    return next((w for w in shell("smoke.windows()") if w["app"] == app), None)


def tree(a):
    yield a
    try:
        n = a.get_child_count()
    except GLib.Error:
        return
    for i in range(n):
        child = a.get_child_at_index(i)
        if child is not None:
            yield from tree(child)


def find(root, roles, text, pressable=False):
    for a in tree(root):
        if a.get_role_name() in roles and text in (a.get_name() or ""):
            if not pressable or a.get_n_actions():
                return a
    return None


def portal():
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(i)
        if app is not None and app.get_name() == "xdg-desktop-portal-gnome":
            return app
    return None


def click(a):
    """Clicks the middle of a list row, which offers no action of its own."""
    top = a
    while top.get_role_name() != "frame":
        top = top.get_parent()
    fx, fy, _, _ = next(w for w in shell("smoke.windows()") if w["title"] == top.get_name())["frame"]
    r = a.get_extents(Atspi.CoordType.WINDOW)
    shell(f"smoke.click({fx + r.x + r.width // 2}, {fy + r.y + r.height // 2})")


def share_in_dialog(title):
    app = wait_for(portal, "the portal's dialog", 60)
    click(wait_for(lambda: find(app, ("list item",), title), "the editor in the dialog", 30))
    # GTK names the roles differently from one version to the next.
    remote = find(app, ("check box", "switch"), "Allow Remote Interaction", pressable=True)
    if not remote.get_state_set().contains(Atspi.StateType.CHECKED):
        remote.get_action_iface().do_action(0)
    time.sleep(0.5)
    find(app, ("push button", "button"), "Share", pressable=True).get_action_iface().do_action(0)


def screenshot(name):
    bus.call_sync("org.gnome.Shell.Screenshot", "/org/gnome/Shell/Screenshot", "org.gnome.Shell.Screenshot",
                  "ScreenshotArea", GLib.Variant("(iiiibs)", (0, 0, 1280, 800, False, os.path.join(OUT, name))),
                  GLib.VariantType("(bs)"), Gio.DBusCallFlags.NONE, 10000, None)


def main():
    Atspi.init()
    start("pipewire", "pipewire")
    start("wireplumber", "wireplumber")
    start("gnome-shell", "gnome-shell", "--headless", "--wayland", "--virtual-monitor", "1280x800")
    wait_for(shell_ready, "the shell and its helper", 90)

    notes = os.path.join(OUT, "notes.txt")
    with open(notes, "w") as f:
        f.write("Shopping list\n\nBread\nCheese\nApples\n")
    start("editor", "gnome-text-editor", "--standalone", "--ignore-session", notes)
    wait_for(lambda: shell("smoke.hideOverview()") and (window(EDITOR) or {}).get("mapped"), "the editor", 60)
    wait_for(lambda: shell(f"smoke.place('{EDITOR}', 10, 60, 520, 480)")[:2] == [10, 60], "the editor to move", 10)

    test = start("test", "cargo", "test", "--locked", "-p", "knightsight-wayland", "--test", "portal", "--",
                 "--ignored", "--nocapture")
    try:
        share_in_dialog(os.path.basename(notes))
        code = test.wait(timeout=120)
        screenshot("end.png")
        if code != 0:
            raise AssertionError(f"the portal test failed with {code}, see test.log")

        def saved():
            with open(notes) as f:
                return LINE in f.read()

        wait_for(saved, "the editor to save the typed line", 10)
        print("The line typed through the portal was saved.")
    finally:
        with open(os.path.join(OUT, "test.log")) as f:
            print(f.read())
        with open(os.path.join(OUT, "windows.json"), "w") as f:
            json.dump(shell("smoke.windows()"), f, indent=1)
        for p in reversed(started):
            p.kill()
            p.wait()


if __name__ == "__main__":
    try:
        main()
    except AssertionError as e:
        print(e, file=sys.stderr)
        sys.exit(1)
