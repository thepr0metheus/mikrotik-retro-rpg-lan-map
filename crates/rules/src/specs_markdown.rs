//! The cards in words, for an agent: /specs.md.

use super::Specs;
use super::list::Entry;
use super::text::{CardText, Labelled, Told};
use crate::letters::Letters;
use crate::tongue::Tongue;

/// The cards in words, for an agent: what each of the owner's machines is made of, what is not written down yet, and how to write it.
#[derive(Debug, Clone, Copy)]
pub struct SpecsText<'a> {
    entries: &'a [Entry],
    tongue: &'a Tongue,
    missing: &'a str,
}

impl<'a> SpecsText<'a> {
    /// The list `entries` told in `tongue`; `missing`, in words, is why the map's own devices are not in it, "" when they are.
    pub fn new(entries: &'a [Entry], tongue: &'a Tongue, missing: &'a str) -> Self {
        Self { entries, tongue, missing }
    }

    fn say(&self, key: &str, parts: &[(&str, String)]) -> String {
        self.tongue.say(key, parts)
    }

    /// One line of a card with its date: when it was last written or checked, and by whom. The card's own stamp, last, is a date
    /// already.
    pub fn line(&self, row: &Labelled) -> String {
        let value = match &row.value {
            Told::One(text) => text.clone(),
            Told::Many(rows) => rows.join("; "),
        };
        let value = if row.key == CardText::WRITTEN {
            value
        } else if row.told.is_empty() {
            self.say("specs.undated", &[("value", value)])
        } else {
            self.say("specs.dated", &[("value", value), ("when", row.told.clone())])
        };
        format!("- {}: {value}", row.label)
    }

    /// The whole text: the cards written, then the devices without one, then how to write one.
    pub fn markdown(&self) -> String {
        let (cards, bare): (Vec<&Entry>, Vec<&Entry>) =
            self.entries.iter().partition(|one| one.specs.as_ref().is_some_and(|specs| !specs.is_empty()));
        let mut lines = vec![
            format!("# {}", self.say("specs.title", &[])),
            String::new(),
            self.say("specs.about", &[]),
            String::new(),
            self.say("specs.dates", &[]),
            String::new(),
        ];
        if !self.missing.is_empty() {
            lines.extend([self.missing.to_string(), String::new()]);
        }
        if cards.is_empty() {
            lines.extend([self.say("specs.none", &[]), String::new()]);
        }
        for one in cards {
            lines.extend(self.card(one));
        }
        if !bare.is_empty() {
            lines.extend(self.bare(&bare));
        }
        lines.extend(self.how());
        format!("{}\n", Letters::rstrip(&lines.join("\n")))
    }

    fn name(&self, one: &Entry) -> String {
        if one.name.is_empty() { self.say("specs.nameless", &[]) } else { one.name.clone() }
    }

    /// A card: whose, where, its key, and a line for each line written.
    fn card(&self, one: &Entry) -> Vec<String> {
        let addresses = one.addresses.join(", ");
        let at = if addresses.is_empty() { self.say("specs.absent", &[]) } else { addresses };
        let mut lines = vec![
            format!("## {} — {at}", self.name(one)),
            String::new(),
            format!("- {}", self.say("specs.key", &[("device", one.device.clone())])),
        ];
        lines.extend(CardText::labelled(&one.cells, &one.dates, self.tongue).iter().map(|row| self.line(row)));
        lines.push(String::new());
        lines
    }

    /// The devices nobody wrote a card for, by name and address, on one line.
    fn bare(&self, bare: &[&Entry]) -> Vec<String> {
        let listed: Vec<String> = bare
            .iter()
            .map(|one| {
                let addresses = one.addresses.join(", ");
                format!("{} ({})", self.name(one), if addresses.is_empty() { "—" } else { addresses.as_str() })
            })
            .collect();
        vec![
            format!("## {}", self.say("specs.bare", &[])),
            String::new(),
            format!("{} {}", self.say("specs.bare.count", &[("count", bare.len().to_string())]), listed.join(", ")),
            String::new(),
        ]
    }

    /// How to write a card: the request, every field it takes, and what a wipe and a date mean.
    fn how(&self) -> Vec<String> {
        let mut lines = vec![
            format!("## {}", self.say("specs.how", &[])),
            String::new(),
            self.say("specs.how.about", &[]),
            String::new(),
            format!("- `device` — {}", self.say("specs.how.device", &[])),
            format!("- `name` — {}", self.say("specs.how.name", &[])),
        ];
        lines
            .extend(Specs::keys().into_iter().map(|key| format!("- `{key}` — {}", self.say(&format!("specs.field.{key}"), &[]))));
        lines.extend([
            format!("- `by` — {}", self.say("specs.how.by", &[])),
            String::new(),
            self.say("specs.how.wipe", &[]),
            String::new(),
            self.say("specs.how.dates", &[]),
            String::new(),
            self.say("specs.how.example", &[]),
            String::new(),
        ]);
        lines
    }
}
