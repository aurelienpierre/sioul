// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Sioul's automatic reminders, declared once (docs/reminders.md, "Automatic
//! reminders").
//!
//! A reminder preset is one declaration: the type of thing it is about, its
//! moment, its lead and how it comes, its row in the matrix of what reaches
//! you, whether it is on as shipped. Its row in Settings ▸ Reminders, its
//! door in a page's ⚙, its MCP record and its line in the documentation are
//! made from it. A preset binds nothing: it shows one thing's own moment and
//! touches no other thing, so it is no rule (the owner's word of 16 December
//! 2026: reminders are display, not actions).
//!
//! **Its settings**: the keys it always had (`old`: `[reminders] before_event`,
//! `asked_days`, `payment_days`, `waits`), which an older Sioul reads too,
//! give its switch and lead; its own table, `[reminders.<id>]` with `on`,
//! `lead` and `how`, is read after them for what they cannot say (how it
//! comes; the switch and lead of a preset without an older key). No
//! configuration is migrated.

use crate::config::Config;
use crate::reminders::How;

/// What a preset's lead counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lead {
    /// None: it comes at its moment.
    None,
    /// Minutes before the moment.
    Minutes,
    /// Working days before, when work starts.
    WorkingDays,
}

/// One automatic reminder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    /// Its id: what its settings, its reminders (`Reminder::preset`) and MCP name it by.
    pub id: &'static str,
    /// The type of thing it is about.
    pub of: &'static str,
    pub lead: Lead,
    /// Its lead as shipped.
    pub usual_lead: u32,
    /// How it comes as shipped.
    pub how: How,
    /// Whether it is on as shipped.
    pub on: bool,
    /// Whether the person can turn it off here: an event's own alarm is
    /// another program's, removed on its event.
    pub fixed: bool,
    /// The older key that holds its switch and lead (`[reminders] …`), or
    /// the rules' preset whose switch it keeps (`presets.<id>`: the three
    /// dates the engine told until step 5 of the model).
    pub old: Option<&'static str>,
    /// Where its switch lives until it moves to the reminders' list: "" here;
    /// "money" for the budgets' watch; "attention" for
    /// one whose switch is its row of what reaches you (work hours over, the
    /// books' thresholds, a conflict said); "porch" for a row of the Porch,
    /// shown, with no switch.
    pub elsewhere: &'static str,
}

const fn preset(id: &'static str, of: &'static str, lead: Lead, usual_lead: u32, old: Option<&'static str>) -> Preset {
    Preset { id, of, lead, usual_lead, how: How::Tell, on: true, fixed: false, old, elsewhere: "" }
}

/// Every automatic reminder of today, in the order the list shows them.
pub const PRESETS: &[Preset] = &[
    preset("time-to-leave", "event", Lead::Minutes, 15, Some("reminders.before_event")),
    Preset { how: How::Stay, fixed: true, ..preset("event-alarm", "event", Lead::None, 0, None) },
    preset("date-asked", "task", Lead::WorkingDays, 2, Some("reminders.asked_days")),
    preset("wait-over", "task", Lead::None, 0, Some("reminders.waits")),
    preset("payment", "budget", Lead::WorkingDays, 2, Some("reminders.payment_days")),
    Preset { elsewhere: "money", ..preset("money-watch", "budget", Lead::None, 0, None) },
    // Told by the rules' engine from phase 4–5, the reminders' again since step 5 of the model; their
    // switch is still the preset's, `[presets.<id>] on`, which an older device's engine reads.
    preset("paper-renewal", "paper", Lead::None, 0, Some("presets.paper-renewal-told")),
    preset("contract-notice", "contract", Lead::None, 0, Some("presets.contract-notice-told")),
    preset("invoice-due", "invoice", Lead::None, 0, Some("presets.invoice-due-told")),
    // On by the mark on its task (« Quelqu'un en dépend »), its row of what reaches you says when it waits.
    Preset { how: How::Stay, fixed: true, elsewhere: "attention", ..preset("dependant", "task", Lead::None, 0, None) },
    // Told by its own module with « Close the work day »; its switch is its row of what reaches you.
    Preset { elsewhere: "attention", ..preset("work-hours-over", "day", Lead::None, 0, None) },
    // Kept by their own modules and read in place (`remindkept`): a threshold told by the books (to do,
    // it stays), its switch its row of what reaches you; a conflict and the Porch's dated rows shown,
    // settled by the Porch's words, with no switch of their own.
    Preset { fixed: true, elsewhere: "attention", ..preset("books-thresholds", "books", Lead::None, 0, None) },
    Preset { how: How::Show, fixed: true, elsewhere: "attention", ..preset("conflict-said", "event", Lead::None, 0, None) },
    Preset { how: How::Show, fixed: true, elsewhere: "porch", ..preset("payments-coming", "budget", Lead::None, 0, None) },
    Preset { how: How::Show, fixed: true, elsewhere: "porch", ..preset("declarations", "books", Lead::None, 0, None) },
    Preset { how: How::Show, fixed: true, elsewhere: "porch", ..preset("letter-deadline", "letter", Lead::None, 0, None) },
];

/// A preset by its id.
pub fn find(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

/// A preset as set now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub on: bool,
    /// Its lead, in its unit (`Preset::lead`); 0 when it has none.
    pub lead: u32,
    pub how: How,
}

impl Preset {
    /// As the configuration sets it: its older key first, then its own table
    /// (`[reminders.<id>]`) for what that key cannot say.
    pub fn state(&self, config: &Config) -> State {
        let r = &config.reminders;
        let table = r.presets.get(self.id).and_then(toml::Value::as_table);
        let own_on = table.and_then(|t| t.get("on")).and_then(toml::Value::as_bool);
        let own_lead = table.and_then(|t| t.get("lead")).and_then(toml::Value::as_integer).and_then(|n| u32::try_from(n).ok());
        let how = table.and_then(|t| t.get("how")).and_then(toml::Value::as_str).and_then(how_of).filter(|_| !self.fixed).unwrap_or(self.how);
        let (on, lead) = match self.old {
            Some("reminders.before_event") => (r.before_event > 0, r.before_event),
            Some("reminders.asked_days") => (r.asked_days > 0, r.asked_days),
            Some("reminders.payment_days") => (r.payment_days > 0, r.payment_days),
            Some("reminders.waits") => (r.waits, 0),
            Some(key) if key.starts_with("presets.") => (crate::wiring::call::preset_on(config, &key["presets.".len()..]), own_lead.unwrap_or(self.usual_lead)),
            _ => (self.fixed || own_on.unwrap_or(self.on), own_lead.unwrap_or(self.usual_lead)),
        };
        State { on, lead, how }
    }
}

/// A how, by its word.
pub fn how_of(word: &str) -> Option<How> {
    match word {
        "show" => Some(How::Show),
        "tell" => Some(How::Tell),
        "stay" => Some(How::Stay),
        "ring" => Some(How::Ring),
        _ => None,
    }
}

/// A how's word.
pub fn how_word(how: How) -> &'static str {
    match how {
        How::Show => "show",
        How::Tell => "tell",
        How::Stay => "stay",
        How::Ring => "ring",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each preset read from its declaration alone: its older key gives its
    /// switch and lead (0 days, false, 0 minutes switch it off as before);
    /// its own table adds how it comes, and the switch of one without an
    /// older key; a fixed one stays on; a table an older Sioul does not
    /// know reads past the keys it knows.
    #[test]
    fn each_preset_reads_its_older_key_then_its_own_table() {
        let usual = Config::default();
        for p in PRESETS {
            let s = p.state(&usual);
            assert!(s.on, "{} on as shipped", p.id);
            assert_eq!(s.how, p.how, "{}", p.id);
        }
        assert_eq!(find("time-to-leave").unwrap().state(&usual).lead, 15);
        assert_eq!(find("date-asked").unwrap().state(&usual).lead, 2);
        let off: Config = toml::from_str("[reminders]\nasked_days = 0\nwaits = false\nbefore_event = 0\npayment_days = 0\n[reminders.money-watch]\non = false\n[reminders.event-alarm]\non = false\nhow = \"ring\"\n[reminders.date-asked]\non = true\nhow = \"ring\"\n").unwrap();
        for id in ["time-to-leave", "date-asked", "wait-over", "payment", "money-watch"] {
            assert!(!find(id).unwrap().state(&off).on, "{id} off");
        }
        assert_eq!(find("date-asked").unwrap().state(&off).how, How::Ring, "how from its own table");
        let alarm = find("event-alarm").unwrap().state(&off);
        assert!(alarm.on && alarm.how == How::Stay, "fixed: {alarm:?}");
        assert_eq!(off.reminders.asked_days, 0, "the known keys read as before");
        // An older Sioul: the same text through a struct without the tables.
        #[derive(serde::Deserialize)]
        struct Older {
            asked_days: u32,
        }
        #[derive(serde::Deserialize)]
        struct OlderConfig {
            reminders: Older,
        }
        let older: OlderConfig = toml::from_str("[reminders]\nasked_days = 3\n[reminders.date-asked]\nhow = \"ring\"\n").unwrap();
        assert_eq!(older.reminders.asked_days, 3);
    }

    /// Every kind of reminder of Sioul's own is an instance of a declared
    /// preset (design §8: one declaration each), those kept by their modules
    /// too; another program's alarm is none, and an older Sioul's day before
    /// is no longer made.
    #[test]
    fn every_kind_of_reminder_names_a_declared_preset() {
        use crate::reminders::{Kind, Reminder};
        let kinds = [Kind::Before, Kind::Asked, Kind::Wait, Kind::Payment, Kind::Paper, Kind::Contract, Kind::Money, Kind::WorkOver, Kind::Threshold, Kind::Coming, Kind::Declaration, Kind::Conflict, Kind::Letter];
        for kind in kinds {
            let id = Reminder { kind, ..Default::default() }.preset().unwrap_or_else(|| panic!("{kind:?} names a preset"));
            assert!(find(id).is_some(), "{id} is declared");
        }
        assert_eq!(Reminder { kind: Kind::Alarm, ..Default::default() }.preset(), None);
        // The Porch's rows are shown and settled by the Porch's words: no switch to turn off.
        for id in ["payments-coming", "declarations", "letter-deadline", "conflict-said"] {
            let p = find(id).unwrap();
            assert!(p.how == How::Show && p.fixed, "{id}");
        }
        // A threshold to do stays: its instance's own how is kept (`reminders::by_presets`).
        let stays = Reminder { kind: Kind::Threshold, how: How::Stay, ..Default::default() };
        assert_eq!(crate::reminders::by_presets(vec![stays], &Config::default())[0].how, How::Stay);
    }
}
