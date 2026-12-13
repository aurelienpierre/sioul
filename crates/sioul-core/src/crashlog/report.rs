// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The journal a running Sioul keeps beside it, and the report made of it
//! when it stopped (docs/crash-log.md). The journal holds one line per fact,
//! its kind, a tab, then its words, each already cleared (`scrub`): what a
//! crash handler appends at the last moment reads as one more line. The
//! report is the same, laid out for a person, in English as the log is.
//!
//! Standard library alone.

/// Qt's last messages kept.
pub const QT_LINES: usize = 20;
/// The error's lines kept (several errors, or one in several lines).
pub const ERROR_LINES: usize = 80;
/// The places in the code kept for the error (its backtrace).
pub const TRACE_LINES: usize = 60;
/// A report's largest size, in bytes: beyond, it is cut.
pub const MOST_BYTES: usize = 64 * 1024;

/// What the journal says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Journal {
    /// Sioul's version and commit.
    pub sioul: String,
    /// The system and its processor (`linux x86_64`).
    pub system: String,
    /// When this Sioul started, in UTC.
    pub started: String,
    /// The page in view, by its id (`ui-mail`).
    pub page: String,
    /// The step of the start or of the work (`window`, `running`).
    pub step: String,
    /// Qt's last messages, the newest last: "warning default: …".
    pub qt: Vec<String>,
    /// What went wrong: a panic, Qt's fatal message, a signal, Windows' exception.
    pub errors: Vec<String>,
    /// Where in the code the panic was, the innermost first.
    pub trace: Vec<String>,
}

impl Journal {
    /// A Qt message kept, the oldest let go past `QT_LINES`.
    pub fn push_qt(&mut self, line: String) {
        self.qt.push(line);
        if self.qt.len() > QT_LINES {
            let over = self.qt.len() - QT_LINES;
            self.qt.drain(..over);
        }
    }

    /// An error's line kept, up to `ERROR_LINES`.
    pub fn push_error(&mut self, line: String) {
        if self.errors.len() < ERROR_LINES {
            self.errors.push(line);
        }
    }

    /// The journal as it is written: one line per fact, kind and words between a tab.
    pub fn text(&self) -> String {
        let mut text = String::new();
        let mut line = |kind: &str, value: &str| {
            if !value.is_empty() {
                text.push_str(kind);
                text.push('\t');
                text.push_str(value);
                text.push('\n');
            }
        };
        line("sioul", &self.sioul);
        line("system", &self.system);
        line("started", &self.started);
        line("page", &self.page);
        line("step", &self.step);
        for qt in &self.qt {
            line("qt", qt);
        }
        for error in &self.errors {
            line("error", error);
        }
        for place in &self.trace {
            line("trace", place);
        }
        text
    }

    /// A journal read back, what a crash handler appended included; lines
    /// of another kind, or cut by the stop, are left out.
    pub fn read(text: &str) -> Journal {
        let mut journal = Journal::default();
        for line in text.lines() {
            let Some((kind, value)) = line.split_once('\t') else { continue };
            let value = value.to_string();
            match kind {
                "sioul" => journal.sioul = value,
                "system" => journal.system = value,
                "started" => journal.started = value,
                // The last one written is the one that held.
                "page" => journal.page = value,
                "step" => journal.step = value,
                "qt" => journal.push_qt(value),
                "error" => journal.push_error(value),
                "trace" if journal.trace.len() < TRACE_LINES => journal.trace.push(value),
                _ => {}
            }
        }
        journal
    }

    /// The report a person reads, or sends with a bug report: `ended`, when
    /// Sioul stopped (or closed, `went_on`: the error did not stop it). At
    /// most `MOST_BYTES`.
    pub fn report(&self, ended: &str, went_on: bool) -> String {
        let or_none = |value: &str| if value.is_empty() { "none yet".to_string() } else { value.to_string() };
        let mut text = String::new();
        if went_on {
            text.push_str("Sioul met an error and went on; it closed normally later.\n");
        } else {
            text.push_str("Sioul stopped.\n");
        }
        text.push_str(&format!("Sioul {} on {}.\n", or_none(&self.sioul), or_none(&self.system)));
        text.push_str(&format!("Started {}; {} {}.\n", or_none(&self.started), if went_on { "closed" } else { "stopped" }, or_none(ended)));
        text.push_str(&format!("Page: {}\nStep: {}\n", or_none(&self.page), or_none(&self.step)));
        text.push_str("\nWhat went wrong:\n");
        for error in &self.errors {
            text.push_str(&format!("  {error}\n"));
        }
        text.push_str("\nQt's last messages, the newest last:\n");
        if self.qt.is_empty() {
            text.push_str("  none\n");
        }
        for qt in &self.qt {
            text.push_str(&format!("  {qt}\n"));
        }
        if !self.trace.is_empty() {
            text.push_str("\nWhere in the code, the innermost first:\n");
            for place in &self.trace {
                text.push_str(&format!("  {place}\n"));
            }
        }
        text.push_str(
            "\nThis report holds no message, address or name: Sioul's version, the page and the step, Qt's last messages and the error, \
             each line cleared of folders, addresses, links, quoted words and long numbers.\n",
        );
        bounded(text)
    }
}

/// A backtrace's lines from the panic's own place on: the frames of Rust's
/// panic machinery before it left out, at most `TRACE_LINES`.
pub fn innermost(trace: &str) -> Vec<&str> {
    let lines: Vec<&str> = trace.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let machinery = ["rust_begin_unwind", "core::panicking::", "std::panicking::begin_panic", "std::panicking::panic_with_hook", "std::panicking::panic_handler", "std::panicking::rust_panic"];
    let last = lines.iter().take(24).rposition(|l| machinery.iter().any(|m| l.contains(m)));
    let mut from = last.map_or(0, |i| i + 1);
    while lines.get(from).is_some_and(|l| l.starts_with("at ")) {
        from += 1;
    }
    lines[from..].iter().take(TRACE_LINES).copied().collect()
}

/// At most `MOST_BYTES`, cut at a character's end and said.
fn bounded(text: String) -> String {
    if text.len() <= MOST_BYTES {
        return text;
    }
    let said = "\n(The report is cut here: it holds 64 KB at most.)\n";
    let mut at = MOST_BYTES - said.len();
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    format!("{}{said}", &text[..at])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn journal() -> Journal {
        let mut journal = Journal { sioul: "0.5.1 (abcdef12)".into(), system: "linux x86_64".into(), started: "2026-12-13 09:00:00 UTC".into(), ..Journal::default() };
        journal.page = "ui-porch".into();
        journal.page = "ui-mail".into();
        journal.step = "running".into();
        journal.push_qt("info qt.rhi.general: Created OpenGL context".into());
        journal.push_qt("warning default: qrc:/qt/qml/com/aurelienpierre/sioul/qml/MailPage.qml:120: TypeError".into());
        journal
    }

    #[test]
    fn a_journal_reads_back_as_written_and_what_a_handler_appended() {
        let mut written = journal();
        let mut text = written.text();
        // A signal's handler appends its line, then the process stops.
        text.push_str("error\tsignal SIGSEGV: a memory fault\n");
        // A line cut by the stop, and an unknown kind, are left out.
        text.push_str("unknown\twhatever\nerr");
        let read = Journal::read(&text);
        written.errors.push("signal SIGSEGV: a memory fault".into());
        assert_eq!(read, written);
    }

    #[test]
    fn qt_s_lines_and_the_error_s_are_bounded() {
        let mut journal = journal();
        for n in 0..QT_LINES + 5 {
            journal.push_qt(format!("warning default: {n}"));
        }
        assert_eq!(journal.qt.len(), QT_LINES);
        assert_eq!(journal.qt.last().map(String::as_str), Some(format!("warning default: {}", QT_LINES + 4).as_str()), "the newest kept");
        for n in 0..ERROR_LINES + 5 {
            journal.push_error(format!("error {n}"));
        }
        assert_eq!(journal.errors.len(), ERROR_LINES);
        let mut text = journal.text();
        for n in 0..TRACE_LINES + 5 {
            text.push_str(&format!("trace\t{n}: sioul_app::f\n"));
        }
        assert_eq!(Journal::read(&text).trace.len(), TRACE_LINES);
    }

    #[test]
    fn the_report_says_version_page_step_qt_and_the_error() {
        let mut journal = journal();
        journal.push_error("Rust panic on the thread main at crates/sioul-app/src/mail.rs:120:5: called `Option::unwrap()` on a `None` value".into());
        journal.trace.push("12: sioul_app::mail::open".into());
        let report = journal.report("2026-12-13 09:42:00 UTC", false);
        for said in [
            "Sioul stopped.",
            "Sioul 0.5.1 (abcdef12) on linux x86_64.",
            "Started 2026-12-13 09:00:00 UTC; stopped 2026-12-13 09:42:00 UTC.",
            "Page: ui-mail",
            "Step: running",
            "  Rust panic on the thread main at crates/sioul-app/src/mail.rs:120:5",
            "  warning default: qrc:/qt/qml/com/aurelienpierre/sioul/qml/MailPage.qml:120: TypeError",
            "  12: sioul_app::mail::open",
        ] {
            assert!(report.contains(said), "{said}:\n{report}");
        }
        let went_on = journal.report("2026-12-13 18:00:00 UTC", true);
        assert!(went_on.starts_with("Sioul met an error and went on") && went_on.contains("closed 2026-12-13 18:00:00 UTC"), "{went_on}");
    }

    #[test]
    fn a_backtrace_begins_at_the_panic_s_own_place() {
        let trace = "   0: <sioul_core::crashlog::Recorder>::panicked\n   1: std::panicking::panic_with_hook\n             at /rustc/abc/library/std/src/panicking.rs:842:13\n   2: __rustc::rust_begin_unwind\n   3: core::panicking::panic_fmt\n             at /rustc/abc/library/core/src/panicking.rs:75:14\n   4: sioul_app::mail::open\n             at ./crates/sioul-app/src/mail.rs:120:5\n   5: std::panicking::catch_unwind::do_call\n";
        assert_eq!(innermost(trace), ["4: sioul_app::mail::open", "at ./crates/sioul-app/src/mail.rs:120:5", "5: std::panicking::catch_unwind::do_call"]);
        assert_eq!(innermost("0: main\n1: start\n"), ["0: main", "1: start"], "no machinery: all of it");
        assert_eq!(innermost(&"9: f\n".repeat(TRACE_LINES + 5)).len(), TRACE_LINES);
    }

    #[test]
    fn a_report_is_never_larger_than_its_bound() {
        let mut journal = journal();
        for n in 0..ERROR_LINES {
            journal.push_error(format!("{n} {}", "é".repeat(1000)));
        }
        let report = journal.report("now", false);
        assert!(report.len() <= MOST_BYTES, "{}", report.len());
        assert!(report.ends_with("(The report is cut here: it holds 64 KB at most.)\n"));
    }
}
