import XCTest
@testable import RaskladkaCore

final class TypingSessionTests: XCTestCase {
    private func session() -> TypingSession {
        TypingSession(detector: Detector.bundled())
    }

    func testFixOnSpace() {
        var typing = session()
        for character in "ghbdtn" {
            XCTAssertEqual(typing.handle(.character(character)), .none)
        }
        XCTAssertEqual(
            typing.handle(.separator(" ")),
            .replace(deleteCount: 6, insert: "привет", switchTo: .russian)
        )
        XCTAssertTrue(typing.canUndo)
    }

    func testCorrectWordIsLeftAlone() {
        var typing = session()
        for character in "hello" {
            XCTAssertEqual(typing.handle(.character(character)), .none)
        }
        XCTAssertEqual(typing.handle(.separator(" ")), .none)
        XCTAssertFalse(typing.canUndo)
    }

    func testBackspaceRightAfterFixRevertsIt() {
        var typing = session()
        type("руддщ", into: &typing)
        XCTAssertEqual(
            typing.handle(.separator(" ")),
            .replace(deleteCount: 5, insert: "hello", switchTo: .english)
        )
        XCTAssertEqual(
            typing.handle(.backspace),
            .undo(deleteCount: 6, insert: "руддщ", switchTo: .russian)
        )
        XCTAssertFalse(typing.canUndo)
        XCTAssertEqual(typing.handle(.separator(" ")), .none, "сразу после отмены слово не заменяется снова")
    }

    func testMenuUndoKeepsTextTypedAfterTheFix() {
        var typing = session()
        type("ghbdtn", into: &typing)
        _ = typing.handle(.separator(" "))
        type("мир", into: &typing)
        XCTAssertEqual(
            typing.menuUndo(),
            .undo(deleteCount: 10, insert: "ghbdtn мир", switchTo: .english)
        )
        XCTAssertFalse(typing.canUndo)
    }

    func testDigitPreventsFix() {
        var typing = session()
        type("ghbdtn", into: &typing)
        _ = typing.handle(.character("1"))
        XCTAssertEqual(typing.handle(.separator(" ")), .none)
    }

    func testCancelDropsUndo() {
        var typing = session()
        type("ntcn", into: &typing)
        _ = typing.handle(.separator("\n"))
        XCTAssertTrue(typing.canUndo)
        XCTAssertEqual(typing.handle(.cancel), .none)
        XCTAssertNil(typing.menuUndo())
    }

    func testShortWordsStay() {
        var typing = session()
        type("ok", into: &typing)
        XCTAssertEqual(typing.handle(.separator(" ")), .none)
        type("и", into: &typing)
        XCTAssertEqual(typing.handle(.separator(" ")), .none)
        type("a", into: &typing)
        XCTAssertEqual(typing.handle(.separator(" ")), .none)
    }

    private func type(_ text: String, into session: inout TypingSession) {
        for character in text {
            _ = session.handle(.character(character))
        }
    }
}
