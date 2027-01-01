// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The last day a client came to an appointment, as Sioul notes it while the
//! calendar says it (`keep::note_came`): `data/clients/<id>/came.toml`, one
//! key, `day`. A file of its own beside the record, so that what Sioul writes
//! by itself never takes the place of the record's earlier versions, which are
//! the person's, nor meets another device's change of the record.
//!
//! It only goes forward, and **a day to come is none**: one written while a
//! clock was ahead is read by nobody, and the next real day takes its place.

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

/// The day noted for client `id`, by `today`; none noted, or one to come: None.
pub fn read(door: &dyn Door, id: &str, today: Date) -> Result<Option<Date>, Error> {
    let Some((text, _)) = door.read_text(&path(id))? else { return Ok(None) };
    let day = said(&text).ok_or_else(|| Error::Damaged(path(id)))?;
    Ok(Some(day).filter(|d| *d <= today))
}

/// `day` noted for client `id`, over an earlier one or one to come alone;
/// never over a file that does not read. Whether it was written.
pub(super) fn note(door: &dyn Door, id: &str, day: Date) -> Result<bool, Error> {
    let (path, now) = (path(id), begun_somewhere());
    door.update(&path, &mut |there| {
        if let Some(there) = there {
            let noted = std::str::from_utf8(there).ok().and_then(said).ok_or_else(|| Error::Damaged(path.clone()))?;
            if noted >= day && noted <= now {
                return Ok(None);
            }
        }
        Ok(Some(format!("day = \"{day}\"\n").into_bytes()))
    })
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
        format!("day = \"{day}\"\n")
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

    /// A day to come is read as none and written over; a file that does not read is neither.
    #[test]
    fn a_day_to_come_is_none() {
        let door = Memory::new();
        let today = jiff::Zoned::now().date();
        let (before, ahead) = (today.yesterday().unwrap(), today.checked_add(jiff::Span::new().years(10)).unwrap());
        assert_eq!(read(&door, "c-1", today), Ok(None));
        assert_eq!(note(&door, "c-1", ahead), Ok(true));
        assert_eq!(read(&door, "c-1", today), Ok(None));
        assert_eq!(note(&door, "c-1", before), Ok(true));
        assert_eq!(read(&door, "c-1", today), Ok(Some(before)));
        assert_eq!(note(&door, "c-1", before.yesterday().unwrap()), Ok(false), "it only goes forward");
        assert_eq!(read(&door, "c-1", today), Ok(Some(before)));
        door.write(&path("c-2"), b"day = ", Expect::Any).unwrap();
        assert!(matches!(read(&door, "c-2", today), Err(Error::Damaged(_))));
        assert!(matches!(note(&door, "c-2", before), Err(Error::Damaged(_))));
        assert_eq!(door.read(&path("c-2")).unwrap().unwrap().bytes, b"day = ");
    }
}
