"""The pinboard without its window: notes on spots of the share, the rounds handed to the
assistant through the `notes` command, and the file a round can be saved as.

Places are kept in share pixels, the ones look takes its picture in before scaling it down.
"""

import copy
import html
import json
import math
import os
import threading
import time
from dataclasses import dataclass, field

from . import protocol, say

# The colours of the web pinboard: a pin orange, an area violet and a drawing in the pen's pink.
PIN_COLOUR = (255, 131, 43)
AREA_COLOUR = (165, 110, 255)
PEN_COLOUR = (238, 83, 150)
INK = (22, 22, 22)
MARGIN = 24
PIN_BOX = 240
MIN_DRAG = 6
PIN_RADIUS = 12
BADGE_RADIUS = 11
# Each mark of a note gets a letter of its own.
MAX_MARKS = 26
# The widths the pen offers, in share pixels. The one picked last is kept across starts.
PEN_MIN, PEN_MAX, PEN_DEFAULT = 1, 24, 5
# A point of a stroke closer than this to the last one, in view pixels, adds nothing to see.
PEN_STEP = 1.4


@dataclass
class Mark:
    x: int
    y: int
    width: int = 0
    height: int = 0
    drawing = False

    @property
    def pin(self):
        return self.width == 0 and self.height == 0


@dataclass
class Stroke:
    width: float
    points: list


@dataclass
class Drawing:
    """Strokes of the pen as a mark. Its box wraps every point and half the widest stroke."""
    strokes: list = field(default_factory=list)
    drawing = True
    pin = False

    @property
    def box(self):
        points = [p for s in self.strokes for p in s.points]
        if not points:
            return 0, 0, 0, 0
        reach = max(s.width for s in self.strokes) / 2
        left, top = min(p[0] for p in points), min(p[1] for p in points)
        right, bottom = max(p[0] for p in points), max(p[1] for p in points)
        return left - reach, top - reach, right - left + 2 * reach, bottom - top + 2 * reach

    @property
    def x(self):
        return self.box[0]

    @property
    def y(self):
        return self.box[1]

    @property
    def width(self):
        return self.box[2]

    @property
    def height(self):
        return self.box[3]


@dataclass
class Note:
    number: int
    text: str
    author: str
    marks: list
    # The share as it looked when the note was begun, as PNG base64. Without one the note
    # goes on the picture taken when the notes are sent.
    shot: str = None

    def label(self, index):
        """The number for a note's only mark, with a letter in the order they were made for several."""
        if len(self.marks) == 1:
            return str(self.number)
        return f"{self.number}{chr(ord('a') + index)}"


def colour(m):
    return _colour(m.drawing, m.pin)


def _colour(drawing, pin):
    return PEN_COLOUR if drawing else PIN_COLOUR if pin else AREA_COLOUR


def own(m):
    if m.drawing:
        return say.drawing_spot(len(m.strokes))
    return say.PIN_SPOT if m.pin else say.area_spot(m.width, m.height)


def describe(marks):
    """What the note card and the list say about the marks of a note."""
    if len(marks) == 1:
        return own(marks[0])
    return f"{say.spots(len(marks))}: {', '.join(own(m) for m in marks)}"


def stroke_back(marks):
    """Takes the last stroke off the newest drawing that has one. False when there is none."""
    for m in reversed(marks):
        if m.drawing and m.strokes:
            m.strokes.pop()
            return True
    return False


def inked(marks):
    """A drawing whose strokes were all taken back marks nothing, so its note cannot be saved yet."""
    return not any(m.drawing and not m.strokes for m in marks)


def fit_width(width):
    return max(PEN_MIN, min(PEN_MAX, round(width)))


def parse_width(saved):
    try:
        width = float(saved)
    except (TypeError, ValueError):
        return PEN_DEFAULT
    return width if PEN_MIN <= width <= PEN_MAX else PEN_DEFAULT


class Board:
    """The unsent notes. Their numbers keep counting across rounds. Every change also goes to
    the file, so the notes come back after KnightSight ended or crashed. restored says they
    did and no share has taken them over yet."""

    def __init__(self, file=None):
        self.file = file
        self.notes = _pinned(file)
        self.next = max((n.number for n in self.notes), default=0) + 1
        self.restored = bool(self.notes)

    def add(self, text, author, marks, shot=None):
        note = Note(self.next, text, author, copy.deepcopy(list(marks)), shot)
        self.next += 1
        self.notes.append(note)
        self._keep()
        return note

    def update(self, note, text, author, marks):
        note.text, note.author, note.marks = text, author, copy.deepcopy(list(marks))
        self._keep()

    def remove(self, note):
        self.notes.remove(note)
        self._keep()

    def clear(self):
        self.notes = []
        self._keep()

    def forget(self):
        """Drops the notes when another share is chosen. The ones from the last run go to the
        first share chosen, most likely the one they were pinned to."""
        if self.restored:
            self.restored = False
        else:
            self.notes = []
        self._keep()

    def _keep(self):
        """Notes pinned on the same screen have the same picture, which is kept once."""
        if self.file is None:
            return
        kept, shots = [], []
        for n in self.notes:
            entry = {"number": n.number, "text": n.text, "author": n.author, "marks": [_pack(m) for m in n.marks]}
            if n.shot is not None:
                if n.shot not in shots:
                    shots.append(n.shot)
                entry["shot"] = shots.index(n.shot)
            kept.append(entry)
        _write(self.file, {"notes": kept, "shots": shots})


def _pack(m):
    if m.drawing:
        return {"strokes": [{"width": s.width, "points": [list(p) for p in s.points]} for s in m.strokes]}
    return vars(m)


def _unpack(m):
    if "strokes" in m:
        return Drawing([Stroke(float(s["width"]), [(float(p[0]), float(p[1])) for p in s["points"]])
                        for s in m["strokes"]])
    return Mark(int(m["x"]), int(m["y"]), int(m["width"]), int(m["height"]))


def _pinned(file):
    """The notes kept in file. Notes kept by an earlier version carry a kind, which is left out."""
    if file is None:
        return []
    try:
        with open(file, encoding="utf-8") as f:
            saved = json.load(f)
        shots = saved["shots"] if "shots" in saved else []
        return [Note(int(n["number"]), str(n["text"]), str(n["author"]), [_unpack(m) for m in n["marks"]],
                     str(shots[n["shot"]]) if "shot" in n else None)
                for n in saved["notes"]]
    except (OSError, ValueError, KeyError, TypeError, IndexError):
        return []


def _write(file, content):
    """Written beside the file and then swapped in, so a crash in between leaves the old
    content or the new one, never half of it. Should the disk refuse, it still waits in memory."""
    part = file + ".part"
    try:
        os.makedirs(os.path.dirname(file), exist_ok=True)
        with open(part, "w", encoding="utf-8") as f:
            json.dump(content, f)
        os.replace(part, file)
    except OSError:
        pass


class Gate:
    """Lets one call through per span of seconds. On Wayland one press of the pinboard key
    can arrive twice, from the desktop's shortcut and from the window's own."""

    def __init__(self, span, clock=time.monotonic):
        self.span, self.clock, self.last = span, clock, None

    def open(self):
        now = self.clock()
        if self.last is not None and now - self.last < self.span:
            return False
        self.last = now
        return True


class Fit:
    """How share pixels land in a view: scaled by k, then moved by x, y."""

    def __init__(self, k, x=0.0, y=0.0):
        self.k, self.x, self.y = k, x, y

    @classmethod
    def inside(cls, width, height, view_width, view_height):
        """The picture of a share of width x height, as large as it fits and centred."""
        k = min(view_width / width, view_height / height)
        return cls(k, (view_width - width * k) / 2, (view_height - height * k) / 2)

    def to_view(self, x, y):
        return self.x + x * self.k, self.y + y * self.k

    def to_share(self, x, y, width, height):
        """The share pixel under a point of the view, held to the share's edges."""
        return (max(0, min(width, round((x - self.x) / self.k))),
                max(0, min(height, round((y - self.y) / self.k))))


def _on(fit, point, width, height):
    """Whether a point of the view lies on the picture of the share."""
    left, top = fit.to_view(0, 0)
    right, bottom = fit.to_view(width, height)
    return left <= point[0] <= right and top <= point[1] <= bottom


def mark(fit, start, end, width, height):
    """The mark a press at start and a release at end make: a pin for a short move, else a box.
    None for a click or a drag in the empty band beside the picture."""
    if math.dist(start, end) < MIN_DRAG:
        if not _on(fit, start, width, height):
            return None
        return Mark(*fit.to_share(*start, width, height))
    (x0, y0), (x1, y1) = fit.to_share(*start, width, height), fit.to_share(*end, width, height)
    if x0 == x1 or y0 == y1:
        return None
    return Mark(min(x0, x1), min(y0, y1), abs(x1 - x0), abs(y1 - y0))


def _under(m, fit, x, y, boxes):
    if m.drawing and not m.strokes:
        return False
    left, top = fit.to_view(m.x, m.y)
    if m.pin:
        return math.dist((x, y), (left, top)) <= PIN_RADIUS + 2
    right, bottom = left + m.width * fit.k, top + m.height * fit.k
    return (boxes and left - 3 <= x <= right + 3 and top - 3 <= y <= bottom + 3
            or math.dist((x, y), (left, top)) <= BADGE_RADIUS + 2)


def hit(notes, fit, x, y, boxes=True):
    """The note and its mark under a point of the view, the newest on top, or None. Without
    boxes only the badges count, so the pen can draw across a box."""
    for note in reversed(notes):
        for m in reversed(note.marks):
            if _under(m, fit, x, y, boxes):
                return note, m
    return None


def gesture(shown, editing, fit, start, end, width, height, shift):
    """What a press at start and a release at end do on a share of width x height, as
    ("edit", note), ("new", mark), ("add", mark) or ("drop", mark), or None for nothing.

    shown are the notes on the share with editing, the one open in the editor, among them.
    Shift adds marks to that note and takes them off again, down to the last.
    """
    moved = math.dist(start, end) >= MIN_DRAG
    under = None if moved else hit(shown, fit, *start)
    if shift and editing is not None:
        if under is not None and under[0] is editing:
            return ("drop", under[1]) if len(editing.marks) > 1 else None
        spot = mark(fit, start, end, width, height)
        if spot is None or len(editing.marks) >= MAX_MARKS:
            return None
        return "add", spot
    if under is not None:
        return None if under[0] is editing else ("edit", under[0])
    spot = mark(fit, start, end, width, height)
    return None if spot is None else ("new", spot)


def pen(shown, editing, fit, start, width, height, shift, dirty):
    """What a press with the pen at start does, as ("draw", drawing) for a stroke into a drawing
    of the open note, ("add", drawing) for a new drawing added to it, ("edit", note), ("new",
    drawing) for a note of its own, or None to leave the open note be.

    Strokes go into the open note's last drawing. With Shift a note without one gets a new
    drawing, without Shift unsaved changes keep it open.
    """
    if editing is not None:
        drawings = [m for m in editing.marks if m.drawing]
        if drawings:
            return "draw", drawings[-1]
        if shift:
            return ("add", Drawing()) if len(editing.marks) < MAX_MARKS else None
        if dirty:
            return None
    if not _on(fit, start, width, height):
        return None
    under = hit(shown, fit, *start, boxes=False)
    if under is not None:
        return None if under[0] is editing else ("edit", under[0])
    return "new", Drawing()


def extend(stroke, fit, x, y, width, height):
    """Adds the share pixel under x, y of the view to stroke, held to the share, unless it lies
    too close to the last point to show. True when it was added."""
    at = fit.to_share(x, y, width, height)
    if math.dist(at, stroke.points[-1]) * fit.k < PEN_STEP:
        return False
    stroke.points.append(at)
    return True


def beside(area, size, screen, gap):
    """Where a window of size goes next to the share on a screen of that size: right of it,
    else left of it, else over its right edge, and level with its top as far as the screen allows."""
    width, height = size
    if area.right + gap + width <= screen[0]:
        x = area.right + gap
    elif area.x - gap - width >= 0:
        x = area.x - gap - width
    else:
        x = screen[0] - gap - width
    return x, max(0, min(area.y, screen[1] - height))


def overlaps(a, b):
    return a.x < b.right and b.x < a.right and a.y < b.bottom and b.y < a.bottom


def crop_box(m, width, height):
    """What a mark's crop shows: the box with a margin around it, or a square around a pin,
    held to the share. None when the spot lies outside a share that has shrunk since."""
    if m.pin:
        half = PIN_BOX // 2
        left, top, right, bottom = m.x - half, m.y - half, m.x + half, m.y + half
    else:
        left, top = m.x - MARGIN, m.y - MARGIN
        right, bottom = m.x + m.width + MARGIN, m.y + m.height + MARGIN
    # A drawing's box lies between pixels.
    left, top = max(0, math.floor(left)), max(0, math.floor(top))
    right, bottom = min(width, math.ceil(right)), min(height, math.ceil(bottom))
    if right <= left or bottom <= top:
        return None
    return left, top, right - left, bottom - top


def place(m, scale):
    """A mark as the protocol sends it, placed in the round's picture."""
    out = {"x": round(m.x * scale), "y": round(m.y * scale)}
    if m.pin:
        out["pin"] = True
    else:
        out["width"] = round(m.width * scale)
        out["height"] = round(m.height * scale)
    if m.drawing:
        out["drawing"] = True
        out["strokes"] = [{"width": round(s.width * scale, 1),
                           "points": [[round(x * scale), round(y * scale)] for x, y in s.points]}
                          for s in m.strokes]
    return out


def sent_now():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def assemble(title, pinned, shot, render, sent):
    """The fields of a round. pinned pairs each note with the picture it was pinned on, shot is
    the one taken when the notes are sent, and render(picture, box, notes) gives the part box of
    a picture with the marks of notes drawn in as PNG base64. Pictures are cairo surfaces.

    Notes on the same picture share its overview. A round with more than one lists them all,
    and each note says which one it is on.
    """
    pictures = []
    for _note, p in pinned:
        if all(p is not q for q in pictures):
            pictures.append(p)
    pictures = pictures or [shot]
    overviews = []
    for p in pictures:
        on = [note for note, q in pinned if q is p]
        w, h = p.get_width(), p.get_height()
        pw, ph = protocol.picture_size(w, h)
        overviews.append({"image": render(p, (0, 0, w, h), on), "width": pw, "height": ph,
                          "notes": [n.number for n in on]})
    entries = []
    for note, p in pinned:
        w, h = p.get_width(), p.get_height()
        scale = protocol.scale(w, h)
        spots = []
        for i, m in enumerate(note.marks):
            spot = {"label": note.label(i), **place(m, scale)}
            box = crop_box(m, w, h)
            if box:
                spot["image"] = render(p, box, [note])
            spots.append(spot)
        entry = {"number": note.number, "text": note.text, "author": note.author, "marks": spots}
        if len(pictures) > 1:
            entry["picture"] = next(i for i, q in enumerate(pictures, 1) if q is p)
        entries.append(entry)
    first = overviews[0]
    fields = {"sent": sent, "title": title, "width": first["width"], "height": first["height"],
              "image": first["image"], "notes": entries}
    if len(overviews) > 1:
        fields["pictures"] = overviews
    return fields


class Rounds:
    """The rounds sent and which the assistant has. The request thread reads them while the
    panel's thread sends. Each one also waits in a file of the folder until the assistant
    confirms it has read it, so KnightSight ending or crashing before then does not lose it.
    An assistant that does not confirm gets a round once."""

    def __init__(self, folder=None):
        self.lock = threading.Lock()
        self.folder = folder
        self.waiting = _waiting(folder)
        self.latest = self.waiting[-1][0] if self.waiting else None
        self.count = self.latest["round"] if self.latest else 0
        self.handed = 0

    @property
    def read(self):
        with self.lock:
            return self.latest is not None and self.handed >= self.latest["round"]

    def send(self, fields):
        with self.lock:
            self.count += 1
            self.latest = {"ok": True, "round": self.count, **fields}
            file = None
            if self.folder is not None:
                file = os.path.join(self.folder, "sent", f"{self.count}.json")
                _write(file, self.latest)
            self.waiting.append((self.latest, file))
            return self.count

    def answer(self, unread, confirms=False):
        """The oldest round not confirmed yet. Without one, unread answers with the number of
        the last round alone, which is what the MCP server waits on, and a plain ask brings
        the last round again."""
        with self.lock:
            if not self.waiting:
                return {"ok": True, "round": self.count} if unread or self.latest is None else self.latest
            fields = self.waiting[0][0]
            self.handed = max(self.handed, fields["round"])
            if not confirms:
                self._settle(fields["round"])
            return fields

    def confirm(self, number):
        with self.lock:
            self._settle(number)

    def _settle(self, number):
        for fields, file in [w for w in self.waiting if w[0]["round"] <= number]:
            self.waiting.remove((fields, file))
            if file is not None:
                try:
                    os.remove(file)
                except OSError:
                    pass


def _waiting(folder):
    """The rounds in the folder, oldest first. round.json is where 1.1.2 kept its single round."""
    if folder is None:
        return []
    files = [os.path.join(folder, "round.json")]
    sent = os.path.join(folder, "sent")
    if os.path.isdir(sent):
        files += [os.path.join(sent, name) for name in os.listdir(sent) if name.endswith(".json")]
    found = []
    for file in files:
        try:
            with open(file, encoding="utf-8") as f:
                fields = json.load(f)
        except (OSError, ValueError):
            continue
        if isinstance(fields, dict) and isinstance(fields.get("round"), int):
            found.append((fields, file))
    return sorted(found, key=lambda w: w[0]["round"])


def _settings(folder):
    try:
        with open(os.path.join(folder, "pinboard.json"), encoding="utf-8") as f:
            saved = json.load(f)
    except (OSError, ValueError):
        return {}
    return saved if isinstance(saved, dict) else {}


def _setting(folder, key, value):
    saved = _settings(folder)
    saved[key] = value
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, "pinboard.json"), "w", encoding="utf-8") as f:
        json.dump(saved, f)


def load_author(folder):
    value = _settings(folder).get("author")
    return value if isinstance(value, str) else ""


def save_author(folder, author):
    _setting(folder, "author", author)


def load_pen_width(folder):
    return parse_width(_settings(folder).get("PenWidth"))


def save_pen_width(folder, width):
    _setting(folder, "PenWidth", fit_width(width))


PAGE = """<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{heading}</title>
<style>
:root {{ color-scheme: light dark; --ground: #f4f4f4; --surface: #ffffff; --text: #161616; --muted: #6f6f6f; }}
@media (prefers-color-scheme: dark) {{
  :root {{ --ground: #161616; --surface: #262626; --text: #f4f4f4; --muted: #8d8d8d; }}
}}
body {{ margin: 0; padding: 32px 16px; background: var(--ground); color: var(--text);
  font: 15px/1.5 "Noto Sans", system-ui, sans-serif; }}
main {{ max-width: 1000px; margin: 0 auto; }}
h1 {{ font-size: 22px; font-weight: 600; margin: 0 0 4px; }}
.muted {{ color: var(--muted); font-size: 13px; }}
img {{ display: block; max-width: 100%; height: auto; border-radius: 6px; }}
.card {{ background: var(--surface); border-radius: 10px; padding: 16px; margin-top: 16px; }}
.note {{ display: grid; grid-template-columns: 28px 1fr; gap: 4px 12px; }}
.badge {{ min-width: 24px; height: 24px; padding: 0 6px; box-sizing: border-box; border-radius: 12px; color: {ink};
  font-size: 12px; font-weight: 600; display: flex; align-items: center; justify-content: center;
  box-shadow: 0 0 0 2px #fff; }}
.note p {{ margin: 0; white-space: pre-wrap; }}
.crop {{ grid-column: 2; margin: 8px 0 0; display: flex; flex-direction: column; align-items: flex-start; gap: 6px; }}
.picture {{ margin: 16px 0 0; display: flex; flex-direction: column; gap: 8px; }}
</style>
</head>
<body>
<main>
<h1>{heading}</h1>
<div class="muted">{round} &middot; {sent}</div>
{pictures}
{notes}
</main>
</body>
</html>
"""

NOTE = """<div class="card note">
<div class="badge" style="background: {colour}">{number}</div>
<div>{author}<p>{text}</p></div>
{crops}</div>"""

SHOT = """<div class="card"><img src="data:image/png;base64,{image}" alt="{title}"></div>"""

PICTURE = """<figure class="card picture"><img src="data:image/png;base64,{image}" alt="{caption}">
<figcaption class="muted">{caption}</figcaption></figure>"""

CROP = """<figure class="crop"><div class="badge" style="background: {colour}">{label}</div>
<img src="data:image/png;base64,{image}" alt="{label}">{caption}</figure>"""


def _web(colour):
    return "#%02x%02x%02x" % colour


def _shown(spot):
    """The colour of a mark as the round has it."""
    return _colour(spot.get("drawing", False), spot.get("pin", False))


def _caption(spot):
    if "strokes" not in spot:
        return ""
    line = say.strokes([s["width"] for s in spot["strokes"]])
    return f'<figcaption class="muted">{html.escape(line)}</figcaption>'


def page(fields, number):
    """The round as one HTML file with its pictures inside, labelled in the person's language."""
    parts = []
    for n in fields["notes"]:
        author = f'<div class="muted">{html.escape(say.from_author(n["author"]))}</div>' if n["author"] else ""
        crops = "\n".join(CROP.format(colour=_web(_shown(m)), label=m["label"], image=m["image"], caption=_caption(m))
                          for m in n["marks"] if "image" in m)
        parts.append(NOTE.format(colour=_web(_shown(n["marks"][0])), number=n["number"], author=author,
                                 text=html.escape(n["text"]), crops=crops))
    if "pictures" in fields:
        pictures = "\n".join(PICTURE.format(image=p["image"], caption=html.escape(say.picture_of(i, p["notes"])))
                             for i, p in enumerate(fields["pictures"], 1))
    else:
        pictures = SHOT.format(image=fields["image"], title=html.escape(fields["title"]))
    sent = fields["sent"].replace("T", " ").replace("Z", " UTC")
    return PAGE.format(lang="de" if say.GERMAN else "en", heading=html.escape(say.file_heading(fields["title"])),
                       round=html.escape(say.round_label(number)), sent=sent, pictures=pictures, ink=_web(INK),
                       notes="\n".join(parts))
