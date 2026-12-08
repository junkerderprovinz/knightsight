import CoreGraphics
import Foundation
import ImageIO

/// One line drawn with the pen, its width and points in points from the share's top left.
public struct Stroke: Equatable {
    public var width: CGFloat
    public var points: [CGPoint]

    public init(width: CGFloat, points: [CGPoint]) {
        self.width = width
        self.points = points
    }

    /// The width as a round and its page give it, to a tenth.
    var pixels: Double { (Double(width) * 10).rounded() / 10 }
}

extension Stroke: Codable {
    private enum CodingKeys: String, CodingKey { case width, points }

    public init(from decoder: Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        width = try fields.decode(CGFloat.self, forKey: .width)
        points = try fields.decode([[CGFloat]].self, forKey: .points).compactMap { $0.count == 2 ? CGPoint(x: $0[0], y: $0[1]) : nil }
    }

    public func encode(to encoder: Encoder) throws {
        var fields = encoder.container(keyedBy: CodingKeys.self)
        try fields.encode(width, forKey: .width)
        try fields.encode(points.map { [$0.x, $0.y] }, forKey: .points)
    }
}

/// A mark on the share in points from its top left: a box, a pin as a box of no size, or a
/// drawing, whose box wraps its strokes.
public struct Mark: Equatable {
    /// As 0xRRGGBB, the web pinboard's colours.
    public static let pinColor = 0xFF832B, boxColor = 0xA56EFF, inkColor = 0xEE5396

    private let area: CGRect
    public internal(set) var strokes: [Stroke]?

    public init(_ box: CGRect) {
        area = box
        strokes = nil
    }

    public init(strokes: [Stroke]) {
        area = .zero
        self.strokes = strokes
    }

    public var isDrawing: Bool { strokes != nil }

    public var isPin: Bool { strokes == nil && area.size == .zero }

    /// A drawing whose strokes were all taken back, which marks nothing.
    public var isEmpty: Bool { strokes?.isEmpty == true }

    /// For a drawing, the bounds of its points grown by half its widest stroke on every side.
    public var box: CGRect {
        guard let strokes else { return area }
        let points = strokes.flatMap(\.points), xs = points.map(\.x), ys = points.map(\.y)
        guard let left = xs.min(), let right = xs.max(), let top = ys.min(), let bottom = ys.max() else { return .zero }
        let reach = (strokes.map(\.width).max() ?? 0) / 2
        return CGRect(x: left - reach, y: top - reach, width: right - left + 2 * reach, height: bottom - top + 2 * reach)
    }

    public var color: Int { isDrawing ? Mark.inkColor : isPin ? Mark.pinColor : Mark.boxColor }
}

extension Mark: Codable {
    private enum CodingKeys: String, CodingKey { case strokes }

    /// A box is a bare rectangle on disk, a drawing an object with its strokes.
    public init(from decoder: Decoder) throws {
        if let drawn = try? decoder.container(keyedBy: CodingKeys.self) {
            self.init(strokes: try drawn.decode([Stroke].self, forKey: .strokes))
        } else {
            self.init(try CGRect(from: decoder))
        }
    }

    public func encode(to encoder: Encoder) throws {
        if let strokes {
            var drawn = encoder.container(keyedBy: CodingKeys.self)
            try drawn.encode(strokes, forKey: .strokes)
        } else {
            try area.encode(to: encoder)
        }
    }
}

/// The widths the pen offers, in points. The one picked last is kept across starts.
public enum PenWidth {
    public static let thinnest: CGFloat = 1, thickest: CGFloat = 24, standard: CGFloat = 5

    public static func fit(_ width: CGFloat) -> CGFloat {
        min(thickest, max(thinnest, width.rounded()))
    }

    public static func parse(_ saved: String?) -> CGFloat {
        guard let saved, let width = Double(saved), width >= Double(thinnest), width <= Double(thickest) else { return standard }
        return CGFloat(width)
    }

    public static var chosen: CGFloat {
        get { parse(UserDefaults.standard.string(forKey: "PenWidth")) }
        set { UserDefaults.standard.set(String(Int(fit(newValue))), forKey: "PenWidth") }
    }
}

/// A picture of the share as it was when a note was begun, since the window may show another
/// screen by the time the notes go out. Notes pinned on the same screen hold the same one.
public final class Shot {
    public let image: CGImage

    public init(_ image: CGImage) {
        self.image = image
    }

    init?(png: Data) {
        guard let source = CGImageSourceCreateWithData(png as CFData, nil),
              let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else { return nil }
        self.image = image
        self.png = png
    }

    private(set) lazy var png: Data = {
        let data = NSMutableData()
        let destination = CGImageDestinationCreateWithData(data, "public.png" as CFString, 1, nil)!
        CGImageDestinationAddImage(destination, image, nil)
        CGImageDestinationFinalize(destination)
        return data as Data
    }()

    /// Every pixel in one format, so a picture read back from disk compares like a new capture.
    private lazy var pixels: Data = {
        let width = image.width, height = image.height
        let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        return Data(bytes: context.data!, count: width * height * 4)
    }()

    /// Pixel for pixel the same.
    func looksLike(_ other: Shot) -> Bool {
        self === other || (image.width == other.image.width && image.height == other.image.height && pixels == other.pixels)
    }
}

extension Shot: Equatable {
    public static func == (a: Shot, b: Shot) -> Bool { a === b }
}

/// A note on the pinboard with one mark or more, in the order they were made.
public struct Note: Equatable, Codable {
    static let letters = Array("abcdefghijklmnopqrstuvwxyz")
    public static let maxMarks = letters.count

    public let number: Int
    public var text: String
    public var author: String
    public var marks: [Mark]
    /// Nil where the note was pinned before a picture could be taken, so it is drawn on the one
    /// taken when it is sent.
    public var shot: Shot?

    private enum CodingKeys: String, CodingKey { case number, text, author, marks }

    public init(number: Int, text: String, author: String, marks: [Mark], shot: Shot? = nil) {
        self.number = number
        self.text = text
        self.author = author
        self.marks = marks
        self.shot = shot
    }

    /// The number alone for a note with one mark, with a letter in mark order for several.
    public func label(_ i: Int) -> String {
        marks.count == 1 ? "\(number)" : "\(number)\(Note.letters[i])"
    }

    public var labels: [String] { marks.indices.map(label) }
}

/// A note as the editor holds it, which reaches the board on Save: the note it was opened
/// from, nil for a new one, and its marks as they stand.
public struct Draft: Equatable {
    public let number: Int?
    public private(set) var marks: [Mark]

    public init(number: Int?, marks: [Mark]) {
        self.number = number
        self.marks = marks
    }

    /// Refused once every letter labels a mark.
    @discardableResult
    public mutating func add(_ mark: Mark) -> Bool {
        guard marks.count < Note.maxMarks else { return false }
        marks.append(mark)
        return true
    }

    /// Refused for the last mark, as a note needs one.
    @discardableResult
    public mutating func remove(at i: Int) -> Bool {
        guard marks.count > 1 else { return false }
        marks.remove(at: i)
        return true
    }

    /// Whether a mark is a drawing, whose strokes can be taken back.
    public var drawn: Bool { marks.contains(where: \.isDrawing) }

    public var canTakeBack: Bool { marks.contains { $0.strokes?.isEmpty == false } }

    /// A drawing whose strokes were all taken back marks nothing, so the note cannot be saved yet.
    public var ready: Bool { !marks.contains(where: \.isEmpty) }

    /// The stroke goes into the last drawing, or into a drawing of its own when there is none.
    @discardableResult
    public mutating func draw(_ stroke: Stroke) -> Bool {
        guard let i = marks.lastIndex(where: \.isDrawing) else { return add(Mark(strokes: [stroke])) }
        marks[i].strokes?.append(stroke)
        return true
    }

    public mutating func extend(to point: CGPoint) {
        guard let i = marks.lastIndex(where: \.isDrawing), let last = marks[i].strokes?.indices.last else { return }
        marks[i].strokes?[last].points.append(point)
    }

    @discardableResult
    public mutating func takeBack() -> Bool {
        guard let i = marks.lastIndex(where: { $0.strokes?.isEmpty == false }) else { return false }
        marks[i].strokes?.removeLast()
        return true
    }
}

/// What Done sends: the share as look pictures it with every mark drawn on it, one picture for
/// each screen the notes were pinned on, and per mark its place in that picture and a crop
/// around it.
public struct Round: Codable {
    public struct Entry: Codable {
        public let note: Note
        /// The note's picture in pictures, counted from 1. Nil while there is one picture.
        public let picture: Int?
        public let marks: [Mark]
    }

    /// The share as one or more notes were pinned on it, with only their marks drawn.
    public struct Picture: Codable {
        public let image: Data
        public let width: Int
        public let height: Int
        public let notes: [Int]
    }

    public struct Mark: Codable {
        public let label: String
        /// In the round's picture.
        public let place: CGRect
        /// A drawing's strokes in the round's picture, nil for any other mark.
        public let strokes: [Stroke]?
        /// Nil when the mark lies outside the share.
        public let image: Data?
    }

    public let number: Int
    public let sent: Date
    public let title: String
    public let width: Int
    public let height: Int
    /// The first picture.
    public let image: Data
    /// Every picture, nil when all notes were pinned on one.
    public let pictures: [Picture]?
    public let entries: [Entry]

    /// Shot is the share as it was when the notes were sent, the picture of every note without
    /// one of its own. Overview draws a shot with the marks of the notes pinned on it. Crop gets
    /// a note's shot, the note, the index of one of its marks and the box that mark's crop
    /// shows, in points from the share's top left.
    public init(number: Int, sent: Date, title: String, share: Share, shot: Shot, notes: [Note],
                overview: (Shot, [Note]) -> Data, crop: (Shot, Note, Int, CGRect) -> Data) {
        self.number = number
        self.sent = sent
        self.title = title
        let size = share.pictureSize
        width = Int(size.width)
        height = Int(size.height)
        let notes = notes.sorted { $0.number < $1.number }
        func on(_ note: Note) -> Shot { note.shot ?? shot }
        var shots: [Shot] = []
        for note in notes where !shots.contains(on(note)) { shots.append(on(note)) }
        if shots.isEmpty { shots = [shot] }
        let pictures = shots.map { shot in
            let pinned = notes.filter { on($0) == shot }
            return Picture(image: overview(shot, pinned), width: Int(size.width), height: Int(size.height), notes: pinned.map(\.number))
        }
        image = pictures[0].image
        self.pictures = shots.count > 1 ? pictures : nil
        entries = notes.map { note in
            Entry(note: note, picture: shots.count > 1 ? shots.firstIndex(of: on(note)).map { $0 + 1 } : nil, marks: note.marks.indices.map { i in
                let mark = note.marks[i]
                return Mark(label: note.label(i), place: share.picture(mark.box), strokes: mark.strokes?.map { share.picture($0) },
                            image: share.cropBox(for: mark.box).map { crop(on(note), note, i, $0) })
            })
        }
    }
}

extension Share {
    public static let cropMargin: CGFloat = 24
    public static let pinCrop: CGFloat = 240

    /// A rectangle in points from the share's top left, in picture coordinates.
    public func picture(_ r: CGRect) -> CGRect {
        CGRect(x: r.minX * scale, y: r.minY * scale, width: r.width * scale, height: r.height * scale)
    }

    /// A stroke in points from the share's top left, in picture coordinates.
    public func picture(_ stroke: Stroke) -> Stroke {
        Stroke(width: stroke.width * scale, points: stroke.points.map { CGPoint(x: $0.x * scale, y: $0.y * scale) })
    }

    /// The part of the share a mark's crop shows, in points from its top left: the mark with
    /// a margin, or a box around a pin, cut to the share.
    public func cropBox(for mark: CGRect) -> CGRect? {
        let bounds = CGRect(origin: .zero, size: area.size)
        let around: CGRect
        if mark.size == .zero {
            guard bounds.contains(mark.origin) else { return nil }
            around = CGRect(x: mark.minX - Share.pinCrop / 2, y: mark.minY - Share.pinCrop / 2, width: Share.pinCrop, height: Share.pinCrop)
        } else {
            guard mark.intersects(bounds) else { return nil }
            around = mark.insetBy(dx: -Share.cropMargin, dy: -Share.cropMargin)
        }
        return around.intersection(bounds)
    }

    /// Crop pixels per point: the screen's own density, scaled down until the longer edge
    /// fits into maxEdge.
    public func cropScale(_ box: CGRect) -> CGFloat {
        min(pixelsPerPoint, Share.maxEdge / max(box.width, box.height))
    }
}

/// The unsent notes and the rounds sent. The panel writes, the threads serving the port read.
/// Both live in the folder as well, so KnightSight ending or crashing loses neither: the notes
/// come back onto the pinboard, and a round waits there until the assistant confirms it has
/// read it. An assistant that does not confirm gets a round once.
public final class Board {
    /// Each picture is kept once, and a note names its place in shots.
    private struct Pinned: Codable {
        struct Kept: Codable {
            let number: Int
            let text: String
            let author: String
            let marks: [Mark]
            let shot: Int?
        }

        let notes: [Kept]
        /// As PNG. Files from before pictures were kept have none.
        let shots: [Data]?
    }

    private let lock = NSLock()
    private let folder: URL?
    private var stored: [Note] = []
    private var lastNumber = 0
    private var waiting: [(round: Round, file: URL?)] = []
    private var latest: Round?
    private var handed = 0
    private var cameBack = false

    public init(folder: URL? = nil) {
        self.folder = folder
        guard let folder else { return }
        if let data = try? Data(contentsOf: folder.appendingPathComponent("notes.json")),
           let pinned = try? JSONDecoder().decode(Pinned.self, from: data) {
            let shots = (pinned.shots ?? []).map(Shot.init(png:))
            stored = pinned.notes.map { kept in
                Note(number: kept.number, text: kept.text, author: kept.author, marks: kept.marks,
                     shot: kept.shot.flatMap { shots.indices.contains($0) ? shots[$0] : nil })
            }
            lastNumber = stored.map(\.number).max() ?? 0
            cameBack = !stored.isEmpty
        }
        waiting = Board.waiting(in: folder)
        latest = waiting.last?.round
    }

    /// Each round waits in a file named by its number. round.json is where 1.1.2 kept its
    /// single round.
    private static func waiting(in folder: URL) -> [(round: Round, file: URL?)] {
        let sent = folder.appendingPathComponent("sent")
        let files = [folder.appendingPathComponent("round.json")]
            + ((try? FileManager.default.contentsOfDirectory(at: sent, includingPropertiesForKeys: nil)) ?? []).filter { $0.pathExtension == "json" }
        return files.compactMap { file -> (round: Round, file: URL?)? in
            guard let data = try? Data(contentsOf: file), let round = try? JSONDecoder().decode(Round.self, from: data) else { return nil }
            return (round, file)
        }.sorted { $0.round.number < $1.round.number }
    }

    /// Written beside the file and then swapped in, so a crash in between leaves the old
    /// content or the new one, never half of it. Should the disk refuse, it still waits in memory.
    private static func write<T: Encodable>(_ value: T, to file: URL) {
        guard let data = try? JSONEncoder().encode(value) else { return }
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? data.write(to: file, options: .atomic)
    }

    private func keepNotes() {
        guard let folder else { return }
        var shots: [Shot] = []
        let notes = stored.map { note -> Pinned.Kept in
            if let shot = note.shot, !shots.contains(shot) { shots.append(shot) }
            return Pinned.Kept(number: note.number, text: note.text, author: note.author, marks: note.marks,
                               shot: note.shot.flatMap { shots.firstIndex(of: $0) })
        }
        Board.write(Pinned(notes: notes, shots: shots.map(\.png)), to: folder.appendingPathComponent("notes.json"))
    }

    private func locked<T>(_ body: () -> T) -> T {
        lock.lock()
        defer { lock.unlock() }
        return body()
    }

    /// By number.
    public var notes: [Note] { locked { stored } }

    /// Notes from the last run that no share has taken over yet.
    public var restored: Bool { locked { cameBack } }

    /// Numbers count on for as long as the app runs, across rounds. A note pinned on the same
    /// screen as one before it shares that note's shot.
    @discardableResult
    public func add(_ text: String, author: String, marks: [Mark], shot: Shot? = nil) -> Note {
        locked {
            lastNumber += 1
            let kept = shot.map { shot in stored.lazy.compactMap(\.shot).first { $0.looksLike(shot) } ?? shot }
            let note = Note(number: lastNumber, text: text, author: author, marks: marks, shot: kept)
            stored.append(note)
            keepNotes()
            return note
        }
    }

    public func update(_ number: Int, text: String, author: String, marks: [Mark]) {
        locked {
            guard let i = stored.firstIndex(where: { $0.number == number }) else { return }
            stored[i].text = text
            stored[i].author = author
            stored[i].marks = marks
            keepNotes()
        }
    }

    public func remove(_ number: Int) {
        locked {
            stored.removeAll { $0.number == number }
            keepNotes()
        }
    }

    /// Drops the unsent notes. Their numbers stay used.
    public func clear() {
        locked {
            stored.removeAll()
            keepNotes()
        }
    }

    /// Drops the notes when another share is chosen. The ones from the last run go to the
    /// first share chosen, most likely the one they were pinned to.
    public func forget() {
        locked {
            if cameBack { cameBack = false } else { stored.removeAll() }
            keepNotes()
        }
    }

    public var nextRound: Int { locked { (latest?.number ?? 0) + 1 } }

    /// Keeps the round until the assistant has it and takes its notes off the board. A note
    /// added while the round was being pictured stays.
    public func send(_ round: Round) {
        locked {
            let sent = Set(round.entries.map(\.note.number))
            stored.removeAll { sent.contains($0.number) }
            latest = round
            let file = folder?.appendingPathComponent("sent/\(round.number).json")
            if let file { Board.write(round, to: file) }
            waiting.append((round, file))
            keepNotes()
        }
    }

    public func fetched(_ round: Int) -> Bool {
        locked { latest?.number == round && handed >= round }
    }

    /// The oldest round not confirmed yet. Without one, the last round's number, 0 before the
    /// first, and the round itself unless only an unread one is wanted. An assistant that does
    /// not confirm has the round once it is handed out.
    public func fetch(unread: Bool, confirms: Bool = false) -> (number: Int, round: Round?) {
        locked {
            guard let first = waiting.first?.round else {
                guard let latest else { return (0, nil) }
                return unread ? (latest.number, nil) : (latest.number, latest)
            }
            handed = max(handed, first.number)
            if !confirms { settle(first.number) }
            return (first.number, first)
        }
    }

    public func confirm(_ round: Int) {
        locked { settle(round) }
    }

    private func settle(_ round: Int) {
        for done in waiting where done.round.number <= round {
            if let file = done.file { try? FileManager.default.removeItem(at: file) }
        }
        waiting.removeAll { $0.round.number <= round }
    }
}

/// Where a card goes beside a spot: to its right when the screen has room, else to its left,
/// else below it, and always on the screen. Everything counts from the top left.
public enum Placement {
    public static let gap: CGFloat = 12

    public static func beside(_ spot: CGRect, size: CGSize, within screen: CGRect) -> CGPoint {
        let y = min(max(spot.minY, screen.minY), screen.maxY - size.height)
        if spot.maxX + gap + size.width <= screen.maxX { return CGPoint(x: spot.maxX + gap, y: y) }
        if spot.minX - gap - size.width >= screen.minX { return CGPoint(x: spot.minX - gap - size.width, y: y) }
        let x = min(max(spot.minX, screen.minX), screen.maxX - size.width)
        return CGPoint(x: x, y: min(spot.maxY + gap, screen.maxY - size.height))
    }

    /// Above the button, or below it where the screen ends above, and never past its sides.
    public static func over(_ button: CGRect, size: CGSize, within screen: CGRect) -> CGPoint {
        let x = min(max(button.minX, screen.minX), screen.maxX - size.width)
        let y = button.minY - 8 - size.height
        return CGPoint(x: x, y: y >= screen.minY ? y : button.maxY + 8)
    }
}
