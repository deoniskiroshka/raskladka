use raskladka::core::layout_map::{folded, LayoutMap};
use raskladka::core::{Detector, Script, SessionEffect, SessionInput, TypingSession};
use std::collections::HashSet;

fn detector() -> Detector {
    Detector::bundled()
}

fn session() -> TypingSession {
    TypingSession::new(detector())
}

fn type_text(text: &str, session: &mut TypingSession) {
    for character in text.chars() {
        let _ = session.handle(SessionInput::Character(character));
    }
}

#[test]
fn required_examples() {
    let detector = detector();
    assert_eq!(detector.correction("ghbdtn").as_deref(), Some("привет"));
    assert_eq!(detector.correction("ntcn").as_deref(), Some("тест"));
    assert_eq!(detector.correction("руддщ").as_deref(), Some("hello"));
    assert_eq!(detector.correction("hello"), None);
    assert_eq!(detector.correction("привет"), None);
    assert_eq!(detector.correction("ok"), None);
    assert_eq!(detector.correction("и"), None);
    assert_eq!(detector.correction("a"), None);
}

#[test]
fn case_is_preserved() {
    let detector = detector();
    assert_eq!(detector.correction("Ghbdtn").as_deref(), Some("Привет"));
    assert_eq!(detector.correction("GHBDTN").as_deref(), Some("ПРИВЕТ"));
    assert_eq!(detector.correction("Hello"), None);
    assert_eq!(detector.correction("Привет"), None);
    assert_eq!(detector.correction("HELLO"), None);
}

#[test]
fn punctuation_and_stand_ins() {
    let detector = detector();
    assert_eq!(detector.correction("ghbdtn.").as_deref(), Some("привет."));
    assert_eq!(detector.correction("ghbdtn!").as_deref(), Some("привет!"));
    assert_eq!(detector.correction("(ghbdtn)").as_deref(), Some("(привет)"));
    assert_eq!(detector.correction(",f,eirf").as_deref(), Some("бабушка"));
    assert_eq!(detector.correction("{jhjij").as_deref(), Some("Хорошо"));
    assert_eq!(detector.correction("cnj.").as_deref(), Some("стою"));
    assert_eq!(detector.correction("hello."), None);
    assert_eq!(detector.correction("hello!"), None);
}

#[test]
fn skips_ambiguous_and_code() {
    let detector = detector();
    for token in [
        "test1",
        "ghbdtn1",
        "helloWorld",
        "XMLHttp",
        "hello.com",
        "https://example.com",
        "user@mail.com",
        "snake_case",
        "asdfgh",
        "qwerty",
        "don't",
        "it's",
    ] {
        assert_eq!(detector.correction(token), None, "{token}");
    }
}

#[test]
fn dictionary_words_stay_untouched() {
    let detector = detector();
    for word in &detector.english {
        assert_eq!(detector.correction(word), None, "{word}");
    }
    for word in &detector.russian {
        assert_eq!(detector.correction(word), None, "{word}");
    }
}

#[test]
fn russian_dictionary_round_trip() {
    let detector = detector();
    for word in detector.russian.iter().filter(|word| word.chars().count() >= 3) {
        let typed = LayoutMap::convert(word);
        if detector.english.contains(&folded(&typed)) {
            assert_eq!(
                detector.correction(&typed),
                None,
                "коллизия {word} / {typed}"
            );
        } else {
            assert_eq!(
                detector.correction(&typed).as_deref(),
                Some(word.as_str()),
                "{typed}"
            );
        }
    }
}

#[test]
fn english_dictionary_round_trip() {
    let detector = detector();
    for word in detector.english.iter().filter(|word| {
        word.chars().count() >= 3 && word.chars().all(|ch| ch.is_ascii_alphabetic())
    }) {
        let typed = LayoutMap::convert(word);
        if detector.russian.contains(&folded(&typed)) {
            assert_eq!(
                detector.correction(&typed),
                None,
                "коллизия {word} / {typed}"
            );
        } else {
            assert_eq!(
                detector.correction(&typed).as_deref(),
                Some(word.as_str()),
                "{typed}"
            );
        }
    }
}

#[test]
fn word_lists_are_clean() {
    let detector = detector();
    assert!(detector.english.len() > 400);
    assert!(detector.russian.len() > 400);
    for word in &detector.english {
        assert_eq!(word, &folded(word), "{word}");
        assert!(
            word.chars()
                .all(|ch| ch.is_ascii() && (ch.is_alphabetic() || ch == '\'')),
            "{word}"
        );
    }
    for word in &detector.russian {
        assert_eq!(word, &folded(word), "{word}");
        assert!(word.chars().all(LayoutMap::is_cyrillic_letter), "{word}");
    }
    assert!(detector.english.contains("hello"));
    assert!(detector.english.contains("ok"));
    assert!(detector.english.contains("a"));
    assert!(detector.russian.contains("привет"));
    assert!(detector.russian.contains("тест"));
    assert!(detector.russian.contains("и"));
}

#[test]
fn heuristic_leaves_ordinary_english_alone() {
    let detector = detector();
    let held_out = [
        "wonderful",
        "keyboard",
        "morning",
        "friend",
        "because",
        "another",
        "something",
        "through",
        "picture",
        "problem",
    ];
    let mut english = detector.english.clone();
    for word in held_out {
        assert!(
            english.contains(word),
            "слово {word} должно быть в словаре, чтобы проверка имела смысл"
        );
        english.remove(word);
    }
    let cautious = Detector::new(english, detector.russian.clone());
    for word in held_out {
        assert_eq!(cautious.correction(word), None, "{word}");
    }
}

#[test]
fn heuristic_fixes_long_russian_missing_from_dictionary() {
    let detector = detector();
    let rare = ["достопримечательность", "последовательность"];
    for word in rare {
        assert!(!detector.russian.contains(word));
        let typed = LayoutMap::convert(word);
        assert!(
            !typed.chars().any(LayoutMap::is_stand_in),
            "{typed}"
        );
        assert_eq!(
            detector.correction(&typed).as_deref(),
            Some(word),
            "{typed}"
        );
    }
}

#[test]
fn custom_dictionary_prefers_current_layout() {
    let detector = Detector::new(
        HashSet::from(["pet".into(), "hello".into(), "ok".into(), "a".into()]),
        HashSet::from(["привет".into(), "зуе".into(), "и".into()]),
    );
    assert_eq!(detector.correction("pet"), None);
    assert_eq!(detector.correction("ghbdtn").as_deref(), Some("привет"));
    assert_eq!(detector.correction("ok"), None);
    assert_eq!(detector.correction("a"), None);
    assert_eq!(detector.correction("и"), None);
}

#[test]
fn map_is_bijection() {
    let mut seen = HashSet::new();
    for (source, target) in LayoutMap::map() {
        assert!(!seen.contains(target), "два символа отображаются в {target}");
        seen.insert(*target);
        assert_eq!(LayoutMap::map().get(target), Some(source));
    }
    assert_eq!(LayoutMap::map().len(), seen.len());
}

#[test]
fn round_trip_every_mapped_character() {
    for character in LayoutMap::map().keys() {
        let text = character.to_string();
        assert_eq!(LayoutMap::convert(&LayoutMap::convert(&text)), text);
    }
}

#[test]
fn layout_examples() {
    assert_eq!(LayoutMap::convert("ghbdtn"), "привет");
    assert_eq!(LayoutMap::convert("ntcn"), "тест");
    assert_eq!(LayoutMap::convert("руддщ"), "hello");
    assert_eq!(LayoutMap::convert("hello"), "руддщ");
    assert_eq!(LayoutMap::convert("Ghbdtn"), "Привет");
    assert_eq!(LayoutMap::convert("GHBDTN"), "ПРИВЕТ");
    assert_eq!(LayoutMap::convert(",f,eirf"), "бабушка");
    assert_eq!(LayoutMap::convert("{jhjij"), "Хорошо");
    assert_eq!(LayoutMap::convert("cnj."), "стою");
}

#[test]
fn yo_and_hard_sign() {
    assert_eq!(LayoutMap::convert("`"), "ё");
    assert_eq!(LayoutMap::convert("~"), "Ё");
    assert_eq!(LayoutMap::convert("]"), "ъ");
    assert_eq!(LayoutMap::convert("ёжик"), "`;br");
}

#[test]
fn fix_on_space() {
    let mut typing = session();
    for character in "ghbdtn".chars() {
        assert_eq!(typing.handle(SessionInput::Character(character)), SessionEffect::None);
    }
    assert_eq!(
        typing.handle(SessionInput::Separator(' ')),
        SessionEffect::Replace {
            delete_count: 6,
            insert: "привет".into(),
            switch_to: Script::Russian,
        }
    );
    assert!(typing.can_undo());
}

#[test]
fn correct_word_is_left_alone() {
    let mut typing = session();
    type_text("hello", &mut typing);
    assert_eq!(typing.handle(SessionInput::Separator(' ')), SessionEffect::None);
    assert!(!typing.can_undo());
}

#[test]
fn backspace_right_after_fix_reverts_it() {
    let mut typing = session();
    type_text("руддщ", &mut typing);
    assert_eq!(
        typing.handle(SessionInput::Separator(' ')),
        SessionEffect::Replace {
            delete_count: 5,
            insert: "hello".into(),
            switch_to: Script::English,
        }
    );
    assert_eq!(
        typing.handle(SessionInput::Backspace),
        SessionEffect::Undo {
            delete_count: 6,
            insert: "руддщ".into(),
            switch_to: Script::Russian,
        }
    );
    assert!(!typing.can_undo());
    assert_eq!(
        typing.handle(SessionInput::Separator(' ')),
        SessionEffect::None,
        "сразу после отмены слово не заменяется снова"
    );
}

#[test]
fn menu_undo_keeps_text_typed_after_the_fix() {
    let mut typing = session();
    type_text("ghbdtn", &mut typing);
    let _ = typing.handle(SessionInput::Separator(' '));
    type_text("мир", &mut typing);
    assert_eq!(
        typing.menu_undo(),
        Some(SessionEffect::Undo {
            delete_count: 10,
            insert: "ghbdtn мир".into(),
            switch_to: Script::English,
        })
    );
    assert!(!typing.can_undo());
}

#[test]
fn digit_prevents_fix() {
    let mut typing = session();
    type_text("ghbdtn", &mut typing);
    let _ = typing.handle(SessionInput::Character('1'));
    assert_eq!(typing.handle(SessionInput::Separator(' ')), SessionEffect::None);
}

#[test]
fn cancel_drops_undo() {
    let mut typing = session();
    type_text("ntcn", &mut typing);
    let _ = typing.handle(SessionInput::Separator('\n'));
    assert!(typing.can_undo());
    assert_eq!(typing.handle(SessionInput::Cancel), SessionEffect::None);
    assert_eq!(typing.menu_undo(), None);
}

#[test]
fn short_words_stay() {
    let mut typing = session();
    type_text("ok", &mut typing);
    assert_eq!(typing.handle(SessionInput::Separator(' ')), SessionEffect::None);
    type_text("и", &mut typing);
    assert_eq!(typing.handle(SessionInput::Separator(' ')), SessionEffect::None);
    type_text("a", &mut typing);
    assert_eq!(typing.handle(SessionInput::Separator(' ')), SessionEffect::None);
}
