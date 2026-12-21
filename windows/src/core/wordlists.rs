use super::layout_map::folded;
use std::collections::HashSet;

pub struct WordLists;

impl WordLists {
    pub fn english() -> HashSet<String> {
        Self::parse(include_str!("../../resources/en.txt"))
    }

    pub fn russian() -> HashSet<String> {
        Self::parse(include_str!("../../resources/ru.txt"))
    }

    pub fn parse(text: &str) -> HashSet<String> {
        let mut words = HashSet::new();
        for line in text.lines() {
            let mut word = line.trim();
            if let Some(stripped) = word.strip_prefix('\u{feff}') {
                word = stripped;
            }
            if word.is_empty() || word.starts_with('#') {
                continue;
            }
            words.insert(folded(word));
        }
        words
    }
}
