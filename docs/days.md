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

A day's file travels as any note: the sharing (sealed) or the person's sync application. Two devices that wrote on one page apart leave a conflict copy beside it: the sharing's « 2026-12-15 (conflict 2026-12-15 16.05).md » (`sioul_sync::share::conflict_name`), a sync application's « (conflicted copy …) » or « .sync-conflict-… ». At the next reading of that day (`days::read_day`, on a worker's thread), each copy's lines are joined into the page (`days::joined`) and the copy goes. A line written on either device stays; one changed on both appears twice; equal lines on one side stay as many; joining again adds nothing. The join is done at the reading, not inside the sharing's receive (sync-sensitive), so that the sharing and every sync application take the same path. An agent's reading (`days::day_text`) joins in memory and writes nothing.

## Agents

`day` and `write_day` ([mcp.md](mcp.md#days)): behind the notes' type gate; a page whose folder is in a project closed to agents is refused; written under the file's lock (`filelock`), said with Undo.

## Older devices

The file is a plain note: an older Sioul shows it in Notes, and its conflict copies stay as copies until a newer device reads that day. The keys `days_folder` and `days_enter` are new in the configuration; an older Sioul reads past them.
