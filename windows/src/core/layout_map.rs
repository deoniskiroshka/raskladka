use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// ЙЦУКЕН ↔ QWERTY.
///
/// Letter keys match on the usual Russian layouts. Punctuation that produces a
/// Russian letter (`х ъ ж э б ю ё` and their capitals) is included. Digit-row
/// symbols differ between layouts and are left alone.
pub struct LayoutMap;

impl LayoutMap {
    /// Latin-side character, Cyrillic-side character. Both cases are listed
    /// explicitly so conversion does not depend on the user's locale.
    const PAIRS: &'static [(char, char)] = &[
        ('q', 'й'),
        ('w', 'ц'),
        ('e', 'у'),
        ('r', 'к'),
        ('t', 'е'),
        ('y', 'н'),
        ('u', 'г'),
        ('i', 'ш'),
        ('o', 'щ'),
        ('p', 'з'),
        ('a', 'ф'),
        ('s', 'ы'),
        ('d', 'в'),
        ('f', 'а'),
        ('g', 'п'),
        ('h', 'р'),
        ('j', 'о'),
        ('k', 'л'),
        ('l', 'д'),
        ('z', 'я'),
        ('x', 'ч'),
        ('c', 'с'),
        ('v', 'м'),
        ('b', 'и'),
        ('n', 'т'),
        ('m', 'ь'),
        ('Q', 'Й'),
        ('W', 'Ц'),
        ('E', 'У'),
        ('R', 'К'),
        ('T', 'Е'),
        ('Y', 'Н'),
        ('U', 'Г'),
        ('I', 'Ш'),
        ('O', 'Щ'),
        ('P', 'З'),
        ('A', 'Ф'),
        ('S', 'Ы'),
        ('D', 'В'),
        ('F', 'А'),
        ('G', 'П'),
        ('H', 'Р'),
        ('J', 'О'),
        ('K', 'Л'),
        ('L', 'Д'),
        ('Z', 'Я'),
        ('X', 'Ч'),
        ('C', 'С'),
        ('V', 'М'),
        ('B', 'И'),
        ('N', 'Т'),
        ('M', 'Ь'),
        ('[', 'х'),
        ('{', 'Х'),
        (']', 'ъ'),
        ('}', 'Ъ'),
        (';', 'ж'),
        (':', 'Ж'),
        ('\'', 'э'),
        ('"', 'Э'),
        (',', 'б'),
        ('<', 'Б'),
        ('.', 'ю'),
        ('>', 'Ю'),
        ('`', 'ё'),
        ('~', 'Ё'),
    ];

    pub fn map() -> &'static HashMap<char, char> {
        static MAP: OnceLock<HashMap<char, char>> = OnceLock::new();
        MAP.get_or_init(|| {
            let mut result = HashMap::with_capacity(Self::PAIRS.len() * 2);
            for &(latin, cyrillic) in Self::PAIRS {
                result.insert(latin, cyrillic);
                result.insert(cyrillic, latin);
            }
            result
        })
    }

    /// Non-letter keys that stand in for a Russian letter when the English layout is active.
    pub fn stand_ins() -> &'static HashSet<char> {
        static STAND_INS: OnceLock<HashSet<char>> = OnceLock::new();
        STAND_INS.get_or_init(|| {
            Self::PAIRS
                .iter()
                .filter(|(latin, _)| !latin.is_alphabetic())
                .map(|(latin, _)| *latin)
                .collect()
        })
    }

    pub fn convert(text: &str) -> String {
        text.chars()
            .map(|ch| Self::map().get(&ch).copied().unwrap_or(ch))
            .collect()
    }

    pub fn is_latin_letter(character: char) -> bool {
        character.is_ascii() && character.is_alphabetic()
    }

    pub fn is_cyrillic_letter(character: char) -> bool {
        (0x0400..=0x04FF).contains(&(character as u32))
    }

    pub fn is_stand_in(character: char) -> bool {
        Self::stand_ins().contains(&character)
    }

    pub fn is_mapped(character: char) -> bool {
        Self::map().contains_key(&character)
    }
}

/// Which typed characters belong to the current word.
pub struct KeyRole;

impl KeyRole {
    pub fn is_word_character(character: char) -> bool {
        LayoutMap::is_latin_letter(character)
            || LayoutMap::is_cyrillic_letter(character)
            || LayoutMap::is_stand_in(character)
            || character == '’'
    }

    /// Digits and code symbols. The word that contains them is left untouched.
    pub fn is_poison(character: char) -> bool {
        if character.is_numeric() {
            return true;
        }
        "/\\@_=+#$%^*|&".contains(character)
    }
}

/// Case folding that does not depend on the user's locale (Turkish `I` and similar).
pub fn folded(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

pub fn char_count(text: &str) -> usize {
    text.chars().count()
}
