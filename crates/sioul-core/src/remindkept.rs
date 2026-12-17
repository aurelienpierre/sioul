// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The reminders other modules keep, read in place (docs/reminders.md,
//! "Reminders their modules keep"): the books' thresholds, the conflicts
//! someone else's change made, and the Porch's dated rows (payments coming,
//! declarations to make, letters with a deadline).
//!
//! Each module keeps computing and showing its own as before, with its own
//! memory of what was said: the invoices' life (`[[told]]`) for a threshold
//! told, the Porch's words (Dismiss, Done) for a row. This module answers
//! "which instances, due when" for each through the reminders' model, so
//! that the agents list them with every other reminder, and reads those
//! memories as the instance's `kept` standing. Nothing here writes.

use crate::agenda::Occurrence;
use crate::books::{self, porch, thresholds};
use crate::config::Config;
use crate::i18n::Translator;
use crate::notices::{State as Said, States};
use crate::overlaps::{Notices as Conflicts, Overlap, SetAside};
use crate::reminders::{How, Kind, Reminder, Standing};
use jiff::Zoned;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use std::collections::BTreeSet;

/// How far ahead the conflicts are looked for: the agenda's two weeks.
const CONFLICT_DAYS: i64 = 14;

/// How far ahead the Porch's Money looks (docs/porch.md, "Money").
pub const MONEY_DAYS: u32 = 14;

/// The start of `day` in `zone`, Unix seconds.
fn start_of(day: Date, zone: &TimeZone) -> i64 {
    day.to_zoned(zone.clone()).map(|z| z.timestamp().as_second()).unwrap_or(0)
}

/// The start of the day after `day`.
fn end_of(day: Date, zone: &TimeZone) -> i64 {
    start_of(day.tomorrow().unwrap_or(day), zone)
}

/// Whether the Porch's words settled a row: dismissed or done on any device.
fn settled(states: &States, id: &str) -> bool {
    states.of(id, Said::default()).mark.settled()
}

/// What the Porch's words say of a row, as a reminder's kept standing.
fn porch_kept(states: &States, id: &str) -> Option<Standing> {
    settled(states, id).then_some(Standing::Done)
}

/// The books' thresholds (`thresholds::of_now`) as reminders: each step not
/// settled by a change of tax scheme (over then, so not listed), due on its
/// day, worth its year; to do (`Stay`) when a higher threshold is crossed,
/// else told once (`Tell`); told when the invoices' life says so on any
/// device (`told`). About the budgets, as its notice is.
pub fn thresholds(notices: Vec<thresholds::Notice>, told: &BTreeSet<String>, settings: &books::Settings, zone: &TimeZone) -> Vec<Reminder> {
    notices
        .into_iter()
        .filter(|n| !thresholds::settled(settings, n))
        .map(|n| {
            let next_year = Date::new(n.day.year() + 1, 1, 1).unwrap_or(n.day);
            Reminder {
                key: format!("threshold:{}", n.key),
                kind: Kind::Threshold,
                at: start_of(n.day, zone),
                until: start_of(next_year, zone),
                target: crate::notice::address::keyed("sioul:budget/", &n.key),
                work: true,
                how: if n.actionable { How::Stay } else { How::Tell },
                kept: told.contains(&n.key).then_some(Standing::Told),
                title: n.title,
                body: n.body,
                ..Default::default()
            }
        })
        .collect()
}

/// The payments coming (`due::coming`) as reminders shown on the Porch's
/// Money: each from two weeks before its day (one not seen, from when it
/// was expected) until its day ends, or today's for one already past;
/// about its movement; done once the Porch's words settle it.
pub fn coming(list: Vec<crate::due::Coming>, today: Date, states: &States, zone: &TimeZone, tr: &Translator) -> Vec<Reminder> {
    list.into_iter()
        .map(|c| {
            let key = crate::notices::money_id(&c.address);
            let (who, what, amount) = crate::due::words(&c, tr);
            let from = c.day.checked_sub(jiff::Span::new().days(i64::from(MONEY_DAYS))).unwrap_or(c.day);
            Reminder {
                kind: Kind::Coming,
                at: start_of(from, zone),
                until: end_of(c.day.max(today), zone),
                title: who,
                body: format!("{what} · {amount}"),
                target: c.address.clone(),
                work: c.area == crate::areas::Area::WORK,
                how: How::Show,
                kept: porch_kept(states, &key),
                key,
                ..Default::default()
            }
        })
        .collect()
}

/// The books' declarations and DES to make (`books::porch::items`) as
/// reminders shown on the Porch's Money, work's: each from the day it
/// opens until two months past its day; done once the Porch's words settle
/// it (one said "Declared" is not among the items at all).
pub fn declarations(items: Vec<porch::Item>, states: &States, zone: &TimeZone) -> Vec<Reminder> {
    items
        .into_iter()
        .map(|item| {
            let last = item.due.checked_add(jiff::Span::new().days(porch::AFTER_DAYS)).unwrap_or(item.due);
            Reminder {
                kind: Kind::Declaration,
                at: start_of(item.opens, zone),
                until: end_of(last, zone),
                title: item.who,
                body: [item.what, item.amount].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
                target: "sioul:budget/".into(),
                work: true,
                how: How::Show,
                kept: porch_kept(states, &item.id),
                key: item.id,
                ..Default::default()
            }
        })
        .collect()
}

/// The conflicts someone else's change made (`overlaps::Notices`: due, or
/// said already) as reminders shown on the Porch's Agenda: each from when
/// it was found until both its events are over; about its first event, its
/// words naming the second (`names`, for the agents' access); told once
/// said, done once the Porch's words settle it; none set aside. A long
/// event's "during" row is not among them.
pub fn conflicts(found: &[Overlap], said: &Conflicts, aside: &SetAside, states: &States, now: i64, tr: &Translator) -> Vec<Reminder> {
    found
        .iter()
        .filter(|o| o.first.end.max(o.second.end) > now && !aside.holds(o))
        .filter_map(|o| {
            let (at, told) = match (said.said.get(&o.key), said.due.get(&o.key)) {
                (Some(at), _) => (*at, true),
                (None, Some(at)) => (*at, false),
                (None, None) => return None,
            };
            let key = crate::notices::agenda_id(&o.key);
            let title = |e: &Occurrence| Some(e.summary.trim()).filter(|t| !t.is_empty()).map_or_else(|| tr.text("agenda-untitled", None), str::to_string);
            let mut args = crate::i18n::args();
            args.set("title", title(&o.second));
            args.set("whose", "none");
            args.set("why", if o.tentative { "tentative" } else { "none" });
            let body = if o.at_once() {
                tr.text("conflict-same-time", Some(&args))
            } else {
                args.set("gap", o.gap);
                args.set("needed", o.needed);
                args.set("source", o.source.clone());
                tr.text("conflict-tight", Some(&args))
            };
            let kept = porch_kept(states, &key).or(told.then_some(Standing::Told));
            Some(Reminder {
                kind: Kind::Conflict,
                at,
                until: o.first.end.max(o.second.end),
                title: title(&o.first),
                body,
                target: o.first.key.clone(),
                work: o.first.work || o.second.work,
                starts: Some(o.first.start),
                names: Some(crate::links::event_uri(&o.second.uid)),
                event: Some(crate::links::event_uri(&o.first.uid)),
                how: How::Show,
                kept,
                key,
                ..Default::default()
            })
        })
        .collect()
}

/// The paper letters waiting on the Porch with a deadline as reminders
/// shown on the Porch's Letters: each from the day it came until its
/// deadline ends; about the letter; done once the Porch's words settle it
/// (one done with is not waiting at all).
pub fn letters(list: &[crate::letters::Letter], states: &States, zone: &TimeZone, tr: &Translator) -> Vec<Reminder> {
    list.iter()
        .filter(|l| l.waits_on_porch())
        .filter_map(|l| {
            let deadline = l.reading.deadline?;
            let key = crate::notices::letter_id(&l.id);
            let mut args = crate::i18n::args();
            args.set("date", tr.day_short(deadline));
            args.set("why", l.reading.why.clone());
            Some(Reminder {
                kind: Kind::Letter,
                at: start_of(l.received.unwrap_or(deadline).min(deadline), zone),
                until: end_of(deadline, zone),
                title: l.reading.sender.clone(),
                // Its reason when the letter gave one; else its day alone.
                body: if l.reading.why.trim().is_empty() { tr.day_short(deadline) } else { tr.text("letter-deadline", Some(&args)) },
                target: crate::links::letter_uri(&l.id),
                how: How::Show,
                kept: porch_kept(states, &key),
                key,
                ..Default::default()
            })
        })
        .collect()
}

/// Every reminder its own module keeps, read from the files now: what
/// `reminders::gather_listed` adds for the agents. Reads only.
pub fn listed(config: &Config, tr: &Translator, now: &Zoned) -> Vec<Reminder> {
    let zone = now.time_zone();
    let today = now.date();
    let stamp = now.timestamp().as_second();
    let states = States::read(&crate::notices::folder());
    let loaded = books::load(config, &crate::invoice::folder(), today);
    let mut out = thresholds(thresholds::of_now(&loaded, today, tr), &loaded.told, &loaded.settings, zone);
    out.extend(declarations(porch::items(&loaded, today, tr), &states, zone));
    out.extend(coming(crate::due::coming(today, MONEY_DAYS), today, &states, zone, tr));
    let pass = crate::files::Pass::new();
    let events = crate::agenda::occurrences_in(stamp - 86_400, stamp + CONFLICT_DAYS * 86_400, &pass);
    let found = crate::overlaps::conflicts(&events, config.agenda.between(), &crate::agendas::Matrix::current());
    let said = Conflicts::load(&Conflicts::default_path());
    let aside = SetAside::load(&SetAside::default_path());
    out.extend(conflicts(&found, &said, &aside, &states, stamp, tr));
    if let Some(kept) = crate::letters::Letters::of(config.places().as_ref(), None) {
        out.extend(letters(&kept.list, &states, zone, tr));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::books::thresholds::{Notice, Settle, Step};

    fn zone() -> TimeZone {
        TimeZone::get("Europe/Paris").unwrap()
    }

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn notice(key: &str, actionable: bool, settle: Settle, on: &str) -> Notice {
        Notice { key: key.into(), also: Vec::new(), step: if actionable { Step::Higher } else { Step::Near }, actionable, settle, title: "A threshold".into(), body: String::new(), day: day(on) }
    }

    /// A Porch's word folder with one word said of `id`.
    fn porch_said(id: &str, mark: crate::notices::Mark) -> (std::path::PathBuf, States) {
        let folder = std::env::temp_dir().join(format!("sioul-remindkept-{}-{}", std::process::id(), crate::notices::digest(id)));
        let _ = std::fs::remove_dir_all(&folder);
        crate::notices::say(&folder, "desk", &[id.to_string()], mark, 1_000).unwrap();
        let states = States::read(&folder);
        (folder, states)
    }

    /// A threshold's step is an instance of `books-thresholds`, told once the
    /// invoices' life says so on any device, staying when it is to do, and
    /// gone (over) once the tax scheme settles it.
    #[test]
    fn a_threshold_is_an_instance_its_memory_says_told() {
        let settings = books::Settings::of(&crate::config::InvoiceSettings::default(), None);
        let told = BTreeSet::from(["franchise:2026:near".to_string()]);
        let list = thresholds(vec![notice("franchise:2026:near", false, Settle::Nothing, "2026-09-14"), notice("franchise:2026:higher", true, Settle::Nothing, "2026-11-02")], &told, &settings, &zone());
        assert_eq!(list.iter().map(|r| (r.key.as_str(), r.kind, r.how, r.kept, r.preset())).collect::<Vec<_>>(), [("threshold:franchise:2026:near", Kind::Threshold, How::Tell, Some(Standing::Told), Some("books-thresholds")), ("threshold:franchise:2026:higher", Kind::Threshold, How::Stay, None, Some("books-thresholds"))]);
        assert_eq!((list[0].at, list[0].until), (start_of(day("2026-09-14"), &zone()), start_of(day("2027-01-01"), &zone())));
        assert!(list.iter().all(|r| r.kind.by_module() && r.target.starts_with("sioul:budget/")));
        let said = crate::remindlog::Said::default();
        assert_eq!(list[0].status(&said, false, list[0].at + 60), Standing::Told, "the invoices' life said it told");
        assert_eq!(list[1].status(&said, false, list[1].at + 60), Standing::Due);
        // Settled by the tax scheme (VAT from that day): over, so not listed.
        let vat = crate::config::InvoiceSettings { tax: vec![crate::config::TaxSetting { from: "2026-11-01".into(), scheme: "liable".into(), mention: String::new() }], ..Default::default() };
        let liable = books::Settings::of(&vat, None);
        let higher = notice("franchise:2026:higher", true, Settle::Scheme(day("2026-11-02")), "2026-11-02");
        assert!(thresholds::settled(&liable, &higher), "the fixture settles it");
        assert!(thresholds(vec![higher], &BTreeSet::new(), &liable, &zone()).is_empty(), "settled: not listed");
    }

    /// A payment coming is shown two weeks ahead until its day, by the
    /// Porch's id, never told by the reminders' minute; done once the
    /// Porch's words settle it on any device.
    #[test]
    fn a_payment_coming_is_a_row_the_porch_s_words_settle() {
        let tr = Translator::new("en");
        let c = crate::due::Coming { day: day("2026-12-20"), label: "Linden Housing".into(), amount_cents: -62_000, currency: "EUR".into(), about: false, budget: Some("Home".into()), area: crate::areas::Area::ADMIN, state: crate::movements::State::Planned, address: "sioul:movement/rent".into() };
        let id = crate::notices::money_id("sioul:movement/rent");
        let list = coming(vec![c.clone()], day("2026-12-17"), &States::default(), &zone(), &tr);
        assert_eq!((list[0].key.as_str(), list[0].kind, list[0].how, list[0].preset(), list[0].work), (id.as_str(), Kind::Coming, How::Show, Some("payments-coming"), false));
        assert_eq!((list[0].at, list[0].until), (start_of(day("2026-12-06"), &zone()), start_of(day("2026-12-21"), &zone())));
        assert_eq!(list[0].title, "Linden Housing");
        assert!(list[0].body.contains("Planned · Home"), "{}", list[0].body);
        let dir = std::env::temp_dir().join(format!("sioul-remindkept-due-{}", std::process::id()));
        let holds = crate::reminders::Holds::usual(crate::reminders::Wait::Nothing);
        assert!(crate::reminders::due(list.clone(), &dir, &crate::remindlog::Said::default(), list[0].at + 60, &holds).is_empty(), "shown, never told");
        let (folder, states) = porch_said(&id, crate::notices::Mark::Dismissed);
        let done = coming(vec![c], day("2026-12-17"), &states, &zone(), &tr);
        assert_eq!(done[0].status(&crate::remindlog::Said::default(), false, done[0].at + 60), Standing::Done);
        let _ = std::fs::remove_dir_all(&folder);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A declaration to make is shown from the day it opens until two months
    /// past its day, by the Porch's id, work's.
    #[test]
    fn a_declaration_is_shown_from_its_opening_to_two_months_past_its_day() {
        let item = porch::Item { id: "money:books/declaration/2026-Q3".into(), opens: day("2026-10-01"), due: day("2026-11-02"), who: "Declaration".into(), what: "Q3".into(), amount: "€1,200".into(), note: String::new(), anchor: day("2026-07-01") };
        let list = declarations(vec![item], &States::default(), &zone());
        assert_eq!((list[0].key.as_str(), list[0].kind, list[0].preset(), list[0].work, list[0].how), ("money:books/declaration/2026-Q3", Kind::Declaration, Some("declarations"), true, How::Show));
        assert_eq!((list[0].at, list[0].until), (start_of(day("2026-10-01"), &zone()), start_of(day("2027-01-02"), &zone())));
        assert_eq!(list[0].body, "Q3 · €1,200");
    }

    fn event(uid: &str, start: i64, end: i64) -> Occurrence {
        Occurrence { uid: uid.into(), key: format!("{uid}.ics"), summary: uid.into(), start, end, ..Occurrence::default() }
    }

    /// A conflict is a reminder only once someone else's change made it:
    /// due from when found, told once said, done once the Porch's words
    /// settle it; about its first event, naming the second; gone once both
    /// events are over or it is set aside.
    #[test]
    fn a_conflict_is_listed_only_once_someone_else_s_change_made_it() {
        let tr = Translator::new("en");
        let found = crate::overlaps::overlaps(&[event("dentist", 10_000, 13_600), event("meeting", 12_000, 15_600)], 0);
        assert_eq!(found.len(), 1);
        let key = found[0].key.clone();
        let mut said = Conflicts::default();
        let none = conflicts(&found, &said, &SetAside::default(), &States::default(), 5_000, &tr);
        assert!(none.is_empty(), "nobody else's change: not said");
        said.due.insert(key.clone(), 4_000);
        let list = conflicts(&found, &said, &SetAside::default(), &States::default(), 5_000, &tr);
        let id = crate::notices::agenda_id(&key);
        assert_eq!((list[0].key.as_str(), list[0].kind, list[0].at, list[0].until, list[0].preset()), (id.as_str(), Kind::Conflict, 4_000, 15_600, Some("conflict-said")));
        assert_eq!((list[0].target.as_str(), list[0].names.as_deref(), list[0].kept), ("dentist.ics", Some("sioul:event/meeting"), None));
        said.said_now(&key, 4_500);
        assert_eq!(conflicts(&found, &said, &SetAside::default(), &States::default(), 5_000, &tr)[0].kept, Some(Standing::Told));
        let (folder, states) = porch_said(&id, crate::notices::Mark::Done);
        assert_eq!(conflicts(&found, &said, &SetAside::default(), &states, 5_000, &tr)[0].kept, Some(Standing::Done));
        assert!(conflicts(&found, &said, &SetAside::default(), &states, 16_000, &tr).is_empty(), "both over");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A letter waiting with a deadline is shown from the day it came until
    /// its deadline ends; one without a deadline, or done with, is none.
    #[test]
    fn a_letter_with_a_deadline_is_shown_until_its_deadline() {
        let tr = Translator::new("en");
        let reading = crate::letters::Reading { sender: "Tax office".into(), why: "your answer".into(), deadline: Some(day("2026-12-30")), ..Default::default() };
        let waiting = crate::letters::Letter { id: "tax-1".into(), status: "new".into(), received: Some(day("2026-12-10")), reading: reading.clone(), ..Default::default() };
        let undated = crate::letters::Letter { id: "tax-2".into(), status: "new".into(), reading: crate::letters::Reading { deadline: None, ..reading.clone() }, ..Default::default() };
        let done = crate::letters::Letter { id: "tax-3".into(), status: "done".into(), reading, ..Default::default() };
        let list = letters(&[waiting, undated, done], &States::default(), &zone(), &tr);
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].key.as_str(), list[0].kind, list[0].target.as_str(), list[0].preset()), (crate::notices::letter_id("tax-1").as_str(), Kind::Letter, "sioul:letter/tax-1", Some("letter-deadline")));
        assert_eq!((list[0].at, list[0].until), (start_of(day("2026-12-10"), &zone()), start_of(day("2026-12-31"), &zone())));
        assert_eq!(list[0].title, "Tax office");
    }
}
