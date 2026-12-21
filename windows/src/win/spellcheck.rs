use std::sync::Arc;

type KnownWord = Arc<dyn Fn(&str) -> bool + Send + Sync>;
use windows::core::HSTRING;
use windows::Win32::Globalization::{
    ISpellChecker, ISpellCheckerFactory, ISpellingError, SpellCheckerFactory,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

struct SendChecker(ISpellChecker);

unsafe impl Send for SendChecker {}
unsafe impl Sync for SendChecker {}

pub struct SystemSpellcheck {
    english: Option<SendChecker>,
    russian: Option<SendChecker>,
}

impl SystemSpellcheck {
    pub fn new() -> Self {
        let factory: Option<ISpellCheckerFactory> =
            unsafe { CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER).ok() };
        let Some(factory) = factory else {
            return Self {
                english: None,
                russian: None,
            };
        };
        Self {
            english: create_checker(&factory, &["en-US", "en-GB", "en"]).map(SendChecker),
            russian: create_checker(&factory, &["ru-RU", "ru"]).map(SendChecker),
        }
    }

    pub fn callbacks(self: &Arc<Self>) -> (Option<KnownWord>, Option<KnownWord>) {
        let english_owner = Arc::clone(self);
        let russian_owner = Arc::clone(self);
        let english = self.english.is_some().then(|| {
            Arc::new(move |word: &str| english_owner.is_known_english(word)) as KnownWord
        });
        let russian = self.russian.is_some().then(|| {
            Arc::new(move |word: &str| russian_owner.is_known_russian(word)) as KnownWord
        });
        (english, russian)
    }

    fn is_known_english(&self, word: &str) -> bool {
        spellcheck(self.english.as_ref().map(|checker| &checker.0), word)
    }

    fn is_known_russian(&self, word: &str) -> bool {
        spellcheck(self.russian.as_ref().map(|checker| &checker.0), word)
    }
}

fn create_checker(factory: &ISpellCheckerFactory, tags: &[&str]) -> Option<ISpellChecker> {
    for tag in tags {
        let language = HSTRING::from(*tag);
        let supported = unsafe { factory.IsSupported(&language) }.ok()?;
        if supported.as_bool()
            && let Ok(checker) = unsafe { factory.CreateSpellChecker(&language) }
        {
            return Some(checker);
        }
    }
    None
}

fn spellcheck(checker: Option<&ISpellChecker>, word: &str) -> bool {
    let Some(checker) = checker else {
        return false;
    };
    let count = word.chars().count();
    if !(3..=40).contains(&count) {
        return false;
    }
    let text = HSTRING::from(word);
    let Ok(errors) = (unsafe { checker.Check(&text) }) else {
        return false;
    };
    let mut first: Option<ISpellingError> = None;
    let hr = unsafe { errors.Next(&mut first) };
    hr.is_ok() && first.is_none()
}
