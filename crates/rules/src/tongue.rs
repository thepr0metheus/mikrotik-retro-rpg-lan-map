//! The words the map says out loud, in whatever language the reader asked for.
//!
//! The map itself thinks in codes: a road is `shut`, a finding is `mossy`. Codes never reach the eye. Every one of them is spelled out
//! from a dictionary that lives next to the page in `web/lang/`, so that the browser and the server read the very same file — two copies
//! would drift apart, and then the picture and the text would disagree. The files are read by `files::Dictionaries`; here they are
//! values.
//!
//! English is the language the map is written in, and the one every other falls back to. A new language is a new file: nothing here
//! needs to learn its name.

use crate::pattern::Pattern;
use crate::said::{Part, Said};
use regex::{Captures, Regex};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

/// A hole in a phrase: `{name}` is filled in by whoever says it.
static HOLE: LazyLock<Regex> = LazyLock::new(|| Pattern::of(r"\{(\w+)\}"));

/// One dictionary: key → phrase.
#[derive(Debug, Default)]
pub struct Book {
    words: BTreeMap<String, String>,
}

impl Book {
    /// A dictionary as its file holds it; anything but a table of texts is no dictionary, and holds nothing.
    pub fn of(value: &Value) -> Self {
        let words = value
            .as_object()
            .map(|table| table.iter().filter_map(|(key, words)| Some((key.clone(), words.as_str()?.to_string()))).collect())
            // absent-ok: a dictionary that is not a table says nothing, and a language with no words is not on the shelf at all.
            .unwrap_or_default();
        Self { words }
    }

    /// The phrase behind `key`; an empty one is no phrase, as it never was.
    fn get(&self, key: &str) -> Option<&str> {
        self.words.get(key).map(String::as_str).filter(|words| !words.is_empty())
    }

    fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
}

/// Every language on the shelf: its code and its dictionary. English is always there, if only empty.
#[derive(Debug, Default)]
pub struct Shelf {
    books: BTreeMap<String, Arc<Book>>,
}

/// A language as the page's picker lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Language {
    /// `en`, `ru`.
    pub code: String,
    /// What it calls itself.
    pub name: String,
}

impl Shelf {
    /// The language the map is written in, and the one every other falls back to.
    pub const PLAIN: &'static str = "en";

    /// The shelf of these dictionaries, by code. One with no words is left off: it is no language.
    pub fn of(books: impl IntoIterator<Item = (String, Value)>) -> Self {
        let books = books
            .into_iter()
            .map(|(code, value)| (code, Book::of(&value)))
            .filter(|(_, book)| !book.is_empty())
            .map(|(code, book)| (code, Arc::new(book)))
            .collect();
        Self { books }
    }

    /// The language `code`, or English when there is no such book.
    pub fn tongue(&self, code: &str) -> Tongue {
        // absent-ok: a shelf without English says every key as itself, as the map always did with a word missing.
        let plain = self.books.get(Self::PLAIN).cloned().unwrap_or_default();
        match self.books.get(code) {
            Some(words) => Tongue { code: code.to_string(), words: Arc::clone(words), plain },
            None => Tongue { code: Self::PLAIN.to_string(), words: Arc::clone(&plain), plain },
        }
    }

    /// Which language was asked for: `?lang=` wins, then the browser's own list, then English.
    pub fn asked(&self, wanted: &str, header: &str) -> Tongue {
        std::iter::once(wanted.to_string())
            .chain(Self::listed(header))
            .find(|code| !code.is_empty() && self.books.contains_key(code))
            .map_or_else(|| self.tongue(Self::PLAIN), |code| self.tongue(&code))
    }

    /// `Accept-Language: ru-RU,ru;q=0.9,en;q=0.8` → `ru, ru, en`, best first; equal weights keep their order.
    pub fn listed(header: &str) -> Vec<String> {
        let mut weighted: Vec<(f64, usize, String)> = Vec::new();
        for part in header.split(',') {
            let (name, rest) = part.trim().split_once(';').unwrap_or((part.trim(), ""));
            let name = name.trim().to_lowercase();
            let name = name.split('-').next().unwrap_or_default().to_string();
            let rest = rest.trim();
            // absent-ok: a weight that is not a number counts for nothing, as it always did.
            let weight = rest.strip_prefix("q=").map_or(1.0, |number| number.trim().parse::<f64>().unwrap_or(0.0));
            if !name.is_empty() && name != "*" {
                let at = weighted.len();
                weighted.push((weight, at, name));
            }
        }
        weighted.sort_by(|one, other| other.0.total_cmp(&one.0).then(one.1.cmp(&other.1)));
        weighted.into_iter().map(|(_, _, name)| name).collect()
    }

    /// Every language on the shelf, English first, then by the names they call themselves.
    pub fn known(&self) -> Vec<Language> {
        let mut found: Vec<Language> = self
            .books
            .iter()
            .map(|(code, book)| Language { code: code.clone(), name: book.get("lang.name").unwrap_or(code).to_string() })
            .collect();
        found.sort_by(|one, other| (one.code != Self::PLAIN, &one.name).cmp(&(other.code != Self::PLAIN, &other.name)));
        found
    }
}

/// One language. Knows its own words and falls back on English for the rest.
#[derive(Debug, Clone)]
pub struct Tongue {
    code: String,
    words: Arc<Book>,
    plain: Arc<Book>,
}

impl Tongue {
    /// Its code: `en`, `ru`.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// Whether this language or English has a phrase for `key`.
    pub fn has(&self, key: &str) -> bool {
        self.words.get(key).is_some() || self.plain.get(key).is_some()
    }

    /// The phrase behind a key, with its holes filled from `parts`. An unknown key comes back as itself rather than as an empty space: a
    /// missing word should be visible and fixable, not silently swallowed. A hole with nothing to fill it stays as it is.
    pub fn say(&self, key: &str, parts: &[(&str, String)]) -> String {
        let text = self.words.get(key).or_else(|| self.plain.get(key)).unwrap_or(key);
        HOLE.replace_all(text, |hole: &Captures<'_>| {
            let name = hole.get(1).map_or("", |name| name.as_str());
            parts.iter().find(|(have, _)| *have == name).map_or_else(
                || hole.get(0).map_or_else(String::new, |whole| whole.as_str().to_string()),
                |(_, value)| value.clone(),
            )
        })
        .into_owned()
    }

    /// A phrase in this language: holes can hold other phrases, and a reason inside a reason is still one sentence.
    pub fn tell(&self, said: &Said) -> String {
        let parts: Vec<(&str, String)> = said.parts().iter().map(|(name, part)| (name.as_str(), self.tell_part(part))).collect();
        self.say(said.key(), &parts)
    }

    /// What fills a hole, by itself: text as it stands, a phrase in this language.
    pub fn tell_part(&self, part: &Part) -> String {
        match part {
            Part::Text(text) => text.clone(),
            Part::Phrase(said) => self.tell(said),
        }
    }

    /// What a file holds where a phrase may stand: a phrase as its payload, or text that was never a phrase at all — an address, a number
    /// — which stands as it is.
    pub fn tell_value(&self, value: &Value) -> String {
        match Said::from_payload(value) {
            Some(said) => self.tell(&said),
            None => self.tell_part(&Part::of_value(value)),
        }
    }

    /// The dictionary as the page reads it, in this language with English under it: what `say` would answer for each key.
    pub fn words(&self) -> Map<String, Value> {
        let mut words: Map<String, Value> =
            self.plain.words.iter().map(|(key, text)| (key.clone(), Value::String(text.clone()))).collect();
        for (key, text) in &self.words.words {
            if !text.is_empty() {
                words.insert(key.clone(), Value::String(text.clone()));
            }
        }
        words
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn shelf() -> Shelf {
        Shelf::of([
            (
                "en".to_string(),
                json!({"lang.name": "English", "door.look": "look", "door.why": "you may not {what}: {why}", "only.en": "only"}),
            ),
            (
                "ru".to_string(),
                json!({"lang.name": "Русский", "door.look": "смотреть", "door.why": "нельзя {what}: {why}", "only.en": ""}),
            ),
            ("xx".to_string(), json!({})),
        ])
    }

    #[test]
    fn english_comes_first_and_an_empty_book_is_no_language() {
        let known: Vec<String> = shelf().known().into_iter().map(|one| one.code).collect();
        assert_eq!(known, ["en", "ru"]);
    }

    #[test]
    fn what_was_asked_for_wins_then_the_browser_in_its_order_then_english() {
        let shelf = shelf();
        assert_eq!(shelf.asked("ru", "en").code(), "ru");
        assert_eq!(shelf.asked("", "fr-FR,ru;q=0.5,en;q=0.4").code(), "ru");
        assert_eq!(shelf.asked("", "en;q=0.4,ru;q=0.9").code(), "ru");
        assert_eq!(shelf.asked("de", "").code(), "en");
        assert_eq!(shelf.asked("xx", "").code(), "en");
        assert_eq!(Shelf::listed("ru-RU,ru;q=0.9,en;q=0.8,*;q=0.1"), ["ru", "ru", "en"]);
    }

    #[test]
    fn a_phrase_inside_a_phrase_is_one_sentence_in_one_language() {
        let ru = shelf().tongue("ru");
        let said = Said::of("door.why").with("what", Said::of("door.look")).with("why", "192.168.40.7");
        assert_eq!(ru.tell(&said), "нельзя смотреть: 192.168.40.7");
        assert_eq!(ru.tell_value(&said.payload()), "нельзя смотреть: 192.168.40.7");
    }

    #[test]
    fn an_unknown_key_comes_back_as_itself_and_an_empty_word_falls_back_to_english() {
        let ru = shelf().tongue("ru");
        assert_eq!(ru.say("no.such.key", &[]), "no.such.key");
        assert_eq!(ru.say("only.en", &[]), "only");
        assert_eq!(ru.say("door.why", &[("what", "x".into())]), "нельзя x: {why}");
        assert!(ru.has("only.en") && !ru.has("no.such.key"));
    }
}
