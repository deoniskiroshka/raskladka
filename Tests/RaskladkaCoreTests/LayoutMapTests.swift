import XCTest
@testable import RaskladkaCore

final class LayoutMapTests: XCTestCase {
    func testMapIsBijection() {
        var seen = Set<Character>()
        for (source, target) in LayoutMap.map {
            XCTAssertFalse(seen.contains(target), "два символа отображаются в \(target)")
            seen.insert(target)
            XCTAssertEqual(LayoutMap.map[target], source)
        }
        XCTAssertEqual(LayoutMap.map.count, seen.count)
    }

    func testRoundTripEveryMappedCharacter() {
        for character in LayoutMap.map.keys {
            let text = String(character)
            XCTAssertEqual(LayoutMap.convert(LayoutMap.convert(text)), text)
        }
    }

    func testExamples() {
        XCTAssertEqual(LayoutMap.convert("ghbdtn"), "привет")
        XCTAssertEqual(LayoutMap.convert("ntcn"), "тест")
        XCTAssertEqual(LayoutMap.convert("руддщ"), "hello")
        XCTAssertEqual(LayoutMap.convert("hello"), "руддщ")
        XCTAssertEqual(LayoutMap.convert("Ghbdtn"), "Привет")
        XCTAssertEqual(LayoutMap.convert("GHBDTN"), "ПРИВЕТ")
        XCTAssertEqual(LayoutMap.convert(",f,eirf"), "бабушка")
        XCTAssertEqual(LayoutMap.convert("{jhjij"), "Хорошо")
        XCTAssertEqual(LayoutMap.convert("cnj."), "стою")
    }

    func testYoAndHardSign() {
        XCTAssertEqual(LayoutMap.convert("`"), "ё")
        XCTAssertEqual(LayoutMap.convert("~"), "Ё")
        XCTAssertEqual(LayoutMap.convert("]"), "ъ")
        XCTAssertEqual(LayoutMap.convert("ёжик"), "`;br")
    }
}
