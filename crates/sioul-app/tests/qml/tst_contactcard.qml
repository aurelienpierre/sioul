// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A contact on the Contacts page (ContactsPage.qml), on a stand-in for Sioul: the list's head
// beside a card and alone; the contact opens as its side card (ThingCard.qml, card-unity step
// 13e) in the page's place with no page margin, its own block under its fields
// (ContactBlock.qml): its agendas, how they reach you as a word, its client's line asked off the
// window's thread, the person it is, an office's hours in sight on a phone. Delete is the
// card's links' bar's (the ten-seconds removal, asked of the backend), greyed on a card of a
// book you only read, whose fields are never changed there; its ✕ closes the page's place.
// Its book: a pill when several can take it, a move asked first when the backend says what it
// would lose; none with one book. « Nouveau » opens a new contact's card where you are (the
// window's card host), never the page's. Run by tools/qml-test.sh. Fiction only.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "cardcheck.js" as CardCheck

Item {
    id: root

    width: 412
    height: 891

    Theme {
        id: testTheme

        compact: true
        touch: true
    }

    // An invented office: two ways to reach it, its hours, its ties.
    readonly property var office: ({
        key: "/books/office.vcf", uid: "office-1", name: "Health cover office", org: "Health cover office", title: "", card: "org",
        emails: [{ label: "work", value: "members@healthcover.example.org" }],
        phones: [{ label: "work", value: "+33 1 23 45 67 89" }],
        addresses: [], birthday: "", notes: "", urls: [], categories: [], book: "Contacts", place: "", read_only: false, photo: "", photo_web: "",
        hours: { open: { value: "Mo-Fr 09:00-12:00,14:00-16:30; PH off" }, phone: null, note: "" }
    })
    // An invented person with a postal address (its details under More), and a card of a book read only.
    readonly property var jeanne: ({
        key: "/books/jeanne.vcf", uid: "jeanne-1", name: "Jeanne Exemple", org: "", title: "", card: "",
        emails: [{ label: "home", value: "jeanne@example.org" }],
        phones: [{ label: "cell", value: "+33 6 12 34 56 78" }],
        addresses: [{ label: "home", value: "1 rue de l'Exemple\n99999 Exempleville" }], birthday: "", notes: "", urls: [], categories: [], book: "Contacts", place: "cloud/contacts", read_only: false, photo: "", photo_web: "",
        hours: { open: null, phone: null, note: "" }
    })
    readonly property var shared: ({
        key: "/books/shared.vcf", uid: "shared-1", name: "Sam Exemple", org: "", title: "", card: "",
        emails: [{ label: "work", value: "sam@example.org" }], phones: [],
        addresses: [], birthday: "", notes: "", urls: [], categories: [], book: "Shared with you", place: "cloud/shared", read_only: true, photo: "", photo_web: "",
        hours: { open: null, phone: null, note: "" }
    })
    property var cards: [root.office, root.jeanne, root.shared]
    // The address books, as the view lists them (`ContactsView::books`).
    readonly property var contactsBook: ({ place: "cloud/contacts", name: "Contacts", read_only: false, groups: true })
    readonly property var teamBook: ({ place: "cloud/team", name: "Team", read_only: false, groups: false })
    readonly property var sharedBook: ({ place: "cloud/shared", name: "Shared with you", read_only: true, groups: false })
    readonly property var hours: ({
        name: "Health cover office", card: "org", read_only: false, mark: false,
        open: { value: "Mo-Fr 09:00-12:00,14:00-16:30; PH off", short: "", lines: ["Monday to Friday: 9:00–12:00, 14:00–16:30"], holidays_off: true, unread: false, doubt: "", rest: [], source: "Typed by you on 14 September 2026", stale: false, now: "Open until 16:30" },
        phone: { value: "Mo-Th 09:00-12:00; PH off", short: "", lines: ["Monday to Thursday: 9:00–12:00"], holidays_off: true, unread: false, doubt: "", rest: [], source: "Typed by you on 14 September 2026", stale: false, now: "Closed: opens Monday at 9:00" },
        note: "Closed between Christmas and New Year.", numbers: ["+33 1 23 45 67 89"],
        asked: { name: "Health cover office", place: "", france: true },
        sources: "the directory and OpenStreetMap", map: "", map_name: "OpenStreetMap", holidays_known: true, offline: false
    })

    QtObject {
        id: mock

        signal linksChanged
        signal tasksChanged
        signal notesChanged
        signal eventsChanged
        signal householdChanged
        signal personsChanged
        signal placesChanged
        signal hoursFound(string key, string found)
        signal answered(string key, string answer)
        signal thingWritten(string token, string answer)
        signal thingMade(string token, string answer)
        signal invoiceDraftMade(string token, string answer)
        // Another program wrote items of a kind (a sync, an agent): `items_changed`.
        signal itemsChanged(string kind, string keys)
        signal sharedIn(string stores)

        property string status: ""
        // The card's calendar lines and the agendas « Lier à… » offers (`ask("card-agendas")`).
        property var calendars: ({ lines: [], agendas: [] })
        // Their conversations of texts, by their card's UID (`texts::of_contact`).
        property var talks: ({})
        // Every kind asked, in turn (review 62 R62-7 counts the household's and a card's person's).
        property var asked: []
        function ask(kind, json) {
            mock.asked = mock.asked.concat([kind])
            const asked = JSON.parse(json || "{}")
            if (kind === "thing-card" && asked.kind === "contact")
                return mock.contactCard(asked.id)
            if (kind === "contact-move")
                return JSON.stringify(Object.assign({ key: asked.key, book: asked.book, name: asked.book, losses: [], reach: [] }, mock.moveAnswer || {}))
            // How they reach you (`senders::person_json`) and where they live (`map::first_placed`).
            if (kind === "contact-mail")
                return mock.reach ? JSON.stringify(mock.reach) : "null"
            if (kind === "contact-texts")
                return JSON.stringify({ talks: mock.talks[asked.uid] || [] })
            if (kind === "contact-place")
                return mock.placed ? JSON.stringify(mock.placed) : "null"
            // An office's hours on its card (`offices::contact_hours`), "null" for another card.
            if (kind === "contact-hours")
                return asked.key === root.office.key ? JSON.stringify(root.hours) : "null"
            if (kind === "new-thing" && asked.kind === "contact")
                return JSON.stringify({ kind: "contact", id: "", uri: "", title: "", sheet: mock.contactSheet(), shown: {}, record: Object.assign({ book: "cloud/contacts" }, asked.fill || {}), now: { book: "cloud/contacts" }, options: { books: [{ value: "cloud/contacts", word: "Contacts" }], "contact-labels": [{ value: "", word: "—" }] }, making: true })
            return kind === "card-agendas" ? JSON.stringify(mock.calendars) : ""
        }
        property var made: []
        function makeThing(token, kind, edit, ties) {
            mock.made = mock.made.concat([{ kind: kind, edit: JSON.parse(edit), ties: JSON.parse(ties) }])
        }
        // The contact's side card as `things::card` gives it: its table (`sheets`' CONTACT), its
        // record (`contactcard::read`), each field's words, its lists.
        function contactSheet() {
            const one = (field, place, editor, word, from, parts) => ({ field: field, place: place, editor: editor, word: word, from: from || "", only_new: false, on: editor === "flag" ? "org" : null, off: editor === "flag" ? "" : null, parts: parts || [] })
            return { kind: "contact", "new": "thing-new-contact", presets: {}, blocks: ["contact-availability"], reads: ["emails", "phones"], needs: "", spots: [
                one("name", "asked", "line", "contact-name"),
                one("book", "pill", "choice", "contact-book", "books"),
                one("categories", "pill", "category", "contact-categories", "contact-categories"),
                one("emails", "block", "lines", "contact-emails", "contact-labels"),
                one("phones", "block", "lines", "contact-phones", "contact-labels"),
                one("addresses", "block", "places", "contact-address", "contact-labels", ["value"]),
                one("org", "detail", "line", "contact-org"),
                one("title", "detail", "line", "contact-title"),
                one("kind", "detail", "flag", "thing-contact-org", "org"),
                one("birthday", "detail", "day", "contact-birthday", "year-optional"),
                one("urls", "block", "lines", "contact-web"),
                one("notes", "block", "text", "contact-notes")
            ] }
        }
        function contactCard(key) {
            const c = root.cards.find(x => x.key === key)
            if (!c)
                return JSON.stringify({ kind: "contact", id: key, problem: "contact-gone" })
            const place = mock.moved[key] || c.place || "cloud/contacts"
            const fields = ["name", "book", "categories", "emails", "phones", "addresses", "org", "title", "kind", "birthday", "urls", "notes"]
            const record = { name: c.name, book: place, categories: c.categories, emails: c.emails, phones: c.phones, addresses: c.addresses, org: c.org, title: c.title, kind: c.card === "org" ? "org" : "", birthday: c.birthday, urls: c.urls, notes: c.notes,
                             uid: c.uid, photo: c.photo, photo_web: c.photo_web, hours: c.hours, office: c.card === "org", read_only: c.read_only }
            if (c.read_only)
                Object.assign(record, { fixed: fields, says: "contact-read-only", stays: true })
            const words = list => (list || []).map(e => e.value).join(", ")
            const shown = { name: c.name, book: (mock.books.find(b => b.place === place) || { name: c.book }).name, categories: c.categories.join(", "), emails: words(c.emails), phones: words(c.phones), addresses: words(c.addresses), org: c.org, title: c.title, kind: c.card === "org" ? "thing-contact-org" : "", birthday: c.birthday, urls: c.urls.join(", "), notes: c.notes }
            const options = { books: mock.books.filter(b => !b.read_only || b.place === place).map(b => ({ value: b.place, word: b.name })), "contact-categories": [], "contact-labels": [{ value: "", word: "—" }, { value: "work", word: "label-work" }, { value: "home", word: "label-home" }, { value: "cell", word: "label-cell" }] }
            return JSON.stringify({ kind: "contact", id: key, uri: "sioul:contact/" + c.uid, title: c.name, sheet: mock.contactSheet(), shown: shown, record: record, options: options, making: false })
        }
        // A field changed on a card, a thing removed: what was asked of the forms' thread.
        property var changes: []
        property var removedThings: []
        // A person's acts (`personAct`): recorded, answered by the test itself (`thingWritten`).
        property var personActs: []
        function personAct(token, act, json) {
            mock.personActs = mock.personActs.concat([{ token: token, act: act, args: JSON.parse(json) }])
        }
        // A field changed is written into the stand-in's card, then answered a moment later as
        // the backend answers it (`things::change`): the field as the card reads it from what was
        // written (`written_as_read`), or `contact-gone`. Held (`holdAnswers`, the race tests'):
        // nothing written, nothing answered until the test says so (`answerChange`).
        property bool holdAnswers: false
        function changeThing(token, kind, id, field, value, readAs) {
            mock.changes = mock.changes.concat([{ kind: kind, id: id, field: field, value: JSON.parse(value), read: readAs === undefined ? undefined : JSON.parse(readAs) }])
            mock.tokens = mock.tokens.concat([token])
            const from = root.cards.find(c => c.key === id)
            const place = from ? (mock.moved[id] || from.place || "cloud/contacts") : ""
            if (field === "book") {
                const next = Object.assign({}, mock.moved)
                next[id] = JSON.parse(value)
                mock.moved = next
            }
            if (mock.holdAnswers)
                return
            // A move into another book: the card in that book's file, answered with its new key as
            // `contactcard::moved` gives it (review 79 R79-N2); the same book: as it is.
            if (field === "book" && from && JSON.parse(value) !== place) {
                const now = "/books/" + JSON.parse(value).split("/").pop() + "/" + id.split("/").pop()
                root.cards = root.cards.map(c => c.key === id ? Object.assign({}, c, { key: now, place: JSON.parse(value) }) : c)
                const moved = JSON.parse(mock.contactCard(now))
                Qt.callLater(() => mock.thingWritten(token, JSON.stringify({ kind: kind, id: id, now: now, field: field, problem: "", written: moved.record.book })))
                return
            }
            // A list written whole by value, sent with the list as the card read it, refused when
            // the file no longer says it (`contacts::with_field_as_read`, review 72 R72-N1): said in
            // the status line as `things::change` says it, nothing written.
            const listed = list => (Array.isArray(list) ? list : []).map(w => String(w).trim()).filter(w => w !== "")
            const held = root.cards.find(c => c.key === id)
            const asRead = readAs === undefined ? null : JSON.parse(readAs)
            if (["urls", "categories"].indexOf(field) >= 0 && asRead !== null && held && JSON.stringify(listed(asRead)) !== JSON.stringify(listed(held[field]))) {
                mock.status = "contact-changed-since"
                Qt.callLater(() => mock.thingWritten(token, JSON.stringify({ kind: kind, id: id, now: id, field: field, problem: "contact-changed-since" })))
                return
            }
            if (field !== "book")
                root.cards = root.cards.map(c => c.key === id ? mock.withField(c, field, JSON.parse(value)) : c)
            const read = JSON.parse(mock.contactCard(id))
            const answer = { kind: kind, id: id, now: id, field: field, problem: read.problem || "" }
            if (!read.problem)
                answer.written = read.record[field]
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify(answer)))
        }
        // Card `c` with `field` written as `value`, as `contacts::with_field` writes it: an
        // office's flag its `card`; labelled lines with what pairs them to the file (`was`, `at`,
        // `of`, `was_label`) read again from what was written, when the card had them.
        function withField(c, field, value) {
            if (field === "kind")
                return Object.assign({}, c, { card: value === true || value === "org" ? "org" : "" })
            if (["emails", "phones", "addresses"].indexOf(field) >= 0 && Array.isArray(value)) {
                const paired = (c[field] || []).some(e => e !== null && typeof e === "object" && e.was !== undefined)
                const saying = value.filter(e => String(e.value || "").trim() !== "")
                const lines = saying.map((e, at) => {
                    const line = Object.assign({}, e)
                    for (const key of ["was", "at", "of", "was_label"])
                        delete line[key]
                    return paired ? Object.assign(line, { was: line.value, at: at, of: saying.length, was_label: line.label || "" }) : line
                })
                return Object.assign({}, c, { [field]: lines })
            }
            return Object.assign({}, c, { [field]: value })
        }
        function removeThing(token, kind, id) {
            mock.removedThings = mock.removedThings.concat([{ kind: kind, id: id }])
        }
        // Change `at` answered as the forms' thread answers it (`things::change`): the field as
        // written in the file (`written`; by default as the card reads it now, `written_as_read`),
        // or refused with `problem`.
        property var tokens: []
        function answerChange(at, written, problem) {
            const change = Object.assign({ token: mock.tokens[mock.tokens.length - mock.changes.length + at] }, mock.changes[at])
            const answer = { kind: change.kind, id: change.id, now: change.id, field: change.field, problem: problem || "" }
            if (!problem)
                answer.written = written !== undefined ? written : JSON.parse(mock.contactCard(change.id)).record[change.field]
            mock.thingWritten(change.token, JSON.stringify(answer))
        }
        // A new contact's line as `things::line_read` reads it: its address apart from its name.
        function thingLine(kind, line) {
            const words = line.split(" ")
            const address = words.find(w => w.indexOf("@") > 0)
            return address ? JSON.stringify({ title: words.filter(w => w !== address).join(" "), fields: { emails: [{ label: "", value: address }] }, shown: { emails: address } }) : "{}"
        }
        // What was asked again after a write (`askSaid`), answered later by `answered`.
        property var saidAsks: []
        // Reads of a card asked again that never come, as when another card's ask of the same
        // kind replaces them (asked.rs keeps one ask of a kind, review 78 R78-2).
        property int dropReads: 0
        function askSaid(kind, json) {
            mock.saidAsks = mock.saidAsks.concat([kind + " " + json])
            if (kind === "thing-card" && mock.dropReads > 0) {
                mock.dropReads -= 1
                return ""
            }
            // What moving a card would cost, and a card read again, answered a moment later as the backend does.
            if (kind === "contact-move" || kind === "thing-card")
                Qt.callLater(() => mock.answered(kind + " " + json, mock.ask(kind, json)))
            return ""
        }
        // How many things the card is tied to.
        property int ties: 1
        // The address books, read only ones too, as the view lists them.
        property var books: [root.contactsBook]
        // Where each card is now, by its file, once moved ("account/id").
        property var moved: ({})
        // What a move answers: null moves it; {losses: […]} asks first, as the backend does.
        property var moveAnswer: null
        // The book the backend proposes for a new card (`newContactBook`).
        property string proposed: "cloud/contacts"
        // What was asked: the cards deleted.
        property var deleted: []
        // What was put on the clipboard.
        property var copied: []
        // The list, as the backend's property is (its change is `contactsChanged`).
        property string contacts: JSON.stringify({ contacts: root.cards.map(c => ({ key: c.key, name: c.name, email: c.emails.length > 0 ? c.emails[0].value : "", phone: c.phones.length > 0 ? c.phones[0].value : "", detail: "", title: "", photo: "", place: c.place, read_only: c.read_only })), sentence: "", can_add: true, categories: ["Clients", "Famille"], category: "", filter: {}, books: mock.books, counted: "", shown: root.cards.length, total: root.cards.length })

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textArgs(key, args) { return key + ":" + args }
        function textCounted(key, count) { return key + ":" + count }
        // The filters the head sent back, each whole (`setContactsFilter`).
        property var filters: []
        function setContactsFilter(filter) { mock.filters = mock.filters.concat([JSON.parse(filter)]) }
        function searchContacts(words) {}
        // The old synchronous reader of the hours: counted, never to be called.
        function contactHours(key) { mock.contactReadOnTheWindowsThread += 1; return "" }
        // The old synchronous reader: counted, never to be called (review 59 R59-6).
        property int readOnTheWindowsThread: 0
        function clientProfile(ref) {
            mock.readOnTheWindowsThread += 1
            return JSON.stringify({ exists: false, summary: "" })
        }
        // A card's list as the backend says it (`senders::person_json`), when a test gives one;
        // where it lives, when placed. The old synchronous readers: counted, never to be called.
        property var reach: null
        property var placed: null
        property int contactReadOnTheWindowsThread: 0
        function personOf(key) {
            mock.contactReadOnTheWindowsThread += 1
            return mock.reach ? JSON.stringify(mock.reach) : "null"
        }
        // The old synchronous readers of persons: counted, never to be called (review 62 R62-7).
        property int personsReadOnTheWindowsThread: 0
        function personOfCard(uid) {
            mock.personsReadOnTheWindowsThread += 1
            return "null"
        }
        function household() {
            mock.personsReadOnTheWindowsThread += 1
            return JSON.stringify({ persons: [], others: [], relations: [] })
        }
        // As the backend: only the books a contact can go into, those that can be written.
        function addressBooks() { return JSON.stringify(mock.books.filter(b => !b.read_only).map(b => ({ id: b.place, name: b.name }))) }
        function newContactBook() { return mock.proposed }
        // Scheduled with Undo by the backend; the stand-in keeps what was asked.
        function deleteContact(key) { mock.deleted = mock.deleted.concat([key]) }
        function placeOf(address) {
            mock.contactReadOnTheWindowsThread += 1
            return ""
        }
        // The contacts' map, read by the page when places change.
        function mapView() { return JSON.stringify({ allowed: false, tiles: "", pins: [], waiting: 0, locating: false, stopped: "" }) }
        function copyText(words) {
            mock.copied = mock.copied.concat([words])
            return true
        }
        // « Facturer »'s drafts asked of the forms' thread ({token, making}), and the old synchronous maker, counted.
        property var draftsAsked: []
        property int draftsMadeOnTheWindowsThread: 0
        function makeInvoiceDraft(token, making) { mock.draftsAsked = mock.draftsAsked.concat([{ token: token, making: JSON.parse(making) }]) }
        function newInvoiceDraft(making) {
            mock.draftsMadeOnTheWindowsThread += 1
            return JSON.stringify({ draft: "d-sync" })
        }
        // Whether the phone's app takes a geo: link (the tests' opener answers it).
        property bool geo: true
        function related(uri) {
            const out = []
            for (let i = 0; i < mock.ties; i++)
                out.push({ uri: "sioul:task/call-" + i, how: "Involves them", title: "Call the office about refund " + (i + 1), detail: "", when: "", kind: "task", found: true })
            return JSON.stringify(out)
        }
    }

    QtObject {
        id: shell

        property bool compact: true
        property string sioulLocale: "en"

        function openThing(item) {}
        property var outside: []
        function openOutside(url) { shell.outside = shell.outside.concat([url]) }
        function webAddress(words) { return opener.webAddress(words) }
        property var talks: []
        function openTalk(id, text) { shell.talks = shell.talks.concat([id]) }
        function writeTo(address) {}
        property var letterTo: null
        function writeLetterTo(fields) { letterTo = fields }
        function openPersonSheet(key, which) {}
        property var draftsOpened: []
        function openInvoiceDraft(draft) { shell.draftsOpened = shell.draftsOpened.concat([draft]) }
        function linkFrom(source) {}
        function cardRef(person) { return "" }
        // « Lire » and an agenda's line, as asked of the window.
        property var subscribed: []
        property var agendasOpened: []
        function subscribeTo(url, owner) { shell.subscribed = shell.subscribed.concat([{ url: url, owner: owner }]) }
        function openAgendaSetup(place) { shell.agendasOpened = shell.agendasOpened.concat([place]) }
        function openClient(profile) {}
        function openPerson(id) {}
        function openContact(key) {}
        // The window's card host: what was started there ({kind, fill}).
        property var started: []
        readonly property QtObject cardHost: QtObject {
            function startNew(kind, fill) {
                shell.started = shell.started.concat([{ kind: kind, fill: fill }])
            }
        }
    }

    // The side card alone, in a host of its own (the window's card host, for a new contact).
    Component {
        id: bareCard

        ThingCard {
            width: 412
            height: 891
            sioul: mock
            theme: testTheme
            window: shell
            host: QtObject {
                readonly property var window: shell
                readonly property var previous: null
                property int opened: 1
                property var ref: null
                function named(itemId, title) {}
                function close() {}
                function back() {}
            }
        }
    }

    Component {
        id: pageComponent

        ContactsPage {
            width: root.width
            height: root.height
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    // Every object under `item` that passes `test`, a scroll view's and a loader's own included.
    function all(item, test, out) {
        out = out || []
        if (!item)
            return out
        const kids = (item.children || [])
        for (let i = 0; i < kids.length; ++i) {
            const kid = kids[i]
            if (test(kid))
                out.push(kid)
            root.all(kid, test, out)
            if (kid.contentItem !== undefined && kid.contentItem !== null && kid.contentItem !== kid && kids.indexOf(kid.contentItem) < 0)
                root.all(kid.contentItem, test, out)
        }
        return out
    }

    function named(item, name) {
        return root.all(item, c => c.objectName === name)[0]
    }

    ThingOpener {
        id: opener

        window: shell
        sioul: mock
    }

    TestCase {
        name: "ContactCard"
        when: windowShown

        // Each test from the same start: one book, nothing asked yet.
        function init() {
            root.cards = [root.office, root.jeanne, root.shared]
            // A phone's, as this file's theme says, whatever a case before changed.
            shell.compact = true
            testTheme.touch = true
            testTheme.compact = true
            mock.ties = 1
            mock.books = [root.contactsBook]
            mock.moved = {}
            mock.moveAnswer = null
            mock.proposed = "cloud/contacts"
            mock.deleted = []
            mock.copied = []
            mock.status = ""
            mock.filters = []
            mock.calendars = { lines: [], agendas: [] }
            mock.saidAsks = []
            mock.dropReads = 0
            mock.holdAnswers = false
            mock.readOnTheWindowsThread = 0
            mock.changes = []
            mock.removedThings = []
            mock.reach = null
            mock.placed = null
            mock.contactReadOnTheWindowsThread = 0
            shell.started = []
            shell.subscribed = []
            shell.agendasOpened = []
        }

        // The page with a card open, laid out.
        function opened(card, width) {
            const page = createTemporaryObject(pageComponent, root, width ? { width: width, height: 800 } : {})
            page.open(card.key)
            tryVerify(() => page.card() !== null && page.card().there, 2000, "the card read")
            waitForRendering(page)
            return page
        }

        // What shows by its objectName, or by its words: visible ones only.
        function shown(page, name) {
            return root.all(page, c => c.visible && c.objectName === name)[0]
        }
        function says(page, words) {
            return root.all(page, c => c.visible && c.text === words)[0]
        }

        // A choice in a box, as a person makes it: the box opened, the line pressed.
        function choose(box, index) {
            mouseClick(box)
            tryVerify(() => box.popup.opened, 2000)
            const list = box.popup.contentItem
            tryVerify(() => list.itemAtIndex(index) !== null, 2000)
            waitForRendering(list)
            mouseClick(list.itemAtIndex(index))
            tryVerify(() => !box.popup.visible, 2000)
        }

        // Within the card's width on a phone: never past the screen's edge.
        function within(item) {
            const x = item.mapToItem(root, 0, 0).x
            verify(x >= 0 && x + item.width <= root.width + 0.5, item.objectName + ": " + x + " + " + item.width + " within " + root.width)
        }

        // The views' one head (ViewHead.qml) beside a card, on a computer and on a tablet
        // (24 November 2026: the list's ⋮ and ⚙ ended under the card): it stays inside the
        // list's column, folded to Chercher and « Filtres » there; no « new » button
        // (« Nouveau » makes a contact).
        function test_a_computer_s_list_head_beside_a_card() {
            for (const touch of [false, true]) {
                shell.compact = false
                testTheme.touch = touch
                testTheme.compact = false
                const page = createTemporaryObject(pageComponent, root, { width: 800, height: 700 })
                page.open(root.jeanne.key)
                waitForRendering(page)
                const head = shown(page, "contactsHead")
                verify(head !== undefined, "the list's head")
                const column = head.parent
                const right = column.mapToItem(root, column.width, 0).x
                verify(head.mapToItem(root, head.width, 0).x <= right + 0.5, "the head within its column")
                verify(head.folded, "folded beside the card")
                for (const name of ["viewSearch", "viewFilters", "viewMore", "contactsTabs"]) {
                    const item = shown(head, name)
                    verify(item !== undefined, name + " shown (touch " + touch + ")")
                    verify(item.mapToItem(root, item.width, 0).x <= right + 0.5, name + " within the column: " + item.mapToItem(root, item.width, 0).x + " > " + right)
                }
                verify(shown(page, "contactsNew") === undefined, "no « new » button")
            }
        }

        // Alone on a computer: the tabs Liste and Carte with ⋮ and ⚙ at their right; then
        // Chercher, Groupe (Carnets with one book: nothing to choose), « Plus de critères… »
        // and the order, each change sent back whole, the words kept.
        function test_the_head_s_filters_go_back_whole() {
            shell.compact = false
            testTheme.touch = false
            testTheme.compact = false
            mock.books = [root.contactsBook, root.teamBook]
            const page = createTemporaryObject(pageComponent, root, { width: 1400, height: 800 })
            waitForRendering(page)
            const head = shown(page, "contactsHead")
            verify(!head.folded, "the line has room")
            verify(shown(head, "contactsSettings") !== undefined && shown(head, "viewMore") !== undefined)
            const books = shown(head, "contactFiltersBooks")
            verify(books !== undefined && !books.isSet, "two books: Carnets, at rest")
            books.picked(["cloud/team"])
            compare(mock.filters.pop().books, ["cloud/team"])
            books.picked(["cloud/contacts", "cloud/team"])
            compare(mock.filters.pop().books, [], "every book ticked: none named")
            const group = shown(head, "contactFiltersGroup")
            verify(group.multi, "groups are categories: boxes, never radios (R5-3)")
            group.picked(["\u0001none"])
            let sent = mock.filters.pop()
            verify(sent.ungrouped === true && sent.groups.length === 0, JSON.stringify(sent))
            // Several ticked, « in none » beside: a card in any one shows.
            group.picked(["Clients", "\u0001none"])
            sent = mock.filters.pop()
            verify(sent.ungrouped === true && JSON.stringify(sent.groups) === JSON.stringify(["Clients"]), JSON.stringify(sent))
            group.picked(["Clients", "Famille"])
            sent = mock.filters.pop()
            verify(sent.ungrouped === false && JSON.stringify(sent.groups) === JSON.stringify(["Clients", "Famille"]), JSON.stringify(sent))
            // Every one ticked: no filter.
            group.picked(["Clients", "Famille", "\u0001none"])
            sent = mock.filters.pop()
            verify(sent.ungrouped === false && sent.groups.length === 0, JSON.stringify(sent))
            // « Tout » unticked: no filter, every box empty to tick from, never ticked again (R6-7).
            group.picked([])
            sent = mock.filters.pop()
            verify(sent.ungrouped === false && sent.groups.length === 0, JSON.stringify(sent))
            compare(group.chosen.length, 0, "nothing ticked again")
            verify(!group.isSet, "everything shown: at rest")
            // « Tout afficher »: every box ticked again, as on Papers (review 8 N1).
            head.showAll()
            mock.filters.pop()
            compare(group.chosen.length, group.ids.length, "every group ticked again")
            group.picked(["Clients"])
            compare(mock.filters.pop().groups, ["Clients"])
            head.searchText = "mar"
            shown(head, "contactsSort").picked("changed")
            sent = mock.filters.pop()
            compare(sent.sort, "changed")
            compare(sent.name, "mar", "the words searched kept")
            const more = shown(head, "contactFiltersMore")
            compare(more.said, "ui-search-more")
            more.unfold()
            const wants = root.all(more.fields, c => c.objectName === "contactFiltersWant")
            verify(wants.length === 4, "has or lacks: four")
            wants[3].activated(2)
            compare(mock.filters.pop().title, "lacks")
            more.fold()
            // The tabs: the map, then the list again.
            const tabs = shown(head, "contactsTabs")
            tabs.chosen("map")
            verify(page.mapShown)
            tabs.chosen("list")
            verify(!page.mapShown)
            // ⋮ ▸ Sélectionner: each row a box.
            head.selectAsked()
            verify(page.selecting)
        }

        // On a phone: Chercher, « Filtres », « + » (the main « Nouveau ») and ⋮, inside the screen.
        function test_a_phone_s_list_head() {
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            const head = shown(page, "contactsHead")
            verify(head.folded)
            for (const name of ["viewSearch", "viewFilters", "viewNew", "viewMore"]) {
                verify(shown(head, name) !== undefined, name + " shown")
                within(shown(head, name))
            }
        }

        // « Disponibilités » on the card (shared availability §3.2): nothing when the card has
        // no calendar line; an address an agenda here reads opens that agenda; another shows its
        // domain with « Lire », which opens « S'abonner à un agenda… » with it filled in.
        function test_the_card_s_calendar_lines() {
            const plain = opened(root.jeanne)
            wait(0)
            verify(!shown(plain, "contactCalendarsTitle"), "no line: no heading")
            mock.calendars = {
                lines: [
                    { url: "https://cloud.example.org/jeanne/busy", domain: "cloud.example.org", busy: true, place: "cloud/jeanne", name: "Jeanne's busy time", said: "" },
                    { url: "https://agenda.example.net/x", domain: "agenda.example.net", busy: true, place: "", name: "", said: "together-unread" }
                ],
                agendas: []
            }
            const page = opened(root.jeanne)
            tryVerify(() => shown(page, "contactCalendarsTitle") !== undefined, 2000, "the heading")
            const known = shown(page, "contactCalendar:cloud.example.org")
            const other = shown(page, "contactCalendar:agenda.example.net")
            verify(known && other, "both lines")
            verify(says(known, "Jeanne's busy time"), "an agenda here by its name")
            verify(!shown(known, "contactCalendarRead"), "no « Lire » for an agenda read here")
            verify(says(other, "agenda.example.net"), "another by its domain")
            within(other)
            const read = shown(other, "contactCalendarRead")
            verify(read, "« Lire »")
            mouseClick(read)
            compare(shell.subscribed, [{ url: "https://agenda.example.net/x", owner: "Jeanne Exemple" }])
            mouseClick(shown(known, "contactCalendarOpen"))
            compare(shell.agendasOpened, ["cloud/jeanne"])
        }

        // Their list is a word on « How they reach you », never a sentence row of the card's own
        // (decided in the owner's place, 24 December 2026): why in its tooltip and for a screen reader.
        function test_their_list_is_a_word_on_how_they_reach_you() {
            mock.reach = { who: "safe", circle: false, from: "card", choice: "safe", said: "On the list Safe: their mail comes in at once.", list: "Safe", own: [], choices: [] }
            try {
                const page = opened(root.jeanne)
                const sheet = shown(page, "personSheetButton")
                verify(sheet, "« How they reach you »")
                verify(sheet.text.endsWith(" · Safe"), sheet.text)
                compare(sheet.Accessible.description, "On the list Safe: their mail comes in at once.")
                verify(!says(page, "On the list Safe: their mail comes in at once."), "no sentence row")
            } finally {
                mock.reach = null
            }
        }

        // How they reach you and where they live are asked off the window's thread as the card
        // opens (implementer 66's note: both were read there), by the card's file and its
        // addresses; another card's answer or another question's place is never this card's;
        // where they live asked again when places change; no synchronous reader called.
        function test_how_they_reach_you_and_where_they_live_are_asked_off_the_window_s_thread() {
            mock.asked = []
            mock.reach = { who: "safe", circle: false, from: "card", choice: "safe", said: "On the list Safe: their mail comes in at once.", list: "Safe", own: [], choices: [] }
            try {
                const page = opened(root.jeanne)
                const block = page.block()
                verify(mock.asked.indexOf("contact-mail") >= 0, "how they reach you asked as it opens: " + mock.asked.join(","))
                verify(mock.asked.indexOf("contact-place") >= 0, "where they live asked as it opens")
                compare(block.mailAsk.args, JSON.stringify({ key: root.jeanne.key }))
                compare(block.placeAsk.args, JSON.stringify({ addresses: [root.jeanne.addresses[0].value] }))
                const sheet = () => shown(page, "personSheetButton")
                verify(sheet().text.endsWith(" · Safe"), sheet().text)
                mock.answered("contact-mail " + JSON.stringify({ key: root.office.key }), JSON.stringify({ list: "Blocked", said: "" }))
                verify(sheet().text.endsWith(" · Safe"), "another card's answer: " + sheet().text)
                // None placed: no map; a place answered for other addresses changes nothing.
                compare(block.pin, null)
                verify(!shown(page, "contactPlace"))
                mock.answered("contact-place " + JSON.stringify({ addresses: ["Elsewhere"] }), JSON.stringify({ address: "Elsewhere", lat: 1, lon: 2 }))
                compare(block.pin, null, "another question's place")
                // Its own answer read as the map's pin (read here, the map not drawn).
                const pin = block.pinOf(JSON.stringify({ address: root.jeanne.addresses[0].value, lat: 45.5, lon: 4.5, tiles: "https://tiles.example.org/" }))
                compare([pin.key, pin.name, pin.address, pin.lat, pin.lon, pin.tiles], [root.jeanne.key, "Jeanne Exemple", root.jeanne.addresses[0].value, 45.5, 4.5, "https://tiles.example.org/"], "the card's map draws from the tile server set")
                compare(block.pinOf("null"), null)
                // Addresses placed meanwhile: asked again.
                mock.asked = []
                mock.placesChanged()
                tryVerify(() => mock.asked.indexOf("contact-place") >= 0, 2000, "asked again when places change")
                // A card with no address asks nothing of the map.
                const office = opened(root.office)
                compare(office.block().placeAsk.args, "")
                compare(office.block().pin, null)
                compare(mock.contactReadOnTheWindowsThread, 0, "nothing read on the window's thread")
            } finally {
                mock.reach = null
            }
        }

        // Their sheet changed (review 66 R66-4): how they reach you is asked again, off the
        // window's thread, and its new list is the word on its button.
        function test_their_sheet_changed_reads_their_list_again() {
            mock.reach = { who: "safe", circle: false, from: "card", choice: "safe", said: "", list: "Safe", own: [], choices: [] }
            try {
                const page = opened(root.jeanne)
                const sheet = () => shown(page, "personSheetButton")
                tryVerify(() => sheet().text.endsWith(" · Safe"), 2000, "its list as it opens")
                mock.asked = []
                mock.reach = Object.assign({}, mock.reach, { list: "Screened" })
                page.block().readMail()
                verify(mock.asked.indexOf("contact-mail") >= 0, "asked again: " + mock.asked.join(","))
                // The backend says an answer again when it changed.
                mock.answered("contact-mail " + JSON.stringify({ key: root.jeanne.key }), JSON.stringify(mock.reach))
                tryVerify(() => sheet().text.endsWith(" · Screened"), 2000, sheet().text)
                compare(mock.contactReadOnTheWindowsThread, 0, "nothing read on the window's thread")
            } finally {
                mock.reach = null
            }
        }

        // « Facturer » makes its draft off the window's thread and opens it on its answer; another
        // press's answer opens nothing, nor does a second press while it is made; an error is said
        // on the card. The hours' forms take the hours their section shows (review 66 R66-7).
        function test_bill_and_hours_off_the_window_s_thread() {
            mock.draftsAsked = []
            mock.draftsMadeOnTheWindowsThread = 0
            shell.draftsOpened = []
            const page = opened(root.jeanne)
            const bill = shown(page, "contactBill")
            verify(bill, "« Facturer »")
            mouseClick(bill)
            compare(mock.draftsAsked.length, 1)
            compare(mock.draftsAsked[0].making, { client: "sioul:contact/jeanne-1" })
            verify(!bill.enabled, "one draft per press")
            mock.invoiceDraftMade("another", JSON.stringify({ draft: "d-other" }))
            compare(shell.draftsOpened, [], "another press's answer")
            mock.invoiceDraftMade(mock.draftsAsked[0].token, JSON.stringify({ draft: "d-1" }))
            compare(shell.draftsOpened, ["d-1"], "opened on its answer")
            verify(bill.enabled)
            mouseClick(bill)
            mock.invoiceDraftMade(mock.draftsAsked[1].token, JSON.stringify({ error: "invoices-no-identity" }))
            tryVerify(() => shown(page, "contactProblem") !== undefined, 2000)
            compare(shown(page, "contactProblem").text, "invoices-no-identity")
            compare(mock.draftsMadeOnTheWindowsThread, 0, "never made on the window's thread")
            // An office's hours: their forms open with what their section shows.
            const office = opened(root.office)
            tryVerify(() => office.block().hoursHeld() !== null, 2000, "the section's hours")
            compare(office.block().hoursHeld().note, root.hours.note)
            compare(office.block().hoursHeld({ note: "given" }).note, "given", "a section's own given")
            verify(mock.asked.indexOf("contact-hours") >= 0, "the hours asked: " + mock.asked.join(","))
            compare(mock.contactReadOnTheWindowsThread, 0, "the hours never read on the window's thread")
        }

        // « What Sioul keeps… »'s files and page are made by the forms' thread (`personAct("keeps")`,
        // review 63 R63-10): asked once the folder is chosen (its dialog's accept driven, review
        // 69 R69-7), with the person and that folder; only its own answer is heard, its problem
        // said in the status line.
        function test_what_sioul_keeps_is_heard_on_its_own_answer() {
            const page = createTemporaryObject(pageComponent, root, {})
            mock.personActs = []
            mock.status = ""
            const folder = findChild(page, "personKeepsFolder")
            verify(folder !== null, "its folder's dialog")
            folder.person = { id: "p-lea", name: "Léa" }
            // Opened, a folder chosen in it, accepted: as the person does.
            folder.open()
            folder.selectedFolder = "file:///stand-in/out"
            folder.accept()
            // The dialog shown and gone: the window takes the keyboard back for the tests after.
            root.Window.window.requestActivate()
            wait(20)
            compare(mock.personActs.length, 1)
            compare([mock.personActs[0].act, mock.personActs[0].args.id, mock.personActs[0].args.folder], ["keeps", "p-lea", "/stand-in/out"])
            const token = mock.personActs[0].token
            compare(page.keepsAsked, token)
            mock.thingWritten("another", JSON.stringify({ kind: "person", act: "keeps", problem: "elsewhere" }))
            compare(mock.status, "", "another asker's answer")
            compare(page.keepsAsked, token)
            mock.thingWritten(token, JSON.stringify({ kind: "person", id: "p-lea", act: "keeps", problem: "person-gone" }))
            compare(mock.status, "person-gone")
            compare(page.keepsAsked, "", "heard once")
            mock.status = ""
        }

        // « Ends… » is written by the forms' thread (`personAct("end")`, review 63 R63-10, review 69
        // R69-7): its Save asks once with the day chosen and waits; another asker's answer does
        // nothing; its problem stays in the dialog; written, the dialog closes. Cancelled while it
        // runs, or opened again for someone else, its answer is still heard: its problem in the
        // status line (review 69 R69-4).
        function test_a_person_s_end_is_written_off_the_window_s_thread() {
            const page = createTemporaryObject(pageComponent, root, {})
            mock.personActs = []
            mock.status = ""
            const form = findChild(page, "personEndForm")
            verify(form !== null)
            const dialog = form.now()
            dialog.ask({ id: "p-lea", name: "Léa", partner: false })
            tryVerify(() => dialog.opened, 2000)
            // Its foot's buttons inside the dialog, on both edges (review 96 R96-4).
            waitForRendering(dialog.footer)
            for (const b of [findChild(dialog.footer, "personEndCancel"), findChild(dialog.footer, "personEndSave")])
                verify(b.mapToItem(dialog.footer, 0, 0).x >= 0 && b.mapToItem(dialog.footer, b.width, 0).x <= dialog.footer.width + 0.5, b.objectName + " inside the dialog")
            findChild(dialog, "personEndDay").date = "2026-12-01"
            const save = findChild(dialog, "personEndSave")
            save.clicked()
            compare(mock.personActs.length, 1)
            compare([mock.personActs[0].act, mock.personActs[0].args.id, JSON.parse(mock.personActs[0].args.ending).until], ["end", "p-lea", "2026-12-01"])
            verify(!save.enabled, "one per press")
            save.clicked()
            compare(mock.personActs.length, 1)
            mock.thingWritten("another", JSON.stringify({ kind: "person", act: "end", problem: "elsewhere" }))
            verify(dialog.opened && dialog.problem === "", "another asker's answer")
            mock.thingWritten(mock.personActs[0].token, JSON.stringify({ kind: "person", id: "p-lea", act: "end", problem: "person-gone" }))
            compare(dialog.problem, "person-gone", "said in the dialog")
            verify(dialog.opened && save.enabled)
            save.clicked()
            mock.thingWritten(mock.personActs[1].token, JSON.stringify({ kind: "person", id: "p-lea", act: "end", problem: "", saved: 0, taken_out: 0 }))
            tryVerify(() => !dialog.opened, 2000, "written: closed")
            // Asked, cancelled, opened again for someone else: its problem said in the status line.
            dialog.ask({ id: "p-lea", name: "Léa", partner: false })
            tryVerify(() => dialog.opened, 2000)
            save.clicked()
            findChild(dialog, "personEndCancel").clicked()
            tryVerify(() => !dialog.opened, 2000)
            dialog.ask({ id: "p-tom", name: "Tom", partner: false })
            tryVerify(() => dialog.opened, 2000)
            verify(save.enabled, "Tom has none asked")
            mock.thingWritten(mock.personActs[2].token, JSON.stringify({ kind: "person", id: "p-lea", act: "end", problem: "person-gone" }))
            compare(mock.status, "person-gone", "said once its dialog moved on")
            compare(dialog.problem, "", "never on Tom's")
            verify(dialog.opened)
            dialog.close()
            mock.status = ""
        }

        // A postal address on the card (review 67's note: AddressLine.qml went with the pane): by
        // the addresses' heading, its way there (« Itinéraire »: a page on a computer, a geo: link on
        // a phone, to the point the map placed it at, else to its words) and its two copies, on one line and as a block; on a card
        // of a book you only read too; none on a card with no address.
        function test_an_address_gives_its_way_there_and_its_copies() {
            const before = root.cards
            const kept = Object.assign({}, root.shared, { key: "/books/kept.vcf", uid: "kept-1", addresses: [{ label: "", value: "2 Example Road\nSpringfield" }] })
            root.cards = before.concat([kept])
            try {
                const page = opened(root.jeanne)
                const acts = () => shown(page, "thingAddressActs")
                verify(acts(), "by the addresses' heading")
                within(acts())
                const block = page.block()
                const went = []
                block.way.opener = url => { went.push(url); return true }
                mouseClick(acts())
                let menu = null
                for (let i = 0; i < block.data.length; i++) {
                    if (block.data[i].objectName === "contactAddressActs")
                        menu = block.data[i]
                }
                tryVerify(() => menu.opened, 2000, "its menu")
                compare([menu.itemAt(0).text, menu.itemAt(1).text, menu.itemAt(2).text], ["map-directions", "copy-one-line", "copy-block"])
                compare(menu.itemAt(3).text, "contact-write-letter")
                menu.itemAt(3).triggered()
                compare(block.window.letterTo, { to_name: root.jeanne.name, to_address: "1 rue de l'Exemple\n99999 Exempleville", to_contact: "sioul:contact/" + root.jeanne.uid })
                menu.itemAt(0).triggered()
                // A computer opens the page, never a geo: link; a phone, the app for geo: links.
                const way = (point, os) => block.way.uris(point, root.jeanne.addresses[0].value, os)[os === "android" ? "geo" : "page"]
                compare(went, [way(null, Qt.platform.os)], "its words, none placed")
                menu.itemAt(1).triggered()
                menu.itemAt(2).triggered()
                compare(mock.copied, ["1 rue de l'Exemple, 99999 Exempleville", "1 rue de l'Exemple\n99999 Exempleville"])
                compare(mock.status, "ui-copied")
                // Placed on the map: its point; its map drawn once this device's relay runs (its tiles' address).
                mock.answered("contact-place " + block.placeAsk.args, JSON.stringify({ address: root.jeanne.addresses[0].value, lat: 45.5, lon: 4.5, tiles: "" }))
                tryVerify(() => block.pin !== null, 2000)
                block.directions(root.jeanne.addresses[0].value)
                compare(went[1], way({ lat: 45.5, lon: 4.5 }, Qt.platform.os))
                compare(way({ lat: 45.5, lon: 4.5 }, "linux"), "https://www.openstreetmap.org/directions?route=%3B45.5%2C4.5", "to its point")
                verify(!shown(page, "contactPlace"), "no relay yet: no map, nothing asked of a tile server")
                mock.answered("contact-place " + block.placeAsk.args, JSON.stringify({ address: root.jeanne.addresses[0].value, lat: 45.5, lon: 4.5, tiles: "http://127.0.0.1:9/t/" }))
                tryVerify(() => block.pin !== null && block.pin.tiles !== "", 2000)
                verify(shown(page, "contactPlace"), "its map drawn")
                compare(shown(page, "contactPlace").item.tiles, "http://127.0.0.1:9/t/", "from the relay the backend gave")
                // Its card's own point where maps are not allowed: no map, no
                // tile asked; the point still gives the way there.
                mock.answered("contact-place " + block.placeAsk.args, JSON.stringify({ address: root.jeanne.addresses[0].value, lat: 45.5, lon: 4.5, tiles: "http://127.0.0.1:9/t/", map: false }))
                tryVerify(() => block.pin !== null && block.pin.map === false, 2000)
                verify(!shown(page, "contactPlace"), "no map")
                block.directions(root.jeanne.addresses[0].value)
                compare(went[2], way({ lat: 45.5, lon: 4.5 }, Qt.platform.os), "its point, all the same")
                menu.close()
                // A book you only read: its address's acts all the same.
                const readOnly = opened(kept)
                verify(shown(readOnly, "thingAddressActs") && shown(readOnly, "thingAddressActs").enabled, "in reach on a card you only read")
                // No address: none.
                verify(!shown(opened(root.office), "thingAddressActs"), "none without an address")
            } finally {
                root.cards = before
            }
        }

        // The way there (Directions.qml): a computer opens a page whether or not an app takes geo:
        // links, never a geo: link: OpenStreetMap's directions to the address encoded once, or to
        // the point; Apple's maps on macOS. A phone tries its app for geo: links first, the page
        // when none takes it. An empty address opens nothing.
        function test_an_address_s_way_there_on_a_computer_and_a_phone() {
            const block = opened(root.jeanne).block()
            const went = []
            block.way.opener = url => { went.push(url); return mock.geo }
            const point = { lat: 48.88, lon: 2.33 }
            try {
                for (const handler of [false, true]) {
                    mock.geo = handler
                    went.length = 0
                    compare(block.way.open(null, "1 Example Road, Springfield", "linux"), "https://www.openstreetmap.org/directions?to=1%20Example%20Road%2C%20Springfield")
                    compare(block.way.open(null, "1 Example Road", "osx"), "https://maps.apple.com/?daddr=1%20Example%20Road")
                    compare(block.way.open(point, "3 rue de l'Exemple", "osx"), "https://maps.apple.com/?daddr=48.88,2.33", "Apple's maps, to its point")
                    compare(block.way.open(point, "3 rue de l'Exemple", "windows"), "https://www.openstreetmap.org/directions?route=%3B48.88%2C2.33", "to its point")
                    compare(block.way.open(point, "3 rue de l'Exemple", "linux"), "https://www.openstreetmap.org/directions?route=%3B48.88%2C2.33")
                    compare(block.way.open(null, " ", "linux"), "", "an empty address opens nothing")
                    compare(went.length, 5, "each press opens one page: " + JSON.stringify(went))
                    verify(went.every(url => url.startsWith("https://")), "a computer opens no geo: link, an app for them or not: " + JSON.stringify(went))
                }
                went.length = 0
                mock.geo = true
                compare(block.way.open(point, "3 rue de l'Exemple", "android"), "geo:48.88,2.33?q=3%20rue%20de%20l'Exemple", "a phone's app took its link")
                compare(went, ["geo:48.88,2.33?q=3%20rue%20de%20l'Exemple"], "nothing else opened")
                went.length = 0
                mock.geo = false
                compare(block.way.open(null, "1 Example Road", "android"), "https://www.openstreetmap.org/directions?to=1%20Example%20Road", "no app took it: the page")
                compare(went, ["geo:0,0?q=1%20Example%20Road", "https://www.openstreetmap.org/directions?to=1%20Example%20Road"], "its link tried first, then the page")
            } finally {
                mock.geo = true
            }
        }

        // Delete on the card's links' bar: the card closed, its removal asked of the backend
        // (`removeThing`: the ten seconds with Undo, as the row menu's Delete). A card of a book
        // you only read: Delete greyed, its fields kept as they are (its title not written, its
        // blocks greyed), its ✕ still there.
        function test_delete_on_the_card() {
            const page = opened(root.jeanne)
            const remove = shown(page, "thingDelete")
            verify(remove, "Delete on the links' bar")
            compare(remove.text, "ui-delete")
            verify(!remove.highlighted, "a colour that does not shout")
            within(remove)
            mouseClick(remove)
            compare(mock.removedThings, [{ kind: "contact", id: root.jeanne.key }], "removed through the card's one way")
            compare(page.openKey, "", "the card closed")
            const readOnly = opened(root.shared)
            verify(!shown(readOnly, "thingActions").deletable, "Delete greyed on a card of a book read only")
            verify(!readOnly.card().titleWritable, "its name not written")
            const emails = shown(readOnly, "thingBlock-emails")
            verify(emails, "its addresses shown")
            verify(root.all(emails, c => c.objectName === "thingLine-emails-0")[0].enabled === false, "never changed there")
            verify(readOnly.canGoBack, "on a phone, the window's Back closes it")
        }

        // The card's client profile line is asked off the window's thread (review 59 R59-6): at the
        // card's opening and after each write of a client, said by its answer alone; another
        // card's answer, or a write of another kind, changes nothing.
        function test_its_client_profile_is_asked_off_the_window_s_thread() {
            const page = opened(root.jeanne)
            const key = "client-profile " + JSON.stringify({ reference: "sioul:contact/jeanne-1" })
            tryVerify(() => mock.saidAsks.indexOf(key) >= 0, 2000, "asked as the card opens")
            compare(mock.saidAsks.filter(k => k === key).length, 1, "once")
            verify(!shown(page, "contactClientProfile"), "nothing said before its answer")
            mock.answered("client-profile " + JSON.stringify({ reference: "sioul:contact/other-1" }), JSON.stringify({ exists: true, summary: "Another" }))
            verify(!shown(page, "contactClientProfile"), "another card's answer")
            mock.answered(key, JSON.stringify({ exists: true, summary: "A business · France", card: "c1" }))
            tryVerify(() => shown(page, "contactClientProfile") !== undefined, 2000, "said by its answer")
            compare(shown(page, "contactClientProfile").text, "clients-profile-line:A business · France")
            compare(page.block().clientProfile.card, "c1")
            mock.thingWritten("", JSON.stringify({ kind: "task", id: "t1" }))
            compare(mock.saidAsks.filter(k => k === key).length, 1, "a task's write asks nothing")
            mock.thingWritten("", JSON.stringify({ kind: "client", id: "c1" }))
            mock.thingMade("", JSON.stringify({ kind: "client", id: "c2" }))
            compare(mock.saidAsks.filter(k => k === key).length, 3, "asked again after each write of a client")
            compare(mock.readOnTheWindowsThread, 0, "never read on the window's thread")
        }

        // A person written on their card reads the household once (« Proches », on `personsChanged`)
        // and the open card's person once, both off the window's thread; neither synchronous
        // reader is called (review 62 R62-7).
        function test_a_person_written_is_read_off_the_window_s_thread() {
            const page = opened(root.jeanne)
            verify(mock.asked.indexOf("person-of-card") >= 0, "the card's person asked as it opens")
            mock.asked = []
            mock.saidAsks = []
            mock.personsChanged()
            mock.thingWritten("", JSON.stringify({ kind: "person", id: "p-1", field: "name", problem: "" }))
            compare(mock.asked.filter(k => k === "household").length, 1, "the household asked once: " + mock.asked.join(","))
            compare(mock.saidAsks.filter(k => k.indexOf("person-of-card ") === 0).length, 1, "the card's person asked once")
            compare(mock.personsReadOnTheWindowsThread, 0, "nothing read on the window's thread")
        }

        // The page's place holds the one side card (card-unity step 13e): no box, no page margin
        // on its top, right and bottom, the same anatomy as every card (CardCheck); its ✕ closes
        // it; the links' bar at its bottom.
        function test_the_contact_is_the_side_card_in_the_page_s_place() {
            for (const width of [412, 1280]) {
                shell.compact = width < 600
                testTheme.compact = width < 600
                const page = opened(root.jeanne, width)
                const card = shown(page, "contactCard")
                verify(card, "the side card")
                compare(card.kind, "contact")
                // On a phone the window's « ‹ » closes it: no ✕ of its own there.
                compare(CardCheck.problems(card, { windowBack: width < 600 }), [])
                const top = card.mapToItem(page, 0, 0)
                compare(top.y, 0, "no page margin on its top")
                compare(Math.round(top.x + card.width), width, "nor on its right")
                compare(Math.round(top.y + card.height), page.height, "nor on its bottom")
                if (width < 600)
                    compare(top.x, 0, "on a phone, the whole page")
                verify(shown(page, "thingActions"), "its links' bar")
                if (width < 600)
                    page.back()
                else
                    CardCheck.all(card, c => c.visible === true && CardCheck.cross(c, "ui-close"))[0].clicked()
                compare(page.openKey, "", "its ✕, or a phone's Back, closes it")
            }
        }

        // Two books that can take it: its book a pill; another chosen is asked first of the
        // backend (`contact-move`): nothing to say, it moves; something lost, the question first,
        // nothing moved until « Déplacer quand même ». One book: no pill.
        function test_two_books_the_book_is_a_pill() {
            mock.books = [root.contactsBook, root.teamBook, root.sharedBook]
            const page = opened(root.jeanne)
            const card = page.card()
            verify(shown(page, "thingPill-book"), "the book's pill")
            const spot = card.spots.find(s => s.field === "book")
            card.change(spot, "cloud/team")
            tryVerify(() => mock.changes.length === 1, 2000, "moved once asked")
            compare(mock.changes[0], { kind: "contact", id: root.jeanne.key, field: "book", value: "cloud/team", read: "cloud/contacts" })
            verify(mock.asked.indexOf("contact-move") >= 0, "asked first")
            // Answered with the file it is in now: the card and the page follow it.
            tryVerify(() => card.thingId === "/books/team/jeanne.vcf" && page.openKey === card.thingId, 2000, "the card follows its new file")
            tryVerify(() => card.there && card.thing.id === card.thingId && card.thing.record.book === "cloud/team", 2000, "and reads it")
            mock.moveAnswer = { losses: ["loss-labels"] }
            card.change(spot, "cloud/contacts")
            wait(50)
            compare(mock.changes.length, 1, "nothing moved while it asks")
            const confirm = root.all(page, c => c.objectName === "thingMoveAsk")[0]
            verify(confirm && confirm.item, "the question")
            confirm.item.confirmed()
            compare(mock.changes.length, 2)
            compare(mock.changes[1].value, "cloud/contacts")
            compare(mock.changes[1].id, "/books/team/jeanne.vcf", "from the file it moved to")
            root.cards = [root.office, root.jeanne, root.shared]
            mock.books = [root.contactsBook]
            const one = opened(root.jeanne)
            verify(!shown(one, "thingPill-book"), "one book: no pill")
        }

        // A move into another book taken back by « Annuler »: the backend's answer (no token: the
        // Undo's) says the file the card is in now, back in its book; the card and the page follow
        // it, and the card shows the contact, never « gone ». The window's side alone: that the
        // Undo's answer says `now` at all (review 66 R66-6) is the backend's, pinned by
        // things.rs `a_contact_s_undo_puts_its_card_s_text_back`; the window followed `now` before
        // (review 68 R68-N5).
        function test_a_move_taken_back_follows_the_card() {
            const back = "/books/jeanne-back.vcf"
            const before = root.cards
            root.cards = before.concat([Object.assign({}, root.jeanne, { key: back })])
            try {
                const page = opened(root.jeanne)
                mock.thingWritten("", JSON.stringify({ kind: "contact", id: root.jeanne.key, now: back, field: "book", problem: "" }))
                compare(page.openKey, back, "the page follows")
                tryVerify(() => page.card().there && page.card().thing.id === back, 2000, "the card reads the file it is in now")
                compare(page.card().thing.title, "Jeanne Exemple")
                verify(page.card().thing.problem === undefined, "never gone")
            } finally {
                root.cards = before
            }
        }

        // Review 68 R68-1, review 70 R70-1: the contact's card in the window's card host is read
        // again when another program wrote its contact (a sync bringing a phone's change:
        // `itemsChanged`), by its file or its UID; another card's word, or another kind's, leaves
        // it. While words are typed in a line, that read waits: no row is made again nor refilled
        // under them. Written, they are refused when the read changed their field: nothing is sent,
        // the card shows the field as read and says so; the words stay in their row when it still
        // holds the same line, else they go, never given to another line. Written again, the
        // entries go as read, the line added elsewhere with them, kept as written (`was`, `at`,
        // `of`, `was_label`).
        function test_a_card_hears_its_contact_changed_elsewhere() {
            const entry = (label, value, at, of) => ({ label: label, value: value, was: value, at: at, of: of, was_label: label })
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-phones-0") !== undefined, 2000, "the card read")
            const asked = () => mock.saidAsks.filter(a => a.indexOf("thing-card ") === 0).length
            mock.itemsChanged("contacts", JSON.stringify([root.office.key, "office-1"]))
            mock.itemsChanged("calendars", JSON.stringify([root.jeanne.key, "jeanne-1"]))
            compare(asked(), 0, "another card's word, another kind's: not read again")
            mock.status = ""
            // Its number being typed while the phone adds a line through the server.
            const line = root.named(card, "thingLine-phones-0")
            line.forceActiveFocus()
            line.cursorPosition = line.text.length
            keyClick(Qt.Key_Backspace)
            keyClick(Qt.Key_9)
            compare(line.text, "+33 6 12 34 56 79")
            root.cards = [root.office, Object.assign({}, root.jeanne, { phones: [entry("cell", "+33 6 12 34 56 78", 0, 2), entry("work", "+33 1 00 00 00 01", 1, 2)] }), root.shared]
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            compare(asked(), 1, "its UID named: read again")
            wait(50)
            compare(card.thing.record.phones.length, 1, "not shown while words are typed")
            compare(root.named(card, "thingLine-phones-0"), line, "no row made again")
            compare(line.text, "+33 6 12 34 56 79", "what is typed stays")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 0, "refused: its field changed meanwhile")
            compare(mock.status, "card-changed-since-kept")
            compare(card.thing.record.phones.length, 2, "shown as read")
            let typed = root.named(card, "thingLine-phones-0")
            compare(typed.text, "+33 6 12 34 56 79", "its line still in its row: the words stay")
            compare(root.named(card, "thingLine-phones-1").text, "+33 1 00 00 00 01")
            tryVerify(() => typed.activeFocus, 2000, "the caret in it again")
            compare(mock.changes.length, 0, "nothing sent as the row is made again")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1)
            compare(mock.changes[0].field, "phones")
            compare(JSON.stringify(mock.changes[0].value), JSON.stringify([Object.assign(entry("cell", "+33 6 12 34 56 78", 0, 2), { value: "+33 6 12 34 56 79" }), entry("work", "+33 1 00 00 00 01", 1, 2)]), "sent as read again, the line added elsewhere with it")
            compare(JSON.stringify(card.thing.record.phones), JSON.stringify([entry("cell", "+33 6 12 34 56 79", 0, 2), entry("work", "+33 1 00 00 00 01", 1, 2)]), "kept as written: a second change pairs with its line")
            tryVerify(() => card.ownWrites.phones === undefined, 2000, "answered and read back")
            compare(asked(), 2, "the read its answer asked")
            // Typed over again; meanwhile another device puts a line before it: refused, the words go.
            mock.changes = []
            mock.status = ""
            typed.forceActiveFocus()
            typed.cursorPosition = typed.text.length
            keyClick(Qt.Key_Backspace)
            keyClick(Qt.Key_8)
            root.cards = [root.office, Object.assign({}, root.jeanne, { phones: [entry("home", "+33 4 00 00 00 02", 0, 3), entry("cell", "+33 6 12 34 56 79", 1, 3), entry("work", "+33 1 00 00 00 01", 2, 3)] }), root.shared]
            mock.itemsChanged("contacts", JSON.stringify([root.jeanne.key]))
            compare(asked(), 3, "its file named: read again")
            wait(50)
            compare(card.thing.record.phones.length, 2, "not shown while words are typed")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 0, "never written over the line now in its row")
            compare(mock.status, "card-changed-since")
            compare(card.thing.record.phones.length, 3)
            tryVerify(() => root.named(card, "thingLine-phones-0").text === "+33 4 00 00 00 02", 2000, "its row shows its line as read")
            compare(root.named(card, "thingLine-phones-1").text, "+33 6 12 34 56 79", "the line typed in, as read")
            wait(50)
            compare(mock.changes.length, 0, "nothing sent as the row is made again")
            // Not typing: shown as read again at once.
            root.named(card, "thingLine-phones-0").focus = false
            root.cards = [root.office, Object.assign({}, root.jeanne, { phones: [entry("cell", "+33 6 00 00 00 00", 0, 3), entry("home", "+33 4 00 00 00 02", 1, 3), entry("work", "+33 1 00 00 00 01", 2, 3)] }), root.shared]
            mock.itemsChanged("contacts", "[]")
            tryVerify(() => root.named(card, "thingLine-phones-0").text === "+33 6 00 00 00 00", 2000, "every item named: read again")
            compare(mock.changes.length, 0)
        }

        // Their conversations of texts, each a link into Texts, a group said as one, read again
        // when the texts or the card change; their websites, each opened in the browser.
        function test_their_texts_and_their_websites_are_links() {
            shell.talks = []
            shell.outside = []
            mock.talks = ({ "jeanne-1": [
                { id: "+33199001234", title: "01 99 00 12 34", last: "See you\nat nine", when: "09:06", group: false },
                { id: "+33199001234,+33465710042", title: "Jeanne, Noa", last: "Dinner?", when: "Yesterday", group: true }] })
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "example.org/b", "ask at the desk", "https://www.bank.example@elsewhere.example.org/a"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            const talks = () => root.all(card.contactPart, c => c.objectName === "contactTalk" && c.visible)
            tryVerify(() => card.there && talks().length === 2, 2000, "both conversations")
            compare(talks().map(t => t.text), ["01 99 00 12 34", mock.textWith("contact-texts-group", "names", "Jeanne, Noa")])
            verify(root.named(card, "contactTalksTitle").visible)
            talks()[1].activated()
            compare(shell.talks, ["+33199001234,+33465710042"])
            const sites = root.all(card.contactPart, c => c.objectName === "contactWebsite")
            compare(sites.map(s => s.text), ["https://a.example.org", "example.org/b", "ask at the desk", "elsewhere.example.org"], "a name put before the site is not shown as it")
            compare(sites.map(s => s.enabled), [true, true, false, true])
            sites[1].activated()
            compare(shell.outside, ["https://example.org/b"])
            // Their number on another card now: none left here.
            mock.talks = ({})
            const asks = mock.asked.length
            mock.sharedIn("data/texts/log")
            verify(mock.asked.slice(asks).indexOf("contact-texts") >= 0, "asked again")
            mock.answered("contact-texts " + JSON.stringify({ uid: "jeanne-1" }), JSON.stringify({ talks: [] }))
            tryVerify(() => talks().length === 0)
            verify(!root.named(card, "contactTalksTitle").visible)
            // Another's card never shows them.
            mock.talks = ({ "jeanne-1": [{ id: "+33199001234", title: "01 99 00 12 34", last: "", when: "", group: false }] })
            card.show("contact", root.office.key)
            tryVerify(() => card.there && card.thing.id === root.office.key)
            wait(50)
            compare(talks().length, 0)
            mock.talks = ({})
        }

        // Review 70 R70-1, the review's probes on a list written whole by value (a contact's web
        // addresses): words typed in « b » while another device puts « z » first, then the same
        // count changed under a line being typed; nothing is ever written over another line.
        function test_words_typed_are_never_written_over_another_line() {
            mock.status = ""
            mock.changes = []
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-1") !== undefined, 2000, "the card read")
            // z added before b while « x » is typed at b's end: refused, b's row now holds a: the words go.
            let b = root.named(card, "thingLine-urls-1")
            b.forceActiveFocus()
            b.cursorPosition = b.text.length
            keyClick(Qt.Key_X)
            compare(b.text, "https://b.example.orgx")
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://z.example.org", "https://a.example.org", "https://b.example.org"] }), root.shared]
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            wait(50)
            compare(root.named(card, "thingLine-urls-1"), b, "no row made again while typing")
            compare(b.text, "https://b.example.orgx")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 0, "a is never taken out")
            compare(mock.status, "card-changed-since")
            tryVerify(() => root.named(card, "thingLine-urls-2") !== undefined, 2000)
            compare([0, 1, 2].map(i => root.named(card, "thingLine-urls-" + i).text), ["https://z.example.org", "https://a.example.org", "https://b.example.org"], "shown as read")
            wait(50)
            compare(mock.changes.length, 0, "nothing sent as the rows are made again")
            // The same count: « x » typed in a's row while another device makes the list b, c.
            mock.status = ""
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org"] }), root.shared]
            root.named(card, "thingLine-urls-0").focus = false
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            // Read at once (nothing typed); the rows made again once the old ones are gone.
            tryVerify(() => card.thing.record.urls.length === 2, 2000)
            wait(50)
            compare([root.named(card, "thingLine-urls-0").text, root.named(card, "thingLine-urls-2")], ["https://a.example.org", undefined])
            const a = root.named(card, "thingLine-urls-0")
            a.forceActiveFocus()
            a.cursorPosition = a.text.length
            keyClick(Qt.Key_X)
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://b.example.org", "https://c.example.org"] }), root.shared]
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            wait(50)
            compare(a.text, "https://a.example.orgx", "no row refilled while typing")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 0, "b is never taken out, a never written back")
            compare(mock.status, "card-changed-since")
            compare(root.named(card, "thingLine-urls-0"), a, "the same rows")
            compare([a.text, root.named(card, "thingLine-urls-1").text], ["https://b.example.org", "https://c.example.org"], "shown as read")
            // Typed again, nothing changed meanwhile: written over its own line alone.
            a.cursorPosition = a.text.length
            keyClick(Qt.Key_Y)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1)
            compare(JSON.stringify(mock.changes[0].value), JSON.stringify(["https://b.example.orgy", "https://c.example.org"]))
        }

        // Review 72 R72-1's gap, R72-N1 (and R70-N7): web addresses and categories, written whole by
        // value, are sent with the list as the card read it. Another device's change that reaches
        // the file before the card hears of it (no read yet) refuses the write (Rust's
        // `with_field_as_read`): nothing written over it, said, and the card reads it again. Typed
        // again, the write goes over the list as read; a write after the card's own write sends
        // that write's answer as its read.
        function test_a_list_changed_elsewhere_before_the_card_heard_is_never_written_over() {
            mock.status = ""
            mock.changes = []
            const urls = list => root.cards = [root.office, Object.assign({}, root.jeanne, { urls: list, categories: root.cards.find(c => c.key === root.jeanne.key).categories }), root.shared]
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org"], categories: ["Amis"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-1") !== undefined, 2000, "the card read")
            // Another device makes b z; the card has not heard of it.
            urls(["https://a.example.org", "https://z.example.org"])
            const b = root.named(card, "thingLine-urls-1")
            b.forceActiveFocus()
            b.cursorPosition = b.text.length
            keyClick(Qt.Key_X)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "sent")
            compare(JSON.stringify(mock.changes[0].read), JSON.stringify(["https://a.example.org", "https://b.example.org"]), "with the list as the card read it")
            tryVerify(() => mock.status === "contact-changed-since", 2000, "refused, said")
            tryVerify(() => card.thing.record.urls[1] === "https://z.example.org", 2000, "read again")
            wait(50)
            compare([root.named(card, "thingLine-urls-0").text, root.named(card, "thingLine-urls-1").text], ["https://a.example.org", "https://z.example.org"], "shown as the file holds it")
            compare(root.cards.find(c => c.key === root.jeanne.key).urls, ["https://a.example.org", "https://z.example.org"], "never written over")
            verify(card.ownWrites.urls === undefined, "the refused write left")
            // Typed again over the list as read: written.
            const z = root.named(card, "thingLine-urls-1")
            z.forceActiveFocus()
            z.cursorPosition = z.text.length
            keyClick(Qt.Key_Y)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2)
            compare(JSON.stringify(mock.changes[1].read), JSON.stringify(["https://a.example.org", "https://z.example.org"]))
            tryVerify(() => card.ownWrites.urls === undefined && card.thing.record.urls[1] === "https://z.example.orgy", 2000, "written, read back")
            compare(root.cards.find(c => c.key === root.jeanne.key).urls, ["https://a.example.org", "https://z.example.orgy"])
            // Categories, a pill's choice: the same.
            mock.status = ""
            const categories = card.spots.find(s => s.field === "categories")
            root.cards = root.cards.map(c => c.key === root.jeanne.key ? Object.assign({}, c, { categories: ["Amis", "Club"] }) : c)
            card.change(categories, ["Amis", "Voisins"])
            compare(JSON.stringify(mock.changes[2].read), JSON.stringify(["Amis"]), "the categories as read")
            tryVerify(() => mock.status === "contact-changed-since", 2000, "refused, said")
            tryVerify(() => JSON.stringify(card.thing.record.categories) === JSON.stringify(["Amis", "Club"]), 2000, "read again")
            compare(root.cards.find(c => c.key === root.jeanne.key).categories, ["Amis", "Club"], "never written over")
            card.change(categories, ["Amis", "Club", "Voisins"])
            compare(JSON.stringify(mock.changes[3].read), JSON.stringify(["Amis", "Club"]))
            tryVerify(() => card.ownWrites.categories === undefined, 2000, "answered")
            compare(root.cards.find(c => c.key === root.jeanne.key).categories, ["Amis", "Club", "Voisins"], "written")
        }

        // A write made right after the card's own write, before its read, sends that write as its
        // read: the answer's `written` once heard, else the list as the card sent it, never the
        // list as read before it (which the file no longer says, and would refuse).
        function test_a_second_write_is_sent_over_the_card_s_own_first() {
            mock.status = ""
            mock.changes = []
            mock.holdAnswers = true
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org"], categories: ["Amis"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there, 2000, "the card read")
            const categories = card.spots.find(s => s.field === "categories")
            card.change(categories, ["Amis", "Club"])
            card.change(categories, ["Amis", "Club", "Voisins"])
            compare(JSON.stringify(mock.changes.map(c => c.read)), JSON.stringify([["Amis"], ["Amis", "Club"]]), "the second over the first as sent")
            root.cards = root.cards.map(c => c.key === root.jeanne.key ? Object.assign({}, c, { categories: ["Amis", "Club", "Voisins"] }) : c)
            mock.answerChange(0, ["Amis", "Club"])
            mock.answerChange(1, ["Amis", "Club", "Voisins"])
            mock.dropReads = 1
            card.change(categories, ["Club", "Voisins"])
            compare(JSON.stringify(mock.changes[2].read), JSON.stringify(["Amis", "Club", "Voisins"]), "over its answered write")
        }

        // Review 72 R72-1, probe (b): « x » typed in b while another device makes a a2, then a
        // clicked: refused, the words go, the card waits on no row; the phone's next change is
        // shown at once, and words then typed in a are written over the list as read.
        function test_a_refused_line_left_waits_on_nothing() {
            mock.status = ""
            mock.changes = []
            const urls = list => {
                root.cards = [root.office, Object.assign({}, root.jeanne, { urls: list }), root.shared]
                mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            }
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-1") !== undefined, 2000, "the card read")
            const b = root.named(card, "thingLine-urls-1")
            b.forceActiveFocus()
            b.cursorPosition = b.text.length
            keyClick(Qt.Key_X)
            urls(["https://a2.example.org", "https://b.example.org"])
            wait(50)
            compare(b.text, "https://b.example.orgx", "not refilled while typing")
            const a = root.named(card, "thingLine-urls-0")
            mouseClick(a)
            verify(a.activeFocus, "the caret where the click put it")
            compare(mock.changes.length, 0, "nothing written")
            compare(mock.status, "card-changed-since")
            compare(card.typing, null, "the card waits on no row")
            compare([a.text, b.text], ["https://a2.example.org", "https://b.example.org"], "shown as read, the words gone")
            // a left without typing; the phone's next change: shown at once.
            a.focus = false
            urls(["https://a3.example.org", "https://b.example.org"])
            tryCompare(a, "text", "https://a3.example.org")
            compare(mock.changes.length, 0)
            // Typed in a and left: written over the list as read.
            a.forceActiveFocus()
            a.cursorPosition = a.text.length
            keyClick(Qt.Key_Y)
            a.focus = false
            compare(mock.changes.length, 1)
            compare(JSON.stringify(mock.changes[0].value), JSON.stringify(["https://a3.example.orgy", "https://b.example.org"]))
            compare(card.typing, null)
        }

        // Review 72 R72-N2: words typed in a new line while another device appends a line are
        // never written over that line: refused at Enter (the field's count changed), nothing
        // sent, the line appended shown; Enter again sends nothing.
        function test_a_new_line_typed_never_goes_over_a_line_appended() {
            mock.status = ""
            mock.changes = []
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-0") !== undefined, 2000, "the card read")
            root.named(root.named(card, "thingBlock-urls"), "thingAddLine").clicked()
            tryVerify(() => root.named(card, "thingLine-urls-1") !== undefined && root.named(card, "thingLine-urls-1").activeFocus, 2000, "a line added, the caret in it")
            keyClick(Qt.Key_N)
            compare(root.named(card, "thingLine-urls-1").text, "n")
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://z.example.org"] }), root.shared]
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            wait(50)
            compare(card.thing.record.urls.length, 1, "not shown while words are typed")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 0, "never written over the line appended")
            tryVerify(() => card.thing.record.urls.length === 2, 2000)
            wait(50)
            compare(root.named(card, "thingLine-urls-1").text, "https://z.example.org", "the line appended shown as read")
            // Review 73 R73-N3: the new line refused goes with its words; no row takes its caret.
            compare(card.pendingLines.urls || 0, 0, "no empty line left")
            verify(!root.named(card, "thingLine-urls-1").activeFocus, "the line appended never takes the caret")
            verify(root.named(card, "thingLine-urls-2") === undefined)
            keyClick(Qt.Key_Return)
            wait(50)
            compare(mock.changes.length, 0, "Enter again sends nothing")
            compare(root.named(card, "thingLine-urls-1").text, "https://z.example.org")
            compare(mock.status, "card-changed-since", "said: the words went")
        }

        // Review 72 R72-N5: a number written, then another typed before the card is read again.
        // The read laying the first out the writer's way (a 4.0 card's `tel:`) is no change made
        // meanwhile: the second is written over the list as read. A read where another line
        // changed too, or one that still says the first as before its write, is a change: refused.
        function test_a_line_written_then_another_typed_before_the_read() {
            mock.holdAnswers = true
            const entry = (label, value, at) => ({ label: label, value: value, was: value, at: at, of: 3, was_label: label })
            mock.status = ""
            mock.changes = []
            const phones = list => {
                root.cards = [root.office, Object.assign({}, root.jeanne, { phones: list.map((p, at) => entry(p[0], p[1], at)) }), root.shared]
                mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            }
            root.cards = [root.office, Object.assign({}, root.jeanne, { phones: [entry("cell", "+33 6 12 34 56 78", 0), entry("work", "+33 1 00 00 00 01", 1), entry("home", "+33 4 00 00 00 02", 2)] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-phones-2") !== undefined, 2000, "the card read")
            const first = root.named(card, "thingLine-phones-0")
            const second = root.named(card, "thingLine-phones-1")
            // The first number written as the second line is clicked; a digit typed there.
            const writeFirstThenType = (digit, key) => {
                first.forceActiveFocus()
                first.cursorPosition = first.text.length
                keyClick(Qt.Key_Backspace)
                keyClick(digit)
                second.forceActiveFocus()
                second.cursorPosition = second.text.length
                keyClick(key)
            }
            writeFirstThenType(Qt.Key_9, Qt.Key_2)
            compare(mock.changes.length, 1, "the first written")
            phones([["cell", "tel:+33612345679"], ["work", "+33 1 00 00 00 01"], ["home", "+33 4 00 00 00 02"]])
            // Its answer: the file as the write left it, the writer's layout.
            mock.answerChange(0)
            wait(50)
            compare(card.thing.record.phones[0].value, "+33 6 12 34 56 79", "the read waits for the second")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2, "not refused for the writer's own layout")
            compare(mock.status, "")
            compare(mock.changes[1].value.map(e => e.value), ["tel:+33612345679", "+33 1 00 00 00 012", "+33 4 00 00 00 02"], "over the list as read")
            // Answered and read back; again, and another device changes the third number meanwhile: refused.
            phones([["cell", "tel:+33612345679"], ["work", "+33 1 00 00 00 012"], ["home", "+33 4 00 00 00 02"]])
            mock.answerChange(1)
            second.focus = false
            tryVerify(() => card.thing.record.phones[1].value === "+33 1 00 00 00 012", 2000)
            mock.changes = []
            writeFirstThenType(Qt.Key_8, Qt.Key_3)
            compare(mock.changes.length, 1)
            phones([["cell", "tel:+33612345678"], ["work", "+33 1 00 00 00 012"], ["home", "+33 4 00 00 00 05"]])
            wait(50)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "another line changed meanwhile: refused")
            verify(mock.status.indexOf("card-changed-since") === 0, mock.status)
            // Its answer: written before the other device's change.
            mock.answerChange(0, [["cell", "tel:+33612345678"], ["work", "+33 1 00 00 00 012"], ["home", "+33 4 00 00 00 02"]].map((p, at) => entry(p[0], p[1], at)))
            // Read back; again, and the read that comes still says the first as before its write: refused.
            second.focus = false
            tryVerify(() => card.ownWrites.phones === undefined, 2000, "the read asked after the answer came")
            phones([["cell", "tel:+33612345678"], ["work", "+33 1 00 00 00 012"], ["home", "+33 4 00 00 00 05"]])
            tryVerify(() => card.thing.record.phones[2].value === "+33 4 00 00 00 05" && second.text === "+33 1 00 00 00 012", 2000)
            mock.changes = []
            mock.status = ""
            writeFirstThenType(Qt.Key_7, Qt.Key_4)
            compare(mock.changes.length, 1)
            phones([["cell", "tel:+33612345678"], ["work", "+33 1 00 00 00 012"], ["home", "+33 4 00 00 00 05"]])
            wait(50)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "a read made before the write: never written back over it")
            verify(mock.status.indexOf("card-changed-since") === 0, mock.status)
        }

        // Review 73 R73-3 (probe PS): « 1 » typed in a and written by Enter, « 2 » typed on the
        // same line before the card is read again, and another device makes it aZ meanwhile:
        // Enter is refused, nothing sent over aZ. The row typed in is one the card's own write
        // changed: its new words never pass for the writer's own layout (`sameBut`).
        function test_the_line_just_written_then_changed_elsewhere_is_refused() {
            mock.holdAnswers = true
            mock.status = ""
            mock.changes = []
            const urls = list => {
                root.cards = [root.office, Object.assign({}, root.jeanne, { urls: list }), root.shared]
                mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            }
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-1") !== undefined, 2000, "the card read")
            const a = root.named(card, "thingLine-urls-0")
            a.forceActiveFocus()
            a.cursorPosition = a.text.length
            keyClick(Qt.Key_1)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "« 1 » written")
            compare(JSON.stringify(mock.changes[0].value), JSON.stringify(["https://a.example.org1", "https://b.example.org"]))
            keyClick(Qt.Key_2)
            compare(card.typing.index, 0, "typed on the line just written")
            urls(["https://aZ.example.org", "https://b.example.org"])
            wait(50)
            compare(a.text, "https://a.example.org12", "not refilled while typing")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "never written over aZ")
            compare(mock.status, "card-changed-since")
            wait(50)
            compare(root.named(card, "thingLine-urls-0").text, "https://aZ.example.org", "shown as read")
            compare(mock.changes.length, 1)
        }

        // Review 74 R74-1 (probes PU, PU2): « x » typed in b and taken back, so b says what it held;
        // another device puts z first meanwhile; b left (PU) or Enter pressed (PU2). The read is
        // shown, its rows made again, and the old row writes nothing: never [z, b, b], a taken out.
        function test_a_line_typed_back_then_left_writes_nothing_over_a_list_changed_meanwhile() {
            typedBackThenEnded("left")
        }
        function test_a_line_typed_back_then_entered_writes_nothing_over_a_list_changed_meanwhile() {
            typedBackThenEnded("enter")
        }
        function typedBackThenEnded(ends) {
            mock.status = ""
            mock.changes = []
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-1") !== undefined, 2000, "the card read")
            const b = root.named(card, "thingLine-urls-1")
            b.forceActiveFocus()
            b.cursorPosition = b.text.length
            keyClick(Qt.Key_X)
            keyClick(Qt.Key_Backspace)
            compare(b.text, "https://b.example.org", "typed back as it was")
            compare(card.typing.index, 1, "the words still typed")
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://z.example.org", "https://a.example.org", "https://b.example.org"] }), root.shared]
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            tryVerify(() => card.parked !== null, 2000, "the read waits")
            if (ends === "left")
                b.focus = false
            else
                keyClick(Qt.Key_Return)
            compare(mock.changes.length, 0, ends + ": a is never taken out")
            compare(card.typing, null, ends + ": the card waits on no row")
            compare(card.parked, null, ends + ": the read shown")
            tryVerify(() => root.named(card, "thingLine-urls-2") !== undefined, 2000, ends + ": the rows made again")
            wait(50)
            compare([0, 1, 2].map(i => root.named(card, "thingLine-urls-" + i).text), ["https://z.example.org", "https://a.example.org", "https://b.example.org"], ends + ": the lines as read")
            compare(mock.changes.length, 0, ends + ": nothing sent as the rows are made again")
        }

        // Review 73 R73-N5: words typed in b while a line is appended elsewhere, then b left for
        // no line: refused, the words go, and no row made again takes the caret back.
        function test_a_refused_line_left_gives_no_row_the_caret() {
            mock.status = ""
            mock.changes = []
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-1") !== undefined, 2000, "the card read")
            const b = root.named(card, "thingLine-urls-1")
            b.forceActiveFocus()
            b.cursorPosition = b.text.length
            keyClick(Qt.Key_X)
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org", "https://c.example.org"] }), root.shared]
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            wait(50)
            b.focus = false
            compare(mock.changes.length, 0)
            compare(mock.status, "card-changed-since")
            compare(card.focusLine, null)
            tryVerify(() => root.named(card, "thingLine-urls-2") !== undefined, 2000, "the lines as read")
            wait(50)
            verify(!root.named(card, "thingLine-urls-1").activeFocus, "no row takes the caret back")
            compare(root.named(card, "thingLine-urls-1").text, "https://b.example.org")
            compare(card.typing, null)
        }

        // Review 73 R73-2 (probe PH): a written « a1 », then « a12 »; a digit typed in b; the read
        // asked after the first write ([a1, b]) comes only now. It is no layout of the card's own
        // last write: Enter is refused, never [a1, bx] sent over « a12 »; the words wait in b.
        function test_a_read_between_two_writes_never_puts_the_older_back() {
            mock.holdAnswers = true
            mock.status = ""
            mock.changes = []
            const urls = list => {
                root.cards = [root.office, Object.assign({}, root.jeanne, { urls: list }), root.shared]
                mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            }
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-1") !== undefined, 2000, "the card read")
            const a = root.named(card, "thingLine-urls-0")
            const b = root.named(card, "thingLine-urls-1")
            a.forceActiveFocus()
            a.cursorPosition = a.text.length
            keyClick(Qt.Key_1)
            keyClick(Qt.Key_Return)
            keyClick(Qt.Key_2)
            keyClick(Qt.Key_Return)
            compare(mock.changes.map(c => c.value[0]), ["https://a.example.org1", "https://a.example.org12"], "written twice")
            b.forceActiveFocus()
            b.cursorPosition = b.text.length
            keyClick(Qt.Key_X)
            // The read made between the two writes.
            urls(["https://a.example.org1", "https://b.example.org"])
            wait(50)
            compare(b.text, "https://b.example.orgx", "not refilled while typing")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2, "never « a1 » sent back over « a12 »")
            compare(mock.status, "card-changed-since-kept")
            compare(card.typing.index, 1, "the words wait in b")
            compare(b.text, "https://b.example.orgx")
            // Both writes answered, then the second read back (its line as sent): Enter writes b's
            // words over it.
            mock.answerChange(0, ["https://a.example.org1", "https://b.example.org"])
            mock.answerChange(1, ["https://a.example.org12", "https://b.example.org"])
            urls(["https://a.example.org12", "https://b.example.org"])
            wait(50)
            compare(b.text, "https://b.example.orgx", "still waiting")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 3)
            compare(JSON.stringify(mock.changes[2].value), JSON.stringify(["https://a.example.org12", "https://b.example.orgx"]))
            compare(card.typing, null)
        }

        // Review 74 R74-2 (probe PA2): the same two writes, and the read made between them lays
        // « a1 » out the writer's way (« a1/ »). It says neither what the first write sent nor the
        // last: while two writes are not read back, a line they changed passes only as the last
        // sent it. Enter is refused, never [a1/, bx] sent over « a12 »; the words wait in b.
        function test_a_read_between_two_writes_laid_out_never_puts_the_older_back() {
            mock.holdAnswers = true
            mock.status = ""
            mock.changes = []
            const urls = list => {
                root.cards = [root.office, Object.assign({}, root.jeanne, { urls: list }), root.shared]
                mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            }
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-1") !== undefined, 2000, "the card read")
            const a = root.named(card, "thingLine-urls-0")
            const b = root.named(card, "thingLine-urls-1")
            a.forceActiveFocus()
            a.cursorPosition = a.text.length
            keyClick(Qt.Key_1)
            keyClick(Qt.Key_Return)
            keyClick(Qt.Key_2)
            keyClick(Qt.Key_Return)
            compare(mock.changes.map(c => c.value[0]), ["https://a.example.org1", "https://a.example.org12"], "written twice")
            b.forceActiveFocus()
            b.cursorPosition = b.text.length
            keyClick(Qt.Key_X)
            // The read made between the two writes, « a1 » laid out the writer's way.
            urls(["https://a.example.org1/", "https://b.example.org"])
            wait(50)
            compare(b.text, "https://b.example.orgx", "not refilled while typing")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2, "never « a1/ » sent back over « a12 »")
            compare(mock.status, "card-changed-since-kept")
            compare(card.typing.index, 1, "the words wait in b")
            compare(b.text, "https://b.example.orgx")
        }

        // Review 73 R73-N5: the same two writes, and a read made before both comes while b is
        // typed: the line as it was before the first write is never taken for the writer's
        // layout of the second (`before` kept over several writes): refused, nothing sent.
        function test_a_read_before_two_writes_never_puts_the_first_back() {
            mock.holdAnswers = true
            mock.status = ""
            mock.changes = []
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-1") !== undefined, 2000, "the card read")
            const a = root.named(card, "thingLine-urls-0")
            const b = root.named(card, "thingLine-urls-1")
            a.forceActiveFocus()
            a.cursorPosition = a.text.length
            keyClick(Qt.Key_1)
            keyClick(Qt.Key_Return)
            keyClick(Qt.Key_2)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2, "written twice")
            b.forceActiveFocus()
            b.cursorPosition = b.text.length
            keyClick(Qt.Key_X)
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            wait(50)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2, "never « a » sent back over « a12 »")
            compare(mock.status, "card-changed-since-kept")
        }

        // Review 75 R75-2 (probes O1otherBefore, O1stale): « a1 » written, « x » typed in b, and a
        // read made before that write reached the file comes, another device's « z » in a's place.
        // The write not answered yet, no read is taken for it: Enter is refused, the words wait in
        // b; Enter again, from the read shown, still writes nothing. The write answered as written
        // and its read come: Enter writes b's words over it, « a1 » kept.
        function test_a_read_older_than_the_card_s_own_write_never_puts_it_back() {
            mock.holdAnswers = true
            mock.status = ""
            mock.changes = []
            const urls = list => {
                root.cards = [root.office, Object.assign({}, root.jeanne, { urls: list }), root.shared]
                mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            }
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org", "https://c.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-2") !== undefined, 2000, "the card read")
            const a = root.named(card, "thingLine-urls-0")
            const b = root.named(card, "thingLine-urls-1")
            a.forceActiveFocus()
            a.cursorPosition = a.text.length
            keyClick(Qt.Key_1)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "« a1 » written")
            b.forceActiveFocus()
            b.cursorPosition = b.text.length
            keyClick(Qt.Key_X)
            urls(["https://z.example.org", "https://b.example.org", "https://c.example.org"])
            tryVerify(() => card.parked !== null, 2000, "the read waits")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "never [z, bx, c] sent over « a1 »")
            compare(mock.status, "card-changed-since-kept")
            compare(card.typing.index, 1, "the words wait in b")
            compare(b.text, "https://b.example.orgx")
            // Enter again, the write still not answered: the read shown is no base.
            mock.status = ""
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "never written from the read shown, older than « a1 »")
            compare(mock.status, "card-changed-since-kept")
            compare(b.text, "https://b.example.orgx", "the words still wait")
            // The same older read again: no base either.
            mock.status = ""
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            tryVerify(() => card.parked !== null, 2000, "the same read waits")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "never written from the same read older than « a1 »")
            compare(mock.status, "card-changed-since-kept")
            // A field of the card's written from that read waits too.
            card.change(card.spots.find(s => s.field === "urls"), ["https://z.example.org", "https://b.example.org"])
            compare(mock.changes.length, 1, "no write from the read older than « a1 »")
            // Answered as written, then read back: Enter writes the words over it.
            urls(["https://a.example.org1", "https://b.example.org", "https://c.example.org"])
            mock.answerChange(0)
            wait(50)
            mock.status = ""
            b.forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2, "written once the read of « a1 » came")
            compare(JSON.stringify(mock.changes[1].value), JSON.stringify(["https://a.example.org1", "https://b.example.orgx", "https://c.example.org"]))
            compare(mock.status, "")
            compare(card.typing, null)
        }

        // Review 78 R78-2: the same older read shown, then the card's write answered, and the read
        // its answer asks never comes (another card's ask replaced it). Enter, refused while the
        // card shows the older read, asks that read again: it comes, and the next Enter writes
        // the words over « a1 ».
        function test_a_refused_enter_asks_again_for_the_read_of_its_own_write() {
            mock.status = ""
            mock.changes = []
            const card = olderReadShown()
            const b = root.named(card, "thingLine-urls-1")
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org1", "https://b.example.org", "https://c.example.org"] }), root.shared]
            mock.dropReads = 1
            mock.answerChange(0)
            wait(50)
            compare(card.parked, null, "the read the answer asked never came")
            verify(card.ownWrites.urls.over === true, "still over")
            mock.status = ""
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "refused while the older read is shown")
            compare(mock.status, "card-changed-since-kept")
            tryVerify(() => card.parked !== null, 2000, "the read asked again")
            mock.status = ""
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2, "written once that read came")
            compare(JSON.stringify(mock.changes[1].value), JSON.stringify(["https://a.example.org1", "https://b.example.orgx", "https://c.example.org"]))
            compare(mock.status, "")
            compare(b.text, "https://b.example.orgx")
        }

        // The same, the field changed by a choice rather than words: refused while the older read
        // is shown, it asks that read again, and the next choice is written.
        function test_a_refused_choice_asks_again_for_the_read_of_its_own_write() {
            mock.status = ""
            mock.changes = []
            const card = olderReadShown()
            root.named(card, "thingLine-urls-1").focus = false
            compare(mock.status, "card-changed-since", "the words left go, said")
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org1", "https://b.example.org", "https://c.example.org"] }), root.shared]
            mock.dropReads = 1
            mock.answerChange(0)
            wait(50)
            verify(card.ownWrites.urls.over === true, "still over")
            const urls = card.spots.find(s => s.field === "urls")
            mock.status = ""
            card.change(urls, ["https://q.example.org"])
            compare(mock.changes.length, 1, "refused while the older read is shown")
            compare(mock.status, "card-changed-since")
            tryVerify(() => card.ownWrites.urls === undefined, 2000, "the read asked again came")
            compare(card.thing.record.urls[0], "https://a.example.org1")
            mock.status = ""
            card.change(urls, ["https://q.example.org"])
            compare(mock.changes.length, 2, "the next choice written")
            compare(mock.status, "")
        }

        // « a1 » written and not answered, « x » typed in b, then a read made before that write
        // comes (z in a's place): Enter is refused and the words wait in b.
        function olderReadShown() {
            mock.holdAnswers = true
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org", "https://c.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-2") !== undefined, 2000, "the card read")
            const a = root.named(card, "thingLine-urls-0")
            const b = root.named(card, "thingLine-urls-1")
            a.forceActiveFocus()
            a.cursorPosition = a.text.length
            keyClick(Qt.Key_1)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "« a1 » written")
            b.forceActiveFocus()
            b.cursorPosition = b.text.length
            keyClick(Qt.Key_X)
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://z.example.org", "https://b.example.org", "https://c.example.org"] }), root.shared]
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            tryVerify(() => card.parked !== null, 2000, "the read waits")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "never [z, bx, c] sent over « a1 »")
            compare(mock.status, "card-changed-since-kept")
            compare(card.parked, null, "the older read shown")
            return card
        }

        // Review 72 R72-N5: « 1 » written in a, « 2 » typed on that same line, then the write's
        // answer and its read lay « a1 » out the writer's way (« a1/ »). The card knows that layout
        // as its own write's (`written`): leaving the line writes its words, never refused, never
        // set back to the line as read under them.
        function test_the_line_just_written_typed_again_takes_its_own_layout() {
            mock.holdAnswers = true
            mock.status = ""
            mock.changes = []
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-1") !== undefined, 2000, "the card read")
            const a = root.named(card, "thingLine-urls-0")
            a.forceActiveFocus()
            a.cursorPosition = a.text.length
            keyClick(Qt.Key_1)
            keyClick(Qt.Key_Return)
            keyClick(Qt.Key_2)
            compare(card.typing.index, 0, "typed on the line just written")
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org1/", "https://b.example.org"] }), root.shared]
            mock.answerChange(0)
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            tryVerify(() => card.parked !== null, 2000, "the read waits")
            root.named(card, "thingLine-urls-1").forceActiveFocus()
            compare(mock.changes.length, 2, "never refused for its own layout")
            compare(mock.status, "")
            compare(JSON.stringify(mock.changes[1].value), JSON.stringify(["https://a.example.org12", "https://b.example.org"]), "the words typed, over the list as written")
        }

        // Review 76 R76-5: a number written, its label's list opened before the write's answer,
        // which lays that number out the writer's way (a 4.0 card's `tel:`). Its own line as
        // written has not moved: the label chosen is written onto it, never refused.
        function test_a_label_chosen_after_its_own_line_came_back_laid_out_is_written() {
            mock.holdAnswers = true
            mock.status = ""
            mock.changes = []
            const entry = (label, value, at) => ({ label: label, value: value, was: value, at: at, of: 2, was_label: label })
            root.cards = [root.office, Object.assign({}, root.jeanne, { phones: [entry("cell", "+33 6 12 34 56 78", 0), entry("", "+33 4 00 00 00 02", 1)] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-phones-1") !== undefined, 2000, "the card read")
            const line = root.named(card, "thingLine-phones-1")
            line.forceActiveFocus()
            line.cursorPosition = line.text.length
            keyClick(Qt.Key_Backspace)
            keyClick(Qt.Key_3)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "the number written")
            const box = root.named(card, "thingLineLabel-phones-1")
            box.popup.open()
            verify(box.openedOn !== "", "the list open on its line as sent")
            const written = [entry("cell", "+33 6 12 34 56 78", 0), entry("", "tel:+33-4-00-00-00-03", 1)]
            root.cards = [root.office, Object.assign({}, root.jeanne, { phones: written }), root.shared]
            mock.answerChange(0, written)
            tryVerify(() => card.thing.record.phones[1].value === "tel:+33-4-00-00-00-03", 2000, "taken as written")
            box.activated(box.labels.findIndex(o => o.value === "work"))
            box.popup.close()
            compare(mock.changes.length, 2, "its own line: the label written")
            compare(mock.status, "")
            compare(JSON.stringify(mock.changes[1].value.map(e => [e.label, e.value])), JSON.stringify([["cell", "+33 6 12 34 56 78"], ["work", "tel:+33-4-00-00-00-03"]]))
            compare(mock.changes[1].value[1].was, "tel:+33-4-00-00-00-03", "paired with its line as the file holds it")
        }

        // Review 78 R78-3 (mutation B): « a1 » written, then a read made after that write, with
        // another device's line added, shown before the write's answer; the answer says the file
        // as the write left it, without that line. The card keeps showing the newer read, and
        // Enter in b writes nothing from the answer's older list.
        function test_an_answer_older_than_the_read_shown_never_replaces_it() {
            mock.holdAnswers = true
            mock.status = ""
            mock.changes = []
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-1") !== undefined, 2000, "the card read")
            const a = root.named(card, "thingLine-urls-0")
            a.forceActiveFocus()
            a.cursorPosition = a.text.length
            keyClick(Qt.Key_1)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "« a1 » written")
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org1", "https://b.example.org", "https://z.example.org"] }), root.shared]
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            tryVerify(() => root.named(card, "thingLine-urls-2") !== undefined, 2000, "the newer read shown")
            wait(50)
            mock.dropReads = 1
            mock.answerChange(0, ["https://a.example.org1", "https://b.example.org"])
            compare(card.thing.record.urls.length, 3, "never replaced by the older answer")
            compare(root.named(card, "thingLine-urls-2").text, "https://z.example.org")
            // The rows made again for three lines: b is the new row 1.
            const b = root.named(card, "thingLine-urls-1")
            b.forceActiveFocus()
            b.cursorPosition = b.text.length
            keyClick(Qt.Key_X)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "never [a1, bx] sent over z")
            compare(mock.status, "card-changed-since-kept")
            compare(b.text, "https://b.example.orgx", "the words wait")
            // The read asked again comes, and is shown at the next Enter; then the words write
            // over the file as it is, z kept.
            tryVerify(() => card.parked !== null, 2000, "the read asked again")
            keyClick(Qt.Key_Return)
            compare(card.parked, null, "shown")
            if (mock.changes.length === 1)
                keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2)
            compare(JSON.stringify(mock.changes[1].value), JSON.stringify(["https://a.example.org1", "https://b.example.orgx", "https://z.example.org"]))
        }

        // Review 78 R78-3 (mutation C): the first number written, the second typed before its
        // answer, which comes with no read after it. Enter writes the second over the list as the
        // answer says the file holds it: the first as its `tel:` line, paired with that line.
        function test_an_answer_heard_while_typing_is_the_base_with_no_read_after_it() {
            mock.holdAnswers = true
            const entry = (label, value, at) => ({ label: label, value: value, was: value, at: at, of: 2, was_label: label })
            mock.status = ""
            mock.changes = []
            root.cards = [root.office, Object.assign({}, root.jeanne, { phones: [entry("cell", "+33 6 12 34 56 78", 0), entry("work", "+33 1 00 00 00 01", 1)] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-phones-1") !== undefined, 2000, "the card read")
            const first = root.named(card, "thingLine-phones-0")
            const second = root.named(card, "thingLine-phones-1")
            first.forceActiveFocus()
            first.cursorPosition = first.text.length
            keyClick(Qt.Key_Backspace)
            keyClick(Qt.Key_9)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "the first written")
            second.forceActiveFocus()
            second.cursorPosition = second.text.length
            keyClick(Qt.Key_2)
            const written = [entry("cell", "tel:+33612345679", 0), entry("work", "+33 1 00 00 00 01", 1)]
            root.cards = [root.office, Object.assign({}, root.jeanne, { phones: written }), root.shared]
            mock.dropReads = 1
            mock.answerChange(0, written)
            wait(50)
            compare(card.parked, null, "no read came")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2, "written")
            compare(mock.status, "")
            compare(mock.changes[1].value.map(e => e.value), ["tel:+33612345679", "+33 1 00 00 00 012"], "over the list as written")
            compare(mock.changes[1].value[0].was, "tel:+33612345679", "paired with the file's line")
        }

        // Review 78 R78-N1 (mutation K of review 78): a number written and left, its answer laid
        // out the writer's way and no read after it. Nothing typed in that field: the card takes
        // the answer at once as its own write, so a second change pairs with the file's line.
        function test_an_answer_with_nothing_typed_is_taken_at_once() {
            mock.holdAnswers = true
            const entry = (label, value, at) => ({ label: label, value: value, was: value, at: at, of: 1, was_label: label })
            mock.status = ""
            mock.changes = []
            root.cards = [root.office, Object.assign({}, root.jeanne, { phones: [entry("cell", "+33 6 12 34 56 78", 0)] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-phones-0") !== undefined, 2000, "the card read")
            const line = root.named(card, "thingLine-phones-0")
            line.forceActiveFocus()
            line.cursorPosition = line.text.length
            keyClick(Qt.Key_Backspace)
            keyClick(Qt.Key_9)
            line.focus = false
            compare(mock.changes.length, 1, "written")
            compare(card.typing, null)
            mock.dropReads = 1
            mock.answerChange(0, [entry("cell", "tel:+33612345679", 0)])
            compare(card.ownWrites.phones, undefined, "taken at once")
            compare(card.thing.record.phones[0].value, "tel:+33612345679", "as the file holds it")
            compare(card.thing.record.phones[0].was, "tel:+33612345679", "paired with the file's line")
        }

        // Review 78 R78-3 (mutation D): the card's own write answered while words are typed in
        // that field, not taken yet. Words that begin in another row of it begin over the field
        // as written, never as sent. No row reaches this through the window today (each end of
        // words takes the answer first): the call is made as a row whose end was lost would.
        function test_words_begun_after_an_answer_begin_over_the_field_as_written() {
            mock.holdAnswers = true
            mock.status = ""
            mock.changes = []
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://b.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-1") !== undefined, 2000, "the card read")
            const a = root.named(card, "thingLine-urls-0")
            a.forceActiveFocus()
            a.cursorPosition = a.text.length
            keyClick(Qt.Key_1)
            keyClick(Qt.Key_Return)
            keyClick(Qt.Key_2)
            mock.dropReads = 1
            mock.answerChange(0, ["https://a.example.org1/", "https://b.example.org"])
            compare(card.ownWrites.urls.written[0], "https://a.example.org1/", "kept while typed")
            card.typingBegins("urls", 1, "")
            compare(JSON.stringify(card.typing.read), JSON.stringify(["https://a.example.org1/", "https://b.example.org"]), "begun over the field as written")
        }

        // Review 78 R78-3 (mutation F, a street's guard): « 1 » written at an address's end, « 2 »
        // typed there before the write's answer, then the answer and its read lay the address out
        // the writer's way. Left, the address writes its words: the read shown never sets them back.
        function test_an_address_just_written_typed_again_keeps_its_words() {
            mock.holdAnswers = true
            const entry = (label, value) => ({ label: label, value: value, was: value, at: 0, of: 1, was_label: label })
            mock.changes = []
            mock.status = ""
            root.cards = [root.office, Object.assign({}, root.jeanne, { addresses: [entry("home", "1 rue A\n99999 Ville")] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingPart-addresses-0-value") !== undefined, 2000, "the card read")
            const area = root.named(card, "thingPart-addresses-0-value")
            area.forceActiveFocus()
            area.cursorPosition = area.text.length
            keyClick(Qt.Key_1)
            area.focus = false
            compare(mock.changes.length, 1, "« 1 » written")
            area.forceActiveFocus()
            area.cursorPosition = area.text.length
            keyClick(Qt.Key_2)
            compare(card.typing.field, "addresses", "typed again")
            const written = [entry("home", "1 rue A\n99999 VILLE1")]
            root.cards = [root.office, Object.assign({}, root.jeanne, { addresses: written }), root.shared]
            mock.answerChange(0, written)
            tryVerify(() => card.parked !== null, 2000, "the read waits")
            area.focus = false
            compare(mock.changes.length, 2, "the words written, never set back")
            compare(mock.status, "")
            compare(mock.changes[1].value[0].value, "1 rue A\n99999 Ville12")
            compare(mock.changes[1].value[0].was, "1 rue A\n99999 VILLE1", "over the address as written")
        }

        // Review 78 R78-1 (probe P1), review 79 R79-1: the book changed, then « 1 » typed in a web
        // address and written before the move's answer, so with the card's old file. The move
        // answered (its new file), then the second write answered as the forms' thread answers it
        // now: written where the move put it, its answer the id as sent and `now` the new file.
        // The card takes its token out of its writes (never left `over`), reads that write back
        // (the read asked again names the new file) and shows « 1 », never said gone. Another
        // line's words then write at the first Enter, over the list with « 1 ».
        function test_a_write_sent_before_the_card_moved_is_written_where_it_went() {
            mock.holdAnswers = true
            mock.status = ""
            mock.changes = []
            const urls = ["https://a.example.org", "https://b.example.org"]
            const moved = Object.assign({}, root.jeanne, { key: "/books/jeanne2.vcf", place: "cloud/team", book: "Team", urls: urls })
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: urls }), root.shared, moved]
            mock.books = [root.contactsBook, root.teamBook]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-1") !== undefined, 2000, "the card read")
            card.change(card.spots.find(s => s.field === "book"), "cloud/team", true)
            compare(mock.changes.length, 1, "the move sent")
            const a = root.named(card, "thingLine-urls-0")
            a.forceActiveFocus()
            a.cursorPosition = a.text.length
            keyClick(Qt.Key_1)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2, "« 1 » sent")
            compare(mock.changes[1].id, root.jeanne.key, "with the old file")
            // The move answered with its new file; « 1 » written into it, its answer the old id
            // as sent and `now` the new file.
            mock.thingWritten(mock.tokens[mock.tokens.length - 2], JSON.stringify({ kind: "contact", id: root.jeanne.key, now: moved.key, field: "book", problem: "", written: "cloud/team" }))
            tryVerify(() => card.thingId === moved.key, 2000, "the card follows its new file")
            tryVerify(() => card.thing.id === moved.key && card.thing.record.book === "cloud/team", 2000, "the new file read")
            const one = ["https://a.example.org1", "https://b.example.org"]
            root.cards = [root.office, root.shared, Object.assign({}, moved, { urls: one })]
            const asks = () => mock.saidAsks.filter(k => k === "thing-card " + JSON.stringify({ kind: "contact", id: moved.key })).length
            const before = asks()
            // Answered as `things::change` does: the id it was written to (the new file, where
            // the move put it, review 81 R81-2), `now` the same.
            mock.thingWritten(mock.tokens[mock.tokens.length - 1], JSON.stringify({ kind: "contact", id: moved.key, now: moved.key, field: "urls", problem: "", written: one }))
            compare(asks(), before + 1, "the read of that write asked, of the new file")
            tryVerify(() => JSON.stringify(card.thing.record.urls) === JSON.stringify(one), 2000, "« 1 » read back from the new file")
            compare(card.ownWrites.urls, undefined, "never left over by the reads")
            compare(mock.status, "", "never said gone")
            compare(root.named(card, "thingLine-urls-0").text, "https://a.example.org1", "the words typed shown")
            mock.itemsChanged("contacts", "[]")
            wait(50)
            compare(card.ownWrites.urls, undefined, "never left over by the reads")
            const b = root.named(card, "thingLine-urls-1")
            b.forceActiveFocus()
            b.cursorPosition = b.text.length
            keyClick(Qt.Key_X)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 3, "Enter writes at the first press")
            compare(mock.status, "")
            compare(mock.changes[2].id, moved.key, "into the new file")
            compare(JSON.stringify(mock.changes[2].value), JSON.stringify(["https://a.example.org1", "https://b.example.orgx"]), "over the list with « 1 »")
            // A choice on that field is written too, never refused as changed elsewhere.
            card.change(card.spots.find(s => s.field === "urls"), ["https://q.example.org"])
            compare(mock.changes.length, 4, "a change of the field written")
            compare(mock.status, "")
        }

        // Review 79 R79-N2: the answer's id is checked against the id the card follows
        // (`thingId`), never the record it shows. The book changed, the old file read gone before
        // the move's answer, the move answered while its read never comes (the card still shows
        // the old file's `{problem}`): an answer that names the new file (its Undo's, a later
        // write's) asks that file's read again, never dropped as another card's.
        function test_an_answer_heard_before_the_moved_card_is_read_names_its_new_file() {
            mock.holdAnswers = true
            mock.status = ""
            mock.changes = []
            const moved = Object.assign({}, root.jeanne, { key: "/books/jeanne2.vcf", place: "cloud/team", book: "Team" })
            root.cards = [root.office, root.jeanne, root.shared, moved]
            mock.books = [root.contactsBook, root.teamBook]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there, 2000, "the card read")
            card.change(card.spots.find(s => s.field === "book"), "cloud/team", true)
            root.cards = [root.office, root.shared, moved]
            mock.itemsChanged("contacts", "[]")
            tryVerify(() => !card.there && card.thing !== null && card.thing.problem === "contact-gone", 2000, "the old file read gone")
            mock.dropReads = 1
            mock.thingWritten(mock.tokens[mock.tokens.length - 1], JSON.stringify({ kind: "contact", id: root.jeanne.key, now: moved.key, field: "book", problem: "", written: "cloud/team" }))
            compare(card.thingId, moved.key, "the card follows its new file")
            wait(50)
            verify(!card.there && card.thing.id !== moved.key, "its read never came: the old file's still shown")
            const asks = () => mock.saidAsks.filter(k => k === "thing-card " + JSON.stringify({ kind: "contact", id: moved.key })).length
            const before = asks()
            mock.thingWritten("", JSON.stringify({ kind: "contact", id: moved.key, now: moved.key, field: "notes", problem: "" }))
            compare(asks(), before + 1, "the new file's read asked again")
            tryVerify(() => card.there && card.thing.id === moved.key, 2000, "the new file read")
        }

        // Review 81 R81-2: book A→B, B→C, then Undo twice. Each answer names the file its write was
        // made on (`at`, where the card followed the earlier answers) and the file it left: the
        // card follows every one, through the two Undos, and reads its contact where it is.
        function test_a_card_follows_two_moves_and_their_two_undos() {
            mock.holdAnswers = true
            mock.status = ""
            mock.changes = []
            const at = (n, place) => Object.assign({}, root.jeanne, { key: "/books/jeanne" + n + ".vcf", place: place, book: place === "cloud/team" ? "Team" : "Contacts" })
            mock.books = [root.contactsBook, root.teamBook]
            root.cards = [root.office, root.jeanne, root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there, 2000, "the card read")
            const follows = (id, now, token, what) => {
                root.cards = [root.office, root.shared, now]
                mock.thingWritten(token, JSON.stringify({ kind: "contact", id: id, now: now.key, field: "book", problem: "", written: now.place }))
                compare(card.thingId, now.key, what)
                tryVerify(() => card.there && card.thing.id === now.key, 2000, what + ": read")
            }
            card.change(card.spots.find(s => s.field === "book"), "cloud/team", true)
            follows(root.jeanne.key, at(2, "cloud/team"), mock.tokens[mock.tokens.length - 1], "A → B")
            card.change(card.spots.find(s => s.field === "book"), "cloud/contacts", true)
            follows(at(2, "cloud/team").key, at(3, "cloud/contacts"), mock.tokens[mock.tokens.length - 1], "B → C")
            // The Undos, answered with no token: the second Undo written on the file the first left.
            follows(at(3, "cloud/contacts").key, at(4, "cloud/team"), "", "Undo of B → C")
            follows(at(4, "cloud/team").key, at(5, "cloud/contacts"), "", "Undo of A → B, followed from B's old file")
            compare(card.thing.problem || "", "", "its contact, never read gone")
        }

        // Review 78 R78-1, its older case: the book changed, and a read of the old file made after
        // the move comes back before the move's answer, saying the contact is gone. The answer
        // still moves the card to its new file, which it reads: never left saying it is gone.
        function test_a_move_answered_after_its_old_file_read_gone_follows_it() {
            mock.holdAnswers = true
            mock.status = ""
            mock.changes = []
            const moved = Object.assign({}, root.jeanne, { key: "/books/jeanne2.vcf", place: "cloud/team", book: "Team" })
            root.cards = [root.office, root.jeanne, root.shared, moved]
            mock.books = [root.contactsBook, root.teamBook]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there, 2000, "the card read")
            card.change(card.spots.find(s => s.field === "book"), "cloud/team", true)
            compare(mock.changes.length, 1, "the move sent")
            root.cards = [root.office, root.shared, moved]
            mock.itemsChanged("contacts", "[]")
            tryVerify(() => !card.there && card.thing !== null && card.thing.problem === "contact-gone", 2000, "the old file read gone")
            mock.thingWritten(mock.tokens[mock.tokens.length - 1], JSON.stringify({ kind: "contact", id: root.jeanne.key, now: moved.key, field: "book", problem: "", written: "cloud/team" }))
            tryVerify(() => card.there && card.thing.id === moved.key, 2000, "the new file read")
            compare(card.thingId, moved.key)
            compare(card.thing.record.book, "cloud/team")
            compare(card.ownWrites.book, undefined, "the move read back")
        }

        // « Ajouter » pressed while words are typed in a line of the same list, by a click that
        // gives no focus (as on macOS): the words end first, written, before the rows are made
        // again with one more; the card waits on no row (review 72 R72-1, seen by implementer 73).
        function test_a_line_added_while_words_are_typed() {
            mock.status = ""
            mock.changes = []
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-0") !== undefined, 2000, "the card read")
            const a = root.named(card, "thingLine-urls-0")
            a.forceActiveFocus()
            a.cursorPosition = a.text.length
            keyClick(Qt.Key_X)
            root.named(root.named(card, "thingBlock-urls"), "thingAddLine").clicked()
            compare(mock.changes.length, 1, "the words written first")
            compare(JSON.stringify(mock.changes[0].value), JSON.stringify(["https://a.example.orgx"]))
            compare(card.typing, null, "the card waits on no row")
            tryVerify(() => root.named(card, "thingLine-urls-1") !== undefined && root.named(card, "thingLine-urls-1").activeFocus, 2000, "the caret in the line added")
        }

        // Review 73 R73-N3 (probe PG2): words typed in a new line while another device changes
        // the line before it, then « Ajouter »: the new line is refused and goes with its words,
        // so one empty line is there, the caret in it, never two.
        function test_a_new_line_refused_by_add_leaves_one_empty_line() {
            mock.status = ""
            mock.changes = []
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-0") !== undefined, 2000, "the card read")
            const add = root.named(root.named(card, "thingBlock-urls"), "thingAddLine")
            add.clicked()
            tryVerify(() => root.named(card, "thingLine-urls-1") !== undefined && root.named(card, "thingLine-urls-1").activeFocus, 2000, "a line added, the caret in it")
            keyClick(Qt.Key_N)
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a2.example.org"] }), root.shared]
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            wait(50)
            compare(card.thing.record.urls[0], "https://a.example.org", "not shown while words are typed")
            add.clicked()
            compare(mock.changes.length, 0, "nothing written")
            compare(mock.status, "card-changed-since")
            compare(card.pendingLines.urls, 1, "the refused line gone, one added")
            tryVerify(() => root.named(card, "thingLine-urls-1") !== undefined && root.named(card, "thingLine-urls-1").activeFocus, 2000, "the caret in the line added")
            compare(root.named(card, "thingLine-urls-0").text, "https://a2.example.org")
            compare(root.named(card, "thingLine-urls-1").text, "", "one empty line")
            tryVerify(() => root.named(card, "thingLine-urls-2") === undefined, 2000, "never two")
        }

        // Review 74 R74-N1: two lines added, « n » typed in the first, another device appends z
        // meanwhile, Enter: refused, and that line goes with its words, counted off once: the
        // other line added still waits, empty (a place's part, in a Loader, is tst_thingcard's).
        function test_a_new_line_refused_leaves_the_other_line_added() {
            mock.status = ""
            mock.changes = []
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org"] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-0") !== undefined, 2000, "the card read")
            const add = root.named(root.named(card, "thingBlock-urls"), "thingAddLine")
            add.clicked()
            add.clicked()
            tryVerify(() => root.named(card, "thingLine-urls-2") !== undefined && root.named(card, "thingLine-urls-2").activeFocus, 2000, "two lines added")
            const first = root.named(card, "thingLine-urls-1")
            first.forceActiveFocus()
            keyClick(Qt.Key_N)
            compare(card.typing.index, 1)
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: ["https://a.example.org", "https://z.example.org"] }), root.shared]
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            tryVerify(() => card.parked !== null, 2000, "the read waits")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 0, "never written over z")
            compare(mock.status, "card-changed-since")
            compare(card.pendingLines.urls, 1, "the other line added still waits")
            tryVerify(() => root.named(card, "thingLine-urls-2") !== undefined, 2000)
            wait(50)
            compare([0, 1, 2].map(i => root.named(card, "thingLine-urls-" + i).text), ["https://a.example.org", "https://z.example.org", ""], "the lines as read, one empty line")
            verify(root.named(card, "thingLine-urls-3") === undefined)
            compare(mock.changes.length, 0)
        }

        // Review 75 R75-N2: « x » typed in a web address, the card then shown for another contact
        // (no click took the caret first): the words end while the card still shows their contact,
        // written onto their line; with a read held back that changed the addresses, refused and
        // said, never dropped unsaid.
        function test_words_typed_end_before_the_card_shows_another_thing() {
            const A = "https://a.example.org", B = "https://b.example.org", C = "https://c.example.org"
            const typeInB = card => {
                tryVerify(() => card.there && root.named(card, "thingLine-urls-2") !== undefined, 2000, "the card read")
                const b = root.named(card, "thingLine-urls-1")
                b.forceActiveFocus()
                b.cursorPosition = b.text.length
                keyClick(Qt.Key_X)
                compare(card.typing.index, 1, "the words typed")
            }
            // Written.
            mock.status = ""
            mock.changes = []
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: [A, B, C] }), root.shared]
            let card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            typeInB(card)
            card.show("contact", root.office.key)
            compare(mock.changes.length, 1, "the words written as the card leaves")
            compare(mock.changes[0].id, root.jeanne.key, "onto their own contact")
            compare(mock.changes[0].field, "urls")
            compare(mock.changes[0].value, [A, B + "x", C])
            compare(mock.status, "")
            compare(card.typing, null)
            tryVerify(() => card.there && card.thingId === root.office.key, 2000, "the other contact shown")
            // Its write answered before the next card opens, which would read again at that answer.
            wait(50)
            // Refused, said: another device took b out meanwhile.
            mock.changes = []
            card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            typeInB(card)
            root.cards = [root.office, Object.assign({}, root.jeanne, { urls: [A, C] }), root.shared]
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            tryVerify(() => card.parked !== null, 2000, "the read waits")
            card.show("contact", root.office.key)
            compare(mock.changes.length, 0, "never written over the addresses changed")
            compare(mock.status, "card-changed-since")
            compare(card.typing, null)
            tryVerify(() => card.there && card.thingId === root.office.key, 2000, "the other contact shown")
        }

        // Review 73 R73-N4: a read held back while a number is typed; a web address written from
        // the card meanwhile (put into that read too); the number written by Enter, the read
        // shown. That read does not hold the address's write yet: still the card's own, not read
        // back. Another address typed before its read, which lays the first out its own way:
        // written over the list as read, never refused for the writer's layout.
        function test_a_read_given_the_card_s_own_write_keeps_it_unread() {
            mock.holdAnswers = true
            mock.status = ""
            mock.changes = []
            const jeanne = (urls, phone) => Object.assign({}, root.jeanne, { urls: urls, phones: [{ label: "cell", value: phone }] })
            root.cards = [root.office, jeanne(["https://a.example.org", "https://b.example.org"], "+33 6 12 34 56 78"), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingLine-urls-1") !== undefined, 2000, "the card read")
            const phone = root.named(card, "thingLine-phones-0")
            phone.forceActiveFocus()
            phone.cursorPosition = phone.text.length
            keyClick(Qt.Key_9)
            // Read again meanwhile, nothing changed: held back.
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            tryVerify(() => card.parked !== null, 2000, "the read waits")
            card.change(card.spots.find(s => s.field === "urls"), ["https://a1.example.org", "https://b.example.org"])
            compare(mock.changes.length, 1, "the address written")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2, "the number written")
            compare(card.parked, null, "the read shown")
            verify(card.ownWrites.urls !== undefined, "the address's write not read back yet")
            const b = root.named(card, "thingLine-urls-1")
            b.forceActiveFocus()
            b.cursorPosition = b.text.length
            keyClick(Qt.Key_X)
            // Both writes answered and read back, the first address laid out the writer's way.
            root.cards = [root.office, jeanne(["https://a1.example.org/", "https://b.example.org"], "+33 6 12 34 56 789"), root.shared]
            mock.answerChange(0)
            mock.answerChange(1)
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            wait(50)
            compare(b.text, "https://b.example.orgx", "not refilled while typing")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 3, "not refused for the writer's own layout")
            compare(mock.status, "")
            compare(JSON.stringify(mock.changes[2].value), JSON.stringify(["https://a1.example.org/", "https://b.example.orgx"]))
        }

        // Review 70 R70-2: an address typed then put back as it was writes nothing and leaves
        // nothing behind; once another device changed it and the card read it again, a letter
        // added is sent over the address as read again (its `was` the new one), never refused for
        // a change already shown.
        function test_an_address_typed_back_leaves_nothing_behind() {
            const entry = (label, value) => ({ label: label, value: value, was: value, at: 0, of: 1, was_label: label })
            mock.changes = []
            mock.status = ""
            root.cards = [root.office, Object.assign({}, root.jeanne, { addresses: [entry("home", "1 rue A\n99999 Ville")] }), root.shared]
            const card = createTemporaryObject(bareCard, root)
            card.show("contact", root.jeanne.key)
            tryVerify(() => card.there && root.named(card, "thingPart-addresses-0-value") !== undefined, 2000, "the card read")
            let area = root.named(card, "thingPart-addresses-0-value")
            area.forceActiveFocus()
            area.cursorPosition = area.text.length
            keyClick(Qt.Key_X)
            keyClick(Qt.Key_Backspace)
            compare(area.text, "1 rue A\n99999 Ville")
            area.focus = false
            compare(mock.changes.length, 0, "put back as it was: nothing written")
            // The phone changes it; the card reads it again at once.
            root.cards = [root.office, Object.assign({}, root.jeanne, { addresses: [entry("home", "2 rue B\n99999 Villey")] }), root.shared]
            mock.itemsChanged("contacts", JSON.stringify(["jeanne-1"]))
            tryVerify(() => card.thing.record.addresses[0].value === "2 rue B\n99999 Villey", 2000)
            wait(50)
            area = root.named(card, "thingPart-addresses-0-value")
            compare(area.text, "2 rue B\n99999 Villey")
            area.forceActiveFocus()
            area.cursorPosition = area.text.length
            keyClick(Qt.Key_Z)
            area.focus = false
            compare(mock.changes.length, 1)
            compare(mock.changes[0].value[0].was, "2 rue B\n99999 Villey", "over the address as read again")
            compare(mock.changes[0].value[0].value, "2 rue B\n99999 Villeyz")
            compare(mock.status, "", "never refused")
        }

        // « Nouveau ▸ Contact », a call's number, « Ajouter… »: a new contact's card where you are
        // (the window's card host), never the page's own form.
        function test_a_new_contact_opens_where_you_are() {
            const page = createTemporaryObject(pageComponent, root)
            page.startNew("+33 6 00 00 00 01", "sioul:task/call-0")
            compare(shell.started, [{ kind: "contact", fill: { phones: [{ label: "", value: "+33 6 00 00 00 01" }], tie: "sioul:task/call-0" } }])
            compare(page.openKey, "", "the page's place unchanged")
        }

        // A new contact's line gives its address (side cards §2.3): shown in its block's line as
        // it is typed, made with it; its book the one Sioul chose, shown on its pill.
        function test_a_new_contact_s_line_gives_its_address() {
            const card = createTemporaryObject(bareCard, root)
            card.startNew("contact", {})
            tryVerify(() => card.there, 2000, "the new card read")
            card.typedTitle = "Jeanne jeanne@example.org"
            const emails = card.spots.find(s => s.field === "emails")
            compare(card.editorValue(emails), [{ label: "", value: "jeanne@example.org" }], "the line's address in its block")
            verify(card.blockSpots.indexOf(emails) >= 0, "its block shown")
            compare(card.lineRead.title, "Jeanne")
        }

        // Filled from a message (SenderCard.qml, « Ajouter… »): the sender's name is its title, never
        // read as a line, and leaving it makes the contact once, with the address given; a number
        // without a name makes nothing, said.
        function test_a_contact_filled_from_a_message_is_made_as_it_is_left() {
            mock.made = []
            mock.status = ""
            const emails = [{ label: "", value: "noa@example.org" }]
            const card = createTemporaryObject(bareCard, root)
            card.startNew("contact", { name: "Noa 01 99 00 12 34", emails: emails })
            tryVerify(() => card.there, 2000, "the new card read")
            compare(card.title, "Noa 01 99 00 12 34")
            compare(card.typedLine, "", "a name given is no line")
            card.leave()
            compare(mock.made.length, 1)
            compare([mock.made[0].kind, mock.made[0].edit.held.name, mock.made[0].edit.fill.emails], ["contact", "Noa 01 99 00 12 34", emails])
            const bare = createTemporaryObject(bareCard, root)
            bare.startNew("contact", { phones: [{ label: "", value: "01 99 00 12 34" }] })
            tryVerify(() => bare.there, 2000)
            bare.leave()
            compare(mock.made.length, 1, "no name: none made")
            verify(mock.status.indexOf("thing-not-made-empty") === 0, mock.status)
            mock.status = "something else"
            bare.leave()
            compare(mock.status, "something else", "said once")
        }

        // An office's card on a phone: its hours in its block, « Rappeler… » within the screen.
        function test_an_office_s_hours_in_sight_on_a_phone() {
            const page = opened(root.office)
            tryVerify(() => root.named(page, "openingHoursCallBack") !== undefined && root.named(page, "openingHoursCallBack").visible, 2000)
            within(root.named(page, "openingHoursCallBack"))
            verify(shown(page, "thingContactWrite") && shown(page, "thingContactCall"), "« Écrire » and « Appeler » in its bar")
        }
    }
}
