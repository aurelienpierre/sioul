// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The one list of optional features: the always-on parts that have no key,
//! "holds data" for each feature, the person's keys, the dependency of
//! Invoices on Clients, the offers. Invented profiles only, each in a
//! folder of its own.

use super::*;

/// A profile of its own: its data, state and lists' folders, empty.
fn profile(name: &str) -> (PathBuf, Profile) {
    let root = std::env::temp_dir().join(format!("sioul-features-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let profile = Profile { data: root.join("data"), state: root.join("state"), records: Some(root.join("records")), lost: false };
    for dir in [&profile.data, &profile.state, profile.records.as_ref().unwrap()] {
        std::fs::create_dir_all(dir).unwrap();
    }
    (root, profile)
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
    let records = p.records.as_deref().unwrap();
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

/// Mail, the Agenda, Tasks, Projects and Contacts are forced on (the owner's word of
/// 24 November 2026, 21:15), Notes and Sites always on: none is in the list,
/// none parses as a feature, a key or an offer naming one is never read, and
/// each is shown whatever the file says.
#[test]
fn the_backbone_has_no_key_no_offer_and_no_switch() {
    let (root, p) = profile("backbone");
    for id in ALWAYS_ON {
        assert_eq!(Feature::parse(id), None, "{id} is no feature");
        assert!(!LIST.iter().any(|e| e.id == id), "{id} has no entry");
    }
    for id in ["mail", "agenda", "tasks", "projects", "contacts"] {
        assert!(ALWAYS_ON.contains(&id), "{id} forced on");
    }
    let c = config("[features]\nmail = false\nagenda = false\ntasks = false\nprojects = false\ncontacts = false\nnotes = false\nsites = false\n\n[offers]\nmail = 2026-11-01\nagenda = 2026-11-01\ntasks = 2026-11-01\nprojects = 2026-11-01\ncontacts = 2026-11-01\nnotes = 2026-11-01\nsites = 2026-11-01\n");
    let f = Features::at(&c, &p);
    assert_eq!(f.shown(), ALWAYS_ON.to_vec(), "every backbone part shown, nothing else on an empty profile");
    for id in ALWAYS_ON {
        assert!(f.shows(id), "{id}");
    }
    assert!(offers_made(&c).is_empty(), "no offer of the backbone is ever read");
    // The window's list holds the nine optional features alone.
    let json = f.json(&Translator::new("en"));
    let ids: Vec<&str> = json["features"].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["clients", "supplies", "time", "invoices", "budgets", "papers", "letters", "health", "ai"]);
    let _ = std::fs::remove_dir_all(root);
}

/// Each feature, never switched: off on an empty profile, on once its data
/// is there ("held"), off again when the person says so, on by the
/// person's word without data. Invoices brings Clients with it.
#[test]
fn each_feature_reads_on_where_its_data_is() {
    for feature in Feature::ALL {
        let (root, p) = profile(&format!("held-{}", feature.id()));
        let none = Config::default();
        assert_eq!(Features::at(&none, &p).why(feature), Why::Off, "{feature:?} off on an empty profile");
        assert!(!held(feature, &none, &p), "{feature:?}");
        write_data(feature, &p);
        assert!(held(feature, &none, &p), "{feature:?} holds data");
        let f = Features::at(&none, &p);
        assert_eq!(f.why(feature), Why::Held, "{feature:?}");
        if feature == Feature::Invoices {
            assert_eq!(f.why(Feature::Clients), Why::Needed(Feature::Invoices), "Invoices needs Clients");
        }
        // Only the feature itself (and what it needs) comes on.
        for other in Feature::ALL.into_iter().filter(|o| *o != feature && !feature.entry().needs.contains(o)) {
            assert!(!f.on(other), "{other:?} stays off beside {feature:?}");
        }
        let off = config(&format!("[features]\n{} = false\n", feature.id()));
        // Health alone stays while its medicine reminds (`health_stays_while_a_medicine_reminds`).
        let after = if feature == Feature::Health { Why::Reminds } else { Why::Off };
        assert_eq!(Features::at(&off, &p).why(feature), after, "the person's word wins over the data: {feature:?}");
        let _ = std::fs::remove_dir_all(root);
        let (root, p) = profile(&format!("set-{}", feature.id()));
        let on = config(&format!("[features]\n{} = true\n", feature.id()));
        assert_eq!(Features::at(&on, &p).why(feature), Why::Set, "{feature:?} on by the person's word alone");
        let _ = std::fs::remove_dir_all(root);
    }
}

/// An invented profile that uses everything, updated: every feature reads
/// on, nothing asked, nothing written. An empty one: every feature off, the
/// backbone shown.
#[test]
fn a_profile_that_uses_everything_keeps_everything_and_an_empty_one_starts_on_the_base() {
    let (root, p) = profile("everything");
    for feature in Feature::ALL {
        write_data(feature, &p);
    }
    let path = root.join("config.toml");
    let text = "# mine\nlanguage = \"fr\"\n";
    put(&path, text);
    let c = Config::load(&path).unwrap();
    let f = Features::at(&c, &p);
    for feature in Feature::ALL {
        assert!(f.on(feature), "{feature:?} stays on for whoever uses it");
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "nothing written at the update");
    let _ = std::fs::remove_dir_all(root);

    let (root, p) = profile("empty");
    let f = Features::at(&Config::default(), &p);
    assert!(Feature::ALL.into_iter().all(|feature| !f.on(feature)));
    assert_eq!(f.shown(), ALWAYS_ON.to_vec());
    let json = f.json(&Translator::new("fr"));
    assert_eq!(json["features"][3]["name"], "Factures");
    let hidden = |part: &str| -> Vec<String> { json["hidden"][part].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect() };
    assert_eq!(hidden("places"), ["clients", "supplies", "time", "invoices", "budgets", "papers", "letters", "health"]);
    assert_eq!(hidden("sections"), ["invoices", "ai"]);
    let _ = std::fs::remove_dir_all(root);
}

/// The finer points of "holds data": the timer's sessions on a task are the
/// base's; a session given to a project or billed is the Time page's.
/// Health's nights are the frame's; a health file that does not read keeps
/// Health shown. The issuer of invoices and the letters' scans folder, set by
/// the person, count. A person or an agent's log opens AI agents.
#[test]
fn what_counts_as_a_features_data() {
    let (root, p) = profile("finer");
    let none = Config::default();
    let after = TIMER_COUNTED_UNTIL + 86_400;
    put(&p.data.join("time/2027-01.toml"), &format!("[[session]]\ntask = \"t1\"\nstart = {after}\nminutes = 25\nkind = \"measured\"\n"));
    assert!(!held(Feature::Time, &none, &p), "the timer on a task, after the switches came, is Tasks'");
    put(&p.data.join("time/2027-01.toml"), &format!("[[session]]\ntask = \"t1\"\nstart = {after}\nminutes = 25\nkind = \"measured\"\n\n[[session]]\nproject = \"garden\"\nstart = {}\nminutes = 40\n", after + 3600));
    assert!(held(Feature::Time, &none, &p), "time given to a project");
    std::fs::remove_file(p.data.join("time/2027-01.toml")).unwrap();
    put(&p.data.join("time/2026-10.toml"), "[[session]]\ntask = \"t1\"\nstart = 1789900000\nminutes = 25\nkind = \"measured\"\n");
    assert!(held(Feature::Time, &none, &p), "the timer used before the switches came: the Time page stays");

    put(&p.data.join("health.toml"), "[needs]\nmeals_on = true\n");
    assert!(!held(Feature::Health, &none, &p), "the nights and meals are the frame's");
    put(&p.data.join("health.toml"), "[[medicine]\nbroken");
    assert!(held(Feature::Health, &none, &p), "a file that does not read never hides Health");

    assert!(held(Feature::Invoices, &config("[invoice]\nname = \"Jane Example\"\n"), &p), "an issuer named");
    assert!(held(Feature::Letters, &config("[letters]\ninbox = \"~/Scans\"\n"), &p), "a folder for scans chosen");
    assert!(held(Feature::Clients, &config("[clients]\nword = \"patients\"\n"), &p), "the clients' templates set");
    assert!(!held(Feature::Clients, &none, &p));
    assert!(!held(Feature::Letters, &none, &p));

    assert!(!held(Feature::Ai, &none, &p));
    put(&p.records.as_ref().unwrap().join("sioul-projects.toml"), "[[project]]\nid = \"garden\"\ntitle = \"Garden\"\n");
    assert!(!held(Feature::Ai, &none, &p), "a project closed to agents");
    put(&p.data.join("persons.toml"), "[person.lea]\nname = \"Léa\"\nagents = true\n");
    assert!(held(Feature::Ai, &none, &p), "a person opened to agents");
    std::fs::remove_file(p.data.join("persons.toml")).unwrap();
    assert!(!held(Feature::Ai, &none, &p), "read again once the file changed");
    put(&p.state.join("mcp/2026-11.jsonl"), "{\"at\":\"2026-11-02T10:00:00+01:00\",\"client\":\"x\",\"event\":\"followed\",\"detail\":\"0.1.0\"}\n{\"arguments\":{},\"at\":\"2026-11-02T10:00:30+01:00\",\"characters\":0,\"client\":\"x\",\"error\":\"Sioul's configuration cannot be read\",\"given\":[],\"tool\":\"now\"}\n");
    assert!(!held(Feature::Ai, &none, &p), "the server's own line, a call that failed: no agent answered");
    assert!(held(Feature::Ai, &config("[mcp]\ntexts = true\n"), &p), "a setting of the agents' own, away from its default");
    assert!(!held(Feature::Ai, &config("[mcp]\nspam = true\n"), &p), "the default said again sets nothing up");
    put(&p.state.join("mcp/2026-11.jsonl"), "{\"at\":\"2026-11-02T10:00:00+01:00\",\"client\":\"x\",\"event\":\"followed\",\"detail\":\"0.1.0\"}\n{\"at\":\"2026-11-02T10:01:00+01:00\",\"client\":\"x\",\"tool\":\"now\",\"arguments\":{},\"error\":null,\"given\":[],\"characters\":12}\n");
    assert!(held(Feature::Ai, &none, &p), "an agent answered on this device before");

    put(&p.records.as_ref().unwrap().join("sioul-contracts.toml"), "[[contract]]\nid = \"flat\"\ntitle = \"Flat\"\n");
    assert!(held(Feature::Budgets, &none, &p), "a contract is Budgets'");
    // No lists anywhere: nothing of theirs.
    let nowhere = Profile { records: None, ..p.clone() };
    assert!(!held(Feature::Budgets, &none, &nowhere));
    // Lists whose place is not known now (`storage::Storage::lost`): what lives there is held, never hidden on a guess.
    let lost = Profile { records: None, lost: true, ..p.clone() };
    for feature in [Feature::Clients, Feature::Supplies, Feature::Budgets, Feature::Papers, Feature::Letters] {
        assert!(held(feature, &none, &lost), "{feature:?}");
    }
    assert!(!held(Feature::Invoices, &none, &lost), "the data folder's own are read as usual");
    let _ = std::fs::remove_dir_all(root);
}

/// Invoices needs Clients: on, it writes both keys (Clients lean: one key,
/// nothing else); Clients off takes Invoices with it. A file that says
/// Invoices on and Clients off reads Clients on. Comments and the rest stay.
#[test]
fn invoices_bring_clients_and_clients_take_invoices() {
    let (root, p) = profile("dependency");
    let path = root.join("config.toml");
    put(&path, "# mine\nlanguage = \"en\" # kept\n\n[features]\nbudgets = true\n");
    let wrote = set(&path, &p, Feature::Invoices, true).unwrap();
    assert_eq!(wrote, [(Feature::Invoices, true), (Feature::Clients, true)]);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("# mine\nlanguage = \"en\" # kept\n"), "{text}");
    let c = Config::load(&path).unwrap();
    assert_eq!((key(&c, Feature::Invoices), key(&c, Feature::Clients), key(&c, Feature::Budgets)), (Some(true), Some(true), Some(true)));
    assert_eq!(c.features.len(), 3, "one key more for Clients, nothing else: {text}");
    let tr = Translator::new("en");
    assert_eq!(said(&tr, &wrote), "Invoices is on, with your clients.");

    let wrote = set(&path, &p, Feature::Clients, false).unwrap();
    assert_eq!(wrote, [(Feature::Clients, false), (Feature::Invoices, false)]);
    assert_eq!(said(&tr, &wrote), "Clients is off, and Invoices with it.");
    // Invoices off already: Clients off writes its own key alone, and says so alone.
    let wrote = set(&path, &p, Feature::Clients, false).unwrap();
    assert_eq!(wrote, [(Feature::Clients, false)]);
    assert_eq!(said(&tr, &wrote), "Clients is off.");
    let c = Config::load(&path).unwrap();
    assert!(!Features::at(&c, &p).on(Feature::Invoices) && !Features::at(&c, &p).on(Feature::Clients));
    assert_eq!(said(&tr, &set(&path, &p, Feature::Papers, true).unwrap()), "Papers is on.");

    // Undo: each key as it was, an absent one taken out again (the feature reads by its data).
    restore(&path, &[(Feature::Papers, None), (Feature::Clients, Some(true))]).unwrap();
    let c = Config::load(&path).unwrap();
    assert_eq!((key(&c, Feature::Papers), key(&c, Feature::Clients), key(&c, Feature::Invoices)), (None, Some(true), Some(false)));

    let odd = config("[features]\ninvoices = true\nclients = false\n");
    assert_eq!(Features::at(&odd, &p).why(Feature::Clients), Why::Needed(Feature::Invoices), "a feature on keeps what it needs on");
    let _ = std::fs::remove_dir_all(root);
}

/// Health is not turned off while a medicine still reminds; paused, it may be.
#[test]
fn health_stays_while_a_medicine_reminds() {
    let (root, p) = profile("health-off");
    let path = root.join("config.toml");
    write_data(Feature::Health, &p);
    assert_eq!(set(&path, &p, Feature::Health, false), Err(HEALTH_REMINDS.to_string()));
    assert!(!path.exists(), "nothing written");
    put(&p.data.join("health.toml"), "[[medicine]]\nid = \"iron\"\nname = \"Iron\"\ndose = \"1 tablet\"\npaused = true\n\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n");
    assert_eq!(set(&path, &p, Feature::Health, false).unwrap(), [(Feature::Health, false)]);
    assert!(std::fs::read_to_string(p.data.join("health.toml")).unwrap().contains("Iron"), "the medicines stay");
    let c = Config::load(&path).unwrap();
    assert_eq!(Features::at(&c, &p).why(Feature::Health), Why::Off);
    // Taken up again on a device that never heard the switch: Health shows again, its doses remind.
    write_data(Feature::Health, &p);
    assert_eq!(Features::at(&c, &p).why(Feature::Health), Why::Reminds, "never a dose silenced without the person's choice");
    let _ = std::fs::remove_dir_all(root);
}

/// An offer is recorded once, for a feature that may be offered; never for
/// Health, Supplies or Letters.
#[test]
fn an_offer_is_made_once() {
    let (root, _) = profile("offers");
    let path = root.join("config.toml");
    let (first, later) = ("2026-11-24".parse().unwrap(), "2026-12-02".parse().unwrap());
    offer(&path, Feature::Ai, later).unwrap();
    offer(&path, Feature::Budgets, first).unwrap();
    offer(&path, Feature::Budgets, later).unwrap();
    for never in [Feature::Health, Feature::Supplies, Feature::Letters] {
        assert!(offer(&path, never, first).is_err(), "{never:?}");
    }
    let c = Config::load(&path).unwrap();
    assert_eq!(offers_made(&c), [(Feature::Budgets, first), (Feature::Ai, later)], "each with its first day, oldest first");
    assert!(c.features.is_empty(), "an offer turns nothing on");
    let _ = std::fs::remove_dir_all(root);
}

/// The registry's question: each tool belongs to one feature at most, and
/// the views, tabs and words a feature owns are its alone.
#[test]
fn each_part_belongs_to_one_feature() {
    let kinds: [fn(&Entry) -> &'static [&'static str]; 6] = [|e| e.tools, |e| e.views, |e| e.sections, |e| e.places, |e| e.words, |e| e.kinds];
    for parts in kinds {
        let mut seen: Vec<&str> = Vec::new();
        for entry in &LIST {
            for part in parts(entry) {
                assert!(!seen.contains(part), "{part} said twice");
                seen.push(part);
            }
        }
    }
    assert_eq!(of_tool("movements"), Some(Feature::Budgets));
    assert_eq!(of_tool("draft_invoice"), Some(Feature::Invoices));
    assert_eq!(of_tool("search_mail"), None);
    assert_eq!(Feature::of_view("money"), Some(Feature::Budgets));
    assert_eq!(Feature::of_section("ai"), Some(Feature::Ai));
    assert_eq!(Feature::of_words("payments"), None, "the payments' words serve mail too");
    for entry in &LIST {
        assert_eq!(entry.feature.entry().id, entry.id, "the list is in the enum's order");
    }
}

/// Until the window has its switches (`UNUSED_OFF` false), every feature
/// never switched reads as on, as before; a key `false` hides it all the
/// same, and Clients off by its key comes back when Invoices reads on.
#[test]
fn until_the_window_switches_an_unswitched_feature_reads_on() {
    let (root, p) = profile("until-switches");
    let c = config("[features]\nletters = false\nclients = false\n");
    let f = Features::at(&c, &p).until_switches(&c);
    if UNUSED_OFF {
        assert_eq!(f, Features::at(&c, &p));
    } else {
        assert_eq!(f.why(Feature::Ai), Why::Unswitched, "a new profile keeps its agents");
        assert_eq!(f.why(Feature::Letters), Why::Off, "a key false hides it");
        assert_eq!(f.why(Feature::Clients), Why::Needed(Feature::Invoices), "what a feature on needs stays on");
        assert!(Feature::ALL.into_iter().filter(|x| *x != Feature::Letters).all(|x| f.on(x)));
    }
    let _ = std::fs::remove_dir_all(root);
}

/// The window's contract fails open: with every key false, what it hides
/// is the optional features' parts alone, never a part of the backbone or
/// of the frame; all on, it hides nothing.
#[test]
fn the_window_hides_only_what_is_listed() {
    let (root, p) = profile("hidden");
    let every_off: String = Feature::ALL.iter().map(|f| format!("{} = false\n", f.id())).collect();
    let c = config(&format!("[features]\n{every_off}"));
    let json = Features::at(&c, &p).json(&Translator::new("en"));
    let hidden: Vec<String> = ["places", "kinds", "views", "sections"].iter().flat_map(|part| json["hidden"][part].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string())).collect();
    let never = ["porch", "tasks", "mail", "texts", "sites", "agenda", "contacts", "notes", "projects", "accounts", "parameters", "task", "event", "contact", "note", "project", "stopped", "look", "hours", "attention", "words", "reminders", "pauses", "files", "devices", "extensions"];
    for id in never {
        assert!(!hidden.iter().any(|h| h == id), "{id} is never hidden: {hidden:?}");
    }
    assert!(hidden.iter().any(|h| h == "budgets") && hidden.iter().any(|h| h == "movement"), "{hidden:?}");
    let all = Features::all_on().json(&Translator::new("en"));
    for part in ["places", "kinds", "views", "sections"] {
        assert!(all["hidden"][part].as_array().unwrap().is_empty(), "{part}");
    }
    let _ = std::fs::remove_dir_all(root);
}

/// A file that reads and holds nothing is no data: an empty list, a budgets'
/// file with the money reader's rules alone, an empty invoices' folder.
#[test]
fn what_reads_and_holds_nothing_is_no_data() {
    let (root, p) = profile("nothing");
    let records = p.records.clone().unwrap();
    let none = Config::default();
    put(&records.join("sioul-clients.toml"), "# no client\n");
    put(&records.join("sioul-supplies.toml"), "# no supply\n");
    put(&records.join("sioul-papers.toml"), "# no paper\n");
    put(&records.join("letters/letters.toml"), "# no letter\n");
    put(&records.join("sioul-contracts.toml"), "# no contract\n");
    put(&records.join("sioul-budgets.toml"), "[[mail_rule]]\nbudget = \"food\"\ndirection = \"debit\"\nfrom_domains = [\"shop.example\"]\n");
    std::fs::create_dir_all(p.data.join("invoices/drafts")).unwrap();
    assert!(crate::budget::Ledger::load(&records).is_ok_and(|l| !l.mail_rules.is_empty()), "the rules read");
    for feature in [Feature::Clients, Feature::Supplies, Feature::Papers, Feature::Letters, Feature::Budgets, Feature::Invoices] {
        assert!(!held(feature, &none, &p), "{feature:?}");
    }
    // Each sample of `write_data` reads, as its own store reads it, and holds something.
    for feature in [Feature::Clients, Feature::Supplies, Feature::Papers, Feature::Letters, Feature::Budgets] {
        write_data(feature, &p);
    }
    assert!(crate::clients::Clients::load(&records).is_ok_and(|c| c.list.len() == 1));
    assert!(crate::supplies::List::load(&records).is_ok_and(|l| l.supplies.len() == 1 && l.skipped == 0));
    assert!(crate::papers::Wallet::load(&records).is_ok_and(|w| w.papers.len() == 1));
    assert!(crate::letters::Letters::load(&records).is_ok_and(|l| l.list.len() == 1));
    assert!(crate::budget::Ledger::load(&records).is_ok_and(|l| l.budgets.len() == 1));
    let _ = std::fs::remove_dir_all(root);
}

/// Health's switch knows a medicine still reminds whatever its state, so
/// that the window says so in its place.
#[test]
fn the_window_knows_a_medicine_reminds() {
    let (root, p) = profile("reminds-json");
    write_data(Feature::Health, &p);
    let on = config("[features]\nhealth = true\n");
    let f = Features::at(&on, &p);
    assert!(f.reminds() && f.why(Feature::Health) == Why::Set);
    let json = f.json(&Translator::new("en"));
    assert_eq!(json["features"][7]["id"], "health");
    assert_eq!(json["features"][7]["reminds"], true);
    assert_eq!(json["features"][4]["reminds"], false);
    let _ = std::fs::remove_dir_all(root);
}

/// What Sioul reads now (`Features::of`, `Features::read`): until the
/// window has its switches, the same on and off as `at(…).until_switches(…)`
/// for every key, with no feature's data read (a broken file changes
/// nothing); Health still on while a medicine reminds, whatever its key.
#[test]
fn what_sioul_reads_now_matches_the_rule_before_the_switches() {
    let (root, p) = profile("of");
    let records = p.records.clone().unwrap();
    for text in ["", "[features]\nbudgets = false\n", "[features]\nclients = false\ninvoices = true\n", "[features]\nai = false\nletters = false\nhealth = false\n"] {
        let c = config(text);
        let (now, rule) = (Features::of(&c, &p), Features::at(&c, &p).until_switches(&c));
        for feature in Feature::ALL {
            assert_eq!(now.on(feature), rule.on(feature), "{feature:?} in {text:?}");
        }
    }
    if !UNUSED_OFF {
        put(&records.join("sioul-clients.toml"), "[[client]\nbroken");
        assert_eq!(Features::at(&Config::default(), &p).why(Feature::Clients), Why::Held, "a broken file is data");
        assert_eq!(Features::of(&Config::default(), &p).why(Feature::Clients), Why::Unswitched, "its data not read before the switches");
    }
    write_data(Feature::Health, &p);
    let off = config("[features]\nhealth = false\n");
    assert_eq!(Features::of(&off, &p).why(Feature::Health), Why::Reminds, "never a dose silenced without the person's choice");
    assert!(Features::of(&off, &p).reminds());
    let _ = std::fs::remove_dir_all(root);
}

/// `[features]` and `[offers]` that are not tables (a hand edit, a shape a
/// later Sioul gives them) read as empty: the configuration still loads,
/// nothing is hidden on a misreading.
#[test]
fn a_features_table_of_another_shape_reads_as_none() {
    let c = config("language = \"en\"\nfeatures = \"all\"\noffers = 3\n");
    assert!(c.features.is_empty() && c.offers.is_empty());
    assert_eq!(c.language.as_deref(), Some("en"));
    let c = config("[features]\nbudgets = \"yes\"\npapers = false\n");
    assert_eq!((key(&c, Feature::Budgets), key(&c, Feature::Papers)), (None, Some(false)), "a value that is no yes or no is no key");
}

/// The rules' types say the feature they belong to, as the one list says
/// (`Entry::types`): a type of the list declares its feature, any other none.
#[test]
fn the_rules_types_say_their_feature() {
    for decl in crate::wiring::declare::TYPES {
        let listed = Feature::ALL.into_iter().find(|f| f.entry().types.contains(&decl.id)).map(Feature::id);
        assert_eq!(decl.feature, listed, "{}", decl.id);
    }
    for entry in &LIST {
        for id in entry.types {
            let declared = crate::wiring::declare::TYPES.iter().any(|d| d.id == *id);
            // A client and a medicine are not rule types yet.
            assert!(declared || ["client", "medicine"].contains(id), "{id} of {} is no rule type", entry.id);
        }
    }
}
