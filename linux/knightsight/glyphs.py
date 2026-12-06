"""Line icons drawn in the button's ink, so they follow hover, theme and disabled state."""

import math

import cairo

from .logo import outline

# GlimStone's IconPencil, filled on a 14 unit square.
PENCIL = "M 10.715 -0.001 C 10.5152 -0.001 10.3174 0.0389 10.1332 0.1164 C 9.9502 0.1935 9.7843 0.3061 9.6451 0.4477 L 1.4073 8.6455 C 1.3462 8.7064 1.3018 8.782 1.2785 8.8651 L 0.0185 13.3651 C -0.0302 13.539 0.0187 13.7257 0.1465 13.8535 C 0.2742 13.9812 0.4609 14.0301 0.6348 13.9814 L 5.1348 12.7214 C 5.2179 12.6981 5.2936 12.6537 5.3544 12.5926 L 13.5521 4.3549 L 13.5535 4.3536 C 13.6934 4.2144 13.8045 4.049 13.8804 3.8668 C 13.9566 3.684 13.9958 3.4879 13.9958 3.2899 C 13.9958 3.0919 13.9566 2.8958 13.8804 2.713 C 13.8045 2.5308 13.6934 2.3654 13.5535 2.2262 L 13.5521 2.2249 L 11.7859 0.4487 C 11.6466 0.3066 11.4803 0.1937 11.2968 0.1164 C 11.1126 0.0389 10.9148 -0.001 10.715 -0.001 Z"


def rounded(ctx, x, y, w, h, radius):
    r = min(radius, w / 2, h / 2)
    ctx.new_sub_path()
    ctx.arc(x + w - r, y + r, r, -math.pi / 2, 0)
    ctx.arc(x + w - r, y + h - r, r, 0, math.pi / 2)
    ctx.arc(x + r, y + h - r, r, math.pi / 2, math.pi)
    ctx.arc(x + r, y + r, r, math.pi, 3 * math.pi / 2)
    ctx.close_path()


def _corner(ctx, points):
    ctx.move_to(*points[0])
    for p in points[1:]:
        ctx.line_to(*p)
    ctx.stroke()


def draw(ctx, glyph, s):
    """Draws glyph in the current source colour into the square 0, 0, s, s."""
    ctx.set_line_width(1.6)
    ctx.set_line_join(cairo.LINE_JOIN_ROUND)
    ctx.set_line_cap(cairo.LINE_CAP_ROUND)
    if glyph == "window":
        x, y, w, h = s * 0.06, s * 0.14, s * 0.88, s * 0.72
        rounded(ctx, x, y, w, h, 2.5)
        ctx.stroke()
        ctx.move_to(x, y + s * 0.24)
        ctx.line_to(x + w, y + s * 0.24)
        ctx.stroke()
    elif glyph == "region":
        a, lo, hi = s * 0.3, s * 0.08, s * 0.92
        _corner(ctx, [(lo, lo + a), (lo, lo), (lo + a, lo)])
        _corner(ctx, [(hi - a, lo), (hi, lo), (hi, lo + a)])
        _corner(ctx, [(hi, hi - a), (hi, hi), (hi - a, hi)])
        _corner(ctx, [(lo + a, hi), (lo, hi), (lo, hi - a)])
    elif glyph == "screen":
        x, y, w, h = s * 0.06, s * 0.1, s * 0.88, s * 0.6
        rounded(ctx, x, y, w, h, 2.5)
        ctx.stroke()
        ctx.move_to(s / 2, y + h)
        ctx.line_to(s / 2, s * 0.88)
        ctx.move_to(s * 0.3, s * 0.88)
        ctx.line_to(s * 0.7, s * 0.88)
        ctx.stroke()
    elif glyph == "start":
        ctx.move_to(s * 0.22, s * 0.14)
        ctx.line_to(s * 0.86, s * 0.5)
        ctx.line_to(s * 0.22, s * 0.86)
        ctx.close_path()
        ctx.fill_preserve()
        ctx.stroke()
    elif glyph == "stop":
        rounded(ctx, s * 0.18, s * 0.18, s * 0.64, s * 0.64, 2)
        ctx.fill()
    elif glyph == "info":
        ctx.arc(s / 2, s / 2, s / 2 - 0.8, 0, 2 * math.pi)
        ctx.stroke()
        ctx.arc(s / 2, s * 0.27, 1.1, 0, 2 * math.pi)
        ctx.fill()
        ctx.move_to(s / 2, s * 0.45)
        ctx.line_to(s / 2, s * 0.73)
        ctx.stroke()
    elif glyph == "pin":
        cx, cy, r = s / 2, s * 0.4, s * 0.32
        ctx.arc(cx, cy, r, math.radians(150), math.radians(390))
        ctx.line_to(cx, s * 0.94)
        ctx.close_path()
        ctx.stroke()
        ctx.arc(cx, cy, s * 0.1, 0, 2 * math.pi)
        ctx.fill()
    elif glyph == "refresh":
        c, r, end = s / 2, s * 0.36, math.radians(300)
        ctx.arc(c, c, r, math.radians(30), end)
        ctx.stroke()
        ex, ey = c + r * math.cos(end), c + r * math.sin(end)
        along, out, a = (-math.sin(end), math.cos(end)), (math.cos(end), math.sin(end)), s * 0.22
        ctx.move_to(ex + along[0] * a * 0.6, ey + along[1] * a * 0.6)
        for side in (1, -1):
            ctx.line_to(ex + side * out[0] * a * 0.5 - along[0] * a * 0.4,
                        ey + side * out[1] * a * 0.5 - along[1] * a * 0.4)
        ctx.close_path()
        ctx.fill_preserve()
        ctx.stroke()
    elif glyph == "minimise":
        rounded(ctx, 0, s * 6 / 14, s, s * 2 / 14, s / 14)
        ctx.fill()
    elif glyph == "pen":
        ctx.save()
        ctx.scale(s / 14, s / 14)
        ctx.set_fill_rule(cairo.FILL_RULE_EVEN_ODD)
        outline(ctx, PENCIL)
        ctx.fill()
        ctx.restore()
    elif glyph == "close":
        ctx.save()
        ctx.translate(s / 2, s / 2)
        ctx.rotate(math.pi / 4)
        arm = s * 1.1 / 10
        rounded(ctx, -s / 2, -arm, s, 2 * arm, arm)
        ctx.fill()
        rounded(ctx, -arm, -s / 2, 2 * arm, s, arm)
        ctx.fill()
        ctx.restore()
