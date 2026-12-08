import AppKit
import KnightSightCore

/// The pinboard over the share: a veil that takes the marks, a card that writes one note, a
/// card that lists them all and the pen's widths while the pen is in hand. The cards are child
/// windows of the veil, so they stay above it wherever the veil is ordered.
final class Pinboard {
    var onClose: () -> Void = {}
    var onDone: () -> Void = {}
    var onSaveFile: () -> Void = {}
    /// Takes a picture of the share as it looks, without the pinboard, and hands it over on the
    /// main thread, or nil where it cannot be taken.
    var picture: (@escaping (Shot?) -> Void) -> Void = { $0(nil) }
    var sending = false { didSet { refresh() } }
    private(set) var isOpen = false

    private let board: Board
    private let say: Say
    private let overlay = BoardWindow.make(), listCard = BoardWindow.make(), editorCard = BoardWindow.make(), widthsCard = BoardWindow.make()
    private let canvas = BoardView(frame: .zero)
    private let list: BoardList
    private let editor: NoteEditor
    private let widths: PenWidths
    private var editing: Draft?
    /// The box the note card was put beside, in points from the share's top left, so a drawing
    /// that grows under it does not push it around. Nil while no card is open.
    private var anchor: CGRect?
    private var marksChanged = false
    /// The share as it looked when the new note in the editor was begun, once the picture is in.
    private var shot: Shot?
    /// Counts the pictures asked for, so one that arrives after its note was closed is let go.
    private var asked = 0
    private var pen = false
    private var area = CGRect.zero

    init(board: Board, say: Say) {
        self.board = board
        self.say = say
        list = BoardList(say: say)
        editor = NoteEditor(say: say)
        widths = PenWidths(say: say)
        overlay.contentView = canvas
        listCard.contentView = list
        editorCard.contentView = editor
        widthsCard.contentView = widths
        for card in [listCard, editorCard, widthsCard] { card.hasShadow = true }

        canvas.onMark = { [weak self] mark in self?.create(mark) }
        canvas.onAddMark = { [weak self] mark in self?.change { $0.add(mark) } }
        canvas.onRemoveMark = { [weak self] i in self?.change(anchoring: true) { $0.remove(at: i) } }
        canvas.onPick = { [weak self] number in self?.edit(number) }
        canvas.onInk = { [weak self] p, shift, hit in self?.ink(at: p, adding: shift, hit: hit) ?? false }
        canvas.onInkMove = { [weak self] p in self?.extend(to: p) }
        canvas.onInkEnd = { [weak self] in self?.inkEnded() }
        list.rows.onGo = { [weak self] number in
            self?.edit(number)
            self?.canvas.flash(number)
        }
        list.pen.onPress = { [weak self] in self?.togglePen() }
        list.close.onPress = { [weak self] in self?.onClose() }
        // A note still open with text goes along, so Done never loses what was typed.
        list.saveFile.onPress = { [weak self] in
            self?.save()
            self?.onSaveFile()
        }
        list.done.onPress = { [weak self] in
            self?.save()
            self?.onDone()
        }
        editor.close.onPress = { [weak self] in self?.closeEditor() }
        editor.saveButton.onPress = { [weak self] in self?.save() }
        editor.deleteButton.onPress = { [weak self] in self?.deleteNote() }
        editor.back.onPress = { [weak self] in self?.takeBack() }
        editor.onChange = { [weak self] in self?.refresh() }
        for window in [overlay, listCard, editorCard, widthsCard] {
            window.onKey = { [weak self] event in self?.key(event) ?? false }
        }
        refresh()
    }

    /// Every window of the pinboard, which pictures and clicks pass through.
    var windows: [NSWindow] { [overlay, listCard, editorCard, widthsCard] }

    /// The windows on the screen, the veil first.
    var shown: [NSWindow] { windows.filter(\.isVisible) }

    var cards: [NSWindow] { [listCard, editorCard, widthsCard].filter(\.isVisible) }

    func open() {
        isOpen = true
        refresh()
    }

    /// The notes stay and show again on the next open.
    func close() {
        isOpen = false
        editing = nil
        anchor = nil
        hide()
        refresh()
    }

    /// Lays the veil over the share, given in points from the top left, and the cards beside it.
    func follow(_ area: CGRect) {
        self.area = area
        let frame = Screens.flip(area)
        if overlay.frame != frame { overlay.setFrame(frame, display: true) }
        if !overlay.isVisible { overlay.orderFrontRegardless() }
        let screen = Screens.visible(for: area)
        let listAt = place(listCard, size: list.size, beside: area, within: screen)
        if pen {
            let button = list.pen.frame.offsetBy(dx: listAt.x, dy: listAt.y)
            put(widthsCard, CGRect(origin: Placement.over(button, size: PenWidths.size, within: screen), size: PenWidths.size))
        } else if widthsCard.isVisible {
            conceal(widthsCard)
        }
        if let anchor {
            let spot = anchor.offsetBy(dx: area.minX, dy: area.minY).insetBy(dx: -14, dy: -14)
            place(editorCard, size: editor.size, beside: spot, within: screen)
        }
        canvas.advance()
    }

    /// While the share is out of sight. The pinboard stays open.
    func hide() {
        for card in [editorCard, listCard, widthsCard] where card.isVisible { conceal(card) }
        if overlay.isVisible { overlay.orderOut(nil) }
    }

    @discardableResult
    private func place(_ card: NSWindow, size: CGSize, beside spot: CGRect, within screen: CGRect) -> CGPoint {
        let origin = Placement.beside(spot, size: size, within: screen)
        put(card, CGRect(origin: origin, size: size))
        return origin
    }

    /// The frame counts in points from the top left.
    private func put(_ card: NSWindow, _ frame: CGRect) {
        let flipped = Screens.flip(frame)
        if card.frame != flipped {
            card.setFrame(flipped, display: true)
            card.invalidateShadow()
        }
        if !card.isVisible {
            card.orderFrontRegardless()
            overlay.addChildWindow(card, ordered: .above)
        }
    }

    private func conceal(_ card: NSWindow) {
        overlay.removeChildWindow(card)
        card.orderOut(nil)
    }

    private func refresh() {
        let notes = board.notes
        canvas.notes = notes
        redraw()
        if let editing {
            editor.place = say.describe(editing.marks)
            editor.showDrawing(editing.drawn, canTakeBack: editing.canTakeBack, ready: editing.ready)
        }
        list.show(notes, typed: editing != nil && editor.saveButton.isEnabled, sending: sending)
    }

    /// The veil alone, which is all a stroke being drawn changes.
    private func redraw() {
        canvas.open = editing.map { (number: $0.number, marks: $0.marks) }
        canvas.needsDisplay = true
    }

    private func create(_ mark: Mark) {
        editing = Draft(number: nil, marks: [mark])
        marksChanged = false
        openNew()
    }

    private func openNew() {
        shot = nil
        asked += 1
        let mine = asked
        picture { [weak self] shot in
            guard let self, asked == mine else { return }
            self.shot = shot
        }
        editor.load(title: say.newNote, text: "", author: UserDefaults.standard.string(forKey: "author") ?? "", existing: false)
        showEditor()
    }

    private func edit(_ number: Int) {
        guard let note = board.notes.first(where: { $0.number == number }) else { return }
        editing = Draft(number: number, marks: note.marks)
        marksChanged = false
        editor.load(title: say.noteTitle(number), text: note.text, author: note.author, existing: true)
        showEditor()
    }

    // Typing needs KnightSight in front, which a click on the veil alone does not ask for.
    private func showEditor() {
        anchor = editing?.marks[0].box
        refresh()
        follow(area)
        NSApp.activate(ignoringOtherApps: true)
        editorCard.makeKey()
        editor.focus()
    }

    // The click on the veil took the keyboard from the note, which gets it back with its
    // cursor where it was.
    private func change(anchoring: Bool = false, _ edit: (inout Draft) -> Bool) {
        guard var draft = editing else { return }
        if edit(&draft) {
            editing = draft
            marksChanged = true
            if anchoring { anchor = draft.marks[0].box }
            refresh()
        } else {
            NSSound.beep()
        }
        editorCard.makeKey()
    }

    // The pen draws into the drawing of the open note, with Shift into a new drawing beside its
    // other marks, or else starts a note of its own. A press on a badge still opens that note,
    // and a note with unsaved changes keeps its card. Says whether a stroke began.
    private func ink(at p: CGPoint, adding: Bool, hit: Int?) -> Bool {
        let stroke = Stroke(width: widths.value, points: [p])
        if var draft = editing, draft.drawn || adding {
            guard draft.draw(stroke) else {
                NSSound.beep()
                editorCard.makeKey()
                return false
            }
            editing = draft
            marksChanged = true
            redraw()
            return true
        }
        if editing != nil && (editor.dirty || marksChanged) {
            editorCard.makeKey()
            return false
        }
        if let hit {
            edit(hit)
            return false
        }
        if editing != nil { closeEditor() }
        editing = Draft(number: nil, marks: [Mark(strokes: [stroke])])
        marksChanged = false
        redraw()
        return true
    }

    private func extend(to p: CGPoint) {
        editing?.extend(to: p)
        redraw()
    }

    // A new drawing gets its card once the first stroke is done.
    private func inkEnded() {
        guard editing != nil else { return }
        if anchor == nil {
            openNew()
        } else {
            refresh()
            editorCard.makeKey()
        }
    }

    private func takeBack() {
        guard editing?.takeBack() == true else { return }
        marksChanged = true
        refresh()
        editorCard.makeKey()
    }

    private func togglePen() {
        pen.toggle()
        canvas.pen = pen
        list.pen.filled = pen ? Theme.accent : nil
        if overlay.isVisible { follow(area) }
    }

    private func closeEditor() {
        editing = nil
        anchor = nil
        marksChanged = false
        shot = nil
        asked += 1
        conceal(editorCard)
        refresh()
    }

    private func save() {
        guard let editing, editing.ready else { return }
        let text = editor.text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        let author = editor.author.trimmingCharacters(in: .whitespaces)
        UserDefaults.standard.set(author, forKey: "author")
        if let number = editing.number {
            board.update(number, text: text, author: author, marks: editing.marks)
        } else {
            board.add(text, author: author, marks: editing.marks, shot: shot)
        }
        closeEditor()
    }

    private func deleteNote() {
        if let number = editing?.number { board.remove(number) }
        closeEditor()
    }

    // Escape closes the note or puts the pen down, Cmd+Return saves the note. S picks the pen
    // up or puts it down anywhere but on the note card, where it is typed. Cmd+Z in an empty
    // note has no text to take back, so it takes back the last stroke.
    private func key(_ event: NSEvent) -> Bool {
        let flags = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        if event.keyCode == 53 {
            if editing != nil {
                closeEditor()
            } else if pen {
                togglePen()
            } else {
                return false
            }
            return true
        }
        if event.window !== editorCard, flags.subtracting(.capsLock).isEmpty, event.charactersIgnoringModifiers?.lowercased() == "s" {
            if !event.isARepeat { togglePen() }
            return true
        }
        guard let editing else { return false }
        if flags == .command, event.charactersIgnoringModifiers == "z", editing.canTakeBack, editor.blank {
            takeBack()
            return true
        }
        guard event.keyCode == KeyCode.returnKey || event.keyCode == 76, event.modifierFlags.contains(.command) else { return false }
        if editor.saveButton.isEnabled { save() }
        return true
    }
}

/// A window of the pinboard. Unlike the marks it takes the mouse, and it can become key, so a
/// note can be typed. onKey sees each key first and says whether it took it.
final class BoardWindow: NSWindow {
    var onKey: (NSEvent) -> Bool = { _ in false }

    static func make() -> BoardWindow {
        let window = BoardWindow(contentRect: .zero, styleMask: .borderless, backing: .buffered, defer: false)
        window.isOpaque = false
        window.backgroundColor = .clear
        window.hasShadow = false
        // A window that is clear in places would let the mouse through there.
        window.ignoresMouseEvents = false
        window.acceptsMouseMovedEvents = true
        window.isReleasedWhenClosed = false
        window.collectionBehavior = [.canJoinAllSpaces, .stationary, .ignoresCycle, .fullScreenAuxiliary]
        return window
    }

    override var canBecomeKey: Bool { true }

    override func sendEvent(_ event: NSEvent) {
        if event.type == .keyDown && onKey(event) { return }
        super.sendEvent(event)
    }

    // The app has no Edit menu, which is what turns these keys into editing in a text field.
    private static let editing: [String: Selector] = [
        "x": #selector(NSText.cut(_:)), "c": #selector(NSText.copy(_:)),
        "v": #selector(NSText.paste(_:)), "a": #selector(NSText.selectAll(_:)),
    ]

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        if onKey(event) { return true }
        if event.modifierFlags.intersection(.deviceIndependentFlagsMask) == .command,
           let action = event.charactersIgnoringModifiers.flatMap({ BoardWindow.editing[$0] }),
           NSApp.sendAction(action, to: nil, from: self) {
            return true
        }
        return super.performKeyEquivalent(with: event)
    }
}

/// The veil over the share. It shows the marks and takes new ones: a drag of at least six
/// points draws a rectangle, anything shorter sets a pin, and a click on a mark opens its note.
/// With Shift held while a note is open, a new mark joins that note and a click on one of its
/// own marks takes that mark away. With the pen in hand a press starts a stroke and the drag
/// draws it, once onInk lets it.
final class BoardView: NSView {
    static let flashTime: TimeInterval = 0.9

    var notes: [Note] = []
    /// The note in the editor with its marks as they stand, which show in place of the saved
    /// ones. A new note has no number.
    var open: (number: Int?, marks: [Mark])?
    var pen = false
    var onMark: (Mark) -> Void = { _ in }
    var onAddMark: (Mark) -> Void = { _ in }
    var onRemoveMark: (Int) -> Void = { _ in }
    var onPick: (Int) -> Void = { _ in }
    /// Gets the point, whether Shift is held and the note with a mark there.
    var onInk: (CGPoint, Bool, Int?) -> Bool = { _, _, _ in false }
    var onInkMove: (CGPoint) -> Void = { _ in }
    var onInkEnd: () -> Void = {}
    private var hovered: Int?
    private var start: (point: CGPoint, adding: Bool)?
    private var draft: CGRect?
    /// The last point of the stroke being drawn.
    private var inking: CGPoint?
    private var flashing: (number: Int, until: Date)?

    override init(frame: NSRect) {
        super.init(frame: frame)
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .cursorUpdate, .activeAlways, .inVisibleRect], owner: self))
    }

    required init?(coder: NSCoder) {
        fatalError("BoardView is built in code")
    }

    override var isFlipped: Bool { true }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    func flash(_ number: Int) {
        flashing = (number, Date().addingTimeInterval(BoardView.flashTime))
        needsDisplay = true
    }

    /// Called every tick, so the flash fades.
    func advance() {
        guard let flashing else { return }
        if flashing.until < Date() { self.flashing = nil }
        needsDisplay = true
    }

    /// The saved notes as they show, the open one with its marks as they stand.
    private var shown: [Note] {
        notes.map { note in
            guard let open, note.number == open.number else { return note }
            var edited = note
            edited.marks = open.marks
            return edited
        }
    }

    private func point(_ event: NSEvent) -> CGPoint {
        let p = convert(event.locationInWindow, from: nil)
        return CGPoint(x: min(max(p.x, 0), bounds.width), y: min(max(p.y, 0), bounds.height))
    }

    private func near(_ a: CGPoint, _ b: CGPoint, _ distance: CGFloat) -> Bool {
        let dx = a.x - b.x, dy = a.y - b.y
        return dx * dx + dy * dy <= distance * distance
    }

    /// A pin or a badge counts near its point, a rectangle or a drawing anywhere on its box.
    private func hits(_ mark: Mark, _ p: CGPoint) -> Bool {
        let box = mark.box
        return !mark.isEmpty && (near(p, box.origin, 14) || (box.size != .zero && box.insetBy(dx: -4, dy: -4).contains(p)))
    }

    /// The topmost note with a mark at the point.
    private func note(at p: CGPoint) -> Int? {
        shown.last { note in note.marks.contains { hits($0, p) } }?.number
    }

    private func cursor(at p: CGPoint) -> NSCursor {
        note(at: p) == nil ? .crosshair : .pointingHand
    }

    override func cursorUpdate(with event: NSEvent) {
        cursor(at: point(event)).set()
    }

    override func mouseMoved(with event: NSEvent) {
        let p = point(event)
        let over = note(at: p)
        if over != hovered {
            hovered = over
            needsDisplay = true
        }
        cursor(at: p).set()
    }

    override func mouseExited(with event: NSEvent) {
        hovered = nil
        needsDisplay = true
    }

    override func mouseDown(with event: NSEvent) {
        let p = point(event), shift = event.modifierFlags.contains(.shift)
        if pen {
            inking = onInk(p, shift, note(at: p)) ? p : nil
            return
        }
        start = (p, open != nil && shift)
    }

    override func mouseDragged(with event: NSEvent) {
        let p = point(event)
        if let last = inking {
            // A point this close to the last adds nothing to the line.
            guard !near(p, last, 1.4) else { return }
            inking = p
            onInkMove(p)
            return
        }
        guard let start else { return }
        let from = start.point
        guard draft != nil || !near(p, from, 6) else { return }
        draft = CGRect(x: min(from.x, p.x), y: min(from.y, p.y), width: max(1, abs(p.x - from.x)), height: max(1, abs(p.y - from.y)))
        needsDisplay = true
    }

    override func mouseUp(with event: NSEvent) {
        if inking != nil {
            inking = nil
            onInkEnd()
            return
        }
        guard let start else { return }
        self.start = nil
        let at = start.point
        if let draft {
            self.draft = nil
            if start.adding { onAddMark(Mark(draft)) } else { onMark(Mark(draft)) }
        } else if start.adding, let own = open?.marks.lastIndex(where: { hits($0, at) }) {
            onRemoveMark(own)
        } else if start.adding {
            onAddMark(Mark(CGRect(origin: at, size: .zero)))
        } else if let hit = note(at: at) {
            onPick(hit)
        } else {
            onMark(Mark(CGRect(origin: at, size: .zero)))
        }
        needsDisplay = true
    }

    override func draw(_ dirtyRect: NSRect) {
        NSColor.black.withAlphaComponent(0.08).setFill()
        bounds.fill(using: .copy)
        let shown = self.shown
        for note in shown {
            let wide = note.number == open?.number || note.number == hovered
            for (mark, label) in zip(note.marks, note.labels) {
                Markers.draw(mark, label: label, wide: wide)
            }
        }
        if let open, open.number == nil {
            for mark in open.marks { Markers.draw(mark, label: nil, wide: true) }
        }
        if let draft { Markers.draft(draft) }
        guard let flashing, let note = shown.first(where: { $0.number == flashing.number }) else { return }
        let left = Motion.on ? max(0, flashing.until.timeIntervalSinceNow / BoardView.flashTime) : 1
        for m in note.marks where !m.isEmpty {
            let box = m.box
            let ring = m.isPin
                ? NSBezierPath(ovalIn: CGRect(x: box.minX - 20, y: box.minY - 20, width: 40, height: 40))
                : NSBezierPath(roundedRect: box.insetBy(dx: -6, dy: -6), xRadius: 4, yRadius: 4)
            Theme.color(of: m).withAlphaComponent(0.6 * CGFloat(left)).setStroke()
            ring.lineWidth = 4
            ring.stroke()
        }
    }
}

/// The labelled marks, drawn alike on the pinboard and into a round's pictures. They draw into
/// the current context, which counts from the top left, with origin, a point of the share, on
/// its top left and k pixels per point.
enum Markers {
    static func draw(_ mark: Mark, label: String?, from origin: CGPoint = .zero, scale k: CGFloat = 1, wide: Bool = false) {
        guard !mark.isEmpty else { return }
        let color = Theme.color(of: mark), line = (wide ? 3 : 2) * k
        func at(_ p: CGPoint) -> CGPoint { CGPoint(x: (p.x - origin.x) * k, y: (p.y - origin.y) * k) }
        let box = mark.box
        let r = CGRect(origin: at(box.origin), size: CGSize(width: box.width * k, height: box.height * k))
        if let strokes = mark.strokes {
            for stroke in strokes { ink(stroke, color: color, at: at, scale: k) }
            if let label { disc(at: r.origin, diameter: 22 * k, color: color, label: label, scale: k, ring: 2 * k) }
            return
        }
        guard !mark.isPin else {
            NSColor(white: 0, alpha: 0.1).setFill()
            for i in 1...3 {
                let radius = (14 + CGFloat(i) * 1.2) * k
                NSBezierPath(ovalIn: CGRect(x: r.minX - radius, y: r.minY - radius + 1.5 * k, width: 2 * radius, height: 2 * radius)).fill()
            }
            disc(at: r.origin, diameter: 24 * k, color: color, label: label, scale: k, ring: line)
            return
        }
        color.withAlphaComponent(0.14).setFill()
        NSBezierPath(rect: r).fill()
        color.setStroke()
        let edge = NSBezierPath(rect: r)
        edge.lineWidth = line
        edge.stroke()
        if let label { disc(at: r.origin, diameter: 22 * k, color: color, label: label, scale: k, ring: 2 * k) }
    }

    /// With round caps and joins, and a stroke of a single point as a dot.
    static func ink(_ stroke: Stroke, color: NSColor, at: (CGPoint) -> CGPoint, scale k: CGFloat) {
        let width = max(1, stroke.width * k)
        guard let first = stroke.points.first else { return }
        guard stroke.points.count > 1 else {
            let p = at(first)
            color.setFill()
            NSBezierPath(ovalIn: CGRect(x: p.x - width / 2, y: p.y - width / 2, width: width, height: width)).fill()
            return
        }
        let path = NSBezierPath()
        path.move(to: at(first))
        for p in stroke.points.dropFirst() { path.line(to: at(p)) }
        path.lineWidth = width
        path.lineCapStyle = .round
        path.lineJoinStyle = .round
        color.setStroke()
        path.stroke()
    }

    /// A label in a disc of the mark's colour, inside a white ring of the given width. A label
    /// too wide for the disc, such as 12b, stretches it into a pill.
    static func disc(at c: CGPoint, diameter d: CGFloat, color: NSColor, label: String?, scale k: CGFloat = 1, ring: CGFloat) {
        let attributes: [NSAttributedString.Key: Any] = [.font: Theme.semiBold(12 * k), .foregroundColor: Theme.accentInk]
        let size = label?.size(withAttributes: attributes) ?? .zero
        let width = max(d, size.width + 10 * k)
        let body = CGRect(x: c.x - width / 2, y: c.y - d / 2, width: width, height: d)
        if ring > 0 {
            NSColor.white.setFill()
            NSBezierPath(roundedRect: body.insetBy(dx: -ring, dy: -ring), xRadius: d / 2 + ring, yRadius: d / 2 + ring).fill()
        }
        color.setFill()
        NSBezierPath(roundedRect: body, xRadius: d / 2, yRadius: d / 2).fill()
        label?.draw(at: CGPoint(x: c.x - size.width / 2, y: c.y - size.height / 2), withAttributes: attributes)
    }

    /// The rectangle being dragged out.
    static func draft(_ r: CGRect) {
        Theme.accent.withAlphaComponent(0.1).setFill()
        NSBezierPath(rect: r).fill()
        Theme.accent.setStroke()
        let edge = NSBezierPath(rect: r)
        edge.lineWidth = 2
        edge.setLineDash([6, 4], count: 2, phase: 0)
        edge.stroke()
    }
}

/// The pictures of a round, cut from captures of the share at the screen's own density: the
/// one taken as the notes are sent and those taken as each note was begun.
enum RoundPictures {
    typealias Drawn = (mark: Mark, label: String)

    static func round(_ number: Int, notes: [Note], share: Share, shot: CGImage, title: String) -> Round {
        let whole = CGRect(origin: .zero, size: share.area.size)
        return Round(number: number, sent: Date(), title: title, share: share, shot: Shot(shot), notes: notes, overview: { shot, pinned in
            let every = pinned.flatMap { note in note.marks.indices.map { drawn(note, $0) } }
            return picture(shot.image, of: share, box: whole, scale: share.scale, marks: every)
        }) { shot, note, i, box in
            picture(shot.image, of: share, box: box, scale: share.cropScale(box), marks: [drawn(note, i)])
        }
    }

    private static func drawn(_ note: Note, _ i: Int) -> Drawn {
        (note.marks[i], note.label(i))
    }

    /// The box of the share, in points from its top left, at k pixels per point and with the
    /// marks on top.
    private static func picture(_ shot: CGImage, of share: Share, box: CGRect, scale k: CGFloat, marks: [Drawn]) -> Data {
        let width = max(1, Int((box.width * k).rounded())), height = max(1, Int((box.height * k).rounded()))
        let context = Bitmap.context(width: width, height: height)
        context.interpolationQuality = .high
        let size = share.area.size
        context.draw(shot, in: CGRect(x: -box.minX * k, y: (box.maxY - size.height) * k, width: size.width * k, height: size.height * k))
        context.translateBy(x: 0, y: CGFloat(height))
        context.scaleBy(x: 1, y: -1)
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: true)
        for drawn in marks {
            Markers.draw(drawn.mark, label: drawn.label, from: box.origin, scale: k)
        }
        NSGraphicsContext.restoreGraphicsState()
        return Bitmap.png(context.makeImage()!)
    }
}
