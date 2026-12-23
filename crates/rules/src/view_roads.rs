//! A road, a rule and a finding as the page draws them, and the line that removes a rule, ready for the router.

use super::View;
use crate::roads::{Finding, Opening, Road, RuleRef};
use crate::spans::Space;
use serde_json::{Value, json};
use std::collections::BTreeSet;

impl View<'_> {
    /// A road as the page draws it: its width as a code, its signs and the places it does not reach in words, and every rule behind it.
    pub fn road(&self, road: &Road) -> Value {
        let rules = |rules: &[RuleRef]| rules.iter().map(|rule| self.rule(rule)).collect::<Vec<_>>();
        let signs: Vec<String> = road.signs().iter().map(|sign| self.tongue.tell(sign)).collect();
        let shut: Vec<Value> = road.shut.iter().map(|piece| json!({"where": piece.place, "by": rules(&piece.rules)})).collect();
        let openings: Vec<Value> = road.openings.iter().map(|opening| self.opening(opening)).collect();
        json!({
            "source": road.source, "target": road.target, "width": road.width.code(), "signs": signs,
            "byDefault": road.by_default, "dead": road.dead(), "shutTo": self.word(&road.shut_to()),
            "renamed": rules(&road.renamed), "shutBy": rules(&road.shut_by), "shutParts": shut, "puzzles": rules(&road.puzzles),
            // absent-ok: a road that leads to no one house names none, and the page leaves the caption out.
            "only": self.only(road).unwrap_or_default(),
            "openings": openings,
        })
    }

    /// What travels a road, with the same callers and callees as runs of numbers.
    fn opening(&self, opening: &Opening) -> Value {
        let spans = |space: &Space| space.spans().iter().map(|(low, high)| json!([low, high])).collect::<Vec<_>>();
        json!({
            "source": self.word(&opening.source), "target": self.word(&opening.target),
            "protocol": self.word(&opening.protocol), "ports": self.word(&opening.ports),
            "byDefault": opening.by_default, "from": spans(&opening.source_spans), "to": spans(&opening.target_spans),
            "rules": opening.rules.iter().map(|rule| self.rule(rule)).collect::<Vec<_>>(),
        })
    }

    /// "Only the NAS": when the whole road leads to one house, that house is named — by its name, or by its address when it has none.
    /// `None` when the road leads to more than one place, or to a whole run of addresses.
    pub fn only(&self, road: &Road) -> Option<String> {
        let mut targets: BTreeSet<&str> = road.openings.iter().map(|opening| opening.target.as_str()).collect();
        if targets.len() != 1 {
            return None;
        }
        let target = targets.pop_first()?;
        if target.contains('/') || target.contains('-') {
            return None;
        }
        match self.network.holder(target) {
            Some(device) if !device.name.is_empty() => Some(device.name.clone()),
            _ => Some(target.to_string()),
        }
    }

    /// A finding for the journal: its kind as a code, its words, the rules it speaks of, and the ends of the road when it speaks of one.
    pub fn finding(&self, finding: &Finding) -> Value {
        let rules: Vec<Value> = finding.rules.iter().map(|rule| self.rule(rule)).collect();
        let road = finding.road.as_ref().map(|(source, target)| json!({"source": source, "target": target}));
        json!({"kind": finding.kind.code(), "text": self.tongue.tell(&finding.said), "rules": rules, "road": road})
    }

    /// A rule as the details show it, with the line that removes it.
    pub fn rule(&self, rule: &RuleRef) -> Value {
        json!({
            "index": rule.index, "action": rule.action, "comment": rule.comment, "packets": rule.packets, "id": rule.id,
            // absent-ok: a rule the router gave no id cannot be named to him, and the details offer no line for it.
            "command": self.command(rule).unwrap_or_default(),
        })
    }

    /// A line ready for the router; `None` when the router gave the rule no id to name it by. A human runs it: the map never changes the
    /// network. It goes to the rule's own table, for in another one the same id or caption is another rule. By the caption when no other
    /// rule of the table shares it, for then searching by it is safe; by the id otherwise.
    pub fn command(&self, rule: &RuleRef) -> Option<String> {
        if rule.id.is_empty() {
            return None;
        }
        let menu = rule.table.menu();
        if !rule.comment.is_empty() && self.comments.get(&(rule.table, rule.comment.clone())) == Some(&1) {
            return Some(format!("{menu} remove [find comment=\"{}\"]", rule.comment));
        }
        Some(format!("{menu} remove {}", rule.id))
    }
}
