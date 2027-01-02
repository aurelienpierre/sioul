// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What you keep, in the rules (docs/rules.md, "What you keep"): the pass
//! that raises the events of tasks, appointments, notes and cards and hands
//! them to the rules manager (`Engine::on_items`, `dispatch`).
//!
//! As every rule, made to converge, not to fire: the pass is handed every
//! object of the types a rule watches (the window each minute after a
//! writer or the sync raised its type's signal, `signals`; the phone at its
//! background step), and each type's declaration says what happened to each
//! (`declare::TypeDecl::happened`, `objects`): made, changed, done, removed,
//! and its own moments. For each rule and each object that shows its event
//! now, its result must exist, once on every device (`Acts::touched`, and
//! what it makes named from the rule and the object).
//!
//! Never on what was there before the rule (`Rule::since`), nor on what
//! happened more than a week ago (`engine::NEWEST`), except a moment that
//! lasts while its window is open (`declare::LASTING`); never on what the same
//! rule made, a chain stopping at `declare::CHAIN`. The first look at a type
//! (or the first after a rule newer than it) records what is there and acts
//! on no change, no first sight and no removal. What a rule wrote is
//! recorded in the memory in the same pass, so that its own write is never
//! read as a change. A repeating task done goes to its next turn and keeps
//! no completion: it is never "done" here; a repeating event is read by its
//! first time, so it never "moves" nor "is over" here.

pub use crate::wiring::objects::{Item, Memory, base_of, here, holds, of_event, of_task, worth_a_pass};

use crate::i18n::Translator;
use crate::wiring::acts::{self, Act};
use crate::wiring::declare;
use crate::wiring::dispatch::{Mode, Pass, Signal, Subject};
use crate::wiring::engine::{self, Engine, Outcome, Would};
use crate::wiring::objects::{self, Ahead, Gone, Mark, Moment};
use crate::wiring::store::Rule;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// The object a move is: the event's address and its new start
/// (`sioul:event/<UID>#moved-<start>`), so that each move is one of its own.
pub fn moved_object(address: &str, start: i64) -> String {
    objects::moment_object(address, "moves", &start.to_string())
}

/// The types something can happen to on this device, by their reader
/// (`declare::TypeDecl::read`): tasks, appointments, notes, cards.
pub fn kept_kinds() -> Vec<&'static str> {
    declare::TYPES.iter().filter(|t| t.read.is_some() && t.happened.is_some()).map(|t| t.id).collect()
}

/// The types `rules` watch among those with a reader.
pub fn watched<'r>(rules: impl IntoIterator<Item = &'r Rule>) -> BTreeSet<&'static str> {
    let kept = kept_kinds();
    rules.into_iter().filter_map(|r| kept.iter().find(|k| **k == r.when.kind).copied()).collect()
}

/// Every object of `kinds` this device has, by each type's reader.
pub fn read(kinds: &BTreeSet<&'static str>) -> Vec<Item> {
    kinds.iter().filter_map(|k| declare::of(k).and_then(|t| t.read)).flat_map(|read| read()).collect()
}

/// Whether a rule waits for a client's appointment over without its session.
fn hooks_sessions(rule: &Rule) -> bool {
    rule.when.kind == "event" && rule.when.event == objects::SESSION
}

impl Engine<'_> {
    /// The appointments whose session isn't written, marked for the rules hooked on it
    /// (`objects::SESSION`): the clients' files are opened only when there is one. Not done for what
    /// an agent previews, which could name a client kept from it.
    pub fn mark_sessions<'r>(&self, rules: impl IntoIterator<Item = &'r Rule>, items: &mut [Item]) {
        if rules.into_iter().any(hooks_sessions) {
            objects::mark_sessions(items, &self.sessions(0), &self.zone);
        }
    }

    /// The times over within the week, and after `from`, without their session, by the event's address.
    fn sessions(&self, from: i64) -> std::collections::BTreeMap<String, Vec<crate::agenda::Occurrence>> {
        let now = self.now.timestamp().as_second();
        crate::clients::view::unwritten_here(from.max(now - engine::NEWEST), now)
    }

    /// Whether a pass on this device can do something of a session not written: a notice is told
    /// by the one device that keeps them, which looks a week back itself.
    fn needs_sessions(&self, rule: &Rule) -> bool {
        hooks_sessions(rule) && crate::clients::view::session_kind(&self.config.clients).is_some() && (self.tells_here || rule.then.action != "tell" || Engine::fixed(rule, "level").is_some_and(|level| level != "now"))
    }

    /// What a rule would do to the current snapshot of one phase-3 object
    /// type, against this device's event memory. The memory and objects are
    /// only read; action callbacks run in Preview mode and write nothing.
    pub fn preview_items(&self, rule: &Rule, items: &[Item], memory: &Memory, tr: &Translator) -> Vec<Would> {
        let Some(kind) = declare::of(&rule.when.kind).filter(|decl| decl.read.is_some() && decl.happened.is_some()).map(|decl| decl.id) else {
            return Vec::new();
        };
        let mut rule = rule.clone();
        rule.on = true;
        if rule.problem().is_some() {
            return Vec::new();
        }

        let items = &*objects::one_of_each(items);
        let rules = [( &rule, engine::same(&rule) )];
        let now = self.now.timestamp().as_second();
        let moment = Moment { now, today: self.now.date(), zone: self.zone.clone() };
        let baseline = memory.looked.get(kind).is_none_or(|at| *at == 0 || rule.since > *at);
        let known: BTreeSet<(String, String)> = memory.seen.values().filter(|mark| !mark.digest.is_empty()).map(|mark| (mark.kind.clone(), mark.list.clone())).collect();
        let mut pass = Pass::new(&self.place);
        let mut present = BTreeSet::new();
        let mut places = BTreeSet::new();

        for original in items.iter().filter(|item| item.kind == kind) {
            present.insert(original.address.clone());
            places.insert((original.kind, original.list.clone()));
            let new_place = !matches!(original.kind, "note" | "text") && !known.contains(&(original.kind.to_string(), original.list.clone()));
            let first = memory.first.get(&original.address).copied().unwrap_or(if baseline || new_place { 0 } else { now });
            let before = if baseline { None } else { memory.seen.get(&original.address) };
            let changes_known = before.is_some_and(|mark| !mark.digest.is_empty());
            let mut item = original.clone();
            if item.created == 0 {
                item.created = first;
            }

            let Some(happened) = declare::of(kind).and_then(|decl| decl.happened) else { continue };
            for happening in happened(&item, before, &moment) {
                if happening.event != rule.when.event
                    || (happening.event == "changes" && !changes_known)
                    || happening.at < rule.since
                    || (happening.at < now - engine::NEWEST && !declare::lasting(kind, happening.event))
                {
                    continue;
                }
                let signal = Signal { kind, event: happening.event, object: happening.object, at: Some(happening.at), only: None };
                let hooked = self.hooked(&signal, &rules, Mode::Preview, &pass.work);
                if !hooked.is_empty() {
                    self.dispatch(&signal, &Subject::Item(&item), &hooked, Mode::Preview, &mut pass, tr);
                }
            }
        }

        if rule.when.event == "is-deleted" && !baseline {
            for (address, mark) in memory
                .seen
                .iter()
                .filter(|(address, mark)| mark.kind == kind && !present.contains(*address) && !mark.digest.is_empty())
            {
                let Some(item) = mark.item(address) else { continue };
                let happening = objects::deleted(address, &mark.digest, &moment);
                if happening.at < rule.since || happening.at < now - engine::NEWEST {
                    continue;
                }
                let signal = Signal { kind, event: happening.event, object: happening.object, at: Some(happening.at), only: None };
                let hooked = self.hooked(&signal, &rules, Mode::Preview, &pass.work);
                if !hooked.is_empty() {
                    self.dispatch(&signal, &Subject::Item(&item), &hooked, Mode::Preview, &mut pass, tr);
                }
            }
        }

        for act in self.acts.pending(now * 1000).into_iter().filter(|act| act.rule == rule.id) {
            let base = objects::base_of(&act.object);
            let Some(item) = items.iter().find(|item| item.address == base && item.kind == kind) else { continue };
            let Some(event) = declare::of(kind).and_then(|decl| decl.event(&rule.when.event)).map(|event| event.id) else { continue };
            // As in `on_items`: a session written since, or never marked (what an agent previews), is not said.
            if event == objects::SESSION && !objects::sessions_of(item).iter().any(|(object, _, _)| *object == act.object) {
                continue;
            }
            let signal = Signal { kind, event, object: act.object.clone(), at: Some(objects::at_of(&act.object).unwrap_or(act.at / 1000)), only: None };
            let hooked = self.hooked(&signal, &rules, Mode::Preview, &pass.work);
            if !hooked.is_empty() {
                self.dispatch(&signal, &Subject::Item(item), &hooked, Mode::Preview, &mut pass, tr);
            }
        }

        self.finish(pass, Mode::Preview, tr).1
    }

    /// The rules about what you keep (yours that run, and the presets the
    /// engine runs) over `items`, the objects of the types in `kinds` this
    /// device has: each object, each event its declaration says happened
    /// (against `memory`, what this device saw), raised as a signal to the
    /// rules manager; an object of those types no longer there, removed.
    /// The memory is written when it changed: the first look at a type
    /// records it and acts on nothing but what its state says (made, done,
    /// due, over, within the week and after the rule).
    pub fn on_items(&self, items: &[Item], kinds: &BTreeSet<&'static str>, memory: &mut Memory, tr: &Translator) -> Outcome {
        let mut empty = Outcome { problems: self.said_problems(tr), ..Outcome::default() };
        if !self.may_act() {
            return empty;
        }
        // Each list something is in, a calendar whose events are all in another one too.
        let places: BTreeSet<(&'static str, String)> = items.iter().filter(|i| kinds.contains(i.kind)).map(|i| (i.kind, i.list.clone())).collect();
        let items = &*objects::one_of_each(items);
        let presets = self.presets();
        let rules: Vec<(&Rule, String)> = self.rules.running().chain(&presets).filter(|r| kinds.contains(r.when.kind.as_str())).map(|r| (r, engine::same(r))).collect();
        let now = self.now.timestamp().as_second();
        let moment = Moment { now, today: self.now.date(), zone: self.zone.clone() };
        // Never looked: this pass records what is there and acts on no change nor first sight.
        let last_look = |kind: &str| memory.looked.get(kind).copied().filter(|at| *at != 0);
        let baselines: BTreeSet<&'static str> = kinds.iter().copied().filter(|k| last_look(k).is_none()).collect();
        // A rule newer than the last look (made again weeks later, or come from another device) never acts on what
        // changed meanwhile: this pass is its first look, and its own alone. The older rules act on each change.
        let newer = |r: &Rule| last_look(&r.when.kind).is_some_and(|at| r.since > at);
        let (new, old): (Vec<(&Rule, String)>, Vec<(&Rule, String)>) = rules.iter().cloned().partition(|(r, _)| newer(r));
        // When a thing without its own hour is first seen beside such a rule: as at the last look, so that no
        // later pass takes it for one made since the rule; no older than what the rules still act on.
        let sights: std::collections::BTreeMap<&'static str, i64> = kinds.iter().copied().filter(|k| new.iter().any(|(r, _)| r.when.kind == *k)).filter_map(|k| last_look(k).map(|at| (k, at.max(now - engine::NEWEST + 60)))).collect();
        // A rule about removals keeps each object's fields: what its conditions read once the object is gone.
        let whole: BTreeSet<String> = rules.iter().filter(|(r, _)| r.when.event == "is-deleted").map(|(r, _)| r.when.kind.clone()).collect();
        // The lists, calendars and address books this device saw things in. A thing in one it never saw (an
        // account or an address book switched on, a calendar shared with you) was there before: never "made"
        // now, unless it says when it was made, as a list switched off is no removal of each thing. A note's
        // folder is yours: a note in a new one is made.
        let known: BTreeSet<(String, String)> = memory.seen.values().filter(|m| !m.digest.is_empty()).map(|m| (m.kind.clone(), m.list.clone())).collect();
        let mut pass = Pass::new(&self.place);
        let mut present: BTreeSet<String> = BTreeSet::new();
        // An event whose copy seen standing can't be read for now, another one cancelled: as it was.
        let hidden = |item: &Item, memory: &Memory| {
            let Some(mark) = memory.seen.get(&item.address).filter(|m| item.kind == "event" && item.cancelled && m.list != item.list && m.memo.get("cancelled").map(String::as_str) == Some("no")) else { return false };
            crate::vdir::collections(crate::vdir::Kind::Calendars).iter().any(|c| format!("{}/{}", c.account, c.id) == mark.list && objects::unread_there(&c.dir, &item.address, mark))
        };
        // What prepares an appointment is cancelled with it (phase 28): an appointment gone from its calendar, or
        // one time of it left out, is a cancellation to those rules alone; to the others, a removal or a change.
        let cancels = rules.iter().any(|(r, _)| r.when.kind == "event" && r.then.action == "cancel-preparation");
        let prepared: BTreeSet<&str> = if cancels { items.iter().map(|i| i.time_of.as_str()).filter(|a| !a.is_empty()).collect() } else { BTreeSet::new() };
        let mut returned: Vec<(Item, &'static str, String, i64)> = Vec::new();
        for item in items.iter().filter(|i| kinds.contains(i.kind)) {
            present.insert(item.address.clone());
            if hidden(item, memory) {
                continue;
            }
            let first_look = baselines.contains(item.kind);
            // A text is one place: one restored onto a new phone is the one already seen (its fingerprint).
            let new_place = !matches!(item.kind, "note" | "text") && !known.contains(&(item.kind.to_string(), item.list.clone()));
            let first = *memory.first.entry(item.address.clone()).or_insert(if first_look || new_place { 0 } else { sights.get(item.kind).copied().unwrap_or(now) });
            let before = memory.seen.get(&item.address).cloned();
            let mut mark = Mark::of(item, whole.contains(item.kind));
            if item.kind == "event" {
                if cancels && !item.cancelled && (item.recurring || item.end > now) {
                    mark.ahead = Some(Ahead { title: item.title.clone(), start: item.start, end: item.end, repeats: item.recurring });
                }
                // Back in a calendar after it was gone from them: what it had cancelled is open again.
                if memory.gone.remove(&item.address).is_some_and(|gone| gone.confirmed) && !item.cancelled {
                    returned.push((item.clone(), "is-restored", "gone".into(), now));
                }
                if item.recurring && prepared.contains(item.address.as_str()) {
                    let was = before.as_ref().and_then(|b| b.out.clone());
                    // A copy that does not read now: what was seen before stays, compared at the next pass.
                    let out = objects::times_out_of(item, &self.zone).or_else(|| was.clone());
                    if let (Some(was), Some(out)) = (was.filter(|_| !item.cancelled), &out) {
                        let at = objects::change_stamp(item.modified, now);
                        returned.extend(out.iter().filter(|rid| !was.contains(rid)).map(|rid| (item.clone(), "is-cancelled", objects::time_key(rid), at)));
                        returned.extend(was.iter().filter(|rid| !out.contains(rid)).map(|rid| (item.clone(), "is-restored", objects::time_key(rid), now)));
                    }
                    mark.out = out;
                }
            }
            memory.seen.insert(item.address.clone(), mark);
            if rules.is_empty() {
                continue;
            }
            // Made without saying when: when this device first saw it (0 at the first look: never "made" then).
            let mut item = item.clone();
            if item.created == 0 {
                item.created = first;
            }
            let Some(happened) = declare::of(item.kind).and_then(|t| t.happened) else { continue };
            let before = if first_look { None } else { before };
            // A mark kept before phase 3 knows an event's start, not its digest: no change is read against it.
            let changes_known = before.as_ref().is_some_and(|b| !b.digest.is_empty());
            for (hooks, before) in [(&old, before.as_ref()), (&new, None)] {
                if hooks.is_empty() {
                    continue;
                }
                for happening in happened(&item, before, &moment) {
                    if happening.event == "changes" && !(changes_known && before.is_some()) {
                        continue;
                    }
                    let signal = Signal { kind: item.kind, event: happening.event, object: happening.object, at: Some(happening.at), only: None };
                    let hooked = self.hooked(&signal, hooks, Mode::Arrival, &pass.work);
                    if !hooked.is_empty() {
                        self.dispatch(&signal, &Subject::Item(&item), &hooked, Mode::Arrival, &mut pass, tr);
                    }
                }
            }
        }
        // An appointment whose file is there and can't be read for now: as it was, never gone.
        if kinds.contains("event") && memory.seen.iter().any(|(address, mark)| mark.kind == "event" && !present.contains(address)) {
            let folders: Vec<(String, PathBuf)> = crate::vdir::collections(crate::vdir::Kind::Calendars).into_iter().map(|c| (format!("{}/{}", c.account, c.id), c.dir)).collect();
            for (address, mark) in memory.seen.iter().filter(|(_, mark)| mark.kind == "event") {
                if !present.contains(address) && folders.iter().any(|(id, dir)| *id == mark.list && objects::unread_there(dir, address, mark)) {
                    present.insert(address.clone());
                }
            }
        }
        // What this device saw of these types, no longer there: removed, where its list or folder still
        // is (an account switched off, an address book gone, is no removal of each card).
        let gone: Vec<(String, Mark)> = memory
            .seen
            .iter()
            .filter(|(address, mark)| kinds.iter().any(|k| *k == mark.kind) && !present.contains(*address) && (mark.digest.is_empty() || places.iter().any(|(k, l)| *k == mark.kind && *l == mark.list)))
            .map(|(a, m)| (a.clone(), m.clone()))
            .collect();
        // An appointment to come, gone while its calendar is still here (the last one of it too): kept until its
        // calendar was read whole since, so that one moved to another calendar, or half fetched, cancels nothing.
        let calendars: Vec<(String, PathBuf)> = if cancels { crate::vdir::collections(crate::vdir::Kind::Calendars).into_iter().map(|c| (format!("{}/{}", c.account, c.id), c.dir.clone())).collect() } else { Vec::new() };
        if kinds.contains("event") && !baselines.contains("event") {
            for (address, mark) in memory.seen.iter().filter(|(address, mark)| mark.kind == "event" && !present.contains(*address)) {
                if let Some(ahead) = mark.ahead.as_ref().filter(|a| a.repeats || a.end > now)
                    && calendars.iter().any(|(id, _)| *id == mark.list)
                {
                    memory.gone.entry(address.clone()).or_insert_with(|| Gone { list: mark.list.clone(), ahead: ahead.clone(), at: now, confirmed: false });
                }
            }
        }
        memory.gone.retain(|_, gone| now - gone.at < objects::GONE_KEPT);
        for (address, gone) in memory.gone.iter_mut().filter(|(_, gone)| cancels && !gone.confirmed) {
            let Some((_, dir)) = calendars.iter().find(|(id, _)| *id == gone.list) else { continue };
            let pull = crate::moves::Pull::of_with(&dir.join("gone.ics"), self.local_pull);
            if !pull.syncs || pull.began.is_some_and(|began| began > gone.at) {
                gone.confirmed = true;
                returned.push((gone.item(address), "is-cancelled", "gone".into(), gone.at));
            }
        }
        for (item, event, key, at) in &returned {
            if baselines.contains(item.kind) {
                continue;
            }
            let action = if *event == "is-cancelled" { "cancel-preparation" } else { "restore-preparation" };
            let signal = Signal { kind: "event", event, object: objects::moment_object(&item.address, event, key), at: Some(*at), only: Some(("task", action)) };
            let hooked = self.hooked(&signal, &old, Mode::Arrival, &pass.work);
            if !hooked.is_empty() {
                self.dispatch(&signal, &Subject::Item(item), &hooked, Mode::Arrival, &mut pass, tr);
            }
        }
        // Seen gone for good only once kept above: one whose calendar holds nothing more is no removal to the others.
        for address in memory.gone.keys().filter(|a| !present.contains(*a)) {
            if let Some(mark) = memory.seen.get_mut(address) {
                mark.ahead = None;
            }
        }
        for (address, mark) in gone {
            memory.seen.remove(&address);
            memory.first.remove(&address);
            if baselines.contains(mark.kind.as_str()) || rules.is_empty() || mark.digest.is_empty() {
                continue;
            }
            let Some(item) = mark.item(&address) else { continue };
            let happening = objects::deleted(&address, &mark.digest, &moment);
            let signal = Signal { kind: item.kind, event: happening.event, object: happening.object, at: Some(happening.at), only: None };
            let hooked = self.hooked(&signal, &old, Mode::Arrival, &pass.work);
            if !hooked.is_empty() {
                self.dispatch(&signal, &Subject::Item(&item), &hooked, Mode::Arrival, &mut pass, tr);
            }
        }
        // What waits on a moment of one of these things (a change, a move, a box ticked: raised once), a notice in a
        // pause or a list you could not write then: tried again at each pass for a week while the thing is here, as
        // mail's are (`Engine::retry`). What a state says (made, done, due) is raised again by itself.
        for act in self.acts.pending(now * 1000) {
            let base = objects::base_of(&act.object);
            if base == act.object {
                continue;
            }
            let Some((rule, same)) = rules.iter().find(|(r, _)| r.id == act.rule) else { continue };
            // An appointment gone from its calendar: as this device kept it.
            let kept = memory.gone.get(base).filter(|gone| gone.confirmed && rule.then.action == "cancel-preparation").map(|gone| gone.item(base));
            let Some(item) = items.iter().find(|i| i.address == base && kinds.contains(i.kind)).or(kept.as_ref()) else { continue };
            let Some(event) = declare::of(item.kind).and_then(|t| t.event(&rule.when.event)).map(|e| e.id) else { continue };
            // A session written since, its appointment cancelled: no longer to say.
            if event == objects::SESSION && !objects::sessions_of(item).iter().any(|(object, _, _)| *object == act.object) {
                continue;
            }
            // A moment's own act (`dispatch::once_object`) keeps its moment: what it stamps is the same at each try.
            let signal = Signal { kind: item.kind, event, object: act.object.clone(), at: Some(objects::at_of(&act.object).unwrap_or(act.at / 1000)), only: None };
            let hooked = self.hooked(&signal, &[(*rule, same.clone())], Mode::Retry, &pass.work);
            if !hooked.is_empty() {
                self.dispatch(&signal, &Subject::Item(item), &hooked, Mode::Retry, &mut pass, tr);
            }
        }
        for kind in kinds {
            memory.looked.insert((*kind).to_string(), now);
        }
        let (mut out, _) = self.finish(pass, Mode::Arrival, tr);
        // What a rule wrote is no change for the next pass: its objects read again and remembered as they are now.
        let written: BTreeSet<String> = out.done.iter().filter(|d| d.act.wrote).flat_map(|d| [objects::base_of(&d.act.result).to_string(), objects::base_of(&d.act.object).to_string()]).collect();
        if !written.is_empty() {
            let mut own: Vec<Act> = Vec::new();
            // A preparation cancelled with its appointment (phase 28) may have a time block to come: the preset
            // that frees it (B.6) hears it at the next pass, this device's memory left as it was for that.
            let cancelled: BTreeSet<&str> = out.done.iter().filter(|d| d.act.wrote && d.act.act == "unprepared").map(|d| d.act.result.as_str()).collect();
            for item in objects::one_of_each(&(self.reread)(kinds)).iter().filter(|i| written.contains(&i.address)) {
                // What the write itself raised (a change, a move, a date put off, a box ticked), named from the new
                // state as every device names it, is recorded done for each rule hooked on it: a device that
                // receives the write and compares it with what it saw before acts on it no more than this one,
                // whose memory takes the write in (`Act::object` alone, no act: never said, never taken back).
                if let (Some(before), Some(happened)) = (memory.seen.get(&item.address), declare::of(item.kind).and_then(|t| t.happened)) {
                    for happening in happened(item, Some(before), &moment).into_iter().filter(|h| h.object != item.address) {
                        for (rule, _) in rules.iter().filter(|(r, _)| r.when.kind == item.kind && r.when.event == happening.event) {
                            if cancelled.contains(item.address.as_str()) && rule.then.kind == "event" && rule.then.action == "end" {
                                continue;
                            }
                            let object = crate::wiring::dispatch::once_object(rule, happening.event, &happening.object, Some(happening.at));
                            own.push(Act { at: now * 1000, rule: rule.id.clone(), object, ..Act::default() });
                        }
                    }
                }
                memory.first.entry(item.address.clone()).or_insert(now);
                if !cancelled.contains(item.address.as_str()) || !memory.seen.contains_key(&item.address) {
                    let was = memory.seen.get(&item.address);
                    let mark = Mark { ahead: was.and_then(|m| m.ahead.clone()), out: was.and_then(|m| m.out.clone()), ..Mark::of(item, whole.contains(item.kind)) };
                    memory.seen.insert(item.address.clone(), mark);
                }
            }
            if let Err(e) = acts::append(&self.place.log(), &own) {
                out.problems.push(e);
            }
        }
        if let Err(e) = memory.save() {
            out.problems.push(e);
        }
        match memory.next_moment(now, &self.zone) {
            Some(next) => {
                let _ = crate::files::write(memory.next_path(), next.to_string());
            }
            None => {
                let _ = crate::files::remove_file(memory.next_path());
            }
        }
        empty.done = out.done;
        empty.notices = out.notices;
        empty.refused = out.refused;
        empty.timer_stopped = out.timer_stopped;
        empty.unfinished = out.unfinished;
        empty.problems.extend(out.problems);
        empty
    }

    /// `on_items` over the objects this device has of the types a rule
    /// watches (`read`), the memory read and written under its file's lock:
    /// the window's minute and the phone's background step never pass at
    /// once (two would both see one change). The signals raised meanwhile
    /// are taken: this pass reads what they named.
    pub fn on_items_here(&self, tr: &Translator) -> Outcome {
        let presets = self.presets();
        let kinds = watched(self.rules.running().chain(&presets));
        let _ = crate::wiring::signals::take();
        if kinds.is_empty() {
            return Outcome::default();
        }
        // Before the lock: the clients' files are many.
        let sessions = if self.rules.running().chain(&presets).any(|r| self.needs_sessions(r)) { self.sessions(engine::sessions_since()) } else { Default::default() };
        let path = Memory::path();
        // Refused, nothing acts this time: the next pass, a minute later,
        // sees the same memory and acts once.
        let acted: Result<Outcome, crate::filelock::LockRefused> = crate::filelock::with_lock(&path, || {
            let mut memory = Memory::load(&path);
            let mut items = (self.reread)(&kinds);
            objects::mark_sessions(&mut items, &sessions, &self.zone);
            Ok(self.on_items(&items, &kinds, &mut memory, tr))
        });
        acted.unwrap_or_else(|refused| {
            eprintln!("sioul: rules: {refused}");
            Outcome::default()
        })
    }
}

#[cfg(test)]
#[path = "items_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "followed_tests.rs"]
mod followed_tests;

#[cfg(test)]
#[path = "timer_tests.rs"]
mod timer_tests;

#[cfg(test)]
#[path = "turns_tests.rs"]
mod turns_tests;
