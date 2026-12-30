// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The rules that act on the server at each fetch (phase 7): mail's filters
//! folded keep doing what they did, in their order; a rule acts once on a
//! message across devices; a deletion never reaches mail the Porch holds; an
//! automatic reply answers a person once per period, and never a robot, a
//! list, a newsletter, spam, your own mail or mail not addressed to you
//! (RFC 3834). Invented names only: a friend at friend.example, you at
//! you.example.org.

use super::*;
use crate::card::Card;
use crate::config::Priority;
use crate::porch::{Lane, Reason, Senders, Triaged};
use crate::rules::{Act as FilterAct, Condition as FilterCondition, Field, Filter, Join as FilterJoin, Test};
use crate::trust::Trust;
use crate::wiring::acts::Acts;
use crate::wiring::store::{Condition, Join, Param, Rule, Then, When};

const YOU: &str = "you@you.example.org";

fn config() -> Config {
    config_with("")
}

fn config_with(more: &str) -> Config {
    toml::from_str(&format!("language = \"en\"\n{more}\n[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"{YOU}\"\nname = \"Sam Example\"\n")).unwrap()
}

/// Days off from 20 December to 3 January.
fn config_off() -> Config {
    let mut config = config();
    config.time_off = toml::from_str::<Config>("[[time_off]]\nfrom = 2026-12-20\nuntil = 2027-01-03\n").unwrap().time_off;
    config
}

/// 22 December 2026, noon UTC: during the days off.
fn noon() -> jiff::Zoned {
    "2026-12-22T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
}

/// A message to you, from `from`, with `more` header lines.
fn mail(n: u32, from: &str, more: &str) -> Card {
    mail_about(n, from, "Dinner", more)
}

fn mail_about(n: u32, from: &str, subject: &str, more: &str) -> Card {
    let raw = format!("From: \"A Friend\" <{from}>\nTo: {YOU}\nSubject: {subject}\nMessage-ID: <m{n}@friend.example>\nDate: Tue, 22 Dec 2026 10:00:00 +0000\n{more}\nhello\n");
    let mut card = Card::from_bytes(raw.replace('\n', "\r\n").as_bytes()).unwrap();
    card.account = Some("home".into());
    card.path = Some(std::path::PathBuf::from(format!("/nowhere/home/INBOX/cur/m{n}")));
    card
}

fn judged(card: Card, lane: Lane) -> Triaged {
    Triaged { card, lane, trust: Trust::Verified, code: None, reasons: Vec::new(), priority: Priority::Average, checks: None, assessment: None }
}

fn friend(n: u32) -> Triaged {
    judged(mail(n, "friend@friend.example", ""), Lane::People)
}

fn rule(id: &str, action: &str, with: &[(&str, Param)], conditions: Vec<Condition>) -> Rule {
    Rule {
        id: id.into(),
        on: true,
        when: When { kind: "message".into(), event: "arrives".into(), join: Join::All, conditions },
        then: Then { kind: "message".into(), action: action.into(), with: with.iter().map(|(k, v)| (k.to_string(), v.clone())).collect() },
        ..Rule::default()
    }
}

fn from_has(text: &str) -> Vec<Condition> {
    vec![Condition { field: "from".into(), test: "contains".into(), value: vec![text.into()], until: String::new() }]
}

fn reply_rule() -> Rule {
    rule("away", "auto-reply", &[], from_has("@"))
}

fn plan_of(config: &Config, filters: &[Filter], rules: Vec<Rule>, acts: Acts, message: &Triaged) -> Plan {
    let senders = Senders::default();
    let here = Here::new(config, filters, rules, acts, &senders, None, noon());
    plan(&here, message, &mut BTreeSet::new())
}

// ---------------------------------------------------------------- the filters, folded

/// Filters of every kind: a move with its stop, an "any" on one account, a
/// keyword, a flag, a trash, one switched off.
fn filters() -> Vec<Filter> {
    let c = |field, test, value: &str| FilterCondition::new(field, test, value);
    vec![
        Filter { name: "bank".into(), conditions: vec![c(Field::From, Test::Contains, "bank.example")], actions: vec![FilterAct::Move { folder: " Bank ".into() }, FilterAct::Read], stop: true, ..Filter::default() },
        Filter {
            accounts: vec!["home".into()],
            join: FilterJoin::Any,
            conditions: vec![c(Field::Subject, Test::Contains, "dinner"), c(Field::From, Test::Contains, "nobody.example")],
            actions: vec![FilterAct::Flag, FilterAct::Keyword { name: "Friends".into() }],
            ..Filter::default()
        },
        Filter { conditions: vec![c(Field::From, Test::Contains, "friend.example")], actions: vec![FilterAct::Archive], ..Filter::default() },
        Filter { conditions: vec![c(Field::Subject, Test::Contains, "lottery")], actions: vec![FilterAct::Trash], ..Filter::default() },
        Filter { enabled: false, conditions: vec![c(Field::From, Test::Contains, "@")], actions: vec![FilterAct::Junk], ..Filter::default() },
    ]
}

/// What a plan does on the server, beside who asked.
fn done(plan: &Plan) -> (Option<Destination>, bool, bool, Vec<String>, bool) {
    (plan.to.clone(), plan.read, plan.flag, plan.keywords.clone(), plan.stopped)
}

#[test]
fn folded_filters_do_what_the_filters_did() {
    let config = config();
    let filters = filters();
    let rules = crate::wiring::migrate::folded(&filters, 0);
    let messages = [
        friend(1),
        judged(mail(2, "alerts@bank.example", ""), Lane::People),
        judged(mail_about(3, "someone@else.example", "You won the lottery", ""), Lane::People),
        judged(mail(4, "someone@else.example", ""), Lane::People),
    ];
    for message in &messages {
        let before = plan_of(&config, &filters, Vec::new(), Acts::default(), message);
        let after = plan_of(&config, &[], rules.iter().filter(|r| r.on).cloned().collect(), Acts::default(), message);
        assert_eq!(done(&before), done(&after), "{:?}", message.card.from_address);
    }
    // One rule per action, in the filters' order, off where the filter was.
    let actions: Vec<&str> = rules.iter().map(|r| r.then.action.as_str()).collect();
    assert_eq!(actions, ["move-to-folder", "mark-read", "flag", "keyword", "flag", "keyword", "archive", "trash", "junk"]);
    assert!(!rules.last().unwrap().on, "a filter switched off folds into a rule switched off");
    // The stop on the last action of the filter alone.
    assert!(!stops(&rules[0]) && stops(&rules[1]));
    // The "any" on one account split by condition, each with the account.
    assert!(rules[2..6].iter().all(|r| r.when.conditions.iter().any(|c| c.field == "account") && r.when.join == Join::All));
    // Its id from its place: the same on every device.
    assert_eq!(rules, crate::wiring::migrate::folded(&filters, 0));
    assert_eq!(rules[0].origin, "mail-filter/0/0");
}

#[test]
fn a_fold_keeps_the_order_and_puts_nothing_twice() {
    let filters = filters();
    let mut rules = crate::wiring::store::Rules::default();
    let mine = rule("mine", "flag", &[], from_has("x"));
    let other = Rule { then: Then { kind: "message".into(), action: "tie-to-project".into(), ..Then::default() }, ..rule("tie", "tie-to-project", &[], from_has("y")) };
    rules.rules = vec![other.clone(), mine.clone()];
    let added = crate::wiring::migrate::fold(&mut rules, &filters, 0).unwrap();
    assert_eq!(added.len(), 9);
    let ids: Vec<&str> = rules.rules.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids[0], "tie", "a rule that does not act on the server stays where it was");
    assert_eq!(ids.last(), Some(&"mine"), "your own server rules come after the filters, as they ran before");
    assert_eq!(rules.rules[1].origin, "mail-filter/0/0");
    // A second device folding the same filters adds nothing.
    let again = crate::wiring::migrate::fold(&mut rules, &filters, 0).unwrap();
    assert!(again.is_empty());
    assert_eq!(rules.rules.len(), 11);
}

#[test]
fn a_rule_acts_once_on_a_message_across_devices() {
    let config = config();
    let archive = rule("archive", "archive", &[], from_has("friend.example"));
    let message = friend(1);
    let first = plan_of(&config, &[], vec![archive.clone()], Acts::default(), &message);
    assert_eq!(first.to, Some(Destination::Archive));
    let lines = acts_of(&first, 1, true);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].act, "mail-archive");
    let elsewhere = plan_of(&config, &[], vec![archive], Acts::of(lines), &message);
    assert!(elsewhere.is_empty(), "the other device's record says it is done");
}

#[test]
fn a_stop_ends_the_later_rules_and_a_filter_stop_ends_the_rules() {
    let config = config();
    let first = rule("first", "flag", &[("stop", Param::Flag(true))], from_has("friend"));
    let later = rule("later", "trash", &[], from_has("friend"));
    let plan = plan_of(&config, &[], vec![first, later.clone()], Acts::default(), &friend(1));
    assert!(plan.flag && plan.to.is_none() && plan.stopped);
    let stopping = Filter { conditions: vec![FilterCondition::new(Field::From, Test::Contains, "friend")], actions: vec![FilterAct::Read], stop: true, ..Filter::default() };
    let plan = plan_of(&config, &[stopping], vec![later], Acts::default(), &friend(1));
    assert!(plan.read && plan.to.is_none() && plan.rules.is_empty());
}

// ---------------------------------------------------------------- delete

#[test]
fn a_deletion_never_reaches_mail_the_porch_holds() {
    let config = config();
    let trash = rule("trash", "trash", &[], from_has("@"));
    for lane in [Lane::Screener, Lane::SetAside, Lane::Review, Lane::Hostile, Lane::Public("home".into())] {
        let plan = plan_of(&config, &[], vec![trash.clone()], Acts::default(), &judged(mail(1, "friend@friend.example", ""), lane.clone()));
        assert!(plan.to.is_none(), "{lane:?}");
    }
    let mut forged = friend(1);
    forged.trust = Trust::Forged;
    assert!(plan_of(&config, &[], vec![trash.clone()], Acts::default(), &forged).to.is_none());
    let plan = plan_of(&config, &[], vec![trash], Acts::default(), &friend(1));
    assert_eq!(plan.to, Some(Destination::Trash), "into the account's Trash, where the server keeps it");
    assert_eq!(acts_of(&plan, 1, true)[0].result, "trash");
}

// ---------------------------------------------------------------- automatic replies

fn refused(message: &Triaged, acts: &Acts) -> Result<String, &'static str> {
    let config = config();
    let words = crate::words::Words::of(&config);
    let seen = message::seen(message, &Senders::default(), None, &words, None);
    reply_refused(message, &seen, &[YOU.to_string()], YOU, acts, DAYS, noon().timestamp().as_millisecond())
}

#[test]
fn a_reply_answers_a_person_at_the_return_path() {
    assert_eq!(refused(&friend(1), &Acts::default()), Ok("friend@friend.example".into()));
    let bounced = judged(mail(1, "friend@friend.example", "Return-Path: <bounces+x@mailer.example>"), Lane::People);
    assert_eq!(refused(&bounced, &Acts::default()), Err("rules-refused-automatic"), "a robot's return path");
    let path = judged(mail(1, "friend@friend.example", "Return-Path: <Friend@Friend.example>"), Lane::People);
    assert_eq!(refused(&path, &Acts::default()), Ok("friend@friend.example".into()));
}

#[test]
fn a_reply_never_answers_a_robot_a_list_a_newsletter_or_spam() {
    let automatic = [
        "Auto-Submitted: auto-replied",
        "Auto-Submitted: auto-generated",
        "List-Id: <club.friend.example>",
        "List-Unsubscribe: <mailto:leave@friend.example>",
        "Precedence: bulk",
        "Precedence: list",
        "Precedence: junk",
        "X-Autoreply: yes",
        "Return-Path: <>",
    ];
    for header in automatic {
        assert_eq!(refused(&judged(mail(1, "friend@friend.example", header), Lane::People), &Acts::default()), Err("rules-refused-automatic"), "{header}");
    }
    assert!(refused(&judged(mail(1, "friend@friend.example", "Auto-Submitted: no"), Lane::People), &Acts::default()).is_ok(), "\"no\" is a person's");
    for robot in ["MAILER-DAEMON@friend.example", "postmaster@friend.example", "no-reply@friend.example", "noreply@friend.example", "owner-club@friend.example", "club-request@friend.example"] {
        assert_eq!(refused(&judged(mail(1, robot, ""), Lane::People), &Acts::default()), Err("rules-refused-automatic"), "{robot}");
    }
    assert_eq!(refused(&judged(mail(1, YOU, ""), Lane::People), &Acts::default()), Err("rules-refused-automatic"), "your own address");
    assert_eq!(refused(&judged(mail(1, "friend@friend.example", ""), Lane::Filed), &Acts::default()), Err("rules-refused-automatic"), "a newsletter");
    let mut spam = friend(1);
    spam.reasons = vec![Reason::Spam { source: "spam", score: Some(9.0) }];
    assert!(refused(&spam, &Acts::default()).is_err(), "what a spam filter caught");
}

#[test]
fn a_reply_never_answers_held_mail_nor_mail_not_addressed_to_you() {
    for lane in [Lane::Screener, Lane::SetAside, Lane::Review] {
        assert_eq!(refused(&judged(mail(1, "friend@friend.example", ""), lane.clone()), &Acts::default()), Err("rules-refused-held"), "{lane:?}");
    }
    let raw = "From: friend@friend.example\r\nTo: crowd@friend.example\r\nBcc: you@you.example.org\r\nSubject: hi\r\nMessage-ID: <b@friend.example>\r\n\r\nhi\r\n";
    let mut card = Card::from_bytes(raw.as_bytes()).unwrap();
    card.account = Some("home".into());
    assert_eq!(refused(&judged(card, Lane::People), &Acts::default()), Err("rules-refused-not-to-you"));
}

#[test]
fn one_reply_per_sender_per_period_across_devices() {
    let config = config_off();
    let message = friend(1);
    // The first device answers, and writes it down.
    let plan = plan_of(&config, &[], vec![reply_rule()], Acts::default(), &message);
    let reply = plan.reply.clone().expect("a reply");
    assert_eq!(reply.to, "friend@friend.example");
    let now = noon().timestamp().as_millisecond();
    let lines = acts_of(&plan, now - 86_400_000, true);
    assert_eq!(lines[0].act, REPLY);
    assert!(!lines[0].result.contains("friend"), "the record names the sender by a digest, never the address");
    // The second device, reading that record, does not answer the same person's next message.
    let next = plan_of(&config, &[], vec![reply_rule()], Acts::of(lines.clone()), &friend(2));
    assert!(next.reply.is_none());
    // Nor does another rule that replies.
    let other = Rule { id: "other".into(), ..reply_rule() };
    assert!(plan_of(&config, &[], vec![other], Acts::of(lines), &friend(2)).reply.is_none());
    // Eight days on, the period is over.
    let old = acts_of(&plan, now - 8 * 86_400_000, true);
    assert!(plan_of(&config, &[], vec![reply_rule()], Acts::of(old), &friend(2)).reply.is_some());
    // A rule's own period.
    let long = rule("away", "auto-reply", &[("period", Param::Text("30".into()))], from_has("@"));
    let old = acts_of(&plan, now - 8 * 86_400_000, true);
    assert!(plan_of(&config, &[], vec![long], Acts::of(old), &friend(2)).reply.is_none());
    // A reply not sent is written down as failed, for the rule's history, and stops nothing.
    let failed = acts_of(&plan, now, false);
    assert_eq!(failed.len(), 1);
    assert!(!failed[0].wrote && failed[0].refused.is_empty());
    assert!(plan_of(&config, &[], vec![reply_rule()], Acts::of(failed), &friend(2)).reply.is_some(), "a failed reply is tried again");
}

#[test]
fn one_fetch_answers_each_sender_once() {
    let config = config_off();
    let senders = Senders::default();
    let here = Here::new(&config, &[], vec![reply_rule()], Acts::default(), &senders, None, noon());
    let replies: Vec<_> = plans(&here, &[friend(1), friend(2)]).into_iter().filter_map(|(_, p)| p.reply).collect();
    assert_eq!(replies.len(), 1);
}

#[test]
fn a_reply_says_it_is_automatic_and_threads() {
    let config = config_off();
    let plan = plan_of(&config, &[], vec![reply_rule()], Acts::default(), &friend(1));
    let reply = plan.reply.unwrap();
    assert_eq!(reply.subject, "Auto: Re: Dinner");
    assert_eq!(reply.in_reply_to.as_deref(), Some("<m1@friend.example>"));
    assert_eq!(reply.references, ["<m1@friend.example>"]);
    assert_eq!(reply_subject("Re: Dinner"), "Auto: Re: Dinner");
    // Sioul's own text names the day you are back: 4 January 2027.
    let tr = crate::i18n::Translator::new("en");
    let back = tr.day(jiff::civil::date(2027, 1, 4));
    assert!(reply.text.contains(&back), "{}", reply.text);
    // Yours, with its inserts.
    let written = rule("away", "auto-reply", &[("text", Param::Text("{name} is away until {until}; back {back}.".into()))], from_has("@"));
    let text = reply_text(&written, &config, &friend(1).card, &noon(), &tr);
    assert_eq!(text, format!("Sam Example is away until {}; back {back}.", tr.day(jiff::civil::date(2027, 1, 3))));
}

/// An automatic reply's "Re:" and its {subject} are the subject shown: a
/// filter's tags before it never go back to the sender (`subject::shown`).
#[test]
fn an_automatic_reply_never_carries_a_filter_s_tag() {
    let config = config_off();
    let tagged = judged(mail_about(1, "friend@friend.example", "***SPAM*** [SPAM] Dinner", ""), Lane::People);
    let reply = plan_of(&config, &[], vec![reply_rule()], Acts::default(), &tagged).reply.unwrap();
    assert_eq!(reply.subject, "Auto: Re: Dinner");
    let written = rule("away", "auto-reply", &[("text", Param::Text("About {subject}.".into()))], from_has("@"));
    let tr = crate::i18n::Translator::new("en");
    assert_eq!(reply_text(&written, &config, &tagged.card, &noon(), &tr), "About Dinner.");
    assert_eq!(tagged.card.subject, "***SPAM*** [SPAM] Dinner", "the message keeps it");
}

#[test]
fn days_off_are_a_moment_of_the_clock() {
    assert!(moments_now(&config_off(), &noon()).contains(&"days-off"));
    assert!(!moments_now(&config(), &noon()).contains(&"days-off"));
    let away = Rule { when: When { conditions: vec![Condition { field: "moment".into(), test: "is".into(), value: vec!["days-off".into()], until: String::new() }], ..reply_rule().when }, ..reply_rule() };
    assert!(plan_of(&config_off(), &[], vec![away.clone()], Acts::default(), &friend(1)).reply.is_some());
    assert!(plan_of(&config(), &[], vec![away], Acts::default(), &friend(1)).reply.is_none(), "no days off, no reply");
}

#[test]
fn the_away_preset_ships_off() {
    let moved = crate::wiring::engine::Moved::default();
    assert!(!crate::wiring::engine::presets_from(&config(), 0, &moved).iter().any(|r| r.preset == "away-reply"));
    let config = config_with("[presets.away-reply]\non = true");
    let on = crate::wiring::engine::presets_from(&config, 0, &moved);
    let away = on.iter().find(|r| r.preset == "away-reply").expect("on once said");
    assert_eq!(away.then.action, "auto-reply");
    assert!(away.when.conditions.iter().any(|c| c.field == "moment" && c.value == ["days-off"]));
    assert!(away.when.conditions.iter().any(|c| c.field == "kind" && c.test == "is-not"));
}

#[test]
fn a_reply_rule_acts_at_fetch_only() {
    assert!(declare::at_fetch("message", "auto-reply") && declare::at_fetch("message", "trash"));
    assert!(!declare::at_fetch("message", "tie-to-project") && !declare::at_fetch("task", "trash"));
    assert!(on_server(&reply_rule()));
}

#[test]
fn a_sent_reply_says_it_is_automatic() {
    let outgoing = crate::compose::automatic_reply(("Sam Example", YOU), "friend@friend.example", "Auto: Re: Dinner", "Away.", Some("<m1@friend.example>"), &["<m0@friend.example>".into(), "<m1@friend.example>".into()], 1_798_000_000).unwrap();
    let card = Card::from_bytes(&outgoing.raw).unwrap();
    assert_eq!(card.headers.first("Auto-Submitted").map(str::trim), Some("auto-replied"));
    assert_eq!(card.headers.first("In-Reply-To").map(str::trim), Some("<m1@friend.example>"));
    assert_eq!(card.headers.first("References").map(|r| r.split_whitespace().count()), Some(2));
    assert!(card.headers.first("Reply-To").is_none());
    assert_eq!(outgoing.recipients, ["friend@friend.example"]);
    assert_eq!(outgoing.from, YOU);
}

#[test]
fn a_reply_goes_to_the_sender_s_own_domain_alone() {
    let other = judged(mail(1, "friend@friend.example", "Return-Path: <someone@elsewhere.example>"), Lane::People);
    assert_eq!(refused(&other, &Acts::default()), Err("rules-refused-automatic"), "a return path to a third party");
    let sub = judged(mail(1, "friend@friend.example", "Return-Path: <friend@mail.friend.example>"), Lane::People);
    assert_eq!(refused(&sub, &Acts::default()), Ok("friend@mail.friend.example".into()), "the sender's own subdomain");
    assert!(same_sender("a@friend.example", "b@FRIEND.example"));
    assert!(!same_sender("a@notfriend.example", "b@friend.example"));
}

#[test]
fn a_reply_comes_only_from_the_address_written_to() {
    let config = config();
    let words = crate::words::Words::of(&config);
    let message = friend(1);
    let seen = message::seen(&message, &Senders::default(), None, &words, None);
    let own = [YOU.to_string(), "old@you.example.org".to_string()];
    let now = noon().timestamp().as_millisecond();
    // Written to another address of yours that reaches this account: no reply from this one.
    assert_eq!(reply_refused(&message, &seen, &own, "old@you.example.org", &Acts::default(), DAYS, now), Err("rules-refused-not-to-you"));
    assert!(reply_refused(&message, &seen, &own, YOU, &Acts::default(), DAYS, now).is_ok());
}

#[test]
fn a_text_with_dates_unknown_falls_back_to_sioul_s_own() {
    let config = config();
    let tr = crate::i18n::Translator::new("en");
    let written = rule("away", "auto-reply", &[("text", Param::Text("Away; back {back}.".into()))], from_has("@"));
    let text = reply_text(&written, &config, &friend(1).card, &noon(), &tr);
    assert!(!text.contains("back ."), "{text}");
    let plain = rule("away", "auto-reply", &[("text", Param::Text("Away for a while.".into()))], from_has("@"));
    assert_eq!(reply_text(&plain, &config, &friend(1).card, &noon(), &tr), "Away for a while.");
}

#[test]
fn a_folded_filter_s_stop_holds_when_its_act_is_skipped() {
    let config = config();
    // The filter's last act is a trash, skipped on held mail: its stop still ends the later rules.
    let trash = rule("first", "trash", &[("stop", Param::Flag(true))], from_has("friend"));
    let later = rule("later", "flag", &[], from_has("friend"));
    let held = judged(mail(1, "friend@friend.example", ""), Lane::Screener);
    let plan = plan_of(&config, &[], vec![trash.clone(), later.clone()], Acts::default(), &held);
    assert!(plan.to.is_none() && !plan.flag && plan.stopped);
    // A rule whose conditions do not hold stops nothing.
    let other = rule("first", "trash", &[("stop", Param::Flag(true))], from_has("nobody"));
    assert!(plan_of(&config, &[], vec![other, later], Acts::default(), &friend(1)).flag);
}

#[test]
fn once_per_message_is_once_per_account() {
    let mut config = config();
    config.accounts.extend(toml::from_str::<Config>("[[account]]\nid = \"work\"\nkind = \"imap\"\naddress = \"work@you.example.org\"\n").unwrap().accounts);
    let archive = rule("archive", "archive", &[], from_has("friend.example"));
    let home = friend(1);
    let lines = acts_of(&plan_of(&config, &[], vec![archive.clone()], Acts::default(), &home), 1, true);
    let mut work = friend(1);
    work.card.account = Some("work".into());
    let second = plan_of(&config, &[], vec![archive.clone()], Acts::of(lines.clone()), &work);
    assert_eq!(second.to, Some(Destination::Archive), "the same message on another account is another copy");
    assert!(plan_of(&config, &[], vec![archive], Acts::of(lines), &home).is_empty());
}

#[test]
fn days_off_are_offered_to_a_message_alone() {
    assert!(declare::MESSAGE_MOMENTS.iter().any(|c| c.id == "days-off"));
    assert!(!declare::MOMENTS.iter().any(|c| c.id == "days-off"), "the clock never raises it");
}

#[test]
fn every_device_runs_the_folded_rules_in_one_order() {
    let filters = filters();
    let mine = rule("mine", "trash", &[], from_has("bank.example"));
    let tie = Rule { then: Then { kind: "message".into(), action: "tie-to-project".into(), ..Then::default() }, ..rule("tie", "tie-to-project", &[], from_has("y")) };
    // The computer folds: its list [tie, the filters…, mine].
    let mut computer = crate::wiring::store::Rules::default();
    computer.rules = vec![tie.clone(), mine.clone()];
    crate::wiring::migrate::fold(&mut computer, &filters, 0).unwrap();
    assert_eq!(computer.rules.iter().position(|r| r.id == "mine"), Some(10), "the filters before its own server rule");
    // The phone never folds: it receives the rules keyed by id, the folded ones appended
    // after its own, in another order, and the filters emptied.
    let mut phone = crate::wiring::store::Rules::default();
    phone.rules = vec![mine, tie];
    phone.rules.extend(computer.rules.iter().filter(|r| r.origin.starts_with("mail-filter/")).rev().cloned());
    let config = config();
    // What runs is read in one order on both: the folded filters first, by their place.
    let running = |r: &crate::wiring::store::Rules| server_rules(r, &config);
    assert_eq!(running(&computer), running(&phone));
    let ids: Vec<String> = running(&phone).iter().map(|r| r.id.clone()).collect();
    assert_eq!(ids.last().map(String::as_str), Some("mine"));
    let bank = judged(mail(2, "alerts@bank.example", ""), Lane::People);
    let a = plan_of(&config, &[], running(&computer), Acts::default(), &bank);
    let b = plan_of(&config, &[], running(&phone), Acts::default(), &bank);
    assert_eq!(done(&a), done(&b));
    assert_eq!(a.to, Some(Destination::Folder("Bank".into())), "the filter's move and stop run before the trash");
}

#[test]
fn a_fold_stopped_between_its_steps_ends_on_the_next() {
    let dir = std::env::temp_dir().join(format!("sioul-fold-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let config_path = dir.join("config.toml");
    let rules_path = dir.join("rules.toml");
    std::fs::write(&config_path, format!("language = \"en\"\n[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"{YOU}\"\n")).unwrap();
    crate::config::set_filters(&config_path, &filters()).unwrap();
    let read = |path: &std::path::Path| toml::from_str::<Config>(&std::fs::read_to_string(path).unwrap()).unwrap();
    let config = read(&config_path);
    assert_eq!(config.mail.filters.len(), 5);
    // Not yet: nothing written.
    assert!(crate::wiring::migrate::fold_at(&config, &config_path, &rules_path, false, 0).unwrap().is_none());
    assert!(!rules_path.exists());
    // Stopped after the rules were written, before the filters were emptied.
    crate::wiring::store::Rules::change(&rules_path, |rules| crate::wiring::migrate::fold(rules, &config.mail.filters, 0)).unwrap().unwrap();
    assert_eq!(read(&config_path).mail.filters.len(), 5);
    // The next fold adds nothing and empties the filters.
    let folded = crate::wiring::migrate::fold_at(&config, &config_path, &rules_path, true, 0).unwrap().expect("a fold");
    assert!(folded.added.is_empty());
    assert!(read(&config_path).mail.filters.is_empty());
    assert_eq!(crate::wiring::store::Rules::load(&rules_path).unwrap().rules.len(), 9);
    assert!(crate::wiring::migrate::fold_at(&read(&config_path), &config_path, &rules_path, true, 0).unwrap().is_none(), "nothing left to fold");
    // It added no rule here: no Undo, and nothing is written.
    assert!(!folded.undoable());
    assert_eq!(crate::wiring::migrate::unfold_at(&config_path, &rules_path, &folded), Err("undo-too-late".to_string()));
    assert!(read(&config_path).mail.filters.is_empty(), "no filter written back beside the rules");
    assert_eq!(crate::wiring::store::Rules::load(&rules_path).unwrap().rules.len(), 9);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Undo of the filters' fold writes the filters back first, then takes
/// the rules out: when the filters cannot be written, the rules stay and
/// nothing is lost; when the rules cannot be taken out (a list of a newer
/// format here), the filters are back beside them, said, never neither.
/// Another device's fold, whose rules came first, added none here: no Undo.
#[test]
fn a_fold_s_undo_writes_the_filters_before_it_takes_the_rules_out() {
    let dir = std::env::temp_dir().join(format!("sioul-unfold-order-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let config_path = dir.join("config.toml");
    let rules_path = dir.join("rules.toml");
    std::fs::write(&config_path, "language = \"en\"\n").unwrap();
    crate::config::set_filters(&config_path, &filters()).unwrap();
    let read = || toml::from_str::<Config>(&std::fs::read_to_string(&config_path).unwrap()).unwrap();
    let rules = || crate::wiring::store::Rules::load(&rules_path).unwrap().rules.len();
    let folded = crate::wiring::migrate::fold_at(&read(), &config_path, &rules_path, true, 0).unwrap().expect("a fold");
    assert!(folded.undoable() && folded.added.len() == 9);
    // The settings cannot be written (their folder is a file): the Undo fails before any rule is taken out.
    let blocked = dir.join("a-file");
    std::fs::write(&blocked, "").unwrap();
    let nowhere = blocked.join("config.toml");
    assert!(crate::wiring::migrate::unfold_at(&nowhere, &rules_path, &folded).is_err());
    assert_eq!(rules(), 9, "the rules stay while the filters are not back");
    assert!(read().mail.filters.is_empty());
    // The rules cannot be taken out: the filters are back, the rules stay, and it says so.
    let format = format!("version = {}", crate::wiring::store::FORMAT);
    let written = std::fs::read_to_string(&rules_path).unwrap();
    assert!(written.lines().any(|l| l.trim() == format), "{written}");
    let newer: String = written.lines().map(|l| if l.trim() == format { format!("version = {}\n", crate::wiring::store::FORMAT + 1) } else { format!("{l}\n") }).collect();
    std::fs::write(&rules_path, newer).unwrap();
    assert_eq!(crate::wiring::migrate::unfold_at(&config_path, &rules_path, &folded), Err("undo-filters-rules-stay".to_string()));
    assert_eq!(read().mail.filters.len(), 5, "the filters are back");
    assert_eq!(rules(), 9, "beside the rules, never neither");
    // A fold elsewhere: the same filters, their rules here first; this device's fold adds none, and has no Undo.
    let other = dir.join("other.toml");
    std::fs::write(&other, "language = \"en\"\n").unwrap();
    crate::config::set_filters(&other, &filters()).unwrap();
    let theirs = dir.join("theirs.toml");
    let first = crate::wiring::migrate::fold_at(&toml::from_str::<Config>(&std::fs::read_to_string(&other).unwrap()).unwrap(), &other, &theirs, true, 0).unwrap().expect("their fold");
    assert!(first.undoable());
    let here = dir.join("here.toml");
    std::fs::write(&here, "language = \"en\"\n").unwrap();
    crate::config::set_filters(&here, &filters()).unwrap();
    let late = crate::wiring::migrate::fold_at(&toml::from_str::<Config>(&std::fs::read_to_string(&here).unwrap()).unwrap(), &here, &theirs, true, 0).unwrap().expect("a fold that adds nothing");
    assert!(late.added.is_empty() && !late.undoable(), "no Undo for a fold that added no rule here");
    assert_eq!(crate::wiring::migrate::unfold_at(&here, &theirs, &late), Err("undo-too-late".to_string()));
    assert!(toml::from_str::<Config>(&std::fs::read_to_string(&here).unwrap()).unwrap().mail.filters.is_empty(), "no filter put back beside the other device's rules");
    assert_eq!(crate::wiring::store::Rules::load(&theirs).unwrap().rules.len(), 9);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_whole_fold_is_undone_whole() {
    let dir = std::env::temp_dir().join(format!("sioul-unfold-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let config_path = dir.join("config.toml");
    let rules_path = dir.join("rules.toml");
    std::fs::write(&config_path, "language = \"en\"\n").unwrap();
    crate::config::set_filters(&config_path, &filters()).unwrap();
    let config = toml::from_str::<Config>(&std::fs::read_to_string(&config_path).unwrap()).unwrap();
    let folded = crate::wiring::migrate::fold_at(&config, &config_path, &rules_path, true, 0).unwrap().expect("a fold");
    assert_eq!(folded.added.len(), 9);
    crate::wiring::migrate::unfold_at(&config_path, &rules_path, &folded).unwrap();
    assert!(crate::wiring::store::Rules::load(&rules_path).unwrap().rules.is_empty());
    let read = || toml::from_str::<Config>(&std::fs::read_to_string(&config_path).unwrap()).unwrap();
    let back = read();
    let kept: Vec<crate::rules::Filter> = filters().into_iter().map(|f| crate::rules::Filter { stays: true, ..f }).collect();
    assert_eq!(back.mail.filters, kept, "as they were, each kept a filter by the Undo");
    // Kept: no fetch folds them again by itself; let go, the next fold makes them rules again.
    assert!(crate::wiring::migrate::fold_at(&back, &config_path, &rules_path, true, 0).unwrap().is_none());
    assert!(crate::wiring::migrate::let_filters_fold(&back, &config_path).unwrap());
    assert!(!crate::wiring::migrate::let_filters_fold(&read(), &config_path).unwrap(), "nothing kept any more");
    let again = crate::wiring::migrate::fold_at(&read(), &config_path, &rules_path, true, 0).unwrap().expect("folded again");
    assert_eq!(again.added.len(), 9);
    // A rule changed since: the Undo is too late, and nothing changes.
    let first = again.added[0].id.clone();
    crate::wiring::store::Rules::change(&rules_path, |rules| {
        if let Some(rule) = rules.rules.iter_mut().find(|r| r.id == first) {
            rule.on = !rule.on;
        }
    })
    .unwrap();
    assert_eq!(crate::wiring::migrate::unfold_at(&config_path, &rules_path, &again), Err("undo-too-late".to_string()));
    assert_eq!(crate::wiring::store::Rules::load(&rules_path).unwrap().rules.len(), 9, "no rule taken out");
    assert!(read().mail.filters.is_empty(), "no filter put back");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rule that acts on the server reads « a sender you deal with » at the
/// fetch as the engine does (`message::dealt_with`, the dealings gathered
/// once for the fetch): it flags mail from a domain you deal with, not from
/// one whose mail you only read, nor from a stranger.
#[test]
fn a_server_rule_reads_whether_you_deal_with_the_sender() {
    let config = config();
    let senders = Senders::default();
    let dealt = vec![Condition { field: "dealt-with".into(), test: "exists".into(), value: Vec::new(), until: String::new() }];
    let flag = rule("flag-dealt", "flag", &[], dealt);
    let mut dealings = crate::spam::vouched::Dealings::default();
    dealings.with("friend.example", crate::spam::vouched::Dealing::Sent);
    dealings.with("read.example", crate::spam::vouched::Dealing::Kept);
    let flagged = |message: &Triaged| {
        let here = Here { dealings: std::cell::OnceCell::from(std::sync::Arc::new(dealings.clone())), ..Here::new(&config, &[], vec![flag.clone()], Acts::default(), &senders, None, noon()) };
        plan(&here, message, &mut BTreeSet::new()).flag
    };
    assert!(flagged(&friend(1)), "a domain you wrote to");
    assert!(!flagged(&judged(mail(2, "news@read.example", ""), Lane::People)), "a domain whose mail you only read");
    assert!(!flagged(&judged(mail(3, "someone@else.example", ""), Lane::People)), "a stranger");
}

/// While the record of acts does not read, no rule acts on the server: a
/// message would be moved again and a sender answered twice.
#[test]
fn no_rule_acts_on_the_server_while_the_record_does_not_read() {
    let rule = Rule { id: "away".into(), ..Rule::default() };
    let (rules, acts) = with_record(vec![rule.clone()], Acts::default());
    assert!(rules.len() == 1 && acts.whole());
    let mut damaged = Acts::default();
    damaged.unread.push("desk.jsonl: damaged".into());
    let (rules, acts) = with_record(vec![rule], damaged);
    assert!(rules.is_empty() && !acts.whole());
}
