//! A signpost for whoever arrives and would rather not work out the buttons: `/llms.txt`, where reading agents look first. The point of
//! the file is that the page need not be walked click by click: everything worth having is named at once.

use crate::tongue::{Language, Tongue};

/// The signpost.
pub struct Guide;

impl Guide {
    /// The signpost in this language, naming every language the map answers in.
    pub fn text(tongue: &Tongue, languages: &[Language]) -> String {
        let say = |key: &str| tongue.say(key, &[]);
        let langs: Vec<String> = languages.iter().map(|one| format!("`?lang={}` \u{2014} {}", one.code, one.name)).collect();
        let item = |key: &str| format!("- {}", say(key));
        [
            format!("# {}", say("llms.title")),
            String::new(),
            format!("> {}", say("llms.about")),
            String::new(),
            say("llms.no-clicking"),
            String::new(),
            format!("## {}", say("llms.start.head")),
            String::new(),
            item("llms.start.fresh"),
            item("llms.start.story"),
            item("llms.start.containers"),
            item("llms.start.specs"),
            String::new(),
            format!("## {}", say("llms.machine.head")),
            String::new(),
            item("llms.machine.map"),
            item("llms.machine.history"),
            item("llms.machine.houses"),
            item("llms.machine.names"),
            item("llms.machine.containers"),
            item("llms.machine.specs"),
            item("llms.machine.openapi"),
            item("llms.machine.packages"),
            String::new(),
            format!("## {}", say("llms.lang.head")),
            String::new(),
            tongue.say("llms.lang.about", &[("langs", langs.join(", "))]),
            String::new(),
            format!("## {}", say("llms.mind.head")),
            String::new(),
            item("llms.mind.snapshot"),
            item("llms.mind.default-deny"),
            item("llms.mind.gate"),
            item("llms.mind.doubts"),
            String::new(),
        ]
        .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tongue::Shelf;

    fn guide() -> String {
        let shelf = Shelf::of([
            ("en".to_string(), serde_json::from_str(include_str!("../../../web/lang/en.json")).unwrap()),
            ("ru".to_string(), serde_json::from_str(include_str!("../../../web/lang/ru.json")).unwrap()),
        ]);
        Guide::text(&shelf.tongue("en"), &shelf.known())
    }

    #[test]
    fn the_guide_sends_the_reader_to_the_text_first() {
        let text = guide();
        assert!(text.starts_with("# "));
        assert!(text.contains("/network.md") && text.contains("/api/map"));
        assert!(text.contains("> "), "a signpost should open with a short description");
    }

    #[test]
    fn the_guide_warns_that_it_is_a_snapshot_and_names_every_language() {
        let text = guide();
        assert!(text.contains("a snapshot, not a live network"));
        for code in ["en", "ru"] {
            assert!(text.contains(&format!("?lang={code}")), "{code}");
        }
    }
}
