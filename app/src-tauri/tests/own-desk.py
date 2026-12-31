"""Works the panel's own desk on Linux the way a person does: opens it, starts a program there the
way an assistant would, looks at it in the panel's window, clicks and types into it, hides it and
ends it.

Needs a session bus and an X server with a window manager:
python3 own-desk.py <the panel's program> <a folder for the pictures>
"""

import json
import os
import signal
import socket
import subprocess
import sys
import time

import gi

PORT = 47613
SHOWN = "KnightSight: Own desk"


def wait_for(check, what, seconds=30):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        value = check()
        if value:
            return value
        time.sleep(0.1)
    raise AssertionError("timed out waiting for " + what)


def window(notes):
    """The program on the desk. It writes down what reaches it."""
    gi.require_version("Gtk", "3.0")
    from gi.repository import Gtk

    def note(line):
        with open(notes, "a") as f:
            f.write(line + "\n")

    entry = Gtk.Entry()
    entry.connect("button-press-event", lambda _, event: note("click"))
    entry.connect("changed", lambda entry: note("text " + entry.get_text()))
    top = Gtk.Window(title="Notes")
    top.set_default_size(400, 300)
    top.add(entry)
    top.connect("destroy", Gtk.main_quit)
    top.show_all()
    note("up")
    Gtk.main()


def ask(**request):
    with socket.create_connection(("127.0.0.1", PORT), timeout=30) as s:
        s.sendall(json.dumps(request).encode() + b"\n")
        reply = json.loads(s.makefile().readline())
    assert reply["ok"], reply
    return reply


def tree(a):
    from gi.repository import GLib

    yield a
    try:
        children = [a.get_child_at_index(i) for i in range(a.get_child_count())]
    except GLib.Error:
        return
    for child in children:
        if child is not None:
            yield from tree(child)


def button(name):
    from gi.repository import Atspi, GLib

    for a in tree(Atspi.get_desktop(0)):
        try:
            if a.get_role_name() in ("push button", "button") and a.get_name() == name and a.get_n_actions():
                return a
        except GLib.Error:
            # The page took it away in the meantime.
            continue
    return None


def press(name):
    wait_for(lambda: button(name), "the button " + name).get_action_iface().do_action(0)


def xdo(*args):
    return subprocess.run(["xdotool", *map(str, args)], stdout=subprocess.PIPE, text=True).stdout.split()


def servers():
    """The X servers of the own desk, told from this one by their parent."""
    return subprocess.run(["pgrep", "-fa", "Xvfb.*-displayfd"], stdout=subprocess.PIPE, text=True).stdout.splitlines()


def main(program, pictures):
    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi

    os.makedirs(pictures, exist_ok=True)
    notes = os.path.join(os.path.abspath(pictures), "notes.txt")

    def picture(name):
        # The page paints a moment after its controls are there.
        time.sleep(1)
        subprocess.run(["import", "-window", "root", os.path.join(pictures, name + ".png")], check=True)

    def noted(line):
        try:
            with open(notes) as f:
                return line in f.read().splitlines()
        except FileNotFoundError:
            return False

    Atspi.init()
    before = servers()
    with open(os.path.join(pictures, "panel.log"), "w") as log:
        panel = subprocess.Popen([program], stdout=log, stderr=subprocess.STDOUT, start_new_session=True)

    def kill():
        # An AppImage runs the panel as a child of its own.
        try:
            os.killpg(panel.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass

    try:
        press("Open")
        wait_for(lambda: button("Show"), "the desk to open")
        picture("open")
        ask(cmd="start", program=sys.executable, args=[os.path.abspath(__file__), "--window", notes])
        wait_for(lambda: noted("up"), "the program on the desk")
        assert ask(cmd="look")["image"]

        press("Show")
        shown = wait_for(lambda: xdo("search", "--name", SHOWN), "the desk's window")[-1]
        wait_for(lambda: button("Hide"), "the panel to know")
        time.sleep(1)
        xdo("windowactivate", "--sync", shown)
        xdo("mousemove", "--window", shown, 200, 150, "click", 1)
        wait_for(lambda: noted("click"), "the click on the desk")
        xdo("type", "Hello")
        wait_for(lambda: noted("text Hello"), "the text on the desk")
        picture("shown")

        press("Hide")
        wait_for(lambda: button("Show") and not xdo("search", "--name", SHOWN), "the window to go")
        press("End")
        press("Really end it?")
        wait_for(lambda: button("Open"), "the desk to end")
        wait_for(lambda: servers() == before, "the desk's server to end")
        picture("ended")

        press("Open")
        wait_for(lambda: button("Show"), "the desk to open once more")
        kill()
        wait_for(lambda: servers() == before, "the desk to end with the panel")
    except AssertionError:
        picture("failed")
        for a in tree(Atspi.get_desktop(0)):
            print(a.get_role_name(), repr(a.get_name()))
        raise
    finally:
        kill()


if __name__ == "__main__":
    if sys.argv[1] == "--window":
        window(sys.argv[2])
    else:
        main(*sys.argv[1:])
