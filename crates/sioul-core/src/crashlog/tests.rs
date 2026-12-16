// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The crash log (docs/crash-log.md): a stop on an error leaves a report
//! that the next start names once; a stop without one, or a clean close,
//! leaves nothing to name; five reports at most, each bounded; a forced
//! panic, an abort and (on Windows) an access violation write their line in
//! a process of their own; and no report holds a personal string of a
//! seeded profile. Made-up people and places.

use super::*;
use std::process::Stdio;

/// A fresh folder of this test's own.
fn scratch(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("sioul-crashlog-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
}

/// A made-up person's profile: their folders and what they keep there.
struct Seeded {
    base: PathBuf,
}

/// What the profile holds that no report may hold, whatever its case.
const PERSONAL: [&str; 9] = ["Jeanne", "Exemple", "jexemple", "jeanne.exemple@example.org", "06 12 34 56 78", "0612345678", "Loyer de novembre", "Maître Martin", "FR76 3000 6000"];

impl Seeded {
    fn new(name: &str) -> Seeded {
        let base = scratch(name).join("home").join("jexemple");
        for (path, text) in [
            (".config/sioul/config.toml", "[[account]]\nid = \"perso\"\naddress = \"jeanne.exemple@example.org\"\nname = \"Jeanne Exemple\"\n"),
            (".local/share/sioul/contacts/perso/a1.vcf", "BEGIN:VCARD\nFN:Jeanne Exemple\nTEL:06 12 34 56 78\nEND:VCARD\n"),
            (".local/share/sioul/mail/perso/INBOX/1.eml", "Subject: Loyer de novembre\nFrom: jeanne.exemple@example.org\n\nIBAN FR76 3000 6000 0112 3456 7890 189\n"),
            ("Notes/Lettre à Maître Martin.md", "# Lettre à Maître Martin\n"),
        ] {
            let place = base.join(path);
            std::fs::create_dir_all(place.parent().unwrap()).unwrap();
            std::fs::write(place, text).unwrap();
        }
        Seeded { base }
    }

    fn scrubber(&self) -> Scrubber {
        let (config, data, state, cache) = (self.base.join(".config/sioul"), self.base.join(".local/share/sioul"), self.base.join(".local/state/sioul"), self.base.join(".cache/sioul"));
        Scrubber::new(&[(&config, "<config>"), (&data, "<data>"), (&state, "<state>"), (&cache, "<cache>"), (&self.base, "~")], Some("jexemple"))
    }

    fn log(&self) -> PathBuf {
        self.base.join(".local/state/sioul/log")
    }

    /// The forms in which the profile's strings could reach a Qt message or a panic.
    fn said_by_qt_and_rust(&self) -> Vec<String> {
        let note = self.base.join("Notes/Lettre à Maître Martin.md");
        let mail = self.base.join(".local/share/sioul/mail/perso/INBOX/1.eml");
        vec![
            format!("QIODevice::read (QFile, \"{}\"): device not open", note.display()),
            format!("cannot open {}: denied", mail.display()),
            format!("QML Image: Cannot open: file://{}/.cache/sioul/faces/jeanne.exemple@example.org.png", self.base.display()),
            "qrc:/qt/qml/com/aurelienpierre/sioul/qml/MailPage.qml:120: TypeError: Cannot read property 'Loyer de novembre' of undefined".to_string(),
            // A name between nothing cannot be told from other words: Sioul's own lines never reach the log (docs/crash-log.md).
            "no contact for <jeanne.exemple@example.org>, tel:+33612345678".to_string(),
            "call back 06 12 34 56 78 about the IBAN FR76 3000 6000 0112 3456 7890 189".to_string(),
            format!("{:?}", ("Jeanne Exemple", "Loyer de novembre", "Lettre à Maître Martin")),
            "byte index 2 is not a char boundary; it is inside 'î' (bytes 1..3) of `Maître Martin`".to_string(),
            "the folder of JEXEMPLE is gone".to_string(),
        ]
    }

    /// Every file of the log, read, and the strings of the profile none of them may hold.
    fn assert_nothing_personal(&self) {
        let mut read = 0;
        for entry in std::fs::read_dir(self.log()).unwrap() {
            let path = entry.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap().to_lowercase();
            for personal in PERSONAL {
                assert!(!text.contains(&personal.to_lowercase()), "{personal} in {}:\n{text}", path.display());
            }
            read += 1;
        }
        assert!(read > 0, "a report to read");
    }
}

/// A test of this module run alone in a process of its own, `folder` given;
/// how it ended. Never waited for more than two minutes.
fn run_alone(test: &str, folder: &Path) -> std::process::ExitStatus {
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", &format!("crashlog::tests::{test}"), "--test-threads=1"])
        .env("SIOUL_CRASH_TEST_FOLDER", folder)
        // A crash leaves no core file of the test program.
        .env_remove(crate::coredump::ALLOW)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let began = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        if began.elapsed() > Duration::from_secs(120) {
            let _ = child.kill();
            panic!("{test} did not end");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The folder the parent test gave (`run_alone`).
fn given_folder() -> PathBuf {
    PathBuf::from(std::env::var_os("SIOUL_CRASH_TEST_FOLDER").expect("run by its parent test, with SIOUL_CRASH_TEST_FOLDER"))
}

#[test]
fn a_stop_on_an_error_is_named_once_at_the_next_start() {
    let folder = scratch("named");
    let (recorder, last) = Recorder::begin(&folder, Scrubber::default(), "0.5.1 (abcdef12)");
    assert!(last.is_none(), "nothing before");
    recorder.page("ui-mail");
    recorder.step("running");
    recorder.qt(4, "qt.rhi.general", "Created OpenGL context");
    recorder.qt(1, "default", "qrc:/qt/qml/com/aurelienpierre/sioul/qml/MailPage.qml:120: TypeError");
    recorder.error("Rust panic on the thread main at crates/sioul-app/src/mail.rs:120:5: called `Option::unwrap()` on a `None` value");
    // Sioul stops here: no finish.
    drop(recorder);
    let (again, named) = Recorder::begin(&folder, Scrubber::default(), "0.5.1 (abcdef12)");
    let named = named.expect("the report of the stop");
    assert!(named.file_name().unwrap().to_string_lossy().starts_with("crash-"), "{}", named.display());
    let report = std::fs::read_to_string(&named).unwrap();
    for said in ["Sioul stopped.", "Sioul 0.5.1 (abcdef12) on ", "Page: ui-mail", "Step: running", "info qt.rhi.general: Created OpenGL context", "MailPage.qml:120: TypeError", "crates/sioul-app/src/mail.rs:120:5"] {
        assert!(report.contains(said), "{said}:\n{report}");
    }
    // The new journal is this Sioul's own, empty of the last one's error.
    assert!(again.journal().errors.is_empty());
    assert!(std::fs::read_to_string(folder.join(LIVE)).unwrap().starts_with("sioul\t0.5.1 (abcdef12)\n"));
    again.finish();
    let (_, next) = Recorder::begin(&folder, Scrubber::default(), "0.5.1 (abcdef12)");
    assert!(next.is_none(), "named once");
    assert_eq!(reports(&folder), vec![named]);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The page in view and Qt's messages are written by the journal's own
/// thread, never by the thread that says them (the window's: perf, 16
/// December 2026, the journal written seven times on the window's thread in
/// five idle minutes); the step at once, on the caller's.
#[test]
fn the_page_and_qt_s_messages_are_written_off_the_caller_s_thread() {
    let folder = scratch("behind");
    let (recorder, _) = Recorder::begin(&folder, Scrubber::default(), "0.5.1");
    recorder.page("ui-texts");
    let began = Instant::now();
    while !std::fs::read_to_string(folder.join(LIVE)).unwrap_or_default().contains("ui-texts") {
        assert!(began.elapsed() < Duration::from_secs(30), "the page never written");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(recorder.lock().saved_by, "crash-log", "written by the journal's own thread");
    std::thread::sleep(GAP);
    recorder.qt(1, "default", "a warning");
    let began = Instant::now();
    while !std::fs::read_to_string(folder.join(LIVE)).unwrap_or_default().contains("a warning") {
        assert!(began.elapsed() < Duration::from_secs(30), "Qt's message never written");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(recorder.lock().saved_by, "crash-log");
    recorder.step("running");
    assert!(std::fs::read_to_string(folder.join(LIVE)).unwrap().contains("running"), "the step at once");
    assert_ne!(recorder.lock().saved_by, "crash-log", "on the caller's thread");
    recorder.finish();
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_stop_without_an_error_and_a_clean_close_name_nothing() {
    let folder = scratch("silent");
    let (recorder, _) = Recorder::begin(&folder, Scrubber::default(), "0.5.1");
    recorder.page("ui-porch");
    // Ended by the system (a phone's app swiped away, the power gone): no error in the journal.
    drop(recorder);
    let (recorder, named) = Recorder::begin(&folder, Scrubber::default(), "0.5.1");
    assert!(named.is_none());
    assert!(reports(&folder).is_empty(), "nothing kept");
    recorder.finish();
    assert!(!folder.join(LIVE).exists(), "a clean close takes its journal away");
    // An error Sioul went on after: its report kept at the close, never named.
    let (recorder, _) = Recorder::begin(&folder, Scrubber::default(), "0.5.1");
    recorder.error("Rust panic on the thread sync at crates/sioul-sync/src/imap.rs:12:5: a test");
    recorder.finish();
    let kept = reports(&folder);
    assert_eq!(kept.len(), 1);
    assert!(std::fs::read_to_string(&kept[0]).unwrap().starts_with("Sioul met an error and went on"));
    let (_, named) = Recorder::begin(&folder, Scrubber::default(), "0.5.1");
    assert!(named.is_none(), "a close is no stop");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn five_reports_at_most_each_bounded_and_the_journal_too() {
    let folder = scratch("bounded");
    for day in 1..=8 {
        std::fs::write(folder.join(format!("crash-200001{day:02}-120000.txt")), "Sioul stopped.\n").unwrap();
    }
    // Not a report: left alone.
    std::fs::write(folder.join("sioul.log"), "a log\n").unwrap();
    let (recorder, _) = Recorder::begin(&folder, Scrubber::default(), "0.5.1");
    let kept: Vec<String> = reports(&folder).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(kept, (4..=8).map(|day| format!("crash-200001{day:02}-120000.txt")).collect::<Vec<_>>(), "the five newest");
    assert!(folder.join("sioul.log").exists());
    // A flood of Qt's messages and errors: the journal and the report stay bounded.
    for n in 0..500 {
        recorder.qt(1, "default", &format!("{n} {}", "a long warning ".repeat(40)));
        recorder.error(&format!("{n} {}", "an error said at length ".repeat(40)));
    }
    let journal = std::fs::metadata(folder.join(LIVE)).unwrap().len() as usize;
    assert!(journal <= MOST_BYTES * 2, "the journal: {journal} bytes");
    drop(recorder);
    let (_, named) = Recorder::begin(&folder, Scrubber::default(), "0.5.1");
    let named = named.unwrap();
    assert!(std::fs::metadata(&named).unwrap().len() as usize <= MOST_BYTES, "the report");
    assert_eq!(reports(&folder).len(), KEPT);
    assert_eq!(reports(&folder).last(), Some(&named), "the newest kept");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
#[ignore = "run by a_forced_panic_writes_the_log_and_the_next_start_names_it, in a process of its own"]
fn panics_in_a_process_of_its_own() {
    let folder = given_folder();
    // The log is the profile's `.local/state/sioul/log`.
    let seeded = Seeded { base: folder.ancestors().nth(4).unwrap().to_path_buf() };
    let (recorder, _) = Recorder::begin(&folder, seeded.scrubber(), "0.5.1 (abcdef12)");
    hook_panics(Arc::clone(&recorder));
    recorder.page("ui-mail");
    recorder.step("running");
    for said in seeded.said_by_qt_and_rust() {
        recorder.qt(1, "default", &said);
    }
    // A worker's panic, its words holding the person's strings as Rust's Debug writes them.
    let subject = ("Jeanne Exemple <jeanne.exemple@example.org>", "Loyer de novembre", seeded.base.join("Notes/Lettre à Maître Martin.md"));
    let _ = std::thread::Builder::new().name("mail".into()).spawn(move || panic!("no draft for {subject:?}")).unwrap().join();
    // Then Sioul stops before it closes.
    std::process::exit(7);
}

#[test]
fn a_forced_panic_writes_the_log_and_the_next_start_names_it() {
    let seeded = Seeded::new("panic");
    let folder = seeded.log();
    let status = run_alone("panics_in_a_process_of_its_own", &folder);
    assert_eq!(status.code(), Some(7), "{status:?}");
    let (_, named) = Recorder::begin(&folder, seeded.scrubber(), "0.5.1 (abcdef12)");
    let report = std::fs::read_to_string(named.expect("the panic named at the next start")).unwrap();
    for said in ["Sioul stopped.", "Page: ui-mail", "Step: running", "Rust panic on the thread mail at ", "tests.rs:", "no draft for (\"…\", \"…\", \"…\")", "MailPage.qml:120: TypeError", "Where in the code"] {
        assert!(report.contains(said), "{said}:\n{report}");
    }
    seeded.assert_nothing_personal();
    let _ = std::fs::remove_dir_all(seeded.base.parent().unwrap().parent().unwrap());
}

#[test]
fn a_report_holds_no_personal_string_of_a_seeded_profile() {
    let seeded = Seeded::new("seeded");
    let folder = seeded.log();
    let (recorder, _) = Recorder::begin(&folder, seeded.scrubber(), "0.5.1 (abcdef12)");
    for said in seeded.said_by_qt_and_rust() {
        recorder.qt(2, "qt.qpa", &said);
        recorder.error(&said);
    }
    recorder.page("ui-contacts");
    drop(recorder);
    let (recorder, named) = Recorder::begin(&folder, seeded.scrubber(), "0.5.1 (abcdef12)");
    assert!(named.is_some());
    // And a report kept at a clean close.
    recorder.error(&seeded.said_by_qt_and_rust().join(" "));
    recorder.finish();
    assert_eq!(reports(&folder).len(), 2);
    seeded.assert_nothing_personal();
    // The shape of the errors stays, for whoever reads the report.
    let report = std::fs::read_to_string(&reports(&folder)[0]).unwrap();
    for said in ["<data>/mail/…: denied", "file:…", "<address>", "tel:…", "<number>", "the folder of <user> is gone", "'…' of undefined"] {
        assert!(report.contains(said), "{said}:\n{report}");
    }
    let _ = std::fs::remove_dir_all(seeded.base.parent().unwrap().parent().unwrap());
}

#[cfg(unix)]
#[test]
#[ignore = "run by an_abort_writes_its_signal_s_line, in a process of its own"]
fn aborts_in_a_process_of_its_own() {
    let folder = given_folder();
    let (recorder, _) = Recorder::begin(&folder, Scrubber::default(), "0.5.1");
    assert!(arm(&recorder));
    assert!(!arm(&recorder), "once per process");
    recorder.step("window");
    std::process::abort();
}

#[cfg(unix)]
#[test]
fn an_abort_writes_its_signal_s_line() {
    use std::os::unix::process::ExitStatusExt;
    let folder = scratch("abort");
    let status = run_alone("aborts_in_a_process_of_its_own", &folder);
    assert_eq!(status.signal(), Some(libc::SIGABRT), "ended by the signal, as without Sioul's handler: {status:?}");
    let (_, named) = Recorder::begin(&folder, Scrubber::default(), "0.5.1");
    let report = std::fs::read_to_string(named.expect("the abort named")).unwrap();
    assert!(report.contains("signal SIGABRT: the program ended itself (abort)") && report.contains("Step: window"), "{report}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[cfg(windows)]
#[test]
#[ignore = "run by an_access_violation_writes_its_line, in a process of its own"]
fn faults_in_a_process_of_its_own() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetErrorMode(mode: u32) -> u32;
    }
    let folder = given_folder();
    let (recorder, _) = Recorder::begin(&folder, Scrubber::default(), "0.5.1");
    assert!(arm(&recorder));
    recorder.step("window");
    // SAFETY: Windows' own error mode: no dialog for the fault below (SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX).
    unsafe { SetErrorMode(0x0001 | 0x0002) };
    // SAFETY: none: an access violation on purpose, at an address no program holds.
    unsafe { std::ptr::write_volatile(0x10 as *mut u8, 1) };
}

#[cfg(windows)]
#[test]
fn an_access_violation_writes_its_line() {
    let folder = scratch("fault");
    let status = run_alone("faults_in_a_process_of_its_own", &folder);
    assert!(!status.success(), "{status:?}");
    let (_, named) = Recorder::begin(&folder, Scrubber::default(), "0.5.1");
    let report = std::fs::read_to_string(named.expect("the fault named")).unwrap();
    assert!(report.contains("Windows exception 0xC0000005 (an access violation) at ") && report.contains("Step: window"), "{report}");
    let _ = std::fs::remove_dir_all(&folder);
}
