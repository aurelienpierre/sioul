// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Phase 8: the presets kept on every device at once (do-not-disturb's
//! reasons, a series' pauses), on by default as the behaviour they replace
//! was, and "the latest act wins" between a preset and a press. Stand-ins only.

use crate::config::Config;
use crate::everywhere::{Sources, State, Switch, Why, now};
use crate::wiring::acts::Act;
use crate::wiring::engine::Place;
use crate::wiring::{call, declare, dispatch, engine};
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-wiring-everywhere-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn settings(text: &str) -> Config {
    toml::from_str(text).unwrap()
}

/// Every preset that runs by itself, engine or every device, is on in a
/// fresh install as the behaviour it replaces always was: the ones that only
/// came with your word (a site's file kept, the away reply, do-not-disturb
/// while you sleep or are busy) keep the default they always had, off.
#[test]
fn a_new_install_has_every_preset_that_replaces_what_ran_by_itself_on() {
    let fresh = settings("");
    // Off until said (`declare::OFF_UNTIL_SAID`): the ones that came with your word, and the
    // notices that are new and for whoever wants them (C.14 `dry-gone-told`, docs/rules.md).
    let off_before: Vec<&str> = ["dnd-sleep", "dnd-busy"].into_iter().chain(declare::OFF_UNTIL_SAID.iter().copied()).collect();
    let running: Vec<declare::Preset> = declare::presets().into_iter().filter(|p| p.runs == "engine" || declare::EVERYWHERE_PRESETS.contains(&p.id)).collect();
    assert!(running.iter().any(|p| declare::EVERYWHERE_PRESETS.contains(&p.id) && p.runs == "as-today"), "phase 8 keeps some on every device, each by its module");
    for preset in &running {
        assert_eq!(call::preset_on(&fresh, preset.id), !off_before.contains(&preset.id), "{}", preset.id);
    }
    assert_eq!(declare::EVERYWHERE_PRESETS, ["dnd-pauses", "dnd-sleep", "dnd-busy", "series-paused", "first-meal-follows-waking", "nap-follows-meal", "meals-keep-spacing", "reading-lightens-day", "reading-starts-day", "short-night-said"]);
    assert!(declare::EVERYWHERE_PRESETS.iter().all(|id| running.iter().any(|p| p.id == *id && p.runs == "as-today")));
    // Never offered as a rule of yours yet, never run by the engine, never recorded.
    for preset in running.iter().filter(|p| declare::EVERYWHERE_PRESETS.contains(&p.id)) {
        assert!(!preset.offered && declare::everywhere(&preset.rule.then.kind, &preset.rule.then.action), "{}", preset.id);
        assert_eq!(preset.rule.problem(), Some("rules-problem-everywhere"), "{}", preset.id);
    }
    assert!(engine::presets_on(&fresh).iter().all(|r| !declare::EVERYWHERE_PRESETS.contains(&r.preset.as_str())));
}

/// A payment service's proven message counted as its account's line (F.11)
/// ships off (review R-MONEY-1, 28 December 2026): a fresh install and an
/// upgrade with no word of it leave it off, the Rules page shows it off, and
/// the person's own `on` turns it on.
#[test]
fn a_processor_s_message_counted_ships_off_until_turned_on() {
    let id = declare::PROCESSOR_MAIL_COUNTED;
    assert!(declare::OFF_UNTIL_SAID.contains(&id));
    let fresh = settings("");
    assert!(!call::preset_on(&fresh, id), "a fresh install: off");
    let upgrade = settings("[presets.supplies-used]\non = true\n");
    assert!(!call::preset_on(&upgrade, id), "an upgrade that never said it: off");
    let preset = declare::presets().into_iter().find(|p| p.id == id).expect("F.11 declared");
    assert!(!call::kept_by_module(&fresh, &preset).expect("kept by its module").on, "the Rules page shows it off");
    let on = settings(&format!("[presets.{id}]\non = true\n"));
    assert!(call::preset_on(&on, id), "turned on by the person");
    assert!(call::kept_by_module(&on, &preset).expect("kept by its module").on);
}

/// An upgrade keeps what ran: each reason of do-not-disturb is on exactly when
/// its switch was, and off when you had turned it off there; the series' pauses,
/// which always ran, are on. Here every `[dnd]` key is written; an upgrade
/// from a settings file with no `[dnd]` at all reads as a new install does
/// (`settings("")`, the test above).
#[test]
fn an_upgrade_keeps_what_ran_and_what_you_turned_off() {
    let before = settings("[dnd]\nsleep = true\npauses = false\nfocus = true\n");
    assert!(call::preset_on(&before, "dnd-sleep") && call::preset_on(&before, "dnd-busy"));
    assert!(!call::preset_on(&before, "dnd-pauses"), "turned off through its old switch: off");
    assert!(call::preset_on(&before, "series-paused"), "it always ran");
    // A `[presets]` line for a reason with a switch of its own changes nothing: the switch is the one truth.
    let stray = settings("[dnd]\nsleep = false\n[presets.dnd-sleep]\non = true\n");
    assert!(!call::preset_on(&stray, "dnd-sleep"));
    let off = settings("[presets.series-paused]\non = false\n");
    assert!(!call::preset_on(&off, "series-paused") && !crate::series::kept(&off));
}

/// An older device (phase 7) reads do-not-disturb's reasons from `[dnd]`
/// alone: the preset's switch writes there, and a change an older device
/// makes there is the preset's at once.
#[test]
fn an_older_device_reads_and_writes_the_same_switch() {
    let dir = scratch("older");
    let path = dir.join("config.toml");
    std::fs::write(&path, "[dnd]\nsleep = false\n").unwrap();
    // The Rules page's switch (the app's `preset_switched`) writes the old key.
    crate::config::set_value(&path, declare::old_switch("dnd-sleep").unwrap(), &crate::config::SettingValue::Bool(true)).unwrap();
    let read: Config = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(read.dnd.sleep, "what a phase-7 device reads");
    assert!(call::preset_on(&read, "dnd-sleep"));
    // The older device turns it off in What reaches you: the preset follows.
    crate::config::set_value(&path, "dnd.sleep", &crate::config::SettingValue::Bool(false)).unwrap();
    let read: Config = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(!call::preset_on(&read, "dnd-sleep"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Do-not-disturb, a preset then a press, on two devices: sleep begins and
/// the preset holds it on every device; you turn it off on the phone, which
/// writes the shared switch; the computer, reading that file with its clock
/// five minutes behind, keeps it off until you wake. A busy stretch that
/// begins after the press, by the computer's clock, holds again on both; a
/// press on the computer then holds it off on both. The rule's Undo does
/// nothing (nothing recorded to take back); the next night holds again.
#[test]
fn do_not_disturb_a_preset_then_a_press_on_two_devices() {
    let config = settings("[dnd]\nsleep = true\nfocus = true\n");
    assert!(call::preset_on(&config, "dnd-sleep") && call::preset_on(&config, "dnd-busy"));
    let reasons = config.dnd.clone();
    let night = Sources { sleep: Some((1_000, 30_000)), ..Sources::default() };
    assert!(now(&reasons, &night, None, 2_000).has(Why::Sleep), "the preset holds on every device");
    // The phone's press, at 5 000 s by its clock, written into the switch's file (a table per device).
    let shared = scratch("dnd-two-devices");
    let file = shared.join("do-not-disturb.toml");
    let mut phone = Switch::load(&file);
    phone.press_state("phone", State::Usual, 0, false, 5_000_000, "");
    phone.save(&file).unwrap();
    // The computer reads the same file, as the sharing brings it; its clock is five minutes behind.
    const SKEW: i64 = 300;
    let desk = Switch::load(&file);
    assert_eq!(desk.latest(), phone.latest(), "one press, read alike");
    for (device, table, behind) in [("phone", &phone, 0), ("desk", &desk, SKEW)] {
        assert!(!now(&reasons, &night, table.latest().as_ref(), 6_000 - behind).on(), "{device}: your press stands");
        assert!(!now(&reasons, &night, table.latest().as_ref(), 29_000 - behind).on(), "{device}: until the night ends");
    }
    // A busy stretch begins 60 s after the press by the computer's clock: a reason that begins after a press holds again.
    let busy = Sources { sleep: night.sleep, busy: Some((5_060, 9_000)), ..Sources::default() };
    for (device, table, behind) in [("phone", &phone, 0), ("desk", &desk, SKEW)] {
        assert!(now(&reasons, &busy, table.latest().as_ref(), 5_400 - behind).has(Why::Busy), "{device}: the busy stretch holds");
    }
    // You turn it off on the computer at 5 200 s by its clock; the phone reads the file and agrees.
    let mut desk = desk;
    desk.press_state("desk", State::Usual, 0, false, 5_200_000, "");
    desk.save(&file).unwrap();
    let phone_reads = Switch::load(&file);
    for (device, table, behind) in [("phone", &phone_reads, 0), ("desk", &desk, SKEW)] {
        assert!(!now(&reasons, &busy, table.latest().as_ref(), 5_600 - behind).on(), "{device}: the latest press stands");
    }
    let press = phone_reads.latest();
    // The rule's Undo: a state kept on every device records no act, so an act named after it puts nothing back.
    let dir = scratch("dnd-undo");
    let place = Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("links.toml"), topics: dir.join("topics") };
    let no_list = |_: &str| None;
    let no_lists = Vec::new;
    let undoing = dispatch::Undoing { place: &place, places: None, find_list: &no_list, all_lists: &no_lists, now_ms: 7_000_000 };
    let act = Act { at: 1_000, rule: "preset:dnd-sleep".into(), object: "sioul:clock/sleep#moment-begins-1000".into(), act: "do-not-disturb".into(), wrote: true, ..Act::default() };
    assert_eq!(dispatch::put_back(&act, &undoing), Err("rules-act-no-undo".to_string()));
    assert_eq!(Switch::load(&file).latest(), press, "the switch untouched");
    assert!(!now(&reasons, &busy, Switch::load(&file).latest().as_ref(), 8_000).on());
    // Its next trigger: the next night holds again, your press of yesterday notwithstanding.
    let next = Sources { sleep: Some((90_000, 120_000)), ..Sources::default() };
    assert!(now(&reasons, &next, press.as_ref(), 91_000).has(Why::Sleep));
    // Off through its switch, no night holds.
    let off = settings("[dnd]\nsleep = false\n");
    assert!(!call::preset_on(&off, "dnd-sleep") && !now(&off.dnd, &night, None, 2_000).on());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&shared);
}

/// A series' pauses, the rule's Undo: nothing recorded, nothing taken back
/// (the series' own test, `series::tests::a_time_put_back_by_hand_stays_put_back_on_every_device`,
/// shows your press standing across devices).
#[test]
fn a_series_pause_records_nothing_to_take_back() {
    let dir = scratch("pause-undo");
    let place = Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("links.toml"), topics: dir.join("topics") };
    let no_list = |_: &str| None;
    let no_lists = Vec::new;
    let undoing = dispatch::Undoing { place: &place, places: None, find_list: &no_list, all_lists: &no_lists, now_ms: 7_000_000 };
    let act = Act { at: 1_000, rule: "preset:series-paused".into(), object: "sioul:event/swimming".into(), act: "pause".into(), wrote: true, ..Act::default() };
    assert_eq!(dispatch::put_back(&act, &undoing), Err("rules-act-no-undo".to_string()));
    assert!(declare::everywhere("event", "pause") && !declare::by_engine("event", "pause"));
    assert_eq!(declare::after("event", "pause"), ["clock/day-comes"]);
    assert_eq!(declare::after("none", "do-not-disturb"), ["clock/moment-begins"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every preset the audit leaves to its module is never offered, and the
/// declarations nothing needs any more wait as not planned (`NOT_PLANNED`), not offered either.
#[test]
fn what_stays_its_module_s_is_never_offered() {
    for preset in declare::presets().into_iter().filter(|p| declare::RUN_ELSEWHERE.contains(&p.id)) {
        assert!(!preset.offered && preset.runs == "as-today", "{}", preset.id);
    }
    assert!(declare::presets().iter().all(|p| p.id != "site-announced"), "a button, not an act: no preset");
    let message = declare::of("message").unwrap();
    assert!(!declare::available(message.event("is-said-spam").unwrap().phase));
    assert!(!declare::available(message.field("spam").unwrap().phase) && !declare::available(message.field("folder").unwrap().phase));
    for (kind, action) in [("message", "never-topic"), ("message", "tie-to-task"), ("task", "estimate"), ("movement", "join")] {
        assert!(!declare::available(declare::of(kind).unwrap().action(action).unwrap().phase), "{kind}/{action}");
    }
}

/// Item 7: what Sioul's modules keep by themselves is legible on the Rules
/// page. Each preset still kept by its module (`RUN_ELSEWHERE`, the codes'
/// notice beside its own, each phone's screening) is a ↗ row: its sentence
/// named in English and French, never offered, never a preset of the engine's.
#[test]
fn each_preset_its_module_keeps_is_a_kept_row_with_its_sentence() {
    let presets = declare::presets();
    let fresh = Config::default();
    let (en, fr) = (crate::i18n::Translator::new("en"), crate::i18n::Translator::new("fr"));
    for id in declare::RUN_ELSEWHERE.iter().chain(declare::BESIDE_ITS_OWN).chain(call::KEPT_ALSO) {
        let preset = presets.iter().find(|p| p.id == *id).unwrap_or_else(|| panic!("{id} is a preset"));
        assert!(call::kept_by_module(&fresh, preset).is_some(), "{id} is kept by its module");
        assert!(!preset.offered, "{id} is never offered as a rule");
        for tr in [&en, &fr] {
            let sentence = tr.own(&format!("rule-preset-{id}")).unwrap_or_default();
            assert!(sentence.len() > 20 && !sentence.contains("rule-preset"), "{id}: a sentence of its own, {sentence:?}");
        }
    }
    // What the engine runs, and what every device keeps, are rows of their own.
    for preset in presets.iter().filter(|p| declare::BY_ENGINE.contains(&p.id) || declare::EVERYWHERE_PRESETS.contains(&p.id)) {
        assert_eq!(call::kept_by_module(&fresh, preset), None, "{}", preset.id);
    }
}

/// The presets that are reminders are still declared and kept by their
/// module, each the row of an automatic reminder (`remindpresets`), so that
/// the Rules page, which draws actions only, can leave them out.
#[test]
fn the_reminders_presets_are_declared_and_each_an_automatic_reminder() {
    let presets = declare::presets();
    for (id, reminder) in call::REMINDERS.iter().zip(["wait-over", "date-asked", "time-to-leave"]) {
        let preset = presets.iter().find(|p| p.id == *id).unwrap_or_else(|| panic!("{id} is still declared"));
        assert!(call::kept_by_module(&Config::default(), preset).is_some(), "{id} is still kept by its module");
        assert!(crate::remindpresets::find(reminder).is_some_and(|p| p.elsewhere.is_empty()), "{reminder} is a row of the reminders' list");
    }
}

/// A reply following its conversation's project is still Sioul's, declared
/// and kept by its module, only never drawn on the Rules page (design of
/// 11 December 2026, §3.3): the page's own test checks it gives no row.
#[test]
fn the_conversation_s_project_is_kept_by_its_module_and_never_drawn() {
    let presets = declare::presets();
    for id in call::NOT_DRAWN {
        let preset = presets.iter().find(|p| p.id == *id).unwrap_or_else(|| panic!("{id} is still declared"));
        assert!(declare::RUN_ELSEWHERE.contains(id), "{id} is still its module's");
        assert!(call::kept_by_module(&Config::default(), preset).is_some(), "{id} is still kept by its module");
        assert!(!preset.offered, "{id} is never offered");
    }
}

/// Review M1: each ↗ row with a switch reads its module's true switch, as a
/// fresh install has it and once that switch is turned off; each without one
/// says always on and opens its details, or nothing.
#[test]
fn each_kept_row_follows_its_module_s_switch() {
    let presets = declare::presets();
    let row = |config: &Config, id: &str| call::kept_by_module(config, presets.iter().find(|p| p.id == id).unwrap()).unwrap();
    let fresh = Config::default();
    let mut shared = Config::default();
    shared.agenda.availabilities.push(crate::availability::Availability::default());
    // (preset, its switch, on as shipped, a config that turns it the other way)
    let cases: [(&str, &str, bool, Config); 7] = [
        // As shipped the filter flags spam and doubts: it acts.
        ("spam-filter-moves", "spam.actions", true, settings("[spam]\naction_spam = \"nothing\"\naction_unsure = \"nothing\"\n")),
        ("proven-mail-brought-back", "spam.proven", true, settings("[spam]\nproven = \"nothing\"\n")),
        ("spam-leaves-list", "mail.leave_on_spam", true, settings("[mail]\nleave_on_spam = false\n")),
        ("wait-over-told", "reminders.waits", true, settings("[reminders]\nwaits = false\n")),
        ("date-asked-reminded", "reminders.asked_days", true, settings("[reminders]\nasked_days = 0\n")),
        ("event-reminded", "reminders.before_event", true, settings("[reminders]\nbefore_event = 0\n")),
        // Nothing mirrored until an availability is shared.
        ("availability-mirrored", "availability", false, shared),
    ];
    for (id, key, shipped, turned) in &cases {
        let kept = row(&fresh, id);
        assert_eq!((kept.on, kept.switch, kept.open), (*shipped, Some(*key), Some(*key)), "{id} as shipped");
        assert_eq!(row(turned, id).on, !shipped, "{id} follows {key}");
    }
    // New mail's switch is an exception of What reaches you: its row opens your exceptions there.
    assert_eq!(row(&fresh, "new-mail-told"), call::KeptByModule { on: true, switch: Some("reminders.mail"), open: Some("attention.own") });
    assert!(!row(&settings("[reminders]\nmail = false\n"), "new-mail-told").on, "new-mail-told follows reminders.mail");
    // A flag of spam alone, or proven mail marked, still acts.
    assert!(row(&settings("[spam]\naction_spam = \"flag\"\naction_unsure = \"nothing\"\n"), "spam-filter-moves").on);
    assert!(row(&settings("[spam]\nproven = \"mark\"\n"), "proven-mail-brought-back").on);
    // No switch: always on, opening its details where it has some.
    for (id, open) in [("conflict-said", Some("conflicts")), ("calls-screened", Some("devices.calls")), ("github-mail", None), ("plan-fills-days", None), ("codes-told", None)] {
        assert_eq!(row(&fresh, id), call::KeptByModule { on: true, switch: None, open }, "{id}");
    }
}

/// Review, contested rows B.4 and D.1: a bigger task closed with its last
/// step and an appointment's preparation set aside keep their switch, on as
/// shipped (what they always did), off once said; since phase 12 the engine
/// runs them (their row a preset's, no longer a module's ↗) under that switch.
#[test]
fn a_bigger_task_closed_and_a_preparation_set_aside_have_their_switch() {
    let presets = declare::presets();
    let fresh = Config::default();
    assert!(crate::composed::closes_bigger(&fresh) && crate::pairs::sets_aside(&fresh), "on as shipped");
    let off = settings("[presets.bigger-task-closes]\non = false\n[presets.preparation-set-aside]\non = false\n");
    assert!(!crate::composed::closes_bigger(&off) && !crate::pairs::sets_aside(&off), "off once said");
    for id in [crate::composed::BIGGER_TASK_CLOSES, crate::pairs::PREPARATION_SET_ASIDE] {
        let preset = presets.iter().find(|p| p.id == id).unwrap();
        assert!(call::kept_by_module(&fresh, preset).is_none() && preset.runs == "engine", "{id}: the engine's");
        assert!(engine::presets_on(&fresh).iter().any(|r| r.preset == id) && !engine::presets_on(&off).iter().any(|r| r.preset == id), "{id}: its switch");
    }
}

/// The day that follows what was said (phase 23): three rows of the Rules
/// page kept on every device, on as Sioul ships them, each off by its own
/// switch, their minutes from `[presets.<id>.params]`; the chain reads them
/// once from the settings (`needs::ChainRules::of`). A rule of one's own with
/// their actions is refused, as do-not-disturb's.
#[test]
fn the_day_s_three_presets_are_rows_with_their_switches() {
    use crate::needs::{ChainRules, FIRST_MEAL_FOLLOWS_WAKING, MEALS_KEEP_SPACING, NAP_FOLLOWS_MEAL};
    let fresh = settings("");
    for id in [FIRST_MEAL_FOLLOWS_WAKING, NAP_FOLLOWS_MEAL, MEALS_KEEP_SPACING] {
        assert!(call::preset_on(&fresh, id), "{id}");
        let preset = declare::presets().into_iter().find(|p| p.id == id).expect(id);
        assert_eq!((preset.runs, preset.offered, preset.rule.problem()), ("as-today", false, Some("rules-problem-everywhere")), "{id}");
    }
    assert_eq!(ChainRules::of(&fresh), ChainRules::shipped());
    let off = settings("[presets.nap-follows-meal]\non = false\n[presets.meals-keep-spacing.params]\nleast_gap = \"150\"\n[presets.first-meal-follows-waking.params]\nwithin = \"90\"\n");
    let rules = ChainRules::of(&off);
    assert_eq!((rules.first_meal_follows, rules.nap_follows, rules.keep_spacing), (Some(90), None, Some(150)));
    let limit = settings("[presets.nap-follows-meal.params]\nnot_after = \"16:30\"\n");
    assert_eq!(ChainRules::of(&limit).nap_not_after, Some(jiff::civil::Time::constant(16, 30, 0, 0)));
    assert!(declare::everywhere("none", "follow") && declare::everywhere("none", "keep-spacing"));
    assert!(declare::PHASE >= declare::NEEDS, "phase 23 is run");
}
