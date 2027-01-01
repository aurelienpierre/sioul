# Written letters

A letter written in Sioul is one Markdown file with a YAML header, kept in the letters' folder beside the PDF Sioul renders from it, in the manner of LaTeX's `lettre` class. It is a letter of the Letters list like any scan: same states (received, sent, draft), same folders, same ties ([papers.md](papers.md), "Paper letters"). The user's side is the guide's [Papers and letters](../website/docs/guide/papers.md#writing-a-letter).

Code: `crates/sioul-core/src/letter/` (the format, the layout, the PDF, the object), `crates/sioul-cli/src/mcp/written.rs` (the agents' four tools), `crates/sioul-cli/src/letter.rs` (`sioul letter render`), `crates/sioul-app/src/writing.rs` and `qml/LetterEditor.qml` (the window's editor).

## The files

| File | What it is |
| --- | --- |
| `draft/[folders/]2026/2026-12-12 caisse-des-eaux-du-val.md` | The source: a YAML header and the body in Markdown. It is the truth. |
| `… .pdf` | The PDF rendered from it: same name, other ending. Everything that opens a letter's file opens it, an older Sioul included. |
| `… .pdf.sig` | Its detached OpenPGP signature, once signed (phase 2). |
| `… .attached.formulaire.pdf` | An attachment, copied beside the source ("Attachments" below). |

- The name is made when the draft is made, from its day and its first recipient (`letter::file_stem`); a name taken gets " 2".
- `letters.toml` keeps the PDF as the letter's `file` and the source as `markdown` (format 2, unchanged). The list is an index of the source: `written::index` makes its `sender` (to whom, as `add_letter` writes for a letter sent), `dated`, `reference` (`our_ref`), `why` (the subject) and `registered` from the header, and `written::refresh` does it again when the source's name, size or time changed (`source`). The search reads the subject, the recipient and the body (`letters/<id>.txt`).
- `Letters::file_into` moves the source, the signature and the attachments with the PDF (`siblings_of`), so a change of state or folder keeps them together.
- **Older devices.** A Sioul of format 2 without this feature keeps `markdown` as an unknown key and shows the PDF as a scan. A Sioul before format 2 drops the key when it writes the list; the header carries the letter's `id`, so that a device that knows written letters can tie them again. The whole letters' folder travels as plain files in the sharing's part "papers": no new code there.

## The header

Read with `yaml-rust2` (real YAML: lists of maps, text on several lines), written back by Sioul itself in one fixed order (`letter::header::write`). Keys are English, lengths in millimetres. Every key is optional; a file is a letter when its header says `letter: 1`.

`id`, `format` (fr, us, us-modified), `language`, `from` (`me/home`, `me/work`, `<person>/<place>`, or a map with `person`, `place`, `name`, `address`, `phone`, `email`), `from_shows`, `to` (a list of maps with `contact`, `person`, `place`, `name`, `attention`, `address`, or the short form `Name <sioul:contact/…>`), `place`, `date`, `our_ref`, `your_ref`, `answers` (the letter or the message it answers, by its address, never printed: **Reply by letter** and a message's **Add ▾ ▸ A letter to the sender** write it, the save where it first says so ties the two in `links.toml`, tried again at the next one if it could not, so that a tie taken off stays off, and the received letter's card says its answer, `Letters::answer_to`), `subject`, `opening`, `closing`, `signature`, `signature_picture`, `enclosures`, `attachments` (a list of maps with `file`, `from`, `pages`, `fit`, `layout`, `turn`, or a file's name alone), `cc`, `ps`, `registered` (true, or a text), `envelope` (dl, c5, us10, none), `fold_marks`, `punch_mark`, `paper`, `font_size` (8 to 12), `margins`, `sent`, `how`, `tracking`.

- Keys it does not know are kept line for line, after the known ones.
- A number or a yes typed by hand is kept as typed ("00123" stays "00123"), and Sioul quotes such a text when it writes it.
- A header that does not read leaves the file as it is; the window and the agents get its line and why (`HeaderError`).
- **What is written prints; what is missing comes from the profile at each render.** "Mark as sent" writes out whatever was still taken from it (`letter::written_out`), so a sent letter keeps the address it left with.
- Placeholders in the body, the greeting, the closing, the subject and the post-scriptum: `{to.name}`, `{to.attention}`, `{from.name}`, `{place}`, `{date}`, `{subject}`, `{our_ref}`, `{your_ref}`; `\{` is a brace; an unknown one prints as typed and is said. No greeting is guessed from a name.

## A page

`shape: page` makes a page rather than a letter: the sender's name and address at its head, the date at the top right, the subject as its title, then the body. No recipient, greeting, closing, room for a signature nor envelope window; the remarks about them are not made. Used by the sheet « How to communicate with me » ([written-kit.md](written-kit.md)) and by a project handed over ([projects.md](projects.md#handing-a-project-over)). A list on a page closes its lines together. An empty `shape`, or a word this Sioul does not know, is a letter.

## Country formats

`crates/sioul-core/data/letter-formats/<cc>.toml`, built in, read as the invoices' presets: the paper, the margins, justified or ragged, hyphenated or not, the blocks' places, the words in each language, the address rules, and the window envelopes. No country has a code path of its own. France (A4, one right-hand axis at 112 mm for the date, the recipient and the signature; the body justified and hyphenated) and the United States (US Letter, block format at one inch, ragged right) exist; a file may hold another arrangement of the same letter (`[variant.<name>]`, `format::VARIANTS`): `us-modified`, the modified block, its date, closing and signature from the sheet's centre; another country is one more file. The French registered-mail wording and the US address limits (5 lines of 40 characters) are written as choices in their files, to confirm.

Each envelope has two rectangles on the unfolded sheet (left, top, right, bottom, in millimetres from the sheet's left and top edges), computed from makers' sheets and the room the folded sheet has to slide ([research.md](research.md), "Written letters"):

| Envelope | Fold | Safe (always shows, 2 mm clear) | Zone (may show) |
| --- | --- | --- | --- |
| DL, window 45 × 100 on the right | 99, 198 | 102, 47, 188, 77 | 90, 34, 200, 90 |
| C5, the same window | 148.5 | 111, 57, 188, 84.5 | 90, 41.5, 210, 100 |
| US #10, window on the left | 98.425, 188.976 | 25.4, 66.675, 107.95, 82.55 | 0, 57.15, 136.525, 92.075 |

They were not tried on paper yet.

### An envelope of your own

`letter::own`: an envelope measured by the person, kept in the settings (`[letters.envelopes.<id>]`: `name`, `paper` (a4, letter), `folded` (3, 2, 1), `left`, `top`, `right`, `bottom`, in millimetres on the unfolded sheet: what always shows, however the sheet slides), shared between devices an entry each; an older Sioul passes them over. `with_own` adds those of a format's paper after its own, so that a header's `envelope: <id>`, the default, the editor's list and the agents take them alike. The safe rectangle is the one measured, 2 mm inside; the zone is wider by what the sheet can slide (15 mm across, 12 mm up and down: Sioul's choice, from the makers' sheets). A window lower than the format's pushes the text down under it, and one on the other side of the sheet takes the address there. `own::sheet` draws the test sheet (a grid in millimetres, numbered each centimetre, with its fold lines and what to do), a PDF of one page.

`EnvelopesSettings.qml` (Letters ▸ ⚙ ▸ **Your own envelopes**) lists them and has one form; it asks off the window's thread (`actOff` "letter-envelopes", `writing::envelopes`), refuses a name left empty, a window too small for an address, and numbers past the sheet.

### Several recipients

`lay_out` lays the letter out once for each entry of `to`, as if it were alone (its address, `{to.name}`, its own page numbers), and puts the copies one after the other in one PDF; `Laid::copies` says how many pages each takes, and the attachments are drawn after each copy, read once. A remark about an address names whose it is (`Remark::For`). The form shows one recipient at a time (`to_at` among `to`, neither in the file): **Add a recipient**, a button for each, **Remove this recipient**; one left empty is not written.

## The layout and the window check

`letter::layout::lay_out` places every block and returns it with its rectangle (`Placed`: part, page, millimetres). Tests compare places, never PDF bytes.

- The recipient's block is laid in the envelope's safe rectangle, packed to its top, at the body's size (11 pt at most), shrunk by half points down to 9 pt until every line fits; a line is never wrapped. When it does not fit at 9 pt, a remark names the line and the millimetres ("Line 2 is 4 mm too wide for a DL window."). Each letter also says which of the format's envelopes it fits.
- Nothing else goes in the zone: the sender stays left of it in France, the date line never wraps (a long one moves left to end at the margin), the flow starts under it. A block that still reaches it (a US sender's block of seven lines) is said.
- The flow: the registered-mail mention, the references, the subject, the greeting, the body (Markdown through `pulldown-cmark`: paragraphs, emphasis, strong, lists, quotations, headings as bold lines, links with their address; tables, pictures and footnotes print as their text and are said), the closing, the space for the pen (or the signature's picture, with `signature_picture: true`: at most 60 × 20 mm, its proportions kept, from `Profile::signature`, the picture of the sender's record; none kept is a remark, `no-signature`) and the printed name, the post-scriptum, the enclosures, the copies. No paragraph's first or last line alone on a page; the closing and the signature always with the body's last two lines; "n/N" at each page's foot when there are several.
- Fold marks 3.5 mm from the left edge, 2 mm long, 0.2 pt (KOMA-Script's values); the punch mark at half height, on demand.

## The engine

Sioul's own PDF writer: krilla 0.8 and rustybuzz 0.20, already built for every device, the phone included.

- `typeset.rs`: Liberation Sans in four faces (Italic and Bold Italic added, 2.1.5 as released, about 0.8 MB), shaped as krilla draws it; a character a face lacks is left out and said (a PDF/A never draws a missing glyph).
- Hyphenation: `hypher` 0.1.8 with French and English only (Liang's patterns, compiled in), at least 2 letters before a hyphen and 3 after, words of 6 letters or more; a word with a digit, an @, a slash or a dot inside (a postcode, a reference, an address) is never cut, nor one in capitals.
- Line breaking: each paragraph broken all at once, choosing among every way to break it the one whose lines leave the least room, squared, plus a cost per hyphen and more for two in a row (Sioul's own code, about 100 lines, rather than `textwrap` and `smawk`); then justified, the last line ragged, or ragged throughout.
- `pdf.rs`: a PDF/A-2b (a letter embeds no file), its dates the letter's own; a plain PDF 1.7 once another PDF's pages are attached, since krilla's validator cannot vouch for what another file holds (`ValidationError::EmbeddedPDF`), and when the validator refuses a letter for any other reason (a CMYK picture without its profile), rather than none. **One source gives one file**: `render` reads no clock, today is given (`Context::today`), so two devices rendering one draft never disagree in the sharing.
- The invoices keep their own writer (`invoice/pdf.rs`) for now; moving both onto one print module is a later step, guarded by the invoices' tests.

## The object

`letter::written`: `create` (a new draft under `draft/`, its source and PDF, its id written in its header), `save` (a draft changed and rendered again; refused for a sent letter or a scan), `rerender` (a draft rendered again; a sent letter's frozen PDF read, never rendered), `mark_sent` (written out, rendered one last time, filed under `sent/` with its source and signature, done), `back_to_draft` (its signature removed, filed under `draft/` again), `refresh` (read again after a change by hand), `follow_sources` (a draft's PDF and search text made again after an Undo put its source back; the source and the list untouched), `save_read` (the editor's save, below). Each runs inside `Letters::try_change_at`, under the list's lock. A source and a PDF already there are written beside and put in their place whole, their permissions kept: a full disk or a stop leaves the one before. When the list can't be written, what was done to the files is taken back (`Letters::done`: each file moved back, the source, the PDF and the signature as they were), so that the list still names them.

An agent's `update_letter` setting `sent` on a written draft goes through `mark_sent` too (`mcp::written::freeze`), with the day it went (`sent_on`, today by default), how (`sent_how`) and its tracking number (`tracking`), as the window's card asks them; setting `draft` on a written letter sent goes through `back_to_draft`. Not done yet: the name made again with the day of sending (the name stays the draft's).

## Attachments

`letter/attach.rs`. A written letter prints files after its own pages, in the order its header lists them (asked for on 14 December 2026; [research.md](research.md), finding 100).

```yaml
attachments:
  - file: formulaire.pdf
    from: /home/camille/Téléchargements/formulaire.pdf
    pages: 3-4
    fit: resize
  - file: carte-recto.jpg
    layout: packed
    turn: 90
```

- **Where they are.** Each is a copy beside the source, `x.attached.<name>` beside `x.md`, never a link: a sent letter keeps what it left with, the sharing carries it as it carries the source, and `file_into` moves and renames it with the letter. The header names it by what follows `.attached.`, so a renaming keeps the tie. `from` says where it was copied from (a path, a paper's or a letter's address), for the record only.
- **Read through a lookup.** `render` still reads no file: `Context::attached` gives the bytes (`written::Beside` beside the source; `NoAttached` for a letter not saved yet). A name with a folder, `..`, a dot first or a character a file name cannot hold is never asked for (`attach::plain_name`), so a header written by hand cannot pull another file into a PDF.
- **What they are**, by their first bytes: PDF, JPEG, PNG, WebP, GIF (krilla's `pdf` and `raster-images` features: hayro-write and hayro-syntax 0.7, png, zune-jpeg, gif, image-webp, imagesize; all MIT, Apache-2.0 or Zlib, pure Rust, built for the phone too). TIFF is said and left out: krilla does not read it.
- **A PDF's pages.** `pages` keeps some (`3-4`, `1, 3, 5-7`, `5-`; all by default; a page named beyond the last is said). Each kept page is compared with the letter's paper within 2 mm, either way up (an A4 page lying sideways is A4). One that differs keeps its own size and is said (`attachment-size`), unless `fit: resize` scales it whole into the letter's paper, in proportion, centred, in its own orientation, never cropped. Pages are drawn as they are, through `Surface::draw_pdf_page`: vectors and text kept. hayro-write copies a page's content and resources, not its annotations: a filled form's fields, notes and stamps do not print, and a PDF that has some (any annotation but a link or a note's pop-up) is said (`attachment-annotations`).
- **Pictures.** Their own orientation tag (EXIF 1 to 8, mirrors included) is always applied, then `turn` (0, 90, 180 or 270, clockwise). A picture that states a density of 150 dpi or more prints at its true size (a card scanned at 300 dpi prints at the card's size); under that (a camera's 72) or with none it has no true size. `layout: page` (the default): alone on a page, within 10 mm margins, as large as they allow, never larger than its true size. `layout: packed`: the packed pictures that follow each other share pages, each at its true size or, without one, fitted to half a page; sorted by height, each placed in the first row or page where it fits (first fit by decreasing height), 5 mm apart, never turned sideways to fit.
- **Upright by Tesseract.** When a picture is attached on a computer whose Tesseract has its orientation model (`osd`), `sioul_sync::ocr::upright` asks once (`--psm 0`) and its answer, the clockwise turn that sets the stored pixels upright, becomes the picture's `turn`, less the tag's own turn (Tesseract reads the pixels and ignores the tag: `attach::turn_from_osd`), only when its confidence is 5 or more. On a phone, without the model, or with too little text, `turn` stays 0. The guess is written, shown and turned back with one press; the render never calls a program.
- **The page count** of `Rendered` includes the attachments' pages; the letter's own "n/N" counts its own pages only. `Rendered::attachments` lists each as read (`attach::Listed`: its kind, its pages and their sizes, the pages kept, those of another size, its annotations, its pixels and density), and `Listed::say` its line in the person's words ("PDF, pages 3, 4 of 5, resized to A4").
- `written::attach` copies a file beside a draft (" 2" when the name is taken), clears the other kind's options, and adds its name to `enclosures` once, as a line the person can change; `written::detach` removes its copy and that line when no other attachment gives the same; `written::copy_attachments` gives a copy of a letter copies of its own.
- **Older devices.** A Sioul without attachments keeps `attachments:` as an unknown key, but renders and prints the letter without them and moves the letter without its attachment files: a draft rendered there is rendered whole again here; a letter marked as sent there has a frozen PDF without them ("Back to draft" here, then mark it again).
- **Where PDF forms meet it.** A form filled elsewhere is attached flattened (printed to a PDF), or its fields print empty; the PDF forms work gives a flattened copy, which is attached as any PDF.

## The profile

`from: me/home` is looked up through the `letter::Profile` trait (`ProfileSender`: the name, the place's own name and its address in fields, street lines, postcode, city, state, country, or lines already made; a phone, an e-mail address). Fields are set by the letter's format (`ProfileSender::lines_in`: a French town line "69007 LYON", a US one "SPRINGFIELD IL 62704"), the country named only when it is not the format's own; the city goes on the date line. The household answers it (`impl letter::Profile for persons::Persons`): `me`, a person's id or their address `sioul:person/<id>` (`Persons::named_in_letter`), then `Person::letter_sender`: the name letters write (`Person::written_name`), the place of that label, else home, else the first (`Person::sender_place`), and the phone and e-mail address `Person::sender_block` picks (`sender_phone`, `sender_email`). The window and `sioul letter render` read the whole household; agents (`draft_letter`, `update_letter_draft`, `render_letter`) read you and the persons opened to agents, whose details `profile` already gives them, and a person kept from agents answers nothing there. With no name known, or `NoProfile` (`check_address`, which lays out a recipient alone), the sender is what the letter writes.

## Agents

Four tools beside `add_letter` and `update_letter` ([mcp.md](mcp.md)): `draft_letter`, `update_letter_draft`, `render_letter`, `check_address`. They never send, print or sign; each writing is said in the window with Undo; consent holds as for `add_letter`; the signature's picture is refused, and `update_letter_draft` takes off the one the person put, since the words changed. `draft_letter` and `update_letter_draft` take `attachments`, the whole list in order: `{ add }` copies a file in (a whole path, `sioul:paper/…` or `sioul:letter/…`, refused when kept from agents), `{ file }` keeps one beside the letter with the options given changed, one left out is taken off; every file is read and checked before anything changes, copies are made before any is removed, and a picture added without a turn is turned by Tesseract when this computer can tell. Their answers and `render_letter`'s give each attachment as read, with its line. Undo of an agent's change removes the copies it made, gives back the list it changed, and renders the draft's PDF and its search text again from the source put back (`follow_sources`); a copy it took off, kept a month in Sioul's state folder (`agentwrites::set_aside`, `mcp/taken-off`), is moved back beside the letter first. A draft the person changed while the agent's change was prepared is refused, nothing written, and the agent told to read it again.

## The window

**Add a letter…** on the Letters page, on every device, and **A paper letter…** in the New menu ask first which one, in a small card of two answers, each a line and what it does (its accessible name and description): **A letter I received** (the scan's picker, as before; on a phone not offered, its description saying that a phone reads no scan) and **A letter to write**. The first answer offered holds the focus; Tab moves, Return, Enter or Space choose, Escape closes.

`LetterEditor.qml`, opened by **A letter to write**, by **Write a letter** on a contact's postal address (`main.qml`'s `writeLetterTo`, its recipient given), and by **Open the letter** on a written letter's card: the header as a form in four headed sections (To, From, Letter, Page) or as text (the switch **Header as text**), the body as Markdown; on a computer the page beside, on a phone under a **Page** tab. The page is rendered into the cache 300 ms after the typing stops (`writing::preview`, a file per content, the newest four kept), off the window's thread, one at a time (`actOff` "letter-preview"), never into the letters' folder; the draft is saved when the editor closes, on **Export** (then opened in the system's reader to print it or keep a copy), before **Mark as sent…** and before **Send through La Poste online** (La Poste's online registered letter opened in the browser, the PDF's folder beside it). A sent letter shows read-only, with **Back to draft**. On Android Qt has no PDF viewer: the **Page** tab shows the remarks and **Open the PDF** hands it to the phone's reader.

**Another writer meanwhile** (an agent, another device, an Undo, a hand): the editor keeps the fingerprint of the source it read (`written::stamp`) and gives it back when it saves. Nothing is ever written over a source changed since: the text typed goes beside it as a new draft, in the same folder, with its project, its tags and copies of its attachments (`written::keep_beside`), the editor goes on with that draft and says so, as it does for a letter sent or removed meanwhile. Nothing typed, the letter is shown as it is now before it is exported, marked as sent, sent or copied. A source that can't be read is said and not opened, never shown empty.

Under the form, **Attachments**: each one's name and its line, with **Pages…** (a PDF: its pages and their size asked again), **Turn** (a picture, a quarter clockwise) and **Remove**; then **Attach a file…** (PDF and pictures, several at once, the system's picker, a phone's too). A new letter is saved first, so that its files have a place. Each file is looked at before anything is copied (`writing::look`: its kind, its pages and their sizes against the letter's paper), then one card asks once: all pages or only some (a field, the sizes looked at again when it changes), what to do with pages of another size (**Resize them to A4**, **Make the whole letter US Letter** when they are all US Letter, **Keep them as they are**), and pictures one per page or on the fewest pages (the fewest when there are several). A file neither PDF nor picture is said and left out. The answers go to `writing::attach`, which copies each beside the source and returns the editor's source with it listed; the editor saves it. "Write again from this one" copies the attachments too, from the source as it stands; the copy answers nothing (`answers` left out).

The defaults live in the Letters page's ⚙: **Country format of written letters**, **Envelope of written letters**, **Under your address** (`[letters] format`, `envelope`, `from_shows`; an older Sioul passes them over), and **Your own envelopes** (above).

## Tests

`letter::own::tests` (an envelope of one's own in each format of its paper, kept and removed, the sheet), `letter::attach_tests::each_recipient_has_a_copy_with_its_attachments`, `tst_envelopes.qml`, `letter::attach_tests` (the header with attachments there and back, page specs, sizes either way up, copies' names, a picture's own size, density, tag and Tesseract's turn, a PDF's pages kept, resized and centred, chosen, beyond the last, filled fields said and links not, cards packed four to a page and alone at their true size, photos without density, a turned picture, what is missing, unreadable, outside the letter or TIFF said and never read, the remarks and lines in both languages, the render with PDF/A kept or not and one source one PDF, the files moving with the letter, detached, copied), `ocr::tests::tesseract_s_turn_is_read_when_it_is_sure`, `mcp::tests::an_agent_attaches_pdf_pages_and_pictures_to_a_draft`, `writing::tests::the_form_carries_the_attachments` and `a_file_is_looked_at_before_it_is_attached`, `tst_letters.qml` (the chooser by pointer and keyboard, its accessible words, a phone's), `tst_lettereditor.qml` (attached after one card of questions, turned, asked again, removed, copied), `letter::tests` (the header there and back, placeholders, address lines, the address in each envelope's window at every size or a remark, nothing else in the zone, the blocks' places per format, pages, hyphenation and line breaking, italics, one source one PDF, the sender from the profile and written out, the object's whole life), `writing::tests` (the form and the text one file), `mcp::tests::an_agent_drafts_renders_and_checks_letters`, `letter::tests` of the command line, and `tst_lettereditor.qml` (one pane on a phone, two on a computer, nothing past the edge, a card picked, a header that does not read, marked as sent then frozen).
