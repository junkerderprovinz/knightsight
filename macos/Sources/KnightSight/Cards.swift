import AppKit
import KnightSightCore

/// The card beside a mark where its note is written: what it marks, its text and who wrote it.
final class NoteEditor: NSView, NSTextViewDelegate {
    let size: CGSize
    let close = SoftButton("", glyph: .close)
    let deleteButton: SoftButton
    let saveButton: SoftButton
    let back: SoftButton
    var onChange: () -> Void = {}
    /// What the card says about the marks of its note.
    var place = "" { didSet { needsDisplay = true } }
    private var title = ""
    private var loaded = ""
    private var ready = true
    private let hint: String
    private let textBox = RoundBox(), authorBox = RoundBox()
    private let scroll = NSScrollView()
    private let textView = NoteText(frame: .zero)
    private let authorField = NSTextField()

    var text: String { textView.string }
    var author: String { authorField.stringValue }

    /// Whether the text differs from what the card was opened with.
    var dirty: Bool { text != loaded }

    /// Whether the cursor sits in a note with no text yet.
    var blank: Bool { text.isEmpty && window?.firstResponder === textView }

    init(say: Say) {
        deleteButton = SoftButton(say.delete, glyph: .none)
        saveButton = SoftButton(say.save, glyph: .none, kind: .primary)
        back = SoftButton(say.strokeBack, glyph: .none)
        hint = say.moreSpots
        let pad: CGFloat = 16, gap: CGFloat = 8, deleteWidth: CGFloat = 96, saveWidth: CGFloat = 104
        let backWidth = ceil(say.strokeBack.size(withAttributes: [.font: Theme.semiBold(14)]).width) + 28
        let width = max(300, 2 * pad + deleteWidth + backWidth + saveWidth + 2 * gap)
        let card = CGSize(width: width, height: 292)
        size = card
        super.init(frame: CGRect(origin: .zero, size: card))
        close.frame = CGRect(x: width - pad - 24, y: pad, width: 24, height: 24)

        textBox.frame = CGRect(x: pad, y: 70, width: width - 2 * pad, height: 96)
        scroll.frame = textBox.bounds.insetBy(dx: 2, dy: 4)
        scroll.drawsBackground = false
        scroll.borderType = .noBorder
        scroll.hasVerticalScroller = true
        scroll.autohidesScrollers = true
        let content = scroll.contentSize
        textView.frame = CGRect(origin: .zero, size: content)
        textView.minSize = CGSize(width: 0, height: content.height)
        textView.maxSize = CGSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        textView.isVerticallyResizable = true
        textView.isHorizontallyResizable = false
        textView.autoresizingMask = [.width]
        textView.textContainer?.widthTracksTextView = true
        textView.textContainer?.containerSize = CGSize(width: content.width, height: CGFloat.greatestFiniteMagnitude)
        textView.textContainerInset = CGSize(width: 2, height: 2)
        textView.drawsBackground = false
        textView.isRichText = false
        textView.allowsUndo = true
        textView.font = Theme.regular(13)
        textView.placeholder = say.notePlaceholder
        textView.delegate = self
        scroll.documentView = textView
        textBox.addSubview(scroll)

        authorBox.frame = CGRect(x: pad, y: 176, width: width - 2 * pad, height: 30)
        authorField.frame = CGRect(x: 8, y: 6, width: authorBox.frame.width - 16, height: 18)
        authorField.isBordered = false
        authorField.isBezeled = false
        authorField.drawsBackground = false
        authorField.focusRingType = .none
        authorField.usesSingleLineMode = true
        authorField.cell?.isScrollable = true
        authorField.font = Theme.regular(13)
        authorField.placeholderString = say.authorPlaceholder
        authorBox.addSubview(authorField)

        deleteButton.frame = CGRect(x: pad, y: 244, width: deleteWidth, height: 32)
        saveButton.frame = CGRect(x: width - pad - saveWidth, y: 244, width: saveWidth, height: 32)
        back.frame = CGRect(x: saveButton.frame.minX - gap - backWidth, y: 244, width: backWidth, height: 32)
        back.isHidden = true
        for view in [close, textBox, authorBox, deleteButton, back, saveButton] as [NSView] { addSubview(view) }
        restyle()
    }

    required init?(coder: NSCoder) {
        fatalError("NoteEditor is built in code")
    }

    override var isFlipped: Bool { true }

    func load(title: String, text: String, author: String, existing: Bool) {
        self.title = title
        loaded = text
        textView.string = text
        authorField.stringValue = author
        deleteButton.isHidden = !existing
        restyle()
        needsDisplay = true
    }

    func focus() {
        window?.makeFirstResponder(textView)
        textView.setSelectedRange(NSRange(location: (textView.string as NSString).length, length: 0))
    }

    func textDidChange(_ notification: Notification) {
        restyle()
        onChange()
    }

    /// A note with a drawing offers to take its last stroke back, and waits with Save while the
    /// drawing is empty.
    func showDrawing(_ drawing: Bool, canTakeBack: Bool, ready: Bool) {
        back.isHidden = !drawing
        back.isEnabled = canTakeBack
        self.ready = ready
        restyle()
    }

    // Theme follows the appearance, which the text views do not ask it about on their own.
    private func restyle() {
        textView.textColor = Theme.text
        textView.insertionPointColor = Theme.text
        textView.typingAttributes = [.font: Theme.regular(13), .foregroundColor: Theme.text]
        textView.needsDisplay = true
        authorField.textColor = Theme.text
        saveButton.isEnabled = ready && !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    override func viewDidChangeEffectiveAppearance() {
        restyle()
        needsDisplay = true
        for view in subviews { view.needsDisplay = true }
    }

    override func draw(_ dirtyRect: NSRect) {
        NSColor.clear.setFill()
        dirtyRect.fill(using: .copy)
        Theme.surface.setFill()
        NSBezierPath(roundedRect: bounds, xRadius: 10, yRadius: 10).fill()
        let attributes: [NSAttributedString.Key: Any] = [.font: Theme.semiBold(15), .foregroundColor: Theme.text]
        let height = title.size(withAttributes: attributes).height
        title.draw(at: CGPoint(x: 16, y: 16 + (24 - height) / 2), withAttributes: attributes)
        let line = NSMutableParagraphStyle()
        line.lineBreakMode = .byTruncatingTail
        place.draw(
            with: CGRect(x: 16, y: 46, width: bounds.width - 32, height: 18), options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine],
            attributes: [.font: Theme.regular(12), .foregroundColor: Theme.secondary, .paragraphStyle: line], context: nil)
        hint.draw(
            with: CGRect(x: 16, y: 214, width: bounds.width - 32, height: 16), options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine],
            attributes: [.font: Theme.regular(11), .foregroundColor: Theme.muted, .paragraphStyle: line], context: nil)
    }
}

/// The card that lists the notes on the board, with the pen above them and Save as file and
/// Done below them.
final class BoardList: NSView {
    static let width: CGFloat = 300, row: CGFloat = 44, maxRows = 6

    let close = SoftButton("", glyph: .close)
    let pen: SoftButton
    let saveFile: SoftButton
    let done: SoftButton
    let rows: NoteRows
    private let say: Say
    private let scroll = NSScrollView()
    private var count = 0

    init(say: Say) {
        self.say = say
        rows = NoteRows(say: say)
        saveFile = SoftButton(say.saveFile, glyph: .none)
        done = SoftButton(say.done, glyph: .none, kind: .primary)
        pen = SoftButton(say.penTool, glyph: .pen)
        super.init(frame: CGRect(x: 0, y: 0, width: BoardList.width, height: 200))
        close.toolTip = say.closePinboard
        close.setAccessibilityLabel(say.closePinboard)
        pen.toolTip = say.penTip
        pen.setAccessibilityLabel(say.penTip)
        let penWidth = ceil(say.penTool.size(withAttributes: [.font: pen.label]).width) + 48
        pen.frame = CGRect(x: BoardList.width - 16 - 24 - 8 - penWidth, y: 14, width: penWidth, height: 28)
        scroll.drawsBackground = false
        scroll.borderType = .noBorder
        scroll.hasVerticalScroller = true
        scroll.autohidesScrollers = true
        scroll.documentView = rows
        for view in [close, pen, scroll, saveFile, done] as [NSView] { addSubview(view) }
    }

    required init?(coder: NSCoder) {
        fatalError("BoardList is built in code")
    }

    override var isFlipped: Bool { true }

    /// Grows with the notes up to a few rows, which then scroll.
    var size: CGSize {
        let list = count == 0 ? 56 : CGFloat(min(count, BoardList.maxRows)) * BoardList.row
        return CGSize(width: BoardList.width, height: 52 + list + 60)
    }

    /// Typed says whether the open note has text, which Done and Save as file take along.
    func show(_ notes: [Note], typed: Bool, sending: Bool) {
        count = notes.count
        rows.notes = notes
        let size = self.size, width = BoardList.width
        close.frame = CGRect(x: width - 16 - 24, y: 16, width: 24, height: 24)
        scroll.frame = CGRect(x: 8, y: 52, width: width - 16, height: size.height - 112)
        scroll.isHidden = notes.isEmpty
        rows.frame = CGRect(x: 0, y: 0, width: scroll.contentSize.width, height: CGFloat(count) * BoardList.row)
        let footer = size.height - 16 - 32
        saveFile.frame = CGRect(x: 16, y: footer, width: 164, height: 32)
        done.frame = CGRect(x: width - 16 - 92, y: footer, width: 92, height: 32)
        saveFile.isEnabled = (!notes.isEmpty || typed) && !sending
        done.isEnabled = (!notes.isEmpty || typed) && !sending
        needsDisplay = true
    }

    override func viewDidChangeEffectiveAppearance() {
        needsDisplay = true
        rows.needsDisplay = true
        for view in subviews { view.needsDisplay = true }
    }

    override func draw(_ dirtyRect: NSRect) {
        NSColor.clear.setFill()
        dirtyRect.fill(using: .copy)
        Theme.surface.setFill()
        NSBezierPath(roundedRect: bounds, xRadius: 10, yRadius: 10).fill()
        let head: [NSAttributedString.Key: Any] = [.font: Theme.semiBold(15), .foregroundColor: Theme.text]
        let small: [NSAttributedString.Key: Any] = [.font: Theme.regular(13), .foregroundColor: Theme.muted]
        let title = say.pinboard, titleSize = title.size(withAttributes: head)
        title.draw(at: CGPoint(x: 16, y: 16 + (24 - titleSize.height) / 2), withAttributes: head)
        let number = "\(count)", numberSize = number.size(withAttributes: small)
        number.draw(at: CGPoint(x: 16 + titleSize.width + 8, y: 16 + (24 - numberSize.height) / 2), withAttributes: small)
        if count == 0 {
            say.emptyBoard.draw(with: CGRect(x: 16, y: 56, width: BoardList.width - 32, height: 56), options: .usesLineFragmentOrigin, attributes: small, context: nil)
        }
    }
}

/// The notes of the list, a row each. A click on a row goes to its note.
final class NoteRows: NSView {
    var notes: [Note] = [] { didSet { needsDisplay = true } }
    var onGo: (Int) -> Void = { _ in }
    private let say: Say
    private var hovered: Int?
    private var pressed: Int?

    init(say: Say) {
        self.say = say
        super.init(frame: .zero)
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeAlways, .inVisibleRect], owner: self))
    }

    required init?(coder: NSCoder) {
        fatalError("NoteRows is built in code")
    }

    override var isFlipped: Bool { true }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    private func row(_ event: NSEvent) -> Int? {
        let p = convert(event.locationInWindow, from: nil)
        guard bounds.contains(p) else { return nil }
        let i = Int(p.y / BoardList.row)
        return i < notes.count ? i : nil
    }

    private func hover(_ i: Int?) {
        guard i != hovered else { return }
        hovered = i
        needsDisplay = true
    }

    override func mouseMoved(with event: NSEvent) { hover(row(event)) }

    override func mouseExited(with event: NSEvent) { hover(nil) }

    override func mouseDown(with event: NSEvent) { pressed = row(event) }

    override func mouseUp(with event: NSEvent) {
        if let i = row(event), i == pressed { onGo(notes[i].number) }
        pressed = nil
    }

    override func draw(_ dirtyRect: NSRect) {
        let line = NSMutableParagraphStyle()
        line.lineBreakMode = .byTruncatingTail
        let go: [NSAttributedString.Key: Any] = [.font: Theme.semiBold(12), .foregroundColor: Theme.secondary]
        let goSize = say.goThere.size(withAttributes: go)
        for (i, note) in notes.enumerated() {
            let r = CGRect(x: 0, y: CGFloat(i) * BoardList.row, width: bounds.width, height: BoardList.row)
            guard r.intersects(dirtyRect) else { continue }
            let lit = i == hovered
            if lit {
                Theme.surface2.setFill()
                NSBezierPath(roundedRect: r.insetBy(dx: 0, dy: 2), xRadius: 6, yRadius: 6).fill()
                say.goThere.draw(at: CGPoint(x: r.maxX - 8 - goSize.width, y: r.midY - goSize.height / 2), withAttributes: go)
            }
            let color = note.marks.first.map(Theme.color(of:)) ?? Theme.accent
            Markers.disc(at: CGPoint(x: r.minX + 19, y: r.midY), diameter: 22, color: color, label: "\(note.number)", ring: 0)
            let x = r.minX + 40, width = r.maxX - 8 - x - (lit ? goSize.width + 8 : 0)
            say.describe(note.marks).draw(
                with: CGRect(x: x, y: r.minY + 5, width: width, height: 16), options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine],
                attributes: [.font: Theme.regular(11), .foregroundColor: Theme.muted, .paragraphStyle: line], context: nil)
            note.text.replacingOccurrences(of: "\n", with: " ").draw(
                with: CGRect(x: x, y: r.minY + 21, width: width, height: 18), options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine],
                attributes: [.font: Theme.regular(13), .foregroundColor: Theme.text, .paragraphStyle: line], context: nil)
        }
    }
}

/// The sunken field behind a text input.
final class RoundBox: NSView {
    override var isFlipped: Bool { true }

    override func draw(_ dirtyRect: NSRect) {
        Theme.surface2.setFill()
        NSBezierPath(roundedRect: bounds, xRadius: 6, yRadius: 6).fill()
    }
}

/// A text view that shows a hint while it is empty, as a text field does.
final class NoteText: NSTextView {
    var placeholder = ""

    override func draw(_ dirtyRect: NSRect) {
        super.draw(dirtyRect)
        guard string.isEmpty else { return }
        let x = textContainerInset.width + (textContainer?.lineFragmentPadding ?? 0)
        placeholder.draw(
            with: CGRect(x: x, y: textContainerInset.height, width: bounds.width - 2 * x, height: bounds.height),
            options: .usesLineFragmentOrigin,
            attributes: [.font: font ?? Theme.regular(13), .foregroundColor: Theme.muted], context: nil)
    }
}

/// The pen's width on a slider from 1 to 24 points with a sample line drawn in it, after the
/// menu of the web pinboard. The width picked is kept once the slider is let go.
final class PenWidths: NSView {
    static let size = CGSize(width: 232, height: 102)
    static let thumb: CGFloat = 18

    private(set) var value = PenWidth.chosen
    private let say: Say
    private var sliding = false
    private var rolled: CGFloat = 0

    init(say: Say) {
        self.say = say
        super.init(frame: CGRect(origin: .zero, size: PenWidths.size))
        toolTip = say.penWidth
        setAccessibilityLabel(say.penWidth)
    }

    required init?(coder: NSCoder) {
        fatalError("PenWidths is built in code")
    }

    override var isFlipped: Bool { true }

    override var acceptsFirstResponder: Bool { true }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    private var track: CGRect { CGRect(x: 14, y: 58, width: bounds.width - 28 - 54, height: 32) }

    private func set(_ width: CGFloat, keep: Bool) {
        let fitted = PenWidth.fit(width)
        if fitted != value {
            value = fitted
            needsDisplay = true
        }
        if keep { PenWidth.chosen = value }
    }

    private func slide(_ event: NSEvent, keep: Bool) {
        let x = convert(event.locationInWindow, from: nil).x, t = track, thumb = PenWidths.thumb
        let at = min(1, max(0, (x - t.minX - thumb / 2) / (t.width - thumb)))
        set(PenWidth.thinnest + at * (PenWidth.thickest - PenWidth.thinnest), keep: keep)
    }

    override func mouseDown(with event: NSEvent) {
        window?.makeFirstResponder(self)
        guard track.insetBy(dx: 0, dy: -4).contains(convert(event.locationInWindow, from: nil)) else { return }
        sliding = true
        slide(event, keep: false)
    }

    override func mouseDragged(with event: NSEvent) {
        if sliding { slide(event, keep: false) }
    }

    override func mouseUp(with event: NSEvent) {
        guard sliding else { return }
        sliding = false
        slide(event, keep: true)
    }

    // A trackpad sends many small steps for what a wheel sends as one notch.
    override func scrollWheel(with event: NSEvent) {
        rolled += event.scrollingDeltaY
        guard abs(rolled) >= (event.hasPreciseScrollingDeltas ? 12 : 1) else { return }
        set(value + (rolled > 0 ? 1 : -1), keep: true)
        rolled = 0
    }

    override func keyDown(with event: NSEvent) {
        switch event.keyCode {
        case 123: set(value - 1, keep: true)
        case 124: set(value + 1, keep: true)
        default: super.keyDown(with: event)
        }
    }

    override func viewDidChangeEffectiveAppearance() {
        needsDisplay = true
    }

    override func draw(_ dirtyRect: NSRect) {
        NSColor.clear.setFill()
        dirtyRect.fill(using: .copy)
        Theme.surface.setFill()
        NSBezierPath(roundedRect: bounds, xRadius: 10, yRadius: 10).fill()

        // The web pinboard's sample curve, in a box of 184 by 44 centred in the card.
        let left = (bounds.width - 184) / 2, top: CGFloat = 10
        func at(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: left + x, y: top + y) }
        let curve = NSBezierPath()
        curve.move(to: at(14, 30))
        curve.curve(to: at(84, 22), controlPoint1: at(40, 8), controlPoint2: at(62, 8))
        curve.curve(to: at(170, 14), controlPoint1: at(106, 36), controlPoint2: at(130, 36))
        curve.lineWidth = value
        curve.lineCapStyle = .round
        curve.lineJoinStyle = .round
        Theme.rgb(Mark.inkColor).setStroke()
        curve.stroke()

        let t = track, mid = t.midY, thumb = PenWidths.thumb
        let x = t.minX + thumb / 2 + (value - PenWidth.thinnest) / (PenWidth.thickest - PenWidth.thinnest) * (t.width - thumb)
        Theme.surface3.setFill()
        NSBezierPath(roundedRect: CGRect(x: t.minX, y: mid - 3, width: t.width, height: 6), xRadius: 3, yRadius: 3).fill()
        Theme.accent.setFill()
        NSBezierPath(roundedRect: CGRect(x: t.minX, y: mid - 3, width: max(6, x - t.minX), height: 6), xRadius: 3, yRadius: 3).fill()
        NSBezierPath(ovalIn: CGRect(x: x - thumb / 2 - 3, y: mid - thumb / 2 - 3, width: thumb + 6, height: thumb + 6)).fill()
        NSColor.white.setFill()
        NSBezierPath(ovalIn: CGRect(x: x - thumb / 2, y: mid - thumb / 2, width: thumb, height: thumb)).fill()

        let number = say.pixels(Double(value))
        let attributes: [NSAttributedString.Key: Any] = [.font: Theme.semiBold(13), .foregroundColor: Theme.secondary]
        let size = number.size(withAttributes: attributes)
        number.draw(at: CGPoint(x: bounds.width - 14 - size.width, y: mid - size.height / 2), withAttributes: attributes)
    }
}
