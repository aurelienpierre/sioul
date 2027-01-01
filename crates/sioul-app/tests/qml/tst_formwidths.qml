// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Every form a person fills to make or change a thing, and the dialogs that
// remain on the one frame (card-unity step 15), stay inside their own dialog: on a phone (412 × 891) and on a computer (1280 × 900), in French
// and in English, with its optional rows shown. A check box, a switch or a
// label that does not wrap keeps its own width in a layout, and the layout is
// then at least that wide: « Nouveau projet » ended about 100 points past its
// right edge in French, the page behind showing through between its fields.
// The words are the catalogs' own
// (crates/sioul-core/locales/<lang>/sioul.ftl, read as the files they are),
// on a stand-in for Sioul that answers each call with little data. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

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
    // joined; one that chooses among forms, its default form.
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
            } else if (key !== "" && /->$/.test(words[key]) && /^\s+\*\[[a-z0-9]+\] [^{]*$/.test(line)) {
                // One that chooses among forms: its default form, as a form shows one.
                words[key] = line.replace(/^\s+\*\[[a-z0-9]+\] /, "")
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
        function routines() { return "[]" }
        function readAmount(text, currency) { return JSON.stringify({ ok: false, value: 0, words: "" }) }
        function textCounted(key, n) { return mock.text(key).replace(/\{ *\$n *\}/g, String(n)) }
        function bitwardenState() { return JSON.stringify({ configured: false }) }
        function appPasswordFor(address) { return "{}" }
        function taskSupplies(uid) { return JSON.stringify({ used: [], planned: [{ id: "s", quantity: 2 }], choices: [{ id: "s", name: "Un article au nom assez long pour la ligne", unit: "pièce" }], resupply: false }) }
        function viewFlag(name) { return false }
        function personAct(token, act, args) { return "" }
        function extensionCredentials(token, json) { return "" }
        function readHours(text) { return JSON.stringify({ days: [], short: text }) }
        function calendarFileKnown(id) { return "[]" }
        function closeCalendarFile() {}
        function calendars() { return JSON.stringify([{ id: "a", name: "Un agenda au nom assez long · sur cet appareil seulement", color: null, senders: [], from: "" }, { id: "b", name: "Un autre · nuage.exemple", color: null, senders: [], from: "" }]) }
        function zoneName() { return "Europe/Paris" }
        function forYouFalls(start, end, clock) { return "" }
        function clockLine(start, end, clock) { return "" }
        function ownReminderChoices(current, leave) { return JSON.stringify({ chips: [{ label: "15 minutes avant, qui sonne", own: { when: "before", minutes: 15, how: "ring" } }], offers: [{ label: "Une heure avant", own: { when: "before", minutes: 60, how: "tell" } }] }) }
        function reminderChoices(current) { return JSON.stringify([{ id: "", label: "Comme d'habitude, une fois avant de partir" }]) }
        function pauseSources() { return JSON.stringify([{ id: "v", name: "Les vacances scolaires d'une zone au nom assez long" }]) }
    }

    // The window, its language a locale (a date's field reads its days' names there).
    QtObject {
        id: localeWindow

        property var sioulLocale: Qt.locale("fr_FR")
    }

    // The window's few properties a form reads.
    QtObject {
        id: windowMock

        property string sioulLocale: mock.text("qt-locale")
        function openDraft(key) {}
        property var pdfForms: null
        function hasForm(address) { return false }
    }

    Component { id: bankMade; BankAccountDialog { sioul: mock; theme: testTheme } }
    Component { id: reserveMade; ReserveDialog { sioul: mock; theme: testTheme } }
    Component { id: medicineMade; MedicineDialog { sioul: mock; theme: testTheme } }
    Component { id: prescriptionMade; PrescriptionDialog { sioul: mock; theme: testTheme } }
    Component { id: routinesMade; RoutinesDialog { sioul: mock; theme: testTheme; window: windowMock } }
    // The dialogs that remain, on the one frame (card-unity step 15): a question, a folder's name,
    // which times, categories, a project closed, an invoice's credit, payment and deposit, a letter's dates.
    // Each is measured on both edges, with a phone's theme under 720 points, at 360 too in French.
    Component { id: confirmMade; ConfirmDialog { sioul: mock; theme: testTheme } }
    Component { id: treeMade; TreeDialog { sioul: mock; theme: testTheme } }
    Component { id: whichMade; WhichTimes { sioul: mock; theme: testTheme } }
    Component { id: tagsMade; TagsDialog { sioul: mock; theme: testTheme } }
    Component { id: projectCloseMade; ProjectCloseDialog { sioul: mock; theme: testTheme } }
    Component { id: creditMade; InvoiceCreditDialog { sioul: mock; theme: testTheme } }
    Component { id: paidMade; InvoicePaidDialog { sioul: mock; theme: testTheme } }
    Component { id: depositMade; InvoiceDepositDialog { sioul: mock; theme: testTheme } }
    Component { id: letterDatesMade; LetterDatesForm { sioul: mock; theme: testTheme } }
    // Review 96 R96-4: the file-level dialogs a stand-in can open.
    Component { id: doneMade; DoneDialog { sioul: mock; theme: testTheme; window: windowMock } }
    Component { id: needDayMade; NeedDayForm { sioul: mock; theme: testTheme } }
    Component { id: suppliesUsedMade; SuppliesUsed { sioul: mock; theme: testTheme } }
    Component { id: passwordMade; AccountPassword { sioul: mock; theme: testTheme } }
    Component { id: eventMade; EventDialog { sioul: mock; theme: testTheme } }
    Component { id: serversMade; AccountServers { sioul: mock; theme: testTheme } }
    Component { id: signInMade; ExtensionSignIn { sioul: mock; theme: testTheme } }
    Component { id: lineMade; LineDialog { sioul: mock; theme: testTheme; window: localeWindow } }
    Component { id: hoursMade; OpeningHoursForm { sioul: mock; theme: testTheme } }
    Component { id: calendarFileMade; CalendarFileDialog { sioul: mock; theme: testTheme } }
    Component { id: timeExportMade; TimeExport { sioul: mock; theme: testTheme; window: windowMock; projects: [{ id: "p", title: "Un projet au long titre pour un client" }] } }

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
                // Past the left edge too: a foot's buttons pushed out by a long main action (review 96 R96-1).
                if (at.x < -1)
                    out.push(named(item) + " starts at " + Math.round(at.x))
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
            { name: "bank account", made: bankMade, show: d => d.edit(null) },
            { name: "reserve", made: reserveMade, show: d => d.edit(null) },
            { name: "medicine", made: medicineMade, show: d => d.edit(null, []) },
            { name: "prescription", made: prescriptionMade, show: d => d.edit(null) },
            { name: "routines", made: routinesMade, show: d => d.show() },
            { name: "question", made: confirmMade, show: d => d.ask("Supprimer ce dossier et tout ce qu'il contient ?", long, "Supprimer pour de bon") },
            { name: "folder", made: treeMade, show: d => d.ask("make", "", "") },
            { name: "which times", made: whichMade, show: d => d.ask("Une réunion qui revient chaque semaine", long) },
            { name: "categories", made: tagsMade, show: d => d.edit("Catégories d'une chose au long titre", "task", ["un", "deux"], () => "") },
            { name: "project closed", made: projectCloseMade, show: d => d.ask({ id: "p", title: "Un projet au long titre pour un client", state: "open", open_tasks: 3 }, "archived") },
            { name: "credit note", made: creditMade, show: d => d.ask({ title: "Facture 2026-014", lines: [{ description: long, time: "3 h", amount: "240,00 €" }] }) },
            { name: "invoice paid", made: paidMade, show: d => d.ask({ title: "Facture 2026-014", kind: "invoice", currency: "EUR", left_text: "240,00" }) },
            { name: "deposit", made: depositMade, show: d => d.ask("p") },
            { name: "letter's dates", made: letterDatesMade, show: d => d.edit("l", { deadline: "2027-01-15", appointment: "", time: "" }) },
            { name: "done", made: doneMade, show: d => d.show({ put_away: "Le dossier de la banque", first: { text: long }, did: [long], rest: [], leave: [], starts_with: "", deadline: null }) },
            { name: "need's day", made: needDayMade, show: d => d.edit("add", { date: "2026-12-28", title: "Lundi 28 décembre", today: false }, null) },
            { name: "supplies used", made: suppliesUsedMade, show: d => d.ask("t") },
            { name: "event", made: eventMade, show: d => { d.edit("", "2096-10-01"); d.moreShown = true; const again = find(d.contentItem, "eventRepeat"); again.currentIndex = 2; find(d.contentItem, "eventRepeatEnds").currentIndex = 2 } },
            { name: "servers", made: serversMade, show: d => d.ask({ id: "a", address: "une.adresse.assez.longue@exemple.org", host: "imap.exemple.org", port: 993, security: "tls", login: "une.adresse.assez.longue@exemple.org", smtp_host: "envoi.exemple.org", smtp_port: 587, smtp_security: "starttls" }) },
            { name: "password", made: passwordMade, show: d => d.ask({ id: "a", address: "une.adresse.assez.longue@exemple.org", host: "imap.exemple.org", login: "une.adresse.assez.longue@exemple.org", password_wanted: true, status: long, status_error: true }) },
            { name: "sign-in", made: signInMade, show: d => d.show({ id: "e", name: "Une extension au nom long", make: "", fields: [{ kind: "text", label: "Identifiant", help: long, masked: false }, { kind: "password", label: "Mot de passe", help: "", masked: true }] }) },
            { name: "time export", made: timeExportMade, show: d => d.begin("p") },
            { name: "budget line", made: lineMade, show: d => d.begin({ uri: "sioul:budget/b", day: "2026-12-28", value: -12.4, label: long }) },
            { name: "opening hours", made: hoursMade, show: d => d.edit("/books/hall.vcf", { name: "La mairie d'une ville au nom assez long", open: null, phone: null, note: long }) },
            { name: "calendar file", made: calendarFileMade, show: d => d.show(JSON.stringify({ events: [{ uid: "u", title: long, when: "lundi 28 décembre 2026, 9 h 00 – 10 h 00", place: "Une salle au nom long", organizer: "quelqu'un@exemple.org", there: [], notes: long }], calendars: [{ id: "c", name: "Un agenda au nom assez long" }], categories: [] })) }
        ]

        // Every form's fields typed in, key by key: none loses the keyboard nor its words.
        // A password typed never waits in the form for its next asking.
        function test_a_sign_in_asked_again_is_empty() {
            const form = createTemporaryObject(signInMade, root)
            const asked = { id: "e", name: "Une extension", make: "", fields: [{ kind: "password", label: "Mot de passe", help: "", masked: true }] }
            form.show(asked)
            tryVerify(() => form.opened)
            form.fieldAt(0).forceActiveFocus()
            const field = form.fieldAt(0)
            const first = walkFor(field)
            first.text = "secret"
            compare(field.value(), "secret")
            form.close()
            tryVerify(() => !form.visible)
            form.show(JSON.parse(JSON.stringify(asked)))
            tryVerify(() => form.opened)
            compare(form.fieldAt(0).value(), "")
        }
        function walkFor(item) {
            if (item instanceof TextField)
                return item
            for (const child of item.children) {
                const found = walkFor(child)
                if (found !== null)
                    return found
            }
            return null
        }

        function test_typing_keeps_every_field_data() {
            return cases.map(one => ({ tag: one.name, made: one.made, show: one.show }))
        }
        function test_typing_keeps_every_field(data) {
            testTheme.compact = true
            testTheme.touch = true
            frame.width = 412
            frame.height = 891
            const dialog = createTemporaryObject(data.made, root, { parent: frame })
            data.show(dialog)
            if (!dialog.opened)
                dialog.open()
            tryVerify(() => dialog.opened)
            compare(FormWalk.typeInAll(this, () => [dialog.contentItem]).lost, [])
            dialog.close()
        }

        function run(lang, width, height) {
            mock.words = lang === "fr" ? root.french : root.english
            // A phone's theme under 720 points: its gaps and paddings, its finger-sized buttons.
            testTheme.compact = width < 720
            testTheme.touch = width < 720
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

        // The narrowest phone: a removal that names someone still keeps both its buttons inside.
        function test_french_on_a_small_phone() {
            run("fr", 360, 780)
        }
    }
}
