// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The last day a client came to an appointment, as Sioul notes it while the
//! calendar says it (`keep::note_came`): `data/clients/<id>/came.toml`: `day`,
//! `of`, the appointment that says it, `before`, the day another one said
//! until then, and `before_of`, that one. A file of its own beside the record,
//! so that what Sioul writes by itself never takes the place of the record's
//! earlier versions, which are the person's, nor meets another device's change
//! of the record.
//!
//! It only goes forward, and **a day to come is none**: one written while a
//! clock was ahead is read by nobody, and the next real day takes its place.
//! Only an appointment untied from the client takes its day out (`let_go`);
//! one deleted, or that the calendar no longer holds, leaves it.

use super::door::Door;
use super::{Error, record};
use jiff::civil::Date;

/// The file's name in a client's folder.
pub const NAME: &str = "came.toml";

/// Where the last day client `id` came is noted.
pub fn path(id: &str) -> String {
    format!("{}/{NAME}", record::folder(id))
}

/// The day it is now where the day begins first (UTC+14): a day after it has
/// begun nowhere. Two devices in two zones, one of them already tomorrow,
/// neither take a real day out.
fn begun_somewhere() -> Date {
    (jiff::Timestamp::now() + jiff::SignedDuration::from_hours(14)).to_zoned(jiff::tz::TimeZone::UTC).date()
}

/// The day a file says; None when it does not read.
fn said(text: &str) -> Option<Date> {
    toml::from_str::<toml::Table>(text).ok()?.get("day")?.as_str()?.trim().parse().ok()
}

/// What a file says under `key`; "" none.
fn word(text: &str, key: &str) -> String {
    toml::from_str::<toml::Table>(text).ok().and_then(|table| Some(table.get(key)?.as_str()?.trim().to_string())).unwrap_or_default()
}

/// The day noted for client `id`, by `today`; none noted, or one to come: None.
pub fn read(door: &dyn Door, id: &str, today: Date) -> Result<Option<Date>, Error> {
    let Some((text, _)) = door.read_text(&path(id))? else { return Ok(None) };
    let day = said(&text).ok_or_else(|| Error::Damaged(path(id)))?;
    Ok(Some(day).filter(|d| *d <= today))
}

/// `day`, said by the appointment `of`, noted for client `id`, over an earlier one or one to come
/// alone; also over a file that does not read, which Sioul wrote by itself and the calendar says
/// again. Whether it was written.
pub(super) fn note(door: &dyn Door, id: &str, day: Date, of: &str) -> Result<bool, Error> {
    let now = begun_somewhere();
    door.update(&path(id), &mut |there| {
        let there = there.and_then(|there| std::str::from_utf8(there).ok()).unwrap_or_default();
        let noted = said(there).filter(|noted| *noted <= now);
        if noted.is_some_and(|noted| noted >= day) {
            return Ok(None);
        }
        // What to go back to once this appointment is untied.
        let (before, before_of) = if word(there, "of") == of { (word(there, "before"), word(there, "before_of")) } else { (noted.map(|day| day.to_string()).unwrap_or_default(), word(there, "of")) };
        Ok(Some(file(&day.to_string(), of, &before, &before_of).into_bytes()))
    })
}

/// The file's text: a day and the appointment that says it, and the same of before it; "" none.
fn file(day: &str, of: &str, before: &str, before_of: &str) -> String {
    let mut file = toml::Table::from_iter([("day".to_string(), day.into())]);
    let before_of = if before.parse::<Date>().is_ok() { before_of } else { "" };
    let before = if before.parse::<Date>().is_ok() { before } else { "" };
    for (key, said) in [("of", of), ("before", before), ("before_of", before_of)] {
        if !said.is_empty() {
            file.insert(key.into(), said.into());
        }
    }
    file.to_string()
}

/// The appointment `of` untied from client `id`: the day it says goes, and the one noted before it
/// comes back, or goes too when it was that one's; a day another appointment said stays. Whether
/// one went.
pub(super) fn let_go(door: &dyn Door, id: &str, of: &str) -> Result<bool, Error> {
    let Some((text, generation)) = door.read_text(&path(id))? else { return Ok(false) };
    let write = |text: String| door.write(&path(id), text.as_bytes(), super::door::Expect::Generation(generation)).map(|_| true);
    let (before, before_of) = (word(&text, "before"), word(&text, "before_of"));
    if of.is_empty() || ![word(&text, "of"), before_of.clone()].iter().any(|said| said == of) {
        return Ok(false);
    }
    if word(&text, "of") != of {
        return write(file(&word(&text, "day"), &word(&text, "of"), "", ""));
    }
    if before.parse::<Date>().is_ok() { write(file(&before, &before_of, "", "")) } else { door.remove(&path(id)) }
}

/// The appointment `event` untied from the contact card `card`: as `let_go`, for the clients that
/// card is of, and those they were joined into.
pub fn untied_from_card(door: &dyn Door, event: &str, card: &str) -> Result<bool, Error> {
    let Some(card) = super::ties::card_key(card) else { return Ok(false) };
    let mut gone = false;
    for c in record::every(door)?.items.iter().filter(|c| c.cards.iter().any(|held| super::ties::card_key(held).as_ref() == Some(&card))) {
        for id in [&c.id, &c.joined].into_iter().filter(|id| !id.is_empty()) {
            gone |= let_go(door, id, event)?;
        }
    }
    Ok(gone)
}

/// Two devices' files in one: the later of the two days that are not to come,
/// the same whichever comes first. None when one does not read.
pub(super) fn merged(mine: &str, theirs: &str) -> Option<String> {
    let now = begun_somewhere();
    let rank = |text: &str| said(text).map(|day| (day <= now, if day <= now { day } else { Date::MIN }, text.to_string()));
    Some(rank(mine)?.max(rank(theirs)?).2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clients::door::{Expect, Memory};

    fn file(day: Date) -> String {
        super::file(&day.to_string(), "", "", "")
    }

    /// The later of two days, whichever version says it; one written by a clock ahead is none.
    #[test]
    fn two_devices_days_are_one() {
        let today = jiff::Zoned::now().date();
        let (before, ahead) = (today.yesterday().unwrap(), today.checked_add(jiff::Span::new().years(10)).unwrap());
        for (one, other, stands) in [(before, today, today), (ahead, before, before)] {
            assert_eq!(merged(&file(one), &file(other)), Some(file(stands)));
            assert_eq!(merged(&file(other), &file(one)), Some(file(stands)));
        }
        let later = ahead.tomorrow().unwrap();
        assert_eq!(merged(&file(ahead), &file(later)), merged(&file(later), &file(ahead)), "both ahead: the same on each device");
        assert_eq!(merged("day = 3", &file(today)), None);
    }

    /// A day to come is read as none and written over; a file that does not read is no day, and the
    /// calendar's day is written over it.
    #[test]
    fn a_day_to_come_is_none() {
        let door = Memory::new();
        let today = jiff::Zoned::now().date();
        let (before, ahead) = (today.yesterday().unwrap(), today.checked_add(jiff::Span::new().years(10)).unwrap());
        assert_eq!(read(&door, "c-1", today), Ok(None));
        assert_eq!(note(&door, "c-1", ahead, "sioul:event/e"), Ok(true));
        assert_eq!(read(&door, "c-1", today), Ok(None));
        assert_eq!(note(&door, "c-1", before, "sioul:event/e"), Ok(true));
        assert_eq!(read(&door, "c-1", today), Ok(Some(before)));
        assert_eq!(note(&door, "c-1", before.yesterday().unwrap(), "sioul:event/e"), Ok(false), "it only goes forward");
        assert_eq!(read(&door, "c-1", today), Ok(Some(before)));
        door.write(&path("c-2"), b"day = ", Expect::Any).unwrap();
        assert!(matches!(read(&door, "c-2", today), Err(Error::Damaged(_))));
        assert_eq!(note(&door, "c-2", before, "sioul:event/e"), Ok(true));
        assert_eq!(read(&door, "c-2", today), Ok(Some(before)));
    }

    /// An appointment untied takes its day out, and the one of before comes back; another's stays.
    #[test]
    fn an_appointment_untied_takes_its_day_out() {
        let door = Memory::new();
        let today = jiff::Zoned::now().date();
        let days: Vec<Date> = (1..=3).map(|n| today.checked_sub(jiff::Span::new().days(n)).unwrap()).collect();
        assert_eq!(note(&door, "c-1", days[2], "sioul:event/one"), Ok(true));
        assert_eq!(note(&door, "c-1", days[1], "sioul:event/two"), Ok(true));
        // The same one again, on a later day: what was before it stays what it was.
        assert_eq!(note(&door, "c-1", days[0], "sioul:event/two"), Ok(true));
        assert_eq!(let_go(&door, "c-1", "sioul:event/other"), Ok(false));
        assert_eq!(read(&door, "c-1", today), Ok(Some(days[0])));
        assert_eq!(let_go(&door, "c-1", "sioul:event/two"), Ok(true));
        assert_eq!(read(&door, "c-1", today), Ok(Some(days[2])));
        // The one of before untied too: none is left.
        assert_eq!(let_go(&door, "c-1", "sioul:event/one"), Ok(true));
        assert_eq!(read(&door, "c-1", today), Ok(None));
        // In the other order: the day of before goes first, and never comes back.
        assert_eq!(note(&door, "c-3", days[2], "sioul:event/one"), Ok(true));
        assert_eq!(note(&door, "c-3", days[1], "sioul:event/two"), Ok(true));
        assert_eq!(let_go(&door, "c-3", "sioul:event/one"), Ok(true));
        assert_eq!(read(&door, "c-3", today), Ok(Some(days[1])));
        assert_eq!(let_go(&door, "c-3", "sioul:event/two"), Ok(true));
        assert_eq!(read(&door, "c-3", today), Ok(None));
        // Which one said it is not known (an earlier file): it stays.
        door.write(&path("c-4"), file(days[2]).as_bytes(), Expect::Any).unwrap();
        assert_eq!(let_go(&door, "c-4", "sioul:event/one"), Ok(false));
        assert_eq!(note(&door, "c-2", days[0], "sioul:event/two"), Ok(true));
        assert_eq!(let_go(&door, "c-2", "sioul:event/two"), Ok(true));
        assert_eq!(read(&door, "c-2", today), Ok(None));
    }
}
