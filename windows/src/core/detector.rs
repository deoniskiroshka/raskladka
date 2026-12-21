use super::layout_map::{char_count, folded, LayoutMap};
use super::wordlists::WordLists;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Script {
    English,
    Russian,
}

impl Script {
    pub fn other(self) -> Self {
        match self {
            Self::English => Self::Russian,
            Self::Russian => Self::English,
        }
    }
}

type KnownWord = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// Decides whether a finished token was typed in the wrong layout.
///
/// A token is converted only when that is the conservative reading:
/// the text is not already a word of its current alphabet, and the same
/// keys are a dictionary word in the other alphabet. Unknown words are
/// converted only when character pairs strongly prefer the other language.
#[derive(Clone)]
pub struct Detector {
    pub english: HashSet<String>,
    pub russian: HashSet<String>,
    english_model: LanguageModel,
    russian_model: LanguageModel,
    is_known_english: Option<KnownWord>,
    is_known_russian: Option<KnownWord>,
}

impl Detector {
    pub fn new(english: HashSet<String>, russian: HashSet<String>) -> Self {
        Self::with_spellcheck(english, russian, None, None)
    }

    pub fn with_spellcheck(
        english: HashSet<String>,
        russian: HashSet<String>,
        is_known_english: Option<KnownWord>,
        is_known_russian: Option<KnownWord>,
    ) -> Self {
        let english_model = LanguageModel::new(&english, &ENGLISH_VOWELS);
        let russian_model = LanguageModel::new(&russian, &RUSSIAN_VOWELS);
        Self {
            english,
            russian,
            english_model,
            russian_model,
            is_known_english,
            is_known_russian,
        }
    }

    pub fn bundled() -> Self {
        Self::new(WordLists::english(), WordLists::russian())
    }

    pub fn bundled_with_spellcheck(
        is_known_english: Option<KnownWord>,
        is_known_russian: Option<KnownWord>,
    ) -> Self {
        Self::with_spellcheck(
            WordLists::english(),
            WordLists::russian(),
            is_known_english,
            is_known_russian,
        )
    }

    /// The corrected token, or nil when the text should be left as typed.
    pub fn correction(&self, token: &str) -> Option<String> {
        let token = token.trim();
        if token.is_empty() || self.should_hard_skip(token) {
            return None;
        }

        if let Some(fixed) = self.dictionary_conversion(token)
            && fixed != token
        {
            return Some(fixed);
        }

        let (prefix, core, suffix) = split_edges(token);
        let has_edges = !prefix.is_empty() || !suffix.is_empty();

        if !has_edges {
            if self.is_native_word(token) {
                return None;
            }
            if let Some(fixed) = self.heuristic_conversion(token)
                && fixed != token
            {
                return Some(fixed);
            }
            return None;
        }

        if core.is_empty() {
            return None;
        }
        // "hello." is an English word plus punctuation, not a Russian word
        // that happens to end in "ю".
        if self.is_native_word(&core) {
            return None;
        }
        if let Some(fixed) = self.dictionary_conversion(&core) {
            let result = format!("{prefix}{fixed}{suffix}");
            return (result != token).then_some(result);
        }
        if let Some(fixed) = self.heuristic_conversion(&core) {
            let result = format!("{prefix}{fixed}{suffix}");
            return (result != token).then_some(result);
        }
        None
    }

    fn dictionary_conversion(&self, token: &str) -> Option<String> {
        let script = script_of(token)?;
        if char_count(token) < 3 {
            return None;
        }
        if is_code_like(token) {
            return None;
        }
        if self.is_native_word(token) {
            return None;
        }
        if !token.chars().all(LayoutMap::is_mapped) {
            return None;
        }

        let converted = LayoutMap::convert(token);
        let folded_converted = folded(&converted);
        match script {
            Script::English if self.russian.contains(&folded_converted) => Some(converted),
            Script::Russian if self.english.contains(&folded_converted) => Some(converted),
            _ => None,
        }
    }

    fn is_native_word(&self, token: &str) -> bool {
        let Some(script) = script_of(token) else {
            return false;
        };
        let folded_token = folded(token);
        match script {
            Script::English => {
                if self.english.contains(&folded_token) {
                    return true;
                }
                let stripped: String = folded_token
                    .chars()
                    .filter(|ch| *ch != '\'' && *ch != '’')
                    .collect();
                if stripped != folded_token && self.english.contains(&stripped) {
                    return true;
                }
                if token
                    .chars()
                    .all(|ch| LayoutMap::is_latin_letter(ch) || ch == '\'' || ch == '’')
                    && self
                        .is_known_english
                        .as_ref()
                        .is_some_and(|check| check(&folded_token))
                {
                    return true;
                }
                false
            }
            Script::Russian => {
                if self.russian.contains(&folded_token) {
                    return true;
                }
                token.chars().all(LayoutMap::is_cyrillic_letter)
                    && self
                        .is_known_russian
                        .as_ref()
                        .is_some_and(|check| check(&folded_token))
            }
        }
    }

    fn heuristic_conversion(&self, token: &str) -> Option<String> {
        if char_count(token) < HEURISTIC_MINIMUM_LENGTH {
            return None;
        }
        let script = script_of(token)?;
        if is_code_like(token) || is_keyboard_walk(token) || is_repetitive(token) {
            return None;
        }
        if !token.chars().all(LayoutMap::is_mapped) {
            return None;
        }

        let converted = LayoutMap::convert(token);
        let source = folded(token);
        let target = folded(&converted);
        if is_repetitive(&target) {
            return None;
        }

        let (source_model, target_model) = match script {
            Script::English => (&self.english_model, &self.russian_model),
            Script::Russian => (&self.russian_model, &self.english_model),
        };
        if !target_model.has_enough_data || !source_model.has_enough_data {
            return None;
        }
        if !target_model.accepts_vowels(&target) {
            return None;
        }

        let target_score = target_model.score(&target);
        let source_score = source_model.score(&source);
        if target_score < target_model.floor {
            return None;
        }
        if target_score <= source_score + HEURISTIC_MARGIN {
            return None;
        }
        Some(converted)
    }

    fn should_hard_skip(&self, token: &str) -> bool {
        if char_count(token) > 48 {
            return true;
        }
        if token.chars().any(char::is_numeric) {
            return true;
        }
        if token.contains('_') || token.contains('/') || token.contains('\\') || token.contains('@')
        {
            return true;
        }
        let folded_token = folded(token);
        if folded_token.contains("://") || folded_token.contains("www.") {
            return true;
        }
        looks_like_domain(&folded_token)
    }
}

const HEURISTIC_MINIMUM_LENGTH: usize = 5;
/// How much more "word-like" the other layout must look, in average log-probability.
const HEURISTIC_MARGIN: f64 = 1.05;

const ENGLISH_VOWELS: [char; 6] = ['a', 'e', 'i', 'o', 'u', 'y'];
const RUSSIAN_VOWELS: [char; 10] = ['а', 'е', 'ё', 'и', 'о', 'у', 'ы', 'э', 'ю', 'я'];

const EDGES: &[char] = &[
    '.', ',', '!', '?', ';', ':', '(', ')', '[', ']', '{', '}', '"', '\'', '`', '<', '>', '~',
    '«', '»', '…', '“', '”', '‘', '’',
];

const KEYBOARD_ROWS: &[&str] = &[
    "qwertyuiop[]",
    "asdfghjkl;'",
    "zxcvbnm,./",
    "йцукенгшщзхъ",
    "фывапролджэ",
    "ячсмитьбю.",
];

fn looks_like_domain(folded_token: &str) -> bool {
    if !folded_token.contains('.') || folded_token.ends_with('.') {
        return false;
    }
    let parts: Vec<&str> = folded_token.split('.').collect();
    if parts.len() < 2 {
        return false;
    }
    let Some(tld) = parts.last() else {
        return false;
    };
    if !(2..=4).contains(&tld.chars().count()) {
        return false;
    }
    const KNOWN: &[&str] = &[
        "com", "org", "net", "ru", "io", "dev", "app", "me", "su", "biz",
    ];
    if !KNOWN.contains(tld) {
        return false;
    }
    parts.iter().all(|part| {
        !part.is_empty()
            && part
                .chars()
                .all(|ch| ch.is_ascii() && (ch.is_alphanumeric() || ch == '-'))
    })
}

/// Internal capitals (`helloWorld`, `XMLHttp`). A single leading capital
/// and ALL CAPS are ordinary words.
fn is_code_like(token: &str) -> bool {
    let letters: Vec<char> = token.chars().filter(|ch| ch.is_alphabetic()).collect();
    if letters.len() < 2 {
        return false;
    }
    let uppers = letters.iter().filter(|ch| ch.is_uppercase()).count();
    if uppers == 0 || uppers == letters.len() {
        return false;
    }
    if uppers == 1 && letters.first().is_some_and(|ch| ch.is_uppercase()) {
        return false;
    }
    true
}

fn is_keyboard_walk(token: &str) -> bool {
    let folded_token = folded(token);
    if char_count(&folded_token) < 4 {
        return false;
    }
    for row in KEYBOARD_ROWS {
        let reversed: String = row.chars().rev().collect();
        if row.contains(&folded_token) || reversed.contains(&folded_token) {
            return true;
        }
    }
    false
}

fn is_repetitive(token: &str) -> bool {
    let chars: Vec<char> = folded(token).chars().collect();
    if chars.len() < 3 {
        return false;
    }
    let unique: HashSet<char> = chars.iter().copied().collect();
    if unique.len() <= 2 {
        return true;
    }
    chars
        .windows(3)
        .any(|window| window[0] == window[1] && window[0] == window[2])
}

/// English-layout text (letters and letter stand-ins) or a pure Cyrillic word.
fn script_of(token: &str) -> Option<Script> {
    let mut latin = false;
    let mut cyrillic = false;
    let mut stand_in = false;
    for character in token.chars() {
        if LayoutMap::is_cyrillic_letter(character) {
            cyrillic = true;
        } else if LayoutMap::is_latin_letter(character) {
            latin = true;
        } else if LayoutMap::is_stand_in(character) {
            stand_in = true;
        } else if character == '\'' || character == '’' {
            latin = true;
        } else {
            return None;
        }
    }
    if cyrillic && (latin || stand_in) {
        return None;
    }
    if cyrillic {
        return Some(Script::Russian);
    }
    if latin || stand_in {
        return Some(Script::English);
    }
    None
}

fn split_edges(token: &str) -> (String, String, String) {
    let chars: Vec<char> = token.chars().collect();
    let mut start = 0;
    let mut end = chars.len();
    while start < end && EDGES.contains(&chars[start]) {
        start += 1;
    }
    while end > start && EDGES.contains(&chars[end - 1]) {
        end -= 1;
    }
    (
        chars[..start].iter().collect(),
        chars[start..end].iter().collect(),
        chars[end..].iter().collect(),
    )
}

#[derive(Clone)]
struct LanguageModel {
    log_probability: HashMap<String, f64>,
    unknown_log: f64,
    floor: f64,
    vowels: HashSet<char>,
    has_enough_data: bool,
}

impl LanguageModel {
    fn new(words: &HashSet<String>, vowels: &[char]) -> Self {
        let vowels: HashSet<char> = vowels.iter().copied().collect();
        let mut counts: HashMap<String, i32> = HashMap::new();
        let mut total = 0;
        for word in words.iter().filter(|word| char_count(word) >= 2) {
            let chars: Vec<char> = word.chars().collect();
            for index in 0..chars.len() - 1 {
                let pair = format!("{}{}", chars[index], chars[index + 1]);
                *counts.entry(pair).or_insert(0) += 1;
                total += 1;
            }
        }
        let vocabulary = (counts.len() + 1) as f64;
        let denominator = total as f64 + 0.5 * vocabulary;
        let unknown_log = (0.5 / denominator).ln();
        let mut log_probability = HashMap::with_capacity(counts.len());
        for (pair, count) in counts {
            log_probability.insert(pair, (((count as f64) + 0.5) / denominator).ln());
        }

        let mut samples: Vec<f64> = words
            .iter()
            .filter(|word| char_count(word) >= 5)
            .map(|word| score_word(word, &log_probability, unknown_log))
            .collect();
        samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let has_enough_data = samples.len() >= 80;
        let floor = if samples.is_empty() {
            f64::INFINITY
        } else {
            let index = (samples.len() - 1).min((samples.len() as f64 * 0.12) as usize);
            samples[index]
        };

        Self {
            log_probability,
            unknown_log,
            floor,
            vowels,
            has_enough_data,
        }
    }

    fn score(&self, word: &str) -> f64 {
        score_word(word, &self.log_probability, self.unknown_log)
    }

    fn accepts_vowels(&self, word: &str) -> bool {
        let letters: Vec<char> = word.chars().filter(|ch| ch.is_alphabetic()).collect();
        if letters.is_empty() {
            return false;
        }
        let vowel_count = letters.iter().filter(|ch| self.vowels.contains(ch)).count();
        if vowel_count == 0 {
            return false;
        }
        let ratio = vowel_count as f64 / letters.len() as f64;
        (0.18..=0.72).contains(&ratio)
    }
}

fn score_word(word: &str, logs: &HashMap<String, f64>, unknown: f64) -> f64 {
    let chars: Vec<char> = word.chars().collect();
    if chars.len() < 2 {
        return -20.0;
    }
    let mut sum = 0.0;
    for index in 0..chars.len() - 1 {
        let pair = format!("{}{}", chars[index], chars[index + 1]);
        sum += logs.get(&pair).copied().unwrap_or(unknown);
    }
    sum / (chars.len() - 1) as f64
}
