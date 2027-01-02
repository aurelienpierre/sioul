---
description: Notes in Sioul - your own folder of Markdown files, the same as an Obsidian vault or your Nextcloud Notes, tied to your tasks, mail and events, with pictures, PDFs and audio memos; nothing fetched or run when a note opens; compared with other notes apps.
---

# Notes

## In short {#in-short}

Your notes are a folder of Markdown files that stays yours. It can be your Obsidian vault, or the folder Nextcloud Notes keeps in your Nextcloud: Sioul reads it where it is, imports nothing, and you can go on writing in it with any other program. A note can be tied to a task, a message, an event or a person, and a line with an empty box becomes a task in one click. Pictures, PDFs and audio memos sit beside your notes and open in place. Your notes travel with the sync you already use, or sealed, with Sioul's own sharing.

## Protected by default {#what-is-protected}

- Your notes stay plain files in your own folder, on your device. Sioul has no server of its own, and sends your notes nowhere you did not send them.
- Opening a note fetches nothing from the internet. A picture from the web shows as a link to it, so nobody learns that you read the note. Nothing written in a note can run: HTML shows as the text it is, apart from simple marks such as bold and italics.
- A link in a note opens a web page, a mail address, a phone number or a file of this device. A program, a script or an installer is never started from a note: its folder opens instead. A link to a shared network folder is not followed.
- When Sioul's sharing carries your notes, each one is sealed on your device before it leaves it. The server of the shared folder sees how big each sealed file is, never its name nor what it says.
- When Sioul's sharing carries your notes and another device's change replaces a note here, the note as it was is kept on this device, to be put back: **Settings ▸ Sharing ▸ Show earlier versions** ([Putting back an older version](sharing.md#putting-back-an-older-version)).

## The same folder as Obsidian and Nextcloud Notes

Choose your Obsidian vault, or the **Notes** folder that Nextcloud Notes keeps in your Nextcloud, as Sioul's notes folder. Both programs go on working beside Sioul, on the same files: nothing is imported, nothing is converted. Once Sioul's lists have moved to its own folder and you have taken its old files out, none of them stays among your notes ([Where Sioul keeps its lists](sharing.md#where-sioul-keeps-its-lists)).

- **What Obsidian writes** reads as Obsidian reads it: `[[links]]` between notes, pictures shown with `![[picture.png]]`, `#tags`, the properties at the top of a note (its title, tags and other names), boxes to tick, and the notes that link back. A note renamed in Sioul takes the other notes' links along. A note moved to the trash goes into the vault's `.trash` folder, as Obsidian's own trash does.
- **What Nextcloud Notes writes** reads as the Markdown it is: its categories are folders, and its notes, `.txt` or `.md`, keep their own name and extension. New notes made in Sioul are `.md`, which Nextcloud Notes shows too, on the web and in its phone apps.
- **What Sioul adds stays plain Markdown**: a note tied to a task, a message or an event holds an ordinary link, or a line at its top, which other programs show as a link or leave alone.
- **Never its own**: Sioul writes only the notes you write or make from it. It never reads Obsidian's settings folder, the trash, nor any hidden folder.

Some of what Obsidian draws, Sioul shows as the text it is: callouts, highlights, footnotes, formulas and diagrams. A note embedded in another (`![[another note]]`) shows as a link to it; pictures show in place.

<figure markdown="span">
  [![The Notes page in three columns: on the left, Every note, Changed lately and No folder, then the folders (Admin, Choir, Home, Ideas, Journal, memos, Projects, chosen, with its ⋮) and New folder…; in the middle, Search, Filters and ⋮ above the folder's notes, "Fernhill Library: the new website" chosen, "Fernhill: first meeting" and the picture homepage-sketch; on the right, the note open, Edit and ✕ in its bar: its title, its path "Projects/Fernhill Library.md", its tags #client and #website, Outline folded, its text with a link to Iris Calloway, the heading "Where it stands" and two points, one linking to another note, then the heading "To do"; under "Tied to it", two tasks, a message from Iris Calloway and two notes, each saying how it is tied (Notes about, Mentions); at the foot, Add, Link to…, Ties with 7, and Delete.](../assets/screens/notes.png){ loading=lazy }](../assets/screens/notes.png "Open the picture at full size")
  <figcaption>A note, read, with what is tied to it on the side.</figcaption>
</figure>

## Your notes folder

Your notes are plain Markdown files in a folder of yours, on this device, which other programs, a notes editor among them, may open and sync: Sioul links to them and never owns them. While this device has none, the Notes page asks for it in its place, in one sentence, with **Choose a folder…**, which opens your system's folder chooser (on Android, Sioul's own, which first asks for Android's access to all your files, with **Allow access to files**); the page fills once a folder is chosen. A folder set but that cannot be read (on a drive that is not plugged in, moved or renamed) is said the same way, with its path and **Choose again…**; plugged in again, the page fills by itself within a minute. Never an empty list in its place. While it asks, the page's settings (⚙) stay at hand: beside its title on a computer, in the bar at the top on a phone. A folder that holds no note yet shows the page as usual, and a line under its list names the folder and says it holds none; while a large folder is still being read, the line says that. Later, the folder is changed in the page's settings (⚙), **The notes folder**, its first row; it is this device's own, each of your devices saying where its copy is. **Settings ▸ Sharing** says which folder your notes travel from. The folder holds your notes alone: Sioul keeps its own lists (projects, budgets, the lists of your papers and letters) in its own folder, still plain text files you may edit by hand, and your papers' and letters' files in folders of their own. Until you move them there, once, on each device, they are in the notes folder beside your notes; after the move, the old files stay there until you take them out, once every device has moved (**Settings ▸ Sharing ▸ Take them out**). As long as they are there, the PDFs and pictures among your papers and your letters show in the list of your notes, in their `papers` and `letters` folders ([Where Sioul keeps its lists](sharing.md#where-sioul-keeps-its-lists)). Where no sync carries the notes folder, Sioul's sharing can carry your notes, if you switch **Notes** on there ([Sharing](sharing.md)).

**On a phone or a tablet**, your notes are in Sioul's own storage, which no other app reads, until you choose otherwise. A new phone or tablet offers once, on the Notes page: **Keep notes in Documents, readable by your other apps**. **Keep them in Documents** asks Android for Sioul's access to all your files; once you allow it, your notes go to `Documents/Notes` on its shared storage, where a notes app, a file manager or a sync app reads them, and your papers and letters to `Documents/Papers` and `Documents/Letters`. **Keep them in Sioul** leaves them where they are, and the question is not asked again. The page's settings (⚙) keep the choice on every phone: **Notes in Documents**. Nothing moves either way: notes already written stay where they are. Sioul's own lists (projects, budgets, bank lines, clients) always stay in Sioul's own storage. If Android's access is taken back later, the page says so, under the list of what Sioul can still read ([Why it works this way](#why-it-works-this-way)).

## Finding a note

Search comes first: **Search the notes** finds a note by its title, its folder or its tags as you type, then, after a short pause, by the words inside it. Every word you type counts, wherever it is in the note, capitals and accents aside. The notes found by their title come first, then those found by their text, the latest changed first, each with the line that holds your words. While Sioul is still looking in the texts, the list says so. Only text notes are searched inside: a PDF or a sound is found by its name, and the list says so when it could have matched one.

The page has three columns: your folders, the notes of the line you choose, and the note. The folders' first lines are **Every note**, **Changed lately** and **No folder**; a folder shows its own notes and those of the folders inside it. Where the window is too narrow for three columns, one drop-down in the head says where you are and opens the folders; on a phone, the bar at the top says it in place of the page's name, and opens them as a sheet from the bottom, ended by **New folder…**.

Above the notes, the search, two drop-downs and ⋮ and ⚙ make one line, as on every page; where there is little room, the drop-downs fold behind **Filters**. Sioul keeps both on this device as you leave them:

- **The order**: **By title**, as the page starts. **Last changed**: the latest first, under Today, This week, This month, Earlier this year, then each year before. **Created**: the same, by the day each note was made, those whose day is not known last, under **Not known**.
- **Type**: **Every type**, **Text**, **Sound**, **PDF**, or **Other** (pictures and office documents); set, it says its value, and **Show all** brings every type back. It narrows the lists and what the search finds alike.

No filing is asked of you.

**When a note was made.** Sioul reads it in the note itself, when its properties at the top say it: `created: 2026-10-05`, else `date:`, a day or a moment (`2026-10-05T09:12`). Otherwise it takes the day your system says the note's file was made on this device. A file that a sync program brought (Nextcloud, Dropbox, Syncthing, Sioul's own sharing) was made, for each device, the day it arrived there, and a newer version brought later arrives again. When Sioul saves a note, it keeps the day the note was first made, although it writes a new file each time. Where the system does not say it (on Android, among others), the note is listed under **Not known**: Sioul never takes the day a note was last changed for the day it was made. A `created:` line in a note's properties keeps its day whatever happens to its file.

## Reading and writing

A note opens to be read. Its links are followed with a click, wherever they lead: another note, a task, a message, an event, a contact, a web page.

- **Edit** switches to writing, in Markdown; **Save** (or Ctrl+S) keeps it. **Read** or Ctrl+Enter goes back to reading, the note saved.
- While you read, a selection made with the mouse or a finger stays within one paragraph, list item, table or block of code. **Ctrl+A** selects the whole note, and **Ctrl+C** then copies its whole text, in Markdown.
- `[[Another note]]` links to a note by its name, wherever it is in the folder. Markdown links, `#tags` and the properties at the top of a note work too.
- A note's tags show under its path, at the top of the note, each with its icon and its colour if you gave it one: Notes ⚙ lists your notes' tags, each with **Icon and colour…**. Notes keep their own tags: a note's "admin" and a task's category "admin" each have their own look.
- Each note shows what links to it, and what it is tied to: tasks, messages, events, people, projects. **Link to…** ties it to something that is already there; **Add ▾** makes anything you make in Sioul tied to it: a task, an event, a message, a paper… ([Making something new from a thing](ties.md#add)).
- **Outline**: a note with two headings or more shows them, each indented by how deep it sits under the headings above it (a level skipped counts as one step), the highest ones in bold. Where the window is wide enough for the column beside the note, they are at its top, above what the note is tied to; on a phone or in a narrow window, they fold at the top of the note, under **Outline**, closed until you open it. A heading pressed brings its place to the top of the note, read or being written (the cursor then goes to its line); in the fold, the fold closes again. While you read, the heading of the part at the top of the note is tinted. While you write, the outline follows your text after a short pause.

A note changed on another device, come through the sharing, shows at once, as the Health, Papers and Time pages do; while you are typing in it, what you typed stays as it is, and a line under its title says that a newer version came. If the note changed elsewhere while you were writing (on another device, by a sync app, in another program), your version is never saved over it: it is kept beside it, as "Plan (conflict 2026-10-05 21.50)", and stays open; the status line says so. The other version keeps the name. On a small screen, the open note takes the whole page, and **Back** keeps the note, saved, and closes it.

A note's checklist (`- [ ] Bring the green folder`, `- [x] Call the office`) shows as boxes while you read it: a tap on a box, or anywhere on its item's words, ticks it or takes the tick away, without switching to Edit; a link inside the item still opens. Only that box's character changes in the file; the status line says so, with **Undo**. If the note changed in another app or on another device since it was shown, the tick is not written: the status line says so, and the note shows as it is now. A box written inside a block of code stays as it was written.

**A list on the phone's home screen.** On Android, the card **Sioul — List** shows one note, or one task's checklist, and ticks it: your errands, without opening Sioul. Place it from the home screen (a long press, **Widgets**, **Sioul**) and choose what it shows, or press **Put on the home screen** in a note's menu on the Notes page (a long press on the note). A tap anywhere on an item ticks it or takes the tick away, in the note itself; two quick taps leave it as it was and open the note at that line, and so does one tap on the title or on a line without a box. If the list changed elsewhere meanwhile, nothing is ticked: the card shows the list as it is now, and says so. You can place several cards, each with its own list.

A line such as `- [ ] Ask for the certificate`, not ticked, is listed beside the note (under it on a narrow screen), under **Lines not ticked**, one click from becoming a task: **Make it a task**. The task stays tied to its note.

### Formatting a text {#formatting-a-text}

Above a text written in Markdown, one row of words formats it: **Bold**, **Italic**, **List**, **To tick**, **Link**, **Numbers**, **Strike through**, **Heading 1** to **Heading 3**. What the width leaves no room for is under **⋮**. The row is the same for a note, a task's or an event's notes, a mail, your signature, a written letter and the note of the day's review.

- The text stays plain Markdown: each word writes the marks you could type yourself (`**bold**`, `- a list`), and you see them. **Read**, or **Preview**, shows the text formatted.
- **With words selected**, the formatting goes on them; with nothing selected, on the word under the cursor. Pressed again, it is taken off. ++ctrl+b++ and ++ctrl+i++ do bold and italic.
- **List**, **Numbers** and **To tick** turn each line selected into an item, and from one kind of list into another. Notes can hold as many lists as you like, with words between them.
- **In a list**, ++enter++ begins the next item, and ends the list on an empty one; ++shift+enter++ goes on with the same item on a new line; ++tab++ and ++shift+tab++ move an item one level in or out.
- **Link** puts the selected words between brackets, and the cursor where the address goes.
- Each press is one step of **Undo** (++ctrl+z++).
- **By the keyboard**, ++shift+tab++ goes from the text to the row, the arrows along it, ++enter++ presses a word and gives the keyboard back to the text.

## New notes

**New ▾ ▸ A note ▸ A written note** opens a new note on its card, its title a field to type in: Enter makes it, as leaving the card with a title does; left empty, nothing is made (on the Notes page, the first line of **New**, so Ctrl+N then Enter). **Link to…** on it holds what you choose, tied once the note is made. Every new note goes into one folder of your notes, set in the Notes page's ⚙, under the notes folder: **New notes go into** (`notes` unless you change it). So do the notes you make from elsewhere:

- from a message: titled with its subject, starting with who wrote it and its first lines quoted, the message tied to it;
- from an event: dated, its guests listed, tied both ways, then **Send to the guests**;
- from a task, tied to it.

With a folder chosen on the Notes page, the new note goes into that folder instead. The last line under your folders, **New folder…**, makes a folder at the first level. Right-click a folder (on a touch screen, press it long), or press its ⋮: **New folder inside…**, **Rename…**, **Move to…**, and **Delete…**: an empty folder goes at once, one that holds something after one question that says what it holds, each file to the notes' trash (`.trash`); **Undo** brings it all back. A folder made, renamed or moved, and a note moved, are said with **Undo** too, which puts it back as it was. A note or a folder dragged onto a folder goes into it; a note's own menu has **Move to…** too. What links to a note follows it.

## Pictures, PDFs and sounds

They are notes too, listed beside the Markdown files, and opened in place: a picture fitted to the page, a PDF's pages, a sound with play, pause and where it is. They can be tied to tasks and projects like any note. **Open with…** opens the file in your system's own program for it. On Android, a PDF's pages are not shown in Sioul: **Open with…** hands it to the PDF reader the phone or the tablet has.

Office documents (a text, a spreadsheet, a presentation, an e-book: `odt`, `ods`, `odp`, `odg`, `doc`, `docx`, `xls`, `xlsx`, `ppt`, `pptx`, `rtf`, `epub`), one a site offered that you filed in Notes among them ([Sites](sites.md#downloads)), are listed too, by their name, and tied like any note; **Open with…** opens them in another program. Any other kind of file is not a note.

A PDF's pages fill the width; Ctrl and the wheel, or two fingers, make them larger. Its text can be selected and copied. A link to another page goes there; a link to the web or to an address first says where it goes, under the pages ("Opens example.org: https://…"), and opens only with **Open**, an address in Sioul's writing window, as a link in mail does. Any other kind of link (to a file on your computer, a script) is not followed, and the line says so.

`![[scan.png]]` shows the picture inside a note.

**New ▾ ▸ A note ▸ An audio memo** starts recording, from any page; while it records, the line of the Notes page's head says **Audio memo**, with **Stop** and the time recorded, which ends it (Enter does too). The memo goes into a `memos` folder, inside the folder where new notes go, and opens as a note. The microphone is open only while it records.

## Renaming and deleting

A right click on a note, or a long press on a touch screen:

- **Rename…**: the notes that link to it, and the tasks tied to it, follow the new name. A folder renamed takes its notes along, and their links follow too.
- **Move to the trash**: the note goes into the folder's `.trash`, with **Undo**.

## On several devices {#on-several-computers}

Your notes travel with their folder's own sync: Nextcloud, Dropbox, Syncthing. Where no sync carries the folder, on Android for one, Sioul keeps it in step with a folder of your Nextcloud itself, as plain files that Nextcloud Notes and Obsidian read ([Notes, papers and letters as plain files on your server](sharing.md#plain-files-on-your-server)); or, if you choose so, Sioul's sharing carries them, sealed, file by file, once you switch **Notes** on in it. Sioul does not carry a folder that a sync app already carries: two carriers would undo each other's changes. See [Sharing between your devices](sharing.md).

On Android, where no sync app carries your notes folder, Sioul's sharing can: switch **Notes** on in the sharing, on the phone or the tablet and on a computer, and give Sioul Android's access to all your files ([Notes and papers](sharing.md#notes-and-papers)).

A linked note that has not arrived yet shows faded, with "Not on this device yet: it may still be syncing (Nextcloud, Dropbox)."

## With an AI agent {#with-an-ai-agent}

An agent you connect ([Using an AI agent](ai-agent.md)) searches and reads your notes while **Notes** is on **Read only** in **Settings ▸ AI agents**: those of the projects you opened, and those of no project if you let it. Codes, account and card numbers are masked unless you open them.

On **Read and change**, it adds a note, never over another one. When you ask, it changes a note's text, its properties, its name or its folder, with **Undo** in the window; what names the note follows it.

## Going further {#going-further}

- **Ties written in the note**: when you tie a note to something, Sioul writes its address at the top of the note, between two `---` lines, under `links:` (or `task:`, `event:`, `mail:`, `contact:`). You can write them there yourself, or remove them; the addresses are under [For technical readers](#for-technical-readers).
- **Links with a heading or other words**: `[[Plan#Budget]]`, which names a heading of the note as Obsidian writes it, opens the note at that heading (its words, capitals aside, or as a web page writes them, `#budget-2026`; a heading not found opens the note at its top), and `[[Plan|the plan]]` shows other words for the link, as in Obsidian.
- **Tags with a slash**: `#admin/letters` is read as one tag, as Obsidian writes its nested tags; searching "admin" finds it.
- **Earlier versions**: when Sioul's sharing carries your notes, before another device's change replaces or removes a note here, the note as it was is kept on this device. Most often it is kept as a pointer to its copy in the sharing folder, which keeps a replaced note two weeks: the pointer goes after 12 days, however few versions there are. A note whose copy has left the folder is copied here instead, as other files are: its last 20 copies, and every copy of the last 30 days. A note deleted on another device is kept as a copy too, moved here, which costs no room: its copy in the sharing folder then leaves it as soon as each of your devices has read that it was deleted. Edits you make on this device do not make versions; your sync app or your server may keep its own (Nextcloud does).
- **Sounds to work by**: sounds you put in a `sounds` folder of your notes (or `sons`, its French name) are offered by the sounds button while you work ([Tasks](tasks.md#sounds)).

## Compared with other apps {#compared-with-other-apps}

**A folder that other programs read too.** Sioul's notes are there to sit beside your tasks, your mail and your days. Among these apps, only Sioul and Obsidian open an Obsidian vault where it is. Sioul ties a note to your tasks, mail and events, both ways, and makes a task of a line with a box; OneNote does part of this with Outlook, on Windows, and Joplin makes a note of a mail forwarded to its paid service. Its sealed sharing uses XChaCha20-Poly1305 and Argon2id, as Standard Notes does, through any sync app and with no account. Others do more elsewhere: Sioul has no drawing, handwriting or text read in pictures, cannot share a note with other people, and keeps earlier versions only when its sharing carries your notes and another device's change replaces one.

As of October 2026, from each app's own documentation.

✓ documented; **partly**, with a note; ✗ not found in the app's own documentation (for Sioul: not built); ? not confirmed; — not applicable. Sioul's column was checked against its code.

=== "Everyday"

    | | Sioul | Obsidian | Joplin | Nextcloud Notes | Standard Notes | OneNote |
    |---|---|---|---|---|---|---|
    | Your notes are plain files, in a folder you choose | ✓ | ✓ | ✗ | ✓ | ✗ | ✗ |
    | Opens an Obsidian vault where it is, links and tags included | ✓ | ✓ | ✗¹ | ✗² | ✗ | ✗ |
    | Links between notes, and the notes that link back | ✓ | ✓ | partly³ | ✗ | ✓ | partly⁴ |
    | A note tied to a task, a message or an event | ✓ | ✗⁵ | partly⁶ | ✗ | ✗ | partly⁷ |
    | A line with a box made into a task | ✓ | ✗ | ✗ | ✗ | ✗ | ✓⁷ |
    | Pictures, PDFs, and audio recorded in the app | ✓ | ✓ | ✓ | partly⁸ | partly⁹ | ✓ |
    | Finds a note by the words inside it | ✓¹⁰ | ✓ | ✓ | ? | ? | ✓ |
    | Drawing, handwriting, text read in pictures | ✗ | ✗ | ✓ | ✗ | ✗ | ✓ |
    | Sharing notes with other people | ✗ | partly¹¹ | partly¹² | partly¹³ | partly¹⁴ | ✓ |

    1. Joplin imports a folder of Markdown files into its own database; it does not open the folder where it is.
    2. Nextcloud Notes opens the `.md` files, without `[[links]]`, embedded pictures or other names.
    3. Links by a note's number; the notes that link back only through plugins made by others.
    4. Links to pages and sections; what links back is not described.
    5. Not among Obsidian's own features; plugins made by others can add it.
    6. A mail forwarded to Joplin Cloud becomes a note, on its paid plans; a note can be a to-do with an alarm.
    7. With Outlook, in OneNote for Windows: a meeting's details copied into a page, and words made an Outlook task, ticked off in either.
    8. Pictures and files; no audio recording.
    9. Files with the Professional plan only; no audio recording.
    10. In the text of its Markdown notes, after its title, folder and tags; a PDF or a sound by its name only. An [AI agent](ai-agent.md) connected to Sioul looks in the same texts.
    11. A vault shared through Obsidian Sync, paid by each member; no writing in one note at the same moment.
    12. A notebook shared through Joplin Cloud's paid plans.
    13. By sharing the Notes folder in Nextcloud's Files.
    14. A read-only link through Listed, which closes on 31 December 2026.

=== "Technical"

    | | Sioul | Obsidian | Joplin | Nextcloud Notes | Standard Notes | OneNote |
    |---|---|---|---|---|---|---|
    | Works with the sync you already use | ✓¹ | ✓ | partly² | partly³ | ✗⁴ | ✗⁵ |
    | Encrypted end to end between your devices | ✓⁶ | ✓⁷ | ✓⁸ | ✗ | ✓⁹ | partly¹⁰ |
    | Both versions kept when a note changes on two devices | ✓ | ✓¹¹ | ✓ | partly¹² | ✓ | ? |
    | Earlier versions kept, to put back | partly¹³ | ✓¹⁴ | ✓¹⁵ | ✓¹⁶ | ✓¹⁷ | ? |
    | Free software | ✓ GPL-3.0+ | ✗¹⁸ | ✓ AGPL-3.0+ | ✓ AGPL-3.0+ | ✓ AGPL-3.0 | ✗ |

    1. Your notes folder travels with your own sync app (Nextcloud, Dropbox, Syncthing…); or Sioul keeps it in step with a folder of your Nextcloud, as plain files; or Sioul's sharing carries it sealed, through the folder of any sync app.
    2. Nextcloud, WebDAV, Dropbox, OneDrive, S3 or a folder, always in Joplin's own format, which other programs do not read as notes.
    3. Nextcloud only, on your own server or a provider's.
    4. Its own server, free, or one you run yourself.
    5. OneDrive or SharePoint.
    6. When Sioul's sharing carries your notes: XChaCha20-Poly1305, its key made from your passphrase by Argon2id. Notes kept as plain files on your server, or in a folder your own sync app carries, are protected as that server or that app protects them.
    7. With Obsidian Sync, paid: AES-256-GCM, its key made by scrypt.
    8. When you turn it on: AES-256-GCM, its key made by PBKDF2-HMAC-SHA512.
    9. Always on, free: XChaCha20-Poly1305, its key made by Argon2id.
    10. A password on a section, in the desktop app; the cipher is not stated.
    11. With Obsidian Sync: merged, or kept as a conflicted copy.
    12. Its web app shows both versions and asks which to keep; its Android app keeps the last one written.
    13. When Sioul's sharing carries your notes: on each device, when another device's change replaces a note, the note is kept 12 days as a pointer to the sharing folder's copy, or, that copy gone, copied (the last 20, and all those of 30 days); a note deleted on another device, copied. Your own edits make none.
    14. On each device every 5 minutes, kept 7 days, free (File recovery); on the server with Obsidian Sync, paid.
    15. Every 10 minutes, kept 90 days, on every device, free.
    16. On the server, as Nextcloud keeps every file's versions.
    17. On the device; on the server with the paid plans.
    18. Free to use for any purpose, but its code is not free software. Nextcloud Notes' Android app is under GPL-3.0-or-later.

**Apple Notes**, on Apple's devices and iCloud's website, keeps notes in its own store and syncs them through iCloud. It links notes to one another (what links back is not described), records audio with a written transcript, lets several people write in a note at once, and is encrypted end to end when Advanced Data Protection is on. Its guide describes no earlier versions; a deleted note stays 30 days in Recently Deleted.

??? info "Sources"
    - Obsidian Help: how Obsidian stores data, <https://help.obsidian.md/data-storage>, read 8 October 2026.
    - Obsidian Help: internal links, <https://help.obsidian.md/links>, read 8 October 2026.
    - Obsidian Help: embedding files, <https://help.obsidian.md/embeds>, read 8 October 2026.
    - Obsidian Help: aliases, <https://help.obsidian.md/aliases>, read 8 October 2026.
    - Obsidian Help: properties, <https://help.obsidian.md/properties>, read 8 October 2026.
    - Obsidian Help: plugins, <https://help.obsidian.md/plugins>, read 8 October 2026.
    - Obsidian Help: backlinks, <https://help.obsidian.md/plugins/backlinks>, read 8 October 2026.
    - Obsidian Help: the formatting syntax, <https://help.obsidian.md/syntax>, read 8 October 2026.
    - Obsidian Help: the audio recorder, <https://help.obsidian.md/plugins/audio-recorder>, read 8 October 2026.
    - Obsidian Help: search, <https://help.obsidian.md/plugins/search>, read 8 October 2026.
    - Obsidian Help: collaborating on a shared vault, <https://help.obsidian.md/sync/collaborate>, read 8 October 2026.
    - Obsidian Help: syncing your notes across devices, <https://help.obsidian.md/sync-notes>, read 8 October 2026.
    - Obsidian Help: Sync's security and privacy, <https://help.obsidian.md/sync/security>, read 8 October 2026.
    - Obsidian Help: troubleshooting Sync (conflicts), <https://help.obsidian.md/sync/troubleshoot>, read 8 October 2026.
    - Obsidian Help: file recovery, <https://help.obsidian.md/plugins/file-recovery>, read 8 October 2026.
    - Obsidian Help: Sync's version history, <https://help.obsidian.md/sync/version-history>, read 8 October 2026.
    - Obsidian Help: settings ("Deleted files"), <https://obsidian.md/help/settings>, read 8 October 2026.
    - Obsidian: licence, <https://obsidian.md/license>, read 8 October 2026.
    - Obsidian: prices, <https://obsidian.md/pricing>, read 8 October 2026.
    - Obsidian Help: installing, <https://help.obsidian.md/install>, read 8 October 2026.
    - Joplin: questions and answers, <https://joplinapp.org/help/faq>, read 8 October 2026.
    - Joplin: importing and exporting, <https://joplinapp.org/help/apps/import_export>, read 8 October 2026.
    - Joplin: linking to a note, <https://joplinapp.org/help/apps/link_to_note>, read 8 October 2026.
    - Joplin plugins: Easy Backlinks, <https://joplinapp.org/plugins/plugin/com.tuibyte.EasyBacklinks/>, read 8 October 2026.
    - Joplin: mail to note, <https://joplinapp.org/help/apps/email_to_note>, read 8 October 2026.
    - Joplin: to-dos, <https://joplinapp.org/help/apps/to-dos>, read 8 October 2026.
    - Joplin: attachments, <https://joplinapp.org/help/apps/attachments>, read 8 October 2026.
    - Joplin: the Android app's changelog, <https://joplinapp.org/help/about/changelog/android>, read 8 October 2026.
    - Joplin: search, <https://joplinapp.org/help/apps/search>, read 8 October 2026.
    - Joplin: the drawing tool, <https://joplinapp.org/help/apps/drawing_tool>, read 8 October 2026.
    - Joplin: text recognition (OCR), <https://joplinapp.org/help/apps/ocr>, read 8 October 2026.
    - Joplin: sharing a notebook, <https://joplinapp.org/help/apps/share_notebook>, read 8 October 2026.
    - Joplin: plans, <https://joplinapp.org/plans/>, read 8 October 2026.
    - Joplin: synchronisation, <https://joplinapp.org/help/apps/sync/>, read 8 October 2026.
    - Joplin: end-to-end encryption, <https://joplinapp.org/help/apps/sync/e2ee>, read 8 October 2026.
    - Joplin: the encryption's specification, <https://joplinapp.org/help/dev/spec/e2ee/native_encryption>, read 8 October 2026.
    - Joplin: conflicts, <https://joplinapp.org/help/apps/conflict>, read 8 October 2026.
    - Joplin: note history, <https://joplinapp.org/help/apps/note_history>, read 8 October 2026.
    - Joplin: licence, <https://github.com/laurent22/joplin/blob/dev/LICENSE>, read 8 October 2026.
    - Joplin: installing, <https://joplinapp.org/help/install>, read 8 October 2026.
    - Nextcloud Notes: its README, <https://github.com/nextcloud/notes>, read 8 October 2026.
    - Nextcloud Notes: its Markdown editor's code, <https://github.com/nextcloud/notes/blob/main/src/components/EditorMarkdownIt.vue>, read 8 October 2026.
    - Nextcloud Notes: its changelog, <https://github.com/nextcloud/notes/blob/main/CHANGELOG.md>, read 8 October 2026.
    - Nextcloud Notes for Android: questions and answers, <https://github.com/nextcloud/notes-android/blob/main/FAQ.md>, read 8 October 2026.
    - Nextcloud Notes: its API, <https://github.com/nextcloud/notes/blob/main/docs/api/v1.md>, read 8 October 2026.
    - Nextcloud user manual: end-to-end encryption, <https://docs.nextcloud.com/server/latest/user_manual/en/files/using_e2ee.html>, read 8 October 2026.
    - Nextcloud user manual: encrypting your files on the server, <https://docs.nextcloud.com/server/latest/user_manual/en/files/encrypting_files.html>, read 8 October 2026.
    - Nextcloud Notes: its plain editor's code (conflicts), <https://github.com/nextcloud/notes/blob/main/src/components/NotePlain.vue>, read 8 October 2026.
    - Nextcloud user manual: version control, <https://docs.nextcloud.com/server/latest/user_manual/en/files/version_control.html>, read 8 October 2026.
    - Nextcloud Notes: its app information (licence), <https://github.com/nextcloud/notes/blob/main/appinfo/info.xml>, read 8 October 2026.
    - Nextcloud Notes for Android: its README, <https://github.com/nextcloud/notes-android/blob/main/README.md>, read 8 October 2026.
    - Standard Notes: backups, <https://standardnotes.com/help/14/how-do-i-create-and-import-backups-of-my-standard-notes-data>, read 8 October 2026.
    - Standard Notes: help, <https://standardnotes.com/help>, read 8 October 2026.
    - Standard Notes: linking to another note, <https://standardnotes.com/help/84/can-i-create-a-link-to-another-note>, read 8 October 2026.
    - Standard Notes: features, <https://standardnotes.com/features>, read 8 October 2026.
    - Standard Notes: encrypted files, <https://standardnotes.com/help/36/how-do-i-attach-encrypted-files-to-my-notes>, read 8 October 2026.
    - Standard Notes: searching inside a note, <https://standardnotes.com/help/70/how-do-i-search-inside-a-note>, read 8 October 2026.
    - Standard Notes: collaborating on a note, <https://standardnotes.com/help/50/can-i-collaborate-with-others-on-a-note>, read 8 October 2026.
    - Standard Notes: sharing a private note, <https://standardnotes.com/help/17/how-do-i-share-a-private-note>, read 8 October 2026.
    - Standard Notes: running your own server, <https://standardnotes.com/help/47/can-i-self-host-standard-notes>, read 8 October 2026.
    - Standard Notes: the encryption's specification, <https://github.com/standardnotes/app/blob/main/packages/snjs/specification.md>, read 8 October 2026.
    - Standard Notes: duplicates and conflicts, <https://standardnotes.com/help/33/how-do-i-clear-duplicates>, read 8 October 2026.
    - Standard Notes: version history, <https://standardnotes.com/help/26/how-do-i-enable-note-version-history>, read 8 October 2026.
    - Standard Notes: plans, <https://standardnotes.com/plans>, read 8 October 2026.
    - Standard Notes: licence, <https://github.com/standardnotes/app/blob/main/LICENSE>, read 8 October 2026.
    - OneNote: basic tasks on Windows, <https://support.microsoft.com/en-us/onenote/onenote-help-and-learning/basic-tasks-in-onenote-on-windows>, read 8 October 2026.
    - OneNote: Outlook meeting details in a page, <https://support.microsoft.com/en-us/onenote/onenote-help-and-learning/insert-outlook-meeting-details-into-onenote>, read 8 October 2026.
    - OneNote: Outlook tasks made in OneNote, <https://support.microsoft.com/en-us/onenote/onenote-help-and-learning/create-outlook-tasks-in-onenote>, read 8 October 2026.
    - OneNote: audio and video notes, <https://support.microsoft.com/en-us/onenote/onenote-help-and-learning/record-audio-or-video-notes>, read 8 October 2026.
    - OneNote: handwritten notes, <https://support.microsoft.com/en-us/onenote/onenote-help-and-learning/take-handwritten-notes-in-onenote>, read 8 October 2026.
    - OneNote: text copied from pictures (OCR), <https://support.microsoft.com/en-us/OneNote/onenote-help-and-learning/copy-text-from-pictures-and-file-printouts-using-ocr-in-onenote>, read 8 October 2026.
    - OneNote: sharing a notebook, <https://support.microsoft.com/en-us/OneNote/onenote-help-and-learning/how-to-share-a-onenote-notebook>, read 8 October 2026.
    - OneNote: syncing a notebook, <https://support.microsoft.com/en-us/OneNote/onenote-help-and-learning/sync-a-notebook-in-onenote>, read 8 October 2026.
    - OneNote: a password on a section, <https://support.microsoft.com/en-us/onenote/onenote-help-and-learning/protect-your-notes-with-a-password>, read 8 October 2026.
    - Apple Notes for Mac: links, <https://support.apple.com/guide/notes/add-links-apde615d29c2/mac>, read 8 October 2026.
    - Apple Notes for Mac: recording and transcribing audio, <https://support.apple.com/guide/notes/record-and-transcribe-audio-apdb5106e334/mac>, read 8 October 2026.
    - Apple: iCloud data security overview, <https://support.apple.com/en-us/102651>, read 8 October 2026.
    - Apple Notes for Mac: deleting a note, <https://support.apple.com/guide/notes/delete-a-note-not5585d71a8/mac>, read 8 October 2026.
    - Apple Notes for Mac: sharing and collaborating, <https://support.apple.com/guide/notes/share-notes-and-collaborate-apd4e6e2c9a6/mac>, read 8 October 2026.
    - Apple Notes for Mac: importing, exporting and printing, <https://support.apple.com/guide/notes/import-export-and-print-notes-not201900c07/mac>, read 8 October 2026.

## Why it works this way {#why-it-works-this-way}

- **A first start that just works.** A new device has no notes, no projects, no budgets yet. Sioul takes each list it has not written yet for an empty one, and makes a folder the first time it writes into it. Sioul 0.0.1 did not: "New project" failed on a new computer and on a new phone with "file not found", because every test ran on a device that already had its files. Every first thing (a project, the task list, a note, a paper, a rule, a word, a budget, an account switched off) is now made in tests that start from empty folders, on Linux, Windows and macOS, and with the phone's own folders.
- **Your notes where other apps find them, on a phone too, and never hidden.** A phone keeps its notes in Sioul's own storage, which no other app can open. Android lets an app read by its path only what it wrote itself in the shared `Documents` folder: a note another app put there, or rewrote (a sync app does), and Sioul's own notes after a reinstall, would be missing from Sioul's list without a word. With Android's access to all your files, Sioul reads them all (Android's developer documentation, read on 2 December 2026). So `Documents/Notes` is offered, and taken only once that access is given; Sioul's lists, which hold your money and your clients, never go there. Notes already in Sioul's own storage stay there, since moving your files is your choice.

- **Boxes you tick while reading.** A checklist is read far more often than it is edited: a shopping list, the papers to bring. Switching to Edit to tick one box puts the whole Markdown text in front of you, for one character. So the boxes are ticked where they are read, and the tick changes that character alone, so that Obsidian, Nextcloud Notes and a sync app see the smallest change there is. A box is drawn where Markdown's own rules (CommonMark and GitHub's task lists) see one, never in a block of code, so what you see is what other programs see.
- **Your notes as plain files on your server, unless you choose sealed.** Notes are yours to read with any program: Nextcloud Notes on a phone, Obsidian, your server's own pages. Sealed in Sioul's sharing, only Sioul can open them; as plain files, other programs can, and so can whoever runs the server. So plain files are the way, and sealed stays a choice. Sioul does what Nextcloud's own client does, keeping both versions when a file changed on both sides, so that nothing is lost; and it never takes a file off your server because it went missing on a device, since a folder not plugged in or an access taken back looks the same as a deletion.

## For technical readers {#for-technical-readers}

- **Markdown**: CommonMark with tables, strikethrough and task lists (pulldown-cmark). Raw HTML is shown as written, except twelve plain formatting marks without attributes (`<b>`, `<i>`, `<u>`, `<s>`, `<em>`, `<strong>`, `<del>`, `<sub>`, `<sup>`, `<mark>`, `<kbd>`, `<br>`). A picture is shown only from this device or the notes folder, rebuilt from its address and size; a remote one becomes a link. The note is drawn by Qt's own rich text, not by a web engine, so no script can run.
- **Links**: `[[name]]`, `[[name#heading]]` and `[[name|text shown]]` are found as Obsidian finds them: a note whose path ends with the name, the same folder first, then the shortest path, then the notes' `aliases`. Markdown links are relative to the note.
- **Addresses**: a note is `sioul:note/<path>` (an IRI, RFC 3987), a message `mid:<Message-ID>` (RFC 2392), a task, an event or a contact `sioul:task/<UID>`, `sioul:event/<UID>`, `sioul:contact/<UID>`. Each tie is written in the thing that can hold it: a note's properties (its front matter: `title`, `tags`, `aliases`, and links to tasks, events, mail, contacts and drafts); a task's or an event's link and relation lines (`X-SIOUL-LINK`, `RELATED-TO`; RFC 9253's `LINK` read too), which CalDAV carries to your other devices and other programs keep; else a small local file, `links.toml`.
- **Links opened**: `http`, `https`, `mailto`, `tel`, and `file:///` on this device; a `file:///` link to a program opens its folder. Other schemes (`smb:`, `file://server/`, a desktop's own handlers) are refused, and the status line says so.
- **Files**: hidden folders, `.obsidian`, `.trash`, `.git`, `node_modules` and `target` are never read. A note is written beside its place, then renamed into it, so that a crash never leaves half a note; a path that would leave the notes folder is refused. Names that a system refuses, Windows' device names among them (`CON`, `NUL`, `AUX`…), are changed, so that notes travel between systems. A note's text is fingerprinted when it opens; if the file changed by the time you save, your version goes beside it.
- **Sealed sharing**: each note is compressed, then sealed with XChaCha20-Poly1305 in pieces of 1 MiB, each piece bound to its file, its place and whether it is the last, so that pieces cannot be swapped, cut or added. Its name in the folder is an HMAC-SHA-256 of its content's hash, under a key derived by HKDF-SHA-256: the names tell nothing, not even that two folders hold the same file. The key comes from your passphrase (12 characters at least) through Argon2id (version 1.3, 64 MiB, 3 passes, 1 lane) and stays in the system keyring, or Android's KeyStore on a phone or a tablet. Files over 64 MB stay on their device. A deletion reaches the other devices after ten minutes; many files gone at once from a folder still there are kept two weeks on your other devices, then leave them by themselves, unless you put them back. The folder's server still sees which device wrote (a random identifier), when, and how big each sealed file is. See [What it protects, and what it cannot hide](sharing.md#what-it-protects-and-what-it-cannot-hide).
- **Earlier versions**: a note or a paper kept as a pointer to its copy in the sharing folder, 12 days, whatever their number; copies (other files, notes whose copy has left the folder, and notes or papers another device deleted, moved there) the last 20 of each file and all those of the last 30 days, at most 1 GiB or a twentieth of the disk, whichever is smaller; kept on this device only and never shared.
- **Synced folders recognised**: Sioul does not carry a notes folder inside a Nextcloud, ownCloud, Dropbox, Syncthing, OneDrive, pCloud or Seafile folder, since that app already carries it; once Sioul's lists have moved, the same holds for the papers' and the letters' folders. Sioul's own lists are no longer in the notes folder then: they travel by Sioul's sharing alone, never refused.
