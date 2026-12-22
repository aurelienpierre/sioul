// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What a message asks of you: one mark on its row, in the column before its
//! hour, with the icon of the place where the thing is done (the mail rows'
//! design, accepted 16 December 2026, question 8). An invitation asks for an
//! answer, a bill or a refused payment for a check, a code to be used.
//!
//! Only the rules set it (the owner's standing rule of 14 December 2026: no
//! hard-coded tie between objects): the action `mark-asks` of a message and
//! its presets (`declare::PRESETS`), which can be turned off or rewritten.
//! The mark is the act itself, kept in the shared record of acts (`acts`):
//! the same on every device, made once, gone with its Undo or once its rule
//! no longer runs. Nothing is written into the message.

use std::collections::BTreeMap;

use super::acts::Acts;

/// The name an act of `mark-asks` is recorded under (`acts::Act::act`).
pub const ACT: &str = "asks";

/// What a message may ask, as its row's mark says it: "answer" (an
/// invitation: the agenda's icon), "check" (a bill, a refused payment:
/// money's), "use" (a code, a password, a sign-in link: the key).
pub const WHATS: &[&str] = &["answer", "check", "use"];

/// What a message asks, by what Sioul recognises in it (`message::kinds_in`):
/// a code first, then an invitation, then money; "check" for a rule of yours
/// whose message is none of these.
pub fn what(kinds: &[&str]) -> &'static str {
    if kinds.iter().any(|k| matches!(*k, "code" | "password" | "password-reset" | "sign-in-link" | "confirmation")) {
        "use"
    } else if kinds.contains(&"invitation") {
        "answer"
    } else {
        "check"
    }
}

/// Each message's mark, by its address (`mid:…`), from the record of acts:
/// the newest act of `mark-asks` on it that was neither undone nor said "not
/// for this one", by a rule that runs now (`running`: a preset on, a rule of
/// yours on). A rule turned off takes its marks away with it.
pub fn of(acts: &Acts, running: impl Fn(&str) -> bool) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, (i64, String)> = BTreeMap::new();
    for act in acts.all.iter().filter(|a| a.act == ACT && WHATS.contains(&a.result.as_str()) && a.pending.is_empty()) {
        if acts.undone(&act.rule, &act.object) || !running(&act.rule) {
            continue;
        }
        let object = super::objects::base_of(&act.object).to_string();
        if out.get(&object).is_none_or(|(at, _)| *at <= act.at) {
            out.insert(object, (act.at, act.result.clone()));
        }
    }
    out.into_iter().map(|(object, (_, what))| (object, what)).collect()
}

/// The marks as this device's rules say now: the acts of every device
/// (`acts::folder`), the presets on (`engine::presets_on`) and your rules
/// that run (`store::Rules::running`). Reads files: never on the window's thread.
pub fn load(config: &crate::config::Config) -> BTreeMap<String, String> {
    let acts = Acts::read(&super::acts::folder());
    if !acts.all.iter().any(|a| a.act == ACT) {
        return BTreeMap::new();
    }
    let presets: Vec<String> = super::engine::presets_on(config).iter().map(|r| r.id.clone()).collect();
    let rules: Vec<String> = super::store::Rules::load_for(&super::store::path(), config).map(|r| r.running().map(|r| r.id.clone()).collect()).unwrap_or_default();
    of(&acts, |rule| presets.iter().chain(&rules).any(|r| r == rule))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wiring::acts::Act;

    /// One mark per message, the newest; Undo, "not for this one" and a rule
    /// turned off each take it away; a pending act is no mark.
    #[test]
    fn a_message_s_mark_is_its_rule_s_act() {
        let act = |at: i64, rule: &str, object: &str, result: &str| Act { at, rule: rule.into(), object: object.into(), act: ACT.into(), result: result.into(), wrote: true, ..Act::default() };
        let mut all = vec![
            act(1, "preset:invitation-asks", "mid:a@x.example", "answer"),
            act(2, "preset:bill-asks", "mid:b@x.example", "check"),
            act(3, "preset:code-asks", "mid:c@x.example", "use"),
            Act { pending: "rules-refused-write".into(), ..act(4, "preset:bill-asks", "mid:d@x.example", "check") },
        ];
        let on = |_: &str| true;
        let marks = of(&Acts::of(all.clone()), on);
        assert_eq!(marks.get("mid:a@x.example").map(String::as_str), Some("answer"));
        assert_eq!(marks.get("mid:b@x.example").map(String::as_str), Some("check"));
        assert_eq!(marks.get("mid:c@x.example").map(String::as_str), Some("use"));
        assert!(!marks.contains_key("mid:d@x.example"), "waiting is no mark");
        // Undone: gone, on every device.
        all.push(Act { at: 5, rule: "preset:bill-asks".into(), object: "mid:b@x.example".into(), undone: true, back: true, ..Act::default() });
        let marks = of(&Acts::of(all.clone()), on);
        assert!(!marks.contains_key("mid:b@x.example"));
        // Its rule off: its marks go with it.
        let marks = of(&Acts::of(all), |rule| rule != "preset:code-asks");
        assert!(!marks.contains_key("mid:c@x.example") && marks.contains_key("mid:a@x.example"));
    }

    #[test]
    fn what_a_message_asks_by_its_kinds() {
        assert_eq!(what(&["invitation"]), "answer");
        assert_eq!(what(&["bill", "newsletter"]), "check");
        assert_eq!(what(&["payment-refused"]), "check");
        assert_eq!(what(&["code", "invitation"]), "use", "a code first: it expires");
        assert_eq!(what(&[]), "check");
    }
}
