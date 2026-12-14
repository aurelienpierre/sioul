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
    // The topics' list travels whole: two devices adding a topic each in the same exchange keep the later list.
    row("topic", How::Whole, "[[topic]]\nid = \"bank\"\nname = \"Bank\"\narea = \"admin\"\n"),
    row("topics_day_one", How::Entry, "topics_day_one = \"2026-10-05\"\n"),
    // Tags' looks: each icon and each colour an entry of its own (docs/looks.md).
    row("looks", How::Entry, "[looks.category.admin]\nicon = \"document-sign\"\ncolour = \"#27ae60\"\n\n[looks.topic.bank]\nicon = \"view-bank\"\n"),
    row("theme", How::Entry, "theme = \"dark\"\n"),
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
    row("planning", How::Entry, "[planning]\nwindow_days = 7\n"),
    row("agenda", How::Entry, "[agenda]\nday_start = 8\n\n[agenda.calendars.\"cloud/family\"]\narea = \"leisure\"\n"),
    own("agenda.time_zone", "[agenda]\ntime_zone = \"Asia/Tokyo\"\n", "[agenda]\ntime_zone = \"Europe/Paris\"\n"),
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
    row("mcp", How::Entry, "[mcp]\nspam = true\n"),
    row("extensions", How::Entry, "[extensions.calendars]\n\"planity/x\" = \"cloud/planity\"\n"),
    own("extensions.manifest", "[extensions]\nmanifest = \"/desk/manifest.toml\"\n", "[extensions]\nmanifest = \"/phone/manifest.toml\"\n"),
    row("clients", How::Entry, "[clients]\nprotect = true\n"),
    row("account", How::Element, "[[account]]\nid = \"perso\"\nkind = \"imap\"\naddress = \"me@example.org\"\n"),
    own("account[].maildir", "[[account]]\nid = \"perso\"\nmaildir = \"/desk/mail\"\n", "[[account]]\nid = \"perso\"\nmaildir = \"/phone/mail\"\n"),
    own("account[].history_weeks", "[[account]]\nid = \"perso\"\nhistory_weeks = 4\n", "[[account]]\nid = \"perso\"\nhistory_weeks = 12\n"),
    row("site", How::Element, "[[site]]\nid = \"s1\"\nname = \"Bank\"\nurl = \"https://bank.example.org\"\n"),
    row("site_order", How::Whole, "site_order = [\"s1\"]\n"),
    row("window", How::Whole, "[[window]]\nday = \"mon\"\nstart = \"09:00\"\nend = \"10:00\"\n"),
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
    row("format", How::Entry, "format = 4\n"),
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
        e.answers = answers;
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

/// A list that travels whole (`How::Whole`, the topics among them): changed
/// on both devices in the same exchange, the later list wins on both, the
/// other's change lost. Said here so that it is known, never assumed merged
/// (the audit's item: the topics' list by its ids needs a new format).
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
    store("data/time/running.toml", "time", Check::File),
    store(OWN_TIME, "time", Check::Key),
    store(MEETING_LINES, "time", Check::Key),
    store("data/time/", "time", Check::Key),
    store("data/reviews/", "time", Check::Key),
    store("data/drafts/", "drafts", Check::Test("two_computers_agree")),
    store("data/invoices/", "drafts", Check::File),
    store("data/pgp/others/", "senders", Check::File),
    store("data/pgp/cards/", "settings", Check::Test("an_older_sioul_keeps_your_security_keys_waiting")),
    store("data/calendars/local/", "lists", Check::Test("a_local_list_renamed_or_removed_reaches_every_device_and_stays_removed")),
    store("data/contacts/local/", "lists", Check::File),
    store("state/porch.toml", "settings", Check::Key),
    store(APART, "settings", Check::Key),
    store(UNSUBSCRIBED, "settings", Check::Key),
    store(SET_ASIDE, "settings", Check::Key),
    store(NOTICES, "settings", Check::Test("the_notices_words_wait_for_a_device_that_has_their_store")),
    store("state/money.toml", "settings", Check::Key),
    store("state/do-not-disturb.toml", "settings", Check::Test("do_not_disturb_travels_each_device_its_table_and_the_list_a_person_at_a_time")),
    store("state/today.toml", "time", Check::Key),
    store("state/quiet.toml", "time", Check::Key),
    store("state/stopped.toml", "time", Check::Key),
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
        let path = place(&on_a, *row);
        let text = if matches!(row.check, Check::Line) { format!("alpha-{n}@example.org\n") } else { format!("sync_harness = \"alpha-{n}\"\n") };
        // Dated a minute back, as a list settles before it is read.
        super::lists_tests::put(&path, &text);
    }
    exchange_all(&mut pair);
    exchange_all(&mut pair);
    let on_b = stores_of_device(&pair.b, &notes_b);
    let mut missing = Vec::new();
    for (n, row) in &checked {
        let text = std::fs::read_to_string(place(&on_b, *row)).unwrap_or_default();
        if !text.contains(&format!("alpha-{n}")) {
            missing.push(row.name);
        }
    }
    assert!(missing.is_empty(), "stores whose sample did not reach B: {missing:?}");
}

// ---------------------------------------------------------------- what the audit fixed

/// `config.toml`'s rules as a Sioul before `[calls]` became each device's
/// own read them (0.5.1 and before): `[calls]` travelled.
const BEFORE_CALLS: &[&str] = &["case_store", "known_senders", "blocked_senders", "reading", "history_weeks", "letters.inbox", "letters.folder", "papers.folder", "dnd.background", "dnd.code_fetch", "agenda.time_zone", "spam.train_here", "spam.train_network", "device_kind", "extensions.manifest", "plain.carry", "plain.account"];
static OLDER_SETTINGS_2: Rules = Rules {
    keyed: &[
        Keyed { list: "account", by: &["id"], local: &["maildir", "history_weeks"], also: &[], ids: false },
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
static OLDER_SETTINGS: Rules = Rules { keyed: &[Keyed { list: "account", by: &["id"], local: &["maildir", "history_weeks"], also: &[], ids: false }], whole: &[], local: BEFORE_CALLS, next: Some(&OLDER_SETTINGS_2) };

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
