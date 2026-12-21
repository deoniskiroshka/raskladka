use super::detector::{Detector, Script};
use super::layout_map::{char_count, KeyRole, LayoutMap};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionInput {
    /// A letter, or a symbol that can stand for a letter in the other layout.
    Character(char),
    Backspace,
    /// Space, Enter, or punctuation that ends a word. The character stays in the text.
    Separator(char),
    /// Caret moved, or a shortcut modifier was held. Tracking is no longer trustworthy.
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionEffect {
    None,
    /// Delete `delete_count` characters before the caret and insert `insert`, then switch layout.
    Replace {
        delete_count: usize,
        insert: String,
        switch_to: Script,
    },
    /// The same shape as `Replace`, used for undoing a fix.
    Undo {
        delete_count: usize,
        insert: String,
        switch_to: Script,
    },
}

/// In-memory tracker for the word currently being typed.
///
/// The monitor feeds it keys; it never stores them on disk. After a fix,
/// the very next Backspace reverts that fix, and the menu can revert it
/// until the caret moves away.
#[derive(Clone)]
pub struct TypingSession {
    detector: Detector,
    buffer: String,
    skipping: bool,
    suppressed: Option<String>,
    pending: Option<PendingFix>,
}

impl TypingSession {
    pub fn new(detector: Detector) -> Self {
        Self {
            detector,
            buffer: String::new(),
            skipping: false,
            suppressed: None,
            pending: None,
        }
    }

    pub fn can_undo(&self) -> bool {
        self.pending.is_some()
    }

    pub fn reset(&mut self) {
        self.buffer.clear();
        self.skipping = false;
        self.suppressed = None;
        self.pending = None;
    }

    pub fn handle(&mut self, input: SessionInput) -> SessionEffect {
        match input {
            SessionInput::Cancel => {
                self.reset();
                SessionEffect::None
            }
            SessionInput::Backspace => self.handle_backspace(),
            SessionInput::Separator(separator) => self.handle_separator(separator),
            SessionInput::Character(character) => {
                self.handle_character(character);
                SessionEffect::None
            }
        }
    }

    pub fn menu_undo(&mut self) -> Option<SessionEffect> {
        let pending = self.pending.as_ref()?;
        let effect = SessionEffect::Undo {
            delete_count: char_count(&pending.corrected) + 1 + char_count(&pending.trailing),
            insert: format!(
                "{}{}{}",
                pending.original, pending.separator, pending.trailing
            ),
            switch_to: pending.restore,
        };
        self.pending = None;
        Some(effect)
    }

    fn handle_backspace(&mut self) -> SessionEffect {
        if let Some(pending) = self.pending.as_ref()
            && pending.trailing.is_empty()
        {
            let effect = SessionEffect::Undo {
                delete_count: char_count(&pending.corrected) + 1,
                insert: pending.original.clone(),
                switch_to: pending.restore,
            };
            self.buffer = pending.original.clone();
            self.suppressed = Some(pending.original.clone());
            self.skipping = false;
            self.pending = None;
            return effect;
        }

        if let Some(fix) = self.pending.as_mut()
            && !fix.trailing.is_empty()
        {
            fix.trailing.pop();
        }
        if self.skipping {
            self.skipping = false;
            self.buffer.clear();
            return SessionEffect::None;
        }
        if !self.buffer.is_empty() {
            self.buffer.pop();
        }
        SessionEffect::None
    }

    fn handle_separator(&mut self, separator: char) -> SessionEffect {
        if self.skipping {
            self.skipping = false;
            self.buffer.clear();
            self.note(separator);
            return SessionEffect::None;
        }

        let token = std::mem::take(&mut self.buffer);
        if token.is_empty() {
            self.note(separator);
            return SessionEffect::None;
        }
        if self.suppressed.as_deref() == Some(token.as_str()) {
            self.suppressed = None;
            self.note(separator);
            return SessionEffect::None;
        }
        self.suppressed = None;

        let Some(replacement) = self.detector.correction(&token) else {
            self.note(separator);
            return SessionEffect::None;
        };
        if replacement == token {
            self.note(separator);
            return SessionEffect::None;
        }

        let switch_to = if replacement.chars().any(LayoutMap::is_cyrillic_letter) {
            Script::Russian
        } else {
            Script::English
        };
        self.pending = Some(PendingFix {
            original: token.clone(),
            corrected: replacement.clone(),
            separator,
            trailing: String::new(),
            restore: switch_to.other(),
        });
        SessionEffect::Replace {
            delete_count: char_count(&token),
            insert: replacement,
            switch_to,
        }
    }

    fn handle_character(&mut self, character: char) {
        if KeyRole::is_poison(character) {
            self.skipping = true;
            self.buffer.clear();
            self.note(character);
            return;
        }
        if self.skipping {
            self.note(character);
            return;
        }
        if !self.buffer.is_empty() && clashes(&self.buffer, character) {
            self.buffer = character.to_string();
            self.note(character);
            return;
        }
        if char_count(&self.buffer) >= 48 {
            self.skipping = true;
            self.buffer.clear();
            self.note(character);
            return;
        }
        if !KeyRole::is_word_character(character) {
            self.skipping = true;
            self.buffer.clear();
            self.note(character);
            return;
        }
        self.buffer.push(character);
        self.note(character);
    }

    fn note(&mut self, character: char) {
        if let Some(pending) = self.pending.as_mut() {
            pending.trailing.push(character);
        }
    }
}

fn clashes(buffer: &str, character: char) -> bool {
    let buffer_is_cyrillic = buffer.chars().any(LayoutMap::is_cyrillic_letter);
    let buffer_is_latin = buffer
        .chars()
        .any(|ch| LayoutMap::is_latin_letter(ch) || LayoutMap::is_stand_in(ch));
    if LayoutMap::is_cyrillic_letter(character) && buffer_is_latin && !buffer_is_cyrillic {
        return true;
    }
    if (LayoutMap::is_latin_letter(character) || LayoutMap::is_stand_in(character))
        && buffer_is_cyrillic
        && !buffer_is_latin
    {
        return true;
    }
    false
}

#[derive(Clone)]
struct PendingFix {
    original: String,
    corrected: String,
    separator: char,
    trailing: String,
    restore: Script,
}
