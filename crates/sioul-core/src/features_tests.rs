// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The one list of optional features: the always-on parts that have no key,
//! a feature never set read as on, "holds data" for each feature, the keys,
//! the dependency of Invoices on Clients, Health off never refused, a
//! feature seen with data kept on, the offers. Invented profiles only, each
//! in a folder of its own.

use super::*;

/// A profile of its own: its data, state and lists' folders, empty.
fn profile(name: &str) -> (PathBuf, Profile) {
    let root = std::env::temp_dir().join(format!("sioul-features-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let records = root.join("records");
    let profile = Profile { data: root.join("data"), state: root.join("state"), places: Some(crate::storage::Places::under(&records)), lost: false };
    for dir in [&profile.data, &profile.state, &records] {
        std::fs::create_dir_all(dir).unwrap();
    }
    (root, profile)
}

fn records(p: &Profile) -> PathBuf {
    p.places.as_ref().unwrap().records.clone()
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn config(text: &str) -> Config {
    toml::from_str(text).unwrap()
}

/// Each feature's data, invented: what makes it "held".
fn write_data(feature: Feature, p: &Profile) {
    let records = records(p);
    match feature {
        Feature::Clients => put(&records.join("sioul-clients.toml"), "[[client]]\nid = \"c1\"\nname = \"Example Ltd\"\n"),
        Feature::Supplies => put(&records.join("sioul-supplies.toml"), "[[supply]]\nid = \"flour\"\nname = \"Flour\"\n"),
        Feature::Time => put(&p.data.join("time/2026-11.toml"), "[[session]]\ntask = \"t1\"\nstart = 1789900000\nminutes = 25\nkind = \"typed\"\n"),
        Feature::Invoices => put(&p.data.join("invoices/drafts/d1.toml"), "number = \"\"\n"),
        Feature::Budgets => put(&records.join("sioul-budgets.toml"), "[[budget]]\nid = \"food\"\ntitle = \"Food\"\nperiod = \"month\"\n"),
        Feature::Papers => put(&records.join("sioul-papers.toml"), "[[paper]]\nid = \"passport\"\ntitle = \"Passport\"\n"),
        Feature::Letters => put(&records.join("letters/letters.toml"), "[[letter]]\nid = \"l1\"\nfile = \"2026/scan.pdf\"\n"),
        Feature::Health => put(&p.data.join("health.toml"), "[[medicine]]\nid = \"iron\"\nname = \"Iron\"\ndose = \"1 tablet\"\n\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n"),
        Feature::Ai => put(&records.join("sioul-projects.toml"), "[[project]]\nid = \"garden\"\ntitle = \"Garden\"\nai = true\n"),
    }
}

/// Mail, the Agenda, Tasks, Projects and Contacts are forced on, Notes,
/// Sites and Bookmarks always on (the owner's decision 4 of 22 December 2026): none
/// is in the list, none parses as a feature, a key or an offer naming one is
/// never read, and each is shown whatever the file says.
#[test]
fn the_backbone_has_no_key_no_offer_and_no_switch() {
    for id in ALWAYS_ON {
        assert_eq!(Feature::parse(id), None, "{id} is no feature");
        assert!(!LIST.iter().any(|e| e.id == id), "{id} has no entry");
    }
    let c = config("[features]\nmail = false\nagenda = false\ntasks = false\nprojects = false\ncontacts = false\nnotes = false\nsites = false\nbookmarks = false\n\n[offers]\nmail = 2026-11-01\nbookmarks = 2026-11-01\n");
    let f = Features::read(&c);
    for id in ALWAYS_ON {
        assert!(f.shows(id), "{id}");
    }
    assert!(offers_made(&c).is_empty(), "no offer of the backbone is ever read");
    let json = f.json(&Translator::new("en"));
    let ids: Vec<&str> = json["features"].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["clients", "supplies", "time", "invoices", "budgets", "papers", "letters", "health", "ai"]);
    let rows: Vec<bool> = json["features"].as_array().unwrap().iter().map(|e| e["row"].as_bool().unwrap()).collect();
    assert_eq!(rows, [true, true, true, true, true, true, true, true, false], "AI agents' switch is Settings ▸ AI agents' own");
}

/// What Sioul reads (`Features::read`): a feature never set is on, whatever
/// its data (nothing hidden that the person did not turn off); a key false is
/// off; a key that is no yes or no is no key; what a feature on needs is on.
/// No file is read: a broken file of a feature changes nothing.
#[test]
fn a_feature_never_set_reads_on_and_the_keys_alone_decide() {
    let none = Features::read(&Config::default());
    for feature in Feature::ALL {
        assert_eq!(none.why(feature), Why::Unset, "{feature:?}");
        assert!(none.on(feature));
    }
    let c = config("[features]\nbudgets = false\npapers = \"no\"\nhealth = false\n");
    let f = Features::read(&c);
    assert!(!f.on(Feature::Budgets) && !f.on(Feature::Health));
    assert_eq!(f.why(Feature::Papers), Why::Unset, "a value that is no yes or no is no key");
    let c = config("[features]\nclients = false\ninvoices = true\n");
    assert_eq!(Features::read(&c).why(Feature::Clients), Why::Needed(Feature::Invoices), "Invoices needs Clients");
    let c = config("[features]\nclients = false\n");
    assert_eq!(Features::read(&c).why(Feature::Invoices), Why::Unset, "Invoices never set stays on, and brings Clients");
    assert_eq!(Features::read(&c).why(Feature::Clients), Why::Needed(Feature::Invoices));
}

/// Each feature, as its data says (`Features::at`, what `keep_seen` and the
/// offers read): off on an empty profile, held once its data is there, off
/// by the key false, on by the key true without data.
#[test]
fn each_feature_is_held_where_its_data_is() {
    for feature in Feature::ALL {
        let (root, p) = profile(&format!("held-{}", feature.id()));
        let none = Config::default();
        assert!(!held(feature, &none, &p), "{feature:?} on an empty profile");
        assert_eq!(Features::at(&none, &p).why(feature), Why::Off, "{feature:?}");
        write_data(feature, &p);
        assert!(held(feature, &none, &p), "{feature:?} holds data");
        assert_eq!(Features::at(&none, &p).why(feature), Why::Held, "{feature:?}");
        let off = config(&format!("[features]\n{} = false\n", feature.id()));
        assert_eq!(Features::at(&off, &p).why(feature), Why::Off, "the key wins over the data, Health too: {feature:?}");
        let _ = std::fs::remove_dir_all(root);
    }
}

/// The finer points of "holds data": the timer's sessions on a task are the
/// base's; a session given to a project or billed is the Time page's.
/// Health's nights are the frame's; a health file that does not read counts.
/// The issuer of invoices, the letters' scans folder and the clients'
/// templates count. A person or an agent's log is AI agents' data.
#[test]
fn what_counts_as_a_features_data() {
    let (root, p) = profile("finer");
    let none = Config::default();
    put(&p.data.join("time/2027-01.toml"), "[[session]]\ntask = \"t1\"\nstart = 1800000000\nminutes = 25\nkind = \"measured\"\n");
    assert!(!held(Feature::Time, &none, &p), "the timer on a task is Tasks'");
    put(&p.data.join("time/2027-01.toml"), "[[session]]\ntask = \"t1\"\nstart = 1800000000\nminutes = 25\nkind = \"measured\"\n\n[[session]]\nproject = \"garden\"\nstart = 1800003600\nminutes = 40\n");
    assert!(held(Feature::Time, &none, &p), "time given to a project");

    put(&p.data.join("health.toml"), "[needs]\nmeals_on = true\n");
    assert!(!held(Feature::Health, &none, &p), "the nights and meals are the frame's");
    put(&p.data.join("health.toml"), "[[medicine]\nbroken");
    assert!(held(Feature::Health, &none, &p), "a file that does not read counts");

    assert!(held(Feature::Invoices, &config("[invoice]\nname = \"Jane Example\"\n"), &p), "an issuer named");
    assert!(held(Feature::Letters, &config("[letters]\ninbox = \"~/Scans\"\n"), &p), "a folder for scans chosen");
    assert!(held(Feature::Clients, &config("[clients]\nword = \"patients\"\n"), &p), "the clients' templates set");
    assert!(!held(Feature::Clients, &none, &p) && !held(Feature::Letters, &none, &p));

    assert!(!held(Feature::Ai, &none, &p));
    put(&p.data.join("persons.toml"), "[person.lea]\nname = \"Léa\"\nagents = true\n");
    assert!(held(Feature::Ai, &none, &p), "a person opened to agents");
    std::fs::remove_file(p.data.join("persons.toml")).unwrap();
    put(&p.state.join("mcp/2026-11.jsonl"), "{\"at\":\"2026-11-02T10:00:30+01:00\",\"client\":\"x\",\"error\":\"refused\",\"given\":[],\"tool\":\"now\"}\n");
    assert!(!held(Feature::Ai, &none, &p), "a call that failed: no agent answered");
    put(&p.state.join("mcp/2026-11.jsonl"), "{\"at\":\"2026-11-02T10:01:00+01:00\",\"client\":\"x\",\"tool\":\"now\",\"arguments\":{},\"error\":null,\"given\":[],\"characters\":12}\n");
    assert!(held(Feature::Ai, &none, &p), "an agent answered on this device before");

    put(&records(&p).join("sioul-contracts.toml"), "[[contract]]\nid = \"flat\"\ntitle = \"Flat\"\n");
    assert!(held(Feature::Budgets, &none, &p), "a contract is Budgets'");
    let nowhere = Profile { places: None, ..p.clone() };
    assert!(!held(Feature::Budgets, &none, &nowhere), "no lists anywhere: nothing of theirs");
    let lost = Profile { places: None, lost: true, ..p.clone() };
    for feature in [Feature::Clients, Feature::Supplies, Feature::Budgets, Feature::Papers, Feature::Letters] {
        assert!(held(feature, &none, &lost), "{feature:?}: never taken for unused on a guess");
    }
    let _ = std::fs::remove_dir_all(root);
}

/// A file that reads and holds nothing is no data.
#[test]
fn what_reads_and_holds_nothing_is_no_data() {
    let (root, p) = profile("nothing");
    let records = records(&p);
    let none = Config::default();
    put(&records.join("sioul-clients.toml"), "# no client\n");
    put(&records.join("sioul-supplies.toml"), "# no supply\n");
    put(&records.join("sioul-papers.toml"), "# no paper\n");
    put(&records.join("letters/letters.toml"), "# no letter\n");
    put(&records.join("sioul-contracts.toml"), "# no contract\n");
    std::fs::create_dir_all(p.data.join("invoices/drafts")).unwrap();
    for feature in [Feature::Clients, Feature::Supplies, Feature::Papers, Feature::Letters, Feature::Budgets, Feature::Invoices] {
        assert!(!held(feature, &none, &p), "{feature:?}");
    }
    let _ = std::fs::remove_dir_all(root);
}

/// Invoices needs Clients: on, it writes both keys; Clients off takes
/// Invoices with it when it was on. Undo puts each key back as it was, an
/// absent one taken out. Comments and the rest of the file stay.
#[test]
fn invoices_bring_clients_and_clients_take_invoices() {
    let (root, _) = profile("needs");
    let path = root.join("config.toml");
    put(&path, "# mine\nlanguage = \"fr\"\n");
    let keys = set(&path, Feature::Invoices, true).unwrap();
    assert_eq!(keys, [(Feature::Invoices, true), (Feature::Clients, true)]);
    let tr = Translator::new("en");
    assert_eq!(said(&tr, &keys), tr.text("feature-invoices-on-with-clients", None));
    let c = Config::load(&path).unwrap();
    assert_eq!((key(&c, Feature::Invoices), key(&c, Feature::Clients)), (Some(true), Some(true)));
    let before_off = before(&c, &[(Feature::Clients, false), (Feature::Invoices, false)]);
    let keys = set(&path, Feature::Clients, false).unwrap();
    assert_eq!(keys, [(Feature::Clients, false), (Feature::Invoices, false)]);
    assert_eq!(said(&tr, &keys), tr.text("feature-clients-off-with-invoices", None));
    restore(&path, &before_off).unwrap();
    let c = Config::load(&path).unwrap();
    assert_eq!((key(&c, Feature::Invoices), key(&c, Feature::Clients)), (Some(true), Some(true)), "Undo");
    restore(&path, &[(Feature::Invoices, None), (Feature::Clients, None)]).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("# mine\nlanguage = \"fr\"") && !text.contains("invoices ="), "{text}");
    let _ = std::fs::remove_dir_all(root);
}

/// Health off is never refused, even while a medicine reminds (the owner's decision
/// 1 of 22 December 2026): the switch says that its doses will no longer be
/// reminded; the health file is untouched.
#[test]
fn health_off_wins_and_says_so() {
    let (root, p) = profile("health-off");
    write_data(Feature::Health, &p);
    let health = std::fs::read_to_string(p.data.join("health.toml")).unwrap();
    let path = root.join("config.toml");
    put(&path, "");
    let keys = set(&path, Feature::Health, false).unwrap();
    assert_eq!(keys, [(Feature::Health, false)]);
    let tr = Translator::new("fr");
    assert_eq!(said(&tr, &keys), tr.text("feature-health-off", None));
    assert!(!Features::read(&Config::load(&path).unwrap()).on(Feature::Health));
    assert_eq!(std::fs::read_to_string(p.data.join("health.toml")).unwrap(), health, "nothing of Health written");
    let _ = std::fs::remove_dir_all(root);
}

/// Review 16 R16-4: nothing writes a feature's key at a start (`keep_seen` is gone): a device's
/// first start could undo a switch made on another device before they exchanged.
#[test]
fn no_key_is_written_at_a_start() {
    let source = include_str!("features.rs");
    assert!(!source.contains("pub fn keep_seen("), "keep_seen is gone");
}

/// An offer (the owner's decision 8 of 22 December 2026): only of a feature switched
/// off that may be offered (never Health, Supplies, Letters, AI agents), once more data came
/// while it was off than it held at the switch (review 16 R16-3: never for what was there,
/// never in the run of the switch), once per feature on any device, at most one a week.
/// Recorded once, with its first day.
#[test]
fn an_offer_comes_once_a_week_at_most() {
    let (root, p) = profile("offers");
    let day = |s: &str| -> jiff::civil::Date { s.parse().unwrap() };
    write_data(Feature::Budgets, &p);
    write_data(Feature::Papers, &p);
    write_data(Feature::Health, &p);
    write_data(Feature::Ai, &p);
    assert_eq!(offer_due(&Config::default(), &p, day("2026-12-22")), None, "never set: on, nothing to offer");
    let path = root.join("config.toml");
    put(&path, "");
    for f in [Feature::Budgets, Feature::Papers, Feature::Health, Feature::Time, Feature::Ai] {
        set_with(&path, f, false, &p).unwrap();
    }
    let c = Config::load(&path).unwrap();
    assert_eq!((held_at_off(&c, Feature::Budgets), held_at_off(&c, Feature::Papers), held_at_off(&c, Feature::Time)), (Some(1), Some(1), Some(0)), "how much each held, noted");
    assert_eq!((held_at_off(&c, Feature::Health), held_at_off(&c, Feature::Ai)), (None, None), "never offered: nothing noted");
    assert_eq!(offer_due(&c, &p, day("2026-12-22")), None, "switched off with its data: never offered for it");
    // More came while off (an agent, another device): offered.
    put(&records(&p).join("sioul-budgets.toml"), "[[budget]]\nid = \"food\"\ntitle = \"Food\"\nperiod = \"month\"\n\n[[budget]]\nid = \"rent\"\ntitle = \"Rent\"\nperiod = \"month\"\n");
    put(&records(&p).join("sioul-papers.toml"), "[[paper]]\nid = \"passport\"\ntitle = \"Passport\"\n\n[[paper]]\nid = \"card\"\ntitle = \"Card\"\n");
    assert_eq!(offer_due(&c, &p, day("2026-12-22")), Some(Feature::Budgets));
    // Switched off by an older Sioul (nothing noted): never offered.
    assert_eq!(offer_due(&config("[features]\nbudgets = false\n"), &p, day("2026-12-22")), None);
    offer(&path, Feature::Budgets, day("2026-12-22")).unwrap();
    offer(&path, Feature::Budgets, day("2026-12-25")).unwrap();
    let c = Config::load(&path).unwrap();
    assert_eq!(offers_made(&c), [(Feature::Budgets, day("2026-12-22"))], "its first day kept; the held counts are no offers");
    assert_eq!(offer_due(&c, &p, day("2026-12-28")), None, "a week between two offers");
    assert_eq!(offer_due(&c, &p, day("2026-12-29")), Some(Feature::Papers), "then the next, never Budgets again");
    offer(&path, Feature::Papers, day("2026-12-29")).unwrap();
    assert_eq!(offer_due(&Config::load(&path).unwrap(), &p, day("2027-03-01")), None, "never Health, never AI agents");
    assert!(offer(&path, Feature::Health, day("2026-12-29")).is_err() && offer(&path, Feature::Letters, day("2026-12-29")).is_err() && offer(&path, Feature::Ai, day("2026-12-29")).is_err());
    let _ = std::fs::remove_dir_all(root);
}

/// The window's contract fails open: with every key false, what it hides is
/// the optional features' parts alone; never the Health page (its meals and
/// nights are the frame's, the owner's decision 2), never AI agents' tab; all on, it
/// hides nothing.
#[test]
fn the_window_hides_only_what_is_listed() {
    let tr = Translator::new("en");
    let all = Features::all_on().json(&tr);
    for part in ["places", "kinds", "views", "sections", "parts"] {
        assert!(all["hidden"][part].as_array().unwrap().is_empty(), "{part}");
    }
    let none = Features::only(&[]).json(&tr);
    let hidden = |part: &str| -> Vec<String> { none["hidden"][part].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect() };
    assert_eq!(hidden("places"), ["ui-clients", "ui-supplies", "ui-time", "ui-budgets", "ui-papers", "ui-letters"]);
    assert_eq!(hidden("sections"), ["invoices"]);
    assert_eq!(hidden("parts"), ["clients", "invoices", "medicines"]);
    for never in ["ui-health", "ui-porch", "ui-projects", "ui-mail", "ui-agenda", "ui-tasks", "ui-contacts", "ui-notes", "ui-sites", "ui-bookmarks"] {
        assert!(!hidden("places").iter().any(|p| p == never), "{never}");
    }
    assert!(!hidden("sections").iter().any(|s| s == "ai"));
    assert!(hidden("kinds").iter().all(|k| !["mail", "task", "event", "contact", "note", "bookmark", "project"].contains(&k.as_str())));
}

/// Each part belongs to one feature at most: a tool, a view, a tab, a
/// words' line, a rules' type, a place, a kind.
#[test]
fn each_part_belongs_to_one_feature() {
    let parts: [fn(&Entry) -> &'static [&'static str]; 7] = [|e| e.tools, |e| e.views, |e| e.sections, |e| e.words, |e| e.places, |e| e.kinds, |e| e.parts];
    for part in parts {
        let mut seen: Vec<&str> = Vec::new();
        for entry in &LIST {
            for id in part(entry) {
                assert!(!seen.contains(id), "{id} said twice");
                seen.push(id);
            }
        }
    }
    assert_eq!(of_tool("movements"), Some(Feature::Budgets));
    assert_eq!(of_tool("now"), None);
    assert_eq!(of_address("sioul:paper/passport"), Some(Feature::Papers));
    assert_eq!(of_address("sioul:task/t1"), None);
    assert_eq!(of_address("mid:x@example.org"), None);
    let f = Features::only(&[Feature::Papers]);
    assert!(f.gives("sioul:paper/p") && !f.gives("sioul:movement/m") && f.gives("sioul:note/n"));
    assert!(f.answers("papers") && !f.answers("movements") && f.answers("now"));
    assert!(f.runs_type("paper") && !f.runs_type("movement") && f.runs_type("task"));
}

/// `[features]` and `[offers]` that are not tables read as empty: the
/// configuration still loads, nothing is hidden on a misreading.
#[test]
fn a_features_table_of_another_shape_reads_as_none() {
    let c = config("language = \"en\"\nfeatures = \"all\"\noffers = 3\n");
    assert!(c.features.is_empty() && c.offers.is_empty());
    assert_eq!(c.language.as_deref(), Some("en"));
    assert!(Features::read(&c).on(Feature::Budgets));
}

/// The rules' types say the feature they belong to, as the one list says.
#[test]
fn the_rules_types_say_their_feature() {
    for decl in crate::wiring::declare::TYPES {
        let listed = Feature::of_type(decl.id).map(Feature::id);
        assert_eq!(decl.feature, listed, "{}", decl.id);
    }
    for entry in &LIST {
        for id in entry.types {
            let declared = crate::wiring::declare::TYPES.iter().any(|d| d.id == *id);
            assert!(declared || ["client", "medicine"].contains(id), "{id} of {} is no rule type", entry.id);
        }
    }
}

/// Review 16 R16-5: an external invoice is Budgets', a dose Health's: left out of `find` and
/// `links` with their feature off.
#[test]
fn every_address_of_an_off_feature_is_known() {
    assert_eq!(of_address(&format!("{}x", crate::invoice::external::ADDRESS)), Some(Feature::Budgets));
    assert_eq!(of_address(&format!("{}x", crate::invoice::filed::ADDRESS)), Some(Feature::Budgets));
    assert_eq!(of_address("sioul:dose/m%4012"), Some(Feature::Health));
    assert_eq!(of_address("sioul:task/t"), None);
}
