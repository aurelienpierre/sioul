# Supplies

What you use up or sell: stamps, envelopes, cards printed by hand, cat food. Each supply is one line of a list of Sioul's own; how many are left is worked out from movements, never stored; a task can say what it will use, and finishing it takes that out of the stock; when what is free runs low, a task to resupply is made, once. The page is **Supplies** in English, **Stocks** in French (« Fournitures » would leave sold goods out). Part 1 of the design of 23 November 2026: the supplies, their page, and tasks that use them; part 2: routes that make a task of each message, each planning the supplies of its model ([notes-folder.md](notes-folder.md#routes-that-make-tasks)).

Code: `sioul_core::supplies` (the list, the movements, the stock, `settle`, the task to resupply), `sioul_core::tasks` (a task's lines), `crates/sioul-app/src/supplies.rs` and `qml/SuppliesPage.qml`, `SupplyBlock.qml`, `SupplyLines.qml`, `SuppliesUsed.qml` (the window), `sioul_sync::share` (`SUPPLIES`, `SUPPLY_MOVES`). Tests: `crates/sioul-core/src/supplies_tests.rs`, `crates/sioul-app/tests/qml/tst_supplies.qml`, `tst_supplyblock.qml`.

## Calm first

- **No colour of alarm, no count of what is low, nothing "overdue"**: "low" and "none left" are quiet words beside a supply, in the same muted colour as the rest of its line.
- **The calm view first** (Supplies ▸ For now): the supplies of what now is for, by category, one line each: its name, what is free ("9 left"), "4 planned" when open tasks plan some, and "low" or "none left". **All supplies**, one tab away, shows every supply whatever the hour, with its stock, its threshold and its prices, the archived folded at the end ([areas.md](areas.md#calm-views-and-full-views)).
- **Finishing a task applies what it planned, with no question.** What it really used is said in one optional press: **Change…** beside "How was it?" in the status line, or the section **Supplies used** on its card, kept there to put right days later. Nothing asks to check a count: counts are taken as planned until corrected, and **Count again…** is the correction, at any time.

## The list

`sioul-supplies.toml`, where `sioul-projects.toml` is: the notes folder, then `records/` of the data folder once this device moved its lists ([notes-folder.md](notes-folder.md#what-lives-where)).

```toml
[[supply]]
id = "stamps"          # made once from the name (accents off, lowercase, dashes), unique; never changed
name = "Stamps"
category = "Post"      # a word of yours; one kind of category
area = "work"          # work, admin, household, leisure, joined by "+"; unsaid: every time
unit = ""              # unsaid: a piece
buy = "1.39"           # a unit's buying price, as typed; may be unsaid
sell = ""              # a unit's reselling price, optional
low_at = 10            # of what is free; unsaid: never low
bought_by = 50         # the usual quantity of an order, optional
project = ""           # where its tasks to resupply go, optional
archived = false       # kept with its history, out of the page's lists
```

- **Read leniently** (`List::load`): a `[[supply]]` without an id that can be one, or with an id said twice, is passed over and counted (`skipped`); a field of another type reads as unsaid. A file that is no TOML is said on the page, and never written over.
- **Written key by key** (`supplies::change`), under the file's lock, which the sharing takes too: a key changed keeps its place and its spaces, an empty text takes it out, every other key, supply and comment stays; what is written must read back as the list, else nothing is.
- **Never deleted while it has a history**: **Archive** on its side card's block; **Bring it back** in the archived fold. Delete on its side card archives a supply that has a history, and takes out only one with none (made a moment ago); its « Annuler » brings it back, or puts back the same table (`supplies::put_away`, `bring_back`; core `take_supply`, `put_supply_back`).
- **Its side card** (`ThingCard.qml`, `things.rs`): every field of the sheet's SUPPLY, written one key at a time through `supplies::change` (`supplies::set_field`: a category is the last ticked, numbers as their digits, the person's own fields by id); a new one made with its first count. Its stock, its items, its planned tasks, its history, the movements said by hand, **Look it up**, **Compare prices**, **Archive** and **Add a field to every supply…** are its block on the same card (`SupplyBlock.qml`, card-unity step 14), shown under its fields: read off the window's thread (`ask("supply-card")`, `supplies::card`), each act made by the forms' thread (`supply_act` → `supplies::act`, answered by `thing_written` with its token). A press on a supply of the page, the inventory or a link opens this card; there is no other.

## The inventory

**Stocks ▸ Inventaire** (`SuppliesTable.qml`, side cards §3): the same supplies as a table, one row each, one cell per field, every cell changed in place.

- **Columns**: every field of a supply that agents write is a column to tick, the person's own as `fields.<id>`, « Compté » for the count; the name always first. As it opens: name, category, counted, low_at, packaging, unit, ean, buy, buy_vat. Kept on this device in `view-display.toml` (`columns` of the view `supplies`), set by agents through `view_display`.
- **« Compté »** shows in pale what Sioul expects (`stock_text`); a number typed is a count (`kind = "count"`, as « Recompter… » writes); nothing typed writes nothing.
- **One row is one change** (`changeRow`, `things::change_row` on the forms' thread, `supplies::row_written`): the cells changed, then the count. Its « Annuler » (`row_taken_back`) takes the count's line out of this device's file (`supplies::unrecord`), puts its fields back, and takes out a supply the row made.
- **The last row makes a supply**, its « Compté » its first count, its category and unit those of the row above until others are typed.
- **Keys**: Tab and Shift+Tab the next cell and the one before; ↑ ↓ the row above or under, in the same column; Enter writes the row and goes down in the column where the row was begun; Escape gives a cell back its value. No letter is a key.
- **A phone** stacks the cells two by two, each under its name.
- **Not done yet**: a code read or typed in a cell going to its row, ↶ at a row's end, « Pas encore comptés », and one line for the tasks to resupply that counts made, said when the tab is left.

## Products and items

Since 5 December 2026 (format 2 of the list), a supply is a **product**, what is the same for every box of it, and its **items**, each lot or box that came in.

```toml
version = 2              # the list's format; none: 1

[opening]                # when each supply kept before items moved to format 2 (below)
envelopes = 1796457600

[[supply]]
id = "envelopes"
name = "Envelopes C5"
ean = "4006381333931"    # EAN, UPC or GTIN: 8, 12, 13 or 14 digits, its check digit right
sku = ""                 # a code of your own
packaging = "Box of 100"
reference = "ENV-C5-100" # the supplier's
buy = "9.50"             # a unit's buying price before VAT
buy_vat = "11.40"        # with VAT
sell = ""
link = "https://…"       # the supplier's page, a QR code's address
note = ""                # a QR code's text, or yours
picture = "data:image/jpeg;base64,…"  # a lookup's small picture, on your press
fields.colour = "Kraft"  # your own fields ("Fields" below)

[[supply.item]]          # what is known of one item; how many it holds is worked out
id = "…"                 # the id its movement lines carry (`item`)
in = "2026-12-05"        # the day it came in; unsaid: its first line's
expiry = "2027-06-30"    # use by, or best before
batch = "L2412"
order = "CMD-1234"       # a number, or a page
order_mail = "mid:…"     # the order's or the invoice's mail
```

- **How many each item holds is never stored**: the movements say it (`supplies::lots`). A movement line may name its item (`item = "<id>"`): what came in as it, a count that put it right. A line that names none (a task's use, an older Sioul's line) is shared out: up to the supply's move to format 2, all of it is its **opening item**'s; after it, something received is an item of its own, its id the line's; something used is taken from the item that expires first, then the oldest (first expired, first out); a count of the whole product takes what it lowers the same way and gives what it raises to the newest item. An item left below zero (more used than came in) is made good from the others, first expired first. Lines in the same second as the latest count, after it, are passed over, as `stock_of` passes over them. **Counting an item again** writes a count of the whole product, the others as they stand, about that item: an older Sioul reads the product's new total, this one the item's. So the product's total (`stock_of`) is the same on every Sioul, older ones included, and the items share it out.
- **The product** shows its total and its **nearest expiry** among the items that hold something ("9 left · use by 31 January"). Running low, the task to resupply and the tasks' uses stay the product's.
- **Received…** asks how many came in, with the item's expiry and batch when known (a code fills them); each item's row on the block opens its details: its day in, its expiry, its batch, its order, its order's mail (chosen among your mail with "Link to…" in its choosing mode, nothing tied), and **Count** for that item alone. The used up are folded.
- **The move to format 2** (`supplies::migrate`, at the window's first upkeep): each supply that has any movement gets the moment of the move in the list's `[opening]` table, by its id. What came in before it, with no item named, is its **opening item**: its count and what was received, as one item, worked out, never written. Its day in is the day of its latest count then, else of its first line; its id is made from the supply's (`opening_id`), the same on every device; what you type on it (an expiry, a batch) is written as any item's. Nothing is written into a supply's own table: the sharing carries each `[[supply]]` whole, and a device that moves its list before it has read another's changes would replace them (the review of 5 December 2026 found it: `share_lists_tests::two_devices_moving_the_list_keep_what_the_first_changed`); each moment is an entry of its own, and two devices moving the same list end with the later moment on both. Keys are added at the top, none changed or removed; `version = 2` is written there too.
- **An older Sioul** (0.1.0 to 0.1.x) reads the list as before: it passes over `version`, the new fields and `[[supply.item]]`, and writes its own changes key by key, so it keeps them, and the sharing carries each supply whole with them (`share_lists_tests::products_and_their_items_survive_an_older_sioul_s_change`). Until it is updated it shows each product with its total, which is right, and no item, expiry, EAN or new field; its "Received…" makes a line with no item, which a newer device shows as an item of its own; its tasks' uses are taken from the items that expire first.

## Fields

- **Shown first** (chosen 5 December 2026 in the person's place): the name, the EAN with its three buttons, the category, the packaging, the unit, "Low at" and what it is for. **Behind "More"**: the buying price before and with VAT, the reselling price, "Usually bought by", the supplier's reference, your own code (SKU), the link, the note, the project its tasks to resupply go to, and your own fields. These are the side card's pills and « + Détail » lines; a new supply's card asks the same, with its first count.
- **Your own fields**, the clients' records' field types reused ([clients.md](clients.md#the-templates)): `[supplies.field.<id>]` in the configuration (`name`, `type`: line, text, number, amount, day, choice, yes-no; `place`; `since`; `removed`; a choice's `choice.<id>`), `fields_version` raised at each change, a field removed hidden with its values kept (`clients::template::add_supply_field` and its kin). A supply's values are `fields.<id>` in its table, written key by key; an empty text takes the value out. **Add a field to every supply…** sits at the foot of a supply's block: a name and a type, and the fields there with their ✕.

## Codes

A barcode or a QR code fills what it holds ([research.md](research.md), finding 90). **ZXing-C++** reads it everywhere, one library (`cpp/codereader.cpp`, a QML element `CodeReader`; version 3.2.1 kept in `third_party/zxing-cpp/`, its readers alone, by `tools/vendor-zxing.sh`, compiled by `build.rs` with the compiler of the window's own C++, so no CMake and no system package on any of the four systems or in CI). An image, opened, dropped or pasted, is read on the reader's own thread, never the window's, at 4096 pixels on its long side at most (a 64-megapixel image took 5.6 s on a computer, review of 5 December 2026), its codes coming back by `imageRead`; an exception from ZXing gives no code. What the text says is Rust's (`sioul_core::barcodes`), with no network:

| Code | Fills |
|---|---|
| EAN-13, EAN-8, UPC-A, UPC-E | the EAN alone; 02 and 20–29 are a shop's own codes (by weight, a shop's labels), 978 and 979 books: kept, never looked up |
| GS1-128, GS1 DataMatrix, GS1 DataBar Expanded (`(01)…(17)…(10)…`) | the EAN (01, or 02 for a case's contents), the item's expiry (17 use by, then 7003, then 15 best before; a day of 00 is the month's last; the century the nearest), its batch (10), its count (37, 30), its net weight in kilograms (310n), which becomes the count when the unit is kg or g |
| the same, as its content (`raw`: the group separator 0x1D between fields, or ZXing's `<GS>`; a symbology prefix such as `]d2`) | the same: ZXing writes a GS1 code's human form only when every field passes GS1's syntax dictionary (`HRIFromGS1`), and a medicine's Data Matrix with a field it refuses (a serial longer than 20 characters, an identifier it does not know) came as its content, escaped, filling no expiry (a trial of 5 December 2026). `barcodes::read` then reads the content by GS1's own rule: an identifier's length from its first two digits, a field of a predefined length (00, 01–04, 11–19, 20, 31nn–36nn, 41n) without a separator, any other up to the next separator. A code that does not say it holds GS1 data is read so only when it is a Data Matrix starting with 01 and a GTIN of 14 plain digits whose check digit is right (a French medicine box printed without its FNC1); a QR code or a Code 128 holding a 16-digit number stays a text. A French medicine's GTIN (its CIP13, prefix 3400) is said as a medicine's code |
| GS1 Digital Link QR (`https://<any domain>/01/<gtin>/10/<batch>?17=<yymmdd>`) | the same, from the address alone; the address offered as the link |
| any other QR code | a web address offered as the product's link, a text as its note |

**Never by a code**: the name, the prices, the order's mail.

- **The card waits for the person** (the person's words of 5 December 2026, after a trial on a phone: the card closed "straight away after it caught 'something' without reporting what was found"): each code found is said under the view in words (`supplies::codes_said`: "A barcode (EAN-13): 3 760 123 456 784, a number only", "A medicine's code: use by 31 March 2028, batch AB12 (and its product number)", "A code (QRCode): a web address, example.org"), and nothing is filled before **Use it** (Enter). Several codes: each listed, one chosen by a tap or the arrows. **Use it** also asks the public bases, on that press and only for that EAN, when the code may be looked up (`Reading::can_look_up`: a product's, never a shop's, a book's or a medicine's) and no supply holds that EAN yet (28 December 2026: the scan is the press; the second button « Use it and look it up » went); its tooltip says what is sent (`supplies-code-use-help`); on a product's card that holds another EAN, nothing is looked up. Nothing found: "No public base knows this product.", and the card's name is opened for typing (`SupplyBlock.nameWanted` → `CardFrame.writeTitle`). **Read again** clears the list and reads again. Calm: no sound, no vibration, no flash.
- **On a computer**: **Read a code** (on the page) opens a card where an image is **opened**, **dropped** or **pasted** (Ctrl+V: a screenshot of a supplier's page); it is read once, every effort made (`tryHarder`, rotations, inverted). Nothing found: one line, nothing filled.
- **On a phone**: the same card shows the camera (`CodeCamera.qml`, made only while the card is open), Android's permission asked by this press alone. The back camera's frames are read on a thread of their own, a frame dropped while the last is read, the luminance read where it is. **Only what the person aims at counts**: the reader gives each code's four corners, turned and mirrored as the view draws the frame (`points`, from 0 to 1, with the picture's size as shown), the view places them in its cropped picture (`boxOf`), and a code counts only when its middle lies in the aiming frame drawn in the middle (`inAim`, 70 % of the width, 45 % of the height); those are outlined where they are, the one chosen thicker, and held: nothing more is read until **Read again** (a code on the table's edge is never taken). **The torch** shows when the phone has one, off at first; **the zoom** opens at ×2: Qt 6.11 on Android focuses continuously by itself, with no macro mode and no tap to focus, so a small code is read from 15–20 cm, zoomed in; a trial of 5 December 2026 needed no other zoom for the codes tried at the usual distance (no numbers logged), so ×2 stays. A camera refused gets one calm line and **Open an image**, never a push towards Android's settings; the camera is listed among the phone's permissions in Settings ▸ Devices, where **Open**, once it is given, opens Sioul's page in Android (where it is taken back), as for the call history and the stars (Android's own question, asked again, closed at once with nothing shown: review of 5 December 2026, M1).
- **What a code then does** (`supplies::code_read`, on the code the person used, read by the forms' thread: `supply_act("code-read")`): the product with that EAN opens on its side card with what the code says, in its block's **From a code**; a lot is the place for an expiry: **Add an item with this expiry and batch** (**Add an item** when the code holds neither) opens "Received…" with what the code said; a link or a text is offered as its link or its note, written as a field of the card, with « Annuler ». No product has it: a new supply's card opens where you are, filled with the EAN, the count as its first count (only a GS1 code holds one), the expiry and the batch beside it (SUPPLY's new-only spots `expiry` and `batch`, sheets.rs), a link or a text as its own; `supplies::made_in` writes them once, as one lot (`supplies::add_item`) when the code held an expiry or a batch, else as a count, and the Undo of the making takes the supply out whole, its lot with it (`take_in`). Its block then offers no lot of that code again (`codeLot` is false for a code that made the supply: review 85 R85-1). MCP's `add_supply` takes the same first count and lot (`quantity`, `lot`). A product Sioul does not know is looked up once the card says the EAN. A code that says nothing is said in the status line. Nothing else is written without a press.

## Look it up

**Never a medicine's code** (28 December 2026): a French medicine's code (a CIP13, prefix 3400, read linear or from its box's Data Matrix; `barcodes::is_medicine`) is health data and never leaves the device: the scan card offers no lookup for it (`Reading::can_look_up`), a supply's card shows neither **Look it up** nor **Compare prices** for it (`medicine` in its view, `SupplyBlock.qml`), `products::look_up` refuses it before any request and `supplies::compare_address` gives no address for it. Once the medicines' table is kept on the device, a code it knows counts too. Tests: `barcodes::tests::a_medicine_s_code_is_never_looked_up`, `products::tests::a_medicine_s_code_is_refused_before_anything_leaves`, `supplies::tests::a_medicine_s_code_is_never_compared` (sioul-app), `tst_supplyblock.qml` (`test_a_medicine_is_never_looked_up_nor_compared`).

**Look it up**, beside the EAN, only on the person's press (decided 4 December 2026): one call to Open Food Facts' v3 address with `product_type=all`, which sends it on to the sister base that holds the code (Open Beauty Facts, Open Pet Food Facts, Open Products Facts; `sioul_sync::products`). It fills what is empty: the name (its brand before it), the packaging (the base's quantity) and a small picture (200 pixels, kept in the list as a `data:` address, so that nothing is asked again to show it); nothing typed is replaced. Its help says what is sent: the EAN alone, with Sioul's name and version and the device's IP address, which Open Food Facts keeps 3 years ("IP, Log", its privacy policy, read 4 December 2026). Shop codes and books are never sent. Nothing found is said plainly: "No public base knows this product." No offline copy of the bases (decided 4 December 2026). The data is the Open Database License's, each product's contents the Database Contents License's: "Found on Open Food Facts" is said where it filled.

## Compare prices

**Compare prices**, beside the EAN, only on the person's press (decided 4 December 2026): the browser opens a web search for the EAN. The address is a template with `{ean}`, **Settings ▸ Supplies** ▸ "Compare prices with" (`supplies.compare`); unsaid, Google Shopping, `https://www.google.com/search?tbm=shop&q={ean}` (checked 5 December 2026: Google sends a browser on to its Shopping tab, `udm=28`). No API, no connector: a link.

## The movements

Each device writes its own file alone, `sioul-supplies-moves/<device>.toml` beside the list (its id in the sharing, made safe as a file name; a device that never shared has an id too, from the same place, `share::Here`), and reads every device's file. So two devices never write one file.

```toml
[[move]]
id = "…"          # by chance for a count and "Received…" by hand; else made from what it is about
at = 1795435200   # when it was said, Unix seconds
on = 1795431600   # when it happened, when not when it was said (a task's completion)
supply = "stamps"
kind = "used"     # "count": there are `quantity` now; "received": so many more; "used": so many fewer
quantity = 1      # zero or more; decimals allowed, kept to the millionth, never rounded more
task = "…"        # the task's UID, for a use and for what a task to resupply brought

[[made]]          # a task to resupply made, by its UID: never made again
task = "…"
supply = "stamps"
at = 1795435200
```

- **Ids**: a task's use is `used_id`, a name-based UUID (RFC 9562 §5.5) of "used", the task's UID, the supply's id and the task's completion stamp; what a task to resupply brought, the same with "received". Several lines of one id (a quantity put right later, a task read finished by two devices): **the latest `at` wins**, the file read last at the same `at`; a quantity of 0 says nothing was used after all. A device's own file keeps each id once, its latest line (`record`).
- **The stock** (`stock_of`) = the latest count's quantity (none: 0) + what was received after it − what was used after it, each id once, "after" by when it happened (`on`, else `at`). `on` keeps a use put right after a count where it happened: the count already holds it. A stock under zero is shown as it is on the card, with "Count again…".
- **Free** (`standing`) = the stock − what the open tasks plan to use (`planned`). **Low**: free at or under `low_at`, above zero; **none left**: free at or under zero. Ten sales arriving with eight cards in stock make the stock "none left" when the mails arrive, not when the eighth card is used.
- A file that does not read is passed over and said; this device's own is never written into, and nothing is applied meanwhile.

## A task's supplies

| What | Written as |
|---|---|
| What it plans to use, a line a supply | `X-SIOUL-SUPPLY;X-SIOUL-ID=<supply id>:<quantity>` |
| What it used, written when Sioul finishes it (what it planned, unless changed there) and whenever it is put right; a supply it used none of at 0 | `X-SIOUL-SUPPLY-USED;X-SIOUL-ID=<supply id>:<quantity>` |
| A task to resupply | `X-SIOUL-RESUPPLY:<supply id>`, tagged `supplies` |

- Lines of Sioul's own, an X- property with an X- parameter, as [compatibility.md](compatibility.md) says of the others: a phone's account manager keeps them byte for byte; Google Tasks keeps none (said first when a task moves there, "the supplies it uses"). A line of one supply said twice: the last counts.
- **Planned**: the task's form, a section **Supplies** shown once you keep supplies or the task has some: a supply and how many a line, "Add a supply" (`TaskEdit::supplies`, written as a field of the form).
- **Used**: `tasks::set_status` writes them when the task's state changes to done (its plan copied) and takes them off when it changes back (open again or dropped), in the same single write; a tick on a task done already keeps what was put right. A finished task without them (finished in another program) used what it planned (`used_by`).
- **A repeating task**: a turn done comes back open, with no completion in its file, so no other device can see it. Its use is written at once by whatever finished it (the window's tick, a batch's Done in the lists' selection bar, `sioul tasks done`, the agents' tools: `after_status` → `turn_done`, its id from the moment), never given back by `settle`; a batch's Undo takes the turns it wrote back, what they used said again at 0 under the same stamp (`supplies::turn_taken_back`, `batch::supplies_used`); **Change…** in the status line puts that turn right while the window runs. No `X-SIOUL-SUPPLY-USED` on a repeating task.

## Shared lists: whose stock a line is

A task list someone else shares with you holds their tasks, and two people who each keep a stock « Farine » have the same id (`id_for`): until 22 December 2026 a finished shared task took its quantity out of both stocks, since every Sioul that read it done took its lines out of its own (F6 of shared-supplies, step A4). A line of a task is now read by its owner's Sioul alone (`supplies::Stocks`):

- **A line may name its owner**: `X-SIOUL-SUPPLY;X-SIOUL-ID=farine;X-SIOUL-BY="mailto:<address>":250` (`BY`, the address lowercase, quoted as RFC 5545 asks of a value with a colon); the same on `X-SIOUL-SUPPLY-USED` and `X-SIOUL-RESUPPLY`. It is the stock of whoever has that address among their own (`tasks::Me`).
- **A line that names nobody is the list owner's**: in a list of your own, yours; in a list someone else shares with you (`tasks::shared_with_you`, as the server says its owner), theirs. Every line written before this change names nobody, so a shared list's lines stay its owner's; nothing is rewritten.
- **A line added in a list someone shares with you names you** (`Stocks::owner_for`, the window's form: `work::owned_supplies`), so that it takes from your stock; a task to resupply made there too. A line the form or an agent sends back without an owner keeps the one its file says (`supplies::owned`, in `tasks::apply` and `with_used`): a line never moves to another person's stock by an edit. An agent may name the owner itself (`supplies[].by`).
- **What reads it**: what open tasks plan (`planned`), what a finished task takes out (`settle`, the engine's `supply/take-out`), a repeating task's turn (`turn_done`), what a task to resupply brings (`settle`, `supply/came-in`), « How many came in? » (asked, and written by `arrived`, only when what the task brings is your stock: review-2 B1), and whether one is open for a supply (`to_resupply`). The Supplies page and card read whose stocks they are from the last re-plan (`Shared::stocks`, never on the window's thread).
- **Lines are one per supply and owner** (review-2 S10): « Farine » 250 naming nobody and « Farine » 100 naming Bob are two lines, merged only with a line of the same owner (`merged`). A line given back without an owner (the window's form, an agent) takes the owner of a line the task had for that supply, each line of the task given once, those naming their owner first (`owned`); the window's lines carry `by` back and forth (`SupplyLines.qml`). An agent's `"by": ""` hands a line back to the list's owner (`LIST_OWNER`, never written). Two lines of one supply both the person's are one stock, summed (`Stocks::mine`).
- **A used line written without its owner** (an older Sioul's tick copies what the task planned and drops `BY`) takes the owner of the planned line of its supply when that one is unique (`used_owned`, in `tasks::task_of_text`; review-2 S11).
- **Every writer names the person** in a list someone shares with them, for a line new to the task (`owned_in`, whose stocks read only then; review-2 S6): the window's form, a task made anywhere in the window (`work::create_as`), "What it used" (`with_used`'s owner), a route's or a rule's task (`for_list`), agents' `add_task` and `update_task`. `sioul tasks` writes no supply line.
- **A move keeps each line in its stock** (`kept_on_move`, in `pairs::moved_into`; review-2 S5): from a list of the person's own into one someone shares with them, each line naming nobody is named with the person's address. Out of a shared list into one of their own, such a line becomes theirs: its old owner no longer sees the task, so nobody else would take it out.
- **One way to read whose stocks** (`Stocks::of`: the person's page's addresses, then their accounts'; review-2 S7): the window (`Stocks::here`), and the rules' engine from its own addresses (`wiring::money::stocks_of`), so that the address a line added names is one both read as the person's.
- **A repeating task's turn in a shared list** (review-2 S4): the device that ticks it takes its person's lines out at once (`turn_done`), under the stamp its file says the turn ended at (`turn_stamp`, `TURN_ENDED`); every other Sioul that reads the turn ended (`settle`) takes out its own person's lines under the same ids, once, never corrected after. Only the last ended turn is in the file: a device away for two turns takes out the last one alone. A use of that supply written within ten minutes of the turn's end (`TURN_NEAR`) counts as that turn's, for turns written before this change.
- **What the window says**: the status line after a tick says only what moved the person's own stock (`moved_here`, review-2 S9); the Supplies card lists only the person's own tasks to resupply (N6); whose stocks are read once at the start, off the window's thread, so that the page counts right before the first re-plan (`know_stocks`, N2). "What it used" is written by the queue of a task's writes (`taskwrites::Order::Used`), never on the window's thread (S8).
- **An older Sioul** reads every line as its own, as before, until it updates. It keeps `X-SIOUL-BY` while it leaves the task's supplies alone; a line it writes again (its form's supplies changed, or the task finished there: its `X-SIOUL-SUPPLY-USED` copied from what it planned) loses it, and is then the list owner's.
- **A repeating turn settled by another device** (review-4 of 22 December 2026): only once the turn is ten minutes old (`TURN_NEAR`, so that the ticking device's own lines have had time to arrive), only while the task's file is as the tick left it (its `LAST-MODIFIED` within ten minutes of the turn's end: a line added since was never that turn's, B1), and written at the turn's own moment (`at` = `on` = the turn's end), so that the ticking device's line and any correction, written later, win (S1). A use counts as that turn's only when written in the ten minutes after its end, never before (S3). Limits: a task edited before the other person's Sioul read the turn ended leaves their lines of that turn untaken (an under-count, never a double count); a moves folder not synced for over ten minutes after a tick by an older Sioul can still count that turn twice. The per-turn used lines (the turn carrying what it used) come with shared-supplies step B.
- **A used line's owner is inferred** (`used_owned`) only when no used line of the task names anyone, as an older Sioul leaves them; once one does, a newer Sioul wrote them, and an unnamed one is the list owner's (review-4 S4).
- **Trust** (decided on 22 December 2026): anyone who can write in a shared list can plan and use supplies in it, which moves its owner's stock. A stricter rule (only the stock's owner moving it) may come later.

## Tasks a route makes
A project's route that makes a task of each message ([notes-folder.md](notes-folder.md#routes-that-make-tasks)) writes the supplies of its model on each task (`X-SIOUL-SUPPLY`, as the form does): open, they count in what is free at once, so that ten sales arriving with eight cards in stock make the cards "none left" as the mails arrive, and a task to resupply is made then, not when the eighth card is used. The model's supplies are chosen in the route's form ("Make a task of each message"), shown once the person keeps supplies; finished, such a task is applied as any other.

## Applying, on every device

**Applying is idempotent** (`settle`): after every re-plan in the window (`supplies::upkeep`, which runs after the children's upkeep), and right after the command line or an agent's tool changes a task's state (`after_status`), each device makes its own file say what the tasks say:

- a task done (not repeating): a `used` line per supply it used, the id above;
- a line of a task no longer done, or of a supply taken off it: a line at 0;
- a task to resupply done: what it brought (`bought_by`) as a `received` line, **only when no device said it yet**, so that the person's answer to "How many came in?" is never undone; finished in another program with no `bought_by`, nothing, and the supply's card says once that a resupply was done and asks how many came in.

Only what is missing or different is written, and **never over a word said after the task last changed** (a line whose `at` is past the task's `LAST-MODIFIED`): a device that reads a correction's movement before the corrected task reaches it by CalDAV does not put the old quantity back. Every path that finishes a task therefore applies its supplies: a list's tick, Now's **Done**, the card's **Done**, a step's tick, the focus window's **Stop here, it counts**, several tasks changed together (Search), a bigger task closed with its last step, what closes by itself after an appointment, a call that closes a call-back, `sioul tasks done`, `sioul focus stop --done`, `complete_task`, `update_task`, and another program or device (read after a sync). The window and the command line also apply at once where they finish a task, to say what it used: "Done. Used 1 Stamps, 1 Envelopes."

## The task to resupply

After each pass, for each supply kept with a `low_at` whose free stock is at or under it (`to_resupply`), and none open for it:

- **made once**: its UID a name-based UUID of "resupply", the supply's id and the id of that supply's latest count or received line (`resupply_uid`), so that two devices make the same task; its file named by its UID (`<uid>.ics`, as the children's follow-ups are), so that two devices write one file; kept as made (`[[made]]`), so that one deleted is not made again until the next count or arrival;
- titled "Resupply: Stamps" (« Réapprovisionner : timbres »), the supply's name as you wrote it; tagged `supplies`; for what the supply is for; in the supply's project when it has one;
- in the list of the page's setting **Tasks to resupply go to** (`[supplies] list`, Supplies ⚙), else as Health's errands choose theirs: their list, your usual list, the first list on a server (so a phone has it), else one on this device (`resupply_list`); with no list at all, none: Sioul makes no list for it (decided 27 November 2026: a collection on this device is added by hand only), and the task is made once a list is;
- said once in the status line: "“Resupply: Stamps” is in Work.";
- finished in Sioul, "How many came in?" asks, filled with `bought_by`; the answer writes the `received` line.

## What it needs, and the task that gathers (shared supplies B1–B3)

- **A need** is a line of an event or a task: a quantity, a unit, a name (« 250 g Beurre doux », « 6 Œufs », « Champagne »), written as RFC 5545's `RESOURCES` (§3.8.1.10), one line per need, the quantity in its text so that other programs keep it and may show it; another program's comma list reads as several needs (`supplyneeds`). An event that may not be written (a meeting with others, a calendar only read, a Google calendar) keeps its needs in the person's own file (`own_time::Own::needs`), by the same door as its categories. A need is words: it moves no stock.
- **The sum** is computed each time, never stored: one name (case and accents apart, no word cut to its root) in units that convert (mg, g, kg; ml, cl, l) makes one line, said in the largest unit used in which it reaches 1; other units stay apart.
- **A task that gathers** (concept `…/supplies/gathers`) sums what its set needs: the appointment it is before, what it is tied to as gathering for (`…/rel/gathers`), the tasks that wait for it, and its own needs.
- **What each person has** is a line of it, `X-SIOUL-HAS;CN=…;X-SIOUL-OF=…;X-SIOUL-QTY=…;X-SIOUL-UNIT=…;X-SIOUL-BOUGHT=…;SINCE=…:mailto:…`, one per person and thing; anyone may write anyone's; the later `SINCE` wins, at the sync too (`linemerge`), a `SINCE` later than now reading as none. Missing is what is needed less everything held, never under zero; the earlier event is served first (« il manque 4 »). Ticking a missing line says « I got the rest »: the person's line grows by it, counted as bought; unticking takes it back.
- **A repeating task's turn** writes what it used into the task as it ends (`X-SIOUL-TURN-USED;X-SIOUL-TURN=<its end>;X-SIOUL-ID=…:<quantity>`, one per line it planned, replaced at each turn). Another device settles that turn from those lines (`settle_with`), never from what the task plans since; a turn an older Sioul ended (no such lines) keeps the guard of review 4 (the file unchanged since the tick).
- An older Sioul keeps every one of these lines and reads none.
- **The sheet « Préparer ce qu'il faut »** (PrepareSheet.qml, B4): from an event's « Préparer… » ▸ « Plus de choix… », or a selection in Agenda ▸ Liste or Tasks (BatchBar's ⋮). What it offers comes from what is loaded, off the window's thread (`ask("prepare-sheet")`, `work::prepare_sheet_of`): the things, their events' guests once each (a card's name when one has the address), the lists that keep tasks, and the one proposed (the first event's own calendar when it keeps tasks, else the usual list). « Préparer » sends {for, what, guests, list} (`prepare_supplies_as`, the same maker as MCP `prepare_supplies`): the guests ticked are assigned (`ATTENDEE` of a task, never a guest of the event). No list is made on a server.
- **« Les invités de l'événement »** in a task's people field (AssigneesRow.qml, AddressField.qml's `lead`): the guests of the event the task is before (`appointment.guests` in the task's card, `work::appointment_guests`), assigned in one press, those there already left.

## How they travel

In the part **Projects and money** of the sharing ([database.md](database.md)), both layouts (the notes folder, or `records/` once moved): the list as one of Sioul's own lists, each `[[supply]]` an entry by its id, guarded as the others ([database.md](database.md#siouls-own-lists)); the movements' folder whole file by whole file, each written by its own device alone. A store older Sioul versions do not know: both travel only once every other device's sealed entry says its Sioul has them (`devices::Entry::supplies`, `share::supplies_shared`), then stay in this device's exchanges for good (`Memory::supplies_open`), as the client profiles do. A sync app carrying the notes folder carries them itself before the move. Both are left out of the notes, and the move of Sioul's lists carries them to `records/` (`storage::list_names`, the movements' files one by one).

## For agents and the command line

`get_task` gives `supplies` (what it plans: `supply`, `name`, `quantity`, `unit`) and, done, `supplies_used`; `complete_task` and `update_task` apply them as the window does and say what was used ([mcp.md](mcp.md)); `sioul tasks show` says "Uses: …" and, done, "Used: …"; `sioul tasks done` says what it used. `update_task`'s `fields.supplies_used` puts right what a task done used, as the window's "What it used" does (`with_used`, then `settle`). The supplies have tools of their own too (step 5 of the agents' plan, [mcp.md](mcp.md#papers-letters-contracts-supplies-every-field)): `supplies` lists them, `get_supply` gives every field with the lots and movements, `add_supply` and `update_supply` write the card's fields through `change` and a lot's through `change_item`, and `supply_stock` says what came in (`add_item`) or counts again (`record`, `count_item`), in this computer's own file of movements.

## Not done

- A project's page listing the supplies its routes and tasks use.
- Named sets ("gift card kit"), the buying price as a sale's cost and a resupply as an expense in the books, one task per supplier for several low supplies, fields read from a mail, a card printed from a template, shops' orders: each on its own word.
- No product was researched for a comparison: the guide's page has no table of other programs.
- An item's serial number (GS1 21) is not kept: a box of medicine carries one, but a supply's item is a lot, not a box.
- A code in a PDF (an invoice) is not read: Qt PDF would have to draw the page first.
- The tie of an item to its order's mail is a field of the item, not a tie of `links.toml`: the mail's page does not list the item.
