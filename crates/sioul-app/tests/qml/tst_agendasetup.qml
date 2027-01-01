// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Agenda ⚙ ▸ Your agendas (AgendasSetup.qml, AgendaCard.qml; several
// agendas, part 5; at a glance since 26 November 2026) on a stand-in for
// Sioul: one row per agenda, every property in a column on a computer, one
// block per agenda on a phone, no fold; "Counts as busy time" turned on its
// row, never for another person's; who sees each one asked of its server
// once the page is drawn (its last answer shown meanwhile, a quiet mark while
// asked), never for one on this computer; its card: an agenda of yours on a
// server renamed, recoloured, and removed only after the sentence that says
// what goes (its own card, RemovalCard.qml, its events moved first), shared
// with a person or a group, stopped; someone else's offers
// "Stop showing…" and nothing to change. "New agenda…" sends its role with
// it, a Google one events only. Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 412
    height: 2400

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal agendaShared(string id, string answer)
        signal agendasChanged
        signal personsChanged
        // A new thing made on a side card (things.rs `make`): its token and {kind, id, problem}.
        signal thingMade(string token, string answer)

        property var asked: []
        property var calls: []
        // What Copy put on the clipboard; whether the clipboard takes it.
        property var copied: []
        property bool clipboard: true
        // How often each view was read.
        property int setupReads: 0

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textArgs(key, args) { return key + ":" + args }
        // The first agenda's person, when a test changes it.
        property string firstPerson: ""
        // The first agenda's sharing as its server last answered on this device, when a test says it.
        property var sharedWith: null
        function agendasSetup() {
            mock.setupReads++
            const view = JSON.parse(JSON.stringify(root.view))
            if (mock.firstPerson !== "")
                view.agendas[0].person = mock.firstPerson
            if (mock.sharedWith !== null)
                view.agendas[0].shared_with = mock.sharedWith
            return JSON.stringify(view)
        }
        function copyText(text) { mock.copied = mock.copied.concat([text]); return mock.clipboard }
        function setAgendaField(id, field, value) { mock.calls = mock.calls.concat([["field", id, field, value]]); return "" }
        function setAgendaBusy(id, counts) { mock.calls = mock.calls.concat([["busy", id, counts]]); return "" }
        function readAgendaSharing(id) { mock.asked = mock.asked.concat([id]) }
        function renameAgenda(id, name) { mock.calls = mock.calls.concat([["rename", id, name]]); return "" }
        function recolourAgenda(id, colour) { mock.calls = mock.calls.concat([["colour", id, colour]]); return "" }
        function agendaRemoval(id) {
            mock.calls = mock.calls.concat([["removal", id]])
            return JSON.stringify(id === "cloud/swimming"
                ? { act: "remove", sentence: "“Swimming” holds 42 events.", note: "Nextcloud keeps it in its trash bin.", held: { events: 42, tasks: 0, meetings: 0 }, into: [{ id: "local/notes", label: "Here" }], blocked: "", copy: "A copy is set aside first.", devices: "" }
                : { act: "leave", sentence: "Stop showing “Sam’s week”?", note: "", held: { events: 0, tasks: 0, meetings: 0 }, into: [], blocked: "", copy: "", devices: "" })
        }
        function removeAgendaAs(id, how) { mock.calls = mock.calls.concat([["remove", id, how]]); return "" }
        function shareAgenda(id, who, access) { mock.calls = mock.calls.concat([["share", id, who, access]]) }
        function unshareAgenda(id, who) { mock.calls = mock.calls.concat([["unshare", id, who]]) }
        function agendaLink(id, on) { mock.calls = mock.calls.concat([["link", id, on]]) }
        // Whose an agenda is, chosen: its place and the owner said.
        function setAgendaOwner(place, owner) { mock.calls = mock.calls.concat([["owner", place, owner]]) }
        function completions(text) { return "[]" }
        // An agenda made by the forms' thread (`agendaAct("new")`), told a moment later by
        // `thingWritten` with its token, as `agenda_act` answers.
        // Held (`holdActs`): answered by the test (`actTokens`).
        property bool holdActs: false
        property var actTokens: []
        property string status: ""
        function agendaAct(token, act, json) {
            mock.calls = mock.calls.concat([["new", JSON.parse(json)]])
            mock.actTokens = mock.actTokens.concat([token])
            if (!mock.holdActs)
                Qt.callLater(() => mock.thingWritten(token, JSON.stringify({ kind: "agenda", act: act, place: "google/abc", problem: "" })))
        }
        function removedCopies() { return JSON.stringify({ copies: [], into: [] }) }
        // An agenda's person, written by the forms' thread (`personAct("agenda-person")`, review 63
        // R63-10) and told a moment later; the old synchronous writer counted, never to be called.
        signal thingWritten(string token, string answer)
        property int personsWrittenHere: 0
        function setAgendaPerson(place, field, person) { mock.personsWrittenHere += 1; return "" }
        function personAct(token, act, json) {
            const args = JSON.parse(json)
            if (act === "agenda-person")
                mock.calls = mock.calls.concat([["person", args.place, args.field, args.person]])
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify({ kind: "person", id: args.person || "", act: act, problem: "" })))
        }
    }

    readonly property var row: ({ colour: "#4c6b5c", events: true, tasks: false, list: false, whose: "yours", owner: "", owner_from: "server", card: null, person: "", person_id: "", area: "admin+leisure", reaches: "all-day", access: "write", server_read_only: false, for_work: false, said: false, kept_hidden: false, parent: "", parent_address: "", parent_answers: "mail", standing: [], titles: false, busy_time: { counts: true, from: "server", server: true, pending: false, changeable: true, line: "" }, synced: "Synced at 09:12", synced_warn: false, shared_with: null })
    readonly property var view: ({
        agendas: [
            Object.assign({}, root.row, { id: "cloud/swimming", name: "Swimming", place: "cloud.example.org", server: { server: "caldav", server_name: "cloud.example.org", own: true } }),
            Object.assign({}, root.row, { id: "cloud/sam", name: "Sam’s week", place: "cloud.example.org", whose: "partner", owner: "sioul:person/p-sam", owner_from: "said", person: "Sam", person_id: "p-sam", access: "read", server_read_only: true, server: { server: "caldav", server_name: "cloud.example.org", own: false }, busy_time: { counts: false, from: "default", server: true, pending: false, changeable: true, line: "" } }),
            Object.assign({}, root.row, { id: "local/notes", name: "Here", place: "", server: { server: "local", server_name: "this computer", own: true }, busy_time: { counts: true, from: "default", server: false, pending: false, changeable: true, line: "" }, synced: "On this device" }),
            Object.assign({}, root.row, { id: "cloud/busy-sam", name: "Alex, busy times", place: "cloud.example.org", mirror: true, kept_for: "For Sam", server: { server: "caldav", server_name: "cloud.example.org", own: true }, busy_time: { counts: false, from: "server", server: true, pending: false, changeable: false, short: "agenda-busy-short-mirror", line: "agenda-busy-mirror" } })
        ],
        pairs: [],
        persons: { child: [{ id: "p-noe", name: "Noé" }], partner: [{ id: "p-sam", name: "Sam" }], parent: [], someone: [{ id: "p-noe", name: "Noé" }, { id: "p-sam", name: "Sam" }] },
        children: { kinds: [], yours: [], follow_ups: true, any: false },
        accounts: [{ id: "cloud", name: "you@cloud.example.org", google: false }, { id: "google", name: "you@gmail.example", google: true }, { id: "local", name: "this computer", google: false }]
    })

    Component {
        id: setupComponent

        AgendasSetup {
            width: root.width
            sioul: mock
            theme: testTheme
        }
    }

    function all(item, test, out) {
        out = out || []
        for (let i = 0; i < item.children.length; i++) {
            const child = item.children[i]
            if (test(child))
                out.push(child)
            root.all(child, test, out)
        }
        return out
    }

    function named(item, name) {
        return root.all(item, c => c.objectName === name)
    }

    // What is drawn wider than the page: none, on a computer or a phone.
    // The items of `item`, but inside the agendas' table, which scrolls sideways within its own
    // width rather than cut a value: the table itself counts, never what it scrolls.
    function outside(item, test, out) {
        out = out || []
        for (let i = 0; i < item.children.length; i++) {
            const child = item.children[i]
            if (test(child))
                out.push(child)
            if (child.objectName !== "agendaTable")
                root.outside(child, test, out)
        }
        return out
    }

    function wider(item) {
        return root.outside(item, c => c.visible && c.width > 0 && !(c instanceof Repeater) && c.mapToItem(item, 0, 0).x + c.width > item.width + 1)
    }

    TestCase {
        id: test

        name: "AgendasSetup"
        when: windowShown

        function init() {
            mock.asked = []
            mock.calls = []
            mock.copied = []
            mock.clipboard = true
            mock.firstPerson = ""
            mock.sharedWith = null
            mock.holdActs = false
            mock.actTokens = []
            mock.status = ""
            root.width = 412
        }

        function make() {
            const setup = test.createTemporaryObject(setupComponent, root)
            test.waitForRendering(setup)
            return setup
        }

        // Each agenda's row, by its order.
        function line(setup, index) {
            return root.named(setup, "agendaSetup")[index]
        }

        // An agenda's card, opened: what it holds.
        function card(setup, id) {
            setup.openCard(id)
            const dialog = setup.card()
            tryCompare(dialog, "opened", true)
            test.waitForRendering(dialog.contentItem)
            return dialog.contentItem
        }

        // The card closed, and gone from over the window before the next test.
        function closeCard(setup) {
            const dialog = setup.card()
            if (dialog === null)
                return
            dialog.close()
            tryCompare(dialog, "visible", false)
        }

        // The colours offered over the page, once a row's colour is pressed.
        function colours() {
            return root.all(root.Overlay.overlay, c => c.objectName === "agendaColour" && c.visible)
        }

        function shownIn(item, name) {
            return root.named(item, name).filter(c => c.visible)
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            const setup = make()
            const held = card(setup, "cloud/swimming")
            // Another device's change is read again after each key.
            let n = 0
            const again = () => setup.view = Object.assign({}, root.view, { agendas: root.view.agendas.map(a => Object.assign({}, a, { read: n })), read: ++n })
            compare(FormWalk.typingLost(this, 2, () => [held], { between: again }), [])
            closeCard(setup)
        }

        function test_every_property_at_a_glance_data() {
            return [{ tag: "computer", width: 1344, wide: true }, { tag: "phone", width: 412, wide: false }]
        }

        // A child's other parent chosen is written by the forms' thread (`personAct("agenda-person")`,
        // review 63 R63-10): its own answer says what went wrong and reads the agendas again;
        // another asker's answer changes nothing; nothing written on the window's thread.
        function test_an_agenda_s_person_is_written_off_the_window_s_thread() {
            mock.personsWrittenHere = 0
            const setup = createTemporaryObject(setupComponent, root)
            setup.setPerson("cloud/sam", "parent_person", "p-lea")
            compare(JSON.stringify(mock.calls.filter(c => c[0] === "person")), JSON.stringify([["person", "cloud/sam", "parent_person", "p-lea"]]))
            const token = setup.personAsked
            verify(token !== "", "asked with a token")
            mock.thingWritten("another", JSON.stringify({ kind: "person", act: "agenda-person", problem: "elsewhere" }))
            compare(setup.problem, "", "another asker's answer")
            mock.thingWritten(token, JSON.stringify({ kind: "person", id: "p-lea", act: "agenda-person", problem: "agenda-gone" }))
            compare(setup.problem, "agenda-gone", "its own answer said")
            compare(setup.personAsked, "")
            compare(mock.personsWrittenHere, 0, "nothing written on the window's thread")
        }

        // « À qui il est », one choice on the row: you, your people by name, someone new, a contact,
        // a program, or what its server says; each sent whole, as an owner, never as a role.
        function test_whose_an_agenda_is_is_one_choice() {
            root.width = 1344
            const setup = make()
            const whose = root.named(line(setup, 1), "agendaRowWhose")[0]
            compare(whose.choices, ["me", "sioul:person/p-noe", "sioul:person/p-sam", "new", "contact", "program", ""])
            compare(whose.labels, ["agenda-whose-short-yours", "Noé", "Sam", "agenda-owner-new-person", "together-contact", "agenda-whose-short-shared", "agenda-owner-server"])
            compare(whose.text, "Sam", "the person's name alone")
            const said = () => JSON.stringify(mock.calls.filter(c => c[0] === "owner"))
            whose.choose(2)
            compare(said(), "[]", "chosen already: nothing sent")
            whose.choose(1)
            whose.choose(5)
            whose.choose(6)
            compare(said(), JSON.stringify([["owner", "cloud/sam", "sioul:person/p-noe"], ["owner", "cloud/sam", "program"], ["owner", "cloud/sam", ""]]))
            compare(mock.calls.filter(c => c[0] === "field").length, 0, "never a role")
        }

        // « Un contact… »: the contacts' field opens, and what it says goes with the agenda's
        // place; chosen again when it is a contact's already, it asks again; left empty, nothing.
        function test_whose_an_agenda_is_as_a_contact() {
            const setup = make()
            const whose = root.named(line(setup, 1), "agendaRowWhose")[0]
            whose.choose(whose.choices.indexOf("contact"))
            const dialog = setup.contactAsked
            tryVerify(() => dialog.opened)
            dialog.accept()
            compare(mock.calls.length, 0, "nothing typed: nothing sent")
            whose.choose(whose.choices.indexOf("contact"))
            tryVerify(() => dialog.opened)
            setup.contactWords.text = "Sam <sam@example.org>"
            dialog.accept()
            compare(mock.calls, [["owner", "cloud/sam", "Sam <sam@example.org>"]])
        }

        // « Nouvelle personne… » on the row: that person's card opens; made, the agenda is theirs.
        function test_whose_an_agenda_is_as_someone_new() {
            const setup = make()
            const whose = root.named(line(setup, 0), "agendaRowWhose")[0]
            whose.choose(whose.choices.indexOf("new"))
            const popup = setup.personCard()
            tryCompare(popup, "opened", true)
            compare(mock.calls.length, 0, "nothing before the person is made")
            madeAs(popup, "p-new")
            compare(mock.calls, [["owner", "cloud/swimming", "sioul:person/p-new"]])
            tryCompare(popup, "visible", false)
        }

        // The four axes first, in their order, each under its heading: whose it is, who sees it,
        // what you may do, busy time.
        function test_the_four_axes_come_first() {
            root.width = 1600
            const setup = make()
            compare(setup.columns, ["name", "whose", "sharing", "access", "busy", "for", "reaches", "synced", "details"])
            const row = line(setup, 0)
            const at = ["agendaLineLabel", "agendaRowWhose", "agendaRowShared", "agendaRowAccess", "agendaBusy", "agendaRowFor", "agendaRowReaches", "agendaRowSynced", "agendaOpen"].map(n => root.named(row, n)[0].mapToItem(setup, 0, 0).x)
            for (let i = 1; i < at.length; i++)
                verify(at[i] > at[i - 1], "in order: " + at.join(", "))
            verify(!root.named(line(setup, 1), "agendaRowReaches")[0].visible, "a person's: it never reaches you, nothing to choose")
        }

        // A list of tasks alone, as its server declares it, is Tasks ⚙'s: no row here; an agenda
        // that takes tasks too stays.
        function test_a_list_of_tasks_alone_has_no_row_here() {
            const setup = make()
            setup.view = Object.assign({}, root.view, { agendas: [
                Object.assign({}, root.row, { id: "cloud/chores", name: "Chores", events: false, tasks: true, list: true }),
                Object.assign({}, root.row, { id: "cloud/home", name: "Home", events: true, tasks: true })
            ] })
            test.waitForRendering(setup)
            compare(root.named(setup, "agendaSetup").length, 1)
            compare(root.named(line(setup, 0), "agendaLineLabel")[0].text, "Home")
        }

        // Whose it is in its card: the way to that person's page and to the card it is written in.
        function test_its_card_leads_to_its_person_and_their_card() {
            const setup = make()
            setup.view = Object.assign({}, root.view, { agendas: [root.view.agendas[0], Object.assign({}, root.view.agendas[1], { card: { uid: "c 1", name: "Sam R.", key: "/cards/c1.vcf" } })] })
            compare(shownIn(card(setup, "cloud/swimming"), "agendaOwnerPage").length, 0, "yours: nowhere to go")
            closeCard(setup)
            const gone = []
            setup.goAsked.connect((address, hint) => gone.push([address, hint]))
            mouseClick(shownIn(card(setup, "cloud/sam"), "agendaOwnerPage")[0])
            tryCompare(setup.card(), "visible", false)
            mouseClick(shownIn(card(setup, "cloud/sam"), "agendaOwnerCard")[0])
            tryCompare(setup.card(), "visible", false)
            compare(gone, [["sioul:person/p-sam", ""], ["sioul:contact/c%201", "/cards/c1.vcf"]])
        }

        // One row per agenda, no fold: its name, account, whose, what for, when it reaches you, what
        // you may do, busy time, who sees it and when it was synced, a table on a computer, a block
        // on a phone; nothing drawn past the page's edge.
        function test_every_property_at_a_glance(data) {
            root.width = data.width
            const setup = make()
            compare(setup.wide, data.wide)
            compare(root.named(setup, "agendaHeadings")[0].visible, data.wide, "the columns' headings over the table alone")
            const swimming = line(setup, 0)
            compare(root.named(swimming, "agendaLineLabel")[0].text, "Swimming")
            compare(root.named(swimming, "agendaAccount")[0].text, "cloud.example.org")
            compare(root.named(swimming, "agendaRowWhose")[0].current, "", "what its server says until you choose")
            compare(root.named(swimming, "agendaRowWhose")[0].text, "agenda-whose-short-yours", "its few words; the full ones in its menu")
            compare(root.named(swimming, "agendaRowFor")[0].text, "agenda-area-short-admin + agenda-area-short-leisure")
            compare(root.named(swimming, "agendaRowAccess")[0].text, "agenda-access-short-write")
            compare(root.named(line(setup, 1), "agendaRowWhose")[0].text, "Sam")
            verify(root.named(swimming, "agendaRowReaches")[0].visible && root.named(swimming, "agendaRowAccess")[0].visible)
            verify(root.named(swimming, "agendaBusy")[0].checked)
            compare(root.named(swimming, "agendaRowSynced")[0].text, "Synced at 09:12")
            compare(root.named(line(setup, 2), "agendaRowShared")[0].text, "agenda-shared-here", "this computer's: your devices alone")
            compare(shownIn(setup, "agendaOpen").length, data.wide ? 4 : 0)
            compare(shownIn(setup, "agendaOpenNarrow").length, data.wide ? 0 : 4)
            compare(root.wider(setup).length, 0, "nothing wider than the page")
            // Changed in place: whose, what for, when it reaches you, what you may do.
            root.named(swimming, "agendaRowWhose")[0].choose(1)
            compare(JSON.stringify(mock.calls[mock.calls.length - 1]), JSON.stringify(["owner", "cloud/swimming", "sioul:person/p-noe"]))
            root.named(swimming, "agendaRowAccess")[0].choose(1)
            compare(JSON.stringify(mock.calls[mock.calls.length - 1]), JSON.stringify(["field", "cloud/swimming", "access", "read"]))
            root.named(swimming, "agendaRowFor")[0].choose(0)
            compare(JSON.stringify(mock.calls[mock.calls.length - 1]), JSON.stringify(["field", "cloud/swimming", "area", "work+admin+leisure"]))
        }

        function test_no_value_is_cut_data() {
            return [{ tag: "1600", width: 1600 }, { tag: "1280", width: 1280 }, { tag: "1020", width: 1020 }, { tag: "800", width: 800 }]
        }

        // Each value whole at a computer's widths (the coordinator's notes of 26 November 2026): each
        // column as wide as its widest value; narrower than the table, it scrolls sideways, never cuts.
        function test_no_value_is_cut(data) {
            root.width = data.width
            const setup = make()
            mock.agendaShared("cloud/swimming", JSON.stringify({ line: "Sam can read it.", sharer: "nextcloud", people: [{ id: "u/sam", name: "Sam", access: "read", group: false }], link: "https://x.example/l", links: true, note: "", said: "", problem: "" }))
            test.waitForRendering(setup)
            verify(setup.wide)
            const table = root.named(setup, "agendaTable")[0]
            compare(table.contentWidth, Math.max(table.width, setup.needed))
            compare(root.named(setup, "agendaTableScroll")[0].visible, setup.needed > table.width + 1, "a scroll bar only when the table is wider than the page")
            const cut = root.all(table, c => c.visible && c.truncated === true)
            compare(cut.map(c => c.text).join(" | "), "", "no value cut")
        }

        // Review 40 R40-4: a phone lays one block per agenda even when its page was given a
        // computer's width (a part too wide for it widened the page): never the table there.
        function test_a_phone_never_lays_the_table() {
            const was = testTheme.compact
            testTheme.compact = true
            try {
                root.width = 900
                const setup = make()
                verify(!setup.wide, "one block per agenda on a phone")
                testTheme.compact = false
                verify(setup.wide, "the table on a computer as wide")
            } finally {
                testTheme.compact = was
            }
        }

        // "Counts as busy time": its one switch, turned on its row and sent; another person's
        // off until you turn it; a calendar of busy blocks has none.
        function test_counts_as_busy_time_is_turned_on_its_row() {
            root.width = 1344
            const setup = make()
            const swimming = root.named(line(setup, 0), "agendaBusy")[0]
            verify(swimming.visible && swimming.enabled && swimming.checked)
            swimming.toggle()
            swimming.toggled()
            compare(JSON.stringify(mock.calls[mock.calls.length - 1]), JSON.stringify(["busy", "cloud/swimming", false]))
            verify(swimming.checked, "the row says what Sioul answers, read again")
            const sams = root.named(line(setup, 1), "agendaBusy")[0]
            verify(sams.visible && sams.enabled && !sams.checked, "another person's: not yours unless you say so")
            verify(!root.named(line(setup, 3), "agendaBusy")[0].visible, "a calendar of busy blocks: none")
            compare(root.named(line(setup, 3), "agendaBusyLine")[0].text, "agenda-busy-short-mirror", "never an empty cell")
            // Its server not told yet: said under the switch.
            setup.view = Object.assign({}, root.view, { agendas: [Object.assign({}, root.view.agendas[0], { busy_time: { counts: false, from: "word", server: true, pending: true, changeable: true, short: "agenda-busy-short-pending", line: "agenda-busy-pending" } })] })
            test.waitForRendering(setup)
            verify(root.named(line(setup, 0), "agendaBusy")[0].visible, "still turned")
            compare(root.named(line(setup, 0), "agendaBusyLine")[0].text, "agenda-busy-short-pending", "said in its cell in the table")
            root.width = 412
            test.waitForRendering(setup)
            const pending = root.named(line(setup, 0), "agendaBusyLine")[0]
            verify(pending.visible, "and under it in a block")
            compare(pending.text, "agenda-busy-pending")
        }

        // Nothing asked of a server before the page shows; then who sees each agenda on a server,
        // its last answer here shown meanwhile, a quiet mark while it is asked; never this computer's.
        function test_who_sees_it_comes_into_its_row() {
            root.width = 1344
            const answered = { line: "Sam can read it.", sharer: "nextcloud", people: [{ id: "principal:principals/users/sam", name: "Sam", access: "read", group: false }], link: null, links: true, note: "", said: "", problem: "" }
            const setup = test.createTemporaryObject(setupComponent, root)
            compare(mock.asked, [], "nothing asked as it is made")
            tryCompare(mock, "asked", ["cloud/swimming", "cloud/sam"])
            const swimming = line(setup, 0)
            compare(root.named(swimming, "agendaRowShared")[0].text, "", "nothing known yet")
            verify(root.named(swimming, "agendaRowReading")[0].visible, "a quiet mark while asked")
            mock.agendaShared("cloud/swimming", JSON.stringify(answered))
            compare(root.named(swimming, "agendaRowShared")[0].text, "Sam", "its names, the sentence as its tooltip")
            compare(root.named(swimming, "agendaRowShared")[0].ToolTip.text, "Sam can read it.")
            mock.agendaShared("cloud/swimming", JSON.stringify(Object.assign({}, answered, { people: [], link: "https://cloud.example.org/link" })))
            compare(root.named(swimming, "agendaRowShared")[0].text, "agenda-shared-link-alone")
            mock.agendaShared("cloud/swimming", JSON.stringify(Object.assign({}, answered, { people: [] })))
            compare(root.named(swimming, "agendaRowShared")[0].text, "agenda-shared-only-you")
            mock.agendaShared("cloud/swimming", JSON.stringify(answered))
            verify(!root.named(swimming, "agendaRowReading")[0].visible)
            // Opened again: its last answer on this device at once, asked anew all the same.
            mock.asked = []
            mock.sharedWith = answered
            const again = make()
            compare(root.named(line(again, 0), "agendaRowShared")[0].text, "Sam")
            tryCompare(mock, "asked", ["cloud/swimming", "cloud/sam"])
            verify(root.named(line(again, 0), "agendaRowReading")[0].visible)
        }

        // Yours, on its server: recoloured on its row; its card renames, removes after the
        // sentence, shares with a person or a group, and stops.
        function test_an_agenda_of_yours_on_its_server() {
            const setup = make()
            tryCompare(mock, "asked", ["cloud/swimming", "cloud/sam"])
            mouseClick(root.named(line(setup, 0), "agendaRowColour")[0])
            tryVerify(() => colours().length === 8, 1000, "its colour, chosen in place among eight")
            mouseClick(colours()[2])
            compare(JSON.stringify(mock.calls[0]), JSON.stringify(["colour", "cloud/swimming", "#7a5c99"]))
            tryVerify(() => colours().length === 0, 1000, "the colours close once one is chosen")

            const swimming = card(setup, "cloud/swimming")
            compare(shownIn(swimming, "agendaSharingLine")[0].text, "agenda-sharing-reading")
            compare(shownIn(swimming, "agendaColour").length, 0, "the colour is its row's alone")
            const rename = shownIn(swimming, "agendaRename")[0]
            rename.text = "Swimming club"
            rename.editingFinished()
            compare(JSON.stringify(mock.calls[1]), JSON.stringify(["rename", "cloud/swimming", "Swimming club"]))

            // Remove… opens its own card, the agenda's closed: what it holds, its events moved
            // first into another agenda (the first offered), nothing removed before its button.
            const remove = shownIn(swimming, "agendaRemove")[0]
            compare(remove.text, "agenda-remove")
            mouseClick(remove)
            tryCompare(setup.card(), "visible", false)
            const removal = setup.removalOpen()
            tryCompare(removal, "opened", true)
            compare(JSON.stringify(mock.calls[2]), JSON.stringify(["removal", "cloud/swimming"]))
            compare(shownIn(removal.contentItem, "removalSentence")[0].text, "“Swimming” holds 42 events.")
            verify(shownIn(removal.contentItem, "removalMove")[0].checked, "moved first unless said")
            compare(mock.calls.length, 3, "nothing removed yet")
            const main = root.named(removal.footer, "dialogMain")[0]
            compare(main.text, "agenda-remove-move-confirm")
            test.waitForRendering(removal.contentItem)
            mouseClick(main)
            compare(JSON.stringify(mock.calls[3]), JSON.stringify(["remove", "cloud/swimming", "move:local/notes"]))
            tryCompare(removal, "visible", false)

            // Its server answers: who sees it, and what may be done.
            setup.openCard("cloud/swimming")
            mock.agendaShared("cloud/swimming", JSON.stringify({ line: "Sam can read it.", sharer: "nextcloud", people: [{ id: "principal:principals/users/sam", name: "Sam", access: "read", group: false }], link: null, links: true, note: "People and groups of this Nextcloud alone.", said: "", problem: "" }))
            compare(shownIn(swimming, "agendaSharingLine")[0].text, "Sam can read it.")
            const group = shownIn(swimming, "agendaShareGroup")[0]
            verify(group !== undefined, "a group of the same Nextcloud")
            const field = shownIn(swimming, "agendaShareWith")[0]
            field.text = "family"
            group.checked = true
            mouseClick(shownIn(swimming, "agendaShare")[0])
            compare(JSON.stringify(mock.calls[4]), JSON.stringify(["share", "cloud/swimming", "group:family", "read"]))
            compare(field.text, "", "the field emptied for the next one")
            test.waitForRendering(swimming)
            mouseClick(shownIn(swimming, "agendaUnshare")[0])
            compare(JSON.stringify(mock.calls[5]), JSON.stringify(["unshare", "cloud/swimming", "principal:principals/users/sam"]))
            const link = shownIn(swimming, "agendaLink")[0]
            verify(link !== undefined && !link.checked, "the link off until asked")
            closeCard(setup)
        }

        // An agenda that takes tasks too: its tasks kept out of the plan from its card (review R7,
        // decision 25); unticked it writes `plan = "no"`, ticked again it takes the word back;
        // never for events alone.
        function test_an_agenda_s_tasks_are_kept_out_of_the_plan_from_its_card() {
            const setup = make()
            const home = kept => Object.assign({}, root.view, { agendas: [Object.assign({}, root.row, { id: "local/home", name: "Home", events: true, tasks: true, in_plan: !kept })] })
            setup.view = home(false)
            const box = shownIn(card(setup, "local/home"), "agendaInPlan")
            compare(box.length, 1, "takes tasks too: its switch")
            verify(box[0].checked, "in the plan unless said")
            mouseClick(box[0])
            compare(mock.calls.filter(c => c[0] === "field"), [["field", "local/home", "plan", "no"]])
            setup.view = home(true)
            const out = shownIn(card(setup, "local/home"), "agendaInPlan")[0]
            verify(!out.checked, "kept out: unticked")
            mock.calls = []
            mouseClick(out)
            compare(mock.calls.filter(c => c[0] === "field"), [["field", "local/home", "plan", ""]])
            setup.view = root.view
            compare(shownIn(card(setup, "cloud/swimming"), "agendaInPlan").length, 0, "events alone: no such switch")
            closeCard(setup)
        }

        // An agenda left out of What comes from its card: unticked it writes `what_comes = "no"`,
        // ticked again it takes the word back.
        function test_an_agenda_is_left_out_of_what_comes_from_its_card() {
            const setup = make()
            const home = shown => Object.assign({}, root.view, { agendas: [Object.assign({}, root.row, { id: "local/home", name: "Home", events: true, tasks: false, in_what_comes: shown })] })
            setup.view = home(true)
            const box = shownIn(card(setup, "local/home"), "agendaInWhatComes")
            compare(box.length, 1)
            verify(box[0].checked, "in it unless said")
            mock.calls = []
            box[0].click()
            compare(mock.calls.filter(c => c[0] === "field"), [["field", "local/home", "what_comes", "no"]])
            setup.view = home(false)
            const out = shownIn(card(setup, "local/home"), "agendaInWhatComes")[0]
            verify(!out.checked, "left out: unticked")
            mock.calls = []
            out.click()
            compare(mock.calls.filter(c => c[0] === "field"), [["field", "local/home", "what_comes", ""]])
            closeCard(setup)
        }

        // An agenda that names the people you care for: ticked it writes `care = "yes"`, unticked it
        // takes the word back; never offered for a list of tasks alone.
        function test_an_agenda_names_the_people_cared_for_from_its_card() {
            const setup = make()
            const home = care => Object.assign({}, root.view, { agendas: [Object.assign({}, root.row, { id: "local/home", name: "Home", events: true, tasks: false, care: care })] })
            setup.view = home(false)
            const box = shownIn(card(setup, "local/home"), "agendaCare")
            compare(box.length, 1)
            verify(!box[0].checked, "not unless said")
            mock.calls = []
            box[0].click()
            compare(mock.calls.filter(c => c[0] === "field"), [["field", "local/home", "care", "yes"]])
            setup.view = home(true)
            const on = shownIn(card(setup, "local/home"), "agendaCare")[0]
            verify(on.checked, "said: ticked")
            mock.calls = []
            on.click()
            compare(mock.calls.filter(c => c[0] === "field"), [["field", "local/home", "care", ""]])
            closeCard(setup)
        }

        // Someone else's: nothing to change, "Stop showing…" asked the same
        // way; its sharing read but not changed. This computer's: no server asked.
        function test_someone_elses_and_this_computers() {
            const setup = make()
            tryCompare(mock, "asked", ["cloud/swimming", "cloud/sam"])
            mouseClick(root.named(line(setup, 1), "agendaRowColour")[0])
            wait(50)
            compare(colours().length, 0, "not yours to recolour")
            const sams = card(setup, "cloud/sam")
            compare(shownIn(sams, "agendaRename").length, 0, "not yours to rename")
            const leave = shownIn(sams, "agendaRemove")[0]
            compare(leave.text, "agenda-stop-showing")
            mock.agendaShared("cloud/sam", JSON.stringify({ line: "Sam can change it.", sharer: "nextcloud", people: [{ id: "principal:principals/users/sam", name: "Sam", access: "write", group: false }], link: null, links: true, note: "", said: "", problem: "" }))
            compare(shownIn(sams, "agendaSharingLine")[0].text, "Sam can change it.")
            compare(shownIn(sams, "agendaShareWith").length, 0, "its sharing is its owner's")
            compare(shownIn(sams, "agendaUnshare").length, 0)
            mouseClick(leave)
            const removal = setup.removalOpen()
            tryCompare(removal, "opened", true)
            compare(root.named(removal.footer, "dialogMain")[0].text, "agenda-leave-confirm")
            verify(shownIn(removal.contentItem, "removalMove").length === 0, "someone else's: nothing to move")
            removal.close()
            tryCompare(removal, "visible", false)

            const here = card(setup, "local/notes")
            compare(mock.asked, ["cloud/swimming", "cloud/sam"], "an agenda on this computer asks no server")
            compare(shownIn(here, "agendaSharingLine").length, 0)
            closeCard(setup)
        }

        // A new agenda is made by the forms' thread (`agendaAct("new")`), never the window's: the
        // form stays until its answer; a second Make while it is asked sends nothing; refused, said
        // in the form; the answer of a form opened again since says its problem in the status line
        // only (implementer 81).
        function test_a_new_agenda_waits_for_its_answer_once() {
            mock.holdActs = true
            const setup = make()
            mouseClick(root.named(setup, "agendaNew")[0])
            wait(30)
            root.named(setup, "agendaNewName")[0].text = "Swimming"
            const button = root.named(setup, "agendaNewMake")[0]
            mouseClick(button)
            mouseClick(button)
            compare(mock.calls.filter(c => c[0] === "new").length, 1, "one agenda while it is asked")
            verify(setup.making, "the form stays until the answer")
            mock.thingWritten(mock.actTokens[0], JSON.stringify({ kind: "agenda", act: "new", place: "", problem: "agenda-new-no-account" }))
            verify(setup.making, "refused: the form stays")
            compare(root.all(setup, c => c.visible && c.text === "agenda-new-no-account").length, 1, "its refusal said in the form")
            mouseClick(button)
            compare(mock.calls.filter(c => c[0] === "new").length, 2, "asked again once answered")
            mock.thingWritten(mock.actTokens[1], JSON.stringify({ kind: "agenda", act: "new", place: "google/abc", problem: "" }))
            tryVerify(() => !setup.making, 2000, "made: the form closes")
        }

        // The owner chosen when Make was pressed goes with the agenda asked, never one chosen after,
        // and still when the form was opened again before the answer (review 81 R81-1).
        function test_a_new_agenda_keeps_the_owner_chosen_at_make() {
            mock.holdActs = true
            const setup = make()
            mouseClick(root.named(setup, "agendaNew")[0])
            const form = root.all(setup, c => c instanceof NewAgendaForm)[0]
            wait(30)
            root.named(form, "agendaWhose")[0].activated(1)
            compare(form.owner, "sioul:person/p-noe")
            root.named(form, "agendaNewName")[0].text = "School"
            mouseClick(root.named(setup, "agendaNewMake")[0])
            compare(mock.calls.length, 1)
            compare(mock.calls[0][1].owner, "sioul:person/p-noe", "sent with it, written as it is made")
            // While it is asked, Cancel cancels nothing: it waits, as Make does (review 81 R81-N3).
            verify(!root.named(setup, "agendaNewKeep")[0].enabled && !root.named(setup, "agendaNewMake")[0].enabled, "Cancel and Make wait for the answer")
            // Opened again all the same: afresh, and its problem said in the status line.
            form.begin("", "")
            compare(form.owner, "me", "the form opened afresh")
            mock.thingWritten(mock.actTokens[0], JSON.stringify({ kind: "agenda", act: "new", place: "", problem: "agenda-gone" }))
            compare(mock.status, "agenda-gone")
            compare(form.problem, "")
            verify(setup.making, "the form as it is now stays")
        }

        // A contact's: named before it can be made, sent as typed.
        function test_a_new_agenda_may_be_a_contact_s() {
            const setup = make()
            setup.askNew("contact", "")
            const form = root.all(setup, c => c instanceof NewAgendaForm)[0]
            root.named(form, "agendaNewName")[0].text = "Shifts"
            const button = root.named(setup, "agendaNewMake")[0]
            verify(!button.enabled, "a contact not named yet")
            root.named(form, "agendaOwnerContact")[0].text = "Sam <sam@example.org>"
            verify(button.enabled)
            test.waitForRendering(setup)
            mouseClick(button)
            compare(mock.calls[0][1].owner, "Sam <sam@example.org>")
        }

        // "New agenda…": its owner sent with it; on Google, events only.
        function test_a_new_agenda_arrives_with_its_owner() {
            const setup = make()
            mouseClick(root.named(setup, "agendaNew")[0])
            wait(30)
            const account = root.named(setup, "agendaNewAccount")[0]
            account.currentIndex = 1
            root.named(setup, "agendaNewName")[0].text = "Swimming"
            compare(root.all(setup, c => c instanceof CheckBox && String(c.text).startsWith("area-") && c.visible).map(c => c.text + (c.checked ? "*" : "")).join(" "), testTheme.areaIds.map(id => "area-" + id + (id === "work" ? "" : "*")).join(" "), "every area, and no other")
            const tasks = root.all(setup, c => c.text === "agenda-new-tasks")[0]
            verify(!tasks.enabled, "a Google calendar holds events")
            const reaches = root.named(setup, "agendaNewReaches")[0]
            reaches.currentIndex = 1
            mouseClick(root.named(setup, "agendaNewMake")[0])
            tryVerify(() => !setup.making, 2000, "the form closed once made, on the forms' thread's answer")
            const made = mock.calls[0]
            compare(made[0], "new")
            compare(JSON.stringify([made[1].account, made[1].name, made[1].events, made[1].tasks, made[1].owner, made[1].area, made[1].reaches]), JSON.stringify(["google", "Swimming", true, false, "me", "admin+household+leisure", "outside-work"]))
            verify(!setup.making, "the form closed once made")
        }

        // Where an item lies among the overlay's children: what is drawn later is drawn above.
        function drawnAt(item) {
            const children = root.Overlay.overlay.children
            for (let i = 0; i < children.length; i++) {
                if (children[i] === item)
                    return i
            }
            return -1
        }

        // A person made on the new person's card: the token its card begins with the ask
        // (`fill.asker`), as ThingCard.qml's `makeNow` makes it.
        function madeAs(popup, id, problem) {
            mock.thingMade(popup.fill.asker + "-new-person-1-2", JSON.stringify({ kind: "person", id: id, problem: problem || "" }))
        }

        // Its second agenda made a child's.
        function childs(setup) {
            setup.view = Object.assign({}, root.view, { agendas: root.view.agendas.map((a, i) => i === 1 ? Object.assign({}, a, { whose: "child", person: "Noé", person_id: "p-noe", owner: "sioul:person/p-noe" }) : a) })
        }

        // « New person… » on an agenda's card, a modal dialog over Agenda ⚙'s panel: the new
        // person's card opens over that dialog, never in the window's card host under it (review
        // 62 R62-6); a person refused is said on it; the person made with its token is chosen
        // for that agenda and the card closes, the agenda's card staying; another token's person
        // chooses nothing.
        function test_a_new_person_s_card_opens_over_the_agenda_s_card() {
            const setup = make()
            childs(setup)
            const chooser = root.named(card(setup, "cloud/sam"), "agendaParent")[0]
            verify(chooser.visible, "a child's agenda names their other parent")
            compare(setup.personCard(), null, "made at its first use")
            chooser.activated(chooser.entries.length - 1)
            const popup = setup.personCard()
            verify(popup !== null)
            tryCompare(popup, "opened", true)
            verify(popup.modal)
            compare(popup.card.kind, "person")
            verify(popup.card.making, "a new person's card")
            compare(popup.fill.relation, "other-parent")
            verify(popup.fill.asker.startsWith("agenda-person-"))
            const dialog = setup.card()
            verify(dialog.opened, "the agenda's card stays open under it")
            verify(drawnAt(popup.contentItem.parent) > drawnAt(dialog.contentItem.parent), "drawn over the agenda's card")
            // Another asker's person: nothing chosen, the card stays.
            mock.thingMade("agenda-person-0-new-person-1-2", JSON.stringify({ kind: "person", id: "p-other", problem: "" }))
            compare(mock.calls.filter(c => c[0] === "person").length, 0)
            verify(popup.visible)
            // Refused (a name taken): said on the card, which stays.
            madeAs(popup, "", "person-name-taken")
            const problem = root.named(popup.contentItem, "newPersonProblem")[0]
            verify(problem.visible)
            compare(problem.text, "person-name-taken")
            verify(popup.visible)
            madeAs(popup, "p-new")
            compare(JSON.stringify(mock.calls.filter(c => c[0] === "person")), JSON.stringify([["person", "cloud/sam", "parent_person", "p-new"]]))
            tryCompare(popup, "visible", false)
            verify(dialog.visible, "back to the agenda's card")
            madeAs(popup, "p-again")
            compare(mock.calls.filter(c => c[0] === "person").length, 1, "taken once")
            closeCard(setup)
        }

        // On a phone the new person's card stays inside the window, its ✕ too: SafePopup's
        // margins taken from its size, never past the right or bottom edge (review 64 R64-3).
        function test_a_new_person_s_card_fits_a_phone() {
            const setup = make()
            childs(setup)
            const chooser = root.named(card(setup, "cloud/sam"), "agendaParent")[0]
            chooser.activated(chooser.entries.length - 1)
            const popup = setup.personCard()
            tryCompare(popup, "opened", true)
            popup.window = { compact: true }
            const room = root.Overlay.overlay
            compare(room.width, 412)
            waitForRendering(popup.contentItem)
            const at = popup.contentItem.mapToItem(room, 0, 0)
            verify(at.x >= 0 && at.y >= 0, "at " + at.x + ", " + at.y)
            verify(at.x + popup.width <= room.width, "right edge " + (at.x + popup.width) + " in " + room.width)
            verify(at.y + popup.height <= room.height, "bottom edge " + (at.y + popup.height) + " in " + room.height)
            const close = root.named(popup.contentItem, "cardClose").filter(c => c.visible)
            verify(close.length > 0, "its ✕")
            for (const c of close) {
                const p = c.mapToItem(room, 0, 0)
                verify(p.x >= 0 && p.x + c.width <= room.width, "✕ at " + p.x + " + " + c.width)
            }
            popup.close()
            tryCompare(popup, "visible", false)
            closeCard(setup)
        }

        // « New person… » in « New agenda… » (inline in Agenda ⚙'s panel): the new person's card
        // opens over the panel; the person made with its token is the form's, made with it;
        // another token's sets nothing (review 62 R62-6).
        function test_a_new_agenda_s_new_person_opens_over_the_panel() {
            const setup = make()
            mouseClick(root.named(setup, "agendaNew")[0])
            const form = root.all(setup, c => c instanceof NewAgendaForm)[0]
            verify(form.visible)
            const whose = root.named(form, "agendaWhose")[0]
            whose.activated(whose.model.indexOf("agenda-owner-new-person"))
            compare(form.owner, "me", "yours until that person is made")
            const popup = form.personCard()
            verify(popup !== null, "its own card, over whatever shows the form")
            tryCompare(popup, "opened", true)
            compare(popup.card.kind, "person")
            mock.thingMade("someone-else-new-person-1-2", JSON.stringify({ kind: "person", id: "p-other", problem: "" }))
            compare(form.owner, "me", "another's person: nothing")
            madeAs(popup, "p-noe")
            compare(form.owner, "sioul:person/p-noe")
            tryCompare(popup, "visible", false)
            root.named(form, "agendaNewName")[0].text = "School"
            mouseClick(root.named(setup, "agendaNewMake")[0])
            compare(mock.calls[0][1].owner, "sioul:person/p-noe")
        }

        // A read-only link turned on: the link itself, selectable, and Copy,
        // which says "Copied." once the clipboard holds it; one the clipboard
        // refused is selected, to copy by hand (5 November 2026).
        function test_an_agenda_s_link_shown_and_copied() {
            const setup = make()
            const swimming = card(setup, "cloud/swimming")
            const link = "https://cloud.example.org/remote.php/dav/public-calendars/AbC123?export"
            mock.agendaShared("cloud/swimming", JSON.stringify({ line: "agenda-sharing-link", sharer: "nextcloud", people: [], link: link, links: true, note: "", said: "", problem: "" }))
            const shown = shownIn(swimming, "agendaLinkLine")[0]
            verify(shown !== undefined, "the link under its switch")
            const field = root.named(shown, "linkField")[0]
            compare(field.text, link)
            verify(field.readOnly && field.selectByMouse, "read only, and it selects")
            const copy = root.named(shown, "linkCopy")[0]
            compare(copy.text, "ui-copy")
            mouseClick(copy)
            compare(mock.copied, [link])
            compare(copy.text, "ui-copied", "said once it is on the clipboard")
            tryCompare(copy, "text", "ui-copy", 3000)
            mock.clipboard = false
            mouseClick(copy)
            compare(copy.text, "ui-copy", "nothing said when the clipboard refused it")
            compare(field.selectedText, link, "selected, to copy by hand")
            closeCard(setup)
        }

        // A calendar of busy blocks Sioul keeps: said kept for its availability, nothing of its
        // own to choose; its card opens Your availability, and it asks no server who sees it.
        function test_a_mirror_says_what_it_is_kept_for_and_opens_your_availability() {
            const setup = make()
            const mirror = line(setup, 3)
            compare(root.named(mirror, "agendaKeptFor")[0].text, "agenda-mirror-kept-for:For Sam")
            verify(!root.named(mirror, "agendaRowWhose")[0].visible, "no role to choose")
            let asked = 0
            setup.availabilityAsked.connect(() => asked++)
            const kept = card(setup, "cloud/busy-sam")
            mouseClick(shownIn(kept, "agendaMirrorOpen")[0])
            compare(asked, 1)
            tryCompare(setup.card(), "visible", false, 1000, "Your availability shown: the card closes")
            compare(root.named(kept, "agendaWhose").filter(c => c.visible).length, 0, "no role to choose in its card either")
            tryCompare(mock, "asked", ["cloud/swimming", "cloud/sam"])
        }

        // An agenda or a person changed elsewhere (its role's person made, a
        // sync): read again at once; the same answer rebuilds nothing.
        function test_a_change_elsewhere_is_read_at_once() {
            const setup = make()
            const before = mock.setupReads
            const first = line(setup, 0)
            mock.personsChanged()
            compare(mock.setupReads, before + 1, "read again")
            compare(line(setup, 0), first, "the same answer: the same rows")
            mock.agendasChanged()
            compare(mock.setupReads, before + 2)
            mock.firstPerson = "Léa"
            mock.personsChanged()
            verify(line(setup, 0) !== first, "a new answer: shown")
        }
    }
}
