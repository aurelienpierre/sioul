# Papers

The same papers are asked again and again (an identity card, the last tax notice, bank details, rent receipts less than three months old, a health attestation), and an expired one blocks what depends on it: a lease, a cover, a trip. Remembering that a passport ends in March is time-based remembering, the kind that fails (Landsiedel et al. 2017). So Sioul keeps the papers, says where each stands, and reminds when renewing should start.

Code: `crates/sioul-core/src/papers.rs`, `crates/sioul-app/src/papers.rs`, `qml/PapersPage.qml`; a paper is made, changed and removed on the one side card (`qml/ThingCard.qml`, `crates/sioul-app/src/things.rs`).

## Where they live
`sioul-papers.toml` among Sioul's own lists, in `records/` of the data folder, and the files in the papers' folder (`[papers] folder`, `Documents/Papers` by default, set in Papers ▸ ⚙, each device's own), each paper's `file` named from that folder; before a device moves its lists, the list is at the root of the notes folder and the files in its `papers/` ([notes-folder.md](notes-folder.md#what-lives-where)). Once moved, the list travels sealed in the sharing's "Projects and money" part, and the files in its "Papers" part, sealed file by file, off until switched on and refused while a sync app carries the papers' or the letters' folder ([database.md](database.md), "Parts"); before, both travelled with the notes folder, by its sync or by "Papers". A file chosen elsewhere (a scan in Downloads) is copied into the papers' folder when the paper is saved, under a free name. The letters live the same way: their list and texts in `records/letters/`, their scans filed by year in the letters' folder (`[letters] folder`, `Documents/Letters` by default, set in Letters ▸ ⚙), with the folder scans arrive in (`inbox/`).

```toml
[[paper]]
id = "passeport"
kind = "passport"
title = "Passeport"
file = "Passeport.pdf"   # from the papers' folder; "papers/Passeport.pdf" before the move, read on either side
issued = 2016-12-21
until = 2026-12-20
holder = ""          # whom it is for, by name: empty, yours (persons.md)
renewal = "…"        # the task made to renew it
added = 2026-10-03
```

## What each kind knows
| Kind | Renewing starts | Usually asked |
|---|---|---|
| Identity card, passport | 3 months before it ends (an appointment, then the making); an end proposed 10 years after the issue (adults, cards made from 2021) | |
| Residence permit | 4 months before | |
| Driving licence | 2 months before | |
| Health cover (complémentaire santé solidaire, mutual) | 3 months before: the CSS does not renew by itself (2 to 4 months before, ameli) | |
| Insurance certificate | 1 month before | |
| Warranty, proof of purchase | 1 month before; an end proposed 2 years after the purchase (the legal guarantee of conformity) | |
| Procuration, legal protection measure (a mandat de protection future, an habilitation familiale, a curatelle, a tutelle) | 4 months before its end: a review must be asked of the judge before the end, or the measure lapses (service-public.gouv.fr, F2120) | |
| Rent receipt, payslip, attestation | | less than three months old |
| Tax notice | | the last one (about a year) |
| Bank details, health card, other | | |

- **Where it stands**, in words, never in red: "valid until 20 December", "valid until 20 December: time to renew it", "ended on …", "from 30 June, older than what is usually asked". A date in another year carries its year.
- **The reminder** ([reminders.md](reminders.md)): once, when renewing starts, at the next working hours: "Passport: valid until Sunday 20 December", with what renewing takes. Not for a paper added after renewing began (you just saw it), nor once its renewal is planned.
- **Plan the renewal**: a task in your usual list (your phone has it), from when renewing starts (or today) to the day it ends, tied to the paper, with the steps known for its kind (France: the pre-request on ants.gouv.fr and a town hall that takes them; the ANEF site for a residence permit; ameli for the CSS).

Procurations and measures are shown apart, for the person they concern ([persons.md](persons.md)). An older Sioul (0.0.7 and before) knows neither kind: the wallet writes them `kind = "other"` with `measure = "procuration"` or `"protection"` beside, so that it reads every paper still; rewriting the wallet, it drops `measure`, and the paper reads as "other" from then on. From 0.6.1 on, a key this version does not know is kept as it is and written back (`Paper::other`, `later::Later::write_into`), in the contracts' and the bank's lists too: an older device rewriting one of them no longer strips a newer one's keys, which the sharing would carry to every device (security audit, second pass, B-5).

## Whom each is for
A paper is yours, or for persons of your household, several at once (a joint tax notice, a lease of two): the form's "For" chooses them, the Papers page's chips show one person's, and a person's page lists theirs ([persons.md](persons.md)). Each person chosen is a tie in `links.toml`, how `holder`, and `holder` keeps their names for older versions; a paper with neither is yours. A text with no tie is matched to persons by name at each read.

## How papers come in
- **From a mail**: "Keep in papers" beside an attachment: the antivirus checks it (or, without one, you are asked, as for opening), it is copied into the papers' folder (`papers/` in the notes folder before the move), and the form opens with a name and a kind guessed from the file's name and the subject ("avis_impot_2026.pdf": a tax notice; "quittance": a rent receipt); you say the dates.
- **From a rule** ([rules.md](rules.md#the-five-actions-of-phase-1)): "keep its attachments in Papers" keeps, as mail arrives, the attachments a rule names (its PDFs by default), named by the rule's pattern ("{sender} bill, {month}"), once, tied to its message; one already kept gets the tie instead. Where an antivirus can be asked (a computer with one), each file is read by it first: one it refuses keeps none of the message's files, never again. Where none can (a phone, a computer without one), the file is kept marked unchecked, and its paper says "Not checked by an antivirus"; a device with an antivirus reads every such paper it meets: clean, the mark goes; refused, the paper and its file are taken out on every device, said once with its name. A file kept already is read by an antivirus if it never was. A device still on 0.1.0 knows no such mark: when it rewrites the papers' list, the mark is gone until a newer device puts it back at its next look, from the record of what the rules did, while the file is the one the rule kept; the 0.1.0 device never shows it. Undo takes the paper and its file out, unless you filled the paper in since (its dates, a note) or its file changed.
- **From a file**: "Add a paper" (or New ▸ A paper), then its file: a scan, a photo.
- **From a site**: a file a site offers, filed in Papers from its card (never a program): copied into the papers' folder the same way, and a paper made at once, yours, its title and type guessed from its name (`papers::file_download`); its form opens to correct it only while the Sites page is still in view and nothing else is open, else its notice opens the paper ([sites.md](sites.md#downloads)). A paper's file opens with the desktop's own application from the form, the Papers page and the dated card, a program never: its folder instead (`main.qml`'s `openFile`).
- Nothing is typed twice: the form asks only what cannot be guessed. Reading the dates on a paper's scan is not built: paper letters are read by OCR already ([porch.md](porch.md), "Paper letters"), a paper's scan is only kept.

## Going out
- **In a mail**: "A paper" beside "Attach" in the writing window: the papers with a file; one older than what is usually asked, or ended, says so in the list.
- Taken out of the wallet, a paper's file stays where it is.

## Tested
`cargo test -p sioul-core papers`: where each kind stands (within its renewal time, valid, ended, old, fresh, undated), ends proposed from the issue, kinds guessed from names, a wallet kept and read again with its files under free names. `reminders`: a passport's renewal reminder. In the window: the page with five papers, the form, a renewal planned (the task in the list, tied to the paper).
