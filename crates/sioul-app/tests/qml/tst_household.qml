// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The household at the head of the Contacts page (Household.qml) and a
// person's page (PersonPage.qml) at a phone's width, 412 points, on a
// stand-in for Sioul: you first, a child, a parent helped, the child's other
// parent after a gap, "Add a person"; nothing past the screen's edge, the
// chips wrapping; a child's page with its line, papers and card, the switch
// for agents off and pressed; your own page without the switch or cards.
// Run by tools/qml-test.sh.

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

        // Made up: no real person.
        function household() {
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
                return JSON.stringify({ id: "me", me: true, name: "persons-you", full_name: "", relation: "me", line: "", born: "", lives_with: false, agents: true, holds_papers: true, of: [], papers: [], cards: [] })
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
        function personHandoverSaid(id, age) {
            mock.handed.push(id + "@" + age)
            return ""
        }
        function notAPerson(id) {
            return ""
        }
        function samePerson(keep, other) {
            return ""
        }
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
        function linkPersonCard(id, uid, linked) {
            return ""
        }
        function personCardChoices(query) {
            return "[]"
        }
        property var saved: []
        function savePerson(id, edit) {
            mock.saved.push(JSON.parse(edit))
            return JSON.stringify({ id: id })
        }
        // "Remove…": what points at Léa, the removal and its Undo, recorded.
        property var removed: []
        property var undone: []
        function personRemoval(id) {
            if (id === "me")
                return "null"
            return JSON.stringify({ id: id, name: "Léa", papers: 2, letters: 1, budgets: 1, sites: 0, agendas: 1, cards: 1, links: 3, health: false })
        }
        function removePerson(id, toMe) {
            mock.removed.push(id + ":" + toMe)
            return JSON.stringify({ line: "person-removed-to-me", undo: "1790000000000" })
        }
        function undoRemovePerson(undo) {
            mock.undone.push(undo)
            return ""
        }
        function personCardDetails(id) {
            return JSON.stringify({ phones: [{ label: "mobile", value: "+33 6 00 00 00 09" }], emails: [], places: [] })
        }
        function textCounted(key, n) {
            return key + ": " + n
        }
        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ": " + value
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
        PersonDialog {
            id: personForm

            sioul: mock
            theme: testTheme
            window: root
            relations: [{ id: "child", label: "Child" }, { id: "", label: "In your household" }]
            labels: ({ place: [{ id: "home", label: "Home" }, { id: "work", label: "Work" }, { id: "school", label: "School" }, { id: "other", label: "Other" }], phone: [{ id: "mobile", label: "Mobile" }, { id: "work", label: "Work" }], email: [{ id: "personal", label: "Personal" }, { id: "work", label: "Work" }] })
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

        function test_a_child_s_page_and_its_switch_for_agents() {
            person.personId = ""
            person.personId = "p-lea"
            waitForRendering(person)
            const shown = labels(person, [])
            verify(shown.indexOf("Léa") >= 0 && shown.indexOf("Child · 12 · lives with you") >= 0, shown.join(" | "))
            verify(shown.indexOf("person-papers") >= 0 && shown.indexOf("person-contacts") >= 0, "both sections, each said once: " + shown.join(" | "))
            compare(shown.filter(t => t === "person-papers").length, 1)
            verify(shown.indexOf("lea@example.org") >= 0, "the linked card")
            verify(find(person, "personTitle").selectByMouse, "the name selects and copies")
            // Whether agents reach them, in words that lead to their one place, Settings ▸ AI
            // agents (the owner's plan of 14 December 2026): no switch on the page any more.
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
            person.personId = ""
            person.personId = "p-lea"
            waitForRendering(person)
            compare(find(person, "personAgents").text, "person-agents-state-open")
            mock.leaHealth = true
            person.personId = ""
            person.personId = "p-lea"
            waitForRendering(person)
            compare(find(person, "personAgents").text, "person-agents-state-health")
            compare(past(person, []).join("; "), "", "nothing past 412 points")
            compare(mock.health.length, 0, "nothing set from the page")
            mock.leaOpen = false
            mock.leaHealth = false
        }

        // One of your people (20 November 2026): a line, the door to What reaches you, and each
        // card's sheet; your own page has none of it.
        function test_a_person_s_page_says_what_reaches_you_from_them() {
            person.personId = ""
            person.personId = "p-lea"
            waitForRendering(person)
            const line = find(person, "personReaches")
            verify(line.visible && line.text === "Léa is one of your people.", line.text)
            root.doors = []
            verify(find(person, "personReachesOpen") === null, "no door that only says where the circle's rule is")
            const sheet = find(person, "personCardSheet")
            verify(sheet.visible, "the card's sheet")
            sheet.clicked()
            compare(root.doors, ["sheet:/stand-in/lea.vcf"])
            compare(past(person, []).join("; "), "", "nothing past 412 points")
            person.personId = "me"
            waitForRendering(person)
            verify(!find(person, "personReaches").visible, "your own page: none")
        }

        function test_a_child_s_agendas_with_who_does_what() {
            person.personId = ""
            person.personId = "p-lea"
            waitForRendering(person)
            const shown = labels(person, [])
            verify(shown.indexOf("person-agendas") >= 0 && shown.indexOf("Léa, school and activities") >= 0, shown.join(" | "))
            mouseClick(find(person, "personWhoDoesWhat"))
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
            person.personId = ""
            person.personId = "p-lea"
            waitForRendering(person)
            verify(find(person, "personHandover").visible)
            verify(mock.handed.indexOf("p-lea@16") >= 0, mock.handed.join(","))
            verify(labels(person, []).indexOf("Collège de l’Exemple · A request for documents · Monday 2 November") >= 0, "its letters")
            verify(find(person, "personKeeps").visible && find(person, "personSameAs").visible && find(person, "personNotAPerson").visible)
            verify(!find(person, "personEnds").visible, "a child's relation has no end to say")
            compare(past(person, []).join("; "), "", "nothing past 412 points")
        }

        // A person made or changed elsewhere (an agenda's role, another
        // device): the household and the open page read again at once.
        function test_a_change_elsewhere_shows_at_once() {
            household.reload()
            person.personId = "p-lea"
            waitForRendering(household)
            verify(find(household, "householdChip:Noé") === null)
            mock.noe = true
            mock.personsChanged()
            waitForRendering(household)
            verify(find(household, "householdChip:Noé") !== null, "the household")
            const reads = mock.pageReads
            mock.agendasChanged()
            compare(mock.pageReads, reads + 1, "the page, its agendas")
            mock.personsChanged()
            compare(mock.pageReads, reads + 2, "the page, its person")
            // The hand-over line, said once, stays while the page shows Léa (its saying writes the store).
            mock.handover = ""
            mock.personsChanged()
            verify(find(person, "personHandover").visible, "the hand-over line stays")
            mock.handover = "From 16, Léa can have a carte Vitale and a reimbursement account in Léa’s own name."
            mock.noe = false
            mock.personsChanged()
        }

        // A person's phones, e-mail addresses and places are selected and copied as their
        // kind is (CopyText.qml): a number, an address to write to, a postal address.
        function test_a_person_s_details_copy_as_their_kind() {
            person.personId = ""
            person.personId = "p-lea"
            waitForRendering(person)
            const values = CardCheck.all(person, c => c.objectName === "personDetailValue" && c.visible === true)
            compare(values.map(v => v.kind), ["phone", "email", "address"])
            compare(values[0].text, "+33 6 00 00 00 02")
            compare(values[2].oneLine, "Collège de l’Exemple, 3 rue de l’École, 75011 Paris", "an address on one line from its menu")
        }

        // A person's page shows their papers, letters, budgets, sites and
        // ties: each kind changed elsewhere reads it again at once.
        function test_each_kind_of_theirs_reads_the_page_again() {
            person.personId = "p-lea"
            waitForRendering(person)
            const kinds = [mock.papersChanged, mock.lettersChanged, mock.moneyChanged, mock.sitesChanged, mock.linksChanged]
            for (let i = 0; i < kinds.length; ++i) {
                const reads = mock.pageReads
                kinds[i]()
                compare(mock.pageReads, reads + 1, "kind " + i)
            }
        }

        // A person's page closes by its ✕ at its top right (CardClose.qml). Edit at its top,
        // on your own page too since your details are changed there (my-profile, 12 December
        // 2026); the links toolbar fixed at its bottom (the light cards): its body stops above it.
        function test_a_person_s_page_closes_by_its_cross() {
            person.personId = ""
            person.personId = "p-lea"
            waitForRendering(person)
            compare(CardCheck.problems(person), [])
            verify(find(person, "personFoot").visible, "the links toolbar under a child's page")
            verify(find(person, "personEdit").visible, "Edit at its top")
            person.personId = "me"
            waitForRendering(person)
            verify(find(person, "personFoot").visible, "your own page has its toolbar too")
            verify(find(person, "personEdit").visible, "and Edit: your details")
            verify(!find(person, "personFoot").deletable, "you are never removed: Delete greyed")
            compare(CardCheck.problems(person), [])
            const body = find(person, "personBody"), foot = find(person, "personFoot")
            const gap = foot.mapToItem(person, 0, 0).y - body.mapToItem(person, 0, body.height).y
            verify(gap >= -1 && gap <= 16, "the body ends where the foot starts: " + gap)
            let closed = 0
            person.closeAsked.connect(() => closed++)
            CardCheck.all(person, c => c.visible === true && CardCheck.cross(c, "ui-close"))[0].clicked()
            compare(closed, 1, "the ✕ closes the page")
        }

        function test_your_own_page_has_no_switch_and_no_cards() {
            person.personId = "me"
            waitForRendering(person)
            verify(!find(person, "personAgents").visible, "you are always open, as before")
            verify(!find(person, "personLinkCard").visible, "no card to link to you")
            verify(find(person, "personAddPaper").visible)
            // A paper for them: its side card where you are, « Pour » set to them (side cards, step 5).
            const before = root.cards.length
            find(person, "personAddPaper").clicked()
            compare(root.cards.length, before + 1)
            const card = root.cards[root.cards.length - 1]
            compare([card.kind, card.making, card.fill.holder], ["paper", true, ["me"]])
            verify(find(person, "personFoot").visible, "your own page has Edit")
            verify(find(person, "personAddDetails").visible, "your details asked for, nothing said yet")
            verify(find(person, "personMore").visible)
        }

        // Your form: no relation, nothing required; a phone, a place with a word of your
        // own kept as typed, a line added, one filled from the card; Save gives every list.
        function test_your_form_with_its_lines() {
            mock.saved = []
            personForm.edit({ id: "me", me: true, name: "persons-you", form_name: "", full_name: "Alix Exemplaire", usual_name: "", relation: "me", born: "", lives_with: false, of: [], cards: ["c-me"],
                details: { phones: [{ id: "ph1", label: "mobile", value: "+33 6 00 00 00 01" }], emails: [], places: [{ id: "pl1", label: "Atelier", name: "Studio Exemple", lines: "1 rue de l'Exemple", postcode: "75011", city: "Paris", state: "", country: "FR" }] } })
            waitForRendering(personForm.contentItem)
            verify(!find(personForm.contentItem, "personRelation").visible, "you have no relation")
            find(personForm.contentItem, "personAdd:email").clicked()
            find(personForm.contentItem, "personFillFromCard").clicked()
            find(personForm.contentItem, "personSave").clicked()
            compare(mock.saved.length, 1)
            const edit = mock.saved[0]
            compare(edit.full_name, "Alix Exemplaire")
            compare(edit.phones.length, 2, "yours and the card's")
            compare(edit.phones[0].id, "ph1")
            compare(edit.phones[1].value, "+33 6 00 00 00 09")
            compare(edit.emails.length, 1, "a line added, empty: the backend leaves it out")
            compare(edit.emails[0].label, "personal")
            compare(edit.places[0].label, "Atelier", "a label of your own, as typed")
            compare(edit.places[0].id, "pl1")
            compare(edit.places[0].name, "Studio Exemple", "a place's own name kept")
            compare(edit.places[0].state, "")
        }

        // Your signature in your form: none kept, Save sends nothing of it; one taken from a scan, shown, sent with Save;
        // a picture with no ink said, the one kept left; taken out, sent as "".
        function test_your_signature_in_your_form() {
            mock.saved = []
            const me = { id: "me", me: true, name: "persons-you", form_name: "", full_name: "Alix Exemplaire", usual_name: "", relation: "me", born: "", lives_with: false, of: [], cards: [], details: { phones: [], emails: [], places: [], signature: "" } }
            personForm.edit(me)
            waitForRendering(personForm.contentItem)
            verify(find(personForm.contentItem, "personSignatureDraw").enabled && find(personForm.contentItem, "personSignatureScan").enabled)
            verify(!find(personForm.contentItem, "personSignature").visible, "none kept")
            find(personForm.contentItem, "personSave").clicked()
            verify(mock.saved[0].signature === undefined, "untouched: left as it is")
            personForm.edit(me)
            // As the scan's dialog does: a ticket now, the signature when its answer comes.
            personForm.scanTicket = formsStandIn.signatureFromFile("file:///stand-in/scan.jpg")
            verify(!find(personForm.contentItem, "personSignature").visible, "not before its answer")
            tryVerify(() => personForm.scanTicket === 0 && find(personForm.contentItem, "personSignature").visible, 2000, "shown before Save")
            personForm.scanTicket = formsStandIn.signatureFromFile("file:///stand-in/blank.jpg")
            tryCompare(personForm, "problem", "signature-no-ink", 2000)
            find(personForm.contentItem, "personSave").clicked()
            compare(mock.saved[1].signature, "data:image/png;base64,iVBORw0KGgo=", "the scan's, the blank one refused")
            personForm.edit(Object.assign({}, me, { details: { phones: [], emails: [], places: [], signature: "data:image/png;base64,iVBORw0KGgo=" } }))
            find(personForm.contentItem, "personSignatureTakeOut").clicked()
            find(personForm.contentItem, "personSave").clicked()
            compare(mock.saved[2].signature, "", "taken out")
        }

        // "Remove…" from a chip's menu: what points at Léa said first, given to you, then undone; you are never offered.
        function test_a_person_removed_with_undo() {
            mock.removed = []
            mock.undone = []
            household.askRemove("me")
            compare(mock.removed.length, 0)
            household.askRemove("p-lea")
            // The dialog is a popup of the household: its content found through the overlay.
            const overlay = household.Overlay.overlay
            tryVerify(() => find(overlay, "personRemovePoints") !== null && find(overlay, "personRemovePoints").visible, 2000)
            verify(find(overlay, "personRemovePoints").text.indexOf("person-remove-papers: 2") >= 0, find(overlay, "personRemovePoints").text)
            verify(find(overlay, "personRemoveToMe").checked)
            find(overlay, "personRemoveDo").clicked()
            compare(mock.removed, ["p-lea:true"])
            compare(household.removedLine, "person-removed-to-me")
            verify(find(household, "householdUndo").visible)
            find(household, "householdUndo").clicked()
            compare(mock.undone, ["1790000000000"])
            compare(household.removedUndo, "")
        }
    }
}
