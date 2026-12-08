import contextlib
import io
import os
import sys
import types
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

import cairo  # noqa: E402
import gi  # noqa: E402

for name, version in (("Gtk", "4.0"), ("Gdk", "4.0"), ("PangoCairo", "1.0")):
    gi.require_version(name, version)

from gi.repository import Gdk  # noqa: E402

from knightsight import glyphs, panel, picture, pinboard, theme  # noqa: E402
from knightsight.notes import Board, Mark  # noqa: E402


class Ticks(unittest.TestCase):
    def test_a_failing_frame_keeps_the_timer_and_is_reported_once(self):
        def broken():
            raise AttributeError("'Desk' object has no attribute 'hide'")

        fake = types.SimpleNamespace(advance=broken, last_error=None)
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            self.assertTrue(panel.Panel.tick(fake))
            self.assertTrue(panel.Panel.tick(fake))
        self.assertEqual(err.getvalue().count("Traceback"), 1)
        self.assertIn("AttributeError: 'Desk' object has no attribute 'hide'", err.getvalue())


class Colours(unittest.TestCase):
    def test_a_colour_moved_a_little_each_frame_reaches_its_target(self):
        color = theme.ACCENT
        for _ in range(100):
            color = theme.mix(color, theme.NEUTRAL, 16 / theme.CONTROL_MS)
        self.assertEqual(color, theme.NEUTRAL)
        self.assertEqual(theme.mix((0, 0, 0), (255, 128, 1), 0), (0, 0, 0))
        self.assertEqual(theme.mix((0, 0, 0), (255, 128, 1), 1), (255, 128, 1))


class Pen(unittest.TestCase):
    def window(self, pen=False, editing=False):
        column = types.SimpleNamespace(pen=pen, editor=types.SimpleNamespace(get_visible=lambda: editing),
                                       chosen=[], steps=[])
        column.choose_pen = lambda on=None: column.chosen.append(on)
        column.step_width = lambda step: column.steps.append(step) or True
        return types.SimpleNamespace(column=column)

    def test_s_takes_the_pen_or_puts_it_down(self):
        window = self.window()
        self.assertTrue(pinboard.Window.key(window, None, Gdk.KEY_s, 0, 0))
        self.assertEqual(window.column.chosen, [None])

    def test_escape_puts_the_pen_down_while_no_note_is_open(self):
        window = self.window(pen=True)
        self.assertTrue(pinboard.Window.key(window, None, Gdk.KEY_Escape, 0, 0))
        self.assertEqual(window.column.chosen, [False])
        self.assertFalse(pinboard.Window.key(self.window(pen=True, editing=True), None, Gdk.KEY_Escape, 0, 0))

    def test_the_arrows_change_the_width_of_the_pen_in_hand(self):
        window = self.window(pen=True)
        pinboard.Window.key(window, None, Gdk.KEY_Right, 0, 0)
        pinboard.Window.key(window, None, Gdk.KEY_Left, 0, 0)
        self.assertEqual(window.column.steps, [1, -1])
        self.assertFalse(pinboard.Window.key(self.window(), None, Gdk.KEY_Right, 0, 0))

    def test_ctrl_s_is_left_alone(self):
        window = self.window()
        self.assertFalse(pinboard.Window.key(window, None, Gdk.KEY_s, 0, Gdk.ModifierType.CONTROL_MASK))
        self.assertEqual(window.column.chosen, [])

    def test_the_pen_glyph_is_filled(self):
        surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, 28, 28)
        ctx = cairo.Context(surface)
        ctx.set_source_rgb(0, 0, 0)
        glyphs.draw(ctx, "pen", 28)
        surface.flush()
        inked = sum(1 for a in bytes(surface.get_data())[3::4] if a > 128)
        self.assertGreater(inked, 150)


def filled(rgb, width=200, height=100):
    surface = cairo.ImageSurface(cairo.FORMAT_RGB24, width, height)
    ctx = cairo.Context(surface)
    ctx.set_source_rgb(*rgb)
    ctx.paint()
    return surface


RED, BLUE, GREEN = (1, 0, 0), (0, 0, 1), (0, 1, 0)


def corner(data):
    """The colour of a picture of the round at 1, 1, which no mark at 20, 20 reaches."""
    surface = picture.load(data)
    surface.flush()
    blue, green, red = bytes(surface.get_data())[surface.get_stride() + 4:][:3]
    return red / 255, green / 255, blue / 255


class Pictures(unittest.TestCase):
    def column(self, board, taken=None):
        """A column as far as the round and a new note need one."""
        view = types.SimpleNamespace(redraw=lambda *_: None,
                                     snapshot=lambda: taken.append(filled(RED)) or taken[-1])
        column = types.SimpleNamespace(
            board=board, view=view, author="", open=None, draft=None, ink=None, shot=None, marks_changed=False,
            panel=types.SimpleNamespace(desk=types.SimpleNamespace(title=lambda _share: "t"), chosen=None),
            editor=types.SimpleNamespace(set_visible=lambda _on: None), shown=[],
            author_entry=types.SimpleNamespace(get_text=lambda: ""), typed=lambda: "Here", ready=lambda: True,
            show_notes=lambda: None)
        column.show_editor = column.shown.append
        for name in ("begin", "new_note", "edit", "close_editor", "save"):
            setattr(column, name, types.MethodType(getattr(pinboard.Column, name), column))
        return column

    def test_notes_pinned_on_different_screens_keep_their_own_pictures(self):
        board = Board()
        board.add("On the welcome dialog", "", [Mark(20, 20, 40, 40)], picture.png(filled(RED)))
        board.add("In the settings", "", [Mark(20, 20, 40, 40)], picture.png(filled(BLUE)))
        fields = pinboard.Column.round(self.column(board), filled(GREEN))
        self.assertEqual([corner(n["marks"][0]["image"]) for n in fields["notes"]], [RED, BLUE])
        self.assertEqual([corner(p["image"]) for p in fields["pictures"]], [RED, BLUE])
        self.assertEqual([n["picture"] for n in fields["notes"]], [1, 2])
        self.assertEqual(corner(fields["image"]), RED)

    def test_notes_pinned_on_the_same_screen_share_one_picture(self):
        board = Board()
        board.add("One", "", [Mark(20, 20, 40, 40)], picture.png(filled(RED)))
        board.add("Two", "", [Mark(80, 20, 40, 40)], picture.png(filled(RED)))
        fields = pinboard.Column.round(self.column(board), filled(GREEN))
        self.assertNotIn("pictures", fields)
        self.assertNotIn("picture", fields["notes"][0])
        self.assertEqual(corner(fields["image"]), RED)

    def test_a_note_without_a_picture_of_its_own_uses_the_one_taken_when_sent(self):
        board = Board()
        board.add("Here", "", [Mark(20, 20, 40, 40)])
        fields = pinboard.Column.round(self.column(board), filled(GREEN))
        self.assertEqual(corner(fields["notes"][0]["marks"][0]["image"]), GREEN)
        self.assertEqual(corner(fields["image"]), GREEN)

    def test_a_new_note_takes_a_picture_of_the_share_as_it_is_pinned(self):
        taken = []
        column = self.column(Board(), taken)
        column.new_note(Mark(50, 50))
        self.assertEqual(len(taken), 1)
        column.save()
        self.assertEqual(column.board.notes[0].shot, picture.png(taken[0]))
        column.edit(column.board.notes[0])
        self.assertEqual(len(taken), 1)

    def test_a_note_closed_without_saving_lets_its_picture_go(self):
        column = self.column(Board(), [])
        column.new_note(Mark(50, 50))
        column.close_editor()
        self.assertIsNone(column.shot)


if __name__ == "__main__":
    unittest.main()
