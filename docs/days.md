# « La journée »: the page one writes on

Bullet journal 15o, phase 1 (the core and the agents' tools; the window's page is phase 1's second part). Why a page to write on: paper gives a place to write first, quiet, whole titles and an end to the day, which a grid of hours does not; Sioul keeps what paper cannot, an appointment that moves by itself, a reminder at its hour, a repeating task that comes back, a line found again and tied to a message or a project.

## The file

One Markdown file per written day, `2026-12-15.md`, in a folder of the notes: `days_folder` in the configuration (a folder from the notes folder, made one relative folder by `days::folder_of`: no `..`, no leading slash), « Journées » (`days::FOLDER`) while unsaid; the window asks once at the first line, proposing the folder Obsidian's daily notes use when it finds one (`.obsidian/daily-notes.json`, `days::proposed_folder`). Its name is Obsidian's for a daily note, so other programs open it.

```markdown
---
date: 2026-12-15
---
- Le plombier passe plutôt le matin
- [Rapporter les livres](sioul:task/4f1c…)
- ~~Racheter des piles~~
```

- **What the person writes, alone.** Appointments and the plan's tasks are read afresh around the page and copied nowhere. A task stays a VTODO, an appointment a VEVENT: a line holds a link (`sioul:task/…`, `sioul:event/…`), never a state. Another editor shows the title the thing had when the line was tied.
- **A day nobody wrote on has no file.** The first line makes it, with its date in its front matter.
- **Lines** (`days::Line`): its words, one line of at most 1,000 characters (`days::plain`), its link, struck or not. A line of the file that is no list item (another program's words, the front matter) is kept as it is and never shown as a line.
- **Edits** (`days::edited`): add at the end; change, strike, tie or remove name the line by its line in the file and the words the writer saw: changed since, refused (`Refused::Stale`), nothing written.

## Two devices, one page

A day's file travels as any note: the sharing (sealed) or the person's sync application. Two devices that wrote on one page apart leave a conflict copy beside it. Only the known names are taken for one, never a note the person named (`days::is_conflict_copy`): the sharing's « 2026-12-15 (conflict 2026-12-15 16.05).md » (`sioul_sync::share::conflict_name`, « … 2 » when that name was taken), Nextcloud's « 2026-12-15 (conflicted copy 2026-12-15 160502).md », Syncthing's « 2026-12-15.sync-conflict-20261215-160502-ABCDEFG.md », Sioul's own plain-files sync's « 2026-12-15 (conflict, Phone, 2026-12-15 16.05).md » (`sioul_sync::plain::conflict_name`, « Phone 2 » when that name was taken), Dropbox's « 2026-12-15 (Sam's conflicted copy 2026-12-15).md » and Nextcloud's older « 2026-12-15_conflict-20261215-160502.md ».

At the next reading of that day (`days::read_day`, on a worker's thread) or the next line written on it, each copy is joined into the page (`days::join_copies`) under the notes' lock (`notes::with_lock_in`, in the state folder: the one every writer of notes, the Notes editor and the plain sync take; never a lock file in the notes folder, review 28 R28-2):

- **Every line the copy holds, as written** (`days::joined`): list lines, paragraphs, headings, indented items, long lines, nothing normalised nor cut. A body line goes after the line before it in the copy, with the blank line before it when the copy had one; a front matter line goes into the page's front matter after the line before it in the copy (an indented list item under its own key; a key of its own never among another key's items; review 29 R29-10), under the text when the page has none. Lines compare by their text as written, trailing spaces included (two are a Markdown line break), each counted: a line written on either device stays; one changed on both appears twice; equal lines on one side stay as many; joining again adds nothing. A `---` in the body is a thematic break and is joined like any line (only the front matter's two marks hold nothing); a byte order mark before the front matter is no part of it. A property changed on both sides: two flow lists (`tags: [a, b]`) joined, else the page's value kept and the other's under a key of its own right after it, `mood (copie): fatigué`, which every YAML reader and Obsidian's Properties keep when they rewrite the front matter (review 29 R29-10: a comment, as R28-13 wrote it, was dropped by such a rewrite while the copy was deleted as held); the person removes it once read. Device names in a copy's name are compared in NFC (a sync may hand them back decomposed; R29-20). Dropbox's « (Sam's conflicted copy …) » and Nextcloud's older `_conflict-` names are copies too.
- **A copy goes only once every line it held is in the page** (`days::holds_all`); otherwise it stays, an ordinary note.
- A writer that joins says what it changed: the page as it was before the join and the edit, and each copy taken out (its text before, none after), so that one Undo puts all back (MCP `write_day`, the window's page).
- MCP `write_day` checks the action, the line, the words seen and the link on the page as it reads (copies joined in memory, `days::day_text`) before anything is written: a refused call joins nothing and deletes nothing. Under the lock, both writers (MCP `write_day`, the window's page) read the join in memory (`days::join_of`), check the edit on it, and only then write the page once and take out the copies it holds (`days::write_join`): a refusal there too joins and removes nothing (review 28 R28-3).

The join is done at the reading, not inside the sharing's receive (sync-sensitive), so that the sharing and every sync application take the same path. An agent's reading (`days::day_text`) joins in memory and writes nothing.

## What Sioul places, and Today

The page's placed part (`days::placed`): the day's appointments (its occurrences as the agenda reads them, not a task's time block, not cancelled), whole days first, then by their time; then, today, the plan's tasks in its order (those done today kept) and those it could not fit (`DayView::unlaid`); then, any day, the open tasks due or starting that day that the plan neither laid nor kept (`days::not_laid`), but a task one of whose open steps it laid or kept (its next step is what the day shows) and a task that waits, directly or through others, for an open task the day shows (review 28 R28-8): one that waits for a task of another day is on the page, as nothing else there says it.

The same list reaches Today (review 27 R27-6): `dayview::today` keeps it as `DayView::of_the_day`, and the Day and the Week draw each as a quiet item like the others (`timeline::from_day`), at its own hour to start when it has one, else with the day; never in the line of steps that did not fit, never counted. A task due today with no hour to start is its date asked alone (drawn once).

### From before (« D'avant »)

30 December 2026. What was asked before today and is still open stays on today's page, after the day's own list and the lines written, under one calm heading: `days::from_before`, the oldest date first, each row with the date it was asked for (« demandé pour lundi 14 décembre »), its tick and its menu. It leaves once done, moved to another date or a later start, or put off for the day; a task at rest, someone else's (a child's task another takes too), one of a list kept out of the plan or one whose step the day shows is not there. One that waits for an open task is there, as no other list of the day says it. One the day gives an hour keeps its place in the list by time, its date said there. Nothing is called late and nothing is counted.

« Date passée » (`PassedDrop.qml`), shown only while there is something from before or while it is set, shows them with the rest, hides them or keeps them alone; the choice is the view "day" of the views' displays (`viewdisplay`, its one field `passed`), kept on this device, read and set by agents (`view_display`). Tasks' full views have the same filter, each keeping its own choice (docs/tasks.md, "The head of Tasks"). Tests: `days::tests::what_was_asked_before_today_stays_on_the_page`, `taskhead::tests::what_was_asked_before_today_is_shown_hidden_or_alone`, `tst_daypage.qml`.

### One list by time (0.6.0, tasks-availability T2, T3, T8, T10)

`days::of_the_day` gives each task of the day with its facts (`OfDay`: where the day lays it, `at` and `end`, one row for a task laid in parts; `by`, the hour it is asked by, its own or its bigger task's; `dated_today`; `fits`, false for one the hours do not hold; `minutes`; `put_back`; `done`). `days::placed` builds one list by time from it and the appointments: whole days, then what has a time by its start, then the tasks at no time. The page (`DayPage.qml`) shows each row with its hour (« – » for a task at no time), a bar for an appointment and a circle for a task, which is its tick (done without opening its card), the diamond and « avant 19:00 » on a task dated today, its minutes, « plus tard aujourd'hui » once put back, and « jusqu'à 14:45 » on an appointment; a right click or a long press opens Ouvrir, Fait, Pas maintenant, Pas aujourd'hui. Today opens at now. A written line that starts with an hour (« 15:00 appeler la banque », « 9h30 … »: `days::hour_first`, `daypage::with_hours`) sits among the timed rows at that hour; nothing is written, and a changed hour moves it. The other lines stay below. On a day with a task dated today with an hour, the head says in one line whether it fits (`days::by_the_hour`, « D'ici 18:15 : environ 1 h 35 d'étapes, 2 h 40 de place. »), as Now does in place of the week's time budget. On a wide window (1100 points or more) the clock shows the hours beside the page.

Every « N de plus » of the agenda's bands opens what it counts (`MoreChips.qml`): a square button, a pop-up under it on a computer, a sheet on a phone, each row opening its card, a date asked of a task ticked there.

## In Notes

A day's page is a note: Notes' tree shows its folder, a search finds its lines. A row of the days' folder whose name is a date (`notesview::day_of`, the folder from `Loaded::days_folder`) carries its day (`NoteRow::day`): pressing it opens « La journée » at that day, among its other lines, never the note's editor. Written days stay out of « Changed lately » and the dated lists, so that they never fill them: their folder is their one group.

## Agents

`list_tasks` view `today` gives `of_the_day`, each task with `at`, `until`, `by`, `dated_today`, `fits`, `minutes`, `put_back`, `done`, `asked_before` (the date asked of an open task when it is behind, "" otherwise; those the day does not lay come last, as « D'avant » on the page), `budget_waived`, `tight`, `why` (why the day gives it no time: `plan::WhyNot`, docs/tasks.md; "" when it does, and for a task the plan lays on no day: an optional one, a bigger task whose steps count instead); `day` gives `by`, `dated_today`, `minutes`, `put_back` on its tasks, and for today `before`, what was asked for an earlier day and is still open, whether or not today gives it an hour.

`day` and `write_day` ([mcp.md](mcp.md#days)): behind the notes' type gate; a page whose folder is in a project closed to agents is refused; written under the notes' lock, said with Undo.

## Older devices

The file is a plain note: an older Sioul shows it in Notes, and its conflict copies stay as copies until a newer device reads that day. The keys `days_folder` and `days_enter` are new in the configuration; an older Sioul reads past them.
