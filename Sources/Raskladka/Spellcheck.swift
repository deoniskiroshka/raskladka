import AppKit

/// Extra veto: if macOS already believes the typed word is spelled correctly, leave it alone.
/// A missing dictionary means "not sure", which never forces a conversion.
final class SystemSpellcheck: @unchecked Sendable {
    private let english: String?
    private let russian: String?

    init() {
        let languages = MainActor.assumeIsolated { NSSpellChecker.shared.availableLanguages }
        english = languages.first { Self.matches($0, language: "en") }
        russian = languages.first { Self.matches($0, language: "ru") }
    }

    func isEnglish(_ word: String) -> Bool {
        spellcheck(word, language: english)
    }

    func isRussian(_ word: String) -> Bool {
        spellcheck(word, language: russian)
    }

    private func spellcheck(_ word: String, language: String?) -> Bool {
        guard Thread.isMainThread, let language, word.count >= 3, word.count <= 40 else { return false }
        return MainActor.assumeIsolated {
            let range = NSSpellChecker.shared.checkSpelling(
                of: word,
                startingAt: 0,
                language: language,
                wrap: false,
                inSpellDocumentWithTag: 0,
                wordCount: nil
            )
            return range.location == NSNotFound
        }
    }

    private static func matches(_ code: String, language: String) -> Bool {
        let folded = code.lowercased()
        return folded == language || folded.hasPrefix(language + "_") || folded.hasPrefix(language + "-")
    }
}
