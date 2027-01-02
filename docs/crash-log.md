# The crash log

When Sioul stops on an error, it leaves a plain text report on the device, and the next start names it on the Porch: "Sioul stopped last time. The report is here: …", with **Copy** (the whole report, for a bug report), **Open** and a close. Nobody needs the system's event viewer, a crash collector or logcat to say what happened. The same on Linux, Windows, macOS and Android (13 December 2026, from the field reports of 0.2.0, 7–8 December).

## What a report holds

- Sioul's version and commit, the system and its processor.
- When this Sioul started and when it stopped (UTC).
- **The page** in view, by its id (`ui-mail`, main.qml's `pageNames`), and **the step** of the start or of the work: `start`, `store` (what Sioul keeps being opened), `gate` (the screen before the window), `application`, `window` (the window loading), `running`, `closing`.
- **Qt's last messages**, twenty at most, the newest last: Qt's own words and the QML engine's errors with their file and line (`qrc:/qt/qml/com/aurelienpierre/sioul/qml/MailPage.qml:120: TypeError: …`), the graphics backend's lines among them.
- **The error**: a Rust panic (its thread, its place in the code, its words, then where in the code it was, the panic machinery left out), Qt's fatal message, a signal on Linux, macOS and Android (SIGSEGV, SIGBUS, SIGFPE, SIGILL, SIGABRT), Windows' unhandled exception (its code in words and the module it lay in, `Qt6Quick.dll+0x1a2b3c`) or the C runtime's abort.

## What it never holds

No message, address or name. Each line is cleared before it reaches the disk (`crashlog::Scrubber`):

- Sioul's folders become their place and the next folder alone (`<data>/notes/…`), the home `~/…` (a hidden folder of it kept: `~/.local/…`), any other folder its first one (`/media/…`, `C:\Users\…`); the system's folders stay whole (`/usr/…`, `C:\Program Files\…`), and so do Sioul's own sources (`crates/sioul-app/src/mail.rs:120:5`) and a crate's (`<crates>/tokio-1.48.0/src/lib.rs:12:5`).
- Mail addresses become `<address>`, links their scheme alone (`https:…`, `file:…`, `tel:…`), but Sioul's own resources (`qrc:/…`).
- Whatever lies between quotes of any kind becomes `…` (a subject, a name, a file's name in Rust's `{:?}` or in Qt's messages), but Rust's own words in backquotes (`` `Option::unwrap()` ``, `` `None` ``).
- Runs of six digits or more, spaces, dots and dashes between them allowed (a phone number, an account number, a date), become `<number>`; a hexadecimal address stays.
- The account's name becomes `<user>`.
- Each line is one line, 300 characters at most.

A name written between nothing cannot be told from other words. So two kinds of lines never enter the log at all: the window's own `console.log` lines (Qt's category `qml`), which may name what a page shows, and web pages' (`js`). Rust's own lines on the error output are not kept either. What remains is code's words: Qt's, the QML engine's, Rust's.

## The system's own log

What Sioul writes on its error output lands outside what it seals: in the session's journal on a Linux desktop, in logcat on a phone, in plain text both times. Since 30 December 2026 nothing of the person's goes there:

- **One door**, `sioul_core::logline`: `eprintln!` in sioul-core, sioul-sync, sioul-learn and sioul-app is `logline::said` (a macro at each crate's root), which clears each line as above, never cuts it, and takes out a file's name whole even when it holds spaces or a colon. The measures (`sioul-perf`) keep their numbers.
- **The lines themselves name nothing**: "an account", a folder's place (`logline::file`), counts and codes. A name between nothing cannot be cleared, so the line never holds it. A refused password's words stay in `hosts.toml`, sealed.
- **Panics and Qt's messages** (cpp/crashlog.cpp) go through the same door; a web page's line (`js`) stops there, since its words are the page's. On a phone, an exception of Java's met from C++ says its class alone (`threw`, android/main.cpp). The window's checks (`SIOUL_GRAB…`), on made-up people, read theirs whole.
- **On a phone, Java's lines** give an error's kind (`Plain.kind`) or its places in the code (`Plain.of`), never its words, a dose's or an event's key, nor what Rust answered. One line names a file: each read over USB with Diagnosis on, said by its path (docs/android.md).
- **The command line** answers whole who ran it, and is cleared where its error output is the system's journal (`logline::answered`).
- **Checked by** `logline_tests::no_line_of_the_system_s_log_names_anything`, which reads every line's code, Rust and Java, and refuses one that names an account, a person, a file, a host or an invoice. It reads names in the code: words another program wrote, between no quotes, may still pass inside an error's text.

## How it works

`sioul_core::crashlog` (the recorder, the clearing, the journal and the report) and `sioul_app::crash` (the window's side):

1. **At the window's start**, after the hand-over to a Sioul already open (a second start leaves at once and keeps nothing), `crash::begin` takes the journal the last Sioul left, `log/running.txt` in the state folder, plain text by rule (`sealed::files::stays_plain`: `log/`):
   - with an error in it, it becomes a report, `log/crash-<when>.txt` (when it stopped: the journal's last write), and the window names it once;
   - without one (the system ended Sioul, a phone's app swiped away, the power went), it goes silently: no "Sioul stopped" at every start of a phone.
   Then it keeps the five newest reports, and begins this Sioul's journal.
2. **While Sioul runs**, the journal is written again whole at each change (a few kilobytes): the step and the error at once; the page and Qt's messages (at most every 100 ms) by the journal's own thread (`crash-log`), never by the thread that says them, the window's most often (every I/O on a thread of its own). A stop within a few milliseconds of a page shown may name the page before. Rust's panics come through a hook (`crashlog::hook_panics`, then the hook that was there), Qt's messages through a handler (`cpp/crashlog.cpp`, then the handler that was there: Qt's own, or the Windows log file's).
3. **At a crash**, a signal's or an exception's handler (`crashlog::arm`) only appends one line, written beforehand, at the journal's end, through its descriptor or handle (`pwrite`, `WriteFile` at an offset): nothing that allocates or locks. Then the action that was there before takes over: the system's crash report, Android's tombstone, Rust's word on a stack overflow, Windows Error Reporting.
4. **At a clean close**, the journal goes; when Sioul met an error and went on (a worker thread's panic, the sharing's last exchange cut at its thirty seconds: `crash::error`), its report is kept too, never named.

Five reports at most, 64 KB each; the journal holds twenty Qt lines, eighty error lines and sixty places in the code at most.

The one process-wide state is the recorder these handlers reach: the system and Qt call them with no way to hand them anything.

## Where the reports are

| System | Folder |
| --- | --- |
| Linux | `~/.local/state/sioul/log/` (the Flatpak: `~/.var/app/com.aurelienpierre.Sioul/.local/state/sioul/log/`) |
| Windows | `%LOCALAPPDATA%\state\sioul\log` |
| macOS | `~/Library/Application Support/state/sioul/log/` |
| Android | the app's own storage, `files/state/sioul/log/`: read through the Porch's card (Copy, Open), or with Settings ▸ Devices ▸ Diagnosis over USB |

## Not covered

- The screen before the window (`sioul-app --store-gate`, a process of its own), the phone's background step (`:steps`), the command line and the agents' server: they keep no crash log yet.
- A hang is no crash: a window that stops answering and is ended by hand leaves a journal without an error, removed at the next start. On Windows, the log file and a dump stay the way ([the guide](../website/docs/guide/compatibility.md#windows-log)).
- A crash before the hand-over, or Rust's own abort on Windows (`__fastfail`, which no handler sees: a panic is recorded before it).
- A stack overflow on a thread with no signal stack of its own (Qt's), where no handler can run.

## Tests

`crashlog::scrub::tests` (each kind of personal string cleared, the line bounded), `crashlog::report::tests` (the journal read back with a handler's line, the bounds, the report's words, the backtrace from the panic's place), `crashlog::tests` (a stop named once, a stop without an error and a clean close naming nothing, five reports at most each bounded, a forced panic and an abort in a process of their own, an access violation on Windows, and a grep of every log file for the strings of a seeded profile), `crash::tests` (the card's report; Qt's handler read in the sources), `tst_crashcard.qml`.
