import Foundation
#if os(Linux)
import Glibc
#else
import Darwin
#endif

public enum Script: Sendable, Equatable {
    case english
    case russian

    var other: Script {
        switch self {
        case .english: return .russian
        case .russian: return .english
        }
    }
}

/// Decides whether a finished token was typed in the wrong layout.
///
/// A token is converted only when that is the conservative reading:
/// the text is not already a word of its current alphabet, and the same
/// keys are a dictionary word in the other alphabet. Unknown words are
/// converted only when character pairs strongly prefer the other language.
public final class Detector: Sendable {
    let english: Set<String>
    let russian: Set<String>
    private let englishModel: LanguageModel
    private let russianModel: LanguageModel
    private let isKnownEnglish: (@Sendable (String) -> Bool)?
    private let isKnownRussian: (@Sendable (String) -> Bool)?

    public init(
        english: Set<String>,
        russian: Set<String>,
        isKnownEnglish: (@Sendable (String) -> Bool)? = nil,
        isKnownRussian: (@Sendable (String) -> Bool)? = nil
    ) {
        self.english = english
        self.russian = russian
        self.englishModel = LanguageModel(words: english, vowels: Self.englishVowels)
        self.russianModel = LanguageModel(words: russian, vowels: Self.russianVowels)
        self.isKnownEnglish = isKnownEnglish
        self.isKnownRussian = isKnownRussian
    }

    public static func bundled(
        isKnownEnglish: (@Sendable (String) -> Bool)? = nil,
        isKnownRussian: (@Sendable (String) -> Bool)? = nil
    ) -> Detector {
        Detector(
            english: WordLists.load("en"),
            russian: WordLists.load("ru"),
            isKnownEnglish: isKnownEnglish,
            isKnownRussian: isKnownRussian
        )
    }

    /// The corrected token, or nil when the text should be left as typed.
    public func correction(for token: String) -> String? {
        let token = token.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !token.isEmpty, !shouldHardSkip(token) else { return nil }

        if let fixed = dictionaryConversion(of: token), fixed != token {
            return fixed
        }

        let (prefix, core, suffix) = splitEdges(token)
        let hasEdges = !prefix.isEmpty || !suffix.isEmpty

        if !hasEdges {
            guard !isNativeWord(token) else { return nil }
            if let fixed = heuristicConversion(of: token), fixed != token {
                return fixed
            }
            return nil
        }

        guard !core.isEmpty else { return nil }
        // "hello." is an English word plus punctuation, not a Russian word
        // that happens to end in "ю".
        if isNativeWord(core) { return nil }
        if let fixed = dictionaryConversion(of: core) {
            let result = prefix + fixed + suffix
            return result == token ? nil : result
        }
        if let fixed = heuristicConversion(of: core) {
            let result = prefix + fixed + suffix
            return result == token ? nil : result
        }
        return nil
    }

    // MARK: - Dictionary

    private func dictionaryConversion(of token: String) -> String? {
        guard let script = script(of: token) else { return nil }
        guard token.count >= 3 else { return nil }
        guard !isCodeLike(token) else { return nil }
        guard !isNativeWord(token) else { return nil }
        guard token.allSatisfy(LayoutMap.isMapped) else { return nil }

        let converted = LayoutMap.convert(token)
        let folded = converted.folded
        switch script {
        case .english:
            if russian.contains(folded) { return converted }
        case .russian:
            if english.contains(folded) { return converted }
        }
        return nil
    }

    private func isNativeWord(_ token: String) -> Bool {
        guard let script = script(of: token) else { return false }
        let folded = token.folded
        switch script {
        case .english:
            if english.contains(folded) { return true }
            let stripped = String(folded.filter { $0 != "'" && $0 != "’" })
            if stripped != folded, english.contains(stripped) { return true }
            if token.allSatisfy({ LayoutMap.isLatinLetter($0) || $0 == "'" || $0 == "’" }),
               isKnownEnglish?(folded) == true {
                return true
            }
            return false
        case .russian:
            if russian.contains(folded) { return true }
            if token.allSatisfy(LayoutMap.isCyrillicLetter), isKnownRussian?(folded) == true {
                return true
            }
            return false
        }
    }

    // MARK: - Heuristic

    private func heuristicConversion(of token: String) -> String? {
        guard token.count >= Heuristic.minimumLength else { return nil }
        guard let script = script(of: token) else { return nil }
        guard !isCodeLike(token), !isKeyboardWalk(token), !isRepetitive(token) else { return nil }
        guard token.allSatisfy(LayoutMap.isMapped) else { return nil }

        let converted = LayoutMap.convert(token)
        let source = token.folded
        let target = converted.folded
        guard !isRepetitive(target) else { return nil }

        let sourceModel = script == .english ? englishModel : russianModel
        let targetModel = script == .english ? russianModel : englishModel
        guard targetModel.hasEnoughData, sourceModel.hasEnoughData else { return nil }
        guard targetModel.acceptsVowels(target) else { return nil }

        let targetScore = targetModel.score(target)
        let sourceScore = sourceModel.score(source)
        guard targetScore >= targetModel.floor else { return nil }
        guard targetScore > sourceScore + Heuristic.margin else { return nil }
        return converted
    }

    // MARK: - Skipping

    private func shouldHardSkip(_ token: String) -> Bool {
        if token.count > 48 { return true }
        if token.contains(where: \.isNumber) { return true }
        if token.contains("_") || token.contains("/") || token.contains("\\") || token.contains("@") {
            return true
        }
        let folded = token.folded
        if folded.contains("://") || folded.contains("www.") { return true }
        if looksLikeDomain(folded) { return true }
        return false
    }

    private func looksLikeDomain(_ folded: String) -> Bool {
        guard folded.contains("."), !folded.hasSuffix(".") else { return false }
        let parts = folded.split(separator: ".")
        guard parts.count >= 2, let tld = parts.last, (2...4).contains(tld.count) else { return false }
        let known: Set<Substring> = ["com", "org", "net", "ru", "io", "dev", "app", "me", "su", "biz"]
        guard known.contains(tld) else { return false }
        return parts.allSatisfy { part in
            !part.isEmpty && part.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "-") }
        }
    }

    /// Internal capitals (`helloWorld`, `XMLHttp`). A single leading capital
    /// and ALL CAPS are ordinary words.
    private func isCodeLike(_ token: String) -> Bool {
        let letters = token.filter(\.isLetter)
        guard letters.count >= 2 else { return false }
        let uppers = letters.filter(\.isUppercase)
        if uppers.isEmpty || uppers.count == letters.count { return false }
        if uppers.count == 1, letters.first?.isUppercase == true { return false }
        return true
    }

    private func isKeyboardWalk(_ token: String) -> Bool {
        let folded = token.folded
        guard folded.count >= 4 else { return false }
        for row in Self.keyboardRows {
            if row.contains(folded) || String(row.reversed()).contains(folded) {
                return true
            }
        }
        return false
    }

    private func isRepetitive(_ token: String) -> Bool {
        let chars = Array(token.folded)
        guard chars.count >= 3 else { return false }
        if Set(chars).count <= 2 { return true }
        for index in 0..<(chars.count - 2) where chars[index] == chars[index + 1] && chars[index] == chars[index + 2] {
            return true
        }
        return false
    }

    /// English-layout text (letters and letter stand-ins) or a pure Cyrillic word.
    private func script(of token: String) -> Script? {
        var latin = false
        var cyrillic = false
        var standIn = false
        for character in token {
            if LayoutMap.isCyrillicLetter(character) {
                cyrillic = true
            } else if LayoutMap.isLatinLetter(character) {
                latin = true
            } else if LayoutMap.isStandIn(character) {
                standIn = true
            } else if character == "'" || character == "’" {
                latin = true
            } else {
                return nil
            }
        }
        if cyrillic && (latin || standIn) { return nil }
        if cyrillic { return .russian }
        if latin || standIn { return .english }
        return nil
    }

    private func splitEdges(_ token: String) -> (prefix: String, core: String, suffix: String) {
        let chars = Array(token)
        var start = 0
        var end = chars.count
        while start < end, Self.edges.contains(chars[start]) { start += 1 }
        while end > start, Self.edges.contains(chars[end - 1]) { end -= 1 }
        return (
            String(chars[..<start]),
            String(chars[start..<end]),
            String(chars[end...])
        )
    }

    private static let englishVowels: Set<Character> = ["a", "e", "i", "o", "u", "y"]
    private static let russianVowels: Set<Character> = ["а", "е", "ё", "и", "о", "у", "ы", "э", "ю", "я"]

    private static let edges: Set<Character> = [
        ".", ",", "!", "?", ";", ":", "(", ")", "[", "]", "{", "}",
        "\"", "'", "`", "<", ">", "~", "«", "»", "…", "“", "”", "‘", "’",
    ]

    private static let keyboardRows = [
        "qwertyuiop[]",
        "asdfghjkl;'",
        "zxcvbnm,./",
        "йцукенгшщзхъ",
        "фывапролджэ",
        "ячсмитьбю.",
    ]
}

private enum Heuristic {
    static let minimumLength = 5
    /// How much more "word-like" the other layout must look, in average log-probability.
    static let margin = 1.05
}

private struct LanguageModel: Sendable {
    let logProbability: [String: Double]
    let unknownLog: Double
    let floor: Double
    let vowels: Set<Character>
    let hasEnoughData: Bool

    init(words: Set<String>, vowels: Set<Character>) {
        self.vowels = vowels
        var counts: [String: Int] = [:]
        var total = 0
        for word in words where word.count >= 2 {
            let chars = Array(word)
            for index in 0..<(chars.count - 1) {
                let pair = String(chars[index]) + String(chars[index + 1])
                counts[pair, default: 0] += 1
                total += 1
            }
        }
        let vocabulary = Double(counts.count + 1)
        let denominator = Double(total) + 0.5 * vocabulary
        let unknown = log(0.5 / denominator)
        unknownLog = unknown
        var logs: [String: Double] = [:]
        logs.reserveCapacity(counts.count)
        for (pair, count) in counts {
            logs[pair] = log((Double(count) + 0.5) / denominator)
        }
        logProbability = logs

        var samples: [Double] = []
        for word in words where word.count >= 5 {
            samples.append(Self.score(word, logs: logs, unknown: unknown))
        }
        samples.sort()
        hasEnoughData = samples.count >= 80
        if samples.isEmpty {
            floor = .infinity
        } else {
            let index = min(samples.count - 1, Int(Double(samples.count) * 0.12))
            floor = samples[index]
        }
    }

    func score(_ word: String) -> Double {
        Self.score(word, logs: logProbability, unknown: unknownLog)
    }

    func acceptsVowels(_ word: String) -> Bool {
        let letters = word.filter(\.isLetter)
        guard !letters.isEmpty else { return false }
        let vowelCount = letters.filter { vowels.contains($0) }.count
        if vowelCount == 0 { return false }
        let ratio = Double(vowelCount) / Double(letters.count)
        return (0.18...0.72).contains(ratio)
    }

    private static func score(_ word: String, logs: [String: Double], unknown: Double) -> Double {
        let chars = Array(word)
        guard chars.count >= 2 else { return -20 }
        var sum = 0.0
        for index in 0..<(chars.count - 1) {
            let pair = String(chars[index]) + String(chars[index + 1])
            sum += logs[pair] ?? unknown
        }
        return sum / Double(chars.count - 1)
    }
}

enum WordLists {
    static func load(_ name: String) -> Set<String> {
        guard let url = locate("\(name).txt") else {
            fatalError("В комплекте программы нет словаря \(name).txt")
        }
        guard let text = try? String(contentsOf: url, encoding: .utf8) else {
            fatalError("Не удалось прочитать словарь \(name).txt")
        }
        var words: Set<String> = []
        for line in text.split(whereSeparator: \.isNewline) {
            var word = line.trimmingCharacters(in: .whitespaces)
            if word.hasPrefix("\u{feff}") { word.removeFirst() }
            if word.isEmpty || word.hasPrefix("#") { continue }
            words.insert(word.folded)
        }
        return words
    }

    /// SwiftPM's generated `Bundle.module` looks beside the executable and at
    /// `Bundle.main.bundleURL`. Inside a signed `.app` the dictionaries live in
    /// `Contents/Resources`, which is the location codesign accepts. Find that
    /// copy first so the accessor's `fatalError` never runs.
    private static func locate(_ file: String) -> URL? {
        let bundleNames = [
            "Raskladka_RaskladkaCore.bundle",
            "Raskladka_RaskladkaCore.resources",
        ]
        var directories: [URL] = []
        if let resources = Bundle.main.resourceURL {
            directories.append(resources)
        }
        if let executableDirectory = Bundle.main.executableURL?.deletingLastPathComponent() {
            let contents = executableDirectory.deletingLastPathComponent()
            directories.append(contents.appendingPathComponent("Resources", isDirectory: true))
            directories.append(executableDirectory)
        }
        directories.append(Bundle.main.bundleURL)

        let stem = (file as NSString).deletingPathExtension
        let ext = (file as NSString).pathExtension
        for directory in directories {
            for bundleName in bundleNames {
                let bundleURL = directory.appendingPathComponent(bundleName, isDirectory: true)
                if let bundle = Bundle(url: bundleURL),
                   let url = bundle.url(forResource: stem, withExtension: ext) {
                    return url
                }
                let direct = bundleURL.appendingPathComponent(file)
                if FileManager.default.fileExists(atPath: direct.path) {
                    return direct
                }
            }
        }
        if Bundle.main.bundleURL.pathExtension == "app" {
            return nil
        }
        return Bundle.module.url(forResource: stem, withExtension: ext)
    }
}
