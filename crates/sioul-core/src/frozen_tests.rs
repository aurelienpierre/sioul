// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The guard of the medicines' new parts (stock, takes with a meal, repeated
//! reminders, refills): they read the dose files and never write them. The
//! health file, the doses' marks, their records, their reminders and the
//! moves to put back keep their formats and their bytes, whatever the new
//! parts do: an older Sioul in the sharing reads them as before.

use crate::doses::{Answer, DoseRecords};
use crate::health::{Health, HealthState};
use crate::healthsupplies::{self, Counts};
use std::path::{Path, PathBuf};

/// The files the new parts never write.
const FROZEN: [&str; 5] = ["health.toml", "health-state.toml", "health-doses.toml", "health-reminders.toml", "health-back.toml"];

/// The new parts' sources, beside this file.
const SOURCES: [&str; 5] = ["healthsupplies.rs", "medicine_extras.rs", "medicine_returns.rs", "dosemeals.rs", "dose_repeats.rs"];
// `notify.rs` is the reminder's own code and writes through `DoseRecord`, as before: the change made there
// (the bus asked before a try after the first) only ever removes writes.

/// The writers of the frozen files, as a source would name them.
const WRITERS: [&str; 6] = ["DoseRecords::update", "HealthState::update", "HealthState::save", "Health::save", "Health::change", "DoseReminders::update"];

fn bytes_of(dir: &Path) -> Vec<Vec<u8>> {
    FROZEN.iter().map(|name| std::fs::read(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))).collect()
}

/// A profile with doses answered and reminders recorded: its folder, and the moment it is looked at.
fn profile(name: &str) -> (PathBuf, jiff::Zoned) {
    use healthsupplies::tests::{at, folder, key_of, stamp};
    let dir = folder(name);
    std::fs::write(
        dir.join("health.toml"),
        "# Written by hand: a comment a save would lose.\nlater_key = \"kept\"\n\n[[prescription]]\nid = \"p1\"\ntitle = \"Thyrolan\"\nuntil = \"2030-03-20\"\nrefill_days = 30\nlast_refill = \"2030-02-20\"\n\n[[medicine]]\nid = \"thyrolan\"\nname = \"Thyrolan\"\ndose = \"1 tablet\"\nprescription = \"p1\"\n\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\", \"20:00\"]\n\n[[medicine]]\nid = \"magnelia\"\nname = \"Magnelia\"\ndose = \"2 tablets\"\n\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"12:00\"]\n\n[[medicine]]\nid = \"dolvex\"\nname = \"Dolvex\"\ndose = \"1 tablet\"\n\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = 1899331200\n",
    )
    .unwrap();
    let mut state = HealthState::default();
    state.taken.insert(key_of("thyrolan", 9, 8, 0), stamp(9, 8, 5));
    state.not_taken.insert(key_of("thyrolan", 9, 20, 0), stamp(9, 21, 0));
    state.reminded.insert(key_of("thyrolan", 10, 8, 0), stamp(10, 8, 0));
    state.reminded.insert(key_of("magnelia", 9, 12, 0), stamp(9, 12, 0));
    state.unshown.insert(key_of("magnelia", 10, 12, 0), stamp(10, 12, 0));
    state.errands.insert("renew:p1:2030-03-20".into(), "uid-1".into());
    std::fs::write(dir.join("health-state.toml"), format!("# Kept as it is.\n{}", toml::to_string(&state).unwrap())).unwrap();
    let mut records = DoseRecords::default();
    records.open(&key_of("thyrolan", 10, 8, 0), "desk", stamp(10, 8, 0));
    records.answer(&key_of("magnelia", 9, 12, 0), "phone", Answer { state: crate::doses::TAKEN.into(), at: stamp(9, 12, 10), noted: stamp(9, 12, 11), name: "phone".into(), kind: "phone".into(), other: Default::default() });
    records.answer(&key_of("dolvex", 10, 6, 0), "desk", Answer { state: crate::doses::TAKEN.into(), at: stamp(10, 6, 20), noted: stamp(10, 6, 21), ..Answer::default() });
    std::fs::write(dir.join("health-doses.toml"), format!("# Kept as it is.\n{}", toml::to_string(&records).unwrap())).unwrap();
    std::fs::write(dir.join("health-reminders.toml"), format!("# Kept as it is.\n[dose.\"{}\".desk]\nshown = {}\n", key_of("thyrolan", 10, 8, 0), stamp(10, 8, 0))).unwrap();
    std::fs::write(dir.join("health-back.toml"), "# Kept as it is.\n").unwrap();
    (dir, at(10, 13, 0))
}

/// The settle of the stock, the cards' reads, the repeats' decision and the
/// errands, run over a profile with doses answered and reminders recorded:
/// the five dose files hold the same bytes before and after. And none of the
/// new parts' sources names a writer of those files.
#[test]
fn the_new_parts_never_write_the_dose_files() {
    use healthsupplies::tests::{stock, tied};
    let (dir, now) = profile("frozen");
    let before = bytes_of(&dir);
    let health = Health::read(&dir.join("health.toml")).unwrap();
    let state = HealthState::read(&dir.join("health-state.toml")).unwrap();
    let records = DoseRecords::read(&dir.join("health-doses.toml")).unwrap();
    assert_eq!((health.medicines.len(), state.taken.len(), records.dose.len()), (3, 1, 3), "the profile reads");
    // The health list beside them, a supply for each medicine, tied since the 9th.
    let root = dir.join(healthsupplies::FOLDER);
    let since = healthsupplies::tests::stamp(9, 0, 0);
    let supplies: Vec<_> = health.medicines.iter().map(|m| tied(&root, m, since)).collect();
    // The stock follows the doses, both ways of counting, on two devices, a few minutes running.
    for (device, counts) in [("desk", Counts::Due), ("phone", Counts::Due), ("desk", Counts::Taken), ("desk", Counts::Due)] {
        for minute in 0..3 {
            let now = now.checked_add(jiff::Span::new().minutes(minute)).unwrap();
            healthsupplies::settle(&root, device, &health, &state, &records, Some(counts), &now).unwrap();
        }
    }
    // Thyrolan: the 9th's morning taken, its evening said not taken, the 10th's morning open. Magnelia: two doses of two. Dolvex: one take marked.
    assert_eq!(supplies.iter().map(|s| stock(&root, &s.id)).collect::<Vec<_>>(), ["28", "26", "29"]);
    // The cards' reads.
    let tr = crate::i18n::Translator::new("fr");
    let latest = crate::supplies::latest(&crate::supplies::read_moves(&root, "desk").lines);
    for supply in &supplies {
        let shown = healthsupplies::shown(&health, supply, &latest, &now, &tr);
        assert!(!shown.words.is_empty() && shown.boxes.len() == 1, "{shown:?}");
    }
    // What each medicine says besides, written beside the health file.
    crate::medicine_extras::Extras::change_in(&dir.join(crate::medicine_extras::FILE), Some(&health), |all| {
        all.set_repeat(30);
        all.apply(&health.medicines[0], &crate::medicine_extras::Edit { needs_prescription: Some(Some(false)), ahead_days: Some(5), ..Default::default() }, &[])
    })
    .unwrap();
    // The takes tied to a meal, the days' meals laid, and every dose read with them.
    let extras = crate::medicine_extras::Extras::change_in(&dir.join(crate::medicine_extras::FILE), Some(&health), |all| {
        let takes = vec![crate::medicine_extras::TakeEdit { time: "12:00".into(), meal: "1".into(), when: "with".into(), minutes: None }];
        all.apply(&health.medicines[1], &crate::medicine_extras::Edit { takes: Some(takes), ..Default::default() }, &["0".to_string(), "1".to_string(), "2".to_string()])
    })
    .unwrap();
    let needs = crate::needs::Needs { meals_on: true, ..health.needs.clone() };
    let days = crate::needs::Days::default();
    let with_meals = Health { needs: needs.clone(), ..health.clone() }.with_meals(extras.clone(), || crate::dosemeals::laid_around(&needs, &days, &|_| Vec::new(), &crate::needs::ChainRules::none(), &now));
    assert!(with_meals.doses(&now.checked_sub(jiff::Span::new().hours(24)).unwrap(), &now).iter().any(|d| d.set.is_some()), "a take follows its meal");
    // The repeats, each minute for twelve hours, every slot noted in this device's own file.
    let reminders = crate::dose_reminders::DoseReminders::read(&dir.join("health-reminders.toml")).unwrap();
    let memory = dir.join("state").join(crate::dose_repeats::FILE);
    let mut repeated = 0;
    for minute in 0..=12 * 60 {
        let now = now.checked_add(jiff::Span::new().minutes(minute)).unwrap();
        let last = crate::dose_repeats::Repeats::load(&memory);
        for look in crate::dose_repeats::reminded_around(&with_meals, &state, &records, Some(&reminders), &last, &now) {
            if look.decision == crate::dose_repeats::Decision::Repeat {
                crate::dose_repeats::Repeats::note(&memory, &look.dose.key, now.timestamp().as_second()).unwrap();
                repeated += 1;
            }
        }
    }
    // Thyrolan's morning dose of the 10th, reminded at 08:00 and open: every 30 minutes from 13:00 until its evening dose falls due at 20:00.
    assert_eq!(repeated, 14, "the open dose reminded is repeated at each of its slots, once");
    // The errands, from the dates and from the stocks.
    let list = crate::supplies::List::load(&root).unwrap();
    let stocks = healthsupplies::stocks(&health, &list, &latest, &now, &tr);
    let made = healthsupplies::errands(&health, &extras, &stocks, &healthsupplies::Presets::shipped(), &state.errands, now.date());
    // Dolvex, four a day and 29 left, is bought within the week; the prescription's one medicine was said to need none.
    assert_eq!(made.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["Dolvex"], "{made:?}");
    assert_eq!(bytes_of(&dir), before, "the dose files are byte for byte what they were");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The source scan: the new parts name no writer of the frozen files.
#[test]
fn the_new_parts_name_no_writer_of_the_dose_files() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for file in SOURCES {
        let text = std::fs::read_to_string(src.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        for writer in WRITERS {
            assert!(!text.contains(writer), "{file} names {writer}: the new parts never write the dose files");
        }
    }
}
