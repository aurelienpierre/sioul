// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Count (docs/clients.md, "Count"): a question over every client's records
//! of one kind, built from choices, never typed. Which records (their time,
//! what their fields hold), grouped by a month, a year, a client or a field,
//! measured by records, by clients, or by a number's sum, average, lowest,
//! highest or median. The records are read in memory at each question: no
//! index, no engine. An answer is a small table (`answer`), the records
//! behind one of its lines (`behind`), or a file for a spreadsheet (`csv`),
//! the clients' names in it or a number in place of each. A question kept
//! by a name (`keep`) lies with the clients' files, sealed as they are: its
//! name may say what the records are about.

use super::door::Door;
use super::file::{self, Value};
use super::template::{FieldDef, FieldType, KindDef};
use super::view::{Base, day_and_time, row_line, value_words};
use super::{Error, Read};
use crate::money::Money;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A condition on a field: all of a question's must hold.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Where {
    pub field: String,
    /// "is" (a choice, a yes or no), "holds" (words, accents and case
    /// aside), "at-least" or "at-most" (a number, an amount, a duration).
    pub op: String,
    /// A choice's id, "yes" or "no", words, a number as typed.
    pub value: String,
}

/// A question, as it is asked and as it is kept.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Question {
    /// The kind of record counted.
    pub kind: String,
    /// "" ever, "month", "last-month", "year", "last-year", or "range" (`from`, `to`).
    pub when: String,
    pub from: String,
    pub to: String,
    #[serde(rename = "where")]
    pub conditions: Vec<Where>,
    /// "" nothing, "month", "year", "client", "field" (`by_field`).
    pub by: String,
    pub by_field: String,
    /// "" records, "clients", "sum", "average", "lowest", "highest", "median" (`of`).
    pub measure: String,
    pub of: String,
}

/// One line of an answer.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Line {
    /// What names it among the lines: a client's id, "2026-11", a choice's id…
    pub key: String,
    pub name: String,
    pub words: String,
    /// Its part of the largest line, from 0 to 1, for a bar.
    pub part: f64,
    #[serde(skip)]
    value: Option<f64>,
}

/// A question answered.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Answer {
    pub lines: Vec<Line>,
    /// Over every record the question holds, whatever the lines: a record in
    /// two lines (several choices) counts once.
    pub total: String,
    pub records: usize,
    /// Records the question holds that say no number to measure: left out of a sum, an average…
    pub unsaid: usize,
    /// Records that do not open: in no line.
    pub damaged: usize,
}

/// A record behind a line.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Behind {
    pub client: String,
    pub name: String,
    pub kind: String,
    pub id: String,
    /// Its day and its own line.
    pub line: String,
}

struct Counted {
    client: String,
    row: file::Row,
    day: Option<Date>,
}

/// The first and the last day of a question's time, today being `today`.
fn time_of(q: &Question, today: Date) -> Result<(Option<Date>, Option<Date>), Error> {
    let bounds = |period: &str, anchor: Date| {
        let (from, to) = crate::timereport::bounds(period, anchor);
        (Some(from), Some(to))
    };
    let typed = |day: &str| match day.trim() {
        "" => Ok(None),
        day => day.parse::<Date>().map(Some).map_err(|_| Error::Refused("day")),
    };
    Ok(match q.when.as_str() {
        "" => (None, None),
        "month" => bounds("month", today),
        "last-month" => bounds("month", today.first_of_month().yesterday().map_err(|_| Error::Refused("when"))?),
        "year" => bounds("year", today),
        "last-year" => bounds("year", today.first_of_year().yesterday().map_err(|_| Error::Refused("when"))?),
        "range" => (typed(&q.from)?, typed(&q.to)?),
        _ => return Err(Error::Refused("when")),
    })
}

/// A number typed, read by its field's type as a record's form reads it
/// (`view::typed`: "65,5", "1 234", "1h30"), as `measured` measures it.
fn number(text: &str, def: &FieldDef, language: &str) -> Option<f64> {
    match super::view::typed(def, &serde_json::Value::String(text.to_string()), language).ok()?? {
        toml::Value::String(amount) => amount.parse::<f64>().ok().map(|n| Money::from_units(n).cents() as f64),
        toml::Value::Integer(minutes) => Some(minutes as f64),
        toml::Value::Float(n) => Some(n),
        _ => None,
    }
}

/// What a value measures: an amount in cents, a duration in minutes, a number as it is.
fn measured(value: &Value) -> Option<f64> {
    match value {
        Value::Number { value, .. } => Some(*value),
        Value::Amount(m) => Some(m.cents() as f64),
        Value::Duration(minutes) => Some(*minutes as f64),
        _ => None,
    }
}

fn folded(text: &str) -> String {
    crate::text::fold(text.trim()).into_iter().collect()
}

/// Whether a field of this type can answer a condition of this `op`; else the
/// question is refused (the field's type changed since it was kept), never
/// answered as if no record held it.
fn answers(kind: &FieldType, op: &str) -> bool {
    match op {
        "is" => matches!(kind, FieldType::Choice | FieldType::Choices | FieldType::YesNo),
        "holds" => matches!(kind, FieldType::Line | FieldType::Text),
        "at-least" | "at-most" => matches!(kind, FieldType::Number | FieldType::Amount | FieldType::Duration),
        _ => false,
    }
}

fn holds(condition: &Where, def: &FieldDef, value: &Value, language: &str) -> Result<bool, Error> {
    let wanted = condition.value.trim();
    match condition.op.as_str() {
        "is" => Ok(match value {
            Value::Choices(ids) => ids.iter().any(|c| c == wanted),
            Value::YesNo(yes) => wanted == if *yes { "yes" } else { "no" },
            _ => false,
        }),
        "holds" => Ok(match value {
            Value::Line(t) | Value::Text(t) | Value::AsWrittenBefore(t) => {
                let text = folded(t);
                folded(wanted).split_whitespace().all(|word| text.contains(word))
            }
            _ => false,
        }),
        "at-least" | "at-most" => {
            let typed = number(wanted, def, language).ok_or(Error::Refused("number"))?;
            Ok(measured(value).is_some_and(|n| if condition.op == "at-least" { n >= typed } else { n <= typed }))
        }
        _ => Err(Error::Refused("op")),
    }
}

/// The records a question holds, the newest first, and how many do not open.
fn held(base: &Base, q: &Question, def: &KindDef) -> Result<Read<Vec<Counted>>, Error> {
    let (from, to) = time_of(q, base.today)?;
    let mut conditions = Vec::new();
    for c in q.conditions.iter().filter(|c| !c.field.is_empty() && !c.value.trim().is_empty()) {
        let field = def.field.get(&c.field).ok_or(Error::NotFound)?;
        if !answers(&field.kind, &c.op) {
            return Err(Error::Refused("op"));
        }
        conditions.push((c, field));
    }
    let mut out: Read<Vec<Counted>> = Read::default();
    for client in base.clients.iter().filter(|c| c.listed()) {
        let read = file::rows_of_kind(base.door, &client.id, &q.kind)?;
        out.damaged += read.damaged;
        for row in read.items {
            let (day, _) = day_and_time(&row.when, base.zone);
            if from.is_some_and(|f| day.is_none_or(|d| d < f)) || to.is_some_and(|t| day.is_none_or(|d| d > t)) {
                continue;
            }
            let mut all = true;
            for (condition, field) in &conditions {
                all = all && holds(condition, field, &row.value(Some(def), &condition.field), base.tr.language())?;
            }
            if all {
                out.items.push(Counted { client: client.id.clone(), row, day });
            }
        }
    }
    out.items.sort_by(|a, b| b.day.cmp(&a.day).then(a.row.id.cmp(&b.row.id)));
    Ok(out)
}

/// The lines a record is in: its order among them, its key, its name. A
/// record that says nothing of what groups is in a line of its own, last.
fn groups(base: &Base, q: &Question, def: &KindDef, one: &Counted) -> Result<Vec<((u32, String), String, String)>, Error> {
    let unsaid = || vec![((u32::MAX, String::new()), String::new(), base.tr.text("clients-count-unsaid", None))];
    Ok(match q.by.as_str() {
        "" => Vec::new(),
        "client" => {
            let name = base.clients.iter().find(|c| c.id == one.client).map(|c| c.shown_name(base.contacts)).unwrap_or_default();
            vec![((0, folded(&name)), one.client.clone(), name)]
        }
        "year" => one.day.map_or_else(unsaid, |d| vec![((0, format!("{:04}", d.year())), format!("{:04}", d.year()), d.year().to_string())]),
        "month" => one.day.map_or_else(unsaid, |d| {
            let key = format!("{:04}-{:02}", d.year(), d.month());
            vec![((0, key.clone()), key, format!("{} {}", base.tr.text(&format!("month-{}", d.month()), None), d.year()))]
        }),
        "field" => {
            let field = def.field.get(&q.by_field).ok_or(Error::NotFound)?;
            match one.row.value(Some(def), &q.by_field) {
                Value::Empty => unsaid(),
                Value::Choices(ids) if ids.is_empty() => unsaid(),
                Value::Choices(ids) => {
                    let ids: BTreeSet<String> = ids.into_iter().collect();
                    ids.into_iter().map(|id| field.choice.get(&id).map_or(((u32::MAX - 1, id.clone()), id.clone(), id.clone()), |c| ((c.place, id.clone()), id.clone(), c.name.clone()))).collect()
                }
                // A line for each supply: the records that used it.
                Value::Supply(used) => used.into_iter().map(|u| {
                    let name = super::view::supply_name(base, &u.id);
                    ((0, format!("{} {}", folded(&name), u.id)), u.id, name)
                }).collect(),
                Value::YesNo(yes) => vec![((u32::from(!yes), String::new()), if yes { "yes" } else { "no" }.to_string(), base.tr.text(if yes { "clients-yes" } else { "clients-no" }, None))],
                value => {
                    let words = value_words(base, &value, Some(field), &BTreeMap::new());
                    let words = words.lines().next().unwrap_or_default().trim().to_string();
                    if words.is_empty() { unsaid() } else { vec![((0, folded(&words)), folded(&words), words)] }
                }
            }
        }
        _ => return Err(Error::Refused("by")),
    })
}

/// What one line says: its value (none when nothing measures it).
fn measure(q: &Question, def: &KindDef, rows: &[&Counted]) -> Result<Option<f64>, Error> {
    match q.measure.as_str() {
        "" => return Ok(Some(rows.len() as f64)),
        "clients" => return Ok(Some(rows.iter().map(|r| &r.client).collect::<BTreeSet<_>>().len() as f64)),
        _ => {}
    }
    let mut numbers: Vec<f64> = rows.iter().filter_map(|r| measured(&r.row.value(Some(def), &q.of))).collect();
    if numbers.is_empty() {
        return Ok(None);
    }
    numbers.sort_by(f64::total_cmp);
    let sum = || numbers.iter().sum::<f64>();
    let middle = numbers.len() / 2;
    Ok(Some(match q.measure.as_str() {
        "sum" => sum(),
        "average" => sum() / numbers.len() as f64,
        "lowest" => numbers[0],
        "highest" => numbers[numbers.len() - 1],
        "median" if numbers.len().is_multiple_of(2) => (numbers[middle - 1] + numbers[middle]) / 2.0,
        "median" => numbers[middle],
        _ => return Err(Error::Refused("measure")),
    }))
}

/// The field a question measures, when it measures one.
fn measured_field<'a>(q: &Question, def: &'a KindDef) -> Result<Option<&'a FieldDef>, Error> {
    if matches!(q.measure.as_str(), "" | "clients") {
        return Ok(None);
    }
    let field = def.field.get(&q.of).ok_or(Error::NotFound)?;
    if !matches!(field.kind, FieldType::Number | FieldType::Amount | FieldType::Duration) {
        return Err(Error::Refused("measure"));
    }
    Ok(Some(field))
}

fn words_of(base: &Base, field: Option<&FieldDef>, value: Option<f64>) -> String {
    let Some(value) = value else { return "—".to_string() };
    match field.map(|f| (&f.kind, f)) {
        Some((FieldType::Amount, _)) => base.tr.money_cents(Money(value.round() as i64)),
        Some((FieldType::Duration, _)) => crate::timereport::duration(value.round().clamp(0.0, f64::from(u32::MAX)) as u32),
        Some((_, f)) => format!("{} {}", base.tr.plain_number(value), f.unit).trim().to_string(),
        None => base.tr.plain_number(value),
    }
}

/// The kind of a question, the records it holds, in their lines.
#[allow(clippy::type_complexity)]
fn asked<'a>(base: &'a Base, q: &Question) -> Result<(&'a KindDef, Read<Vec<Counted>>), Error> {
    let def = base.settings.kind.get(&q.kind).ok_or(Error::NotFound)?;
    let read = held(base, q, def)?;
    Ok((def, read))
}

/// The lines in their order, each with the places of its records among `rows`.
fn lined(base: &Base, q: &Question, def: &KindDef, rows: &[Counted]) -> Result<Vec<(String, String, Vec<usize>)>, Error> {
    let mut lines: BTreeMap<((u32, String), String), (String, Vec<usize>)> = BTreeMap::new();
    for (at, one) in rows.iter().enumerate() {
        for (order, key, name) in groups(base, q, def, one)? {
            lines.entry((order, key)).or_insert_with(|| (name, Vec::new())).1.push(at);
        }
    }
    Ok(lines.into_iter().map(|((_, key), (name, at))| (key, name, at)).collect())
}

/// A question answered: a line per group, and the whole.
pub fn answer(base: &Base, q: &Question) -> Result<Answer, Error> {
    let (def, read) = asked(base, q)?;
    let field = measured_field(q, def)?;
    let every: Vec<&Counted> = read.items.iter().collect();
    let mut lines = Vec::new();
    for (key, name, at) in lined(base, q, def, &read.items)? {
        let value = measure(q, def, &at.iter().map(|i| &read.items[*i]).collect::<Vec<_>>())?;
        lines.push(Line { key, name, words: words_of(base, field, value), part: 0.0, value });
    }
    let largest = lines.iter().filter_map(|l| l.value).fold(0.0, f64::max);
    for line in &mut lines {
        line.part = line.value.filter(|_| largest > 0.0).map_or(0.0, |v| (v / largest).max(0.0));
    }
    Ok(Answer {
        total: words_of(base, field, measure(q, def, &every)?),
        records: every.len(),
        unsaid: if field.is_some() { every.iter().filter(|r| measured(&r.row.value(Some(def), &q.of)).is_none()).count() } else { 0 },
        damaged: read.damaged,
        lines,
    })
}

/// The records behind one line (`key`), or behind the whole (None), the newest first.
pub fn behind(base: &Base, q: &Question, key: Option<&str>) -> Result<Vec<Behind>, Error> {
    let (def, read) = asked(base, q)?;
    let at: Vec<usize> = match key {
        None => (0..read.items.len()).collect(),
        Some(key) => lined(base, q, def, &read.items)?.into_iter().find(|(k, ..)| k == key).map(|(.., at)| at).unwrap_or_default(),
    };
    // The attachments a record shows, by their names: read where a field holds some.
    let holds_files = def.field.values().any(|f| f.kind == FieldType::Attachment);
    let clients: BTreeSet<&String> = if holds_files { at.iter().map(|i| &read.items[*i].client).collect() } else { BTreeSet::new() };
    let files: BTreeMap<String, String> = clients.into_iter().filter_map(|c| file::attachments(base.door, c).ok()).flat_map(|read| read.items).map(|a| (a.id, a.name)).collect();
    Ok(at
        .into_iter()
        .map(|i| {
            let one = &read.items[i];
            let day = one.day.map(|d| base.tr.day_in(d, base.today)).unwrap_or_default();
            Behind {
                name: base.clients.iter().find(|c| c.id == one.client).map(|c| c.shown_name(base.contacts)).unwrap_or_default(),
                client: one.client.clone(),
                kind: q.kind.clone(),
                id: one.row.id.clone(),
                line: [day, row_line(base, &one.row, Some(def), &files)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · "),
            }
        })
        .collect())
}

/// What a question measures, in words: "Records", "Price: average".
pub fn measure_words(base: &Base, q: &Question) -> String {
    let word = match q.measure.as_str() {
        "" => "clients-count-records",
        "clients" => "clients-count-clients",
        "sum" => "clients-count-sum",
        "average" => "clients-count-average",
        "lowest" => "clients-count-lowest",
        "highest" => "clients-count-highest",
        _ => "clients-count-median",
    };
    let word = base.tr.text(word, None);
    match base.settings.kind.get(&q.kind).and_then(|k| k.field.get(&q.of)) {
        Some(field) if !matches!(q.measure.as_str(), "" | "clients") => format!("{}: {}", field.name, word.to_lowercase()),
        _ => word,
    }
}

/// An answer as a spreadsheet reads it: a line per group, then the whole.
/// `names` off, each client is a number, the same all along the file. In
/// French, `;` between cells and a decimal comma, as French spreadsheets expect.
pub fn csv(base: &Base, q: &Question, names: bool) -> Result<String, Error> {
    let found = answer(base, q)?;
    let def = base.settings.kind.get(&q.kind).ok_or(Error::NotFound)?;
    let field = measured_field(q, def)?;
    let french = base.tr.language().starts_with("fr");
    let (sep, decimal) = if french { (';', ",") } else { (',', ".") };
    let cell = |text: &str| crate::timereport::csv_cell(text, sep);
    let figure = |value: Option<f64>| match (value, field.map(|f| &f.kind)) {
        (None, _) => String::new(),
        (Some(v), Some(FieldType::Amount)) => format!("{:.2}", v / 100.0).replace('.', decimal),
        // Hours, which a spreadsheet adds.
        (Some(v), Some(FieldType::Duration)) => format!("{:.2}", v / 60.0).replace('.', decimal),
        (Some(v), _) if v.fract() == 0.0 => format!("{v:.0}"),
        (Some(v), _) => format!("{v:.2}").replace('.', decimal),
    };
    let by = match q.by.as_str() {
        "client" => base.tr.text("clients-count-client", None),
        "month" => base.tr.text("clients-count-month", None),
        "year" => base.tr.text("clients-count-year", None),
        "field" => def.field.get(&q.by_field).map(|f| f.name.clone()).unwrap_or_default(),
        _ => String::new(),
    };
    let mut head = measure_words(base, q);
    if field.is_some_and(|f| f.kind == FieldType::Duration) {
        head = format!("{head} (h)");
    }
    let mut out = format!("{}{sep}{}\r\n", cell(&by), cell(&head));
    for (n, line) in found.lines.iter().enumerate() {
        let name = match q.by.as_str() {
            "client" if !names => (n + 1).to_string(),
            "month" => line.key.clone(),
            _ => line.name.clone(),
        };
        out.push_str(&format!("{}{sep}{}\r\n", cell(&name), figure(line.value)));
    }
    let every = held(base, q, def)?;
    out.push_str(&format!("{}{sep}{}\r\n", cell(&base.tr.text("clients-count-whole", None)), figure(measure(q, def, &every.items.iter().collect::<Vec<_>>())?)));
    Ok(out)
}

// ---------------------------------------------------------------- kept by a name

/// Where the questions kept are: with the clients' files, sealed as they are.
pub const QUESTIONS: &str = "data/clients/questions.toml";

/// A question kept.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    #[serde(skip_deserializing)]
    pub id: String,
    pub name: String,
    pub question: Question,
}

/// The questions kept, by name. One that does not read is passed over, and stays in the file.
pub fn kept(door: &dyn Door) -> Result<Vec<Kept>, Error> {
    let Some((text, _)) = door.read_text(QUESTIONS)? else { return Ok(Vec::new()) };
    let table: toml::Table = toml::from_str(&text).map_err(|_| Error::Damaged(QUESTIONS.to_string()))?;
    let mut out: Vec<Kept> = table.iter().filter_map(|(id, value)| Some(Kept { id: id.clone(), ..value.clone().try_into::<Kept>().ok()? })).filter(|k| !k.name.trim().is_empty()).collect();
    out.sort_by_cached_key(|k| (folded(&k.name), k.id.clone()));
    Ok(out)
}

/// A question kept by its name; one of the same name is written over. Its id.
pub fn keep(door: &dyn Door, name: &str, question: &Question) -> Result<String, Error> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Empty);
    }
    let id = kept(door)?.into_iter().find(|k| folded(&k.name) == folded(name)).map_or_else(crate::ids::new, |k| k.id);
    let written = toml::to_string(&Kept { id: String::new(), name: name.to_string(), question: question.clone() }).map_err(|_| Error::Refused("question"))?;
    let item: toml_edit::DocumentMut = written.parse().map_err(|_| Error::Refused("question"))?;
    change(door, &mut |doc| {
        let mut table = item.as_table().clone();
        table.remove("id");
        doc[&id] = toml_edit::Item::Table(table);
        true
    })?;
    Ok(id)
}

/// A question let go; whether it was there.
pub fn forget(door: &dyn Door, id: &str) -> Result<bool, Error> {
    change(door, &mut |doc| doc.remove(id).is_some())
}

fn change(door: &dyn Door, how: &mut dyn FnMut(&mut toml_edit::DocumentMut) -> bool) -> Result<bool, Error> {
    let damaged = || Error::Damaged(QUESTIONS.to_string());
    let wrote = door.update(QUESTIONS, &mut |now| {
        let mut doc: toml_edit::DocumentMut = match now {
            Some(bytes) => std::str::from_utf8(bytes).map_err(|_| damaged())?.parse().map_err(|_| damaged())?,
            None => toml_edit::DocumentMut::new(),
        };
        Ok(how(&mut doc).then(|| doc.to_string().into_bytes()))
    })?;
    if wrote {
        crate::changes::said(crate::changes::Kind::Clients);
    }
    Ok(wrote)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clients::door::Memory;
    use crate::clients::record::{self, Billing};
    use crate::clients::template::Settings;
    use crate::clients::ties::{Index, Sources};
    use crate::i18n::Translator;
    use crate::links::Related;
    use jiff::tz::TimeZone;

    fn settings() -> Settings {
        Settings::of(
            &toml::from_str(
                r#"
                [kind.treatment]
                name = "Treatment"
                line = "{skin} · {price}"
                [kind.treatment.field]
                price = { name = "Price", type = "amount" }
                time = { name = "Time", type = "duration" }
                said = { name = "Said", type = "text" }
                photo = { name = "Photo", type = "yes-no" }
                areas = { name = "Areas", type = "choices", choice = { face = { name = "Face", place = 1 }, hands = { name = "Hands", place = 2 } } }
                skin = { name = "Skin", type = "choice", choice = { dry = { name = "Dry", place = 2 }, calm = { name = "Calm", place = 1 } } }
                "#,
            )
            .unwrap(),
        )
    }

    fn with_base(f: impl FnOnce(&Base, &str)) {
        let (door, settings) = (Memory::new(), settings());
        let marie = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        let robin = record::make(&door, "Robin Exemple", &[], Billing::default()).unwrap();
        let add = |client: &str, when: &str, fields: &str| {
            let fields: toml::Table = toml::from_str(fields).unwrap();
            file::add_row(&door, client, "treatment", when, fields.into_iter().collect(), &settings).unwrap();
        };
        add(&marie.id, "2026-11-03", "price = \"40.00\"\ntime = 60\nskin = \"dry\"\nareas = [\"face\", \"hands\"]\nsaid = \"Très bien\"\nphoto = true");
        add(&marie.id, "2026-12-05", "price = \"50.00\"\ntime = 30\nskin = \"calm\"\nareas = [\"face\"]");
        add(&robin.id, "2026-12-06", "price = \"90.50\"\nskin = \"dry\"\nphoto = false");
        add(&robin.id, "2025-12-31", "skin = \"calm\"");
        let clients = record::list(&door).unwrap().items;
        let index = Index::build(&door, &clients, &Sources::default());
        let (zone, tr) = (TimeZone::UTC, Translator::new("en"));
        let describe = |uri: &str| Related { uri: uri.into(), kind: crate::links::kind_of(uri), title: String::new(), detail: String::new(), when: None, key: String::new(), how: String::new(), found: false, program: false, rid: String::new() };
        let base = Base { door: &door, settings: &settings, clients: &clients, unread: 0, contacts: &[], events: &[], index: &index, today: "2026-12-20".parse().unwrap(), zone: &zone, tr: &tr, describe: &describe };
        f(&base, &marie.id);
    }

    fn plain(text: &str) -> String {
        text.replace(['\u{2068}', '\u{2069}'], "").replace(['\u{a0}', '\u{202f}'], " ")
    }

    fn said(base: &Base, q: &Question) -> (Vec<String>, String) {
        let found = answer(base, q).unwrap();
        (found.lines.iter().map(|l| format!("{}: {}", plain(&l.name), plain(&l.words))).collect(), plain(&found.total))
    }

    /// Records counted, by month, by client, by choice; a record in two
    /// lines is once in the whole.
    #[test]
    fn a_question_counts_records_in_their_lines() {
        with_base(|base, marie| {
            let q = |by: &str, by_field: &str, when: &str| Question { kind: "treatment".into(), by: by.into(), by_field: by_field.into(), when: when.into(), ..Question::default() };
            let lines = |said: (Vec<String>, String)| (said.0.join(" / "), said.1);
            assert_eq!(lines(said(base, &q("", "", ""))), (String::new(), "4".into()));
            assert_eq!(lines(said(base, &q("month", "", "year"))), ("November 2026: 1 / December 2026: 2".into(), "3".into()));
            assert_eq!(lines(said(base, &q("year", "", ""))), ("2025: 1 / 2026: 3".into(), "4".into()));
            assert_eq!(lines(said(base, &q("client", "", ""))), ("Marie Exemple: 2 / Robin Exemple: 2".into(), "4".into()));
            assert_eq!(lines(said(base, &q("field", "skin", ""))), ("Calm: 2 / Dry: 2".into(), "4".into()), "in the choices' order");
            assert_eq!(lines(said(base, &q("field", "areas", ""))), ("Face: 2 / Hands: 1 / Not said: 2".into(), "4".into()));
            assert_eq!(lines(said(base, &q("field", "photo", ""))), ("Yes: 1 / No: 1 / Not said: 2".into(), "4".into()));
            assert_eq!(lines(said(base, &q("", "", "last-month"))).1, "1");
            assert_eq!(lines(said(base, &q("", "", "last-year"))).1, "1");
            assert_eq!(lines(said(base, &Question { from: "2026-11-04".into(), ..q("", "", "range") })).1, "2");
            let clients = Question { measure: "clients".into(), ..q("", "", "year") };
            assert_eq!(lines(said(base, &clients)).1, "2");
            let rows = behind(base, &q("client", "", ""), Some(marie)).unwrap();
            assert_eq!(rows.iter().map(|r| plain(&r.line)).collect::<Vec<_>>(), ["Saturday 5 December · Calm · €50.00", "Tuesday 3 November · Dry · €40.00"]);
            assert_eq!(behind(base, &q("", "", ""), None).unwrap().len(), 4);
        });
    }

    /// A choice renamed or put away counts as before, by its name of now; a field that
    /// became words before the two were kept apart keeps the names of its choices, and a question
    /// it can't answer any more is refused.
    #[test]
    fn a_choice_renamed_or_put_away_still_counts() {
        with_base(|base, _| {
            let mut settings = base.settings.clone();
            let kind = settings.kind.get_mut("treatment").unwrap();
            kind.line = String::new();
            let dry = kind.field.get_mut("skin").unwrap().choice.get_mut("dry").unwrap();
            dry.name = "Very dry".into();
            dry.archived = 4;
            let q = Question { kind: "treatment".into(), by: "field".into(), by_field: "skin".into(), ..Question::default() };
            let now = Base { settings: &settings, ..*base };
            assert_eq!(said(&now, &q).0, ["Calm: 2", "Very dry: 2"]);
            let is = Question { conditions: vec![Where { field: "skin".into(), op: "is".into(), value: "dry".into() }], ..Question { by: String::new(), ..q.clone() } };
            let rows = behind(&now, &is, None).unwrap();
            assert_eq!(rows.iter().map(|r| plain(&r.line)).collect::<Vec<_>>(), ["Sunday 6 December · No · €90.50 · Very dry", "Tuesday 3 November · Face, Hands · Yes · €40.00"], "a kind with no line of its own says its first fields");
            let mut words = settings.clone();
            let skin = words.kind.get_mut("treatment").unwrap().field.get_mut("skin").unwrap();
            (skin.kind, skin.retyped) = (FieldType::Line, 99);
            let words = Base { settings: &words, ..*base };
            assert_eq!(said(&words, &q).0, ["Calm: 2", "Very dry (dry): 2"]);
            assert_eq!(answer(&words, &is), Err(Error::Refused("op")), "never none, as if it were true");
            assert!(behind(&words, &is, None).is_err());
            let nobody = Base { clients: &[], ..words };
            assert!(answer(&nobody, &is).is_err(), "whatever the records");
        });
    }

    /// A number measured; the records that say none are counted apart.
    #[test]
    fn a_question_measures_a_number() {
        with_base(|base, _| {
            let of = |measure: &str, of: &str| Question { kind: "treatment".into(), measure: measure.into(), of: of.into(), ..Question::default() };
            let whole = |q: &Question| said(base, q).1;
            assert_eq!(whole(&of("sum", "price")), "€180.50");
            assert_eq!(whole(&of("average", "price")), "€60.17");
            assert_eq!(whole(&of("median", "price")), "€50.00");
            assert_eq!(whole(&of("lowest", "price")), "€40.00");
            assert_eq!(whole(&of("highest", "price")), "€90.50");
            assert_eq!(whole(&of("sum", "time")), crate::timereport::duration(90));
            assert_eq!(answer(base, &of("sum", "price")).unwrap().unsaid, 1);
            assert!(answer(base, &of("sum", "skin")).is_err() && answer(base, &of("sum", "gone")).is_err() && answer(base, &of("odd", "price")).is_err());
            let by = Question { by: "field".into(), by_field: "skin".into(), ..of("sum", "price") };
            assert_eq!(said(base, &by).0, ["Calm: €50.00", "Dry: €130.50"]);
        });
    }

    /// Every condition must hold; one with nothing in it holds nothing back.
    #[test]
    fn conditions_choose_the_records() {
        with_base(|base, _| {
            let count = |conditions: &[(&str, &str, &str)]| {
                let conditions = conditions.iter().map(|(field, op, value)| Where { field: field.to_string(), op: op.to_string(), value: value.to_string() }).collect();
                answer(base, &Question { kind: "treatment".into(), conditions, ..Question::default() }).map(|a| a.records)
            };
            assert_eq!(count(&[("skin", "is", "dry")]), Ok(2));
            assert_eq!(count(&[("skin", "is", "dry"), ("photo", "is", "yes")]), Ok(1));
            assert_eq!(count(&[("areas", "is", "face")]), Ok(2));
            assert_eq!(count(&[("price", "at-least", "50")]), Ok(2));
            assert_eq!(count(&[("price", "at-most", "49,99")]), Ok(1));
            assert_eq!(count(&[("time", "at-least", "45")]), Ok(1));
            // As a record's own field reads them.
            assert_eq!(count(&[("time", "at-least", "1h")]), Ok(1));
            assert_eq!(count(&[("time", "at-most", "0h45")]), Ok(1));
            assert_eq!(count(&[("price", "at-most", "1 234,50 €")]), Ok(3));
            assert_eq!(count(&[("said", "holds", "TRES")]), Ok(1));
            assert_eq!(count(&[("said", "holds", " ")]), Ok(4));
            assert!(count(&[("price", "at-least", "much")]).is_err() && count(&[("gone", "is", "x")]).is_err());
        });
    }

    /// The file for a spreadsheet: names, or a number in place of each client.
    #[test]
    fn an_answer_goes_to_a_spreadsheet() {
        with_base(|base, _| {
            let q = Question { kind: "treatment".into(), by: "client".into(), measure: "sum".into(), of: "price".into(), ..Question::default() };
            assert_eq!(csv(base, &q, true).unwrap(), "Client,Price: sum\r\nMarie Exemple,90.00\r\nRobin Exemple,90.50\r\nIn all,180.50\r\n");
            let without = csv(base, &q, false).unwrap();
            assert!(without.contains("\r\n1,90.00\r\n2,90.50\r\n") && !without.contains("Exemple"), "{without}");
        });
    }

    /// A question kept by its name is found again as it was; one of the same
    /// name is written over; what a later Sioul keeps beside it stays.
    #[test]
    fn a_question_is_kept_by_its_name() {
        let door = Memory::new();
        assert!(kept(&door).unwrap().is_empty());
        let q = Question { kind: "treatment".into(), by: "month".into(), conditions: vec![Where { field: "skin".into(), op: "is".into(), value: "dry".into() }], ..Question::default() };
        let id = keep(&door, " By month ", &q).unwrap();
        assert_eq!(kept(&door).unwrap(), [Kept { id: id.clone(), name: "By month".into(), question: q.clone() }]);
        door.update(QUESTIONS, &mut |now| Ok(Some([now.unwrap(), b"\n[later]\nodd = 1\n"].concat()))).unwrap();
        let year = Question { by: "year".into(), ..q };
        assert_eq!(keep(&door, "by month", &year).unwrap(), id);
        assert_eq!(kept(&door).unwrap().iter().map(|k| (k.name.as_str(), k.question.by.as_str())).collect::<Vec<_>>(), [("by month", "year")]);
        assert!(door.read_text(QUESTIONS).unwrap().unwrap().0.contains("[later]"));
        assert_eq!(keep(&door, " ", &year), Err(Error::Empty));
        assert!(forget(&door, &id).unwrap() && !forget(&door, &id).unwrap() && kept(&door).unwrap().is_empty());
        assert!(super::super::record::ids(&door).unwrap().is_empty(), "no client's folder");
    }
}
