import CoreGraphics
import Foundation
import XCTest
@testable import KnightSightCore

/// A picture of the share in a single colour, made the way a capture is.
func filled(_ red: CGFloat, _ green: CGFloat, _ blue: CGFloat) -> Shot {
    let context = CGContext(data: nil, width: 20, height: 10, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.setFillColor(CGColor(srgbRed: red, green: green, blue: blue, alpha: 1))
    context.fill(CGRect(x: 0, y: 0, width: 20, height: 10))
    return Shot(context.makeImage()!)
}

final class PinboardTests: XCTestCase {
    let share = Share(area: CGRect(x: 100, y: 200, width: 800, height: 600), pixelsPerPoint: 2, reachable: true)
    let blank = filled(1, 1, 1)
    let pin = Mark(CGRect(x: 400, y: 300, width: 0, height: 0))
    let box = Mark(CGRect(x: 10, y: 10, width: 20, height: 20))
    let dot = Mark(.zero)

    func note(_ marks: Mark..., number: Int = 1, text: String = "Here.", author: String = "") -> Note {
        Note(number: number, text: text, author: author, marks: marks)
    }

    func line(_ width: CGFloat, _ xy: CGFloat...) -> Stroke {
        Stroke(width: width, points: stride(from: 0, to: xy.count, by: 2).map { CGPoint(x: xy[$0], y: xy[$0 + 1]) })
    }

    func drawing(_ strokes: Stroke...) -> Mark {
        Mark(strokes: strokes)
    }

    func round(_ notes: [Note], number: Int = 1) -> Round {
        Round(number: number, sent: Date(timeIntervalSince1970: 0), title: "notes.txt", share: share, shot: blank, notes: notes,
              overview: { _, _ in Data([7]) }) { _, _, _, _ in Data([9]) }
    }

    /// A round whose pictures name the shot they were drawn from and the notes on them, and
    /// whose crops name their shot.
    func pictured(_ notes: [Note], sent: Shot, _ names: [(shot: Shot, name: String)]) -> Round {
        func name(_ shot: Shot) -> String { names.first { $0.shot === shot }!.name }
        return Round(number: 1, sent: Date(timeIntervalSince1970: 0), title: "t", share: share, shot: sent, notes: notes,
                     overview: { shot, on in Data("\(name(shot)) \(on.map(\.number))".utf8) }) { shot, _, _, _ in Data("crop of \(name(shot))".utf8) }
    }

    func testNumbersCountOnAcrossRoundsAndClearing() {
        let board = Board()
        board.add("One", author: "", marks: [dot])
        board.add("Two", author: "", marks: [dot])
        board.send(round(board.notes))
        XCTAssertEqual(board.add("Three", author: "", marks: [dot]).number, 3)
        board.clear()
        XCTAssertEqual(board.add("Four", author: "", marks: [dot]).number, 4)
        XCTAssertEqual(board.notes.map(\.number), [4])
    }

    func testSendingTakesOnlyItsOwnNotesOffTheBoard() {
        let board = Board()
        let first = board.add("One", author: "", marks: [dot])
        board.add("Two", author: "", marks: [dot])
        board.send(round([first]))
        XCTAssertEqual(board.notes.map(\.text), ["Two"])
    }

    func testRoundsCountUpAndTheLatestComesBackOnceAllAreFetched() {
        let board = Board()
        XCTAssertEqual(board.nextRound, 1)
        board.send(round([note(dot)], number: board.nextRound))
        board.send(round([note(dot, number: 2)], number: board.nextRound))
        XCTAssertEqual(board.nextRound, 3)
        XCTAssertEqual(board.fetch(unread: true).number, 1)
        XCTAssertEqual(board.fetch(unread: true).number, 2)
        let (number, latest) = board.fetch(unread: false)
        XCTAssertEqual(number, 2)
        XCTAssertEqual(latest?.entries.map(\.note.number), [2])
    }

    func testARoundCountsAsFetchedOnceHandedOut() {
        let board = Board()
        board.send(round([note(dot)]))
        XCTAssertFalse(board.fetched(1))
        _ = board.fetch(unread: true)
        XCTAssertTrue(board.fetched(1))
        board.send(round([note(dot, number: 2)], number: 2))
        XCTAssertFalse(board.fetched(2))
    }

    func tempFolder() -> URL {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("knightsight-\(UUID().uuidString)")
        addTeardownBlock { try? FileManager.default.removeItem(at: folder) }
        return folder
    }

    func testASentRoundWaitsForTheAssistantAcrossARestart() {
        let folder = tempFolder()
        let sent = note(box, pin, number: 3, text: "Cut off", author: "Junker")
        Board(folder: folder).send(round([sent], number: 2))
        let (number, latest) = Board(folder: folder).fetch(unread: true, confirms: true)
        XCTAssertEqual(number, 2)
        XCTAssertEqual(latest?.title, "notes.txt")
        XCTAssertEqual(latest?.image, Data([7]))
        XCTAssertEqual(latest?.entries.map(\.note), [sent])
        XCTAssertEqual(latest?.entries.first?.marks.map(\.place), [share.picture(box.box), share.picture(pin.box)])
        XCTAssertEqual(latest?.entries.first?.marks.map(\.image), [Data([9]), Data([9])])
    }

    func testARoundWaitsOnDiskUntilTheAssistantConfirmsIt() {
        let folder = tempFolder()
        let board = Board(folder: folder)
        board.send(round([note(dot)]))
        XCTAssertNotNil(board.fetch(unread: true, confirms: true).round)
        XCTAssertNotNil(Board(folder: folder).fetch(unread: true, confirms: true).round)
        board.confirm(1)
        XCTAssertNil(Board(folder: folder).fetch(unread: true, confirms: true).round)
    }

    func testAnUnconfirmedRoundIsHandedOutAgain() {
        let board = Board(folder: tempFolder())
        board.send(round([note(dot)]))
        _ = board.fetch(unread: true, confirms: true)
        XCTAssertNotNil(board.fetch(unread: true, confirms: true).round)
        board.confirm(1)
        let after = board.fetch(unread: true, confirms: true)
        XCTAssertEqual(after.number, 1)
        XCTAssertNil(after.round)
    }

    func testARoundIsDroppedOnceHandedOutWhenTheAssistantDoesNotConfirm() {
        let folder = tempFolder()
        let board = Board(folder: folder)
        board.send(round([note(dot)]))
        _ = board.fetch(unread: true)
        XCTAssertEqual(Board(folder: folder).fetch(unread: false).number, 0)
    }

    func testRoundsSentBeforeAnyIsFetchedWaitInTurn() {
        let folder = tempFolder()
        let board = Board(folder: folder)
        board.send(round([note(dot, text: "first")], number: 1))
        board.send(round([note(dot, number: 2, text: "second")], number: 2))
        let restarted = Board(folder: folder)
        XCTAssertEqual(restarted.fetch(unread: true, confirms: true).round?.entries.map(\.note.text), ["first"])
        restarted.confirm(1)
        XCTAssertEqual(restarted.fetch(unread: true, confirms: true).round?.entries.map(\.note.text), ["second"])
    }

    func testRoundsCountOnFromTheOneThatWaited() {
        let folder = tempFolder()
        Board(folder: folder).send(round([note(dot)]))
        XCTAssertEqual(Board(folder: folder).nextRound, 2)
    }

    func testARoundInTheEarlierFileIsHandedOutAndConfirmed() throws {
        let folder = tempFolder()
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let file = folder.appendingPathComponent("round.json")
        try JSONEncoder().encode(round([note(dot)], number: 4)).write(to: file)
        let board = Board(folder: folder)
        XCTAssertEqual(board.fetch(unread: true, confirms: true).number, 4)
        board.confirm(4)
        XCTAssertFalse(FileManager.default.fileExists(atPath: file.path))
    }

    func testAnUnreadableFileCountsAsNothingSent() throws {
        let folder = tempFolder()
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try Data("{not json".utf8).write(to: folder.appendingPathComponent("round.json"))
        XCTAssertEqual(Board(folder: folder).fetch(unread: false).number, 0)
    }

    func testAPinnedNoteIsBackAfterARestart() {
        let folder = tempFolder()
        Board(folder: folder).add("Why two?", author: "Junker", marks: [box, pin])
        XCTAssertEqual(Board(folder: folder).notes, [Note(number: 1, text: "Why two?", author: "Junker", marks: [box, pin])])
    }

    func testAnEditedNoteIsKeptAsEdited() {
        let folder = tempFolder()
        let board = Board(folder: folder)
        let added = board.add("first", author: "", marks: [box])
        board.update(added.number, text: "second", author: "Junker", marks: [pin])
        XCTAssertEqual(Board(folder: folder).notes, [Note(number: 1, text: "second", author: "Junker", marks: [pin])])
    }

    func testADeletedNoteStaysGoneAfterARestart() {
        let folder = tempFolder()
        let board = Board(folder: folder)
        let gone = board.add("gone", author: "", marks: [box])
        board.add("kept", author: "", marks: [box])
        board.remove(gone.number)
        XCTAssertEqual(Board(folder: folder).notes.map(\.text), ["kept"])
    }

    func testSentNotesLeaveThePinboardForGood() {
        let folder = tempFolder()
        let board = Board(folder: folder)
        board.send(round([board.add("sent", author: "", marks: [box])]))
        XCTAssertEqual(Board(folder: folder).notes, [])
    }

    func testNumbersCountOnFromTheNotesThatCameBack() {
        let folder = tempFolder()
        let board = Board(folder: folder)
        board.add("one", author: "", marks: [box])
        board.add("two", author: "", marks: [box])
        XCTAssertEqual(Board(folder: folder).add("three", author: "", marks: [box]).number, 3)
    }

    func testNotesFromLastTimeStayForTheFirstShare() {
        let folder = tempFolder()
        Board(folder: folder).add("from last time", author: "", marks: [box])
        let board = Board(folder: folder)
        XCTAssertTrue(board.restored)
        board.forget()
        XCTAssertEqual(board.notes.count, 1)
        XCTAssertFalse(board.restored)
        board.forget()
        XCTAssertEqual(Board(folder: folder).notes, [])
    }

    func testAnUnreadableNotesFileStartsAnEmptyPinboard() throws {
        let folder = tempFolder()
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try Data(#"{"notes": [{"number": "x"}]}"#.utf8).write(to: folder.appendingPathComponent("notes.json"))
        let board = Board(folder: folder)
        XCTAssertEqual(board.notes, [])
        XCTAssertFalse(board.restored)
    }

    func testNotesFromLastTimeAreCounted() {
        XCTAssertEqual(Say(german: false).fromLastTime(1), "1 note from last time is waiting. Share the same window or region again to see it.")
        XCTAssertEqual(Say(german: true).fromLastTime(2), "2 Notizen vom letzten Mal warten. Gib dasselbe Fenster oder denselben Bereich wieder frei, dann siehst du sie.")
    }

    func testAnUpdateKeepsTheNumberAndTakesTheMarksAsEdited() {
        let board = Board()
        let mark = Mark(CGRect(x: 5, y: 6, width: 7, height: 8))
        let added = board.add("Old", author: "A", marks: [mark])
        board.update(added.number, text: "New", author: "B", marks: [mark, pin])
        XCTAssertEqual(board.notes, [Note(number: 1, text: "New", author: "B", marks: [mark, pin])])
    }

    func testANoteWithOneMarkIsLabelledWithItsNumber() {
        XCTAssertEqual(note(box, number: 3).labels, ["3"])
    }

    func testSeveralMarksTakeLettersInTheOrderTheyWereMade() {
        XCTAssertEqual(note(box, pin, dot, number: 12).labels, ["12a", "12b", "12c"])
    }

    func testADraftTakesMarksUntilTheLettersRunOut() {
        var draft = Draft(number: nil, marks: [box])
        for _ in 1..<26 { XCTAssertTrue(draft.add(pin)) }
        XCTAssertFalse(draft.add(dot))
        XCTAssertEqual(draft.marks.count, 26)
        XCTAssertEqual(Note(number: 1, text: "", author: "", marks: draft.marks).labels.last, "1z")
    }

    func testADraftGivesUpAnyMarkButTheLast() {
        var draft = Draft(number: 4, marks: [box, pin, dot])
        XCTAssertTrue(draft.remove(at: 1))
        XCTAssertEqual(draft.marks, [box, dot])
        XCTAssertTrue(draft.remove(at: 0))
        XCTAssertFalse(draft.remove(at: 0))
        XCTAssertEqual(draft.marks, [dot])
        XCTAssertEqual(draft.number, 4)
    }

    func testARectangleCropsWithAMarginCutToTheShare() {
        XCTAssertEqual(share.cropBox(for: CGRect(x: 100, y: 100, width: 50, height: 20)), CGRect(x: 76, y: 76, width: 98, height: 68))
        XCTAssertEqual(share.cropBox(for: CGRect(x: 10, y: 590, width: 50, height: 10)), CGRect(x: 0, y: 566, width: 84, height: 34))
    }

    func testAPinCropsABoxAroundItCutToTheShare() {
        XCTAssertEqual(share.cropBox(for: pin.box), CGRect(x: 280, y: 180, width: 240, height: 240))
        XCTAssertEqual(share.cropBox(for: CGRect(x: 790, y: 20, width: 0, height: 0)), CGRect(x: 670, y: 0, width: 130, height: 140))
    }

    func testAMarkOutsideTheShareHasNoCrop() {
        XCTAssertNil(share.cropBox(for: CGRect(x: 820, y: 10, width: 30, height: 30)))
        XCTAssertNil(share.cropBox(for: CGRect(x: 10, y: 600, width: 0, height: 0)))
    }

    func testEveryMarkOfANoteGetsItsOwnCrop() {
        var cropped: [String] = []
        let sent = Round(number: 1, sent: Date(timeIntervalSince1970: 0), title: "notes.txt", share: share, shot: blank,
                         notes: [note(box, Mark(CGRect(x: 820, y: 10, width: 30, height: 30)), pin, number: 5)], overview: { _, _ in Data([7]) }) { _, note, i, area in
            cropped.append("\(note.label(i)) \(area)")
            return Data([UInt8(i)])
        }
        let marks = sent.entries[0].marks
        XCTAssertEqual(marks.map(\.label), ["5a", "5b", "5c"])
        XCTAssertEqual(marks.map(\.image), [Data([0]), nil, Data([2])])
        XCTAssertEqual(cropped, ["5a \(share.cropBox(for: box.box)!)", "5c \(share.cropBox(for: pin.box)!)"])
    }

    func testCropsKeepTheScreenDensityUntilTheLongerEdgeHitsTheLimit() {
        XCTAssertEqual(share.cropScale(CGRect(x: 0, y: 0, width: 240, height: 240)), 2)
        XCTAssertEqual(share.cropScale(CGRect(x: 0, y: 0, width: 1568, height: 100)), 1)
    }

    func testMarksLandInPictureCoordinates() {
        let wide = Share(area: CGRect(x: 0, y: 0, width: 3136, height: 1000), pixelsPerPoint: 2, reachable: true)
        XCTAssertEqual(wide.picture(CGRect(x: 100, y: 50, width: 20, height: 10)), CGRect(x: 50, y: 25, width: 10, height: 5))
        let sharp = Share(area: CGRect(x: 0, y: 0, width: 784, height: 600), pixelsPerPoint: 2, reachable: true)
        XCTAssertEqual(sharp.picture(CGRect(x: 100, y: 50, width: 0, height: 0)), CGRect(x: 200, y: 100, width: 0, height: 0))
    }

    func testACardGoesRightOfTheSpotWhenTheScreenHasRoom() {
        let screen = CGRect(x: 0, y: 25, width: 1440, height: 875)
        let size = CGSize(width: 300, height: 200)
        XCTAssertEqual(Placement.beside(CGRect(x: 100, y: 100, width: 50, height: 50), size: size, within: screen), CGPoint(x: 162, y: 100))
        XCTAssertEqual(Placement.beside(CGRect(x: 1200, y: 800, width: 50, height: 50), size: size, within: screen), CGPoint(x: 888, y: 700))
        XCTAssertEqual(Placement.beside(CGRect(x: 0, y: 0, width: 1440, height: 400), size: size, within: screen), CGPoint(x: 0, y: 412))
    }

    func testSentCountsTheNotes() {
        XCTAssertEqual(Say(german: false).sent(1), "Sent 1 note. Your assistant can fetch it now.")
        XCTAssertEqual(Say(german: false).sent(3), "Sent 3 notes. Your assistant can fetch them now.")
        XCTAssertEqual(Say(german: true).sent(1), "1 Notiz gesendet. Dein Assistent kann sie abholen.")
        XCTAssertEqual(Say(german: true).sent(3), "3 Notizen gesendet. Dein Assistent kann sie abholen.")
    }

    func testTheListSaysWhatEachMarkIsAndCountsSeveral() {
        XCTAssertEqual(Say(german: false).describe([box]), "Area 20 x 20")
        XCTAssertEqual(Say(german: false).describe([box, pin]), "2 spots: Area 20 x 20, Pin")
        XCTAssertEqual(Say(german: true).describe([box, pin, dot]), "3 Stellen: Bereich 20 x 20, Nadel, Nadel")
    }

    func testThePinboardShortcutIsCmdShiftA() {
        XCTAssertEqual(Say(german: false).pinboardTip, "Pinboard (Cmd+Shift+A)")
        XCTAssertEqual(Say(german: true).pinboardTip, "Pinnwand (Cmd+Umschalt+A)")
        XCTAssertTrue(Say(german: false).help.contains("Cmd+Shift+A opens the pinboard while you share.\nMark spots, write a note to them and click Done,\nthen your assistant can fetch them."))
        XCTAssertTrue(Say(german: true).help.contains("Cmd+Umschalt+A öffnet beim Freigeben die Pinnwand.\nMarkier Stellen, schreib eine Notiz dazu und\nklick auf Fertig. Dann kann dein Assistent sie abholen."))
    }

    func testTheFileCarriesItsPicturesAndEscapesWhatWasTyped() {
        let page = round([note(box, text: "<b>bold</b> & \"quoted\"", author: "Junker")]).page(Say(german: false))
        XCTAssertTrue(page.hasPrefix("<!doctype html>"))
        XCTAssertTrue(page.contains("<html lang=\"en\">"))
        XCTAssertTrue(page.contains("<h1>Pinboard notes on notes.txt</h1>"))
        XCTAssertTrue(page.contains("Round 1"))
        XCTAssertTrue(page.contains("src=\"data:image/png;base64,Bw==\""))
        XCTAssertTrue(page.contains("src=\"data:image/png;base64,CQ==\""))
        XCTAssertTrue(page.contains("&lt;b&gt;bold&lt;/b&gt; &amp; &quot;quoted&quot;"))
        XCTAssertTrue(page.contains(">from Junker<"))
        XCTAssertTrue(page.contains("background: #a56eff"))
        XCTAssertFalse(page.contains("class=\"kind\""))
        XCTAssertFalse(page.contains("<b>"))
        XCTAssertFalse(page.contains("<figcaption"))
    }

    func testTheFileShowsEveryCropOfANoteWithItsLabel() {
        let page = round([note(box, pin, number: 7)]).page(Say(german: false))
        XCTAssertEqual(page.components(separatedBy: "src=\"data:image/png;base64,CQ==\"").count, 3)
        XCTAssertTrue(page.contains(">7a</span></figcaption>"))
        XCTAssertTrue(page.contains(">7b</span></figcaption>"))
    }

    func testTheFileSpeaksThePersonsLanguage() {
        let page = round([note(Mark(CGRect(x: 10, y: 10, width: 0, height: 0)), author: "Junker")]).page(Say(german: true))
        XCTAssertTrue(page.contains("<html lang=\"de\">"))
        XCTAssertTrue(page.contains("Pinnwand-Notizen zu notes.txt"))
        XCTAssertTrue(page.contains("Runde 1"))
        XCTAssertTrue(page.contains(">von Junker<"))
    }

    func testTheFileLeavesOutAnEmptyAuthor() {
        let page = round([note(box)]).page(Say(german: false))
        XCTAssertFalse(page.contains("class=\"from\""))
    }

    func testNotesPinnedOnDifferentScreensKeepTheirOwnPictures() {
        let board = Board()
        let welcome = filled(1, 0, 0), settings = filled(0, 0, 1), sent = filled(0, 1, 0)
        board.add("On the welcome dialog", author: "", marks: [box], shot: welcome)
        board.add("In the settings", author: "", marks: [box], shot: settings)
        let round = pictured(board.notes, sent: sent, [(welcome, "welcome"), (settings, "settings"), (sent, "sent")])
        XCTAssertEqual(round.entries.map { $0.marks[0].image }, [Data("crop of welcome".utf8), Data("crop of settings".utf8)])
        XCTAssertEqual(round.pictures?.map(\.image), [Data("welcome [1]".utf8), Data("settings [2]".utf8)])
        XCTAssertEqual(round.pictures?.map(\.notes), [[1], [2]])
        XCTAssertEqual(round.pictures?.map(\.width), [1568, 1568])
        XCTAssertEqual(round.entries.map(\.picture), [1, 2])
        XCTAssertEqual(round.image, Data("welcome [1]".utf8))
    }

    func testNotesPinnedOnTheSameScreenShareOnePicture() {
        let board = Board()
        let first = filled(1, 0, 0), again = filled(1, 0, 0), sent = filled(0, 1, 0)
        board.add("One", author: "", marks: [box], shot: first)
        board.add("Two", author: "", marks: [pin], shot: again)
        let round = pictured(board.notes, sent: sent, [(first, "first"), (again, "again"), (sent, "sent")])
        XCTAssertNil(round.pictures)
        XCTAssertEqual(round.entries.map(\.picture), [nil, nil])
        XCTAssertEqual(round.image, Data("first [1, 2]".utf8))
    }

    func testANoteWithoutAPictureOfItsOwnUsesTheOneTakenWhenSent() {
        let sent = filled(0, 1, 0)
        let round = pictured([note(box)], sent: sent, [(sent, "sent")])
        XCTAssertEqual(round.entries[0].marks[0].image, Data("crop of sent".utf8))
        XCTAssertEqual(round.image, Data("sent [1]".utf8))
        XCTAssertNil(round.pictures)
    }

    func testANotePictureIsBackAfterARestart() throws {
        let folder = tempFolder()
        let welcome = filled(1, 0, 0)
        let board = Board(folder: folder)
        board.add("Here", author: "", marks: [box], shot: welcome)
        board.add("Also here", author: "", marks: [pin], shot: filled(1, 0, 0))
        let notes = Board(folder: folder).notes
        let shot = try XCTUnwrap(notes.first?.shot)
        XCTAssertTrue(shot.looksLike(welcome))
        XCTAssertFalse(shot.looksLike(filled(0, 0, 1)))
        XCTAssertTrue(notes[1].shot === shot)
    }

    func testEachPictureIsKeptOnceInTheNotesFile() throws {
        let folder = tempFolder()
        let board = Board(folder: folder)
        board.add("One", author: "", marks: [box], shot: filled(1, 0, 0))
        board.add("Two", author: "", marks: [box], shot: filled(1, 0, 0))
        board.add("Three", author: "", marks: [box], shot: filled(0, 0, 1))
        board.add("Four", author: "", marks: [box])
        let kept = try json(folder.appendingPathComponent("notes.json"))
        XCTAssertEqual((kept["shots"] as? [String])?.count, 2)
        let notes = try XCTUnwrap(kept["notes"] as? [[String: Any]])
        XCTAssertEqual(notes.map { $0["shot"] as? Int }, [0, 0, 1, nil])
    }

    func testTheFileShowsEveryPictureWithItsNotes() {
        let board = Board()
        let welcome = filled(1, 0, 0), settings = filled(0, 0, 1), sent = filled(0, 1, 0)
        board.add("One", author: "", marks: [box], shot: welcome)
        board.add("Two", author: "", marks: [box], shot: settings)
        board.add("Three", author: "", marks: [pin], shot: settings)
        let page = pictured(board.notes, sent: sent, [(welcome, "welcome"), (settings, "settings"), (sent, "sent")]).page(Say(german: false))
        XCTAssertTrue(page.contains("<figcaption>Picture 1: note 1</figcaption>"), page)
        XCTAssertTrue(page.contains("<figcaption>Picture 2: notes 2, 3</figcaption>"), page)
    }

    func json(_ file: URL) throws -> [String: Any] {
        try XCTUnwrap(try JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any])
    }

    func testADrawingSpansItsStrokesAndHalfTheWidestLine() {
        let mark = drawing(line(4, 10, 20, 50, 60), line(10, 30, 40, 35, 45))
        XCTAssertEqual(mark.box, CGRect(x: 5, y: 15, width: 50, height: 50))
        XCTAssertTrue(mark.isDrawing)
        XCTAssertFalse(mark.isPin)
        XCTAssertFalse(box.isDrawing)
    }

    func testEachSortOfMarkWearsItsOwnColour() {
        XCTAssertEqual(pin.color, 0xFF832B)
        XCTAssertEqual(box.color, 0xA56EFF)
        XCTAssertEqual(drawing(line(4, 1, 1, 9, 9)).color, 0xEE5396)
    }

    func testTheCardCountsTheStrokesOfADrawing() {
        XCTAssertEqual(Say(german: false).describe([drawing(line(4, 1, 1, 9, 9), line(4, 2, 2, 8, 8))]), "Drawing, 2 strokes")
        XCTAssertEqual(Say(german: true).describe([drawing(line(4, 1, 1, 9, 9))]), "Zeichnung, 1 Strich")
        XCTAssertEqual(Say(german: false).describe([box, drawing(line(4, 1, 1, 9, 9))]), "2 spots: Area 20 x 20, Drawing, 1 stroke")
    }

    func testAStrokeGoesIntoTheLastDrawingOrStartsOne() {
        var draft = Draft(number: nil, marks: [box])
        XCTAssertTrue(draft.draw(line(4, 1, 1)))
        XCTAssertEqual(draft.marks.count, 2)
        XCTAssertTrue(draft.marks[1].isDrawing)
        draft.extend(to: CGPoint(x: 5, y: 6))
        XCTAssertTrue(draft.draw(line(6, 2, 2)))
        XCTAssertEqual(draft.marks.count, 2)
        XCTAssertEqual(draft.marks[1].strokes, [line(4, 1, 1, 5, 6), line(6, 2, 2)])
    }

    func testAFullNoteTakesNoNewDrawing() {
        var draft = Draft(number: nil, marks: Array(repeating: box, count: Note.maxMarks))
        XCTAssertFalse(draft.draw(line(4, 1, 1)))
        XCTAssertFalse(draft.drawn)
    }

    func testTakingBackStrokesLeavesAnEmptyDrawingThatCannotBeSaved() {
        var draft = Draft(number: nil, marks: [pin, drawing(line(4, 1, 1, 9, 9), line(6, 2, 2, 8, 8))])
        XCTAssertTrue(draft.takeBack())
        XCTAssertEqual(draft.marks[1].strokes?.map(\.width), [4])
        XCTAssertTrue(draft.ready)
        XCTAssertTrue(draft.takeBack())
        XCTAssertFalse(draft.ready)
        XCTAssertFalse(draft.canTakeBack)
        XCTAssertTrue(draft.drawn)
        XCTAssertTrue(draft.marks[1].isEmpty)
        XCTAssertFalse(draft.takeBack())
    }

    func testANoteWithoutADrawingHasNoStrokeToTakeBack() {
        var draft = Draft(number: nil, marks: [box])
        XCTAssertFalse(draft.takeBack())
        XCTAssertFalse(draft.drawn)
        XCTAssertTrue(draft.ready)
    }

    func testTakingBackAStrokeLeavesTheSavedNoteAlone() {
        let board = Board()
        let saved = board.add("Here", author: "", marks: [drawing(line(4, 1, 1, 9, 9), line(6, 2, 2, 8, 8))])
        var draft = Draft(number: saved.number, marks: saved.marks)
        draft.takeBack()
        XCTAssertEqual(board.notes[0].marks[0].strokes?.count, 2)
    }

    func testADrawingIsBackAfterARestartWithEveryStrokeAndWidth() {
        let folder = tempFolder()
        let circled = drawing(line(3, 10, 10, 20, 15, 30, 10), line(12.5, 5, 40, 60, 40))
        Board(folder: folder).add("Circled", author: "Junker", marks: [circled, box])
        let marks = Board(folder: folder).notes.first?.marks
        XCTAssertEqual(marks, [circled, box])
        XCTAssertEqual(marks?.first?.strokes?.map(\.width), [3, 12.5])
        XCTAssertEqual(marks?.first?.strokes?.first?.points[1], CGPoint(x: 20, y: 15))
    }

    func testADrawingIsKeptAsItsStrokesAndANoteWithoutAKind() throws {
        let folder = tempFolder()
        Board(folder: folder).add("Here", author: "", marks: [drawing(line(5, 10, 10, 30, 30))])
        let notes = try XCTUnwrap(try json(folder.appendingPathComponent("notes.json"))["notes"] as? [[String: Any]])
        XCTAssertNil(notes[0]["kind"])
        let mark = try XCTUnwrap((notes[0]["marks"] as? [[String: Any]])?.first)
        XCTAssertEqual(Array(mark.keys), ["strokes"])
        let stroke = try XCTUnwrap((mark["strokes"] as? [[String: Any]])?.first)
        XCTAssertEqual(stroke["width"] as? Double, 5)
        XCTAssertEqual(stroke["points"] as? [[Double]], [[10, 10], [30, 30]])
    }

    func testNotesKeptWithAKindStillComeBack() throws {
        let folder = tempFolder()
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let rectangle = String(decoding: try JSONEncoder().encode(CGRect(x: 1, y: 2, width: 3, height: 4)), as: UTF8.self)
        let kept = #"{"notes": [{"number": 4, "kind": "bug", "text": "old", "author": "", "marks": [\#(rectangle)]}]}"#
        try Data(kept.utf8).write(to: folder.appendingPathComponent("notes.json"))
        let board = Board(folder: folder)
        XCTAssertEqual(board.notes, [Note(number: 4, text: "old", author: "", marks: [Mark(CGRect(x: 1, y: 2, width: 3, height: 4))])])
        XCTAssertEqual(board.add("new", author: "", marks: [box]).number, 5)
    }

    func testARoundCarriesTheStrokesOfADrawingInPictureCoordinates() {
        let even = Share(area: CGRect(x: 0, y: 0, width: 800, height: 600), pixelsPerPoint: 1.5, reachable: true)
        let sent = Round(number: 1, sent: Date(timeIntervalSince1970: 0), title: "t", share: even, shot: blank,
                         notes: [note(drawing(line(4, 100, 50, 140, 80), line(8, 120, 60, 130, 70)))], overview: { _, _ in Data() }) { _, _, _, _ in Data() }
        let mark = sent.entries[0].marks[0]
        XCTAssertEqual(mark.place, CGRect(x: 144, y: 69, width: 72, height: 57))
        XCTAssertEqual(mark.strokes, [line(6, 150, 75, 210, 120), line(12, 180, 90, 195, 105)])
    }

    func testTheFileNamesTheWidthOfEveryStroke() {
        let plain = Share(area: CGRect(x: 0, y: 0, width: 800, height: 600), pixelsPerPoint: 1, reachable: true)
        let sent = Round(number: 1, sent: Date(timeIntervalSince1970: 0), title: "t", share: plain, shot: blank,
                         notes: [note(drawing(line(4, 10, 10, 30, 30), line(12, 20, 10, 20, 40)))], overview: { _, _ in Data([7]) }) { _, _, _, _ in Data([9]) }
        let page = sent.page(Say(german: false))
        XCTAssertTrue(page.contains("<p class=\"where\">Drawing, 2 strokes: 4 px, 12 px</p>"))
        XCTAssertTrue(page.contains("background: #ee5396"))
        XCTAssertFalse(page.contains("class=\"kind\""))
    }

    func testAWidthIsWrittenToATenthWithThePersonsDecimalMark() {
        XCTAssertEqual(Say(german: false).pixels(12), "12 px")
        XCTAssertEqual(Say(german: false).pixels(7.84), "7.8 px")
        XCTAssertEqual(Say(german: true).strokes([4, 12.5]), "Zeichnung, 2 Striche: 4 px, 12,5 px")
    }

    func testPenWidthStaysBetweenOneAndTwentyFourPoints() {
        XCTAssertEqual(PenWidth.fit(0), 1)
        XCTAssertEqual(PenWidth.fit(80), 24)
        XCTAssertEqual(PenWidth.fit(7.4), 7)
        XCTAssertEqual(PenWidth.parse("12"), 12)
        XCTAssertEqual(PenWidth.parse(nil), PenWidth.standard)
        XCTAssertEqual(PenWidth.parse(""), PenWidth.standard)
        XCTAssertEqual(PenWidth.parse("thick"), PenWidth.standard)
        XCTAssertEqual(PenWidth.parse("99"), PenWidth.standard)
        XCTAssertEqual(PenWidth.standard, 5)
    }

    func testTheWidthsStandAboveThePenButtonOrBelowItAtTheTopOfTheScreen() {
        let screen = CGRect(x: 0, y: 25, width: 1440, height: 875)
        let size = CGSize(width: 232, height: 102)
        XCTAssertEqual(Placement.over(CGRect(x: 400, y: 300, width: 80, height: 28), size: size, within: screen), CGPoint(x: 400, y: 190))
        XCTAssertEqual(Placement.over(CGRect(x: 400, y: 60, width: 80, height: 28), size: size, within: screen), CGPoint(x: 400, y: 96))
        XCTAssertEqual(Placement.over(CGRect(x: 1300, y: 300, width: 80, height: 28), size: size, within: screen), CGPoint(x: 1208, y: 190))
    }
}
