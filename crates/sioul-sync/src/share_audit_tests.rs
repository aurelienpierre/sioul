// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What travels between devices, as one table (the sync audit of 12
//! December 2026, docs/database.md, "What travels, setting by setting"):
//! every setting of `config.toml` and every store of the sharing has a row
//! saying how the sharing carries it, and two devices (two profiles in
//! their own folders, one sharing folder) check each row: the value changed
//! on one reaches the other, or stays on it when it is the device's own.
//!
//! - `every_setting_has_its_row`: each key of the settings' catalogue
//!   (`sioul_core::config::KEY_CATALOG_JSON`, made from `Config` at build
//!   time) is under a row; a new setting without its row fails here.
//! - `each_setting_divides_as_its_row_says`: the row's word (an entry per
//!   key, an element of a keyed list, a whole list, the device's own) is
//!   what the sharing's rules make of its sample.
//! - `each_setting_travels_between_two_devices_as_its_row_says`: set on one
//!   device, exchanged, read on the other.
//! - `two_devices_changing_two_settings_at_once_keep_both`: two rows changed
//!   at once, one on each device, both kept on both.
//! - `every_store_has_its_row` and `each_store_travels_between_two_devices`:
//!   the same for the sharing's files and folders.
//! - The settings' format 3 (topics and availabilities by their ids): its
//!   gate, devices of both formats mixed, two and three, concurrent topics
//!   kept, no topic ever lost, and never a take-out of the whole list.
//!
//! Fiction only.

use super::tests::{Computer, MINUTE, NOW, quick_key, scratch};
use super::*;

/// How the sharing carries a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    /// Each key an entry of its own: two devices changing two keys each keep
    /// both; one key changed on both, the later word.
    Entry,
    /// One element of a keyed list, by its id (format 2): two devices adding
    /// or changing two elements keep both.
    Element,
    /// The whole list one entry: changed on two devices at once, the later
    /// list wins whole.
    Whole,
    /// This device's own: never sent, never written by another device.
    Local,
}

/// A row of the table: a setting by its catalogue path (or the start of
/// it: `agenda` stands for every key below it that has no row of its own),
/// how it travels, device A's sample, and for a setting of the device's own
/// B's own value (else empty). For `Local`, each sample's last line is the
/// setting itself.
struct Setting {
    key: &'static str,
    how: How,
    a: &'static str,
    b: &'static str,
}

const fn row(key: &'static str, how: How, a: &'static str) -> Setting {
    Setting { key, how, a, b: "" }
}

const fn own(key: &'static str, a: &'static str, b: &'static str) -> Setting {
    Setting { key, how: How::Local, a, b }
}

/// Every setting of `config.toml`, as the audit's table says it (see
/// docs/database.md, "What travels, setting by setting").
const SETTINGS: &[Setting] = &[
    row("language", How::Entry, "language = \"fr\"\n"),
    // The topics' list travels whole in format 2, as every row is checked here: two devices adding a topic
    // each in the same exchange keep the later list. Once every device reads the settings' format 3, each
    // topic is an entry by its id (`CONFIG_RULES_3`, the tests of format 3 below).
    row("topic", How::Whole, "[[topic]]\nid = \"bank\"\nname = \"Bank\"\narea = \"admin\"\n"),
    row("topics_day_one", How::Entry, "topics_day_one = \"2026-10-05\"\n"),
    // Tags' looks: each icon and each colour an entry of its own (docs/looks.md).
    row("looks", How::Entry, "[looks.category.admin]\nicon = \"document-sign\"\ncolour = \"#27ae60\"\n\n[looks.topic.bank]\nicon = \"view-bank\"\n"),
    row("theme", How::Entry, "theme = \"dark\"\n"),
    // The keys of the window's commands (docs/qt-quick.md): one person, one set of habits on every keyboard.
    row("keys", How::Entry, "[keys]\nrefresh = \"F7\"\nregion-next = \"none\"\n"),
    row("places_named", How::Entry, "places_named = true\n"),
    row("screen_colours", How::Entry, "screen_colours = false\n"),
    row("calmer_colours", How::Entry, "calmer_colours = \"more\"\n"),
    own("device_kind", "device_kind = \"tablet\"\n", "device_kind = \"phone\"\n"),
    row("device", How::Entry, "[device.d1]\nname = \"Desk\"\narea = \"work\"\n"),
    own("case_store", "case_store = \"~/Notes\"\n", "case_store = \"~/Phone/Notes\"\n"),
    row("share_projects", How::Entry, "share_projects = true\n"),
    row("share_never", How::Whole, "share_never = [\"Private\"]\n"),
    own("known_senders", "known_senders = \"~/desk/known.txt\"\n", "known_senders = \"~/phone/known.txt\"\n"),
    own("blocked_senders", "blocked_senders = \"~/desk/blocked.txt\"\n", "blocked_senders = \"~/phone/blocked.txt\"\n"),
    own("history_weeks", "history_weeks = 4\n", "history_weeks = 8\n"),
    row("fetch_minutes", How::Entry, "fetch_minutes = 15\n"),
    row("notes_folder", How::Entry, "notes_folder = \"Inbox\"\n"),
    row("filed_words", How::Whole, "filed_words = [\"invoice\"]\n"),
    own("reading", "[reading]\nfamily = \"Inter\"\n", "[reading]\nfamily = \"Noto Sans\"\n"),
    row("mail", How::Entry, "[mail]\nthreads = true\ngravatar = false\n"),
    row("mail.filter", How::Whole, "[[mail.filter]]\nname = \"Receipts\"\nenabled = true\n"),
    row("mail.images_from", How::Whole, "[mail]\nimages_from = [\"example.org\"]\n"),
    row("spam", How::Entry, "[spam]\nthreshold_spam = 0.9\n"),
    own("spam.train_here", "[spam]\ntrain_here = false\n", "[spam]\ntrain_here = true\n"),
    own("spam.train_network", "[spam]\ntrain_network = \"any\"\n", "[spam]\ntrain_network = \"unmetered\"\n"),
    row("tasks", How::Entry, "[tasks]\nlist = \"cloud/tasks\"\n"),
    row("tasks.kind", How::Element, "[[tasks.kind]]\nid = \"k1\"\nlabel = \"Call\"\n"),
    row("travel", How::Entry, "[travel]\nway = \"bike\"\ndetour = 1.3\nunknown = 15\n\n[travel.speed]\nbike = 13\n"),
    row("written", How::Entry, "[written]\nsheet = \"In writing/How to communicate with me.md\"\nphrases = \"In writing/My ready sentences\"\n"),
    row("planning", How::Entry, "[planning]\nwindow_days = 7\n"),
    row("agenda", How::Entry, "[agenda]\nday_start = 8\n\n[agenda.calendars.\"cloud/family\"]\narea = \"leisure\"\n"),
    own("agenda.time_zone", "[agenda]\ntime_zone = \"Asia/Tokyo\"\n", "[agenda]\ntime_zone = \"Europe/Paris\"\n"),
    // Whole in format 2; by its id in the settings' format 3, as the topics.
    row("agenda.availabilities", How::Whole, "[[agenda.availabilities]]\nid = \"a1\"\nname = \"Work\"\n"),
    row("agenda.send_hours", How::Whole, "[agenda]\nsend_hours = [\"09:00-12:00\"]\n"),
    row("map", How::Entry, "[map]\nsearch = \"none\"\n"),
    row("contacts", How::Entry, "[contacts]\nregion = \"FR\"\n"),
    // The words you added to a list and those you took away, one each (docs/words.md).
    row("words", How::Element, "[words.letters.senders]\nadd = [\"Acme\"]\n"),
    row("reminders", How::Entry, "[reminders]\npayment_days = 3\n"),
    row("notices", How::Entry, "[notices]\ninformative_minutes = 5\n"),
    row("notify", How::Entry, "[notify]\nmail = \"work\"\n"),
    row("attention", How::Entry, "[attention.mail]\nneutral = \"work\"\n"),
    row("free_time", How::Entry, "[free_time]\nmoves = true\n"),
    row("pause", How::Entry, "[pause]\npace = 6\n"),
    row("dnd", How::Entry, "[dnd]\nsleep = true\n"),
    own("dnd.background", "[dnd]\nbackground = false\n", "[dnd]\nbackground = true\n"),
    own("dnd.code_fetch", "[dnd]\ncode_fetch = true\n", "[dnd]\ncode_fetch = false\n"),
    row("screening", How::Entry, "[screening]\nstrangers = \"voicemail\"\n"),
    own("letters.inbox", "[letters]\ninbox = \"~/desk/Scans\"\n", "[letters]\ninbox = \"~/phone/Scans\"\n"),
    own("letters.folder", "[letters]\nfolder = \"~/desk/Letters\"\n", "[letters]\nfolder = \"~/phone/Letters\"\n"),
    // A written letter's defaults (Letters ▸ ⚙, docs/letters.md): the country format and the envelope
    // when a letter names none, each an entry of its own; what follows the sender's address (phone,
    // e-mail), a small list chosen in one place, whole. The person's own choices, the same on every device.
    row("letters.format", How::Entry, "[letters]\nformat = \"us\"\n"),
    row("letters.envelope", How::Entry, "[letters]\nenvelope = \"c5\"\n"),
    // The envelopes measured by the person, one entry each: two added on two devices are both kept.
    row("letters.envelopes", How::Entry, "[letters.envelopes.brown]\nname = \"Brown\"\npaper = \"a4\"\nfolded = 2\nleft = 110.0\ntop = 50.0\nright = 190.0\nbottom = 85.0\n"),
    row("letters.from_shows", How::Whole, "[letters]\nfrom_shows = [\"phone\", \"email\"]\n"),
    own("papers.folder", "[papers]\nfolder = \"~/desk/Papers\"\n", "[papers]\nfolder = \"~/phone/Papers\"\n"),
    row("plain", How::Entry, "[plain]\nnotes = \"Mes notes\"\n"),
    own("plain.carry", "[plain]\ncarry = \"sealed\"\n", "[plain]\ncarry = \"plain\"\n"),
    own("plain.account", "[plain]\naccount = \"cloud\"\n", "[plain]\naccount = \"other\"\n"),
    row("supplies", How::Entry, "[supplies]\nlist = \"cloud/errands\"\n"),
    row("routine", How::Element, "[[routine]]\nid = \"r1\"\ntitle = \"Morning\"\n"),
    row("weather", How::Entry, "[weather]\nplace = \"Lyon\"\n"),
    row("bitwarden", How::Entry, "[bitwarden]\nlock_after = 15\n"),
    row("github", How::Entry, "[github]\nenabled = true\n"),
    row("invoice", How::Entry, "[invoice]\ncurrency = \"EUR\"\n"),
    // Where invoices marked for health go (`invoice::CareFolder`): the person's word, as `invoice.folder`
    // travels, an entry of its own; a folder another device lacks is made there at the first copy.
    row("invoice.care_folder", How::Entry, "[invoice]\ncare_folder = \"none\"\n"),
    row("mcp", How::Entry, "[mcp]\nspam = true\n"),
    row("extensions", How::Entry, "[extensions.calendars]\n\"planity/x\" = \"cloud/planity\"\n"),
    own("extensions.manifest", "[extensions]\nmanifest = \"/desk/manifest.toml\"\n", "[extensions]\nmanifest = \"/phone/manifest.toml\"\n"),
    own("extensions.private_lists", "[extensions]\nprivate_lists = [\"https://a.example.org/l.toml\"]\n", "[extensions]\nprivate_lists = [\"https://b.example.org/l.toml\"]\n"),
    row("clients", How::Entry, "[clients]\nprotect = true\n"),
    // The optional features (docs/features.md): a key each, an offer each with its day.
    row("features", How::Entry, "[features]\nbudgets = false\n"),
    row("offers", How::Entry, "[offers]\nbudgets = 2026-12-22\n"),
    row("account", How::Element, "[[account]]\nid = \"perso\"\nkind = \"imap\"\naddress = \"me@example.org\"\n"),
    own("account[].maildir", "[[account]]\nid = \"perso\"\nmaildir = \"/desk/mail\"\n", "[[account]]\nid = \"perso\"\nmaildir = \"/phone/mail\"\n"),
    own("account[].history_weeks", "[[account]]\nid = \"perso\"\nhistory_weeks = 4\n", "[[account]]\nid = \"perso\"\nhistory_weeks = 12\n"),
    row("site", How::Element, "[[site]]\nid = \"s1\"\nname = \"Bank\"\nurl = \"https://bank.example.org\"\n"),
    row("site_order", How::Whole, "site_order = [\"s1\"]\n"),
    row("window", How::Whole, "[[window]]\nday = \"mon\"\nstart = \"09:00\"\nend = \"10:00\"\n"),
    // The hours of « Ménage » (M2, settings' format 6): a list that travels whole, as the windows (review 23 R23-1).
    row("household_window", How::Whole, "[[household_window]]\nday = \"sat\"\nstart = \"10:00\"\nend = \"12:00\"\n"),
    row("office_hours", How::Whole, "[[office_hours]]\nday = \"tue\"\nstart = \"14:00\"\nend = \"16:00\"\n"),
    row("time_off", How::Element, "[[time_off]]\nfrom = \"2026-12-24\"\nuntil = \"2026-12-26\"\n"),
    row("vacations", How::Entry, "[vacations]\nwhose = \"mine\"\n"),
    row("quiet", How::Whole, "[quiet]\nwork = [\"client\"]\n"),
    row("porch", How::Entry, "[porch]\nvoicemail_seconds = 20\n"),
    row("reach", How::Whole, "[reach]\nsafe = [\"family\"]\n"),
    // The devices of calls in sites, by the names this device's system gives them: its own
    // since the sync audit (`local_now` keeps an older device's from being taken out).
    own("calls", "[calls]\nmicrophone = \"Desk microphone\"\n", "[calls]\nmicrophone = \"Phone microphone\"\n"),
    row("presets", How::Entry, "[presets.missed-call-task]\non = true\n"),
    // Main's settings since 14 December (review of 22 December 2026, F-SA4): the rows of the lists
    // as this screen shows them, each device's own; the times for you, whole in format 2, by their
    // ids in the settings' format 3, as the topics.
    own("rows", "[rows]\npictures = \"grey\"\n", "[rows]\npictures = \"hidden\"\n"),
    row("for_you", How::Whole, "[[for_you]]\nid = \"f1\"\nfrom = \"18:00\"\nto = \"19:00\"\n"),
    row("format", How::Entry, "format = 4\n"),
    // « La journée »'s folder and what Enter does on its page: plain keys, one entry each (the
    // coordinator's note on CI 51643266336: they had no row).
    row("days_folder", How::Entry, "days_folder = \"Journées\"\n"),
    row("days_enter", How::Entry, "days_enter = \"task\"\n"),
    // The custody planner's rotations: whole until the settings' format 4, as every row is checked
    // here (two devices changing a rotation each in the same exchange keep the later list); by
    // their ids from settings format 4, once every device reads it (`CONFIG_RULES_4`, the tests of
    // format 4 below).
    row("rotation", How::Whole, "[[rotation]]\nid = \"r1\"\nabout = \"school\"\n"),
    // « Noter mes nuits et mes siestes » (H6): one entry, the switch every device follows.
    row("sleep", How::Entry, "[sleep]\nnoted = false\n"),
    // The medicines' list: renewed by itself or not, and from where; each entry its own.
    row("medicines", How::Entry, "[medicines]\nrenew = false\n"),
];

/// The format 2 rules of `config.toml`, as every device writes it now.
fn settings_rules() -> &'static Rules {
    CONFIG_RULES.at(FORMAT)
}

/// The row a catalogue path falls under: the longest row it begins with.
fn row_of(path: &str) -> Option<&'static Setting> {
    SETTINGS
        .iter()
        .filter(|row| path == row.key || path.strip_prefix(row.key).is_some_and(|rest| rest.starts_with('.') || rest.starts_with('[')))
        .max_by_key(|row| row.key.len())
}

/// The settings' catalogue, path by path.
fn catalogue() -> Vec<String> {
    let catalogue: serde_json::Value = serde_json::from_str(sioul_core::config::KEY_CATALOG_JSON).unwrap();
    catalogue["fields"].as_array().unwrap().iter().filter_map(|f| f["path"].as_str().map(str::to_string)).collect()
}

/// A sample's last line, the setting a `Local` row names.
fn last_line(text: &str) -> &str {
    text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default()
}

/// Each key of the settings' catalogue is under a row, and each row names
/// keys of the catalogue: a setting added to `Config` without saying how
/// it travels fails here, and so does a row left behind.
#[test]
fn every_setting_has_its_row() {
    let paths = catalogue();
    assert!(paths.len() > 100, "the catalogue reads: {}", paths.len());
    // A table whose every key has a row (`letters`: its inbox and its folder) needs none of its own.
    let parent = |p: &str| SETTINGS.iter().any(|r| r.key.starts_with(&format!("{p}.")) || r.key.starts_with(&format!("{p}[")));
    let missing: Vec<&String> = paths.iter().filter(|p| row_of(p.as_str()).is_none() && !parent(p.as_str())).collect();
    assert!(missing.is_empty(), "settings with no row in share_audit_tests::SETTINGS (say how each travels): {missing:?}");
    for row in SETTINGS {
        assert!(paths.iter().any(|p| p == row.key || p.starts_with(&format!("{}.", row.key)) || p.starts_with(&format!("{}[", row.key))), "{}: no such setting in the catalogue", row.key);
    }
    // The device's own settings are the rules' own (`CONFIG_LOCAL`, an account's `maildir` and `history_weeks`), and only those.
    let own: BTreeSet<String> = SETTINGS.iter().filter(|r| r.how == How::Local).map(|r| r.key.to_string()).collect();
    let account = settings_rules().keyed.iter().find(|k| k.list == "account").unwrap();
    let rules: BTreeSet<String> = CONFIG_LOCAL.iter().map(|k| k.to_string()).chain(account.local.iter().map(|f| format!("account[].{f}"))).collect();
    assert_eq!(own, rules, "the rows of the device's own settings and the sharing's rules agree");
    let mut keys: Vec<&str> = SETTINGS.iter().map(|r| r.key).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), SETTINGS.len(), "each row once");
}

/// What the sharing's rules make of each row's sample is what the row says:
/// one entry per key, an element of a keyed list by its id, a whole list,
/// or nothing at all for the device's own.
#[test]
fn each_setting_divides_as_its_row_says() {
    for row in SETTINGS {
        let entries = toml_entries(row.a, settings_rules()).unwrap_or_else(|e| panic!("{}: {e}", row.key));
        let marked = entries.iter().any(|(name, _)| name.contains(MARK));
        let lists = entries.iter().any(|(name, value)| !name.contains(MARK) && matches!(leaf_value(value), Ok(toml::Value::Array(_))));
        match row.how {
            How::Entry => assert!(!entries.is_empty() && !marked && !lists, "{}: one entry per key, {entries:?}", row.key),
            How::Element => assert!(marked, "{}: an element of a keyed list, {entries:?}", row.key),
            How::Whole => assert!(!marked && lists, "{}: the whole list one entry, {entries:?}", row.key),
            How::Local => {
                let value = last_line(row.a).split_once('=').map(|(_, v)| v.trim()).unwrap();
                assert!(!entries.iter().any(|(name, v)| v.contains(value) || name.contains(value)), "{}: never sent, {entries:?}", row.key);
                assert_ne!(last_line(row.a), last_line(row.b), "{}: each device its own value", row.key);
            }
        }
    }
}

/// The device's own entry in the folder, saying it reads format 2 and has
/// every store a version added: the gated stores travel between the two.
fn says_every_gate(c: &Computer, folder: &Path, key: &[u8; 32]) {
    says_gates(c, folder, key, ANSWERS_SHARED);
}

/// `says_every_gate`, the stores of your answers said as `answers` (0: an older Sioul's).
fn says_gates(c: &Computer, folder: &Path, key: &[u8; 32], answers: u32) {
    says_formats(c, folder, key, answers, 0);
}

/// `says_gates`, the settings' format said as `settings` (`SETTINGS_FORMAT`,
/// or 0: a Sioul before it, 0.5.4, which says nothing past format 2).
fn says_formats(c: &Computer, folder: &Path, key: &[u8; 32], answers: u32, settings: u32) {
    let id = c.id.clone();
    crate::devices::change(&crate::devices::own_path(&c.roots.state), Some((folder, key)), |e| {
        e.id = id;
        e.kind = crate::devices::COMPUTER.into();
        e.working = true;
        e.format = FORMAT;
        e.own_time = OWN_TIME_SHARED;
        e.meeting_lines = MEETING_LINES_SHARED;
        e.notices = NOTICES_SHARED;
        e.movements = MOVEMENTS_SHARED;
        e.persons = PERSONS_SHARED;
        e.clients = CLIENTS_SHARED;
        e.supplies = SUPPLIES_SHARED;
        e.topics = TOPICS_SHARED;
        e.rules = RULES_SHARED;
        e.apart = APART_SHARED;
        e.background = BACKGROUND_SHARED;
        e.turns = TURNS_MINUTES;
        e.reads.insert(SLEEP_READS.to_string(), SLEEP_SHARED);
        e.reads.insert(READINGS_READS.to_string(), READINGS_SHARED);
        e.reads.insert(PLACES_READS.to_string(), PLACES_SHARED);
        e.reads.insert(TRAVEL_READS.to_string(), TRAVEL_SHARED);
        e.reads.insert(WHERE_READS.to_string(), WHERE_SHARED);
        e.reads.insert(GESTURES_READS.to_string(), GESTURES_SHARED);
        medicines_read(&mut e.reads);
        e.answers = answers;
        e.part_formats = if settings > 2 { [("settings".to_string(), settings)].into() } else { BTreeMap::new() };
    })
    .unwrap();
}

/// Two devices sharing one folder, each writing format 2.
struct Pair {
    base: PathBuf,
    folder: PathBuf,
    key: [u8; 32],
    a: Computer,
    b: Computer,
    now: i64,
    /// What B's entry says of the stores of your answers (0: an older Sioul's, which has none).
    b_answers: u32,
}

impl Pair {
    fn new(name: &str) -> Pair {
        Pair::with_b_answers(name, ANSWERS_SHARED)
    }

    /// Two devices, B's entry saying `b_answers` of the stores of your answers from the start.
    fn with_b_answers(name: &str, b_answers: u32) -> Pair {
        let base = scratch(name);
        let folder = base.join("Sync").join("Sioul");
        let key = quick_key(&folder, "four words make a passphrase").unwrap();
        let (a, b) = (Computer::new(&base, "a"), Computer::new(&base, "b"));
        // Each with its settings' file: a file not there is not one to write into.
        a.write("config/config.toml", "# A\n");
        b.write("config/config.toml", "# B\n");
        let mut pair = Pair { base, folder, key, a, b, now: NOW, b_answers };
        for _ in 0..4 {
            pair.both();
            if format_of(&pair.a.memory) >= 2 && format_of(&pair.b.memory) >= 2 {
                return pair;
            }
        }
        panic!("{name}: never wrote format 2");
    }

    /// A, then B, each saying what it reads.
    fn both(&mut self) {
        for (c, answers) in [(&self.a, ANSWERS_SHARED), (&self.b, self.b_answers)] {
            says_gates(c, &self.folder, &self.key, answers);
            c.exchange(&self.folder, &self.key, self.now);
            self.now += MINUTE;
        }
    }
}

impl Drop for Pair {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

/// Each row, on two devices of its own: A's sample written and exchanged,
/// B reads it; a setting of the device's own stays on each, B's value kept.
#[test]
fn each_setting_travels_between_two_devices_as_its_row_says() {
    for (n, row) in SETTINGS.iter().enumerate() {
        let mut pair = Pair::new(&format!("audit-setting-{n}"));
        pair.a.write("config/config.toml", row.a);
        if !row.b.is_empty() {
            pair.b.write("config/config.toml", row.b);
        }
        pair.both();
        pair.both();
        let on_b = pair.b.read("config/config.toml");
        match row.how {
            How::Local => {
                assert!(on_b.contains(last_line(row.b)), "{}: B keeps its own value: {on_b}", row.key);
                assert!(!on_b.contains(last_line(row.a)), "{}: A's own value never reaches B: {on_b}", row.key);
            }
            _ => {
                let theirs: BTreeSet<(String, String)> = toml_entries(&on_b, settings_rules()).unwrap().into_iter().collect();
                for entry in toml_entries(row.a, settings_rules()).unwrap() {
                    assert!(theirs.contains(&entry), "{}: {entry:?} reaches B: {on_b}", row.key);
                }
            }
        }
    }
}

/// Two settings changed at once, one on each device, in the same exchange:
/// both kept on both (each row's sample beside the next row's of another
/// table); then the same tag's icon on one and its colour on the other,
/// two tags of one type, two sites, two days off: both kept.
#[test]
fn two_devices_changing_two_settings_at_once_keep_both() {
    let shared: Vec<&Setting> = SETTINGS.iter().filter(|r| matches!(r.how, How::Entry | How::Element)).collect();
    let top = |key: &str| key.split(['.', '[']).next().unwrap_or_default().to_string();
    let mut cases: Vec<(String, &str, &str)> = Vec::new();
    // Each row once, beside the next of another table.
    let mut paired = BTreeSet::new();
    for (i, first) in shared.iter().enumerate() {
        if paired.contains(&i) {
            continue;
        }
        if let Some((j, second)) = shared.iter().enumerate().skip(i + 1).find(|(j, r)| !paired.contains(j) && top(r.key) != top(first.key)) {
            paired.extend([i, j]);
            cases.push((format!("{} and {}", first.key, second.key), first.a, second.a));
        }
    }
    let by_hand = [
        ("a tag's icon and its colour", "[looks.category.admin]\nicon = \"document-sign\"\n", "[looks.category.admin]\ncolour = \"#27ae60\"\n"),
        ("two tags of one type", "[looks.topic.bank]\nicon = \"view-bank\"\n", "[looks.topic.health]\ncolour = \"#c0392b\"\n"),
        ("two sites", "[[site]]\nid = \"s1\"\nname = \"Bank\"\n", "[[site]]\nid = \"s2\"\nname = \"Taxes\"\n"),
        ("two days off", "[[time_off]]\nfrom = \"2026-12-24\"\nuntil = \"2026-12-26\"\n", "[[time_off]]\nfrom = \"2027-01-01\"\nuntil = \"2027-01-02\"\n"),
        ("the places of two kinds of record", "[clients.kind.visit]\nplace = 2\n", "[clients.kind.order]\nplace = 3\n"),
        ("two keys of one table", "[agenda]\nday_start = 8\n", "[agenda]\nnew_event = \"cloud/family\"\n"),
    ];
    cases.extend(by_hand.iter().map(|(what, a, b)| (what.to_string(), *a, *b)));
    for (n, (what, on_a, on_b)) in cases.iter().enumerate() {
        let mut pair = Pair::new(&format!("audit-both-{n}"));
        pair.a.write("config/config.toml", on_a);
        pair.b.write("config/config.toml", on_b);
        pair.both();
        pair.both();
        for (name, c) in [("A", &pair.a), ("B", &pair.b)] {
            let text = c.read("config/config.toml");
            let held: BTreeSet<(String, String)> = toml_entries(&text, settings_rules()).unwrap().into_iter().collect();
            for entry in toml_entries(on_a, settings_rules()).unwrap().into_iter().chain(toml_entries(on_b, settings_rules()).unwrap()) {
                assert!(held.contains(&entry), "{what}: {entry:?} kept on {name}: {text}");
            }
        }
    }
}

/// A list that travels whole (`How::Whole`, the topics among them while a
/// device does not read the settings' format 3): changed on both devices in
/// the same exchange, the later list wins on both, the other's change lost.
/// Said here so that it is known, never assumed merged; format 3 divides the
/// topics by their ids (`two_format_3_devices_adding_topics_at_once_keep_both`).
#[test]
fn a_whole_list_changed_on_both_keeps_the_later() {
    let mut pair = Pair::new("audit-whole");
    pair.a.write("config/config.toml", "[[topic]]\nid = \"bank\"\nname = \"Bank\"\n");
    pair.b.write("config/config.toml", "[[topic]]\nid = \"health\"\nname = \"Health\"\n");
    pair.both();
    pair.both();
    let (on_a, on_b) = (pair.a.read("config/config.toml"), pair.b.read("config/config.toml"));
    assert_eq!(toml_entries(&on_a, settings_rules()).unwrap(), toml_entries(&on_b, settings_rules()).unwrap(), "both agree");
    assert!(on_b.contains("id = \"health\"") != on_b.contains("id = \"bank\""), "one list, the later: {on_b}");
}

/// A file of a device that does not know some settings (an older Sioul's,
/// or one a newer device wrote): what it holds that this Sioul does not
/// know stays as it is when the sharing writes into it, with its comments;
/// and a setting this Sioul does not know travels like any other, so a
/// newer device's settings reach an older one and come back unharmed.
#[test]
fn an_older_device_s_file_keeps_what_it_does_not_know() {
    let mut pair = Pair::new("audit-unknown");
    let older = "# my own words\nlanguage = \"en\"\n\n[future]\nshape = \"kept\"\n\n[agenda]\nnew_thing = 3\n";
    pair.b.write("config/config.toml", older);
    pair.both();
    pair.a.write("config/config.toml", &format!("{}\n[looks.category.admin]\nicon = \"document-sign\"\n\n[planning]\nwindow_days = 7\n\n[newer]\nonly_here = \"yes\"\n", pair.a.read("config/config.toml")));
    pair.both();
    pair.both();
    let on_b = pair.b.read("config/config.toml");
    assert!(on_b.starts_with("# my own words"), "its comments stay: {on_b}");
    for kept in ["shape = \"kept\"", "new_thing = 3", "icon = \"document-sign\"", "window_days = 7", "only_here = \"yes\""] {
        assert!(on_b.contains(kept), "{kept} on B: {on_b}");
    }
    let config: sioul_core::config::Config = toml::from_str(&on_b).unwrap();
    assert_eq!(sioul_core::looks::look(&config, sioul_core::looks::CATEGORY, "Admin").icon.as_deref(), Some("document-sign"), "the look reads on B");
}

// ---------------------------------------------------------------- the stores

/// How a store's row is checked: by two devices here, with a sample of its
/// shape, or by the named test that covers its own ways (a per-device log,
/// a sealed file, a part off by default, the doses' records).
#[derive(Debug, Clone, Copy)]
enum Check {
    /// A key at the top of a TOML file (a file of the folder for a folder of them).
    Key,
    /// A line of a file of lines.
    Line,
    /// A file whole (a file of the folder for a folder of them).
    File,
    /// The named test's own.
    Test(&'static str),
}

/// A store of the sharing: its name, its part (and its part once the lists
/// left the notes folder, when it differs), how it is checked.
struct StoreRow {
    name: &'static str,
    part: &'static str,
    moved_part: Option<&'static str>,
    check: Check,
}

const fn store(name: &'static str, part: &'static str, check: Check) -> StoreRow {
    StoreRow { name, part, moved_part: None, check }
}

/// Every store, as the audit's table says it.
const STORES: &[StoreRow] = &[
    store("config/config.toml", "settings", Check::Test("each_setting_travels_between_two_devices_as_its_row_says")),
    store("config/known-senders.txt", "senders", Check::Line),
    store("config/blocked-senders.txt", "senders", Check::Line),
    store("config/safe-senders.txt", "senders", Check::Line),
    store("config/neutral-senders.txt", "senders", Check::Line),
    store("config/restricted-senders.txt", "senders", Check::Line),
    store("config/dnd-people.toml", "senders", Check::Key),
    store("data/links.toml", "settings", Check::Key),
    store(PERSONS, "settings", Check::Key),
    store(TOPICS, "settings", Check::Test("your_word_on_topics_waits_for_a_device_that_has_it")),
    store(RULES, "settings", Check::Key),
    store(RULES_ACTS, "settings", Check::Test("your_rules_wait_for_a_device_that_has_them")),
    store(TOPICS_TABLE, "spam", Check::Test("the_tables_travel_while_a_device_does_not_learn")),
    store("data/health.toml", "health", Check::Key),
    store("data/health-days.toml", "health", Check::Key),
    store(GESTURES, "health", Check::Test("the_gestures_of_the_day_wait_for_a_device_that_reads_them")),
    store(MEDICINE_EXTRAS, "health", Check::Test("the_health_list_and_the_extras_travel_in_the_health_part_only_once_every_device_reads_them")),
    store(HEALTH_SUPPLIES, "health", Check::Test("the_health_list_and_the_extras_travel_in_the_health_part_only_once_every_device_reads_them")),
    store(HEALTH_SUPPLY_MOVES, "health", Check::Test("the_health_list_and_the_extras_travel_in_the_health_part_only_once_every_device_reads_them")),
    store("data/time/running.toml", "time", Check::File),
    store(OWN_TIME, "time", Check::Key),
    store(MEETING_LINES, "time", Check::Key),
    // Main's stores since 14 December (review of 22 December 2026, F-SA4): the tasks in the
    // background and the turns that ended, each by its gate.
    store(BACKGROUND, "time", Check::Key),
    store(TURNS, "time", Check::Key),
    store(SLEEP, "health", Check::Test("the_record_of_sleep_waits_for_a_device_that_has_it")),
    store(READINGS, "health", Check::Test("the_readings_wait_for_a_device_that_has_them")),
    store("data/time/", "time", Check::Key),
    store("data/reviews/", "time", Check::Key),
    store("data/drafts/", "drafts", Check::Test("two_computers_agree")),
    store("data/invoices/", "drafts", Check::File),
    store("data/pgp/others/", "senders", Check::File),
    store(CERTIFICATES, "senders", Check::File),
    store("data/pgp/cards/", "settings", Check::Test("an_older_sioul_keeps_your_security_keys_waiting")),
    store(SIGNATURES, "settings", Check::Test("a_signature_s_pictures_travel_with_the_settings")),
    store("data/calendars/local/", "lists", Check::Test("a_local_list_renamed_or_removed_reaches_every_device_and_stays_removed")),
    store("data/contacts/local/", "lists", Check::File),
    store("state/porch.toml", "settings", Check::Key),
    store(APART, "settings", Check::Key),
    store(PLACES, "settings", Check::Test("the_places_wait_for_a_device_that_has_them")),
    store(TRAVEL, "settings", Check::Test("your_own_ways_wait_for_a_device_that_reads_them")),
    store(UNSUBSCRIBED, "settings", Check::Key),
    store(SET_ASIDE, "settings", Check::Key),
    store(NOTICES, "settings", Check::Test("the_notices_words_wait_for_a_device_that_has_their_store")),
    store("state/money.toml", "settings", Check::Key),
    store("state/do-not-disturb.toml", "settings", Check::Test("do_not_disturb_travels_each_device_its_table_and_the_list_a_person_at_a_time")),
    store("state/today.toml", "time", Check::Key),
    store("state/quiet.toml", "time", Check::Key),
    store("state/stopped.toml", "time", Check::Key),
    store(WHERE, "time", Check::Test("where_the_person_is_waits_for_a_device_that_reads_it")),
    store("state/health-state.toml", "health", Check::Test("doses_are_never_known_wrongly_whatever_carries_them")),
    store("state/health-doses.toml", "health", Check::Test("a_held_doses_part_is_neither_heard_nor_claimed_as_exported")),
    store("state/health-reminders.toml", "health", Check::Test("a_reminders_word_written_after_the_repair_goes_out")),
    store("state/health-back.toml", "health", Check::Test("doses_are_never_known_wrongly_whatever_carries_them")),
    store("state/shield/", "senders", Check::File),
    store("state/dav/local/", "lists", Check::Test("a_local_list_renamed_or_removed_reaches_every_device_and_stays_removed")),
    store(SPAM_TABLE, "spam", Check::Test("the_spam_table_travels_alone_in_every_exchange")),
    store(SPAM_LABELS, "spam", Check::Test("a_label_on_one_device_reaches_the_others")),
    store(SPAM_MOVED, "spam", Check::Test("a_label_on_one_device_reaches_the_others")),
    store(SPAM_FLAGGED, "spam", Check::Test("a_label_on_one_device_reaches_the_others")),
    store(CALLS_LOG, "calls", Check::Test("a_phone_s_calls_reach_the_desk_and_seen_comes_back")),
    store(CALLS_SEEN, "calls", Check::Test("a_phone_s_calls_reach_the_desk_and_seen_comes_back")),
    store(PHONE_MESSAGES_LOG, sioul_core::phonemsgs::PART, Check::Test("a_phone_s_messages_reach_the_desk_sealed_and_seen_comes_back")),
    store(PHONE_MESSAGES_SEEN, sioul_core::phonemsgs::PART, Check::Test("a_phone_s_messages_reach_the_desk_sealed_and_seen_comes_back")),
    store(PHONE_MESSAGES_LIVE, sioul_core::phonemsgs::PART, Check::Test("a_phone_s_messages_reach_the_desk_sealed_and_seen_comes_back")),
    store(PHONE_MESSAGES_ASK, sioul_core::phonemsgs::PART, Check::Test("a_reply_written_on_the_desk_is_decided_once_and_its_outcome_comes_back")),
    store(PHONE_MESSAGES_OUTCOME, sioul_core::phonemsgs::PART, Check::Test("a_reply_written_on_the_desk_is_decided_once_and_its_outcome_comes_back")),
    store(TEXTS_LOG, sioul_core::texts::PART, Check::Test("a_text_written_on_the_desk_is_sent_once_by_the_phone_and_its_outcome_comes_back")),
    store(TEXTS_SEND, sioul_core::texts::PART, Check::Test("a_text_written_on_the_desk_is_sent_once_by_the_phone_and_its_outcome_comes_back")),
    store(TEXTS_OUTCOME, sioul_core::texts::PART, Check::Test("a_text_written_on_the_desk_is_sent_once_by_the_phone_and_its_outcome_comes_back")),
    store(TEXTS_MARKS, sioul_core::texts::PART, Check::Test("the_texts_archive_only_grows_and_a_deletion_is_marked_everywhere")),
    store(BOOKMARK_FOLDERS, BOOKMARKS_PART, Check::Test("bookmarks_travel_sealed_once_every_device_reads_them")),
    store(BOOKMARKS_STORE, BOOKMARKS_PART, Check::Test("bookmarks_travel_sealed_once_every_device_reads_them")),
    store(CLIENT_FILES_STORE, CLIENT_FILES_PART, Check::Test("a_client_s_file_travels_sealed_and_an_erase_reaches_every_device")),
    // The lists of the notes folder, then of the data folder's records once they moved.
    store("notes/sioul-cases.toml", "projects", Check::Key),
    store(CLIENTS, "projects", Check::Key),
    store(SUPPLIES, "projects", Check::Key),
    store(SUPPLY_MOVES, "projects", Check::File),
    store("notes/sioul-budgets.toml", "projects", Check::Key),
    store("notes/sioul-bank.toml", "projects", Check::Key),
    store("notes/sioul-contracts.toml", "projects", Check::Key),
    store(MOVEMENTS, "projects", Check::Key),
    StoreRow { name: "notes/sioul-papers.toml", part: "papers", moved_part: Some("projects"), check: Check::Key },
    store("files/papers/", "papers", Check::Test("each_device_chooses_its_parts")),
    store("files/notes/", "notes", Check::Test("notes_travel_file_by_file_whatever_carries_them")),
    store(LETTERS_RECORDS, "projects", Check::Test("a_list_gone_when_a_change_comes_is_written_whole")),
    store(LETTERS_FILES, "papers", Check::Test("a_list_gone_when_a_change_comes_is_written_whole")),
];

/// Every store of both layouts: the lists in the notes folder, and moved
/// to the data folder's records.
fn every_store(c: &Computer, notes: &Path) -> (Vec<Store>, Vec<Store>) {
    let in_notes = Config { notes_root: Some(notes.display().to_string()), share_projects: true, ..Config::default() };
    let moved = Config { notes_root: Some(notes.display().to_string()), storage: sioul_core::storage::Storage { moved: 1, from: notes.display().to_string(), ..Default::default() }, ..Config::default() };
    (stores_of(&in_notes, &c.roots, &|_| true), stores_of(&moved, &c.roots, &|_| true))
}

/// Each store of the sharing has its row, in its part, and each row names a
/// store; a row checked by another test names one that is there.
#[test]
fn every_store_has_its_row() {
    let base = scratch("audit-stores-rows");
    let c = Computer::new(&base, "a");
    let (in_notes, moved) = every_store(&c, &base.join("notes"));
    let names: BTreeSet<&str> = in_notes.iter().chain(&moved).map(|s| s.name.as_str()).collect();
    let rows: BTreeSet<&str> = STORES.iter().map(|r| r.name).collect();
    assert_eq!(rows.len(), STORES.len(), "each store once");
    let missing: Vec<&&str> = names.difference(&rows).collect();
    assert!(missing.is_empty(), "stores with no row in share_audit_tests::STORES (say how each travels): {missing:?}");
    let stale: Vec<&&str> = rows.difference(&names).collect();
    assert!(stale.is_empty(), "rows naming no store: {stale:?}");
    let sources: String = std::fs::read_dir(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "rs")).map(|e| std::fs::read_to_string(e.path()).unwrap_or_default()).collect();
    for row in STORES {
        if let Some(store) = in_notes.iter().find(|s| s.name == row.name) {
            assert_eq!(store.part, row.part, "{}: its part", row.name);
        }
        if let Some(store) = moved.iter().find(|s| s.name == row.name) {
            assert_eq!(store.part, row.moved_part.unwrap_or(row.part), "{}: its part once the lists moved", row.name);
        }
        if let Check::Test(name) = row.check {
            assert!(sources.contains(&format!("fn {name}()")), "{}: its test {name} is there", row.name);
        }
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Each store checked here (`Key`, `Line`, `File`), on two devices with
/// every part on and every store a version added said: a sample written on
/// A, exchanged, is on B.
#[test]
fn each_store_travels_between_two_devices() {
    let mut pair = Pair::new("audit-stores");
    let (notes_a, notes_b) = (pair.base.join("notes-a"), pair.base.join("notes-b"));
    for notes in [&notes_a, &notes_b] {
        std::fs::create_dir_all(notes).unwrap();
    }
    let stores_of_device = |c: &Computer, notes: &Path| every_store(c, notes).0;
    let exchange_all = |pair: &mut Pair| {
        for (c, notes) in [(&pair.a, &notes_a), (&pair.b, &notes_b)] {
            says_every_gate(c, &pair.folder, &pair.key);
            let stores = stores_of_device(c, notes);
            exchange(&Sharing { folder: &pair.folder, computer: &c.id, key: &pair.key, memory: &c.memory, files: true, hurry: None }, &stores, pair.now).unwrap();
            pair.now += MINUTE;
        }
    };
    let place = |stores: &[Store], row: &StoreRow| -> PathBuf {
        let store = stores.iter().find(|s| s.name == row.name).unwrap_or_else(|| panic!("{}: a store", row.name));
        match (store.folder, row.check) {
            (false, _) => store.path.clone(),
            (true, Check::Key) => store.path.join("2026-10.toml"),
            (true, _) => store.path.join("harness.toml"),
        }
    };
    let checked: Vec<(usize, &StoreRow)> = STORES.iter().enumerate().filter(|(_, r)| !matches!(r.check, Check::Test(_))).collect();
    exchange_all(&mut pair);
    let on_a = stores_of_device(&pair.a, &notes_a);
    for (n, row) in &checked {
        let path = place(&on_a, row);
        // The days' file takes only dated days whose tables read as their blocks (format-4 design
        // R-6, `days_refused`): its sample is one block of one day.
        let text = if matches!(row.check, Check::Line) {
            format!("alpha-{n}@example.org\n")
        } else if row.name == "data/health-days.toml" {
            format!("[\"2026-10-01\".harness]\nname = \"alpha-{n}\"\n")
        } else {
            format!("sync_harness = \"alpha-{n}\"\n")
        };
        // Dated a minute back, as a list settles before it is read.
        super::lists_tests::put(&path, &text);
    }
    exchange_all(&mut pair);
    exchange_all(&mut pair);
    let on_b = stores_of_device(&pair.b, &notes_b);
    let mut missing = Vec::new();
    for (n, row) in &checked {
        let text = std::fs::read_to_string(place(&on_b, row)).unwrap_or_default();
        if !text.contains(&format!("alpha-{n}")) {
            missing.push(row.name);
        }
    }
    assert!(missing.is_empty(), "stores whose sample did not reach B: {missing:?}");
}

// ---------------------------------------------------------------- what the audit fixed

/// `config.toml`'s rules as a Sioul before `[calls]` became each device's
/// own read them (0.5.4 and before): `[calls]` travelled.
const BEFORE_CALLS: &[&str] = &["case_store", "known_senders", "blocked_senders", "reading", "rows", "history_weeks", "letters.inbox", "letters.folder", "papers.folder", "dnd.background", "dnd.code_fetch", "agenda.time_zone", "spam.train_here", "spam.train_network", "device_kind", "extensions.manifest", "plain.carry", "plain.account"];
static OLDER_SETTINGS_2: Rules = Rules {
    keyed: &[
        Keyed { list: "account", by: &["id"], local: &["maildir", "history_weeks"], also: &[], ids: false, apart: false },
        with_ids("site", &["id"]),
        with_ids("routine", &["id"]),
        with_ids("tasks.kind", &["id"]),
        with_ids("time_off", &[]),
        keyed("words.*.*.add", &[]),
        keyed("words.*.*.remove", &[]),
        keyed("words.*.*.add.*", &[]),
    ],
    whole: &[],
    local: BEFORE_CALLS,
    next: None,
};
static OLDER_SETTINGS: Rules = Rules { keyed: &[Keyed { list: "account", by: &["id"], local: &["maildir", "history_weeks"], also: &[], ids: false, apart: false }], whole: &[], local: BEFORE_CALLS, next: Some(&OLDER_SETTINGS_2) };

/// An exchange of `c` as a Sioul before `[calls]` became each device's own.
fn exchange_before_calls(c: &Computer, folder: &Path, key: &[u8; 32], now: i64) {
    let mut stores = stores(&Config::default(), &c.roots);
    for store in stores.iter_mut().filter(|s| s.name == "config/config.toml") {
        store.shape = Shape::Toml(&OLDER_SETTINGS);
    }
    says_every_gate(c, folder, key);
    exchange(&Sharing { folder, computer: &c.id, key, memory: &c.memory, files: true, hurry: None }, &stores, now).unwrap();
}

/// The rules' own settings, by entry: `[calls]` and the rest of
/// `CONFIG_LOCAL` at any depth, never an element of a keyed list nor a
/// setting that travels.
#[test]
fn a_device_s_own_settings_are_known_by_their_entries() {
    let base = scratch("audit-local-now");
    let c = Computer::new(&base, "a");
    let stores = shaped(&stores(&Config::default(), &c.roots), FORMAT);
    for (entry, own) in [("calls\u{1f}microphone", true), ("reading\u{1f}family", true), ("agenda\u{1f}time_zone", true), ("agenda\u{1f}day_start", false), ("language", false), ("account\u{1f}\u{1e}perso", false), ("looks\u{1f}topic\u{1f}bank\u{1f}icon", false)] {
        assert_eq!(local_now(&stores, &format!("config/config.toml#{entry}")), own, "{entry:?}");
    }
    assert!(!local_now(&stores, "data/links.toml#calls"), "another file's entry of that name travels");
    let _ = std::fs::remove_dir_all(&base);
}

/// `[calls]` made each device's own (the devices of calls in sites, by the
/// names each system gives them): two devices of before shared it; one
/// updated keeps its own, never sends a take-out of it, and passes over the
/// older device's changes; the older device keeps what it had, its own
/// changes its own; once both are updated, each keeps its own.
#[test]
fn a_setting_that_becomes_each_device_s_own_is_taken_out_nowhere() {
    let mut pair = Pair::new("audit-calls-own");
    // Both before: the desk's microphone travels to the phone, as it did.
    pair.a.write("config/config.toml", "[calls]\nmicrophone = \"Desk microphone\"\n");
    for _ in 0..2 {
        exchange_before_calls(&pair.a, &pair.folder, &pair.key, pair.now);
        exchange_before_calls(&pair.b, &pair.folder, &pair.key, pair.now + MINUTE);
        pair.now += 2 * MINUTE;
    }
    assert!(pair.b.read("config/config.toml").contains("Desk microphone"), "before, it travelled: {}", pair.b.read("config/config.toml"));
    // The desk updated: its own changed; the phone, still before, changes its own too.
    pair.a.write("config/config.toml", &pair.a.read("config/config.toml").replace("Desk microphone", "Desk headset"));
    pair.b.write("config/config.toml", &pair.b.read("config/config.toml").replace("Desk microphone", "Phone microphone"));
    for _ in 0..2 {
        says_every_gate(&pair.a, &pair.folder, &pair.key);
        pair.a.exchange(&pair.folder, &pair.key, pair.now);
        exchange_before_calls(&pair.b, &pair.folder, &pair.key, pair.now + MINUTE);
        pair.now += 2 * MINUTE;
    }
    assert!(pair.a.read("config/config.toml").contains("Desk headset"), "the updated desk keeps its own: {}", pair.a.read("config/config.toml"));
    assert!(pair.b.read("config/config.toml").contains("Phone microphone"), "the older phone keeps its own, never taken out: {}", pair.b.read("config/config.toml"));
    let memory = Memory::load_all(&pair.a.memory, &pair.a.id);
    assert!(!memory.entries.keys().any(|k| k.starts_with("config/config.toml#calls")), "nothing of it in the updated desk's memory");
    // The phone updated too: each keeps its own.
    pair.both();
    pair.both();
    assert!(pair.a.read("config/config.toml").contains("Desk headset") && pair.b.read("config/config.toml").contains("Phone microphone"), "{}\n{}", pair.a.read("config/config.toml"), pair.b.read("config/config.toml"));
}

/// The lists you left and the conflicts set aside travel, each an entry:
/// two devices leaving two lists, and setting aside two pairs and an event,
/// keep all on both; while one device's Sioul does not have their stores
/// (an older one), each keeps its own and nothing waits; once it says it
/// has them, they join.
#[test]
fn the_lists_you_left_and_the_conflicts_set_aside_reach_every_device() {
    use sioul_core::overlaps::SetAside;
    use sioul_core::unsubscribe::{Left, Record};
    let left = |key: &str, at: i64| Left { key: key.into(), name: key.to_uppercase(), address: format!("news@{key}.example.org"), way: "one-click".into(), at };
    let record = |c: &Computer| c.path(UNSUBSCRIBED);
    let aside = |c: &Computer| c.path(SET_ASIDE);
    let set = |c: &Computer, given: &str| {
        let mut set = SetAside::load(&aside(c));
        set.set(given);
        set.save(&aside(c)).unwrap();
    };
    // The phone's Sioul does not have the stores yet, from the start: a gate once open stays open.
    let mut pair = Pair::with_b_answers("audit-answers", 0);
    Record::add(&record(&pair.a), left("alpha", 100)).unwrap();
    Record::add(&record(&pair.b), left("beta", 200)).unwrap();
    set(&pair.a, "k1");
    set(&pair.b, "k2\nduring:ev1@1790000000");
    pair.both();
    pair.both();
    assert!(Record::load(&record(&pair.a)).find("beta").is_none() && Record::load(&record(&pair.b)).find("alpha").is_none(), "each its own while one does not have the stores");
    // Both have them: they join, and stay in step.
    pair.b_answers = ANSWERS_SHARED;
    pair.both();
    pair.both();
    pair.both();
    for c in [&pair.a, &pair.b] {
        let (lists, set) = (Record::load(&record(c)), SetAside::load(&aside(c)));
        assert!(lists.find("alpha").is_some() && lists.find("beta").is_some(), "both lists left, on each: {}", c.read(UNSUBSCRIBED));
        assert!(set.keys.contains("k1") && set.keys.contains("k2") && set.events.contains("ev1@1790000000"), "both set aside, on each: {}", c.read(SET_ASIDE));
    }
    // Two more at once, one on each: both kept.
    Record::add(&record(&pair.a), left("gamma", 300)).unwrap();
    Record::add(&record(&pair.b), left("delta", 400)).unwrap();
    set(&pair.a, "k3");
    set(&pair.b, "k4");
    pair.both();
    pair.both();
    for c in [&pair.a, &pair.b] {
        let (lists, set) = (Record::load(&record(c)), SetAside::load(&aside(c)));
        assert!(["alpha", "beta", "gamma", "delta"].iter().all(|k| lists.find(k).is_some()), "four lists on each: {}", c.read(UNSUBSCRIBED));
        assert!(["k1", "k2", "k3", "k4"].iter().all(|k| set.keys.contains(*k)), "four pairs on each: {}", c.read(SET_ASIDE));
    }
}

// ---------------------------------------------------------------- the settings' format 3

/// `config.toml`'s rules as a Sioul before the settings' format 3 read them
/// (0.5.4 and before): the chain ends at format 2, the topics and the
/// availabilities whole.
static BEFORE_SETTINGS_3_2: Rules = Rules {
    keyed: &[
        Keyed { list: "account", by: &["id"], local: &["maildir", "history_weeks"], also: &[], ids: false, apart: false },
        with_ids("site", &["id"]),
        with_ids("routine", &["id"]),
        with_ids("tasks.kind", &["id"]),
        with_ids("time_off", &[]),
        keyed("words.*.*.add", &[]),
        keyed("words.*.*.remove", &[]),
        keyed("words.*.*.add.*", &[]),
    ],
    whole: &[],
    local: CONFIG_LOCAL,
    next: None,
};
static BEFORE_SETTINGS_3: Rules = Rules { keyed: &[Keyed { list: "account", by: &["id"], local: &["maildir", "history_weeks"], also: &[], ids: false, apart: false }], whole: &[], local: CONFIG_LOCAL, next: Some(&BEFORE_SETTINGS_3_2) };

/// `config.toml`'s rules as a Sioul before the settings' format 4 read them
/// (0.6.0): the chain ends at format 3, the rotations whole.
static BEFORE_SETTINGS_4_3: Rules = Rules {
    keyed: &[
        Keyed { list: "account", by: &["id"], local: &["maildir", "history_weeks"], also: &[], ids: false, apart: false },
        with_ids("site", &["id"]),
        with_ids("routine", &["id"]),
        with_ids("tasks.kind", &["id"]),
        with_ids("time_off", &[]),
        keyed("words.*.*.add", &[]),
        keyed("words.*.*.remove", &[]),
        keyed("words.*.*.add.*", &[]),
        keyed("topic", &["id"]),
        keyed("agenda.availabilities", &["id"]),
        keyed("for_you", &["id"]),
    ],
    whole: &[],
    local: CONFIG_LOCAL,
    next: None,
};
static BEFORE_SETTINGS_4_2: Rules = Rules {
    keyed: &[
        Keyed { list: "account", by: &["id"], local: &["maildir", "history_weeks"], also: &[], ids: false, apart: false },
        with_ids("site", &["id"]),
        with_ids("routine", &["id"]),
        with_ids("tasks.kind", &["id"]),
        with_ids("time_off", &[]),
        keyed("words.*.*.add", &[]),
        keyed("words.*.*.remove", &[]),
        keyed("words.*.*.add.*", &[]),
    ],
    whole: &[],
    local: CONFIG_LOCAL,
    next: Some(&BEFORE_SETTINGS_4_3),
};
static BEFORE_SETTINGS_4: Rules = Rules { keyed: &[Keyed { list: "account", by: &["id"], local: &["maildir", "history_weeks"], also: &[], ids: false, apart: false }], whole: &[], local: CONFIG_LOCAL, next: Some(&BEFORE_SETTINGS_4_2) };

/// An exchange of `c`, as this Sioul (`newer`), its entry saying it reads
/// the settings' format `SETTINGS_FORMAT`, or as a Sioul before format 3
/// (0.5.4): its settings' rules end at format 2, it reads them in format 2 at
/// most, so that a record of format 3 holds them (`share-newer`,
/// `tests::SETTINGS_READ`), and its entry says nothing past it.
fn exchange_as(c: &Computer, folder: &Path, key: &[u8; 32], now: i64, newer: bool) {
    exchange_reading(c, folder, key, now, if newer { SETTINGS_FORMAT } else { 2 });
}

/// An exchange of `c` as a Sioul that reads the settings in format `reads` at
/// most: this Sioul (`SETTINGS_FORMAT`), 0.6.0 (3: its rules end at format 3,
/// the rotations whole) or 0.5.4 (2: they end at format 2, its entry says
/// nothing past it); a record of a later format holds its settings (`share-newer`).
fn exchange_reading(c: &Computer, folder: &Path, key: &[u8; 32], now: i64, reads: u32) {
    let mut stores = stores(&Config::default(), &c.roots);
    let older: Option<&'static Rules> = match reads {
        2 => Some(&BEFORE_SETTINGS_3),
        3 => Some(&BEFORE_SETTINGS_4),
        _ => None,
    };
    if let Some(rules) = older {
        for store in stores.iter_mut().filter(|s| s.name == "config/config.toml") {
            store.shape = Shape::Toml(rules);
        }
    }
    says_formats(c, folder, key, ANSWERS_SHARED, if reads > 2 { reads } else { 0 });
    super::tests::SETTINGS_READ.with(|read| read.set(if older.is_some() { reads } else { 0 }));
    super::tests::RESTATES_BELOW.with(|below| below.set(reads == 3));
    let done = exchange(&Sharing { folder, computer: &c.id, key, memory: &c.memory, files: true, hurry: None }, &stores, now);
    super::tests::SETTINGS_READ.with(|read| read.set(0));
    super::tests::RESTATES_BELOW.with(|below| below.set(false));
    done.unwrap();
}

/// Devices sharing one folder, each running this Sioul (`true`) or one
/// before the settings' format 3 (`false`).
struct Group {
    base: PathBuf,
    folder: PathBuf,
    key: [u8; 32],
    devices: Vec<(Computer, bool)>,
    now: i64,
}

impl Group {
    fn new(name: &str, newer: &[bool]) -> Group {
        let base = scratch(name);
        let folder = base.join("Sync").join("Sioul");
        let key = quick_key(&folder, "four words make a passphrase").unwrap();
        let devices: Vec<(Computer, bool)> = newer.iter().enumerate().map(|(i, newer)| (Computer::new(&base, &format!("d{i}")), *newer)).collect();
        for (i, (c, _)) in devices.iter().enumerate() {
            c.write("config/config.toml", &format!("# device {i}\n"));
        }
        let mut group = Group { base, folder, key, devices, now: NOW };
        for _ in 0..6 {
            group.round();
            if group.devices.iter().all(|(c, _)| format_of(&c.memory) >= 2) {
                return group;
            }
        }
        panic!("{name}: never wrote format 2");
    }

    /// Devices as `new` makes them, each running from its first exchange the Sioul that reads
    /// the settings in `reads[i]` at most (`exchange_reading`), every device's sealed entry
    /// said before any exchange. A device not joined yet takes every open step in its first
    /// exchange (review 60 R60-2): one that did not know an older device yet would step past
    /// what that device reads (review 95 D-2), which no real sharing does, the older device's
    /// entry being there long before.
    fn new_reading(name: &str, reads: &[u32]) -> Group {
        let base = scratch(name);
        let folder = base.join("Sync").join("Sioul");
        let key = quick_key(&folder, "four words make a passphrase").unwrap();
        let devices: Vec<(Computer, bool)> = reads.iter().enumerate().map(|(i, read)| (Computer::new(&base, &format!("d{i}")), *read >= SETTINGS_FORMAT)).collect();
        for (i, (c, _)) in devices.iter().enumerate() {
            c.write("config/config.toml", &format!("# device {i}\n"));
            says_formats(c, &folder, &key, ANSWERS_SHARED, if reads[i] > 2 { reads[i] } else { 0 });
        }
        let mut group = Group { base, folder, key, devices, now: NOW };
        for _ in 0..6 {
            group.round_reading(reads);
            if group.devices.iter().all(|(c, _)| format_of(&c.memory) >= 2) {
                return group;
            }
        }
        panic!("{name}: never wrote format 2");
    }

    /// Each device once, in order, as the Sioul it runs.
    fn round(&mut self) {
        for (c, newer) in &self.devices {
            exchange_as(c, &self.folder, &self.key, self.now, *newer);
            self.now += MINUTE;
        }
    }

    fn c(&self, i: usize) -> &Computer {
        &self.devices[i].0
    }

    /// Rounds until every device writes the settings' format 3 (all run this Sioul).
    fn open(&mut self) {
        for _ in 0..8 {
            self.round();
            if (0..self.devices.len()).all(|i| settings_named(self.c(i)) == SETTINGS_FORMAT) {
                return;
            }
        }
        panic!("the settings' format {SETTINGS_FORMAT} never opened: {:?}", (0..self.devices.len()).map(|i| settings_named(self.c(i))).collect::<Vec<_>>());
    }

    /// Every record every device wrote.
    fn records(&self) -> Vec<Change> {
        self.devices.iter().flat_map(|(c, _)| records_of(&self.folder, &self.key, &c.id)).collect()
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

/// Every record `id` wrote in the folder, opened.
fn records_of(folder: &Path, key: &[u8; 32], id: &str) -> Vec<Change> {
    let mut out = Vec::new();
    for round in rounds(folder).get(id).cloned().unwrap_or_default() {
        for line in std::fs::read_to_string(round_file(folder, id, round)).unwrap_or_default().lines() {
            let Ok(line) = serde_json::from_str::<Line>(line) else { continue };
            if let Some(change) = open(key, &bound(id, round, line.n, line.c), &line.s).and_then(|plain| serde_json::from_slice::<Change>(&plain).ok()) {
                out.push(change);
            }
        }
    }
    out
}

/// The format `c` names its settings in (`named_at`), as its memory says.
fn settings_named(c: &Computer) -> u32 {
    named_at(&Memory::read_all(&c.memory, &c.id), "settings")
}

/// The ids of the topics in `c`'s settings.
fn topics(c: &Computer) -> BTreeSet<String> {
    let table: toml::Table = c.read("config/config.toml").parse().unwrap_or_default();
    table.get("topic").and_then(toml::Value::as_array).map(|list| list.iter().filter_map(|t| t.get("id").and_then(toml::Value::as_str).map(str::to_string)).collect()).unwrap_or_default()
}

/// The ids of the availabilities in `c`'s settings.
fn availabilities(c: &Computer) -> BTreeSet<String> {
    let table: toml::Table = c.read("config/config.toml").parse().unwrap_or_default();
    table.get("agenda").and_then(|a| a.get("availabilities")).and_then(toml::Value::as_array).map(|list| list.iter().filter_map(|t| t.get("id").and_then(toml::Value::as_str).map(str::to_string)).collect()).unwrap_or_default()
}

/// The ids of the times for you in `c`'s settings.
fn times_for_you(c: &Computer) -> BTreeSet<String> {
    let table: toml::Table = c.read("config/config.toml").parse().unwrap_or_default();
    table.get("for_you").and_then(toml::Value::as_array).map(|list| list.iter().filter_map(|t| t.get("id").and_then(toml::Value::as_str).map(str::to_string)).collect()).unwrap_or_default()
}

/// A topic added on `c`, as Mail ▸ ⚙ ▸ Topics adds it (`sioul_core::topics::add`); its id.
fn add_topic(c: &Computer, name: &str) -> String {
    sioul_core::topics::add(&c.path("config/config.toml"), name, &sioul_core::topics::Seeds::default()).unwrap().id
}

fn ids(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// The whole list's entry, and its take-out.
const WHOLE_TOPICS: &str = "config/config.toml#topic";

/// The rules' chain, what format 3 divides, and the whole list's entry
/// known as stale once its rules divide it.
#[test]
fn settings_format_3_divides_the_topics_and_the_availabilities_by_their_ids() {
    assert!(std::ptr::eq(CONFIG_RULES.at(1), &CONFIG_RULES) && std::ptr::eq(CONFIG_RULES.at(2), &CONFIG_RULES_2) && std::ptr::eq(CONFIG_RULES.at(3), &CONFIG_RULES_3) && std::ptr::eq(CONFIG_RULES.at(4), &CONFIG_RULES_4) && std::ptr::eq(CONFIG_RULES.at(9), &CONFIG_RULES_4), "the chain, as far as it goes");
    assert!(std::ptr::eq(TIME_RULES.at(3), &TIME_RULES_2), "a file with no format 3 stays at its last");
    assert!(CONFIG_RULES.step(1).is_some() && CONFIG_RULES.step(2).is_some() && CONFIG_RULES.step(3).is_some() && CONFIG_RULES.step(4).is_none() && TIME_RULES.step(2).is_none());
    assert!(gives_ids(&CONFIG_RULES, &CONFIG_RULES_2) && !gives_ids(&CONFIG_RULES_2, &CONFIG_RULES_3) && !gives_ids(&CONFIG_RULES_3, &CONFIG_RULES_4), "formats 3 and 4 write no id into a file");
    // Format 3 keeps every list format 2 divides, as format 2 divides it, and its own settings and whole tables (the review's N5).
    for before in CONFIG_RULES_2.keyed {
        assert!(CONFIG_RULES_3.keyed.iter().any(|after| after.list == before.list && after.by == before.by && after.ids == before.ids && after.local == before.local && after.also == before.also), "{}: kept in format 3", before.list);
    }
    assert_eq!((CONFIG_RULES_3.local, CONFIG_RULES_3.whole), (CONFIG_RULES_2.local, CONFIG_RULES_2.whole));
    assert_eq!((part_format("settings"), part_format("time"), part_formats()), (SETTINGS_FORMAT, 2, BTreeMap::from([("settings".to_string(), SETTINGS_FORMAT)])));
    let text = "[[topic]]\nid = \"bank\"\nname = \"Bank\"\n\n[[topic]]\nid = \"health\"\nname = \"Health\"\n\n[agenda]\nday_start = 8\n\n[[agenda.availabilities]]\nid = \"a1\"\nname = \"Work\"\n";
    let two: BTreeSet<String> = toml_entries(text, CONFIG_RULES.at(2)).unwrap().into_iter().map(|(e, _)| e).collect();
    let three: BTreeSet<String> = toml_entries(text, CONFIG_RULES.at(3)).unwrap().into_iter().map(|(e, _)| e).collect();
    assert!(two.contains("topic") && two.contains("agenda\u{1f}availabilities"), "format 2: each list whole, {two:?}");
    for entry in ["topic\u{1f}\u{1e}bank", "topic\u{1f}\u{1e}health", "agenda\u{1f}availabilities\u{1f}\u{1e}a1", "agenda\u{1f}day_start"] {
        assert!(three.contains(entry), "format 3: {entry:?} by its id, {three:?}");
    }
    // The format each record is named in here: a part's own past format 2, a store this Sioul does not know never ahead.
    let two = Memory { format: 2, ..Memory::default() };
    let three = Memory { format: 2, part_formats: BTreeMap::from([("settings".to_string(), SETTINGS_FORMAT)]), ..Memory::default() };
    assert_eq!((named_key(&Memory::default(), WHOLE_TOPICS), named_key(&two, WHOLE_TOPICS), named_key(&three, WHOLE_TOPICS)), (1, 2, SETTINGS_FORMAT));
    assert_eq!((named_key(&three, "data/time/2026-10.toml#x"), written_format("settings", &two), written_format("settings", &three), written_format("time", &three)), (2, 2, SETTINGS_FORMAT, 2));
    assert_eq!((named_key(&Memory::default(), "nowhere/unknown.toml#x"), named_key(&two, "nowhere/unknown.toml#x")), (1, u32::MAX), "a store this Sioul does not know: kept as it comes once on format 2");
    let base = scratch("format-3-stale");
    let c = Computer::new(&base, "a");
    let all = stores(&Config::default(), &c.roots);
    let at = |settings: u32| shaped_as(&all, 2, &BTreeMap::from([("settings".to_string(), settings)]));
    assert!(!stale_whole(&at(2), WHOLE_TOPICS) && stale_whole(&at(3), WHOLE_TOPICS), "the whole list's entry is stale in format 3 only");
    assert!(!stale_whole(&at(3), "config/config.toml#topic\u{1f}\u{1e}bank") && !stale_whole(&at(3), "config/config.toml#language") && !stale_whole(&at(3), "data/links.toml#topic"));
    let _ = std::fs::remove_dir_all(&base);
}

/// Two devices, one of this Sioul and one before the settings' format 3
/// (0.5.4): the topics travel whole, which both read, and nothing is written
/// in format 3 while the older one counts; once it says it reads format 3,
/// both take it, nothing lost, and each topic travels as its own entry.
#[test]
fn the_settings_format_3_waits_for_every_device_then_opens() {
    let mut g = Group::new("format-3-gate", &[true, false]);
    add_topic(g.c(0), "Bank");
    g.round();
    g.round();
    add_topic(g.c(1), "Health");
    g.round();
    g.round();
    // A time for you written on the older device: whole in format 2, which both read.
    let older = g.c(1);
    older.write("config/config.toml", &format!("{}\n[[for_you]]\nid = \"f-old\"\nfrom = \"18:00\"\nto = \"19:00\"\n", older.read("config/config.toml")));
    g.round();
    g.round();
    for i in 0..2 {
        assert_eq!(topics(g.c(i)), ids(&["bank", "health"]), "device {i}: both topics, the list whole: {}", g.c(i).read("config/config.toml"));
        assert_eq!(settings_named(g.c(i)), 2, "device {i}: still format 2");
    }
    for i in 0..2 {
        assert_eq!(times_for_you(g.c(i)), ids(&["f-old"]), "device {i}: the older device's time for you, whole");
    }
    let memory = Memory::read_all(&g.c(0).memory, &g.c(0).id);
    assert_eq!(part_holders(&g.folder, &g.key, &g.c(0).id, &memory, "settings", SETTINGS_FORMAT, g.now), vec![(g.c(1).id.clone(), Holds::Older)], "the older device holds it back");
    // What the install's check reads (`sioul share formats`, review of 22 December 2026 F-S3-4): still 2.
    assert_eq!(written_part_formats(&g.c(0).memory, &g.c(0).id).get("settings"), Some(&2));
    assert!(g.records().iter().all(|change| change.f <= 2), "nothing in format 3 while a device does not read it");
    // The older device updated: both take format 3, nothing lost.
    g.devices[1].1 = true;
    g.open();
    for i in 0..2 {
        assert_eq!(topics(g.c(i)), ids(&["bank", "health"]), "device {i}: nothing lost at the switch");
        assert_eq!(times_for_you(g.c(i)), ids(&["f-old"]), "device {i}: the time for you kept at the switch");
    }
    // Switched: a build put back must read format 3, which the install's check now asks.
    for i in 0..2 {
        assert_eq!(written_part_formats(&g.c(i).memory, &g.c(i).id).get("settings"), Some(&SETTINGS_FORMAT), "device {i}");
    }
    let taxes = add_topic(g.c(0), "Taxes");
    g.round();
    g.round();
    let records = g.records();
    assert!(records.iter().any(|change| change.k == format!("{WHOLE_TOPICS}\u{1f}\u{1e}{taxes}") && change.f == SETTINGS_FORMAT && change.v.is_some()), "a topic its own entry, in format 3");
    assert!(!records.iter().any(|change| change.k == WHOLE_TOPICS && change.v.is_none()), "never a take-out of the whole list");
    assert_eq!(topics(g.c(1)), ids(&["bank", "health", "taxes"]));
}

/// Two devices of format 3 adding a topic each in the same exchange keep
/// both, and an availability each too; a topic taken out on one while
/// another is added on the other: both hold.
#[test]
fn two_format_3_devices_adding_topics_at_once_keep_both() {
    let mut g = Group::new("format-3-concurrent", &[true, true]);
    g.open();
    add_topic(g.c(0), "Bank");
    add_topic(g.c(1), "Health");
    g.round();
    g.round();
    for i in 0..2 {
        assert_eq!(topics(g.c(i)), ids(&["bank", "health"]), "device {i}: both kept: {}", g.c(i).read("config/config.toml"));
    }
    for (i, id) in [(0, "a1"), (1, "a2")] {
        let c = g.c(i);
        c.write("config/config.toml", &format!("{}\n[[agenda.availabilities]]\nid = \"{id}\"\nname = \"For {id}\"\n", c.read("config/config.toml")));
    }
    g.round();
    g.round();
    for i in 0..2 {
        assert_eq!(availabilities(g.c(i)), ids(&["a1", "a2"]), "device {i}: both availabilities kept");
        assert_eq!(topics(g.c(i)), ids(&["bank", "health"]), "device {i}: the topics unharmed");
    }
    // A time for you each, in the same exchange: both kept (review of 22 December 2026, F-S3-3).
    for (i, id) in [(0, "f1"), (1, "f2")] {
        let c = g.c(i);
        c.write("config/config.toml", &format!("{}\n[[for_you]]\nid = \"{id}\"\nfrom = \"18:00\"\nto = \"19:00\"\n", c.read("config/config.toml")));
    }
    g.round();
    g.round();
    for i in 0..2 {
        assert_eq!(times_for_you(g.c(i)), ids(&["f1", "f2"]), "device {i}: both times for you kept: {}", g.c(i).read("config/config.toml"));
        assert_eq!(availabilities(g.c(i)), ids(&["a1", "a2"]), "device {i}: the availabilities unharmed");
    }
    sioul_core::topics::remove(&g.c(0).path("config/config.toml"), "bank").unwrap();
    add_topic(g.c(1), "Taxes");
    g.round();
    g.round();
    for i in 0..2 {
        assert_eq!(topics(g.c(i)), ids(&["health", "taxes"]), "device {i}: one out, one in");
    }
    assert!(!g.records().iter().any(|change| change.k == WHOLE_TOPICS && change.v.is_none()), "never a take-out of the whole list");
}

/// A device before the settings' format 3 changes the whole list (a topic
/// renamed, one taken out, one added) while the gate is closed: the newer
/// device follows it, and the older one follows the newer's change, the list
/// whole both ways.
#[test]
fn an_older_device_editing_the_whole_list_while_the_gate_is_closed() {
    let mut g = Group::new("format-3-older-edits", &[true, false]);
    add_topic(g.c(0), "Bank");
    add_topic(g.c(0), "Health");
    g.round();
    g.round();
    let older = g.c(1).path("config/config.toml");
    sioul_core::topics::rename(&older, "health", "Santé").unwrap();
    sioul_core::topics::remove(&older, "bank").unwrap();
    add_topic(g.c(1), "Taxes");
    g.round();
    g.round();
    assert_eq!(topics(g.c(0)), ids(&["health", "taxes"]), "the newer device follows: {}", g.c(0).read("config/config.toml"));
    assert!(g.c(0).read("config/config.toml").contains("Santé"), "the renamed topic's name");
    add_topic(g.c(0), "Choir");
    g.round();
    g.round();
    assert_eq!(topics(g.c(1)), ids(&["choir", "health", "taxes"]), "the older device follows the newer's change");
    assert!(g.records().iter().all(|change| change.f <= 2), "nothing in format 3 while the gate is closed");
    assert_eq!((settings_named(g.c(0)), settings_named(g.c(1))), (2, 2));
}

/// Three devices, one before the settings' format 3 and two of this Sioul:
/// while the older counts, the lists stay whole and each change, made on one
/// device at a time, reaches the three; once it is updated the three take
/// format 3, and topics added at once on two, then on three devices, all
/// stay. After every round no device lacks a topic every device held.
#[test]
fn three_devices_of_both_formats_never_lose_a_topic() {
    let mut g = Group::new("format-3-three", &[false, true, true]);
    let mut settled: BTreeSet<String> = BTreeSet::new();
    let check = |g: &Group, settled: &BTreeSet<String>, when: &str| {
        for i in 0..3 {
            let held = topics(g.c(i));
            assert!(settled.is_subset(&held), "{when}: device {i} lost a topic, {held:?} of {settled:?}: {}", g.c(i).read("config/config.toml"));
        }
    };
    for (i, name) in [(0, "Bank"), (1, "Health"), (2, "Taxes"), (0, "Choir")] {
        let id = add_topic(g.c(i), name);
        for _ in 0..2 {
            g.round();
            check(&g, &settled, &format!("gate closed, {name} added on {i}"));
        }
        settled.insert(id);
        check(&g, &settled, &format!("gate closed, {name} travelled"));
        assert!((0..3).all(|i| settings_named(g.c(i)) == 2), "the gate stays closed while the older device counts");
    }
    assert!(g.records().iter().all(|change| change.f <= 2), "nothing in format 3 while the gate is closed");
    // The older device updated: the gate opens, round by round, nothing lost.
    g.devices[0].1 = true;
    for n in 0..8 {
        g.round();
        check(&g, &settled, &format!("the gate opening, round {n}"));
        if (0..3).all(|i| settings_named(g.c(i)) == SETTINGS_FORMAT) {
            break;
        }
    }
    assert!((0..3).all(|i| settings_named(g.c(i)) == SETTINGS_FORMAT), "the three took format 3");
    // Two at once, then three at once.
    for adds in [vec![(1, "Garden"), (2, "School")], vec![(0, "Doctor"), (1, "Car"), (2, "House")]] {
        let added: Vec<String> = adds.iter().map(|(i, name)| add_topic(g.c(*i), name)).collect();
        for _ in 0..2 {
            g.round();
            check(&g, &settled, "topics added at once");
        }
        settled.extend(added);
        check(&g, &settled, "topics added at once, travelled");
    }
    assert_eq!(settled.len(), 9);
    assert!(!g.records().iter().any(|change| change.k == WHOLE_TOPICS && change.v.is_none()), "never a take-out of the whole list");
}

/// A whole list read after the switch (an older device back, its record of
/// format 2): it sets what it holds, and takes out, of what the previous
/// whole list held, what it no longer holds, never a topic added since in
/// format 3; and the device that read it sends no take-out of the whole list.
#[test]
fn a_whole_list_read_after_the_switch_takes_out_only_what_it_held() {
    // The whole list {bank, health} known on both before the switch (the second device older until then).
    let mut g = Group::new("format-3-translate", &[true, false]);
    add_topic(g.c(0), "Bank");
    add_topic(g.c(0), "Health");
    g.round();
    g.round();
    g.devices[1].1 = true;
    g.open();
    g.round();
    let taxes = add_topic(g.c(1), "Taxes");
    g.round();
    g.round();
    assert_eq!(topics(g.c(0)), ids(&["bank", "health", "taxes"]));
    // An older device back writes its whole list: the bank, and one of its own, the health gone.
    let whole = toml_entries("[[topic]]\nid = \"bank\"\nname = \"Bank\"\n\n[[topic]]\nid = \"old\"\nname = \"Old\"\n", CONFIG_RULES.at(2)).unwrap().into_iter().find(|(entry, _)| entry == "topic").unwrap().1;
    let stranger = uuid::Uuid::new_v4().to_string();
    let clock = ((g.now + MINUTE) as u64) << 16;
    super::tests::append_to(&round_file(&g.folder, &stranger, 1), &super::tests::record_of(&g.key, &stranger, 1, clock, &Change { k: WHOLE_TOPICS.into(), v: Some(whole), b: String::new(), build: String::new(), f: 2 }));
    g.now += 2 * MINUTE;
    g.round();
    g.round();
    for i in 0..2 {
        assert_eq!(topics(g.c(i)), ids(&["bank", "old", taxes.as_str()]), "device {i}: the whole list's word, and the topic added since kept: {}", g.c(i).read("config/config.toml"));
    }
    assert!(!g.records().iter().any(|change| change.k == WHOLE_TOPICS && (change.v.is_none() || change.f >= 3)), "no device of format 3 or later writes the whole list, nor its take-out");
}

/// The danger the settings' format 3 must never meet (the sync audit of 12
/// December 2026): a device of format 3 holding the whole list's entry in
/// its memory (an old whole record read and kept), then finding the file
/// divided element by element, would take the whole list out, and every
/// device still holding it whole would lose every topic. It forgets the
/// entry instead, and sends no such take-out; the other device keeps them all.
#[test]
fn a_device_of_format_3_never_takes_the_whole_topics_list_out() {
    let mut g = Group::new("format-3-danger", &[true, true]);
    add_topic(g.c(0), "Bank");
    add_topic(g.c(0), "Health");
    g.round();
    g.round();
    g.open();
    let (a, b) = (g.c(0), g.c(1));
    let mut memory = Memory::load_all(&a.memory, &a.id);
    assert!(memory.entries.keys().any(|k| k.starts_with(&format!("{WHOLE_TOPICS}\u{1f}"))) && !memory.entries.contains_key(WHOLE_TOPICS), "the switch said the memory by elements");
    // As if a whole list of format 2 had been read and kept.
    memory.entries.insert(WHOLE_TOPICS.into(), Known { c: memory.clock + 1, w: b.id.clone(), h: hash("[whole]"), b: String::new(), r: Vec::new() });
    memory.save(&a.memory).unwrap();
    g.round();
    g.round();
    let taken: Vec<Change> = records_of(&g.folder, &g.key, &g.c(0).id).into_iter().filter(|change| change.k == WHOLE_TOPICS && change.v.is_none()).collect();
    assert!(taken.is_empty(), "no take-out of the whole list: {taken:?}");
    assert!(!Memory::read_all(&g.c(0).memory, &g.c(0).id).entries.contains_key(WHOLE_TOPICS), "the stale entry forgotten");
    for i in 0..2 {
        assert_eq!(topics(g.c(i)), ids(&["bank", "health"]), "device {i} keeps every topic");
    }
    // Nor restated by a full round, as a take-out it once said.
    let mut memory = Memory::load_all(&g.c(0).memory, &g.c(0).id);
    memory.entries.insert(WHOLE_TOPICS.into(), Known { c: memory.clock + 1, w: g.c(0).id.clone(), h: String::new(), b: String::new(), r: Vec::new() });
    memory.owed = true;
    memory.save(&g.c(0).memory).unwrap();
    g.round();
    g.round();
    let taken = records_of(&g.folder, &g.key, &g.c(0).id).into_iter().filter(|change| change.k == WHOLE_TOPICS && change.v.is_none()).count();
    assert_eq!(taken, 0, "no full round restates a take-out of the whole list");
    for i in 0..2 {
        assert_eq!(topics(g.c(i)), ids(&["bank", "health"]), "device {i} keeps every topic after a full round");
    }
}

/// The settings' step to format 3 notes the topics' whole lists, and only
/// them: format 1's whole lists (the pinned sites), as their switch to format
/// 2 left them, are never seen again as lists that hold nothing, which would
/// pass over every later record of a pinned site.
#[test]
fn the_settings_step_leaves_format_1_s_whole_lists_as_their_switch_left_them() {
    let base = scratch("format-3-lists");
    let c = Computer::new(&base, "a");
    c.write("config/config.toml", "[[site]]\nid = \"s1\"\nname = \"Bank\"\n\n[[topic]]\nid = \"bank\"\nname = \"Bank\"\n");
    let all = stores(&Config::default(), &c.roots);
    let mut memory = Memory { format: 2, clock: 100, ..Memory::default() };
    let site = "config/config.toml#site".to_string();
    memory.lists.entry(site.clone()).or_default().saw(5, &ids(&["s1"]));
    let before = memory.lists[&site].removed();
    note_whole_lists(&all, &mut memory);
    assert_eq!(memory.lists[&site].removed(), before, "format 1's list of sites untouched");
    assert!(memory.lists[&site].removed_at("s1").is_none(), "the site never taken out by it");
    assert!(memory.lists.get(WHOLE_TOPICS).is_some_and(|list| list.held_at.contains_key("bank")), "the topics' whole list noted for the settings' step");
    let _ = std::fs::remove_dir_all(&base);
}

/// The language and the topics of `c`'s settings.
fn language(c: &Computer) -> Option<String> {
    let table: toml::Table = c.read("config/config.toml").parse().unwrap_or_default();
    table.get("language").and_then(toml::Value::as_str).map(str::to_string)
}

/// A device joining once the others write the settings' format 3 (a new
/// phone) reads their records before anything of its own goes out: its own
/// language never replaces theirs, no topic of theirs is taken out, and its
/// own topic, which the records lack, reaches them. The same for one whose
/// part switch cannot happen yet (its records of format 3 waiting): nothing
/// of its settings goes out over theirs (the review of format 3, B1).
#[test]
fn a_device_joining_after_the_switch_never_overwrites_the_shared_settings() {
    for (n, newer) in [true, false].into_iter().enumerate() {
        let mut g = Group::new(&format!("format-3-joining-{n}"), &[true, true]);
        g.open();
        let path = g.c(0).path("config/config.toml");
        g.c(0).write("config/config.toml", &format!("language = \"fr\"\n{}", g.c(0).read("config/config.toml")));
        sioul_core::topics::add(&path, "Bank", &sioul_core::topics::Seeds::default()).unwrap();
        sioul_core::topics::add(&path, "Health", &sioul_core::topics::Seeds::default()).unwrap();
        g.round();
        g.round();
        assert_eq!(language(g.c(1)).as_deref(), Some("fr"));
        // A new device with settings of its own: another language, a topic of its own.
        let c = Computer::new(&g.base, "joining");
        c.write("config/config.toml", "language = \"en\"\n");
        sioul_core::topics::add(&c.path("config/config.toml"), "Garden", &sioul_core::topics::Seeds::default()).unwrap();
        g.devices.push((c, newer));
        for _ in 0..3 {
            g.round();
        }
        for i in 0..2 {
            assert_eq!(language(g.c(i)).as_deref(), Some("fr"), "case {n}, device {i}: the shared language stays: {}", g.c(i).read("config/config.toml"));
            assert!(ids(&["bank", "health"]).is_subset(&topics(g.c(i))), "case {n}, device {i}: no topic taken out: {}", g.c(i).read("config/config.toml"));
        }
        if newer {
            assert_eq!(language(g.c(2)).as_deref(), Some("fr"), "the newcomer takes the shared language");
            for i in 0..3 {
                assert_eq!(topics(g.c(i)), ids(&["bank", "garden", "health"]), "device {i}: the newcomer's own topic joins the others'");
            }
        }
    }
}

/// A device of format 3 that lost its memory (its settings file a stale
/// copy: another language, a topic gone) reads the records again before
/// anything of its own goes out: the shared settings stay (the review of
/// format 3, B1).
#[test]
fn a_device_that_lost_its_memory_after_the_switch_never_overwrites_the_shared_settings() {
    let mut g = Group::new("format-3-lost-memory", &[true, true]);
    g.open();
    let path = g.c(0).path("config/config.toml");
    g.c(0).write("config/config.toml", &format!("language = \"fr\"\n{}", g.c(0).read("config/config.toml")));
    sioul_core::topics::add(&path, "Bank", &sioul_core::topics::Seeds::default()).unwrap();
    sioul_core::topics::add(&path, "Health", &sioul_core::topics::Seeds::default()).unwrap();
    g.round();
    g.round();
    let b = g.c(1);
    assert_eq!((language(b).as_deref(), topics(b)), (Some("fr"), ids(&["bank", "health"])));
    // Its memory lost, its file an older copy.
    let _ = Memory::load_all(&b.memory, &b.id);
    for file in memory_files(&b.memory) {
        let _ = std::fs::remove_file(file);
    }
    // And what this process kept of it (the kept memory, its own lines, its quiet state).
    forget_held(&b.memory, &stores(&Config::default(), &b.roots));
    b.write("config/config.toml", "language = \"en\"\n\n[[topic]]\nid = \"bank\"\nname = \"Bank\"\n");
    for _ in 0..3 {
        g.round();
    }
    for i in 0..2 {
        assert_eq!(language(g.c(i)).as_deref(), Some("fr"), "device {i}: the shared language stays: {}", g.c(i).read("config/config.toml"));
        assert_eq!(topics(g.c(i)), ids(&["bank", "health"]), "device {i}: no topic taken out");
    }
}

/// A real 0.5.4 that meets the settings' format 3 (it no longer counted, so
/// the others opened the gate without it): it holds the settings, sends
/// nothing of them and writes none of theirs, a topic added there kept back;
/// once updated, it takes format 3, writes what waited, and what it kept
/// back goes out: every device ends with the topics of both sides (the
/// review of format 3, S3).
#[test]
fn a_0_5_2_device_meeting_format_3_holds_the_settings_then_catches_up() {
    let mut g = Group::new("format-3-held", &[true, true, false]);
    add_topic(g.c(0), "Bank");
    g.round();
    g.round();
    assert!((0..3).all(|i| topics(g.c(i)) == ids(&["bank"])));
    // The older device forgotten on both others: the gate opens without it.
    for i in 0..2 {
        forget_device(&g.folder, &g.key, &g.c(i).memory, &g.c(i).id, &g.c(2).id).unwrap();
    }
    let both = |g: &mut Group| {
        for i in 0..2 {
            exchange_as(g.c(i), &g.folder, &g.key, g.now, true);
            g.now += MINUTE;
        }
    };
    for _ in 0..8 {
        both(&mut g);
        if settings_named(g.c(0)) == SETTINGS_FORMAT && settings_named(g.c(1)) == SETTINGS_FORMAT {
            break;
        }
    }
    assert_eq!((settings_named(g.c(0)), settings_named(g.c(1))), (SETTINGS_FORMAT, SETTINGS_FORMAT), "the gate opened without the forgotten device");
    let x = add_topic(g.c(0), "Garden");
    both(&mut g);
    both(&mut g);
    // The older device comes back: it holds the settings, and a topic added there stays there;
    // meanwhile the first device takes the bank out, in format 3.
    g.round();
    assert!(holds(&g.c(2).memory, "settings"), "a 0.5.4 holds the settings once it meets format 3");
    let y = add_topic(g.c(2), "School");
    sioul_core::topics::remove(&g.c(0).path("config/config.toml"), "bank").unwrap();
    let before = records_of(&g.folder, &g.key, &g.c(2).id).len();
    g.round();
    g.round();
    let sent: Vec<Change> = records_of(&g.folder, &g.key, &g.c(2).id).into_iter().skip(before).filter(|change| change.k.starts_with("config/config.toml#")).collect();
    assert!(sent.is_empty(), "nothing of the settings sent while held: {sent:?}");
    assert!(!topics(g.c(2)).contains(&x), "nothing of theirs written there while held");
    assert!(!topics(g.c(0)).contains(&y), "its own topic kept back while held");
    // Its own settings kept whole and readable meanwhile, never broken (the brief of 22 December 2026).
    let own: sioul_core::config::Config = toml::from_str(&g.c(2).read("config/config.toml")).expect("the older device's settings still read");
    assert!(own.topics.iter().any(|t| t.id == y), "its own topic still there while held");
    // Updated: it catches up, and what it kept back goes out.
    g.devices[2].1 = true;
    for _ in 0..4 {
        g.round();
    }
    assert!(!holds(&g.c(2).memory, "settings"), "no longer held once updated");
    for i in 0..3 {
        let held = topics(g.c(i));
        assert!(held.contains(&x) && held.contains(&y), "device {i}: the topics of both sides, {held:?}");
        assert!(!held.contains("bank"), "device {i}: the bank taken out while it held stays out (second pass, S1): {held:?}");
    }
    // A full round of the updated device restates nothing that brings it back.
    let mut memory = Memory::load_all(&g.c(2).memory, &g.c(2).id);
    assert!(!memory.held.keys().any(|key| key.starts_with("config/config.toml#")), "nothing held left under the names before (second pass, S4): {:?}", memory.held);
    memory.owed = true;
    memory.save(&g.c(2).memory).unwrap();
    g.round();
    g.round();
    for i in 0..3 {
        assert!(!topics(g.c(i)).contains("bank"), "device {i}: still out after a full round");
    }
}

/// During the switch-over, a device not switched yet sends its list whole,
/// still holding a topic another device took out in format 3 a moment
/// before: the topic restated unchanged is no change, and stays out on both
/// devices; the other topic, renamed there, is renamed on both (the review
/// of format 3, S1).
#[test]
fn a_whole_list_from_a_device_not_yet_switched_never_brings_back_a_topic_taken_out_in_format_3() {
    // The 0.5.4 device second, so that the third, of this Sioul, counts it from its first
    // exchange and stays on format 2 (a device that knows only devices reading format 3
    // takes it at once).
    let mut g = Group::new("format-3-not-yet", &[true, false, true]);
    let (first, older, second) = (0, 1, 2);
    let t = add_topic(g.c(first), "Taxes");
    let u = add_topic(g.c(first), "Bank");
    g.round();
    g.round();
    assert!((0..3).all(|i| topics(g.c(i)) == ids(&[t.as_str(), u.as_str()])));
    assert_eq!((settings_named(g.c(first)), settings_named(g.c(second))), (2, 2), "the older device keeps the gate closed");
    // The older device forgotten on both others: the gate may open without it.
    for i in [first, second] {
        forget_device(&g.folder, &g.key, &g.c(i).memory, &g.c(i).id, &g.c(older).id).unwrap();
    }
    // The first device alone takes format 3, then takes a topic out in it.
    for _ in 0..6 {
        exchange_as(g.c(first), &g.folder, &g.key, g.now, true);
        g.now += MINUTE;
        if settings_named(g.c(first)) == SETTINGS_FORMAT {
            break;
        }
    }
    assert_eq!(settings_named(g.c(first)), SETTINGS_FORMAT, "the first device took format 3");
    sioul_core::topics::remove(&g.c(first).path("config/config.toml"), &t).unwrap();
    exchange_as(g.c(first), &g.folder, &g.key, g.now, true);
    g.now += MINUTE;
    // The second, not switched yet, renames the other topic later, then exchanges.
    assert_eq!(settings_named(g.c(second)), 2, "the second device has not switched yet");
    sioul_core::topics::rename(&g.c(second).path("config/config.toml"), &u, "Banque").unwrap();
    for _ in 0..3 {
        for i in [first, second] {
            exchange_as(g.c(i), &g.folder, &g.key, g.now, true);
            g.now += MINUTE;
        }
    }
    for i in [first, second] {
        assert_eq!(topics(g.c(i)), ids(&[u.as_str()]), "device {i}: the topic taken out stays out: {}", g.c(i).read("config/config.toml"));
        assert!(g.c(i).read("config/config.toml").contains("Banque"), "device {i}: the rename made on the other device");
    }
}

/// A device whose settings were off while a topic was taken out (in format
/// 2) and while the others took format 3: switched on again, its settings
/// join from the records, and the topic its file still holds is taken out
/// there, never sent back to the others (the review of format 3, S2).
#[test]
fn a_device_whose_settings_were_off_at_the_switch_never_brings_back_a_removed_topic() {
    // A fourth device of 0.5.4 keeps the gate closed until it is forgotten.
    let mut g = Group::new("format-3-off", &[true, true, true, false]);
    let t = add_topic(g.c(0), "Taxes");
    let u = add_topic(g.c(0), "Bank");
    g.round();
    g.round();
    assert!((0..4).all(|i| topics(g.c(i)) == ids(&[t.as_str(), u.as_str()])));
    // The third device's settings off: its exchanges carry every part but them.
    let without_settings = |c: &Computer, folder: &Path, key: &[u8; 32], now: i64| {
        let mut stores = stores(&Config::default(), &c.roots);
        stores.retain(|s| s.part != "settings");
        says_formats(c, folder, key, ANSWERS_SHARED, SETTINGS_FORMAT);
        exchange(&Sharing { folder, computer: &c.id, key, memory: &c.memory, files: true, hurry: None }, &stores, now).unwrap();
    };
    let others = |g: &mut Group, off: bool| {
        for i in 0..3 {
            if i == 2 && off {
                without_settings(g.c(2), &g.folder, &g.key, g.now);
            } else {
                exchange_as(g.c(i), &g.folder, &g.key, g.now, true);
            }
            g.now += MINUTE;
        }
    };
    others(&mut g, true);
    // Taken out in format 2 while its settings are off.
    sioul_core::topics::remove(&g.c(0).path("config/config.toml"), &t).unwrap();
    others(&mut g, true);
    others(&mut g, true);
    assert!(topics(g.c(2)).contains(&t), "its file still holds the topic");
    // The older device forgotten: the others take format 3.
    for i in 0..3 {
        forget_device(&g.folder, &g.key, &g.c(i).memory, &g.c(i).id, &g.c(3).id).unwrap();
    }
    for _ in 0..8 {
        others(&mut g, true);
        if settings_named(g.c(0)) == SETTINGS_FORMAT && settings_named(g.c(1)) == SETTINGS_FORMAT {
            break;
        }
    }
    assert_eq!((settings_named(g.c(0)), settings_named(g.c(1))), (SETTINGS_FORMAT, SETTINGS_FORMAT));
    // Its settings on again.
    for _ in 0..3 {
        others(&mut g, false);
    }
    for i in 0..3 {
        assert_eq!(topics(g.c(i)), ids(&[u.as_str()]), "device {i}: the topic taken out before the switch stays out: {}", g.c(i).read("config/config.toml"));
    }
}

/// A new device whose gate for the settings' format 3 is still closed (it
/// counts a 0.5.4 device the others forgot) while the others write it: its
/// records of format 3 wait, and neither its first exchange nor the switch
/// of its second sends its own settings over everyone's; once switched, its
/// own topic, which the records lack, reaches the others (the review of
/// format 3, second pass, B1).
#[test]
fn a_device_joining_with_its_gate_closed_never_overwrites_the_shared_settings() {
    let mut g = Group::new("format-3-joining-closed", &[true, true, false]);
    for i in 0..2 {
        forget_device(&g.folder, &g.key, &g.c(i).memory, &g.c(i).id, &g.c(2).id).unwrap();
    }
    let both = |g: &mut Group| {
        for i in 0..2 {
            exchange_as(g.c(i), &g.folder, &g.key, g.now, true);
            g.now += MINUTE;
        }
    };
    for _ in 0..8 {
        both(&mut g);
        if settings_named(g.c(0)) == SETTINGS_FORMAT && settings_named(g.c(1)) == SETTINGS_FORMAT {
            break;
        }
    }
    assert_eq!((settings_named(g.c(0)), settings_named(g.c(1))), (SETTINGS_FORMAT, SETTINGS_FORMAT));
    let path = g.c(0).path("config/config.toml");
    g.c(0).write("config/config.toml", &format!("language = \"fr\"\n{}", g.c(0).read("config/config.toml")));
    sioul_core::topics::add(&path, "Bank", &sioul_core::topics::Seeds::default()).unwrap();
    both(&mut g);
    both(&mut g);
    // A new device of this Sioul, the forgotten 0.5.4 still counting for it.
    let d = Computer::new(&g.base, "joining");
    d.write("config/config.toml", "language = \"en\"\n");
    let garden = add_topic(&d, "Garden");
    for n in 0..4 {
        exchange_as(&d, &g.folder, &g.key, g.now, true);
        g.now += MINUTE;
        both(&mut g);
        for i in 0..2 {
            assert_eq!(language(g.c(i)).as_deref(), Some("fr"), "exchange {n}, device {i}: the shared language stays: {}", g.c(i).read("config/config.toml"));
            assert!(topics(g.c(i)).contains("bank"), "exchange {n}, device {i}: the bank stays");
        }
    }
    assert_eq!(language(&d).as_deref(), Some("fr"), "the newcomer takes the shared language: {}", d.read("config/config.toml"));
    for i in 0..2 {
        assert!(topics(g.c(i)).contains(&garden), "device {i}: the newcomer's own topic reached it");
    }
}

/// Topics made before the gate opened are still in an old whole list in the
/// folder; a new device joining after the switch with a topic of its own,
/// made before it joined, keeps it, and it reaches the others: its own file
/// is never taken for a list it read (the review of format 3, second pass, S5).
#[test]
fn a_device_joining_after_the_switch_keeps_its_own_topics() {
    let mut g = Group::new("format-3-own-topics", &[true, false]);
    add_topic(g.c(0), "Bank");
    add_topic(g.c(0), "Health");
    g.round();
    g.round();
    g.devices[1].1 = true;
    g.open();
    let c = Computer::new(&g.base, "joining");
    c.write("config/config.toml", "# joining\n");
    let garden = add_topic(&c, "Garden");
    g.devices.push((c, true));
    for _ in 0..3 {
        g.round();
    }
    for i in 0..3 {
        assert_eq!(topics(g.c(i)), ids(&["bank", garden.as_str(), "health"]), "device {i}: every topic, the newcomer's own too: {}", g.c(i).read("config/config.toml"));
    }
}

/// Exchanges for the tests of a part switched off: devices 0 to 2 of `g`,
/// the third without its settings while `off`.
fn exchange_three(g: &mut Group, off: bool) {
    for i in 0..3 {
        let c = g.c(i);
        if i == 2 && off {
            let mut stores = stores(&Config::default(), &c.roots);
            stores.retain(|s| s.part != "settings");
            says_formats(c, &g.folder, &g.key, ANSWERS_SHARED, SETTINGS_FORMAT);
            exchange(&Sharing { folder: &g.folder, computer: &c.id, key: &g.key, memory: &c.memory, files: true, hurry: None }, &stores, g.now).unwrap();
        } else {
            exchange_as(c, &g.folder, &g.key, g.now, true);
        }
        g.now += MINUTE;
    }
}

/// A full round of devices 0 to 2 (the third with its settings off when
/// `off`), then every round before each device's latest removed, as the
/// sharing removes them once read: what no device restates is in no record.
fn full_rounds_then_prune(g: &mut Group, off: bool) {
    let mut before = Vec::new();
    for i in 0..3 {
        let mut memory = Memory::load_all(&g.c(i).memory, &g.c(i).id);
        before.push(memory.round);
        memory.owed = true;
        memory.save(&g.c(i).memory).unwrap();
    }
    exchange_three(g, off);
    // A full round that restates nothing (the device whose settings are off,
    // nothing else of its own) writes no file, and its rounds before it go.
    for (i, round) in before.into_iter().enumerate() {
        let memory = Memory::read_all(&g.c(i).memory, &g.c(i).id);
        assert!(memory.round > round && memory.full_round == memory.round, "device {i} began a full round");
    }
    let after = rounds(&g.folder);
    for (id, list) in &after {
        let last = list.iter().max().copied();
        for round in list.iter().filter(|r| Some(**r) != last) {
            std::fs::remove_file(round_file(&g.folder, id, *round)).unwrap();
        }
    }
}

/// The same device whose settings were off, once the old rounds are gone,
/// its own too: the others restated all they hold in a full round, and the
/// topic taken out before the switch is named by the take-out each device
/// wrote at its switch (`switch_step`), restated with the rest. Switched on
/// again, the device takes it out from that record, and a topic it added
/// while its settings were off reaches the others (the review of format 3,
/// second pass, S2, and third pass, F2 and N6).
#[test]
fn a_device_whose_settings_were_off_never_brings_back_a_removed_topic_once_the_old_rounds_are_gone() {
    let mut g = Group::new("format-3-off-pruned", &[true, true, true, false]);
    let t = add_topic(g.c(0), "Taxes");
    let u = add_topic(g.c(0), "Bank");
    g.round();
    g.round();
    assert!((0..4).all(|i| topics(g.c(i)) == ids(&[t.as_str(), u.as_str()])));
    exchange_three(&mut g, true);
    sioul_core::topics::remove(&g.c(0).path("config/config.toml"), &t).unwrap();
    exchange_three(&mut g, true);
    exchange_three(&mut g, true);
    for i in 0..3 {
        forget_device(&g.folder, &g.key, &g.c(i).memory, &g.c(i).id, &g.c(3).id).unwrap();
    }
    for _ in 0..8 {
        exchange_three(&mut g, true);
        if settings_named(g.c(0)) == SETTINGS_FORMAT && settings_named(g.c(1)) == SETTINGS_FORMAT {
            break;
        }
    }
    assert_eq!((settings_named(g.c(0)), settings_named(g.c(1)), topics(g.c(2)).contains(&t)), (SETTINGS_FORMAT, SETTINGS_FORMAT, true));
    // A topic of its own added while its settings are off.
    let garden = add_topic(g.c(2), "Garden");
    full_rounds_then_prune(&mut g, true);
    for round in rounds(&g.folder).get(&g.c(3).id).cloned().unwrap_or_default() {
        std::fs::remove_file(round_file(&g.folder, &g.c(3).id, round)).unwrap();
    }
    // Its settings on again.
    for _ in 0..3 {
        exchange_three(&mut g, false);
    }
    for i in 0..3 {
        assert_eq!(topics(g.c(i)), ids(&[u.as_str(), garden.as_str()]), "device {i}: the topic taken out before the switch stays out, the new one reaches all: {}", g.c(i).read("config/config.toml"));
    }
}

/// A device whose settings are off for long enough that its own rounds are
/// gone keeps, once switched on again, what it wrote last there: a topic and
/// a pinned site of its own, which no record names any more, are its own
/// and go out again, never taken for something taken out elsewhere (the
/// review of format 3, third pass, F2).
#[test]
fn a_device_switched_on_again_keeps_what_it_wrote_last_once_its_own_rounds_are_gone() {
    let mut g = Group::new("format-3-own-pruned", &[true, true, true]);
    g.open();
    let garden = add_topic(g.c(2), "Garden");
    let c = g.c(2);
    c.write("config/config.toml", &format!("{}\n[[site]]\nid = \"s9\"\nname = \"Garden centre\"\nurl = \"https://garden.example.org\"\n", c.read("config/config.toml")));
    exchange_three(&mut g, false);
    exchange_three(&mut g, false);
    for i in 0..3 {
        assert!(topics(g.c(i)).contains(&garden) && g.c(i).read("config/config.toml").contains("s9"), "device {i}: the topic and the site before");
    }
    // Its settings off for long: full rounds, its own too, and the rounds before them gone.
    exchange_three(&mut g, true);
    full_rounds_then_prune(&mut g, true);
    exchange_three(&mut g, true);
    // Switched on again.
    for _ in 0..3 {
        exchange_three(&mut g, false);
    }
    for i in 0..3 {
        assert!(topics(g.c(i)).contains(&garden), "device {i}: the topic stays: {}", g.c(i).read("config/config.toml"));
        assert!(g.c(i).read("config/config.toml").contains("s9"), "device {i}: the pinned site stays: {}", g.c(i).read("config/config.toml"));
    }
}

/// A device put back to 0.5.4 over a memory of the settings' format 3 (its
/// memory written back without what 0.5.4 does not know): its first look
/// sends a take-out of each topic and availability under the names only
/// format 3 gives, and its whole list. The others pass the take-outs over
/// and keep every topic and availability (the review of format 3, third
/// pass, F4).
#[test]
fn installing_0_5_2_back_takes_no_topic_out_elsewhere() {
    // The topics and the availability made before the switch: both devices hold them in their floors.
    let mut g = Group::new("format-3-downgrade", &[true, false]);
    add_topic(g.c(0), "Bank");
    add_topic(g.c(0), "Health");
    let c = g.c(0);
    c.write("config/config.toml", &format!("{}\n[[agenda.availabilities]]\nid = \"a1\"\nname = \"Work\"\n", c.read("config/config.toml")));
    g.round();
    g.round();
    g.devices[1].1 = true;
    g.open();
    g.round();
    for i in 0..2 {
        assert_eq!((topics(g.c(i)), availabilities(g.c(i))), (ids(&["bank", "health"]), ids(&["a1"])), "device {i} before");
    }
    // The second device put back to 0.5.4.
    let mut memory = Memory::load_all(&g.c(1).memory, &g.c(1).id);
    assert!(memory.entries.keys().any(|key| key.starts_with(&format!("{WHOLE_TOPICS}\u{1f}\u{1e}"))));
    memory.part_formats.clear();
    memory.part_switch.clear();
    memory.save(&g.c(1).memory).unwrap();
    g.devices[1].1 = false;
    // A change of its file there, so that it reads it again with its own rules (it would keep its last look's otherwise).
    g.c(1).write("config/config.toml", &format!("{}\n# put back\n", g.c(1).read("config/config.toml")));
    g.round();
    g.round();
    assert!(records_of(&g.folder, &g.key, &g.c(1).id).iter().any(|change| change.k.starts_with(&format!("{WHOLE_TOPICS}\u{1f}\u{1e}")) && change.v.is_none() && change.f <= 2), "the older Sioul sent its take-outs, as 0.5.4 does");
    assert_eq!((topics(g.c(0)), availabilities(g.c(0))), (ids(&["bank", "health"]), ids(&["a1"])), "nothing taken out on the other device: {}", g.c(0).read("config/config.toml"));
}

/// A device waiting to take the settings' format 3 (another device's
/// change in it read, its switch at its next exchange) while its person
/// changes the same topic there: its switch sends the change, dated as
/// every other device dates it, so the later word wins everywhere and the
/// devices end the same (the review of format 3, third pass, F1).
#[test]
fn an_edit_made_while_the_switch_waits_ends_the_same_on_every_device() {
    // The 0.5.4 device second: the last device, of this Sioul, counts it and waits.
    let mut g = Group::new("format-3-edit-waiting", &[true, false, true, true]);
    let (first, older, second, waiting) = (0, 1, 2, 3);
    let y = add_topic(g.c(first), "Choir");
    add_topic(g.c(first), "Bank");
    g.round();
    g.round();
    assert!((0..4).all(|i| topics(g.c(i)).contains(&y)));
    for i in [first, second] {
        forget_device(&g.folder, &g.key, &g.c(i).memory, &g.c(i).id, &g.c(older).id).unwrap();
    }
    let run = |g: &mut Group, who: &[usize]| {
        for &i in who {
            exchange_as(g.c(i), &g.folder, &g.key, g.now, true);
            g.now += MINUTE;
        }
    };
    for _ in 0..8 {
        run(&mut g, &[first, second]);
        if settings_named(g.c(first)) == SETTINGS_FORMAT && settings_named(g.c(second)) == SETTINGS_FORMAT {
            break;
        }
    }
    assert_eq!((settings_named(g.c(first)), settings_named(g.c(second))), (SETTINGS_FORMAT, SETTINGS_FORMAT));
    // The first device renames the topic, in format 3.
    sioul_core::topics::rename(&g.c(first).path("config/config.toml"), &y, "Chorale").unwrap();
    run(&mut g, &[first, second]);
    // The waiting device reads it: its switch waits for its next exchange.
    run(&mut g, &[waiting]);
    assert_eq!(settings_named(g.c(waiting)), 2, "it has not switched yet");
    assert!(Memory::read_all(&g.c(waiting).memory, &g.c(waiting).id).part_switch.contains("settings"), "its switch asked for");
    // Meanwhile its person renames the same topic there, later.
    sioul_core::topics::rename(&g.c(waiting).path("config/config.toml"), &y, "Singing").unwrap();
    for _ in 0..3 {
        run(&mut g, &[first, second, waiting]);
    }
    for i in [first, second, waiting] {
        let text = g.c(i).read("config/config.toml");
        assert!(text.contains("Singing") && !text.contains("Chorale"), "device {i}: the later name, on every device: {text}");
    }
}

/// A whole list's element taken out is dated by the first list without it
/// after the last with it, not by the later lists that kept it out (each
/// look notes the file again); read out of order, by the latest, never
/// earlier than it could be (the review of format 3, fourth pass, F5).
#[test]
fn a_whole_list_dates_a_take_out_by_the_list_that_made_it() {
    let names = |list: &[&str]| -> BTreeSet<String> { list.iter().map(|s| s.to_string()).collect() };
    let mut list = WholeList::default();
    list.saw(1, &names(&["garden", "bank"]));
    list.saw(2, &names(&["bank"]));
    list.saw(3, &names(&["bank"]));
    list.saw(4, &names(&["bank"]));
    assert_eq!((list.removed_at("garden"), list.removed_at("bank")), (Some(2), None), "the list that took it out");
    list.saw(5, &names(&["garden", "bank"]));
    assert_eq!(list.removed_at("garden"), None, "held again");
    list.saw(7, &names(&["bank"]));
    list.saw(6, &names(&["bank"]));
    assert_eq!(list.removed_at("garden"), Some(6), "the first after the last that held it, whatever the order read");
    // Read out of order: the first list seen after the last that held it, whatever came first (fifth pass, N13).
    let mut late = WholeList::default();
    late.saw(9, &names(&["bank"]));
    late.saw(6, &names(&["bank"]));
    late.saw(3, &names(&["garden", "bank"]));
    assert_eq!(late.removed_at("garden"), Some(6), "the list that took it out, not the latest");
    // Taken out and made again with the same value (a topic by its name): new from the list that held it again (fifth pass, F6).
    let value = |h: &str| -> BTreeMap<String, String> { [("garden".to_string(), h.to_string())].into() };
    let mut again = WholeList::default();
    again.saw(1, &names(&["garden"]));
    again.saw_values(1, &value("h"));
    again.saw(2, &names(&[]));
    again.saw(3, &names(&["garden"]));
    again.saw_values(3, &value("h"));
    assert_eq!(again.since["garden"], ("h".to_string(), 3), "dated by the list that held it again, never by its first making");
    again.saw(4, &names(&["garden"]));
    again.saw_values(4, &value("h"));
    assert_eq!(again.since["garden"].1, 3, "and kept while it stays");
}

/// A topic taken out long before, made again by its name (its id is a slug
/// of the name) during the switch-over to the settings' format 3, while a
/// device not switched yet changes another topic and switches: the take-out
/// it writes at its switch is dated by the list that took the topic out,
/// long before, so the topic made again stays on every device (the review
/// of format 3, fourth pass, F5).
#[test]
fn a_topic_made_again_during_the_switch_over_stays_on_every_device() {
    let mut g = Group::new("format-3-made-again", &[true, false, true, true]);
    let (first, older, second, waiting) = (0, 1, 2, 3);
    let garden = add_topic(g.c(first), "Garden");
    let bank = add_topic(g.c(first), "Bank");
    g.round();
    g.round();
    sioul_core::topics::remove(&g.c(first).path("config/config.toml"), &garden).unwrap();
    g.round();
    g.round();
    assert!((0..4).all(|i| topics(g.c(i)) == ids(&[bank.as_str()])), "taken out everywhere, in format 2");
    for i in [first, second] {
        forget_device(&g.folder, &g.key, &g.c(i).memory, &g.c(i).id, &g.c(older).id).unwrap();
    }
    let run = |g: &mut Group, who: &[usize]| {
        for &i in who {
            exchange_as(g.c(i), &g.folder, &g.key, g.now, true);
            g.now += MINUTE;
        }
    };
    for _ in 0..8 {
        run(&mut g, &[first, second]);
        if settings_named(g.c(first)) == SETTINGS_FORMAT && settings_named(g.c(second)) == SETTINGS_FORMAT {
            break;
        }
    }
    assert_eq!((settings_named(g.c(first)), settings_named(g.c(second))), (SETTINGS_FORMAT, SETTINGS_FORMAT));
    // Made again by its name, in format 3.
    assert_eq!(add_topic(g.c(first), "Garden"), garden, "the same id");
    run(&mut g, &[first]);
    // The waiting device reads it, its switch waits; its person changes another topic there.
    run(&mut g, &[waiting]);
    assert!(Memory::read_all(&g.c(waiting).memory, &g.c(waiting).id).part_switch.contains("settings"));
    sioul_core::topics::rename(&g.c(waiting).path("config/config.toml"), &bank, "Banque").unwrap();
    for _ in 0..3 {
        run(&mut g, &[first, second, waiting]);
    }
    for i in [first, second, waiting] {
        assert!(topics(g.c(i)).contains(&garden), "device {i}: the topic made again stays: {}", g.c(i).read("config/config.toml"));
    }
}

/// A topic taken out before the switch, made again by its name on a device
/// that has not switched yet (before it read the others' take-outs, and
/// after): it is new from the list that holds it again, never dated by its
/// first making, so the take-outs written at the others' switch never take
/// it out there while the others keep it (the review of format 3, fifth
/// pass, F6).
#[test]
fn a_topic_made_again_on_a_device_not_switched_yet_stays_on_every_device() {
    for read_first in [false, true] {
        let mut g = Group::new(&format!("format-3-made-again-waiting-{read_first}"), &[true, false, true, true]);
        let (first, older, second, waiting) = (0, 1, 2, 3);
        let garden = add_topic(g.c(first), "Garden");
        add_topic(g.c(first), "Bank");
        g.round();
        g.round();
        sioul_core::topics::remove(&g.c(first).path("config/config.toml"), &garden).unwrap();
        g.round();
        g.round();
        for i in [first, second] {
            forget_device(&g.folder, &g.key, &g.c(i).memory, &g.c(i).id, &g.c(older).id).unwrap();
        }
        let run = |g: &mut Group, who: &[usize]| {
            for &i in who {
                exchange_as(g.c(i), &g.folder, &g.key, g.now, true);
                g.now += MINUTE;
            }
        };
        for _ in 0..8 {
            run(&mut g, &[first, second]);
            if settings_named(g.c(first)) == SETTINGS_FORMAT && settings_named(g.c(second)) == SETTINGS_FORMAT {
                break;
            }
        }
        assert_eq!((settings_named(g.c(first)), settings_named(g.c(second))), (SETTINGS_FORMAT, SETTINGS_FORMAT));
        if read_first {
            // The waiting device reads the take-outs written at the others' switch; its switch waits.
            run(&mut g, &[waiting]);
            assert!(Memory::read_all(&g.c(waiting).memory, &g.c(waiting).id).part_switch.contains("settings"));
        }
        assert_eq!(add_topic(g.c(waiting), "Garden"), garden, "the same id");
        for _ in 0..4 {
            run(&mut g, &[first, second, waiting]);
        }
        for i in [first, second, waiting] {
            assert!(topics(g.c(i)).contains(&garden), "case {read_first}, device {i}: the topic made again stays: {}", g.c(i).read("config/config.toml"));
        }
    }
}

/// A topic deleted under 0.5.4 (which notes no lists), on a phone, while a
/// computer's settings sharing is off; both updated, the settings switch to
/// format 3, full rounds restate all and the old rounds are gone; the
/// computer's settings switched on again. The device that had the last word
/// on the whole list restates it, in format 2, after its switch, so the
/// computer reads what the list held and takes the topic out there, never
/// sending it back (the review of format 3, fifth pass, F7).
#[test]
fn a_topic_deleted_under_0_5_2_never_comes_back_from_a_store_joining_after_the_switch() {
    let mut g = Group::new("format-3-deleted-before", &[false, false, false]);
    let taxes = add_topic(g.c(0), "Taxes");
    let bank = add_topic(g.c(0), "Bank");
    g.round();
    g.round();
    assert!((0..3).all(|i| topics(g.c(i)) == ids(&[bank.as_str(), taxes.as_str()])));
    // The third device's settings off; each device as this Sioul (`newer`) or as 0.5.4.
    let go = |g: &mut Group, newer: bool, off: bool| {
        for i in 0..3 {
            let c = g.c(i);
            if i == 2 && off {
                let mut stores = stores(&Config::default(), &c.roots);
                stores.retain(|s| s.part != "settings");
                says_formats(c, &g.folder, &g.key, ANSWERS_SHARED, if newer { SETTINGS_FORMAT } else { 0 });
                super::tests::SETTINGS_READ.with(|read| read.set(if newer { 0 } else { 2 }));
                let done = exchange(&Sharing { folder: &g.folder, computer: &c.id, key: &g.key, memory: &c.memory, files: true, hurry: None }, &stores, g.now);
                super::tests::SETTINGS_READ.with(|read| read.set(0));
                done.unwrap();
            } else {
                exchange_as(c, &g.folder, &g.key, g.now, newer);
            }
            g.now += MINUTE;
        }
    };
    go(&mut g, false, true);
    // Deleted under 0.5.4, on the first device.
    sioul_core::topics::remove(&g.c(0).path("config/config.toml"), &taxes).unwrap();
    go(&mut g, false, true);
    go(&mut g, false, true);
    assert!(topics(g.c(1)) == ids(&[bank.as_str()]) && topics(g.c(2)).contains(&taxes));
    // Every device updated: the first two take format 3, the third's settings still off.
    for i in 0..3 {
        g.devices[i].1 = true;
    }
    for _ in 0..8 {
        go(&mut g, true, true);
        if settings_named(g.c(0)) == SETTINGS_FORMAT && settings_named(g.c(1)) == SETTINGS_FORMAT {
            break;
        }
    }
    assert_eq!((settings_named(g.c(0)), settings_named(g.c(1))), (SETTINGS_FORMAT, SETTINGS_FORMAT));
    // Full rounds, then every round before them gone.
    full_rounds_then_prune(&mut g, true);
    // Its settings on again.
    for _ in 0..3 {
        exchange_three(&mut g, false);
    }
    for i in 0..3 {
        assert_eq!(topics(g.c(i)), ids(&[bank.as_str()]), "device {i}: the topic deleted under 0.5.4 stays deleted: {}", g.c(i).read("config/config.toml"));
    }
}

/// Review 15 R15-1: the desk's settings file born again (its config folder
/// cleared, one setting written before the next exchange) just as the
/// settings' part switches to format 3. The switch waits for a file this
/// device knew (`share-format-wait`), the guard rebuilds it from the records
/// in the same exchange, and nothing is taken out on any device; the switch
/// happens at a later exchange.
#[test]
fn a_settings_file_born_again_at_the_part_switch_takes_nothing_out() {
    let mut g = Group::new("born-at-switch", &[true, false]);
    let settings = "language = \"fr\"\ntheme = \"dark\"\nfetch_minutes = 15\nnotes_folder = \"Inbox\"\n\n[mail]\nthreads = true\ngravatar = false\n\n[tasks]\nlist = \"cloud/tasks\"\n\n[planning]\nwindow_days = 7\n\n[agenda]\nday_start = 8\n\n[map]\nsearch = \"none\"\n\n[contacts]\nregion = \"FR\"\n\n[notify]\nmail = \"work\"\n";
    let marks = ["language = \"fr\"", "fetch_minutes = 15", "notes_folder = \"Inbox\"", "window_days = 7", "region = \"FR\""];
    let holds = |text: &str| marks.iter().all(|m| text.contains(m));
    g.c(0).write("config/config.toml", settings);
    let bank = add_topic(g.c(0), "Bank");
    for _ in 0..3 {
        g.round();
    }
    assert!(holds(&g.c(1).read("config/config.toml")), "the phone holds them first: {}", g.c(1).read("config/config.toml"));
    assert_eq!(settings_named(g.c(0)), 2);
    // Born again on the desk, then the phone updates: the next desk exchange would switch the part.
    g.c(0).write("config/config.toml", "# Sioul configuration (examples/config.toml explains each setting).\ntheme = \"light\"\n");
    std::thread::sleep(std::time::Duration::from_millis(5_100)); // past LIST_SETTLES: judged, not settling
    g.devices[1].1 = true;
    g.open();
    for i in 0..2 {
        let text = g.c(i).read("config/config.toml");
        assert!(holds(&text), "device {i} keeps its settings: {text}");
        assert_eq!(topics(g.c(i)), [bank.clone()].into(), "device {i}: the topic kept");
    }
}

// ---------------------------------------------------------------- a whole list mislabelled (review 60 R60-1)

/// The topics' whole list of a settings file, as format 2 names it (`config/config.toml#topic`'s value).
fn whole_topics(text: &str) -> String {
    toml_entries(text, CONFIG_RULES.at(2)).unwrap().into_iter().find(|(entry, _)| entry == "topic").map(|(_, value)| value).unwrap_or_default()
}

/// `c`'s settings with `edit` made to its topics, the file written whole as a page writes it.
fn edit_topics(c: &Computer, edit: impl FnOnce(&mut Vec<toml::Value>)) {
    let mut table: toml::Table = c.read("config/config.toml").parse().unwrap();
    let mut list = table.get("topic").and_then(toml::Value::as_array).cloned().unwrap_or_default();
    edit(&mut list);
    table.insert("topic".into(), toml::Value::Array(list));
    c.write("config/config.toml", &toml::to_string(&table).unwrap());
}

/// The name of each topic in `c`'s settings, by id.
fn topic_names(c: &Computer) -> BTreeMap<String, String> {
    let table: toml::Table = c.read("config/config.toml").parse().unwrap_or_default();
    let field = |t: &toml::Value, name: &str| t.get(name).and_then(toml::Value::as_str).unwrap_or_default().to_string();
    table.get("topic").and_then(toml::Value::as_array).map(|list| list.iter().map(|t| (field(t, "id"), field(t, "name"))).collect()).unwrap_or_default()
}

/// Review 60 R60-1, R60-7, F-6, F-7: a whole list labelled with a format whose rules divide it
/// (an older Sioul put back over a newer memory restates `#topic` as 3), holding the list as it
/// stood at the switch, older than the list now. Read by devices at format 3 (a device of 0.6.0
/// holding format 4 back) and at format 4, from the records,
/// from what waited for that format (`Memory::waiting`) and from what failed to write
/// (`Memory::pending`), it sets only what changed since the floor: the topic added since stays,
/// the one renamed since keeps its new name, the one taken out since stays out, on both
/// devices; and the list is noted as the list it is (`Memory::lists`). Written whole as
/// labelled, it took all three back.
#[test]
fn a_whole_list_mislabelled_in_a_format_that_divides_it_replaces_nothing() {
    // Readers at 3 (a third device of 0.6.0 holds format 4 back) and at 4.
    for reader in [3, SETTINGS_FORMAT] {
        for path in ["records", "waiting", "pending"] {
            let case = format!("reader {reader}, {path}");
            // The topics whole until the switch (the other devices older until then).
            let mut g = Group::new(&format!("mislabelled-{reader}-{path}"), &[true, false, false]);
            let bank = add_topic(g.c(0), "Bank");
            let health = add_topic(g.c(0), "Health");
            let travel = add_topic(g.c(0), "Travel");
            g.round();
            g.round();
            let at_switch = whole_topics(&g.c(0).read("config/config.toml"));
            assert_eq!(topics(g.c(1)), ids(&[bank.as_str(), health.as_str(), travel.as_str()]), "{case}: the list whole before the switch");
            let reads = [SETTINGS_FORMAT, SETTINGS_FORMAT, reader];
            g.reach(&reads, reader);
            // Since the switch: one added, one renamed, one taken out.
            let taxes = add_topic(g.c(1), "Taxes");
            g.round_reading(&reads);
            edit_topics(g.c(0), |list| {
                list.retain(|t| t.get("id").and_then(toml::Value::as_str) != Some(travel.as_str()));
                for t in list.iter_mut().filter(|t| t.get("id").and_then(toml::Value::as_str) == Some(health.as_str())) {
                    t.as_table_mut().unwrap().insert("name".into(), toml::Value::String("Health care".into()));
                }
            });
            g.round_reading(&reads);
            g.round_reading(&reads);
            let now = ids(&[bank.as_str(), health.as_str(), taxes.as_str()]);
            for i in 0..2 {
                assert_eq!(topics(g.c(i)), now, "{case}: device {i} before: {}", g.c(i).read("config/config.toml"));
                assert_eq!(settings_named(g.c(i)), reader, "{case}: device {i} reads at {reader}");
            }
            assert_ne!(at_switch, whole_topics(&g.c(0).read("config/config.toml")), "{case}: the list injected is older than the list now");
            // The list as it stood at the switch, labelled 3, at a fresh clock.
            let stranger = uuid::Uuid::new_v4().to_string();
            let clock = ((g.now + MINUTE) as u64) << 16;
            match path {
                "records" => super::tests::append_to(&round_file(&g.folder, &stranger, 1), &super::tests::record_of(&g.key, &stranger, 1, clock, &Change { k: WHOLE_TOPICS.into(), v: Some(at_switch.clone()), b: String::new(), build: String::new(), f: 3 })),
                _ => {
                    let mut memory = Memory::load_all(&g.c(0).memory, &g.c(0).id);
                    if path == "waiting" {
                        memory.waiting.insert(WHOLE_TOPICS.into(), (Some(at_switch.clone()), clock, stranger.clone(), 3));
                    } else {
                        memory.pending.insert(WHOLE_TOPICS.into(), (Some(at_switch.clone()), clock, stranger.clone()));
                    }
                    memory.save(&g.c(0).memory).unwrap();
                }
            }
            g.now += 2 * MINUTE;
            for _ in 0..3 {
                g.round_reading(&reads);
            }
            for i in 0..2 {
                assert_eq!(topics(g.c(i)), now, "{case}: device {i}: nothing taken back, nothing taken out: {}", g.c(i).read("config/config.toml"));
                assert_eq!(topic_names(g.c(i)).get(&health).map(String::as_str), Some("Health care"), "{case}: device {i}: the rename since kept");
            }
            if path == "records" {
                for i in 0..2 {
                    let memory = Memory::read_all(&g.c(i).memory, &g.c(i).id);
                    assert!(memory.lists.get(WHOLE_TOPICS).is_some_and(|list| list.seen.contains(&clock)), "{case}: device {i}: noted as the list it is (F-7)");
                }
            }
            assert!(!g.records().iter().any(|change| change.k == WHOLE_TOPICS && change.f >= 3), "{case}: no device writes the whole list in a format that divides it");
        }
    }
}

/// Review 60 F-8: an element of a list that its record's own format sends whole (a rotation by
/// its id, labelled 3, sent only by an older Sioul over a newer memory) is passed over by a
/// device at format 3, never written there, where it would fail the whole settings file's
/// write (« rotation: not a list »): the other change of the same exchange is written, and the
/// rotations stay as they are.
#[test]
fn an_element_of_a_list_its_own_format_sends_whole_is_never_written() {
    // Readers at 3 (a third device of 0.6.0 holds format 4 back: the direct path) and at 4
    // (the translation; review 95 R95-2).
    for reader in [3, SETTINGS_FORMAT] {
        let reads = [SETTINGS_FORMAT, SETTINGS_FORMAT, reader];
        let mut g = Group::new_reading(&format!("element-mislabelled-{reader}"), &reads);
        g.reach(&reads, reader);
        put_rotation(g.c(0), "r1", "school", false);
        g.round_reading(&reads);
        g.round_reading(&reads);
        for i in 0..2 {
            assert!(g.c(i).read("config/config.toml").contains("about = \"school\""), "reader {reader}, device {i}: the rotation");
        }
        let stranger = uuid::Uuid::new_v4().to_string();
        let clock = ((g.now + MINUTE) as u64) << 16;
        let change = |n: u64, k: &str, v: Option<&str>| super::tests::record_of(&g.key, &stranger, n, clock + n, &Change { k: k.into(), v: v.map(str::to_string), b: String::new(), build: String::new(), f: 3 });
        let language = toml_entries("language = \"fr\"\n", CONFIG_RULES.at(3)).unwrap().into_iter().find(|(entry, _)| entry == "language").unwrap().1;
        super::tests::append_to(&round_file(&g.folder, &stranger, 1), &(change(1, "config/config.toml#rotation\u{1f}\u{1e}r1", None) + &change(2, "config/config.toml#rotation\u{1f}\u{1e}r2", Some("id = \"r2\"\nabout = \"music\"\n")) + &change(3, "config/config.toml#language", Some(&language))));
        g.now += 2 * MINUTE;
        g.round_reading(&reads);
        g.round_reading(&reads);
        for i in 0..2 {
            let text = g.c(i).read("config/config.toml");
            assert_eq!(settings_named(g.c(i)), reader, "reader {reader}, device {i}");
            assert_eq!(language_of(&text).as_deref(), Some("fr"), "reader {reader}, device {i}: the other change written: {text}");
            assert!(text.contains("about = \"school\"") && !text.contains("music"), "reader {reader}, device {i}: the rotations as they were: {text}");
            assert!(Memory::read_all(&g.c(i).memory, &g.c(i).id).pending.keys().all(|key| !key.contains("rotation")), "reader {reader}, device {i}: nothing left failing to write");
        }
    }
}

/// Review 95 R95-2: `translate` relabels a whole list said in a format that divides it by
/// itself, whoever calls it: given an f = 3 `#topic` at a reader at 4, it hands back the
/// list's elements, never the whole list's entry to write whole.
#[test]
fn translate_relabels_a_mislabelled_whole_list_by_itself() {
    let base = scratch("translate-relabels");
    let c = Computer::new(&base, "a");
    c.write("config/config.toml", "[[topic]]\nid = \"bank\"\nname = \"Bank\"\n\n[[topic]]\nid = \"garden\"\nname = \"Garden\"\n");
    let all = stores(&Config::default(), &c.roots);
    let mut memory = Memory { format: 2, part_formats: BTreeMap::from([("settings".to_string(), SETTINGS_FORMAT)]), ..Memory::default() };
    let older = BTreeMap::from([(WHOLE_TOPICS.to_string(), (Some(whole_topics("[[topic]]\nid = \"bank\"\nname = \"Bank\"\n")), 100u64 << 16, "elsewhere".to_string(), 3u32))]);
    let (out, _) = translate(&all, &older, &mut memory, &BTreeMap::new(), &BTreeSet::new(), &BTreeMap::new());
    assert!(!out.iter().any(|(key, ..)| key == WHOLE_TOPICS), "never the whole list's entry: {out:?}");
    assert!(out.iter().all(|(key, ..)| key.starts_with(&format!("{WHOLE_TOPICS}\u{1f}\u{1e}"))), "its elements alone: {out:?}");
    assert!(out.iter().any(|(key, value, ..)| key.ends_with("bank") && value.is_some()), "the list's element set: {out:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// The language a settings text says.
fn language_of(text: &str) -> Option<String> {
    let table: toml::Table = text.parse().unwrap_or_default();
    table.get("language").and_then(toml::Value::as_str).map(str::to_string)
}

/// Review 60 R60-1, F-8: how a record's entry is read by its own format (`mislabelled`).
#[test]
fn a_record_s_own_format_says_how_its_entry_is_read() {
    let base = scratch("mislabelled-unit");
    let c = Computer::new(&base, "a");
    let all = stores(&Config::default(), &c.roots);
    let list = whole_topics("[[topic]]\nid = \"bank\"\nname = \"Bank\"\n");
    assert_eq!(mislabelled(&all, WHOLE_TOPICS, 2, Some(list.as_str())), None, "format 2 sends the topics whole: as labelled");
    assert_eq!(mislabelled(&all, WHOLE_TOPICS, 3, Some(list.as_str())), Some(Some(2)), "format 3 divides them: the whole list of format 2 it is");
    assert_eq!(mislabelled(&all, WHOLE_TOPICS, 3, None), Some(None), "never a whole list's take-out");
    assert_eq!(mislabelled(&all, WHOLE_TOPICS, 3, Some("v = \"a hand edit\"\n")), None, "a value that is no list: as before");
    assert_eq!(mislabelled(&all, "config/config.toml#topic\u{1f}\u{1e}bank", 3, None), None, "an element of a list its format divides");
    assert_eq!(mislabelled(&all, "config/config.toml#topic\u{1f}\u{1e}bank", 2, None), Some(None), "an element of a list format 2 sends whole");
    assert_eq!(mislabelled(&all, "config/config.toml#rotation\u{1f}\u{1e}r1", 3, None), Some(None), "a rotation by its id, labelled 3");
    assert_eq!(mislabelled(&all, "config/config.toml#language", 3, Some("v = \"fr\"\n")), None);
    assert_eq!(mislabelled(&all, "data/links.toml#link\u{1f}\u{1e}x", 1, None), None, "a list keyed from format 1");
    assert_eq!(mislabelled(&all, "files/notes/a.md", 3, None), None, "a file sealed apart");
    let _ = std::fs::remove_dir_all(&base);
}

/// Review 60 R60-6: a device that does not take the settings' next format (here one before
/// format 3) is named on the existing line (`formats().holders`: Older), with when it was last
/// heard of, while this device has not taken that format; once it reads it and both took it, no
/// device is named.
#[test]
fn formats_names_a_device_that_holds_the_settings_format_back() {
    let mut g = Group::new("formats-held", &[true, false]);
    g.round();
    g.round();
    let (desk, phone) = (g.c(0).id.clone(), g.c(1).id.clone());
    assert!(settings_named(g.c(0)) < SETTINGS_FORMAT, "held back");
    let said = formats(&g.folder, &g.key, &g.c(0).memory, &desk, g.now);
    assert_eq!(said.holders, vec![(phone.clone(), Holds::Older)], "the device holding it back, named");
    assert!(said.heard.contains_key(&phone), "with when it was last heard of");
    g.devices[1].1 = true;
    g.open();
    let said = formats(&g.folder, &g.key, &g.c(0).memory, &desk, g.now);
    assert!(said.holders.is_empty(), "no device holds it back: {:?}", said.holders);
}

// ---------------------------------------------------------------- the settings' format 4

/// The rotations' whole list's entry, and its take-out.
const WHOLE_ROTATIONS: &str = "config/config.toml#rotation";

/// The rotations in `c`'s settings, by id: what each is about.
fn rotations(c: &Computer) -> BTreeMap<String, String> {
    let table: toml::Table = c.read("config/config.toml").parse().unwrap_or_default();
    let field = |t: &toml::Value, name: &str| t.get(name).and_then(toml::Value::as_str).unwrap_or_default().to_string();
    table.get("rotation").and_then(toml::Value::as_array).map(|list| list.iter().map(|t| (field(t, "id"), field(t, "about"))).collect()).unwrap_or_default()
}

/// What each rotation of `c`'s settings is about, in order, ids or not.
fn abouts(c: &Computer) -> Vec<String> {
    let table: toml::Table = c.read("config/config.toml").parse().unwrap_or_default();
    let mut all: Vec<String> = table.get("rotation").and_then(toml::Value::as_array).map(|list| list.iter().map(|t| t.get("about").and_then(toml::Value::as_str).unwrap_or_default().to_string()).collect()).unwrap_or_default();
    all.sort();
    all
}

/// The rotation of `id` in `c`'s settings, whole.
fn rotation_table(c: &Computer, id: &str) -> Option<toml::Value> {
    let table: toml::Table = c.read("config/config.toml").parse().unwrap_or_default();
    table.get("rotation").and_then(toml::Value::as_array).and_then(|list| list.iter().find(|t| t.get("id").and_then(toml::Value::as_str) == Some(id)).cloned())
}

/// A rotation of `id` about `about` written on `c` as the custody planner's form writes it
/// (`sioul_core::rotation::save_in`: the entry of its id replaced, else added), or taken out.
fn put_rotation(c: &Computer, id: &str, about: &str, remove: bool) {
    put_rotation_for(c, id, about, sioul_core::rotation::MONTHS, remove);
}

/// `put_rotation`, laid `months` ahead.
fn put_rotation_for(c: &Computer, id: &str, about: &str, months: u32, remove: bool) {
    let rotation = sioul_core::rotation::Rotation { id: id.into(), about: about.into(), months, ..Default::default() };
    sioul_core::rotation::save_in(&c.path("config/config.toml"), &rotation, remove).unwrap();
}

fn about(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(id, about)| (id.to_string(), about.to_string())).collect()
}

/// `c`'s next exchange begins a full round, restating all it holds the last word on.
fn owe_full_round(c: &Computer) {
    let mut memory = Memory::load_all(&c.memory, &c.id);
    memory.owed = true;
    memory.save(&c.memory).unwrap();
}

/// An element added to the list at `list` (`for_you`, `agenda.availabilities`) of `c`'s
/// settings, the file written whole as a page writes it.
fn add_element(c: &Computer, list: &str, element: &str) {
    let mut table: toml::Table = c.read("config/config.toml").parse().unwrap();
    let element: toml::Table = element.parse().unwrap();
    let mut at = &mut table;
    let path: Vec<&str> = list.split('.').collect();
    for name in &path[..path.len() - 1] {
        at = at.entry(name.to_string()).or_insert_with(|| toml::Value::Table(toml::Table::new())).as_table_mut().unwrap();
    }
    let last = path[path.len() - 1].to_string();
    at.entry(last).or_insert_with(|| toml::Value::Array(Vec::new())).as_array_mut().unwrap().push(toml::Value::Table(element));
    c.write("config/config.toml", &toml::to_string(&table).unwrap());
}

/// How many records of the settings file every device of `g` wrote.
fn settings_records(g: &Group) -> usize {
    g.records().iter().filter(|change| change.k.starts_with("config/config.toml#")).count()
}

impl Group {
    /// Each device once, in order, as a Sioul that reads the settings in `reads[i]` at most
    /// (`exchange_reading`: `SETTINGS_FORMAT`, 3 for 0.6.0, 2 for 0.5.4).
    fn round_reading(&mut self, reads: &[u32]) {
        for (i, read) in reads.iter().enumerate() {
            exchange_reading(&self.devices[i].0, &self.folder, &self.key, self.now, *read);
            self.now += MINUTE;
        }
    }

    /// Rounds as `reads` says until every device names its settings in `format`.
    fn reach(&mut self, reads: &[u32], format: u32) {
        for _ in 0..8 {
            self.round_reading(reads);
            if (0..reads.len()).all(|i| settings_named(self.c(i)) == format) {
                return;
            }
        }
        panic!("the settings' format {format} never reached: {:?}", (0..reads.len()).map(|i| settings_named(self.c(i))).collect::<Vec<_>>());
    }
}

/// Review 41 R41-8: the chain goes one step further, format 4 keeps all that format 3
/// divides and divides the rotations by their own ids (kept apart: `by_own_ids`); 0.6.0's
/// rules (the test's) are format 3's; the whole list's entry is stale in format 4 only.
#[test]
fn settings_format_4_divides_the_rotations_by_their_ids() {
    for before in CONFIG_RULES_3.keyed {
        assert!(CONFIG_RULES_4.keyed.iter().any(|after| after.list == before.list && after.by == before.by && after.ids == before.ids && after.apart == before.apart && after.local == before.local && after.also == before.also), "{}: kept in format 4", before.list);
    }
    assert!(CONFIG_RULES_4.keyed.iter().any(|k| k.list == "rotation" && k.apart && !k.ids), "the rotations by their own ids, apart");
    assert_eq!((CONFIG_RULES_4.local, CONFIG_RULES_4.whole), (CONFIG_RULES_3.local, CONFIG_RULES_3.whole));
    let named = |rules: &Rules| rules.keyed.iter().map(|k| (k.list, k.by, k.ids, k.apart)).collect::<Vec<_>>();
    assert_eq!(named(&BEFORE_SETTINGS_4_3), named(&CONFIG_RULES_3), "0.6.0 reads format 3 as this Sioul does");
    assert_eq!(named(&BEFORE_SETTINGS_4_2), named(&CONFIG_RULES_2));
    assert!(BEFORE_SETTINGS_4.step(3).is_none() && CONFIG_RULES.step(3).is_some(), "0.6.0 never steps past format 3");
    assert_eq!((SETTINGS_FORMAT, part_format("settings")), (4, 4));
    let text = "[[topic]]\nid = \"bank\"\nname = \"Bank\"\n\n[[rotation]]\nid = \"r1\"\nabout = \"school\"\n\n[[rotation]]\nid = \"r2\"\nabout = \"music\"\n";
    let names = |format: u32| -> BTreeSet<String> { toml_entries(text, CONFIG_RULES.at(format)).unwrap().into_iter().map(|(e, _)| e).collect() };
    assert!(names(3).contains("rotation") && names(3).contains("topic\u{1f}\u{1e}bank"), "format 3: the rotations whole, {:?}", names(3));
    for entry in ["rotation\u{1f}\u{1e}r1", "rotation\u{1f}\u{1e}r2", "topic\u{1f}\u{1e}bank"] {
        assert!(names(4).contains(entry), "format 4: {entry:?} by its id, {:?}", names(4));
    }
    assert!(!names(4).contains("rotation"), "never whole in format 4: {:?}", names(4));
    // One rotation written into a file holding another keeps both, its pattern and holders whole.
    let full = "[[rotation]]\nid = \"r1\"\nabout = \"school\"\n\n[rotation.pattern]\nweeks = 2\nstart = \"2027-01-04\"\n\n[[rotation.holders]]\nname = \"A\"\n";
    let r1 = toml_entries(full, CONFIG_RULES.at(4)).unwrap().into_iter().find(|(entry, _)| entry == "rotation\u{1f}\u{1e}r1").expect("r1, one entry");
    let written = toml_write("[[rotation]]\nid = \"r2\"\nabout = \"music\"\n", CONFIG_RULES.at(4), &[(r1.0.as_str(), Some(r1.1.as_str()))], false).unwrap();
    let read: toml::Table = written.parse().unwrap();
    assert_eq!(read["rotation"].as_array().map(Vec::len), Some(2), "{written}");
    assert!(written.contains("weeks = 2") && written.contains("name = \"A\"") && written.contains("about = \"music\""), "both, whole: {written}");
    let base = scratch("format-4-stale");
    let c = Computer::new(&base, "a");
    let all = stores(&Config::default(), &c.roots);
    let at = |settings: u32| shaped_as(&all, 2, &BTreeMap::from([("settings".to_string(), settings)]));
    assert!(!stale_whole(&at(3), WHOLE_ROTATIONS) && stale_whole(&at(4), WHOLE_ROTATIONS), "the whole list's entry is stale in format 4 only");
    assert!(!stale_whole(&at(4), "config/config.toml#rotation\u{1f}\u{1e}r1"));
    let _ = std::fs::remove_dir_all(&base);
}

/// Review 41 R41-8 (case 3, 5): two devices of format 4 changing two rotations in the same
/// exchange keep both changes; a rotation taken out on one while the other changes another:
/// both hold; never a take-out of the whole list.
#[test]
fn two_format_4_devices_changing_two_rotations_at_once_keep_both() {
    let mut g = Group::new("format-4-concurrent", &[true, true]);
    g.open();
    put_rotation(g.c(0), "r1", "school", false);
    put_rotation(g.c(0), "r2", "music", false);
    g.round();
    g.round();
    for i in 0..2 {
        assert_eq!(rotations(g.c(i)), about(&[("r1", "school"), ("r2", "music")]), "device {i}: {}", g.c(i).read("config/config.toml"));
    }
    put_rotation(g.c(0), "r1", "school, then the gym", false);
    put_rotation(g.c(1), "r2", "music on Tuesdays", false);
    g.round();
    g.round();
    for i in 0..2 {
        assert_eq!(rotations(g.c(i)), about(&[("r1", "school, then the gym"), ("r2", "music on Tuesdays")]), "device {i}: both changes kept: {}", g.c(i).read("config/config.toml"));
    }
    put_rotation(g.c(0), "r1", "", true);
    put_rotation(g.c(1), "r2", "music on Thursdays", false);
    g.round();
    g.round();
    for i in 0..2 {
        assert_eq!(rotations(g.c(i)), about(&[("r2", "music on Thursdays")]), "device {i}: one out, one changed");
    }
    let records = g.records();
    assert!(records.iter().any(|change| change.k == format!("{WHOLE_ROTATIONS}\u{1f}\u{1e}r2") && change.f == SETTINGS_FORMAT && change.v.is_some()), "a rotation its own entry, in format 4");
    assert!(!records.iter().any(|change| change.k == WHOLE_ROTATIONS && change.v.is_none()), "never a take-out of the whole list");
}

/// Review 41 R41-8, review 60 (cases 1, 2): a device of 0.6.0 (it reads the settings' format 3
/// at most) holds format 4 back while it counts: both write format 3, the rotations whole, each
/// rotation made on either reaching the other; once it is updated both take format 4, nothing
/// lost, and each rotation travels as its own entry.
#[test]
fn the_settings_format_4_waits_for_a_0_6_0_device_then_opens() {
    let mut g = Group::new("format-4-gate", &[true, false]);
    g.reach(&[SETTINGS_FORMAT, 3], 3);
    put_rotation(g.c(0), "r1", "school", false);
    g.round_reading(&[SETTINGS_FORMAT, 3]);
    g.round_reading(&[SETTINGS_FORMAT, 3]);
    put_rotation(g.c(1), "r2", "music", false);
    g.round_reading(&[SETTINGS_FORMAT, 3]);
    g.round_reading(&[SETTINGS_FORMAT, 3]);
    for i in 0..2 {
        assert_eq!(rotations(g.c(i)), about(&[("r1", "school"), ("r2", "music")]), "device {i}: the list whole, both rotations: {}", g.c(i).read("config/config.toml"));
        assert_eq!(settings_named(g.c(i)), 3, "device {i}: still format 3");
    }
    let memory = Memory::read_all(&g.c(0).memory, &g.c(0).id);
    assert_eq!(part_holders(&g.folder, &g.key, &g.c(0).id, &memory, "settings", SETTINGS_FORMAT, g.now), vec![(g.c(1).id.clone(), Holds::Older)], "0.6.0 holds format 4 back");
    assert!(g.records().iter().all(|change| change.f <= 3), "nothing in format 4 while a device does not read it");
    g.reach(&[SETTINGS_FORMAT, SETTINGS_FORMAT], SETTINGS_FORMAT);
    for i in 0..2 {
        assert_eq!(rotations(g.c(i)), about(&[("r1", "school"), ("r2", "music")]), "device {i}: nothing lost at the switch");
        assert_eq!(written_part_formats(&g.c(i).memory, &g.c(i).id).get("settings"), Some(&SETTINGS_FORMAT), "device {i}: what the install's check reads");
    }
    put_rotation(g.c(0), "r1", "school, then the gym", false);
    put_rotation(g.c(1), "r2", "music on Tuesdays", false);
    g.round_reading(&[SETTINGS_FORMAT, SETTINGS_FORMAT]);
    g.round_reading(&[SETTINGS_FORMAT, SETTINGS_FORMAT]);
    for i in 0..2 {
        assert_eq!(rotations(g.c(i)), about(&[("r1", "school, then the gym"), ("r2", "music on Tuesdays")]), "device {i}: both changes kept once switched");
    }
    assert!(!g.records().iter().any(|change| change.k == WHOLE_ROTATIONS && change.v.is_none()), "never a take-out of the whole list");
}

/// Case 4: one rotation changed on two devices at once ends as the later version whole on both:
/// no field of the earlier version survives, nothing else touched.
#[test]
fn one_rotation_changed_on_two_devices_keeps_the_later_whole() {
    let mut g = Group::new("format-4-one-rotation", &[true, true]);
    g.open();
    put_rotation(g.c(0), "r1", "school", false);
    put_rotation(g.c(0), "r2", "music", false);
    g.round();
    g.round();
    // The first device changes what it is about, the second (later in the round) how far it is laid.
    put_rotation_for(g.c(0), "r1", "school, then the gym", sioul_core::rotation::MONTHS, false);
    put_rotation_for(g.c(1), "r1", "school", 6, false);
    g.round();
    g.round();
    let later = rotation_table(g.c(1), "r1").expect("r1");
    assert_eq!(later.get("about").and_then(toml::Value::as_str), Some("school"), "the later version: {later:?}");
    for i in 0..2 {
        assert_eq!(rotation_table(g.c(i), "r1"), Some(later.clone()), "device {i}: the later version whole, no field of the other");
        assert_eq!(rotations(g.c(i)).get("r2").map(String::as_str), Some("music"), "device {i}: the other rotation untouched");
    }
}

/// Cases 5, 6: a rotation taken out on one device and changed on the other at once ends the
/// same on both devices, whichever exchanges first: the later word (taken out, or changed).
#[test]
fn a_rotation_deleted_on_one_device_and_changed_on_the_other_ends_alike() {
    for first in [0, 1] {
        let mut g = Group::new(&format!("format-4-delete-change-{first}"), &[true, true]);
        g.open();
        put_rotation(g.c(0), "r1", "school", false);
        put_rotation(g.c(0), "r2", "music", false);
        g.round();
        g.round();
        put_rotation(g.c(0), "r1", "", true);
        put_rotation(g.c(1), "r1", "school, then the gym", false);
        // The device exchanging later has the later word.
        let second = 1 - first;
        for i in [first, second] {
            exchange_as(g.c(i), &g.folder, &g.key, g.now, true);
            g.now += MINUTE;
        }
        g.round();
        g.round();
        let expected = if second == 0 { about(&[("r2", "music")]) } else { about(&[("r1", "school, then the gym"), ("r2", "music")]) };
        for i in 0..2 {
            assert_eq!(rotations(g.c(i)), expected, "first {first}, device {i}: the later word: {}", g.c(i).read("config/config.toml"));
        }
    }
}

/// Case 7: a rotation changed on a device just before its step to format 4 goes out whole in
/// format 3 at the step's flush; the other device, already at 4 and changing another rotation
/// meanwhile, translates it against its floor: both changes kept on both.
#[test]
fn a_rotation_changed_just_before_the_step_reaches_the_other_device() {
    let mut g = Group::new("format-4-before-step", &[true, false]);
    g.reach(&[SETTINGS_FORMAT, 3], 3);
    put_rotation(g.c(0), "r1", "school", false);
    put_rotation(g.c(0), "r2", "music", false);
    g.round_reading(&[SETTINGS_FORMAT, 3]);
    g.round_reading(&[SETTINGS_FORMAT, 3]);
    // The second device updated: it takes format 4 first, the first still at 3.
    for _ in 0..4 {
        g.round_reading(&[SETTINGS_FORMAT, SETTINGS_FORMAT]);
        if settings_named(g.c(1)) == SETTINGS_FORMAT {
            break;
        }
    }
    assert_eq!((settings_named(g.c(0)), settings_named(g.c(1))), (3, SETTINGS_FORMAT), "the second device stepped first (the first exchanged before its entry said 4)");
    // At once: the second changes r1 in format 4, the first r2 just before its own step.
    put_rotation(g.c(1), "r1", "school, then the gym", false);
    put_rotation(g.c(0), "r2", "music on Tuesdays", false);
    for _ in 0..3 {
        g.round_reading(&[SETTINGS_FORMAT, SETTINGS_FORMAT]);
    }
    for i in 0..2 {
        assert_eq!(settings_named(g.c(i)), SETTINGS_FORMAT, "device {i}: format 4");
        assert_eq!(rotations(g.c(i)), about(&[("r1", "school, then the gym"), ("r2", "music on Tuesdays")]), "device {i}: both changes kept: {}", g.c(i).read("config/config.toml"));
    }
}

/// Review 60 R60-1 (case 12): the device that had the last word on the topics, the
/// availabilities and the times for you at the step 2→3 restates them, after the step 3→4
/// too, in format 2 alone, the last that sends them whole: the other device translates them
/// against its floor, and what it added since stays. The rotations' whole list is never
/// restated after the step 3→4 (F-5).
#[test]
fn a_whole_list_restated_after_the_second_part_step_takes_nothing_back() {
    let mut g = Group::new("format-4-restated", &[true, false]);
    let bank = add_topic(g.c(0), "Bank");
    let text = g.c(0).read("config/config.toml");
    g.c(0).write("config/config.toml", &format!("{text}\n[[agenda.availabilities]]\nid = \"a1\"\nname = \"Work\"\n\n[[for_you]]\nid = \"f1\"\nfrom = \"18:00\"\nto = \"19:00\"\n\n[[rotation]]\nid = \"r1\"\nabout = \"school\"\n"));
    g.round();
    g.round();
    assert_eq!((topics(g.c(1)), availabilities(g.c(1)), times_for_you(g.c(1))), (ids(&[bank.as_str()]), ids(&["a1"]), ids(&["f1"])), "the lists whole on both before the switch");
    g.devices[1].1 = true;
    g.open();
    let restated = Memory::read_all(&g.c(0).memory, &g.c(0).id).restated_wholes;
    for key in [WHOLE_TOPICS, "config/config.toml#agenda\u{1f}availabilities", "config/config.toml#for_you"] {
        assert!(restated.contains_key(key), "the first device had the last word on {key}: {:?}", restated.keys());
    }
    assert!(!restated.contains_key(WHOLE_ROTATIONS), "the rotations never restated (F-5)");
    // Since the step: one of each added on the second device.
    let garden = add_topic(g.c(1), "Garden");
    add_element(g.c(1), "agenda.availabilities", "id = \"a2\"\nname = \"Choir\"\n");
    add_element(g.c(1), "for_you", "id = \"f2\"\nfrom = \"07:00\"\nto = \"07:30\"\n");
    g.round();
    g.round();
    owe_full_round(g.c(0));
    g.round();
    g.round();
    for i in 0..2 {
        assert_eq!(topics(g.c(i)), ids(&[bank.as_str(), garden.as_str()]), "device {i}: nothing taken back: {}", g.c(i).read("config/config.toml"));
        assert_eq!(availabilities(g.c(i)), ids(&["a1", "a2"]), "device {i}");
        assert_eq!(times_for_you(g.c(i)), ids(&["f1", "f2"]), "device {i}");
    }
    let records = g.records();
    for key in [WHOLE_TOPICS, "config/config.toml#agenda\u{1f}availabilities", "config/config.toml#for_you"] {
        let said: Vec<u32> = records.iter().filter(|change| change.k == key).map(|change| change.f).collect();
        assert!(!said.is_empty() && said.iter().all(|f| *f == 2), "{key}: every whole record in format 2: {said:?}");
    }
    // The rotations' whole list went out at format 2 before the step (that round may be pruned
    // since, after the full round); restated after the step it would say 3 (`whole_format`).
    assert!(!records.iter().any(|change| change.k == WHOLE_ROTATIONS && change.f >= 3), "no whole rotations' list restated after the step (F-5)");
}

/// Review 60 R60-2 (case 10): a new device joining once the others write format 4 takes every
/// step in its first exchange (1→2→3→4 for the settings), reads every record before anything of
/// its own goes out, never sends a settings record of its own in format 3, and ends with the
/// others' rotations.
#[test]
fn a_device_joining_after_format_4_takes_it_in_its_first_exchange() {
    let mut g = Group::new("format-4-joining", &[true, true]);
    g.open();
    put_rotation(g.c(0), "r1", "school", false);
    g.round();
    g.round();
    let c = Computer::new(&g.base, "joining");
    c.write("config/config.toml", "language = \"en\"\n");
    exchange_as(&c, &g.folder, &g.key, g.now, true);
    g.now += MINUTE;
    assert_eq!(settings_named(&c), SETTINGS_FORMAT, "format 4 from its first exchange");
    g.devices.push((c, true));
    g.round();
    g.round();
    assert_eq!(rotations(g.c(2)), about(&[("r1", "school")]), "the others' rotations");
    let own: Vec<Change> = records_of(&g.folder, &g.key, &g.c(2).id).into_iter().filter(|change| change.k.starts_with("config/config.toml#")).collect();
    assert!(!own.is_empty() && own.iter().all(|change| change.f == SETTINGS_FORMAT), "its own language went out, in format 4 only: {own:?}");
}

/// A newcomer whose stale settings hold an older version of a rotation another device changed
/// in format 4: every device ends with that device's version (review 60 R60-2, with floors).
#[test]
fn a_device_joining_after_format_4_never_overwrites_a_rotation() {
    let mut g = Group::new("format-4-joining-stale", &[true, true]);
    g.open();
    put_rotation(g.c(0), "r1", "school", false);
    g.round();
    g.round();
    put_rotation(g.c(0), "r1", "school, then the gym", false);
    g.round();
    g.round();
    let c = Computer::new(&g.base, "joining");
    c.write("config/config.toml", "[[rotation]]\nid = \"r1\"\nabout = \"school\"\n");
    g.devices.push((c, true));
    for _ in 0..3 {
        g.round();
    }
    for i in 0..3 {
        assert_eq!(rotations(g.c(i)), about(&[("r1", "school, then the gym")]), "device {i}: the version changed in format 4: {}", g.c(i).read("config/config.toml"));
    }
}

/// Review 60 R60-3, F-5 (case 9): a 0.6.0 tablet, forgotten while the others took format 4,
/// comes back: it holds the settings, sends none of them and writes none of theirs; a full round
/// of another device during the hold restates no rotations' list over its file, where its own
/// change stays; updated, it steps 3→4, its change goes out and the rotation taken out
/// elsewhere meanwhile stays out, on every device; nothing is left held, and the next round
/// writes nothing of the settings.
#[test]
fn a_0_6_0_device_meeting_format_4_holds_the_settings_then_catches_up() {
    let reads = |tablet: u32| [SETTINGS_FORMAT, SETTINGS_FORMAT, tablet];
    let mut g = Group::new_reading("format-4-held", &reads(3));
    g.reach(&reads(3), 3);
    put_rotation(g.c(0), "r1", "school", false);
    put_rotation(g.c(0), "r2", "music", false);
    g.round_reading(&reads(3));
    g.round_reading(&reads(3));
    assert!((0..3).all(|i| rotations(g.c(i)) == about(&[("r1", "school"), ("r2", "music")])));
    // The tablet forgotten on both others: the gate opens without it.
    for i in 0..2 {
        forget_device(&g.folder, &g.key, &g.c(i).memory, &g.c(i).id, &g.c(2).id).unwrap();
    }
    // A rotation changed on the first device after the tablet went and before the step: the
    // whole list in format 3, the last word on it there (review 95 R95-5).
    put_rotation(g.c(0), "r1", "school, then the gym", false);
    for _ in 0..8 {
        for i in 0..2 {
            exchange_reading(g.c(i), &g.folder, &g.key, g.now, SETTINGS_FORMAT);
            g.now += MINUTE;
        }
        if settings_named(g.c(0)) == SETTINGS_FORMAT && settings_named(g.c(1)) == SETTINGS_FORMAT {
            break;
        }
    }
    assert_eq!((settings_named(g.c(0)), settings_named(g.c(1))), (SETTINGS_FORMAT, SETTINGS_FORMAT), "the gate opened without the forgotten tablet");
    assert_eq!(rotations(g.c(1)).get("r1").map(String::as_str), Some("school, then the gym"));
    // A rotation added after the step: its own entry, in format 4.
    put_rotation(g.c(0), "r3", "chess", false);
    g.round_reading(&[SETTINGS_FORMAT, SETTINGS_FORMAT]);
    // The tablet comes back as 0.6.0: it holds the settings.
    g.round_reading(&reads(3));
    assert!(holds(&g.c(2).memory, "settings"), "0.6.0 holds the settings once it meets format 4");
    let before = records_of(&g.folder, &g.key, &g.c(2).id).len();
    put_rotation(g.c(2), "r2", "music on Tuesdays", false);
    put_rotation(g.c(1), "r1", "", true);
    owe_full_round(g.c(0));
    g.round_reading(&reads(3));
    g.round_reading(&reads(3));
    let sent: Vec<Change> = records_of(&g.folder, &g.key, &g.c(2).id).into_iter().skip(before).filter(|change| change.k.starts_with("config/config.toml#")).collect();
    assert!(sent.is_empty(), "nothing of the settings sent while held: {sent:?}");
    // Its own change kept while held, over the other device's full round. (F-5 itself, no
    // rotations' list restated after the step, is pinned by
    // `a_whole_list_restated_after_the_second_part_step_takes_nothing_back`: here a restated
    // list would carry the clock of the format-3 record the tablet read on its return, and be
    // passed over there; review 95 R95-5.)
    assert_eq!(rotations(g.c(2)).get("r2").map(String::as_str), Some("music on Tuesdays"), "its own change kept while held: {}", g.c(2).read("config/config.toml"));
    assert_eq!(rotations(g.c(2)).get("r1").map(String::as_str), Some("school, then the gym"), "the change made before the step, read in format 3");
    assert!(!rotations(g.c(2)).contains_key("r3"), "nothing of format 4 written there while held");
    // Updated: it steps, its change goes out, the take-out made meanwhile stays.
    for _ in 0..4 {
        g.round_reading(&reads(SETTINGS_FORMAT));
    }
    assert!(!holds(&g.c(2).memory, "settings"), "no longer held once updated");
    for i in 0..3 {
        assert_eq!(rotations(g.c(i)), about(&[("r2", "music on Tuesdays"), ("r3", "chess")]), "device {i}: the tablet's change in, the take-out made meanwhile kept: {}", g.c(i).read("config/config.toml"));
    }
    assert!(Memory::load_all(&g.c(2).memory, &g.c(2).id).held.keys().all(|key| !key.starts_with("config/config.toml#")), "nothing held left");
    let quiet = settings_records(&g);
    g.round_reading(&reads(SETTINGS_FORMAT));
    assert_eq!(settings_records(&g), quiet, "the next round writes nothing of the settings");
}

/// Review 60 R60-5 (case 14): a hand-written list of rotations, two without an id and two
/// sharing one, reaches the other device whole before the gate opens and after, each
/// rotation an entry of its own once in format 4.
#[test]
fn rotations_without_ids_or_sharing_one_id_all_reach_every_device_in_format_4() {
    let mut g = Group::new("format-4-apart", &[true, false]);
    g.reach(&[SETTINGS_FORMAT, 3], 3);
    let hand = "[[rotation]]\nid = \"r1\"\nabout = \"school\"\n\n[[rotation]]\nabout = \"no id\"\n\n[[rotation]]\nabout = \"no id either\"\n\n[[rotation]]\nid = \"twin\"\nabout = \"first twin\"\n\n[[rotation]]\nid = \"twin\"\nabout = \"second twin\"\n";
    let text = g.c(0).read("config/config.toml");
    g.c(0).write("config/config.toml", &format!("{text}\n{hand}"));
    g.round_reading(&[SETTINGS_FORMAT, 3]);
    g.round_reading(&[SETTINGS_FORMAT, 3]);
    let all = |extra: &[&str]| -> Vec<String> {
        let mut out: Vec<String> = ["school", "no id", "no id either", "first twin", "second twin"].iter().chain(extra).map(|s| s.to_string()).collect();
        out.sort();
        out
    };
    assert_eq!(abouts(g.c(1)), all(&[]), "before the gate: the list whole");
    g.reach(&[SETTINGS_FORMAT, SETTINGS_FORMAT], SETTINGS_FORMAT);
    for i in 0..2 {
        assert_eq!(abouts(g.c(i)), all(&[]), "device {i}: nothing collapsed at the step");
    }
    // In format 4: one more without an id on one, one changed on the other, both kept.
    let text = g.c(0).read("config/config.toml");
    g.c(0).write("config/config.toml", &format!("{text}\n[[rotation]]\nabout = \"made by hand\"\n"));
    put_rotation(g.c(1), "r1", "school, then the gym", false);
    // Both run this Sioul now (`round` would run the second as 0.5.4, its flag from `Group::new`).
    g.round_reading(&[SETTINGS_FORMAT, SETTINGS_FORMAT]);
    g.round_reading(&[SETTINGS_FORMAT, SETTINGS_FORMAT]);
    for i in 0..2 {
        let mut expected = all(&["made by hand"]);
        expected.retain(|a| a != "school");
        expected.push("school, then the gym".into());
        expected.sort();
        assert_eq!(abouts(g.c(i)), expected, "device {i}: every rotation, each its own entry: {}", g.c(i).read("config/config.toml"));
    }
    let entries: BTreeSet<String> = Memory::read_all(&g.c(1).memory, &g.c(1).id).entries.iter().filter(|(key, known)| key.starts_with(&format!("{WHOLE_ROTATIONS}\u{1f}\u{1e}")) && !known.h.is_empty()).map(|(key, _)| key.clone()).collect();
    assert_eq!(entries.len(), 6, "six rotations, six entries: {entries:?}");
}

/// Review 60 R60-6 (case 1): a device of 0.6.0 holding format 4 back is named on the existing
/// line while this device writes format 3; once it reads 4 and both took it, no device is named.
#[test]
fn formats_names_a_0_6_0_device_that_holds_format_4_back() {
    let mut g = Group::new("formats-held-4", &[true, false]);
    g.reach(&[SETTINGS_FORMAT, 3], 3);
    let (desk, phone) = (g.c(0).id.clone(), g.c(1).id.clone());
    let said = formats(&g.folder, &g.key, &g.c(0).memory, &desk, g.now);
    assert_eq!(said.holders, vec![(phone.clone(), Holds::Older)], "0.6.0 named");
    g.reach(&[SETTINGS_FORMAT, SETTINGS_FORMAT], SETTINGS_FORMAT);
    let said = formats(&g.folder, &g.key, &g.c(0).memory, &desk, g.now);
    assert!(said.holders.is_empty(), "no device holds it back: {:?}", said.holders);
}

/// Review 60 R60-7, F-6 (case 8 from the other device's side): a device put back to 0.6.0 by
/// hand over its memory of format 4, which had the last word on the topics, the availabilities
/// and the times for you at the step 2→3, restates them as 3 (each precondition asserted), and
/// sends its rotations' element take-outs as 3; the device at 4 keeps the topic, the
/// availability and the time for you it added after the step, and takes nothing out.
#[test]
fn installing_0_6_0_back_over_format_4_takes_nothing_back_elsewhere() {
    let mut g = Group::new("format-4-put-back", &[true, false]);
    let bank = add_topic(g.c(0), "Bank");
    let text = g.c(0).read("config/config.toml");
    g.c(0).write("config/config.toml", &format!("{text}\n[[agenda.availabilities]]\nid = \"a1\"\nname = \"Work\"\n\n[[for_you]]\nid = \"f1\"\nfrom = \"18:00\"\nto = \"19:00\"\n"));
    g.round();
    g.round();
    g.devices[1].1 = true;
    g.open();
    put_rotation(g.c(0), "r1", "school", false);
    g.round();
    g.round();
    let restated = Memory::read_all(&g.c(0).memory, &g.c(0).id).restated_wholes;
    for key in [WHOLE_TOPICS, "config/config.toml#agenda\u{1f}availabilities", "config/config.toml#for_you"] {
        assert!(restated.contains_key(key), "the device put back had the last word on {key}");
    }
    // After the step to 4, the other device adds one of each.
    let garden = add_topic(g.c(1), "Garden");
    add_element(g.c(1), "agenda.availabilities", "id = \"a2\"\nname = \"Choir\"\n");
    add_element(g.c(1), "for_you", "id = \"f2\"\nfrom = \"07:00\"\nto = \"07:30\"\n");
    g.round();
    g.round();
    assert_eq!(topics(g.c(0)), ids(&[bank.as_str(), garden.as_str()]), "the put-back device held them first");
    let before = records_of(&g.folder, &g.key, &g.c(0).id).len();
    // Put back to 0.6.0 by hand: its settings written again, its full round forced.
    let text = g.c(0).read("config/config.toml");
    g.c(0).write("config/config.toml", &format!("{text}\n# put back\n"));
    owe_full_round(g.c(0));
    for _ in 0..3 {
        g.round_reading(&[3, SETTINGS_FORMAT]);
    }
    let sent: Vec<Change> = records_of(&g.folder, &g.key, &g.c(0).id).into_iter().skip(before).collect();
    let topics_sent: Vec<u32> = sent.iter().filter(|change| change.k == WHOLE_TOPICS).map(|change| change.f).collect();
    assert!(!topics_sent.is_empty() && topics_sent.iter().all(|f| *f == 3), "the put-back device restates the topics as 3 (precondition): {topics_sent:?}");
    assert_eq!(topics(g.c(1)), ids(&[bank.as_str(), garden.as_str()]), "nothing taken back, nothing taken out: {}", g.c(1).read("config/config.toml"));
    assert_eq!(availabilities(g.c(1)), ids(&["a1", "a2"]));
    assert_eq!(times_for_you(g.c(1)), ids(&["f1", "f2"]));
    assert_eq!(rotations(g.c(1)), about(&[("r1", "school")]), "the rotation kept: its element take-outs of format 3 passed over");
}

/// The format-3 test of three devices for the rotations: a 0.6.0 device that counts keeps
/// every device at format 3, the rotations whole; updated, all step to 4; no rotation is ever
/// lost, before, during and after.
#[test]
fn three_devices_of_formats_3_and_4_never_lose_a_rotation() {
    let mut g = Group::new("format-4-three", &[false, true, true]);
    let mut reads = vec![3, SETTINGS_FORMAT, SETTINGS_FORMAT];
    g.reach(&reads, 3);
    let mut settled: BTreeSet<String> = BTreeSet::new();
    let check = |g: &Group, settled: &BTreeSet<String>, when: &str| {
        for i in 0..3 {
            let held: BTreeSet<String> = rotations(g.c(i)).into_keys().collect();
            assert!(settled.is_subset(&held), "{when}: device {i} lost a rotation, {held:?} of {settled:?}: {}", g.c(i).read("config/config.toml"));
        }
    };
    for (i, id) in [(0, "r-a"), (1, "r-b"), (2, "r-c"), (0, "r-d")] {
        put_rotation(g.c(i), id, id, false);
        for _ in 0..2 {
            g.round_reading(&reads);
            check(&g, &settled, &format!("gate closed, {id} added on {i}"));
        }
        settled.insert(id.to_string());
        check(&g, &settled, &format!("gate closed, {id} travelled"));
        assert!((0..3).all(|i| settings_named(g.c(i)) == 3), "the gate stays at 3 while 0.6.0 counts");
    }
    assert!(g.records().iter().all(|change| change.f <= 3), "nothing in format 4 while the gate is closed");
    reads[0] = SETTINGS_FORMAT;
    for n in 0..8 {
        g.round_reading(&reads);
        check(&g, &settled, &format!("the gate opening, round {n}"));
        if (0..3).all(|i| settings_named(g.c(i)) == SETTINGS_FORMAT) {
            break;
        }
    }
    assert!((0..3).all(|i| settings_named(g.c(i)) == SETTINGS_FORMAT), "the three took format 4");
    for adds in [vec![(1, "r-e"), (2, "r-f")], vec![(0, "r-g"), (1, "r-h"), (2, "r-i")]] {
        for (i, id) in &adds {
            put_rotation(g.c(*i), id, id, false);
        }
        for _ in 0..2 {
            g.round_reading(&reads);
            check(&g, &settled, "rotations added at once");
        }
        settled.extend(adds.iter().map(|(_, id)| id.to_string()));
        check(&g, &settled, "rotations added at once, travelled");
    }
    assert_eq!(settled.len(), 9);
    assert!(!g.records().iter().any(|change| change.k == WHOLE_ROTATIONS && change.v.is_none()), "never a take-out of the whole list");
}

/// Review 95 R95-1, a known limit pinned (docs/database.md « Known limits »): a rotation
/// deleted while every device ran 0.6.0, whose settings' sharing notes no rotations' lists,
/// is known after the step to format 4 only from the old whole lists' records; format 4
/// restates no rotations' list (F-5). Once those records are gone, a device whose settings
/// part was off since brings it back on every device when it is switched on again. (A
/// rotation deleted once a device runs 0.6.1 is noted there and goes out as a take-out at
/// its step.) Should this change, this test says so.
#[test]
fn a_rotation_deleted_under_0_6_0_comes_back_from_a_settings_part_off_once_the_old_rounds_are_gone() {
    let as_0_6_0 = [3, 3, 3];
    let mut g = Group::new_reading("format-4-off-pruned", &as_0_6_0);
    g.reach(&as_0_6_0, 3);
    for (id, about) in [("r1", "school"), ("r2", "music"), ("r3", "swimming")] {
        put_rotation(g.c(0), id, about, false);
    }
    g.round_reading(&as_0_6_0);
    g.round_reading(&as_0_6_0);
    assert!((0..3).all(|i| rotations(g.c(i)).len() == 3), "the three rotations on every device");
    // The third device's settings off; the first takes r3 out, all still on 0.6.0.
    let off_as = |g: &mut Group, reads: u32| {
        for i in 0..3 {
            let c = g.c(i);
            if i == 2 {
                let mut stores = stores(&Config::default(), &c.roots);
                stores.retain(|s| s.part != "settings");
                says_formats(c, &g.folder, &g.key, ANSWERS_SHARED, reads);
                exchange(&Sharing { folder: &g.folder, computer: &c.id, key: &g.key, memory: &c.memory, files: true, hurry: None }, &stores, g.now).unwrap();
            } else {
                exchange_reading(c, &g.folder, &g.key, g.now, reads);
            }
            g.now += MINUTE;
        }
    };
    off_as(&mut g, 3);
    put_rotation(g.c(0), "r3", "", true);
    off_as(&mut g, 3);
    off_as(&mut g, 3);
    assert!(!rotations(g.c(1)).contains_key("r3") && rotations(g.c(2)).contains_key("r3"), "taken out under 0.6.0; the device whose settings are off still holds it");
    // Every device updated: the two that share the settings step to 4, the third's part off.
    for _ in 0..8 {
        off_as(&mut g, SETTINGS_FORMAT);
        if settings_named(g.c(0)) == SETTINGS_FORMAT && settings_named(g.c(1)) == SETTINGS_FORMAT {
            break;
        }
    }
    assert_eq!((settings_named(g.c(0)), settings_named(g.c(1))), (SETTINGS_FORMAT, SETTINGS_FORMAT));
    assert!(!g.records().iter().any(|change| change.k == format!("{WHOLE_ROTATIONS}\u{1f}\u{1e}r3") && change.v.is_none()), "no take-out of r3: 0.6.0 noted no rotations' list");
    // Full rounds, then every round before each device's latest gone: no record says r3 went.
    full_rounds_then_prune(&mut g, true);
    // Its settings on again.
    for _ in 0..3 {
        exchange_three(&mut g, false);
    }
    for i in 0..3 {
        assert!(rotations(g.c(i)).contains_key("r3"), "device {i}: the known limit, r3 back: {}", g.c(i).read("config/config.toml"));
        assert!(rotations(g.c(i)).contains_key("r1") && rotations(g.c(i)).contains_key("r2"), "device {i}: nothing else lost");
    }
}
