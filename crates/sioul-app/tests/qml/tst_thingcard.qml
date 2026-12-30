// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The one side card of every type moved to it (ThingCard.qml, the side
// cards' design of 23 December 2026), in its host (CardHost.qml), on a
// stand-in for Sioul that answers as `things::card` and `things::new_card`
// do: a new project opens where you are, the caret in its name, its domain
// preset, no client; what is set before its name is held and made with it at
// Enter, once, with its held ties; closed with nothing typed, nothing is
// made; « + Détail » lists what it lacks, « Tous les détails » first, which
// shows every field at once; a project's field changed is one order of that
// field, shown at once; pills are reached by Tab; nothing is wider than the
// card at a phone's 412 points in French. Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "cardunity.js" as CardUnity

Item {
    id: root

    readonly property var theme: testTheme
    property bool compact: false
    property var opened: []
    property var thingShown: null

    function openThing(item, fromCard) { root.opened.push(item) }
    function openProject(id) { root.opened.push({ kind: "project-page", id: id }) }
    function openPage(kind, id) { root.opened.push({ kind: kind + "-page", id: id }) }
    function openSite(id) { root.opened.push({ kind: "site-open", id: id }) }
    function openBookmark(id, captureNow) { root.opened.push({ kind: "bookmark-view", id: id, capture: captureNow }) }
    function linkFrom(source) {}
    function openChain(source) {}

    width: 100
    height: 100

    ApplicationWindow {
        id: win

        width: 520
        height: 800
        visible: true
        color: testTheme.background
    }

    Theme {
        id: testTheme
    }

    // The project's table as `sheets::Sheet::view` gives it (sheets.rs), its words French.
    function spots(making) {
        const w = mock.text
        const all = [
            { field: "title", place: "asked", editor: "line", word: w("project-field-title"), from: "", only_new: false, on: null, off: null },
            { field: "area", place: "pill", editor: "area", word: w("project-field-area"), from: "", only_new: false, on: null, off: null },
            { field: "outcome", place: "detail", editor: "line", word: w("project-field-outcome"), from: "", only_new: false, on: null, off: null },
            { field: "record", place: "detail", editor: "line", word: w("project-field-record"), from: "", only_new: false, on: null, off: null },
            { field: "status", place: "detail", editor: "choice", word: w("project-field-status"), from: "project-status", only_new: false, on: null, off: null },
            { field: "waiting_for", place: "detail", editor: "line", word: w("project-field-waiting-for"), from: "", only_new: false, on: null, off: null },
            { field: "look_again", place: "detail", editor: "day", word: w("project-field-look-again"), from: "", only_new: false, on: null, off: null },
            { field: "kind", place: "detail", editor: "flag", word: w("thing-project-for-client"), from: "project", only_new: false, on: "project", off: "" },
            { field: "client", place: "detail", editor: "line", word: w("project-field-client"), from: "", only_new: false, on: null, off: null },
            { field: "rate", place: "detail", editor: "amount", word: w("project-field-rate"), from: "", only_new: false, on: null, off: null },
            { field: "budget", place: "detail", editor: "choice", word: w("project-field-budget"), from: "budgets", only_new: false, on: null, off: null },
            { field: "ai", place: "detail", editor: "flag", word: w("thing-project-kept-from-agents"), from: "false", only_new: true, on: false, off: true }
        ]
        return all.filter(s => making || !s.only_new)
    }

    // Structured entries' table (sheets.rs PERSON, CLIENT and CONTACT, card-unity step 13b),
    // on a stand-in card: a person's places and phones, a client's billing address, delivery
    // and identifiers, a contact's birthday whose year may be left out.
    function structuredRecord() {
        return {
            title: "Lou",
            places: [{ id: "p1", label: "home", name: "", lines: ["1 rue de l'Exemple", "Bâtiment B"], postcode: "75011", city: "Paris", state: "", country: "FR", order: 0, later: { kept: true } }],
            // A second entry with no value, in parts (review 55–56 R56-6): never taken for an empty one.
            phones: [{ id: "t1", label: "mobile", value: "01 23 45 67 89", order: 0 }, { id: "t2", label: "work", lines: ["Standard"], city: "Lyon", order: 1 }],
            billing: {
                kind: "business",
                address: { lines: ["12 Example Street"], postcode: "10001", city: "New York", country: "US", newer: 1 },
                delivery: { lines: [], postcode: "", city: "Lyon", country: "" },
                ids: [{ kind: "siren", value: "904 123 452", printed: false }, { kind: "duns", value: "X1", printed: true }]
            },
            birthday: "1984-05-12",
            // A text held with a no-break space, as another program may write one (review 57 R57-1).
            note: "Porte\u00a0B, code 12"
        }
    }
    function structuredSpots() {
        const w = mock.text
        return [
            { field: "title", place: "asked", editor: "line", word: w("routines-title"), from: "", parts: [] },
            { field: "places", place: "block", editor: "places", word: w("person-section-places"), from: "person-place-labels", parts: ["name", "lines", "postcode", "city", "state", "country"] },
            { field: "phones", place: "block", editor: "lines", word: w("contact-phones"), from: "person-phone-labels", parts: [] },
            { field: "billing.address", place: "block", editor: "address", word: w("thing-client-billing-address"), from: "", parts: ["lines", "postcode", "city", "country"] },
            { field: "billing.delivery", place: "block", editor: "address", word: w("clients-delivery"), from: "", parts: ["lines", "postcode", "city", "country"] },
            { field: "billing.ids", place: "block", editor: "ids", word: w("clients-ids"), from: "client-id-kinds", parts: ["kind", "value", "printed"] },
            { field: "birthday", place: "detail", editor: "day", word: w("contact-birthday"), from: "year-optional", parts: [] },
            { field: "note", place: "block", editor: "text", word: w("project-field-outcome"), from: "", parts: [] }
        ].map(s => Object.assign({ only_new: false, on: null, off: null }, s))
    }
    function structuredShown() {
        const r = mock.structured
        const said = v => v === null || v === undefined || (Array.isArray(v) && v.length === 0) ? "" : "…"
        return { title: r.title, places: said(r.places), phones: said(r.phones), "billing.address": said(r.billing.address), "billing.delivery": said(r.billing.delivery), "billing.ids": said(r.billing.ids), birthday: r.birthday || "", note: r.note || "" }
    }
    function structuredOptions() {
        const w = mock.text
        const labels = (kind, ids) => [{ value: "", word: "—" }].concat(ids.map(l => ({ value: l, word: w("person-label-" + kind + "-" + l) })))
        return {
            "person-place-labels": labels("place", ["home", "work", "school", "other"]),
            "person-phone-labels": labels("phone", ["mobile", "home", "work", "other"]),
            "client-id-kinds": [{ value: "siren", word: "SIREN" }, { value: "siret", word: "SIRET" }, { value: "vat", word: w("invoices-id-vat") }, { value: "other", word: w("invoices-id-other") }]
        }
    }

    // A client's table (sheets.rs CLIENT, card-unity step 13c), its words French, and a client as
    // `clientcard::read` gives it: a public body, its delivery, an identifier left unprinted and
    // one of a kind no list names (moved from the profile form's test, tst_invoices.qml).
    function clientSpots() {
        const w = mock.text
        const one = (field, place, editor, word, from, parts) => ({ field: field, place: place, editor: editor, word: w(word), from: from || "", only_new: false, on: editor === "flag" ? true : null, off: editor === "flag" ? false : null, parts: parts || [] })
        const address = ["lines", "postcode", "city", "country"]
        return [
            one("name", "asked", "line", "thing-client-name"),
            one("billing.kind", "pill", "choice", "thing-client-kind", "client-kinds"),
            one("cards", "pill", "choice", "thing-client-card", "contacts"),
            one("billing.address", "block", "address", "thing-client-billing-address", "", address),
            one("billing.delivery", "block", "address", "clients-delivery", "", address),
            one("billing.ids", "block", "ids", "clients-ids", "client-id-kinds", ["kind", "value", "printed"]),
            one("billing.name", "detail", "line", "clients-name"),
            one("billing.language", "detail", "line", "thing-client-language"),
            one("billing.currency", "detail", "line", "invoices-currency"),
            one("billing.terms_days", "detail", "number", "invoices-terms-days"),
            one("billing.end_of_month", "detail", "flag", "invoices-end-of-month"),
            one("billing.email", "detail", "line", "clients-email"),
            one("billing.order", "detail", "line", "invoices-order"),
            one("agreed", "detail", "day", "thing-client-agreed")
        ]
    }
    function clientRecord() {
        return { name: "Fernhill Library", cards: "fernhill", agreed: "", billing: { kind: "public", name: "Fernhill Library", address: { lines: ["2 Rue de l’Exemple"], postcode: "69006", city: "Lyon", country: "FR" }, delivery: { lines: ["Entrepôt"], postcode: "69007", city: "Lyon", country: "" }, ids: [{ kind: "siret", value: "732 829 320 00017", printed: false }, { kind: "ridet", value: "1234567", printed: true }], language: "fr", currency: "", terms_days: 45, end_of_month: false, email: "billing@example.org", order: "" } }
    }
    function clientAnswer(id) {
        const r = mock.clients[id]
        const w = mock.text
        const shown = { name: r.name, "billing.kind": w("invoices-client-kind-" + r.billing.kind), cards: "Fernhill", "billing.address": "2 Rue de l’Exemple, 69006 Lyon, France", "billing.delivery": "Entrepôt, 69007 Lyon", "billing.ids": "SIRET 732 829 320 00017, ridet 1234567", "billing.name": r.billing.name, "billing.language": r.billing.language, "billing.currency": "", "billing.terms_days": String(r.billing.terms_days), "billing.end_of_month": "", "billing.email": r.billing.email, "billing.order": "", agreed: "" }
        const options = { "client-kinds": ["business", "consumer", "public"].map(k => ({ value: k, word: w("invoices-client-kind-" + k) })), contacts: [{ value: "", word: "—" }, { value: "fernhill", word: "Fernhill" }], "client-id-kinds": [{ value: "siren", word: "SIREN" }, { value: "siret", word: "SIRET" }, { value: "vat", word: w("invoices-id-vat") }, { value: "other", word: w("invoices-id-other") }] }
        return JSON.stringify({ kind: "client", id: id, uri: "sioul:client/" + id, title: r.name, sheet: { kind: "client", "new": w("thing-new-client"), spots: root.clientSpots(), presets: {}, blocks: [] }, shown: shown, record: r, options: options, making: false })
    }

    // A supply's table (sheets.rs, SUPPLY), its words French.
    function supplySpots(making) {
        const w = mock.text
        const all = [
            { field: "name", place: "asked", editor: "line", word: w("supplies-field-name"), from: "", only_new: false },
            { field: "category", place: "pill", editor: "category", word: w("supplies-field-category"), from: "supply-categories", only_new: false },
            { field: "area", place: "pill", editor: "area", word: w("supplies-field-for"), from: "", only_new: false },
            { field: "stock", place: "pill", editor: "number", word: w("thing-supply-stock"), from: "", only_new: true },
            { field: "expiry", place: "detail", editor: "day", word: w("supplies-item-expiry"), from: "", only_new: true },
            { field: "batch", place: "detail", editor: "line", word: w("supplies-item-batch-label"), from: "", only_new: true },
            { field: "low_at", place: "pill", editor: "number", word: w("supplies-field-low-at"), from: "", only_new: false },
            { field: "packaging", place: "detail", editor: "line", word: w("supplies-field-packaging"), from: "", only_new: false },
            { field: "unit", place: "detail", editor: "line", word: w("supplies-field-unit"), from: "", only_new: false },
            { field: "ean", place: "detail", editor: "line", word: w("supplies-field-ean"), from: "", only_new: false },
            { field: "buy", place: "detail", editor: "amount", word: w("supplies-field-buy-before-vat"), from: "", only_new: false },
            { field: "buy_vat", place: "detail", editor: "amount", word: w("supplies-field-buy-vat"), from: "", only_new: false },
            { field: "sell", place: "detail", editor: "amount", word: w("supplies-field-sell"), from: "", only_new: false },
            { field: "bought_by", place: "detail", editor: "number", word: w("supplies-field-bought-by"), from: "", only_new: false },
            { field: "reference", place: "detail", editor: "line", word: w("supplies-field-reference"), from: "", only_new: false },
            { field: "sku", place: "detail", editor: "line", word: w("supplies-field-sku"), from: "", only_new: false },
            { field: "link", place: "detail", editor: "line", word: w("supplies-field-link"), from: "", only_new: false },
            { field: "project", place: "detail", editor: "choice", word: w("thing-supply-project"), from: "projects", only_new: false },
            { field: "note", place: "block", editor: "text", word: w("supplies-field-note"), from: "", only_new: false },
            { field: "fields", place: "detail", editor: "own", word: w("thing-supply-own"), from: "", only_new: false }
        ]
        return all.filter(s => making || !s.only_new).map(s => Object.assign({ on: null, off: null }, s))
    }

    // A movement's table (sheets.rs, MOVEMENT), its words French: its line gives its amount and
    // its day, and it is never made without an amount (card-unity step 11).
    function movementSpots(making) {
        const w = mock.text
        const all = [
            { field: "who", place: "asked", editor: "line", word: w("budget-add-label"), from: "", only_new: false },
            { field: "amount", place: "pill", editor: "amount", word: w("budget-add-amount"), from: "", only_new: false },
            { field: "day", place: "pill", editor: "day", word: w("budget-add-date"), from: "", only_new: false },
            { field: "account", place: "pill", editor: "choice", word: w("movement-form-account"), from: "accounts", only_new: false },
            { field: "budgets", place: "pill", editor: "choice", word: w("budget-add-budget"), from: "budgets", only_new: false },
            { field: "every", place: "detail", editor: "choice", word: w("thing-movement-every"), from: "movement-every", only_new: true },
            { field: "state", place: "detail", editor: "flag", word: w("movement-form-planned"), from: "planned", only_new: false, on: "planned", off: "" },
            { field: "gross", place: "detail", editor: "amount", word: w("movement-form-paid"), from: "", only_new: false },
            { field: "fees", place: "detail", editor: "lines", word: w("movement-form-fees"), from: "", only_new: false },
            { field: "paid_on", place: "detail", editor: "day", word: w("movement-form-paid-on"), from: "", only_new: false },
            { field: "note", place: "block", editor: "text", word: w("movement-form-note"), from: "", only_new: false }
        ]
        return all.filter(s => making || !s.only_new).map(s => Object.assign({ on: null, off: null }, s))
    }
    function movementSheet(making) {
        return { kind: "movement", "new": mock.text("thing-new-movement"), spots: root.movementSpots(making), presets: {}, blocks: [], reads: ["amount", "day"], needs: "amount" }
    }
    function movementOptions() {
        return { accounts: [{ value: "", word: mock.text("movement-form-account-budget") }, { value: "main", word: "Compte courant" }], budgets: [{ value: "home", word: "Maison" }], "movement-every": [{ value: "", word: mock.text("budget-add-once") }, { value: "month", word: mock.text("thing-movement-every-month") }] }
    }

    // A site's table (sheets.rs, SITE), its words French: its name asked, which a new one reads
    // as a known site's word or an https address (card-unity step 12).
    function siteSpots() {
        const w = mock.text
        return [
            { field: "name", place: "asked", editor: "line", word: w("thing-site-asked"), from: "" },
            { field: "url", place: "pill", editor: "line", word: w("site-field-url"), from: "" },
            { field: "kind", place: "pill", editor: "choice", word: w("site-field-kind"), from: "site-kinds" },
            { field: "area", place: "pill", editor: "area", word: w("site-filter-for"), from: "" },
            { field: "categories", place: "detail", editor: "category", word: w("site-field-categories"), from: "site-categories" },
            { field: "person", place: "detail", editor: "choice", word: w("site-field-for"), from: "site-persons" },
            { field: "announced_by", place: "detail", editor: "lines", word: w("thing-site-announced-by"), from: "" },
            { field: "realtime", place: "detail", editor: "flag", word: w("thing-site-realtime"), from: "", on: true, off: false },
            { field: "muted", place: "detail", editor: "flag", word: w("site-mute"), from: "", on: true, off: false }
        ].map(s => Object.assign({ only_new: false, on: null, off: null }, s))
    }
    // A bookmark's table (sheets.rs, BOOKMARK), its words French: its address asked of a new one
    // only, which then goes by its title; « La capturer maintenant » ticked on a new one.
    function bookmarkSpots(making) {
        const w = mock.text
        const all = [
            { field: "address", place: "asked", editor: "line", word: w("thing-bookmark-address"), from: "", only_new: true },
            { field: "file", place: "detail", editor: "file", word: w("thing-bookmark-file"), from: "address", only_new: true },
            { field: "folder", place: "pill", editor: "choice", word: w("bookmarks-field-folder"), from: "folders", only_new: false },
            { field: "categories", place: "pill", editor: "category", word: w("bookmarks-field-categories"), from: "bookmark-categories", only_new: false },
            { field: "title", place: "detail", editor: "line", word: w("bookmarks-field-title"), from: "", only_new: false },
            { field: "note", place: "block", editor: "text", word: w("bookmarks-card-note"), from: "", only_new: false },
            { field: "capture", place: "detail", editor: "flag", word: w("bookmarks-capture-now"), from: "", only_new: true, on: true, off: false }
        ]
        return all.filter(s => making || !s.only_new).map(s => Object.assign({ on: null, off: null }, s))
    }
    function bookmarkSheet(making) {
        return { kind: "bookmark", "new": mock.text("thing-new-bookmark"), spots: root.bookmarkSpots(making), presets: { capture: true }, blocks: ["bookmark-captures"], reads: [], needs: "" }
    }
    function siteSheet() {
        return { kind: "site", "new": mock.text("thing-new-site"), spots: root.siteSpots(), presets: {}, blocks: [], reads: [], needs: "" }
    }

    function options() {
        return {
            "areas": ["work", "admin", "household", "personal"].map(a => ({ value: a, word: mock.text("area-" + a) })),
            "project-status": [{ value: "", word: mock.text("project-status-open") }, { value: "waiting", word: mock.text("project-status-waiting") }],
            "budgets": [{ value: "b1", word: "Atelier" }]
        }
    }

    QtObject {
        id: mock

        property var words: ({})
        property string status: ""
        property var asked: []
        property var changes: []
        property var makes: []
        property string makeProblem: ""
        property var removed: []
        // The projects as Sioul keeps them.
        property var projects: ({})
        property var routines: ({ "morning": { title: "Matin", step: ["10 min Étirements"], auto: false } })
        // Labelled lines as a contact's card holds them: a label of two words, a key of its own.
        property var labelled: ({ title: "Ada", emails: [{ label: "work,pref", value: "ada@example.org", kept: 1 }, { label: "home", value: "bea@example.org" }] })
        // Structured entries (card-unity step 13b) as a person and a client hold them: a place in
        // parts with its id, its order and a key of a later version; a billing address and a
        // delivery; identifiers, one not printed, one of a kind no list names; a numbered phone.
        property var structured: root.structuredRecord()
        // A bank's line (`ledger::card_record`): its amount, day, account and state are the bank's.
        property var movements: ({
            "bank:main/X1": { who: "Boulangerie", amount: -12.4, day: "2026-12-24", account: "main", budgets: "home", state: "", gross: null, fees: [], paid_on: "", note: "", fixed: ["amount", "day", "account", "state"], says: "" },
            // Paid in dollars, its bank's net in euros (review 55–56 R56-1): what was paid kept as read, with its own why.
            "bank:main/X2": { who: "Client A", amount: 44.12, currency: "EUR", day: "2026-12-20", account: "main", budgets: "home", state: "", gross: 50, gross_currency: "USD", fees: [], paid_on: "", note: "", fixed: ["amount", "day", "account", "state", "gross"], says_of: { gross: "Ce qui a été payé est en USD, tel qu’il a été lu\u202f: il reste ainsi." }, shown: { who: "Client A", amount: "44,12\u00a0€", day: "20 déc.", account: "Compte courant", budgets: "Maison", state: "", gross: "50,00\u00a0$ US", fees: "", paid_on: "", note: "" } }
        })
        property var bookmarks: ({ "b1": { address: "https://library.example.org/hours", file: "", title: "Horaires de la bibliothèque", folder: "Ville", categories: ["Bibliothèque"], note: "", captures: [], file_text: "" } })
        property var sites: ({ "bank": { name: "Ma banque", url: "https://bank.example.org", kind: "mailbox", area: "admin", categories: [], person: "", announced_by: ["example.org"], realtime: false, muted: false } })
        property var clients: ({ "c1": root.clientRecord() })
        property var supplies: ({ "s1": { name: "Timbres", category: ["Poste"], area: "work", low_at: 10, packaging: "", unit: "", ean: "", buy: null, buy_vat: null, sell: null, bought_by: null, reference: "", sku: "", link: "", project: "", note: "", fields: {} } })

        signal answered(string key, string answer)
        signal bookmarksAnswered(int ticket, string answer)
        signal thingWritten(string token, string answer)
        signal thingMade(string token, string answer)
        signal linksChanged
        signal tiesRead
        signal tasksChanged

        function text(key) { return mock.words[key] || key }
        function textWith(key, name, value) { return mock.text(key).replace("{ $" + name + " }", value) }
        function textArgs(key, args) { return mock.text(key) }
        function textCounted(key, n) { return mock.text(key) }
        function zoneOffset(seconds) { return 0 }
        function related(uri) { return "[]" }
        function firstTime(which) { return false }

        function shownOf(record) {
            const out = {}
            for (const s of root.spots(false)) {
                const v = record[s.field]
                if (s.editor === "flag")
                    out[s.field] = v === s.on && v !== null ? s.word : ""
                else if (s.editor === "area")
                    out[s.field] = String(v || "").split("+").filter(a => a !== "").map(a => mock.text("area-" + a)).join(", ")
                else if (s.field === "status")
                    out[s.field] = v === "waiting" ? mock.text("project-status-waiting") : ""
                else
                    out[s.field] = v === null || v === undefined || v === 0 ? "" : String(v)
            }
            return out
        }

        // A new movement's line as `things::line_read` reads it (a stand-in): « hier » its day, a
        // number its amount, the rest who.
        function thingLine(kind, line) {
            if (kind !== "movement")
                return "{}"
            const words = line.trim().split(/\s+/)
            const fields = {}
            const shown = {}
            if (words.length > 1 && words[words.length - 1] === "hier") {
                words.pop()
                fields.day = "2026-12-24"
                shown.day = "hier"
            }
            if (words.length > 1 && /^[−+-]?\d+(,\d+)?$/.test(words[words.length - 1])) {
                const typed = words.pop()
                fields.amount = Number(typed.replace("−", "-").replace(",", "."))
                shown.amount = typed
            }
            return JSON.stringify({ title: words.join(" "), fields: fields, shown: shown })
        }

        function ask(kind, json) {
            const asked = JSON.parse(json || "{}")
            mock.asked = mock.asked.concat([{ kind: kind, args: asked }])
            if (kind === "new-thing" && asked.kind === "bookmark")
                return JSON.stringify({ kind: "bookmark", id: "", uri: "", title: "", sheet: root.bookmarkSheet(true), shown: { capture: mock.text("bookmarks-capture-now"), folder: (asked.fill || {}).folder || "", title: (asked.fill || {}).title || "" }, record: Object.assign({ capture: true }, asked.fill || {}), now: {}, options: { folders: [{ value: "", word: mock.text("bookmarks-all") }, { value: "Ville", word: "Ville" }] }, making: true })
            if (kind === "thing-card" && asked.kind === "bookmark") {
                const mark = mock.bookmarks[asked.id]
                if (!mark)
                    return JSON.stringify({ kind: asked.kind, id: asked.id, problem: mock.text("thing-gone") })
                return JSON.stringify({ kind: "bookmark", id: asked.id, uri: "sioul:bookmark/" + asked.id, title: mark.title, sheet: root.bookmarkSheet(false), shown: { folder: mark.folder, categories: mark.categories.join(", "), title: mark.title, note: mark.note }, record: mark, options: { folders: [{ value: "Ville", word: "Ville" }] }, making: false })
            }
            if (kind === "new-thing" && asked.kind === "site")
                return JSON.stringify({ kind: "site", id: "", uri: "", title: "", sheet: root.siteSheet(), shown: {}, record: Object.assign({}, asked.fill || {}), now: {}, options: { areas: root.options().areas, "site-kinds": [{ value: "mailbox", word: mock.text("site-kind-mailbox") }] }, making: true })
            if (kind === "thing-card" && asked.kind === "site") {
                const site = mock.sites[asked.id]
                if (!site)
                    return JSON.stringify({ kind: asked.kind, id: asked.id, problem: mock.text("thing-gone") })
                return JSON.stringify({ kind: "site", id: asked.id, uri: "sioul:site/" + asked.id, title: site.name, sheet: root.siteSheet(), shown: { name: site.name, url: site.url, kind: mock.text("site-kind-" + site.kind), area: mock.text("area-" + site.area), categories: "", person: "", announced_by: site.announced_by.join(", "), realtime: "", muted: "" }, record: site, options: { areas: root.options().areas, "site-kinds": [{ value: "mailbox", word: mock.text("site-kind-mailbox") }] }, making: false })
            }
            if (kind === "new-thing" && asked.kind === "movement") {
                const record = Object.assign({ day: "2026-12-25", budgets: "home" }, asked.fill || {})
                return JSON.stringify({ kind: "movement", id: "", uri: "", title: "", sheet: root.movementSheet(true), shown: { day: "25 déc.", budgets: "Maison" }, record: record, now: { day: "2026-12-25", budgets: "home" }, options: root.movementOptions(), making: true })
            }
            if (kind === "thing-card" && asked.kind === "movement") {
                const movement = mock.movements[asked.id]
                if (!movement)
                    return JSON.stringify({ kind: asked.kind, id: asked.id, problem: mock.text("thing-gone") })
                const record = Object.assign({}, movement, { says: movement.fixed.length > 0 ? mock.text("movement-form-bank") : "" })
                delete record.shown
                return JSON.stringify({ kind: "movement", id: asked.id, uri: "sioul:movement/" + encodeURIComponent(asked.id), title: movement.who, sheet: root.movementSheet(false), shown: movement.shown || { who: movement.who, amount: "−12,40", day: "24 déc.", account: "Compte courant", budgets: "Maison", state: "", gross: "", fees: "", paid_on: "", note: "" }, record: record, options: root.movementOptions(), making: false })
            }
            // A new supply from a code read on the Stocks page: its EAN, its first count and that lot's expiry and batch.
            if (kind === "new-thing" && asked.kind === "supply") {
                const fill = asked.fill || {}
                return JSON.stringify({ kind: "supply", id: "", uri: "", title: "", sheet: { kind: "supply", "new": mock.text("thing-new-supply"), spots: root.supplySpots(true), presets: {}, blocks: ["supply-lots", "supply-planned", "supply-history"] }, shown: { ean: fill.ean || "", stock: fill.stock || "", expiry: fill.expiry || "", batch: fill.batch || "" }, record: Object.assign({}, fill), now: {}, options: { areas: root.options().areas, "supply-categories": [], projects: [], own: [] }, making: true })
            }
            if (kind === "new-thing") {
                const record = Object.assign({ status: "", kind: "", area: "admin", ai: true }, asked.fill || {})
                return JSON.stringify({ kind: asked.kind, id: "", uri: "", title: record.title || "", sheet: { kind: "project", "new": mock.text("thing-new-project"), spots: root.spots(true), presets: { status: "", kind: "" }, blocks: [] }, shown: mock.shownOf(record), record: record, now: { area: "admin", ai: true }, options: root.options(), making: true })
            }
            // A table whose lines are labelled (a contact's e-mails, sheets.rs CONTACT, card-unity
            // step 13a), on a stand-in card: its entries {label, value, …}, the labels' list.
            if (kind === "thing-card" && asked.kind === "routine" && asked.id === "labelled") {
                const spots = [
                    { field: "title", place: "asked", editor: "line", word: mock.text("routines-title"), from: "", only_new: false, on: null, off: null },
                    { field: "emails", place: "block", editor: "lines", word: mock.text("contact-emails"), from: "contact-labels", only_new: false, on: null, off: null }
                ]
                const labels = [{ value: "", word: "—" }].concat(["work", "home", "cell"].map(l => ({ value: l, word: mock.text("label-" + l) })))
                return JSON.stringify({ kind: "routine", id: asked.id, uri: "", title: mock.labelled.title, sheet: { kind: "routine", "new": "", spots: spots, presets: {}, blocks: [] }, shown: { title: mock.labelled.title, emails: mock.labelled.emails.map(e => e.value).join(", ") }, record: mock.labelled, options: { "contact-labels": labels }, making: false })
            }
            if (kind === "thing-card" && asked.kind === "routine" && asked.id === "structured")
                return JSON.stringify({ kind: "routine", id: asked.id, uri: "", title: mock.structured.title, sheet: { kind: "routine", "new": "", spots: root.structuredSpots(), presets: {}, blocks: [] }, shown: root.structuredShown(), record: mock.structured, options: root.structuredOptions(), making: false })
            if (kind === "thing-card" && asked.kind === "routine") {
                const routine = mock.routines[asked.id]
                const spots = [
                    { field: "title", place: "asked", editor: "line", word: mock.text("routines-title"), from: "", only_new: false, on: null, off: null },
                    { field: "step", place: "block", editor: "lines", word: mock.text("routines-steps"), from: "", only_new: false, on: null, off: null },
                    { field: "auto", place: "detail", editor: "flag", word: mock.text("thing-routine-auto"), from: "", only_new: false, on: true, off: false }
                ]
                return JSON.stringify({ kind: "routine", id: asked.id, uri: "", title: routine.title, sheet: { kind: "routine", "new": mock.text("thing-new-routine"), spots: spots, presets: {}, blocks: [] }, shown: { title: routine.title, step: routine.step.join(", "), auto: routine.auto ? mock.text("thing-routine-auto") : "" }, record: routine, options: {}, making: false })
            }
            if (kind === "thing-card" && asked.kind === "client")
                return mock.clients[asked.id] ? root.clientAnswer(asked.id) : JSON.stringify({ kind: "client", id: asked.id, problem: mock.text("thing-gone") })
            if (kind === "thing-card" && asked.kind === "supply") {
                const supply = mock.supplies[asked.id]
                if (!supply)
                    return JSON.stringify({ kind: asked.kind, id: asked.id, problem: mock.text("thing-gone") })
                const shown = {}
                for (const spot of root.supplySpots(false))
                    shown[spot.field] = spot.editor === "own" || supply[spot.field] === undefined || supply[spot.field] === null || supply[spot.field] === "" ? "" : String(supply[spot.field])
                return JSON.stringify({ kind: "supply", id: asked.id, uri: "sioul:supply/" + asked.id, title: supply.name, sheet: { kind: "supply", "new": mock.text("thing-new-supply"), spots: root.supplySpots(false), presets: {}, blocks: ["supply-lots", "supply-planned", "supply-history"] }, shown: shown, record: supply, options: { areas: root.options().areas, "supply-categories": [{ value: "Poste", word: "Poste" }], projects: [], own: [{ id: "colour", name: "Couleur", kind: "text", unit: "", choices: [] }] }, making: false })
            }
            if (kind === "thing-card") {
                const record = mock.projects[asked.id]
                if (!record)
                    return JSON.stringify({ kind: asked.kind, id: asked.id, problem: mock.text("thing-gone") })
                return JSON.stringify({ kind: asked.kind, id: asked.id, uri: "sioul:" + asked.kind + "/" + asked.id, title: record.title, sheet: { kind: "project", "new": mock.text("thing-new-project"), spots: root.spots(false), presets: {}, blocks: [] }, shown: mock.shownOf(record), record: record, options: root.options(), making: false })
            }
            return ""
        }

        // The bookmarks' thread (BookmarkBlock.qml's calls), answered a moment later: a capture's text.
        property var bookmarkCalls: []
        property int tickets: 0
        function bookmarksCall(action, args) {
            mock.bookmarkCalls = mock.bookmarkCalls.concat([{ action: action, args: JSON.parse(args) }])
            const ticket = ++mock.tickets
            const answer = action === "capture-text" ? JSON.stringify({ problem: "", text: "Lundi : fermé" }) : ""
            Qt.callLater(() => mock.bookmarksAnswered(ticket, answer))
            return ticket
        }

        // Written by the forms' thread, told a moment later.
        function changeThing(token, kind, id, field, value) {
            mock.changes = mock.changes.concat([{ kind: kind, id: id, field: field, value: JSON.parse(value) }])
            // The structured entries' stand-in, a field or a part of one (« billing.address »).
            if (id === "structured") {
                const now = JSON.parse(JSON.stringify(mock.structured))
                const parts = field.split(".")
                let at = now
                for (const part of parts.slice(0, -1))
                    at = at[part] = at[part] || {}
                at[parts[parts.length - 1]] = mock.layOut !== null ? mock.layOut(field, JSON.parse(value)) : JSON.parse(value)
                mock.structured = now
            }
            // The labelled lines' stand-in is written as its writer would: read again as changed.
            if (id === "labelled") {
                const now = Object.assign({}, mock.labelled)
                now[field] = JSON.parse(value)
                mock.labelled = now
            }
            // Answered as the backend does (`things::change`): the field as the card reads it
            // from what was just written (`written_as_read`).
            const asks = mock.asked
            const read = JSON.parse(mock.ask("thing-card", JSON.stringify({ kind: kind, id: id })) || "{}")
            mock.asked = asks
            const answer = { kind: kind, id: id, field: field, problem: "" }
            let at = read.record
            for (const part of field.split("."))
                at = at !== null && at !== undefined && typeof at === "object" ? at[part] : undefined
            if (at !== undefined)
                answer.written = at
            if (mock.holdAnswers) {
                mock.heldAnswers = mock.heldAnswers.concat([{ token: token, answer: JSON.stringify(answer) }])
                return
            }
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify(answer)))
        }
        // The writer's own layout of what it writes (a structured entry's field as its file
        // holds it, `written_as_read`), or null: written as sent.
        property var layOut: null
        // Answers held until the test gives them (`answerHeld`), for a write answered after
        // words were typed again.
        property bool holdAnswers: false
        property var heldAnswers: []
        function answerHeld() {
            const held = mock.heldAnswers
            mock.heldAnswers = []
            for (const one of held)
                mock.thingWritten(one.token, one.answer)
        }
        // The card sends {fill, now, held}: what it was made from, what came from now, what was touched.
        function makeThing(token, kind, edit, ties) {
            const sent = JSON.parse(edit)
            mock.makes = mock.makes.concat([{ kind: kind, edit: sent.held, fill: sent.fill, now: sent.now, ties: JSON.parse(ties), token: token }])
            // A bookmark from its address: its id; the card goes on as its card.
            // A file's: from its file alone (`Sheet::stand_in`), by its file's name.
            if (kind === "bookmark") {
                const file = sent.held.file ? decodeURIComponent(String(sent.held.file).split("/").pop()) : ""
                const id = file !== "" ? "bm-file" : "bm-new"
                mock.bookmarks = Object.assign({}, mock.bookmarks, { [id]: { address: file !== "" ? "" : "https://" + sent.held.address, file: file, title: file || sent.held.address, folder: (sent.fill || {}).folder || "", categories: [], note: "", captures: [], file_text: "" } })
                Qt.callLater(() => mock.thingMade(token, JSON.stringify({ kind: kind, id: id, uri: "sioul:bookmark/" + id, problem: "" })))
                return
            }
            // A site: a known site's word or an https address (`sites::made_from`); anything else
            // refused, said in the status line by the forms' thread.
            if (kind === "site") {
                const refused = !/^https:\/\//.test(sent.held.name) && sent.held.name.indexOf("://") >= 0
                if (refused)
                    mock.status = mock.text("site-https-only")
                else
                    mock.sites = Object.assign({}, mock.sites, { "proton-mail": { name: "Proton Mail", url: "https://mail.proton.me", kind: "mailbox", area: "admin", categories: [], person: "", announced_by: ["proton.me"], realtime: false, muted: false } })
                Qt.callLater(() => mock.thingMade(token, JSON.stringify({ kind: kind, id: refused ? "" : "proton-mail", uri: refused ? "" : "sioul:site/proton-mail", problem: refused ? mock.text("site-https-only") : "" })))
                return
            }
            // A movement: a line of its budget, or a recurring payment, which has no card of its own.
            if (kind === "movement") {
                const id = ["month", "year"].indexOf(sent.held.every) >= 0 ? "" : "line:new"
                Qt.callLater(() => mock.thingMade(token, JSON.stringify({ kind: kind, id: id, uri: id === "" ? "" : "sioul:movement/line%3Anew", problem: "", made: true })))
                return
            }
            const problem = mock.makeProblem
            if (problem === "")
                mock.projects = Object.assign({}, mock.projects, { "p-new": Object.assign({ status: "", kind: "", area: "admin", rate: 0, client: "", budget: "", outcome: "" }, sent.now || {}, sent.fill || {}, sent.held) })
            Qt.callLater(() => mock.thingMade(token, JSON.stringify({ kind: kind, id: problem === "" ? "p-new" : "", uri: problem === "" ? "sioul:project/p-new" : "", problem: problem })))
        }
        function removeThing(token, kind, id) {
            mock.removed = mock.removed.concat([id])
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify({ kind: kind, id: id, removed: true, problem: "" })))
        }
    }

    Component {
        id: hostComponent

        CardHost {
            sioul: mock
            theme: testTheme
            window: root
            anchors.fill: parent
        }
    }

    // A file of the window's, as text (a check of how main.qml calls the host).
    function read(path) {
        const file = new XMLHttpRequest()
        file.open("GET", Qt.resolvedUrl(path), false)
        file.send()
        return file.responseText
    }

    function find(item, name) {
        if (!item)
            return null
        if (item.objectName === name)
            return item
        for (const kid of item.children || []) {
            const found = root.find(kid, name)
            if (found)
                return found
        }
        return item.contentItem && item.contentItem !== item ? root.find(item.contentItem, name) : null
    }

    function all(item, test) {
        const out = []
        const walk = it => {
            if (!it)
                return
            if (test(it))
                out.push(it)
            for (const kid of it.children || [])
                walk(kid)
            if (it.contentItem && it.contentItem !== it)
                walk(it.contentItem)
        }
        walk(item)
        return out.filter((x, i) => out.indexOf(x) === i)
    }

    TestCase {
        name: "ThingCard"
        when: windowShown

        function initTestCase() {
            const file = new XMLHttpRequest()
            file.open("GET", Qt.resolvedUrl("../../../sioul-core/locales/fr/sioul.ftl"), false)
            file.send()
            const words = {}
            for (const line of file.responseText.split("\n")) {
                const said = /^([a-z][a-z0-9-]*) = (.+)$/.exec(line)
                if (said)
                    words[said[1]] = said[2]
            }
            verify(Object.keys(words).length > 1000, "the French words read")
            words["qt-locale"] = "fr_FR"
            mock.words = words
        }

        function init() {
            mock.asked = []
            mock.changes = []
            mock.makes = []
            mock.makeProblem = ""
            mock.removed = []
            mock.labelled = { title: "Ada", emails: [{ label: "work,pref", value: "ada@example.org", kept: 1 }, { label: "home", value: "bea@example.org" }] }
            mock.structured = root.structuredRecord()
            mock.layOut = null
            mock.holdAnswers = false
            mock.heldAnswers = []
            mock.clients = { "c1": root.clientRecord() }
            mock.projects = { "p1": { title: "Atelier de reliure", status: "", kind: "", area: "leisure", rate: 0, client: "", budget: "", outcome: "", waiting_for: "", look_again: "", record: "", ai: true } }
            root.opened = []
            root.compact = false
            win.width = 520
            win.height = 800
        }

        function newProject(fill) {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.startNew("project", fill || ({})))
            tryVerify(() => host.thingCard !== null && host.thingCard.making && host.thingCard.there, 5000)
            waitForRendering(host)
            return host
        }

        function shownPills(card) {
            return root.all(card, c => (c.objectName || "").startsWith("thingPill-") && c.visible).map(p => p.objectName.slice("thingPill-".length))
        }

        // A new project where you are: its name asked, the caret in it; its domain preset, no
        // client; what is set before its name held and made with it at Enter, once, with its ties.
        function test_a_new_project_is_made_at_enter_with_what_it_held() {
            const host = newProject({ tie: "mid:devis@example.org" })
            const card = host.thingCard
            compare(mock.asked[0].kind, "new-thing")
            compare(mock.asked[0].args.kind, "project")
            compare(root.find(card, "cardTypeWord").text, "Nouveau projet")
            const field = root.find(card, "cardTitleField")
            verify(field.visible, "its name a field")
            tryVerify(() => field.focus, 5000, "the caret in it")
            compare(shownPills(card), ["area"], "one pill as it opens: its domain")
            compare(root.find(card, "thingPill-area").word, "Vos démarches")
            verify(root.find(card, "thingAddDetail").visible)
            compare(card.heldTies.length, 1, "Add…'s tie held")
            // « + Détail » ▸ « Une fois fini »: its pill, its editor; held, nothing written.
            card.addDetail("outcome")
            tryVerify(() => root.find(card, "thingPill-outcome") !== null)
            card.change(card.spots.find(s => s.field === "outcome"), "Un toit")
            compare(root.find(card, "thingPill-outcome").word, "Une fois fini Un toit", "shown at once")
            compare(mock.changes.length, 0, "nothing written before it is made")
            compare(mock.makes.length, 0)
            field.text = "Abri de jardin"
            field.accepted()
            compare(mock.makes.length, 1, "made once")
            compare(mock.makes[0].edit.title, "Abri de jardin")
            compare(mock.makes[0].edit.outcome, "Un toit")
            verify(mock.makes[0].edit.kind === undefined, "nothing said of a client: none")
            compare(mock.makes[0].ties, ["mid:devis@example.org"])
            tryVerify(() => host.ref !== null && host.ref.itemId === "p-new" && !host.ref.making, 5000, "the card goes on as the project's")
            tryVerify(() => card.there && card.thing.id === "p-new", 5000)
            verify(!card.making)
            field.accepted()
            compare(mock.makes.length, 1, "never twice")
        }

        // A new thing asked for by a form that waits for it (an agenda's « New person… », card-unity
        // step 13d): its make's token begins with what asked it, so that the form knows the thing
        // made (`thingMade`); one asked by nobody begins as before.
        function test_a_new_thing_says_who_asked_for_it() {
            const host = newProject({ title: "Atelier", asker: "agenda-person-7" })
            root.find(host.thingCard, "cardTitleField").accepted()
            compare(mock.makes.length, 1)
            verify(mock.makes[0].token.startsWith("agenda-person-7-new-project-"), mock.makes[0].token)
            const plain = newProject({ title: "Jardin" })
            root.find(plain.thingCard, "cardTitleField").accepted()
            verify(mock.makes[1].token.startsWith("new-project-"), mock.makes[1].token)
        }

        // A field the thing keeps as it is and that says nothing is no pill (your own card's
        // relation, card-unity step 13d); one that says something stays, its editor never opened.
        function test_a_kept_field_that_says_nothing_is_no_pill() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            mock.movements = Object.assign({}, mock.movements, { "bank:main/X3": { who: "Gare", amount: -3, day: "2026-12-20", account: "", budgets: "home", state: "", gross: null, fees: [], paid_on: "", note: "", fixed: ["amount", "day", "account"], says: "", shown: { who: "Gare", amount: "−3,00", day: "20 déc.", account: "", budgets: "Maison", state: "", gross: "", fees: "", paid_on: "", note: "" } } })
            verify(host.show({ kind: "movement", itemId: "bank:main/X3" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.thing.id === "bank:main/X3", 5000)
            const card = host.thingCard
            verify(root.find(card, "thingPill-amount") !== null, "kept, and says something: a pill")
            verify(card.pillSpots.every(s => s.field !== "account"), "kept, and says nothing: no pill")
            verify(card.missing.every(s => s.field !== "account"), "nor a line of « + Détail »")
        }

        // What the card showed is what is made (review 31 R31-1): a page's fill and the hour's
        // domain go with the make, beside what was touched; its tie apart.
        function test_a_new_thing_is_made_from_what_its_card_showed() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.startNew("contract", { title: "Assurance habitation", party: "Mutuelle du Port", kind: "insurance", tie: "mid:contrat@example.org" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.making && host.thingCard.there, 5000)
            const field = root.find(host.thingCard, "cardTitleField")
            field.accepted()
            compare(mock.makes.length, 1)
            compare(mock.makes[0].fill.party, "Mutuelle du Port", "its fill sent with the make")
            compare(mock.makes[0].fill.kind, "insurance")
            verify(mock.makes[0].fill.tie === undefined, "its tie held, not a field")
            compare(mock.makes[0].now, { area: "admin", ai: true }, "what came from now, as the card opened")
            compare(mock.makes[0].edit.title, "Assurance habitation")
            verify(mock.makes[0].edit.party === undefined, "untouched: not sent as touched")
        }

        // A new supply from a code with a count, an expiry and a batch (review 85 R85-1): the three
        // shown on its new card and sent with its make, the card left after its name is typed
        // as at Enter; none of them on a supply's card once made.
        function test_a_supply_from_a_code_is_made_with_its_first_lot() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.startNew("supply", { ean: "9520123456788", stock: "12", expiry: "2027-01-31", batch: "ABC1" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.making && host.thingCard.there, 5000)
            const shown = host.thingCard.pillSpots.map(s => s.field)
            verify(shown.indexOf("expiry") >= 0 && shown.indexOf("batch") >= 0 && shown.indexOf("stock") >= 0, "shown with what the code said: " + shown.join(" "))
            root.find(host.thingCard, "cardTitleField").text = "Gouttes"
            host.close()
            compare(mock.makes.length, 1, "made as the card was left")
            compare([mock.makes[0].kind, mock.makes[0].fill.stock, mock.makes[0].fill.expiry, mock.makes[0].fill.batch, mock.makes[0].edit.name].join("|"), "supply|12|2027-01-31|ABC1|Gouttes")
            verify(root.supplySpots(false).every(s => s.field !== "expiry" && s.field !== "batch"), "a made supply's card has no such spot")
        }

        // Closed with nothing typed: nothing is made. Left with a name typed: made.
        function test_closed_empty_makes_nothing_left_with_a_name_makes_it() {
            let host = newProject()
            host.close()
            wait(20)
            compare(mock.makes.length, 0)
            host = newProject()
            const field = root.find(host.thingCard, "cardTitleField")
            field.text = "Cuisine"
            host.close()
            compare(mock.makes.length, 1, "made as the card was left")
            compare(mock.makes[0].edit.title, "Cuisine")
        }

        // « Tous les détails », the first line of « + Détail »: every field shown at once, as
        // a field under its name; filled, it is a pill; nothing remembered for the next card.
        function test_all_the_details_show_every_field() {
            const host = newProject()
            const card = host.thingCard
            verify(card.missing.length > 0, "« + Détail » lists what it lacks")
            card.addDetail("")
            verify(card.allDetails)
            const details = card.spots.filter(s => s.place === "detail")
            for (const spot of details)
                tryVerify(() => root.find(card, "thingAll-" + spot.field) !== null, 2000, spot.field + " shown as a field")
            verify(!root.find(card, "thingAddDetail").visible, "nothing left behind « + Détail »")
            card.change(details.find(s => s.field === "client"), "Imprimerie du Port")
            tryVerify(() => root.find(card, "thingPill-client") !== null, 2000, "filled: a pill")
            host.close()
            const again = newProject()
            verify(!again.thingCard.allDetails, "the next card opens short")
        }

        // The side card on the cards' one geometry (card-unity, cardunity.js), in French, at a
        // phone's 412 points and a computer's 1280: a project's, being read.
        function test_the_side_card_holds_the_one_geometry_data() {
            return [{ tag: "phone", width: 412 }, { tag: "computer", width: 1280 }]
        }
        function test_the_side_card_holds_the_one_geometry(data) {
            const phone = data.width < 600
            root.compact = phone
            testTheme.compact = phone
            win.width = data.width
            try {
                const host = createTemporaryObject(hostComponent, win.contentItem)
                host.show({ kind: "project", itemId: "p1" })
                tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.toolbarItem !== null, 5000)
                const card = host.thingCard
                waitForRendering(host)
                const found = CardUnity.problems(card, { bar: card.barItem, line: card.lineItem, title: card.titleItem, body: card.bodyItem, toolbar: card.toolbarItem, close: card.barItem.closeItem, scroll: card.scrollItem, within: true }, testTheme)
                compare(CardUnity.verdict("project, " + data.width, found, false), "")
                // Its pills in the cards' one part for pills, as the task's and the event's.
                verify(root.find(card, "thingPills") instanceof CardPills, "one part for the pills")
            } finally {
                testTheme.compact = false
            }
        }

        // A project's card: each change is one order of that field, shown at once; « Pour un
        // client » only once said; « Sa page » opens its page.
        function test_a_project_s_field_changed_in_place() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            host.show({ kind: "project", itemId: "p1" })
            tryVerify(() => host.thingCard !== null && host.thingCard.there, 5000)
            const card = host.thingCard
            compare(card.title, "Atelier de reliure")
            verify(!card.making)
            compare(shownPills(card), ["area"], "a detail with no value waits in « + Détail »")
            verify(card.missing.some(s => s.field === "kind"), "« Pour un client » offered, not ticked")
            verify(!card.spots.some(s => s.field === "ai"), "its switch for agents lives in Settings")
            card.change(card.spots.find(s => s.field === "kind"), true)
            compare(mock.changes.length, 1)
            compare(mock.changes[0].field, "kind")
            compare(mock.changes[0].value, true)
            compare(mock.changes[0].id, "p1")
            compare(card.thing.record.kind, "project", "shown at once")
            card.change(card.spots.find(s => s.field === "area"), ["work", "admin"])
            compare(mock.changes[1].value, ["work", "admin"])
            compare(root.find(card, "thingPill-area").word, "Travail, Vos démarches")
            card.change(card.askedSpot, "Reliure")
            compare(mock.changes[2].field, "title")
            // Its state changed from the card (side cards, step 4): « + Détail » ▸ « Où il en est ».
            card.addDetail("status")
            tryVerify(() => root.find(card, "thingPill-status") !== null)
            card.change(card.spots.find(s => s.field === "status"), "waiting")
            compare([mock.changes[3].field, mock.changes[3].value], ["status", "waiting"])
            compare(root.find(card, "thingPill-status").word, "En attente")
            const page = root.find(card, "thingPage")
            verify(page.visible)
            page.clicked()
            compare(root.opened[0].id, "p1")
            verify(card.deletable)
            card.deleteAsked()
            compare(mock.removed, ["p1"])
            tryVerify(() => host.ref === null, 2000, "the card closes at once")
        }

        // Delete on a contract's card (review 31 R31-6): offered, sent to the forms' thread
        // (`removeThing`), never removed on the window's; the card closes; a new card has none.
        function test_a_contract_s_delete_goes_off_the_window_s_thread() {
            mock.projects = Object.assign({}, mock.projects, { "c1": { title: "Assurance habitation", status: "", kind: "", area: "", rate: 0, client: "", budget: "", outcome: "" } })
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.show({ kind: "contract", itemId: "c1" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === "contract", 5000)
            verify(host.thingCard.deletable, "a contract's Delete is not greyed")
            host.thingCard.deleteAsked()
            compare(mock.removed, ["c1"])
            tryVerify(() => host.ref === null, 2000)
            const fresh = newProject()
            verify(!fresh.thingCard.deletable, "nothing to delete before it is made")
        }

        // Pills are reached by Tab (the card's keys, §2.7); a click leaves the caret where it is.
        function test_pills_take_the_focus_by_tab() {
            const host = newProject()
            const card = host.thingCard
            card.addDetail("outcome")
            tryVerify(() => root.find(card, "thingPill-outcome") !== null)
            for (const name of ["thingPill-area", "thingPill-outcome", "thingAddDetail"])
                compare(root.find(card, name).focusPolicy, Qt.TabFocus, name)
        }

        // At a phone's 412 points in French, every detail shown: nothing wider than the card.
        function test_nothing_wider_than_the_card_on_a_phone() {
            win.width = 412
            win.height = 891
            root.compact = true
            const host = newProject()
            const card = host.thingCard
            card.addDetail("")
            for (const spot of card.spots.filter(s => s.place === "pill" || s.place === "detail"))
                card.change(spot, spot.editor === "flag" ? true : spot.editor === "area" ? ["work", "admin", "leisure", "household"] : spot.editor === "amount" ? "120" : spot.editor === "day" ? "2027-01-15" : spot.editor === "choice" ? (spot.from === "budgets" ? "b1" : "waiting") : "Une phrase assez longue pour remplir la pastille et voir si elle déborde de la fiche")
            card.allDetails = false
            waitForRendering(card)
            const edge = card.mapToItem(null, card.width, 0).x
            for (const pill of root.all(card, c => (c.objectName || "").startsWith("thingPill-") && c.visible))
                verify(pill.mapToItem(null, pill.width, 0).x <= edge + 0.5, pill.objectName + " ends inside the card")
        }

        // A contract from a message (side cards, step 5): its card where you are, what the message
        // said given to the new card, its tie held; the window's card host opens it for its id too.
        function test_a_contract_opens_on_the_side_card() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.thingKinds.indexOf("contract") >= 0)
            verify(host.startNew("contract", { title: "Assurance habitation", party: "Mutuelle du Port", tie: "mid:contrat@example.org" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.making && host.thingCard.kind === "contract", 5000)
            const asked = mock.asked.filter(a => a.kind === "new-thing").pop()
            compare(asked.args.kind, "contract")
            compare(asked.args.fill.party, "Mutuelle du Port")
            verify(asked.args.fill.tie === undefined, "its tie held on the card, not a field")
            compare(host.thingCard.heldTies[0].uri, "mid:contrat@example.org")
            verify(host.show({ kind: "contract", itemId: "c1" }))
            compare(host.ref.card, "thing")
        }

        // The owner's precision of 23 December 2026: a supply's card opened from the inventory
        // shows every field at once, the person's own fields among them, with no press on « + Détail »;
        // its stock, its lots and its history are its block; a field changed is one order.
        function test_a_supply_from_the_inventory_shows_every_field() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.thingKinds.indexOf("supply") >= 0)
            verify(host.show({ kind: "supply", itemId: "s1", details: true }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === "supply", 5000)
            const card = host.thingCard
            verify(card.allDetails, "every field ready")
            compare(mock.asked.filter(a => a.kind === "thing-card").pop().args, { kind: "supply", id: "s1" })
            for (const spot of card.spots.filter(s => s.place === "detail" || s.place === "pill" || s.place === "block")) {
                const shown = root.find(card, "thingPill-" + spot.field) !== null || root.find(card, "thingAll-" + spot.field) !== null || root.find(card, "thingBlock-" + spot.field) !== null
                verify(shown, spot.field + " shown without « + Détail »")
            }
            tryVerify(() => root.find(card, "thingOwn-colour") !== null, 2000, "a field of the person's own, ready")
            verify(!root.find(card, "thingAddDetail").visible, "nothing left behind « + Détail »")
            card.change(card.spots.find(s => s.field === "packaging"), "boîte de 10")
            compare(mock.changes.pop(), { kind: "supply", id: "s1", field: "packaging", value: "boîte de 10" })
            // Its stock, its lots and its history are its own block on the card (card-unity step
            // 14), read off the window's thread: no « Sa page » for a supply any more.
            verify(!root.find(card, "thingPage").visible, "no « Sa page »")
            const block = root.find(card, "thingSupplyBlock")
            verify(block !== null && block.visible && block.item !== null)
            compare(block.item.supplyId, "s1")
            tryVerify(() => mock.asked.some(a => a.kind === "supply-card" && a.args.id === "s1"), 2000, "its block asked off the window's thread")
            host.close()
            verify(host.show({ kind: "supply", itemId: "s1" }))
            // The same card shows the same supply already: what the opening asks lands a moment later (`thingFollows`).
            tryVerify(() => host.thingCard.there && host.thingCard.kind === "supply", 5000)
            tryVerify(() => !host.thingCard.allDetails, 2000, "from elsewhere: the card opens short")
        }

        // Review 85 R85-2: a field of a block being typed in (a lot's batch in a supply's block),
        // the focus still in it, ends before another thing opens, while the block still names its
        // supply, so that what was typed is written to that one; the old card's rule.
        function test_a_block_s_field_ends_before_another_thing_opens() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.show({ kind: "supply", itemId: "s1" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === "supply", 5000)
            const block = root.find(host.thingCard, "thingSupplyBlock")
            tryVerify(() => block.item !== null, 2000)
            win.requestActivate()
            const ended = []
            const field = Qt.createQmlObject("import QtQuick.Controls.Basic; TextField {}", block.item)
            field.editingFinished.connect(() => ended.push(block.item ? block.item.supplyId + ":" + field.text : "gone:" + field.text))
            field.forceActiveFocus()
            tryVerify(() => field.activeFocus, 2000)
            field.text = "L0913"
            verify(host.thingCard.typing === null, "not one of the card's own fields")
            verify(host.show({ kind: "contract", itemId: "c1" }))
            compare(ended.join(" "), "s1:L0913", "ended once, for the supply it was typed for")
        }

        // Review 85 R85-3: a code read on the Stocks page is given to its supply's card once:
        // another thing followed from the card, then Back, gives it no more (its lot was offered
        // already); a code read again comes as a new one and is given.
        function test_a_code_is_given_once() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            const code = { read: { reading: { gtin: "4006381333931", expiry: "2027-01-31", batch: "ABC1" }, product: { id: "s1" }, count: "1" }, lookUp: false }
            verify(host.show({ kind: "supply", itemId: "s1", code: code }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === "supply", 5000)
            compare(host.thingCard.codeAsked, code, "given at the opening")
            verify(host.follow({ kind: "contract", itemId: "c1" }))
            tryVerify(() => host.thingCard.kind === "contract", 5000)
            host.back()
            tryVerify(() => host.thingCard.kind === "supply" && host.thingCard.there, 5000)
            compare(host.thingCard.codeAsked, null, "Back: not given again")
            const again = Object.assign({}, code)
            verify(host.show({ kind: "supply", itemId: "s1", code: again }))
            tryCompare(host.thingCard, "codeAsked", again)
        }

        // A paper (side cards, step 5): a new one where you are, its file and title given (an
        // attachment kept, a download), its tie held; its file chosen with the system's chooser
        // shows by its name; an existing one opens for its id.
        function test_a_paper_opens_on_the_side_card() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.thingKinds.indexOf("paper") >= 0)
            verify(host.startNew("paper", { file: "file:///stand-in/scan.pdf", title: "Passeport", kind: "passport", tie: "mid:scan@example.org" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.making && host.thingCard.kind === "paper", 5000)
            const asked = mock.asked.filter(a => a.kind === "new-thing").pop()
            compare(asked.args.kind, "paper")
            compare([asked.args.fill.file, asked.args.fill.kind], ["file:///stand-in/scan.pdf", "passport"])
            compare(host.thingCard.heldTies[0].uri, "mid:scan@example.org")
            compare(host.thingCard.wordsOf({ editor: "file", from: "" }, "file:///stand-in/mon%20scan.pdf"), "mon scan.pdf", "a file by its name")
            verify(host.show({ kind: "paper", itemId: "passeport" }))
            compare(host.ref.card, "thing")
        }

        // A budget (side cards, step 5): a new one where you are, its title and tie given; an
        // existing one's card has « Sa page », which opens its movements; Delete is offered.
        function test_a_budget_opens_on_the_side_card() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.thingKinds.indexOf("budget") >= 0)
            verify(host.startNew("budget", { title: "Atelier", tie: "sioul:project/p1" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.making && host.thingCard.kind === "budget", 5000)
            compare(mock.asked.filter(a => a.kind === "new-thing").pop().args.fill.title, "Atelier")
            mock.projects = Object.assign({}, mock.projects, { "b1": { title: "Atelier", status: "", kind: "", area: "admin", rate: 0, client: "", budget: "", outcome: "" } })
            host.close()
            verify(host.show({ kind: "budget", itemId: "b1" }))
            tryVerify(() => host.thingCard.there && host.thingCard.kind === "budget" && !host.thingCard.making, 5000)
            const page = root.find(host.thingCard, "thingPage")
            verify(page.visible)
            page.clicked()
            compare(root.opened.pop(), { kind: "budget-page", id: "b1" })
            verify(host.thingCard.deletable)
        }

        // Time spent (side cards, step 5c): a new stretch where you are, its project given; an
        // existing one by its key; it has no address, so « Lier à… » and « Liens » are not offered;
        // a change that moves its id (its key) is followed.
        function test_time_spent_opens_on_the_side_card() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.thingKinds.indexOf("time") >= 0)
            verify(host.startNew("time", { project: "p1", minutes: 30 }))
            tryVerify(() => host.thingCard !== null && host.thingCard.making && host.thingCard.kind === "time", 5000)
            compare(mock.asked.filter(a => a.kind === "new-thing").pop().args.fill.project, "p1")
            mock.projects = Object.assign({}, mock.projects, { "1766000000:p1:45": { title: "Appel", status: "", kind: "", area: "", rate: 0, client: "", budget: "", outcome: "" }, "t9": { title: "Appel", status: "", kind: "", area: "", rate: 0, client: "", budget: "", outcome: "" } })
            host.close()
            verify(host.show({ kind: "time", itemId: "1766000000:p1:45" }))
            tryVerify(() => host.thingCard.there && host.thingCard.kind === "time" && !host.thingCard.making, 5000)
            const card = host.thingCard
            card.written(JSON.stringify({ kind: "time", id: "1766000000:p1:45", now: "t9", field: "minutes", problem: "" }))
            compare(card.thingId, "t9", "its id followed")
            compare(host.ref.itemId, "t9")
            tryVerify(() => card.there && card.thing.id === "t9", 5000)
        }

        // A sequence's steps (side cards, step 11; review 31 R31-4): « Ajouter » shows an empty
        // line, the caret in it, kept on the card while the card is read again, and written only
        // once it holds words; no address, so no « Lier à… ».
        function test_a_line_added_stays_until_it_holds_words() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.thingKinds.indexOf("routine") >= 0)
            // The card's window is the one in front, as the person's is: a caret shows only there.
            win.requestActivate()
            tryVerify(() => win.active, 2000, "the card's window in front")
            verify(host.show({ kind: "routine", itemId: "morning" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === "routine", 5000)
            const card = host.thingCard
            verify(card.toolSource === null, "no address: the links' bar offers no ties")
            tryVerify(() => root.find(card, "thingLine-step-0") !== null, 2000)
            root.find(card, "thingAddLine").clicked()
            tryVerify(() => root.find(card, "thingLine-step-1") !== null, 2000, "an empty line")
            tryVerify(() => root.find(card, "thingLine-step-1").activeFocus, 2000, "the caret in it")
            compare(mock.changes.length, 0, "nothing written while it is empty")
            card.written(JSON.stringify({ kind: "routine", id: "morning", now: "morning", field: "auto", problem: "" }))
            wait(50)
            tryVerify(() => root.find(card, "thingLine-step-1") !== null, 2000, "still there once read again")
            tryVerify(() => root.find(card, "thingLine-step-1").activeFocus, 2000, "the caret still in it")
            const line = root.find(card, "thingLine-step-1")
            line.text = "5 min Thé"
            line.editingFinished()
            compare(mock.changes.length, 1)
            compare(mock.changes[0].field, "step")
            compare(mock.changes[0].value, ["10 min Étirements", "5 min Thé"])
            compare(card.pendingLines.step, 0, "no line waiting any more")
        }

        // Labelled lines (card-unity step 13a): what each is for shows before it, a label of two
        // words by its first; a value changed keeps its label and every other key; a label chosen
        // is written; a line added takes the label chosen before its words; a line emptied goes;
        // plain lines show no label.
        function test_a_labelled_line_keeps_its_label() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.show({ kind: "routine", itemId: "labelled" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.thingId === "labelled", 5000)
            const card = host.thingCard
            tryVerify(() => root.find(card, "thingLine-emails-1") !== null, 2000)
            const first = root.find(card, "thingLineLabel-emails-0")
            verify(first.visible, "what it is for, before it")
            compare(first.displayText, mock.text("label-work"), "« work,pref » by its first word")
            compare(root.find(card, "thingLineLabel-emails-1").displayText, mock.text("label-home"))
            compare(root.find(card, "thingLine-emails-0").text, "ada@example.org")

            const line = root.find(card, "thingLine-emails-0")
            line.text = "ada@exemple.org"
            line.editingFinished()
            compare(mock.changes.length, 1)
            compare(mock.changes[0].field, "emails")
            compare(mock.changes[0].value, [{ label: "work,pref", value: "ada@exemple.org", kept: 1 }, { label: "home", value: "bea@example.org" }], "its label and its own key kept")
            wait(50)

            const second = root.find(card, "thingLineLabel-emails-1")
            second.activated(3)
            compare(mock.changes.length, 2)
            compare(mock.changes[1].value, [{ label: "work,pref", value: "ada@exemple.org", kept: 1 }, { label: "cell", value: "bea@example.org" }], "the label chosen written")
            wait(50)

            root.find(card, "thingAddLine").clicked()
            tryVerify(() => root.find(card, "thingLine-emails-2") !== null, 2000, "a line added")
            root.find(card, "thingLineLabel-emails-2").activated(2)
            compare(mock.changes.length, 2, "a label alone writes nothing")
            const added = root.find(card, "thingLine-emails-2")
            added.text = "cy@example.org"
            added.editingFinished()
            compare(mock.changes.length, 3)
            compare(mock.changes[2].value[2], { label: "home", value: "cy@example.org" }, "its label chosen before its words")
            wait(50)

            const emptied = root.find(card, "thingLine-emails-1")
            emptied.text = " "
            emptied.editingFinished()
            compare(mock.changes.length, 4)
            compare(mock.changes[3].value, [{ label: "work,pref", value: "ada@exemple.org", kept: 1 }, { label: "home", value: "cy@example.org" }], "a line emptied goes")

            verify(host.show({ kind: "routine", itemId: "morning" }))
            tryVerify(() => host.thingCard.thingId === "morning" && root.find(host.thingCard, "thingLine-step-0") !== null, 5000)
            compare(root.find(host.thingCard, "thingLineLabel-step-0"), null, "plain lines have no label, none made")
        }

        // Structured entries on the side card (card-unity step 13b): a place's parts each in its
        // field, the street on its lines; a part changed writes the entry with it, its id, its
        // order and a later version's key kept; a label typed is the person's own words, or the
        // list's when it names one (case aside); a place added takes the label chosen before its
        // words, and one emptied goes.
        function test_a_place_keeps_every_other_key() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.show({ kind: "routine", itemId: "structured" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.thingId === "structured", 5000)
            const card = host.thingCard
            tryVerify(() => root.find(card, "thingPart-places-0-city") !== null, 2000)
            const street = root.find(card, "thingPart-places-0-lines")
            compare(street.text, "1 rue de l'Exemple\nBâtiment B", "the street on its lines")
            compare(root.find(card, "thingPart-places-0-postcode").text, "75011")
            compare(root.find(card, "thingEntryLabel-places-0").displayText, mock.text("person-label-place-home"))
            const kept = { id: "p1", label: "home", name: "", lines: ["1 rue de l'Exemple", "Bâtiment B"], postcode: "75011", state: "", country: "FR", order: 0, later: { kept: true } }

            const city = root.find(card, "thingPart-places-0-city")
            city.text = "Lyon"
            city.editingFinished()
            compare(mock.changes.length, 1)
            compare(mock.changes[0].field, "places")
            compare(mock.changes[0].value, [Object.assign({}, kept, { city: "Lyon" })], "its id, order and a later key kept")
            wait(50)

            const lines = root.find(card, "thingPart-places-0-lines")
            lines.text = "1 rue de l'Exemple\n\n Bâtiment C "
            lines.editingFinished()
            compare(mock.changes[1].value[0].lines, ["1 rue de l'Exemple", "Bâtiment C"], "one a line, empty ones out")
            wait(50)

            // A label typed: words of the person's own, or the list's own word, case aside.
            let label = root.find(card, "thingEntryLabel-places-0")
            label.editText = "Atelier"
            label.accepted()
            compare(mock.changes[2].value[0].label, "Atelier", "a label of the person's own")
            compare(mock.changes[2].value[0].id, "p1")
            wait(50)
            label = root.find(card, "thingEntryLabel-places-0")
            compare(label.displayText, "Atelier", "shown as itself")
            label.editText = mock.text("person-label-place-school").toLowerCase()
            label.accepted()
            compare(mock.changes[3].value[0].label, "school", "the list's word typed is its label")
            wait(50)

            // A place added: its label chosen first writes nothing; its words write it with that label.
            const block = root.find(card, "thingBlock-places")
            root.find(block, "thingAddLine").clicked()
            tryVerify(() => root.find(card, "thingPart-places-1-city") !== null, 2000, "a place added")
            root.find(card, "thingEntryLabel-places-1").activated(2)
            compare(mock.changes.length, 4, "a label alone writes nothing")
            const added = root.find(card, "thingPart-places-1-city")
            added.text = "Nantes"
            added.editingFinished()
            compare(mock.changes.length, 5)
            compare(mock.changes[4].value[1], { label: "work", city: "Nantes" }, "its label chosen before its words")
            wait(50)

            const emptied = root.find(card, "thingPart-places-1-city")
            emptied.text = ""
            emptied.editingFinished()
            compare(mock.changes.length, 6)
            compare(mock.changes[5].value.length, 1, "a place whose parts say nothing goes")
            compare(mock.changes[5].value[0].id, "p1")
        }

        // A client's billing address is one address (card-unity step 13b): its parts in fields, a
        // part changed writes it whole with the key a newer version wrote; one emptied is none
        // (null). Its identifiers: the value and « printed » each written with every other key; a
        // kind no list names shown as itself; one added takes the kind chosen before its value.
        // A person's phone's label typed keeps its id and order.
        function test_an_address_and_identifiers_keep_every_other_key() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.show({ kind: "routine", itemId: "structured" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.thingId === "structured", 5000)
            const card = host.thingCard
            tryVerify(() => root.find(card, "thingPart-billing.address-0-postcode") !== null, 2000)
            compare(root.find(card, "thingEntryLabel-billing.address-0"), null, "one address has no label")
            const postcode = root.find(card, "thingPart-billing.address-0-postcode")
            postcode.text = "10002"
            postcode.editingFinished()
            compare(mock.changes[0].field, "billing.address")
            compare(mock.changes[0].value, { lines: ["12 Example Street"], postcode: "10002", city: "New York", country: "US", newer: 1 })
            wait(50)

            const delivery = root.find(card, "thingPart-billing.delivery-0-city")
            delivery.text = " "
            delivery.editingFinished()
            compare(mock.changes[1].field, "billing.delivery")
            compare(mock.changes[1].value, null, "an address saying nothing is none")
            wait(50)

            const value = root.find(card, "thingIdValue-billing.ids-0")
            compare(value.text, "904 123 452")
            verify(!root.find(card, "thingIdPrinted-billing.ids-0").checked, "not printed, as held")
            value.text = "904 123 453"
            value.editingFinished()
            compare(mock.changes[2].field, "billing.ids")
            compare(mock.changes[2].value, [{ kind: "siren", value: "904 123 453", printed: false }, { kind: "duns", value: "X1", printed: true }])
            wait(50)
            const printed = root.find(card, "thingIdPrinted-billing.ids-0")
            printed.checked = true
            printed.clicked()
            compare(mock.changes[3].value[0], { kind: "siren", value: "904 123 453", printed: true })
            wait(50)
            const other = root.find(card, "thingIdKind-billing.ids-1")
            compare(other.displayText, "duns", "a kind no list names, as itself")
            other.activated(1)
            compare(mock.changes[4].value[1], { kind: "siret", value: "X1", printed: true })
            wait(50)

            root.find(root.find(card, "thingBlock-billing.ids"), "thingAddLine").clicked()
            tryVerify(() => root.find(card, "thingIdValue-billing.ids-2") !== null, 2000, "an identifier added")
            root.find(card, "thingIdKind-billing.ids-2").activated(2)
            compare(mock.changes.length, 5, "a kind alone writes nothing")
            const added = root.find(card, "thingIdValue-billing.ids-2")
            added.text = "FR12904123453"
            added.editingFinished()
            compare(mock.changes[5].value[2], { kind: "vat", value: "FR12904123453", printed: true }, "its kind chosen before, printed unless said")
            wait(50)

            const phone = root.find(card, "thingLineLabel-phones-0")
            phone.editText = "Bureau"
            phone.accepted()
            compare(mock.changes[6].field, "phones")
            compare(mock.changes[6].value, [{ id: "t1", label: "Bureau", value: "01 23 45 67 89", order: 0 }, { id: "t2", label: "work", lines: ["Standard"], city: "Lyon", order: 1 }], "a label typed, its id and order kept")
            wait(50)
            // A line's words changed: the entry with no value is kept, known by its parts (R56-6).
            const number = root.find(card, "thingLine-phones-0")
            number.text = "01 23 45 67 80"
            number.editingFinished()
            compare(mock.changes[7].value.length, 2, "the entry in parts is not dropped")
            compare(mock.changes[7].value[1], { id: "t2", label: "work", lines: ["Standard"], city: "Lyon", order: 1 })
            compare(card.wordsOf(card.spots.find(s => s.field === "phones"), mock.changes[7].value), "01 23 45 67 80, Standard, Lyon", "said by its parts")
        }

        // A birthday without its year (the owner's decision of 25 December 2026): « Sans l’année »
        // in its day's editor; ticked on a whole day, its day and month alone are written; a
        // day without its year shows as such, its tick ticked.
        function test_a_birthday_without_its_year() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.show({ kind: "routine", itemId: "structured" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.thingId === "structured", 5000)
            const card = host.thingCard
            const pill = root.find(card, "thingPill-birthday")
            verify(pill !== null && pill.visible)
            pill.clicked()
            tryVerify(() => card.editing !== null && card.editing.field === "birthday", 2000)
            const overlay = card.Overlay.overlay
            tryVerify(() => root.find(overlay, "thingNoYear") !== null, 2000)
            const tick = root.find(overlay, "thingNoYear")
            verify(tick.visible, "offered on a birthday")
            verify(!tick.checked, "a whole day")
            compare(root.find(overlay, "dateText").text, "1984-05-12")
            tick.checked = true
            tick.clicked()
            compare(mock.changes.length, 1)
            compare(mock.changes[0].field, "birthday")
            compare(mock.changes[0].value, "--05-12", "its day and month alone")
            compare(card.wordsOf(card.spots.find(s => s.field === "birthday"), "--05-12"), "12 mai", "said by its day and month")
            tryCompare(root.find(overlay, "dateText"), "text", "--05-12")
            card.editAnchor = card
            wait(50)
            card.editing = null
            pill.clicked()
            tryVerify(() => card.editing !== null && root.find(overlay, "thingNoYear") !== null, 2000)
            verify(root.find(overlay, "thingNoYear").checked, "a day without its year, ticked")

            // No other day offers it.
            verify(host.show({ kind: "project", itemId: "p1" }))
            tryVerify(() => host.thingCard.kind === "project" && host.thingCard.there, 5000)
            host.thingCard.addDetail("")
            tryVerify(() => root.find(host.thingCard, "thingAll-look_again") !== null, 2000)
            compare(root.find(root.find(host.thingCard, "thingAll-look_again"), "thingNoYear").visible, false, "a project's day keeps its year")
        }

        // At a phone's 412 points in French: a place's and an identifier's fields within the card.
        function test_structured_entries_fit_a_phone() {
            win.width = 412
            win.height = 891
            root.compact = true
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.show({ kind: "routine", itemId: "structured" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && root.find(host.thingCard, "thingIdPrinted-billing.ids-1") !== null, 5000)
            const card = host.thingCard
            waitForRendering(card)
            const edge = card.mapToItem(null, card.width, 0).x
            const fields = root.all(card, c => /^thing(Part|EntryLabel|IdKind|IdValue|IdPrinted|LineLabel)-/.test(c.objectName || "") && c.visible)
            verify(fields.length >= 18, "every part, label, kind, value and tick: " + fields.length)
            for (const item of fields)
                verify(item.mapToItem(null, item.width, 0).x <= edge + 0.5, item.objectName + " ends inside the card")
        }

        // A client on the side card (card-unity step 13c; moved from the profile form's test): its
        // type, its billing address and delivery, an identifier left unprinted and one of a kind
        // no list names, each as held; a field changed is one order of that field alone; Delete
        // goes to the forms' thread, which keeps a client with invoices (`clientcard`).
        function test_a_client_opens_on_the_side_card() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.thingKinds.indexOf("client") >= 0, "the host knows clients")
            verify(host.show({ kind: "client", itemId: "c1" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === "client" && root.find(host.thingCard, "thingIdPrinted-billing.ids-1") !== null, 5000)
            const card = host.thingCard
            compare(card.title, "Fernhill Library")
            compare(root.find(card, "thingPill-billing.kind").word, mock.text("invoices-client-kind-public"), "a public body")
            compare(root.find(card, "thingPill-cards").word, "Fernhill")
            compare(root.find(card, "thingPart-billing.address-0-city").text, "Lyon")
            compare(root.find(card, "thingPart-billing.address-0-country").text, "FR")
            compare(root.find(card, "thingPart-billing.delivery-0-lines").text, "Entrepôt", "its delivery, as held")
            verify(!root.find(card, "thingIdPrinted-billing.ids-0").checked, "unprinted, as held")
            compare(root.find(card, "thingIdKind-billing.ids-1").displayText, "ridet", "a kind no list names, as itself")
            compare(root.find(card, "thingPill-billing.email").word, mock.text("clients-email") + " billing@example.org")
            compare(mock.changes.length, 0, "nothing written by reading")

            card.change(card.spots.find(s => s.field === "billing.email"), "accounts@example.org")
            compare(mock.changes.length, 1)
            compare([mock.changes[0].kind, mock.changes[0].id, mock.changes[0].field, mock.changes[0].value], ["client", "c1", "billing.email", "accounts@example.org"], "that field alone")
            compare(card.thing.record.billing.ids[0].printed, false, "the rest as held")
            verify(card.deletable)
            card.deleteAsked()
            compare(mock.removed, ["c1"])
        }

        // At a phone's 412 points in French, every detail shown: a client's card within its width.
        function test_a_client_s_card_fits_a_phone() {
            win.width = 412
            win.height = 891
            root.compact = true
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.show({ kind: "client", itemId: "c1" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && root.find(host.thingCard, "thingIdPrinted-billing.ids-1") !== null, 5000)
            const card = host.thingCard
            card.addDetail("")
            waitForRendering(card)
            const edge = card.mapToItem(null, card.width, 0).x
            const shown = root.all(card, c => /^thing(Pill|Part|IdKind|IdValue|IdPrinted|All)-/.test(c.objectName || "") && c.visible)
            verify(shown.length >= 15, "pills, parts and identifiers: " + shown.length)
            for (const item of shown)
                verify(item.mapToItem(null, item.width, 0).x <= edge + 0.5, item.objectName + " ends inside the card")
        }

        // Every way that opened the client profile's form opens the client's side card: a
        // contact's « Modifier », a project's, « Ajouter ▸ Client »; the form is gone.
        function test_every_opener_of_a_client_opens_its_card() {
            const contacts = root.read("../../qml/ContactBlock.qml")
            const projects = root.read("../../qml/ProjectsPage.qml")
            const main = root.read("../../qml/main.qml")
            for (const [name, code] of [["ContactsPage", contacts], ["ProjectsPage", projects], ["main", main]])
                verify(code.indexOf("ClientProfileDialog") < 0 && code.indexOf("profileForm") < 0, name + ": the form is gone")
            verify(contacts.indexOf("onClicked: block.window.openClient(block.clientProfile)") >= 0, "a contact's « Modifier »")
            verify(projects.indexOf("onClicked: page.window.openClient(page.profile)") >= 0, "a project's")
            // « Ajouter ▸ Client » asks its profile off the window's thread, then opens it (review 59 R59-6),
            // by a kind of its own: Contacts' line asks `client-profile` (review 61 R61-2).
            const added = main.split("} else if (kind === \"client\") {")[1].split("} else if")[0]
            verify(added.indexOf("sioul.askSaid(\"client-open\", window.clientAsked)") >= 0 && added.indexOf("clientProfile(") < 0, "« Ajouter ▸ Client »: " + added)
            verify(added.indexOf("tie: fill.tie") >= 0, "tied to what it was added from (R59-9)")
            const answered = main.split("key !== \"client-open \" + window.clientAsked")[1].split("\n        }\n")[0]
            verify(answered.indexOf("window.openClient(JSON.parse(answer || \"{}\"), window.clientFrom)") >= 0, answered)
            const opener = main.split("    function openClient(profile, from) {")[1].split("\n    }\n")[0]
            verify(opener.indexOf("kind: \"client\", itemId: profile.card") >= 0 && opener.indexOf("cardHost.startNew(\"client\", fill)") >= 0 && opener.indexOf("fill.tie = from.tie") >= 0, opener)
            verify(contacts.indexOf("sioul.clientProfile(") < 0 && contacts.indexOf("kind: \"client-profile\"") >= 0, "a contact's card asks it")
        }

        // An address nobody changed is never written (review 57 R57-1): a street and a text that
        // hold a no-break space, focused then left, write nothing; Tab leaves a street or a
        // text for the next field, never typed into it.
        function test_an_address_nobody_edited_is_never_rewritten() {
            const held = root.structuredRecord()
            held.places[0].lines = ["1\u00a0rue de l'Exemple", "Bâtiment B"]
            mock.structured = held
            const host = createTemporaryObject(hostComponent, win.contentItem)
            win.requestActivate()
            tryVerify(() => win.active, 2000, "the card's window in front")
            verify(host.show({ kind: "routine", itemId: "structured" }))
            // The text's own area, the one shown (review 59 R59-7: every block holds a hidden one).
            const shownText = () => root.all(host.thingCard, c => c.objectName === "thingText" && c.visible)[0]
            tryVerify(() => host.thingCard !== null && host.thingCard.there && root.find(host.thingCard, "thingPart-places-0-lines") !== null && shownText() !== undefined, 5000)
            const card = host.thingCard
            const street = root.find(card, "thingPart-places-0-lines")
            const note = shownText()
            compare(note.held, "Porte\u00a0B, code 12", "the note's own area, its text held with a no-break space")
            verify(note.text.indexOf("Porte") === 0, "shown: " + note.text)
            street.forceActiveFocus()
            root.find(card, "thingPart-places-0-city").forceActiveFocus()
            note.forceActiveFocus()
            root.find(card, "thingPart-places-0-city").forceActiveFocus()
            wait(50)
            compare(mock.changes.length, 0, "focused and left: nothing written")

            street.forceActiveFocus()
            keyClick(Qt.Key_Tab)
            tryVerify(() => root.find(card, "thingPart-places-0-postcode").activeFocus, 2000, "Tab goes on to the postcode")
            verify(street.text.indexOf("\t") < 0, "no tab typed into the street")
            note.forceActiveFocus()
            keyClick(Qt.Key_Tab)
            tryVerify(() => !note.activeFocus, 2000, "Tab leaves the text")
            verify(note.text.indexOf("\t") < 0, "no tab typed into the text")
            note.forceActiveFocus()
            keyClick(Qt.Key_Backtab)
            tryVerify(() => !note.activeFocus, 2000, "Shift+Tab leaves it backwards")
            street.forceActiveFocus()
            keyClick(Qt.Key_Backtab)
            tryVerify(() => !street.activeFocus, 2000, "Shift+Tab leaves the street backwards")
            verify(note.text.indexOf("\t") < 0 && street.text.indexOf("\t") < 0, "no tab typed")
            wait(50)
            compare(mock.changes.length, 0, "tabbed through: nothing written")

            // A hidden area of another editor never writes, even given words and left.
            const hidden = root.all(card, c => c.objectName === "thingText" && !c.visible)[0]
            verify(hidden !== undefined, "a hidden area")
            hidden.text = "X"
            hidden.editingFinished()
            wait(50)
            compare(mock.changes.length, 0, "a hidden area wrote nothing")
            // The text's own area writes what was typed, and only that field.
            note.forceActiveFocus()
            note.text = "Entrée C"
            root.find(card, "thingPart-places-0-city").forceActiveFocus()
            tryVerify(() => mock.changes.length === 1, 2000, "the note written once")
            compare([mock.changes[0].field, mock.changes[0].value], ["note", "Entrée C"])
            mock.changes = []

            // Words changed are written, the street one a line.
            street.text = "2 rue de l'Exemple"
            street.editingFinished()
            compare(mock.changes.length, 1)
            compare(mock.changes[0].value[0].lines, ["2 rue de l'Exemple"])
        }

        // Tab after a part is written goes on to the next part (review 57 R57-3): the entries are
        // not made again by a write, so the focus stays where Tab put it.
        function test_tab_after_a_write_goes_on() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            win.requestActivate()
            tryVerify(() => win.active, 2000, "the card's window in front")
            verify(host.show({ kind: "routine", itemId: "structured" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && root.find(host.thingCard, "thingPart-places-0-postcode") !== null, 5000)
            const card = host.thingCard
            const postcode = root.find(card, "thingPart-places-0-postcode")
            postcode.forceActiveFocus()
            postcode.selectAll()
            keyClick(Qt.Key_7)
            keyClick(Qt.Key_Tab)
            tryCompare(mock.changes, "length", 1)
            wait(100)
            verify(root.find(card, "thingPart-places-0-city").activeFocus, "the city has the focus after the postcode is written")
            compare(mock.changes[0].value[0].postcode, "7")
            const value = root.find(card, "thingIdValue-billing.ids-0")
            value.forceActiveFocus()
            value.selectAll()
            keyClick(Qt.Key_5)
            keyClick(Qt.Key_Tab)
            tryCompare(mock.changes, "length", 2)
            wait(100)
            verify(root.find(card, "thingIdPrinted-billing.ids-0").activeFocus, "its tick has the focus after the value is written")
        }

        // Review 72 R72-S1 (a): a label typed in a line's label box is words typed in that line:
        // the card's reads wait for it; another device replaces the line meanwhile, the count
        // kept: refused as it is left, nothing sent, never onto the other line, the box showing
        // the line as read; typed again with nothing changed, written onto its own line.
        function test_a_label_typed_never_goes_onto_another_line() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            win.requestActivate()
            tryVerify(() => win.active, 2000, "the card's window in front")
            verify(host.show({ kind: "routine", itemId: "labelled" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.thingId === "labelled", 5000)
            const card = host.thingCard
            tryVerify(() => root.find(card, "thingLine-emails-1") !== null, 2000)
            const reread = () => mock.answered(card.cardAsk.kind + " " + card.cardAsk.args, mock.ask(card.cardAsk.kind, card.cardAsk.args))
            mock.status = ""
            let label = root.find(card, "thingLineLabel-emails-0")
            mouseClick(label.contentItem)
            verify(label.activeFocus, "the label box's words in reach of the keys")
            keyClick(Qt.Key_End)
            keyClick(Qt.Key_X)
            compare(label.editText, mock.text("label-work") + "x")
            compare(card.typing.part, "label", "a label typed is words typed")
            // Another device puts zed in ada's place, the same label, the count kept.
            mock.labelled = { title: "Ada", emails: [{ label: "work,pref", value: "zed@example.org" }, { label: "home", value: "bea@example.org" }] }
            reread()
            wait(50)
            compare(card.thing.record.emails[0].value, "ada@example.org", "not shown while a label is typed")
            root.find(card, "thingLine-emails-1").forceActiveFocus()
            compare(mock.changes.length, 0, "never written onto zed")
            compare(mock.status, mock.text("card-changed-since"))
            compare(card.typing, null)
            compare(card.thing.record.emails[0].value, "zed@example.org", "shown as read")
            label = root.find(card, "thingLineLabel-emails-0")
            compare(label.editText, label.currentText, "the label shown as read")
            compare(label.displayText, mock.text("label-work"))
            // Typed again, nothing changed meanwhile: onto its own line.
            mouseClick(label.contentItem)
            keyClick(Qt.Key_End)
            keyClick(Qt.Key_Y)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1)
            compare(mock.changes[0].value, [{ label: mock.text("label-work") + "y", value: "zed@example.org" }, { label: "home", value: "bea@example.org" }])
            compare(card.typing, null)
        }

        // Review 73 R73-3 (probe PT): a label typed, typed back as it was, then left: nothing
        // written, and the typing ends, so the card's next read is shown at once rather than
        // held back for good.
        function test_a_label_typed_back_then_left_holds_back_no_read() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            win.requestActivate()
            tryVerify(() => win.active, 2000, "the card's window in front")
            verify(host.show({ kind: "routine", itemId: "labelled" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.thingId === "labelled", 5000)
            const card = host.thingCard
            tryVerify(() => root.find(card, "thingLine-emails-1") !== null, 2000)
            const reread = () => mock.answered(card.cardAsk.kind + " " + card.cardAsk.args, mock.ask(card.cardAsk.kind, card.cardAsk.args))
            const label = root.find(card, "thingLineLabel-emails-0")
            mouseClick(label.contentItem)
            verify(label.activeFocus, "the label box's words in reach of the keys")
            keyClick(Qt.Key_End)
            keyClick(Qt.Key_X)
            compare(card.typing.part, "label", "a label typed is words typed")
            keyClick(Qt.Key_Backspace)
            compare(label.editText, label.currentText, "typed back as it was")
            root.find(card, "thingLine-emails-1").forceActiveFocus()
            compare(mock.changes.length, 0, "nothing written")
            compare(card.typing, null, "the typing ended")
            // Another device changes the second address: shown at once.
            mock.labelled = { title: "Ada", emails: [mock.labelled.emails[0], { label: "home", value: "zz@example.org" }] }
            root.find(card, "thingLine-emails-1").focus = false
            reread()
            tryVerify(() => card.thing.record.emails[1].value === "zz@example.org", 2000, "read at once")
            compare(card.parked, null)
        }

        // Review 72 R72-S1 (b): an identifier being typed is words typed: a read that comes
        // meanwhile waits, so the digit typed stays and is written; an identifier put before it
        // elsewhere: refused at Enter, nothing sent, the identifiers shown as read.
        function test_an_identifier_typed_is_not_set_back_by_a_read() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            win.requestActivate()
            tryVerify(() => win.active, 2000, "the card's window in front")
            verify(host.show({ kind: "routine", itemId: "structured" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.thingId === "structured", 5000)
            const card = host.thingCard
            tryVerify(() => root.find(card, "thingIdValue-billing.ids-1") !== null, 2000)
            const reread = () => mock.answered(card.cardAsk.kind + " " + card.cardAsk.args, mock.ask(card.cardAsk.kind, card.cardAsk.args))
            mock.status = ""
            const second = root.find(card, "thingIdValue-billing.ids-1")
            second.forceActiveFocus()
            second.cursorPosition = second.text.length
            keyClick(Qt.Key_2)
            compare(second.text, "X12")
            // Read again meanwhile, its identifiers as they were (its title changed elsewhere).
            mock.structured = Object.assign({}, mock.structured, { title: "Lou B." })
            reread()
            wait(50)
            compare(second.text, "X12", "the digit typed stays")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1)
            compare(mock.changes[0].value, [{ kind: "siren", value: "904 123 452", printed: false }, { kind: "duns", value: "X12", printed: true }])
            compare(card.thing.title, "Lou B.", "the read shown")
            wait(50)
            reread()
            tryVerify(() => card.thing.record.billing.ids[1].value === "X12", 2000)
            // An identifier put before it elsewhere while a digit is typed: refused, nothing sent.
            mock.changes = []
            second.cursorPosition = second.text.length
            keyClick(Qt.Key_3)
            const billing = Object.assign({}, mock.structured.billing, { ids: [{ kind: "vat", value: "FR1", printed: true }].concat(mock.structured.billing.ids) })
            mock.structured = Object.assign({}, mock.structured, { billing: billing })
            reread()
            wait(50)
            compare(second.text, "X123", "not set back while typed")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 0, "never written over another identifier")
            compare(mock.status, mock.text("card-changed-since"))
            tryVerify(() => root.find(card, "thingIdValue-billing.ids-2") !== null, 2000)
            wait(50)
            compare([0, 1, 2].map(i => root.find(card, "thingIdValue-billing.ids-" + i).text), ["FR1", "904 123 452", "X12"], "shown as read")
            compare(mock.changes.length, 0)
            // Review 73 R73-N5: another identifier changed elsewhere, its own still there as it
            // was: Enter keeps the digit typed in its row, the caret there; Enter again writes it
            // over the identifiers as read.
            const third = root.find(card, "thingIdValue-billing.ids-2")
            third.forceActiveFocus()
            third.cursorPosition = third.text.length
            keyClick(Qt.Key_4)
            const changed = Object.assign({}, mock.structured.billing, { ids: [{ kind: "vat", value: "FR2", printed: true }].concat(mock.structured.billing.ids.slice(1)) })
            mock.structured = Object.assign({}, mock.structured, { billing: changed })
            reread()
            wait(50)
            mock.status = ""
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 0)
            compare(mock.status, mock.text("card-changed-since-kept"))
            compare(root.find(card, "thingIdValue-billing.ids-0").text, "FR2", "shown as read")
            compare(third.text, "X124", "the digit kept in its row")
            verify(third.activeFocus, "the caret there")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1)
            compare(mock.changes[0].value.map(i => i.value), ["FR2", "904 123 452", "X124"])
        }

        // The structured stand-in shown, its writer laying out what it writes (a city in capitals,
        // an identifier's letters apart from its digits), its answers held until given.
        function laidOutCard() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            win.requestActivate()
            tryVerify(() => win.active, 2000, "the card's window in front")
            verify(host.show({ kind: "routine", itemId: "structured" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.thingId === "structured", 5000)
            const card = host.thingCard
            tryVerify(() => root.find(card, "thingIdValue-billing.ids-1") !== null && root.find(card, "thingPart-places-0-city") !== null, 2000)
            mock.layOut = (field, value) => field === "places" ? value.map(p => Object.assign({}, p, { city: String(p.city).toUpperCase() }))
                                                               : field === "billing.ids" ? value.map(i => Object.assign({}, i, { value: String(i.value).replace(/^([A-Z]+)(\d)/, "$1-$2") })) : value
            mock.holdAnswers = true
            mock.status = ""
            return card
        }

        // Review 78 R78-3 (mutation F): « 1 » written in a place's city, then in an identifier's
        // value; « 2 » typed in the same field before the write's answer; the answer and its read
        // lay the field out the writer's way. Left, the field writes its words: the rows the read
        // updates as it is shown never set them back (the `showing` guards of a place's part and
        // of an identifier's value; a street's is tst_contactcard's, on an address).
        function test_a_part_and_an_identifier_just_written_typed_again_keep_their_words() {
            const card = laidOutCard()
            const reread = () => mock.answered(card.cardAsk.kind + " " + card.cardAsk.args, mock.ask(card.cardAsk.kind, card.cardAsk.args))
            const typedAgain = name => {
                const item = root.find(card, name)
                item.forceActiveFocus()
                item.cursorPosition = item.text.length
                keyClick(Qt.Key_1)
                keyClick(Qt.Key_Return)
                keyClick(Qt.Key_2)
                compare(card.typing.field, name.indexOf("places") >= 0 ? "places" : "billing.ids", name + ": typed again")
                mock.answerHeld()
                reread()
                tryVerify(() => card.parked !== null, 2000, name + ": the read waits")
                item.focus = false
                return item
            }
            const city = typedAgain("thingPart-places-0-city")
            compare(mock.changes.map(c => c.value[0].city), ["Paris1", "Paris12"], "the city's words written, never set back")
            compare(mock.status, "")
            mock.answerHeld()
            reread()
            tryVerify(() => city.text === "PARIS12", 2000, "read back as the file holds it")
            mock.changes = []
            const value = typedAgain("thingIdValue-billing.ids-1")
            compare(mock.changes.map(c => c.value[1].value), ["X11", "X112"], "the identifier's words written, never set back")
            compare(mock.status, "")
            mock.answerHeld()
            reread()
            tryVerify(() => value.text === "X-112", 2000, "read back as the file holds it")
        }

        // Review 78 R78-3 (mutation E), review 76 R76-5 on an identifier: its value written, its
        // kind's list opened before the write's answer, which lays the value out the writer's
        // way. Its own identifier as written has not moved: the kind chosen is written onto it.
        function test_a_kind_chosen_after_its_own_identifier_came_back_laid_out_is_written() {
            const card = laidOutCard()
            const value = root.find(card, "thingIdValue-billing.ids-1")
            value.forceActiveFocus()
            value.cursorPosition = value.text.length
            keyClick(Qt.Key_3)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "the value written")
            const box = root.find(card, "thingIdKind-billing.ids-1")
            box.popup.open()
            verify(box.openedOn !== "", "the list open on its identifier as sent")
            mock.answerHeld()
            tryVerify(() => card.thing.record.billing.ids[1].value === "X-13", 2000, "taken as written")
            box.activated(box.model.indexOf("SIRET"))
            box.popup.close()
            compare(mock.changes.length, 2, "its own identifier: the kind written")
            compare(mock.status, "")
            compare(mock.changes[1].value[1], { kind: "siret", value: "X-13", printed: true })
        }

        // Review 74 R74-1 (probes PUi, PUe): an identifier's value and a place's city typed and
        // taken back, so each says what it held, while another device puts one before it; Enter.
        // The read is shown, the rows made again, and the old row writes nothing over the list.
        function test_an_identifier_and_a_place_typed_back_write_nothing_over_a_list_changed() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            win.requestActivate()
            tryVerify(() => win.active, 2000, "the card's window in front")
            verify(host.show({ kind: "routine", itemId: "structured" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && root.find(host.thingCard, "thingPart-places-0-city") !== null && root.find(host.thingCard, "thingIdValue-billing.ids-1") !== null, 5000)
            const card = host.thingCard
            const reread = () => mock.answered(card.cardAsk.kind + " " + card.cardAsk.args, mock.ask(card.cardAsk.kind, card.cardAsk.args))
            mock.status = ""
            mock.changes = []
            // PUi: the second identifier.
            const ids = mock.structured.billing.ids
            const second = root.find(card, "thingIdValue-billing.ids-1")
            second.forceActiveFocus()
            second.cursorPosition = second.text.length
            keyClick(Qt.Key_7)
            keyClick(Qt.Key_Backspace)
            compare(card.typing.part, "value", "the words still typed")
            mock.structured = Object.assign({}, mock.structured, { billing: Object.assign({}, mock.structured.billing, { ids: [{ kind: "vat", value: "FR9", printed: true }].concat(ids) }) })
            reread()
            tryVerify(() => card.parked !== null, 2000, "the read waits")
            keyClick(Qt.Key_Return)
            tryVerify(() => root.find(card, "thingIdValue-billing.ids-2") !== null, 2000, "the identifiers as read")
            wait(50)
            compare(mock.changes.length, 0, "no identifier written over another")
            compare(card.typing, null)
            compare([0, 1, 2].map(i => root.find(card, "thingIdValue-billing.ids-" + i).text), ["FR9", ids[0].value, ids[1].value])
            // PUe: the first place's city.
            const places = mock.structured.places
            const city = root.find(card, "thingPart-places-0-city")
            city.forceActiveFocus()
            city.cursorPosition = city.text.length
            keyClick(Qt.Key_X)
            keyClick(Qt.Key_Backspace)
            compare(card.typing.part, "city", "the words still typed")
            const before = { id: "p0", label: "work", name: "Atelier Zz", lines: ["2 allée Zz"], postcode: "69001", city: "Lyon", state: "", country: "FR", order: 0 }
            mock.structured = Object.assign({}, mock.structured, { places: [before].concat(places) })
            reread()
            tryVerify(() => card.parked !== null, 2000, "the read waits")
            keyClick(Qt.Key_Return)
            tryVerify(() => root.find(card, "thingPart-places-1-city") !== null, 2000, "the places as read")
            wait(50)
            compare(mock.changes.length, 0, "no place written over another")
            compare(card.typing, null)
            compare([0, 1].map(i => root.find(card, "thingPart-places-" + i + "-city").text), ["Lyon", places[0].city])
        }

        // Review 75 R75-1 (probes PK, PLp): an identifier's kind list and a place's label list
        // open, nothing typed, another device swaps the two entries meanwhile (the count kept:
        // the same box, the read shown at once under the list); a choice then writes nothing,
        // said, never onto the entry that took the row, and the box shows that entry as read.
        // Opened again, with only the other entry changed meanwhile, the list's choice goes to the
        // entry it shows. Each choice is the box's `activated`, the list still open, as a click
        // in the list gives it (a synthesized click on the list's line is not always delivered
        // under the test's window).
        function test_a_choice_after_the_entries_moved_under_its_list_writes_nothing() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            win.requestActivate()
            tryVerify(() => win.active, 2000, "the card's window in front")
            verify(host.show({ kind: "routine", itemId: "structured" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there, 5000)
            const card = host.thingCard
            const reread = () => mock.answered(card.cardAsk.kind + " " + card.cardAsk.args, mock.ask(card.cardAsk.kind, card.cardAsk.args))
            const iA = { kind: "siren", value: "111", printed: true }, iB = { kind: "siren", value: "222", printed: true }
            const pA = { id: "pa", label: "", name: "Aa", lines: ["1 rue Aa"], postcode: "75011", city: "Paris", state: "", country: "FR", order: 0 }
            const pB = { id: "pb", label: "", name: "Bb", lines: ["1 rue Bb"], postcode: "69001", city: "Lyon", state: "", country: "FR", order: 1 }
            const billing = ids => Object.assign({}, mock.structured.billing, { ids: ids })
            mock.structured = Object.assign({}, mock.structured, { places: [pA, pB], billing: billing([iA, iB]) })
            reread()
            tryVerify(() => root.find(card, "thingIdValue-billing.ids-1") !== null && root.find(card, "thingIdValue-billing.ids-1").text === "222" && root.find(card, "thingPart-places-1-city").text === "Lyon", 3000)
            mock.changes = []
            mock.status = ""

            // From the open list, as a click: the choice, then the list closed.
            const choose = (box, at) => {
                verify(box.popup.visible, "chosen from the open list")
                box.activated(at)
                box.popup.close()
                tryVerify(() => !box.popup.visible, 2000, "the list closed")
            }

            // PK: 222's kind list open, the identifiers swapped; « vat » chosen.
            const kind = root.find(card, "thingIdKind-billing.ids-1")
            kind.popup.open()
            tryVerify(() => kind.popup.opened, 2000, "222's list open")
            mock.structured = Object.assign({}, mock.structured, { billing: billing([iB, iA]) })
            reread()
            tryVerify(() => root.find(card, "thingIdValue-billing.ids-1").text === "111", 2000, "the read shown under the open list")
            compare(root.find(card, "thingIdKind-billing.ids-1"), kind, "the same box")
            choose(kind, 2)
            wait(50)
            compare(mock.changes.length, 0, "the kind chosen for 222 never written onto 111")
            compare(mock.status, mock.text("card-changed-since"))
            compare(kind.currentIndex, 0, "111's kind (siren, the list's first) shown as read")
            // Opened again on 111; another device stops printing 222 meanwhile: 111 takes « vat ».
            mock.status = ""
            kind.popup.open()
            tryVerify(() => kind.popup.opened, 2000, "111's list open")
            const iBNow = Object.assign({}, iB, { printed: false })
            mock.structured = Object.assign({}, mock.structured, { billing: billing([iBNow, iA]) })
            reread()
            tryVerify(() => root.find(card, "thingIdPrinted-billing.ids-0").checked === false, 2000, "the read shown under the open list")
            choose(kind, 2)
            compare(mock.changes.length, 1, "the kind written")
            compare(mock.changes[0].field, "billing.ids")
            compare(mock.changes[0].value, [iBNow, { kind: "vat", value: "111", printed: true }], "onto 111, 222 as read")
            compare(mock.status, "")
            wait(50)

            // PLp: pb's label list open, the places swapped; « work » chosen.
            mock.changes = []
            const label = root.find(card, "thingEntryLabel-places-1")
            const work = label.labels.findIndex(o => o.value === "work")
            verify(work >= 0, "work offered")
            label.popup.open()
            tryVerify(() => label.popup.opened, 2000, "pb's list open")
            mock.structured = Object.assign({}, mock.structured, { places: [pB, pA] })
            reread()
            tryVerify(() => root.find(card, "thingPart-places-1-city").text === "Paris", 2000, "the read shown under the open list")
            compare(root.find(card, "thingEntryLabel-places-1"), label, "the same box")
            choose(label, work)
            wait(50)
            compare(mock.changes.length, 0, "the label chosen for pb never written onto pa")
            compare(mock.status, mock.text("card-changed-since"))
            compare(label.currentIndex, label.labels.findIndex(o => o.value === ""), "pa's label shown as read")
            compare(label.editText, label.currentText)
            // Opened again on pa; another device moves pb to another city meanwhile: pa takes « work ».
            mock.status = ""
            label.popup.open()
            tryVerify(() => label.popup.opened, 2000, "pa's list open")
            const pBNow = Object.assign({}, pB, { city: "Lyon 2e" })
            mock.structured = Object.assign({}, mock.structured, { places: [pBNow, pA] })
            reread()
            tryVerify(() => root.find(card, "thingPart-places-0-city").text === "Lyon 2e", 2000, "the read shown under the open list")
            choose(label, work)
            compare(mock.changes.length, 1, "the label written")
            compare(mock.changes[0].field, "places")
            compare(mock.changes[0].value.map(p => p.id + " " + p.label + " " + p.city), ["pb  Lyon 2e", "pa work Paris"], "onto pa, pb as read")
            compare(mock.status, "")
        }

        // The structured card with two identifiers [111 siren, 222 vat], two places [pa work,
        // pb ""] and two numbers [t1 mobile, t2 ""]; `put` gives a field another device's lines
        // and shows them, as a read arriving (reviews 75 and 76).
        function cardWithTwoOfEach() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            win.requestActivate()
            tryVerify(() => win.active, 2000, "the card's window in front")
            verify(host.show({ kind: "routine", itemId: "structured" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there, 5000)
            const card = host.thingCard
            const two = {
                ids: [{ kind: "siren", value: "111", printed: true }, { kind: "vat", value: "222", printed: true }],
                places: [{ id: "pa", label: "work", name: "Aa", lines: ["1 rue Aa"], postcode: "75011", city: "Paris", state: "", country: "FR", order: 0 },
                         { id: "pb", label: "", name: "Bb", lines: ["1 rue Bb"], postcode: "69001", city: "Lyon", state: "", country: "FR", order: 1 }],
                phones: [{ id: "t1", label: "mobile", value: "0611", order: 0 }, { id: "t2", label: "", value: "0622", order: 1 }]
            }
            const put = (field, lines) => {
                if (field === "ids")
                    mock.structured = Object.assign({}, mock.structured, { billing: Object.assign({}, mock.structured.billing, { ids: lines }) })
                else {
                    const o = {}
                    o[field] = lines
                    mock.structured = Object.assign({}, mock.structured, o)
                }
                mock.answered(card.cardAsk.kind + " " + card.cardAsk.args, mock.ask(card.cardAsk.kind, card.cardAsk.args))
            }
            put("ids", two.ids)
            put("places", two.places)
            put("phones", two.phones)
            tryVerify(() => root.find(card, "thingIdValue-billing.ids-1") !== null && root.find(card, "thingIdValue-billing.ids-1").text === "222"
                      && root.find(card, "thingPart-places-1-city") !== null && root.find(card, "thingPart-places-1-city").text === "Lyon"
                      && root.find(card, "thingLine-phones-1") !== null && root.find(card, "thingLine-phones-1").text === "0622", 3000)
            mock.changes = []
            mock.status = ""
            // The second line's row shows the first's after `swap(field)`.
            const swap = field => put(field, (field === "ids" ? two.ids : two[field]).slice().reverse())
            const shows = {
                ids: v => root.find(card, "thingIdValue-billing.ids-1").text === v,
                places: v => root.find(card, "thingPart-places-1-city").text === v,
                phones: v => root.find(card, "thingLine-phones-1").text === v
            }
            return { card: card, two: two, put: put, swap: swap, shows: shows }
        }

        // Review 76 R76-1: the choice made from a list opened on one line, when another device
        // put another line in that row meanwhile, is refused and said even when it equals that
        // other line's own label or kind: nothing written, never silently dropped.
        function test_a_choice_moved_under_its_list_is_refused_even_the_new_lines_own() {
            const c = cardWithTwoOfEach()
            const card = c.card
            const refused = what => {
                wait(50)
                compare(mock.changes.length, 0, what + ": nothing written")
                compare(mock.status, mock.text("card-changed-since"), what + ": said")
                mock.status = ""
            }

            // S1: 222's kind list open, the identifiers swapped; « SIREN », 111's own kind.
            const kind = root.find(card, "thingIdKind-billing.ids-1")
            kind.popup.open()
            tryVerify(() => kind.popup.opened, 2000, "222's list open")
            c.swap("ids")
            tryVerify(() => c.shows.ids("111"), 2000, "the read shown under the open list")
            kind.activated(0)
            kind.popup.close()
            tryVerify(() => !kind.popup.visible, 2000)
            refused("S1")
            compare(kind.currentIndex, 0, "S1: 111's kind shown")

            // S2: pb's label list open, the places swapped; « work », pa's own label.
            const place = root.find(card, "thingEntryLabel-places-1")
            place.popup.open()
            tryVerify(() => place.popup.opened, 2000, "pb's list open")
            c.swap("places")
            tryVerify(() => c.shows.places("Paris"), 2000, "the read shown under the open list")
            place.activated(place.labels.findIndex(o => o.value === "work"))
            place.popup.close()
            tryVerify(() => !place.popup.visible, 2000)
            refused("S2")

            // S3: t2's label list open, the numbers swapped; « mobile », t1's own label.
            const phone = root.find(card, "thingLineLabel-phones-1")
            phone.popup.open()
            tryVerify(() => phone.popup.opened, 2000, "t2's list open")
            c.swap("phones")
            tryVerify(() => c.shows.phones("0611"), 2000, "the read shown under the open list")
            phone.activated(phone.labels.findIndex(o => o.value === "mobile"))
            phone.popup.close()
            tryVerify(() => !phone.popup.visible, 2000)
            refused("S3")

            // K2: by the keys, pb's label list open (« — »), the places swapped; Down, Down
            // (« work », pa's own), Return.
            c.put("places", c.two.places)
            tryVerify(() => c.shows.places("Lyon"), 2000)
            mock.changes = []
            place.forceActiveFocus()
            place.popup.open()
            tryVerify(() => place.popup.opened, 2000, "pb's list open")
            c.swap("places")
            tryVerify(() => c.shows.places("Paris"), 2000, "the read shown under the open list")
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
            tryVerify(() => !place.popup.visible, 2000)
            refused("K2")

            // The same for the kind by the keys: 222's list open by Space (« TVA »), the
            // identifiers swapped; Up, Up (« SIREN », 111's own), Return.
            c.put("ids", c.two.ids)
            tryVerify(() => c.shows.ids("222"), 2000)
            mock.changes = []
            kind.forceActiveFocus()
            keyClick(Qt.Key_Space)
            tryVerify(() => kind.popup.opened, 2000, "222's list open by Space")
            c.swap("ids")
            tryVerify(() => c.shows.ids("111"), 2000, "the read shown under the open list")
            keyClick(Qt.Key_Up)
            keyClick(Qt.Key_Up)
            keyClick(Qt.Key_Return)
            tryVerify(() => !kind.popup.visible, 2000)
            refused("kind by the keys")
            compare(kind.currentIndex, 0, "111's kind shown")
        }

        // Review 76 R76-3: a real choice refused (by the keys, by the mouse) leaves the box
        // showing the label or kind of the line it stands beside, as it is now, not the one chosen.
        function test_a_choice_refused_shows_the_line_as_it_is_now() {
            const c = cardWithTwoOfEach()
            const card = c.card

            // K1: 222's kind list open by Space, the identifiers swapped; Down, Down (« Autre »),
            // Return: refused, said, 111's « SIREN » shown.
            const kind = root.find(card, "thingIdKind-billing.ids-1")
            kind.forceActiveFocus()
            keyClick(Qt.Key_Space)
            tryVerify(() => kind.popup.opened, 2000, "222's list open by Space")
            c.swap("ids")
            tryVerify(() => c.shows.ids("111"), 2000, "the read shown under the open list")
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
            tryVerify(() => !kind.popup.visible, 2000)
            wait(50)
            compare(mock.changes.length, 0, "K1: nothing written")
            compare(mock.status, mock.text("card-changed-since"))
            compare(kind.currentIndex, 0, "K1: 111's kind shown, not the one chosen")
            compare(kind.displayText, "SIREN")
            mock.status = ""

            // M1: the same list open again on 222, swapped; a click on « TVA », the third line.
            c.put("ids", c.two.ids)
            tryVerify(() => c.shows.ids("222") && kind.currentIndex === 2, 2000)
            kind.popup.open()
            tryVerify(() => kind.popup.opened, 2000, "222's list open")
            c.swap("ids")
            tryVerify(() => c.shows.ids("111"), 2000, "the read shown under the open list")
            const view = kind.popup.contentItem
            view.forceLayout()
            waitForRendering(view)
            tryVerify(() => view.itemAtIndex(2) !== null, 2000, "the list's third line")
            mouseClick(view.itemAtIndex(2))
            tryVerify(() => !kind.popup.visible, 2000, "the list closed by the click")
            wait(50)
            compare(mock.changes.length, 0, "M1: nothing written")
            compare(mock.status, mock.text("card-changed-since"))
            compare(kind.currentIndex, 0, "M1: 111's kind shown, not the one clicked")
            mock.status = ""
            // And it follows that identifier's kind as read after.
            c.put("ids", [c.two.ids[1], Object.assign({}, c.two.ids[0], { kind: "siret" })])
            tryVerify(() => kind.currentIndex === 1, 2000, "M1: bound to the identifier again")

            // A label by the keys: pb's list open (« — »), the places swapped; Down (« home »),
            // Return: refused, said, pa's « work » shown, in the box's words too.
            const place = root.find(card, "thingEntryLabel-places-1")
            const work = place.labels.findIndex(o => o.value === "work")
            place.forceActiveFocus()
            place.popup.open()
            tryVerify(() => place.popup.opened, 2000, "pb's list open")
            c.swap("places")
            tryVerify(() => c.shows.places("Paris"), 2000, "the read shown under the open list")
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
            tryVerify(() => !place.popup.visible, 2000)
            wait(50)
            compare(mock.changes.length, 0, "the label: nothing written")
            compare(mock.status, mock.text("card-changed-since"))
            compare(place.currentIndex, work, "pa's label shown, not the one chosen")
            compare(place.editText, place.currentText)
            mock.status = ""
            c.put("places", [c.two.places[1], Object.assign({}, c.two.places[0], { label: "school" })])
            tryVerify(() => place.currentIndex === place.labels.findIndex(o => o.value === "school"), 2000, "bound to the place again")
        }

        // Review 76 R76-4: a list opened and closed without a choice forgets the line it was
        // opened on, so a choice by the keys with the list closed goes to the line shown then.
        function test_a_list_closed_without_a_choice_forgets_its_line() {
            const c = cardWithTwoOfEach()
            const card = c.card

            // O3: 222's kind list opened, closed by Escape; the identifiers swapped; Down, the list
            // closed: « SIRET » written onto 111, the identifier shown.
            const kind = root.find(card, "thingIdKind-billing.ids-1")
            kind.forceActiveFocus()
            kind.popup.open()
            tryVerify(() => kind.popup.opened, 2000, "222's list open")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !kind.popup.visible, 2000, "closed without a choice")
            c.swap("ids")
            tryVerify(() => c.shows.ids("111"), 2000)
            verify(kind.activeFocus, "the box keeps the caret")
            keyClick(Qt.Key_Down)
            wait(50)
            compare(mock.status, "", "the kind: nothing refused")
            compare(mock.changes.length, 1, "the kind written")
            compare(mock.changes[0].value, [c.two.ids[1], { kind: "siret", value: "111", printed: true }], "onto 111, the identifier shown")

            // The same for pb's label: opened, closed by Escape; the places swapped; Down, the
            // list closed: « school » written onto pa, the place shown.
            mock.changes = []
            const place = root.find(card, "thingEntryLabel-places-1")
            place.forceActiveFocus()
            place.popup.open()
            tryVerify(() => place.popup.opened, 2000, "pb's list open")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !place.popup.visible, 2000, "closed without a choice")
            c.swap("places")
            tryVerify(() => c.shows.places("Paris"), 2000)
            verify(place.activeFocus, "the box keeps the caret")
            keyClick(Qt.Key_Down)
            wait(50)
            compare(mock.status, "", "the label: nothing refused")
            compare(mock.changes.length, 1, "the label written")
            compare(mock.changes[0].value.map(p => p.id + " " + p.label), ["pb ", "pa school"], "onto pa, the place shown")
        }

        // Review 74 R74-N1 (`typedEnds`'s `showing` alone): two places added, a city typed in the
        // first, another device appends a place meanwhile, Enter: refused, and that place goes with
        // its words. Its city (in a Loader) ends its editing a second time as the read shown makes
        // the rows again: that end is no act of the person's and counts off nothing, so the other
        // place added still waits.
        function test_a_new_place_refused_leaves_the_other_place_added() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            win.requestActivate()
            tryVerify(() => win.active, 2000, "the card's window in front")
            verify(host.show({ kind: "routine", itemId: "structured" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && root.find(host.thingCard, "thingPart-places-0-city") !== null, 5000)
            const card = host.thingCard
            const reread = () => mock.answered(card.cardAsk.kind + " " + card.cardAsk.args, mock.ask(card.cardAsk.kind, card.cardAsk.args))
            mock.status = ""
            mock.changes = []
            const add = root.find(root.find(card, "thingBlock-places"), "thingAddLine")
            add.clicked()
            add.clicked()
            tryVerify(() => root.find(card, "thingPart-places-2-city") !== null, 2000, "two places added")
            compare(card.pendingLines.places, 2)
            tryVerify(() => root.find(card, "thingPart-places-2-name").activeFocus, 2000, "the caret in the last place added")
            const city = root.find(card, "thingPart-places-1-city")
            city.forceActiveFocus()
            verify(city.activeFocus)
            keyClick(Qt.Key_X)
            compare(city.text, "x")
            compare(card.typing.part, "city")
            const added = { id: "p2", label: "work", name: "Atelier Zz", lines: ["2 allée Zz"], postcode: "69001", city: "Lyon", state: "", country: "FR", order: 1 }
            mock.structured = Object.assign({}, mock.structured, { places: mock.structured.places.concat([added]) })
            reread()
            tryVerify(() => card.parked !== null, 2000, "the read waits")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 0, "never written over the place appended")
            compare(mock.status, mock.text("card-changed-since"))
            compare(card.pendingLines.places, 1, "the other place added still waits")
            tryVerify(() => root.find(card, "thingPart-places-2-city") !== null, 2000, "the places as read, one added")
            wait(50)
            compare([0, 1, 2].map(i => root.find(card, "thingPart-places-" + i + "-city").text), [mock.structured.places[0].city, "Lyon", ""])
            compare(root.find(card, "thingPart-places-3-city"), null)
            compare(mock.changes.length, 0)
        }

        // Review 73 R73-N5: a label chosen from its line's list while words are typed in that
        // line's own text, another device having changed that line meanwhile: the label's end
        // is not the words' end (another part): its write is refused, the words still typed;
        // Enter in the text is then refused too, never the words over the line as read.
        function test_a_label_chosen_while_its_line_is_typed_ends_nothing() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            win.requestActivate()
            tryVerify(() => win.active, 2000, "the card's window in front")
            verify(host.show({ kind: "routine", itemId: "labelled" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.thingId === "labelled", 5000)
            const card = host.thingCard
            tryVerify(() => root.find(card, "thingLine-emails-1") !== null, 2000)
            const reread = () => mock.answered(card.cardAsk.kind + " " + card.cardAsk.args, mock.ask(card.cardAsk.kind, card.cardAsk.args))
            mock.status = ""
            const ada = root.find(card, "thingLine-emails-0")
            ada.forceActiveFocus()
            ada.cursorPosition = ada.text.length
            keyClick(Qt.Key_X)
            compare(card.typing.part, "")
            mock.labelled = { title: "Ada", emails: [{ label: "work,pref", value: "zz@example.org" }, { label: "home", value: "bea@example.org" }] }
            reread()
            wait(50)
            const label = root.find(card, "thingLineLabel-emails-0")
            label.activated(2)
            compare(mock.changes.length, 0, "the label never written over the change")
            compare(mock.status, mock.text("card-changed-since"))
            verify(card.typing !== null && card.typing.part === "", "the words still typed")
            compare(ada.text, "ada@example.orgx")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 0, "never the words over the line as read")
            compare(card.typing, null)
            compare(root.find(card, "thingLine-emails-0").text, "zz@example.org", "shown as read")
        }

        // Review 73 R73-1 (probe PI2): a place's city kept by Enter while another device adds a
        // place (its own line still there as it was): nothing written at Enter, not even by the
        // part made again (in a Loader) as it goes; the words wait in the row made again, the
        // caret in it, and are written once, over the places as read, when it is left.
        function test_a_place_s_words_kept_by_enter_are_written_once() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            win.requestActivate()
            tryVerify(() => win.active, 2000, "the card's window in front")
            verify(host.show({ kind: "routine", itemId: "structured" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && root.find(host.thingCard, "thingPart-places-0-city") !== null, 5000)
            const card = host.thingCard
            const reread = () => mock.answered(card.cardAsk.kind + " " + card.cardAsk.args, mock.ask(card.cardAsk.kind, card.cardAsk.args))
            mock.status = ""
            const city = root.find(card, "thingPart-places-0-city")
            city.forceActiveFocus()
            city.cursorPosition = city.text.length
            keyClick(Qt.Key_X)
            compare(city.text, "Parisx")
            // Another device adds a place after it.
            const added = { id: "p2", label: "work", name: "Atelier Zz", lines: ["2 allée Zz"], postcode: "69001", city: "Lyon", state: "", country: "FR", order: 1 }
            mock.structured = Object.assign({}, mock.structured, { places: mock.structured.places.concat([added]) })
            reread()
            wait(50)
            compare(card.thing.record.places.length, 1, "not shown while typed")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 0, "nothing written at Enter")
            compare(mock.status, mock.text("card-changed-since-kept"))
            tryVerify(() => root.find(card, "thingPart-places-1-city") !== null, 2000, "the places as read")
            const again = root.find(card, "thingPart-places-0-city")
            tryVerify(() => again.activeFocus, 2000, "the caret in the row made again")
            compare(again.text, "Parisx", "the words kept")
            compare(card.typing.part, "city")
            wait(50)
            compare(mock.changes.length, 0, "still nothing written")
            // Left: written once, over the places as read.
            root.find(card, "thingPart-places-1-name").forceActiveFocus()
            tryCompare(mock.changes, "length", 1)
            compare(mock.changes[0].value.map(p => p.id), ["p1", "p2"])
            compare(mock.changes[0].value[0].city, "Parisx")
            compare(mock.changes[0].value[1], added)
            wait(100)
            compare(mock.changes.length, 1, "written once")
            compare(card.typing, null)
        }

        // The day's editor follows the day held each time it opens (review 57 R57-2): a year
        // left out, then put back by Undo, shows again with its year, unticked, and a day picked
        // keeps that year; unticked then ticked again on a day without its year, the field
        // shows it.
        function test_a_birthday_s_editor_follows_its_undo() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.show({ kind: "routine", itemId: "structured" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.thingId === "structured", 5000)
            const card = host.thingCard
            const overlay = card.Overlay.overlay
            const open = () => {
                card.editing = null
                root.find(card, "thingPill-birthday").clicked()
                tryVerify(() => card.editing !== null && root.find(overlay, "thingNoYear") !== null, 2000)
            }
            open()
            const tick = root.find(overlay, "thingNoYear")
            tick.checked = true
            tick.clicked()
            compare(mock.changes[0].value, "--05-12")
            tryCompare(root.find(overlay, "dateText"), "text", "--05-12")
            // Its write answered before its « Annuler » can be pressed.
            tryVerify(() => card.ownWrites.birthday === undefined, 2000, "the write answered")
            // Undo: its year back, the card read again as the window's answer comes.
            mock.structured = Object.assign({}, mock.structured, { birthday: "1984-05-12" })
            const reread = () => mock.answered(card.cardAsk.kind + " " + card.cardAsk.args, mock.ask(card.cardAsk.kind, card.cardAsk.args))
            reread()
            tryVerify(() => card.thing.record.birthday === "1984-05-12", 2000, "its year back")
            open()
            verify(!root.find(overlay, "thingNoYear").checked, "unticked once its year is back")
            tryCompare(root.find(overlay, "dateText"), "text", "1984-05-12")
            const day = root.find(overlay, "thingDay")
            day.openMonth()
            tryVerify(() => day.monthPopup !== null && root.find(day.monthPopup.contentItem, "dateMonth") !== null, 2000)
            root.find(day.monthPopup.contentItem, "dateMonth").clicked(new Date(1984, 4, 13))
            compare(mock.changes[mock.changes.length - 1].value, "1984-05-13", "a day picked keeps its year")

            // A day without its year: unticked, the field waits for a whole day; ticked again, it shows.
            mock.structured = Object.assign({}, mock.structured, { birthday: "--05-12" })
            reread()
            tryVerify(() => card.thing.record.birthday === "--05-12", 2000, "held without its year")
            open()
            const again = root.find(overlay, "thingNoYear")
            verify(again.checked)
            again.checked = false
            again.clicked()
            tryCompare(root.find(overlay, "dateText"), "text", "")
            again.checked = true
            again.clicked()
            tryCompare(root.find(overlay, "dateText"), "text", "--05-12")
        }

        // A bank's movement on the side card (card-unity step 11): its amount, its day, its account
        // and whether it is to come are the bank's: their pills open no editor, a press says why
        // in the status line and writes nothing; its budget changes; « + Détail » offers nothing
        // it keeps.
        function test_a_bank_s_amount_cannot_be_changed_and_says_why() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.thingKinds.indexOf("movement") >= 0)
            verify(host.show({ kind: "movement", itemId: "bank:main/X1" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === "movement", 5000)
            const card = host.thingCard
            waitForRendering(host)
            compare(card.fixed, ["amount", "day", "account", "state"])
            mock.status = ""
            const amount = root.find(card, "thingPill-amount")
            verify(amount !== null && amount.visible, "its amount shows")
            compare(amount.word, mock.text("budget-add-amount") + " −12,40")
            amount.clicked()
            compare(mock.status, mock.text("movement-form-bank"), "said why")
            verify(card.editing === null, "no editor opens")
            root.find(card, "thingPill-day").clicked()
            verify(card.editing === null)
            compare(mock.changes.length, 0, "nothing written")
            root.find(card, "thingPill-budgets").clicked()
            tryVerify(() => card.editing !== null && card.editing.field === "budgets", 2000, "its budget changes")
            verify(card.missing.every(s => card.fixed.indexOf(s.field) < 0), "« + Détail » offers nothing it keeps")
            card.addDetail("")
            verify(card.allSpots.every(s => card.fixed.indexOf(s.field) < 0), "nor « Tous les détails »")
        }

        // What was paid in another currency (review 55–56 R56-1): its pill says it in that
        // currency; a press says why it stays as it was read, its own words before the bank's,
        // and writes nothing; the bank's amount still says the bank's words.
        function test_what_was_paid_in_another_currency_says_its_own_why() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.show({ kind: "movement", itemId: "bank:main/X2" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === "movement" && host.thingCard.thing.record.who === "Client A", 5000)
            const card = host.thingCard
            waitForRendering(host)
            const gross = root.find(card, "thingPill-gross")
            verify(gross !== null && gross.visible, "what was paid shows")
            compare(gross.word, mock.text("movement-form-paid") + " 50,00\u00a0$ US")
            verify(gross.word.indexOf("€") < 0, "never in euros")
            mock.status = ""
            gross.clicked()
            compare(mock.status, mock.movements["bank:main/X2"].says_of.gross, "its own why")
            verify(card.editing === null, "no editor opens")
            mock.status = ""
            root.find(card, "thingPill-amount").clicked()
            compare(mock.status, mock.text("movement-form-bank"), "the amount says the bank's")
            compare(mock.changes.length, 0, "nothing written")
            compare(card.whyKept("note"), mock.text("movement-form-bank"), "a field with no words of its own: the thing's")
        }

        // A new movement's line read as it is typed (card-unity step 11, side cards §2.3): its
        // amount and its day in their pills before Enter, made with them and who; one whose line
        // gives no amount opens the amount's editor at Enter instead of being made; once given,
        // it is made.
        function test_a_new_movement_reads_its_line_and_needs_its_amount() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.startNew("movement", {}))
            tryVerify(() => host.thingCard !== null && host.thingCard.making && host.thingCard.there && host.thingCard.kind === "movement", 5000)
            const card = host.thingCard
            const field = root.find(card, "cardTitleField")
            field.text = "Boulangerie −12,40 hier"
            tryCompare(root.find(card, "thingPill-amount"), "word", mock.text("budget-add-amount") + " −12,40")
            compare(root.find(card, "thingPill-day").word, mock.text("budget-add-date") + " hier", "the line's day over today's")
            verify(!root.find(card, "thingPill-amount").faint)
            compare(mock.makes.length, 0, "nothing made while it is typed")
            field.accepted()
            compare(mock.makes.length, 1)
            compare([mock.makes[0].edit.who, mock.makes[0].edit.amount, mock.makes[0].edit.day], ["Boulangerie", -12.4, "2026-12-24"])
            tryVerify(() => !card.making && card.thingId === "line:new", 5000, "the card goes on as the movement's")

            const again = createTemporaryObject(hostComponent, win.contentItem)
            verify(again.startNew("movement", {}))
            tryVerify(() => again.thingCard !== null && again.thingCard.making && again.thingCard.there, 5000)
            const second = again.thingCard
            const title = root.find(second, "cardTitleField")
            title.text = "Café"
            title.accepted()
            compare(mock.makes.length, 1, "not made without its amount")
            tryVerify(() => second.editing !== null && second.editing.field === "amount", 2000, "the amount's editor opens")
            second.change(second.spots.find(s => s.field === "amount"), "3,20")
            second.makeNow(false)
            compare(mock.makes.length, 2)
            compare([mock.makes[1].edit.who, mock.makes[1].edit.amount], ["Café", "3,20"])
        }

        // A title the card was given is a title, never a line to read (review 51–53 R5153-2), from
        // each source: « Un paiement… » from a letter whose sender reads « CAF 93 » is made with the
        // letter's −245 and who « CAF 93 »; from a message, its amount and its day stay the
        // message's; Add ▸ Mouvement from a task « Payer cantine 45 » or from a text ending in a
        // number is made with no amount: the amount's editor opens. Typed by hand, the line is read
        // again; a number typed beside an amount given stays in the words.
        function test_a_given_title_is_never_read_as_a_line() {
            const make = fill => {
                const host = createTemporaryObject(hostComponent, win.contentItem)
                verify(host.startNew("movement", fill))
                tryVerify(() => host.thingCard !== null && host.thingCard.making && host.thingCard.there && host.thingCard.kind === "movement", 5000)
                waitForRendering(host)
                return host.thingCard
            }
            // A letter, as `askPayment("letter", …)` fills it: its sender, amount, day and budget.
            const letter = make({ title: "CAF 93", amount: -245, day: "2026-12-20", budgets: "home", tie: "sioul:letter/caf" })
            compare(letter.typedLine, "", "a given title is not a line")
            verify(root.find(letter, "thingPill-amount").word.indexOf("93") < 0, "93 is no amount")
            root.find(letter, "cardTitleField").accepted()
            compare(mock.makes.length, 1, "made: its amount is the letter's")
            compare([mock.makes[0].edit.who, mock.makes[0].edit.amount, mock.makes[0].edit.day, mock.makes[0].fill.amount, mock.makes[0].ties], ["CAF 93", undefined, undefined, -245, ["sioul:letter/caf"]])
            // A message, as `askPayment("mail", …)` fills it: a sender's name ending in a number.
            const message = make({ title: "Pressing 12", amount: -18.5, day: "2026-12-20", tie: "mid:pressing@example.org" })
            root.find(message, "cardTitleField").accepted()
            compare(mock.makes.length, 2)
            compare([mock.makes[1].edit.who, mock.makes[1].edit.amount, mock.makes[1].fill.amount, mock.makes[1].fill.day], ["Pressing 12", undefined, -18.5, "2026-12-20"])
            // A number typed by hand beside the amount given stays in the words, never over it.
            const typed = make({ title: "CAF 93", amount: -245, tie: "sioul:letter/caf" })
            const typedField = root.find(typed, "cardTitleField")
            typedField.text = "Allocations 93"
            verify(root.find(typed, "thingPill-amount").word.indexOf("93") < 0, "the letter's amount stays shown")
            typedField.accepted()
            compare(mock.makes.length, 3)
            compare([mock.makes[2].edit.who, mock.makes[2].edit.amount, mock.makes[2].fill.amount], ["Allocations 93", undefined, -245])
            // A task's title (Add ▸ Mouvement): no amount read from it, its editor opens.
            const task = make({ title: "Payer cantine 45", tie: "sioul:task/t1" })
            compare(task.typedLine, "")
            root.find(task, "cardTitleField").accepted()
            compare(mock.makes.length, 3, "not made with +45")
            tryVerify(() => task.editing !== null && task.editing.field === "amount", 2000, "the amount's editor opens")
            task.change(task.spots.find(s => s.field === "amount"), "−45")
            task.makeNow(false)
            compare(mock.makes.length, 4)
            compare([mock.makes[3].edit.who, mock.makes[3].edit.amount], ["Payer cantine 45", "−45"])
            // A text's first words (Add ▸ Mouvement): the same.
            const text = make({ title: "Votre code 4521", tie: "sioul:text/abc" })
            root.find(text, "cardTitleField").accepted()
            compare(mock.makes.length, 4, "not made with +4521")
            tryVerify(() => text.editing !== null && text.editing.field === "amount", 2000)
            // Its words typed by hand are a line again.
            const own = make({ title: "Payer cantine 45", tie: "sioul:task/t1" })
            const ownField = root.find(own, "cardTitleField")
            ownField.text = "Cantine −45"
            tryCompare(own, "typedLine", "Cantine −45")
            ownField.accepted()
            compare(mock.makes.length, 5)
            compare([mock.makes[4].edit.who, mock.makes[4].edit.amount], ["Cantine", -45])
        }

        // « Un paiement… » (main.qml's `askPayment` → `CardHost.paymentFill`): what `paymentFrom`
        // read becomes the card's fill, who its title, its source its tie, the amount, the day and
        // the budget given; none said, none given. Made as given (review 51–53 R5153-12).
        function test_a_payment_read_fills_the_movement_s_card() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            compare(host.paymentFill({ label: "CAF 93", source: "sioul:letter/l1", amount: -245, day: "2026-12-20", budget: "home", doubtful: true }), { title: "CAF 93", tie: "sioul:letter/l1", amount: -245, day: "2026-12-20", budgets: "home" })
            compare(host.paymentFill({ label: "Pressing", source: "mid:p@example.org" }), { title: "Pressing", tie: "mid:p@example.org" }, "nothing said, nothing given")
            compare(host.paymentFill(null), { title: "", tie: "" })
            verify(host.startNew("movement", host.paymentFill({ label: "CAF 93", source: "sioul:letter/l1", amount: -245, day: "2026-12-20", budget: "home" })))
            tryVerify(() => host.thingCard !== null && host.thingCard.making && host.thingCard.there, 5000)
            root.find(host.thingCard, "cardTitleField").accepted()
            compare(mock.makes.length, 1)
            compare([mock.makes[0].edit.who, mock.makes[0].fill.amount, mock.makes[0].fill.day, mock.makes[0].fill.budgets, mock.makes[0].ties], ["CAF 93", -245, "2026-12-20", "home", ["sioul:letter/l1"]])
            const code = root.read("../../qml/main.qml")
            const ask = code.split("function askPayment(")[1].split("\n    }\n")[0]
            verify(ask.indexOf("cardHost.startNew(\"movement\", cardHost.paymentFill(") >= 0 && ask.indexOf("note-doubtful") >= 0, ask)
        }

        // A new movement said to repeat is made as a recurring payment, which has no card of its
        // own: the card closes; one filled from a message (« Un paiement… ») holds it as its tie.
        function test_a_recurring_movement_closes_its_card() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.startNew("movement", { title: "Loyer", amount: -650, tie: "mid:loyer@example.org" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.making && host.thingCard.there, 5000)
            const card = host.thingCard
            compare(mock.asked.filter(a => a.kind === "new-thing").pop().args.fill, { title: "Loyer", amount: -650 }, "its tie apart")
            card.change(card.spots.find(s => s.field === "every"), "month")
            card.makeNow(false)
            compare(mock.makes.length, 1, "its amount from the message: made at once")
            compare([mock.makes[0].edit.every, mock.makes[0].ties], ["month", ["mid:loyer@example.org"]])
            tryVerify(() => !host.open, 5000, "no card of its own: closed")
        }

        // A site on the side card (card-unity step 12, side cards' step 7): « Ouvrir » opens it on
        // the Sites page; a new one asks a known site's name or its https address, and is made at
        // Enter with its tie; an address that is not https is refused in the status line, the
        // card staying with its words; a known site's word is made, the card going on as its card.
        function test_a_site_opens_and_a_new_one_is_made_from_a_word() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.thingKinds.indexOf("site") >= 0)
            verify(host.show({ kind: "site", itemId: "bank" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === "site", 5000)
            const card = host.thingCard
            compare(card.title, "Ma banque")
            compare(root.find(card, "thingPill-url").word, mock.text("site-field-url") + " https://bank.example.org")
            const open = root.find(card, "thingOpenSite")
            verify(open !== null && open.visible, "« Ouvrir » on its bar")
            root.opened = []
            open.clicked()
            compare(root.opened, [{ kind: "site-open", id: "bank" }])

            const fresh = createTemporaryObject(hostComponent, win.contentItem)
            verify(fresh.startNew("site", { tie: "mid:offer@example.org" }))
            tryVerify(() => fresh.thingCard !== null && fresh.thingCard.making && fresh.thingCard.there && fresh.thingCard.kind === "site", 5000)
            const making = fresh.thingCard
            compare(making.titlePlaceholder, mock.text("thing-site-asked"))
            verify(!root.find(making, "thingOpenSite").visible, "nothing to open before it is made")
            mock.status = ""
            const field = root.find(making, "cardTitleField")
            field.text = "http://shop.example.org"
            field.accepted()
            compare(mock.makes.length, 1)
            compare([mock.makes[0].kind, mock.makes[0].edit.name], ["site", "http://shop.example.org"])
            tryCompare(mock, "status", mock.text("site-https-only"))
            tryVerify(() => making.makingToken === "", 2000)
            verify(making.making, "refused: the card stays")
            compare(making.typedTitle, "http://shop.example.org", "its words kept")
            making.writeTitle()
            const again = root.find(making, "cardTitleField")
            again.text = "proton"
            again.accepted()
            compare(mock.makes.length, 2)
            compare([mock.makes[1].kind, mock.makes[1].edit.name, mock.makes[1].ties], ["site", "proton", ["mid:offer@example.org"]])
            tryVerify(() => !making.making && making.thingId === "proton-mail", 5000, "the card goes on as the site's")
            tryCompare(making, "title", "Proton Mail")
        }

        // A bookmark on the side card (card-unity step 12, side cards' step 7): its title is the
        // card's title, never a pill too; its block shows its page; « Ouvrir » opens its page in
        // Sioul's view. A new one asks its address, in the folder shown, and is made at Enter, its
        // page captured at once unless « La capturer maintenant » is unticked.
        function test_a_bookmark_opens_with_its_block_and_a_new_one_is_captured() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.thingKinds.indexOf("bookmark") >= 0)
            verify(host.show({ kind: "bookmark", itemId: "b1" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === "bookmark", 5000)
            const card = host.thingCard
            compare(card.title, "Horaires de la bibliothèque")
            compare(card.askedSpot.field, "title", "its title written in place")
            verify(card.pillSpots.every(s => s.field !== "title") && card.missing.every(s => s.field !== "title"), "its title is not a pill too")
            compare(root.find(card, "thingPill-folder").word, "Ville")
            const block = root.find(card, "thingBookmarkBlock")
            tryVerify(() => block !== null && block.item !== null, 2000, "its block")
            compare(root.find(block.item, "bookmarkAddress").text, "https://library.example.org/hours")
            root.opened = []
            root.find(card, "thingOpenBookmark").clicked()
            compare(root.opened, [{ kind: "bookmark-view", id: "b1", capture: false }])

            const fresh = createTemporaryObject(hostComponent, win.contentItem)
            verify(fresh.startNew("bookmark", { folder: "Ville" }))
            tryVerify(() => fresh.thingCard !== null && fresh.thingCard.making && fresh.thingCard.there && fresh.thingCard.kind === "bookmark", 5000)
            const making = fresh.thingCard
            compare(making.titlePlaceholder, mock.text("thing-bookmark-address"))
            verify(!root.find(making, "thingBookmarkBlock").active, "no block before it is made")
            root.opened = []
            const field = root.find(making, "cardTitleField")
            field.text = "library.example.org/events"
            field.accepted()
            compare(mock.makes.length, 1)
            compare([mock.makes[0].kind, mock.makes[0].edit.address, mock.makes[0].fill.folder], ["bookmark", "library.example.org/events", "Ville"])
            tryVerify(() => !making.making && making.thingId === "bm-new", 5000, "the card goes on as the bookmark's")
            compare(root.opened, [{ kind: "bookmark-view", id: "bm-new", capture: true }], "its page captured at once")

            const third = createTemporaryObject(hostComponent, win.contentItem)
            verify(third.startNew("bookmark", {}))
            tryVerify(() => third.thingCard !== null && third.thingCard.making && third.thingCard.there, 5000)
            const unticked = third.thingCard
            unticked.change(unticked.spots.find(s => s.field === "capture"), false)
            root.opened = []
            const title = root.find(unticked, "cardTitleField")
            title.text = "news.example.org"
            title.accepted()
            tryVerify(() => !unticked.making, 5000)
            compare(root.opened, [], "unticked: no capture")
        }

        // A file's bookmark on the same card (the Bookmarks page's « Un signet vers un fichier… »,
        // TieHold.qml's form gone, 27 December 2026): its `file` spot's chooser first, the file
        // chosen held (its name in the title's place), made from it alone as the card is left, no
        // address sent and nothing captured. A new web one opens no chooser, and a card left with
        // nothing typed or chosen makes nothing.
        function test_a_file_s_bookmark_is_made_on_its_card_from_its_file() {
            mock.makes = []
            const plain = createTemporaryObject(hostComponent, win.contentItem)
            verify(plain.startNew("bookmark", { folder: "Ville" }))
            tryVerify(() => plain.thingCard !== null && plain.thingCard.making && plain.thingCard.there, 5000)
            compare(plain.thingCard.filePickerMade, null, "a web one: no chooser")
            verify(!plain.thingCard.standInHeld)
            plain.thingCard.leave()
            compare(mock.makes.length, 0, "nothing typed nor chosen: nothing made")

            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.show({ kind: "bookmark", making: true, fill: { folder: "Ville", title: "", tie: "sioul:project/p1" }, choose: "file" }))
            compare(host.ref.choose, "file", "the host keeps what to choose first")
            tryVerify(() => host.thingCard !== null && host.thingCard.making && host.thingCard.there && host.thingCard.kind === "bookmark", 5000)
            const card = host.thingCard
            tryVerify(() => card.filePickerMade !== null, 2000, "its file's chooser first")
            compare(card.fileSpot.field, "file")
            compare(card.chooseAsked, "", "taken once")
            // The system's chooser answers (its `onAccepted`): the file held, not written.
            card.change(card.fileSpot, "file:///home/demo/Scans/Bail%202026.pdf")
            card.filePickerMade.close()
            verify(card.standInHeld)
            compare(card.titlePlaceholder, "Bail 2026.pdf", "its name in the title's place")
            verify(root.find(card, "thingPill-file") !== null, "its pill shown")
            compare(mock.makes.length, 0, "nothing made before the card is left")
            root.opened = []
            card.leave()
            compare(mock.makes.length, 1)
            const made = mock.makes[0]
            compare([made.kind, made.edit.file, made.edit.address === undefined, made.fill.folder, made.fill.tie === undefined], ["bookmark", "file:///home/demo/Scans/Bail%202026.pdf", true, "Ville", true])
            compare(made.ties, ["sioul:project/p1"], "Add…'s tie held by the card's « Lier à… »")
            tryVerify(() => !card.making && card.thingId === "bm-file", 5000, "the card goes on as the bookmark's")
            compare(root.opened, [], "a file: nothing captured")
            verify(card.spots.every(s => s.field !== "file"), "no file spot once made: another file is another bookmark")
            mock.makes = []
        }

        // A title typed once the file is held is the bookmark's title, never its address (review
        // 90 R90-1: it went to `address` and the file's name was kept); on a web card, an address
        // typed then a file picked under « + Détail » becomes the file's title, never dropped.
        function test_a_title_typed_after_the_file_is_its_title() {
            mock.makes = []
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.show({ kind: "bookmark", making: true, fill: { folder: "", title: "", tie: "" }, choose: "file" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.making && host.thingCard.there && host.thingCard.kind === "bookmark", 5000)
            const card = host.thingCard
            tryVerify(() => card.filePickerMade !== null, 2000, "its file's chooser first")
            card.change(card.fileSpot, "file:///home/demo/Scans/scan0042.pdf")
            card.filePickerMade.close()
            verify(card.standInHeld)
            const field = root.find(card, "cardTitleField")
            field.text = "Bail 2026"
            field.accepted()
            compare(mock.makes.length, 1, "made once, at Enter")
            const made = mock.makes[0]
            compare([made.edit.title, made.edit.address === undefined, made.edit.file], ["Bail 2026", true, "file:///home/demo/Scans/scan0042.pdf"])
            tryVerify(() => !card.making, 5000)
            card.leave()
            compare(mock.makes.length, 1, "nothing made again as it is left")

            mock.makes = []
            const web = createTemporaryObject(hostComponent, win.contentItem)
            verify(web.startNew("bookmark", { folder: "" }))
            tryVerify(() => web.thingCard !== null && web.thingCard.making && web.thingCard.there, 5000)
            const other = web.thingCard
            root.find(other, "cardTitleField").text = "library.example.org"
            other.chooseFile(other.standIn)
            other.change(other.fileSpot, "file:///home/demo/Scans/hours.pdf")
            other.filePickerMade.close()
            verify(other.standInHeld)
            other.leave()
            compare(mock.makes.length, 1)
            compare([mock.makes[0].edit.title, mock.makes[0].edit.address === undefined], ["library.example.org", true], "its words its title, no address dropped in silence")
            mock.makes = []
        }

        // A site's Delete on a phone asks first, as its menu always did (its sign-in on this
        // device goes once « Annuler »'s seconds are past), and removes only once confirmed; on a
        // computer it removes at once, with « Annuler » (review 51–53 R5153-7).
        function test_a_phone_s_site_asks_before_its_delete() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.show({ kind: "site", itemId: "bank" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === "site", 5000)
            const card = host.thingCard
            card.onPhone = true
            card.remove()
            const ask = root.find(card, "thingRemoveAsk")
            tryVerify(() => ask.item !== null && ask.item.opened, 2000, "asked first")
            compare(ask.item.sentence, mock.text("site-remove-ask-android"))
            compare(mock.removed, [], "nothing removed before the answer")
            ask.item.confirmed()
            compare(mock.removed, ["bank"])
            ask.item.close()

            const other = createTemporaryObject(hostComponent, win.contentItem)
            verify(other.show({ kind: "site", itemId: "bank" }))
            tryVerify(() => other.thingCard !== null && other.thingCard.there && other.thingCard.kind === "site", 5000)
            other.thingCard.onPhone = false
            other.thingCard.remove()
            compare(mock.removed, ["bank", "bank"], "a computer: at once, with « Annuler »")
        }

        // The capture bar's « Lire » (BookmarksPage.qml `openCard(id, capture)`): the card opens
        // with the capture's text read in its block; asked again while the card shows that
        // bookmark, it is read again (review 51–53 R5153-4: `CardHost.copyOf` dropped `read`).
        function test_read_opens_the_bookmark_with_its_capture_s_text() {
            mock.bookmarks = Object.assign({}, mock.bookmarks, { "b2": { address: "https://pool.example.org", file: "", title: "Piscine", folder: "", categories: [], note: "", file_text: "", captures: [{ id: "c1", line: "Capturée le 20 déc.", ended: "ended", pages: 1, keep: false, signed: false, open: false, site: "" }] } })
            mock.bookmarkCalls = []
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.show({ kind: "bookmark", itemId: "b2", read: "c1" }))
            compare(host.ref.read, "c1", "the host keeps what to read")
            tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.thingId === "b2", 5000)
            const block = root.find(host.thingCard, "thingBookmarkBlock")
            tryVerify(() => block !== null && block.item !== null && block.item.reading !== null, 2000, "the capture read as the card opens")
            compare([block.item.reading.id, block.item.reading.text], ["c1", "Lundi : fermé"])
            compare(mock.bookmarkCalls.filter(c => c.action === "capture-text").length, 1)
            block.item.reading = null
            verify(host.show({ kind: "bookmark", itemId: "b2", read: "c1" }))
            tryVerify(() => block.item.reading !== null, 2000, "asked again on the card already open: read again")
            compare(mock.bookmarkCalls.filter(c => c.action === "capture-text").length, 2)
            verify(host.show({ kind: "bookmark", itemId: "b2" }))
            wait(50)
            compare(mock.bookmarkCalls.filter(c => c.action === "capture-text").length, 2, "opened without « Lire »: nothing read")
        }

        // Add ▸ Signet from a thing titled « Impôts » (main.qml's `addLinked`, BookmarksPage's
        // `startAdd`): its address field stays empty, « Impôts » is its title; the address typed
        // makes it with that title (review 51–53 R5153-5: the title went into the address).
        function test_a_bookmark_given_a_title_asks_its_address() {
            const host = createTemporaryObject(hostComponent, win.contentItem)
            verify(host.startNew("bookmark", { title: "Impôts", tie: "sioul:task/t1" }))
            tryVerify(() => host.thingCard !== null && host.thingCard.making && host.thingCard.there && host.thingCard.kind === "bookmark", 5000)
            const card = host.thingCard
            compare(card.typedTitle, "", "no title in the address")
            const field = root.find(card, "cardTitleField")
            compare(field.text, "")
            compare(card.valueOf("title"), "Impôts", "its title")
            field.accepted()
            compare(mock.makes.length, 0, "nothing made without an address")
            field.text = "impots.gouv.fr"
            field.accepted()
            compare(mock.makes.length, 1)
            compare([mock.makes[0].edit.address, mock.makes[0].fill.title, mock.makes[0].ties], ["impots.gouv.fr", "Impôts", ["sioul:task/t1"]])
        }

        // Its words: every word the card says is in the French catalogue.
        function test_its_words_are_french() {
            for (const key of ["thing-add-detail", "thing-all-details", "thing-new-project", "thing-project-for-client", "thing-own-page", "thing-add-line", "thing-file-choose", "thing-removed", "thing-new-movement", "thing-movement-every", "thing-movement-every-month", "thing-movement-every-year", "thing-new-site", "thing-site-asked", "thing-site-kept"])
                verify(mock.words[key] !== undefined, key)
            compare(mock.words["thing-all-details"], "Tous les détails")
        }
    }
}
