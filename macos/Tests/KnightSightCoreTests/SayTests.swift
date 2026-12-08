import XCTest
@testable import KnightSightCore

final class SayTests: XCTestCase {
    func testAScreenIsNamedByItsNumberAndSize() {
        XCTAssertEqual(Say(german: false).screen(1, width: 2560, height: 1440), "Screen 1 (2560 x 1440)")
        XCTAssertEqual(Say(german: true).screen(2, width: 1440, height: 900), "Bildschirm 2 (1440 x 900)")
    }

    func testAPictureNamesTheNotesOnIt() {
        XCTAssertEqual(Say(german: false).pictureOf(1, notes: [4]), "Picture 1: note 4")
        XCTAssertEqual(Say(german: false).pictureOf(2, notes: [2, 3]), "Picture 2: notes 2, 3")
        XCTAssertEqual(Say(german: true).pictureOf(1, notes: [4]), "Bild 1: Notiz 4")
        XCTAssertEqual(Say(german: true).pictureOf(2, notes: [2, 3]), "Bild 2: Notizen 2, 3")
    }
}
