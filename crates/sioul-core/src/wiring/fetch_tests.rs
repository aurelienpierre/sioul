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
    reply_refused(message, &seen, &[YOU.to_string()], acts, DAYS, noon().timestamp().as_millisecond())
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
    // A reply not sent is not written down.
    assert!(acts_of(&plan, now, false).is_empty());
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
