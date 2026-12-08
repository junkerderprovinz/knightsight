"""The pinboard: notes on spots of the share, listed and edited in a column beside their marks.

KnightSight can't draw over other apps on Wayland, so there the marks go on a still picture of
the share in a window of its own. On X11 they lie on the share itself, see overlay.py.
"""

import copy
import math
import os
import time

import cairo
from gi.repository import Gdk, Gio, GLib, Gtk, Pango

from . import glyphs, marks, notes, picture, say, theme
from .protocol import Refused
from .widgets import bar_button, button

BAR, GAP, SIDE = 40, 16, 340
# Room left on the screen for the taskbar, the window's own edges and the like.
CHROME = 120
FLASH_S = 0.9
# Long enough for the desktop to show the share again without the pinboard over it.
STEP_AWAY_MS = 300


def config_folder():
    return os.path.join(GLib.get_user_config_dir(), "knightsight")


class Column(Gtk.Box):
    """The list of notes and the editor, and what a press on the share does to them. view is
    the pinboard window, which shows the marks."""

    def __init__(self, panel, view):
        super().__init__(orientation=Gtk.Orientation.VERTICAL, spacing=GAP, width_request=SIDE)
        self.panel, self.view, self.board = panel, view, panel.board
        self.author = notes.load_author(config_folder())
        self.hot = None
        self.open = None
        self.draft = None
        # The share as it looked when the new note in the editor was begun, or None.
        self.shot = None
        self.marks_changed = False
        self.pen = False
        # The stroke the pen draws while the button is held.
        self.ink = None
        self.width = notes.load_pen_width(config_folder())
        self.flash_note = None
        self.flash_start = 0.0
        self.flash_timer = 0
        self.count = Gtk.Label(css_classes=["count"])
        self.pen_button = button("pen", say.PEN, -1, 28)
        self.pen_button.get_child().append(Gtk.Label(label="S", css_classes=["chip"]))
        self.pen_button.set_tooltip_text(say.PEN_TIP)
        self.pen_button.connect("clicked", lambda _b: self.choose_pen())
        self.widths = self.widths_menu()
        self.append(self.list_card())
        self.append(self.editor_card())

    def widths_menu(self):
        """The pen's width on a slider from 1 to 24 px with a sample line drawn in it, standing
        above the pen while it is in hand. The width picked is kept across starts."""
        menu = Gtk.Popover(autohide=False, has_arrow=False, position=Gtk.PositionType.TOP, css_classes=["widths"])
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6, width_request=204, tooltip_text=say.PEN_WIDTH)
        self.sample = Gtk.DrawingArea(content_width=184, content_height=44, halign=Gtk.Align.CENTER)
        self.sample.set_draw_func(self.draw_sample)
        self.slider = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, notes.PEN_MIN, notes.PEN_MAX, 1)
        self.slider.set_draw_value(False)
        self.slider.set_round_digits(0)
        self.slider.set_hexpand(True)
        self.slider.set_value(self.width)
        self.slider.connect("value-changed", lambda s: self.set_width(s.get_value()))
        self.width_label = Gtk.Label(label=say.pixels(self.width), xalign=1, width_chars=5, css_classes=["px"])
        row = Gtk.Box(spacing=12, height_request=32)
        row.append(self.slider)
        row.append(self.width_label)
        box.append(self.sample)
        box.append(row)
        # One notch of the wheel is one pixel, wherever it turns over the card.
        wheel = Gtk.EventControllerScroll(flags=Gtk.EventControllerScrollFlags.VERTICAL
                                          | Gtk.EventControllerScrollFlags.DISCRETE,
                                          propagation_phase=Gtk.PropagationPhase.CAPTURE)
        wheel.connect("scroll", lambda _c, _dx, dy: self.step_width(-1 if dy > 0 else 1) if dy else False)
        box.add_controller(wheel)
        menu.set_child(box)
        menu.set_parent(self.pen_button)
        return menu

    def draw_sample(self, _area, ctx, width, height):
        # The web pinboard's sample curve.
        ctx.translate((width - 184) / 2, (height - 44) / 2)
        ctx.move_to(14, 30)
        ctx.curve_to(40, 8, 62, 8, 84, 22)
        ctx.curve_to(106, 36, 130, 36, 170, 14)
        ctx.set_source_rgb(*theme.rgb(notes.PEN_COLOUR))
        ctx.set_line_width(self.width)
        ctx.set_line_cap(cairo.LINE_CAP_ROUND)
        ctx.set_line_join(cairo.LINE_JOIN_ROUND)
        ctx.stroke()

    def set_width(self, value):
        width = notes.fit_width(value)
        if width == self.width:
            return
        self.width = width
        self.slider.set_value(width)
        self.width_label.set_label(say.pixels(width))
        self.sample.queue_draw()
        # Remembering the width is a convenience, which must not cost the drawing itself.
        try:
            notes.save_pen_width(config_folder(), width)
        except OSError:
            pass

    def step_width(self, step):
        self.set_width(self.width + step)
        return True

    def choose_pen(self, on=None):
        """Takes the pen in hand or puts it down, the other way round for None."""
        self.pen_up()
        self.pen = not self.pen if on is None else on
        if self.pen:
            self.pen_button.add_css_class("lit")
            self.widths.popup()
        else:
            self.pen_button.remove_css_class("lit")
            self.widths.popdown()

    def closing(self):
        """GTK wants the pen button's menu taken off it before the window goes."""
        self.widths.popdown()
        self.widths.unparent()

    def list_card(self):
        card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12, css_classes=["card"], vexpand=True)
        self.empty = Gtk.Label(label=say.EMPTY_BOARD, wrap=True, xalign=0, max_width_chars=32,
                               css_classes=["muted"], vexpand=True, valign=Gtk.Align.START)
        self.list = Gtk.ListBox(selection_mode=Gtk.SelectionMode.NONE)
        self.list.connect("row-activated", lambda _l, row: self.go_there(row.note))
        scroller = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER, vexpand=True, min_content_height=120)
        scroller.set_child(self.list)
        self.scroller = scroller
        footer = Gtk.Box(spacing=8, homogeneous=True)
        save = button(None, say.SAVE_FILE, -1, 36)
        save.connect("clicked", lambda _b: self.save_file())
        self.done_button = button(None, say.DONE, -1, 36, "primary")
        self.done_button.connect("clicked", lambda _b: self.done())
        footer.append(save)
        footer.append(self.done_button)
        card.append(self.empty)
        card.append(scroller)
        card.append(footer)
        return card

    def editor_card(self):
        self.editor = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12, css_classes=["card"], visible=False)
        head = Gtk.Box(spacing=8)
        self.editor_title = Gtk.Label(css_classes=["heading"], xalign=0, hexpand=True)
        close = button("close", "", 28, 28, "round")
        close.set_tooltip_text(say.CLOSE)
        close.connect("clicked", lambda _b: self.close_editor())
        head.append(self.editor_title)
        head.append(close)
        self.where = Gtk.Label(wrap=True, xalign=0, css_classes=["muted"])

        self.text = Gtk.TextView(wrap_mode=Gtk.WrapMode.WORD_CHAR, accepts_tab=False)
        self.text.get_buffer().connect("changed", lambda _b: self.text_changed())
        scroller = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER, min_content_height=96)
        scroller.set_child(self.text)
        field = Gtk.Overlay(css_classes=["field"])
        field.set_child(scroller)
        self.placeholder = Gtk.Label(label=say.NOTE_PLACEHOLDER, wrap=True, xalign=0, halign=Gtk.Align.FILL,
                                     valign=Gtk.Align.START, can_target=False, css_classes=["placeholder"])
        field.add_overlay(self.placeholder)
        self.author_entry = Gtk.Entry(placeholder_text=say.AUTHOR_PLACEHOLDER)
        hint = Gtk.Label(label=say.MORE_SPOTS, wrap=True, xalign=0, css_classes=["muted"])

        actions = Gtk.Box(spacing=8)
        self.delete_button = button(None, say.DELETE, 112, 36)
        self.delete_button.connect("clicked", lambda _b: self.delete())
        self.back_button = button(None, say.STROKE_BACK, -1, 36)
        self.back_button.connect("clicked", lambda _b: self.stroke_back())
        self.save_button = button(None, say.SAVE, 112, 36, "primary")
        self.save_button.connect("clicked", lambda _b: self.save())
        actions.append(self.delete_button)
        actions.append(Gtk.Box(hexpand=True))
        actions.append(self.back_button)
        actions.append(self.save_button)

        for part in (head, self.where, field, self.author_entry, hint, actions):
            self.editor.append(part)
        # Ahead of the text field, which would take Return and Escape for itself.
        keys = Gtk.ShortcutController(propagation_phase=Gtk.PropagationPhase.CAPTURE)
        for trigger, action in (("<Control>Return", self.save), ("Escape", self.close_editor)):
            keys.add_shortcut(Gtk.Shortcut(trigger=Gtk.ShortcutTrigger.parse_string(trigger),
                                           action=Gtk.CallbackAction.new(lambda *_, act=action: act() or True)))
        keys.add_shortcut(Gtk.Shortcut(trigger=Gtk.ShortcutTrigger.parse_string("<Control>z"),
                                       action=Gtk.CallbackAction.new(lambda *_: self.undo_stroke())))
        self.editor.add_controller(keys)
        return self.editor

    def marked(self):
        """The notes whose marks take presses, the one in the editor with its unsaved changes."""
        shown = [n for n in self.board.notes if n is not self.open]
        return shown + [self.draft] if self.draft is not None else shown

    def paint(self, ctx, fit):
        for note in self.board.notes:
            if note is not self.open:
                marks.draw(ctx, note, fit, 3 if note is self.hot else 2)
        if self.draft is not None:
            marks.draw(ctx, self.draft, fit, 3)
        if self.flash_note is not None:
            marks.flash(ctx, self.flash_note, fit, min(1, (time.monotonic() - self.flash_start) / FLASH_S))

    def press(self, fit, start, end, shift):
        done = notes.gesture(self.marked(), self.draft, fit, start, end, *self.view.size(), shift)
        if done is None:
            return
        action, value = done
        if action == "edit":
            self.edit(value)
        elif action == "new":
            self.new_note(value)
        elif action == "add":
            self.draft.marks.append(value)
            self.changed()
        else:
            self.draft.marks = [m for m in self.draft.marks if m is not value]
            self.changed()

    def pen_down(self, fit, at, shift):
        """A press with the pen: a stroke into the open note's drawing or a new one, or the
        note whose badge it hit. Unsaved changes get the focus back instead."""
        width, height = self.view.size()
        done = notes.pen(self.marked(), self.draft, fit, at, width, height, shift, self.dirty())
        if done is None:
            if self.editor.get_visible():
                self.text.grab_focus()
            return
        action, drawing = done
        if action == "edit":
            self.edit(drawing)
            return
        if action == "add":
            self.draft.marks.append(drawing)
        elif action == "new":
            self.begin(drawing)
        self.ink = notes.Stroke(self.width, [fit.to_share(*at, width, height)])
        drawing.strokes.append(self.ink)
        self.view.redraw(self.draft)

    def pen_move(self, fit, at):
        if self.ink is not None and notes.extend(self.ink, fit, *at, *self.view.size()):
            self.view.redraw(self.draft)

    def pen_up(self):
        """Ends the stroke. The card of a new drawing opens on release, once there is a drawing
        to write about."""
        if self.ink is None:
            return
        self.ink = None
        if self.editor.get_visible():
            self.changed()
        else:
            self.show_editor(say.NEW_NOTE)

    def dirty(self):
        return self.marks_changed or self.typed() != (self.open.text if self.open else "")

    def changed(self):
        """After the marks of the open note changed: the card says so and gets the focus back."""
        self.marks_changed = True
        self.reflect()
        self.text.grab_focus()
        self.view.redraw()

    def reflect(self):
        """A note with a drawing offers to take its last stroke back, and waits with Save while
        the drawing is empty."""
        drawings = [m for m in self.draft.marks if m.drawing]
        self.where.set_label(notes.describe(self.draft.marks))
        self.back_button.set_visible(bool(drawings))
        self.back_button.set_sensitive(any(m.strokes for m in drawings))
        self.text_changed()

    def stroke_back(self):
        if notes.stroke_back(self.draft.marks):
            self.changed()

    def undo_stroke(self):
        """Ctrl+Z in an empty note takes back the last stroke, as there is no text to take back."""
        if not self.text.has_focus() or self.text.get_buffer().get_char_count():
            return False
        if not self.back_button.get_visible() or not self.back_button.get_sensitive():
            return False
        self.stroke_back()
        return True

    def hover(self, fit, x, y):
        """Lights the note under a point of the view, or none when x is None. True when that changed."""
        found = None if x is None else notes.hit(self.marked(), fit, x, y, not self.pen)
        hot = None if found is None else found[0]
        if hot is self.hot:
            return False
        changed = [n for n in (self.hot, hot) if n is not None]
        self.hot = hot
        self.view.redraw(*changed)
        return True

    def begin(self, mark):
        """A new note on mark. The window may show another screen by the time the notes go out,
        so the note keeps the share as it looks when begun."""
        self.close_editor()
        self.draft = notes.Note(self.board.next, "", self.author, [mark])
        self.shot = self.view.snapshot()

    def new_note(self, mark):
        self.begin(mark)
        self.show_editor(say.NEW_NOTE)

    def edit(self, note):
        """Opens note on a copy, so its marks and strokes change only when it is saved."""
        self.open = note
        self.draft = notes.Note(note.number, note.text, note.author, copy.deepcopy(note.marks))
        self.show_editor(say.note_title(note.number))

    def show_editor(self, title):
        d = self.draft
        self.editor_title.set_label(title)
        self.marks_changed = False
        self.text.get_buffer().set_text(d.text)
        self.reflect()
        self.author_entry.set_text(d.author)
        self.delete_button.set_visible(self.open is not None)
        self.editor.set_visible(True)
        self.text.grab_focus()
        self.view.redraw()

    def close_editor(self):
        self.open = self.draft = self.ink = self.shot = None
        self.marks_changed = False
        self.editor.set_visible(False)
        self.view.redraw()

    def typed(self):
        buffer = self.text.get_buffer()
        return buffer.get_text(buffer.get_start_iter(), buffer.get_end_iter(), False).strip()

    def text_changed(self):
        self.placeholder.set_visible(not self.text.get_buffer().get_char_count())
        self.save_button.set_sensitive(self.ready())

    def ready(self):
        return bool(self.typed()) and notes.inked(self.draft.marks)

    def save(self):
        if not self.ready():
            return
        text = self.typed()
        author = self.author_entry.get_text().strip()
        if author != self.author:
            self.author = author
            # Remembering the name is a convenience, which must not cost the note itself.
            try:
                notes.save_author(config_folder(), author)
            except OSError:
                pass
        if self.open is not None:
            self.board.update(self.open, text, author, self.draft.marks)
        else:
            self.board.add(text, author, self.draft.marks, None if self.shot is None else picture.png(self.shot))
        self.close_editor()
        self.show_notes()

    def delete(self):
        self.board.remove(self.open)
        self.close_editor()
        self.show_notes()

    def show_notes(self):
        # ListBox.remove_all needs GTK 4.12.
        while self.list.get_first_child() is not None:
            self.list.remove(self.list.get_first_child())
        for note in self.board.notes:
            self.list.append(self.note_row(note))
        have = bool(self.board.notes)
        self.count.set_label(str(len(self.board.notes)))
        self.empty.set_visible(not have)
        self.scroller.set_visible(have)
        self.done_button.set_sensitive(have)
        self.view.redraw()

    def note_row(self, note):
        row = Gtk.ListBoxRow()
        row.note = note
        row.set_cursor(Gdk.Cursor.new_from_name("pointer"))
        line = Gtk.Box(spacing=10)
        badge = Gtk.DrawingArea(content_width=26, content_height=26, valign=Gtk.Align.CENTER)
        badge.set_draw_func(lambda _a, ctx, w, h: marks.badge(ctx, w / 2, h / 2, marks.BADGE,
                                                              marks.colour(note.marks[0]), str(note.number)))
        words = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, hexpand=True)
        words.append(Gtk.Label(label=notes.describe(note.marks), xalign=0, css_classes=["muted"]))
        # One line of the text however long it is, without widening the column.
        words.append(Gtk.Label(label=" ".join(note.text.split()), xalign=0, max_width_chars=1,
                               ellipsize=Pango.EllipsizeMode.END))
        go = Gtk.Label(label=say.GO_THERE, css_classes=["muted"], opacity=0)
        motion = Gtk.EventControllerMotion()
        motion.connect("enter", lambda *_: go.set_opacity(1))
        motion.connect("leave", lambda *_: go.set_opacity(0))
        row.add_controller(motion)
        line.append(badge)
        line.append(words)
        line.append(go)
        row.set_child(line)
        return row

    def go_there(self, note):
        self.edit(note)
        if not theme.animations():
            return
        self.flash_note, self.flash_start = self.draft, time.monotonic()
        if not self.flash_timer:
            self.flash_timer = GLib.timeout_add(16, self.flash_step)

    def flash_step(self):
        self.view.redraw(self.flash_note)
        if time.monotonic() - self.flash_start >= FLASH_S:
            self.flash_note, self.flash_timer = None, 0
            return False
        return True

    def round(self, shot):
        """The notes each on the picture it was pinned on, and on shot without one."""
        own = {data: picture.load(data) for data in {n.shot for n in self.board.notes} - {None}}
        pinned = [(n, own.get(n.shot, shot)) for n in self.board.notes]
        return notes.assemble(self.panel.desk.title(self.panel.chosen), pinned, shot, marks.render, notes.sent_now())

    def keep_open_note(self):
        """Saves the note open in the editor, so typed text goes along."""
        if self.editor.get_visible() and self.typed():
            self.save()

    def done(self):
        self.keep_open_note()
        self.close_editor()

        def taken(shot):
            self.panel.rounds.send(self.round(shot or self.view.shot))
            count = len(self.board.notes)
            self.board.clear()
            self.panel.sent(count)
            self.view.close()

        self.view.capture(taken)

    def save_file(self):
        self.keep_open_note()
        self.view.picture(self.save_round)

    def save_round(self, shot):
        page = notes.page(self.round(shot), self.panel.rounds.count + 1)

        def write(file):
            file.replace_contents(page.encode("utf-8"), None, False, Gio.FileCreateFlags.REPLACE_DESTINATION, None)

        kind = Gtk.FileFilter(name=say.FILE_KIND)
        kind.add_suffix("html")
        if not hasattr(Gtk, "FileDialog"):
            self.save_with_chooser(kind, write)
            return
        filters = Gio.ListStore.new(Gtk.FileFilter)
        filters.append(kind)
        dialog = Gtk.FileDialog(title=say.SAVE_FILE, initial_name=say.FILE_NAME, modal=True, filters=filters,
                                default_filter=kind)

        def chosen(_dialog, result):
            try:
                file = dialog.save_finish(result)
            except GLib.Error:
                return
            write(file)

        dialog.save(self.view, None, chosen)

    def save_with_chooser(self, kind, write):
        """Gtk.FileDialog came with GTK 4.10. Ubuntu 22.04, whose GTK the AppImage carries, has 4.6."""
        chooser = Gtk.FileChooserNative(title=say.SAVE_FILE, transient_for=self.view, modal=True,
                                        action=Gtk.FileChooserAction.SAVE)
        chooser.set_current_name(say.FILE_NAME)
        chooser.add_filter(kind)

        def answered(_chooser, response):
            if response == Gtk.ResponseType.ACCEPT:
                write(chooser.get_file())
            self.chooser = None

        chooser.connect("response", answered)
        # Nothing else holds the chooser while it is open.
        self.chooser = chooser
        chooser.show()


class Window(Gtk.Window):
    """What both pinboards share: the bar, the column of notes and the key that closes them.
    shot is the picture the pinboard opened with."""

    def __init__(self, panel, shot, closed):
        super().__init__(application=panel.get_application(), title=say.PINBOARD,
                         css_classes=["knightsight", "pinboard"])
        self.panel, self.shot = panel, shot
        self.column = Column(panel, self)

        bar = Gtk.WindowHandle(css_classes=["bar"], height_request=BAR)
        row = Gtk.Box(spacing=8)
        row.append(Gtk.Label(label=say.PINBOARD, css_classes=["heading"], margin_start=GAP))
        row.append(self.column.count)
        row.append(Gtk.Box(hexpand=True))
        self.column.pen_button.set_valign(Gtk.Align.CENTER)
        row.append(self.column.pen_button)
        row.append(bar_button("close", say.CLOSE_PINBOARD, self.close, BAR))
        bar.set_child(row)
        self.set_titlebar(bar)

        keys = Gtk.ShortcutController(scope=Gtk.ShortcutScope.GLOBAL)
        keys.add_shortcut(Gtk.Shortcut(trigger=Gtk.ShortcutTrigger.parse_string("<Control><Shift>a"),
                                       action=Gtk.CallbackAction.new(lambda *_: panel.toggle_pinboard() or True)))
        self.add_controller(keys)
        # After the text fields, which keep the letters typed into them.
        pen_keys = Gtk.EventControllerKey()
        pen_keys.connect("key-pressed", self.key)
        self.add_controller(pen_keys)
        self.connect("close-request", lambda _w: self.column.closing() or closed() or False)
        self.connect("notify::is-active", lambda *_: panel.focus_moved())

    def key(self, _controller, keyval, _keycode, state):
        """S takes the pen in hand or puts it down, Escape puts it down while no note is open,
        and the arrows change its width."""
        if state & (Gdk.ModifierType.CONTROL_MASK | Gdk.ModifierType.ALT_MASK | Gdk.ModifierType.SUPER_MASK):
            return False
        column = self.column
        if keyval in (Gdk.KEY_s, Gdk.KEY_S):
            column.choose_pen()
            return True
        if not column.pen:
            return False
        if keyval == Gdk.KEY_Escape and not column.editor.get_visible():
            column.choose_pen(False)
            return True
        if keyval in (Gdk.KEY_Left, Gdk.KEY_Right):
            return column.step_width(1 if keyval == Gdk.KEY_Right else -1)
        return False

    def capture(self, then):
        """Hands then a new picture of the share, or None. A region is copied off the screen,
        where the pinboard may lie over it, so the pinboard steps away for the shot."""
        share = self.panel.chosen

        def take():
            try:
                return self.panel.desk.still(share)
            except Refused:
                return None

        if share.region is None:
            then(take())
            return
        went = self.keep_out(share.region)

        def later():
            if self.panel.pinboard is self:
                shot = take()
                self.bring_back(went)
                then(shot)
            return False

        GLib.timeout_add(STEP_AWAY_MS, later)


class Pinboard(Window):
    """A still picture of the share to mark spots on, for desktops that let nothing draw over
    other windows."""

    def __init__(self, panel, shot, closed):
        super().__init__(panel, shot, closed)
        self.start = self.end = None
        self.dragging = False

        self.area = Gtk.DrawingArea(hexpand=True, vexpand=True)
        self.area.set_draw_func(self.paint)
        self.area.set_cursor(Gdk.Cursor.new_from_name("crosshair"))
        drag = Gtk.GestureDrag(button=Gdk.BUTTON_PRIMARY)
        drag.connect("drag-begin", self.begin)
        drag.connect("drag-update", self.update)
        drag.connect("drag-end", self.finish)
        self.area.add_controller(drag)
        motion = Gtk.EventControllerMotion()
        motion.connect("motion", lambda _c, x, y: self.hover(x, y))
        motion.connect("leave", lambda _c: self.hover(None, None))
        self.area.add_controller(motion)
        refresh = button("refresh", say.NEW_PICTURE, 200, 32)
        refresh.set_halign(Gtk.Align.END)
        refresh.connect("clicked", lambda _b: self.refresh())
        left = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, hexpand=True)
        left.append(self.area)
        left.append(refresh)

        body = Gtk.Box(spacing=GAP, margin_start=GAP, margin_end=GAP, margin_bottom=GAP)
        body.append(left)
        body.append(self.column)
        self.set_child(body)

        self.show_picture(shot)
        self.column.show_notes()

    def redraw(self, *_changed):
        self.area.queue_draw()

    def restyle(self):
        self.area.queue_draw()

    def size(self):
        return self.shot.get_width(), self.shot.get_height()

    def keep_out(self, _region):
        """Where this window lies is up to the desktop, so it leaves every shot of a region."""
        self.set_visible(False)
        return True

    def bring_back(self, _went):
        self.set_visible(True)

    def picture(self, then):
        """A file holds the picture the marks were made on."""
        then(self.shot)

    def snapshot(self):
        """A new note lies on the picture shown when it was begun."""
        return self.shot

    def show_picture(self, shot):
        """Shows shot as large as it is, or smaller where the screen has less room."""
        self.shot = shot
        g = self.panel.get_display().get_monitor_at_surface(self.panel.get_surface()).get_geometry()
        room_w, room_h = g.width - SIDE - 3 * GAP, g.height - BAR - 2 * GAP - 40 - CHROME
        w, h = shot.get_width(), shot.get_height()
        k = min(1, room_w / w, room_h / h)
        self.area.set_content_width(max(1, round(w * k)))
        self.area.set_content_height(max(1, round(h * k)))
        self.area.queue_draw()

    def fit(self, width=None, height=None):
        return notes.Fit.inside(self.shot.get_width(), self.shot.get_height(),
                                width or self.area.get_width(), height or self.area.get_height())

    def paint(self, _area, ctx, width, height):
        p = self.panel.palette
        fit = self.fit(width, height)
        pw, ph = self.shot.get_width() * fit.k, self.shot.get_height() * fit.k
        glyphs.rounded(ctx, 0, 0, width, height, 10)
        ctx.set_source_rgb(*theme.rgb(p.surface2))
        ctx.fill()
        ctx.save()
        glyphs.rounded(ctx, fit.x, fit.y, pw, ph, 6)
        ctx.clip()
        ctx.translate(fit.x, fit.y)
        ctx.scale(fit.k, fit.k)
        ctx.set_source_surface(self.shot)
        ctx.get_source().set_filter(cairo.FILTER_GOOD)
        ctx.paint()
        ctx.restore()
        ctx.rectangle(fit.x, fit.y, pw, ph)
        ctx.set_source_rgba(0, 0, 0, 0.08)
        ctx.fill()

        # A mark off a share that has shrunk since stays on the board, it just isn't shown,
        # while the badges of marks along the edge keep their full circle.
        ctx.rectangle(fit.x - marks.PIN, fit.y - marks.PIN, pw + 2 * marks.PIN, ph + 2 * marks.PIN)
        ctx.clip()
        self.column.paint(ctx, fit)
        if self.dragging:
            marks.dragging(ctx, *self.start, *self.end)

    def begin(self, gesture, x, y):
        self.start = self.end = (x, y)
        self.dragging = False
        if self.column.pen:
            shift = bool(gesture.get_current_event_state() & Gdk.ModifierType.SHIFT_MASK)
            self.column.pen_down(self.fit(), self.start, shift)

    def update(self, _gesture, dx, dy):
        self.end = (self.start[0] + dx, self.start[1] + dy)
        if self.column.pen:
            self.column.pen_move(self.fit(), self.end)
            return
        if not self.dragging and math.dist(self.start, self.end) >= notes.MIN_DRAG:
            self.dragging = True
        if self.dragging:
            self.area.queue_draw()

    def finish(self, gesture, dx, dy):
        self.update(gesture, dx, dy)
        if self.column.pen:
            self.column.pen_up()
            return
        self.dragging = False
        shift = bool(gesture.get_current_event_state() & Gdk.ModifierType.SHIFT_MASK)
        self.column.press(self.fit(), self.start, self.end, shift)
        self.area.queue_draw()

    def hover(self, x, y):
        if self.column.hover(self.fit(), x, y):
            self.area.set_cursor(Gdk.Cursor.new_from_name("pointer" if self.column.hot else "crosshair"))

    def refresh(self):
        def taken(shot):
            if shot is not None:
                self.show_picture(shot)

        self.capture(taken)
