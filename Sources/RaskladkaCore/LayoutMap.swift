import Foundation

/// ЙЦУКЕН ↔ QWERTY.
///
/// Letter keys match on Apple «Русская» and «Русская — ПК». Punctuation that
/// produces a Russian letter on those layouts is included (`х ъ ж э б ю ё`
/// and their capitals). Digit-row symbols differ between the two Russian
/// layouts and are left alone.
enum LayoutMap {
    /// Latin-side character, Cyrillic-side character. Both cases are listed
    /// explicitly so conversion does not depend on the user's locale.
    private static let pairs: [(Character, Character)] = [
        ("q", "й"), ("w", "ц"), ("e", "у"), ("r", "к"), ("t", "е"),
        ("y", "н"), ("u", "г"), ("i", "ш"), ("o", "щ"), ("p", "з"),
        ("a", "ф"), ("s", "ы"), ("d", "в"), ("f", "а"), ("g", "п"),
        ("h", "р"), ("j", "о"), ("k", "л"), ("l", "д"),
        ("z", "я"), ("x", "ч"), ("c", "с"), ("v", "м"), ("b", "и"),
        ("n", "т"), ("m", "ь"),
        ("Q", "Й"), ("W", "Ц"), ("E", "У"), ("R", "К"), ("T", "Е"),
        ("Y", "Н"), ("U", "Г"), ("I", "Ш"), ("O", "Щ"), ("P", "З"),
        ("A", "Ф"), ("S", "Ы"), ("D", "В"), ("F", "А"), ("G", "П"),
        ("H", "Р"), ("J", "О"), ("K", "Л"), ("L", "Д"),
        ("Z", "Я"), ("X", "Ч"), ("C", "С"), ("V", "М"), ("B", "И"),
        ("N", "Т"), ("M", "Ь"),
        ("[", "х"), ("{", "Х"),
        ("]", "ъ"), ("}", "Ъ"),
        (";", "ж"), (":", "Ж"),
        ("'", "э"), ("\"", "Э"),
        (",", "б"), ("<", "Б"),
        (".", "ю"), (">", "Ю"),
        ("`", "ё"), ("~", "Ё"),
    ]

    static let map: [Character: Character] = {
        var result: [Character: Character] = [:]
        result.reserveCapacity(pairs.count * 2)
        for (latin, cyrillic) in pairs {
            result[latin] = cyrillic
            result[cyrillic] = latin
        }
        return result
    }()

    /// Non-letter keys that stand in for a Russian letter when the English layout is active.
    static let standIns: Set<Character> = {
        var result: Set<Character> = []
        for (latin, _) in pairs where !latin.isLetter {
            result.insert(latin)
        }
        return result
    }()

    static func convert(_ text: String) -> String {
        String(text.map { map[$0] ?? $0 })
    }

    static func isLatinLetter(_ character: Character) -> Bool {
        character.isASCII && character.isLetter
    }

    static func isCyrillicLetter(_ character: Character) -> Bool {
        guard let scalar = character.unicodeScalars.first, character.unicodeScalars.count == 1 else {
            return false
        }
        let value = scalar.value
        return (0x0400...0x04FF).contains(value)
    }

    static func isStandIn(_ character: Character) -> Bool {
        standIns.contains(character)
    }

    static func isMapped(_ character: Character) -> Bool {
        map[character] != nil
    }
}

/// Which typed characters belong to the current word.
public enum KeyRole {
    public static func isWordCharacter(_ character: Character) -> Bool {
        LayoutMap.isLatinLetter(character)
            || LayoutMap.isCyrillicLetter(character)
            || LayoutMap.isStandIn(character)
            || character == "’"
    }

    /// Digits and code symbols. The word that contains them is left untouched.
    public static func isPoison(_ character: Character) -> Bool {
        if character.isNumber { return true }
        return "/\\@_=+#$%^*|&".contains(character)
    }
}

extension String {
    /// Case folding that does not depend on the user's locale (Turkish `I` and similar).
    var folded: String {
        lowercased(with: Locale(identifier: "en_US_POSIX"))
    }
}
