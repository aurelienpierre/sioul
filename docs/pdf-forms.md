# PDF forms and signatures

Administrations hand out forms as PDFs that can be filled on a screen (a CERFA, a health insurer's request, a school's registration). Filling one meant a program of its own, and an AI agent that wrote the answers had to rely on its own PDF libraries, out of reach for anyone without such an agent. Sioul fills them itself, in its window and for agents, and keeps the person's signature as a picture beside their other details, so that forms and letters can carry it.

Code: `crates/sioul-core/src/pdfform/` (reading, filling, drawing, flattening), `crates/sioul-core/src/signature/` (the signature's picture, its PNG), `crates/sioul-cli/src/mcp/forms.rs` (the agents' tools), `crates/sioul-app/src/pdfforms.rs` and `qml/PdfFormDialog.qml`, `qml/SignaturePad.qml`, `qml/PersonDialog.qml` (the window).

## What is read
A form as PDF defines it (an AcroForm, ISO 32000, 12.7), read with lopdf 0.47 (MIT, pure Rust, the phone included), its streams bounded at 64 MB each, so that a form from anywhere is read without trusting it (`pdfform::read`). Each terminal field of the tree, in the order of the pages, then top to bottom and left to right:

| Field | |
|---|---|
| `name` | its whole name, its parents' first (`identity.name`): how it is filled |
| `label` | what the form calls it for people (`/TU`); empty when it says nothing |
| `kind` | `text`, `date` (a text whose format script writes a date: `AFDate_FormatEx("dd/mm/yyyy")`, or one of `AFDate_Format(n)`'s), `password`, `check`, `radio`, `choice` (a drop-down), `list`, `signature`, `button`, `file` |
| `value`, `values` | its value as the file keeps it (a box's or a button's state, a choice's value), the values of a list where several may be chosen |
| `options` | its choices: a list's value and label; a box's or a button's "on" state, labelled by `/Opt` when it gives their values |
| `multiline`, `comb`, `max_len` | on lines; in boxes of one letter; how many letters it takes |
| `read_only`, `required` | its marks; a button, a file to attach and a field signed digitally are read-only here |
| `multiple`, `editable` | several values may be chosen (a list); another text may be typed (a drop-down) |
| `date_format` | how a date is written, for a date |
| `places` | each widget's page (from 1) and box, in millimetres from the top-left corner of the page as it shows (its crop box, turned by `/Rotate`) |

A field takes from its parents and the form what it does not say (its kind, flags, value, default appearance, alignment, length, options). A widget is found on its page by the page's annotations, else by its `/P`.

**XFA**, Adobe's other kind of form, which Acrobat alone draws (`Xfa`): an AcroForm with an XFA part and fields to fill is `both`, filled through its fields; one with no field, or whose catalog says `NeedsRendering`, is `only`: said plainly, never filled ("This form is an XFA form: Sioul cannot fill it. Open it in Adobe Acrobat Reader, or print it and fill it by hand.").

**Encryption.** A form encrypted with no password to open (most administrative forms: filling allowed, changes not) is read and filled, and its copy keeps the encryption. One that needs a password to open is said (`Problem::Password`).

## The copy
`pdfform::fill` checks every value first (an unknown field, a read-only one, a text too long, a value that is none of the choices, a value of the wrong kind): one that does not fit says which field and why, and nothing is made. Then it writes **the original's bytes, untouched, followed by an update** (ISO 32000, 7.5.6): each object changed or added, a cross-reference section of the original's kind (a table or a stream), and a trailer pointing back. A digital signature already in the form stays valid for what it signed, and the copy can be filled again (an update after the update). A file whose cross-reference data had to be repaired to be read (an offset corrected, the table rebuilt) is first written anew whole, then updated, so that the update never points back at a table readers distrust. Bytes before the header are left out.

- **A text**: its value written as a text string (PDFDocEncoding, or UTF-16 with its mark), a rich value taken out (Acrobat would show it instead). A date given as 2026-12-14 is written in the field's own format.
- **A box or a button**: its value, and each widget's state (`/AS`), its "on" state when it is the one chosen, else `Off`. A box the form drew no appearance for gets one (ZapfDingbats' ✔, and nothing).
- **A list or a drop-down**: its value or values, and their places among the options (`/I`).
- **Its appearance**, drawn by Sioul (`draw.rs`): what readers that do not draw fields themselves show, and what flattening puts on the page. In Helvetica, one of PDF's standard fonts (no file embedded), in WinAnsi: French and the other Western European languages; another letter is drawn "?". At the size and colour the field's default appearance says (`/DA`), fitted when it says 0 (shrunk to its width on one line, to its height on lines), in boxes for a comb field, aligned as `/Q` says, turned as the widget is (`/MK /R`), clipped to its box. Readers are also asked to draw the fields again with the form's own fonts (`NeedAppearances`), so that Acrobat and others show every letter.
- **XFA**: the form's XFA part and `NeedsRendering` taken out of the copy, so that every reader shows the values written in its fields.
- **The signature** (`Fill::signature`): the picture placed as an image with its alpha as a soft mask, in a field's box (a signature field, or any other) or at a place of a page (millimetres from the page's top-left corner as it shows, 50 mm wide unless said, its height from its proportions), fitted in the box with its proportions kept, centred, upright as the page shows when the page is turned. A signature field signed digitally already is refused. The field itself stays unsigned: no digital signature is made.
- **Flattened** (`Fill::flatten`): each visible widget's appearance (its own, or that of the state it shows) drawn into its page where the widget is (its box through its matrix, fitted to its rectangle: ISO 32000, 12.5.5), the widgets taken out of the pages' annotations, the form out of the catalog. Nothing is left to fill.
- **On a page**, what is drawn comes after the page's own content, which is put inside `q … Q`, so that a state it leaves changed does not move it; the objects it draws are named in the page's own resources (those it inherits copied into it first).

## Your signature
One picture per person (`persons::Person::signature`, format 4 of `persons.toml`; [persons.md](persons.md)): a PNG in base64, at most 1,600 × 800 pixels, cropped to the ink with a margin of 4 pixels, its ground transparent (`signature::Signature`). One field, so that the sharing carries it whole: a signature changed on the phone arrives whole on the computer. An older Sioul keeps it as written and shows nothing of it.

- **Drawn** (`SignaturePad.qml`): dark ink on a light pad, with a finger, a pen or the mouse, each stroke smoothed; its PNG handed to the backend, which crops it.
- **From a scan or a photo** (`pdfforms::signature_from_file`): Qt reads the picture (any format it reads, a phone's document copied first: `chosen.rs`), at most 2,000 pixels wide; the core makes its paper transparent (`ink_of_scan`: the paper's lightness is that of most pixels, their 80th percentile, the ink's the darkest, their 2nd; a pixel within a fifth of the way from paper to ink is transparent, past half of it opaque, partly so between; its colour kept, blue ink stays blue), then crops it.
- **Kept** with the person's details when their form is saved (`persons.rs`, `save`): a picture that does not read leaves the kept one; "" takes it out.
- **Its words never promise a legal value**: "A picture of the signature, for the forms and letters you print or send. It is not an electronic signature in the legal sense."

## In the window
- **Fill the form…** on a PDF of the notes folder (its view), on a paper's file (its form), and **New ▸ A PDF form to fill…** (any file chosen). The card (`PdfFormDialog.qml`) shows the pages beside the fields on a computer, the fields alone on a phone; each field by its label and its kind, required ones marked with "*", read-only ones shown and never editable; a date picked; boxes, buttons and lists as such.
- **Signature**: **Sign this form**, whose (when several persons have one), and where: in the form's signature field, or at a place of a page, its signature dragged on a sketch of the page with the form's fields outlined, its page and width chosen.
- **The copy**: **Save a filled copy** writes it beside the original, "<name> – filled.pdf" ("– rempli" in French), under a free name ("– filled 2"); **Save as…** writes it where the system's dialog says, never over the original. **Flatten the copy** draws the fields into its pages. Saved, its name is said with **Open**.
- **The person's form** (`PersonDialog.qml`), every person's, yours included: **Signature**, its picture, **Draw…**, **From a scan or a photo…**, **Take out**, the sentence on its legal value.
- An XFA form says so, with nothing to save.

## For agents
Through `sioul mcp` ([mcp.md](mcp.md#pdf-forms)):
- **`pdf_form`** reads a form: each field's whole name, kind, label, value, choices, marks, length, date format and places; whether it is XFA, encrypted, signed. Read-only.
- **`fill_pdf_form`** fills it by field name (a text; a date as 2026-12-14; true or false for a box; a choice's value or label; a list of texts; null empties a field), places a signature (`{field}` or `{page, x, y, width, height}`; the person's, or that of someone of the household opened to agents), flattens on request, and writes the copy beside the original under a free name, or under `save_as` (a file's name alone, never over a file there). Said in the window with Undo: Undo takes the copy away while its bytes are those the agent left (`agentwrites::FileChange::made`, by its SHA-256).
- **The form is named by its address**: `sioul:note/<path>` or its path inside the notes folder (as the notes' switches allow; the copy's folder too), `sioul:paper/<id>`, `sioul:letter/<id>` (as their own switches allow). A path rooted, with a drive, a share or `..`, by either separator, is refused on every system (`pdfform::leaves_its_folder`, the rule of a project's main note), and so is one that a link leads out of the notes folder.
- **`profile`** says whether each person has a signature and its size, and gives its picture with `with_signature`; **`update_profile`** takes `signature` (a PNG in base64, or a data URL; made transparent and cropped as the window makes it; "" takes it out).

## Not built
- Letters do not place the signature yet: the core's `fill` with a `SignAt::Place` puts it on any PDF, the letters editor (`letter/`) is where it would be wired.
- A mail's attachment is filled once saved (as a paper, into the notes folder, or anywhere for the window's New ▸ A PDF form to fill…); agents reach notes, papers and letters only.
- Letters outside WinAnsi in Sioul's own drawing of a field (readers that redraw fields show them).
- A photo's orientation (EXIF) is not followed when a signature is taken from it.
- A digital signature (PAdES): see the research on legal electronic signatures.

## Tested
- `cargo test -p sioul-core pdfform`: a made-up form with each kind of field (`pdfform::sample`) read whole (names, labels, kinds, dates, choices, places in millimetres, order); filled and read back (French letters, a date written in its format, lines, a comb, a box, a button, a drop-down by its label, a list of two), the original's bytes first, readers asked to redraw, the name drawn in WinAnsi; filled again from the copy; each refusal (unknown, read-only, too long, not a choice, wrong kind, nothing asked); the signature in its field, on a page turned a quarter (upright), at a place, a page or place not there refused, its image and soft mask; flattened (the fields drawn, none left, the box's tick and the name in the page); an encrypted form filled, its copy encrypted with nothing in clear; a password to open said; XFA alone said and never filled, XFA with fields filled and its XFA part taken out; a cross-reference table, bytes before the header, and a damaged `startxref` each filled; dates written in a format and read from a script; the default appearance read, WinAnsi, Helvetica's widths, lines cut; paths leaving their folder on every system's forms.
- `cargo test -p sioul-core signature`: PNG written and read back; others' PNGs (grey with a transparent key, each filter, a palette of two bits with transparency, sixteen bits), a damaged, interlaced or huge one refused; a scan's paper and dust made transparent, the ink's colour kept, cropped; a drawing kept, made 1,600 wide, its edge not greyed; base64 and data URLs. `persons`: a signature kept whole in `[me]`, read back, kept by an older Sioul as written, joined, a damaged one none. `agentwrites`: a file that is no text put back by its digest.
- `cargo test -p sioul-cli mcp`: `an_agent_reads_fills_and_signs_a_pdf_form` (a form of the notes folder read; no signature said; one given and read back; filled, signed and written beside the original, the original untouched, said with Undo; a free name; flattened; each refusal before anything is written, Windows' forms of paths included; a closed project's folder kept; Undo takes the copy away).
- `cargo test -p sioul-app pdfforms persons`: the card's form read, its copy beside the original, again under a free name, where Save as says, never over the original; a drawn signature kept and placed; your signature from your page's form. QML: `tst_pdfform.qml` (the card at a phone's width), `tst_household.qml` (`test_your_signature_in_your_form`).
