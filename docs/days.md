# « La journée »: the page one writes on

Bullet journal 15o, phase 1 (the core and the agents' tools; the window's page is phase 1's second part). The research and the design: the project's private notes, « bullet-journal/report.md » §4.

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

The page's placed part (`days::placed`): the day's appointments (its occurrences as the agenda reads them, not a task's time block, not cancelled), whole days first, then by their time; then, today, the plan's tasks in its order (those done today kept) and those it could not fit (`DayView::unlaid`); then, any day, the open tasks due or starting that day that the plan neither laid nor kept (`days::not_laid`), but a task one of whose open steps it laid or kept (its next step is what the day shows) and a task that waits for an open task (review 28 R28-8).

The same list reaches Today (review 27 R27-6): `dayview::today` keeps it as `DayView::of_the_day`, and the Day and the Week draw each as a quiet item like the others (`timeline::from_day`), at its own hour to start when it has one, else with the day; never in the line of steps that did not fit, never counted. A task due today with no hour to start is its date asked alone (drawn once).

## In Notes

A day's page is a note: Notes' tree shows its folder, a search finds its lines. A row of the days' folder whose name is a date (`notesview::day_of`, the folder from `Loaded::days_folder`) carries its day (`NoteRow::day`): pressing it opens « La journée » at that day, among its other lines, never the note's editor. Written days stay out of « Changed lately » and the dated lists, so that they never fill them: their folder is their one group.

## Agents

`day` and `write_day` ([mcp.md](mcp.md#days)): behind the notes' type gate; a page whose folder is in a project closed to agents is refused; written under the notes' lock, said with Undo.

## Older devices

The file is a plain note: an older Sioul shows it in Notes, and its conflict copies stay as copies until a newer device reads that day. The keys `days_folder` and `days_enter` are new in the configuration; an older Sioul reads past them.
