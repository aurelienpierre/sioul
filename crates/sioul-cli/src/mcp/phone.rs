// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The tools that read what the person's phone shares with their computers,
//! read-only: the phone's messages (`phonemsgs`: who wrote, in which app and
//! conversation, when, and the words where the phone sent them) and the
//! calls (`calls`: each call of its history and each its screening
//! declined, by its address, `sioul:call/…`: which way, with whom, when, how
//! long, answered or not; `links` follows its ties to their card and to the
//! task it made), behind the texts' switch (`[mcp] texts`, decided 27
//! November 2026: the Porch's missed calls reach agents only as the tasks
//! they make). Read from the logs the sharing carries to this computer; none
//! when the parts "Messages from your phone" and "Calls" are off.
//!
//! A code or an approval never left the phone: its line says that one came,
//! and so does this answer, never a code; what the words still hold of one
//! is masked as in mail. A message the phone held (do-not-disturb, the
//! matrix of what reaches you) is not given before the phone lets it
//! through. Others' words come as data, framed. What concerns a contact the
//! person keeps from agents (a closed project's client), and all of it while
//! things outside projects are closed, is left out and counted (`access`).

use super::access;
use super::mask;
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use jiff::{Timestamp, Zoned};
use serde_json::{Map, Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::consent::Consent;
use sioul_core::links::{self, Loaded};
use sioul_core::notices::{self, Mark};
use sioul_core::{calls, phonemsgs, phones};
use std::collections::{BTreeMap, BTreeSet};

/// A moment in milliseconds, as the logs keep them, in the person's time zone.
fn instant_ms(ms: i64) -> String {
    Timestamp::from_millisecond(ms).map(|t| t.to_zoned(sioul_core::zone::current()).strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()).unwrap_or_default()
}

/// A moment in milliseconds, as a line says it.
fn said_ms(s: &Session, ms: i64) -> String {
    crate::date(s, Some(ms.div_euclid(1000)))
}

/// The people kept from agents: their names and their numbers' keys.
struct Kept {
    names: BTreeSet<String>,
    keys: BTreeSet<String>,
}

impl Kept {
    fn of(s: &Session, loaded: &Loaded, consent: &Consent) -> Kept {
        let region = sioul_core::reach::region(&s.config);
        let mut kept = Kept { names: BTreeSet::new(), keys: BTreeSet::new() };
        for contact in loaded.contacts.iter().filter(|c| !consent.allows(&links::contact_uri(&c.uid))) {
            kept.names.insert(contact.name.to_lowercase());
            kept.keys.extend(contact.phones.iter().map(|p| phones::key(&p.value, region)).filter(|k| !k.is_empty()));
        }
        kept
    }

    fn holds(&self, name: &str, key: &str) -> bool {
        (!key.is_empty() && self.keys.contains(key)) || (!name.trim().is_empty() && self.names.contains(&name.trim().to_lowercase()))
    }
}

/// The contact's name for a number's key, as the person's address books know it.
fn known_name(s: &Session, loaded: &Loaded, key: &str) -> Option<String> {
    let region = sioul_core::reach::region(&s.config);
    (!key.is_empty()).then(|| loaded.contacts.iter().find(|c| c.phones.iter().any(|p| phones::key(&p.value, region) == key)).map(|c| c.name.clone())).flatten()
}

/// The words of a query, folded: case and accents aside.
fn folded(text: &str) -> String {
    sioul_core::text::fold(text).into_iter().collect()
}

/// The phone's messages an agent may read: those since `from_ms` the phone
/// let through already (one it held until later is not given before the
/// person may see it, and counted), less those kept from agents (all of them
/// while things outside projects are closed; a kept contact's), counted.
struct MessageShelf {
    open: Vec<phonemsgs::Line>,
    waiting: usize,
    closed: usize,
    any: bool,
    loaded: Loaded,
}

impl MessageShelf {
    fn read(s: &Session, from_ms: i64) -> MessageShelf {
        let now_ms = now_ms();
        let loaded = Loaded::read(&s.config);
        let consent = access::of(s, &loaded);
        let kept = Kept::of(s, &loaded, &consent);
        let all = phonemsgs::read_logs(&phonemsgs::folder(), now_ms);
        let any = !all.is_empty();
        let in_scope: Vec<phonemsgs::Line> = all.into_iter().filter(|l| l.at >= from_ms).collect();
        // Held by the phone until later: not given before the person may see it.
        let waiting = in_scope.iter().filter(|l| l.shows > now_ms).count();
        let ready: Vec<phonemsgs::Line> = in_scope.into_iter().filter(|l| l.shows <= now_ms).collect();
        // Kept from agents: everything while things outside projects are closed; a kept contact's.
        let (open, closed): (Vec<phonemsgs::Line>, Vec<phonemsgs::Line>) = ready.into_iter().partition(|l| consent.outside && !kept.holds(&l.name, &l.key));
        MessageShelf { open, waiting, closed: closed.len(), any, loaded }
    }
}

/// A message's words as the agent is shown them, masked: a code is not
/// found by its digits; none when a code came or its app sends who and when only.
fn message_words(looked: &sioul_core::words::Words, l: &phonemsgs::Line, masked: mask::Mask) -> String {
    if l.code || l.withheld { String::new() } else { mask::message_as(looked, "", &l.text, masked).1 }
}

pub fn phone_messages(s: &Session, args: &Args) -> Result<Answer, String> {
    let query = args.text("query")?.unwrap_or_default();
    let since = args.date("since")?;
    let limit = args.number("limit", 50, 1, 500)? as usize;
    let from_ms = since.and_then(|d| d.to_zoned(sioul_core::zone::current()).ok()).map_or(i64::MIN, |z| z.timestamp().as_millisecond());
    let shelf = MessageShelf::read(s, from_ms);
    let (loaded, waiting, closed) = (&shelf.loaded, shelf.waiting, shelf.closed);
    let looked = sioul_core::words::Words::of(&s.config);
    let words: Vec<String> = query.split_whitespace().map(folded).collect();
    let shown_text = |l: &phonemsgs::Line| message_words(&looked, l, mask::of(s));
    let states = words_said(&BTreeMap::new(), &shelf.open.iter().map(|l| (l.id.clone(), notices::phone_id(&l.device, &l.id))).collect::<BTreeMap<String, String>>());
    let mut found: Vec<&phonemsgs::Line> = shelf
        .open
        .iter()
        .filter(|l| {
            let haystack = folded(&format!("{} {} {} {}", l.name, l.title, if l.label.is_empty() { &l.app } else { &l.label }, shown_text(l)));
            words.iter().all(|w| haystack.contains(w.as_str()))
        })
        .collect();
    found.sort_by_key(|l| std::cmp::Reverse(l.at));
    let total = found.len();
    let mut lines = Vec::new();
    let mut out = Vec::new();
    for l in found.into_iter().take(limit) {
        let app = if l.label.is_empty() { l.app.clone() } else { l.label.clone() };
        let who = if !l.name.is_empty() {
            l.name.clone()
        } else {
            known_name(s, loaded, &l.key).unwrap_or_else(|| calls::shown_number(&l.key, sioul_core::reach::region(&s.config)))
        };
        let place = if l.group && !l.title.is_empty() { format!(" in “{}”", l.title) } else { String::new() };
        let words = if l.code {
            "(A code or an approval came: it stays on the phone, never given.)".to_string()
        } else if l.withheld {
            "(Its words stayed on the phone: its app sends who and when only.)".to_string()
        } else {
            let text = shown_text(l);
            let picture = if l.picture { " [a picture, kept on the phone]" } else { "" };
            format!("{}{picture}", text.split_whitespace().collect::<Vec<_>>().join(" "))
        };
        lines.push(format!("{} · {app} · {who}{place}", said_ms(s, l.at)));
        lines.push(format!("    {words}"));
        out.push(json!({
            "at": instant_ms(l.at), "app": app, "kind": l.kind, "from": who, "conversation": l.title, "group": l.group, "text": if l.code || l.withheld { None } else { Some(shown_text(l)) },
            "picture": l.picture, "code_came": l.code, "withheld": l.withheld, "phone": l.device,
            "fields": phone_record(l, shown_text(l), &states, mask::of(s)),
        }));
    }
    // Their words, each on one line, inside a frame made for this answer: whatever they say, they cannot end it.
    let lines: Vec<String> = lines.iter().map(|l| if l.starts_with("    ") { format!("    {}", one_line(l.trim_start())) } else { one_line(l) }).collect();
    let mut text = if lines.is_empty() { Vec::new() } else { super::read::framed("The phone's messages, as their senders wrote them,", &lines.join("\n")) };
    if out.is_empty() {
        text.push(if !shelf.any { "No message from a phone here: the phone shares them once its part “Messages from your phone” is on.".into() } else { "No message from a phone matches.".into() });
    } else if total > limit {
        text.push(format!("… {} more", total - limit));
    }
    if waiting > 0 {
        text.push(format!("({waiting} more came while the phone held them; they are given once the phone lets them through, as the person sees them.)"));
    }
    text.extend(access::left_out(closed));
    let text = text.join("\n");
    Ok(Answer { text, data: json!({ "messages": out, "total": total, "waiting": waiting, "kept_from_agents": closed }) })
}

/// What became of a call, in an agent's words.
fn call_what(o: &calls::Object, threshold: u32) -> String {
    let call = o.call(None);
    let length = |seconds: i64| format!("{}:{:02}", seconds / 60, seconds % 60);
    if o.declined() {
        "declined by the screening, sent to voicemail".into()
    } else if o.kind == "rang" {
        "screened, it rang".into()
    } else if call.missed() {
        "missed".into()
    } else if o.out && !o.answered {
        "your call, not answered".into()
    } else if o.out && call.not_reached(threshold) {
        format!("your call, {} (their voicemail, likely)", length(o.seconds))
    } else if o.out {
        format!("your call, {}", length(o.seconds))
    } else {
        format!("answered, {}", length(o.seconds))
    }
}

/// The phones' calls an agent may read, as objects (`calls::objects`): its
/// history's lines, and what its screening declined or let ring, never a
/// blocked caller's, as the person's lists say now; since `from_ms`; those
/// kept from agents (the calls' gate closed, things outside projects closed,
/// a kept contact's) left out and counted.
struct CallShelf {
    open: Vec<calls::Object>,
    closed: usize,
    any: bool,
    loaded: Loaded,
}

impl CallShelf {
    fn read(s: &Session, from_ms: i64) -> CallShelf {
        let loaded = Loaded::read(&s.config);
        let consent = access::of(s, &loaded);
        let kept = Kept::of(s, &loaded, &consent);
        let senders = sioul_core::porch::Senders::load(&s.config);
        let blocked = |key: &str| senders.judge_number(key).who == sioul_core::reach::Who::Blocked;
        let all = calls::objects(&calls::folder(), &blocked, now_ms());
        let any = !all.is_empty();
        let (open, closed): (Vec<calls::Object>, Vec<calls::Object>) = all.into_iter().filter(|o| o.at >= from_ms).partition(|o| consent.outside && consent.calls && !kept.holds(&screened_name(o), &o.key));
        CallShelf { open, closed: closed.len(), any, loaded }
    }
}

/// The phone's contacts' name for a call's number, as its screening noted it.
fn screened_name(o: &calls::Object) -> String {
    o.screened.as_ref().map(|h| h.name.clone()).unwrap_or_default()
}

/// Whom a call was with: the address books' name, the phone's contacts', its number, or "a hidden number".
fn call_with(s: &Session, loaded: &Loaded, o: &calls::Object) -> String {
    let region = sioul_core::reach::region(&s.config);
    if o.hidden {
        "a hidden number".to_string()
    } else {
        known_name(s, loaded, &o.key).or_else(|| Some(screened_name(o)).filter(|n| !n.is_empty())).unwrap_or_else(|| calls::shown_number(&o.key, region))
    }
}

pub fn calls(s: &Session, args: &Args) -> Result<Answer, String> {
    let since = args.date("since")?;
    let limit = args.number("limit", 50, 1, 500)? as usize;
    let from_ms = since.and_then(|d| d.to_zoned(sioul_core::zone::current()).ok()).map_or(i64::MIN, |z| z.timestamp().as_millisecond());
    let shelf = CallShelf::read(s, from_ms);
    let (open, closed, loaded) = (&shelf.open, shelf.closed, &shelf.loaded);
    let region = sioul_core::reach::region(&s.config);
    let threshold = calls::threshold(&s.config);
    let states = words_said(&call_pairs(open), &BTreeMap::new());
    let mut lines = Vec::new();
    let mut out = Vec::new();
    for o in open.iter().rev().take(limit) {
        let who = call_with(s, loaded, o);
        let number = if o.hidden { String::new() } else { calls::shown_number(&o.key, region) };
        let what = call_what(o, threshold);
        let shown = if number.is_empty() || number == who { who.clone() } else { format!("{who} ({number})") };
        let way = if o.out { "to" } else { "from" };
        lines.push(format!("{} · {way} {shown} · {what}  <{}>", said_ms(s, o.at), o.address));
        let screened = o.screened.as_ref();
        out.push(json!({
            "address": o.address, "at": instant_ms(o.at), "way": if o.out { "out" } else { "in" }, "with": who, "number": number, "hidden": o.hidden,
            "answered": o.answered, "seconds": o.seconds, "what": what, "kind": o.kind,
            "screened": screened.is_some(), "rang": screened.map(|h| h.rang), "row": screened.map(|h| h.who.clone()), "time": screened.map(|h| h.column.clone()), "verified": screened.map(|h| h.verified.clone()),
            "phone": o.phone,
            "fields": call_record(o, &who, &states, mask::of(s)),
        }));
    }
    if out.is_empty() {
        lines.push(if !shelf.any { "No call here: a phone of the person's shares its calls once its part “Calls” is on.".into() } else { "No call then.".into() });
    } else if open.len() > limit {
        lines.push(format!("… {} more", open.len() - limit));
    }
    lines.extend(access::left_out(closed));
    let text = lines.iter().map(|l| one_line(l)).collect::<Vec<_>>().join("\n");
    Ok(Answer { text, data: json!({ "calls": out, "total": open.len(), "kept_from_agents": closed }) })
}

// Texts (docs/texts.md): read, searched, and drafted, behind their row of
// Settings ▸ AI agents (`reach`); the calls behind their own switch
// (`Consent::calls` keeps the calls' addresses from `links`, `link` and `find`
// the same way).

/// What opens the texts sealed at rest on this computer: the sharing key,
/// read from the keyring now, while the texts' row is read, and only for this.
/// It never reaches the agent. Tests use a key of their own, never a keyring.
fn sealer() -> Result<sioul_sync::textseal::TextSeal, String> {
    #[cfg(test)]
    return Ok(sioul_sync::textseal::TextSeal::new(&super::tests::TEXTS_KEY));
    #[cfg(not(test))]
    {
        let unhex = |text: &str| -> Option<[u8; 32]> {
            let bytes: Option<Vec<u8>> = (0..text.len()).step_by(2).map(|i| text.get(i..i + 2).and_then(|b| u8::from_str_radix(b, 16).ok())).collect();
            <[u8; 32]>::try_from(bytes?).ok()
        };
        sioul_sync::secret::named(sioul_sync::share::KEY_NAME)
            .map_err(|_| "Sioul cannot open the texts now: the keyring did not answer. Ask again in a moment.".to_string())?
            .and_then(|key| unhex(&key))
            .map(|key| sioul_sync::textseal::TextSeal::new(&key))
            .ok_or_else(|| "Sioul cannot open the texts here: this computer holds no sharing key. The person shares texts from their phone first (Settings ▸ Sharing).".to_string())
    }
}

/// The texts of the last days as a rule reads them (`wiring::moments::of_texts`),
/// for a rule's preview: opened with the sharing key, read now and only for this.
/// A conversation kept from agents (a closed project's client's) is left
/// out, as the `texts` tool leaves it.
pub(super) fn rule_items(s: &Session) -> Result<Vec<sioul_core::wiring::objects::Item>, String> {
    let seal = sealer()?;
    let now = sioul_core::zone::now();
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let kept_people = Kept::of(s, &loaded, &consent);
    let open: Vec<sioul_core::texts::Text> = sioul_core::texts::read_logs(&sioul_core::texts::folder(), &seal).into_iter().filter(|t| consent.outside && !t.with.iter().any(|k| kept_people.holds("", k))).collect();
    let senders = sioul_core::porch::Senders::load(&s.config);
    Ok(sioul_core::wiring::moments::of_texts(open, &senders, &Default::default(), now.timestamp().as_millisecond(), now.time_zone()))
}

/// The texts as an agent may read them: each once, a text found in two
/// phones' logs (a restore onto a new phone) given once (`texts::one_each`);
/// each one's words with its codes masked (as in mail: never given, never
/// found by their digits), those of a conversation kept from agents left
/// out, and how many were.
struct Shelf {
    texts: Vec<sioul_core::texts::Text>,
    requests: Vec<sioul_core::texts::Request>,
    outcomes: Vec<sioul_core::texts::Outcome>,
    kept: usize,
    any: bool,
    loaded: Loaded,
    /// Every device's marks on conversations: read up to, archived, hidden.
    marks: sioul_core::texts::Marks,
    /// Each text's address (`sioul:text/<fingerprint>`), by `<phone>/<row>`:
    /// made from the text as its phone wrote it, before its words are masked.
    addresses: BTreeMap<String, String>,
}

/// A text's key among the shelf's: its phone and its row, as `texts::Message::id` names it.
fn text_key(t: &sioul_core::texts::Text) -> String {
    format!("{}/{}", t.device, t.id)
}

impl Shelf {
    fn read(s: &Session, seal: &dyn sioul_core::texts::Sealer) -> Shelf {
        use sioul_core::texts;
        let root = texts::folder();
        let loaded = Loaded::read(&s.config);
        let consent = access::of(s, &loaded);
        let kept_people = Kept::of(s, &loaded, &consent);
        let looked = sioul_core::words::Words::of(&s.config);
        let masked = |body: &str| if body.is_empty() { String::new() } else { mask::message_as(&looked, "", body, mask::of(s)).1 };
        // The provider's columns, each text in them masked as the words are (its `body` column among them).
        let masked_columns = |columns: &BTreeMap<String, Value>| -> BTreeMap<String, Value> {
            columns
                .iter()
                .map(|(name, value)| {
                    let shown = match value {
                        Value::String(text) => Value::String(masked(text)),
                        other => other.clone(),
                    };
                    (name.clone(), shown)
                })
                .collect()
        };
        let region = sioul_core::reach::region(&s.config);
        let marks = texts::Marks::read_all(&root, seal);
        // A conversation deleted in Sioul: its texts until then are gone from Sioul, for agents too, as in the window.
        let all: Vec<texts::Text> = texts::one_each(texts::read_logs(&root, seal), region).into_iter().filter(|t| !marks.hides(t)).collect();
        let any = !all.is_empty();
        let open = |with: &[String]| consent.outside && !with.iter().any(|k| kept_people.holds("", k));
        let (open_texts, closed): (Vec<texts::Text>, Vec<texts::Text>) = all.into_iter().partition(|t| open(&t.with));
        let addresses: BTreeMap<String, String> = open_texts.iter().map(|t| (text_key(t), text_address(t, region))).collect();
        let texts: Vec<texts::Text> = open_texts
            .into_iter()
            .map(|t| {
                let parts = t.parts.iter().map(|p| texts::Part { text: masked(&p.text), fields: masked_columns(&p.fields), ..p.clone() }).collect();
                let addrs = t.addrs.iter().map(&masked_columns).collect();
                texts::Text { body: masked(&t.body), parts, fields: masked_columns(&t.fields), addrs, ..t }
            })
            .collect();
        let requests = texts::read_requests(&root, seal).into_iter().filter(|r| open(&[phones::key(&r.to, region)])).map(|r| texts::Request { body: masked(&r.body), ..r }).collect();
        Shelf { texts, requests, outcomes: texts::read_outcomes(&root, seal), kept: closed.len(), any, loaded, marks, addresses }
    }

    /// A text's address, as made before its words were masked.
    fn address(&self, t: &sioul_core::texts::Text) -> String {
        self.addresses.get(&text_key(t)).cloned().unwrap_or_default()
    }

    /// The moment of a conversation's newest text: what its archive covers.
    fn newest(&self, conversation: &str) -> i64 {
        self.texts.iter().filter(|t| sioul_core::texts::conversation_id(&t.with) == conversation).map(|t| t.at).max().unwrap_or(0)
    }
}

/// What a conversation's page needs besides the lines: names from the address books, no media opened.
fn viewer<'a>(s: &'a Session, now: &'a Zoned, name_of: &'a dyn Fn(&str) -> Option<String>, media_here: &'a dyn Fn(&str) -> bool) -> sioul_core::texts::Viewer<'a> {
    sioul_core::texts::Viewer { now, tr: &s.tr, region: sioul_core::reach::region(&s.config), name_of, phone_shared: None, media_here }
}

/// A message on its lines: when it was written, who, when it reached the
/// phone when that was 5 minutes or more later ("arrived 01:55, 3 h 45
/// later": the person could not read it before), its words, its parts said,
/// its state.
fn message_lines(m: &sioul_core::texts::Message, title: &str) -> Vec<String> {
    let who = if m.direction == "out" { "You".to_string() } else if m.from.is_empty() { title.to_string() } else { m.from.clone() };
    let mut head = format!("{} · {who}", m.when);
    if !m.late.is_empty() {
        head.push_str(&format!(" · {}", m.late));
    }
    if m.deleted {
        head.push_str(" · (deleted on the phone, kept here)");
    }
    if let Some(said) = &m.said {
        head.push_str(&format!(" · {}", said.text));
    }
    // Its address, for `link` and `links` (a text written here and not filed yet has none).
    if !m.address.is_empty() {
        head.push_str(&format!("  <{}>", m.address));
    }
    let mut lines = vec![one_line(&head)];
    let words = m.body.split_whitespace().collect::<Vec<_>>().join(" ");
    if !words.is_empty() {
        lines.push(format!("    {}", one_line(&words)));
    }
    for part in &m.parts {
        lines.push(format!("    [{}]", one_line(&part.said)));
    }
    lines
}

pub fn texts(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::texts;
    let wanted = args.text("conversation")?;
    let limit = args.number("limit", 30, 1, 500)? as usize;
    let seal = sealer()?;
    let shelf = Shelf::read(s, &seal);
    let now = sioul_core::zone::now();
    let region = sioul_core::reach::region(&s.config);
    let name_of = |key: &str| known_name(s, &shelf.loaded, key);
    let media_here = |_: &str| false;
    let v = viewer(s, &now, &name_of, &media_here);
    let conversations = texts::conversations(&shelf.texts, &shelf.requests, &v);
    let mut lines = Vec::new();
    // Sioul's own words after the frame: a long text still on its way to the phone.
    let mut after = Vec::new();
    let data;
    match wanted {
        None => {
            for c in conversations.iter().take(limit) {
                lines.push(format!("{} · {}{}  [{}]", c.when, c.title, if c.group { " (a group)" } else { "" }, c.id));
                let last = c.last.split_whitespace().collect::<Vec<_>>().join(" ");
                if !last.is_empty() {
                    lines.push(format!("    {last}"));
                }
            }
            data = json!({ "conversations": conversations.iter().take(limit).collect::<Vec<_>>(), "total": conversations.len(), "kept_from_agents": shelf.kept });
            if conversations.len() > limit {
                lines.push(format!("… {} more", conversations.len() - limit));
            }
        }
        Some(asked) => {
            // By its id ("+33199001234", several joined by ","), or a number of it.
            let id = if conversations.iter().any(|c| c.id == asked) { asked.clone() } else { texts::conversation_id(&asked.split(',').map(|n| phones::key(n, region)).collect::<Vec<_>>()) };
            let Some(talk) = conversations.iter().find(|c| c.id == id) else {
                return Err(if shelf.kept > 0 { access::kept("This conversation, if it is one,") } else { format!("No conversation “{}”: `texts` lists them, with their ids.", one_line(&asked)) });
            };
            let all = texts::messages(&id, &shelf.texts, &shelf.requests, &shelf.outcomes, &v);
            let shown: Vec<&texts::Message> = all.iter().rev().take(limit).rev().collect();
            for m in &shown {
                lines.extend(message_lines(m, &talk.title));
            }
            if all.len() > limit {
                lines.insert(0, format!("(the {limit} newest of {})", all.len()));
            }
            let drafts: Vec<sioul_core::textdraft::TextDraft> = sioul_core::textdraft::all(&seal).into_iter().filter(|d| d.conversation == id).collect();
            // Each text's whole record beside its message (step 8 of the plan of 12 December 2026); a text written here has none yet.
            let states = words_said(&BTreeMap::new(), &BTreeMap::new());
            let shown: Vec<Value> = shown
                .iter()
                .map(|m| {
                    let mut message = serde_json::to_value(m).unwrap_or(Value::Null);
                    let record = shelf.texts.iter().find(|t| text_key(t) == m.id).map(|t| Value::Object(text_record(t, &shelf, &states, mask::of(s))));
                    message["fields"] = record.unwrap_or(Value::Null);
                    message
                })
                .collect();
            let draft_records: Vec<Value> = drafts.iter().map(|d| Value::Object(draft_record(s, d))).collect();
            // A long text whose last parts have not reached the phone (docs/texts.md, "Parts still on their way"): not readable yet.
            let waiting: Vec<(i64, &texts::Arriving)> = texts::arriving_now(&shelf.outcomes, now.timestamp().as_millisecond()).into_iter().filter(|(_, a)| a.from == id).collect();
            for (said, a) in &waiting {
                let sent = if a.sent > 0 { format!("; it was sent {}", texts::at_words(a.sent, &now, &s.tr)) } else { String::new() };
                after.push(format!("(A long text from this conversation is on its way to the phone: {} of its {} parts had come {}{sent}. Nobody can read it, on the phone or here, before its last part comes.)", a.parts, a.count, texts::at_words(*said, &now, &s.tr)));
            }
            let on_the_way: Vec<serde_json::Value> = waiting.iter().map(|(said, a)| json!({ "parts": a.parts, "count": a.count, "sent": a.sent, "said_at": said })).collect();
            data = json!({ "conversation": talk, "messages": shown, "on_the_way": on_the_way, "drafts_waiting": drafts.len(), "drafts": draft_records, "kept_from_agents": shelf.kept });
            if !drafts.is_empty() {
                lines.push(format!("({} draft{} written by an agent wait{} in the Texts page for the person.)", drafts.len(), if drafts.len() == 1 { "" } else { "s" }, if drafts.len() == 1 { "s" } else { "" }));
            }
        }
    }
    let mut text = if lines.is_empty() { Vec::new() } else { super::read::framed("The texts, as their people wrote them,", &lines.join("\n")) };
    if lines.is_empty() {
        text.push(if shelf.any { "No texts to give here.".into() } else { "No texts here: this computer keeps them once the phone shares the part “Texts”.".into() });
    }
    text.extend(after);
    text.extend(access::left_out(shelf.kept));
    Ok(Answer { text: text.join("\n"), data })
}

pub fn search_texts(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::texts;
    let query = args.needed("query")?;
    let limit = args.number("limit", 20, 1, 200)? as usize;
    let seal = sealer()?;
    let shelf = Shelf::read(s, &seal);
    let now = sioul_core::zone::now();
    let name_of = |key: &str| known_name(s, &shelf.loaded, key);
    let media_here = |_: &str| false;
    let v = viewer(s, &now, &name_of, &media_here);
    // In the words as the agent is given them, masked: a code is never found by its digits.
    let found = texts::search(&query, &shelf.texts, &shelf.requests, &shelf.outcomes, &v, limit);
    let mut lines = Vec::new();
    for f in &found {
        lines.push(format!("{}  [{}]", one_line(&f.title), f.conversation));
        lines.extend(message_lines(&f.message, &f.title).into_iter().map(|l| format!("  {l}")));
    }
    let mut text = if lines.is_empty() { vec![format!("No text holds “{}”.", one_line(&query))] } else { super::read::framed("The texts found, as their people wrote them,", &lines.join("\n")) };
    text.extend(access::left_out(shelf.kept));
    Ok(Answer { text: text.join("\n"), data: json!({ "found": found, "kept_from_agents": shelf.kept }) })
}

// ---------------------------------------------------------------- a text as an object

/// Whom a text is with, as the texts' tools name a conversation: the address
/// books' names, else the numbers as the person writes them.
fn whom(s: &Session, loaded: &Loaded, with: &[String]) -> String {
    let region = sioul_core::reach::region(&s.config);
    with.iter().map(|k| known_name(s, loaded, k).unwrap_or_else(|| calls::shown_number(k, region))).collect::<Vec<_>>().join(", ")
}

/// A text of the person's phones by its address (`sioul:text/…`, as `texts`
/// and `search_texts` give it; docs/texts.md, "A text is an object"), for
/// `link`: whom it is with. A text this computer does not hold is refused,
/// and one of a conversation kept from agents as the tools leave it out.
pub(super) fn text_named(s: &Session, uri: &str) -> Result<String, String> {
    let seal = sealer()?;
    let shelf = Shelf::read(s, &seal);
    let id = links::id_of(uri);
    match shelf.texts.iter().rev().find(|t| !t.print.is_empty() && !id.is_empty() && t.print.starts_with(&id)) {
        Some(t) => Ok(whom(s, &shelf.loaded, &t.with)),
        None if shelf.kept > 0 => Err(access::kept("This text, if it is one,")),
        None => Err(format!("No text at “{}”: `texts` and `search_texts` give their addresses.", one_line(uri))),
    }
}

/// The texts the tie index names for agents (`ties::TextSource`), so that
/// `links` follows a text and names it: those `tied` names (what the things'
/// ties point at, and the address asked), of conversations open to agents,
/// by whom each is with and its first words, masked as the texts' tools mask
/// them. None while the texts cannot be opened here.
pub(super) fn tie_sources(s: &Session, tied: &BTreeSet<String>) -> Vec<sioul_core::ties::TextSource> {
    if tied.is_empty() {
        return Vec::new();
    }
    let Ok(seal) = sealer() else { return Vec::new() };
    let shelf = Shelf::read(s, &seal);
    shelf
        .texts
        .iter()
        .filter(|t| tied.contains(&t.address()))
        .map(|t| sioul_core::ties::TextSource { address: t.address(), title: whom(s, &shelf.loaded, &t.with), detail: t.body.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect(), when: t.time().div_euclid(1000) })
        .collect()
}

/// The texts holding every word of `query`, for `find` (kind "text", or
/// any): in their words as agents are given them (masked: a code is never
/// found by its digits), a medium's name, or their people's names or
/// numbers; the newest written first, `limit` at most. Each as `find` gives
/// a thing: {uri, kind, title, detail, how, when, found}.
pub(super) fn find_texts(s: &Session, query: &str, limit: usize) -> Result<Vec<serde_json::Value>, String> {
    let seal = sealer()?;
    let shelf = Shelf::read(s, &seal);
    let now = sioul_core::zone::now();
    let name_of = |key: &str| known_name(s, &shelf.loaded, key);
    let media_here = |_: &str| false;
    let v = viewer(s, &now, &name_of, &media_here);
    let found = sioul_core::texts::search(query, &shelf.texts, &shelf.requests, &shelf.outcomes, &v, limit);
    Ok(found
        .into_iter()
        .filter(|f| !f.message.address.is_empty())
        .map(|f| json!({ "uri": f.message.address, "kind": "text", "title": f.title, "detail": one_line(&f.message.body.chars().take(80).collect::<String>()), "how": "", "when": f.message.when, "found": true }))
        .collect())
}

pub fn draft_text(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::texts;
    let to = args.needed_line("to")?;
    let region = sioul_core::reach::region(&s.config);
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let key = phones::key(&to, region);
    let phrase = super::kit::asked(s, args, &consent)?;
    let inserts = sioul_core::phrases::Inserts { to_name: known_name(s, &loaded, &key).unwrap_or_default(), ..sioul_core::phrases::Inserts::own(&s.config, "") };
    let (body, missing) = super::kit::with(&args.body("body")?, phrase.as_deref(), &inserts);
    if to.contains([',', ';']) {
        return Err("A draft goes to one person: Sioul does not send texts to a group from a computer.".into());
    }
    if let Some(why) = texts::refusal(&to, &body, region) {
        return Err(match why {
            "empty" => "“body” is needed: the words of the text.".to_string(),
            "too-long" => format!("A text drafted here holds at most {} characters.", texts::WRITE_MAX),
            "short-number" => format!("“{}” is no number a text can go to from a computer (a short number is refused).", one_line(&to)),
            other => format!("This text cannot be drafted: {other}."),
        });
    }
    if !consent.outside || Kept::of(s, &loaded, &consent).holds("", &key) {
        return Err(access::kept("This conversation"));
    }
    let seal = sealer()?;
    let draft = sioul_core::textdraft::TextDraft { id: texts::new_key(), to: key.clone(), conversation: texts::conversation_id(std::slice::from_ref(&key)), body, written: sioul_core::zone::now().timestamp().as_millisecond(), by: String::new() };
    sioul_core::textdraft::add(&draft, &seal)?;
    let who = known_name(s, &loaded, &key).unwrap_or_else(|| calls::shown_number(&key, region));
    let mut text = format!(
        "Saved as a draft in the Texts page, in the conversation with {}  [{}]\n(Not sent: the person reads it there, then uses it and sends it themselves, or discards it.)",
        one_line(&who),
        draft.conversation
    );
    let mut data = json!({ "id": draft.id, "conversation": draft.conversation, "to": who, "sent": false });
    super::kit::say(s, &missing, &mut text, &mut data);
    Ok(Answer { text, data })
}

// ---------------------------------------------------------------- every field (step 8 of the plan of 12 December 2026)
//
// Each text, draft, call and phone's message read whole (`fields`), and
// written where Sioul keeps something of it: a text's conversation read or
// archived, a draft's number and words, the Porch's word on a text, a call
// or a phone's message. Never the phone's own records, and nothing sent.

/// Now, in milliseconds.
fn now_ms() -> i64 {
    sioul_core::zone::now().timestamp().as_millisecond()
}

/// This computer's name in the sharing: its own logs of words and marks are written under it.
fn here() -> String {
    sioul_sync::share::Here::load(&sioul_core::config::state_dir()).id
}

/// A text's address: its fingerprint's (`texts::Print`), the same on every
/// phone; made from the text as its phone wrote it, never its masked words.
fn text_address(t: &sioul_core::texts::Text, region: Option<&phones::Region>) -> String {
    links::text_uri(&sioul_core::texts::Print::of(t).key(region))
}

/// The Porch's words said on every device, the older Seen logs' read as
/// their notices (`calls`, `messages`: a call's or a phone message's own id
/// → its notice).
fn words_said(calls: &BTreeMap<String, String>, messages: &BTreeMap<String, String>) -> notices::States {
    notices::Logs::here(&here()).states(&|kind, raw| match kind {
        notices::Kind::Call => calls.get(raw).cloned(),
        notices::Kind::Phone => messages.get(raw).cloned(),
        _ => None,
    })
}

/// A word of the Porch's an agent writes (`mark`): dismissed, read or done.
/// New is no word (the Porch shows what nobody said a word of); a call has no read state.
fn mark_asked(value: &Value, readable: bool) -> Result<Mark, String> {
    let word = value.as_str().unwrap_or_default();
    match Mark::parse(word) {
        Some(Mark::New) => Err("“mark” new is no word to write: the Porch shows what nobody said a word of, and Undo in Sioul's window takes a word back.".into()),
        Some(Mark::Read) if !readable => Err("“mark”: a call has no read state; dismissed or done.".into()),
        Some(mark) => Ok(mark),
        None => Err(format!("“mark” is dismissed, read or done; not “{}”.", one_line(word))),
    }
}

/// A word of the Porch's said of notices (`ids`), as its buttons say it:
/// one line in this computer's log of words and, for a call or a phone's
/// message, the same in the older Seen log beside (`seen`: its folder and
/// their own ids), for a Sioul that knows only Seen. Each file as it was
/// before and after, for Undo.
pub(super) fn say_word(ids: &[String], mark: Mark, seen: Option<(&std::path::Path, &[String])>) -> Result<Vec<FileChange>, String> {
    let here = here();
    let folder = notices::folder();
    let log = notices::own_file(&folder, &here);
    let before = crate::files::read_to_string(&log).ok();
    let at = notices::say(&folder, &here, ids, mark, now_ms())?;
    let mut files = vec![FileChange::of(&log, before)];
    if let Some((root, sources)) = seen {
        let older = calls::own_file(root, calls::SEEN_LOG, &here);
        let before = crate::files::read_to_string(&older).ok();
        notices::say_seen(root, &here, sources, mark, at)?;
        files.push(FileChange::of(&older, before));
    }
    files.retain(|f| f.before != f.after);
    Ok(files)
}

/// A call's notices, as the Calls list names them (`notices::call_id`): its
/// history's line's, and its screening's; each with the call's own id there.
fn call_notices(o: &calls::Object) -> Vec<(String, String)> {
    let who = if o.hidden { "hidden".to_string() } else { o.key.clone() };
    let mut out = Vec::new();
    if o.kind != "declined" && o.kind != "rang" {
        let source = format!("{}-{who}-{}", o.at, if o.out { "out" } else { "in" });
        out.push((notices::call_id(&o.phone, &source), source));
    }
    if let Some(held) = &o.screened {
        let source = held.id();
        out.push((notices::call_id(&o.phone, &source), source));
    }
    out
}

/// The calls' own ids → their notices, for the older Seen logs (`words_said`).
fn call_pairs(open: &[calls::Object]) -> BTreeMap<String, String> {
    open.iter().flat_map(call_notices).map(|(notice, source)| (source, notice)).collect()
}

/// A call's whole record, as agents read it (`calls`' `fields`, update_call):
/// what its screening noted, its history's line over it, whom it was with,
/// and the Porch's word on it.
fn call_record(o: &calls::Object, with: &str, states: &notices::States, masked: mask::Mask) -> Map<String, Value> {
    let mut value = serde_json::to_value(o.screened.clone().unwrap_or_default()).unwrap_or(Value::Null);
    if let (Value::Object(record), Ok(Value::Object(object))) = (&mut value, serde_json::to_value(o)) {
        record.extend(object);
    }
    let said = call_notices(o).iter().map(|(notice, _)| states.of(notice, notices::State::default())).filter(|state| state.mark.settled()).max_by_key(|state| state.at);
    let mark = said.map_or(Mark::New, |state| state.mark);
    super::shared::record("call", value, vec![("screened", json!(o.screened.is_some())), ("with", json!(with)), ("mark", json!(mark.as_str()))], masked)
}

/// A phone's message's whole record (`phone_messages`' `fields`,
/// update_phone_message): what the phone heard, its words as `text`
/// gives them (masked; none for a code or an app that sends who and when
/// only), and the Porch's word on it.
fn phone_record(l: &phonemsgs::Line, text: String, states: &notices::States, masked: mask::Mask) -> Map<String, Value> {
    let shown = phonemsgs::Line { text, ..l.clone() };
    let mark = states.of(&notices::phone_id(&l.device, &l.id), notices::State::default()).mark;
    super::shared::record("phone-message", serde_json::to_value(&shown).unwrap_or(Value::Null), vec![("phone", json!(l.device)), ("mark", json!(mark.as_str()))], masked)
}

/// A text's whole record (`texts`' `fields` of each message, update_text):
/// the phone's row, its words masked, and what Sioul keeps of it: its
/// conversation read up to it or archived, the Porch's word on it.
fn text_record(t: &sioul_core::texts::Text, shelf: &Shelf, states: &notices::States, masked: mask::Mask) -> Map<String, Value> {
    use sioul_core::texts;
    let conversation = texts::conversation_id(&t.with);
    let read = t.direction != "in" || shelf.marks.read.get(&conversation).is_some_and(|upto| t.at <= *upto);
    let archived = shelf.marks.archived(&conversation, shelf.newest(&conversation).max(t.at));
    let derived = if read { notices::State::derived(Mark::Read) } else { notices::State::default() };
    let mark = states.of(&notices::text_id(&t.device, &t.thread, &t.id), derived).mark;
    let facts = vec![
        ("address", json!(shelf.address(t))),
        ("conversation", json!(conversation)),
        ("sent", json!(t.sent)),
        ("phone", json!(t.device)),
        ("read", json!(read)),
        ("archived", json!(archived)),
        ("mark", json!(mark.as_str())),
    ];
    super::shared::record("text", serde_json::to_value(t).unwrap_or(Value::Null), facts, masked)
}

/// A draft's whole record (`texts`' `drafts`, update_text_draft), its words masked as any text.
fn draft_record(s: &Session, d: &sioul_core::textdraft::TextDraft) -> Map<String, Value> {
    let shown = sioul_core::textdraft::TextDraft { body: super::items::masked_notes(s, &d.body), ..d.clone() };
    super::shared::record("text-draft", serde_json::to_value(&shown).unwrap_or(Value::Null), Vec::new(), mask::of(s))
}

/// Why a draft cannot be written, as `texts::refusal` says it, in a sentence.
fn draft_refused(why: &str, to: &str) -> String {
    match why {
        "empty" => "“body” is needed: the words of the text.".to_string(),
        "too-long" => format!("A text drafted here holds at most {} characters.", sioul_core::texts::WRITE_MAX),
        "short-number" => format!("“{}” is no number a text can go to from a computer (a short number is refused).", one_line(to)),
        other => format!("This text cannot be drafted: {other}."),
    }
}

/// The `fields` given, required: what a tool of these changes.
fn fields_needed(args: &Args, what: &str) -> Result<Map<String, Value>, String> {
    super::fields::given(args)?.ok_or_else(|| format!("“fields” is needed: what changes of the {what}, as its record's `fields` give them."))
}

/// What the agent is told once a change is said in the window, or that nothing changed.
fn said(line: Option<String>) -> String {
    super::settings::told(line)
}

pub fn update_text(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::texts;
    let wanted = args.needed_line("text")?;
    let given = fields_needed(args, "text")?;
    let seal = sealer()?;
    let shelf = Shelf::read(s, &seal);
    let region = sioul_core::reach::region(&s.config);
    let Some(text) = shelf.texts.iter().find(|t| shelf.address(t) == wanted) else {
        return Err(if shelf.kept > 0 { access::kept("This text, if it is one,") } else { format!("No text at “{}”: `texts` gives each text's address, in the `fields` of each message of a conversation.", one_line(&wanted)) });
    };
    let states = words_said(&BTreeMap::new(), &BTreeMap::new());
    let record = text_record(text, &shelf, &states, mask::of(s));
    let changes = super::fields::changed("text", &record, &given)?;
    // Each value read before anything is written.
    let read = match changes.get("read") {
        None => false,
        Some(Value::Bool(true)) => true,
        Some(Value::Bool(false)) => return Err("“read” is written true only: a read mark covers every text before it on every device, and Undo in Sioul's window alone takes one back.".into()),
        Some(_) => return Err("“read” is true or false.".into()),
    };
    let archived = match changes.get("archived") {
        None => None,
        Some(Value::Bool(archive)) => Some(*archive),
        Some(_) => return Err("“archived” is true or false.".into()),
    };
    let mark = changes.get("mark").map(|value| mark_asked(value, true)).transpose()?;
    if changes.is_empty() {
        return Ok(Answer { text: said(None), data: json!({ "text": wanted, "changed": false, "fields": record }) });
    }
    let here = here();
    let root = texts::folder();
    let conversation = texts::conversation_id(&text.with);
    let marks_file = texts::own_file(&root, texts::MARKS, &here);
    let before = crate::files::read_to_string(&marks_file).ok();
    let now = now_ms();
    // Read up to it, as opening its conversation in the Texts page marks it: a word Read says it too.
    if read || mark == Some(Mark::Read) {
        texts::write_mark(&root, &here, &texts::TextMark { at: now, conversation: conversation.clone(), read: text.at, ..texts::TextMark::default() }, &seal)?;
    }
    if let Some(archive) = archived {
        let newest = shelf.newest(&conversation).max(text.at);
        texts::write_mark(&root, &here, &texts::TextMark { at: now, conversation: conversation.clone(), archived: if archive { newest.max(1) } else { 0 }, restored: !archive, ..texts::TextMark::default() }, &seal)?;
    }
    let mut files = vec![FileChange::of(&marks_file, before)];
    if let Some(mark) = mark {
        files.extend(say_word(&[notices::text_id(&text.device, &text.thread, &text.id)], mark, None)?);
    }
    files.retain(|f| f.before != f.after);
    let who = text.with.iter().map(|k| known_name(s, &shelf.loaded, k).unwrap_or_else(|| calls::shown_number(k, region))).collect::<Vec<_>>().join(", ");
    let line = (!files.is_empty()).then(|| s.say("agent-text-marked", &[("who", one_line(&who))]));
    if let Some(line) = &line {
        super::items::say_in_window(line.clone(), files);
    }
    let after = Shelf::read(s, &seal);
    let record = after.texts.iter().find(|t| after.address(t) == wanted).map(|t| Value::Object(text_record(t, &after, &words_said(&BTreeMap::new(), &BTreeMap::new()), mask::of(s)))).unwrap_or(Value::Null);
    Ok(Answer { text: said(line.clone()), data: json!({ "text": wanted, "changed": line.is_some(), "fields": record }) })
}

pub fn update_text_draft(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::{textdraft, texts};
    let id = args.needed_line("draft")?;
    let given = fields_needed(args, "draft")?;
    let seal = sealer()?;
    let region = sioul_core::reach::region(&s.config);
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let kept = Kept::of(s, &loaded, &consent);
    let open = |key: &str| consent.outside && !kept.holds("", key);
    let Some(draft) = textdraft::all(&seal).into_iter().find(|d| d.id == id) else {
        return Err(format!("No draft “{}” waits in the Texts page: `texts` gives a conversation's drafts, each with its id.", one_line(&id)));
    };
    if !open(&phones::key(&draft.to, region)) {
        return Err(access::kept("This draft's conversation"));
    }
    let record = draft_record(s, &draft);
    let changes = super::fields::changed("text-draft", &record, &given)?;
    let to = match changes.get("to") {
        None => draft.to.clone(),
        Some(Value::String(to)) => to.trim().to_string(),
        Some(_) => return Err("“to” is one number, as text.".into()),
    };
    let body = match changes.get("body") {
        None => draft.body.clone(),
        Some(Value::String(body)) => body.clone(),
        Some(_) => return Err("“body” is text.".into()),
    };
    if changes.is_empty() {
        return Ok(Answer { text: said(None), data: json!({ "draft": id, "changed": false, "fields": record, "sent": false }) });
    }
    if to.contains([',', ';']) {
        return Err("A draft goes to one person: Sioul does not send texts to a group from a computer.".into());
    }
    if let Some(why) = texts::refusal(&to, &body, region) {
        return Err(draft_refused(why, &to));
    }
    let key = phones::key(&to, region);
    if !open(&key) {
        return Err(access::kept("This conversation"));
    }
    let file = textdraft::path();
    let before = crate::files::read_to_string(&file).ok();
    let changed = textdraft::TextDraft { to, conversation: texts::conversation_id(std::slice::from_ref(&key)), body, ..draft.clone() };
    textdraft::remove_in(&file, &draft.id, &seal)?;
    textdraft::add_in(&file, &changed, &seal)?;
    let who = known_name(s, &loaded, &key).unwrap_or_else(|| calls::shown_number(&key, region));
    let line = s.say("agent-text-draft-changed", &[("who", one_line(&who))]);
    super::items::say_in_window(line.clone(), vec![FileChange::of(&file, before)]);
    Ok(Answer { text: format!("{}\n(Not sent: the person reads it in the Texts page, then sends it or discards it.)", said(Some(line))), data: json!({ "draft": id, "changed": true, "fields": draft_record(s, &changed), "sent": false }) })
}

pub fn update_call(s: &Session, args: &Args) -> Result<Answer, String> {
    let wanted = args.needed_line("call")?;
    let given = fields_needed(args, "call")?;
    let shelf = CallShelf::read(s, i64::MIN);
    let Some(o) = shelf.open.iter().find(|o| o.address == wanted) else {
        return Err(if shelf.closed > 0 { access::kept("This call, if it is one,") } else { format!("No call at “{}”: `calls` gives each call's address.", one_line(&wanted)) });
    };
    let states = words_said(&call_pairs(&shelf.open), &BTreeMap::new());
    let who = call_with(s, &shelf.loaded, o);
    let record = call_record(o, &who, &states, mask::of(s));
    let changes = super::fields::changed("call", &record, &given)?;
    let Some(value) = changes.get("mark") else {
        return Ok(Answer { text: said(None), data: json!({ "call": wanted, "changed": false, "fields": record }) });
    };
    let mark = mark_asked(value, false)?;
    let notices: Vec<(String, String)> = call_notices(o);
    let ids: Vec<String> = notices.iter().map(|(notice, _)| notice.clone()).collect();
    let sources: Vec<String> = notices.iter().map(|(_, source)| source.clone()).collect();
    let files = say_word(&ids, mark, Some((calls::folder().as_path(), sources.as_slice())))?;
    let line = (!files.is_empty()).then(|| s.say("agent-call-marked", &[("who", one_line(&who))]));
    if let Some(line) = &line {
        super::items::say_in_window(line.clone(), files);
    }
    let after = CallShelf::read(s, i64::MIN);
    let record = after.open.iter().find(|o| o.address == wanted).map(|o| Value::Object(call_record(o, &who, &words_said(&call_pairs(&after.open), &BTreeMap::new()), mask::of(s)))).unwrap_or(Value::Null);
    Ok(Answer { text: said(line.clone()), data: json!({ "call": wanted, "changed": line.is_some(), "fields": record }) })
}

pub fn update_phone_message(s: &Session, args: &Args) -> Result<Answer, String> {
    let wanted = args.needed_line("message")?;
    let given = fields_needed(args, "message")?;
    let shelf = MessageShelf::read(s, i64::MIN);
    let Some(l) = shelf.open.iter().find(|l| l.id == wanted) else {
        return Err(if shelf.closed > 0 || shelf.waiting > 0 { access::kept("This message, if it is one,") } else { format!("No message “{}” from a phone: `phone_messages` gives each its id, in its `fields`.", one_line(&wanted)) });
    };
    let looked = sioul_core::words::Words::of(&s.config);
    let pairs: BTreeMap<String, String> = shelf.open.iter().map(|l| (l.id.clone(), notices::phone_id(&l.device, &l.id))).collect();
    let states = words_said(&BTreeMap::new(), &pairs);
    let record = phone_record(l, message_words(&looked, l, mask::of(s)), &states, mask::of(s));
    let changes = super::fields::changed("phone-message", &record, &given)?;
    let Some(value) = changes.get("mark") else {
        return Ok(Answer { text: said(None), data: json!({ "message": wanted, "changed": false, "fields": record }) });
    };
    let mark = mark_asked(value, true)?;
    let files = say_word(&[notices::phone_id(&l.device, &l.id)], mark, Some((phonemsgs::folder().as_path(), std::slice::from_ref(&l.id))))?;
    let app = if l.label.is_empty() { l.app.clone() } else { l.label.clone() };
    let line = (!files.is_empty()).then(|| s.say("agent-phone-message-marked", &[("app", one_line(&app))]));
    if let Some(line) = &line {
        super::items::say_in_window(line.clone(), files);
    }
    let record = phone_record(l, message_words(&looked, l, mask::of(s)), &words_said(&BTreeMap::new(), &pairs), mask::of(s));
    Ok(Answer { text: said(line.clone()), data: json!({ "message": wanted, "changed": line.is_some(), "fields": record }) })
}
