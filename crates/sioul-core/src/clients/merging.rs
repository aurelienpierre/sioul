// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Two devices' changes to one file of the clients', in one text
//! (docs/clients.md, "Between devices"): a client's record, key by key, and
//! the questions of Count kept by a name, question by question, and the last
//! day a client came (`super::came`). The version
//! that stands is the later one, what the other device changed written on it.
//! What both changed otherwise stays as the later one says, and is told by
//! `apart`, so that the sharing keeps the other version beside it. The last
//! content both held may not be known: then nothing either says is dropped.

use super::{count, record};
use std::collections::BTreeSet;
use toml_edit::{DocumentMut, Item, Table};

/// Two versions in one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    pub text: String,
    /// Both changed a same key, each its way: the other version is kept beside this one.
    pub apart: bool,
}

/// Whether a file of the clients' folder (`<id>/client.toml`, `<id>/came.toml`, `questions.toml`) merges here.
pub fn merges(in_the_folder: &str) -> bool {
    in_the_folder == questions_name() || record_of(in_the_folder).is_some() || is_came(in_the_folder)
}

fn questions_name() -> &'static str {
    super::door::name_of(count::QUESTIONS)
}

fn record_of(in_the_folder: &str) -> Option<&str> {
    in_the_folder.strip_suffix("/client.toml").filter(|id| super::address::valid_id(id))
}

fn is_came(in_the_folder: &str) -> bool {
    in_the_folder.split_once('/').is_some_and(|(id, name)| name == super::came::NAME && super::address::valid_id(id))
}

/// `mine` and `theirs`, both changed since `base` (None when it is not
/// known), as one text; None when one does not read, or says a later format:
/// both are then kept whole.
pub fn merged(in_the_folder: &str, base: Option<&str>, mine: &str, theirs: &str) -> Option<Merged> {
    if in_the_folder == questions_name() {
        return questions(base, mine, theirs);
    }
    if is_came(in_the_folder) {
        return super::came::merged(mine, theirs).map(|text| Merged { text, apart: false });
    }
    let id = record_of(in_the_folder)?;
    for text in [mine, theirs] {
        record::parse("", id, text, 0).ok()?;
    }
    let out = record_keys(base, mine, theirs)?;
    record::parse("", id, &out.text, 0).ok()?;
    Some(out)
}

/// A key of a record, or a key of one of its tables (a card, a billing field, a folder).
type Key = (String, Option<String>);

/// The tables whose keys travel one by one; a table inside one (an address) is one value.
fn keys(table: &toml::Table) -> BTreeSet<Key> {
    let mut out = BTreeSet::new();
    for (name, value) in table {
        match value.as_table() {
            Some(inner) => out.extend(inner.keys().map(|k| (name.clone(), Some(k.clone())))),
            None => _ = out.insert((name.clone(), None)),
        }
    }
    out
}

fn value<'a>(table: &'a toml::Table, key: &Key) -> Option<&'a toml::Value> {
    let found = table.get(&key.0)?;
    match &key.1 {
        Some(inner) => found.as_table()?.get(inner),
        None => Some(found).filter(|v| !v.is_table()),
    }
}

/// The item of `from` at `key` put in `into`, or taken out when `from` has none.
fn put(into: &mut DocumentMut, from: &DocumentMut, key: &Key) -> Option<()> {
    let Some(inner) = &key.1 else {
        match from.get(&key.0) {
            Some(item) => into[&key.0] = item.clone(),
            None => _ = into.remove(&key.0),
        }
        return Some(());
    };
    match from.get(&key.0).and_then(Item::as_table_like).and_then(|t| t.get(inner)) {
        Some(item) => {
            if !into.contains_key(&key.0) {
                into[&key.0] = Item::Table(Table::new());
            }
            into[&key.0].as_table_like_mut()?.insert(inner, item.clone());
        }
        None => {
            if let Some(table) = into.get_mut(&key.0).and_then(Item::as_table_like_mut) {
                table.remove(inner);
            }
        }
    }
    Some(())
}

/// What a join notes in a joined client's record, and what an erase leaves of
/// it (`keep`): these keys mean something only together.
const JOIN: [&str; 6] = ["joined", "brought", "brought_description", "brought_ties", "freed", "freed_read"];

/// Whose keys of a join stand whole, both devices having changed them: the
/// device that joined the client again, else the one that gave it everything
/// back (neither joined nor waiting for a part). None: key by key.
fn join_of<'a>(base: &toml::Table, mine: (&'a toml::Table, &'a DocumentMut), theirs: (&'a toml::Table, &'a DocumentMut)) -> Option<&'a DocumentMut> {
    let joined = |table: &toml::Table| table.get("joined").and_then(toml::Value::as_str).unwrap_or_default().to_string();
    let was = joined(base);
    if was.is_empty() && !base.contains_key("freed") {
        return None;
    }
    let again = |table: &toml::Table| !joined(table).is_empty() && joined(table) != was;
    let whole = |table: &toml::Table| joined(table).is_empty() && !table.contains_key("freed");
    match (again(mine.0), again(theirs.0)) {
        (true, true) => None,
        (true, false) => Some(mine.1),
        (false, true) => Some(theirs.1),
        (false, false) => [mine, theirs].into_iter().find(|side| whole(side.0)).map(|side| side.1),
    }
}

/// The last content both held not known: the side freed from the very client the other still
/// says joined stands, since that client was erased and no join into it can come after.
fn freed_of<'a>(mine: (&'a toml::Table, &'a DocumentMut), theirs: (&'a toml::Table, &'a DocumentMut)) -> Option<&'a DocumentMut> {
    let said = |table: &'a toml::Table, key: &str| table.get(key).and_then(toml::Value::as_str).filter(|id| !id.is_empty());
    let freed = |side: &toml::Table, other: &'a toml::Table| side.get("joined").is_none() && said(other, "joined").is_some_and(|from| side.get("freed").and_then(toml::Value::as_str) == Some(from));
    if freed(mine.0, theirs.0) {
        return Some(mine.1);
    }
    freed(theirs.0, mine.0).then_some(theirs.1)
}

/// What the other device had the client bring since `base`, while this one gave it everything
/// back: the erased client to look for it in, its parts, and the words of its description.
fn late_of(base: &toml::Table, other: &toml::Table) -> Option<(String, Vec<String>, String)> {
    let parts = |table: &toml::Table| table.get("brought").and_then(toml::Value::as_array).into_iter().flatten().filter_map(toml::Value::as_str).map(str::to_string).collect::<BTreeSet<_>>();
    let words = |table: &toml::Table| table.get("brought_description").and_then(toml::Value::as_str).unwrap_or_default().trim().to_string();
    let from = ["joined", "freed"].iter().find_map(|key| other.get(*key).and_then(toml::Value::as_str).filter(|id| !id.is_empty()))?;
    let late: Vec<String> = parts(other).difference(&parts(base)).cloned().collect();
    let (was, now) = (words(base), words(other));
    let said = if now == was { String::new() } else { now.strip_prefix(&was).unwrap_or(&now).trim().to_string() };
    (!late.is_empty() || !said.is_empty()).then(|| (from.to_string(), late, said))
}

fn record_keys(base: Option<&str>, mine: &str, theirs: &str) -> Option<Merged> {
    let read = |text: &str| Some((toml::from_str::<toml::Table>(text).ok()?, text.parse::<DocumentMut>().ok()?));
    let ((of_mine, mine), (of_theirs, their_doc)) = (read(mine)?, read(theirs)?);
    let mut out = their_doc.clone();
    if record::newer_format(&mine) || record::newer_format(&out) {
        return None;
    }
    let of_base = base.and_then(|text| toml::from_str::<toml::Table>(text).ok());
    let all: BTreeSet<Key> = keys(&of_mine).into_iter().chain(keys(&of_theirs)).chain(of_base.iter().flat_map(keys)).collect();
    let mut apart = false;
    let sides = ((&of_mine, &mine), (&of_theirs, &their_doc));
    let join = match &of_base {
        Some(base) => join_of(base, sides.0, sides.1),
        None => freed_of(sides.0, sides.1),
    };
    // Given everything back on one device while the other brought more: that waits still.
    let late = match (&of_base, join) {
        (Some(base), Some(whole)) if whole.get("joined").is_none() && whole.get("freed").is_none() => late_of(base, if std::ptr::eq(whole, &mine) { &of_theirs } else { &of_mine }),
        _ => None,
    };
    let join = join.cloned();
    for key in all {
        if join.is_some() && JOIN.contains(&key.0.as_str()) {
            continue;
        }
        let (m, t) = (value(&of_mine, &key), value(&of_theirs, &key));
        if m == t {
            continue;
        }
        if let Some(base) = &of_base {
            let was = value(base, &key);
            if m == was {
                continue;
            }
            if t == was {
                put(&mut out, &mine, &key)?;
                continue;
            }
        }
        match (key.0.as_str(), m, t) {
            // What a joined client brought: every part either names.
            ("brought", ..) => {
                let list = |v: Option<&toml::Value>| v.and_then(toml::Value::as_array).into_iter().flatten().filter_map(toml::Value::as_str).map(str::to_string).collect::<BTreeSet<_>>();
                let both: BTreeSet<String> = list(m).into_iter().chain(list(t)).collect();
                out["brought"] = toml_edit::value(both.iter().map(String::as_str).collect::<toml_edit::Array>());
            }
            ("brought_description", Some(toml::Value::String(m)), Some(toml::Value::String(t))) => out["brought_description"] = toml_edit::value(record::both_texts(t, m)),
            // Not known which came last: out of the lists is what the other version may say, never this one.
            ("archived" | "declined", Some(_), None) if of_base.is_none() => apart = true,
            // Said by one side alone, and not known to have been taken out by the other: it stays.
            (_, Some(_), None) if of_base.is_none() => put(&mut out, &mine, &key)?,
            (_, None, Some(_)) if of_base.is_none() => {}
            // `came` is no key of a record (`super::came`): one a record holds all the same is nobody's word.
            ("folders_version" | "brought_back" | "format" | "came", ..) => {}
            // Kept from agents, joined, by one of two that changed it: never let go by the other.
            ("kept_from_agents", ..) => {
                out["kept_from_agents"] = toml_edit::value(true);
                apart = true;
            }
            _ => apart = true,
        }
    }
    for key in join.iter().flat_map(|_| JOIN) {
        put(&mut out, join.as_ref()?, &(key.to_string(), None))?;
    }
    if let Some((from, parts, said)) = late {
        out["freed"] = toml_edit::value(from);
        out["brought"] = toml_edit::value(parts.iter().map(String::as_str).collect::<toml_edit::Array>());
        if !said.is_empty() {
            out["brought_description"] = toml_edit::value(said);
        }
    }
    Some(Merged { text: out.to_string(), apart })
}

/// Another version of a record (`other`) chosen over the one that stands
/// (`now`): what protects the client and what a join noted stay, whichever
/// version said them.
pub(super) fn standing(now: &str, other: &str) -> String {
    let (Ok(from), Ok(mut out)) = (now.parse::<DocumentMut>(), other.parse::<DocumentMut>()) else { return other.to_string() };
    for key in ["kept_from_agents"].into_iter().chain(JOIN) {
        if let Some(item) = from.get(key) {
            out[key] = item.clone();
        }
    }
    out.to_string()
}

fn questions(base: Option<&str>, mine: &str, theirs: &str) -> Option<Merged> {
    let read = |text: &str| Some((toml::from_str::<toml::Table>(text).ok()?, text.parse::<DocumentMut>().ok()?));
    let ((of_mine, mine), (of_theirs, mut out)) = (read(mine)?, read(theirs)?);
    let of_base = base.and_then(|text| toml::from_str::<toml::Table>(text).ok());
    for (id, m) in &of_mine {
        let (t, was) = (of_theirs.get(id), of_base.as_ref().and_then(|b| b.get(id)));
        // The same, changed or let go by the other device alone.
        if Some(m) == t || Some(m) == was {
            continue;
        }
        match t {
            // Changed here alone, or changed here and let go there: it stays.
            None => out[id] = mine.get(id)?.clone(),
            Some(t) if Some(t) == was => out[id] = mine.get(id)?.clone(),
            // Changed on both: each stays, this one under an id every device makes alike.
            Some(_) => out[&crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("question\n{id}\n{m}"))] = mine.get(id)?.clone(),
        }
    }
    if let Some(base) = &of_base {
        for (id, was) in base {
            if !of_mine.contains_key(id) && of_theirs.get(id) == Some(was) {
                out.remove(id);
            }
        }
    }
    Some(Merged { text: out.to_string(), apart: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "format = 1\nid = \"c-1\"\nname = \"Studio\"\n\n[cards]\n\"card-1\" = 1\n\n[billing]\nkind = \"consumer\"\nemail = \"a@example.org\"\naddress = { lines = [\"1 rue de l'Exemple\"], city = \"Paris\" }\n";

    fn both(base: Option<&str>, mine: &str, theirs: &str) -> (toml::Table, bool) {
        let out = merged("c-1/client.toml", base, mine, theirs).expect("merged");
        (toml::from_str(&out.text).unwrap(), out.apart)
    }

    fn with(text: &str) -> String {
        BASE.replace("id = \"c-1\"\n", &format!("id = \"c-1\"\n{text}\n"))
    }

    /// Each device changed its own keys: both changes stand, whichever is the later version.
    #[test]
    fn a_record_changed_on_two_devices_holds_both_changes() {
        let kept = with("kept_from_agents = true\nagreed = \"2026-10-01\"").replace("\"card-1\" = 1", "\"card-1\" = 1\n\"card-2\" = 2");
        let renamed = BASE.replace("Studio", "Studio Exemple").replace("a@example.org", "b@example.org");
        for (mine, theirs) in [(&kept, &renamed), (&renamed, &kept)] {
            for base in [Some(BASE), None] {
                let (out, apart) = both(base, mine, theirs);
                assert_eq!(out["kept_from_agents"].as_bool(), Some(true));
                assert_eq!(out["agreed"].as_str(), Some("2026-10-01"));
                assert_eq!(out["cards"].as_table().unwrap().len(), 2);
                assert_eq!(apart, base.is_none(), "a name each says otherwise, and no last content both held");
                if base.is_some() {
                    assert_eq!((out["name"].as_str(), out["billing"]["email"].as_str()), (Some("Studio Exemple"), Some("b@example.org")));
                }
            }
        }
        // A join holds over a rename; a key taken out goes, the last content known.
        assert_eq!(both(Some(BASE), &with("joined = \"c-0\""), &renamed).0["joined"].as_str(), Some("c-0"));
        assert!(both(Some(&kept), BASE, &kept.replace("Studio", "Other")).0.get("kept_from_agents").is_none());
        // Archived on one, not known on the other since when: it stays in the lists, the other version kept.
        let (out, apart) = both(None, &with("archived = \"2026-10-01\""), BASE);
        assert!(out.get("archived").is_none() && apart);
    }

    /// The same key changed otherwise on each: the later one stands, and the other version is kept beside.
    #[test]
    fn the_same_key_changed_twice_is_kept_apart() {
        let (out, apart) = both(Some(BASE), &BASE.replace("Studio", "One"), &BASE.replace("Studio", "Two"));
        assert_eq!((out["name"].as_str(), apart), (Some("Two"), true));
        let brought = |parts: &str| with(&format!("joined = \"c-0\"\nbrought = [{parts}]"));
        let (out, apart) = both(Some(BASE), &brought("\"/notes/a.md\""), &brought("\"/notes/b.md\""));
        assert_eq!((out["brought"].as_array().unwrap().len(), apart), (2, false), "every part either names");
        // What does not read, or is of a later format, is never merged.
        assert_eq!(merged("c-1/client.toml", None, "name = ", BASE), None);
        assert_eq!(merged("c-1/client.toml", None, &BASE.replace("format = 1", "format = 99"), BASE), None);
        assert_eq!(merged("c-2/client.toml", None, BASE, BASE), None, "another client's");
        assert!(merges("c-1/client.toml") && merges("questions.toml") && !merges("c-1/description.md") && !merges("moved.toml"));
    }

    /// A client given everything back on one device, still waiting for a part on the other: it
    /// waits for nothing, whichever version is the later.
    #[test]
    fn a_client_freed_whole_on_one_device_waits_for_nothing() {
        let joined = with("joined = \"c-0\"\nbrought = [\"/notes/n.md\"]") + "\n[brought_ties]\n\"t.toml\" = \"x\"\n";
        let waits = with("freed = \"c-0\"\nbrought = [\"/notes/n.md\"]");
        for (mine, theirs) in [(BASE, &waits), (&waits, &BASE.to_string())] as [(&str, &String); 2] {
            let (out, apart) = both(Some(&joined), mine, theirs);
            assert!(JOIN.iter().all(|key| !out.contains_key(*key)) && !apart, "{out}");
        }
        // Read on one, whole on the other: nothing of it is left either.
        let read = with("freed = \"c-0\"\nfreed_read = true\nbrought = [\"/notes/n.md\"]");
        assert!(!both(Some(&waits), &read, BASE).0.contains_key("freed_read"));
        // Joined again on one meanwhile: that join stands whole, with what it noted.
        let again = with("joined = \"c-9\"\nbrought = [\"/notes/n.md\"]");
        for (mine, theirs) in [(BASE, &again), (&again, &BASE.to_string()), (&waits, &again), (&again, &waits)] as [(&str, &String); 4] {
            let (out, _) = both(Some(&joined), mine, theirs);
            assert_eq!((out["joined"].as_str(), out["brought"].as_array().map(Vec::len), out.contains_key("freed")), (Some("c-9"), Some(1), false));
        }
    }

    /// Freed on one device, still joined on the other, the last content both held gone: freed, its
    /// description and ties not to be given back a second time.
    #[test]
    fn a_client_freed_is_not_joined_again_by_an_older_version() {
        let joined = with("joined = \"c-0\"\nbrought = [\"/notes/n.md\"]\nbrought_description = \"old\"") + "\n[brought_ties]\n\"t.toml\" = \"x\"\n";
        let freed = with("freed = \"c-0\"\nbrought = [\"/notes/n.md\"]");
        for (mine, theirs) in [(&joined, &freed), (&freed, &joined)] {
            let (out, _) = both(None, mine, theirs);
            assert!(["joined", "brought_description", "brought_ties"].iter().all(|key| !out.contains_key(*key)), "{out}");
            assert_eq!(out["freed"].as_str(), Some("c-0"));
        }
        // Joined into another client: nothing says which came last, and the join stays.
        assert_eq!(both(None, &freed, &joined.replace("c-0", "c-9")).0["joined"].as_str(), Some("c-9"));
    }

    /// A part brought on one device after the other gave the client everything back: it is waited for.
    #[test]
    fn a_part_brought_late_is_waited_for() {
        let joined = |parts: &str, said: &str| with(&format!("joined = \"c-0\"\nbrought = [{parts}]\nbrought_description = \"{said}\""));
        let (base, more) = (joined("\"/notes/a.md\"", "One."), joined("\"/notes/a.md\", \"/notes/b.md\"", "One.\\n\\nTwo."));
        for (mine, theirs) in [(BASE, more.as_str()), (more.as_str(), BASE)] {
            let (out, _) = both(Some(&base), mine, theirs);
            assert_eq!((out["freed"].as_str(), out["brought_description"].as_str()), (Some("c-0"), Some("Two.")));
            assert_eq!(out["brought"].as_array().unwrap().iter().filter_map(toml::Value::as_str).collect::<Vec<_>>(), ["/notes/b.md"]);
            assert!(!out.contains_key("joined"));
        }
    }

    /// A record that holds a `came` of its own: no version is kept beside for it, and nothing else is lost.
    #[test]
    fn a_stray_day_come_in_a_record_says_nothing() {
        let came = |day: &str| with(&format!("came = \"{day}\""));
        for base in [Some(BASE), None] {
            let (out, apart) = both(base, &came("2026-10-01").replace("a@example.org", "b@example.org"), &came("2037-10-08"));
            assert_eq!((out["name"].as_str(), apart), (Some("Studio"), base.is_none()), "the address alone, when no last content is known");
        }
        assert!(merges("c-1/came.toml") && !merges("came.toml") && !merges("c-1/x/came.toml"));
        let out = merged("c-1/came.toml", None, "day = \"2026-10-08\"\n", "day = \"2026-10-01\"\n").unwrap();
        assert_eq!((out.text.as_str(), out.apart), ("day = \"2026-10-08\"\n", false));
    }

    /// Another version chosen: what keeps the client from agents is never let go with it.
    #[test]
    fn a_version_chosen_lets_go_of_no_protection() {
        let out: toml::Table = toml::from_str(&standing(&with("kept_from_agents = true"), &BASE.replace("Studio", "Other"))).unwrap();
        assert_eq!((out["name"].as_str(), out["kept_from_agents"].as_bool()), (Some("Other"), Some(true)));
    }

    /// Questions kept on two devices: none is lost.
    #[test]
    fn the_questions_of_two_devices_are_all_kept() {
        let q = |id: &str, name: &str| format!("[{id}]\nname = \"{name}\"\n[{id}.question]\nkind = \"treatment\"\n");
        let names = |base: Option<&str>, mine: &str, theirs: &str| {
            let out: toml::Table = toml::from_str(&merged("questions.toml", base, mine, theirs).unwrap().text).unwrap();
            let mut names: Vec<String> = out.values().map(|v| v["name"].as_str().unwrap().to_string()).collect();
            names.sort();
            names
        };
        let base = q("a", "A");
        assert_eq!(names(None, &q("x", "X"), &q("y", "Y")), ["X", "Y"], "no last content both held");
        assert_eq!(names(Some(&base), &(base.clone() + &q("x", "X")), &(base.clone() + &q("y", "Y"))), ["A", "X", "Y"]);
        assert_eq!(names(Some(&base), "", &(base.clone() + &q("y", "Y"))), ["Y"], "let go here");
        assert_eq!(names(Some(&base), &q("a", "A1"), &q("a", "A2")), ["A1", "A2"], "changed on both: each stays");
        assert_eq!(names(Some(&base), &q("a", "A1"), ""), ["A1"], "changed here, let go there");
        assert_eq!(names(Some(&base), "", &q("a", "A2")), ["A2"]);
    }
}
