// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Supplies in the window (docs/supplies.md): the page (its calm view, what
//! now is for, and its full list), a supply's card, the movements said by
//! hand ("Received…", "Count again…"), a task's supplies (its form's lines,
//! what it used, said in one press after a tick), "How many came in?" when a
//! task to resupply is done, and the upkeep after each re-plan: the finished
//! tasks applied (`supplies::settle`) and the tasks to resupply made.

use crate::backend::{QtThread, Shared, json, load_config, say, tell, tr};
use serde::{Deserialize, Serialize};
use sioul_core::healthsupplies::{self, Shelves};
use sioul_core::supplies::{self, Change, Kind, List, Qty, Supply, Use};
use sioul_core::tasks::{Status, Task};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Where the supplies' list and movements are: the notes folder, or `records/` once moved.
pub(crate) fn root() -> Option<PathBuf> {
    load_config().records_root()
}

/// The health list's folder (`healthsupplies::default_root`: the medicines'
/// boxes), while Health is on here: off, that list is not there, and a
/// medicine's code is said as before.
pub(crate) fn health_root() -> Option<PathBuf> {
    crate::health::health_on().then(healthsupplies::default_root)
}

/// The projects' list and the health one, read as one (`Shelves`). A
/// projects' list that does not read leaves the health one read alone.
pub(crate) fn shelves() -> Shelves {
    let (plain, health) = (root(), health_root());
    Shelves::load(plain.as_deref(), health.as_deref())
        .or_else(|_| Shelves::load(None, health.as_deref()))
        .map(|mut read| {
            read.plain_root = plain.clone();
            read
        })
        .unwrap_or_else(|_| Shelves { plain_root: plain, health_root: health, ..Shelves::default() })
}

/// The folder supply `id` is kept in, and whether that is the health list's:
/// what every function of `supplies` takes. A new one ("") and one neither
/// list holds are the projects'.
fn home(id: &str) -> (Option<PathBuf>, bool) {
    if id.trim().is_empty() {
        return (root(), false);
    }
    let shelves = shelves();
    if shelves.is_health(id) { (shelves.health_root.clone(), true) } else { (root(), false) }
}

/// The ids the health list holds: a new supply of the projects' list takes
/// none of them (`supplies::change_among`), since a task's line and an
/// address name a supply by its id alone.
pub(crate) fn health_ids() -> Vec<String> {
    health_root().filter(|root| crate::files::is_dir(root)).and_then(|root| List::load(&root).ok()).map(|list| list.supplies.iter().map(|s| s.id.clone()).collect()).unwrap_or_default()
}

/// This device's id in the sharing: its own movements' file.
pub(crate) fn device() -> String {
    crate::notices::here_id()
}

/// The turns of repeating tasks done in this run, by UID: the stamp their
/// use was written under (`supplies::turn_done`), for "Change…" in the
/// status line. The task itself comes back open and keeps nothing of it.
static TURNS: Mutex<BTreeMap<String, i64>> = Mutex::new(BTreeMap::new());

/// A quantity in words, its unit after it: "12", "200 g".
fn amount(quantity: Qty, unit: &str) -> String {
    supplies::amount(quantity, unit, tr())
}

/// One supply as the page and its card show it.
#[derive(Debug, Clone, Default, Serialize)]
struct Row {
    id: String,
    name: String,
    category: String,
    /// What it is for, as said ("work+leisure"); "" unsaid: every time, and every filter shows it.
    area: String,
    unit: String,
    buy: String,
    sell: String,
    low_at: String,
    place: String,
    /// How many months it usually keeps once opened, in words ("24 months"), as it is typed back.
    keeps_months: String,
    bought_by: String,
    project: String,
    project_title: String,
    archived: bool,
    stock: f64,
    planned: f64,
    free: f64,
    stock_text: String,
    planned_text: String,
    free_text: String,
    /// "low", "none left", or "": quiet words, never a colour.
    word: String,
    /// What is free, "4 planned", the word: one line.
    line: String,
    ean: String,
    /// Its EAN is a medicine's code (`barcodes::is_medicine`): no « Chercher », no « Comparer ».
    medicine: bool,
    sku: String,
    packaging: String,
    reference: String,
    buy_vat: String,
    link: String,
    note: String,
    /// A small picture, as a `data:` address.
    picture: String,
    /// Its custom fields' values, by id: a text or a yes-no.
    fields: BTreeMap<String, serde_json::Value>,
    /// The nearest limit among its items that hold something (`supplies::nearest_limit`), "2027-01-31", and in words.
    expiry: String,
    expiry_text: String,
    /// Counted today (a count dated today among its movements): the inventory's « Pas encore
    /// comptés » leaves it out. Read from the movements, no session kept.
    counted_today: bool,
    /// Units in a full box, as typed; "" not said.
    per_pack: String,
    /// Its lots that hold something, in the order they are taken (`supplies::lots_held`).
    lots: Vec<LotCells>,
}

/// One lot of a supply, as the inventory's cells show it.
#[derive(Debug, Clone, Default, Serialize)]
struct LotCells {
    id: String,
    batch: String,
    /// Its expiry and its day in, "2027-01-31".
    expiry: String,
    #[serde(rename = "in")]
    came_in: String,
    order: String,
    quantity_text: String,
    /// The day it was opened, the months it keeps then when it says its own, and the day it is
    /// used by: the earlier of its expiry and of those (`supplies::Lot::limit`).
    opened: String,
    keeps_months: String,
    limit: String,
}

/// Months in words, "24 months", as they are typed back (`supplies::months_typed`); "" for none.
pub(crate) fn months_words(months: Option<u32>) -> String {
    months.map(|n| tr().text("supplies-months", Some(&tr().counted(n as usize)))).unwrap_or_default()
}

/// Whether a supply's lines hold a count dated `today` in `zone`.
fn counted_on(lines: &[&supplies::Move], today: jiff::civil::Date, zone: &jiff::tz::TimeZone) -> bool {
    lines.iter().any(|l| l.kind == Kind::Count && jiff::Timestamp::from_second(l.when()).is_ok_and(|t| t.to_zoned(zone.clone()).date() == today))
}

/// A day in words, "31 January 2027" (today's year left out), for an expiry.
pub(crate) fn day_words(day: &str) -> String {
    let today = sioul_core::zone::now().date();
    day.parse::<jiff::civil::Date>().map(|d| tr().day_in(d, today)).unwrap_or_default()
}

/// The supply's row with its items' nearest expiry: what the page and the card show.
fn row_of(supply: &Supply, standing: &supplies::Standing, projects: &[(String, String)], latest: &BTreeMap<String, supplies::Move>) -> Row {
    let lines = supplies::lines_of(latest, &supply.id);
    let lots = supplies::lots(supply, &lines, false);
    let mut row = row(supply, standing, projects);
    row.lots = lots
        .iter()
        .filter(|l| l.quantity > Qty::ZERO)
        .map(|l| LotCells { id: l.item.id.clone(), batch: l.item.batch.clone(), expiry: l.item.expiry.clone(), came_in: l.item.came_in.clone(), order: l.item.order.clone(), quantity_text: amount(l.quantity, &supply.unit), opened: l.item.opened.clone(), keeps_months: months_words(l.item.keeps_months), limit: l.limit.clone() })
        .collect();
    row.counted_today = counted_on(&lines, sioul_core::zone::now().date(), &sioul_core::zone::current());
    if let Some(expiry) = supplies::nearest_limit(&lots) {
        row.expiry_text = say("supplies-expires", &[("day", day_words(&expiry))]);
        row.line = [row.line.clone(), row.expiry_text.clone()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        row.expiry = expiry;
    }
    row
}

fn row(supply: &Supply, standing: &supplies::Standing, projects: &[(String, String)]) -> Row {
    let unit = supply.unit.as_str();
    let planned_text = if standing.planned.is_zero() { String::new() } else { say("supplies-planned", &[("quantity", amount(standing.planned, unit))]) };
    let free_text = say("supplies-left", &[("quantity", amount(standing.free, unit))]);
    let word = if standing.none_left { tr().text("supplies-none-left", None) } else if standing.low { tr().text("supplies-low", None) } else { String::new() };
    let line = [free_text.clone(), planned_text.clone(), word.clone()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
    Row {
        id: supply.id.clone(),
        name: supply.name_shown().to_string(),
        category: supply.category.clone(),
        area: supply.area.clone(),
        unit: supply.unit.clone(),
        buy: supply.buy.clone(),
        sell: supply.sell.clone(),
        low_at: supply.low_at.map(|q| q.shown(tr())).unwrap_or_default(),
        place: supply.place.clone(),
        keeps_months: months_words(supply.keeps_months),
        bought_by: supply.bought_by.map(|q| q.shown(tr())).unwrap_or_default(),
        project: supply.project.clone(),
        project_title: projects.iter().find(|(id, _)| *id == supply.project).map(|(_, t)| t.clone()).unwrap_or_else(|| supply.project.clone()),
        archived: supply.archived,
        // Set by `row_of`, which reads the movements; a row alone has none.
        counted_today: false,
        lots: Vec::new(),
        per_pack: supply.per_pack.map(|q| q.shown(tr())).unwrap_or_default(),
        stock: standing.stock.as_f64(),
        planned: standing.planned.as_f64(),
        free: standing.free.as_f64(),
        stock_text: amount(standing.stock, unit),
        planned_text,
        free_text,
        word,
        line,
        ean: supply.ean.clone(),
        medicine: sioul_core::barcodes::is_medicine(&supply.ean),
        sku: supply.sku.clone(),
        packaging: supply.packaging.clone(),
        reference: supply.reference.clone(),
        buy_vat: supply.buy_vat.clone(),
        link: supply.link.clone(),
        note: supply.note.clone(),
        picture: supply.picture.clone(),
        fields: supply.fields.iter().map(|(id, v)| (id.clone(), match v {
            toml::Value::Boolean(on) => serde_json::Value::Bool(*on),
            toml::Value::String(text) => serde_json::Value::String(text.clone()),
            other => serde_json::Value::String(other.to_string()),
        })).collect(),
        expiry: String::new(),
        expiry_text: String::new(),
    }
}

/// The supplies of one category, in the order of their names.
#[derive(Debug, Clone, Default, Serialize)]
struct Group {
    category: String,
    supplies: Vec<Row>,
}

fn grouped(rows: Vec<Row>) -> Vec<Group> {
    let mut groups: BTreeMap<String, Vec<Row>> = BTreeMap::new();
    for row in rows {
        groups.entry(row.category.trim().to_lowercase()).or_default().push(row);
    }
    let other = tr().text("supplies-no-category", None);
    let mut out: Vec<Group> = groups
        .into_values()
        .map(|mut rows| {
            rows.sort_by_key(|r| r.name.to_lowercase());
            let category = if rows[0].category.trim().is_empty() { other.clone() } else { rows[0].category.clone() };
            Group { category, supplies: rows }
        })
        .collect();
    // Those without a category last.
    out.sort_by_key(|g| (g.supplies[0].category.trim().is_empty(), g.category.to_lowercase()));
    out
}

/// The page, as JSON.
#[derive(Debug, Default, Serialize)]
struct Page {
    /// A place for Sioul's lists here (a notes folder, or the lists moved).
    store: bool,
    problem: String,
    /// The person keeps supplies: some are listed, archived or not.
    keeps: bool,
    /// What now is for: its supplies, by category.
    calm: Vec<Group>,
    /// Every supply kept, by category, whatever the hour.
    all: Vec<Group>,
    archived: Vec<Row>,
    /// How many are kept for another time than now (the calm view's quiet line).
    elsewhere: usize,
    /// The domains the hours bring now ("work+household"): what « Selon vos heures » shows.
    now_areas: String,
    categories: Vec<String>,
    projects: Vec<Choice>,
}

#[derive(Debug, Clone, Default, Serialize)]
struct Choice {
    id: String,
    title: String,
}

/// The projects a supply's card offers: the current ones (open, waiting),
/// and a closed or archived one only while a supply names it, so that its
/// card still shows it and a save keeps it (`Project::is_current`).
fn offered(named: Vec<(String, String)>, all: &[sioul_core::projects::Project], supplies: &[Supply]) -> Vec<Choice> {
    named
        .into_iter()
        .filter(|(id, _)| all.iter().find(|p| p.id == *id).is_none_or(|p| p.is_current()) || supplies.iter().any(|s| s.project == *id))
        .map(|(id, title)| Choice { id, title })
        .collect()
}

/// The projects by id and title, to name them.
fn projects() -> Vec<(String, String)> {
    crate::projects::store().map(|s| s.projects.iter().map(|p| (p.id.clone(), p.title.clone())).collect()).unwrap_or_default()
}

/// The list and every device's movements, read; a list that does not read said.
fn read_all(root: &std::path::Path) -> (List, supplies::Moves, String) {
    let (list, mut problem) = match List::load(root) {
        Ok(list) => (list, String::new()),
        Err(e) => (List::default(), say("supplies-unreadable", &[("what", e)])),
    };
    let moves = supplies::read_moves(root, &device());
    if problem.is_empty() && moves.own_unreadable {
        problem = say("supplies-moves-unreadable", &[("what", supplies::device_file(&device()))]);
    }
    (list, moves, problem)
}

/// Whose stocks the person keeps, as the last re-plan read them (`upkeep`),
/// never read here on the window's thread; none before the first.
pub(crate) fn stocks_known(shared: &Shared) -> Option<supplies::Stocks> {
    shared.stocks.lock().ok().and_then(|kept| kept.clone())
}

/// Whose stocks the person keeps, read once at the start, off the window's
/// thread, unless a re-plan read them first (review-2 N2): before, the page
/// counted every line naming nobody, shared lists' included, and none of
/// the person's own named lines.
pub(crate) fn know_stocks(shared: &Shared) {
    let stocks = supplies::Stocks::here();
    if let Ok(mut kept) = shared.stocks.lock()
        && kept.is_none()
    {
        *kept = Some(stocks);
    }
}

/// The supplies as they stand, for a project's page (`projectview::gather`);
/// none without a lists' folder. I/O: off the window's thread.
pub(crate) fn stock(shared: &Shared) -> sioul_core::projectview::Stock {
    root().map(|root| sioul_core::projectview::Stock::read(&root, &device(), stocks_known(shared).unwrap_or_default())).unwrap_or_default()
}

/// The Supplies page (`SuppliesPage.qml`), as JSON.
pub(crate) fn page(shared: &Shared) -> String {
    let Some(root) = root() else { return json(&Page::default()) };
    let (list, moves, problem) = read_all(&root);
    let loaded = crate::work::loaded(shared);
    let latest = supplies::latest(&moves.lines);
    // What the open tasks plan of the person's own stock (F6).
    let plans = supplies::planned(&loaded.tasks, &stocks_known(shared).unwrap_or_default());
    let projects = projects();
    let now = sioul_core::areafilter::hours_say(&crate::hours::mode_now(&shared.hours));
    let mut calm = Vec::new();
    let mut all = Vec::new();
    let mut archived = Vec::new();
    let mut elsewhere = 0;
    for supply in &list.supplies {
        let row = row_of(supply, &supplies::standing(supply, &latest, &plans), &projects, &latest);
        if supply.archived {
            archived.push(row);
            continue;
        }
        if supply.area_of().meets(now) {
            calm.push(row.clone());
        } else {
            elsewhere += 1;
        }
        all.push(row);
    }
    archived.sort_by_key(|r| r.name.to_lowercase());
    let mut categories: Vec<String> = Vec::new();
    for supply in &list.supplies {
        if !supply.category.trim().is_empty() && !categories.iter().any(|c| c.to_lowercase() == supply.category.trim().to_lowercase()) {
            categories.push(supply.category.trim().to_string());
        }
    }
    categories.sort_by_key(|c| c.to_lowercase());
    json(&Page {
        store: true,
        problem,
        keeps: !list.supplies.is_empty(),
        calm: grouped(calm),
        all: grouped(all),
        archived,
        elsewhere,
        now_areas: now.id(),
        categories,
        projects: offered(projects, &crate::projects::store().map(|s| s.projects).unwrap_or_default(), &list.supplies),
    })
}

/// A line of a supply's history.
#[derive(Debug, Clone, Default, Serialize)]
struct Moved {
    id: String,
    kind: String,
    /// When it happened, in words.
    when: String,
    /// What it says: "Counted: 12", "Used: 1".
    line: String,
    /// The stock after it.
    after: String,
    task: String,
    task_title: String,
    /// The client's record that used it, which a press opens: the client and `<kind>/<row>`; "" for
    /// any other. Said in words that name nobody.
    client: String,
    record: String,
}

/// The client's record a movement is of (`clients::used`), to open it: nothing of one taken out or
/// of a client erased, nor while the clients' files are not open. `found`: the clients looked for so far.
fn record_behind(for_row: &str, found: &mut BTreeMap<String, Option<String>>) -> Option<(String, String)> {
    use sioul_core::clients::{self, address::Address};
    let Address::Row { client, kind, row } = Address::parse(for_row)? else { return None };
    let kept = found.entry(client).or_insert_with_key(|client| {
        let door = clients::on(&load_config()).then(clients::door::opened)?.ok()?;
        // The one it was joined into holds its records now.
        clients::record::find(door.as_ref(), client).ok().flatten().map(|c| c.id)
    });
    Some((kept.clone()?, format!("{kind}/{row}")))
}

/// A task tied to a supply: an open task that plans it, or the task to resupply.
#[derive(Debug, Clone, Default, Serialize)]
struct Tied {
    uid: String,
    title: String,
    quantity: String,
    day: String,
}

/// A supply's card, as JSON.
#[derive(Debug, Default, Serialize)]
struct Card {
    #[serde(flatten)]
    row: Row,
    /// The open tasks that plan to use it.
    planned_tasks: Vec<Tied>,
    /// Its movements, newest first, each saying why.
    history: Vec<Moved>,
    /// A task to resupply done whose arrival no device said: asked once ("How many came in?").
    resupplied: Option<Tied>,
    /// Its task to resupply open now.
    resupply: Option<Tied>,
    /// A stock under zero, said as it is, with "Count again…".
    under_zero: bool,
    /// Its items that hold something, first expired first; then those used up.
    items: Vec<ItemRow>,
    used_up: Vec<ItemRow>,
    /// The supplies' own fields (`[supplies.field.<id>]`), in their order.
    field_defs: Vec<FieldRow>,
    /// Another supply with the same EAN, by id and name: "Open it".
    same_ean: Option<Choice>,
    /// It is of the health list (`Shelves::is_health`): a medicine's boxes.
    health: bool,
    /// Units in a full box and units a take uses, as typed; "" not said.
    per_pack: String,
    per_take: String,
    /// A health supply's alone: what is left in words (`healthsupplies::card_left`).
    #[serde(skip_serializing_if = "Option::is_none")]
    left: Option<healthsupplies::CardLeft>,
    /// What one take is reckoned to use while « Par prise » is not said: its field's hint.
    #[serde(skip_serializing_if = "String::is_empty")]
    per_take_reckoned: String,
    /// The medicine it follows (`Supply::medicine`), by id and name.
    followed: Option<Followed>,
    /// Health's medicines it may follow: those with no supply, and its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    medicines: Option<Vec<Followed>>,
}

/// A medicine of Health, for a supply's card: its id and its name.
#[derive(Debug, Clone, Default, Serialize)]
struct Followed {
    id: String,
    name: String,
}

/// What a health supply's card says beside any supply's: what is left in
/// words, what a take is reckoned to use, the medicine followed and those it
/// may follow, and each box's own line and serial by its item's id.
struct HealthCard {
    left: healthsupplies::CardLeft,
    per_take_reckoned: String,
    followed: Option<Followed>,
    medicines: Vec<Followed>,
}

fn health_card(shelves: &Shelves, supply: &Supply, latest: &BTreeMap<String, supplies::Move>) -> HealthCard {
    let health = crate::health::read();
    let now = sioul_core::zone::now();
    let shown = healthsupplies::shown(&health, supply, latest, &now, tr());
    let named = |m: &sioul_core::health::Medicine| Followed { id: m.id.clone(), name: m.short_name() };
    let own = health.medicines.iter().find(|m| m.id == supply.medicine);
    let followed = if supply.medicine.is_empty() { None } else { Some(own.map_or_else(|| Followed { id: supply.medicine.clone(), name: supply.medicine.clone() }, named)) };
    let per_take_reckoned = match own {
        // Only guessed: a field to fill, never the guess as its hint.
        Some(medicine) if supply.per_take.is_none() && healthsupplies::per_take_asked(supply, medicine) => tr().text("supplies-per-take-empty", None),
        Some(medicine) if supply.per_take.is_none() => amount(healthsupplies::per_take_of(supply, medicine, None), &supply.unit),
        _ => String::new(),
    };
    let medicines = health.medicines.iter().filter(|m| m.id == supply.medicine || shelves.of_medicine(&m.id).is_none()).map(named).collect();
    HealthCard { left: healthsupplies::card_left(&shown.left, &supply.unit, tr()), per_take_reckoned, followed, medicines }
}

/// One item of a product, as its card shows it.
#[derive(Debug, Clone, Default, Serialize)]
struct ItemRow {
    id: String,
    quantity: f64,
    quantity_text: String,
    came_in: String,
    came_in_text: String,
    expiry: String,
    expiry_text: String,
    /// The day it was opened, the months it keeps then when it says its own, and the day it is
    /// used by when that is not its printed expiry (`supplies::Lot::limit`).
    opened: String,
    keeps_months: String,
    limit: String,
    limit_text: String,
    batch: String,
    order: String,
    order_mail: String,
    /// The order's mail, by its subject, when this device has it.
    order_mail_title: String,
    /// Its line: "12 · in on 5 December · use by 31 January 2027 · batch L1";
    /// a medicine's box: "12 of 30 · expires on 31 March 2028 · batch AB12".
    line: String,
    /// A medicine's box's serial, as its code said it; "" none. Read only.
    #[serde(skip_serializing_if = "String::is_empty")]
    serial: String,
}

/// A field of the supplies' own, for the card.
#[derive(Debug, Clone, Default, Serialize)]
struct FieldRow {
    id: String,
    name: String,
    /// The clients' records' field type: "line", "text", "number", "amount", "day", "duration", "choice", "choices", "yes-no".
    kind: String,
    unit: String,
    choices: Vec<Choice>,
}

fn item_row(lot: &supplies::Lot, unit: &str, world: Option<&sioul_core::links::World>) -> ItemRow {
    let item = &lot.item;
    let quantity_text = amount(lot.quantity, unit);
    let came_in_text = if item.came_in.is_empty() { String::new() } else { say("supplies-item-in", &[("day", day_words(&item.came_in))]) };
    let opened_text = if item.opened.is_empty() { String::new() } else { say("supplies-item-opened", &[("day", day_words(&item.opened))]) };
    let expiry_text = if lot.limit.is_empty() { String::new() } else { say("supplies-expires", &[("day", day_words(&lot.limit))]) };
    let batch_text = if item.batch.is_empty() { String::new() } else { say("supplies-item-batch", &[("batch", item.batch.clone())]) };
    let line = [quantity_text.clone(), came_in_text.clone(), opened_text, expiry_text.clone(), batch_text].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
    let order_mail_title = match world {
        Some(world) if !item.order_mail.is_empty() => world.describe(&item.order_mail).title,
        _ => String::new(),
    };
    ItemRow {
        id: item.id.clone(),
        quantity: lot.quantity.as_f64(),
        quantity_text,
        came_in: item.came_in.clone(),
        came_in_text,
        expiry: item.expiry.clone(),
        expiry_text,
        opened: item.opened.clone(),
        keeps_months: months_words(item.keeps_months),
        limit: if lot.limit == item.expiry { String::new() } else { lot.limit.clone() },
        limit_text: day_words(&lot.limit),
        batch: item.batch.clone(),
        order: item.order.clone(),
        order_mail: item.order_mail.clone(),
        order_mail_title,
        line,
        serial: String::new(),
    }
}

/// A medicine's box, as its card shows it: `item_row` with the box's own
/// words (`healthsupplies::box_words`) and its serial.
fn box_row(lot: &supplies::Lot, unit: &str, world: Option<&sioul_core::links::World>) -> ItemRow {
    ItemRow { line: healthsupplies::box_words(lot, unit, sioul_core::zone::now().date(), tr()), serial: lot.item.serial.clone(), ..item_row(lot, unit, world) }
}

/// The supplies' own fields, in their order.
fn field_defs() -> Vec<FieldRow> {
    let config = load_config();
    config
        .supplies
        .fields()
        .into_iter()
        .map(|(id, f)| {
            let mut choices: Vec<(&String, &sioul_core::clients::template::ChoiceDef)> = f.choice.iter().filter(|(_, c)| c.archived == 0).collect();
            choices.sort_by_key(|(id, c)| (c.place, (*id).clone()));
            FieldRow { id: id.clone(), name: f.name.clone(), kind: f.kind.id().to_string(), unit: f.unit.clone(), choices: choices.into_iter().map(|(id, c)| Choice { id: id.clone(), title: c.name.clone() }).collect() }
        })
        .collect()
}

/// A supply's card as its side card's block shows it (`SupplyBlock.qml`, asked as
/// "supply-card" off the window's thread), as JSON; "null" when it is gone.
pub(crate) fn card(shared: &Shared, id: &str) -> String {
    let shelves = shelves();
    let health = shelves.is_health(id);
    let Some(root) = (if health { shelves.health_root.clone() } else { root() }) else { return "null".into() };
    let (list, moves, _) = read_all(&root);
    let Some(supply) = list.get(id) else { return "null".into() };
    let loaded = crate::work::loaded(shared);
    let latest = supplies::latest(&moves.lines);
    let stocks = stocks_known(shared).unwrap_or_default();
    let plans = supplies::planned(&loaded.tasks, &stocks);
    let standing = supplies::standing(supply, &latest, &plans);
    let projects = projects();
    let zone = sioul_core::zone::current();
    let today = sioul_core::zone::now().date();
    let day = |at: i64| jiff::Timestamp::from_second(at).map(|t| tr().day_in(t.to_zoned(zone.clone()).date(), today)).unwrap_or_default();
    let title_of = |uid: &str| loaded.tasks.iter().find(|t| t.uid == uid).map(|t| t.title.clone()).unwrap_or_default();
    let planned_tasks = loaded
        .tasks
        .iter()
        .filter(|t| t.status.is_open())
        // Those that plan it of the person's own stock (F6).
        .filter_map(|t| t.supplies.iter().find(|u| u.id == supply.id && stocks.takes(t, u)).map(|u| Tied { uid: t.uid.clone(), title: t.title.clone(), quantity: amount(u.quantity, &supply.unit), day: String::new() }))
        .collect();
    // The history in the order things happened, the stock after each; shown newest first.
    let mut stock = Qty::ZERO;
    let mut history: Vec<Moved> = Vec::new();
    let mut clients_found = BTreeMap::new();
    let lines = supplies::lines_of(&latest, &supply.id);
    for (i, line) in lines.iter().copied().enumerate() {
        stock = match line.kind {
            // One lot counted: the others as they stood.
            Kind::Count if line.holds.is_some() => supplies::stock_in(supply, &lines[..=i]),
            Kind::Count => line.quantity,
            Kind::Received => stock + line.quantity,
            Kind::Used => stock - line.quantity,
        };
        // A use given back (a task set back to open) said nothing happened: left out.
        if line.quantity.is_zero() && line.kind != Kind::Count {
            continue;
        }
        let key = match line.kind {
            Kind::Count => "supplies-moved-count",
            Kind::Received => "supplies-moved-received",
            Kind::Used => "supplies-moved-used",
        };
        let (client, record) = record_behind(&line.for_row, &mut clients_found).unwrap_or_default();
        history.push(Moved {
            client,
            record,
            id: line.id.clone(),
            kind: format!("{:?}", line.kind).to_lowercase(),
            when: day(line.when()),
            // A box taken back alone: what it holds since, never the others' total.
            line: say(key, &[("quantity", amount(line.holds.filter(|_| line.returned()).unwrap_or(line.quantity), &supply.unit))]),
            after: amount(stock, &supply.unit),
            task: line.task.clone(),
            task_title: title_of(&line.task),
        });
    }
    history.reverse();
    // Of the person's own stock alone (review-2 N6): another person's task to resupply « Farine » is theirs.
    let resupply = loaded.tasks.iter().find(|t| t.status.is_open() && t.resupply == supply.id && stocks.restocks(t)).map(|t| Tied { uid: t.uid.clone(), title: t.title.clone(), ..Tied::default() });
    // A task to resupply done (in another program, its supply not saying how many it brings) that no device said the arrival of.
    let resupplied = loaded
        .tasks
        .iter()
        .filter(|t| t.status == Status::Completed && t.resupply == supply.id && stocks.restocks(t))
        .filter_map(|t| t.completed.map(|stamp| (t, stamp)))
        .filter(|(t, stamp)| !latest.contains_key(&supplies::received_id(&t.uid, &supply.id, *stamp)))
        .max_by_key(|(_, stamp)| *stamp)
        .map(|(t, stamp)| Tied { uid: t.uid.clone(), title: t.title.clone(), day: day(stamp), quantity: String::new() });
    let world = loaded.world();
    let lots = supplies::lots(supply, &supplies::lines_of(&latest, &supply.id), true);
    let (held, empty): (Vec<&supplies::Lot>, Vec<&supplies::Lot>) = lots.iter().partition(|l| l.quantity != Qty::ZERO);
    let row_of_lot = |l: &supplies::Lot| if health { box_row(l, &supply.unit, Some(&world)) } else { item_row(l, &supply.unit, Some(&world)) };
    let items = held.into_iter().map(&row_of_lot).collect();
    let mut used_up: Vec<ItemRow> = empty.into_iter().map(&row_of_lot).collect();
    used_up.reverse();
    let same_ean = if supply.ean.is_empty() { None } else { list.supplies.iter().find(|s| s.id != supply.id && sioul_core::barcodes::same_gtin(&s.ean, &supply.ean)).map(|s| Choice { id: s.id.clone(), title: s.name_shown().to_string() }) };
    let said = |q: Option<Qty>| q.map(|q| q.shown(tr())).unwrap_or_default();
    let of_health = health.then(|| health_card(&shelves, supply, &latest));
    let (left, per_take_reckoned, followed, medicines) = match of_health {
        Some(card) => (Some(card.left), card.per_take_reckoned, card.followed, Some(card.medicines)),
        None => (None, String::new(), None, None),
    };
    json(&Card {
        row: row_of(supply, &standing, &projects, &latest),
        planned_tasks,
        history,
        resupplied,
        resupply,
        under_zero: standing.stock < Qty::ZERO,
        items,
        used_up,
        field_defs: field_defs(),
        same_ean,
        health,
        per_pack: said(supply.per_pack),
        per_take: said(supply.per_take),
        left,
        per_take_reckoned,
        followed,
        medicines,
    })
}

/// The supplies' own fields alone, for a new supply's form.
pub(crate) fn fields() -> String {
    json(&field_defs())
}

/// What is known of an item changed from its card (`supplies::ItemChange`,
/// JSON); returns what went wrong, else "".
pub(crate) fn item_changed(supply: &str, item: &str, change: &str) -> String {
    let Some(root) = home(supply).0 else { return tr().text("error-no-store", None) };
    let change: supplies::ItemChange = match serde_json::from_str(change) {
        Ok(change) => change,
        Err(e) => return e.to_string(),
    };
    match supplies::change_item(&root, supply, item, &change) {
        Ok(()) => String::new(),
        Err(refused) => refused.sentence(tr()),
    }
}

/// A new item come in ("Received…", or what a code said): how many, as
/// typed, and what is known of it (JSON); returns what went wrong, else "".
pub(crate) fn item_added(qt: &QtThread, shared: &Arc<Shared>, supply: &str, change: &str, quantity: &str) -> String {
    let Some(root) = home(supply).0 else { return tr().text("error-no-store", None) };
    let Some(quantity) = Qty::parse(quantity).filter(|q| *q >= Qty::ZERO) else { return say("supplies-number-unreadable", &[("what", quantity.trim().to_string())]) };
    let change: supplies::ItemChange = match serde_json::from_str(change) {
        Ok(change) => change,
        Err(e) => return e.to_string(),
    };
    let now = sioul_core::zone::now().timestamp().as_second();
    match supplies::add_item(&root, &device(), supply, &change, quantity, now) {
        Ok(_) => {
            crate::work::show_work(qt, shared);
            String::new()
        }
        Err(refused) => refused.sentence(tr()),
    }
}

/// An item counted again ("there are so many in it now"); returns what went wrong, else "".
pub(crate) fn item_counted(qt: &QtThread, shared: &Arc<Shared>, supply: &str, item: &str, quantity: &str) -> String {
    let Some(root) = home(supply).0 else { return tr().text("error-no-store", None) };
    let Some(quantity) = Qty::parse(quantity).filter(|q| *q >= Qty::ZERO) else { return say("supplies-number-unreadable", &[("what", quantity.trim().to_string())]) };
    let Ok(list) = List::load(&root) else { return say("supplies-unreadable", &[("what", supplies::FILE.to_string())]) };
    let Some(found) = list.get(supply) else { return say("supplies-gone", &[("what", supply.to_string())]) };
    match supplies::count_item(&root, &device(), found, item, quantity, sioul_core::zone::now().timestamp().as_second()) {
        Ok(()) => {
            crate::work::show_work(qt, shared);
            // A medicine's box: its line and its doses say the new stock.
            if shelves().is_health(supply) {
                crate::health::stock_changed(qt, shared);
            }
            String::new()
        }
        Err(e) => e,
    }
}

/// What a code read says, for a supply's card (`supply`, "" from the page):
/// the code chosen among those read (a GS1 one first, it says more), what it
/// fills (`barcodes::Reading`), in words, and the product that already has
/// its EAN, if any.
#[derive(Debug, Default, Serialize)]
struct CodeRead {
    reading: sioul_core::barcodes::Reading,
    /// "EAN 4006381333931 · use by 31 January 2027 · batch L1 · 12".
    line: String,
    /// The product with this EAN (this one, or another), by id and name.
    product: Option<Choice>,
    /// The reading's count, as typed in the item's field ("12", "0.5" for kilograms in a unit of kg).
    count: String,
    /// A lookup may send its EAN (not a shop's own code, not a book).
    can_look_up: bool,
    /// Nothing could be read.
    nothing: bool,
    /// The box read is at home already (its serial is a box's of `product`):
    /// that item's id, and « Boîte déjà enregistrée le 30 décembre ».
    #[serde(skip_serializing_if = "Option::is_none")]
    box_known: Option<BoxKnown>,
    /// No serial, and the lot and the expiry of a box at home: one more box of that lot.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    same_lot: bool,
    /// A medicine's code no supply has, asked from Health: its medicines, to say which this box is.
    #[serde(skip_serializing_if = "Option::is_none")]
    which: Option<Vec<Followed>>,
    /// That code in the official list of medicines: its name, and where it comes from.
    #[serde(skip_serializing_if = "Option::is_none")]
    listed: Option<crate::medicine_list::Listed>,
}

/// A box read a second time: its item, and the words that say so.
#[derive(Debug, Default, Serialize)]
struct BoxKnown {
    item: String,
    words: String,
}

/// « Boîte déjà enregistrée le 30 décembre », the day a box came in said in words.
fn box_there(came_in: &str) -> String {
    say("supplies-box-there", &[("what", day_words(came_in))])
}

/// Whether `supply` has the code `gtin`: its first (`ean`) or another box's (`ean_also`).
fn has_code(supply: &Supply, gtin: &str) -> bool {
    sioul_core::barcodes::same_gtin(&supply.ean, gtin) || supply.ean_also.iter().any(|also| sioul_core::barcodes::same_gtin(also, gtin))
}

/// The code chosen among those a reader found (JSON [{text, raw, symbology,
/// format, gs1}]): a GS1 one first, it says more than its EAN beside it;
/// then a product's code; then anything. None when nothing reads.
fn chosen(codes: &str) -> Option<sioul_core::barcodes::Reading> {
    let codes: Vec<serde_json::Value> = serde_json::from_str(codes).unwrap_or_default();
    let today = sioul_core::zone::now().date();
    let readings: Vec<sioul_core::barcodes::Reading> = codes
        .iter()
        .map(|c| reading_of(c, today))
        .filter(|r| !(r.kind == sioul_core::barcodes::Kind::Text && r.text.is_empty()))
        .collect();
    let rank = |r: &sioul_core::barcodes::Reading| match r.kind {
        sioul_core::barcodes::Kind::Gs1 => 0,
        sioul_core::barcodes::Kind::Product | sioul_core::barcodes::Kind::Shop | sioul_core::barcodes::Kind::Book => 1,
        _ => 2,
    };
    readings.into_iter().min_by_key(rank)
}

/// One code as the reader gives it (`cpp/codereader.cpp`: {text, raw, symbology, format, gs1}), read.
pub(crate) fn reading_of(code: &serde_json::Value, today: jiff::civil::Date) -> sioul_core::barcodes::Reading {
    let field = |name: &str| code[name].as_str().unwrap_or("");
    sioul_core::barcodes::read(field("text"), field("raw"), field("symbology"), field("format"), code["gs1"].as_bool().unwrap_or(false), today)
}

/// A number read out in groups of three from the right: "3 760 123 456 784".
fn in_threes(number: &str) -> String {
    let digits: Vec<char> = number.chars().collect();
    let mut out = String::new();
    for (i, c) in digits.iter().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(*c);
    }
    out
}

/// What one code is, in words, for the line under the camera or the image
/// (CodeScan.qml; the person's word of 5 December 2026: the card says what it found
/// and waits): "A barcode (EAN-13): 3 760 123 456 784, a number only", "A
/// medicine's code: use by 31 March 2028, batch AB12 (and its product
/// number)", "A QR code: a web address, example.org".
fn code_said(reading: &sioul_core::barcodes::Reading, format: &str) -> String {
    use sioul_core::barcodes::Kind;
    let format = if format.trim().is_empty() { tr().text("supplies-said-format-unknown", None) } else { format.trim().to_string() };
    match reading.kind {
        Kind::Product => say("supplies-said-product", &[("format", format), ("number", in_threes(&reading.gtin))]),
        Kind::Shop => say("supplies-said-shop", &[("format", format), ("number", in_threes(&reading.gtin))]),
        Kind::Book => say("supplies-said-book", &[("number", in_threes(&reading.gtin))]),
        Kind::Gs1 => {
            let mut what: Vec<String> = Vec::new();
            if !reading.expiry.is_empty() {
                what.push(say(if reading.best_before { "supplies-best-before" } else { "supplies-expires" }, &[("day", day_words(&reading.expiry))]));
            }
            if !reading.batch.is_empty() {
                what.push(say("supplies-item-batch", &[("batch", reading.batch.clone())]));
            }
            if let Some(count) = reading.count {
                what.push(say("supplies-code-count", &[("quantity", count.shown(tr()))]));
            }
            if let Some(kg) = reading.kilograms {
                what.push(say("supplies-code-weight", &[("quantity", kg.shown(tr()))]));
            }
            if what.is_empty() {
                what.push(say("supplies-said-number", &[("number", in_threes(&reading.gtin))]));
            }
            let key = if sioul_core::barcodes::is_medicine(&reading.gtin) { "supplies-said-medicine" } else { "supplies-said-gs1" };
            say(key, &[("what", what.join(", "))])
        }
        Kind::Link => {
            let host = reading.link.split_once("://").map_or(reading.link.as_str(), |(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or(rest));
            say("supplies-said-link", &[("format", format), ("host", host.to_string())])
        }
        Kind::Text => {
            let text: String = reading.text.chars().filter(|c| !c.is_control()).take(80).collect();
            say("supplies-said-text", &[("format", format), ("text", text)])
        }
    }
}

/// The codes a reader found (JSON, as `code_read` takes them), each said in
/// words, for the card to list them and wait for a choice: [{line, can_look_up}],
/// in the order given.
pub(crate) fn codes_said(codes: &str) -> String {
    let codes: Vec<serde_json::Value> = serde_json::from_str(codes).unwrap_or_default();
    let today = sioul_core::zone::now().date();
    let said: Vec<serde_json::Value> = codes
        .iter()
        .map(|code| {
            let reading = reading_of(code, today);
            serde_json::json!({ "line": code_said(&reading, code["format"].as_str().unwrap_or("")), "can_look_up": reading.can_look_up() && reading.kind == sioul_core::barcodes::Kind::Product })
        })
        .collect();
    json(&said)
}

/// The codes a reader found (JSON [{text, raw, symbology, format, gs1}]), made into what they fill.
#[cfg(test)]
pub(crate) fn code_read(supply: &str, codes: &str) -> String {
    code_read_among(supply, codes, false)
}

/// `code_read`, among the health list alone when `of_health` (« Lire une
/// boîte », from Health): the supply that has the code by its first code or
/// another box's, a box already at home by its serial, one more of a lot at
/// home, and, for a medicine's code no supply has, Health's medicines to say
/// which this box is (`which`): from Health, and from the Stocks page (no
/// `supply`) while Health is on, so that a medicine is never a new product.
fn code_read_among(supply: &str, codes: &str, of_health: bool) -> String {
    let Some(reading) = chosen(codes) else { return json(&CodeRead { nothing: true, ..CodeRead::default() }) };
    let shelves = shelves();
    let found: Option<&Supply> = if reading.gtin.is_empty() {
        None
    } else if of_health {
        healthsupplies::supply_of_code(&shelves.health, &reading.gtin)
    } else {
        // This card's product first, when it has the code; then a medicine's box in the health
        // list; then any other, by its EAN as before.
        let mut with: Vec<&Supply> = shelves.plain.supplies.iter().filter(|s| sioul_core::barcodes::same_gtin(&s.ean, &reading.gtin)).collect();
        with.sort_by_key(|s| (s.id != supply, s.archived));
        shelves.get(supply).filter(|s| has_code(s, &reading.gtin)).or_else(|| healthsupplies::supply_of_code(&shelves.health, &reading.gtin)).or_else(|| with.first().copied()).or_else(|| shelves.of_code(&reading.gtin))
    };
    let product = found.map(|s| Choice { id: s.id.clone(), title: s.name_shown().to_string() });
    // A medicine's box: read before (its serial), or one more of a lot at home.
    let of_box = found.filter(|s| shelves.is_health(&s.id));
    let box_known = of_box.and_then(|s| healthsupplies::box_of_serial(s, &reading.serial)).map(|item| BoxKnown { item: item.id.clone(), words: box_there(&item.came_in) });
    let same_lot = reading.serial.trim().is_empty() && (!reading.batch.is_empty() || !reading.expiry.is_empty()) && of_box.is_some_and(|s| lot_at_home(&shelves, s, &reading));
    let which = (found.is_none() && sioul_core::barcodes::is_medicine(&reading.gtin) && (of_health || supply.is_empty() && crate::health::health_on())).then(|| crate::health::read().medicines.iter().map(|m| Followed { id: m.id.clone(), name: m.short_name() }).collect());
    let listed = which.as_ref().and_then(|_: &Vec<Followed>| crate::medicine_list::listed(&reading.gtin));
    let list = &shelves;
    let unit = list.get(supply).or_else(|| product.as_ref().and_then(|p| list.get(&p.id))).map(|s| s.unit.trim().to_lowercase()).unwrap_or_default();
    let count = match (reading.count, reading.kilograms) {
        (Some(count), _) => count.text(),
        (None, Some(kg)) if unit == "kg" => kg.text(),
        (None, Some(kg)) if unit == "g" => Qty::of_f64(kg.as_f64() * 1000.0).map(Qty::text).unwrap_or_default(),
        _ => String::new(),
    };
    let mut words: Vec<String> = Vec::new();
    if !reading.gtin.is_empty() {
        words.push(say("supplies-code-ean", &[("ean", reading.gtin.clone())]));
    }
    if !reading.expiry.is_empty() {
        words.push(say(if reading.best_before { "supplies-best-before" } else { "supplies-expires" }, &[("day", day_words(&reading.expiry))]));
    }
    if !reading.batch.is_empty() {
        words.push(say("supplies-item-batch", &[("batch", reading.batch.clone())]));
    }
    if let Some(count) = reading.count {
        words.push(say("supplies-code-count", &[("quantity", count.shown(tr()))]));
    }
    if let Some(kg) = reading.kilograms {
        words.push(say("supplies-code-weight", &[("quantity", kg.shown(tr()))]));
    }
    match reading.kind {
        sioul_core::barcodes::Kind::Shop => words.push(tr().text("supplies-code-shop", None)),
        sioul_core::barcodes::Kind::Book => words.push(tr().text("supplies-code-book", None)),
        sioul_core::barcodes::Kind::Link if reading.gtin.is_empty() => words.push(reading.link.clone()),
        sioul_core::barcodes::Kind::Text => words.push(reading.text.clone()),
        _ => {}
    }
    let can_look_up = reading.can_look_up();
    json(&CodeRead { line: words.join(" · "), reading, product, count, can_look_up, nothing: false, box_known, same_lot, which, listed })
}

/// Whether a box of `supply` that holds something has the lot and the expiry `reading` says.
fn lot_at_home(shelves: &Shelves, supply: &Supply, reading: &sioul_core::barcodes::Reading) -> bool {
    let Some(root) = shelves.root_of(&supply.id) else { return false };
    let latest = supplies::latest(&supplies::read_moves(root, &device()).lines);
    supplies::lots(supply, &supplies::lines_of(&latest, &supply.id), false).iter().any(|lot| lot.quantity > Qty::ZERO && lot.item.batch == reading.batch && lot.item.expiry == reading.expiry)
}

/// "Look it up" (`sioul_sync::products`), on the person's press: asked on
/// a thread of its own, its answer given to the window by `supply_found`
/// (the EAN, and JSON {name, packaging, picture, source} or {error} or {none}).
pub(crate) fn look_up(qt: &QtThread, ean: &str) {
    let ean = ean.to_string();
    let qt = qt.clone();
    crate::spawn_named("supplies", move || {
        let answer = match sioul_sync::products::look_up(&ean) {
            Ok(Some(found)) => serde_json::to_value(&found).unwrap_or_default(),
            Ok(None) => serde_json::json!({ "none": true, "line": tr().text("supplies-look-up-none", None) }),
            Err(e) => serde_json::json!({ "error": say("supplies-look-up-failed", &[("what", e)]) }),
        };
        let text = answer.to_string();
        let _ = qt.queue(move |mut sioul| sioul.as_mut().supply_found(cxx_qt_lib::QString::from(&ean), cxx_qt_lib::QString::from(&text)));
    });
}

/// "Compare prices": the address of the search for `ean`, from
/// Settings ▸ Supplies (`supplies.compare`), opened in the browser by the
/// window; none for a medicine's code, which never goes to a search.
pub(crate) fn compare_address(ean: &str) -> String {
    if sioul_core::barcodes::is_medicine(ean) {
        return String::new();
    }
    load_config().supplies.compare_address(ean)
}

/// A field added to every supply (a name, a type of the clients' records),
/// removed or brought back; returns what went wrong, else "".
pub(crate) fn field_changed(action: &str, id: &str, name: &str, kind: &str) -> String {
    let path = sioul_core::config::default_path();
    let done = match action {
        "add" => sioul_core::clients::template::add_supply_field(&path, name, kind).map(|_| ()),
        "rename" => sioul_core::clients::template::rename_supply_field(&path, id, name).map(|_| ()),
        "remove" => sioul_core::clients::template::remove_supply_field(&path, id, true).map(|_| ()),
        "back" => sioul_core::clients::template::remove_supply_field(&path, id, false).map(|_| ()),
        "choice" => sioul_core::clients::template::add_supply_choice(&path, id, name).map(|_| ()),
        _ => Err(format!("{action}: no such change")),
    };
    match done {
        Ok(()) => {
            sioul_core::changes::said(sioul_core::changes::Kind::Supplies);
            String::new()
        }
        Err(e) => e,
    }
}

/// A supply saved from its card's fields (`supplies::Change`, JSON), new
/// when `id` is empty; with a first count for a new one (`first`, as
/// typed, "" for none), its first item what `item` says (JSON
/// `supplies::ItemChange`, "{}" for nothing: a code's expiry and batch).
/// Returns {id} or {error}.
pub(crate) fn save(id: &str, change: &str, first: &str, item: &str) -> String {
    let answer = |id: String, error: String| json(&serde_json::json!({ "id": id, "error": error }));
    let Some(root) = home(id).0 else { return answer(String::new(), tr().text("error-no-store", None)) };
    let change: Change = match serde_json::from_str(change) {
        Ok(change) => change,
        Err(e) => return answer(String::new(), e.to_string()),
    };
    // A first count that does not read is said before anything is made.
    let first = first.trim();
    let count = if first.is_empty() { None } else { Some(Qty::parse(first).filter(|q| *q >= Qty::ZERO)) };
    if count == Some(None) {
        return answer(String::new(), say("supplies-number-unreadable", &[("what", first.to_string())]));
    }
    let saved = match supplies::change_among(&root, id, &change, &health_ids()) {
        Ok(saved) => saved,
        Err(refused) => return answer(String::new(), refused.sentence(tr())),
    };
    if let Some(Some(count)) = count {
        let now = sioul_core::zone::now().timestamp().as_second();
        // Its first item: what a code said of it (expiry, batch), else a count alone.
        let item: supplies::ItemChange = serde_json::from_str(item).unwrap_or_default();
        let made = if item == supplies::ItemChange::default() {
            supplies::record(&root, &device(), &[supplies::by_hand(&saved, Kind::Count, count, now)], &[])
        } else {
            supplies::add_item(&root, &device(), &saved, &item, count, now).map(|_| ()).map_err(|r| r.sentence(tr()))
        };
        if let Err(e) = made {
            return answer(saved, e);
        }
    }
    answer(saved, String::new())
}

/// "Received…" (`kind` "received": so many more) or "Count again…" ("count":
/// there are so many), said by hand on a supply's card; returns what went
/// wrong, else "".
pub(crate) fn moved(qt: &QtThread, shared: &Arc<Shared>, id: &str, kind: &str, quantity: &str) -> String {
    let Some(root) = home(id).0 else { return tr().text("error-no-store", None) };
    let Some(quantity) = Qty::parse(quantity).filter(|q| *q >= Qty::ZERO) else { return say("supplies-number-unreadable", &[("what", quantity.trim().to_string())]) };
    let now = sioul_core::zone::now().timestamp().as_second();
    let written = if kind == "count" { supplies::count_whole(&root, &device(), id, quantity, now) } else { supplies::receive(&root, &device(), id, quantity, now) };
    match written {
        Ok(()) => {
            // Low or no longer: a task to resupply may be due (`upkeep`, after the plan).
            crate::work::show_work(qt, shared);
            String::new()
        }
        Err(e) => e,
    }
}

/// The most full boxes one « Reçu… » takes: each is an item of its own, and
/// a number typed by mistake (a serial, a count of units) makes none.
const BOXES_MOST: i64 = 60;

/// A number as typed, none under zero; else the sentence that says it does not read.
fn number(typed: &str) -> Result<Qty, String> {
    Qty::parse(typed).filter(|q| *q >= Qty::ZERO).ok_or_else(|| say("supplies-number-unreadable", &[("what", typed.trim().to_string())]))
}

/// « Reçu… » on a supply's card. A medicine's (the health list): `boxes` full
/// boxes, each an item of its own, or one box started holding `left`, or
/// lacking `missing`; with none of them, `quantity` units as one box
/// (`healthsupplies::receive`). What a code said of the box (`known`: its
/// expiry, lot and serial) goes with it, the serial with one box alone, and
/// a serial already at home is said with the day that box came in. Any other
/// supply: a lot of its own, as before (`item_added`). Returns what went
/// wrong, else "".
fn received(qt: &QtThread, shared: &Arc<Shared>, id: &str, asked: &serde_json::Value, quantity: &str) -> String {
    let shelves = shelves();
    let (Some(root), Some(supply)) = (shelves.health_root.as_deref(), shelves.get(id).filter(|_| shelves.is_health(id))) else {
        return item_added(qt, shared, id, &asked_object(asked, "known"), quantity);
    };
    let said = |name: &str| asked_text(asked, name).trim().to_string();
    let known = |name: &str| asked["known"][name].as_str().unwrap_or_default().trim().to_string();
    let mut came = healthsupplies::BoxIn { expiry: known("expiry"), batch: known("batch"), serial: known("serial"), ..healthsupplies::BoxIn::default() };
    if let Some(there) = healthsupplies::box_of_serial(supply, &came.serial) {
        return box_there(&there.came_in);
    }
    let (boxes, left, missing) = (said("boxes"), said("left"), said("missing"));
    let mut count = 1;
    let read = if !left.is_empty() {
        number(&left).map(|q| came.left = Some(q))
    } else if !missing.is_empty() {
        number(&missing).map(|q| came.missing = Some(q))
    } else if !boxes.is_empty() {
        boxes.parse::<i64>().ok().filter(|n| (1..=BOXES_MOST).contains(n)).map(|n| count = n).ok_or_else(|| say("supplies-number-unreadable", &[("what", boxes.clone())]))
    } else {
        number(quantity).map(|q| came.left = Some(q))
    };
    if let Err(problem) = read {
        return problem;
    }
    let now = sioul_core::zone::now().timestamp().as_second();
    let (done, problem) = boxes_in(count, tr(), |n| {
        // A serial is one box's: the others of the same press carry none.
        let one = if n == 0 { came.clone() } else { healthsupplies::BoxIn { serial: String::new(), ..came.clone() } };
        healthsupplies::receive(root, &device(), supply, &one, now).map(|_| ()).map_err(|refused| refused.sentence(tr()))
    });
    if done > 0 {
        crate::work::show_work(qt, shared);
        crate::health::stock_changed(qt, shared);
    }
    problem
}

/// `count` boxes received one by one (`receive`, by its place from 0), until one is refused: how
/// many are in, and what went wrong, else "". Some in, then one refused: the sentence says how
/// many, so that they are not entered again.
fn boxes_in(count: i64, words: &sioul_core::i18n::Translator, mut receive: impl FnMut(i64) -> Result<(), String>) -> (i64, String) {
    for n in 0..count {
        if let Err(why) = receive(n) {
            if n == 0 {
                return (0, why);
            }
            let mut args = sioul_core::i18n::args();
            args.set("done", n);
            args.set("count", count);
            args.set("rest", count - n);
            args.set("why", why);
            return (n, words.text("supplies-boxes-partly", Some(&args)));
        }
    }
    (count, String::new())
}

/// The full boxes typed in a recount of `supply`: none typed is no answer ("0" is), and boxes
/// count nothing while the supply does not say how many units one holds.
fn full_boxes(supply: &supplies::Supply, typed: &str) -> Result<i64, String> {
    if typed.is_empty() {
        return Err(tr().text("supplies-count-boxes-empty", None));
    }
    let full = typed.parse::<i64>().ok().filter(|n| *n >= 0).ok_or_else(|| say("supplies-number-unreadable", &[("what", typed.to_string())]))?;
    if full > 0 && supply.per_pack.is_none() { Err(tr().text("supplies-count-no-size", None)) } else { Ok(full) }
}

/// « Recompter… » on a supply's card. A medicine's counted in boxes (`boxes`
/// full ones and `loose` units, either may be ""): written as units, a count
/// of the whole (`healthsupplies::recount`). Any other: `quantity`, as
/// before (`moved`). No boxes typed beside the loose units, or boxes while no
/// size of a full one is said: refused, never counted as none. Returns what
/// went wrong, else "".
fn counted(qt: &QtThread, shared: &Arc<Shared>, id: &str, asked: &serde_json::Value, quantity: &str) -> String {
    let (boxes, loose) = (asked_text(asked, "boxes").trim().to_string(), asked_text(asked, "loose").trim().to_string());
    let shelves = shelves();
    let health = shelves.is_health(id);
    let (Some(root), Some(supply), true) = (shelves.health_root.as_deref(), shelves.get(id).filter(|_| health), !boxes.is_empty() || !loose.is_empty()) else {
        let problem = moved(qt, shared, id, "count", quantity);
        if health && problem.is_empty() {
            crate::health::stock_changed(qt, shared);
        }
        return problem;
    };
    let full = match full_boxes(supply, &boxes) {
        Ok(full) => full,
        Err(problem) => return problem,
    };
    let loose = if loose.is_empty() { Ok(Qty::ZERO) } else { number(&loose) };
    let loose = match loose {
        Ok(loose) => loose,
        Err(problem) => return problem,
    };
    match healthsupplies::recount(root, &device(), supply, full, loose, sioul_core::zone::now().timestamp().as_second()) {
        Ok(()) => {
            crate::work::show_work(qt, shared);
            crate::health::stock_changed(qt, shared);
            String::new()
        }
        Err(e) => e,
    }
}

/// A supply's fields saved from its block (`change`, JSON `supplies::Change`).
/// « Médicament suivi » (`medicine`, "" for none) is the tie's own writing
/// (`Shelves::tie`: one supply a medicine, the health list alone, counted
/// from now), never a plain field; the others are written as `save` writes
/// them. Returns what went wrong, else "".
fn saved_fields(qt: &QtThread, shared: &Arc<Shared>, id: &str, change: &str) -> String {
    let mut fields: serde_json::Map<String, serde_json::Value> = serde_json::from_str(change).unwrap_or_default();
    // The tie's moment is its writer's: never taken from the window.
    fields.remove("medicine_since");
    if let Some(medicine) = fields.remove("medicine") {
        let now = sioul_core::zone::now().timestamp().as_second();
        if let Err(refused) = shelves().tie(id, medicine.as_str().unwrap_or_default(), now) {
            return refused.sentence(tr());
        }
        crate::health::stock_changed(qt, shared);
    }
    if fields.is_empty() {
        return String::new();
    }
    let stock = fields.contains_key("per_pack") || fields.contains_key("per_take");
    let saved: serde_json::Value = serde_json::from_str(&save(id, &serde_json::Value::Object(fields).to_string(), "", "{}")).unwrap_or_default();
    let problem = saved["error"].as_str().unwrap_or_default().to_string();
    if stock && problem.is_empty() {
        crate::health::stock_changed(qt, shared);
    }
    problem
}

/// « Cette boîte est : » answered from Health ("box-new" {codes, medicine,
/// name}): the box's code joins the supply of the medicine chosen
/// (`Shelves::join_code`), or a supply is made for a medicine that has none,
/// tied and named as it (`Shelves::add_for`), or, for another medicine
/// (`medicine` "", its `name` typed), a supply of the health list is made
/// with that name. A supply made takes from the official list what the box's
/// label says (`healthsupplies::box_listed`); one already there keeps its own
/// words. No box is added: the card's own press does. (The
/// supply's id, what went wrong, and {title, read}: the code read again
/// for that supply.)
fn box_new(asked: &serde_json::Value) -> (String, String, serde_json::Value) {
    let refused = |problem: String| (String::new(), problem, serde_json::json!({}));
    let codes = if asked["codes"].is_array() { asked["codes"].to_string() } else { "[]".to_string() };
    let Some(gtin) = chosen(&codes).map(|reading| reading.gtin).filter(|gtin| !gtin.is_empty()) else { return refused(tr().text("supplies-code-none", None)) };
    let shelves = shelves();
    if shelves.health_root.is_none() {
        return refused(tr().text("thing-gone", None));
    }
    let (medicine, name) = (asked_text(asked, "medicine").trim().to_string(), asked_text(asked, "name").trim().to_string());
    let now = sioul_core::zone::now().timestamp().as_second();
    let listed = || sioul_core::medicine_list::find(&sioul_core::medicine_list::path(), &gtin).and_then(|(named, _)| named);
    let made = if medicine.is_empty() {
        if name.is_empty() {
            return refused(tr().text("thing-gone", None));
        }
        let of_box = listed().map(|l| healthsupplies::box_listed(&l, "")).unwrap_or_default();
        shelves.add(true, &Change { name: Some(name), ean: Some(gtin.clone()), ..of_box })
    } else {
        let health = crate::health::read();
        let Some(medicine) = health.medicines.iter().find(|m| m.id == medicine) else { return refused(tr().text("thing-gone", None)) };
        match shelves.of_medicine(&medicine.id) {
            Some(there) => shelves.join_code(&there.id, &gtin).map(|()| there.id.clone()),
            None => shelves.add_for_box(medicine, &gtin, "", listed().as_ref(), now),
        }
    };
    let id = match made {
        Ok(id) => id,
        Err(refusal) => return refused(refusal.sentence(tr())),
    };
    let title = self::shelves().get(&id).map(|s| s.name_shown().to_string()).unwrap_or_default();
    let read: serde_json::Value = serde_json::from_str(&code_read_among(&id, &codes, true)).unwrap_or_default();
    (id, String::new(), serde_json::json!({ "title": title, "read": read }))
}

/// A supply's acts from its side card's block (`SupplyBlock.qml`) and the Stocks page's code
/// read, made by the forms' thread, never the window's (`supply_act`, as `offices::act`):
/// "received" {id, quantity, known: {expiry, batch}} (« Reçu… », a lot of its own: `item_added`),
/// "count" {id, quantity} (« Recompter… »: `moved`), "arrived" {id, task, quantity} (a task to
/// resupply done elsewhere: `arrived`), "lot" {id, lot, change} (a lot's day in, expiry, batch,
/// order or order mail: `item_changed`), "lot-count" {id, lot, quantity} (`item_counted`), "save"
/// {id, change} (archived, what a lookup found: `save`), "field" {action, field, name, type} (a
/// field of every supply's own: `field_changed`), "boxes" {do, …} (the boxes read that wait to come
/// in: `boxesread::act`), and those that write nothing (`read_act`). Its
/// answer: {kind "supply", act, id, problem} and what the act gives; `id` the supply changed, ""
/// when none was, so that no card reads one again for nothing.
pub(crate) fn act(qt: &QtThread, shared: &Arc<Shared>, act: &str, json: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let id = asked_text(&asked, "id");
    let quantity = asked_text(&asked, "quantity");
    let lot = asked_text(&asked, "lot");
    let (id, problem, more) = match act {
        // The acts that write a supply need its id: "" would make a new one no card asked for (review 85 R85-6).
        "received" | "count" | "lot" | "lot-count" | "save" if id.trim().is_empty() => (String::new(), tr().text("thing-gone", None), serde_json::json!({})),
        "received" => (id.clone(), received(qt, shared, &id, &asked, &quantity), serde_json::json!({})),
        "count" => (id.clone(), counted(qt, shared, &id, &asked, &quantity), serde_json::json!({})),
        "arrived" => (id.clone(), arrived(qt, shared, &asked_text(&asked, "task"), &quantity), serde_json::json!({})),
        "lot" => (id.clone(), item_changed(&id, &lot, &asked_object(&asked, "change")), serde_json::json!({})),
        "lot-count" => (id.clone(), item_counted(qt, shared, &id, &lot, &quantity), serde_json::json!({})),
        "save" => (id.clone(), saved_fields(qt, shared, &id, &asked_object(&asked, "change")), serde_json::json!({})),
        "box-new" => box_new(&asked),
        "boxes" => {
            let (problem, more) = crate::boxesread::act(qt, shared, &asked);
            (String::new(), problem, more)
        }
        "field" => (String::new(), field_changed(&asked_text(&asked, "action"), &asked_text(&asked, "field"), &asked_text(&asked, "name"), &asked_text(&asked, "type")), serde_json::json!({})),
        other => read_act(other, &asked),
    };
    let mut answer = serde_json::json!({ "kind": "supply", "act": act, "id": id, "problem": problem });
    for (key, value) in more.as_object().into_iter().flatten() {
        answer[key] = value.clone();
    }
    answer.to_string()
}

/// The acts of `act` that write nothing: "code-read" {id, codes} (what the codes a reader found
/// say for supply `id`, "" from the page: `code_read`, given as `read`) and "compare" {ean} (the
/// address of « Comparer », `compare_address`, given as `address`); any other is refused.
/// (`id` "", problem, what it gives.)
fn read_act(act: &str, asked: &serde_json::Value) -> (String, String, serde_json::Value) {
    match act {
        "code-read" => {
            let codes = if asked["codes"].is_array() { asked["codes"].to_string() } else { "[]".to_string() };
            let read: serde_json::Value = serde_json::from_str(&code_read_among(&asked_text(asked, "id"), &codes, asked["health"].as_bool() == Some(true))).unwrap_or_default();
            (String::new(), String::new(), serde_json::json!({ "read": read }))
        }
        "compare" => (String::new(), String::new(), serde_json::json!({ "address": compare_address(&asked_text(asked, "ean")) })),
        _ => (String::new(), tr().text("task-save-failed-unknown", None), serde_json::json!({})),
    }
}

/// A text an act was asked with: words as given, a number as its digits, "" for none.
pub(crate) fn asked_text(asked: &serde_json::Value, name: &str) -> String {
    match &asked[name] {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// An object an act was asked with, as JSON; "{}" for none.
fn asked_object(asked: &serde_json::Value, name: &str) -> String {
    if asked[name].is_object() { asked[name].to_string() } else { "{}".to_string() }
}

// ---------------------------------------------------------------- the side card and the inventory

/// An amount as a supply keeps it (as typed: "12,50") read as a number for the card; words
/// that do not read as one stay as they are; none, null.
fn amount_value(text: &str) -> serde_json::Value {
    let typed: String = text.replace(['\u{a0}', '\u{202f}', ' ', '€'], "").replace('−', "-").replace(',', ".");
    if typed.is_empty() {
        return serde_json::Value::Null;
    }
    typed.parse::<f64>().ok().and_then(serde_json::Number::from_f64).map_or_else(|| serde_json::json!(text), serde_json::Value::Number)
}

/// Supply `supply` as its side card reads it, by the fields of its sheet
/// (`sioul_core::sheets`): its category a list of one, its amounts numbers, its own fields
/// by id. Its first count is a new one's alone (`stock`), never read.
pub(crate) fn record_of(supply: &Supply) -> serde_json::Value {
    let quantity = |q: Option<Qty>| q.map_or(serde_json::Value::Null, |q| serde_json::json!(q.as_f64()));
    serde_json::json!({
        "name": supply.name, "category": if supply.category.is_empty() { Vec::new() } else { vec![supply.category.clone()] }, "area": supply.area,
        "low_at": quantity(supply.low_at), "place": supply.place, "keeps_months": supply.keeps_months, "per_pack": quantity(supply.per_pack), "packaging": supply.packaging, "unit": supply.unit, "ean": supply.ean,
        "buy": amount_value(&supply.buy), "buy_vat": amount_value(&supply.buy_vat), "sell": amount_value(&supply.sell),
        "bought_by": quantity(supply.bought_by), "reference": supply.reference, "sku": supply.sku, "link": supply.link,
        "project": supply.project, "note": supply.note, "fields": serde_json::to_value(&supply.fields).unwrap_or_default(),
    })
}

/// Supply `id` as its side card reads it (`record_of`). I/O: off the window's thread.
pub(crate) fn record(id: &str) -> Result<serde_json::Value, String> {
    let root = home(id).0.ok_or_else(|| tr().text("error-no-store", None))?;
    let list = List::load(&root)?;
    list.get(id).map(record_of).ok_or_else(|| say("supplies-gone", &[("what", id.to_string())]))
}

/// Whether supply `id` is of the health list (a medicine's boxes): its card
/// shows neither prices nor a project (`things::card`).
pub(crate) fn of_health(id: &str) -> bool {
    home(id).1
}

/// One field of the side card set in a supply's change (`supplies::Change`), as the list
/// keeps it: words as typed; a number as its digits; a category the last ticked (a supply
/// has one); its own fields by id. A field the card does not write is refused.
pub(crate) fn set_field(change: &mut Change, field: &str, value: &serde_json::Value) -> Result<(), String> {
    use serde_json::Value;
    let text = match value {
        Value::Null => String::new(),
        Value::String(words) => words.clone(),
        Value::Number(n) => n.as_f64().map(|f| if f.fract() == 0.0 { format!("{}", f as i64) } else { f.to_string() }).unwrap_or_default(),
        Value::Array(list) => list.iter().filter_map(Value::as_str).filter(|w| !w.trim().is_empty()).last().unwrap_or_default().to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Object(_) => String::new(),
    };
    let slot = match field {
        "name" => &mut change.name,
        "category" => &mut change.category,
        "area" => &mut change.area,
        "unit" => &mut change.unit,
        "buy" => &mut change.buy,
        "sell" => &mut change.sell,
        "low_at" => &mut change.low_at,
        "place" => &mut change.place,
        "keeps_months" => &mut change.keeps_months,
        "per_pack" => &mut change.per_pack,
        "bought_by" => &mut change.bought_by,
        "project" => &mut change.project,
        "ean" => &mut change.ean,
        "sku" => &mut change.sku,
        "packaging" => &mut change.packaging,
        "reference" => &mut change.reference,
        "buy_vat" => &mut change.buy_vat,
        "link" => &mut change.link,
        "note" => &mut change.note,
        "fields" => {
            let own: BTreeMap<String, toml::Value> = match value {
                Value::Object(fields) => fields.iter().filter(|(_, v)| !v.is_null()).filter_map(|(id, v)| serde_json::from_value::<toml::Value>(v.clone()).ok().map(|v| (id.clone(), v))).collect(),
                _ => BTreeMap::new(),
            };
            change.fields = Some(own);
            return Ok(());
        }
        // A new one's first count, and its first lot's expiry and batch (a code's), are
        // written by `made`, never as fields (review 85 R85-1).
        "stock" | "expiry" | "batch" => return Ok(()),
        _ => return Err(tr().text("thing-gone", None)),
    };
    *slot = Some(text);
    Ok(())
}

/// One field of supply `id` written from its side card, the others left as the list holds
/// them (one key of `supplies::Change`, never the whole record). I/O: off the window's thread.
pub(crate) fn write_field(id: &str, field: &str, value: &serde_json::Value) -> Result<(), String> {
    let root = home(id).0.ok_or_else(|| tr().text("error-no-store", None))?;
    let mut change = Change::default();
    set_field(&mut change, field, value)?;
    supplies::change(&root, id, &change).map(|_| ()).map_err(|refused| refused.sentence(tr()))
}

/// A new supply made from its side card's record (every field it holds), with its first count
/// (`stock`) when one was given; its id. I/O: off the window's thread.
pub(crate) fn made(record: &serde_json::Value) -> Result<String, String> {
    let root = root().ok_or_else(|| tr().text("error-no-store", None))?;
    made_in(&root, &device(), sioul_core::zone::now().timestamp().as_second(), record)
}

/// `made` in `root`, this device being `device`, at `now` (Unix seconds).
fn made_in(root: &std::path::Path, device: &str, now: i64, record: &serde_json::Value) -> Result<String, String> {
    let mut change = Change::default();
    for (field, value) in record.as_object().into_iter().flatten() {
        set_field(&mut change, field, value)?;
    }
    let first = match &record["stock"] {
        serde_json::Value::Null => None,
        serde_json::Value::Number(n) => Some(Qty::parse(&n.to_string()).filter(|q| *q >= Qty::ZERO).ok_or_else(|| say("supplies-number-unreadable", &[("what", n.to_string())]))?),
        other => {
            let typed = other.as_str().unwrap_or_default().trim().to_string();
            if typed.is_empty() { None } else { Some(Qty::parse(&typed).filter(|q| *q >= Qty::ZERO).ok_or_else(|| say("supplies-number-unreadable", &[("what", typed.clone())]))?) }
        }
    };
    // Its first lot, what a code said of it: its expiry and its batch, made with the count
    // (as the old form's Save did), so that the count is written once (review 85 R85-1).
    let said = |field: &str| record[field].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
    let lot = supplies::ItemChange { expiry: said("expiry"), batch: said("batch"), ..supplies::ItemChange::default() };
    if let Some(day) = &lot.expiry
        && supplies::day_of(day).is_none()
    {
        return Err(say("supplies-day-unreadable", &[("what", day.clone())]));
    }
    let id = supplies::change_among(root, "", &change, &health_ids()).map_err(|refused| refused.sentence(tr()))?;
    match first {
        Some(count) if lot != supplies::ItemChange::default() => {
            supplies::add_item(root, device, &id, &lot, count, now).map_err(|refused| refused.sentence(tr()))?;
        }
        Some(count) => supplies::record(root, device, &[supplies::by_hand(&id, Kind::Count, count, now)], &[])?,
        None => {}
    }
    Ok(id)
}

/// Supply `id` taken back (the Undo of its making): what was done, as Delete says it.
pub(crate) fn take(id: &str) -> Result<String, String> {
    let root = home(id).0.ok_or_else(|| tr().text("error-no-store", None))?;
    take_in(&root, &device(), id)
}

/// `take` in `root`, this device being `device`: its first count, the one line its making
/// wrote, taken back first; then put away as Delete does, archived when a history remains
/// (items, other lines, a device's file that does not read), else taken out (review 36 R36-8).
fn take_in(root: &std::path::Path, device: &str, id: &str) -> Result<String, String> {
    let moves = supplies::read_moves(root, device);
    let lines: Vec<&supplies::Move> = moves.lines.iter().filter(|line| line.supply == id).collect();
    if let [first] = lines.as_slice()
        && first.kind == Kind::Count
    {
        supplies::unrecord(root, device, &first.id)?;
    }
    // Its first lot, made with it from a code (`made_in`): its line taken back, then the
    // supply out whole, its lot with it, when nothing else was written of it since.
    if let [first] = lines.as_slice()
        && first.kind == Kind::Received
        && moves.unreadable.is_empty()
        && List::load(root).ok().and_then(|list| list.get(id).map(|s| s.items.len() == 1 && s.items[0].id == first.item)).unwrap_or(false)
    {
        supplies::unrecord(root, device, &first.id)?;
        let raw = supplies::take_supply(root, id).map_err(|refused| refused.sentence(tr()))?;
        return Ok(serde_json::json!({ "raw": raw }).to_string());
    }
    put_away_in(root, device, id).map(|done| done.to_string())
}

/// Supply `id` put away by its side card's Delete: archived when it has a history, since a
/// supply is never deleted then (docs/supplies.md), else taken out of the list (one made a
/// moment ago). What was done, for its Undo (`bring_back`): {archived: id} or {raw: its table}.
///
/// One of the health list says so in what was done (`health`), so that its
/// Undo puts it back in that list.
pub(crate) fn put_away(id: &str) -> Result<serde_json::Value, String> {
    let (root, health) = home(id);
    let root = root.ok_or_else(|| tr().text("error-no-store", None))?;
    let mut done = put_away_in(&root, &device(), id)?;
    if health {
        done["health"] = serde_json::Value::Bool(true);
    }
    Ok(done)
}

/// `put_away` in `root`, this device being `device`.
fn put_away_in(root: &std::path::Path, device: &str, id: &str) -> Result<serde_json::Value, String> {
    let moves = supplies::read_moves(root, device);
    // Never taken out once it may have a history: a movement line, its items (lots that came
    // in), or a device's file that did not read, which may hold its lines (review 34 R34-8).
    let items = List::load(root).ok().and_then(|list| list.get(id).map(|s| !s.items.is_empty())).unwrap_or(false);
    if moves.lines.iter().any(|line| line.supply == id) || items || !moves.unreadable.is_empty() {
        supplies::change(root, id, &Change { archived: Some(true), ..Change::default() }).map_err(|refused| refused.sentence(tr()))?;
        return Ok(serde_json::json!({ "archived": id }));
    }
    let raw = supplies::take_supply(root, id).map_err(|refused| refused.sentence(tr()))?;
    Ok(serde_json::json!({ "raw": raw }))
}

/// What `put_away` did undone: archived, brought back; taken out, put back whole. Its id.
pub(crate) fn bring_back(kept: &serde_json::Value) -> Result<String, String> {
    let root = if kept["health"].as_bool() == Some(true) { health_root() } else { root() }.ok_or_else(|| tr().text("error-no-store", None))?;
    bring_back_in(&root, kept)
}

fn bring_back_in(root: &std::path::Path, kept: &serde_json::Value) -> Result<String, String> {
    if let Some(id) = kept["archived"].as_str() {
        return supplies::change(root, id, &Change { archived: Some(false), ..Change::default() }).map_err(|refused| refused.sentence(tr()));
    }
    supplies::put_supply_back(root, kept["raw"].as_str().unwrap_or_default()).map_err(|refused| refused.sentence(tr()))
}

/// What a row of the inventory says besides its supply's own fields.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub(crate) struct RowMore {
    /// What was typed of a lot.
    lot: Option<RowLot>,
    /// Other supplies, by id, that take the domain this row says: those that say none yet.
    also: Vec<String>,
}

/// A lot's cells typed in a row (`supplies::LotRow`), each date as typed.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
struct RowLot {
    item: String,
    own_line: bool,
    begins: bool,
    batch: Option<String>,
    expiry: Option<String>,
    #[serde(rename = "in")]
    came_in: Option<String>,
    order: Option<String>,
    opened: Option<String>,
    keeps_months: Option<String>,
}

impl RowMore {
    /// Taken out of what the window sent for a row, the supply's fields left in it.
    pub(crate) fn taken(sent: &mut serde_json::Value) -> Result<RowMore, String> {
        let mut more = serde_json::Map::new();
        if let Some(fields) = sent.as_object_mut() {
            for key in ["lot", "also"] {
                if let Some(value) = fields.remove(key) {
                    more.insert(key.to_string(), value);
                }
            }
        }
        serde_json::from_value(serde_json::Value::Object(more)).map_err(|_| tr().text("thing-gone", None))
    }
}

/// One row of the inventory written (« Inventaire »): its fields changed (`fields`, as
/// their records keep them), a count typed (`count`, "" for none), written as « Recompter… »
/// writes it, and what was typed of its lot (`more`, `supplies::write_lot_row`); a new row (`id`
/// "") made with its first count. What it did, for its Undo (`row_taken_back`): {id, name, made,
/// before: {field: value}, after: the same fields once written, count_line, lot:
/// `supplies::LotDone`, others: the same for each supply that took its domain}.
/// I/O: off the window's thread.
pub(crate) fn row_written(id: &str, fields: &serde_json::Map<String, serde_json::Value>, count: &str, more: &RowMore) -> Result<serde_json::Value, String> {
    let root = root().ok_or_else(|| tr().text("error-no-store", None))?;
    row_written_in(&root, &device(), sioul_core::zone::now().timestamp().as_second(), id, fields, count, more)
}

/// The days a row wrote of a lot, in words, for the status line: a day typed 10/11/2026 reads
/// one way here and another way elsewhere, and a year on two digits is completed.
pub(crate) fn days_written(done: &serde_json::Value) -> String {
    let after = &done["lot"]["after"];
    [("in", "supplies-item-in"), ("opened", "supplies-item-opened"), ("expiry", "supplies-expires")]
        .into_iter()
        .filter_map(|(field, word)| after[field].as_str().filter(|day| !day.is_empty()).map(|day| say(word, &[("day", day_words(day))])))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A supply's own fields as they were (`before`), for the Undo of `after` written over them:
/// each key `after` gives that they lacked, with "" (an empty text takes the value out), so
/// that « Annuler » takes out what had no value (review 34 R34-6: the core writes only the keys
/// it is given, and the new value stayed).
pub(crate) fn fields_before(before: &serde_json::Value, after: &serde_json::Value) -> serde_json::Value {
    let mut out = before.as_object().cloned().unwrap_or_default();
    for key in after.as_object().into_iter().flat_map(|m| m.keys()) {
        out.entry(key.clone()).or_insert_with(|| serde_json::Value::String(String::new()));
    }
    serde_json::Value::Object(out)
}

/// `row_written` in `root`, this device being `device`, at `now` (Unix seconds).
fn row_written_in(root: &std::path::Path, device: &str, now: i64, id: &str, fields: &serde_json::Map<String, serde_json::Value>, count: &str, more: &RowMore) -> Result<serde_json::Value, String> {
    let count = count.trim();
    let counted = if count.is_empty() { None } else { Some(Qty::parse(count).filter(|q| *q >= Qty::ZERO).ok_or_else(|| say("supplies-number-unreadable", &[("what", count.to_string())]))?) };
    let mut change = Change::default();
    for (field, value) in fields {
        set_field(&mut change, field, value)?;
    }
    let typed = more.lot.clone().unwrap_or_default();
    let lot = supplies::LotRow { item: typed.item, own_line: typed.own_line, begins: typed.begins, change: supplies::ItemChange { batch: typed.batch, expiry: typed.expiry, came_in: typed.came_in, order: typed.order, opened: typed.opened, keeps_months: typed.keeps_months, ..supplies::ItemChange::default() }, count: counted };
    // Read before anything is written: a date or a lot refused leaves the whole row to send again.
    let read = supplies::LotRow { change: supplies::lot_change_read(&lot.change).map_err(|refused| refused.sentence(tr()))?, ..lot.clone() };
    if id.is_empty() {
        let new = Supply { name: change.name.clone().unwrap_or_default(), ..Supply::default() };
        supplies::lot_of_row(&new, &[], &read).map_err(|refused| refused.sentence(tr()))?;
    } else if let Some(supply) = List::load(root)?.get(id) {
        let latest = supplies::latest(&supplies::read_moves(root, device).lines);
        supplies::lot_of_row(supply, &supplies::lines_of(&latest, id), &read).map_err(|refused| refused.sentence(tr()))?;
    }
    let (id, made, before, name) = if id.is_empty() {
        let id = supplies::change_among(root, "", &change, &health_ids()).map_err(|refused| refused.sentence(tr()))?;
        let name = fields.get("name").and_then(|n| n.as_str()).unwrap_or_default().to_string();
        (id, true, serde_json::Map::new(), name)
    } else {
        let list = List::load(root)?;
        let supply = list.get(id).ok_or_else(|| say("supplies-gone", &[("what", id.to_string())]))?;
        let was = record_of(supply);
        let before: serde_json::Map<String, serde_json::Value> = fields
            .iter()
            .map(|(f, after)| {
                let was = was.get(f).cloned().unwrap_or(serde_json::Value::Null);
                (f.clone(), if f == "fields" { fields_before(&was, after) } else { was })
            })
            .collect();
        if !fields.is_empty() {
            supplies::change(root, id, &change).map_err(|refused| refused.sentence(tr()))?;
        }
        (id.to_string(), false, before, supply.name_shown().to_string())
    };
    let mut after = serde_json::Map::new();
    if !before.is_empty() {
        let now_is = List::load(root)?.get(&id).map(record_of).unwrap_or_default();
        after = before.keys().map(|f| (f.clone(), now_is[f.as_str()].clone())).collect();
    }
    let mut done = serde_json::json!({ "id": id, "name": name, "made": made, "before": before, "after": after, "count_line": "" });
    // What could not be written whole goes back: sent again, a new row would make a second supply.
    let undone = |done: &serde_json::Value, why: String| {
        if let Err(kept) = row_taken_back_in(root, device, done) {
            eprintln!("sioul: a row of the inventory half written stays so: {}", kept.len());
        }
        why
    };
    match supplies::write_lot_row(root, device, &id, &lot, now) {
        Ok(lot) => {
            done["count_line"] = serde_json::json!(lot.count_line);
            if !lot.item.is_empty() {
                done["lot"] = serde_json::to_value(&lot).unwrap_or_default();
            }
        }
        Err(refused) => return Err(undone(&done, refused.sentence(tr()))),
    }
    // The domain it says, for the others that say none: this row's change, its Undo theirs too.
    if let Some(area) = fields.get("area").filter(|area| area.as_str().is_some_and(|area| !area.is_empty())) {
        let unsaid: Vec<String> = List::load(root)?.supplies.iter().filter(|s| s.area.is_empty() && s.id != id && more.also.contains(&s.id)).map(|s| s.id.clone()).collect();
        let only: serde_json::Map<String, serde_json::Value> = [("area".to_string(), area.clone())].into_iter().collect();
        let mut others = Vec::new();
        for other in unsaid {
            match row_written_in(root, device, now, &other, &only, "", &RowMore::default()) {
                Ok(one) => others.push(one),
                Err(why) => {
                    done["others"] = serde_json::json!(others);
                    return Err(undone(&done, why));
                }
            }
        }
        if !others.is_empty() {
            done["others"] = serde_json::json!(others);
        }
    }
    Ok(done)
}

/// A row of the inventory taken back (its Undo, Ctrl+Z, or ↶ at its end, long after): its
/// count's line out of this device's file, its fields as they were, but those changed again
/// since; a supply the row made, removed, or archived once it has another history
/// (`put_away_in`); what it wrote of a lot (`supplies::take_lot_row_back`), and the domain the
/// others took, the same way. Whether all of it was put back. I/O: off the window's thread.
pub(crate) fn row_taken_back(done: &serde_json::Value) -> Result<bool, String> {
    let root = root().ok_or_else(|| tr().text("error-no-store", None))?;
    row_taken_back_in(&root, &device(), done)
}

/// `row_taken_back` in `root`, this device being `device`.
fn row_taken_back_in(root: &std::path::Path, device: &str, done: &serde_json::Value) -> Result<bool, String> {
    let id = done["id"].as_str().unwrap_or_default();
    // Each of the others on its own: one gone since keeps none of them from going back.
    let mut all = true;
    for other in done["others"].as_array().into_iter().flatten() {
        all &= row_taken_back_in(root, device, other).unwrap_or(false);
    }
    if let Some(line) = done["count_line"].as_str().filter(|l| !l.is_empty()) {
        supplies::take_count_back(root, device, id, line)?;
    }
    if let Ok(lot) = serde_json::from_value::<supplies::LotDone>(done["lot"].clone())
        && !lot.item.is_empty()
    {
        all &= supplies::take_lot_row_back(root, device, id, &lot).map_err(|refused| refused.sentence(tr()))?;
    }
    if done["made"].as_bool() == Some(true) {
        if List::load(root)?.get(id).is_none() {
            return Err(say("supplies-gone", &[("what", done["name"].as_str().unwrap_or(id).to_string())]));
        }
        return put_away_in(root, device, id).map(|_| all);
    }
    let before = done["before"].as_object().cloned().unwrap_or_default();
    if before.is_empty() {
        return Ok(all);
    }
    let list = List::load(root)?;
    let now_is = list.get(id).map(record_of).ok_or_else(|| say("supplies-gone", &[("what", done["name"].as_str().unwrap_or(id).to_string())]))?;
    let (back, whole) = still_written(&before, &done["after"], &now_is);
    let whole = whole && all;
    if back.is_empty() {
        return Ok(whole);
    }
    let mut change = Change::default();
    for (field, value) in &back {
        set_field(&mut change, field, value)?;
    }
    supplies::change(root, id, &change).map(|_| whole).map_err(|refused| refused.sentence(tr()))
}

/// What of `before` goes back: each field that still holds what the row wrote (`after`), the
/// person's own fields one by one; one changed again since stays as it is now. And whether
/// nothing had changed since.
fn still_written(before: &serde_json::Map<String, serde_json::Value>, after: &serde_json::Value, now_is: &serde_json::Value) -> (serde_json::Map<String, serde_json::Value>, bool) {
    let (mut back, mut whole) = (serde_json::Map::new(), true);
    for (field, was) in before {
        if let (true, Some(own)) = (field == "fields", was.as_object()) {
            let same = |key: &String| after[field.as_str()][key.as_str()] == now_is[field.as_str()][key.as_str()];
            whole &= own.keys().all(same);
            let kept: serde_json::Map<String, serde_json::Value> = own.iter().filter(|(key, _)| same(key)).map(|(key, value)| (key.clone(), value.clone())).collect();
            if !kept.is_empty() {
                back.insert(field.clone(), serde_json::Value::Object(kept));
            }
        } else if after[field.as_str()] == now_is[field.as_str()] {
            back.insert(field.clone(), was.clone());
        } else {
            whole = false;
        }
    }
    (back, whole)
}

/// One line of a task's supplies, as the panel and the status line show it.
#[derive(Debug, Clone, Default, Serialize)]
struct UseRow {
    id: String,
    name: String,
    unit: String,
    quantity: f64,
    text: String,
    /// Whose stock it is (`Use::by`), "" for the list owner's: kept by the
    /// window's lines (`SupplyLines.qml`) and sent back with them, so that
    /// two people's lines of one supply stay theirs (review-2 S10).
    #[serde(skip_serializing_if = "String::is_empty")]
    by: String,
}

fn use_rows(uses: &[Use], list: &List) -> Vec<UseRow> {
    uses.iter()
        .map(|u| {
            let supply = list.get(&u.id);
            UseRow { id: u.id.clone(), name: supply.map_or(u.id.as_str(), |s| s.name_shown()).to_string(), unit: supply.map(|s| s.unit.clone()).unwrap_or_default(), quantity: u.quantity.as_f64(), text: supplies::named(u, list, tr()), by: u.by.clone() }
        })
        .collect()
}

/// A task's supplies, as JSON: whether the person keeps supplies, the
/// supplies to choose from (those kept, not archived), what it plans, what
/// it used (done, or a repeating task's turn done in this run), and, for a
/// task to resupply, its supply and what it is bought by.
#[derive(Debug, Default, Serialize)]
struct OfTask {
    keeps: bool,
    choices: Vec<UseRow>,
    planned: Vec<UseRow>,
    used: Vec<UseRow>,
    done: bool,
    /// A repeating task's turn done in this run: what it used is its turn's.
    turn: bool,
    /// "Used 1 Stamps, 1 Envelopes." for the status line; "" when nothing.
    said: String,
    resupply: Option<UseRow>,
}

/// What the status line says a task used: what moved the person's own stock
/// alone (review-2 S9: ticking another person's task in a list they share
/// said « 250 g de farine utilisés » though nothing moved here); a turn's
/// movements (`done` false) are theirs already; nothing while whose stocks
/// are not known yet.
fn moved_here(task: &Task, used: &[Use], done: bool, stocks: Option<&supplies::Stocks>) -> Vec<Use> {
    match (done, stocks) {
        (true, Some(stocks)) => stocks.mine(task, used),
        (true, None) => Vec::new(),
        _ => used.to_vec(),
    }
}

/// A task to resupply's supply and what it is bought by, for « Combien en
/// sont arrivés ? »: only when what it brings comes into the person's own
/// stock (`Stocks::restocks`, review-2 B1); another person's, in a list they
/// share, is theirs to answer; none while whose stocks are not known yet.
fn resupply_row(task: &Task, list: &List, stocks: Option<&supplies::Stocks>) -> Option<UseRow> {
    let supply = list.get(&task.resupply).filter(|_| stocks.is_some_and(|s| s.restocks(task)))?;
    Some(UseRow { id: supply.id.clone(), name: supply.name_shown().to_string(), unit: supply.unit.clone(), quantity: supply.bought_by.map_or(0.0, Qty::as_f64), text: supply.bought_by.map(|q| q.shown(tr())).unwrap_or_default(), by: String::new() })
}

fn of_task_value(task: &Task, stocks: Option<&supplies::Stocks>) -> OfTask {
    let Some(root) = root() else { return OfTask::default() };
    let list = List::load(&root).unwrap_or_default();
    let done = task.status == Status::Completed;
    let turn = TURNS.lock().ok().and_then(|t| t.get(&task.uid).copied());
    let used: Vec<Use> = match (done, turn) {
        (true, _) => supplies::used_by(task).to_vec(),
        (false, Some(stamp)) => {
            let moves = supplies::read_moves(&root, &device());
            supplies::latest(&moves.lines).into_values().filter(|m| m.task == task.uid && m.kind == Kind::Used && m.when() == stamp).map(|m| Use::of(m.supply, m.quantity)).collect()
        }
        _ => Vec::new(),
    };
    // The rows keep every line, with its owner, for "Change…".
    let said = supplies::said_used(&moved_here(task, &used, done, stocks), &list, tr());
    let resupply = resupply_row(task, &list, stocks);
    OfTask {
        keeps: !list.supplies.is_empty(),
        choices: list.supplies.iter().filter(|s| !s.archived).map(|s| UseRow { id: s.id.clone(), name: s.name_shown().to_string(), unit: s.unit.clone(), quantity: 0.0, text: s.name_shown().to_string(), by: String::new() }).collect(),
        planned: use_rows(&task.supplies, &list),
        used: use_rows(&used, &list),
        done,
        turn: turn.is_some() && !done,
        said,
        resupply,
    }
}

/// A task's supplies (`OfTask`), for its panel.
pub(crate) fn of_task(shared: &Shared, task: &Task) -> serde_json::Value {
    serde_json::to_value(of_task_value(task, stocks_known(shared).as_ref())).unwrap_or_default()
}

/// A task's supplies by its UID, for the status line after a tick; "null" when it is gone.
pub(crate) fn task_supplies(shared: &Shared, uid: &str) -> String {
    match crate::work::find_task(shared, uid).ok().and_then(|t| crate::work::from_its_file(&t)) {
        Some(task) => json(&of_task_value(&task, stocks_known(shared).as_ref())),
        None => "null".into(),
    }
}

/// What a task used, said again (JSON [{id, quantity}]): on a task done, its
/// lines of what it used written anew and the movements following; on a
/// repeating task's turn done in this run, that turn's movements. Returns
/// what went wrong, else "".
///
/// Asked from the window (`set_supplies_used`), it is written off its thread,
/// in the one queue of a task's writes (`taskwrites::used`, review-2 S8): a
/// line read wrong is said there, with Try again; the window gets "" at once.
pub(crate) fn set_used(qt: &QtThread, shared: &Arc<Shared>, uid: &str, uses: &str) -> String {
    if serde_json::from_str::<Vec<Use>>(uses).is_err() {
        return say("supplies-number-unreadable", &[("what", uses.to_string())]);
    }
    crate::taskwrites::used(qt, shared, uid, uses);
    String::new()
}

/// `set_used`, written: by the queue's worker (`taskwrites::Order::Used`),
/// never on the window's thread. Returns its sentence, else what went wrong.
pub(crate) fn set_used_said(qt: &QtThread, shared: &Arc<Shared>, uid: &str, uses: &str) -> Result<String, String> {
    let root = root().ok_or_else(|| tr().text("error-no-store", None))?;
    let uses: Vec<Use> = serde_json::from_str::<Vec<Use>>(uses).map_err(|e| e.to_string())?.into_iter().filter(|u| supplies::is_id(&u.id) && u.quantity >= Qty::ZERO).collect();
    let task = crate::work::find_task(shared, uid).map_err(|_| tr().text("task-gone", None))?;
    let now = sioul_core::zone::now();
    let turn = TURNS.lock().ok().and_then(|t| t.get(uid).copied());
    if task.status != Status::Completed {
        return match turn {
            Some(stamp) => supplies::turn_used(&root, &device(), uid, stamp, &uses, now.timestamp().as_second()).map(|()| {
                crate::work::show_work(qt, shared);
                String::new()
            }),
            None => Err(tr().text("supplies-not-done", None)),
        };
    }
    // Whose stocks, read once here: a line added names the person in a list someone shares with them (S6).
    let stocks = supplies::Stocks::here();
    let owner = stocks.owner_for(&task.list_id);
    crate::work::change_task(qt, shared, uid, |text| supplies::with_used(text, &uses, &owner, &now))?;
    // The movements follow at once, before the plan is made again.
    if let Some(fresh) = crate::work::from_its_file(&task) {
        let _ = supplies::settle_for(&root, &device(), std::slice::from_ref(&fresh), now.timestamp().as_second(), &stocks);
    }
    Ok(String::new())
}

/// "How many came in?" answered for a task to resupply done: its arrival
/// written (`supplies::arrived`). Returns what went wrong, else "".
pub(crate) fn arrived(qt: &QtThread, shared: &Arc<Shared>, uid: &str, quantity: &str) -> String {
    let Some(root) = root() else { return tr().text("error-no-store", None) };
    let Some(quantity) = Qty::parse(quantity).filter(|q| *q >= Qty::ZERO) else { return say("supplies-number-unreadable", &[("what", quantity.trim().to_string())]) };
    let Some(task) = crate::work::find_task(shared, uid).ok().and_then(|t| crate::work::from_its_file(&t)) else { return tr().text("task-gone", None) };
    // Only into the person's own stock (review-2 B1): whose stocks as the last re-plan read them.
    let Some(stocks) = stocks_known(shared).filter(|s| s.restocks(&task)) else { return tr().text("supplies-not-yours", None) };
    match supplies::arrived(&root, &device(), &task, quantity, sioul_core::zone::now().timestamp().as_second(), &stocks) {
        Ok(()) => {
            crate::work::show_work(qt, shared);
            String::new()
        }
        Err(_) => tr().text("supplies-not-done", None),
    }
}

/// A task just finished in the window (`work::set_status_said`), `before` as it
/// was: a repeating one's turn written now, its stamp kept for "Change…";
/// any other applied at once from its file (the re-plan's `upkeep` would
/// too, a moment later). Returns what the status line adds: "Used 1 Stamps."
pub(crate) fn finished(before: &Task, after: Option<&Task>) -> String {
    finished_turn(before, after).0
}

/// `finished`, with the stamp a repeating task's turn was written under
/// when one was (`supplies::turn_stamp`): what Undo takes back
/// (`turn_taken_back`, a batch's Done: data-loss brief 3).
pub(crate) fn finished_turn(before: &Task, after: Option<&Task>) -> (String, Option<i64>) {
    let (Some(root), Some(after)) = (root(), after) else { return (String::new(), None) };
    // A tick of a task that names no supply reads nothing (review-4 N2).
    let concerned = |t: &Task| !t.supplies.is_empty() || !t.supplies_used.is_empty() || t.used_said || !t.resupply.is_empty();
    if !concerned(before) && !concerned(after) {
        return (String::new(), None);
    }
    // Whose stocks, read once for the tick (review-2 N3), on the queue's thread.
    let stocks = supplies::Stocks::here();
    match turn_written_in(&root, &device(), before, after, sioul_core::zone::now().timestamp().as_second(), &stocks) {
        Ok(turn) => (of_task_value(after, Some(&stocks)).said, turn),
        Err(e) => {
            eprintln!("sioul: supplies: {e}");
            (String::new(), None)
        }
    }
}

/// `finished_turn`'s writes in `root` (`supplies::after_status`): the stamp a
/// repeating task's turn was written under, kept for "Change…" (`TURNS`), or
/// None when it wrote no turn.
fn turn_written_in(root: &std::path::Path, device: &str, before: &Task, after: &Task, now: i64, stocks: &supplies::Stocks) -> Result<Option<i64>, String> {
    let turn = before.comes_back() && after.status != Status::Completed && !before.supplies.is_empty();
    supplies::after_status(root, device, before, after, true, now, stocks)?;
    if !turn {
        return Ok(None);
    }
    // The stamp its turn was written under: its file's (`turn_stamp`), the same on every device (S4).
    let stamp = supplies::turn_stamp(after, now);
    if let Ok(mut turns) = TURNS.lock() {
        turns.insert(before.uid.clone(), stamp);
    }
    Ok(Some(stamp))
}

/// A repeating task's turn written by `finished_turn` taken back (a batch's
/// Undo, data-loss brief 3): what it used said again at 0 under the same
/// stamp (`supplies::turn_used` with no use), so that the stock is as it was;
/// "Change…" forgets it. Off the window's thread (Undo's worker).
pub(crate) fn turn_taken_back(uid: &str, stamp: i64) -> Result<(), String> {
    let root = root().ok_or_else(|| tr().text("error-no-store", None))?;
    turn_taken_back_in(&root, &device(), uid, stamp, sioul_core::zone::now().timestamp().as_second())
}

/// `turn_taken_back` in `root`.
fn turn_taken_back_in(root: &std::path::Path, device: &str, uid: &str, stamp: i64, now: i64) -> Result<(), String> {
    supplies::turn_used(root, device, uid, stamp, &[], now)?;
    if let Ok(mut turns) = TURNS.lock()
        && turns.get(uid) == Some(&stamp)
    {
        turns.remove(uid);
    }
    Ok(())
}

/// After each re-plan, on its thread: the finished tasks applied
/// (`supplies::settle`, only what is missing written, in this device's own
/// file), then the tasks to resupply made, each said once; their account
/// told, and the plan made again when one was made.
pub(crate) fn upkeep(qt: &QtThread, shared: &Arc<Shared>, tasks: &[Task]) {
    // Supplies switched off (Settings ▸ Features, docs/features.md): nothing made nor said; the
    // finished tasks are settled once it is on again (`supplies::settle` converges).
    if !sioul_core::features::on(&crate::backend::load_config(), sioul_core::features::Feature::Supplies) {
        return;
    }
    let Some(root) = root() else { return };
    let device = device();
    let now = sioul_core::zone::now();
    // The list moved to products and their items, once (format 2, `supplies::migrate`).
    if let Err(refused) = supplies::migrate(&root, &device, now.timestamp().as_second()) {
        eprintln!("sioul: supplies: {}", refused.sentence(tr()));
    }
    // No sharing set up: no other device, so nothing waits for an older one (row 18, `supplies::compat_retired`);
    // with one, the sharing's job says it after each exchange (`share::supplies_by_rules`).
    if sioul_sync::share::Here::load(&sioul_core::config::state_dir()).id.is_empty() {
        supplies::say_engine_only(true);
    }
    // Whose stocks the person keeps, read once per re-plan: for what is settled here, and for the
    // page, the card and the task's panel on the window's thread (F6). Read before the lock is
    // taken: no reading while the window's thread may wait on it.
    // Not read while no task names a supply: nothing depends on it then.
    let named = tasks.iter().any(|t| !t.supplies.is_empty() || t.used_said || !t.resupply.is_empty());
    let stocks = if named { supplies::Stocks::here() } else { supplies::Stocks::default() };
    if let Err(e) = supplies::settle_for(&root, &device, tasks, now.timestamp().as_second(), &stocks) {
        eprintln!("sioul: supplies: {e}");
    }
    if let Ok(mut kept) = shared.stocks.lock() {
        *kept = Some(stocks);
    }
    let config = load_config();
    // No list at all: none is made for it (decided 27 November 2026: lists are added by hand only);
    // the tasks to resupply are made once a list is.
    let Some(list) = supplies::resupply_list(&config) else { return };
    let title = |supply: &Supply| say("supplies-resupply-title", &[("name", supply.name_shown().to_string())]);
    match supplies::make_resupplies(&root, &device, tasks, &list, &title, &sioul_core::zone::current(), &now) {
        Ok(made) if !made.is_empty() => {
            crate::pim::nudge(shared, &list.account);
            for uid in &made {
                let named = sioul_core::tasks::read(&list.dir.join(format!("{uid}.ics")), &list, &sioul_core::zone::current()).map(|t| t.title).unwrap_or_default();
                tell(qt, shared, say("supplies-resupply-made", &[("title", named), ("list", list.name.clone())]));
            }
            crate::work::show_work(qt, shared);
        }
        Ok(_) => {}
        Err(e) => eprintln!("sioul: supplies: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Six boxes received, the fourth refused: three are in, and the sentence says so.
    #[test]
    fn a_run_of_boxes_cut_short_says_how_many_are_in() {
        let english = sioul_core::i18n::Translator::new("en");
        let mut tried = 0;
        let (done, problem) = boxes_in(6, &english, |n| {
            tried += 1;
            if n == 3 { Err("The disk is full.".into()) } else { Ok(()) }
        });
        assert_eq!((done, tried), (3, 4));
        assert!(problem.contains("3 of the 6 boxes") && problem.contains("The disk is full.") && problem.contains("the 3 others"), "{problem}");
        assert_eq!(boxes_in(6, &english, |_| Err("No.".into())), (0, "No.".to_string()));
        assert_eq!(boxes_in(6, &english, |_| Ok(())), (6, String::new()));
    }

    /// A medicine's code never goes to a web search: « Comparer » gets no address for it.
    #[test]
    fn a_medicine_s_code_is_never_compared() {
        assert_eq!(compare_address("3400930000120"), "");
        assert_eq!(compare_address("03400930000120"), "");
    }

    /// The inventory's rows on a list in a folder of their own: a row's fields and its count
    /// written, then taken back (its count's line out, its fields as they were); a new row made
    /// with its first count, then taken back (removed); a new supply from its side card made
    /// with its first count as a count.
    #[test]
    fn an_inventory_row_is_written_and_taken_back() {
        sioul_core::config::stand_ins_only();
        let root = std::env::temp_dir().join(format!("sioul-app-supplies-rows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(supplies::file_in(&root), "# Mine\n[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\ncategory = \"Post\"\nunit = \"sheet\"\nlater = \"a newer Sioul's\"\n").unwrap();
        let stock = |id: &str| supplies::stock_of(&supplies::lines_of(&supplies::latest(&supplies::read_moves(&root, "dev-a").lines), id));
        let fields: serde_json::Map<String, serde_json::Value> = serde_json::from_value(serde_json::json!({ "unit": "booklet", "buy": 1.39 })).unwrap();
        let done = row_written_in(&root, "dev-a", 1_000, "stamps", &fields, "12", &RowMore::default()).unwrap();
        let stamps = || List::load(&root).unwrap().get("stamps").cloned().unwrap();
        assert_eq!((stamps().unit, stamps().buy, stock("stamps")), ("booklet".to_string(), "1.39".to_string(), Qty::parse("12").unwrap()));
        assert_eq!(done["before"]["unit"], "sheet");
        row_taken_back_in(&root, "dev-a", &done).unwrap();
        assert_eq!((stamps().unit, stamps().buy, stock("stamps")), ("sheet".to_string(), String::new(), Qty::ZERO), "as it was, its count gone");
        assert!(std::fs::read_to_string(supplies::file_in(&root)).unwrap().contains("later = \"a newer Sioul's\""), "every other key kept");
        let fresh: serde_json::Map<String, serde_json::Value> = serde_json::from_value(serde_json::json!({ "name": "Envelopes", "category": "Post" })).unwrap();
        let made = row_written_in(&root, "dev-a", 1_100, "", &fresh, "40", &RowMore::default()).unwrap();
        let id = made["id"].as_str().unwrap().to_string();
        assert_eq!((made["made"].as_bool(), stock(&id)), (Some(true), Qty::parse("40").unwrap()));
        row_taken_back_in(&root, "dev-a", &made).unwrap();
        assert!(List::load(&root).unwrap().get(&id).is_none(), "a supply the row made is removed");
        assert!(row_written_in(&root, "dev-a", 1_200, "stamps", &serde_json::Map::new(), "many", &RowMore::default()).is_err(), "a count that does not read");
        // Review 34 R34-6: a field of the person's own that had no value, typed, then taken back: gone again.
        let own: serde_json::Map<String, serde_json::Value> = serde_json::from_value(serde_json::json!({ "fields": { "colour": "red" } })).unwrap();
        let typed = row_written_in(&root, "dev-a", 1_250, "stamps", &own, "", &RowMore::default()).unwrap();
        assert_eq!(stamps().fields.get("colour").and_then(toml::Value::as_str), Some("red"));
        assert_eq!(typed["before"]["fields"], serde_json::json!({ "colour": "" }), "what had no value, as an empty text");
        row_taken_back_in(&root, "dev-a", &typed).unwrap();
        assert!(stamps().fields.is_empty(), "taken back: no value again");
        // Taken back long after (↶ at the row's end): what changed again since stays.
        let both: serde_json::Map<String, serde_json::Value> = serde_json::from_value(serde_json::json!({ "unit": "roll", "note": "Dry", "fields": { "colour": "blue", "size": "A4" } })).unwrap();
        let late = row_written_in(&root, "dev-a", 1_260, "stamps", &both, "7", &RowMore::default()).unwrap();
        let since: serde_json::Map<String, serde_json::Value> = serde_json::from_value(serde_json::json!({ "note": "Very dry", "fields": { "size": "A3" } })).unwrap();
        row_written_in(&root, "dev-a", 1_270, "stamps", &since, "", &RowMore::default()).unwrap();
        assert!(!row_taken_back_in(&root, "dev-a", &late).unwrap(), "said: not all of it");
        assert_eq!((stamps().unit, stamps().note, stock("stamps")), ("sheet".to_string(), "Very dry".to_string(), Qty::ZERO));
        assert_eq!((stamps().fields.get("colour"), stamps().fields.get("size").and_then(toml::Value::as_str)), (None, Some("A3")));
        assert_eq!(fields_before(&serde_json::json!({ "size": "A5" }), &serde_json::json!({ "size": "A4", "colour": "red" })), serde_json::json!({ "size": "A5", "colour": "" }));
        let card = made_in(&root, "dev-a", 1_300, &serde_json::json!({ "name": "Tape", "category": ["Post"], "stock": 3.0 })).unwrap();
        assert_eq!((List::load(&root).unwrap().get(&card).map(|s| s.category.clone()), stock(&card)), (Some("Post".to_string()), Qty::parse("3").unwrap()), "its first count is a count");
        // Review 36 R36-8: the Undo of its making takes its first count back, then the supply out.
        take_in(&root, "dev-a", &card).unwrap();
        assert!(List::load(&root).unwrap().get(&card).is_none() && stock(&card) == Qty::ZERO, "made, then taken back: nothing left");
        // Counted since on this device: a history, so archived, its lines kept.
        let glue = made_in(&root, "dev-a", 1_400, &serde_json::json!({ "name": "Glue", "stock": 2.0 })).unwrap();
        supplies::record(&root, "dev-a", &[supplies::by_hand(&glue, Kind::Count, Qty::parse("1").unwrap(), 1_500)], &[]).unwrap();
        take_in(&root, "dev-a", &glue).unwrap();
        assert!(List::load(&root).unwrap().get(&glue).is_some_and(|s| s.archived), "a history: archived, never deleted");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A row that says a lot: its number and its date on what is there, or with the count that
    /// brings it; all of it back by one Undo; a date refused writes nothing of the row; a new
    /// row's lot made with its supply, and taken out with it; a domain given to the others that
    /// say none, and taken back from them too.
    #[test]
    fn a_row_writes_its_lot_and_its_undo_takes_all_of_it_back() {
        sioul_core::config::stand_ins_only();
        let root = std::env::temp_dir().join(format!("sioul-app-supplies-lots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let first = "[[supply]]\nid = \"balm\"\nname = \"Balm\"\n\n[[supply]]\nid = \"flour\"\nname = \"Flour\"\n\n[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\narea = \"work\"\n";
        std::fs::write(supplies::file_in(&root), first).unwrap();
        let text = || std::fs::read_to_string(supplies::file_in(&root)).unwrap();
        let fields = |v: serde_json::Value| -> serde_json::Map<String, serde_json::Value> { serde_json::from_value(v).unwrap() };
        let more = |mut v: serde_json::Value| RowMore::taken(&mut v).unwrap();
        let write = |now: i64, id: &str, f: serde_json::Value, count: &str, m: serde_json::Value| row_written_in(&root, "dev-a", now, id, &fields(f), count, &more(m));
        let held = |id: &str| {
            let latest = supplies::latest(&supplies::read_moves(&root, "dev-a").lines);
            supplies::lots_held(List::load(&root).unwrap().get(id).unwrap(), &supplies::lines_of(&latest, id)).into_iter().map(|l| (l.item.batch, l.item.expiry, l.quantity.text())).collect::<Vec<_>>()
        };
        let lot = serde_json::json!({ "lot": { "item": "", "batch": "B1", "expiry": "10/2026" } });
        assert!(write(100, "balm", serde_json::json!({ "unit": "pot" }), "3", serde_json::json!({ "lot": { "batch": "B1", "expiry": "31/02/2026" } })).is_err());
        assert!(write(100, "balm", serde_json::json!({ "unit": "pot" }), "", lot.clone()).is_err(), "nothing in stock, no count");
        assert_eq!(text(), first, "a row refused writes none of it");
        let done = write(100, "balm", serde_json::json!({ "unit": "pot" }), "3", lot.clone()).unwrap();
        assert_eq!(held("balm"), [("B1".to_string(), "2026-10-31".to_string(), "3".to_string())]);
        assert_eq!(days_written(&done), say("supplies-expires", &[("day", day_words("2026-10-31"))]), "the day it read, in words");
        assert_eq!(days_written(&serde_json::json!({ "lot": { "after": { "batch": "B1", "expiry": "" } } })), "");
        assert!(row_taken_back_in(&root, "dev-a", &done).unwrap());
        assert_eq!((text().trim_end(), held("balm").len()), (first.trim_end(), 0));
        // A new one: made with its lot, then out of the list whole.
        assert!(write(200, "", serde_json::json!({ "name": "Cream" }), "", lot.clone()).is_err());
        assert_eq!(List::load(&root).unwrap().supplies.len(), 3, "refused: no supply made");
        let made = write(200, "", serde_json::json!({ "name": "Cream", "area": "leisure" }), "2", lot).unwrap();
        assert_eq!(held("cream"), [("B1".to_string(), "2026-10-31".to_string(), "2".to_string())]);
        assert!(row_taken_back_in(&root, "dev-a", &made).unwrap());
        assert!(List::load(&root).unwrap().get("cream").is_none());
        // One domain for several: those that say none, never one that says its own.
        let areas = || List::load(&root).unwrap().supplies.into_iter().map(|s| s.area).collect::<Vec<_>>();
        let all = write(300, "balm", serde_json::json!({ "area": "leisure" }), "", serde_json::json!({ "also": ["flour", "stamps"] })).unwrap();
        assert_eq!(areas(), ["leisure", "leisure", "work"]);
        assert!(row_taken_back_in(&root, "dev-a", &all).unwrap());
        assert_eq!(areas(), ["", "", "work"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Data-loss brief 3: a repeating task's turn done in a batch writes what it
    /// uses, as one tick does (`turn_written_in`, what `batch::supplies_used`
    /// calls through `finished_turn`): one Used line of 2 « stamps » at the
    /// turn's stamp, the other task's nothing; the batch's Undo
    /// (`turn_taken_back_in`) says it again at 0, the stock as it was, and
    /// "Change…" forgets the turn. A source check that the batch's Done and
    /// its Undo call them.
    #[test]
    fn a_turn_done_in_a_batch_writes_its_use_and_its_undo_takes_it_back() {
        sioul_core::config::stand_ins_only();
        let root = std::env::temp_dir().join(format!("sioul-app-supplies-batch-turn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(supplies::file_in(&root), "[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\nunit = \"sheet\"\n").unwrap();
        supplies::record(&root, "dev-a", &[supplies::by_hand("stamps", Kind::Count, Qty::whole(10), 1_000)], &[]).unwrap();
        let stock = || supplies::stock_of(&supplies::lines_of(&supplies::latest(&supplies::read_moves(&root, "dev-a").lines), "stamps"));
        let used = |uid: &str| -> Vec<(i64, Qty)> { supplies::latest(&supplies::read_moves(&root, "dev-a").lines).into_values().filter(|m| m.task == uid && m.kind == Kind::Used).map(|m| (m.when(), m.quantity)).collect() };
        let weekly = Task { uid: "batch-water".into(), title: "Water the plants".into(), repeat: "weekly".into(), supplies: vec![Use::of("stamps", Qty::whole(2))], ..Task::default() };
        // Done in the batch: a repeating task comes back open, its next turn.
        let after = Task { status: Status::NeedsAction, ..weekly.clone() };
        let stocks = supplies::Stocks::default();
        let stamp = turn_written_in(&root, "dev-a", &weekly, &after, 2_000, &stocks).unwrap();
        assert_eq!(stamp, Some(2_000), "its turn written at the moment it was done");
        assert_eq!(used("batch-water"), vec![(2_000, Qty::whole(2))], "one Used line of 2 at the turn's stamp");
        assert_eq!(stock(), Qty::whole(8));
        assert_eq!(TURNS.lock().unwrap().get("batch-water"), Some(&2_000), "« Change… » knows the turn");
        // Another task of the batch, which uses nothing: nothing written.
        let other = Task { uid: "batch-other".into(), title: "Call the bank".into(), ..Task::default() };
        assert_eq!(turn_written_in(&root, "dev-a", &other, &Task { status: Status::Completed, ..other.clone() }, 2_000, &stocks).unwrap(), None);
        assert!(used("batch-other").is_empty());
        // The batch's Undo: the turn said again at 0, the stock as it was.
        turn_taken_back_in(&root, "dev-a", "batch-water", 2_000, 2_100).unwrap();
        assert_eq!(used("batch-water"), vec![(2_000, Qty::ZERO)]);
        assert_eq!(stock(), Qty::whole(10));
        assert!(!TURNS.lock().unwrap().contains_key("batch-water"), "« Change… » forgets it");
        // The batch's Done calls it for every task it changed, and its Undo takes the turns back.
        let batch = include_str!("batch.rs").split("#[cfg(test)]").next().unwrap();
        let run = batch.split("fn run(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(run.contains("supplies_used(&before.tasks, &changed)") && run.contains("Some(\"completed\")"), "{run}");
        let undo = run.split("mail::offer_back(").nth(1).unwrap();
        assert!(undo.contains("crate::supplies::turn_taken_back(uid, *stamp)"), "{undo}");
        assert!(batch.split("fn supplies_used(").nth(1).unwrap().contains("crate::supplies::finished_turn(was, after.as_ref())"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Review 101 R101-6: a task that does not repeat, done in a batch, has its Used line
    /// written under its COMPLETED time; the batch's Undo puts its file back with its old
    /// LAST-MODIFIED, so `settle` alone never takes that line back. Its Undo says it again at
    /// 0 under that stamp, and `settle` over the task as put back leaves it at 0.
    #[test]
    fn a_task_done_for_good_in_a_batch_gives_its_use_back_on_undo() {
        sioul_core::config::stand_ins_only();
        let root = std::env::temp_dir().join(format!("sioul-app-supplies-batch-once-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(supplies::file_in(&root), "[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\nunit = \"sheet\"\n").unwrap();
        supplies::record(&root, "dev-a", &[supplies::by_hand("stamps", Kind::Count, Qty::whole(10), 1_000)], &[]).unwrap();
        let stock = || supplies::stock_of(&supplies::lines_of(&supplies::latest(&supplies::read_moves(&root, "dev-a").lines), "stamps"));
        let used = || -> Vec<(i64, Qty)> { supplies::latest(&supplies::read_moves(&root, "dev-a").lines).into_values().filter(|m| m.task == "batch-letter" && m.kind == Kind::Used).map(|m| (m.when(), m.quantity)).collect() };
        let letter = Task { uid: "batch-letter".into(), title: "Send the letter".into(), supplies: vec![Use::of("stamps", Qty::whole(1))], modified: 1_500, ..Task::default() };
        // Done in the batch at 3_000: its Used line, under its COMPLETED time, as `settle_for` writes it.
        supplies::turn_used(&root, "dev-a", "batch-letter", 3_000, &[Use::of("stamps", Qty::whole(1))], 3_000).unwrap();
        assert_eq!((used(), stock()), (vec![(3_000, Qty::whole(1))], Qty::whole(9)));
        // The batch's Undo: the file back (open, its old LAST-MODIFIED), the line said again at 0.
        turn_taken_back_in(&root, "dev-a", "batch-letter", 3_000, 3_100).unwrap();
        assert_eq!((used(), stock()), (vec![(3_000, Qty::ZERO)], Qty::whole(10)));
        supplies::settle_with(&root, "dev-a", std::slice::from_ref(&letter), 3_200, &supplies::Stocks::default(), |_| false).unwrap();
        assert_eq!(used(), vec![(3_000, Qty::ZERO)], "settle over the task as put back leaves it at 0");
        assert!(!TURNS.lock().unwrap().contains_key("batch-letter"), "no « Change… » for a task done for good");
        // The batch records that stamp for such a task too, and its Undo takes every stamp back.
        let batch = include_str!("batch.rs").split("#[cfg(test)]").next().unwrap();
        let used_by_batch = batch.split("fn supplies_used(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(used_by_batch.contains("a.status == Status::Completed") && used_by_batch.contains("a.completed"), "{used_by_batch}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A new supply made from a code that holds an expiry or a batch (review 85 R85-1): its
    /// first count written once, as one lot with the code's expiry and batch, at its making;
    /// without a count, neither (as the old form's Save); a day that does not read refused
    /// before anything is made; the Undo of its making takes it out whole, its lot with it.
    #[test]
    fn a_supply_made_from_a_code_gets_its_lot_once() {
        sioul_core::config::stand_ins_only();
        let root = std::env::temp_dir().join(format!("sioul-app-supplies-made-lot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let stock = |id: &str| supplies::stock_of(&supplies::lines_of(&supplies::latest(&supplies::read_moves(&root, "dev-a").lines), id));
        let lines = |id: &str| supplies::read_moves(&root, "dev-a").lines.into_iter().filter(|l| l.supply == id).collect::<Vec<_>>();
        let made = made_in(&root, "dev-a", 1_000, &serde_json::json!({ "name": "Drops", "ean": "03400930000120", "stock": "1", "expiry": "2028-03-31", "batch": "AB12" })).unwrap();
        let drops = List::load(&root).unwrap().get(&made).cloned().unwrap();
        assert_eq!((stock(&made), lines(&made).len(), lines(&made)[0].kind), (Qty::parse("1").unwrap(), 1, Kind::Received), "counted once, as a lot");
        assert_eq!(drops.items.len(), 1);
        assert_eq!((drops.items[0].expiry.as_str(), drops.items[0].batch.as_str(), drops.items[0].id.as_str()), ("2028-03-31", "AB12", lines(&made)[0].item.as_str()), "the code's expiry and batch on that lot");
        let plain = made_in(&root, "dev-a", 1_100, &serde_json::json!({ "name": "Tape", "stock": 2, "expiry": "", "batch": " " })).unwrap();
        assert_eq!((lines(&plain).len(), lines(&plain)[0].kind, List::load(&root).unwrap().get(&plain).map(|s| s.items.len())), (1, Kind::Count, Some(0)), "no expiry, no batch: a count");
        let uncounted = made_in(&root, "dev-a", 1_200, &serde_json::json!({ "name": "Gauze", "batch": "L1" })).unwrap();
        assert!(lines(&uncounted).is_empty() && stock(&uncounted) == Qty::ZERO, "no count: no lot");
        assert!(made_in(&root, "dev-a", 1_300, &serde_json::json!({ "name": "Wrong", "stock": 1, "expiry": "31/03/2028" })).is_err());
        assert!(List::load(&root).unwrap().supplies.iter().all(|s| s.name != "Wrong"), "refused before anything is made");
        take_in(&root, "dev-a", &made).unwrap();
        assert!(List::load(&root).unwrap().get(&made).is_none() && lines(&made).is_empty(), "made, then taken back: nothing left, its lot neither");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The acts that write a supply refuse an empty id rather than make a new one (review 85 R85-6).
    #[test]
    fn a_supply_s_writing_acts_need_its_id() {
        let source = include_str!("supplies.rs");
        let act = source.split("\npub(crate) fn act(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let guard = act.find("\"received\" | \"count\" | \"lot\" | \"lot-count\" | \"save\" if id.trim().is_empty()").expect("the guard");
        assert!(act.find("\"received\" => ").is_some_and(|at| guard < at) && act.find("\"save\" => ").is_some_and(|at| guard < at), "before the acts it guards");
    }

    /// Delete on a supply's side card: one with a history is archived, never deleted, and comes
    /// back with Undo; one with none (made a moment ago) is taken out and put back whole.
    #[test]
    fn a_supply_with_a_history_is_archived_never_deleted() {
        sioul_core::config::stand_ins_only();
        let root = std::env::temp_dir().join(format!("sioul-app-supplies-put-away-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(supplies::file_in(&root), "[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\n\n[[supply]]\nid = \"tape\"\nname = \"Tape\"\n").unwrap();
        supplies::record(&root, "dev-a", &[supplies::by_hand("stamps", Kind::Count, Qty::parse("12").unwrap(), 100)], &[]).unwrap();
        let kept = put_away_in(&root, "dev-a", "stamps").unwrap();
        assert_eq!(kept["archived"], "stamps");
        assert!(List::load(&root).unwrap().get("stamps").is_some_and(|s| s.archived), "archived, still listed");
        assert_eq!(bring_back_in(&root, &kept).unwrap(), "stamps");
        // Review 34 R34-8: a supply with items of its own, or while a device's file does not read, may have a history: archived.
        std::fs::write(supplies::file_in(&root), "[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\n\n[[supply]]\nid = \"tape\"\nname = \"Tape\"\n\n[[supply]]\nid = \"glue\"\nname = \"Glue\"\n\n[[supply.item]]\nid = \"g1\"\nbatch = \"G-1\"\n").unwrap();
        assert_eq!(put_away_in(&root, "dev-a", "glue").unwrap()["archived"], "glue", "its items are a history");
        assert_eq!(bring_back_in(&root, &serde_json::json!({ "archived": "glue" })).unwrap(), "glue");
        assert!(List::load(&root).unwrap().get("stamps").is_some_and(|s| !s.archived));
        let kept = put_away_in(&root, "dev-a", "tape").unwrap();
        assert!(kept["raw"].is_string() && List::load(&root).unwrap().get("tape").is_none(), "no history: taken out");
        assert_eq!(bring_back_in(&root, &kept).unwrap(), "tape");
        assert!(List::load(&root).unwrap().get("tape").is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// « Pas encore comptés » (the inventory): a count dated today counts; a count of another
    /// day, or a use today, does not.
    #[test]
    fn a_recount_asks_its_full_boxes() {
        let supply = |per_pack: Option<i64>| supplies::Supply { per_pack: per_pack.map(Qty::whole), ..supplies::Supply::default() };
        assert_eq!(full_boxes(&supply(Some(30)), ""), Err(tr().text("supplies-count-boxes-empty", None)), "not typed is not none");
        assert_eq!(full_boxes(&supply(Some(30)), "0"), Ok(0));
        assert_eq!(full_boxes(&supply(Some(30)), "3"), Ok(3));
        assert_eq!(full_boxes(&supply(None), "3"), Err(tr().text("supplies-count-no-size", None)), "boxes of no size said");
        assert!(full_boxes(&supply(Some(30)), "-1").is_err());
        // The source: a box counted again by its row says the new stock in Health.
        let source = include_str!("supplies.rs");
        let counted = &source[source.find("pub(crate) fn item_counted(").unwrap()..];
        assert!(counted[..counted.find("\n}\n").unwrap()].contains("crate::health::stock_changed(qt, shared)"));
    }

    #[test]
    fn a_count_dated_today_is_counted_today() {
        let zone = jiff::tz::TimeZone::UTC;
        let today = jiff::civil::date(2026, 12, 23);
        let at = |d: jiff::civil::Date| d.at(10, 0, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let line = |kind: Kind, when: i64| supplies::Move { id: "m".into(), at: when, on: None, supply: "stamps".into(), kind, quantity: Qty::parse("3").unwrap(), task: String::new(), for_row: String::new(), item: String::new(), device: String::new(), ..Default::default() };
        let counted = line(Kind::Count, at(today));
        let yesterday = line(Kind::Count, at(jiff::civil::date(2026, 12, 22)));
        let used = line(Kind::Used, at(today));
        assert!(counted_on(&[&counted], today, &zone));
        assert!(!counted_on(&[&yesterday, &used], today, &zone));
    }

    /// A supply's card offers the current projects, and a closed or
    /// archived one only while a supply names it (12 December 2026).
    #[test]
    fn a_supply_s_card_offers_current_projects() {
        use sioul_core::projects::Project;
        let all = [
            Project { id: "garden".into(), title: "Garden".into(), ..Project::default() },
            Project { id: "move".into(), title: "Moving".into(), status: Some("closed".into()), ..Project::default() },
            Project { id: "thesis".into(), title: "Thesis".into(), status: Some("closed".into()), archived: true, ..Project::default() },
        ];
        let named = || all.iter().map(|p| (p.id.clone(), p.title.clone())).collect::<Vec<_>>();
        let ids = |choices: Vec<Choice>| choices.into_iter().map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(ids(offered(named(), &all, &[])), ["garden"]);
        let tape = Supply { id: "tape".into(), project: "thesis".into(), ..Supply::default() };
        assert_eq!(ids(offered(named(), &all, &[tape])), ["garden", "thesis"], "kept while a supply names it");
    }

    /// Regression, review-2 B1 (22 December 2026): ticking another
    /// person's task to resupply in a list they share asked « Combien en sont
    /// arrivés ? », and the answer brought what it bought into the stock of
    /// the person who ticked it as well as into its owner's. The question is
    /// asked only when what it brings is the person's own stock.
    #[test]
    fn how_many_came_in_is_asked_only_of_the_stock_s_owner() {
        let list = List::of_text("[[supply]]\nid = \"farine\"\nname = \"Farine\"\nunit = \"g\"\nbought_by = 1000\n").unwrap();
        let task = Task { resupply: "farine".into(), list_id: "dav/amour".into(), status: Status::Completed, completed: Some(1000), ..Task::default() };
        let owner = supplies::Stocks { own: vec!["alice@example.org".into()], shared_with_you: Default::default() };
        let sharee = supplies::Stocks { own: vec!["bob@example.org".into()], shared_with_you: ["dav/amour".to_string()].into_iter().collect() };
        assert_eq!(resupply_row(&task, &list, Some(&owner)).map(|r| r.id), Some("farine".to_string()));
        assert!(resupply_row(&task, &list, Some(&sharee)).is_none(), "never asked of the person the list is shared with");
        let named = Task { resupply_by: "bob@example.org".into(), ..task.clone() };
        assert!(resupply_row(&named, &list, Some(&sharee)).is_some(), "a task to resupply naming them is theirs");
        assert!(resupply_row(&task, &list, None).is_none(), "nor before whose stocks are known");
    }

    /// Regression, review-2 S9: the person who ticks another person's task in
    /// a list they share was told « 250 g de farine utilisés », though their
    /// stock did not move. The status line says only what moved theirs.
    #[test]
    fn the_status_line_says_only_what_moved_the_person_s_stock() {
        let task = Task { list_id: "dav/amour".into(), status: Status::Completed, ..Task::default() };
        let theirs = Use { by: "bob@example.org".into(), ..Use::of("sucre", Qty::whole(50)) };
        let used = vec![Use::of("farine", Qty::whole(250)), theirs.clone()];
        let owner = supplies::Stocks { own: vec!["alice@example.org".into()], shared_with_you: Default::default() };
        let sharee = supplies::Stocks { own: vec!["bob@example.org".into()], shared_with_you: ["dav/amour".to_string()].into_iter().collect() };
        assert_eq!(moved_here(&task, &used, true, Some(&owner)), vec![Use::of("farine", Qty::whole(250))]);
        assert_eq!(moved_here(&task, &used, true, Some(&sharee)), vec![theirs]);
        assert!(moved_here(&task, &used, true, None).is_empty());
        assert_eq!(moved_here(&task, &used, false, None), used, "a turn's movements, the person's own");
    }

    /// Each code is said in words before anything is filled (the person's word of 5
    /// December 2026): a plain EAN as a number only, with Look it up; a
    /// medicine's code by its expiry and batch, read from its content when
    /// the reader could not write its human form; a web address by its host.
    #[test]
    fn each_code_is_said_in_words_and_waits() {
        let codes = serde_json::json!([
            { "text": "3760123456784", "format": "EAN-13", "gs1": false },
            { "text": "010340093000012017280331<GS>10AB12<GS>21012345678901234567890123", "raw": "010340093000012017280331\u{1d}10AB12\u{1d}21012345678901234567890123", "symbology": "]d2", "format": "DataMatrix", "gs1": true },
            { "text": "https://example.org/our-envelopes?ref=1", "format": "QRCode", "gs1": false },
            { "text": "2012345000018", "format": "EAN-13", "gs1": false },
        ]);
        let said: Vec<serde_json::Value> = serde_json::from_str(&codes_said(&codes.to_string())).unwrap();
        assert_eq!(said[0]["line"].as_str(), Some(say("supplies-said-product", &[("format", "EAN-13".into()), ("number", "3 760 123 456 784".into())]).as_str()));
        assert_eq!(said[0]["can_look_up"].as_bool(), Some(true), "a plain EAN: Look it up offered");
        let medicine = say("supplies-said-medicine", &[("what", format!("{}, {}", say("supplies-expires", &[("day", day_words("2028-03-31"))]), say("supplies-item-batch", &[("batch", "AB12".into())])))]);
        assert_eq!(said[1]["line"].as_str(), Some(medicine.as_str()));
        assert_eq!(said[1]["can_look_up"].as_bool(), Some(false), "a medicine's code: its expiry, no lookup");
        assert_eq!(said[2]["line"].as_str(), Some(say("supplies-said-link", &[("format", "QRCode".into()), ("host", "example.org".into())]).as_str()));
        assert_eq!(said[3]["line"].as_str(), Some(say("supplies-said-shop", &[("format", "EAN-13".into()), ("number", "2 012 345 000 018".into())]).as_str()));
        // What it fills, from the content alone: the expiry and the batch.
        let read: serde_json::Value = serde_json::from_str(&code_read("", &serde_json::json!([codes[1]]).to_string())).unwrap();
        assert_eq!((read["reading"]["expiry"].as_str(), read["reading"]["batch"].as_str()), (Some("2028-03-31"), Some("AB12")), "{read}");
        assert_eq!(in_threes("96385074"), "96 385 074");
    }

    /// The acts that write nothing, as the forms' thread answers them (`act` → `read_act`): a code
    /// read from the Stocks page gives what it says, `id` "" (no card reads a supply again for it);
    /// « Comparer » gives its address with the EAN; an act not known is refused in words; what an
    /// act is asked with reads a number as its digits and an object missing as "{}".
    #[test]
    fn a_supply_s_acts_that_write_nothing_answer_what_they_give() {
        sioul_core::config::stand_ins_only();
        let code = serde_json::json!({ "id": "", "codes": [{ "text": "010340093000012017280331<GS>10AB12", "raw": "010340093000012017280331\u{1d}10AB12", "symbology": "]d2", "format": "DataMatrix", "gs1": true }] });
        let (id, problem, given) = read_act("code-read", &code);
        assert_eq!((id.as_str(), problem.as_str()), ("", ""));
        assert_eq!((given["read"]["reading"]["expiry"].as_str(), given["read"]["reading"]["batch"].as_str()), (Some("2028-03-31"), Some("AB12")), "{given}");
        let (_, _, nothing) = read_act("code-read", &serde_json::json!({ "id": "" }));
        assert_eq!(nothing["read"]["nothing"].as_bool(), Some(true), "no codes: nothing read, said so");
        let (_, problem, compared) = read_act("compare", &serde_json::json!({ "ean": "4006381333931" }));
        assert!(problem.is_empty() && compared["address"].as_str().is_some_and(|a| a.contains("4006381333931")), "{compared}");
        let (id, problem, _) = read_act("burn", &serde_json::json!({ "id": "stamps" }));
        assert!(id.is_empty() && !problem.is_empty(), "an act not known is refused in words");
        assert_eq!(asked_text(&serde_json::json!({ "quantity": 12 }), "quantity"), "12");
        assert_eq!(asked_text(&serde_json::json!({}), "quantity"), "");
        assert_eq!(asked_object(&serde_json::json!({ "known": null }), "known"), "{}");
        assert_eq!(asked_object(&serde_json::json!({ "known": { "batch": "L1" } }), "known"), r#"{"batch":"L1"}"#);
    }
}
