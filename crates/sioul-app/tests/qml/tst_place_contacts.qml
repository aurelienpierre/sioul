// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Contacts keeps its place (ContactsPage.qml, ListPlace.qml; docs/qt-quick.md,
// "A list keeps its place"), on a stand-in for Sioul that hands the whole list
// again after each change, as Rust does: the list scrolled to its middle, a
// card deleted from its row's menu, the top one too, one deleted on another
// device above the view, the list read again unchanged: the row at the top
// stays at its pixel, or the next one when it went. A card made with New,
// out of sight, comes into view by the smallest move; another search starts
// at the top. Made-up names. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    height: 700

    Theme {
        id: testTheme
    }

    // The stand-in's address book: invented people, sorted by name as Rust sorts them.
    property var people: []

    function person(n) {
        const name = "Person " + (n < 10 ? "0" : "") + n
        return { key: "/books/p" + n + ".vcf", uri: "sioul:contact/p" + n, name: name, title: "", detail: "p" + n + "@example.org", photo: "", email: "p" + n + "@example.org", read_only: false }
    }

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
        signal thingWritten(string token, string answer)
        signal thingMade(string token, string answer)

        property string status: ""
        property string search: ""
        // The list, as the backend's property is (its change is `contactsChanged`): made whole again each time.
        property string contacts: "{}"

        function tell() {
            const shown = root.people.filter(p => mock.search === "" || p.name.indexOf(mock.search) >= 0).sort((a, b) => a.name.localeCompare(b.name))
            mock.contacts = JSON.stringify({ contacts: shown, sentence: "", can_add: true, categories: [], category: "", filter: { name: mock.search }, books: [], counted: "", shown: shown.length, total: root.people.length })
        }
        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textArgs(key, args) { return key + ":" + args }
        function textCounted(key, count) { return key + ":" + count }
        function deleteContact(key) {
            root.people = root.people.filter(p => p.key !== key)
            mock.tell()
        }
        // A card made on its side card, as the backend's writer leaves it in the list (the test's own
        // step: the window no longer has a synchronous maker of cards, review 68 R68-N6).
        function madeOnItsCard(name) {
            const made = "/books/new-" + root.people.length + ".vcf"
            root.people = root.people.filter(p => p.key !== made).concat([Object.assign(root.person(0), { key: made, uri: "sioul:contact/" + made, name: name })])
            mock.tell()
            return made
        }
        function searchContacts(text) {
            mock.search = text
            mock.tell()
        }
        function contactHours(key) { return "" }
        function clientProfile(ref) { return JSON.stringify({ exists: false, summary: "" }) }
        function personOf(key) { return "null" }
        function personOfCard(uid) { return "null" }
        function household() { return JSON.stringify({ persons: [], others: [], relations: [] }) }
        function addressBooks() { return "[]" }
        // The book the backend proposes for a new card (`newContactBook`): none here, as with no book at all.
        function newContactBook() { return "" }
        function placeOf(address) { return "" }
        function mapView() { return "{}" }
        function related(uri) { return "[]" }
    }

    QtObject {
        id: shell

        property bool compact: false
        property string sioulLocale: "en"
        property point menuAt: Qt.point(10, 10)

        function openThing(item) {}
        function writeTo(address) {}
        function openPersonSheet(key, which) {}
        function openInvoiceDraft(draft) {}
        function linkFrom(source) {}
        function cardRef(person) { return "" }
        // The window's card host: what was started there ({kind, fill}).
        property var started: []
        readonly property QtObject cardHost: QtObject {
            function startNew(kind, fill) {
                shell.started = shell.started.concat([{ kind: kind, fill: fill }])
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

    // Every object under `item` that passes `test`, a scroll view's, a loader's and a popup's own included.
    function all(item, test, out) {
        out = out || []
        if (!item)
            return out
        const kids = item.children || []
        for (let i = 0; i < kids.length; ++i) {
            const kid = kids[i]
            if (test(kid) && out.indexOf(kid) < 0)
                out.push(kid)
            root.all(kid, test, out)
            if (kid.contentItem !== undefined && kid.contentItem !== null && kid.contentItem !== kid && kids.indexOf(kid.contentItem) < 0)
                root.all(kid.contentItem, test, out)
        }
        return out
    }

    TestCase {
        name: "PlaceContacts"
        when: windowShown

        property var page: null
        property var list: null

        function frame() {
            root.Window.window.update()
            waitForRendering(root)
        }

        function init() {
            mock.search = ""
            root.people = Array.from({ length: 80 }, (_, i) => root.person(i))
            mock.tell()
            page = createTemporaryObject(pageComponent, root)
            page.takeShown()
            list = root.all(page, c => c.reuseItems !== undefined && c.cacheBuffer !== undefined && c.visible)[0]
            frame()
        }

        // The rows shown, by name, with their tops in the list's view.
        function rows() {
            const out = []
            for (let i = 0; i < list.count; ++i) {
                const item = list.itemAtIndex(i)
                if (item !== null && item.visible)
                    out.push({ name: item.modelData.name, key: item.modelData.key, y: item.y - list.contentY, height: item.height, item: item })
            }
            return out.filter(r => r.y + r.height > 0 && r.y < list.height).sort((a, b) => a.y - b.y)
        }

        // Scrolled to its middle, the top row cut by 7 points.
        function toMiddle() {
            list.contentY = (list.contentHeight - list.height) / 2
            frame()
            list.contentY += rows()[0].y + 7
            frame()
            return rows()[0]
        }

        // A row's menu, opened as a mouse does, and its line `name` chosen.
        function fromMenu(row, name) {
            mouseClick(row.item, 30, 10, Qt.RightButton)
            tryVerify(() => root.all(page.Overlay.overlay, c => c.objectName === name && c.visible).length === 1, 2000, "the row's menu")
            root.all(page.Overlay.overlay, c => c.objectName === name && c.visible)[0].triggered()
        }

        function test_a_card_deleted_from_its_menu_keeps_the_place() {
            const top = toMiddle()
            verify(top.name !== "Person 00", "scrolled into the list")
            fromMenu(rows()[3], "contactRowDelete")
            wait(0)
            frame()
            compare(rows()[0].name, top.name, "the same card at the top")
            compare(rows()[0].y, top.y, "at the same pixel")
        }

        // Shift with Up and Down: the cards picked from row to row, back again past the first.
        function test_shift_picks_from_card_to_card() {
            const at = i => root.people[i].key
            list.itemAtIndex(3).forceActiveFocus()
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            compare(page.selecting, true)
            compare(Object.keys(page.selected), [at(3), at(4), at(5)])
            verify(list.itemAtIndex(5).activeFocus, "the keyboard follows")
            for (let i = 0; i < 3; ++i)
                keyClick(Qt.Key_Up, Qt.ShiftModifier)
            compare(Object.keys(page.selected), [at(2), at(3)])
        }

        function test_the_top_card_deleted_leaves_the_next_one_in_its_place() {
            const top = toMiddle()
            const next = rows()[1]
            fromMenu(rows()[0], "contactRowDelete")
            wait(0)
            frame()
            compare(rows().map(r => r.name).indexOf(top.name), -1, "the top one gone")
            compare(rows()[0].name, next.name, "the next one at the top")
            compare(rows()[0].y, top.y, "in its place, to the pixel")
        }

        function test_another_device_and_the_same_list_again() {
            const top = toMiddle()
            // Deleted on another device, above the view; then the list read again as it is.
            mock.deleteContact("/books/p3.vcf")
            wait(0)
            frame()
            compare(rows()[0].name, top.name)
            compare(rows()[0].y, top.y)
            mock.tell()
            wait(0)
            frame()
            compare(rows()[0].name, top.name)
            compare(rows()[0].y, top.y)
        }

        // A contact made on its side card where you are (card-unity step 13e: « Nouveau ▸
        // Contact » opens the window's card host): once its card is made (`thingMade`), the card
        // out of sight comes into view by the smallest move, its bottom at the list's bottom; the
        // rows above it do not jump to the top. « Nouveau » here opens the host's card, never the page's.
        function test_a_card_made_here_comes_into_view() {
            toMiddle()
            shell.started = []
            page.startNew()
            compare(shell.started, [{ kind: "contact", fill: {} }], "its card where you are")
            const made = mock.madeOnItsCard("Person 77b")
            mock.thingMade("new-contact-1", JSON.stringify({ kind: "contact", id: made, uri: "", problem: "", made: true }))
            wait(0)
            frame()
            const row = rows().find(r => r.name === "Person 77b")
            verify(row !== undefined, "in view")
            verify(Math.abs(row.y + row.height - list.height) < 1, "its bottom at the list's bottom: " + (row.y + row.height) + " / " + list.height)
        }

        // Another search: another list, from its top.
        function test_another_search_starts_at_the_top() {
            toMiddle()
            mock.searchContacts("Person 1")
            wait(0)
            frame()
            compare(list.contentY, list.originY, "at its top")
            compare(rows()[0].name, "Person 10")
        }

        // Let go after a while unseen (PageKeeper.qml), Contacts made again gives back its search
        // words, the selection and the place in the list; asked a contact then, it opens it.
        function test_contacts_made_again_give_back_their_search_selection_and_place() {
            const top = toMiddle()
            page.selecting = true
            page.select("/books/p5.vcf", true)
            const state = page.keptState()
            compare([state.selecting, JSON.stringify(state.selected), state.query], [true, JSON.stringify(["/books/p5.vcf"]), ""])
            verify(state.list > 1, "a place in the list")
            const again = createTemporaryObject(pageComponent, root)
            again.restoreState(Object.assign({}, state, { query: "Person" }))
            compare(mock.search, "Person", "its search asked again")
            again.takeShown()
            const shown = root.all(again, c => c.reuseItems !== undefined && c.cacheBuffer !== undefined && c.visible)[0]
            tryVerify(() => Math.abs(Math.round(shown.contentY - shown.originY) - (state.list - 1)) < 2, 3000, "the place in the list")
            compare([again.selecting, again.selectedKeys], [true, ["/books/p5.vcf"]], "the selection")
            again.open("/books/p7.vcf")
            compare(again.openKey, "/books/p7.vcf", "asked a contact: opened")
            mock.search = ""
        }

        // Going (PageKeeper.qml), Contacts takes its map down by its own Loader first, as « Liste »
        // does; what it gave (taken before) still says the map, which shows again when made again.
        function test_contacts_take_their_map_down_before_they_go() {
            page.mapShown = true
            const state = page.keptState()
            page.leaving()
            verify(!page.mapShown, "the map taken down first")
            verify(state.map, "given back when made again")
            const again = createTemporaryObject(pageComponent, root)
            again.restoreState(state)
            verify(again.mapShown, "the map again")
        }

        // Every control the Contacts page shows says what it is to a screen reader (NameCheck.qml;
        // accessibility pass 1, December 2026).
        function test_every_control_named() {
            compare(names.unnamed(page), [])
        }
    }

    NameCheck {
        id: names
    }
}
