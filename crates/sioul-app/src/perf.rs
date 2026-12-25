// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What the person waits for at the start, measured (docs/building.md,
//! "Timing lines"; docs/android.md, "Starting"): the lines `sioul-perf: shown:`
//! say when the first page's views were filled and then drawn, from the
//! last view this device kept (`lastview`) or fresh; the lines `sioul-perf:
//! job` say each run of the window's jobs (`backend::coalesced`) in the
//! first minute, how long it took, on which thread, and who asked for it
//! since its last run (each asker by its file and line, `#[track_caller]`).
//! Counts, times and places in Sioul's own sources only: never a name, a
//! title or an address.

use std::collections::BTreeSet;
use std::panic::Location;
use std::sync::Mutex;
use std::time::Duration;

/// How long after the start the jobs' runs are said, each one; after it,
/// only a run that took `SLOW` or more.
pub(crate) const FIRST_MINUTE: Duration = Duration::from_secs(60);

/// A run said whenever it comes, after the first minute too.
pub(crate) const SLOW: Duration = Duration::from_secs(1);

/// The askers kept for one run's line, at most: a job asked a thousand
/// times between two runs keeps its count, not a thousand places.
const ASKERS: usize = 32;

/// A view of the first page the start is measured by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum View {
    /// The Porch's lanes (`Sioul::porch`).
    Porch,
    /// The Tasks page's lists (`Sioul::tasks`).
    Tasks,
    /// The agenda's overlaps of the next two weeks, on the Porch (`Sioul::overlaps`).
    Overlaps,
    /// The agenda's days (`Sioul::agenda`).
    Agenda,
}

impl View {
    /// Its words in a line.
    fn words(self) -> &'static str {
        match self {
            View::Porch => "the Porch",
            View::Tasks => "the tasks' lists",
            View::Overlaps => "the Porch's overlaps",
            View::Agenda => "the agenda's days",
        }
    }

    /// The word the window gives it by (main.qml, `sioul.shown(…)`).
    pub(crate) fn from_word(word: &str) -> Option<View> {
        match word {
            "porch" => Some(View::Porch),
            "tasks" => Some(View::Tasks),
            "overlaps" => Some(View::Overlaps),
            "agenda" => Some(View::Agenda),
            _ => None,
        }
    }
}

/// The first page's views as they came, for their lines (`Shared::start`):
/// each line said once per process.
#[derive(Default)]
pub(crate) struct Start {
    /// The lines said already.
    said: Mutex<BTreeSet<String>>,
    /// The views that show the last view kept (`lastview`), until their fresh one comes.
    kept: Mutex<BTreeSet<View>>,
}

impl Start {
    /// `view` set on the window, from the last view kept (`kept`) or fresh,
    /// `after` the start: its line, the first time it is so.
    pub(crate) fn filled(&self, view: View, kept: bool, after: Duration) -> Option<String> {
        if let Ok(mut showing) = self.kept.lock() {
            if kept {
                showing.insert(view);
            } else {
                showing.remove(&view);
            }
        }
        self.once(format!("{} filled {}", view.words(), from(kept)), after)
    }

    /// `view` drawn by the window (the frame after it was filled), `after`
    /// the start: its line, the first time it is drawn from the last view
    /// kept, and the first time it is drawn fresh.
    pub(crate) fn drawn(&self, view: View, after: Duration) -> Option<String> {
        let kept = self.kept.lock().is_ok_and(|showing| showing.contains(&view));
        self.once(format!("{} drawn {}", view.words(), from(kept)), after)
    }

    /// Whether `view` shows the last view kept now (and its acts wait for the fresh one).
    pub(crate) fn shows_kept(&self, view: View) -> bool {
        self.kept.lock().is_ok_and(|showing| showing.contains(&view))
    }

    /// `view` no longer shows the last view kept (taken away, `lastview::STALE_AT_MOST`).
    pub(crate) fn forget_kept(&self, view: View) {
        if let Ok(mut showing) = self.kept.lock() {
            showing.remove(&view);
        }
    }

    fn once(&self, what: String, after: Duration) -> Option<String> {
        let mut said = self.said.lock().ok()?;
        let line = format!("sioul-perf: shown: {what} {} ms after the start", after.as_millis());
        said.insert(what).then_some(line)
    }
}

fn from(kept: bool) -> &'static str {
    if kept { "from the last view" } else { "fresh" }
}

/// `view` set on the window (from the last view kept or fresh): said once.
pub(crate) fn filled(start: &Start, view: View, kept: bool) {
    if let Some(line) = start.filled(view, kept, crate::since_start()) {
        eprintln!("{line}");
    }
}

/// `view` drawn by the window: said once, from the last view and fresh.
pub(crate) fn drawn(start: &Start, view: View) {
    if let Some(line) = start.drawn(view, crate::since_start()) {
        eprintln!("{line}");
    }
}

/// Who asked a job since its last run (`backend::Job`), kept during the
/// first minute only: the place of each ask, at most `ASKERS`, and their count.
#[derive(Default)]
pub(crate) struct Askers {
    places: Mutex<(Vec<&'static Location<'static>>, usize)>,
}

impl Askers {
    /// An ask from `place`, `after` the start.
    pub(crate) fn asked(&self, place: &'static Location<'static>, after: Duration) {
        if after > FIRST_MINUTE {
            return;
        }
        if let Ok(mut places) = self.places.lock() {
            places.1 += 1;
            if places.0.len() < ASKERS {
                places.0.push(place);
            }
        }
    }

    /// The asks since the last run, taken for its line.
    pub(crate) fn take(&self) -> (Vec<&'static Location<'static>>, usize) {
        self.places.lock().map(|mut places| std::mem::take(&mut *places)).unwrap_or_default()
    }
}

/// The line of one run of the job `name`, which took `took` on the thread
/// `thread`, ending `after` the start, asked `count` times since its last
/// run from `places` (the first `ASKERS`); none after the first minute
/// unless it took `SLOW` or more.
pub(crate) fn job_line(name: &str, took: Duration, thread: &str, after: Duration, places: &[&'static Location<'static>], count: usize) -> Option<String> {
    if after > FIRST_MINUTE && took < SLOW {
        return None;
    }
    // Each place once, in the order of its first ask, with its count.
    let mut seen: Vec<(String, usize)> = Vec::new();
    for place in places {
        let file = place.file().rsplit(['/', '\\']).next().unwrap_or_default();
        let at = format!("{file}:{}", place.line());
        match seen.iter_mut().find(|(known, _)| *known == at) {
            Some((_, n)) => *n += 1,
            None => seen.push((at, 1)),
        }
    }
    let mut askers: Vec<String> = seen.into_iter().map(|(at, n)| if n > 1 { format!("{at} ×{n}") } else { at }).collect();
    if count > places.len() {
        askers.push(format!("{} more", count - places.len()));
    }
    let asked = if askers.is_empty() { String::from("its asks not kept (after the first minute)") } else { format!("asked {count} times since its last run: {}", askers.join(", ")) };
    Some(format!("sioul-perf: job {name}: {} ms on thread {thread}, ended {} ms after the start, {asked}", took.as_millis(), after.as_millis()))
}

/// One run of the job `name` said (`job_line`), on this thread.
pub(crate) fn job_ran(name: &str, took: Duration, asks: &(Vec<&'static Location<'static>>, usize)) {
    let thread = std::thread::current();
    if let Some(line) = job_line(name, took, thread.name().unwrap_or("unnamed"), crate::since_start(), &asks.0, asks.1) {
        eprintln!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first page's lines: each said once, from the last view and then
    /// fresh, the drawn line following what the view shows now.
    #[test]
    fn the_first_page_s_lines_are_said_once_each() {
        let start = Start::default();
        let ms = Duration::from_millis;
        assert_eq!(start.filled(View::Porch, true, ms(80)).as_deref(), Some("sioul-perf: shown: the Porch filled from the last view 80 ms after the start"));
        assert!(start.shows_kept(View::Porch));
        assert_eq!(start.drawn(View::Porch, ms(1060)).as_deref(), Some("sioul-perf: shown: the Porch drawn from the last view 1060 ms after the start"));
        assert_eq!(start.drawn(View::Porch, ms(1100)), None, "said once");
        assert_eq!(start.filled(View::Porch, false, ms(2400)).as_deref(), Some("sioul-perf: shown: the Porch filled fresh 2400 ms after the start"));
        assert!(!start.shows_kept(View::Porch), "the fresh view replaced it");
        assert_eq!(start.drawn(View::Porch, ms(2450)).as_deref(), Some("sioul-perf: shown: the Porch drawn fresh 2450 ms after the start"));
        assert_eq!(start.filled(View::Porch, false, ms(9000)), None, "a later refresh says nothing");
        // A view with no last view: fresh at once.
        assert_eq!(start.filled(View::Tasks, false, ms(7000)).as_deref(), Some("sioul-perf: shown: the tasks' lists filled fresh 7000 ms after the start"));
        assert!(!start.shows_kept(View::Tasks));
        start.filled(View::Overlaps, true, ms(90));
        start.forget_kept(View::Overlaps);
        assert!(!start.shows_kept(View::Overlaps), "taken away");
        assert_eq!(View::from_word("agenda"), Some(View::Agenda));
        assert_eq!(View::from_word("Agenda"), None);
    }

    /// A job's line: its time, its thread, and each asker once with its
    /// count, in the order of the first ask; nothing after the first minute
    /// unless the run was slow.
    #[test]
    fn a_job_s_line_names_its_askers_by_place() {
        let askers = Askers::default();
        let here: &'static Location<'static> = Location::caller();
        let there: &'static Location<'static> = Location::caller();
        for place in [here, there, here] {
            askers.asked(place, Duration::from_secs(2));
        }
        askers.asked(here, Duration::from_secs(61));
        let asks = askers.take();
        assert_eq!(asks.1, 3, "the ask after the first minute is not counted");
        assert_eq!(askers.take().1, 0, "taken once");
        let line = job_line("agenda", Duration::from_millis(27), "backend", Duration::from_millis(3400), &asks.0, asks.1).unwrap();
        let (a, b) = (format!("perf.rs:{}", here.line()), format!("perf.rs:{}", there.line()));
        assert_eq!(line, format!("sioul-perf: job agenda: 27 ms on thread backend, ended 3400 ms after the start, asked 3 times since its last run: {a} ×2, {b}"));
        assert_eq!(job_line("agenda", Duration::from_millis(27), "backend", Duration::from_secs(61), &[], 0), None, "quiet after the first minute");
        assert!(job_line("views", Duration::from_millis(1500), "backend", Duration::from_secs(300), &[], 0).is_some_and(|l| l.contains("1500 ms")), "a slow run is always said");
        // Past the places kept: the rest counted.
        let many = Askers::default();
        for _ in 0..(ASKERS + 5) {
            many.asked(here, Duration::ZERO);
        }
        let asks = many.take();
        let line = job_line("work", Duration::ZERO, "backend", Duration::ZERO, &asks.0, asks.1).unwrap();
        assert!(line.ends_with(&format!("{a} ×{ASKERS}, 5 more")), "{line}");
    }

    /// On a phone these lines reach logcat under the tag `sioul`: Android
    /// throws a program's error output away, and android/main.cpp sends it
    /// there (a pipe over the standard output and error, one thread writing
    /// each line to the log), first of everything at each process's start,
    /// before any Rust runs. The 15 December logcat of the installed build
    /// held the `sioul-perf:` lines; this keeps that path from going.
    #[test]
    fn the_phone_s_error_output_goes_to_logcat() {
        // A function's text in main.cpp, from its head to its closing brace.
        fn body(head: &str) -> &'static str {
            let main = include_str!("../../../android/main.cpp");
            let at = main.find(head).unwrap_or_else(|| panic!("{head} in main.cpp"));
            let rest = &main[at..];
            &rest[..rest.find("\n}\n").expect("its end")]
        }
        let redirect = body("void sendOutputToLogcat()");
        let pipe = redirect.find("pipe(logPipe)").expect("a pipe");
        for fd in ["STDOUT_FILENO", "STDERR_FILENO"] {
            assert!(redirect.find(&format!("dup2(logPipe[1], {fd});")).is_some_and(|at| at > pipe), "{fd} over the pipe: {redirect}");
        }
        assert!(redirect.contains("pthread_create(&thread, nullptr, forwardLines, nullptr)"), "{redirect}");
        let lines = body("void *forwardLines(void *)");
        assert!(lines.contains("fdopen(logPipe[0], \"r\")") && lines.contains("while (fgets(line, sizeof line, lines))") && lines.contains("__android_log_write(ANDROID_LOG_INFO, \"sioul\", line);"), "{lines}");
        // First of the start, before the folders and before Rust is first called.
        let start = body("void initialize(JNIEnv *env, jobject context)");
        let sent = start.find("sendOutputToLogcat();").expect("the start sends the output to logcat");
        assert!(start.find("sioul_android_init(").is_some_and(|at| at > sent) && start.find("setFolders(").is_some_and(|at| at > sent), "{start}");
        assert!(body("int main(int, char *[])").contains("initialize("), "the window's start goes through it");
    }
}
