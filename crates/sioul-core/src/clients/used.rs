// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What the clients' records used of the supplies, in the stock
//! (docs/clients.md, "What a record used"; docs/supplies.md, "The movements").
//!
//! **The record is the truth** of what was used: the supplies its fields hold
//! (`file::Row::used`), and when that was last said (`file::Row::used_at`).
//! A movement of the stock is drawn from it, one for each supply of a record,
//! its id made of the two (`line_id`): said again, it takes its own place, on
//! every device, so that nothing is counted twice. Never the other way round:
//! a movement changes no record.
//!
//! The record is written first. What a stop leaves between the two writes is
//! caught up by `sweep`, which only ever goes forward: a movement said at the
//! record's own moment or later stays, so that two devices never take turns.
//!
//! A movement travels in clear with the supplies: it names the record by its
//! address, and holds no name, no words and nothing of health. Those of a
//! client erased name nothing.

use super::door::Door;
use super::file::{self, Row};
use super::record;
use super::template::{FieldType, Settings};
use super::{Error, address::Address};
use crate::supplies::{self, Kind, List, Move, Moves, Qty};
use jiff::tz::TimeZone;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Where a record's supplies are taken from: the supplies' folder and this
/// device's id in the sharing, its own file of movements.
pub struct Stock<'a> {
    pub root: &'a Path,
    pub device: &'a str,
    pub zone: &'a TimeZone,
}

/// The id of the movement of a supply a record used: the same on every device.
pub fn line_id(row: &str, supply: &str) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("used\nrecord\n{row}\n{supply}"))
}

/// Whether records can say what they used: a kind has a supply's field (one put away too: its records keep theirs).
fn says_supplies(settings: &Settings, kind: &str) -> bool {
    settings.kind.get(kind).is_some_and(|k| k.field.values().any(|f| f.kind == FieldType::Supply))
}

/// The movements so far, and the list they are of; an error while either does not read.
fn read(stock: &Stock) -> Result<(List, Moves), String> {
    let moves = supplies::read_moves(stock.root, stock.device);
    if moves.own_unreadable {
        return Err("this device's movements do not read".into());
    }
    Ok((List::load(stock.root)?, moves))
}

/// When a record used its supplies: its moment when it says an hour, else
/// when it was said, within the record's day. A moment said before, of the
/// same day, stays: a count made since keeps what it counted.
fn moment(row: &Row, said: i64, zone: &TimeZone, before: Option<i64>) -> i64 {
    let day_of = |at: i64| jiff::Timestamp::from_second(at).ok().map(|t| t.to_zoned(zone.clone()).date());
    let (day, time) = super::view::day_and_time(&row.when, zone);
    let Some(day) = day else { return before.unwrap_or(said) };
    if let (false, Some(at)) = (time.is_empty(), exact(&row.when, zone)) {
        return at;
    }
    if let Some(before) = before.filter(|at| day_of(*at) == Some(day)) {
        return before;
    }
    let end = day.tomorrow().ok().and_then(|next| next.to_zoned(zone.clone()).ok()).map_or(said, |next| next.timestamp().as_second() - 1);
    said.min(end)
}

/// A moment written with its hour.
fn exact(when: &str, zone: &TimeZone) -> Option<i64> {
    let when = when.trim();
    when.parse::<jiff::Timestamp>().ok().or_else(|| when.parse::<jiff::civil::DateTime>().ok()?.to_zoned(zone.clone()).ok().map(|z| z.timestamp())).map(|t| t.as_second())
}

/// What a record used of each supply of the list, its quantity as the stock keeps them.
fn taken(row: &Row, settings: &Settings, list: &List) -> BTreeMap<String, Qty> {
    row.used(settings.kind.get(&row.kind)).into_iter().filter(|u| list.get(&u.id).is_some()).filter_map(|u| Some((u.id, Qty::of_f64(u.quantity).filter(|q| *q > Qty::ZERO)?))).collect()
}

/// The movements that say what a record uses now, where they say otherwise:
/// `write` gives when each is said, from the one there (None: none yet), and
/// None to leave it.
fn lines_for(client: &str, row: &Row, uses: &BTreeMap<String, Qty>, last: &BTreeMap<String, Move>, zone: &TimeZone, write: impl Fn(Option<&Move>) -> Option<i64>) -> Vec<Move> {
    let uri = row.uri(client);
    // What it no longer uses: the movements that name it, whichever client it was kept with.
    let gone = last.values().filter(|m| m.kind == Kind::Used && m.id == line_id(&row.id, &m.supply) && !m.quantity.is_zero() && !uses.contains_key(&m.supply)).map(|m| (m.supply.as_str(), Qty::ZERO));
    let mut out = Vec::new();
    for (supply, quantity) in uses.iter().map(|(supply, quantity)| (supply.as_str(), *quantity)).chain(gone) {
        let id = line_id(&row.id, supply);
        let there = last.get(&id);
        let Some(at) = write(there) else { continue };
        let on = moment(row, if row.used_at > 0 { row.used_at } else { at }, zone, there.filter(|m| !m.quantity.is_zero()).map(Move::when));
        if there.is_some_and(|m| m.quantity == quantity && m.for_row == uri && (m.when() == on || quantity.is_zero())) {
            continue;
        }
        out.push(Move { id, at, on: Some(on), supply: supply.to_string(), kind: Kind::Used, quantity, for_row: uri.clone(), ..Move::default() });
    }
    out
}

/// A record written, put back or settled: the stock follows it, at once. The
/// supplies whose stock changed.
pub fn follow(stock: &Stock, settings: &Settings, client: &str, row: &Row) -> Result<Vec<String>, String> {
    // It never used any: the supplies are not even read.
    if row.used_at == 0 && row.used(settings.kind.get(&row.kind)).is_empty() {
        return Ok(Vec::new());
    }
    let (list, moves) = read(stock)?;
    let last = supplies::latest(&moves.lines);
    let now = crate::zone::now().timestamp().as_second();
    let said = if row.used_at > 0 { row.used_at } else { now };
    // The person's word now: over whatever a device whose clock is ahead said.
    let lines = lines_for(client, row, &taken(row, settings, &list), &last, stock.zone, |there| Some(there.map_or(said, |m| said.max(m.at + 1))));
    supplies::record(stock.root, stock.device, &lines, &[])?;
    Ok(lines.into_iter().map(|m| m.supply).collect())
}

/// A movement that gives back what it took: of a record taken out, naming its client alone.
fn given_back(client: &str, line: &Move, now: i64) -> Move {
    Move { at: now.max(line.at + 1), on: Some(line.when()), quantity: Qty::ZERO, for_row: super::client_uri(client), device: String::new(), ..line.clone() }
}

/// A record taken out: what it used goes back to the stock. Once it is out.
/// The supplies whose stock changed.
pub fn taken_out(stock: &Stock, client: &str, row: &str) -> Result<Vec<String>, String> {
    let (_, moves) = read(stock)?;
    let now = crate::zone::now().timestamp().as_second();
    let lines: Vec<Move> = supplies::latest(&moves.lines).values().filter(|m| m.id == line_id(row, &m.supply) && !m.quantity.is_zero()).map(|m| given_back(client, m, now)).collect();
    supplies::record(stock.root, stock.device, &lines, &[])?;
    Ok(lines.into_iter().map(|m| m.supply).collect())
}

/// The client and the record a movement names.
fn names(line: &Move) -> Option<(String, String, String)> {
    match Address::parse(&line.for_row)? {
        Address::Row { client, kind, row } => Some((client, kind, row)),
        _ => None,
    }
}

/// What a stop left between a record and its movement, caught up, and what
/// another device's clients' files brought: how many movements were written.
/// `whole`: everything the other devices sent is here; what depends on
/// something being gone waits for that. What does not read is left as it is.
pub fn sweep(stock: &Stock, door: &dyn Door, settings: &Settings, whole: bool) -> Result<usize, String> {
    // The movements before the records: one written meanwhile is seen with its record, or not at all.
    let (list, moves) = read(stock)?;
    let last = supplies::latest(&moves.lines);
    let kinds: Vec<&String> = settings.kind.keys().filter(|k| says_supplies(settings, k)).collect();
    if kinds.is_empty() && !last.values().any(|m| !m.for_row.is_empty()) {
        return Ok(0);
    }
    let said = |e: Error| e.to_string();
    let erased: BTreeSet<String> = super::keep::erased(door).map_err(said)?.into_iter().collect();
    let now = crate::zone::now().timestamp().as_second();
    let mut lines = Vec::new();
    for client in record::ids(door).map_err(said)? {
        for kind in &kinds {
            let Ok(rows) = file::rows_of_kind(door, &client, kind) else { continue };
            for row in rows.items.iter().filter(|r| !r.read_only(settings)) {
                lines.extend(lines_for(&client, row, &taken(row, settings, &list), &last, stock.zone, |there| match there {
                    None => Some(if row.used_at > 0 { row.used_at } else { now }),
                    Some(m) if m.at < row.used_at => Some(row.used_at),
                    // Taken out on one device and changed on another: it is here once everything came.
                    Some(m) if whole && m.quantity.is_zero() && names(m).is_none() => Some(m.at + 1),
                    Some(_) => None,
                }));
            }
        }
    }
    // Movements of this device whose record is gone: taken out by an older Sioul, or just before a stop.
    let own = supplies::device_file(stock.device);
    for line in last.values().filter(|m| whole && !m.quantity.is_zero() && format!("{}.toml", m.device) == own) {
        let Some((client, kind, row)) = names(line).filter(|(client, _, row)| !erased.contains(client) && line.id == line_id(row, &line.supply)) else { continue };
        let Ok(Some(kept)) = record::find(door, &client) else { continue };
        let none = |client: &str| matches!(file::row(door, client, &kind, &row), Ok(None));
        if none(&client) && none(&kept.id) {
            lines.push(given_back(&kept.id, line, now));
        }
    }
    let written = lines.len() + forgotten(&moves, &own, &erased, &mut lines);
    supplies::record(stock.root, stock.device, &lines, &[])?;
    Ok(written)
}

/// A client erased: this device's movements no longer name them. What was used stays used.
pub fn erased(stock: &Stock, door: &dyn Door) -> Result<(), String> {
    let erased: BTreeSet<String> = super::keep::erased(door).map_err(|e| e.to_string())?.into_iter().collect();
    let (_, moves) = read(stock)?;
    let mut lines = Vec::new();
    forgotten(&moves, &supplies::device_file(stock.device), &erased, &mut lines);
    supplies::record(stock.root, stock.device, &lines, &[])
}

/// The movements of the file `own` that name a client erased, as they are but for that; how many.
fn forgotten(moves: &Moves, own: &str, erased: &BTreeSet<String>, lines: &mut Vec<Move>) -> usize {
    let before = lines.len();
    lines.extend(moves.lines.iter().filter(|m| format!("{}.toml", m.device) == own && Address::parse(&m.for_row).is_some_and(|a| erased.contains(a.client()))).map(|m| Move { for_row: String::new(), ..m.clone() }));
    lines.len() - before
}

/// A supply a record may use, as its form offers it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Offered {
    pub id: String,
    pub name: String,
    pub unit: String,
}

/// The supplies a record may use, by name: those of the list not archived. A
/// medicine's are in the health list, which is never read here.
pub fn offered(root: &Path) -> Result<Vec<Offered>, String> {
    let mut out: Vec<Offered> = List::load(root)?.supplies.iter().filter(|s| !s.archived && s.medicine.is_empty()).map(|s| Offered { id: s.id.clone(), name: s.name_shown().to_string(), unit: s.unit.clone() }).collect();
    out.sort_by_cached_key(|s| crate::text::fold(&s.name).into_iter().collect::<String>());
    Ok(out)
}

/// Those of `supplies` whose stock is under zero, in words: "Jojoba oil (−3 ml)"; "" for none.
pub fn under_zero(stock: &Stock, supplies: &[String], tr: &crate::i18n::Translator) -> String {
    let Ok((list, moves)) = read(stock) else { return String::new() };
    let last = supplies::latest(&moves.lines);
    let under = supplies.iter().filter_map(|id| list.get(id)).filter_map(|s| {
        let left = supplies::stock_in(s, &supplies::lines_of(&last, &s.id));
        (left < Qty::ZERO).then(|| format!("{} ({})", s.name_shown(), supplies::amount(left, &s.unit, tr)))
    });
    under.collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
#[path = "used_tests.rs"]
mod tests;
