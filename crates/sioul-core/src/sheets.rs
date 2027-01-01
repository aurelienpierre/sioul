// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Each type's side card, as a table (the side cards' design of 23 December
//! 2026, §2.2): the one field asked to make a thing, what a new one is given,
//! its pills in their order, the lines of « + Détail », the blocks of its
//! body, and the editor each field opens. The window's one card for every
//! type (`ThingCard.qml`) draws what the table says; no type's card is
//! written by hand.
//!
//! Every field agents write (`fields::writable`) has its place here, or a
//! reason it is not on the card (`Sheet::apart`): a field added to a type's
//! form fails the tests until the card shows it. The words are message ids
//! of both catalogues.
//!
//! A place is one of four: the field asked as the card opens (`Asked`, the
//! title); a pill, always shown (`Pill`); a detail, behind « + Détail » until
//! it has a value, then a pill (`Detail`); a block of the body, behind « +
//! Détail » until it has a value, then under its heading (`Block`).

use serde::Serialize;
use serde_json::{Value, json};

/// Where a field is on its card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Place {
    /// The one field asked to make a thing: its title on the card.
    Asked,
    /// A pill, shown from the first second (faint while nothing is said).
    Pill,
    /// Behind « + Détail » until it has a value; a pill from then on.
    Detail,
    /// Behind « + Détail » until it has a value; a block of the body from then on.
    Block,
}

/// What opens to change a field (§2.2, the ten editors, and a tick for a yes or no).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Editor {
    /// One line of words.
    Line,
    /// A number.
    Number,
    /// An amount of money, typed with its minus for money out; in the currency the record's key
    /// `Spot::from` names holds (ISO 4217: a movement's `currency`, what was paid's
    /// `gross_currency`, a project's rate its client's), euros when it names none.
    Amount,
    /// A day, the calendar.
    Day,
    /// One choice among a list (`Spot::from` names the list).
    Choice,
    /// Several choices, boxes to tick (`Spot::from` names the list).
    Choices,
    /// The domain: work, admin, household, leisure, joined by +.
    Area,
    /// Categories, those in use offered as they are typed.
    Category,
    /// A file, the system's chooser.
    File,
    /// A text, written in place in the body.
    Text,
    /// Lines (addresses and numbers, steps), « Ajouter » at the end; labelled when `Spot::from`
    /// names a list of labels: each line then an entry {label, value, …} (a contact's e-mail).
    Lines,
    /// Yes or no, a box to tick; `Spot::from` is the value written when ticked ("" for true).
    Flag,
    /// One postal address, an object of its parts (`Spot::parts`), each part a line of its own
    /// in its editor, folded on one line on the card: a client's billing address, its delivery.
    /// Every other key of the object is kept as it is.
    Address,
    /// Postal addresses, a list of entries of their parts (`Spot::parts`), each labelled from
    /// the list `Spot::from` names, or with words typed: a person's places, a contact's postal
    /// addresses. Every other key of an entry (its id, its order) is kept as it is.
    Places,
    /// Identifiers, a list of {kind, value, printed} (`invoice::Identifier`): the kind chosen
    /// from the list `Spot::from` names, the value typed, printed on invoices or not.
    Ids,
    /// The fields a person made for every thing of the type (a supply's own fields).
    Own,
    /// A signature as a picture (a person's: `persons::Person::signature`), drawn on the screen
    /// or taken from a scan or a photo, its paper made transparent; a data URL, "" for none
    /// (card-unity step 13d). Never an electronic signature in the legal sense.
    Signature,
}

/// One field's place on a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Spot {
    /// The field as the type's record names it (`fields::table`); a part of a field is
    /// `field.part` (a client's billing address); a value the record does not keep, but
    /// that making the thing writes (a supply's first count), is named by itself.
    pub field: &'static str,
    pub place: Place,
    pub editor: Editor,
    /// Its name on the card: a message id of both catalogues.
    pub word: &'static str,
    /// The list a choice is made from (`Editor::Choice`, `Choices`), or a flag's value when
    /// ticked, or the record's key holding an amount's currency (`Editor::Amount`), or, for a
    /// new thing's file, the asked field it stands in for (`Sheet::stand_in`: a file's
    /// bookmark, made from its file with no address).
    pub from: &'static str,
    /// Offered on a new thing only (a project's switch for agents, a supply's first count).
    pub only_new: bool,
    /// The parts of a structured entry, in their order (`Address`, `Places`, `Ids`), each a key
    /// of the entry: `ADDRESS_PARTS`, `PLACE_PARTS`, `ADDRESS_TEXT`, `ID_PARTS`; none for any
    /// other editor (card-unity step 13b).
    pub parts: &'static [&'static str],
}

/// An address as an invoice holds one (`invoice::Address`): the street on its lines, the
/// postcode, the city, the country (a client's billing address, its delivery).
pub const ADDRESS_PARTS: &[&str] = &["lines", "postcode", "city", "country"];
/// A person's place (`persons::Place`): its own name first (an office, a school), then its
/// address, with the state or region where its country's addresses carry one.
pub const PLACE_PARTS: &[&str] = &["name", "lines", "postcode", "city", "state", "country"];
/// A contact's postal address as its card is read (`contacts::Labeled`, vCard's ADR on its
/// lines): one text of several lines, written back as it is while it is not changed.
pub const ADDRESS_TEXT: &[&str] = &["value"];
/// An identifier (`invoice::Identifier`): its kind, its value, printed on invoices or not.
pub const ID_PARTS: &[&str] = &["kind", "value", "printed"];
/// Every part a structured entry may have, as its editor knows them.
pub const PARTS: &[&str] = &["name", "lines", "postcode", "city", "state", "country", "value", "kind", "printed"];
/// A day's `Spot::from` when a day and a month alone may be said, the year left out: a
/// contact's birthday (« --05-12 », as vCard allows; the owner's decision of 25 December 2026).
pub const YEAR_OPTIONAL: &str = "year-optional";
/// An amount's `Spot::from`: the record's key holding its currency (a movement's amount, a
/// project's rate, as its invoices bill it).
pub const CURRENCY: &str = "currency";
/// What was paid's `Spot::from`: the currency it was paid in, the movement's own when the
/// payer paid in it.
pub const GROSS_CURRENCY: &str = "gross_currency";

const fn spot(field: &'static str, place: Place, editor: Editor, word: &'static str, from: &'static str, only_new: bool) -> Spot {
    Spot { field, place, editor, word, from, only_new, parts: &[] }
}

const fn asked(field: &'static str, word: &'static str) -> Spot {
    spot(field, Place::Asked, Editor::Line, word, "", false)
}

const fn pill(field: &'static str, editor: Editor, word: &'static str, from: &'static str) -> Spot {
    spot(field, Place::Pill, editor, word, from, false)
}

const fn detail(field: &'static str, editor: Editor, word: &'static str, from: &'static str) -> Spot {
    spot(field, Place::Detail, editor, word, from, false)
}

const fn block(field: &'static str, editor: Editor, word: &'static str) -> Spot {
    spot(field, Place::Block, editor, word, "", false)
}

/// Labelled lines as a block: each line an entry {label, value, …}, its label chosen from the
/// list `labels` names (card-unity step 13a), every other key of the entry kept as it is.
const fn labelled(field: &'static str, word: &'static str, labels: &'static str) -> Spot {
    spot(field, Place::Block, Editor::Lines, word, labels, false)
}

/// One postal address in `parts`, as a block (a client's billing address).
const fn address(field: &'static str, word: &'static str, parts: &'static [&'static str]) -> Spot {
    Spot { field, place: Place::Block, editor: Editor::Address, word, from: "", only_new: false, parts }
}

/// Postal addresses in `parts` as a block, each labelled from the list `labels` names.
const fn places(field: &'static str, word: &'static str, labels: &'static str, parts: &'static [&'static str]) -> Spot {
    Spot { field, place: Place::Block, editor: Editor::Places, word, from: labels, only_new: false, parts }
}

/// Identifiers as a block, their kinds from the list `kinds` names.
const fn ids(field: &'static str, word: &'static str, kinds: &'static str) -> Spot {
    Spot { field, place: Place::Block, editor: Editor::Ids, word, from: kinds, only_new: false, parts: ID_PARTS }
}

/// A day whose year may be left out, behind « + Détail » (a contact's birthday).
const fn yearless_day(field: &'static str, word: &'static str) -> Spot {
    spot(field, Place::Detail, Editor::Day, word, YEAR_OPTIONAL, false)
}

impl Spot {
    /// A day and a month alone may be said, the year left out (« --05-12 »).
    pub fn year_optional(&self) -> bool {
        self.editor == Editor::Day && self.from == YEAR_OPTIONAL
    }

    /// A flag's value when ticked: true for "", false for "false", else the words its sheet
    /// names ("project", "org"); null for any other editor.
    pub fn on(&self) -> Value {
        match (self.editor, self.from) {
            (Editor::Flag, "") => Value::Bool(true),
            (Editor::Flag, "false") => Value::Bool(false),
            (Editor::Flag, word) => json!(word),
            _ => Value::Null,
        }
    }

    /// A flag's value when not ticked: the other boolean for a boolean (unticking « Gardé
    /// des agents d'IA » opens the thing, whatever the profile's default; review 31 R31-3),
    /// "" for words; null for any other editor.
    pub fn off(&self) -> Value {
        match self.on() {
            Value::Bool(on) => Value::Bool(!on),
            Value::String(_) => json!(""),
            _ => Value::Null,
        }
    }
}

/// One type's card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Sheet {
    /// The type, as `fields::TYPES` names it.
    pub kind: &'static str,
    /// « Nouveau projet »: the bar of a new one.
    pub new_word: &'static str,
    /// Its fields' places, in the card's order.
    pub spots: &'static [Spot],
    /// What a new one is given before anything is typed: (field, its value as JSON).
    pub presets: &'static [(&'static str, &'static str)],
    /// Its own blocks, kept as parts of their own (a supply's lots, a bookmark's captures).
    pub blocks: &'static [&'static str],
    /// The fields agents write that the card does not show, each with why.
    pub apart: &'static [(&'static str, &'static str)],
    /// The fields a new one's line gives as it is typed (side cards §2.3: a movement's
    /// « Boulangerie −12,40 hier » gives its amount and its day; `things::line_read`).
    pub reads: &'static [&'static str],
    /// The value it cannot be made without, besides its title (a movement's amount): at
    /// Enter, when neither the card nor the line gives it, its editor opens instead.
    pub needs: &'static str,
}

use Editor::{Amount, Area, Category, Choice, Choices, Day, File, Flag, Lines, Line, Number, Own, Signature, Text};

const PROJECT: Sheet = Sheet {
    kind: "project",
    new_word: "thing-new-project",
    spots: &[
        asked("title", "project-field-title"),
        pill("area", Area, "project-field-area", ""),
        detail("outcome", Line, "project-field-outcome", ""),
        detail("record", Line, "project-field-record", ""),
        detail("status", Choice, "project-field-status", "project-status"),
        detail("waiting_for", Line, "project-field-waiting-for", ""),
        detail("look_again", Day, "project-field-look-again", ""),
        detail("kind", Flag, "thing-project-for-client", "project"),
        detail("client", Line, "project-field-client", ""),
        // In its client's currency, as its invoices bill it (the record's `currency`, read only).
        detail("rate", Amount, "project-field-rate", CURRENCY),
        detail("budget", Choice, "project-field-budget", "budgets"),
        spot("ai", Place::Detail, Flag, "thing-project-kept-from-agents", "false", true),
    ],
    // Its domain from the hour, as a new task's (`things` sets it); open; for no client.
    presets: &[("status", "\"\""), ("kind", "\"\"")],
    blocks: &[],
    apart: &[
        ("created", "Stamped by Sioul when the project is made."),
        ("changed", "Stamped by Sioul at each change."),
        ("helper", "Who helps is said in « Hand over… », in its page's menu."),
        ("dossier_parts", "What the helper's page holds is ticked in « Hand over… »."),
        ("files", "Its files are gathered on its page (« Sa page »)."),
        ("routes", "The mail that belongs to it is set on its page (« Sa page »)."),
        ("models", "Its models of task are set on its page (« Sa page »)."),
    ],
    reads: &[],
    needs: "",
};

const PAPER: Sheet = Sheet {
    kind: "paper",
    new_word: "thing-new-paper",
    spots: &[
        asked("title", "papers-title"),
        pill("kind", Choice, "papers-kind", "paper-kinds"),
        // Whom it is for, by person (several allowed): their ties written by the paper's writer.
        pill("holder", Choices, "papers-for", "holders"),
        pill("file", File, "papers-file", ""),
        pill("until", Day, "papers-until", ""),
        detail("issued", Day, "papers-issued", ""),
        detail("tags", Category, "papers-tags", "paper-tags"),
        block("notes", Text, "papers-notes"),
    ],
    presets: &[("kind", "\"other\"")],
    blocks: &[],
    apart: &[("renewal", "Written by « Planifier le renouvellement », the paper's own act, which makes its task.")],
    reads: &[],
    needs: "",
};

const BUDGET: Sheet = Sheet {
    kind: "budget",
    new_word: "thing-new-budget",
    spots: &[
        asked("title", "budget-field-title"),
        pill("area", Area, "budget-field-area", ""),
        pill("period", Choice, "budget-field-period", "budget-periods"),
        detail("target", Amount, "budget-field-target", ""),
        detail("since", Day, "thing-budget-since", ""),
        detail("starts_with", Choice, "budget-starts", "presets-in"),
        detail("set_aside", Number, "budget-set-aside", ""),
        detail("declare", Choice, "budget-declare", "budget-declare"),
        detail("person", Choice, "budget-field-for", "persons"),
    ],
    presets: &[("period", "\"month\""), ("area", "\"admin\"")],
    blocks: &[],
    apart: &[("links", "Its ties are made by « Lier à… » and shown by « Liens », as every thing's.")],
    reads: &[],
    needs: "",
};

const CONTRACT: Sheet = Sheet {
    kind: "contract",
    new_word: "thing-new-contract",
    spots: &[
        asked("title", "papers-title"),
        pill("kind", Choice, "papers-kind", "contract-kinds"),
        pill("party", Line, "contracts-party", ""),
        pill("renews", Day, "contracts-renews", ""),
        detail("every", Choice, "thing-contract-every", "contract-every"),
        detail("reference", Line, "contracts-reference", ""),
        detail("preset", Choice, "contracts-preset", "presets"),
        detail("notice_days", Number, "contracts-notice", ""),
        block("cancel", Text, "contracts-cancel"),
        block("covers", Text, "contracts-covers"),
        detail("started", Day, "contracts-started", ""),
        detail("paper", Choice, "thing-contract-paper", "papers"),
        detail("ended", Day, "contracts-ended", ""),
        block("notes", Text, "papers-notes"),
    ],
    presets: &[],
    blocks: &[],
    apart: &[],
    reads: &[],
    needs: "",
};

const TIME: Sheet = Sheet {
    kind: "time",
    new_word: "thing-new-time",
    spots: &[
        asked("note", "time-field-note"),
        pill("project", Choice, "time-field-project", "projects"),
        pill("start", Day, "time-field-day", ""),
        pill("minutes", Number, "time-field-length", ""),
        detail("task", Choice, "time-field-task", "tasks"),
        detail("unbilled", Flag, "time-field-unbilled", ""),
        detail("done", Flag, "thing-time-done", ""),
        block("did", Text, "thing-time-did"),
    ],
    presets: &[],
    blocks: &[],
    apart: &[],
    reads: &[],
    needs: "",
};

const SUPPLY: Sheet = Sheet {
    kind: "supply",
    new_word: "thing-new-supply",
    spots: &[
        asked("name", "supplies-field-name"),
        pill("category", Category, "supplies-field-category", "supply-categories"),
        pill("area", Area, "supplies-field-for", ""),
        // A new one's first count: afterwards worked out from its movements (« Recompter… »).
        spot("stock", Place::Pill, Number, "thing-supply-stock", "", true),
        // That first count's lot, what a code read on the Stocks page said of it: written with
        // the count when the supply is made, once (review 85 R85-1); afterwards the lot's own.
        spot("expiry", Place::Detail, Day, "supplies-item-expiry", "", true),
        spot("batch", Place::Detail, Line, "supplies-item-batch-label", "", true),
        pill("low_at", Number, "supplies-field-low-at", ""),
        detail("packaging", Line, "supplies-field-packaging", ""),
        // How many a full box holds: what « Reçu… » proposes, and a medicine's boxes are counted by.
        detail("per_pack", Number, "supplies-field-per-pack", ""),
        detail("unit", Line, "supplies-field-unit", ""),
        detail("place", Line, "supplies-field-place", ""),
        // How many months it keeps once opened, « 24M » on the box: its lots' usual.
        detail("keeps_months", Number, "supplies-field-keeps", ""),
        detail("ean", Line, "supplies-field-ean", ""),
        detail("buy", Amount, "supplies-field-buy-before-vat", ""),
        detail("buy_vat", Amount, "supplies-field-buy-vat", ""),
        detail("sell", Amount, "supplies-field-sell", ""),
        detail("bought_by", Number, "supplies-field-bought-by", ""),
        detail("reference", Line, "supplies-field-reference", ""),
        detail("sku", Line, "supplies-field-sku", ""),
        detail("link", Line, "supplies-field-link", ""),
        detail("project", Choice, "thing-supply-project", "projects"),
        block("note", Text, "supplies-field-note"),
        spot("fields", Place::Detail, Own, "thing-supply-own", "", false),
    ],
    presets: &[],
    blocks: &["supply-lots", "supply-planned", "supply-history"],
    apart: &[
        ("items", "Its lots are their own block (« Lots »): each lot's dates and order are changed there."),
        ("archived", "« Archiver » on its bar puts it away; « Désarchiver » brings it back."),
        ("picture", "Its picture comes with « Chercher » on its code, never typed."),
        ("ean_also", "Its other codes are added by reading a box (« Lire une boîte »), never typed."),
        ("medicine", "The medicine it follows is chosen on its own line of the card (« Médicament suivi »), for a supply of the health list alone."),
        ("per_take", "What a take uses has its own line of the card (« Par prise »), for a supply of the health list alone."),
    ],
    reads: &[],
    needs: "",
};

const CONTACT: Sheet = Sheet {
    kind: "contact",
    new_word: "thing-new-contact",
    spots: &[
        asked("name", "contact-name"),
        pill("book", Choice, "contact-book", "books"),
        pill("categories", Category, "contact-categories", "contact-categories"),
        labelled("emails", "contact-emails", "contact-labels"),
        labelled("phones", "contact-phones", "contact-labels"),
        places("addresses", "contact-address", "contact-labels", ADDRESS_TEXT),
        detail("org", Line, "contact-org", ""),
        detail("title", Line, "contact-title", ""),
        detail("kind", Flag, "thing-contact-org", "org"),
        yearless_day("birthday", "contact-birthday"),
        block("urls", Lines, "contact-web"),
        block("notes", Text, "contact-notes"),
    ],
    presets: &[],
    blocks: &["contact-availability"],
    apart: &[
        ("parts", "The name's parts follow the name as typed; another program's are kept."),
        ("busy_urls", "Its agendas are its own block (« Disponibilités »)."),
        ("calendar_urls", "Its agendas are its own block (« Disponibilités »)."),
        ("geo", "Its place on the map is found from its address."),
        ("hours", "An office's hours are their own block (« Horaires »), read from their source."),
    ],
    // A new one's line gives its e-mail addresses and numbers (side cards §2.3).
    reads: &["emails", "phones"],
    needs: "",
};

const MOVEMENT: Sheet = Sheet {
    kind: "movement",
    new_word: "thing-new-movement",
    spots: &[
        asked("who", "budget-add-label"),
        pill("amount", Amount, "budget-add-amount", CURRENCY),
        pill("day", Day, "budget-add-date", ""),
        pill("account", Choice, "movement-form-account", "accounts"),
        pill("budgets", Choice, "budget-add-budget", "budgets"),
        // A new one only: each month or year, it is made a recurring payment of its budget.
        spot("every", Place::Detail, Choice, "thing-movement-every", "movement-every", true),
        // Of a recurring payment alone: by itself, by hand (a reminder before), or an estimate.
        spot("paying", Place::Detail, Choice, "thing-movement-paying", "movement-paying", true),
        detail("state", Flag, "movement-form-planned", "planned"),
        // In the currency it was paid in (review 55–56 R56-1).
        detail("gross", Amount, "movement-form-paid", GROSS_CURRENCY),
        detail("fees", Lines, "movement-form-fees", ""),
        detail("paid_on", Day, "movement-form-paid-on", ""),
        block("note", Text, "movement-form-note"),
    ],
    presets: &[],
    blocks: &[],
    apart: &[],
    reads: &["amount", "day"],
    needs: "amount",
};

const BOOKMARK: Sheet = Sheet {
    kind: "bookmark",
    new_word: "thing-new-bookmark",
    spots: &[
        // Its address, given once: another address is another bookmark.
        spot("address", Place::Asked, Line, "thing-bookmark-address", "", true),
        // Or a file, chosen once in its place: a file's bookmark, its file kept in the store
        // (the Bookmarks page's « Ajouter un fichier » opens its chooser first).
        spot("file", Place::Detail, File, "thing-bookmark-file", "address", true),
        pill("folder", Choice, "bookmarks-field-folder", "folders"),
        pill("categories", Category, "bookmarks-field-categories", "bookmark-categories"),
        detail("title", Line, "bookmarks-field-title", ""),
        block("note", Text, "bookmarks-card-note"),
        // A new one's page captured once made, unless unticked (its view, the capture bar): no
        // field of the bookmark, the window's act after it is made (card-unity step 12).
        spot("capture", Place::Detail, Flag, "bookmarks-capture-now", "", true),
    ],
    presets: &[("capture", "true")],
    // Its page or its file, and its captures: the window's own part (`BookmarkBlock.qml`).
    blocks: &["bookmark-captures"],
    apart: &[("links", "Its ties are made by « Lier à… » and shown by « Liens », as every thing's.")],
    reads: &[],
    needs: "",
};

const CLIENT: Sheet = Sheet {
    kind: "client",
    new_word: "thing-new-client",
    spots: &[
        asked("name", "thing-client-name"),
        pill("billing.kind", Choice, "thing-client-kind", "client-kinds"),
        pill("cards", Choice, "thing-client-card", "contacts"),
        address("billing.address", "thing-client-billing-address", ADDRESS_PARTS),
        address("billing.delivery", "clients-delivery", ADDRESS_PARTS),
        ids("billing.ids", "clients-ids", "client-id-kinds"),
        detail("billing.name", Line, "clients-name", ""),
        detail("billing.language", Line, "thing-client-language", ""),
        detail("billing.currency", Line, "invoices-currency", ""),
        detail("billing.terms_days", Number, "invoices-terms-days", ""),
        detail("billing.end_of_month", Flag, "invoices-end-of-month", ""),
        detail("billing.email", Line, "clients-email", ""),
        detail("billing.order", Line, "invoices-order", ""),
        detail("agreed", Day, "thing-client-agreed", ""),
    ],
    presets: &[],
    blocks: &[],
    apart: &[
        ("archived", "« Archiver » on its bar puts it away; « Désarchiver » brings it back."),
        ("declined", "« Pas un client » on its bar takes it out of every list."),
    ],
    reads: &[],
    needs: "",
};

const SITE: Sheet = Sheet {
    kind: "site",
    new_word: "thing-new-site",
    spots: &[
        // Its name; a new one's is read first as a word that finds a known site, or an https
        // address (`sites::made_from`, card-unity step 12).
        asked("name", "thing-site-asked"),
        pill("url", Line, "site-field-url", ""),
        pill("kind", Choice, "site-field-kind", "site-kinds"),
        pill("area", Area, "site-filter-for", ""),
        detail("categories", Category, "site-field-categories", "site-categories"),
        // Whom you open it for: a tie kept on this device (`LocalLinks`), not a field of its file.
        detail("person", Choice, "site-field-for", "site-persons"),
        detail("announced_by", Lines, "thing-site-announced-by", ""),
        detail("realtime", Flag, "thing-site-realtime", ""),
        detail("muted", Flag, "site-mute", ""),
        detail("background", Flag, "site-background", ""),
        detail("microphone", Flag, "site-microphone", ""),
        detail("camera", Flag, "site-camera", ""),
        detail("screen", Flag, "site-screen", ""),
        detail("clipboard", Flag, "site-clipboard", ""),
        detail("discard", Flag, "site-discard", ""),
    ],
    // What it is for as its type goes (a secure mailbox your admin), or as a known site says.
    presets: &[],
    blocks: &[],
    apart: &[],
    reads: &[],
    needs: "",
};

const PERSON: Sheet = Sheet {
    kind: "person",
    new_word: "thing-new-person",
    spots: &[
        asked("name", "thing-person-name"),
        pill("relation", Choice, "person-relation", "person-relations"),
        detail("full_name", Line, "person-full-name", ""),
        detail("usual_name", Line, "person-usual-name", ""),
        detail("born", Day, "person-born", ""),
        detail("lives_with", Flag, "person-lives-with-label", ""),
        labelled("phones", "contact-phones", "person-phone-labels"),
        labelled("emails", "contact-emails", "person-email-labels"),
        places("places", "person-section-places", "person-place-labels", PLACE_PARTS),
        detail("cards", Choice, "thing-person-card", "contacts"),
        detail("of", Choices, "person-of", "children"),
        detail("since", Day, "thing-person-since", ""),
        detail("until", Day, "thing-person-until", ""),
        block("signature", Signature, "person-section-signature"),
    ],
    presets: &[],
    blocks: &[],
    apart: &[],
    reads: &[],
    needs: "",
};

const ROUTINE: Sheet = Sheet {
    kind: "routine",
    new_word: "thing-new-routine",
    spots: &[asked("title", "routines-title"), block("step", Lines, "routines-steps"), detail("auto", Flag, "thing-routine-auto", "")],
    presets: &[],
    blocks: &[],
    apart: &[],
    reads: &[],
    needs: "",
};

/// The thirteen types on the one card, in « Nouveau »'s order.
pub const SHEETS: &[Sheet] = &[PROJECT, SUPPLY, CONTACT, PAPER, BUDGET, MOVEMENT, CONTRACT, BOOKMARK, CLIENT, SITE, TIME, PERSON, ROUTINE];

/// The words every card says, whatever its type.
pub const CARD_WORDS: &[&str] = &["thing-add-detail", "thing-all-details", "thing-yes", "thing-no", "thing-none", "thing-add-line", "thing-made", "thing-changed", "thing-not-made-empty"];

/// The card of `kind`; None for a type that keeps its own (a task, an event, a message…).
pub fn sheet(kind: &str) -> Option<&'static Sheet> {
    SHEETS.iter().find(|s| s.kind == kind)
}

impl Sheet {
    /// The field asked to make one: its title.
    pub fn asked(&self) -> &'static Spot {
        self.spots.iter().find(|s| s.place == Place::Asked).unwrap_or(&self.spots[0])
    }

    /// What a new thing may be made from in place of its asked field: a file chosen on a new
    /// card (a file's bookmark, which has no address). None for most types.
    pub fn stand_in(&self) -> Option<&'static Spot> {
        let asked = self.asked().field;
        self.spots.iter().find(|s| s.only_new && s.editor == Editor::File && s.from == asked)
    }

    /// Its place for `field`, by the field or one of its parts (`billing` for `billing.kind`).
    pub fn places(&self, field: &str) -> bool {
        self.spots.iter().any(|s| s.field == field || s.field.split('.').next() == Some(field))
    }

    /// Every message id the card of this type says.
    pub fn words(&self) -> Vec<&'static str> {
        std::iter::once(self.new_word).chain(self.spots.iter().map(|s| s.word)).collect()
    }

    /// What a new one is given, as one object of its fields.
    pub fn preset(&self) -> serde_json::Map<String, Value> {
        self.presets.iter().filter_map(|(field, value)| serde_json::from_str::<Value>(value).ok().map(|v| (field.to_string(), v))).collect()
    }

    /// The card's table as the window reads it, its words in `tr`'s language:
    /// {kind, new, spots: [{field, place, editor, word, from, only_new, on, off, parts}], presets, blocks, reads, needs}.
    /// A new thing's card (`making`) keeps the spots offered on a new one only.
    pub fn view(&self, tr: &crate::i18n::Translator, making: bool) -> Value {
        let spots: Vec<Value> = self
            .spots
            .iter()
            .filter(|s| making || !s.only_new)
            .map(|s| json!({ "field": s.field, "place": s.place, "editor": s.editor, "word": tr.text(s.word, None), "from": s.from, "only_new": s.only_new, "on": s.on(), "off": s.off(), "parts": s.parts }))
            .collect();
        json!({ "kind": self.kind, "new": tr.text(self.new_word, None), "spots": spots, "presets": Value::Object(self.preset()), "blocks": self.blocks, "reads": self.reads, "needs": self.needs })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every field agents write has its place on its type's card, or a reason it is not there
    /// (side cards §2.2: "offer all fields of the data object", the owner's wish of 22 December 2026).
    #[test]
    fn every_writable_field_has_its_place_or_a_reason() {
        for sheet in SHEETS {
            let writable = crate::fields::writable(sheet.kind);
            assert!(!writable.is_empty(), "{}: a type with a table of fields", sheet.kind);
            for field in &writable {
                let apart = sheet.apart.iter().any(|(f, why)| f == field && !why.trim().is_empty());
                assert!(sheet.places(field) || apart, "{}: “{field}” is written by agents and has no place on the card", sheet.kind);
            }
        }
    }

    /// No place names a field the type does not have (a renamed field leaves no stale spot),
    /// but a value making a thing writes (a supply's first count, a bookmark's address, how a payment that repeats is paid).
    #[test]
    fn every_spot_names_a_field_of_its_type() {
        for sheet in SHEETS {
            let readable = crate::fields::readable(sheet.kind);
            let form = crate::fields::form_fields(sheet.kind);
            for spot in sheet.spots {
                let field = spot.field.split('.').next().unwrap_or_default();
                let made_with = spot.only_new && (field == "stock" || field == "expiry" || field == "batch" || field == "address" || field == "every" || field == "capture" || field == "paying");
                assert!(readable.iter().any(|f| f == field) || form.iter().any(|f| f == field) || made_with, "{}: “{}” is no field of the type", sheet.kind, spot.field);
            }
            for (field, _) in sheet.apart {
                assert!(!sheet.places(field), "{}: “{field}” is both on the card and apart", sheet.kind);
            }
        }
    }

    /// One field asked to make each type, and one only; every type of the design moved, once.
    #[test]
    fn one_field_asked_and_thirteen_types() {
        let kinds: Vec<&str> = SHEETS.iter().map(|s| s.kind).collect();
        assert_eq!(kinds.len(), 13);
        for kind in ["project", "supply", "contact", "paper", "budget", "movement", "contract", "bookmark", "client", "site", "time", "person", "routine"] {
            assert_eq!(kinds.iter().filter(|k| **k == kind).count(), 1, "{kind}");
            assert!(crate::fields::TYPES.contains(&kind), "{kind}");
        }
        for sheet in SHEETS {
            assert_eq!(sheet.spots.iter().filter(|s| s.place == Place::Asked).count(), 1, "{}", sheet.kind);
            let mut seen = std::collections::BTreeSet::new();
            for spot in sheet.spots {
                assert!(seen.insert(spot.field), "{}: “{}” placed twice", sheet.kind, spot.field);
            }
        }
        assert!(sheet("task").is_none() && sheet("event").is_none(), "a task and an event keep their own cards");
    }

    /// A file's bookmark is made from its file in place of its address (the Bookmarks page's
    /// « Ajouter un fichier » on the new card, decided 26 December 2026): its spot on a new card only, a
    /// file chosen, standing in for the address; no other type has one.
    #[test]
    fn a_bookmark_s_file_stands_in_for_its_address() {
        let bookmark = sheet("bookmark").unwrap();
        let file = bookmark.stand_in().expect("a bookmark's file");
        assert_eq!((file.field, file.editor, file.place, file.only_new, file.from), ("file", Editor::File, Place::Detail, true, "address"));
        let tr = crate::i18n::Translator::new("en");
        let spots = |making: bool| bookmark.view(&tr, making)["spots"].as_array().unwrap().iter().map(|s| s["field"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert!(spots(true).contains(&"file".to_string()), "on a new bookmark's card");
        assert!(!spots(false).contains(&"file".to_string()), "never on a bookmark's card: another file is another bookmark");
        for other in SHEETS.iter().filter(|s| s.kind != "bookmark") {
            assert!(other.stand_in().is_none(), "{}: no stand-in", other.kind);
        }
    }

    /// Every word a card says is in English and in French.
    #[test]
    fn every_word_is_in_both_languages() {
        let (en, fr) = (crate::i18n::Translator::new("en"), crate::i18n::Translator::new("fr"));
        let words = SHEETS.iter().flat_map(|s| s.words()).chain(CARD_WORDS.iter().copied());
        for word in words {
            assert!(en.own(word).is_some(), "“{word}” is missing in English");
            assert!(fr.own(word).is_some(), "“{word}” is missing in French");
        }
    }

    /// A new project is for no client unless said (the owner's rule of 3 December 2026), and
    /// open; nothing else of its nature is preset. A choice names its list, a flag its value.
    #[test]
    fn presets_say_no_client_and_lists_are_named() {
        let project = sheet("project").unwrap().preset();
        assert_eq!(project.get("kind"), Some(&json!("")), "no client unless said");
        assert_eq!(project.get("status"), Some(&json!("")), "open");
        for sheet in SHEETS {
            for (field, value) in sheet.presets {
                assert!(serde_json::from_str::<Value>(value).is_ok(), "{}: {field}'s preset is JSON", sheet.kind);
                assert!(sheet.places(field), "{}: {field} is preset and has no place", sheet.kind);
            }
            for spot in sheet.spots.iter().filter(|s| matches!(s.editor, Choice | Choices | Editor::Places | Editor::Ids)) {
                assert!(!spot.from.is_empty(), "{}: “{}” names its list", sheet.kind, spot.field);
            }
        }
        let ai = sheet("project").unwrap().spots.iter().find(|s| s.field == "ai").unwrap();
        assert!(ai.only_new, "« Gardé des agents d'IA » on a new project only; afterwards Settings ▸ Agents IA");
    }

    /// The window's table: a new card has the spots for a new one; a thing's card not.
    #[test]
    fn the_view_keeps_the_new_ones_spots_for_a_new_card() {
        let tr = crate::i18n::Translator::new("en");
        let supply = sheet("supply").unwrap();
        let shown = |view: &Value| view["spots"].as_array().unwrap().iter().map(|s| s["field"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert!(shown(&supply.view(&tr, true)).contains(&"stock".to_string()));
        assert!(!shown(&supply.view(&tr, false)).contains(&"stock".to_string()));
        // The first count's lot, a code's expiry and batch, on a new one alone (review 85 R85-1).
        for field in ["expiry", "batch"] {
            assert!(shown(&supply.view(&tr, true)).contains(&field.to_string()) && !shown(&supply.view(&tr, false)).contains(&field.to_string()), "{field}");
        }
        let view = supply.view(&tr, false);
        assert_eq!(view["kind"], "supply");
        assert_eq!(view["spots"][0]["place"], "asked");
        assert_eq!(view["spots"][0]["editor"], "line");
        assert!(view["blocks"].as_array().unwrap().iter().any(|b| b == "supply-lots"));
        let project = sheet("project").unwrap().view(&tr, true);
        let flag = |field: &str| project["spots"].as_array().unwrap().iter().find(|s| s["field"] == field).cloned().unwrap();
        assert_eq!((flag("kind")["on"].clone(), flag("kind")["off"].clone()), (json!("project"), json!("")));
        assert_eq!((flag("ai")["on"].clone(), flag("ai")["off"].clone()), (json!(false), json!(true)), "unticked: open to agents, whatever the profile says");
        assert_eq!(flag("title")["on"], Value::Null);
    }

    /// A contact's e-mails and numbers, and a person's, are labelled lines: each names the list
    /// of what it is for (card-unity step 13a; a person's own words, step 13b); a contact's
    /// postal addresses are labelled places of one text each, its lines as its card reads them
    /// (step 13b). No other type's lines name a list, so their lines stay words.
    #[test]
    fn a_contact_s_addresses_and_numbers_are_labelled_lines() {
        let contact = sheet("contact").unwrap();
        for field in ["emails", "phones"] {
            let spot = contact.spots.iter().find(|s| s.field == field).unwrap();
            assert_eq!((spot.editor, spot.place, spot.from), (Lines, Place::Block, "contact-labels"), "{field}");
        }
        let addresses = contact.spots.iter().find(|s| s.field == "addresses").unwrap();
        assert_eq!((addresses.editor, addresses.place, addresses.from, addresses.parts), (Editor::Places, Place::Block, "contact-labels", ADDRESS_TEXT));
        assert_eq!(contact.spots.iter().find(|s| s.field == "urls").unwrap().from, "", "a web address has no label");
        let person = sheet("person").unwrap();
        for (field, labels) in [("phones", "person-phone-labels"), ("emails", "person-email-labels")] {
            let spot = person.spots.iter().find(|s| s.field == field).unwrap();
            assert_eq!((spot.editor, spot.from), (Lines, labels), "{field}");
        }
        for sheet in SHEETS.iter().filter(|s| s.kind != "contact" && s.kind != "person") {
            for spot in sheet.spots.iter().filter(|s| s.editor == Lines) {
                assert_eq!(spot.from, "", "{}: “{}”", sheet.kind, spot.field);
            }
        }
    }

    /// Structured entries name their parts (card-unity step 13b): a person's places with their
    /// name and state, a client's billing address and delivery as an invoice holds one, its
    /// identifiers with their kind and « printed »; a contact's birthday may leave out its year,
    /// and no other day may. Only these editors have parts, each one their editor knows.
    #[test]
    fn structured_entries_name_their_parts() {
        let at = |kind: &str, field: &str| *sheet(kind).unwrap().spots.iter().find(|s| s.field == field).unwrap();
        let places = at("person", "places");
        assert_eq!((places.editor, places.from, places.parts), (Editor::Places, "person-place-labels", PLACE_PARTS));
        for field in ["billing.address", "billing.delivery"] {
            let address = at("client", field);
            assert_eq!((address.editor, address.from, address.parts, address.place), (Editor::Address, "", ADDRESS_PARTS, Place::Block), "{field}");
        }
        let ids = at("client", "billing.ids");
        assert_eq!((ids.editor, ids.from, ids.parts), (Editor::Ids, "client-id-kinds", ID_PARTS));
        let birthday = at("contact", "birthday");
        assert!(birthday.year_optional() && birthday.editor == Day && birthday.from == YEAR_OPTIONAL);
        assert!(!at("person", "born").year_optional(), "a person's birth is a whole date");
        for sheet in SHEETS {
            for spot in sheet.spots {
                let structured = matches!(spot.editor, Editor::Address | Editor::Places | Editor::Ids);
                assert_eq!(!spot.parts.is_empty(), structured, "{}: “{}”", sheet.kind, spot.field);
                assert!(spot.parts.iter().all(|p| PARTS.contains(p)), "{}: “{}”", sheet.kind, spot.field);
                assert!(!spot.year_optional() || (sheet.kind, spot.field) == ("contact", "birthday"), "{}: “{}”", sheet.kind, spot.field);
            }
        }
        let view = sheet("client").unwrap().view(&crate::i18n::Translator::new("fr"), false);
        let spot = |field: &str| view["spots"].as_array().unwrap().iter().find(|s| s["field"] == field).cloned().unwrap();
        assert_eq!((spot("billing.address")["editor"].clone(), spot("billing.address")["parts"].clone()), (json!("address"), json!(ADDRESS_PARTS)));
        assert_eq!((spot("billing.ids")["editor"].clone(), spot("billing.ids")["parts"].clone()), (json!("ids"), json!(ID_PARTS)));
        assert_eq!(spot("name")["parts"], json!([]));
    }

    /// Every amount names the record's key holding its currency, or none (euros): a movement's
    /// amount and what was paid, a project's rate (review 55–56 R56-1).
    #[test]
    fn an_amount_names_its_currency() {
        let at = |kind: &str, field: &str| sheet(kind).unwrap().spots.iter().find(|s| s.field == field).unwrap().from;
        assert_eq!((at("movement", "amount"), at("movement", "gross"), at("project", "rate")), (CURRENCY, GROSS_CURRENCY, CURRENCY));
        for sheet in SHEETS {
            for spot in sheet.spots.iter().filter(|s| s.editor == Amount) {
                assert!(["", CURRENCY, GROSS_CURRENCY].contains(&spot.from), "{}: “{}”", sheet.kind, spot.field);
            }
        }
    }

    /// A movement's line gives its amount and its day, and it is never made without an amount
    /// (card-unity step 11): what it reads and needs are fields of its card; a contact's line
    /// gives its addresses and numbers (step 13e); no other type reads its line.
    #[test]
    fn a_movement_reads_its_line_and_needs_its_amount() {
        let movement = sheet("movement").unwrap();
        assert_eq!((movement.reads, movement.needs), (&["amount", "day"][..], "amount"));
        assert_eq!(sheet("contact").unwrap().reads, &["emails", "phones"][..]);
        assert!(SHEETS.iter().all(|s| s.reads.is_empty() || ["movement", "contact"].contains(&s.kind)));
        for sheet in SHEETS {
            for field in sheet.reads.iter().chain(std::iter::once(&sheet.needs).filter(|n| !n.is_empty())) {
                assert!(sheet.spots.iter().any(|s| s.field == *field && s.place != Place::Asked), "{}: “{field}” has its pill", sheet.kind);
            }
        }
        let view = movement.view(&crate::i18n::Translator::new("fr"), true);
        assert_eq!((view["reads"].clone(), view["needs"].clone()), (json!(["amount", "day"]), json!("amount")));
        let every = view["spots"].as_array().unwrap().iter().find(|s| s["field"] == "every").cloned().unwrap();
        assert_eq!((every["only_new"].clone(), every["from"].clone()), (json!(true), json!("movement-every")), "« Se répète » on a new one only");
        let paying = view["spots"].as_array().unwrap().iter().find(|s| s["field"] == "paying").cloned().unwrap();
        assert_eq!((paying["only_new"].clone(), paying["from"].clone()), (json!(true), json!("movement-paying")), "how a recurring payment is paid, on a new one only");
        assert!(!movement.view(&crate::i18n::Translator::new("fr"), false)["spots"].as_array().unwrap().iter().any(|s| s["field"] == "every"));
    }
}
