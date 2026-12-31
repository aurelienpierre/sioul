// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// "Add" and "Link to…" on every card (AddMenu.qml, LinkPicker.qml). Link
// to is built from the one list of the kinds Sioul ties (`sioul.thingKinds`,
// `links::object_kinds`) and offers every kind, from a message, a note and a
// task alike. Add is built from the one table of what is made from what
// (`sioul.addOffers`, sioul_core::adding, whose own tests check the table):
// every entry it gives, in its order, in its words, and nothing else; a
// message's Add every kind a person makes but a message (Reply does that).
// A kind the list gains later ("garden", made up here) is offered to link
// with no change to any card, and stays out of Add until the table makes
// it. Link to's kinds are one list on phones and computers alike: beside
// the results on a computer, above them on a phone, where it scrolls and
// each row is a fingertip tall.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 800
    height: 700

    Theme {
        id: testTheme
    }

    // Made up: the kinds as the backend lists them, a new one at the end.
    QtObject {
        id: mock

        property var kinds: ["task", "event", "mail", "draft", "note", "contact", "person", "budget", "project", "paper", "contract", "letter", "invoice", "movement", "client", "site", "call", "bookmark", "supply", "text"]
        property var made: []
        // « Lier à… » on a contact card: the agendas offered (`ask("card-agendas")`), and those tied.
        signal answered(string key, string answer)
        property var attached: []
        property var linked: []
        function ask(kind, json) {
            return kind === "card-agendas" ? JSON.stringify({ lines: [], agendas: [{ place: "cloud/sam", name: "Sam's busy time", linked: true }, { place: "subscribed/club", name: "Club", linked: false }] }) : ""
        }
        function setAgendaOwner(place, words) { mock.attached = mock.attached.concat([[place, words]]) }
        function linkThings(from, to) { mock.linked = mock.linked.concat([[from, to]]) }

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function thingKinds() {
            return JSON.stringify(mock.kinds)
        }
        // What the tie index names besides the reading (made up): a bookmark, a supply, a text.
        readonly property var named: [
            { uri: "sioul:bookmark/aidrulesbookmark", kind: "bookmark", title: "Housing aid rules", detail: "aid.example.org", when: "", key: "", linked: false },
            { uri: "sioul:supply/stamps", kind: "supply", title: "Green stamps", detail: "Post", when: "", key: "", linked: false },
            { uri: "sioul:text/0123456789abcdef0123456789abcdef", kind: "text", title: "Noa Linden", detail: "The parcel waits at the shop", when: "Monday", key: "", linked: false }
        ]
        // A project, found by its title alone.
        readonly property var lumen: ({ uri: "sioul:project/lumen", kind: "project", title: "Studio Lumen", detail: "", when: "", key: "", linked: false })
        function searchThings(query, kind, from) {
            const rows = query === "" ? [] : query.indexOf("Lumen") >= 0 ? [mock.lumen] : mock.named
            return JSON.stringify(rows.filter(r => kind === "" || r.kind === kind))
        }
        // The table's entries (`work::add_offers`), as sioul_core::adding gives them for a
        // message from an unknown sender with an attachment, and for a task; the words made up.
        readonly property var fromMail: ["task", "event", "letter", "note", "contact", "person", "client", "project", "paper", "contract", "movement", "budget", "invoice", "supply", "bookmark", "site"]
        readonly property var fromTask: ["event", "mail", "note", "contact", "person", "project", "paper", "contract", "movement", "budget", "supply", "bookmark", "site", "time"]
        readonly property var named_uses: ({ contact: "sender", paper: "attachment", client: "sender", invoice: "sender", movement: "message", task: "message", note: "message", contract: "message" })
        property var asked: []
        function addOffers(source) {
            const from = JSON.parse(source)
            mock.asked = mock.asked.concat([from.kind])
            const kinds = from.kind === "mail" ? mock.fromMail : from.kind === "task" ? mock.fromTask : []
            return JSON.stringify(kinds.map(k => ({ kind: k, uses: from.kind === "mail" ? (mock.named_uses[k] || "title") : "title", words: "words of " + k })))
        }
    }

    // The window's side: what Add asks of it.
    QtObject {
        id: windowStandIn

        function addLinked(kind, source) {
            mock.made = mock.made.concat([kind + ":" + source.kind])
        }
    }

    Component {
        id: pickerComponent

        LinkPicker {
            sioul: mock
            theme: testTheme
        }
    }

    Component {
        id: menuComponent

        AddMenu {
            sioul: mock
            window: windowStandIn
            kindIcons: testTheme.kindIcons
        }
    }

    TestCase {
        name: "ThingKinds"
        when: windowShown

        function all(item, test, out) {
            out = out || []
            if (item === null || item === undefined)
                return out
            if (test(item))
                out.push(item)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                all(kids[i], test, out)
            if (item.contentItem && item.contentItem !== item && kids.indexOf(item.contentItem) < 0)
                all(item.contentItem, test, out)
            return out
        }

        // The kinds' list of an open picker, and the kinds it offers ("all" for "").
        function kindList(picker) {
            const found = all(picker.contentItem, i => i.objectName === "linkKinds")
            verify(found.length === 1, "one list of kinds")
            return found[0]
        }
        function chips(picker) {
            const model = kindList(picker).model
            const out = []
            for (let i = 0; i < model.length; ++i)
                out.push(model[i] === "" ? "all" : model[i])
            return out
        }
        // One kind's row, made where the list scrolls to it.
        function kindRow(picker, kind) {
            const list = kindList(picker)
            list.positionViewAtIndex(picker.kinds.indexOf(kind === "all" ? "" : kind), ListView.Contain)
            let row = null
            tryVerify(() => {
                row = all(list.contentItem, i => i.objectName === "linkKind:" + kind)[0] || null
                return row !== null
            })
            return row
        }

        function source(kind) {
            return { uri: "sioul:" + kind + "/x", kind: kind, key: "x", title: "A thing", address: kind === "mail" ? "someone@example.org" : "", known: false }
        }

        function cleanup() {
            mock.kinds = ["task", "event", "mail", "draft", "note", "contact", "person", "budget", "project", "paper", "contract", "letter", "invoice", "movement", "client", "site", "call", "bookmark", "supply", "text"]
            mock.made = []
            mock.asked = []
            mock.attached = []
            mock.linked = []
            testTheme.touch = false
        }

        // « Lier à… » on a contact card (shared availability §3.3): agendas too, as their own
        // kind; one chosen is that card's (`setAgendaOwner`, by the card's UID), never a tie;
        // the one the card names already says so. Another card offers no agenda.
        function test_a_contact_s_link_to_lists_agendas() {
            const picker = createTemporaryObject(pickerComponent, root)
            picker.show({ uri: "sioul:contact/sam%2F1", kind: "contact", key: "x", title: "Sam" }, "")
            tryCompare(picker, "opened", true)
            compare(chips(picker).slice(-1), ["agenda"], "agendas at the end of the kinds")
            compare(picker.found.map(f => f.title), ["Sam's busy time", "Club"])
            verify(picker.found[0].linked, "the card's own agenda said")
            picker.type("clu")
            compare(picker.found.filter(f => f.kind === "agenda").map(f => f.title), ["Club"], "by its name")
            picker.chooseKind("agenda")
            picker.chooseFirst()
            compare(mock.attached, [["subscribed/club", "sioul:contact/sam/1"]])
            compare(mock.linked, [], "an agenda is never a tie")
            const other = createTemporaryObject(pickerComponent, root)
            other.show(source("task"), "")
            tryCompare(other, "opened", true)
            verify(chips(other).indexOf("agenda") < 0, "a task's Link to offers no agenda")
        }

        function test_link_to_offers_every_kind_from_every_card() {
            for (const from of ["mail", "note", "task"]) {
                const picker = createTemporaryObject(pickerComponent, root)
                picker.show(source(from), "")
                tryCompare(picker, "opened", true)
                const shown = chips(picker)
                compare(shown, ["all"].concat(mock.kinds), "from a " + from + ": all, then every kind")
                picker.close()
            }
        }

        // A computer: the kinds in a column beside the results, every kind a row, a click looks among it.
        function test_kinds_are_a_list_beside_the_results_on_a_computer() {
            const picker = createTemporaryObject(pickerComponent, root)
            picker.show(source("mail"), "")
            tryCompare(picker, "opened", true)
            verify(picker.wide, "a computer's dialog is wide")
            const list = kindList(picker)
            compare(list.count, mock.kinds.length + 1)
            tryVerify(() => list.height > 0 && list.width > 0 && list.width < picker.contentItem.width / 2, 5000, "a column beside the results")
            const row = kindRow(picker, "paper")
            verify(row.height >= 32)
            mouseClick(row)
            compare(picker.kind, "paper")
            verify(row.highlighted, "the kind chosen stands out")
            verify(all(picker.contentItem, i => i instanceof Button && String(i.text).indexOf("link-kind-") === 0).length === 0, "no chips")
            picker.close()
        }

        // A phone: the same list above the results, a few rows high, scrolling; each row a fingertip tall.
        function test_kinds_are_a_list_that_scrolls_on_a_phone() {
            testTheme.touch = true
            const picker = createTemporaryObject(pickerComponent, root)
            picker.show(source("note"), "")
            tryCompare(picker, "opened", true)
            picker.width = 380
            tryVerify(() => !picker.wide, 5000, "a phone's dialog is narrow")
            const list = kindList(picker)
            compare(list.count, mock.kinds.length + 1)
            tryVerify(() => Math.abs(list.width - picker.contentItem.width) < 1, 5000, "as wide as the dialog, above the results")
            verify(list.height <= 44 * 3.5 + 1, "a few rows high: " + list.height)
            verify(list.contentHeight > list.height, "it scrolls to every kind")
            const row = kindRow(picker, "text")
            verify(row.height >= 44, "a fingertip tall: " + row.height)
            mouseClick(row)
            compare(picker.kind, "text")
            picker.close()
        }

        // A message citing a project's conversation opens the picker on that project, its
        // title typed (main.qml's `linkFrom` with the source's `cites`); the next opening types nothing.
        function test_link_to_opens_on_the_project_a_message_cites() {
            const picker = createTemporaryObject(pickerComponent, root)
            picker.show(source("mail"), "project", "Studio Lumen")
            tryCompare(picker, "opened", true)
            compare(picker.kind, "project")
            compare(picker.found.map(r => r.uri), ["sioul:project/lumen"], "the project, at once")
            picker.close()
            picker.show(source("mail"), "")
            compare(picker.kind, "")
            compare(picker.found, [], "nothing typed")
            picker.close()
        }

        // Bookmarks, supplies and texts come in the results, each by its kind, all together or alone.
        function test_bookmarks_supplies_and_texts_are_found() {
            const picker = createTemporaryObject(pickerComponent, root)
            picker.show(source("task"), "")
            tryCompare(picker, "opened", true)
            picker.type("aid")
            compare(picker.found.map(r => r.kind), ["bookmark", "supply", "text"])
            for (const kind of ["bookmark", "supply", "text"]) {
                mouseClick(kindRow(picker, kind))
                compare(picker.found.length, 1, kind)
                compare(picker.found[0].kind, kind)
                tryVerify(() => all(picker.contentItem, i => i instanceof ItemDelegate && i.Accessible.name === picker.found[0].title).length === 1, 5000, "its row: " + kind)
            }
            picker.close()
        }

        // The mail card's Add: every kind the table makes from a message, each an item
        // named by its kind, in the table's words, asking the window for that kind.
        function test_a_message_s_add_offers_every_kind_a_person_makes() {
            const fromMail = createTemporaryObject(menuComponent, root, { source: source("mail") })
            compare(fromMail.offered, mock.fromMail, "every kind the table makes from a message")
            verify(fromMail.offered.indexOf("mail") < 0, "no message: Reply does that")
            for (const never of ["draft", "call", "text"])
                verify(fromMail.offered.indexOf(never) < 0, "never made by Add: " + never)
            // No rule: it acts on mail to come, a message's ⋮ holds it (13 December 2026).
            verify(fromMail.offered.indexOf("rule") < 0, "a rule is ⋮'s")
            tryVerify(() => fromMail.count === mock.fromMail.length)
            for (let i = 0; i < fromMail.count; ++i) {
                const item = fromMail.itemAt(i)
                compare(item.objectName, "add:" + mock.fromMail[i])
                compare(item.text, "words of " + mock.fromMail[i], "the table's words")
            }
            // Each asks the window for its kind, made from the message, and says so to its card
            // (`made`: the reader follows its sender made a contact).
            const said = []
            fromMail.made.connect(kind => said.push(kind))
            for (let i = 0; i < fromMail.count; ++i)
                fromMail.itemAt(i).triggered()
            compare(mock.made, mock.fromMail.map(k => k + ":mail"))
            compare(said, mock.fromMail)
            // Asked of the table once per source, not once per item.
            compare(mock.asked, ["mail"])
        }

        // From a task: what the table gives for a task (time spent on it, no task), in its order.
        function test_a_task_s_add_follows_the_table() {
            const fromTask = createTemporaryObject(menuComponent, root, { source: source("task") })
            compare(fromTask.offered, mock.fromTask)
            tryVerify(() => fromTask.count === mock.fromTask.length)
            fromTask.itemAt(mock.fromTask.indexOf("time")).triggered()
            compare(mock.made, ["time:task"])
            // Nothing open: nothing offered, nothing asked.
            const nothing = createTemporaryObject(menuComponent, root)
            compare(nothing.offered, [])
        }

        // A kind the list gains later: offered to link with no change to a card; never in Add.
        function test_a_new_kind_comes_without_a_change_to_the_cards() {
            mock.kinds = mock.kinds.concat(["garden"])
            const picker = createTemporaryObject(pickerComponent, root)
            picker.show(source("note"), "")
            tryCompare(picker, "opened", true)
            verify(chips(picker).indexOf("garden") >= 0, "the new kind in Link to")
            picker.close()
            const menu = createTemporaryObject(menuComponent, root, { source: source("mail") })
            verify(menu.offered.indexOf("garden") < 0, "never in Add until the table makes it")
        }
    }
}
