"""The pinboard's marks, drawn the same on the board and into the pictures of a round."""

import math

import cairo
from gi.repository import Pango, PangoCairo

from . import notes, picture, theme
from .glyphs import rounded

BADGE = 22
PIN = 24

_number_font = Pango.FontDescription.from_string("Noto Sans")
_number_font.set_absolute_size(12 * Pango.SCALE)
_number_font.set_weight(Pango.Weight.SEMIBOLD)


def colour(m):
    return theme.rgb(notes.colour(m))


def _pill(ctx, x, y, width, height, grow=0):
    r = height / 2 + grow
    rounded(ctx, x - width / 2 - grow, y - r, width + 2 * grow, 2 * r, r)


def badge(ctx, x, y, diameter, fill, text):
    """A circle in the colour fill with text, ringed in white, centred on x, y. Text wider than
    the circle stretches it into a pill. Gives back the width."""
    layout = PangoCairo.create_layout(ctx)
    layout.set_font_description(_number_font)
    layout.set_text(text, -1)
    w, h = layout.get_pixel_size()
    width = max(diameter, w + 10)
    _pill(ctx, x, y, width, diameter)
    ctx.set_source_rgb(*fill)
    ctx.fill_preserve()
    ctx.set_source_rgb(1, 1, 1)
    ctx.set_line_width(2)
    ctx.stroke()
    ctx.set_source_rgb(*theme.rgb(notes.INK))
    ctx.move_to(x - w / 2, y - h / 2)
    PangoCairo.show_layout(ctx, layout)
    # The text's start stays on the path and would tie the next arc to it with a line.
    ctx.new_path()
    return width


def _shadow(ctx, x, y, r):
    for i in range(4, 0, -1):
        ctx.arc(x, y + 1.5, r + i * 1.2, 0, 2 * math.pi)
        ctx.set_source_rgba(0, 0, 0, 0.05)
        ctx.fill()


def draw(ctx, note, fit, stroke=2):
    """A note's marks where fit places them, each with its label."""
    for i, m in enumerate(note.marks):
        c = colour(m)
        x, y = fit.to_view(m.x, m.y)
        if m.pin:
            _shadow(ctx, x, y, PIN / 2)
            width = badge(ctx, x, y, PIN, c, note.label(i))
            if stroke > 2:
                _pill(ctx, x, y, width, PIN, 3)
                ctx.set_source_rgb(*c)
                ctx.set_line_width(2)
                ctx.stroke()
            continue
        if m.drawing:
            # A drawing whose strokes were all taken back has no place to show.
            if m.strokes:
                strokes(ctx, m.strokes, fit, c)
                badge(ctx, x, y, BADGE, c, note.label(i))
            continue
        ctx.rectangle(x, y, m.width * fit.k, m.height * fit.k)
        ctx.set_source_rgba(*c, 0.14)
        ctx.fill_preserve()
        ctx.set_source_rgb(*c)
        ctx.set_line_width(stroke)
        ctx.stroke()
        badge(ctx, x, y, BADGE, c, note.label(i))


def strokes(ctx, lines, fit, c):
    """The pen keeps its width in share pixels, so a stroke scales with the picture like a box."""
    ctx.save()
    ctx.set_source_rgb(*c)
    ctx.set_line_cap(cairo.LINE_CAP_ROUND)
    ctx.set_line_join(cairo.LINE_JOIN_ROUND)
    for s in lines:
        width = max(1, s.width * fit.k)
        points = [fit.to_view(*p) for p in s.points]
        if len(points) == 1:
            ctx.new_sub_path()
            ctx.arc(*points[0], width / 2, 0, 2 * math.pi)
            ctx.fill()
            continue
        ctx.move_to(*points[0])
        for p in points[1:]:
            ctx.line_to(*p)
        ctx.set_line_width(width)
        ctx.stroke()
    ctx.restore()


def dragging(ctx, x0, y0, x1, y1):
    ctx.rectangle(min(x0, x1), min(y0, y1), abs(x1 - x0), abs(y1 - y0))
    ctx.set_source_rgba(*theme.rgb(theme.ACCENT), 0.1)
    ctx.fill_preserve()
    ctx.set_source_rgb(*theme.rgb(theme.ACCENT))
    ctx.set_line_width(2)
    ctx.set_dash([6, 4])
    ctx.stroke()
    ctx.set_dash([])


def flash(ctx, note, fit, t):
    """A ring that widens and fades around each of a note's marks as t goes from 0 to 1."""
    grow = 4 + 12 * t
    for m in note.marks:
        if m.drawing and not m.strokes:
            continue
        x, y = fit.to_view(m.x, m.y)
        if m.pin:
            ctx.arc(x, y, PIN / 2 + grow, 0, 2 * math.pi)
        else:
            ctx.rectangle(x - grow, y - grow, m.width * fit.k + 2 * grow, m.height * fit.k + 2 * grow)
        ctx.set_source_rgba(*colour(m), 1 - t)
        ctx.set_line_width(3)
        ctx.stroke()


def render(source, box, shown):
    """The part box of the share, scaled as look scales it, with the marks of shown drawn in,
    as PNG base64."""
    x, y, w, h = box
    out = picture.scaled(source, box)
    k = out.get_width() / w
    ctx = cairo.Context(out)
    fit = notes.Fit(k, -x * k, -y * k)
    for note in shown:
        draw(ctx, note, fit)
    return picture.png(out)
