# Supplies

What you use up or sell: stamps, envelopes, cards printed by hand, cat food. Each supply is one line of a list of Sioul's own; how many are left is worked out from movements, never stored; a task can say what it will use, and finishing it takes that out of the stock; when what is free runs low, a task to resupply is made, once. The page is **Supplies** in English, **Stocks** in French (« Fournitures » would leave sold goods out). Part 1 of the design of 23 November 2026: the supplies, their page, and tasks that use them; part 2: routes that make a task of each message, each planning the supplies of its model ([notes-folder.md](notes-folder.md#routes-that-make-tasks)).

Code: `sioul_core::supplies` (the list, the movements, the stock, `settle`, the task to resupply), `sioul_core::tasks` (a task's lines), `crates/sioul-app/src/supplies.rs` and `qml/SuppliesPage.qml`, `SupplyBlock.qml`, `SupplyLines.qml`, `SuppliesUsed.qml` (the window), `sioul_sync::share` (`SUPPLIES`, `SUPPLY_MOVES`); for a medicine's boxes, `sioul_core::healthsupplies` and `share`'s `HEALTH_SUPPLIES`, `HEALTH_SUPPLY_MOVES` (below, "The health list"). Tests: `crates/sioul-core/src/supplies_tests.rs`, `crates/sioul-app/tests/qml/tst_supplies.qml`, `tst_supplyblock.qml`.

## Calm first

- **No colour of alarm, no count of what is low, nothing "overdue"**: "low" and "none left" are quiet words beside a supply, in the same muted colour as the rest of its line.
- **The calm view first** (Supplies ▸ For now): the supplies of what now is for, by category, one line each: its name, what is free ("9 left"), "4 planned" when open tasks plan some, and "low" or "none left". **All supplies**, one tab away, shows every supply whatever the hour, with its stock, its threshold and its prices, the archived folded at the end ([areas.md](areas.md#calm-views-and-full-views)). The search, **Domaine** and **Catégorie** are above the three tabs, their ticks kept on this device (`areas` and `hours` of the view `supplies`): « Pour maintenant » still follows the hours, and the ticks only narrow it; a supply whose domain is unsaid shows whatever is ticked.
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
per_pack = 100         # how many a full box or pack holds, optional (since 30 December 2026)
project = ""           # where its tasks to resupply go, optional
archived = false       # kept with its history, out of the page's lists
```

- **Read leniently** (`List::load`): a `[[supply]]` without an id that can be one, or with an id said twice, is passed over and counted (`skipped`); a field of another type reads as unsaid. A file that is no TOML is said on the page, and never written over.
- **Written key by key** (`supplies::change`), under the file's lock, which the sharing takes too: a key changed keeps its place and its spaces, an empty text takes it out, every other key, supply and comment stays; what is written must read back as the list, else nothing is.
- **Never deleted while it has a history**: **Archive** on its side card's block; **Bring it back** in the archived fold. Delete on its side card archives a supply that has a history, and takes out only one with none (made a moment ago); its « Annuler » brings it back, or puts back the same table (`supplies::put_away`, `bring_back`; core `take_supply`, `put_supply_back`).
- **Its side card** (`ThingCard.qml`, `things.rs`): every field of the sheet's SUPPLY, written one key at a time through `supplies::change` (`supplies::set_field`: a category is the last ticked, numbers as their digits, the person's own fields by id); a new one made with its first count. Its stock, its items, its planned tasks, its history, the movements said by hand, **Look it up**, **Compare prices**, **Archive** and **Add a field to every supply…** are its block on the same card (`SupplyBlock.qml`, card-unity step 14), shown under its fields: read off the window's thread (`ask("supply-card")`, `supplies::card`), each act made by the forms' thread (`supply_act` → `supplies::act`, answered by `thing_written` with its token). A press on a supply of the page, the inventory or a link opens this card; there is no other.

## The inventory

**Stocks ▸ Inventaire** (`SuppliesTable.qml`, side cards §3): the same supplies as a table, one row each, one cell per field, every cell changed in place. It takes the page's whole width; the two other tabs keep the width of a text.

- **Columns** (**Colonnes**, above the table, at its head's end, and on a phone over the rows): every field of a supply that agents write, the person's own as `fields.<id>`, « Compté » for the count, and what its lot says: `batch`, `expiry`, `in` (the day it came in), `order`, `opened`, `limit`. `keeps_months` is the supply's on its own line and the lot's on a lot's line. The name is always first. As it opens: name, category, area, counted, batch, expiry, opened, keeps_months, limit, low_at, unit, packaging, ean, buy, buy_vat. Kept on this device in `view-display.toml` (`columns` of the view `supplies`, `viewdisplay::SUPPLY_COLUMNS`), set by agents through `view_display`. Columns chosen before the domain, the lot number and the expiry were columns get these three once (`columns_known`), and those chosen before `opened`, `keeps_months` and `limit` get these three once; unticked after that, they stay out.
- **One set of widths** for the head and every row, the last one too, whose end is kept for its buttons on every row. A column is as wide as what it holds, its head whole on two lines at most, the digits of an EAN never cut; numbers stand at the right; what is left over goes to the columns of words, the name first. Too wide for the page, the table goes sideways, its name and the rows' ends staying. The head stays in sight as the page scrolls (`tests/qml/tst_inventorycolumns.qml`).
- **A domain and a project are chosen in a menu**, never typed: the row is written at once. « De même pour les … autres » gives a supply's domain to those shown of its category that say none, in the same change. `supplies::change` refuses a word that is no domain and writes nothing.
- **Lots** (`supplies::write_lot_row`). A supply with one lot in stock, or none, says its lot number and its expiry on its own line. A supply with several has a line under it for each, whose « Compté » is that lot's alone; its own line then says how many, the nearest expiry and the nearest limit, and its « Compté » is the whole. Without a column of lots shown, a supply keeps one line.
  - **What is said of a lot never changes how many any lot holds**: its number, its expiry, its day in, its order, the day it was opened, how long it keeps then. Nothing is counted again, no movement is written. A lot number or a date typed on a supply that has some in stock and no lot named is that stock's.
  - With nothing in stock, it needs its count: the two together begin a lot that came in today. One come in since the words were typed is never renamed: refused, with why (`LotRow::begins`).
  - A lot's line counted writes one count, that lot's; the other lots keep theirs, also when that count is taken back, or when two devices that have not exchanged each count a lot.
  - The product's line counted is the whole: with one lot in stock, that lot's number; with several, more than known goes to the newest of them and fewer is shared out; with none, a new lot nothing is said of. A used up lot never comes back with its number and its date.
  - **Opened** (« Entamé le »): a lot not opened yet offers « Aujourd'hui » in its cell, one press that writes the row; any other day is typed there, and an emptied cell takes the day off. « Une fois ouvert » takes 24, 24M, 24 mois or 2 ans (`supplies::months_typed`, 1 to 600 months). A supply's only lot with months of its own shows them there, read only (« 12 mois · ce lot »): they are changed on its card. « Limite » is read only ([Opened](#opened)).
  - A lot used up has no line any more: what its line wrote is put back by ↶ on its supply's. Words typed while their lot is being begun are that lot's once it is known.
  - What is typed of a lot is written with its row, in one change, and « Annuler » or ↶ takes back both.
  - A date is typed 31/10/2026, 31/10/26, 2026-10-31, or as a box says it, 10/2026 or 10/26: then the month's last day. The number keys alone do: 31102026, 20261031 and, for a month, 102026 (never six digits that may be a day too). The table shows it 31/10/2026 (`supplies::expiry_typed`), and the status line says the day in words once written, the day always read first.
  - **Words typed are about the lot shown as the first letter came.** The lots changed before Enter (another device, a task's use): the words and the caret go to the line that shows that lot now; that lot gone, its words are said above the rows until put away, and never written for the lot in its place.
- **A code read or typed** in a cell (12 to 14 digits, the last its check digit) goes to its supply's row; one no supply has begins the last row. A hand scanner types wherever the caret is: after words the cell held, or a few digits typed by hand, the code is told apart and the words stay as they were (`ScannedCode.qml`); in a lot number, a link, a note, a reference, an order's number, a place or a field of the person's own, only when a supply has it; elsewhere one no supply has counts only when its digits came as fast as a scanner types them. A supply the head's filters leave out is shown beside the others, until something else is chosen there, and the status line says so; an archived one opens on its card. The last row never makes a second supply with a code one has. Under « Numéro de lot », such digits are a code only when a supply has it. **« Pas encore comptés »** (Catégorie) keeps the supplies with no count dated today.
- **« Compté »** shows in pale what Sioul expects (`stock_text`); a number typed is a count (`kind = "count"`, as « Recompter… » writes); nothing typed writes nothing.
- **One row is one change** (`changeRow`, `things::change_row` on the forms' thread, `supplies::row_written`): the cells changed, then the count. Its « Annuler » (`row_taken_back`) takes the count's line out of this device's file (`supplies::unrecord`), puts its fields back, and takes out a supply the row made (archived once it has another history). Past its seconds, **↶** at the row's end does the same for as long as the table is shown (`take_row_back`), the latest written first; a field changed again since stays as it is, and the status line says so (`still_written`).
- **The last row makes a supply**, its « Compté » its first count, its category and unit those of the row above until others are typed, its domain the one the page is filtered on (none while several are ticked, or while the hours tick them).
- **Keys**: Tab and Shift+Tab the next cell and the one before; ↑ ↓ the row above or under, in the same column; Enter writes the row, as ✓ at its end does, and goes down in the column where the row was begun; Space or Alt+↓ opens a domain's or a project's menu; Escape gives a cell back its value. No letter is a key.
- **A phone**, and a page narrower than 45 digits of its text (large text), stacks the cells two by two, each under its name; a lot's line is set in a little under its supply.
- **A choice made while the one before is being written** is written at its answer; words typed meanwhile wait for Enter.
- **Hundreds of supplies**: every row has its place at once; a screenful of cells is made with it, then a few rows at a time, those in sight first, and a row asked for (a code, ↑ ↓) with a screenful about it. A letter typed changes its own row alone: the table keeps what is typed (`pending`) and tells that row, and no cell is bound to the whole of it.
- **Several boxes** read at once or one after another wait over the table ([Several boxes](#several-boxes)).
- **Not done yet**: one line for the tasks to resupply that counts made, said when the tab is left.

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
place = "Hall cupboard"  # where it is kept, in words
keeps_months = 24        # how many months it usually keeps once opened (« 24M » on a box)

[[supply.item]]          # what is known of one item; how many it holds is worked out
id = "…"                 # the id its movement lines carry (`item`)
in = "2026-12-05"        # the day it came in; unsaid: its first line's
expiry = "2027-06-30"    # use by, or best before
batch = "L2412"
order = "CMD-1234"       # a number, or a page
order_mail = "mid:…"     # the order's or the invoice's mail
opened = "2026-12-20"    # the day it was opened
keeps_months = 12        # its own months once opened, when they are not the supply's
expiry_was = [{ upto = 1796457600, expiry = "" }]  # the limits it had, each up to a moment (below); Sioul's own mark
```

### Opened

A lot's **limit** is the earlier of its printed expiry and of the day it was opened plus the months it keeps then, its own or else its supply's (`Supply::limit_of`). An expiry « 10/2028 » is that month's last day; a day opened plus months is the same day of the later month, or its last one (31 August plus 6 months: the last day of February). A lot not opened, or whose months nobody says, has its expiry alone.

- **One limit everywhere a date of a lot counts**: the order lots are taken and shown in, the nearest date on the page, the inventory and the card, what agents read (`limit`). Nothing else reads a lot's date today: no notice and no recipe does. One that comes reads `Lot::limit`, never `expiry`.
- **A medicine's box has none of it**: its boxes go by their printed expiry (`limit_of` passes over `opened` and `keeps_months` for a supply with `medicine`), and a started one is another thing, a box that holds less than its `full` ([Boxes and units](#boxes-and-units)). Agents are refused `opened` and `keeps_months` there, and `full` on any other supply, where it would share out again what was used before.
- **An older Sioul** (0.7.1) keeps `place`, `opened` and `keeps_months`: it writes a supply and a lot key by key, and its sharing carries each supply's entry as it is, keys it does not know too. It shows and takes lots by their printed expiry alone, and a date typed there leaves no `expiry_was`.

- **How many each item holds is never stored**: the movements say it (`supplies::lots`). A movement line may name its item (`item = "<id>"`): what came in as it, a count that put it right. A line that names none (a task's use, an older Sioul's line) is shared out: up to the supply's move to format 2, all of it is its **opening item**'s, but something received that another line names as its lot (a second device moved the list later), which stays its own; after it, something received is an item of its own, its id the line's; something used is taken from the item that reaches its limit first, then the oldest (first expired, first out); a count of the whole product takes what it lowers the same way and gives what it raises to the newest item. An item left below zero (more used than came in) is made good from the others, first expired first. **A medicine's supply** (`medicine` said, the health list alone) differs in two ways, since its doses are taken out by the calendar and not by a hand: a use passes over a box past its date on the day of the use while another box holds something (that box is no longer taken from), and an arrival on a stock reckoned below nothing forgives the doses the plan alone took out past the last unit (never marked taken, they had nothing to take: a box of 30 holds 30), while a dose marked taken past the last unit came out of a box not entered yet and is taken out of the box that comes in (`below_forgiven`; five doses marked taken past nothing, then a box of 30: 25). Its total is then `stock_of_followed`'s, which `standing` gives too, so agents and the card read one number. Lines in the same second as the latest count, after it, are passed over, as `stock_of` passes over them. **Counting an item again** writes what that item holds (`holds`, since 1 January 2027) and the product's total, the others as they stand, in one line about it: an older Sioul reads the product's new total (`quantity`), this one the item's own number, and leaves the others as they are. The count taken back, this device's later counts of one item are written again with the total as it then is, under their ids.
- **Shared out by what was known then.** What a line without an item takes, it takes by the limits known when it happened. A limit changed, by an expiry, a day opened, a lot's months or its supply's usual ones, keeps the one before it and until when (`expiry_was`, in each item it changed, so that the two travel together; its `expiry` is the limit the item had); `supplies::lots` reads each line by its moment (`Item::limit_was`), and what is used afterwards goes by the new one. So a fact typed of a lot moves no number, by construction, and no count is written for it, which would hide a use another device has not sent yet. One under which nothing was shared out is not kept. Limits: a use recorded on another device after the expiry was typed, before the two exchanged, is shared out by the new expiry once they have; an older Sioul ignores the mark and shares out by today's expiry, its total the same.
- **The product's total** is its items' sum (`supplies::stock_in`). It is what an older Sioul reads (`stock_of`), but where a count of one item was written without knowing another line of the product: two devices that count two items apart end with both numbers here, and an older Sioul shows the later count's total until the next count. **The health list** keeps its own ways: neither `holds` nor `expiry_was` is written there.
- **The product** shows its total and its **nearest expiry** among the items that hold something ("9 left · use by 31 January"). Running low, the task to resupply and the tasks' uses stay the product's.
- **Received…** asks how many came in, with the item's expiry and batch when known (a code fills them); each item's row on the block opens its details: its day in, its expiry, its batch, its order, its order's mail (chosen among your mail with "Link to…" in its choosing mode, nothing tied), and **Count** for that item alone. The used up are folded.
- **The move to format 2** (`supplies::migrate`, at the window's first upkeep): each supply that has any movement gets the moment of the move in the list's `[opening]` table, by its id. What came in before it, with no item named, is its **opening item**: its count and what was received, as one item, worked out, never written. Its day in is the day of its latest count then, else of its first line; its id is made from the supply's (`opening_id`), the same on every device; what you type on it (an expiry, a batch) is written as any item's. Nothing is written into a supply's own table: the sharing carries each `[[supply]]` whole, and a device that moves its list before it has read another's changes would replace them (the review of 5 December 2026 found it: `share_lists_tests::two_devices_moving_the_list_keep_what_the_first_changed`); each moment is an entry of its own, and two devices moving the same list end with the later moment on both. Keys are added at the top, none changed or removed; `version = 2` is written there too.
- **An older Sioul** (0.1.0 to 0.1.x) reads the list as before: it passes over `version`, the new fields and `[[supply.item]]`, and writes its own changes key by key, so it keeps them, and the sharing carries each supply whole with them (`share_lists_tests::products_and_their_items_survive_an_older_sioul_s_change`). Until it is updated it shows each product with its total, which is right, and no item, expiry, EAN or new field; its "Received…" makes a line with no item, which a newer device shows as an item of its own; its tasks' uses are taken from the items that expire first.

## The health list

Since 30 December 2026 (`sioul_core::healthsupplies`), a medicine's boxes are a supply too, in a **second list of supplies**, the health list: `$XDG_DATA_HOME/sioul/health-supplies/sioul-supplies.toml`, with its movements beside it (`health-supplies/sioul-supplies-moves/<device>.toml`), in the same formats and read by the same functions, each given its folder. `Shelves` reads both lists as one: every supply, the folder of an id, and ids unique across both (`supplies::change_among`: a task's line and an address name a supply by its id alone). A supply made in the health list gets a drawn id, `box-` and sixteen letters and digits (`Shelves::add`, `supplies::add_as`; 31 December 2026), never one made from its name: an id made from a medicine's name told an agent kept out of the person's own health which medicines are kept, by the number a plain supply of that name got. Supplies made before keep their ids.

- **Why a list of its own**: it travels in the health part of the sharing, never with the projects' lists, and only once every device reads it, so an older Sioul never receives it ([How they travel](#how-they-travel)). The folder is made the first time a supply is made there (`healthsupplies::ensure`). With Health switched off on a device, the list is not there: a medicine's code is said as before ("A medicine's code") and nothing is kept.
- **One supply per medicine, several codes.** A pharmacy may hand out a generic, or another box size, under another code; a second supply would split the stock in two. So the supply keeps its first box's code in `ean` and the others in `ean_also`, and a box read under any of them lands on the same card (`healthsupplies::supply_of_code`, an EAN-13 and its GTIN-14 alike; `Shelves::join_code` refuses a code another supply holds). A medicine's code is looked for in the health list alone. A second supply tied to the same medicine is refused in words (`Shelves::tie`: "… is this medicine's stock already: a medicine has one card, and another box's code joins it.").
- **The tie is on the supply**, not on the medicine: a medicine has no place for a field a later version adds and travels whole between devices, so one device not yet updated would erase the tie everywhere at its next dose marked; a supply is written key by key and keeps what it does not know.

```toml
version = 2

[[supply]]
id = "thyrolan-75"
name = "Thyrolan 75 µg"            # typed by hand
ean = "3400930000120"              # the first box's code
ean_also = ["3400930000137"]       # other boxes of the same medicine: a generic, another size
unit = "tablet"
per_pack = 30                      # units in a full box: what "Received…" proposes
medicine = "thyrolan"              # the medicine's id in health.toml
medicine_since = 1798460000        # when the tie was made: doses due before it never move the stock
per_take = 1                       # units a take uses; unsaid: read from the take's amount
bought_by = 90                     # the usual order, in units (3 boxes)

[[supply.item]]                    # one item per box
id = "…"
in = "2026-12-30"
expiry = "2028-03-31"
batch = "AB12"
serial = "71203984512345"          # the box's own number; none for a box that carries none
full = 30                          # units this box held when full; none: not known
```

| Key | Read | An older Sioul |
|---|---|---|
| `supply.per_pack` | any supply; 0 reads as unsaid | keeps the key (it writes key by key) |
| `supply.ean_also` | each a code checked as `ean` is | keeps it; finds the supply by `ean` alone |
| `supply.medicine`, `medicine_since`, `per_take` | in the health list alone | never receives the health list |
| `item.serial`, `item.full` | a medicine's box | keeps them |

No migration: the list's `version` stays 2.

### On its card

A supply of the health list has the same card (`SupplyBlock.qml`, `health: true` in its view), with these differences:

- **The stock in boxes and units**: "2 boxes and 12 tablets" (full boxes, then what the started ones hold; `healthsupplies::stock_words`), and under it one muted line, "42 doses · until 14 February" (below, "Doses left"). The words, their plurals and the day are made in Rust, never in QML.
- **Per box**, **Per take** and **Medicine followed** (one of Health's medicines that has no supply yet, its own, or **None**): each saved as it is left. **Per take** shows as its hint what Sioul reckons with when it is unsaid ("1 tablet"), to be put right there. When that is a guess (`healthsupplies::per_take(…).guessed`, `per_take_asked`, `Left::per_take_asked`), the field shows "to be said" in place of the guess, and the cards' words ask for it (`supplies-per-take-ask`). While **Per box** is not said, a medicine's "Received…" and "Count again…" ask for its units, "Count tablets or capsules, not boxes", never a bare number that a box could be taken for.
- **Each box's row**: "12 of 30 · expires on 31 March 2028 · batch AB12" (`healthsupplies::box_words`; a box that does not say its size, its units alone). Its serial number shows only in the row's details, read-only: it is never typed, never sent, never shown outside this list.
- **Hidden**: the prices and the project among its fields, **Look it up** and **Compare prices**: nothing of a medicine is looked up nor compared ([Look it up](#look-it-up)).

### Boxes and units

- **Received…** with **Per box** said asks "How many full boxes came in?": one item a box, each holding a full box, its `full` the supply's `per_pack` (`healthsupplies::receive`). Without **Per box**, it asks units as for any supply.
- **A started box**: "Received…" has one more line, closed at first, **Box already started**. Open, it takes one of two numbers, whichever is at hand: **left in it** (the units left) or **missing** (the units gone from a full box; offered only when **Per box** is said). What is written is what is left, as one `received` line about that box's item; its `full` is `per_pack` when said. Refused, in words: a box neither full nor counted while **Per box** is unsaid ("Say how many are left in this box, or how many a full box holds."), more missing than a box holds.
- **A started box is taken first** (`Lot::order_key`): a box that holds something and less than its `full`, then the first to expire, one with no expiry last, then the oldest. Read only where `full` is said, so a supply whose items say none is shared out as before (`supplies_tests::a_started_box_empties_first_then_the_first_to_expire`, `a_supply_of_another_kind_shares_out_as_before`).
- **Count again…** with **Per box** said takes two numbers, "How many full boxes are there now?" and "And in the started boxes?"; both are written as units, one count of the whole (`healthsupplies::recount`). The full boxes left empty beside the loose units are refused ("0" is typed for none), and so are boxes while **Per box** is not said (`supplies::full_boxes`). Each box's own row keeps **Count** for that box alone; **a box finished early or lost** is its count at 0.

### A medicine's box read

From the Supplies page's **Read a code**, or from Health's **Read a box** (beside **Add a medicine**; the same scan card, looking in the health list alone):

| The code | What happens |
|---|---|
| A Data Matrix, a QR code or an EAN-13 whose GTIN is a medicine's (`barcodes::is_medicine`), a supply holding it in `ean` or `ean_also` | That supply's card opens with **Add this box**, which fills "Received…" with one box, the code's expiry, batch and serial. Nothing is written before OK. After a box was added, **Read another box**. |
| The same serial read again (`healthsupplies::box_of_serial`) | The card opens on that box, "Box already recorded on 30 December."; nothing is offered to add, and `receive` refuses a serial already at home. |
| No serial on the box, the batch and expiry of a box at home | **Add another box of this lot** adds a new item. Two reads of one box are two presses the person sees: Sioul guesses nothing. |
| A medicine's code no supply holds | The page asks once, **This box is:** one of Health's medicines (its supply gets the code in `ean_also`; with no supply yet, one is made, tied to it and named as it: `Shelves::add_for`), or **Another medicine**, its name typed (a supply is made in the health list). Then that supply's card opens; the box itself is added by the card's own press. |
| A QR code that is not a GS1 code (a link, a text) | As before: offered as the supply's link or note. It never makes a medicine. |
| A code that is no medicine's, read from Health | "This code is not a medicine box’s." in the status line. |

- **The serial and the batch are kept** with the box (`item.serial`, `item.batch`), on this device and in the sealed health part: nothing reads them yet but the card and the second read of a box.
- **What only a list of names will fill, later**: no table of medicines is on the device yet. A supply's name, its unit and how many a box holds are typed by hand; a code fills the expiry, the batch and the serial alone. Everything above works with a name typed.
- **From the Supplies page**, a medicine's code no supply holds asks "This box is:" too, while Health is on (`BoxWhich.qml`, the same dialog; `which` in `supplies::code_read_among`): it is never a new product. With Health off, it opens a new supply's card, as any product's code does.

### The stock follows the doses

One `used` line per dose, in this device's own file of the health list's movements, with no `item`: a dose uses the product as a whole, and the boxes share it out, a started one first.

```toml
[[move]]
id = "…"               # a name-based UUID of "dose", the medicine's id, the dose's day and its rank among that day's takes
at = 1798500000         # when it was said
on = 1798498800         # when the dose fell due; when it was taken, once marked taken
supply = "thyrolan-75"
kind = "used"
quantity = 1            # 0 once the dose is said not taken
dose = "thyrolan@1798498800"   # the dose it was written for, by its key: the line is read again under this key alone
per = 1                 # what its take used when the line was written: what it goes back to
said = "taken"          # the answer the line was written from, "taken" or "skipped"; left out while only the plan says it
```

The same file holds what this device last saw of each tied medicine's plan, one table a supply (`supplies::Plan`, 31 December 2026):

```toml
[[plan]]
supply = "thyrolan-75"
print = "0c2d…"         # the medicine's times and amounts, its pause, its last day and how its doses are counted, as one word
since = 1798460000      # when this device saw the plan become so; 0: as far back as it knows
medicine = "…"          # the plan itself, as the health file writes it: the amount, the schedule (times, each take's amount), the last day, the pause
counts = "due"          # how its doses left its stock then: "due", "taken", "off"
renumbered = 1798460000  # when a change last gave the day another number of takes; left out: never (`true`, as first written, reads as `since`)
```

`dose`, `per`, `said` and `[[plan]]` are written in the health list alone. The plain list's lines never hold them, and a reader that does not know them passes them over (`move_of` reads the keys it knows; `record` keeps every other table of the file).

- **What a take uses** (`healthsupplies::per_take`, its units alone by `per_take_of`): **Per take** when said; else the number the take's amount starts with, when the word after it is the supply's unit, plural and case aside, or when no word follows ("2 tablets" is 2, "½ tablet" a half, "1/2" and "1,5" read too); a number in letters reads as its figure up to ten, in English and in French ("deux comprimés", "two tablets"), and what follows a slash after the counted word says how often, not what ("2 comprimés/jour" is 2; "5 mg/ml" stays a strength); 1 for a strength ("75 µg"), for no amount at all, and for the number 1 before any word ("1 gélule", "one spoon"). An amount that says more after its number ("one or two tablets", "1 comprimé et demi") is that number and **a guess**. Any other amount ("2 cp" for a supply in "comprimés", "2 gélules" for one in "comprimés", "1 1/2 tablet", a counted word while the supply says no unit, words with no number that reads such as "matin et soir") is **a guess**: the number itself is taken out, or 1 where none reads, never 1 in silence, and **Per take** is asked (`PerTake::guessed`, `per_take_asked`): the card says "say what one take uses, in “Per take”" in place of the doses left, and no errand goes by that stock until it is said. Takes of one medicine may differ: each dose uses its own take's. The same holds for a second number of units or a half said anywhere in the amount ("1 to 2 tablets", "1 comprimé, ou 2", "un comprimé et demi"): a guess. A strength, a time, a rhythm ("3x/jour", "every 8 hrs"), what it is taken with (« dans 200 ml d'eau », after a word that says so), what one holds (« 1 sachet de 10 ml ») and what stands in brackets are no second number; a number without a unit is read as a strength only right after the thing (« 1 comprimé 1000 ») or after a name with a capital (« 1 Doliprane effervescent 1000 »), never for drops, millilitres or units, and any other such number makes the amount a guess; a span or an amount for each time of day is one, whatever its unit (« 1 à 2 ml », « 1 ml le matin, 2 ml le soir », « 1 goutte puis 25 »). **Several boxes added at once** and stopped midway: the card says how many are in, and how many to add still (`supplies-boxes-partly`).
- **A supply made for a medicine** (`Shelves::add_for`) takes its unit from the medicine's own amount when none is given (`unit_of`: "2 comprimés" gives "comprimés", "10 ml" gives "ml"; a strength, or no word: none), so that what a take uses is understood from the start.
- **By how each dose reads** (`healthsupplies::wanted`, pure; `doses::answered`), for the doses of the last nine days (`doses::KEPT_DAYS`) due after the tie was made (`medicine_since`), each line under the key it was written for (below, "A past day is never rewritten"):

    | The dose | Counted when due (as shipped) | Counted when taken |
    |---|---|---|
    | open, its time passed | what its take uses, on its due moment | nothing |
    | taken | what its take uses, on when it was taken | the same |
    | said not taken | the line at 0: **its units come back** | nothing (a line written before goes to 0) |
    | answers that differ | as open | nothing |
    | a mark taken back (within six days of the line) | as open | the line at 0 |
    | its medicine paused, or past its last day | nothing new | nothing new |
    | a medicine taken every few hours | by its marks only, either way: each take moves the next, so only a dose marked taken is a fact; the card says "goes down at each take marked" | |

- **The id never names the dose's time**: a take moved from 08:00 to 09:00 during its day keeps its day and rank, and counts once (`dose_line_id`). For a medicine every few hours the id is made from the dose's key.
- **A past day is never rewritten** (`healthsupplies::asked`, 31 December 2026). Three rules:
    1. *A line once written follows its own key.* It is read again under the key it holds (`dose`), with what its take used then (`per`), whatever the medicine's schedule, its amounts, its pause or the clock's zone became since. Two tablets lowered to one, a take moved, a journey to another time zone: the past days' lines stay. A line written while only the plan said it, for a dose due before the plan last changed, moves on an answer alone: the way doses are counted switched from "when due" to "when taken" gives nothing back. A line written from an answer (`said`) and read open more than six days later stays as written: an older Sioul's mark is dropped a week after it was said (`HealthState::save`), which is not an answer taken back. The first answer to a line of a dose that fell due under the plan of now writes what the take uses now (the line may be a device's that had not read a new amount yet).
    2. *Today's line may follow its take.* A take moved during its day passes its line to the new key, when the old key is no longer in the schedule and either nothing answers it or an answer is found under the new key (a mark carried to the new time). A past day's line passes the same way on an answer only: a dose of yesterday said not taken under the key its take has today. Not when the change gave the day another number of takes (a take removed or added; the moment of that change is kept, `Plan::renumbered`, whatever else changes later in the day): a line written before the change stays its own dose's, and a dose due after it whose rank holds such a line gets a line of its own, its id made from its key (`own_line_id`), so that two takes swallowed are two lines. The same for a dose whose day and rank hold the line of another take the schedule still has. A line that would only change its key, the facts the same, is passed by the device that wrote it alone, so that two devices with two schedules never pass it to and fro.
    3. *A new line* is written only for a dose due after the tie (`medicine_since`), whose day and rank have no line and whose key no line holds: by the plan alone when it fell due after the medicine's plan last changed; on an answer, whenever it fell due (a dose marked taken after a change is a fact, also when doses are counted when taken). So a take added does not take the past days' evenings out, and a pause ended does not take the paused days out. One exception: a take moved to earlier in its day, past its new time already (09:00 made 08:00, said at 08:30), makes today's line at the run that sees the change (`moved_earlier`): it was still to come under the plan as it was.
- **When the plan last changed** (`supplies::Plan`, `healthsupplies::plan_print`, `plan_kept`, `plan_since`): each device keeps in its own file of movements the plan it last saw for each tied supply, the plan itself and the moment it saw it change. `settle` notes it when the plan it reads is not the one it noted (the times, each take's amount, a pause begun or ended, the last day, whether and how the doses are counted). The moment that counts is the latest any device noted. A device whose health file is still the old one notes nothing, so two devices never move the moment to and fro.
    - *The doses before the change are settled first, under the plan as it was* (`settle`, review of 31 December 2026): a device may see a change long after it was made (Sioul closed for a weekend, a phone asleep all night). Before it notes the new plan, it writes and records the lines of the doses that fell due until the change's moment under the plan its note kept, those that have no line yet and no other (a line written is read again by the ordinary run alone, whose clock says which answers are still kept); only then is the new plan noted. A note that keeps no plan (written before plans were kept, or not read): nothing is made up, the change is noted at now; such a note is completed at the next run while the plan is the same.
    - *The change's moment* (`plan_moment`): the one another device noted for that same plan after this device last looked; else, when the medicine itself changed, the time the health file was last written, if after this device's note; else now. Never after now. A health file that arrives days after its change carries the time it arrived: the doses between the change and the arrival are then settled under the old plan, unless the device that made the change noted its moment.
    - *The form's save says the exact moment* (`healthsupplies::plan_changed`, to be called by the window around each write of a medicine's schedule, amounts, pause or last day; nothing calls it yet): it settles the doses due until now under the plan as it was, then notes the new plan at now. It is what catches a pause begun and ended between two runs.
    - *`counts` on two devices*: the presets travel with the configuration, so two devices agree once it has arrived. While they differ, each notes its own plan, a line that only the plan asks for is never written over another device's, and no line goes to and fro: a dose taken out when due on one device stays so.
- **Made to agree, on every device** (`healthsupplies::settle`): after each health minute on a computer, at each dose's alarm and background step on a phone, the device writes in its own file what is missing or differs; two devices write the same id, and the latest `at` wins, so one line counts. A line that only the plan asks for (its dose not answered as far as read here) is never written over another device's line: that device may hold an answer this one has not read yet. A line an answer asks for is. A dose said not taken before it had any line gets its line at 0, so that its day and rank are held under its key; an open dose that would be at 0 gets none.
- **Lines nine days old are final**, from an hour before their dose's clock time is nine days old: its answers are dropped then (`doses::KEPT_DAYS`, by the key's time), and a dose said not taken would read as open (a take its meal had moved later was taken out again that way). An answer changed after that moves nothing; **Count again…** does. A count made after a dose already holds it (`stock_of` reads by `on`).
- **Which way it counts** is the parameter `counts` of the preset K.7 (`due` or `taken`: [rules.md](rules.md#the-medicines-stock-and-errands)). Changed, it counts from then on: the lines of the doses due before stay as written, but for an answer. The preset off, no line is written: the stock moves by "Received…" and "Count again…" alone; this device notes once, as a plan, that the doses are not counted, so that the days it was off are never taken out when it is switched on again. A list that does not read, or this device's own file of movements unreadable: nothing is written.
- **It writes the health list alone**: `health.toml`, the doses' marks, their records, their reminders and the moves taken back are read, never written, by anything here (`frozen_tests::the_new_parts_never_write_the_dose_files`, bytes compared, and a scan of the sources for their writers' names).
- **A pill organiser filled for the week**, kept as a task that uses the supply, would count twice with this: once by the task, once by the doses. Use one or the other.

### Doses left

Worked out when shown, never stored (`healthsupplies::left`, pure; the words by `left_words`), on the supply's card and in the medicine's line in Health: "42 tablets · 42 doses · until 14 February". No colour, no count of days.

- **Units**: what the boxes hold, boxes past their expiry left out and said apart ("1 box past its date"). Doses are not taken out of such a box while another holds something, so the units said are what the good boxes hold.
- **Doses and the day**: the medicine's planned doses walked forward from now, at their clock times, each using its own take's units, a box counting only until its expiry day; how many are covered, and the day of the last one. Covered for more than two years: no day is said, and the doses are the units by the usual take.
- **A medicine every few hours**: its doses follow each take, so the count and the day are said "about": "about 42 doses · until about 14 February".
- **Paused**: the units by the usual take, no day: "42 doses · paused".
- **To count again**: a stock reckoned at nothing while its doses go on says only "to count again", in the same muted colour; its pharmacy errand then goes by date again ([health.md](health.md#prescriptions)). **Said empty** is another thing (`stocks`): counted at nothing with no arrival since, or everything left in boxes past their date. That stock ends today, whatever a take uses, and its errand is made; once that errand is made the stock says nothing more until a count or an arrival (`StockOf::said_empty`), so the prescription's errands by date speak again.
- **Per take to say**: what a take uses is a guess (above): the words ask for it, the doses and the day are not said, and the stock makes no errand (it goes by date, as one not counted).
- **Tested** (31 December 2026, besides the list below): `a_change_of_plan_never_rewrites_past_days`, `two_devices_with_two_schedules_do_not_rewrite_each_other`, `a_change_seen_late_takes_the_doses_before_it_out_under_the_plan_as_it_was`, `the_catch_up_never_rewrites_a_line`, `the_moment_a_plan_changed`, `a_dose_answered_after_a_change_of_plan_is_counted`, `switching_to_counted_when_taken_gives_nothing_back`, `a_mark_dropped_after_its_week_leaves_its_line`, `a_take_removed_after_it_fell_due_keeps_its_line`, `a_line_of_a_device_behind_and_a_plan_written_otherwise`, `a_dose_said_not_taken_stays_so_once_its_answer_is_dropped`, `a_supply_made_for_a_medicine_counts_what_its_amount_says`, `a_box_past_its_date_is_passed_over_and_a_new_box_owes_nothing`, `one_dose_left_is_said_in_the_singular`, `a_stock_said_empty_makes_the_errand_of_a_medicine_bought_freely`, `a_stale_last_fetched_date_does_not_silence_the_stock`, `an_older_device_s_errand_by_date_and_the_one_by_stock_are_one_visit`.
- **Tested**: `healthsupplies_tests` (`what_a_take_uses`, `a_dose_due_takes_its_units_once_on_two_devices`, `a_dose_said_not_taken_gives_its_units_back`, `a_take_moved_in_its_day_counts_once`, `every_few_hours_follows_marks_only`, `doses_before_the_tie_move_nothing`, `a_paused_medicine_is_not_lowered`, `mode_taken_writes_only_marked_doses`, `the_preset_off_writes_nothing`, `doses_left_and_the_day_the_stock_ends`, `a_box_read_twice_is_found_by_its_serial`, `a_code_of_ean_also_finds_the_supply`, `a_second_supply_for_one_medicine_is_refused`, `ids_are_unique_across_both_lists`), `supplies_tests::a_started_box_is_received_as_what_is_left`, `barcodes::tests::a_medicine_s_box_keeps_its_serial_and_a_product_s_never`, `tst_supplyblock.qml`, `tst_healthpage.qml`.

## Fields

- **Shown first** (chosen 5 December 2026 in the person's place): the name, the EAN with its three buttons, the category, the packaging, the unit, "Low at" and what it is for. **Behind "More"**: the buying price before and with VAT, the reselling price, "Usually bought by", the supplier's reference, your own code (SKU), the link, the note, the project its tasks to resupply go to, and your own fields. These are the side card's pills and « + Détail » lines; a new supply's card asks the same, with its first count.
- **Your own fields**, the clients' records' field types reused ([clients.md](clients.md#the-templates)): `[supplies.field.<id>]` in the configuration (`name`, `type`: line, text, number, amount, day, choice, yes-no; `place`; `since`; `removed`; a choice's `choice.<id>`), `fields_version` raised at each change, a field removed hidden with its values kept (`clients::template::add_supply_field` and its kin). A supply's values are `fields.<id>` in its table, written key by key; an empty text takes the value out. **Add a field to every supply…** sits at the foot of a supply's block: a name and a type, and the fields there with their ✕.

## Codes

A barcode or a QR code fills what it holds ([research.md](research.md), finding 90). **ZXing-C++** reads it everywhere, one library (`cpp/codereader.cpp`, a QML element `CodeReader`; version 3.2.1 kept in `third_party/zxing-cpp/`, its readers alone, by `tools/vendor-zxing.sh`, compiled by `build.rs` with the compiler of the window's own C++, so no CMake and no system package on any of the four systems or in CI). An image, opened, dropped or pasted, is read on the reader's own thread, never the window's, at 4096 pixels on its long side at most (a 64-megapixel image took 5.6 s on a computer, review of 5 December 2026), its codes coming back by `imageRead` (several in one image: [Several boxes](#several-boxes)); an exception from ZXing gives no code. What the text says is Rust's (`sioul_core::barcodes`), with no network:

| Code | Fills |
|---|---|
| EAN-13, EAN-8, UPC-A, UPC-E | the EAN alone; 02 and 20–29 are a shop's own codes (by weight, a shop's labels), 978 and 979 books: kept, never looked up |
| GS1-128, GS1 DataMatrix, GS1 DataBar Expanded (`(01)…(17)…(10)…`) | the EAN (01, or 02 for a case's contents), the item's expiry (17 use by, then 7003, then 15 best before; a day of 00 is the month's last; the century the nearest), its batch (10), its count (37, 30), its net weight in kilograms (310n), which becomes the count when the unit is kg or g |
| the same, as its content (`raw`: the group separator 0x1D between fields, or ZXing's `<GS>`; a symbology prefix such as `]d2`) | the same: ZXing writes a GS1 code's human form only when every field passes GS1's syntax dictionary (`HRIFromGS1`), and a medicine's Data Matrix with a field it refuses (a serial longer than 20 characters, an identifier it does not know) came as its content, escaped, filling no expiry (a trial of 5 December 2026). `barcodes::read` then reads the content by GS1's own rule: an identifier's length from its first two digits, a field of a predefined length (00, 01–04, 11–19, 20, 31nn–36nn, 41n) without a separator, any other up to the next separator. A code that does not say it holds GS1 data is read so only when it is a Data Matrix starting with 01 and a GTIN of 14 plain digits whose check digit is right (a French medicine box printed without its FNC1); a QR code or a Code 128 holding a 16-digit number stays a text. A French medicine's GTIN (its CIP13, prefix 3400) is said as a medicine's code, and its box's serial (21) is kept with the reading, for a medicine's box alone (`Reading::serial`; any other product's serial is read and left aside): below, "The health list" |
| GS1 Digital Link QR (`https://<any domain>/01/<gtin>/10/<batch>?17=<yymmdd>`) | the same, from the address alone; the address offered as the link |
| any other QR code | a web address offered as the product's link, a text as its note |

**Never by a code**: the name, the prices, the order's mail.

- **The card waits for the person** (the person's words of 5 December 2026, after a trial on a phone: the card closed "straight away after it caught 'something' without reporting what was found"): each code found is said under the view in words (`supplies::codes_said`: "A barcode (EAN-13): 3 760 123 456 784, a number only", "A medicine's code: use by 31 March 2028, batch AB12 (and its product number)", "A code (QRCode): a web address, example.org"), and nothing is filled before **Use it** (Enter). Several codes: each listed, one chosen by a tap or the arrows. **Use it** also asks the public bases, on that press and only for that EAN, when the code may be looked up (`Reading::can_look_up`: a product's, never a shop's, a book's or a medicine's) and no supply holds that EAN yet (28 December 2026: the scan is the press; the second button « Use it and look it up » went); its tooltip says what is sent (`supplies-code-use-help`); on a product's card that holds another EAN, nothing is looked up. Nothing found: "No public base knows this product.", and the card's name is opened for typing (`SupplyBlock.nameWanted` → `CardFrame.writeTitle`). **Read again** clears the list and reads again. Calm: no sound, no vibration, no flash.
- **On a computer**: **Read a code** (on the page) opens a card where an image is **opened**, **dropped** or **pasted** (Ctrl+V: a screenshot of a supplier's page); it is read once, every effort made (`tryHarder`, rotations, inverted). Nothing found: one line, nothing filled.
- **On a phone**: the same card shows the camera (`CodeCamera.qml`, made only while the card is open), Android's permission asked by this press alone. The back camera's frames are read on a thread of their own, a frame dropped while the last is read, the luminance read where it is. **Only what the person aims at counts**: the reader gives each code's four corners, turned and mirrored as the view draws the frame (`points`, from 0 to 1, with the picture's size as shown), the view places them in its cropped picture (`boxOf`), and a code counts only when its middle lies in the aiming frame drawn in the middle (`inAim`, 70 % of the width, 45 % of the height); those are outlined where they are, the one chosen thicker, and held: nothing more is read until **Read again** (a code on the table's edge is never taken). **The torch** shows when the phone has one, off at first; **the zoom** opens at ×2: Qt 6.11 on Android focuses continuously by itself, with no macro mode and no tap to focus, so a small code is read from 15–20 cm, zoomed in; a trial of 5 December 2026 needed no other zoom for the codes tried at the usual distance (no numbers logged), so ×2 stays. A camera refused gets one calm line and **Open an image**, never a push towards Android's settings; the camera is listed among the phone's permissions in Settings ▸ Devices, where **Open**, once it is given, opens Sioul's page in Android (where it is taken back), as for the call history and the stars (Android's own question, asked again, closed at once with nothing shown: review of 5 December 2026, M1).
- **What a code then does** (`supplies::code_read`, on the code the person used, read by the forms' thread: `supply_act("code-read")`): the product with that EAN opens on its side card with what the code says, in its block's **From a code**; a lot is the place for an expiry: **Add an item with this expiry and batch** (**Add an item** when the code holds neither) opens "Received…" with what the code said; a link or a text is offered as its link or its note, written as a field of the card, with « Annuler ». No product has it: a new supply's card opens where you are, filled with the EAN, the count as its first count (only a GS1 code holds one), the expiry and the batch beside it (SUPPLY's new-only spots `expiry` and `batch`, sheets.rs), a link or a text as its own; `supplies::made_in` writes them once, as one lot (`supplies::add_item`) when the code held an expiry or a batch, else as a count, and the Undo of the making takes the supply out whole, its lot with it (`take_in`). Its block then offers no lot of that code again (`codeLot` is false for a code that made the supply: review 85 R85-1). MCP's `add_supply` takes the same first count and lot (`quantity`, `lot`). A product Sioul does not know is looked up once the card says the EAN. A code that says nothing is said in the status line. Nothing else is written without a press.

## Several boxes

Dozens of boxes come in with as little handling as possible: their codes are read together or one after another, each box waits as a row over the inventory (`BoxesRead.qml`), and its row is filled in and written there. `sioul_core::boxes` holds the rules, `boxesread::act` the acts (`supplyAct("boxes", {do, …})`, the forms' thread).

- **A photo gives every code it holds.** An image is read twice, as it is and then in black and white, each point against its surroundings (`evened`), since a photo of several boxes is darker on one side and one measure for all of it misses codes; the two readings are joined, a code at the same place counted once. At most 255 codes, as many as ZXing gives; a camera's frame, 16 (`MOST_IN_FRAME`): more than it holds at a size that reads, and ZXing looks at the whole frame anyway when there are fewer. Several codes found by « Lire un code » offer all of them beside the choice of one.
- **Read one after another**: a hand scanner types in the field « Code », which keeps the caret, or in any field of a row, whose words stay (a short code of 8 digits, one no supply has and what a Data Matrix says are told from a number typed by hand by how fast they came, or by their form); on a phone, the camera stays open until it is closed, and a code counts again only once it was out of the frame for 2.5 seconds. Each code is kept as it is read.
- **What waits is this device's own** (`boxes-read.toml` in the state folder, never shared): each code and each word is written there, so a page change or a phone that puts Sioul away loses none. A file that does not read is said, and never written over.
- **Nothing is in the list before ✓, Enter in the row, or « Tout inscrire »**, and nothing is asked of the network. Written, a box is a lot (`supplies::add_item_as`) of the supply that has its code, looked for among all of them, by any of its codes: one archived is back in use; or a new supply, whose name is asked. Its domain, place, category and months go to the supply, the months to the lot alone when the supply says others. « Annuler » takes all of it back and the box waits again. Its lot's id is the box's from the start: cut off between the two files, it is never written twice.
- **What is marked « à vérifier »** is confirmed before its box is written (`BoxRead::unchecked`): everything read from print in a picture, always; of a code typed in a field, its lot or its count alone, and only when it may have taken the fields after it (a field drops the separator that ends them: `barcodes::may_run_on`, `boxes::to_check_of_typed`). A typed code's product has its check digit and its expiry a fixed length: nothing of them is asked.
- **The same code twice is asked about**: more units of this lot, another lot (a row of its own), or the same box seen twice. A box with that question open is not written. A code that says another lot or another date is another box.
- **« De même pour les autres »** gives a box's domain, place and category to those that say none.
- **A medicine's code is left aside**, and so is any code the health list has: its box is read from Health. A code that names no product is left aside too. Both are said.
- **Lot and date printed beside the code**, on a computer with Tesseract, the program that reads papers ([porch.md](porch.md)): three cuts of the picture around each code, upright by it, are read on a thread of their own (`sioul_sync::ocr::print_of`), and nothing of them leaves the computer. Only what follows a word that says what it is counts (« Lot », « Exp »…), a date at most ten years away, months a box says; a lot number or a date is proposed only when two cuts say it and none says another (`boxes::printed`, `boxes::agreed`), since one letter taken for another still looks like a lot number. It is proposed in empty fields alone, marked « à vérifier », and its box is not written before « C'est juste » or a word typed over it. A phone reads the codes alone.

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
holds = 2         # a count of one item alone (`item`): how many it holds, `quantity` being the product's total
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

**The health list** travels apart, in the part **Health** (`share::HEALTH_SUPPLIES`, each `[[supply]]` an entry by its id under the same rules; `HEALTH_SUPPLY_MOVES`, each device's file whole), always from the data folder, never from the notes folder. One gate for both: they travel once every other device's sealed entry says it reads them (`devices::Entry::reads["health-supplies"] = 1`, `share::all_read`), then stay in this device's exchanges (`Memory::health_supplies_open`); until then each device keeps its own (`share_lists_tests::the_health_list_and_the_extras_travel_in_the_health_part_only_once_every_device_reads_them`).

## For agents and the command line

`get_task` gives `supplies` (what it plans: `supply`, `name`, `quantity`, `unit`) and, done, `supplies_used`; `complete_task` and `update_task` apply them as the window does and say what was used ([mcp.md](mcp.md)); `sioul tasks show` says "Uses: …" and, done, "Used: …"; `sioul tasks done` says what it used. `update_task`'s `fields.supplies_used` puts right what a task done used, as the window's "What it used" does (`with_used`, then `settle`). The supplies have tools of their own too (step 5 of the agents' plan, [mcp.md](mcp.md#papers-letters-contracts-supplies-every-field)): `supplies` lists them, `get_supply` gives every field with the lots and movements, `add_supply` and `update_supply` write the card's fields through `change` and a lot's through `change_item`, and `supply_stock` says what came in (`add_item`) or counts again (`record`, `count_item`), in this computer's own file of movements. A medicine's keys are read and written there too (`per_pack`, `ean_also`, `medicine`, `per_take`; `medicine_since` read only), boxes are received and counted through `supply_stock`, a started box included, and a supply of the health list follows "Your own health" alone ([mcp.md](mcp.md#the-medicines-new-fields)).

## Not done

- Named sets ("gift card kit"), the buying price as a sale's cost and a resupply as an expense in the books, one task per supplier for several low supplies, fields read from a mail, a card printed from a template, shops' orders: each on its own word.
- No product was researched for a comparison: the guide's page has no table of other programs.
- An item's serial number (GS1 21) is kept for a medicine's box alone, in the health list, where an item is a box; any other supply's item is a lot, and its serial is not kept.
- For medicines: the list of names kept on the device (a box read then filling its name, its unit and its size), boxes past their date to bring back to the pharmacy, and a batch recalled. A box's batch and serial are kept, and nothing reads them yet.
- A code in a PDF (an invoice) is not read: Qt PDF would have to draw the page first.
- The tie of an item to its order's mail is a field of the item, not a tie of `links.toml`: the mail's page does not list the item.
