// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The household at the head of the Contacts page (Household.qml) and a
// person's page (PersonPage.qml: their side card, ThingCard.qml, with what it
// gathers beneath, PersonBlock.qml; card-unity step 13d) at a phone's width,
// 412 points, on a stand-in for Sioul: you first, a child, a parent helped,
// the child's other parent after a gap, "Add a person"; nothing past the
// screen's edge, the chips wrapping; a child's page with their fields, papers
// and card, what agents reach said in words; your own page without a
// relation, a switch or cards, never removed. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import "../../qml"
import "cardcheck.js" as CardCheck

Item {
    id: root

    width: 412
    height: 891

    property var cards: []
    function openCard(ref) {
        root.cards.push(ref)
    }
    // What the side card's frame reads of the window (CardFrame.qml), and the doors it opens.
    property bool compact: true
    property var opened: []
    function openThing(item, fromCard) {
        root.opened.push(item)
    }
    function openPerson(id) {
        root.opened.push({ kind: "person-page", id: id })
    }
    function linkFrom(source) {
    }
    function openChain(source) {
    }
    // The window's doors a person's page uses for what reaches you (main.qml).
    property var doors: []
    function showParameters(key) {
        root.doors.push("settings:" + key)
    }
    function openPersonSheet(key, addresses) {
        root.doors.push("sheet:" + key)
    }

    Theme {
        id: testTheme
    }

    // PDF forms and signatures (main.qml's PdfForms): a scan made a signature, or a picture with no ink,
    // answered later by its ticket, as PdfForms reads it off the window's thread.
    property var pdfForms: formsStandIn
    QtObject {
        id: formsStandIn

        signal answered(int ticket, string answer)
        property int next: 0
        function signatureFromFile(url) {
            formsStandIn.next += 1
            const ticket = formsStandIn.next
            const answer = url.indexOf("blank") >= 0 ? JSON.stringify({ error: "signature-no-ink" }) : JSON.stringify({ signature: "data:image/png;base64,iVBORw0KGgo=", width: 120, height: 40 })
            Qt.callLater(() => formsStandIn.answered(ticket, answer))
            return ticket
        }
        function signatureFromDrawing(picture) {
            return JSON.stringify({ signature: picture, width: 120, height: 40 })
        }
    }

    QtObject {
        id: mock

        signal personsChanged
        signal agendasChanged
        signal answered(string key, string answer)
        signal thingWritten(string token, string answer)
        signal thingMade(string token, string answer)
        signal papersChanged
        signal lettersChanged
        signal moneyChanged
        signal sitesChanged
        signal linksChanged

        property var agents: []
        property var health: []
        property bool leaOpen: false
        property bool leaHealth: false
        property var opened: []
        // The settings a page's words lead to (`reminderOpened("settings:…")`).
        property var settingsAsked: []
        // A person made elsewhere (an agenda's role, another device), when a test says so.
        property bool noe: false
        // The hand-over line, until said.
        property string handover: "From 16, Léa can have a carte Vitale and a reimbursement account in Léa’s own name."
        property int pageReads: 0

        // The household as `ask("household")` answers it: at once what was last made, and said
        // again a moment later, as asked.rs says an answer that changed. The synchronous reader is
        // counted, never to be called (review 62 R62-7).
        property int householdReadOnTheWindowsThread: 0
        function household() {
            mock.householdReadOnTheWindowsThread += 1
            return mock.householdNow()
        }
        // Made up: no real person.
        function householdNow() {
            return JSON.stringify({
                persons: [
                    { id: "me", name: "persons-you", relation: "me", line: "" },
                    { id: "p-lea", name: "Léa", relation: "child", line: "Child · 12 · lives with you" },
                    { id: "p-odile", name: "Odile Grandmother-of-the-household", relation: "parent", line: "Parent" },
                    { id: "p-robin", name: "Robin", relation: "partner", line: "Partner" }
                ].concat(mock.noe ? [{ id: "p-noe", name: "Noé", relation: "child", line: "Child" }] : []),
                others: [{ id: "p-sam", name: "Sam", relation: "other-parent", line: "Léa’s other parent" }],
                relations: [{ id: "child", label: "Child" }, { id: "", label: "In your household" }]
            })
        }
        function personPage(id) {
            mock.pageReads++
            if (id === "me")
                return JSON.stringify({ id: "me", me: true, name: "persons-you", full_name: "", relation: "me", line: "", born: "", lives_with: false, agents: true, holds_papers: true, of: [], papers: [], cards: [], agendas: [], letters: [] })
            return JSON.stringify({
                id: "p-lea", me: false, name: "Léa", full_name: "Léa Martin", relation: "child",
                line: "Child · 12 · lives with you", born: "2014-05-12", lives_with: true, agents: mock.leaOpen, agents_health: mock.leaHealth, holds_papers: true, of: [],
                papers: [{ id: "lea-id", title: "Identity card with a long name to wrap on a phone", kind_label: "Identity card", line: "valid until Monday 3 May 2027", standing: "valid", persons: ["p-lea"] },
                         { id: "lea-school", title: "School insurance", kind_label: "Insurance", line: "valid until Wednesday 30 June 2027: time to renew it", standing: "renew", persons: ["p-lea"] }],
                cards: [{ uid: "c-lea", key: "/stand-in/lea.vcf", name: "Léa Martin", detail: "lea@example.org" }],
                // One of your people (persons::page's `reaches`): a line and its door.
                reaches: { line: "Léa is one of your people.", door: "What reaches you from your people", untied: "" },
                sheet_label: "How they reach you",
                agendas: [{ id: "home/lea-school", name: "Léa, school and activities", child: true, whose: "" }],
                letters: [{ id: "l-1", sender: "Collège de l’Exemple", kind_label: "A request for documents", received: "Monday 2 November" }],
                handover: mock.handover, handover_age: mock.handover === "" ? 0 : 16,
                can_end: false, partner: false, ended: "",
                same_as: [{ id: "p-lea-m", name: "Léa M." }],
                details: { phones: [{ id: "ph1", label: "mobile", said: "Mobile", value: "+33 6 00 00 00 02" }], emails: [{ id: "em1", label: "personal", said: "Personal", value: "lea@example.org" }],
                           places: [{ id: "pl1", label: "school", said: "School", value: "Collège de l’Exemple\n3 rue de l’École\n75011 Paris" }] }
            })
        }
        function whoDoesWhat(from, child, mine) {
            mock.week = child
            return JSON.stringify({ days: [], children: [], week: "", from: "", previous: "", next: "" })
        }
        property string week: ""
        function papers() {
            return JSON.stringify({ store: true, problem: "", kinds: [], families: [], choices: [], chips: [] })
        }
        property var handed: []
        // A person's acts (`personAct`), made later as the forms' thread makes them, each told
        // by its token: what was asked, and what each answer says went wrong.
        property var acts: []
        property string actProblem: ""
        // The acts whose answer a test gives itself.
        property var holdActs: []
        function personAct(token, act, json) {
            const args = JSON.parse(json)
            mock.acts = mock.acts.concat([{ token: token, act: act, args: args }])
            if (act === "handover")
                mock.handed.push(args.id + "@" + args.age)
            if (act === "remove")
                mock.removed.push(args.id + ":" + args.to_me)
            if (act === "undo-remove")
                mock.undone.push(args.undo)
            if (mock.holdActs.indexOf(act) >= 0)
                return
            const problem = mock.actProblem
            // « Remove… »'s answer gives its line and its Undo's token beside (`persons::act_off`).
            const more = act === "remove" && problem === "" ? { line: "person-removed-to-me", undo: "1790000000000" } : {}
            const answer = JSON.stringify(Object.assign({ kind: "person", id: args.id || args.keep || "", act: act, problem: problem }, more))
            // As backend.rs `person_act` tells it: the persons said changed only when the act wrote.
            Qt.callLater(() => {
                if (problem === "")
                    mock.personsChanged()
                mock.thingWritten(token, answer)
            })
        }
        // The cards offered to link (`ask("person-card-choices")`), by the words asked.
        property var cardChoices: [{ uid: "c-sam", name: "Sam Exemple", detail: "sam@example.org", of: "" }, { uid: "c-noe", name: "Noé Exemple", detail: "", of: "Robin" }]
        property var choiceAsks: []
        function reminderOpened(kind, uri, key) {
            mock.settingsAsked.push(kind)
        }
        function setPersonAgents(id, on) {
            mock.agents.push(id + "=" + on)
            return ""
        }
        function setPersonAgentsHealth(id, on) {
            mock.health.push(id + "=" + on)
            return ""
        }
        // The persons as their side card reads them (`personcard::read`), changed by the card as
        // the forms' thread would: told a moment later.
        property var records: ({
            "p-lea": { me: false, stays: false, name: "Léa", relation: "child", full_name: "Léa Martin", usual_name: "", born: "2014-05-12", lives_with: true,
                       phones: [{ id: "ph1", label: "mobile", value: "+33 6 00 00 00 02" }], emails: [{ id: "em1", label: "personal", value: "lea@example.org" }],
                       places: [{ id: "pl1", label: "school", name: "Collège de l’Exemple", lines: ["3 rue de l’École"], postcode: "75011", city: "Paris", state: "", country: "FR" }],
                       cards: "c-lea", of: [], since: "", until: "", signature: "", fixed: ["of"] },
            "me": { me: true, stays: true, name: "", relation: "", full_name: "Alix Exemplaire", usual_name: "", born: "", lives_with: false, phones: [], emails: [], places: [], cards: "", of: [], since: "", until: "", signature: "",
                    fixed: ["relation", "lives_with", "cards", "of", "since", "until"] }
        })
        property var changes: []
        // Answers to `changeThing` held until the test lets them go (`answerHeld`).
        property bool holdAnswers: false
        property var heldAnswers: []
        function answerHeld() {
            const held = mock.heldAnswers
            mock.heldAnswers = []
            held.forEach(f => f())
        }
        property var removedThings: []
        property string status: ""
        function personSheet() {
            const one = (field, place, editor, word, from, parts) => ({ field: field, place: place, editor: editor, word: word, from: from || "", only_new: false, on: editor === "flag" ? true : null, off: editor === "flag" ? false : null, parts: parts || [] })
            return { kind: "person", "new": "thing-new-person", presets: {}, blocks: [], reads: [], needs: "", spots: [
                one("name", "asked", "line", "thing-person-name"),
                one("relation", "pill", "choice", "person-relation", "person-relations"),
                one("full_name", "detail", "line", "person-full-name"),
                one("usual_name", "detail", "line", "person-usual-name"),
                one("born", "detail", "day", "person-born"),
                one("lives_with", "detail", "flag", "person-lives-with-label"),
                one("phones", "block", "lines", "contact-phones", "person-phone-labels"),
                one("emails", "block", "lines", "contact-emails", "person-email-labels"),
                one("places", "block", "places", "person-section-places", "person-place-labels", ["name", "lines", "postcode", "city", "state", "country"]),
                one("cards", "detail", "choice", "thing-person-card", "contacts"),
                one("of", "detail", "choices", "person-of", "children"),
                one("since", "detail", "day", "thing-person-since"),
                one("until", "detail", "day", "thing-person-until"),
                one("signature", "block", "signature", "person-section-signature")
            ] }
        }
        function personCard(id) {
            const r = mock.records[id]
            if (!r)
                return JSON.stringify({ kind: "person", id: id, problem: "person-gone" })
            const lines = list => (list || []).map(e => e.value).join(", ")
            const shown = { name: r.name || (r.me ? "persons-you" : ""), relation: r.relation === "child" ? "Child" : "", full_name: r.full_name, usual_name: r.usual_name, born: r.born, lives_with: r.lives_with ? "person-lives-with-label" : "",
                            phones: lines(r.phones), emails: lines(r.emails), places: (r.places || []).map(p => [p.name, p.city].join(", ")).join(" · "), cards: r.cards ? "Léa Martin" : "", of: "", since: r.since, until: r.until, signature: r.signature !== "" ? "person-section-signature" : "" }
            const options = { "person-relations": [{ value: "child", word: "Child" }, { value: "", word: "One of your people" }], "person-phone-labels": [{ value: "", word: "—" }, { value: "mobile", word: "Mobile" }], "person-email-labels": [{ value: "", word: "—" }, { value: "personal", word: "Personal" }],
                              "person-place-labels": [{ value: "", word: "—" }, { value: "school", word: "School" }], contacts: [{ value: "", word: "—" }, { value: "c-lea", word: "Léa Martin" }], children: [] }
            return JSON.stringify({ kind: "person", id: id, uri: "sioul:person/" + id, title: shown.name, sheet: mock.personSheet(), shown: shown, record: r, options: options, making: false })
        }
        // `ask` as the window's: the person's card (`things::card`), what their page gathers (`persons::page`).
        function ask(kind, json) {
            const asked = JSON.parse(json || "{}")
            if (kind === "thing-card" && asked.kind === "person")
                return mock.personCard(asked.id)
            if (kind === "person-page")
                return mock.personPage(asked.id)
            if (kind === "household") {
                Qt.callLater(() => mock.answered(kind + " " + json, mock.householdNow()))
                return mock.householdNow()
            }
            // What points at a person before « Remove… » (`persons::removal`).
            if (kind === "person-removal")
                return mock.removalOf(asked.id)
            if (kind === "person-card-choices") {
                mock.choiceAsks = mock.choiceAsks.concat([asked.query])
                return JSON.stringify(mock.cardChoices.filter(c => c.name.toLowerCase().indexOf(asked.query.toLowerCase()) >= 0))
            }
            return ""
        }
        // Said again even when unchanged: its answer comes by `answered`, a moment later.
        function askSaid(kind, json) {
            const now = mock.ask(kind, json)
            Qt.callLater(() => mock.answered(kind + " " + json, mock.ask(kind, json)))
            return now
        }
        function changeThing(token, kind, id, field, value, readAs) {
            mock.changes = mock.changes.concat([{ kind: kind, id: id, field: field, value: JSON.parse(value), read: readAs === undefined ? undefined : JSON.parse(readAs) }])
            // A person's list written whole, sent with the list as the card read it, refused when
            // the store no longer says it (`personcard::write_field`, review 72 R72-N1): said in the
            // status line as `things::change` says it, nothing written.
            const asRead = readAs === undefined ? null : JSON.parse(readAs)
            const listed = list => JSON.stringify((Array.isArray(list) ? list : []).map(e => [e.id || "", e.label || "", e.value || ""]))
            if (kind === "person" && mock.records[id] && ["phones", "emails"].indexOf(field) >= 0 && asRead !== null && listed(asRead) !== listed(mock.records[id][field])) {
                const refused = () => {
                    mock.status = "card-changed-since"
                    mock.thingWritten(token, JSON.stringify({ kind: kind, id: id, field: field, problem: "card-changed-since" }))
                }
                if (mock.holdAnswers)
                    mock.heldAnswers = mock.heldAnswers.concat([refused])
                else
                    Qt.callLater(refused)
                return
            }
            if (kind === "person" && mock.records[id]) {
                const now = Object.assign({}, mock.records)
                now[id] = Object.assign({}, now[id])
                now[id][field] = JSON.parse(value)
                mock.records = now
            }
            // Answered as the backend does (`things::change`): the field as the card reads it
            // from what was just written (`written_as_read`).
            const card = kind === "person" ? JSON.parse(mock.personCard(id) || "{}") : {}
            const answer = { kind: kind, id: id, field: field, problem: "" }
            if (card.record && card.record[field] !== undefined)
                answer.written = card.record[field]
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify(answer)))
        }
        function removeThing(token, kind, id) {
            mock.removedThings = mock.removedThings.concat([kind + ":" + id])
        }
        function related(uri) {
            return "[]"
        }
        function textWith(key, name, value) {
            return key + ": " + value
        }
        // "Remove…": what points at Léa, the removal and its Undo, recorded.
        property var removed: []
        property var undone: []
        // How many papers Léa holds, as the next answer says it.
        property int leaPapers: 2
        function removalOf(id) {
            if (id === "me")
                return "null"
            return JSON.stringify({ id: id, name: "Léa", papers: mock.leaPapers, letters: 1, budgets: 1, sites: 0, agendas: 1, cards: 1, links: 3, health: false })
        }
        // The old synchronous reader: counted, never to be called (review 63 R63-10).
        property int removalReadOnTheWindowsThread: 0
        function personRemoval(id) {
            mock.removalReadOnTheWindowsThread += 1
            return mock.removalOf(id)
        }
        // The old synchronous writers: counted, never to be called (review 63 R63-10).
        property int writtenOnTheWindowsThread: 0
        function removePerson(id, toMe) {
            mock.writtenOnTheWindowsThread += 1
            return JSON.stringify({ line: "person-removed-to-me", undo: "1790000000000" })
        }
        function undoRemovePerson(undo) {
            mock.writtenOnTheWindowsThread += 1
            return ""
        }
        function textCounted(key, n) {
            return key + ": " + n
        }
        function text(key) {
            return key
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 8

        Household {
            id: household

            Layout.fillWidth: true
            sioul: mock
            theme: testTheme
            onOpenPerson: id => mock.opened.push(id)
        }
        PersonChooser {
            id: chooser

            property string picked: "unset"
            property int asked: 0

            Layout.fillWidth: true
            sioul: mock
            theme: testTheme
            persons: [{ id: "p-lea", name: "Léa" }, { id: "p-tom", name: "Tom" }]
            onChosen: id => chooser.picked = id
            onNewAsked: chooser.asked += 1
        }
        PersonPage {
            id: person

            Layout.fillWidth: true
            Layout.fillHeight: true
            sioul: mock
            theme: testTheme
            window: root
        }
    }

    TestCase {
        name: "Household"
        when: windowShown

        // The persons as the stand-in first holds them, given back after each test.
        property string firstRecords: ""

        function initTestCase() {
            firstRecords = JSON.stringify(mock.records)
        }

        // « Remove… » closed and the persons' records given back after each test, whatever it
        // left: a test that fails with the dialog open or a record changed never fails the next
        // ones too (reviews 67 R67-7 and 74 R74-N2).
        function cleanup() {
            mock.holdAnswers = false
            mock.heldAnswers = []
            const removing = findChild(household, "personRemoveDialog")
            if (removing !== null && removing.opened)
                removing.close()
            if (JSON.stringify(mock.records) !== firstRecords) {
                mock.records = JSON.parse(firstRecords)
                mock.personsChanged()
            }
        }

        // Every item shown, past the right edge of the screen: its name and its right edge.
        function past(item, found) {
            if (!item || !item.visible)
                return found
            const right = item.mapToItem(root, item.width, 0).x
            if (item.width > 0 && right > root.width + 0.5)
                found.push((item.objectName || item.text || item.toString()) + " ends at " + Math.round(right))
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                past(kids[i], found)
            if (item.contentItem && item.contentItem !== item)
                past(item.contentItem, found)
            return found
        }

        // The item of this objectName under `item`, shown or not.
        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i) {
                const found = find(kids[i], name)
                if (found)
                    return found
            }
            return item.contentItem && item.contentItem !== item ? find(item.contentItem, name) : null
        }

        // Every label shown under `item`, each once.
        function labels(item, found, seen) {
            seen = seen || new Set()
            if (!item || !item.visible || seen.has(item))
                return found
            seen.add(item)
            // A Label, or words that select and copy (CopyText.qml).
            if (item.text !== undefined && item.text !== "" && (item instanceof Label || item instanceof TextEdit))
                found.push(item.text)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                labels(kids[i], found, seen)
            if (item.contentItem && item.contentItem !== item)
                labels(item.contentItem, found, seen)
            return found
        }

        function test_you_first_then_the_household_then_other_parents() {
            household.reload()
            waitForRendering(household)
            const chips = find(household, "householdChips")
            verify(chips !== null)
            const you = find(household, "householdChip:persons-you")
            const lea = find(household, "householdChip:Léa")
            const sam = find(household, "householdChip:Sam")
            const add = find(household, "householdAdd")
            verify(you && lea && sam && add, "every chip and the add button")
            // In reading order: you, Léa, …, Sam, then "Add a person".
            const order = item => item.mapToItem(root, 0, 0).y * 10000 + item.mapToItem(root, 0, 0).x
            verify(order(you) < order(lea) && order(lea) < order(sam) && order(sam) < order(add), "you, the household, the other parents, add")
            compare(past(household, []).join("; "), "", "the chips wrap within 412 points")
            mouseClick(lea)
            compare(mock.opened[mock.opened.length - 1], "p-lea", "a chip opens the person's page")
        }

        // A person's page opened: their side card read, and what it gathers beneath.
        function openPerson(id) {
            person.personId = ""
            person.personId = id
            tryVerify(() => person.card.there && person.card.thing.id === id, 3000, "the card of " + id)
            tryVerify(() => {
                const shown = find(person, "thingPersonBlock")
                return shown !== null && shown.item !== null && shown.item.there
            }, 3000, "what their page gathers")
            waitForRendering(person)
        }

        function test_a_child_s_page_and_its_switch_for_agents() {
            openPerson("p-lea")
            compare(person.card.title, "Léa", "their name, the card's title")
            const shown = labels(person, [])
            verify(shown.indexOf("person-papers") >= 0 && shown.indexOf("person-contacts") >= 0, "both sections, each said once: " + shown.join(" | "))
            compare(shown.filter(t => t === "person-papers").length, 1)
            verify(shown.indexOf("lea@example.org") >= 0, "the linked card")
            verify(find(person, "thingPill-relation") !== null && find(person, "thingPill-relation").visible, "who they are to you, a pill")
            // Whether agents reach them, in words that lead to their one place, Settings ▸ AI
            // agents (the owner's plan of 14 December 2026): no switch on the page.
            const agents = find(person, "personAgents")
            verify(agents.visible && agents.text === "person-agents-state-kept", "kept from agents until opened: " + agents.text)
            verify(agents.activated !== undefined && agents.checked === undefined, "words that lead, not a switch")
            agents.activated()
            compare(mock.settingsAsked[mock.settingsAsked.length - 1], "settings:person")
            compare(mock.agents.length, 0, "nothing set from the page")
            compare(past(person, []).join("; "), "", "nothing past 412 points")
            verify(find(person, "personAgentsHealth") === null, "their health has its row in Settings ▸ AI agents")
        }

        // Open, and open with their health: said in words, each its own (9 and 14 December 2026).
        function test_an_open_person_says_whether_their_health_reaches_agents() {
            mock.leaOpen = true
            openPerson("p-lea")
            tryCompare(find(person, "personAgents"), "text", "person-agents-state-open")
            mock.leaHealth = true
            openPerson("p-lea")
            tryCompare(find(person, "personAgents"), "text", "person-agents-state-health")
            compare(past(person, []).join("; "), "", "nothing past 412 points")
            compare(mock.health.length, 0, "nothing set from the page")
            mock.leaOpen = false
            mock.leaHealth = false
        }

        // One of your people (20 November 2026): a line, and each card's sheet; your own page has none of it.
        function test_a_person_s_page_says_what_reaches_you_from_them() {
            openPerson("p-lea")
            const line = find(person, "personReaches")
            verify(line.visible && line.text === "Léa is one of your people.", line.text)
            root.doors = []
            const sheet = find(person, "personCardSheet")
            verify(sheet.visible, "the card's sheet")
            sheet.clicked()
            compare(root.doors, ["sheet:/stand-in/lea.vcf"])
            compare(past(person, []).join("; "), "", "nothing past 412 points")
            openPerson("me")
            verify(!find(person, "personReaches").visible, "your own page: none")
        }

        function test_a_child_s_agendas_with_who_does_what() {
            openPerson("p-lea")
            const shown = labels(person, [])
            verify(shown.indexOf("person-agendas") >= 0 && shown.indexOf("Léa, school and activities") >= 0, shown.join(" | "))
            find(person, "personWhoDoesWhat").clicked()
            compare(mock.week, "home/lea-school", "who does what, on that agenda")
            // Its sheet closed again, so that it covers nothing for the next test.
            keyClick(Qt.Key_Escape)
            tryVerify(() => !Overlay.overlay || Overlay.overlay.children.every(c => !c.visible || c.objectName !== "whoDoesWhat"))
        }

        // Nobody said first, then the persons, then "New person…", which asks the caller.
        function test_a_person_chosen_or_a_new_one_asked() {
            compare(chooser.model.length, 4)
            compare(chooser.model[0], "agenda-person-none")
            compare(chooser.currentIndex, 0)
            chooser.personId = "p-tom"
            compare(chooser.currentIndex, 2)
            chooser.activated(1)
            compare(chooser.picked, "p-lea")
            chooser.activated(3)
            compare(chooser.asked, 1)
            compare(chooser.currentIndex, 2, "still the person chosen")
            chooser.personId = ""
            chooser.fallback = "Lea (an older text)"
            compare(chooser.model[0], "Lea (an older text)", "a name naming nobody, as written")
        }

        // Said once, at 16: shown, and said for good; the foot's quiet buttons, a child's without Ends.
        function test_a_child_s_hand_over_line_and_the_foot() {
            openPerson("p-lea")
            verify(find(person, "personHandover").visible)
            verify(mock.handed.indexOf("p-lea@16") >= 0, mock.handed.join(","))
            verify(labels(person, []).indexOf("Collège de l’Exemple · A request for documents · Monday 2 November") >= 0, "its letters")
            verify(find(person, "personKeeps").visible && find(person, "personSameAs").visible && find(person, "personNotAPerson").visible)
            verify(!find(person, "personEnds").visible, "a child's relation has no end to say")
            compare(past(person, []).join("; "), "", "nothing past 412 points")
        }

        // The block's acts are asked of the forms' thread (`personAct`), never made on the
        // window's (implementer 62's « Not done »): a card taken off, « This is not a person »,
        // « Same as… », a card chosen in the picker, whose cards are asked too; each answer taken
        // by its own token, what went wrong said, the page read again once told; another
        // token's answer changes nothing.
        function test_the_block_s_acts_are_asked_off_the_window_s_thread() {
            openPerson("p-lea")
            const block = find(person, "thingPersonBlock").item
            mock.acts = []
            // What the person asked (the hand-over line, said again at each reading, apart).
            const acts = () => mock.acts.filter(a => a.act !== "handover")
            let reads = mock.pageReads
            find(person, "personUnlinkCard").clicked()
            compare(acts().length, 1, "asked")
            const unlink = acts()[0]
            compare([unlink.act, unlink.args.id, unlink.args.uid, unlink.args.linked], ["link-card", "p-lea", "c-lea", false])
            verify(unlink.token !== "", "with a token of its own")
            compare(mock.pageReads, reads, "nothing read again before its answer")
            tryVerify(() => mock.pageReads > reads, 2000, "read again once told")
            // Another token's answer, then this act's own, which says what went wrong.
            mock.thingWritten("another", JSON.stringify({ kind: "person", id: "p-lea", act: "same-as", problem: "elsewhere" }))
            verify(!find(person, "personProblem").visible, "another token's answer")
            mock.actProblem = "person-gone"
            find(person, "personNotAPerson").clicked()
            compare([acts()[1].act, acts()[1].args.id], ["not-a-person", "p-lea"])
            tryVerify(() => find(person, "personProblem").visible && find(person, "personProblem").text === "person-gone", 2000, "said by its answer")
            mock.actProblem = ""
            // « Same as… »: Léa M. joined into Léa.
            block.sameAsMenu.itemAt(0).triggered()
            compare([acts()[2].act, acts()[2].args.keep, acts()[2].args.other], ["same-as", "p-lea", "p-lea-m"])
            tryVerify(() => !find(person, "personProblem").visible, 2000, "nothing wrong")
            // The picker: its cards asked off the window's thread, then narrowed by the words typed.
            find(person, "personLinkCard").clicked()
            const picker = block.cardPicker.item
            tryVerify(() => picker !== null && picker.opened && picker.rows.length === 2, 2000, "the cards offered")
            compare(mock.choiceAsks[mock.choiceAsks.length - 1], "")
            const search = find(picker.contentItem, "personCardSearch")
            search.text = "sam"
            search.textEdited()
            tryVerify(() => picker.rows.length === 1 && picker.rows[0].uid === "c-sam", 2000)
            compare(mock.choiceAsks[mock.choiceAsks.length - 1], "sam")
            tryVerify(() => find(picker.contentItem, "personCardChoice") !== null, 2000)
            find(picker.contentItem, "personCardChoice").clicked()
            const link = acts()[acts().length - 1]
            compare([link.act, link.args.id, link.args.uid, link.args.linked], ["link-card", "p-lea", "c-sam", true])
            tryVerify(() => !picker.visible, 2000, "the picker closed")
        }

        // An act that went wrong keeps its words while the page shows that person, read again
        // after it (another device, the household) or not; another person's page starts without
        // them (review 63 R63-3). On a person with no hand-over line, whose reading keeps nothing.
        function test_an_act_s_problem_stays_with_its_person() {
            mock.handover = ""
            openPerson("p-lea")
            mock.actProblem = "person-gone"
            find(person, "personNotAPerson").clicked()
            tryVerify(() => find(person, "personProblem").visible && find(person, "personProblem").text === "person-gone", 2000, "said by its answer")
            mock.actProblem = ""
            const reads = mock.pageReads
            mock.personsChanged()
            tryVerify(() => mock.pageReads > reads, 2000, "read again")
            wait(200)
            verify(find(person, "personProblem").visible, "still said once read again")
            openPerson("me")
            verify(!find(person, "personProblem").visible, "another person's page starts without it")
            mock.handover = "From 16, Léa can have a carte Vitale and a reimbursement account in Léa’s own name."
        }

        // « Lier une fiche… » opened again offers its cards at once (review 63 R63-4: an unchanged
        // answer is not sent again, and the second opening showed none).
        function test_the_card_picker_opened_again_offers_its_cards() {
            openPerson("p-lea")
            const block = find(person, "thingPersonBlock").item
            find(person, "personLinkCard").clicked()
            const picker = block.cardPicker.item
            tryVerify(() => picker !== null && picker.opened && picker.rows.length === 2, 2000, "the cards offered")
            picker.close()
            tryVerify(() => !picker.visible, 2000)
            find(person, "personLinkCard").clicked()
            tryVerify(() => picker.opened, 2000)
            compare(picker.rows.length, 2, "offered again at once")
            picker.close()
            tryVerify(() => !picker.visible, 2000)
        }

        // A person made or changed elsewhere (an agenda's role, another device): the household
        // and the open page read again at once, their card too.
        function test_a_change_elsewhere_shows_at_once() {
            household.reload()
            openPerson("p-lea")
            verify(find(household, "householdChip:Noé") === null)
            mock.noe = true
            mock.personsChanged()
            tryVerify(() => find(household, "householdChip:Noé") !== null, 2000, "the household")
            compare(mock.householdReadOnTheWindowsThread, 0, "asked, never read on the window's thread")
            let reads = mock.pageReads
            mock.agendasChanged()
            tryVerify(() => mock.pageReads > reads, 2000, "the page, its agendas")
            reads = mock.pageReads
            const persons = Object.assign({}, mock.records)
            persons["p-lea"] = Object.assign({}, persons["p-lea"], { full_name: "Léa Martin-Exemple" })
            mock.records = persons
            mock.personsChanged()
            tryVerify(() => mock.pageReads > reads, 2000, "the page, its person")
            tryVerify(() => person.card.thing.record.full_name === "Léa Martin-Exemple", 2000, "their card, read again")
            // The hand-over line, said once, stays while the page shows Léa (its saying writes the store).
            mock.handover = ""
            mock.personsChanged()
            wait(50)
            verify(find(person, "personHandover").visible, "the hand-over line stays")
            mock.handover = "From 16, Léa can have a carte Vitale and a reimbursement account in Léa’s own name."
            persons["p-lea"] = Object.assign({}, persons["p-lea"], { full_name: "Léa Martin" })
            mock.records = persons
            mock.noe = false
            mock.personsChanged()
        }

        // Review 70 R70-1 on a person's card: a number being typed while another device puts a
        // number before it (the persons changed: their card read again) is never written over the
        // number now in its row; nothing is written, the card shows them as read and says so.
        function test_a_person_s_number_typed_is_never_written_over_another() {
            openPerson("p-lea")
            mock.changes = []
            mock.status = ""
            const line = find(person, "thingLine-phones-0")
            compare(line.text, "+33 6 00 00 00 02")
            line.forceActiveFocus()
            line.cursorPosition = line.text.length
            keyClick(Qt.Key_3)
            const persons = Object.assign({}, mock.records)
            persons["p-lea"] = Object.assign({}, persons["p-lea"], { phones: [{ id: "ph9", label: "home", value: "+33 4 00 00 00 09" }, { id: "ph1", label: "mobile", value: "+33 6 00 00 00 02" }] })
            mock.records = persons
            mock.personsChanged()
            wait(50)
            compare(find(person, "thingLine-phones-0"), line, "no row made again")
            compare(line.text, "+33 6 00 00 00 023")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 0, "never written over the number now in its row")
            compare(mock.status, "card-changed-since")
            wait(50)
            compare(find(person, "thingLine-phones-0").text, "+33 4 00 00 00 09", "shown as read")
            compare(find(person, "thingLine-phones-1").text, "+33 6 00 00 00 02")
            compare(mock.changes.length, 0)
        }

        // Review 72 R72-N1: a person's numbers are written whole by value, sent with the list as the
        // card read it. Another device's number that reaches the store before the card hears of it
        // (no read yet) refuses the write: nothing written over it, said, the card read again;
        // typed again, the write goes over the list as read.
        function test_a_person_s_numbers_changed_before_the_card_heard_are_never_written_over() {
            const one = { id: "ph1", label: "mobile", value: "+33 6 00 00 00 01" }
            const nine = { id: "ph9", label: "home", value: "+33 4 00 00 00 09" }
            const persons = Object.assign({}, mock.records)
            persons["p-lea"] = Object.assign({}, persons["p-lea"], { phones: [one] })
            mock.records = persons
            openPerson("p-lea")
            // Every read the page asked as it opened shown first.
            wait(100)
            mock.changes = []
            mock.status = ""
            // Another device adds a number; the card has not heard of it.
            const later = Object.assign({}, mock.records)
            later["p-lea"] = Object.assign({}, later["p-lea"], { phones: [one, nine] })
            mock.records = later
            const line = find(person, "thingLine-phones-0")
            compare(line.text, "+33 6 00 00 00 01")
            line.forceActiveFocus()
            line.cursorPosition = line.text.length
            keyClick(Qt.Key_2)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "sent")
            compare(JSON.stringify(mock.changes[0].read.map(e => e.id)), JSON.stringify(["ph1"]), "with the numbers as the card read them")
            // Refused by the store (Rust), not by the card: its words go back into their row, which
            // still holds the number they were typed over, the caret with them (review 80 R80-2).
            tryVerify(() => mock.status === "card-changed-since-kept", 2000, "refused, said: the words kept")
            tryVerify(() => find(person, "thingLine-phones-1") !== null && find(person, "thingLine-phones-1").text === "+33 4 00 00 00 09", 2000, "read again")
            compare(mock.records["p-lea"].phones.map(p => p.value), ["+33 6 00 00 00 01", "+33 4 00 00 00 09"], "never written over")
            const again = find(person, "thingLine-phones-0")
            compare(again.text, "+33 6 00 00 00 012", "the words typed given back")
            tryVerify(() => again.activeFocus, 2000, "the caret back in their row")
            // Enter again: written over the numbers as read.
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2)
            compare(JSON.stringify(mock.changes[1].read.map(e => e.id)), JSON.stringify(["ph1", "ph9"]))
            compare(mock.records["p-lea"].phones.map(p => p.value), ["+33 6 00 00 00 012", "+33 4 00 00 00 09"], "written")
        }

        // Review 80 R80-2, the other side: words whose write the store refused go, said, when their
        // row no longer holds the number they were typed over (another device changed it), or
        // when the caret left it before the refusal came; then nothing is written from them.
        function test_a_person_s_number_refused_by_the_store_goes_when_its_row_moved_on() {
            const one = { id: "ph1", label: "mobile", value: "+33 6 00 00 00 01" }
            const nine = { id: "ph9", label: "home", value: "+33 4 00 00 00 09" }
            const lea = phones => {
                const persons = Object.assign({}, mock.records)
                persons["p-lea"] = Object.assign({}, persons["p-lea"], { phones: phones })
                mock.records = persons
            }
            lea([one, nine])
            openPerson("p-lea")
            wait(100)
            tryVerify(() => find(person, "thingLine-phones-1") !== null && find(person, "thingLine-phones-1").text === nine.value, 2000)
            mock.changes = []
            mock.status = ""
            mock.holdAnswers = true
            // Another device changes the first number; the card has not heard of it.
            lea([Object.assign({}, one, { value: "+33 6 00 00 00 05" }), nine])
            const first = find(person, "thingLine-phones-0")
            first.forceActiveFocus()
            first.cursorPosition = first.text.length
            keyClick(Qt.Key_2)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "sent")
            mock.answerHeld()
            tryVerify(() => mock.status === "card-changed-since", 2000, "refused, said")
            tryVerify(() => find(person, "thingLine-phones-0") !== null && find(person, "thingLine-phones-0").text === "+33 6 00 00 00 05", 2000, "its row shows the number as now read")
            wait(50)
            compare(mock.status, "card-changed-since", "never said kept")
            compare(find(person, "thingLine-phones-0").text, "+33 6 00 00 00 05", "the words gone")
            find(person, "thingLine-phones-0").forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 1, "nothing written from them")
            // The same row, its number unchanged, but the caret gone to another row first.
            lea([one, nine])
            mock.personsChanged()
            tryVerify(() => find(person, "thingLine-phones-0").text === one.value, 2000)
            mock.status = ""
            lea([one, Object.assign({}, nine, { value: "+33 4 00 00 00 08" })])
            const again = find(person, "thingLine-phones-0")
            again.forceActiveFocus()
            again.cursorPosition = again.text.length
            keyClick(Qt.Key_3)
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2, "sent")
            find(person, "thingLine-phones-1").forceActiveFocus()
            mock.answerHeld()
            tryVerify(() => mock.status === "card-changed-since", 2000, "refused, said")
            tryVerify(() => find(person, "thingLine-phones-1").text === "+33 4 00 00 00 08", 2000, "read again")
            wait(50)
            compare(mock.status, "card-changed-since", "never said kept")
            compare(find(person, "thingLine-phones-0").text, one.value, "the words gone with the caret")
            compare(mock.records["p-lea"].phones.map(p => p.value), ["+33 6 00 00 00 01", "+33 4 00 00 00 08"], "never written over")
        }

        // Review 72 R72-1: a number typed, refused as changed meanwhile, then left by a click on
        // another line rather than Enter: its words go, the card waits on no row, the next read
        // is shown at once, and a label then typed sends the numbers as read, the one another
        // device added included (`reaches_written` would take out a number the list lacks).
        function test_a_refused_number_left_lets_the_card_read_again() {
            const lea = phones => {
                const persons = Object.assign({}, mock.records)
                persons["p-lea"] = Object.assign({}, persons["p-lea"], { phones: phones })
                mock.records = persons
                mock.personsChanged()
            }
            const one = { id: "ph1", label: "mobile", value: "+33 6 00 00 00 01" }
            const two = { id: "ph2", label: "mobile", value: "+33 6 00 00 00 02" }
            const nine = { id: "ph9", label: "mobile", value: "+33 4 00 00 00 09" }
            lea([one, two])
            openPerson("p-lea")
            tryVerify(() => find(person, "thingLine-phones-1") !== null && find(person, "thingLine-phones-1").text === two.value, 2000)
            mock.changes = []
            mock.status = ""
            const second = find(person, "thingLine-phones-1")
            second.forceActiveFocus()
            second.cursorPosition = second.text.length
            keyClick(Qt.Key_4)
            // Another device changes the first number, the count kept.
            const changed = Object.assign({}, one, { value: "+33 6 00 00 00 11" })
            lea([changed, two])
            wait(50)
            compare(second.text, "+33 6 00 00 00 024", "not refilled while typing")
            // A click on the first number: refused, the words go, nothing waits.
            const first = find(person, "thingLine-phones-0")
            mouseClick(first)
            verify(first.activeFocus, "the caret where the click put it")
            compare(mock.changes.length, 0, "nothing written")
            compare(mock.status, "card-changed-since")
            compare(person.card.typing, null, "the card waits on no row")
            compare(person.card.parked, null, "the read shown")
            compare(second.text, two.value, "the number shown as read, the words gone")
            compare(first.text, changed.value)
            // Another device adds a number: shown at once.
            lea([changed, two, nine])
            tryVerify(() => person.card.thing.record.phones.length === 3, 2000, "read at once")
            wait(50)
            compare(find(person, "thingLine-phones-2").text, nine.value)
            // A label typed for the first number: the numbers sent as read, the third kept.
            const label = find(person, "thingLineLabel-phones-0")
            label.editText = "Bureau"
            label.accepted()
            compare(mock.changes.length, 1)
            compare(mock.changes[0].value.map(p => p.id), ["ph1", "ph2", "ph9"], "another device's number kept")
            compare(mock.changes[0].value[0].label, "Bureau")
            compare(mock.changes[0].value[0].value, changed.value)
        }

        // Review 72 R72-1, every write of the card: while a read waits for words typed in a line,
        // a write of a field that read changed is refused, nothing sent, and said; a field it did
        // not change is written, and the read held back then says it as written.
        function test_no_write_goes_over_a_read_held_back() {
            openPerson("p-lea")
            mock.changes = []
            mock.status = ""
            const line = find(person, "thingLine-phones-0")
            line.forceActiveFocus()
            line.cursorPosition = line.text.length
            keyClick(Qt.Key_5)
            // Another device changes the e-mail address: the read waits.
            const persons = Object.assign({}, mock.records)
            persons["p-lea"] = Object.assign({}, persons["p-lea"], { emails: [{ id: "em1", label: "personal", value: "lea@example.net" }] })
            mock.records = persons
            mock.personsChanged()
            tryVerify(() => person.card.parked !== null && JSON.parse(person.card.parked).record.emails[0].value === "lea@example.net", 2000, "the read waits")
            compare(person.card.thing.record.emails[0].value, "lea@example.org", "not shown while words are typed")
            const emails = person.card.spots.find(s => s.field === "emails")
            person.card.change(emails, [{ id: "em1", label: "personal", value: "lea@example.com" }])
            compare(mock.changes.length, 0, "never written over the change held back")
            compare(mock.status, "card-changed-since")
            compare(person.card.typing.field, "phones", "the number's words still typed")
            const full = person.card.spots.find(s => s.field === "full_name")
            person.card.change(full, "Léa Martin-Exemple")
            compare(mock.changes.length, 1, "a field the read did not change: written")
            compare(mock.changes[0].field, "full_name")
            compare(JSON.parse(person.card.parked).record.full_name, "Léa Martin-Exemple", "the read held back says it as written")
            keyClick(Qt.Key_Return)
            compare(mock.changes.length, 2, "the number written")
            compare(mock.changes[1].field, "phones")
            compare(mock.changes[1].value[0].value, "+33 6 00 00 00 025")
            compare(person.card.thing.record.emails[0].value, "lea@example.net", "the read shown")
            compare(person.card.thing.record.full_name, "Léa Martin-Exemple")
        }

        // Review 73 R73-1 (probe PQ): a label typed in a number's box while another device puts a
        // number before it, then Enter in the box: refused, and the rows made again by the read
        // shown write nothing as they go (the box, in a Loader, ends its editing a second time
        // there); the numbers shown as read, the untouched one kept.
        function test_a_label_refused_as_the_numbers_changed_writes_nothing() {
            const lea = phones => {
                const persons = Object.assign({}, mock.records)
                persons["p-lea"] = Object.assign({}, persons["p-lea"], { phones: phones })
                mock.records = persons
                mock.personsChanged()
            }
            const one = { id: "ph1", label: "mobile", value: "+33 6 00 00 00 01" }
            const two = { id: "ph2", label: "mobile", value: "+33 6 00 00 00 02" }
            const nine = { id: "ph9", label: "mobile", value: "+33 4 00 00 00 09" }
            lea([one, two])
            openPerson("p-lea")
            tryVerify(() => find(person, "thingLine-phones-1") !== null && find(person, "thingLine-phones-1").text === two.value, 2000)
            mock.changes = []
            mock.status = ""
            const label = find(person, "thingLineLabel-phones-1")
            mouseClick(label.contentItem)
            verify(label.activeFocus, "the label box's words in reach of the keys")
            keyClick(Qt.Key_End)
            keyClick(Qt.Key_X)
            compare(label.editText, "Mobilex")
            compare(person.card.typing.part, "label")
            // Another device puts a number first.
            lea([nine, one, two])
            tryVerify(() => person.card.parked !== null && JSON.parse(person.card.parked).record.phones.length === 3, 2000, "the read waits")
            compare(label.editText, "Mobilex")
            keyClick(Qt.Key_Return)
            wait(50)
            compare(mock.changes.length, 0, "nothing sent, the untouched number never taken out")
            compare(mock.status, "card-changed-since")
            compare(person.card.typing, null)
            tryVerify(() => find(person, "thingLine-phones-2") !== null, 2000)
            compare([0, 1, 2].map(i => find(person, "thingLine-phones-" + i).text), [nine.value, one.value, two.value], "the numbers as read")
            compare(person.card.thing.record.phones.map(p => p.id), ["ph9", "ph1", "ph2"])
        }

        // Review 74 R74-1 (probes PUp, PU4): a digit typed in a number and taken back, so the line
        // says what it held; another device changes the count meanwhile; Enter, or the line left.
        // The read is shown and the old row writes nothing: no number given another's value
        // (ph9 put first), none lost (ph1 removed); each id keeps its own number.
        function test_a_number_typed_back_writes_nothing_over_numbers_changed_meanwhile() {
            const lea = phones => {
                const persons = Object.assign({}, mock.records)
                persons["p-lea"] = Object.assign({}, persons["p-lea"], { phones: phones })
                mock.records = persons
                mock.personsChanged()
            }
            const one = { id: "ph1", label: "mobile", value: "+33 6 00 00 00 01" }
            const two = { id: "ph2", label: "mobile", value: "+33 6 00 00 00 02" }
            const three = { id: "ph3", label: "mobile", value: "+33 6 00 00 00 03" }
            const nine = { id: "ph9", label: "mobile", value: "+33 4 00 00 00 09" }
            const typedBack = () => {
                const second = find(person, "thingLine-phones-1")
                second.forceActiveFocus()
                second.cursorPosition = second.text.length
                keyClick(Qt.Key_4)
                keyClick(Qt.Key_Backspace)
                compare(second.text, two.value, "typed back as it was")
                compare(person.card.typing.index, 1, "the words still typed")
                return second
            }
            const asRead = (list, why) => {
                tryVerify(() => person.card.parked === null && person.card.thing.record.phones.length === list.length, 2000, why + ": the read shown")
                wait(50)
                compare(mock.changes.length, 0, why + ": nothing sent")
                compare(person.card.typing, null, why + ": the card waits on no row")
                compare(list.map((p, i) => find(person, "thingLine-phones-" + i).text), list.map(p => p.value), why + ": the numbers as read")
                compare(JSON.stringify(mock.records["p-lea"].phones), JSON.stringify(list), why + ": each id with its own number")
            }
            // PUp: ph9 put first elsewhere, Enter.
            lea([one, two])
            openPerson("p-lea")
            tryVerify(() => find(person, "thingLine-phones-1") !== null && find(person, "thingLine-phones-1").text === two.value, 2000)
            mock.changes = []
            mock.status = ""
            typedBack()
            lea([nine, one, two])
            tryVerify(() => person.card.parked !== null && JSON.parse(person.card.parked).record.phones.length === 3, 2000, "the read waits")
            keyClick(Qt.Key_Return)
            asRead([nine, one, two], "ph9 put first, Enter")
            // PU4: ph1 removed elsewhere, the line left.
            find(person, "thingLine-phones-1").focus = false
            lea([one, two, three])
            tryVerify(() => person.card.thing.record.phones.length === 3 && find(person, "thingLine-phones-2") !== null, 2000, "three numbers shown")
            wait(50)
            mock.changes = []
            const second = typedBack()
            lea([two, three])
            tryVerify(() => person.card.parked !== null && JSON.parse(person.card.parked).record.phones.length === 2, 2000, "the read waits")
            second.focus = false
            asRead([two, three], "ph1 removed, the line left")
        }

        // Review 75 R75-1 (probe PL): a number's label list open, nothing typed, another device
        // swaps the two numbers meanwhile (the count kept: the same box, the read shown at once
        // under the list); a label then chosen writes nothing, said, never onto the number that
        // took the row, and the box shows that number's label as read. Opened again, with only
        // the other number changed meanwhile, the list's choice goes to the number it shows.
        function test_a_label_chosen_after_the_numbers_moved_under_its_list_writes_nothing() {
            const lea = phones => {
                const persons = Object.assign({}, mock.records)
                persons["p-lea"] = Object.assign({}, persons["p-lea"], { phones: phones })
                mock.records = persons
                mock.personsChanged()
            }
            // From the open list, as a click in it: the choice, then the list closed (a synthesized
            // click on the list's line is not always delivered under the test's window).
            const choose = (box, value) => {
                const at = box.labels.findIndex(o => o.value === value)
                verify(at >= 0, value + " offered")
                verify(box.popup.visible, "chosen from the open list")
                box.activated(at)
                box.popup.close()
                tryVerify(() => !box.popup.visible, 2000, "the list closed")
            }
            const one = { id: "ph1", label: "", value: "+33 6 00 00 00 01" }
            const two = { id: "ph2", label: "", value: "+33 6 00 00 00 02" }
            lea([one, two])
            openPerson("p-lea")
            tryVerify(() => find(person, "thingLine-phones-1") !== null && find(person, "thingLine-phones-1").text === two.value, 2000)
            mock.changes = []
            mock.status = ""
            const label = find(person, "thingLineLabel-phones-1")
            label.popup.open()
            tryVerify(() => label.popup.opened, 2000, "ph2's list open")
            lea([two, one])
            tryVerify(() => person.card.thing.record.phones[0].id === "ph2", 2000, "the read shown under the open list")
            compare(find(person, "thingLine-phones-1").text, one.value, "the row now holds ph1")
            compare(find(person, "thingLineLabel-phones-1"), label, "the same box")
            choose(label, "mobile")
            wait(50)
            compare(mock.changes.length, 0, "the label chosen for ph2 never written onto ph1")
            compare(mock.status, "card-changed-since")
            compare(label.currentIndex, label.labels.findIndex(o => o.value === ""), "ph1's label shown as read")
            compare(label.editText, label.currentText)
            compare(JSON.stringify(mock.records["p-lea"].phones), JSON.stringify([two, one]))
            // Opened again on ph1; another device changes ph2's number meanwhile: ph1 takes the label.
            mock.status = ""
            label.popup.open()
            tryVerify(() => label.popup.opened, 2000, "ph1's list open")
            const twoNow = { id: "ph2", label: "", value: "+33 6 00 00 00 22" }
            lea([twoNow, one])
            tryVerify(() => person.card.thing.record.phones[0].value === twoNow.value, 2000, "the read shown under the open list")
            choose(label, "mobile")
            compare(mock.changes.length, 1, "the label written")
            compare(mock.changes[0].value.map(p => p.id + " " + p.label + " " + p.value), ["ph2  " + twoNow.value, "ph1 mobile " + one.value], "onto ph1, ph2 as read")
            compare(mock.status, "")
        }

        // Review 73 R73-1 (probe PN): a place's city typed while another device puts a place
        // before it, then Enter: refused, and the part made again (in a Loader) writes nothing as
        // it goes; the place put before and the untouched place both shown.
        function test_a_place_s_part_refused_as_the_places_changed_writes_nothing() {
            const school = mock.records["p-lea"].places[0]
            const club = { id: "pl0", label: "", name: "Club Zz", lines: ["1 allée Zz"], postcode: "75012", city: "Paris", state: "", country: "FR" }
            openPerson("p-lea")
            tryVerify(() => find(person, "thingPart-places-0-city") !== null, 2000)
            mock.changes = []
            mock.status = ""
            const city = find(person, "thingPart-places-0-city")
            city.forceActiveFocus()
            city.cursorPosition = city.text.length
            keyClick(Qt.Key_X)
            compare(city.text, "Parisx")
            const persons = Object.assign({}, mock.records)
            persons["p-lea"] = Object.assign({}, persons["p-lea"], { places: [club, school] })
            mock.records = persons
            mock.personsChanged()
            tryVerify(() => person.card.parked !== null && JSON.parse(person.card.parked).record.places.length === 2, 2000, "the read waits")
            compare(city.text, "Parisx")
            keyClick(Qt.Key_Return)
            wait(50)
            compare(mock.changes.length, 0, "nothing sent, the place put before never taken out")
            compare(mock.status, "card-changed-since")
            compare(person.card.typing, null)
            tryVerify(() => find(person, "thingPart-places-1-name") !== null, 2000)
            compare([find(person, "thingPart-places-0-name").text, find(person, "thingPart-places-1-name").text], ["Club Zz", school.name], "the places as read")
            compare(find(person, "thingPart-places-1-city").text, "Paris")
            compare(person.card.thing.record.places.map(p => p.id), ["pl0", "pl1"])
        }

        // Their phones, e-mail addresses and places are the card's own blocks, each line written
        // alone by the card (`changeThing`), its id and label kept (card-unity step 13d).
        function test_a_person_s_details_are_their_card_s_lines() {
            openPerson("p-lea")
            for (const field of ["phones", "emails", "places"])
                verify(find(person, "thingBlock-" + field) !== null && find(person, "thingBlock-" + field).visible, field)
            compare(find(person, "thingLine-phones-0").text, "+33 6 00 00 00 02")
            compare(find(person, "thingPart-places-0-city").text, "Paris")
            mock.changes = []
            const phones = person.card.spots.find(s => s.field === "phones")
            person.card.change(phones, [{ id: "ph1", label: "mobile", value: "+33 6 00 00 00 12" }])
            compare(mock.changes.length, 1)
            compare(mock.changes[0].kind, "person")
            compare(mock.changes[0].field, "phones")
            compare(mock.changes[0].value[0].id, "ph1", "its id kept")
            compare(mock.changes[0].value[0].label, "mobile")
        }

        // A person's page shows their papers, letters, budgets, sites and
        // ties: each kind changed elsewhere reads it again at once.
        function test_each_kind_of_theirs_reads_the_page_again() {
            openPerson("p-lea")
            const kinds = [mock.papersChanged, mock.lettersChanged, mock.moneyChanged, mock.sitesChanged, mock.linksChanged]
            for (let i = 0; i < kinds.length; ++i) {
                const reads = mock.pageReads
                kinds[i]()
                tryVerify(() => mock.pageReads > reads, 2000, "kind " + i)
            }
        }

        // A person's page is their side card: its ✕ closes the page's place on a computer, its
        // links' bar at its bottom, Delete greyed on your own (you are never removed); Delete on
        // someone's takes them out by the card's one removal (`removeThing`), and the page closes.
        function test_a_person_s_page_closes_by_its_cross() {
            root.compact = false
            openPerson("p-lea")
            verify(person.card.toolbarItem !== null && person.card.toolbarItem.visible, "the links' bar under a child's card")
            verify(person.card.deletable, "Delete offered")
            let closed = 0
            person.closeAsked.connect(() => closed++)
            CardCheck.all(person, c => c.visible === true && CardCheck.cross(c, "ui-close"))[0].clicked()
            compare(closed, 1, "the ✕ closes the page")
            mock.removedThings = []
            person.card.remove()
            compare(mock.removedThings, ["person:p-lea"])
            compare(closed, 2, "Delete closes the page: the removal waits for Undo's seconds")
            openPerson("me")
            verify(!person.card.deletable, "you are never removed: Delete greyed")
            root.compact = true
        }

        function test_your_own_page_has_no_switch_and_no_cards() {
            openPerson("me")
            compare(person.card.title, "persons-you", "you, with no name given yourself")
            verify(!find(person, "personAgents").visible, "you are always open, as before")
            verify(!find(person, "personLinkCard").visible, "no card to link to you")
            verify(find(person, "thingPill-relation") === null, "you have no relation: no pill")
            verify(person.card.missing.every(s => ["relation", "lives_with", "cards", "of", "since", "until"].indexOf(s.field) < 0), "nothing said of someone else offered")
            verify(find(person, "personAddPaper").visible)
            // A paper for them: its side card where you are, « Pour » set to them (side cards, step 5).
            const before = root.cards.length
            find(person, "personAddPaper").clicked()
            compare(root.cards.length, before + 1)
            const card = root.cards[root.cards.length - 1]
            compare([card.kind, card.making, card.fill.holder], ["paper", true, ["me"]])
            compare(past(person, []).join("; "), "", "nothing past 412 points")
        }

        // Your signature on your card: behind « + Détail » until you have one; taken from a scan,
        // written as the card writes any field, shown; a picture with no ink said, nothing
        // written; taken out, written as "".
        function test_your_signature_on_your_card() {
            openPerson("me")
            verify(person.card.missing.some(s => s.field === "signature"), "offered in « + Détail »")
            person.card.addDetail("signature")
            tryVerify(() => find(person, "thingBlock-signature") !== null && find(person, "thingSignatureScan") !== null, 2000, "its block")
            verify(find(person, "thingSignatureDraw").enabled && find(person, "thingSignatureScan").enabled)
            verify(!find(person, "thingSignaturePicture").visible, "none kept")
            // What it is: on a phone, where nothing hovers, a line under its buttons (review 62 R62-14).
            const notLegal = find(person, "thingSignatureNotLegal")
            compare(notLegal.text, "signature-not-legal")
            compare(notLegal.visible, false, "a computer says it as Draw…'s tooltip")
            person.card.onPhone = true
            verify(notLegal.visible, "a phone says it on a line")
            person.card.onPhone = false
            mock.changes = []
            person.card.signatureSpot = person.card.spots.find(s => s.field === "signature")
            person.card.scanTicket = formsStandIn.signatureFromFile("file:///stand-in/scan.jpg")
            tryVerify(() => mock.changes.length === 1, 2000, "written once its answer came")
            compare([mock.changes[0].kind, mock.changes[0].id, mock.changes[0].field, mock.changes[0].value], ["person", "me", "signature", "data:image/png;base64,iVBORw0KGgo="])
            tryVerify(() => find(person, "thingSignaturePicture").visible, 2000, "shown")
            person.card.scanTicket = formsStandIn.signatureFromFile("file:///stand-in/blank.jpg")
            tryCompare(mock, "status", "signature-no-ink", 2000)
            compare(mock.changes.length, 1, "a picture with no ink writes nothing")
            find(person, "thingSignatureTakeOut").clicked()
            compare(mock.changes[1].value, "", "taken out")
            const persons = Object.assign({}, mock.records)
            persons.me = Object.assign({}, persons.me, { signature: "" })
            mock.records = persons
        }

        // A scan's signature goes to the person it was asked for (review 62 R62-5): asked on
        // Léa's card, which shows you before the scan's answer comes: nothing is written, to
        // anyone; a drawing used once the card shows another person is not written either.
        function test_a_signature_stays_with_the_person_it_was_asked_for() {
            openPerson("p-lea")
            mock.changes = []
            person.card.signatureSpot = person.card.spots.find(s => s.field === "signature")
            person.card.scanTicket = formsStandIn.signatureFromFile("file:///stand-in/scan.jpg")
            // The stand-in answers at the next turn: the card shows you first.
            person.personId = "me"
            verify(person.card.there && person.card.thing.id === "me")
            compare(person.card.scanTicket, 0, "the ticket left with Léa's card")
            wait(50)
            compare(mock.changes.length, 0, "Léa's scan written to nobody")
            person.card.signatureSpot = person.card.spots.find(s => s.field === "signature")
            person.personId = "p-lea"
            verify(person.card.there && person.card.thing.id === "p-lea")
            person.card.signatureMade(formsStandIn.signatureFromDrawing("data:image/png;base64,iVBORw0KGgo="))
            compare(mock.changes.length, 0, "your drawing written to nobody")
        }

        // "Remove…" from a chip's menu: what points at Léa said first, given to you, then undone; you are never offered.
        function test_a_person_removed_with_undo() {
            mock.removed = []
            mock.undone = []
            mock.leaPapers = 2
            mock.removalReadOnTheWindowsThread = 0
            household.askRemove("me")
            compare(mock.removed.length, 0)
            household.askRemove("p-lea")
            // The dialog is a popup of the household: its content found through the overlay.
            const overlay = household.Overlay.overlay
            tryVerify(() => find(overlay, "personRemovePoints") !== null && find(overlay, "personRemovePoints").visible, 2000)
            verify(find(overlay, "personRemovePoints").text.indexOf("person-remove-papers: 2") >= 0, find(overlay, "personRemovePoints").text)
            // Asked off the window's thread (review 63 R63-10): a later answer for Léa takes its
            // place; another person's answer opens nothing and changes nothing.
            const dialog = find(overlay, "personRemovePoints")
            mock.answered("person-removal " + JSON.stringify({ id: "p-kai" }), JSON.stringify({ id: "p-kai", name: "Kai", papers: 9, letters: 0, budgets: 0, sites: 0, agendas: 0, cards: 0, links: 0, health: false }))
            verify(dialog.text.indexOf("person-remove-papers: 2") >= 0, "another person's answer: " + dialog.text)
            mock.leaPapers = 3
            mock.answered("person-removal " + JSON.stringify({ id: "p-lea" }), mock.removalOf("p-lea"))
            tryVerify(() => dialog.text.indexOf("person-remove-papers: 3") >= 0, 2000, "a later answer for Léa: " + dialog.text)
            compare(mock.removalReadOnTheWindowsThread, 0, "nothing read on the window's thread")
            verify(find(overlay, "personRemoveToMe").checked)
            // Removed by the forms' thread (review 63 R63-10): the button waits for its answer,
            // another asker's answer does nothing, an error stays in the dialog.
            mock.holdActs = ["remove"]
            const remove = find(overlay, "personRemoveDo")
            remove.clicked()
            compare(mock.removed, ["p-lea:true"])
            verify(!remove.enabled, "one removal per press")
            const asked = mock.acts.filter(a => a.act === "remove")
            compare(asked.length, 1)
            mock.thingWritten("another", JSON.stringify({ kind: "person", id: "p-lea", act: "remove", problem: "", line: "elsewhere", undo: "1" }))
            compare(household.removedLine, "", "another asker's answer")
            mock.thingWritten(asked[0].token, JSON.stringify({ kind: "person", id: "p-lea", act: "remove", problem: "person-gone" }))
            verify(remove.enabled && dialog.visible, "its error said in the dialog")
            verify(labels(overlay, []).indexOf("person-gone") >= 0, "said: " + labels(overlay, []).join(" | "))
            mock.holdActs = []
            remove.clicked()
            compare(mock.removed, ["p-lea:true", "p-lea:true"])
            tryCompare(household, "removedLine", "person-removed-to-me")
            verify(find(household, "householdUndo").visible)
            find(household, "householdUndo").clicked()
            compare(mock.undone, ["1790000000000"])
            compare(household.removedUndo, "")
            compare(mock.acts.filter(a => a.act === "undo-remove").length, 1, "asked of the forms' thread")
            tryVerify(() => household.undoing === "", 2000, "its answer heard")
            compare(household.removedLine, "", "put back: nothing to say")
            compare(mock.writtenOnTheWindowsThread, 0, "nothing written on the window's thread")
        }

        // A removal's answer is heard whatever the dialog shows by then (review 69 R69-4):
        // « Cancel » pressed while it runs, its error is said on the household's line; « Remove… »
        // opened on someone else before it came, Léa's removal is said there with its Undo, and
        // the dialog stays on the other person, whose own answer is said in it.
        function test_a_removal_s_answer_is_said_whatever_the_dialog_shows() {
            mock.removed = []
            mock.holdActs = ["remove"]
            household.removedLine = ""
            household.removedUndo = ""
            const overlay = household.Overlay.overlay
            // The dialog's words: found while it is open (a closed popup leaves the overlay).
            const found = () => find(overlay, "personRemovePoints")
            const lastRemove = () => mock.acts.filter(a => a.act === "remove").pop()
            household.askRemove("p-lea")
            tryVerify(() => found() !== null && found().visible, 2000)
            const words = found()
            const points = () => words
            const remove = find(overlay, "personRemoveDo")
            const cancel = find(overlay, "personRemoveCancel")
            verify(remove.enabled)
            remove.clicked()
            const first = lastRemove()
            compare(first.args.id, "p-lea")
            verify(!remove.enabled, "one removal per press")
            cancel.clicked()
            tryVerify(() => !points().visible, 2000, "closed while it runs")
            mock.thingWritten(first.token, JSON.stringify({ kind: "person", id: "p-lea", act: "remove", problem: "person-gone" }))
            compare(household.removedLine, "person-gone", "its error said once its dialog closed")
            verify(!find(household, "householdUndo").visible, "no Undo for what was not done")
            // Asked again, then « Remove… » opened on Kai before its answer came.
            household.askRemove("p-lea")
            tryVerify(() => points().visible, 2000)
            verify(remove.enabled, "its earlier removal answered: the button is free")
            remove.clicked()
            const second = lastRemove()
            verify(second.token !== first.token)
            cancel.clicked()
            tryVerify(() => !points().visible, 2000)
            household.askRemove("p-kai")
            tryVerify(() => points().visible, 2000)
            verify(remove.enabled, "Kai has no removal asked")
            mock.thingWritten(second.token, JSON.stringify({ kind: "person", id: "p-lea", act: "remove", problem: "", line: "person-removed-to-me", undo: "1790000000001" }))
            compare(household.removedLine, "person-removed-to-me", "Léa's removal said")
            compare(household.removedUndo, "1790000000001", "with its Undo")
            verify(find(household, "householdUndo").visible)
            verify(points().visible, "the dialog stays on Kai")
            // Kai's own answer: its error in the open dialog, not on the line; then removed, closed.
            remove.clicked()
            compare(mock.removed.slice(-1), ["p-kai:true"])
            const third = lastRemove()
            mock.thingWritten(third.token, JSON.stringify({ kind: "person", id: "p-kai", act: "remove", problem: "person-gone" }))
            verify(points().visible && remove.enabled, "said in its dialog")
            verify(labels(overlay, []).indexOf("person-gone") >= 0, "said: " + labels(overlay, []).join(" | "))
            compare(household.removedLine, "person-removed-to-me", "not on the line")
            remove.clicked()
            mock.thingWritten(lastRemove().token, JSON.stringify({ kind: "person", id: "p-kai", act: "remove", problem: "", line: "person-removed-to-nobody", undo: "1790000000002" }))
            tryVerify(() => !points().visible, 2000, "removed: its dialog closes")
            compare(household.removedLine, "person-removed-to-nobody")
            compare(household.removedUndo, "1790000000002")
            mock.holdActs = []
            household.removedLine = ""
            household.removedUndo = ""
        }

        // Review 72 R72-N4: a removal that fails once its dialog closed, while another's Undo
        // shows, says its problem in the status line and leaves that Undo in place.
        function test_a_removal_failed_keeps_another_s_undo() {
            mock.removed = []
            mock.holdActs = ["remove"]
            mock.status = ""
            household.removedLine = ""
            household.removedUndo = ""
            const overlay = household.Overlay.overlay
            const lastRemove = () => mock.acts.filter(a => a.act === "remove").pop()
            household.askRemove("p-lea")
            tryVerify(() => find(overlay, "personRemovePoints") !== null && find(overlay, "personRemovePoints").visible, 2000)
            const points = find(overlay, "personRemovePoints")
            const remove = find(overlay, "personRemoveDo")
            const cancel = find(overlay, "personRemoveCancel")
            remove.clicked()
            mock.thingWritten(lastRemove().token, JSON.stringify({ kind: "person", id: "p-lea", act: "remove", problem: "", line: "person-removed-to-me", undo: "1790000000003" }))
            tryVerify(() => !points.visible, 2000, "removed: its dialog closes")
            compare(household.removedUndo, "1790000000003")
            household.askRemove("p-kai")
            tryVerify(() => points.visible, 2000)
            remove.clicked()
            const kai = lastRemove()
            compare(kai.args.id, "p-kai")
            cancel.clicked()
            tryVerify(() => !points.visible, 2000)
            mock.thingWritten(kai.token, JSON.stringify({ kind: "person", id: "p-kai", act: "remove", problem: "person-gone" }))
            compare(mock.status, "person-gone", "said in the status line")
            compare(household.removedLine, "person-removed-to-me", "the first removal still said")
            compare(household.removedUndo, "1790000000003", "with its Undo")
            verify(find(household, "householdUndo").visible)
            mock.holdActs = []
            household.removedLine = ""
            household.removedUndo = ""
        }
    }
}
