import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
os.environ["LANGUAGE"] = "en"

from knightsight import notes, say  # noqa: E402
from knightsight.notes import Board, Drawing, Fit, Mark, Note, Rounds, Stroke  # noqa: E402
from knightsight.protocol import Rect  # noqa: E402


def pin(number, x, y):
    return Note(number, "text", "Junker", [Mark(x, y)])


def box(number, x, y, w, h):
    return Note(number, "text", "Junker", [Mark(x, y, w, h)])


def spots(number, *marks):
    return Note(number, "text", "Junker", list(marks))


def line(width, *xy):
    return Stroke(width, list(zip(xy[::2], xy[1::2])))


class Shot:
    """A picture of the share by name, standing in for a cairo surface."""

    def __init__(self, width, height, name="FRAME"):
        self.width, self.height, self.name = width, height, name

    def get_width(self):
        return self.width

    def get_height(self):
        return self.height


def drawn(shot, box, shown):
    """Names the picture, the part of it unless it is all of it, and the notes drawn in."""
    part = "" if box == (0, 0, shot.width, shot.height) else f" {box}"
    marked = " with " + " ".join(str(n.number) for n in shown) if shown else ""
    return f"{shot.name}{part}{marked}"


def assemble(title, shot, shown, sent=""):
    """The round of notes all pinned before the picture shot was taken."""
    return notes.assemble(title, [(n, shot) for n in shown], shot, drawn, sent)


class Numbers(unittest.TestCase):
    def test_numbers_count_on_across_rounds(self):
        board = Board()
        board.add("a", "", [Mark(1, 2, 3, 4)])
        second = board.add("b", "", [Mark(5, 6)])
        board.clear()
        self.assertEqual(board.add("c", "", [Mark(0, 0)]).number, 3)
        self.assertEqual(second.number, 2)
        self.assertTrue(second.marks[0].pin)

    def test_a_deleted_number_is_not_given_again(self):
        board = Board()
        first = board.add("a", "", [Mark(1, 2, 3, 4)])
        board.remove(first)
        self.assertEqual(board.add("b", "", [Mark(1, 2, 3, 4)]).number, 2)
        self.assertEqual([n.number for n in board.notes], [2])


class Labels(unittest.TestCase):
    def test_a_single_mark_wears_the_number(self):
        self.assertEqual(pin(3, 0, 0).label(0), "3")

    def test_several_marks_add_a_letter_in_the_order_they_were_made(self):
        note = spots(12, Mark(0, 0), Mark(5, 5, 10, 10), Mark(9, 9))
        self.assertEqual([note.label(i) for i in range(3)], ["12a", "12b", "12c"])

    def test_the_list_counts_the_spots_of_a_note_with_several(self):
        self.assertEqual(notes.describe(box(1, 0, 0, 40, 20).marks), "Area 40 x 20")
        self.assertEqual(notes.describe(spots(1, Mark(0, 0), Mark(9, 9)).marks), "2 spots: Pin, Pin")

    def test_a_drawing_counts_its_strokes(self):
        self.assertEqual(notes.describe([Drawing([line(4, 1, 1, 9, 9), line(4, 2, 2, 8, 8)])]),
                         "Drawing, 2 strokes")
        self.assertEqual(notes.describe([Drawing([line(4, 1, 1, 9, 9)])]), "Drawing, 1 stroke")


class Toggling(unittest.TestCase):
    def test_a_second_toggle_right_after_the_first_is_ignored(self):
        now = [10.0]
        gate = notes.Gate(0.4, lambda: now[0])
        self.assertTrue(gate.open())
        now[0] = 10.3
        self.assertFalse(gate.open())
        now[0] = 10.5
        self.assertTrue(gate.open())


class Placing(unittest.TestCase):
    def test_a_picture_fits_centred_into_a_wider_view(self):
        fit = Fit.inside(800, 600, 1000, 600)
        self.assertEqual((fit.k, fit.x, fit.y), (1, 100, 0))
        self.assertEqual(fit.to_share(150, 30, 800, 600), (50, 30))
        self.assertEqual(fit.to_view(50, 30), (150, 30))

    def test_a_large_share_maps_back_from_a_smaller_view(self):
        fit = Fit.inside(2000, 1000, 1000, 500)
        self.assertEqual(fit.to_share(500, 250, 2000, 1000), (1000, 500))

    def test_points_beside_the_picture_land_on_its_edge(self):
        fit = Fit.inside(800, 600, 1000, 600)
        self.assertEqual(fit.to_share(20, -5, 800, 600), (0, 0))
        self.assertEqual(fit.to_share(990, 700, 800, 600), (800, 600))

    def test_a_short_move_sets_a_pin(self):
        fit = Fit.inside(800, 600, 800, 600)
        self.assertEqual(notes.mark(fit, (100, 100), (103, 104), 800, 600), Mark(100, 100))

    def test_a_drag_makes_a_box_whichever_way_it_goes(self):
        fit = Fit.inside(1600, 1200, 800, 600)
        self.assertEqual(notes.mark(fit, (300, 200), (100, 150), 1600, 1200), Mark(200, 300, 400, 100))

    def test_a_click_beside_the_picture_marks_nothing(self):
        fit = Fit.inside(800, 200, 800, 600)
        self.assertIsNone(notes.mark(fit, (400, 100), (401, 101), 800, 200))
        self.assertEqual(notes.mark(fit, (400, 300), (401, 301), 800, 200), Mark(400, 100))

    def test_a_drag_along_the_band_beside_the_picture_marks_nothing(self):
        fit = Fit.inside(800, 200, 800, 600)
        self.assertIsNone(notes.mark(fit, (100, 50), (500, 120), 800, 200))
        self.assertEqual(notes.mark(fit, (100, 50), (500, 250), 800, 200), Mark(100, 0, 400, 50))

    def test_hits_find_the_newest_mark_under_the_pointer(self):
        fit = Fit(1)
        under, over = box(1, 100, 100, 200, 100), box(2, 150, 150, 50, 50)
        found = [under, over, pin(3, 600, 400)]
        self.assertEqual(notes.hit(found, fit, 160, 160), (over, over.marks[0]))
        self.assertEqual(notes.hit(found, fit, 110, 110), (under, under.marks[0]))
        self.assertIs(notes.hit(found, fit, 608, 405)[0], found[2])
        self.assertIsNone(notes.hit(found, fit, 500, 500))

    def test_a_hit_names_the_mark_of_a_note_with_several(self):
        note = spots(1, Mark(100, 100, 50, 50), Mark(400, 400), Mark(120, 120, 10, 10))
        self.assertIs(notes.hit([note], Fit(1), 402, 401)[1], note.marks[1])
        self.assertIs(notes.hit([note], Fit(1), 125, 125)[1], note.marks[2])

    def test_a_box_badge_is_hit_outside_the_box(self):
        self.assertIsNotNone(notes.hit([box(1, 100, 100, 50, 50)], Fit(1), 92, 92))


class Gestures(unittest.TestCase):
    SIZE = (800, 600)

    def press(self, shown, editing, start, end, shift=False):
        return notes.gesture(shown, editing, Fit(1), start, end, *self.SIZE, shift)

    def test_a_drag_on_the_share_starts_a_new_note(self):
        self.assertEqual(self.press([], None, (10, 10), (60, 40)), ("new", Mark(10, 10, 50, 30)))

    def test_a_click_on_a_mark_opens_its_note(self):
        other = pin(1, 100, 100)
        self.assertEqual(self.press([other], None, (101, 100), (101, 100)), ("edit", other))

    def test_a_click_on_the_open_notes_own_mark_keeps_it_open(self):
        open_note = pin(1, 100, 100)
        self.assertIsNone(self.press([open_note], open_note, (100, 100), (100, 100)))

    def test_shift_and_a_drag_add_a_box_to_the_open_note(self):
        open_note = pin(1, 100, 100)
        self.assertEqual(self.press([open_note], open_note, (300, 300), (340, 320), True),
                         ("add", Mark(300, 300, 40, 20)))

    def test_shift_and_a_click_add_a_pin_even_on_another_notes_mark(self):
        open_note, other = pin(1, 100, 100), pin(2, 500, 500)
        self.assertEqual(self.press([other, open_note], open_note, (500, 500), (500, 500), True),
                         ("add", Mark(500, 500)))

    def test_shift_and_a_click_on_an_own_mark_remove_it(self):
        open_note = spots(1, Mark(100, 100), Mark(300, 300, 40, 40))
        self.assertEqual(self.press([open_note], open_note, (320, 320), (320, 320), True),
                         ("drop", open_note.marks[1]))

    def test_the_last_mark_of_a_note_stays(self):
        open_note = pin(1, 100, 100)
        self.assertIsNone(self.press([open_note], open_note, (100, 100), (100, 100), True))

    def test_a_note_takes_twenty_six_marks_at_most(self):
        open_note = spots(1, *[Mark(10 * i, 10) for i in range(notes.MAX_MARKS)])
        self.assertIsNone(self.press([open_note], open_note, (500, 500), (500, 500), True))

    def test_shift_without_an_open_note_works_as_without(self):
        self.assertEqual(self.press([], None, (10, 10), (11, 10), True), ("new", Mark(10, 10)))


class Pen(unittest.TestCase):
    SIZE = (800, 600)

    def press(self, shown, editing, at, shift=False, dirty=False):
        return notes.pen(shown, editing, Fit(1), at, *self.SIZE, shift, dirty)

    def test_a_press_without_an_open_note_starts_a_drawing_of_its_own(self):
        self.assertEqual(self.press([], None, (10, 10)), ("new", Drawing()))

    def test_strokes_go_into_the_last_drawing_of_the_open_note(self):
        first, last = Drawing([line(4, 1, 1)]), Drawing([line(4, 50, 50)])
        open_note = spots(1, first, Mark(5, 5), last)
        action, drawing = self.press([open_note], open_note, (300, 300), dirty=True)
        self.assertEqual(action, "draw")
        self.assertIs(drawing, last)

    def test_shift_adds_a_drawing_to_an_open_note_without_one(self):
        open_note = pin(1, 100, 100)
        self.assertEqual(self.press([open_note], open_note, (300, 300), True, True), ("add", Drawing()))

    def test_a_note_with_twenty_six_marks_takes_no_drawing(self):
        open_note = spots(1, *[Mark(10 * i, 10) for i in range(notes.MAX_MARKS)])
        self.assertIsNone(self.press([open_note], open_note, (500, 500), True))

    def test_unsaved_changes_keep_the_open_note(self):
        open_note = pin(1, 100, 100)
        self.assertIsNone(self.press([open_note], open_note, (300, 300), dirty=True))

    def test_a_press_elsewhere_leaves_an_unchanged_note_for_a_new_drawing(self):
        open_note = pin(1, 100, 100)
        self.assertEqual(self.press([open_note], open_note, (300, 300)), ("new", Drawing()))

    def test_a_badge_opens_its_note(self):
        other = box(2, 100, 100, 200, 100)
        self.assertEqual(self.press([other], None, (102, 101)), ("edit", other))

    def test_the_pen_draws_across_a_box(self):
        other = box(2, 100, 100, 200, 100)
        self.assertEqual(self.press([other], None, (200, 150)), ("new", Drawing()))

    def test_a_point_next_to_the_last_adds_nothing(self):
        stroke = line(5, 10, 10)
        self.assertFalse(notes.extend(stroke, Fit(1), 11, 10, *self.SIZE))
        self.assertTrue(notes.extend(stroke, Fit(1), 11, 11, *self.SIZE))
        self.assertTrue(notes.extend(stroke, Fit(1), 900, -40, *self.SIZE))
        self.assertEqual(stroke.points, [(10, 10), (11, 11), (800, 0)])

    def test_the_step_counts_in_view_pixels(self):
        stroke = line(5, 100, 100)
        self.assertFalse(notes.extend(stroke, Fit(0.5), 51, 50, *self.SIZE))
        self.assertTrue(notes.extend(stroke, Fit(0.5), 52, 50, *self.SIZE))
        self.assertEqual(stroke.points, [(100, 100), (104, 100)])


class Drawings(unittest.TestCase):
    def test_a_drawing_spans_its_strokes_and_half_the_widest_line(self):
        drawing = Drawing([line(4, 10, 20, 50, 60), line(10, 30, 40, 35, 45)])
        self.assertEqual(drawing.box, (5, 15, 50, 50))
        self.assertTrue(drawing.drawing)
        self.assertFalse(drawing.pin)
        self.assertFalse(Mark(1, 1, 5, 5).drawing)

    def test_each_sort_of_mark_wears_its_own_colour(self):
        self.assertEqual(notes.colour(Mark(1, 1)), (255, 131, 43))
        self.assertEqual(notes.colour(Mark(1, 1, 5, 5)), (165, 110, 255))
        self.assertEqual(notes.colour(Drawing([line(4, 1, 1, 9, 9)])), (238, 83, 150))

    def test_stroke_back_takes_the_last_stroke_of_the_drawing(self):
        marks = [Mark(1, 1), Drawing([line(4, 1, 1, 9, 9), line(6, 2, 2, 8, 8)])]
        self.assertTrue(notes.stroke_back(marks))
        self.assertEqual(marks[1].strokes, [line(4, 1, 1, 9, 9)])
        self.assertTrue(notes.inked(marks))
        self.assertTrue(notes.stroke_back(marks))
        self.assertFalse(notes.inked(marks))
        self.assertFalse(notes.stroke_back(marks))

    def test_a_note_without_a_drawing_has_no_stroke_to_take_back(self):
        marks = [Mark(1, 1, 5, 5)]
        self.assertFalse(notes.stroke_back(marks))
        self.assertTrue(notes.inked(marks))

    def test_an_empty_drawing_is_not_hit(self):
        note = spots(1, Drawing())
        self.assertIsNone(notes.hit([note], Fit(1), 0, 0))

    def test_taking_back_a_stroke_leaves_the_saved_note_alone(self):
        board = Board()
        drawn = [Drawing([line(4, 1, 1, 9, 9), line(6, 2, 2, 8, 8)])]
        note = board.add("Here", "", drawn)
        notes.stroke_back(drawn)
        self.assertEqual(len(note.marks[0].strokes), 2)

    def test_the_pen_width_stays_between_one_and_twenty_four_pixels(self):
        self.assertEqual(notes.fit_width(0), 1)
        self.assertEqual(notes.fit_width(80), 24)
        self.assertEqual(notes.fit_width(7.4), 7)
        self.assertEqual(notes.parse_width("12"), 12)
        self.assertEqual(notes.parse_width(12), 12)
        for saved in ("", "thick", "99", None, [3]):
            self.assertEqual(notes.parse_width(saved), notes.PEN_DEFAULT)

    def test_widths_read_in_pixels_with_one_decimal_at_most(self):
        self.assertEqual(say.pixels(4.0), "4 px")
        self.assertEqual(say.pixels(12.5), "12.5 px")
        self.assertEqual(say.strokes([4.0, 12.0]), "Drawing, 2 strokes: 4 px, 12 px")


class Beside(unittest.TestCase):
    SCREEN = (1920, 1080)

    def test_the_notes_go_right_of_the_share_where_there_is_room(self):
        self.assertEqual(notes.beside(Rect(100, 200, 800, 600), (372, 600), self.SCREEN, 16), (916, 200))

    def test_they_go_left_when_the_share_reaches_the_right_edge(self):
        self.assertEqual(notes.beside(Rect(1000, 200, 900, 600), (372, 600), self.SCREEN, 16), (612, 200))

    def test_they_lie_over_a_share_that_fills_the_screen(self):
        self.assertEqual(notes.beside(Rect(0, 0, 1920, 1080), (372, 600), self.SCREEN, 16), (1532, 0))

    def test_a_window_over_part_of_a_region_overlaps_it(self):
        self.assertTrue(notes.overlaps(Rect(700, 100, 372, 600), Rect(100, 50, 800, 600)))

    def test_a_window_beside_or_touching_a_region_does_not(self):
        self.assertFalse(notes.overlaps(Rect(916, 50, 372, 600), Rect(100, 50, 800, 600)))
        self.assertFalse(notes.overlaps(Rect(900, 50, 372, 600), Rect(100, 50, 800, 600)))
        self.assertFalse(notes.overlaps(Rect(100, 650, 372, 600), Rect(100, 50, 800, 600)))

    def test_they_stay_on_the_screen_beside_a_low_share(self):
        self.assertEqual(notes.beside(Rect(100, 900, 400, 100), (372, 600), self.SCREEN, 16), (516, 480))


class Crops(unittest.TestCase):
    def test_a_box_gets_a_margin(self):
        self.assertEqual(notes.crop_box(Mark(100, 80, 160, 40), 1000, 800), (76, 56, 208, 88))

    def test_the_margin_stops_at_the_share(self):
        self.assertEqual(notes.crop_box(Mark(10, 5, 100, 50), 120, 60), (0, 0, 120, 60))

    def test_a_pin_gets_a_square_around_it(self):
        self.assertEqual(notes.crop_box(Mark(400, 300), 1000, 800), (280, 180, 240, 240))
        self.assertEqual(notes.crop_box(Mark(50, 790), 1000, 800), (0, 670, 170, 130))

    def test_a_spot_off_a_shrunk_share_has_no_crop(self):
        self.assertIsNone(notes.crop_box(Mark(900, 700, 40, 40), 600, 400))


class Sending(unittest.TestCase):
    def test_places_are_scaled_into_the_picture(self):
        fields = assemble("Editor", Shot(3136, 1000), [box(3, 200, 100, 400, 60), pin(4, 1001, 500)],
                          "2026-11-15T13:03:12Z")
        self.assertEqual(fields["width"], 1568)
        self.assertEqual(fields["height"], 500)
        self.assertEqual(fields["image"], "FRAME with 3 4")
        self.assertEqual(fields["notes"], [
            {"number": 3, "text": "text", "author": "Junker",
             "marks": [{"label": "3", "x": 100, "y": 50, "width": 200, "height": 30,
                        "image": "FRAME (176, 76, 448, 108) with 3"}]},
            {"number": 4, "text": "text", "author": "Junker",
             "marks": [{"label": "4", "x": 500, "y": 250, "pin": True, "image": "FRAME (881, 380, 240, 240) with 4"}]},
        ])

    def test_every_mark_of_a_note_gets_its_label_and_crop(self):
        note = spots(3, Mark(120, 80, 160, 40), Mark(400, 300))
        fields = assemble("Editor", Shot(1000, 800), [note])
        self.assertEqual(fields["notes"], [
            {"number": 3, "text": "text", "author": "Junker", "marks": [
                {"label": "3a", "x": 120, "y": 80, "width": 160, "height": 40, "image": "FRAME (96, 56, 208, 88) with 3"},
                {"label": "3b", "x": 400, "y": 300, "pin": True, "image": "FRAME (280, 180, 240, 240) with 3"}]},
        ])

    def test_a_mark_off_the_share_comes_without_a_crop(self):
        note = spots(1, Mark(10, 10, 20, 20), Mark(500, 500, 10, 10))
        fields = assemble("Editor", Shot(400, 300), [note])
        self.assertIn("image", fields["notes"][0]["marks"][0])
        self.assertNotIn("image", fields["notes"][0]["marks"][1])

    def test_a_drawing_carries_every_stroke_in_picture_pixels(self):
        drawing = Drawing([line(4, 200, 100, 280, 160), line(8, 240, 120, 260, 140)])
        fields = assemble("Editor", Shot(3136, 1000), [spots(1, drawing)])
        note = fields["notes"][0]
        self.assertNotIn("kind", note)
        self.assertEqual(note["marks"], [{
            "label": "1", "x": 98, "y": 48, "width": 44, "height": 34, "drawing": True,
            "strokes": [{"width": 2.0, "points": [[100, 50], [140, 80]]},
                        {"width": 4.0, "points": [[120, 60], [130, 70]]}],
            "image": "FRAME (172, 72, 136, 116) with 1"}])

    def test_a_drawing_is_cropped_on_whole_pixels(self):
        drawing = Drawing([line(5, 100, 100, 140, 120)])
        self.assertEqual(notes.crop_box(drawing, 1000, 800), (73, 73, 94, 74))

    def test_nothing_sent_answers_round_zero(self):
        self.assertEqual(Rounds().answer(False), {"ok": True, "round": 0})
        self.assertEqual(Rounds().answer(True), {"ok": True, "round": 0})

    def test_rounds_sent_before_any_is_fetched_wait_in_turn(self):
        rounds = Rounds()
        rounds.send({"title": "first"})
        rounds.send({"title": "second"})
        self.assertEqual(rounds.answer(True, True), {"ok": True, "round": 1, "title": "first"})
        rounds.confirm(1)
        self.assertEqual(rounds.answer(True, True), {"ok": True, "round": 2, "title": "second"})

    def test_a_round_counts_as_read_once_handed_out(self):
        rounds = Rounds()
        rounds.send({"title": "first"})
        self.assertFalse(rounds.read)
        self.assertEqual(rounds.answer(True)["title"], "first")
        self.assertTrue(rounds.read)
        self.assertEqual(rounds.answer(True), {"ok": True, "round": 1})
        rounds.send({"title": "second"})
        self.assertEqual(rounds.answer(True)["title"], "second")


class Pictures(unittest.TestCase):
    def setUp(self):
        self.welcome, self.settings = Shot(200, 100, "WELCOME"), Shot(400, 300, "SETTINGS")
        self.sent = Shot(200, 100, "SENT")

    def test_notes_pinned_on_different_screens_keep_their_own_pictures(self):
        pinned = [(box(1, 20, 20, 40, 40), self.welcome), (box(2, 20, 20, 40, 40), self.settings)]
        fields = notes.assemble("t", pinned, self.sent, drawn, "")
        self.assertEqual(fields["pictures"], [
            {"image": "WELCOME with 1", "width": 200, "height": 100, "notes": [1]},
            {"image": "SETTINGS with 2", "width": 400, "height": 300, "notes": [2]},
        ])
        self.assertEqual([n["picture"] for n in fields["notes"]], [1, 2])
        self.assertEqual([n["marks"][0]["image"] for n in fields["notes"]],
                         ["WELCOME (0, 0, 84, 84) with 1", "SETTINGS (0, 0, 84, 84) with 2"])
        self.assertEqual((fields["image"], fields["width"], fields["height"]), ("WELCOME with 1", 200, 100))

    def test_pictures_come_in_the_order_of_the_first_note_on_each(self):
        pinned = [(pin(1, 50, 50), self.settings), (pin(2, 50, 50), self.welcome), (pin(3, 90, 50), self.settings)]
        fields = notes.assemble("t", pinned, self.sent, drawn, "")
        self.assertEqual([p["notes"] for p in fields["pictures"]], [[1, 3], [2]])
        self.assertEqual(fields["pictures"][0]["image"], "SETTINGS with 1 3")
        self.assertEqual([n["picture"] for n in fields["notes"]], [1, 2, 1])

    def test_notes_pinned_on_the_same_screen_share_one_picture(self):
        pinned = [(box(1, 20, 20, 40, 40), self.welcome), (box(2, 80, 20, 40, 40), self.welcome)]
        fields = notes.assemble("t", pinned, self.sent, drawn, "")
        self.assertNotIn("pictures", fields)
        self.assertNotIn("picture", fields["notes"][0])
        self.assertEqual(fields["image"], "WELCOME with 1 2")

    def test_a_round_without_notes_shows_the_picture_taken_when_sent(self):
        fields = notes.assemble("t", [], self.sent, drawn, "")
        self.assertEqual((fields["image"], fields["width"], fields["height"]), ("SENT", 200, 100))
        self.assertNotIn("pictures", fields)

    def test_the_saved_page_shows_every_picture_with_its_notes(self):
        pinned = [(box(1, 20, 20, 40, 40), self.welcome), (box(2, 20, 20, 40, 40), self.settings),
                  (box(3, 80, 20, 40, 40), self.settings)]
        page = notes.page(notes.assemble("t", pinned, self.sent, drawn, ""), 1)
        for data in ("WELCOME with 1", "SETTINGS with 2 3"):
            self.assertIn(f"data:image/png;base64,{data}", page)
        self.assertIn(say.picture_of(1, [1]), page)
        self.assertIn(say.picture_of(2, [2, 3]), page)

    def test_a_page_of_one_picture_has_no_caption(self):
        page = notes.page(assemble("t", self.sent, [box(1, 20, 20, 40, 40)]), 1)
        self.assertNotIn(say.picture_of(1, [1]), page)

    def test_a_picture_names_the_notes_on_it(self):
        self.assertEqual(say.picture_of(1, [4]), "Bild 1: Notiz 4" if say.GERMAN else "Picture 1: note 4")
        self.assertEqual(say.picture_of(2, [2, 3]), "Bild 2: Notizen 2, 3" if say.GERMAN else "Picture 2: notes 2, 3")


class Waiting(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = os.path.join(folder.name, "knightsight")

    def test_a_sent_round_waits_for_the_assistant_across_a_restart(self):
        Rounds(self.folder).send({"title": "first", "notes": [{"text": "Cut off"}]})
        self.assertEqual(Rounds(self.folder).answer(True, True),
                         {"ok": True, "round": 1, "title": "first", "notes": [{"text": "Cut off"}]})

    def test_a_round_waits_on_disk_until_the_assistant_confirms_it(self):
        rounds = Rounds(self.folder)
        rounds.send({"title": "first"})
        self.assertEqual(rounds.answer(True, True)["title"], "first")
        self.assertEqual(Rounds(self.folder).answer(True, True)["title"], "first")
        rounds.confirm(1)
        self.assertEqual(Rounds(self.folder).answer(True, True), {"ok": True, "round": 0})

    def test_an_unconfirmed_round_is_handed_out_again(self):
        rounds = Rounds(self.folder)
        rounds.send({"title": "first"})
        rounds.answer(True, True)
        self.assertEqual(rounds.answer(True, True)["title"], "first")
        rounds.confirm(1)
        self.assertEqual(rounds.answer(True, True), {"ok": True, "round": 1})

    def test_a_round_is_dropped_once_handed_out_when_the_assistant_does_not_confirm(self):
        rounds = Rounds(self.folder)
        rounds.send({"title": "first"})
        rounds.answer(True)
        self.assertEqual(Rounds(self.folder).answer(False), {"ok": True, "round": 0})

    def test_rounds_count_on_from_the_one_that_waited(self):
        Rounds(self.folder).send({"title": "first"})
        rounds = Rounds(self.folder)
        self.assertEqual(rounds.send({"title": "second"}), 2)

    def test_a_round_in_the_earlier_file_is_handed_out_and_confirmed(self):
        os.makedirs(self.folder)
        file = os.path.join(self.folder, "round.json")
        with open(file, "w") as f:
            f.write('{"ok": true, "round": 4, "title": "t", "notes": []}')
        rounds = Rounds(self.folder)
        self.assertEqual(rounds.answer(True, True)["round"], 4)
        rounds.confirm(4)
        self.assertFalse(os.path.exists(file))

    def test_an_unreadable_file_counts_as_nothing_sent(self):
        os.makedirs(self.folder)
        for content in ("{not json", "[1, 2]", '{"title": "no number"}'):
            with open(os.path.join(self.folder, "round.json"), "w") as f:
                f.write(content)
            self.assertEqual(Rounds(self.folder).answer(False), {"ok": True, "round": 0})


class Pinned(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.file = os.path.join(folder.name, "knightsight", "notes.json")

    def test_a_pinned_note_is_back_after_a_restart(self):
        Board(self.file).add("Why two?", "Junker", [Mark(10, 20, 30, 40), Mark(5, 6)])
        self.assertEqual(Board(self.file).notes,
                         [Note(1, "Why two?", "Junker", [Mark(10, 20, 30, 40), Mark(5, 6)])])

    def test_a_drawing_is_back_after_a_restart_with_every_stroke_and_width(self):
        Board(self.file).add("Circled", "Junker", [Drawing([line(3, 10, 10, 20, 15, 30, 10), line(12.5, 5, 40, 60, 40)])])
        drawing = Board(self.file).notes[0].marks[0]
        self.assertTrue(drawing.drawing)
        self.assertEqual([s.width for s in drawing.strokes], [3, 12.5])
        self.assertEqual(drawing.strokes[0].points, [(10, 10), (20, 15), (30, 10)])

    def test_a_drawing_is_kept_as_its_strokes_alone(self):
        Board(self.file).add("Circled", "", [Drawing([line(3, 10, 10, 20, 15)])])
        with open(self.file) as f:
            kept = json.load(f)["notes"][0]["marks"][0]
        self.assertEqual(kept, {"strokes": [{"width": 3, "points": [[10, 10], [20, 15]]}]})

    def test_notes_are_kept_without_a_kind(self):
        Board(self.file).add("plain", "", [Mark(1, 2, 3, 4)])
        with open(self.file) as f:
            self.assertNotIn("kind", f.read())

    def test_notes_kept_with_a_kind_still_come_back(self):
        os.makedirs(os.path.dirname(self.file))
        with open(self.file, "w") as f:
            f.write('{"notes": [{"number": 4, "kind": "bug", "text": "old", "author": "",'
                    ' "marks": [{"x": 1, "y": 2, "width": 3, "height": 4}]}]}')
        board = Board(self.file)
        self.assertEqual(board.notes, [Note(4, "old", "", [Mark(1, 2, 3, 4)])])
        self.assertEqual(board.next, 5)

    def test_an_edited_note_is_kept_as_edited(self):
        board = Board(self.file)
        note = board.add("first", "", [Mark(1, 2, 3, 4)])
        board.update(note, "second", "Junker", [Mark(5, 6, 7, 8)])
        self.assertEqual(Board(self.file).notes, [Note(1, "second", "Junker", [Mark(5, 6, 7, 8)])])

    def test_a_deleted_note_stays_gone_after_a_restart(self):
        board = Board(self.file)
        gone = board.add("gone", "", [Mark(1, 2)])
        board.add("kept", "", [Mark(1, 2)])
        board.remove(gone)
        self.assertEqual([n.text for n in Board(self.file).notes], ["kept"])

    def test_sent_notes_leave_the_pinboard_for_good(self):
        board = Board(self.file)
        board.add("sent", "", [Mark(1, 2)])
        board.clear()
        self.assertEqual(Board(self.file).notes, [])

    def test_numbers_count_on_from_the_notes_that_came_back(self):
        board = Board(self.file)
        board.add("one", "", [Mark(1, 2)])
        board.add("two", "", [Mark(1, 2)])
        self.assertEqual(Board(self.file).next, 3)

    def test_notes_from_last_time_stay_for_the_first_share(self):
        Board(self.file).add("from last time", "", [Mark(1, 2)])
        board = Board(self.file)
        self.assertTrue(board.restored)
        board.forget()
        self.assertEqual(len(board.notes), 1)
        self.assertFalse(board.restored)
        board.forget()
        self.assertEqual(Board(self.file).notes, [])

    def test_a_note_picture_is_back_after_a_restart(self):
        Board(self.file).add("Here", "", [Mark(20, 20, 40, 40)], "WELCOME")
        self.assertEqual(Board(self.file).notes[0].shot, "WELCOME")

    def test_each_picture_is_kept_once_and_its_notes_point_to_it(self):
        board = Board(self.file)
        board.add("one", "", [Mark(1, 2)], "WELCOME")
        board.add("two", "", [Mark(1, 2)], "".join(["WEL", "COME"]))
        board.add("three", "", [Mark(1, 2)])
        board.add("four", "", [Mark(1, 2)], "SETTINGS")
        with open(self.file) as f:
            kept = json.load(f)
        self.assertEqual(kept["shots"], ["WELCOME", "SETTINGS"])
        self.assertEqual([n.get("shot") for n in kept["notes"]], [0, 0, None, 1])

    def test_an_edited_note_keeps_its_picture(self):
        board = Board(self.file)
        note = board.add("first", "", [Mark(1, 2)], "WELCOME")
        board.update(note, "second", "", [Mark(5, 6)])
        self.assertEqual(Board(self.file).notes[0].shot, "WELCOME")

    def test_notes_kept_without_pictures_come_back_without_one(self):
        os.makedirs(os.path.dirname(self.file))
        with open(self.file, "w") as f:
            f.write('{"notes": [{"number": 2, "text": "old", "author": "", "marks": [{"x": 1, "y": 2, "width": 0, "height": 0}]}]}')
        self.assertIsNone(Board(self.file).notes[0].shot)

    def test_an_unreadable_file_starts_an_empty_pinboard(self):
        os.makedirs(os.path.dirname(self.file))
        broken = ("{not json", '{"notes": [{"number": "x"}]}',
                  '{"notes": [{"number": 1, "text": "", "author": "", "marks": [{"x": 1}]}]}',
                  '{"notes": [{"number": 1, "text": "", "author": "", "marks": [{"strokes": [{"width": 2}]}]}]}')
        for content in broken:
            with open(self.file, "w") as f:
                f.write(content)
            board = Board(self.file)
            self.assertEqual(board.notes, [])
            self.assertFalse(board.restored)


class Author(unittest.TestCase):
    def test_the_name_is_remembered(self):
        with tempfile.TemporaryDirectory() as folder:
            config = os.path.join(folder, "knightsight")
            self.assertEqual(notes.load_author(config), "")
            notes.save_author(config, "Junker")
            self.assertEqual(notes.load_author(config), "Junker")

    def test_a_broken_file_gives_no_name(self):
        with tempfile.TemporaryDirectory() as folder:
            for content in ("{not json", "[1, 2]", '{"author": 3}'):
                with open(os.path.join(folder, "pinboard.json"), "w") as f:
                    f.write(content)
                self.assertEqual(notes.load_author(folder), "")

    def test_the_pen_width_is_kept_beside_the_name(self):
        with tempfile.TemporaryDirectory() as folder:
            config = os.path.join(folder, "knightsight")
            self.assertEqual(notes.load_pen_width(config), notes.PEN_DEFAULT)
            notes.save_author(config, "Junker")
            notes.save_pen_width(config, 12)
            self.assertEqual(notes.load_pen_width(config), 12)
            self.assertEqual(notes.load_author(config), "Junker")


class Page(unittest.TestCase):
    def fields(self):
        shown = [box(1, 10, 10, 50, 50), spots(2, Mark(300, 300), Mark(500, 100, 40, 40))]
        return assemble("<Editor>", Shot(800, 600), shown, "2026-11-15T13:03:12Z")

    def test_the_page_holds_its_pictures(self):
        page = notes.page(self.fields(), 3)
        for data in ("FRAME with 1 2", "FRAME (0, 0, 84, 84) with 1", "FRAME (180, 180, 240, 240) with 2",
                     "FRAME (476, 76, 88, 88) with 2"):
            self.assertIn(f"data:image/png;base64,{data}", page)
        self.assertIn("Round 3", page)
        self.assertIn("2026-11-15 13:03:12 UTC", page)
        self.assertIn("from Junker", page)
        self.assertIn("#ff832b", page)
        self.assertIn("#a56eff", page)

    def test_the_page_names_the_width_of_every_stroke_and_no_kind(self):
        drawing = Drawing([line(4, 10, 10, 30, 30), line(12, 20, 10, 20, 40)])
        page = notes.page(assemble("t", Shot(100, 100), [spots(1, drawing)]), 1)
        self.assertIn("Drawing, 2 strokes: 4 px, 12 px", page)
        self.assertIn("#ee5396", page)
        for kind in ("Bug", "Wish", "Question"):
            self.assertNotIn(kind, page)

    def test_every_crop_is_labelled(self):
        page = notes.page(self.fields(), 1)
        for label in (">2a<", ">2b<"):
            self.assertIn(label, page)

    def test_text_from_the_person_is_escaped(self):
        fields = self.fields()
        fields["notes"][0]["text"] = "<script>alert(1)</script>"
        page = notes.page(fields, 1)
        self.assertNotIn("<script>", page)
        self.assertIn("&lt;script&gt;", page)
        self.assertIn("Pinboard notes on &lt;Editor&gt;", page)


if __name__ == "__main__":
    unittest.main()
