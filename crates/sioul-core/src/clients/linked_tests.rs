// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

use super::*;
use crate::agenda::EventRef;
use crate::clients::door::Memory;
use crate::clients::record::{Billing, Client};
use crate::clients::ties::{Index, KeptIn, Sources, TieHow};

fn a_client(door: &Memory, card: &str) -> Client {
    record::make(door, "", &[card.to_string()], Billing::default()).unwrap()
}

fn index(door: &Memory, loaded: &Loaded) -> Index {
    let links = links(loaded);
    Index::build(door, &record::every(door).unwrap().items, &Sources { events: &loaded.events, links: &links, ..Sources::default() })
}

fn kept_links(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-linked-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("links.toml")
}

fn edge(from: &str, to: &str) -> Edge {
    Edge { from: from.into(), to: to.into(), how: "link".into() }
}

fn event(uid: &str, start: &str) -> EventRef {
    let at: jiff::Timestamp = start.parse().unwrap();
    EventRef { uid: uid.into(), summary: "Massage".into(), start: at.as_second(), end: at.as_second() + 3600, ..EventRef::default() }
}

const THINGS: [(&str, TieHow); 8] = [
    ("sioul:task/t-1", TieHow::Task),
    ("sioul:event/e-1", TieHow::Appointment),
    ("mid:a@example.org", TieHow::Message),
    ("sioul:note/plan.md", TieHow::Hand),
    ("sioul:letter/l-1", TieHow::Hand),
    ("sioul:paper/p-1", TieHow::Hand),
    ("sioul:project/garden", TieHow::Project),
    ("https://example.org/", TieHow::Hand),
];

/// « Link to… » a client, from every kind of thing: on the client's page, kept in the client's
/// file, once; unlinked, gone from it; Undo, there again as it was.
#[test]
fn a_thing_linked_to_a_client_is_on_its_page() {
    let (door, local) = (Memory::new(), kept_links("page"));
    let client = a_client(&door, "c-1");
    let loaded = Loaded { events: vec![event("e-1", "2026-11-03T13:00:00Z")], ..Loaded::default() };
    let world = loaded.world();
    for (other, how) in THINGS {
        let uri = client.uri();
        let (at, thing) = ends(other, &uri).unwrap();
        assert!(tie(&door, &loaded, &world, &at, thing).unwrap(), "{other}");
        assert!(!tie(&door, &loaded, &world, &at, thing).unwrap(), "{other}: tied once");
        let shown = index(&door, &loaded);
        let found: Vec<_> = shown.ties_to(other);
        assert_eq!(found.iter().map(|t| (t.client.as_str(), t.how, t.kept)).collect::<Vec<_>>(), [(client.id.as_str(), how, KeptIn::TieFile)], "{other}");
        let kept = door.list(&format!("{}/ties", record::folder(&client.id))).unwrap();
        let before = door.read_text(&kept[0]).unwrap().unwrap().0;
        let was = untie(&door, &loaded, &local, &at, thing).unwrap();
        assert!(!was.none() && !was.by_record);
        assert!(index(&door, &loaded).ties_to(other).is_empty(), "{other}: unlinked");
        put_back(&door, &local, &was).unwrap();
        assert_eq!(door.read_text(&kept[0]).unwrap().unwrap().0, before, "{other}: as it was");
        untie(&door, &loaded, &local, &at, thing).unwrap();
    }
    // What an appointment said is kept for when its calendar is not here.
    let (at, thing) = (Address::Client { id: client.id.clone() }, "sioul:event/e-1");
    tie(&door, &loaded, &world, &at, thing).unwrap();
    let gone = index(&door, &Loaded::default());
    let kept = gone.ties_to(thing)[0];
    assert_eq!((kept.title.as_str(), kept.day.is_some()), ("Massage", true));
    assert_eq!(ends("sioul:task/a", "sioul:task/b"), None);
    assert_eq!(ends(&client.uri(), &client.uri()), None);
}

/// A link an older Sioul wrote in its own links shows on the client's page too, whichever end is
/// the client, also by the client it was joined into since; it stays where it is until it is
/// unlinked, and Undo puts it back there.
#[test]
fn a_link_of_an_older_sioul_is_read_and_stays() {
    let (door, path) = (Memory::new(), kept_links("older"));
    let (one, two) = (a_client(&door, "c-1"), a_client(&door, "c-2"));
    let edges = [edge("uid:t-1", &one.uri()), edge(&one.uri(), "sioul:event/e-1"), edge("mid:a@example.org", "sioul:project/x")];
    LocalLinks::add_all(&path, &edges).unwrap();
    let read = || Loaded { local: LocalLinks::load(&path), events: vec![event("e-1", "2026-11-03T13:00:00Z")], ..Loaded::default() };
    let loaded = read();
    let shown = index(&door, &loaded);
    let tied: Vec<_> = shown.of_client(&one.id).iter().filter(|t| t.kept == KeptIn::Link).map(|t| (t.other.clone(), t.how, t.day.is_some())).collect();
    assert_eq!(tied, [("sioul:task/t-1".to_string(), TieHow::Task, false), ("sioul:event/e-1".to_string(), TieHow::Appointment, true)]);
    let found = crate::clients::appointment::client_of_event(&loaded.events[0], &shown, &[one.clone(), two.clone()], &[]);
    assert_eq!(found, crate::clients::appointment::Found::Tied { client: one.id.clone(), row: None });
    // Joined into the other, or the other into it: the one kept says it.
    crate::clients::keep::same_as(&door, &one.id, &two.id).unwrap();
    let shown = index(&door, &loaded);
    let of: Vec<_> = shown.ties_to("sioul:task/t-1").iter().map(|t| t.client.clone()).collect();
    assert_eq!(of, [record::find(&door, &one.id).unwrap().unwrap().id]);
    let at = Address::Client { id: of[0].clone() };
    assert!(!tie(&door, &loaded, &loaded.world(), &at, "sioul:task/t-1").unwrap(), "linked already");
    assert_eq!(LocalLinks::load(&path).links.len(), 3, "nothing brought over");
    let was = untie(&door, &loaded, &path, &at, "sioul:task/t-1").unwrap();
    assert!(!was.none());
    assert_eq!(LocalLinks::load(&path).links, [edges[1].clone(), edges[2].clone()]);
    assert!(index(&door, &read()).ties_to("sioul:task/t-1").is_empty());
    put_back(&door, &path, &was).unwrap();
    assert_eq!(index(&door, &read()).ties_to("sioul:task/t-1").len(), 1);
}

/// A record written on an appointment keeps its tie when the client is unlinked from it.
#[test]
fn unlinking_a_client_leaves_its_records_their_appointment() {
    let (door, path) = (Memory::new(), kept_links("record"));
    let client = a_client(&door, "c-1");
    let (loaded, at) = (Loaded::default(), Address::Client { id: client.id.clone() });
    let row = Address::Row { client: client.id.clone(), kind: "visit".into(), row: "r-1".into() };
    ties::tie(&door, &row, "sioul:event/e-1", &Said::default()).unwrap();
    assert!(untie(&door, &loaded, &path, &at, "sioul:event/e-1").unwrap().by_record);
    tie(&door, &loaded, &loaded.world(), &at, "sioul:event/e-1").unwrap();
    let was = untie(&door, &loaded, &path, &at, "sioul:event/e-1").unwrap();
    assert!(!was.none() && was.by_record);
    assert_eq!(ties::ties_of(&door, &client.id).unwrap().items.len(), 1);
}

/// A note renamed, an item sent again under a new UID: the client's tie follows, every key of its file kept.
#[test]
fn a_tie_follows_what_it_names() {
    let door = Memory::new();
    let client = a_client(&door, "c-1");
    let loaded = Loaded::default();
    tie(&door, &loaded, &loaded.world(), &Address::Client { id: client.id.clone() }, "sioul:note/plan.md").unwrap();
    let path = door.list(&format!("{}/ties", record::folder(&client.id))).unwrap().remove(0);
    let text = door.read_text(&path).unwrap().unwrap().0 + "later = \"kept\"\n";
    door.write(&path, text.as_bytes(), crate::clients::door::Expect::Any).unwrap();
    assert_eq!(follow(&door, "sioul:note/plan.md", "sioul:note/2027/plan.md").unwrap(), 1);
    assert_eq!(follow(&door, "sioul:note/plan.md", "sioul:note/2027/plan.md").unwrap(), 0);
    let kept = ties::ties_of(&door, &client.id).unwrap().items;
    assert_eq!(kept.iter().map(|t| t.other.as_str()).collect::<Vec<_>>(), ["sioul:note/2027/plan.md"]);
    let path = door.list(&format!("{}/ties", record::folder(&client.id))).unwrap().remove(0);
    assert!(door.read_text(&path).unwrap().unwrap().0.contains("later = \"kept\""));
}
