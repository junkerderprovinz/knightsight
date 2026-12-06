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

from knightsight import glyphs, panel, pinboard, theme  # noqa: E402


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


if __name__ == "__main__":
    unittest.main()
