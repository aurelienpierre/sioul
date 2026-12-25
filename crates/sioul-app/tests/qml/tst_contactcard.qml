// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A contact's card on a phone (ContactsPage.qml), on a stand-in for Sioul:
// an office's card with its opening hours, tied to one thing or to twelve,
// opens with its hours in sight, whole; what it is tied to scrolls with the
// card and never takes its room; Close stays in sight. Delete beside Edit,
// pressed, does what the row menu's Delete does and closes the card, and a
// card of a book you only read offers none. With two address books, the
// card's own is in its main part, in sight, a move asked of the backend and
// the card's book shown until it has moved, a key opening its list and moving
// nothing; with one, under More. A new
// card's form asks its book when two can be written, the one Sioul chose
// first already chosen, and its edit carries the place; a card that exists
// carries none. Run by tools/qml-test.sh. Fiction only.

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

        property string status: ""
        // The card's calendar lines and the agendas « Lier à… » offers (`ask("card-agendas")`).
        property var calendars: ({ lines: [], agendas: [] })
        // Every kind asked, in turn (review 62 R62-7 counts the household's and a card's person's).
        property var asked: []
        function ask(kind, json) {
            mock.asked = mock.asked.concat([kind])
            return kind === "card-agendas" ? JSON.stringify(mock.calendars) : ""
        }
        // What was asked again after a write (`askSaid`), answered later by `answered`.
        property var saidAsks: []
        function askSaid(kind, json) {
            mock.saidAsks = mock.saidAsks.concat([kind + " " + json])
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
        // What was asked: the cards deleted, the moves, the forms saved.
        property var deleted: []
        property var moves: []
        property var saved: []
        // What was put on the clipboard.
        property var copied: []
        // The list, as the backend's property is (its change is `contactsChanged`).
        property string contacts: JSON.stringify({ contacts: root.cards.map(c => ({ key: c.key, name: c.name, email: c.emails.length > 0 ? c.emails[0].value : "", phone: c.phones.length > 0 ? c.phones[0].value : "", detail: "", title: "", photo: "", place: c.place, read_only: c.read_only })), sentence: "", can_add: true, categories: ["Clients", "Famille"], category: "", filter: {}, books: mock.books, counted: "", shown: root.cards.length, total: root.cards.length })

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textArgs(key, args) { return key + ":" + args }
        function textCounted(key, count) { return key + ":" + count }
        function contact(key) {
            const card = root.cards.find(c => c.key === key)
            if (!card)
                return "null"
            const place = mock.moved[key] || card.place
            const book = mock.books.find(b => b.place === place)
            return JSON.stringify(Object.assign({}, card, { place: place, book: book ? book.name : card.book }))
        }
        // The filters the head sent back, each whole (`setContactsFilter`).
        property var filters: []
        function setContactsFilter(filter) { mock.filters = mock.filters.concat([JSON.parse(filter)]) }
        function searchContacts(words) {}
        function contactHours(key) { return key === root.office.key ? JSON.stringify(root.hours) : "" }
        // The old synchronous reader: counted, never to be called (review 59 R59-6).
        property int readOnTheWindowsThread: 0
        function clientProfile(ref) {
            mock.readOnTheWindowsThread += 1
            return JSON.stringify({ exists: false, summary: "" })
        }
        // A card's list as the backend says it (`senders::person_json`), when a test gives one.
        property var reach: null
        function personOf(key) { return mock.reach ? JSON.stringify(mock.reach) : "null" }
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
        function moveContact(key, book, confirmed) {
            mock.moves = mock.moves.concat([{ key: key, book: book, confirmed: confirmed }])
            if (mock.moveAnswer !== null && !confirmed)
                return JSON.stringify(mock.moveAnswer)
            const next = Object.assign({}, mock.moved)
            next[key] = book
            mock.moved = next
            return JSON.stringify({ key: key })
        }
        function saveContact(key, edit) {
            mock.saved = mock.saved.concat([{ key: key, edit: JSON.parse(edit) }])
            return JSON.stringify({ key: key || "/books/new.vcf" })
        }
        function placeOf(address) { return "" }
        function copyText(words) {
            mock.copied = mock.copied.concat([words])
            return true
        }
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
        function writeTo(address) {}
        function openPersonSheet(key, which) {}
        function openInvoiceDraft(draft) {}
        function linkFrom(source) {}
        function cardRef(person) { return "" }
        // « Lire » and an agenda's line, as asked of the window.
        property var subscribed: []
        property var agendasOpened: []
        function subscribeTo(url, owner) { shell.subscribed = shell.subscribed.concat([{ url: url, owner: owner }]) }
        function openAgendaSetup(place) { shell.agendasOpened = shell.agendasOpened.concat([place]) }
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

    TestCase {
        name: "ContactCard"
        when: windowShown

        // Each test from the same start: one book, nothing asked yet.
        function init() {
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
            mock.moves = []
            mock.saved = []
            mock.copied = []
            mock.status = ""
            mock.filters = []
            mock.calendars = { lines: [], agendas: [] }
            mock.saidAsks = []
            mock.readOnTheWindowsThread = 0
            shell.subscribed = []
            shell.agendasOpened = []
        }

        // The page with a card open, laid out.
        function opened(card) {
            const page = createTemporaryObject(pageComponent, root)
            page.open(card.key)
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

        // « Lier à… » on a contact's form: what it held goes when another card is opened or a new
        // one started, never onto the next card saved; it never offers the contact itself
        // (review 9 R9-4).
        function test_held_ties_go_with_the_card_left() {
            const page = createTemporaryObject(pageComponent, root, { width: 1400, height: 800 })
            page.startNew("", "")
            page.formNow()
            const hold = root.all(page, c => c.objectName === "contactTieHold")[0] || null
            verify(hold !== null, "the form's « Lier à… »")
            compare(hold.kind, "contact")
            hold.take({ uri: "sioul:project/garden" })
            compare(hold.ties.length, 1)
            page.open("")
            compare(hold.ties.length, 0, "another card opened: nothing held")
            hold.take({ uri: "sioul:project/garden" })
            page.startNew("", "")
            compare(hold.ties.length, 0, "a new card: nothing held")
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

        // Delete on the links toolbar at the card's bottom (the light cards), Edit at its top,
        // pressed: the card closed, its deletion asked of the backend (which waits ten seconds
        // with Undo in the status line, as the row menu's Delete does). A card of a book you
        // only read keeps Delete's place, greyed, and has no Edit.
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

        function test_delete_on_the_card() {
            const page = opened(root.jeanne)
            const remove = shown(page, "thingDelete")
            verify(remove, "Delete on the toolbar")
            verify(shown(page, "contactCardEdit"), "Edit at its top")
            compare(remove.text, "ui-delete")
            verify(!remove.highlighted, "a colour that does not shout")
            within(remove)
            mouseClick(remove)
            compare(mock.deleted, [root.jeanne.key], "deleted as the row menu deletes")
            compare(page.person, null, "the card closed")
            compare(page.openKey, "")
            const readOnly = opened(root.shared)
            verify(readOnly.person !== null)
            verify(!shown(readOnly, "thingActions").deletable, "Delete greyed on a card of a book read only")
            verify(!says(readOnly, "ui-edit"), "nor Edit")
            verify(says(readOnly, "ui-close"), "Close stays")
        }

        // The card's client profile line is asked off the window's thread (review 59 R59-6): at the
        // card's opening and after each write of a client, said by its answer alone; another
        // card's answer, or a write of another kind, changes nothing.
        function test_its_client_profile_is_asked_off_the_window_s_thread() {
            const page = opened(root.jeanne)
            const key = "client-profile " + JSON.stringify({ reference: "sioul:contact/jeanne-1" })
            compare(mock.saidAsks, [key], "asked as the card opens")
            verify(!shown(page, "contactClientProfile"), "nothing said before its answer")
            mock.answered("client-profile " + JSON.stringify({ reference: "sioul:contact/other-1" }), JSON.stringify({ exists: true, summary: "Another" }))
            verify(!shown(page, "contactClientProfile"), "another card's answer")
            mock.answered(key, JSON.stringify({ exists: true, summary: "A business · France", card: "c1" }))
            tryVerify(() => shown(page, "contactClientProfile") !== undefined, 2000, "said by its answer")
            compare(shown(page, "contactClientProfile").text, "clients-profile-line:A business · France")
            compare(page.clientProfile.card, "c1")
            mock.thingWritten("", JSON.stringify({ kind: "task", id: "t1" }))
            compare(mock.saidAsks.length, 1, "a task's write asks nothing")
            mock.thingWritten("", JSON.stringify({ kind: "client", id: "c1" }))
            mock.thingMade("", JSON.stringify({ kind: "client", id: "c2" }))
            compare(mock.saidAsks, [key, key, key], "asked again after each write of a client")
            compare(mock.readOnTheWindowsThread, 0, "never read on the window's thread")
        }

        // A person written on their card (a field, as the backend says it: the persons changed,
        // then the write told) reads the household and the open card's person once each, both
        // asked off the window's thread; neither synchronous reader is called (review 62 R62-7:
        // three household reads and a card's person there for each field).
        function test_a_person_written_is_read_off_the_window_s_thread() {
            const page = opened(root.jeanne)
            verify(mock.asked.indexOf("person-of-card") >= 0, "the card's person asked as it opens")
            mock.asked = []
            mock.personsChanged()
            mock.thingWritten("", JSON.stringify({ kind: "person", id: "p-1", field: "name", problem: "" }))
            compare(mock.asked.filter(k => k === "household").length, 1, "the household asked once: " + mock.asked.join(","))
            compare(mock.asked.filter(k => k === "person-of-card").length, 1, "the card's person asked once")
            compare(mock.personsReadOnTheWindowsThread, 0, "nothing read on the window's thread")
        }

        // The card closes by its ✕ at its top right (CardClose.qml); the links toolbar is
        // fixed at its bottom; a card of a book you only read has no action of its own: its
        // body down to the toolbar.
        function test_the_card_closes_by_its_cross() {
            const page = opened(root.jeanne)
            const card = shown(page, "contactCard")
            verify(card, "the card")
            compare(CardCheck.problems(card), [])
            verify(shown(page, "thingActions"), "the links toolbar under it")
            const readOnly = opened(root.shared)
            const other = shown(readOnly, "contactCard")
            verify(!shown(readOnly, "contactCardEdit"), "no Edit")
            const toolbar = shown(readOnly, "thingActions")
            compare(CardCheck.problems(other, { body: shown(readOnly, "contactCardBody"), slack: 40 + toolbar.height }), [])
            CardCheck.all(other, c => c.visible === true && CardCheck.cross(c, "ui-close"))[0].clicked()
            compare(readOnly.person, null, "the ✕ closes the card")
        }

        // Two address books: the card's own in its main part, in sight at its top on a
        // phone, More folded; another chosen asks the backend to move it there, and once
        // moved the chooser says where it is. A move the backend asks about first leaves
        // the card's book shown while it asks; a card of a book read only says its book.
        function test_two_books_the_book_on_the_card() {
            mock.books = [root.contactsBook, root.teamBook, root.sharedBook]
            const page = opened(root.jeanne)
            verify(!page.moreShown, "More folded")
            const box = shown(page, "contactBookMain")
            verify(box, "the book in the card's main part")
            verify(!shown(page, "contactBookMore"), "not under More")
            compare(box.currentText, "Contacts", "the card's own book")
            compare(box.count, 2, "the books that can be written")
            const row = shown(page, "contactBookRow")
            within(row)
            within(box)
            // On a phone the chooser is as wide as its book's name needs, 360 points at most, and
            // gives way only at the card's edge.
            const room = Math.min(360, box.implicitWidth, scrollOf(box).width - row.children[0].width - row.spacing)
            verify(box.width >= room - 1, "the chooser " + box.width + " of " + room + " points")
            const flick = scrollOf(box)
            compare(flick.contentY, 0)
            verify(box.mapToItem(flick, 0, box.height).y <= flick.height, "in sight without scrolling")
            choose(box, 1)
            compare(mock.moves.length, 1)
            compare(mock.moves[0].book, "cloud/team")
            compare(mock.moves[0].confirmed, false, "asked first whether it would keep everything")
            tryCompare(box, "currentText", "Team", 2000, "moved, it says where it is")
            // A move the backend asks about: the card's book stays shown until it moves.
            mock.moveAnswer = { losses: ["its photo"] }
            choose(box, 0)
            compare(mock.moves.length, 2)
            compare(mock.moves[1].book, "cloud/contacts")
            compare(box.currentText, "Team", "asked, nothing moved yet: its book shown")
            compare(page.person.place, "cloud/team")
            // A key on the box opens its list; nothing more is asked until a book is chosen.
            box.forceActiveFocus()
            keyClick(Qt.Key_Down)
            tryVerify(() => box.popup.opened, 2000)
            compare(mock.moves.length, 2, "an arrow moves nothing")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !box.popup.visible, 2000)
            compare(box.currentText, "Team")
            // On a computer's width too, the chooser right beside its label: the room left goes after it.
            const wide = createTemporaryObject(pageComponent, root, { width: 1400 })
            wide.open(root.jeanne.key)
            waitForRendering(wide)
            const wideRow = shown(wide, "contactBookRow")
            const wideBox = shown(wide, "contactBookMain")
            const label = wideRow.children[0]
            const gap = wideBox.mapToItem(wideRow, 0, 0).x - (label.x + label.width)
            verify(gap <= wideRow.spacing + 1, "the chooser " + gap + " points after its label")
            // A long name: the row as wide as the card, the chooser giving way at its edge.
            mock.books = [Object.assign({}, root.contactsBook, { name: "Contacts · a-rather-long-server-name.example.org" }), root.teamBook]
            const long = opened(root.jeanne)
            const longRow = shown(long, "contactBookRow")
            const longBox = shown(long, "contactBookMain")
            within(longRow)
            within(longBox)
            const edge = scrollOf(longBox).width
            const right = longBox.mapToItem(scrollOf(longBox), longBox.width, 0).x
            const wanted = Math.min(edge, longRow.children[0].width + longRow.spacing + 360)
            verify(Math.abs(right - wanted) <= 1, "the chooser up to the card's edge: its right " + right + ", wanted " + wanted)
            const readOnly = opened(root.shared)
            verify(!shown(readOnly, "contactBookMain"), "no chooser on a card of a book read only")
            compare(shown(readOnly, "contactBookReadOnly").text, "Shared with you", "its book said")
        }

        // One address book: the card's main part shows none; More, pressed, shows it.
        function test_one_book_the_book_under_more() {
            const page = opened(root.jeanne)
            verify(!shown(page, "contactBookRow"), "nothing in the main part")
            const more = says(page, "▸  ui-more-details")
            verify(more, "More")
            mouseClick(more)
            const box = shown(page, "contactBookMore")
            verify(box, "under More")
            compare(box.currentText, "Contacts")
        }

        // A new card with two books that can be written: its form asks the book, the one
        // Sioul chose first chosen; another chosen goes with the edit, by place. Untouched,
        // Sioul's choice goes. With one book that can be written (another read only), the
        // form asks nothing and the edit names that one. A card that exists asks nothing
        // and names none: its card's chooser moves it.
        function test_a_new_card_s_book() {
            mock.books = [root.contactsBook, root.teamBook]
            mock.proposed = "cloud/team"
            const page = createTemporaryObject(pageComponent, root)
            page.startNew("")
            waitForRendering(page)
            const box = shown(page, "contactFormBook")
            verify(box, "the form asks the book")
            compare(box.currentText, "Team", "Sioul's choice, already chosen")
            within(box)
            choose(box, 0)
            compare(box.currentText, "Contacts")
            shown(page, "contactFormName").text = "Ada Exemple"
            mouseClick(says(page, "ui-save"))
            compare(mock.saved.length, 1)
            compare(mock.saved[0].key, "")
            compare(mock.saved[0].edit.book, "cloud/contacts", "the book chosen, by place")
            // Untouched: Sioul's choice.
            page.startNew("")
            waitForRendering(page)
            compare(shown(page, "contactFormBook").currentText, "Team")
            shown(page, "contactFormName").text = "Ben Exemple"
            mouseClick(says(page, "ui-save"))
            compare(mock.saved[1].edit.book, "cloud/team")
            // One book that can be written, one read only: nothing asked, that one named.
            mock.books = [root.contactsBook, root.sharedBook]
            mock.proposed = "cloud/contacts"
            page.startNew("")
            waitForRendering(page)
            verify(!shown(page, "contactFormBook"), "one book takes it: nothing asked")
            shown(page, "contactFormName").text = "Cleo Exemple"
            mouseClick(says(page, "ui-save"))
            compare(mock.saved[2].edit.book, "cloud/contacts")
            // A card that exists: Edit, no book asked, none named.
            mock.books = [root.contactsBook, root.teamBook]
            page.open(root.jeanne.key)
            waitForRendering(page)
            mouseClick(says(page, "ui-edit"))
            waitForRendering(page)
            verify(page.editing)
            verify(!shown(page, "contactFormBook"), "a card that exists: its card moves it")
            mouseClick(says(page, "ui-save"))
            compare(mock.saved[3].key, root.jeanne.key)
            compare(mock.saved[3].edit.book, undefined, "no book in its edit")
        }

        // The card's scroll view, the one that holds the opening hours.
        function scrollOf(item) {
            for (let p = item; p; p = p.parent) {
                if (p.contentY !== undefined && p.contentHeight !== undefined)
                    return p
            }
            return null
        }

        // On a phone, an office's card opens with its opening hours in sight, whole, however many
        // things it is tied to: what is tied to it scrolls with the card, never takes its room
        // (with twelve ties kept under the card, its scroll view was left 219 points of 891, the
        // opening hours' buttons ending at 458); Close stays in sight.
        // The card's values select and copy (CopyText.qml, 12 December 2026: "Contact cards need
        // phone numbers and address to be selectable, and copy-pastable"): its name, each address
        // with the name or alone, each number as written or international, the postal address on
        // one line; the row's menu copies the address and the number without opening the card.
        function test_the_card_s_values_select_and_copy() {
            testTheme.touch = false
            const page = opened(root.jeanne)
            const name = shown(page, "contactCardName")
            verify(name !== undefined && name.readOnly && name.selectByMouse, "the name selects")
            compare(name.text, "Jeanne Exemple")
            const email = shown(page, "contactCardEmail")
            compare([email.kind, email.copied, email.both], ["person", "jeanne@example.org", "Jeanne Exemple <jeanne@example.org>"])
            const phone = shown(page, "contactCardPhone")
            mouseClick(phone, 5, 5, Qt.RightButton)
            tryVerify(() => phone.menu !== null && phone.menu.opened)
            const entries = []
            for (let i = 0; i < phone.menu.count; ++i) {
                const item = phone.menu.itemAt(i)
                if (item.visible)
                    entries.push(item.objectName)
            }
            compare(entries, ["copyValue", "copyInternational"])
            phone.menu.itemAt(1).triggered()
            phone.menu.itemAt(2).triggered()
            phone.menu.close()
            compare(mock.copied, ["+33 6 12 34 56 78", "+33612345678"], "the number without its label, then without its spaces")
            compare(mock.status, "ui-copied")
            // The postal address, under More.
            mouseClick(shown(page, "contactMore"))
            tryVerify(() => shown(page, "contactAddressText") !== undefined)
            const postal = shown(page, "contactAddressText")
            compare([postal.kind, postal.oneLine], ["address", "1 rue de l'Exemple, 99999 Exempleville"])
            postal.copy(postal.oneLine)
            compare(mock.copied[2], "1 rue de l'Exemple, 99999 Exempleville")
            // The row's menu, the card closed: the name, the address, the number.
            page.open("")
            const list = root.all(page, c => c.modelData !== undefined && c.modelData.key === root.jeanne.key)[0]
            mouseClick(list, 20, 10, Qt.RightButton)
            tryVerify(() => shown(page, "contactRowCopyPhone") !== undefined || root.all(page.Overlay.overlay, c => c.objectName === "contactRowCopyPhone" && c.visible).length > 0)
            const copyEmail = root.all(page.Overlay.overlay, c => c.objectName === "contactRowCopyEmail")[0]
            const copyPhone = root.all(page.Overlay.overlay, c => c.objectName === "contactRowCopyPhone")[0]
            verify(copyEmail.visible && copyPhone.visible)
            copyEmail.triggered()
            copyPhone.triggered()
            compare(mock.copied.slice(3), ["jeanne@example.org", "+33 6 12 34 56 78"])
        }

        // A long name on a phone breaks between its words, never inside one (the real profile's review
        // of 24 December 2026: one letter alone on a line, the avatar, Edit and ✕ beside it).
        function test_a_long_name_keeps_its_words_whole_on_a_phone() {
            const long = Object.assign({}, root.jeanne, { key: "/books/long.vcf", uid: "long-1", name: "Marie Montgolfier" })
            root.cards = root.cards.concat([long])
            try {
                const page = opened(long)
                const name = shown(page, "contactCardName")
                verify(name, "the name")
                tryVerify(() => name.width > 0)
                const widest = Qt.createQmlObject("import QtQuick; Text { font.pixelSize: 22; text: 'Montgolfier' }", root)
                widest.font.family = name.font.family
                verify(name.width >= widest.implicitWidth - 0.5, "the longest word fits on one line: " + name.width + " for " + widest.implicitWidth)
                widest.destroy()
            } finally {
                root.cards = root.cards.filter(c => c.key !== "/books/long.vcf")
            }
        }

        function test_an_office_s_hours_in_sight_on_a_phone() {
            let room = 0
            for (const ties of [1, 12]) {
                mock.ties = ties
                const page = createTemporaryObject(pageComponent, root)
                page.open(root.office.key)
                tryVerify(() => root.named(page, "openingHoursCallBack") !== undefined && root.named(page, "openingHoursCallBack").visible, 2000)
                waitForRendering(page)
                const call = root.named(page, "openingHoursCallBack")
                const flick = scrollOf(call)
                verify(flick, "the card scrolls")
                compare(flick.contentY, 0, "opened at its top")
                const bottom = call.mapToItem(flick, 0, call.height).y
                verify(bottom <= flick.height, ties + " ties: Call back… ends at " + bottom + ", the card's scroll view at " + flick.height)
                // The ties in the card's own scroll view, which they leave as tall as with one.
                const tie = root.all(page, c => c.visible && c.text === "Call the office about refund " + ties)[0]
                verify(tie, "the last tie")
                verify(scrollOf(tie) === flick, "the ties scroll with the card")
                if (room === 0)
                    room = flick.height
                compare(flick.height, room, ties + " ties: the card keeps its room")
                const close = root.all(page, c => c.visible && c.text === "ui-close")[0]
                verify(close, "Close")
                verify(close.mapToItem(root, 0, close.height).y <= root.height + 0.5, "Close in sight")
            }
        }
    }
}
