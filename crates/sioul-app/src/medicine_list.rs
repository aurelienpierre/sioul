// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The names of medicines in the window (`sioul_core::medicine_list`,
//! docs/supplies.md, "A box's name"): what the official list says of a box
//! just read, its source and its day always beside it, and the list renewed
//! once a month by itself, quietly.

use crate::backend::{load_config, say, tr};
use sioul_core::medicine_list::{self as list, Edition, Named};

/// What the list says of a box no supply has, in words (`BoxWhich.qml`).
#[derive(Debug, Default, PartialEq, serde::Serialize)]
pub(crate) struct Listed {
    /// The medicine's name, proposed where its name is typed; "" when the list does not have it.
    pub(crate) name: String,
    /// The name, and how many the box holds when its label says it.
    line: String,
    /// Where it comes from and the day the list was read; or that the list does not have it.
    credit: String,
}

/// The box with this code as the list has it; none for a code that is no French medicine's.
pub(crate) fn listed(gtin: &str) -> Option<Listed> {
    let (named, edition) = list::find(&list::path(), gtin)?;
    Some(words(named.as_ref(), edition))
}

fn words(named: Option<&Named>, edition: Edition) -> Listed {
    let said = |id: &str| say(id, &[("source", list::SOURCE.to_string()), ("day", crate::supplies::day_words(&edition.day.to_string()))]);
    let Some(named) = named else { return Listed { credit: said("supplies-list-absent"), ..Listed::default() } };
    let (name, units) = (named.whole(), named.units_words());
    let line = if units.is_empty() { name.clone() } else { say("supplies-list-units", &[("name", name.clone()), ("units", units)]) };
    Listed { name, line, credit: said("supplies-list-credit") }
}

/// The list in use, in words, for Health ⚙: its source, its day, how many boxes it names.
pub(crate) fn in_use() -> String {
    let Some(edition) = list::edition(&list::path()) else { return String::new() };
    say("medicine-list-day", &[("source", list::SOURCE.to_string()), ("day", crate::supplies::day_words(&edition.day.to_string())), ("boxes", sioul_core::supplies::Qty::whole(i64::try_from(edition.boxes).unwrap_or(0)).shown(tr()))])
}

/// Whether the list may be fetched on the network this device is on now: on
/// a phone, only one Android says is not metered; on a computer, as the
/// large downloads' choice says (`[spam] train_network`).
fn network_allows(config: &sioul_core::config::Config) -> bool {
    if cfg!(target_os = "android") { crate::spam::phone_power().metered == Some(false) } else { config.spam.downloads_on(sioul_sync::power::kept_power().and_then(|p| p.metered)) }
}

/// The window's minute, off its thread: a newer list asked for when the one
/// in use is a month old, Health and the list's switch are on and the network
/// allows. A failure is quiet: the list there is stays, and the next try is days away.
pub(crate) fn step() {
    let (path, today) = (list::path(), sioul_core::zone::now().date());
    if crate::backend::offline() || list::waits(&path, today) {
        return;
    }
    let config = load_config();
    if config.unread || !config.medicines_renewed() || !sioul_core::features::on(&config, sioul_core::features::Feature::Health) || !network_allows(&config) || !list::take_turn(&path, today) {
        return;
    }
    if let Err(e) = sioul_sync::medicine_list::renew(config.medicines_address(), &path, today) {
        eprintln!("sioul: the medicines' list stays as it is: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A name never stands without its source and its day, and a box the list does not have says so.
    #[test]
    fn a_name_says_where_it_comes_from() {
        let edition = Edition { day: "2027-01-02".parse().unwrap(), boxes: 20_000 };
        let named = Named { name: "EXEMPLINE 500 mg, comprimé".into(), label: "plaquette(s) PVC de 30 comprimé(s)".into(), ..Named::default() };
        let said = words(Some(&named), edition);
        assert_eq!(said.name, "EXEMPLINE 500 mg, comprimé");
        assert!(said.line.starts_with(&said.name) && said.line.contains("30 comprimés") && said.credit.contains(list::SOURCE) && said.credit.contains("2027"), "{said:?}");
        let uncounted = words(Some(&Named { label: "1 flacon(s) en verre de 150 ml".into(), ..named }), edition);
        assert_eq!(uncounted.line, uncounted.name);
        let absent = words(None, edition);
        assert!(absent.name.is_empty() && absent.line.is_empty() && absent.credit.contains("2027"), "{absent:?}");
    }
}
