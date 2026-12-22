// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Every form a person fills to make or change a thing stays inside its own
// dialog: on a phone (412 × 891) and on a computer (1280 × 900), in French
// and in English, with its optional rows shown. A check box, a switch or a
// label that does not wrap keeps its own width in a layout, and the layout is
// then at least that wide: « Nouveau projet » ended about 100 points past its
// right edge in French, the page behind showing through between its fields
// (side-cards/design.md §1.3). The words are the catalogs' own
// (crates/sioul-core/locales/<lang>/sioul.ftl, read as the files they are),
// on a stand-in for Sioul that answers each call with little data. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1280
    height: 900

    Theme {
        id: testTheme
    }

    // The window a dialog is laid over, at the size a case gives it.
    Item {
        id: frame

        width: 1280
        height: 900
    }

    // A catalog's simple messages: `key = value`, a value on the next indented lines
    // joined; attributes and variants left as written (they only make words longer).
    function catalog(lang) {
        const file = new XMLHttpRequest()
        file.open("GET", Qt.resolvedUrl("../../../sioul-core/locales/" + lang + "/sioul.ftl"), false)
        file.send()
        const words = {}
        let key = ""
        for (const line of file.responseText.split("\n")) {
            const said = /^([a-z0-9][a-z0-9-]*) = ?(.*)$/.exec(line)
            if (said) {
                key = said[1]
                words[key] = said[2]
            } else if (key !== "" && /^\s+[^.\s*[]/.test(line) && words[key] === "") {
                words[key] = line.trim()
            } else if (!/^\s/.test(line)) {
                key = ""
            }
        }
        return words
    }

    readonly property var french: catalog("fr")
    readonly property var english: catalog("en")

    // Sioul as a form sees it: words from the catalog of `lang`, and little data.
    QtObject {
        id: mock

        property var words: root.french

        function text(key) {
            const said = mock.words[key]
            return said === undefined ? key : said
        }
        function textWith(key, name, value) {
            return mock.text(key).replace(new RegExp("\\{ *\\$" + name + " *\\}", "g"), value)
        }
        function textArgs(key, args) {
            let said = mock.text(key)
            const given = JSON.parse(args)
            for (const name in given)
                said = said.replace(new RegExp("\\{ *\\$" + name + " *\\}", "g"), String(given[name]))
            return said
        }
        function settings(view) { return "[]" }
        function household() { return JSON.stringify({ persons: [{ id: "a", name: "Une personne de la maison" }] }) }
        function papers() { return JSON.stringify({ kinds: [{ id: "id", name: "Pièce d'identité" }], persons: [], rows: [] }) }
        function chosenName(url) { return url }
        function thingKinds() { return "[]" }
        function searchThings(query, kind, from) { return "[]" }
        function uriOf(kind, id) { return "sioul:" + kind + "/" + id }
        function linkThings(a, b) { return "" }
        function projectRows() { return JSON.stringify([{ id: "p", title: "Un projet au long titre pour un client", for_client: true }]) }
        function taskChoices(project) { return "[]" }
        function zoneOffset() { return 60 }
        function personCardDetails(id) { return "{}" }
        function clientProfile(reference) { return "{}" }
        function routines() { return "[]" }
        function sitePresets(country, region) { return "[]" }
        function siteList() { return "[]" }
        function sitePerson(site) { return "" }
        function supplyFields() { return "[]" }
        function supplyCard(id) { return "{}" }
        function saveProject(id, edit) { return "" }
    }

    // The window's few properties a form reads.
    QtObject {
        id: windowMock

        property string sioulLocale: mock.text("qt-locale")
        property var pdfForms: null
        function hasForm(address) { return false }
    }

    Component { id: projectMade; ProjectDialog { sioul: mock; theme: testTheme } }
    Component { id: movementMade; MovementDialog { sioul: mock; theme: testTheme } }
    Component { id: budgetMade; BudgetDialog { sioul: mock; theme: testTheme } }
    Component { id: timeMade; TimeDialog { sioul: mock; theme: testTheme } }
    Component { id: bankMade; BankAccountDialog { sioul: mock; theme: testTheme } }
    Component { id: reserveMade; ReserveDialog { sioul: mock; theme: testTheme } }
    Component { id: paperMade; PaperDialog { sioul: mock; theme: testTheme; window: windowMock } }
    Component { id: contractMade; ContractDialog { sioul: mock; theme: testTheme; window: windowMock } }
    Component { id: medicineMade; MedicineDialog { sioul: mock; theme: testTheme } }
    Component { id: prescriptionMade; PrescriptionDialog { sioul: mock; theme: testTheme } }
    Component { id: clientMade; ClientProfileDialog { sioul: mock; theme: testTheme } }
    Component { id: routinesMade; RoutinesDialog { sioul: mock; theme: testTheme } }
    Component { id: personMade; PersonDialog { sioul: mock; theme: testTheme; window: windowMock } }
    Component { id: supplyMade; SupplyCard { sioul: mock; theme: testTheme; window: windowMock } }
    Component { id: siteMade; SiteEditDialog { sioul: mock; theme: testTheme } }

    TestCase {
        name: "FormWidths"
        when: windowShown

        readonly property string long: "Une phrase assez longue pour remplir une ligne entière du formulaire et la suivante aussi, sans jamais la dépasser."

        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            for (const kid of item.children || []) {
                const found = find(kid, name)
                if (found)
                    return found
            }
            return item.contentItem && item.contentItem !== item ? find(item.contentItem, name) : null
        }

        function walk(item, found) {
            if (!item || item.visible === false)
                return found
            found.push(item)
            for (const kid of item.children || [])
                walk(kid, found)
            if (item.contentItem && item.contentItem !== item && (item.children || []).indexOf(item.contentItem) < 0)
                walk(item.contentItem, found)
            return found
        }

        function named(item) {
            const kind = String(item).split("(")[0].split("_QML")[0]
            return kind + (item.objectName ? " " + item.objectName : "") + (item.text ? " « " + String(item.text).slice(0, 50) + " »" : "")
        }

        // What ends past the right edge of `box` (a dialog's body or its foot), in words.
        function past(box) {
            const out = []
            if (!box)
                return out
            const edge = box.width + 1
            for (const item of walk(box, [])) {
                if (item === box || item.width <= 0 || item.height <= 0)
                    continue
                const at = item.mapToItem(box, 0, 0)
                if (at.x + item.width > edge)
                    out.push(named(item) + " ends at " + Math.round(at.x + item.width) + " of " + Math.round(box.width))
            }
            return out
        }

        // Opens `made` over a window `width` wide, lets `show` open it with every row shown, and
        // checks what is inside.
        function check(label, made, show) {
            const dialog = createTemporaryObject(made, root, { parent: frame })
            verify(dialog !== null, label + ": made")
            if ("problem" in dialog)
                dialog.problem = ""
            show(dialog)
            if ("problem" in dialog)
                dialog.problem = long
            if (!dialog.opened)
                dialog.open()
            tryVerify(() => dialog.opened, 2000, label + ": opened")
            wait(30)
            verify(dialog.width <= frame.width, label + ": the dialog fits the window (" + dialog.width + " of " + frame.width + ")")
            const out = past(dialog.contentItem).concat(past(dialog.footer))
            compare(out.join("; "), "", label + ": nothing past the dialog's edge")
            dialog.close()
        }

        readonly property var cases: [
            {
                name: "project, new, for a client",
                made: projectMade,
                show: d => {
                    d.edit("", null, { title: "Un projet" })
                    find(d.contentItem, "projectForClient").checked = true
                }
            },
            {
                name: "project, waiting",
                made: projectMade,
                show: d => d.edit("p1", { title: "Un projet", for_client: true, client: "Un client", rate: 50, budget: "", state: "waiting", area: "work", outcome: "Fini", waiting_for: "Une réponse", look_again: "2027-01-04", record: "notes/projet.md", ai: true }, null)
            },
            {
                name: "movement, recurring",
                made: movementMade,
                show: d => {
                    d.budgets = [{ id: "b", title: "Courses" }]
                    d.begin("b")
                    d.choosing = true
                    d.recurring = true
                }
            },
            {
                name: "movement, once with more",
                made: movementMade,
                show: d => {
                    d.budgets = [{ id: "b", title: "Courses" }]
                    d.accounts = [{ id: "c", title: "Compte courant" }]
                    d.begin("b")
                    d.choosing = true
                    d.more = true
                }
            },
            { name: "budget", made: budgetMade, show: d => d.edit("", null, null) },
            { name: "time spent", made: timeMade, show: d => d.begin("p", "") },
            { name: "bank account", made: bankMade, show: d => d.edit(null) },
            { name: "reserve", made: reserveMade, show: d => d.edit(null) },
            { name: "paper", made: paperMade, show: d => d.begin("", "", "", [], "") },
            { name: "contract", made: contractMade, show: d => d.begin("") },
            { name: "medicine", made: medicineMade, show: d => d.edit(null, []) },
            { name: "prescription", made: prescriptionMade, show: d => d.edit(null) },
            { name: "client", made: clientMade, show: d => d.edit("") },
            { name: "routines", made: routinesMade, show: d => d.show() },
            { name: "person", made: personMade, show: d => d.begin("Une personne", "", "", [], "") },
            { name: "supply", made: supplyMade, show: d => d.begin({ title: "Farine de blé T65" }) },
            { name: "site", made: siteMade, show: d => d.begin(null) }
        ]

        function run(lang, width, height) {
            mock.words = lang === "fr" ? root.french : root.english
            frame.width = width
            frame.height = height
            for (const one of cases)
                check(one.name + " (" + lang + ", " + width + ")", one.made, one.show)
        }

        function test_the_catalogs_are_read() {
            verify(Object.keys(root.french).length > 1000, "French read")
            verify(Object.keys(root.english).length > 1000, "English read")
            compare(root.french["qt-locale"], "fr_FR")
        }

        function test_french_on_a_phone() {
            run("fr", 412, 891)
        }

        function test_english_on_a_phone() {
            run("en", 412, 891)
        }

        function test_french_on_a_computer() {
            run("fr", 1280, 900)
        }

        function test_english_on_a_computer() {
            run("en", 1280, 900)
        }
    }
}
