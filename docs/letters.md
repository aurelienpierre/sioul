# Written letters

A letter written in Sioul is one Markdown file with a YAML header, kept in the letters' folder beside the PDF Sioul renders from it, in the manner of LaTeX's `lettre` class. It is a letter of the Letters list like any scan: same states (received, sent, draft), same folders, same ties ([papers.md](papers.md), "Paper letters"). The user's side is the guide's [Papers and letters](../website/docs/guide/papers.md#writing-a-letter).

Code: `crates/sioul-core/src/letter/` (the format, the layout, the PDF, the object), `crates/sioul-cli/src/mcp/written.rs` (the agents' four tools), `crates/sioul-cli/src/letter.rs` (`sioul letter render`), `crates/sioul-app/src/writing.rs` and `qml/LetterEditor.qml` (the window's editor).

## The files

| File | What it is |
| --- | --- |
| `draft/[folders/]2026/2026-12-12 caisse-des-eaux-du-val.md` | The source: a YAML header and the body in Markdown. It is the truth. |
| `… .pdf` | The PDF rendered from it: same name, other ending. Everything that opens a letter's file opens it, an older Sioul included. |
| `… .pdf.sig` | Its detached OpenPGP signature, once signed (phase 2). |

- The name is made when the draft is made, from its day and its first recipient (`letter::file_stem`); a name taken gets " 2".
- `letters.toml` keeps the PDF as the letter's `file` and the source as `markdown` (format 2, unchanged). The list is an index of the source: `written::index` makes its `sender` (to whom, as `add_letter` writes for a letter sent), `dated`, `reference` (`our_ref`), `why` (the subject) and `registered` from the header, and `written::refresh` does it again when the source's name, size or time changed (`source`). The search reads the subject, the recipient and the body (`letters/<id>.txt`).
- `Letters::file_into` moves the source and the signature with the PDF (`siblings_of`), so a change of state or folder keeps the three together.
- **Older devices.** A Sioul of format 2 without this feature keeps `markdown` as an unknown key and shows the PDF as a scan. A Sioul before format 2 drops the key when it writes the list; the header carries the letter's `id`, so that a device that knows written letters can tie them again. The whole letters' folder travels as plain files in the sharing's part "papers": no new code there.

## The header

Read with `yaml-rust2` (real YAML: lists of maps, text on several lines), written back by Sioul itself in one fixed order (`letter::header::write`). Keys are English, lengths in millimetres. Every key is optional; a file is a letter when its header says `letter: 1`.

`id`, `format` (fr, us), `language`, `from` (`me/home`, `me/work`, `<person>/<place>`, or a map with `person`, `place`, `name`, `address`, `phone`, `email`), `from_shows`, `to` (a list of maps with `contact`, `person`, `place`, `name`, `attention`, `address`, or the short form `Name <sioul:contact/…>`), `place`, `date`, `our_ref`, `your_ref`, `subject`, `opening`, `closing`, `signature`, `signature_picture`, `enclosures`, `cc`, `ps`, `registered` (true, or a text), `envelope` (dl, c5, us10, none), `fold_marks`, `punch_mark`, `paper`, `font_size` (8 to 12), `margins`, `sent`, `how`, `tracking`.

- Keys it does not know are kept line for line, after the known ones.
- A number or a yes typed by hand is kept as typed ("00123" stays "00123"), and Sioul quotes such a text when it writes it.
- A header that does not read leaves the file as it is; the window and the agents get its line and why (`HeaderError`).
- **What is written prints; what is missing comes from the profile at each render.** "Mark as sent" writes out whatever was still taken from it (`letter::written_out`), so a sent letter keeps the address it left with.
- Placeholders in the body, the greeting, the closing, the subject and the post-scriptum: `{to.name}`, `{to.attention}`, `{from.name}`, `{place}`, `{date}`, `{subject}`, `{our_ref}`, `{your_ref}`; `\{` is a brace; an unknown one prints as typed and is said. No greeting is guessed from a name.

## Country formats

`crates/sioul-core/data/letter-formats/<cc>.toml`, built in, read as the invoices' presets: the paper, the margins, justified or ragged, hyphenated or not, the blocks' places, the words in each language, the address rules, and the window envelopes. No country has a code path of its own. France (A4, one right-hand axis at 112 mm for the date, the recipient and the signature; the body justified and hyphenated) and the United States (US Letter, block format at one inch, ragged right) exist; another country is one more file. The French registered-mail wording and the US address limits (5 lines of 40 characters) are written as choices in their files, to confirm.

Each envelope has two rectangles on the unfolded sheet (left, top, right, bottom, in millimetres from the sheet's left and top edges), computed from makers' sheets and the room the folded sheet has to slide ([research.md](research.md), "Written letters"):

| Envelope | Fold | Safe (always shows, 2 mm clear) | Zone (may show) |
| --- | --- | --- | --- |
| DL, window 45 × 100 on the right | 99, 198 | 102, 47, 188, 77 | 90, 34, 200, 90 |
| C5, the same window | 148.5 | 111, 57, 188, 84.5 | 90, 41.5, 210, 100 |
| US #10, window on the left | 98.425, 188.976 | 25.4, 66.675, 107.95, 82.55 | 0, 57.15, 136.525, 92.075 |

They were not tried on paper yet.

## The layout and the window check

`letter::layout::lay_out` places every block and returns it with its rectangle (`Placed`: part, page, millimetres). Tests compare places, never PDF bytes.

- The recipient's block is laid in the envelope's safe rectangle, packed to its top, at the body's size (11 pt at most), shrunk by half points down to 9 pt until every line fits; a line is never wrapped. When it does not fit at 9 pt, a remark names the line and the millimetres ("Line 2 is 4 mm too wide for a DL window."). Each letter also says which of the format's envelopes it fits.
- Nothing else goes in the zone: the sender stays left of it in France, the date line never wraps (a long one moves left to end at the margin), the flow starts under it. A block that still reaches it (a US sender's block of seven lines) is said.
- The flow: the registered-mail mention, the references, the subject, the greeting, the body (Markdown through `pulldown-cmark`: paragraphs, emphasis, strong, lists, quotations, headings as bold lines, links with their address; tables, pictures and footnotes print as their text and are said), the closing, the space for the pen and the printed name, the post-scriptum, the enclosures, the copies. No paragraph's first or last line alone on a page; the closing and the signature always with the body's last two lines; "n/N" at each page's foot when there are several.
- Fold marks 3.5 mm from the left edge, 2 mm long, 0.2 pt (KOMA-Script's values); the punch mark at half height, on demand.

## The engine

Sioul's own PDF writer: krilla 0.8 and rustybuzz 0.20, already built for every device, the phone included.

- `typeset.rs`: Liberation Sans in four faces (Italic and Bold Italic added, 2.1.5 as released, about 0.8 MB), shaped as krilla draws it; a character a face lacks is left out and said (a PDF/A never draws a missing glyph).
- Hyphenation: `hypher` 0.1.8 with French and English only (Liang's patterns, compiled in), at least 2 letters before a hyphen and 3 after, words of 6 letters or more; a word with a digit, an @, a slash or a dot inside (a postcode, a reference, an address) is never cut, nor one in capitals.
- Line breaking: each paragraph broken all at once, choosing among every way to break it the one whose lines leave the least room, squared, plus a cost per hyphen and more for two in a row (Sioul's own code, about 100 lines, rather than `textwrap` and `smawk`); then justified, the last line ragged, or ragged throughout.
- `pdf.rs`: a PDF/A-2b (a letter embeds no file), its dates the letter's own. **One source gives one file**: `render` reads no clock, today is given (`Context::today`), so two devices rendering one draft never disagree in the sharing.
- The invoices keep their own writer (`invoice/pdf.rs`) for now; moving both onto one print module is a later step, guarded by the invoices' tests.

## The object

`letter::written`: `create` (a new draft under `draft/`, its source and PDF, its id written in its header), `save` (a draft changed and rendered again; refused for a sent letter or a scan), `rerender` (a draft rendered again; a sent letter's frozen PDF read, never rendered), `mark_sent` (written out, rendered one last time, filed under `sent/` with its source and signature, done), `back_to_draft` (its signature removed, filed under `draft/` again), `refresh` (read again after a change by hand). Each runs inside `Letters::try_change_at`, under the list's lock.

An agent's `update_letter` setting `sent` on a written draft goes through `mark_sent` too (`mcp::written::freeze`), with the day it went (`sent_on`, today by default), how (`sent_how`) and its tracking number (`tracking`), as the window's card asks them; setting `draft` on a written letter sent goes through `back_to_draft`. Not done yet: the name made again with the day of sending (the name stays the draft's).

## The profile

`from: me/home` is looked up through the `letter::Profile` trait (`ProfileSender`: the name, the place's own name and its address in fields, street lines, postcode, city, state, country, or lines already made; a phone, an e-mail address). Fields are set by the letter's format (`ProfileSender::lines_in`: a French town line "69007 LYON", a US one "SPRINGFIELD IL 62704"), the country named only when it is not the format's own; the city goes on the date line. The household answers it (`impl letter::Profile for persons::Persons`): `me`, a person's id or their address `sioul:person/<id>` (`Persons::named_in_letter`), then `Person::letter_sender`: the name letters write (`Person::written_name`), the place of that label, else home, else the first (`Person::sender_place`), and the phone and e-mail address `Person::sender_block` picks (`sender_phone`, `sender_email`). The window and `sioul letter render` read the whole household; agents (`draft_letter`, `update_letter_draft`, `render_letter`) read you and the persons opened to agents, whose details `profile` already gives them, and a person kept from agents answers nothing there. With no name known, or `NoProfile` (`check_address`, which lays out a recipient alone), the sender is what the letter writes.

## Agents

Four tools beside `add_letter` and `update_letter` ([mcp.md](mcp.md)): `draft_letter`, `update_letter_draft`, `render_letter`, `check_address`. They never send, print or sign; each writing is said in the window with Undo; consent holds as for `add_letter`; the signature's picture is refused.

## The window

`LetterEditor.qml`, opened by the Letters page's **Write a letter** and by **Open the letter** on a written letter's card: the header as a form in four headed sections (To, From, Letter, Page) or as text (the switch **Header as text**), the body as Markdown; on a computer the page beside, on a phone under a **Page** tab. The page is rendered into the cache 300 ms after the typing stops (`writing::preview`, a file per content, the newest four kept), never into the letters' folder; the draft is saved when the editor closes, on **Export** (then opened in the system's reader to print it or keep a copy), before **Mark as sent…** and before **Send through La Poste online** (La Poste's online registered letter opened in the browser, the PDF's folder beside it). A sent letter shows read-only, with **Back to draft**. On Android Qt has no PDF viewer: the **Page** tab shows the remarks and **Open the PDF** hands it to the phone's reader.

The defaults live in the Letters page's ⚙: **Country format of written letters**, **Envelope of written letters**, **Under your address** (`[letters] format`, `envelope`, `from_shows`; an older Sioul passes them over).

## Tests

`letter::tests` (the header there and back, placeholders, address lines, the address in each envelope's window at every size or a remark, nothing else in the zone, the blocks' places per format, pages, hyphenation and line breaking, italics, one source one PDF, the sender from the profile and written out, the object's whole life), `writing::tests` (the form and the text one file), `mcp::tests::an_agent_drafts_renders_and_checks_letters`, `letter::tests` of the command line, and `tst_lettereditor.qml` (one pane on a phone, two on a computer, nothing past the edge, a card picked, a header that does not read, marked as sent then frozen).
