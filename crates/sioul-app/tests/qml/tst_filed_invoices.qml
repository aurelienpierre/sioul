// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Budgets ▸ Invoices over every store (InvoicesTab.qml, InvoiceSameAsk.qml,
// InvoiceAlso.qml) and a filed invoice's card (FiledInvoicePane.qml), on a
// stand-in for Sioul that answers off the window's thread as the program does
// (`ask`, `actOff`), in the words the window really shows, English then
// French, in its own style (qml-test: styled): every invoice once, where it
// comes from and how else it came, what it lacks; issued and received told
// apart; « the same invoice? » and its two answers; the card, each field with
// how it was found, saved with what was checked, what is typed kept while the
// card is read again and saved when it is left; paid, disputed, removed; a
// file chosen or dropped; issuing held by a number given elsewhere. At a
// phone's 360 points nothing passes the edge. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    height: 800

    Theme {
        id: testTheme
    }

    // Made up: fictional names, example.org.
    readonly property string studio: "sioul:filed-invoice/0123456789abcdef0123456789abcdef"
    readonly property string scan: "sioul:filed-invoice/fedcba9876543210fedcba9876543210"
    function row(change) {
        return Object.assign({ key: "", draft: "", number: "", kind: "invoice", title: "", client: "", project: "", day: "2026-11-20", date: "Fri 20 Nov", year: "2026", due: "", total: "", status: "unpaid", standing: "sent", status_words: mock.text("invoice-standing-sent"), left: "", sent: "", outside: false, copy_of: "", direction: "issued", source: "", remarks: [], also: [], differs: [], says: [], to_complete: "", asks: false }, change)
    }
    function rows() {
        return [
            root.row({ key: "2026-014", number: "2026-014", title: "Invoice No. 2026-014", client: "Fernhill Library", total: "€990", also: [mock.text("invoice-also-filed")] }),
            root.row({ key: root.studio, filed: root.studio, number: "F-120", title: "Invoice No. F-120", client: "Print House", total: "€120.50", direction: "received", standing: "to-pay", status_words: mock.text("invoice-standing-to-pay"), source: "print.example.org", asks: true }),
            root.row({ key: root.scan, filed: root.scan, title: "scan-0042.jpg", day: "", date: "", year: "", direction: "unsaid", standing: "unknown", status: "other", status_words: mock.text("invoice-standing-unknown"), to_complete: mock.textWith("invoice-filed-to-complete", "fields", [mock.text("invoice-filed-field-number"), mock.text("invoice-filed-field-total")].join(", ")) })
        ]
    }
    function field(value, way) {
        return { value: value, raw: value, way: way || "", words: way ? mock.text("invoice-file-way-" + way) : "" }
    }
    function card(change) {
        return Object.assign({
            address: root.studio, title: "Invoice No. F-120", file_name: "F-120.pdf", from: mock.textWith("invoice-file-from", "source", "print.example.org"), mail: "", filed_on: mock.textWith("invoice-file-on", "day", "21 November 2026"),
            original: "kept", original_words: "", standing: "to-pay", status_words: mock.text("invoice-standing-to-pay"), remarks: [], total: "€120.50", who: "Print House", date: "20 November 2026",
            fields: { direction: root.field("received", "data"), kind: root.field("invoice", "data"), number: root.field("F-120", "text"), seller: root.field("Print House", "data"), buyer: root.field("Studio Lumen", "data"), day: root.field("2026-11-20", "text"), due: root.field("", ""), total: root.field("120.50", "data"), currency: root.field("EUR", "data") },
            me: "Studio Lumen", missing: [], to_complete: "", to_check: true, unread: ["Echéance : fin de mois"], others: true, confirm: "", disputed: false, own: false,
            acts: { paid: true, unpaid: false, disputed: true }, paid_on: "",
            ties: { client: { tie: "offered", items: [{ address: "c-1", name: "Print House" }] }, project: null, event: null, clients: true },
            about: { address: root.studio, also: [], said: [], questions: [root.question()], parted: [] }
        }, change || {})
    }
    function question() {
        return { one: root.studio, one_words: "Invoice No. F-120  ·  Print House  ·  €120.50  ·  Fri 20 Nov", other: "sioul:external-invoice/ledger/aa", other_words: "Invoice No. F120  ·  Print House  ·  €120.50  ·  from Ledger" }
    }

    QtObject {
        id: mock

        property string status: ""
        property var words: ({})
        property var asks: []
        property var acts: []
        property var cards: ({})
        property var questions: []
        property var refusal: ({})
        property var issueAnswer: ({})

        signal answered(string key, string answer)
        signal actedOff(string token, string answer)
        signal invoicesChanged
        signal moneyChanged

        // A key no language holds is a word missing from the window.
        function text(key) {
            if (mock.words[key] === undefined && /^(invoice|invoices|download|ui)-/.test(key))
                console.warn("no words for " + key)
            return mock.words[key] || key
        }
        function textWith(key, name, value) {
            return mock.text(key).replace("{ $" + name + " }", value)
        }
        function textArgs(key, args) {
            return mock.text(key)
        }
        function textCounted(key, n) {
            return mock.text(key)
        }
        function ask(kind, json) {
            mock.asks = mock.asks.concat([[kind, json]])
            return ""
        }
        function askSaid(kind, json) {
            return mock.ask(kind, json)
        }
        function actOff(token, act, json) {
            mock.acts = mock.acts.concat([{ token: token, act: act, asked: JSON.parse(json) }])
        }
        function viewDisplay(view) {
            return "{}"
        }
        function setViewDisplay(view, json) {
        }
        function grabFolder() {
            return "pictures"
        }
        function thingKinds() {
            return "[]"
        }
        function invoiceShown(number) {
            return JSON.stringify({ number: number, address: "sioul:invoice/" + number, kind: "invoice", title: "Invoice No. " + number, client: "Fernhill Library", project: "", date: "30 October 2026", due: "", total: "€990", currency: "EUR", status: "unpaid", status_words: "", left: 990, left_text: "990", left_words: "", sent: "", corrects: "", credit_notes: [], deducted_by: [], payments: [], lines: [], outside: [], older: false, acts: { paid: true, paid_back: false, credit: true, final: false, mail: true } })
        }
        function invoiceDraft(id) {
            return JSON.stringify({ id: id, revision: "r1", read_only: false, read_only_words: "", kind: "invoice", title: "Draft", copy_of: "", project: "", client: { ref: "", name: "", first: "", kind: "business", kind_words: "", country: "FR", country_name: "France", email: "", address: "", profile: "", contact: "" }, issue_day: "", period_from: "", period_to: "", period_default: true, terms_days: 30, end_of_month: false, due: "", order: "", language: "en", currency: "EUR", lines: [], set_aside: "", notes: [], legal: [], corrects: "", deposits: [], totals: [], required: [], said: [], preview: "", choices: { units: [], categories: [], rates: [], activities: [], languages: [], kinds: [] } })
        }
        function invoiceDraftRevision(id) {
            return "r1"
        }
        function issueInvoiceDraft(id, revision) {
            return JSON.stringify(mock.issueAnswer)
        }
        function leaveInvoiceDraft(id) {
            return ""
        }
        function invoiceClients(query) {
            return "[]"
        }
        function readNumber(text) {
            return "{}"
        }
        function readAmount(text, currency) {
            return "{}"
        }
        function setSetting(key, value) {
            return ""
        }
    }

    QtObject {
        id: fakeWindow

        property bool compact: false
        property var menuAt: null

        function openThing(item) {
        }
        function showNewMenu(item) {
        }
    }

    Component {
        id: tabComponent

        InvoicesTab {
            sioul: mock
            theme: testTheme
            window: fakeWindow
        }
    }

    TestCase {
        name: "FiledInvoices"
        when: windowShown

        property var tab: null

        function all(item, test, into) {
            const found = into || []
            if (!item)
                return found
            if (test(item))
                found.push(item)
            for (let i = 0; i < (item.children || []).length; ++i)
                all(item.children[i], test, found)
            if (item.contentItem && item.contentItem !== item && (item.children || []).indexOf(item.contentItem) < 0)
                all(item.contentItem, test, found)
            return found
        }
        function named(name) {
            return all(tab, i => i.objectName === name && i.visible)
        }
        function one(name) {
            const found = named(name)
            compare(found.length, 1, name)
            return found[0]
        }
        function over(name) {
            return all(tab.Overlay.overlay, i => i.objectName === name && i.visible)
        }

        function read(language) {
            const file = new XMLHttpRequest()
            file.open("GET", Qt.resolvedUrl("../../../sioul-core/locales/" + language + "/sioul.ftl"), false)
            file.send()
            const words = {}
            for (const line of file.responseText.split("\n")) {
                const at = /^([a-z0-9-]+) = (.*)$/.exec(line)
                if (at)
                    words[at[1]] = at[2]
            }
            mock.words = words
        }

        function initTestCase() {
            failOnWarning(/no words for/)
            failOnWarning(/TypeError|ReferenceError/)
            read("en")
        }

        function listAnswer() {
            return { rows: root.rows(), clients: ["Fernhill Library", "Print House"], years: ["2026"], statuses: [{ id: "sent", label: "sent" }, { id: "to-pay", label: "to pay" }], directions: [{ id: "issued", label: mock.text("invoice-file-direction-issued") }, { id: "received", label: mock.text("invoice-file-direction-received") }], questions: mock.questions, said: [], declares: true }
        }
        // What was asked last of `kind` is answered.
        function answer(kind, what) {
            const asked = mock.asks.filter(a => a[0] === kind)
            verify(asked.length > 0, kind + " was asked")
            mock.answered(kind + " " + asked[asked.length - 1][1], JSON.stringify(what))
        }
        function lastAct() {
            return mock.acts[mock.acts.length - 1]
        }
        function actAnswered(what) {
            mock.actedOff(lastAct().token, JSON.stringify(what || { problem: "" }))
        }

        function open(width) {
            root.width = width || 1000
            fakeWindow.compact = root.width < 480
            testTheme.compact = fakeWindow.compact
            tab = createTemporaryObject(tabComponent, root, { width: root.width, height: root.height })
            verify(tab)
            answer("invoices-list", listAnswer())
            waitForRendering(tab, 1000)
        }
        function openCard(change, width) {
            open(width)
            tab.openInvoice(root.studio)
            answer("filed-invoice", root.card(change))
            waitForRendering(tab, 1000)
        }

        function init() {
            failOnWarning(/no words for/)
            failOnWarning(/TypeError|ReferenceError/)
            mock.asks = []
            mock.acts = []
            mock.questions = []
            mock.status = ""
            mock.issueAnswer = {}
            read("en")
        }

        // Nothing wider than what holds it, no button's word cut.
        // What the head folds away stays laid out unseen: it is not on the page.
        function seen(item, inside) {
            for (let at = item; at && at !== inside; at = at.parent)
                if (at.opacity === 0)
                    return false
            return true
        }
        function fits(inside) {
            for (const item of all(inside, i => i.visible && i.width > 0 && i.height > 0 && seen(i, inside))) {
                const x = item.mapToItem(inside, 0, 0).x
                verify(x >= -1 && x + item.width <= inside.width + 1, (item.objectName || item) + " from " + x + ", " + item.width + " wide, in " + inside.width + (item.text ? " « " + item.text + " »" : ""))
            }
        }

        // Every invoice once, off the window's thread: what is shown stays while it is read again.
        function test_the_list_says_each_invoice_once() {
            open()
            compare(named("invoiceRow").length, 3)
            const words = all(tab, i => typeof i.text === "string" && i.visible).map(i => i.text)
            verify(words.some(t => t.indexOf("F-120") === 0 && t.indexOf("to pay") > 0 && t.indexOf("print.example.org") > 0), "where it stands, where it comes from")
            verify(words.some(t => t.indexOf("2026-014") === 0 && t.indexOf("also filed from a file") > 0), "how else it came")
            verify(words.some(t => t.indexOf("to complete: number, total") === 0), "what it lacks")
            mock.invoicesChanged()
            compare(named("invoiceRow").length, 3, "the list stays until the new reading comes")
            compare(mock.asks.filter(a => a[0] === "invoices-list").length, 2, "one reading a change")
            // The menu is Sioul's own rows'.
            compare(all(tab, i => i.Accessible && i.Accessible.name === mock.text("invoices-menu") && i.visible).length, 1)
        }

        // Issued and received told apart; the names are then a client's or a supplier's.
        function test_issued_and_received_are_told_apart() {
            open()
            const filter = one("invoicesDirectionFilter")
            compare(filter.options.map(o => o.text), ["Issued", "Received"])
            compare(one("invoicesClientFilter").name, "Client or supplier")
            filter.picked(["received"])
            compare(JSON.parse(mock.asks[mock.asks.length - 1][1]).direction, ["received"])
            tab.ask({ direction: [] })
            // None received: no such filter.
            answer("invoices-list", Object.assign(listAnswer(), { directions: [{ id: "issued", label: "Issued" }] }))
            compare(named("invoicesDirectionFilter").length, 0)
            compare(one("invoicesClientFilter").name, mock.text("view-filter-client"))
        }

        // « The same invoice? »: both named, both answers, one question at a time.
        function test_the_same_invoice_is_asked() {
            mock.questions = [root.question()]
            open()
            const ask = one("invoicesSame")
            compare(named("invoiceSameOne").map(l => l.text), [root.question().one_words, root.question().other_words])
            mouseClick(one("invoiceSameYes"))
            compare(lastAct().act, "filed-invoice")
            compare([lastAct().asked.verb, lastAct().asked.one, lastAct().asked.other], ["same", root.studio, "sioul:external-invoice/ledger/aa"])
            actAnswered({ problem: "These two stay apart" })
            verify(ask.visible && all(tab, i => i.text === "These two stay apart" && i.visible).length > 0, "refused, and why")
            mouseClick(one("invoiceSameNo"))
            compare(lastAct().asked.verb, "not-same")
            mock.questions = []
            actAnswered()
            answer("invoices-list", listAnswer())
            compare(named("invoicesSame").length, 0)
        }

        // The card: each field with how it was found; what is not sure said; Save says it checked.
        function test_the_card_is_checked_and_saved() {
            openCard()
            compare(one("filed-number").text, "F-120")
            compare(one("filed-number").Accessible.description, "read from its text, to check")
            verify(one("filed-received").checked && !one("filed-issued").checked)
            compare(named("filed-buyer").length, 0, "the other party alone")
            compare(one("filedUnread").text, "Not understood in this file:\nEchéance : fin de mois")
            compare(named("filedSaid").map(l => l.text), ["This PDF carries another invoice too: file that one apart."])
            verify(one("filedSave").enabled && one("filedCheckHelp").visible)
            mouseClick(one("filedSave"))
            compare([lastAct().asked.verb, lastAct().asked.address], ["save", root.studio])
            compare(lastAct().asked.fields, {})
            compare(lastAct().asked.checked, { number: "F-120", day: "2026-11-20" }, "what was read from its text is right")
            actAnswered()
            const said = root.card({ to_check: false })
            said.fields.number.way = "said"
            said.fields.day.way = "said"
            answer("filed-invoice", said)
            verify(!one("filedSave").enabled, "nothing left to save")
        }

        // What is typed stays while the card is read again, is sent alone as typed, and goes once saved.
        function test_what_is_typed_stays_until_it_is_saved() {
            openCard()
            const number = one("filed-number")
            number.forceActiveFocus()
            number.selectAll()
            keyClick(Qt.Key_9)
            compare(number.text, "9")
            answer("filed-invoice", root.card({ paid_on: "x" }))
            compare(number.text, "9", "read again meanwhile")
            mouseClick(one("filed-issued"))
            verify(one("filed-issued").checked && !one("filed-received").checked)
            compare(named("filed-buyer").length, 1, "its client")
            mouseClick(one("filedSave"))
            compare(lastAct().asked.fields, { number: "9", direction: "issued" })
            compare(lastAct().asked.checked, { day: "2026-11-20" })
            actAnswered({ problem: "not now" })
            compare([number.text, one("filedProblem").text], ["9", "not now"], "refused: nothing typed is lost")
            mouseClick(one("filedSave"))
            actAnswered()
            const saved = root.card()
            saved.fields.number = root.field("9", "said")
            saved.fields.direction = root.field("issued", "said")
            answer("filed-invoice", saved)
            compare([number.text, tab.unsaved()], ["9", false])
        }

        // Left with something typed: saved first, nothing else said checked; refused, the card stays once.
        function test_leaving_the_card_saves_what_was_typed() {
            openCard()
            const total = one("filed-total")
            total.forceActiveFocus()
            total.selectAll()
            keyClick(Qt.Key_7)
            verify(tab.unsaved())
            mouseClick(one("filedBack"))
            compare([lastAct().asked.verb, lastAct().asked.fields, lastAct().asked.checked], ["save", { total: "7" }, {}])
            actAnswered({ problem: "not an amount" })
            compare(one("filedProblem").text, "not an amount")
            compare(tab.filed, root.studio)
            const acts = mock.acts.length
            mouseClick(one("filedBack"))
            compare([mock.acts.length, tab.filed], [acts, ""], "left all the same")
            verify(one("invoicesList").visible)
        }

        // The keyboard: Enter in a field saves; each field and act is reached by Tab.
        function test_the_card_by_the_keyboard() {
            openCard()
            one("filed-number").forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(lastAct().asked.verb, "save")
            const reached = {}
            for (let i = 0; i < 60; ++i) {
                keyClick(Qt.Key_Tab)
                for (let item = root.Window.window.activeFocusItem; item; item = item.parent) {
                    if (item.objectName)
                        reached[item.objectName] = true
                }
            }
            for (const name of ["filed-seller", "filed-number", "filed-day", "filed-due", "filed-total", "filed-currency", "filed-kind", "filed-received", "filedSave", "filedOpen", "filedPaid", "filedDispute", "filedRemove", "filedProjectChoose"])
                verify(reached[name] === true, name + " by Tab")
        }

        // A number read on one you issued: yours or not; typed, no question.
        function test_a_number_read_is_confirmed() {
            openCard({ confirm: "F-120" })
            mouseClick(one("filedNumberMine"))
            compare([lastAct().asked.verb, lastAct().asked.mine], ["number", true])
            mouseClick(one("filedNumberNot"))
            compare(lastAct().asked.mine, false)
            const number = one("filed-number")
            number.forceActiveFocus()
            keyClick(Qt.Key_1)
            compare(named("filedConfirm").length, 0)
        }

        // Paid whole: its day and its means; then « Not paid after all ». Disputed, and back.
        function test_paid_and_disputed() {
            openCard()
            mouseClick(one("filedPaid"))
            tryVerify(() => over("invoicePaidSave").length === 1)
            compare(over("invoicePaidAmount").length, 0, "whole: no amount asked")
            waitForRendering(tab, 500)
            mouseClick(over("invoicePaidSave")[0])
            compare([lastAct().asked.verb, lastAct().asked.means], ["paid", "transfer"])
            verify(/^\d{4}-\d\d-\d\d$/.test(lastAct().asked.day))
            tryVerify(() => over("invoicePaidSave").length === 0)
            answer("filed-invoice", root.card({ acts: { paid: false, unpaid: true, disputed: true }, disputed: true }))
            compare(named("filedPaid").length, 0)
            waitForRendering(tab, 500)
            mouseClick(one("filedUnpaid"))
            compare(lastAct().asked.verb, "unpaid")
            compare(one("filedDispute").text, "No longer disputed")
            mouseClick(one("filedDispute"))
            compare([lastAct().asked.verb, lastAct().asked.on], ["disputed", false])
        }

        // Removed: one issued elsewhere with its number asks once more.
        function test_remove_asks_once_for_a_number_of_yours() {
            openCard()
            mouseClick(one("filedRemove"))
            compare([lastAct().asked.verb, lastAct().asked.confirmed], ["remove", false])
            actAnswered({ problem: "", ask: true })
            tryVerify(() => all(tab.Overlay.overlay, i => i.visible && typeof i.text === "string" && i.text.indexOf("under the number F-120") > 0).length > 0)
            all(tab.Overlay.overlay, i => i.visible && i.text === "Remove" && i.clicked !== undefined)[0].clicked()
            compare(lastAct().asked.confirmed, true)
            actAnswered()
            compare(tab.filed, "")
        }

        // The client offered by its name, tied; the original opened; a mail's own button.
        function test_its_client_its_original_its_mail() {
            openCard({ mail: "mid:one@example.org" })
            verify(one("filedMail").visible)
            mouseClick(one("filedOpen"))
            compare(lastAct().asked.verb, "original")
            one("filedClientTie").clicked()
            compare([lastAct().asked.verb, lastAct().asked.value], ["client", "c-1"])
            answer("filed-invoice", root.card({ ties: { client: { tie: "hand", items: [{ address: "c-1", name: "Print House" }] }, project: { address: "sioul:project/p", name: "The leaflet" }, event: null, clients: true }, original: "missing", original_words: "its original is not on this device" }))
            compare(named("filedOpen").length, 0, "nothing to open")
            compare(named("filedSaid")[0].text, "its original is not on this device")
            one("filedProjectUntie").clicked()
            compare([lastAct().asked.verb, lastAct().asked.value], ["untie-project", "sioul:project/p"])
        }

        // A file chosen or dropped: filed, and its card opens; one not kept says why.
        function test_a_file_is_filed_from_here() {
            open()
            compare(one("invoicesHead").moreActions.map(a => a.objectName), ["invoicesDeclaration", "invoicesFile"])
            tab.fileInvoices(["file:///stand-in/F-120.pdf"])
            compare([lastAct().act, lastAct().asked.files], ["invoice-file", ["file:///stand-in/F-120.pdf"]])
            const acts = mock.acts.length
            tab.fileInvoices(["file:///stand-in/two.pdf"])
            compare(mock.acts.length, acts, "one filing at a time")
            actAnswered({ address: root.studio, problem: "" })
            compare(tab.filed, root.studio)
            tab.back()
            tab.fileInvoices(["file:///stand-in/notes.txt"])
            actAnswered({ address: "", problem: "notes.txt: not filed" })
            compare([tab.filed, tab.problem], ["", "notes.txt: not filed"])
        }

        // Beside one of Sioul's own: how else it came, taken apart; what was said apart, taken back.
        function test_an_own_invoice_says_how_else_it_came() {
            open()
            tab.openInvoice("2026-014")
            answer("invoice-line", { address: "sioul:invoice/2026-014", also: [{ address: root.studio, words: "also filed from a file" }], said: ["its filed copy says €900"], questions: [], parted: [{ address: root.scan, words: "scan-0042.jpg" }] })
            mouseClick(one("invoiceApart"))
            compare([lastAct().asked.verb, lastAct().asked.one, lastAct().asked.other], ["not-same", "sioul:invoice/2026-014", root.studio])
            compare(one("invoiceBeside").text, "its filed copy says €900")
            mouseClick(one("invoiceAfterAll"))
            compare([lastAct().asked.verb, lastAct().asked.other], ["same", root.scan])
        }

        // Issuing held by a number given elsewhere: two answers, then Issue is yours to press again.
        function test_issuing_held_by_a_number_given_elsewhere() {
            open()
            tab.openDraft("20261120-090000-abcdef")
            const editor = tab.editor
            mock.issueAnswer = { error: "held", number_held: { address: root.studio, number: "2026-015", file: "F-120.pdf", draft: "sioul:invoice-draft/20261120-090000-abcdef" } }
            editor.issueNow()
            compare(editor.problem, "held")
            one("invoiceHeldSame").clicked()
            compare([lastAct().asked.verb, lastAct().asked.one, lastAct().asked.other], ["same", "sioul:invoice-draft/20261120-090000-abcdef", root.studio])
            actAnswered()
            compare([named("invoiceNumberHeld").length, editor.problem, mock.status], [0, "", mock.text("invoice-held-again")])
            editor.issueNow()
            one("invoiceHeldNotMine").clicked()
            compare([lastAct().asked.verb, lastAct().asked.address, lastAct().asked.mine], ["number", root.studio, false])
            actAnswered({ problem: "not now" })
            compare([named("invoiceNumberHeld").length, editor.problem], [1, "not now"])
        }

        // At a phone's 360 points, in both languages: nothing passes the edge, on the list and on the card.
        function test_it_fits_a_phone_data() {
            return [{ tag: "en" }, { tag: "fr" }]
        }
        function test_it_fits_a_phone(data) {
            read(data.tag)
            mock.questions = [root.question()]
            openCard({ confirm: "F-120", mail: "mid:one@example.org", to_complete: mock.textWith("invoice-filed-to-complete", "fields", "total") }, 360)
            fits(one("filedInvoicePane"))
            tab.back()
            waitForRendering(tab, 1000)
            fits(one("invoicesList"))
        }
    }
}
