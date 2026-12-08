"""What the person reads, in English or, on a German desktop, in German.

Replies to the MCP server stay English, since an assistant reads them.
"""

import os


def _language():
    for name in ("LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"):
        value = os.environ.get(name, "")
        if value:
            return value.split(":")[0][:2].lower()
    return "en"


GERMAN = _language() == "de"


def pick(english, deutsch):
    return deutsch if GERMAN else english


UNTITLED = pick("Untitled window", "Fenster ohne Titel")
PICK_WINDOW = pick("Window", "Fenster")
PICK_REGION = pick("Region", "Bereich")
PICK_SCREEN = pick("Screen", "Bildschirm")
PICK_WINDOW_TIP = pick("Choose the window to share", "Fenster zum Freigeben wählen")
PICK_REGION_TIP = pick("Choose a region of the screen", "Bereich des Bildschirms wählen")
PICK_SCREEN_TIP = pick("Share a whole screen", "Einen ganzen Bildschirm freigeben")
SCREEN_HINT = pick("Click to share this screen", "Klick, um diesen Bildschirm freizugeben")
NO_TARGET = pick("No target", "Kein Ziel")
START_SHARE = pick("Start sharing", "Freigabe starten")
STOP_SHARE = pick("Stop sharing", "Freigabe beenden")
CLOSE = pick("Close", "Schließen")
MINIMISE = pick("Minimize", "Minimieren")
NOTHING_CHOSEN = pick("Nothing chosen yet", "Noch nichts gewählt")
CLICK_TARGET = pick("Now click the window you want to share.", "Klick jetzt das Fenster an, das du freigeben willst.")
CHOOSE_TARGET = pick("Choose what to share.", "Wähl, was du freigeben willst.")
DOING = pick("Now: ", "Gerade: ")
SHARED = pick("Shared. Carry on as usual.", "Freigegeben. Du kannst normal weiterarbeiten.")
WINDOW_CHOSEN = pick("Window chosen, not shared yet.", "Fenster gewählt, noch nicht freigegeben.")
REGION_CHOSEN = pick("Region chosen, not shared yet.", "Bereich gewählt, noch nicht freigegeben.")
SCREEN_CHOSEN = pick("Screen chosen, not shared yet.", "Bildschirm gewählt, noch nicht freigegeben.")
REGION = pick("Region", "Bereich")
CHOSEN_WINDOW = pick("Chosen window", "Gewähltes Fenster")
LOOKING = pick("Taking a screenshot", "Mache Screenshot")
RIGHT_CLICKING = pick("Right-clicking", "Rechtsklick")
DOUBLE_CLICKING = pick("Double-clicking", "Doppelklick")
CLICKING = pick("Clicking", "Klicke")
SCROLLING = pick("Scrolling", "Scrolle")
TYPING = pick("Typing", "Tippe")
PRESSING = pick("Pressing ", "Drücke ")
PRESSING_KEY = pick("Pressing a key", "Drücke Taste")

PICK_IN_DIALOG = pick("Choose the window in the dialog that opens.", "Wähl das Fenster im Dialog, der gleich aufgeht.")
PICK_SCREEN_IN_DIALOG = pick(
    "Choose the screen in the dialog, then drag a rectangle.",
    "Wähl im Dialog den Bildschirm und zieh dann ein Rechteck auf.")
PICK_WHOLE_SCREEN_IN_DIALOG = pick("Choose the screen in the dialog that opens.",
                                   "Wähl den Bildschirm im Dialog, der gleich aufgeht.")
NO_PORTAL = pick(
    "This desktop doesn't let programs share the screen.",
    "Dieser Desktop erlaubt Programmen keine Bildschirmfreigabe.")

NO_PICTURE = pick(
    "KnightSight can't take a picture of the share right now.",
    "KnightSight kann gerade kein Bild der Freigabe machen.")

PINBOARD = pick("Pinboard", "Pinnwand")
PINBOARD_TIP = pick("Pinboard (Ctrl+Shift+A)", "Pinnwand (Strg+Umschalt+A)")
PINBOARD_ON = pick("Pinboard on. Drag a box, click to set a pin or draw.",
                   "Pinnwand an. Markier eine Stelle, setz eine Nadel oder zeichne.")
FETCHED = pick("Your assistant has fetched your notes.", "Dein Assistent hat deine Notizen abgeholt.")
NEW_NOTE = pick("New note", "Neue Notiz")
NOTE_PLACEHOLDER = pick("What should your assistant know about this spot?",
                        "Was soll dein Assistent zu dieser Stelle wissen?")
AUTHOR_PLACEHOLDER = pick("Your name", "Dein Name")
MORE_SPOTS = pick("Hold Shift to add more spots to this note.", "Mit Umschalt markierst du weitere Stellen dazu.")
SAVE = pick("Save", "Speichern")
DELETE = pick("Delete", "Löschen")
EMPTY_BOARD = pick("Drag a box around a spot, click to set a pin or press S to draw.",
                   "Zieh ein Rechteck um eine Stelle, klick für eine Nadel oder drück S für den Stift.")
STROKE_BACK = pick("Undo stroke", "Strich zurück")
PEN = pick("Pen", "Stift")
PEN_TIP = pick("Draw freehand on the share (S)", "Freihand auf die Freigabe zeichnen (S)")
PEN_WIDTH = pick("Stroke width", "Strichstärke")
PIN_SPOT = pick("Pin", "Nadel")
GO_THERE = pick("Go there", "Hingehen")
SAVE_FILE = pick("Save as file", "Als Datei speichern")
DONE = pick("Done", "Fertig")
CLOSE_PINBOARD = pick("Close pinboard", "Pinnwand schließen")
NEW_PICTURE = pick("Take a new picture", "Neues Bild holen")
FILE_KIND = pick("Pinboard notes", "Pinnwand-Notizen")
FILE_NAME = pick("knightsight-notes.html", "knightsight-notizen.html")


def from_last_time(count):
    if count == 1:
        return pick("1 note from last time is waiting. Share the same window or region again to see it.",
                    "1 Notiz vom letzten Mal wartet. Gib dasselbe Fenster oder denselben Bereich wieder frei, dann siehst du sie.")
    return pick(f"{count} notes from last time are waiting. Share the same window or region again to see them.",
                f"{count} Notizen vom letzten Mal warten. Gib dasselbe Fenster oder denselben Bereich wieder frei, dann siehst du sie.")


def sent(count):
    if count == 1:
        return pick("Sent 1 note. Your assistant can fetch it now.",
                    "1 Notiz gesendet. Dein Assistent kann sie abholen.")
    return pick(f"Sent {count} notes. Your assistant can fetch them now.",
                f"{count} Notizen gesendet. Dein Assistent kann sie abholen.")


def screen(number, width, height):
    """The title of a whole screen, numbered in the system's order of the monitors when known."""
    if number is None:
        return pick(f"Screen ({width} x {height})", f"Bildschirm ({width} x {height})")
    return pick(f"Screen {number} ({width} x {height})", f"Bildschirm {number} ({width} x {height})")


def spots(count):
    return pick(f"{count} spots", f"{count} Stellen")


def area_spot(width, height):
    return pick(f"Area {round(width)} x {round(height)}", f"Bereich {round(width)} x {round(height)}")


def drawing_spot(strokes):
    if strokes == 1:
        return pick("Drawing, 1 stroke", "Zeichnung, 1 Strich")
    return pick(f"Drawing, {strokes} strokes", f"Zeichnung, {strokes} Striche")


def pixels(width):
    number = f"{round(width, 1):.1f}".removesuffix(".0")
    return (number.replace(".", ",") if GERMAN else number) + " px"


def strokes(widths):
    """The widths of a drawing's strokes for the saved page, in the picture's pixels."""
    return f"{drawing_spot(len(widths))}: {', '.join(pixels(w) for w in widths)}"


def note_title(number):
    return pick(f"Note {number}", f"Notiz {number}")


def file_heading(title):
    return pick(f"Pinboard notes on {title}", f"Pinnwand-Notizen zu {title}")


def round_label(number):
    return pick(f"Round {number}", f"Runde {number}")


def picture_of(number, notes):
    """The caption of one of a round's pictures, naming the notes pinned on it."""
    which = pick("note", "Notiz") if len(notes) == 1 else pick("notes", "Notizen")
    return f"{pick('Picture', 'Bild')} {number}: {which} {', '.join(str(n) for n in notes)}"


def from_author(author):
    return pick(f"from {author}", f"von {author}")


KEY_NAMES = (
    {"ctrl": "Strg", "control": "Strg", "strg": "Strg", "shift": "Umschalt", "escape": "Esc", "pageup": "Bild auf",
     "pagedown": "Bild ab", "backspace": "Rücktaste", "delete": "Entf", "del": "Entf"}
    if GERMAN else
    {"control": "Ctrl", "strg": "Ctrl", "escape": "Esc", "pageup": "Page Up", "pagedown": "Page Down"}
)

_ENDS = pick(
    "Ctrl+Alt+Shift+X ends the share at once,\nand so does closing this window.",
    "Strg+Alt+Umschalt+X beendet die Freigabe sofort,\nSchließen beendet sie auch.")

_PINBOARD = pick(
    "Ctrl+Shift+A opens the pinboard while you share.\nMark spots, write a note to them and click Done,\n"
    "then your assistant can fetch them.",
    "Strg+Umschalt+A öffnet beim Freigeben die Pinnwand.\nMarkier Stellen, schreib eine Notiz dazu und\n"
    "klick auf Fertig. Dann kann dein Assistent sie abholen.")

HELP_X11 = pick(
    "Grey frame: chosen, not shared yet.\n"
    "Yellow frame: shared. Looking, clicking and typing happen\nonly inside it, and only when asked.\n"
    "A pulsing frame means something is being done in there. Its top\n"
    "right corner says what, such as \"Typing\" or \"Taking a screenshot\".\n\n"
    "Carry on working as usual. For a click or a key the window comes\n"
    "to the front once mouse and keyboard rest for about a second.\n"
    "Afterwards your own window and pointer go back to where they were.\n"
    "A minimized window comes back behind your other windows\nas soon as your assistant asks for it.\n\n" + _PINBOARD + "\n\n" + _ENDS,
    "Grauer Rahmen: gewählt, aber noch nicht freigegeben.\n"
    "Gelber Rahmen: freigegeben. Angeschaut, geklickt und getippt\nwird nur darin, und erst auf Anfrage.\n"
    "Pulsiert der Rahmen, wird gerade darin gearbeitet. Was genau,\n"
    "steht oben rechts am Rahmen, etwa „Tippe“ oder „Mache Screenshot“.\n\n"
    "Du kannst nebenbei normal weiterarbeiten. Für einen Klick oder\n"
    "eine Taste kommt das Fenster kurz nach vorn, sobald du gut eine\n"
    "Sekunde lang nichts eingibst. Danach sind dein Fenster und dein\n"
    "Mauszeiger wieder da, wo sie waren.\n"
    "Ein minimiertes Fenster kommt hinter deinen anderen Fenstern zurück,\nsobald dein Assistent danach fragt.\n\n" + _PINBOARD + "\n\n" + _ENDS)

HELP_WAYLAND = pick(
    "The frame around this card shows the share. Grey: chosen,\n"
    "not shared yet. Yellow: shared. Looking, clicking and typing\nhappen only inside it, and only when asked.\n"
    "While something is being done, the frame pulses and the\nline under the title says what.\n\n"
    "The desktop moves the real pointer for a click, and keys go to\n"
    "the window last clicked in the share. Keep the shared window\n"
    "uncovered while it works.\n\n" + _PINBOARD + "\n\n" + _ENDS,
    "Der Rahmen um diese Karte zeigt die Freigabe. Grau: gewählt,\n"
    "aber noch nicht freigegeben. Gelb: freigegeben. Angeschaut,\n"
    "geklickt und getippt wird nur darin, und erst auf Anfrage.\n"
    "Wird gerade etwas gemacht, pulsiert der Rahmen, und die Zeile\nunter dem Titel sagt, was.\n\n"
    "Für einen Klick bewegt der Desktop den echten Mauszeiger, und\n"
    "Tasten gehen an das Fenster, das zuletzt in der Freigabe\n"
    "angeklickt wurde. Lass das freigegebene Fenster deshalb\nunverdeckt, solange darin gearbeitet wird.\n\n" + _PINBOARD + "\n\n" + _ENDS)
