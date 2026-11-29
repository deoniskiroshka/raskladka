import XCTest
@testable import RaskladkaCore

final class DetectorTests: XCTestCase {
    private let detector = Detector.bundled()

    func testRequiredExamples() {
        XCTAssertEqual(detector.correction(for: "ghbdtn"), "привет")
        XCTAssertEqual(detector.correction(for: "ntcn"), "тест")
        XCTAssertEqual(detector.correction(for: "руддщ"), "hello")
        XCTAssertNil(detector.correction(for: "hello"))
        XCTAssertNil(detector.correction(for: "привет"))
        XCTAssertNil(detector.correction(for: "ok"))
        XCTAssertNil(detector.correction(for: "и"))
        XCTAssertNil(detector.correction(for: "a"))
    }

    func testCaseIsPreserved() {
        XCTAssertEqual(detector.correction(for: "Ghbdtn"), "Привет")
        XCTAssertEqual(detector.correction(for: "GHBDTN"), "ПРИВЕТ")
        XCTAssertNil(detector.correction(for: "Hello"))
        XCTAssertNil(detector.correction(for: "Привет"))
        XCTAssertNil(detector.correction(for: "HELLO"))
    }

    func testPunctuationAndStandIns() {
        XCTAssertEqual(detector.correction(for: "ghbdtn."), "привет.")
        XCTAssertEqual(detector.correction(for: "ghbdtn!"), "привет!")
        XCTAssertEqual(detector.correction(for: "(ghbdtn)"), "(привет)")
        XCTAssertEqual(detector.correction(for: ",f,eirf"), "бабушка")
        XCTAssertEqual(detector.correction(for: "{jhjij"), "Хорошо")
        XCTAssertEqual(detector.correction(for: "cnj."), "стою")
        XCTAssertNil(detector.correction(for: "hello."))
        XCTAssertNil(detector.correction(for: "hello!"))
    }

    func testSkipsAmbiguousAndCode() {
        XCTAssertNil(detector.correction(for: "test1"))
        XCTAssertNil(detector.correction(for: "ghbdtn1"))
        XCTAssertNil(detector.correction(for: "helloWorld"))
        XCTAssertNil(detector.correction(for: "XMLHttp"))
        XCTAssertNil(detector.correction(for: "hello.com"))
        XCTAssertNil(detector.correction(for: "https://example.com"))
        XCTAssertNil(detector.correction(for: "user@mail.com"))
        XCTAssertNil(detector.correction(for: "snake_case"))
        XCTAssertNil(detector.correction(for: "asdfgh"))
        XCTAssertNil(detector.correction(for: "qwerty"))
        XCTAssertNil(detector.correction(for: "don't"))
        XCTAssertNil(detector.correction(for: "it's"))
    }

    func testDictionaryWordsStayUntouched() {
        for word in detector.english {
            XCTAssertNil(detector.correction(for: word), word)
        }
        for word in detector.russian {
            XCTAssertNil(detector.correction(for: word), word)
        }
    }

    func testRussianDictionaryRoundTrip() {
        for word in detector.russian where word.count >= 3 {
            let typed = LayoutMap.convert(word)
            if detector.english.contains(typed.folded) {
                XCTAssertNil(detector.correction(for: typed), "коллизия \(word) / \(typed)")
            } else {
                XCTAssertEqual(detector.correction(for: typed), word, typed)
            }
        }
    }

    func testEnglishDictionaryRoundTrip() {
        for word in detector.english where word.count >= 3 && word.allSatisfy({ $0.isLetter && $0.isASCII }) {
            let typed = LayoutMap.convert(word)
            if detector.russian.contains(typed.folded) {
                XCTAssertNil(detector.correction(for: typed), "коллизия \(word) / \(typed)")
            } else {
                XCTAssertEqual(detector.correction(for: typed), word, typed)
            }
        }
    }

    func testWordListsAreClean() {
        XCTAssertGreaterThan(detector.english.count, 400)
        XCTAssertGreaterThan(detector.russian.count, 400)
        for word in detector.english {
            XCTAssertEqual(word, word.folded, word)
            XCTAssertTrue(word.allSatisfy { $0.isASCII && ($0.isLetter || $0 == "'") }, word)
        }
        for word in detector.russian {
            XCTAssertEqual(word, word.folded, word)
            XCTAssertTrue(word.allSatisfy(LayoutMap.isCyrillicLetter), word)
        }
        XCTAssertTrue(detector.english.contains("hello"))
        XCTAssertTrue(detector.english.contains("ok"))
        XCTAssertTrue(detector.english.contains("a"))
        XCTAssertTrue(detector.russian.contains("привет"))
        XCTAssertTrue(detector.russian.contains("тест"))
        XCTAssertTrue(detector.russian.contains("и"))
    }

    func testHeuristicLeavesOrdinaryEnglishAlone() {
        let heldOut = [
            "wonderful", "keyboard", "morning", "friend", "because",
            "another", "something", "through", "picture", "problem",
        ]
        var english = detector.english
        for word in heldOut {
            XCTAssertTrue(english.contains(word), "слово \(word) должно быть в словаре, чтобы проверка имела смысл")
            english.remove(word)
        }
        let cautious = Detector(english: english, russian: detector.russian)
        for word in heldOut {
            XCTAssertNil(cautious.correction(for: word), word)
        }
    }

    func testHeuristicFixesLongRussianMissingFromDictionary() {
        // These are real words left out of the bundled list on purpose.
        // They use only letter keys, so the pattern check can see the whole word.
        let rare = ["достопримечательность", "последовательность"]
        for word in rare {
            XCTAssertFalse(detector.russian.contains(word))
            let typed = LayoutMap.convert(word)
            XCTAssertFalse(typed.contains { LayoutMap.isStandIn($0) }, typed)
            XCTAssertEqual(detector.correction(for: typed), word, typed)
        }
    }

    func testCustomDictionaryPrefersCurrentLayout() {
        let detector = Detector(
            english: ["pet", "hello", "ok", "a"],
            russian: ["привет", "зуе", "и"]
        )
        XCTAssertNil(detector.correction(for: "pet"))
        XCTAssertEqual(detector.correction(for: "ghbdtn"), "привет")
        XCTAssertNil(detector.correction(for: "ok"))
        XCTAssertNil(detector.correction(for: "a"))
        XCTAssertNil(detector.correction(for: "и"))
    }
}
