// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The medicines' list, on invented medicines and codes
//! (`tests/fixtures/medicines/`) and on the shipped table as a whole.

use super::stand_in::{files, same};
use super::*;

const MEDICINES: &[u8] = include_bytes!("../tests/fixtures/medicines/CIS_bdpm.txt");
const BOXES: &[u8] = include_bytes!("../tests/fixtures/medicines/CIS_CIP_bdpm.txt");
/// The fixture's first box.
const THIRTY: &str = "3400939010007";

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-medicine-list-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The two official files become the table the tool writes, byte for byte:
/// both encodings read, spaces put right, the form said when the name does
/// not, a box of no medicine left out.
#[test]
fn the_files_make_the_table_the_tool_makes() {
    let made = table(MEDICINES, BOXES, day("2027-01-02")).unwrap();
    assert_eq!(made, include_str!("../tests/fixtures/medicines/table.tsv"));
}

/// The shipped table reads whole, every code 13 digits long and named, and
/// more than a third of its boxes say their count.
#[test]
fn the_shipped_list_reads_whole() {
    let (mut counted, mut wrong) = (0, 0);
    let edition = scan(SHIPPED, |medicine, digits, label| {
        wrong += usize::from(medicine.trim().is_empty() || digits.len() != 9 || !digits.bytes().all(|b| b.is_ascii_digit()) || crate::barcodes::gtin(&format!("3400{digits}")).is_none());
        counted += usize::from(count_of(label).is_some());
    })
    .expect("read whole");
    assert!(edition.boxes > 20_000 && wrong == 0, "{edition:?}, {wrong} wrong");
    assert!(counted * 3 > edition.boxes, "{counted} say their count");
    assert!(SHIPPED.len() < 400 << 10, "{} bytes in every program", SHIPPED.len());
}

/// A label gives a count only when it says one container and one count.
#[test]
fn a_count_is_read_only_when_the_label_says_it_clearly() {
    for (label, said) in [
        ("plaquette(s) thermoformée(s) PVC-Aluminium de 30 comprimé(s)", Some((30, "comprimé"))),
        ("1 flacon(s) polyéthylène de 28 gélule(s) avec fermeture de sécurité enfant", Some((28, "gélule"))),
        ("sachet(s)-dose(s) de 5 gélule(s)", Some((5, "gélule"))),
        ("1 tube(s) polypropylène de 20 comprimés", Some((20, "comprimé"))),
        ("10 plaquette(s) PVC-Aluminium de 10 comprimé(s)", None),
        ("plaquettes PVC-Aluminium de 112 (4 x 28) gélules", None),
        ("plaquettes PVC-Aluminium de 30 comprimés", None),
        ("plaquette(s) PVC de 28 comprimé(s) (4 x 7)", None),
        ("plaquette(s) PVC de 100 x 1 comprimé(s)", None),
        ("1 plaquette(s) PVC de 3 comprimé(s) - 1 plaquette(s) PVC de 28 comprimé(s)", None),
        ("plaquette(s) PVC de 21 comprimé(s) + 7 comprimé(s)", None),
        ("plaquette(s) PVC de 30 comprimé(s) et 1 inhalateur", None),
        ("plaquette(s) PVC de 1,5 comprimé(s)", None),
        ("plaquette(s) PVC de 0 comprimé(s)", None),
        ("1 flacon(s) en verre de 150 ml", None),
        ("1 tube(s) aluminium de 15 g", None),
        ("1 flacon(s) en verre", None),
        ("", None),
    ] {
        assert_eq!(count_of(label), said, "{label}");
    }
    let of = |label: &str| Named { label: label.into(), ..Named::default() };
    assert_eq!((of("film(s) PVC de 1 ovule(s)").units_words().as_str(), of("film(s) PVC de 2 ovule(s)").units_words().as_str()), ("1 ovule", "2 ovules"));
}

/// A box found by its code as printed, as a GTIN-14 and with spaces; one the
/// list does not have says so; any other product's code asks nothing of it.
#[test]
fn a_box_is_found_by_its_code() {
    let dir = folder("find");
    let path = path_in(&dir);
    let (medicines, boxes) = files(1000, same);
    renew(&path, &medicines, &boxes, day("2027-02-02")).unwrap();
    // The invented code of rank 120 has no right check digit but one in ten: one that has it.
    let code = (0..10).map(|n| format!("34009000001{n}0")).chain((0..100).map(|n| format!("34009000001{n:02}"))).find(|c| crate::barcodes::gtin(c).is_some()).unwrap();
    for typed in [code.clone(), format!("0{code}"), format!("{} {}", &code[..5], &code[5..])] {
        let (named, edition) = find(&path, &typed).unwrap();
        let named = named.expect("named");
        assert_eq!((named.whole().as_str(), named.units(), edition.day), ("EXEMPLINE 500 mg, comprimé", Some((30, "comprimés".to_string())), day("2027-02-02")));
    }
    assert!(matches!(find(&path, THIRTY), Some((None, _))), "a medicine's code the list does not have");
    assert_eq!(find(&path, "4006381333931"), None, "no medicine's code");
    assert_eq!(find(&path, "3400939010008"), None, "a wrong check digit");
    let form = Named { name: "SIROP D’EXEMPLE".into(), form: "sirop".into(), ..Named::default() };
    assert_eq!(form.whole(), "SIROP D’EXEMPLE, sirop");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Files that are not the source's, or hold far fewer boxes, change nothing.
#[test]
fn a_wrong_list_never_takes_the_place_of_a_good_one() {
    let dir = folder("wrong");
    let path = path_in(&dir);
    let (medicines, boxes) = files(5, same);
    let good = renew(&path, &medicines, &boxes, day("2027-02-02")).unwrap();
    let held = std::fs::read(&path).unwrap();
    let tell = |medicines: &[u8], boxes: &[u8]| renew(&path, medicines, boxes, day("2027-03-04")).unwrap_err();
    let page = b"<html><body>Maintenance</body></html>";
    assert!(matches!(tell(page, &boxes), Refused::Columns("CIS_bdpm.txt", _)));
    assert!(matches!(tell(&medicines, page), Refused::Columns("CIS_CIP_bdpm.txt", _)));
    assert!(matches!(tell(&medicines, b""), Refused::Columns("CIS_CIP_bdpm.txt", _)));
    assert!(matches!(tell(&boxes, &medicines), Refused::Columns(..)), "one file for the other");
    let text = String::from_utf8(boxes.clone()).unwrap();
    assert!(matches!(tell(&medicines, text.replace('\n', "\tone more\n").as_bytes()), Refused::Columns(..)), "a column more");
    assert!(matches!(tell(&medicines, text.replace("\t3400", "\t400").as_bytes()), Refused::Codes(_)), "codes of 12 digits");
    assert!(matches!(tell(&medicines, &boxes[..boxes.len() / 2]), Refused::Number(..)), "cut halfway");
    assert!(matches!(tell(MEDICINES, BOXES), Refused::Number(5, _)));
    assert_eq!((edition(&path), std::fs::read(&path).unwrap()), (Some(good), held), "the good list stays");
    // One line that does not read among thousands is passed over.
    let edition = renew(&path, &medicines, format!("{text}a broken line\n").as_bytes(), day("2027-03-04")).unwrap();
    assert_eq!((edition.boxes, edition.day), (good.boxes, day("2027-03-04")));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The shipped list is the measure, whatever is in use: far more boxes, other
/// names or other counts are refused; some boxes gone, renamed or labelled
/// anew are not, and a larger list taken before never shuts the next one out.
#[test]
fn a_list_is_held_against_the_shipped_one() {
    let dir = folder("shipped");
    let path = path_in(&dir);
    let count = edition(&path).unwrap().boxes;
    let take = |(medicines, boxes): (Vec<u8>, Vec<u8>), on: &str| renew(&path, &medicines, &boxes, day(on));
    assert!(matches!(take(files(count, same), "2027-02-01"), Err(Refused::Number(..))), "twice as many");
    assert!(matches!(take(files(0, |_, _, label| Some(("EXEMPLINE".into(), label.into()))), "2027-02-01"), Err(Refused::Other(..))), "one name for all");
    let other_count = |_: usize, name: &str, label: &str| Some((name.to_string(), if count_of(label).is_some() { "plaquette(s) PVC de 7777 comprimé(s)".to_string() } else { label.to_string() }));
    assert!(matches!(take(files(0, other_count), "2027-02-01"), Err(Refused::Other(..))), "one count for all");
    assert!(!path.exists());
    take(files(count * 2 / 5, same), "2027-02-01").expect("larger");
    let on = take(files(0, |rank, name, label| (rank % 20 != 0).then(|| (if rank % 20 == 1 { format!("{name} X") } else { name.to_string() }, label.to_string()))), "2027-03-04").expect("a few gone, a few renamed");
    assert_eq!(edition(&path), Some(on));
    let _ = std::fs::remove_dir_all(&dir);
}

/// One byte of another encoding spoils its own line alone.
#[test]
fn a_wrong_byte_spoils_one_line() {
    let mut text = "a\tcomprimé\nb\tcomprimé\n".as_bytes().to_vec();
    text[0] = 0xe9;
    assert_eq!(text_of(&text), "é\tcomprimÃ©\nb\tcomprimé\n");
    assert_eq!(text_of(b"\xef\xbb\xbfa\r\nb"), "a\r\nb");
}

/// No list of the device's own, one that is broken, cut or older: the
/// shipped one is read.
#[test]
fn a_missing_or_broken_list_leaves_the_shipped_one() {
    let dir = folder("broken");
    let path = path_in(&dir);
    let shipped = edition(&path).expect("nothing here: the shipped one");
    let (medicines, boxes) = files(0, same);
    renew(&path, &medicines, &boxes, day("2026-06-01")).unwrap();
    assert_eq!(edition(&path), Some(shipped), "an older one of the device's");
    let newer = renew(&path, &medicines, &boxes, day("2027-06-01")).unwrap();
    assert_eq!(edition(&path), Some(newer));
    let whole = std::fs::read(&path).unwrap();
    for broken in [&whole[..whole.len() - 20], &whole[..100], b"not a table", b""] {
        std::fs::write(&path, broken).unwrap();
        assert_eq!(edition(&path), Some(shipped), "{} bytes", broken.len());
        assert!(find(&path, THIRTY).is_some());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Asked for when the list in use is a month old, then not again for three
/// days whatever happened, and a month after a renewal; a note from a clock
/// that was wrong holds nothing back.
#[test]
fn a_list_is_asked_for_once_a_month() {
    let dir = folder("turns");
    let path = path_in(&dir);
    let read_on = edition(&path).unwrap().day;
    let after = |days: i64| later(read_on, days);
    assert!(!take_turn(&path, after(3)), "the shipped list is fresh");
    assert!(!take_turn(&path, after(DAYS - 1)));
    assert!(take_turn(&path, after(DAYS)), "a month old");
    assert!(!take_turn(&path, after(DAYS)), "the turn is taken");
    assert!(!take_turn(&path, after(DAYS + AGAIN - 1)));
    assert!(take_turn(&path, after(DAYS + AGAIN)), "after a failure");
    renewed(&path, after(DAYS + AGAIN));
    assert!(!take_turn(&path, after(2 * DAYS)));
    std::fs::write(next_path(&path), "2060-01-01").unwrap();
    assert!(take_turn(&path, after(3 * DAYS)), "a day too far");
    let _ = std::fs::remove_dir_all(&dir);
}
