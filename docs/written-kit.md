# In writing

For whom a phone call costs more than a letter: the person's own words, kept ready, so that « write to me rather than call » takes one press. The user's side is the guide's [Contacts](../website/docs/guide/contacts.md#in-writing).

Code: `crates/sioul-core/src/phrases.rs` (what is read, filled, started and printed), `crates/sioul-core/data/phrases/{en,fr}.toml` (the starting texts), `crates/sioul-app/src/writtenkit.rs` with `qml/WrittenKit.qml` and `qml/PhraseButton.qml` (the window), `crates/sioul-cli/src/mcp/kit.rs` (the drafting tools).

## Two settings, and notes

There is no new kind of thing. The sheet « How to communicate with me » is one note of the notes folder; the ready sentences are the text notes of one of its folders, one sentence a note, named by the note. They are changed, searched, shared between devices and kept from agents as any note is.

```toml
[written]
sheet = "In writing/How to communicate with me.md"
phrases = "In writing/My ready sentences"
```

- Both are paths in the notes folder. The settings travel with the settings; the notes with the notes. A path not there on this device is said (« … is not in your notes »), never guessed.
- `phrases::list` gives the folder's own text notes by name: never those of a folder below, a hidden one, nor the sheet.
- A note's words are its text without its front matter and without the title on its first line.
- **The starting texts** are written only when the person asks (« Set up… », `phrases::start`), in the window's language, into the folder they name. A note already there under one of the names stays as it is and is taken as that text: pressed twice, or on two devices, nothing is written over. They hold no word of health.

## The inserts

`{name}`, `{email}`, `{date}`, `{to.name}`, `{task}`, `{project}`, filled when the sentence is put in (`phrases::Inserts`):

| Insert | From |
| --- | --- |
| `{name}` | The name the person goes by (`Person::written_name`). |
| `{email}` | The address the mail leaves from; elsewhere the one their letters show from home, else a mailbox's. |
| `{to.name}` | The first recipient with a name; the letter's « attention » line, else its recipient; who the conversation is with, when a card knows them. |
| `{date}` | The day of the appointment the draft is tied to, else the day its task was done (a call made). Never the task's date asked, never today, and nothing for an appointment that comes back: a wrong day would be worse than none. |
| `{task}`, `{project}` | The task the draft is tied to, and its project. |

What nothing is known for is left as « … », selected in the text, and said (« To fill in: the date. »). Braces with another word between them are left as typed.

## The sheet as a page

The sheet joins a mail or a letter as a PDF made from the note as it is at that moment (`phrases::sheet_file`), laid out as a page rather than a letter: `shape: page` ([letters.md](letters.md#a-page)). It is written among the files drafts hold of their own (`handed::Incoming::keep`), goes with the draft that takes it, and is tidied away a day after no draft holds it.

It is offered in « A paper » in a mail, and beside « Attach a file… » in a letter. In a mail to someone nobody dealt with yet (`spam::vouched`: never written to, no card, no site, no contract), it comes first in the menu; otherwise last. It is never attached by itself.

## A call's card {#a-call-s-card}

A task whose kind is « A call » (`call`) shows « For the call », folded, in its details (`sioul_core::callcard`, `CallTaskCard.qml`). It is made each time from what is there; nothing is stored on the task, and Sioul neither dials nor listens for it.

- **What to say first**: "Hello, I am {name}. It is about: {project}.", the task's title when it has no project. A ready sentence whose note is named « Opening of a call » (« Début d’un appel » in French) takes its place.
- **References**: those of the contracts tied to the task or to its projects, or whose party is a contact of the task, then those of the letters tied to them or filed in its projects, the newest first; each once, at most eight. None is guessed from a text.
- **Confirm in writing**, on the card once the call is done, and in the status line beside « Done ». It opens a draft to the task's contacts (`work::draft_about_task`), tied to the task: the sentence « I confirm what we said », as the person keeps it, else as the starting texts have it (`role = "confirm"`), the day the call was done, and what the notes say in the place of its line « - … ». A line ticked in the notes is a plain line; one not ticked, a question left without its answer, stays out. Nothing is sent, and sending it does nothing to the task.
- To have it asked by a task instead, the rule B.18 `call-done-confirm-task`, off until turned on ([rules.md](rules.md)).
- A contact with no e-mail address: the draft opens with nobody in « To ».

## "I am stuck"

The starting text of the role `stuck` (« I am stuck ») is the message "I need someone" writes for a task in no project (`phrases::stuck`), as the person keeps it, else as the starting texts have it ([projects.md](projects.md#handing-a-project-over)).

## Shown instead of said

On a phone, « Show in large letters… », at the end of « Sentence ▾ » and on the person's own page, lists the sheet and the ready sentences; one press shows its words alone on the screen, large (`ShowWords.qml`, `phrases::plain`). For a counter or a desk, when speaking does not come. Nothing is said aloud, kept or sent.

## The window

- `WrittenKit.qml`, on the person's own page in Contacts: the two parts, each opened or chosen again, and « Set up… ».
- `PhraseButton.qml`, « Sentence ▾ », in the mail, letter and text editors, hidden while there is no sentence. The list is read again at each press.
- Everything goes through one act made off the window's thread (`act_off` "written-kit"): `read`, `start`, `choose`, `phrase`, `sheet`, `call` (whether a task is one), `confirm`, `show`.

## Agents

The two settings are read and written by `edit_config`, under Notes (`agents::type_of_setting`); the notes by the notes' tools. `draft_message`, `draft_reply`, `draft_letter` and `draft_text` take `phrase`, and the first three `sheet` ([mcp.md](mcp.md)). Both ask that agents read the notes, and that the note be open to them; a refusal names only the sentences that are. Nothing is sent. `get_task` gives a call its card, `call`: the letters, the contracts and the opening kept from agents are left out.

## Tests

`phrases_tests.rs` (the list, the inserts and where each comes from, the start pressed twice, the page), `mcp::tests::fields_filed::a_ready_sentence_and_the_sheet_go_into_a_draft`, `tst_compose.qml`, `tst_lettereditor.qml`, `tst_texts.qml`, `tst_household.qml`; for the call's card, `callcard_tests.rs`, `mcp::tests::fields_filed::a_call_task_says_what_to_say_first_and_its_references`, `tst_cards.qml`, `tst_linepopups.qml`.
