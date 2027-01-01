// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Money ▸ Invoices (InvoicesTab.qml, InvoiceEditor.qml, the Paid…, Credit
// note… and Deposit invoice… dialogs; docs/
// projects.md, "Invoices in the window"), on a stand-in for Sioul: every
// draft and invoice with where it stands in words, the filters asking the
// core; New opening the editor; the editor sending what is typed (a line's
// words after the typing stops, a line added with no place of its own), the
// lines from time folded, Issue waiting while something required is
// missing; an issued invoice's pane with Paid… (today, by transfer, what is
// left), Credit note… (all lines, or those ticked), Write the mail; a
// deposit invoice by a share; a client's profile read and saved; at a
// phone's 360 points nothing passes the edge. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 1000
    height: 800

    Theme {
        id: testTheme
    }

    // Made up: fictional clients, example.org.
    readonly property var rows: [
        { key: "draft:20261117-090000-abcdef", draft: "20261117-090000-abcdef", number: "", kind: "invoice", title: "Draft invoice", client: "Studio Lumen", project: "The new site", day: "2026-11-17", date: "Tue 17 Nov", year: "2026", total: "€1,320", status: "draft", status_words: "draft", left: "", sent: "", outside: false, copy_of: "" },
        { key: "2026-014", draft: "", number: "2026-014", kind: "invoice", title: "Invoice No. 2026-014", client: "Fernhill Library", project: "", day: "2026-10-30", date: "Fri 30 Oct", year: "2026", total: "€990", status: "unpaid", status_words: "not paid yet", left: "", sent: "sent on Mon 2 Nov", outside: false, copy_of: "" },
        { key: "2026-013", draft: "", number: "2026-013", kind: "invoice", title: "Invoice No. 2026-013", client: "Silkworks Studio", project: "", day: "2026-10-12", date: "Mon 12 Oct", year: "2026", total: "€600", status: "partly-paid", status_words: "partly paid", left: "€200 left to pay", sent: "", outside: true, copy_of: "" }
    ]
    readonly property var lines: [
        { id: "l1", from: 0, description: "Site map", details: "", quantity: 90, unit: "MIN", unit_words: "Minutes", price: 55, discount: 0, nature: "service", activity: "", own_tax: false, category: "E", rate: 0, exemption: "", time: true, time_words: "1 h 30", amount: "€82.50", tax_words: "Exempt from VAT" },
        { id: "l2", from: 1, description: "Printing", details: "", quantity: 2, unit: "C62", unit_words: "Units", price: 30, discount: 0, nature: "goods", activity: "", own_tax: false, category: "E", rate: 0, exemption: "", time: false, time_words: "", amount: "€60", tax_words: "Exempt from VAT" }
    ]
    function draftView(required) {
        return { id: "20261117-090000-abcdef", revision: mock.revision, read_only: mock.readOnly, read_only_words: mock.readOnly ? "invoice-draft-newer" : "", kind: "invoice", title: "Draft invoice", copy_of: "", project: "The new site", client: { ref: "sioul:contact/lumen", name: "Studio Lumen", first: "Studio Lumen", kind: "business", kind_words: "A business", country: "FR", country_name: "France", email: "billing@example.org", address: "", profile: "p1", contact: "lumen" }, issue_day: "17 November 2026", period_from: mock.period ? mock.period[0] : "2026-11-17", period_to: mock.period ? mock.period[1] : "2026-11-17", period_default: true, terms_days: 30, end_of_month: false, due: "17 December 2026", order: "", language: "en", currency: "EUR", lines: mock.otherLines || root.lines, set_aside: "", notes: [], legal: ["VAT not applicable, art. 293 B of the French tax code"], corrects: "", deposits: [], totals: [{ label: "Total", amount: "€142.50" }, { label: "Amount due", amount: "€142.50", last: true }], required: required, said: ["This invoice’s PDF will carry no Factur-X data yet."], preview: "<p>Draft invoice</p>", choices: { units: [{ code: "HUR", label: "Hours" }, { code: "C62", label: "Units" }], categories: [{ code: "S", label: "VAT at a rate" }, { code: "E", label: "Exempt from VAT" }], rates: [], activities: [], languages: [{ id: "en", label: "English" }, { id: "fr", label: "French" }], kinds: [{ id: "business", label: "A business" }, { id: "consumer", label: "A person" }, { id: "public", label: "A public body" }] } }
    }
    // An external invoice (an extension's, issued at a service): read only, its source on its row.
    readonly property var externalRow: ({ key: "sioul:external-invoice/ledger/0123456789abcdef0123456789abcdef", external: "sioul:external-invoice/ledger/0123456789abcdef0123456789abcdef", source: "Ledger", draft: "", number: "F-2026-0042", kind: "invoice", title: "Invoice No. F-2026-0042", client: "Marie Exemple", project: "", day: "2026-11-20", date: "Fri 20 Nov", year: "2026", total: "€120", status: "unpaid", status_words: "not paid yet", left: "", sent: "", outside: false, gone: false, from: "From Ledger, read only", copy_of: "", read_only: true })
    readonly property var externalShown: ({ address: "sioul:external-invoice/ledger/0123456789abcdef0123456789abcdef", source: "Ledger", title: "Invoice No. F-2026-0042", from: "From Ledger, read only", keeps: "Ledger keeps this invoice.", number: "F-2026-0042", label: "Massages", customer: "Marie Exemple", date: "20 November 2026", due: "20 December 2026", total: "€120", before_tax: "€100", tax: "€20", status: "unpaid", status_words: "not paid yet", left_words: "", gone: false, has_file: true, lines: [{ label: "Massage", description: "One hour", quantity: "2", unit_price: "€50", amount: "€100", vat: "20%" }], client: { tie: "found", items: [{ address: "c-marie", name: "Marie Exemple" }] }, contact: "card-marie", project: { tie: "offered", items: [{ address: "sioul:project/massages", name: "Massages" }, { address: "sioul:project/workshops", name: "Workshops" }] }, event: { tie: "none", items: [] }, others: [], conflicts: ["Its number has the shape of yours: Sioul never gives a number it holds."], note: "" })
    readonly property var shownInvoice: ({ number: "2026-013", kind: "invoice", title: "Invoice No. 2026-013", client: "Silkworks Studio", project: "", date: "12 October 2026", due: "11 November 2026", total: "€600", currency: "EUR", status: "partly-paid", status_words: "partly paid", left: 200.5, left_text: "200.50", left_words: "€200.50 left to pay", sent: "", corrects: "", credit_notes: [], deducted_by: [], payments: [{ id: "hand:2026-013/x", words: "€399.50 received on 20 October 2026, by transfer", bank: false }], lines: [{ description: "Illustrations", amount: "€500", time: "" }, { description: "Printing", amount: "€100", time: "" }], outside: ["This invoice’s file was changed outside Sioul since it was issued."], older: false, acts: { paid: true, paid_back: false, credit: true, final: false, mail: true } })

    QtObject {
        id: mock

        signal projectsChanged
        signal moneyChanged
        signal invoicesChanged
        signal settingWritten(string key, string problem)

        // Where invoices marked for health go not said yet: Print again answers that it asks first.
        property bool careUnset: false
        // Each invoice printed again, and each setting written, in order.
        property var printedAgain: []
        property var settingsSet: []
        // An invoice said shown from Sioul alone (no « written into »).
        property bool shownAlone: false

        // The draft's revision as the core gives it; a newer Sioul's draft, read only; Issue refused.
        property string revision: "r1"
        property bool readOnly: false
        property string issueError: ""
        property var left: []
        // A save refused (its reason; `changeGone`: the draft is gone); the revisions Issue was asked with; the draft's lines when they are not the usual ones.
        property string changeError: ""
        property bool changeGone: false
        property var issuedWith: []
        property var otherLines: null
        // An external invoice among the rows; the acts asked of its card.
        property bool withExternal: false
        property var externalActs: []
        property var externalNotes: ({})

        property string status: ""
        // What was put on the clipboard.
        property var copied: []

        function copyText(words) {
            mock.copied = mock.copied.concat([words])
            return true
        }
        property var asked: []
        property var changes: []
        property var made: []
        property var paid: []
        property var reached: []
        property var given: root.shownInvoice
        property var credited: []
        property var issuedIds: []
        property var required: []

        function text(key) {
            return key
        }
        function textCounted(key, n) {
            return key + ":" + n
        }
        // What this device keeps of a view's head (`viewdisplay`).
        property var kept: ({})
        function viewDisplay(view) {
            return JSON.stringify(mock.kept[view] || {})
        }
        function setViewDisplay(view, json) {
            const next = Object.assign({}, mock.kept)
            next[view] = JSON.parse(json)
            mock.kept = next
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function textArgs(key, args) {
            return key
        }
        function invoices(asked) {
            mock.asked = mock.asked.concat([JSON.parse(asked)])
            return JSON.stringify({ rows: mock.withExternal ? root.rows.concat([root.externalRow]) : root.rows, clients: ["Fernhill Library", "Silkworks Studio", "Studio Lumen"], years: ["2026", "2025"], statuses: [{ id: "draft", label: "draft" }, { id: "unpaid", label: "not paid yet" }, { id: "partly-paid", label: "partly paid" }], said: ["2026-012 has no record on this device."], declares: true })
        }
        function invoiceDraft(id) {
            return JSON.stringify(root.draftView(mock.required))
        }
        // A draft made by the forms' thread (`makeInvoiceDraft`), told a moment later by
        // `invoiceDraftMade` as the backend does; held (`holdDrafts`) for a test to answer it.
        signal invoiceDraftMade(string token, string answer)
        property var draftTokens: []
        property bool holdDrafts: false
        function makeInvoiceDraft(token, making) {
            mock.made = mock.made.concat([JSON.parse(making)])
            mock.draftTokens = mock.draftTokens.concat([token])
            if (!mock.holdDrafts)
                Qt.callLater(() => mock.invoiceDraftMade(token, JSON.stringify({ draft: "20261117-090000-abcdef" })))
        }
        // The old synchronous maker: counted, never to be called.
        property int madeHere: 0
        // The draft's period, null for the usual one.
        property var period: null
        function newInvoiceDraft(making) {
            mock.madeHere += 1
            return JSON.stringify({ draft: "20261117-090000-abcdef" })
        }
        function changeInvoiceDraft(id, change) {
            mock.changes = mock.changes.concat([JSON.parse(change)])
            const asked = JSON.parse(change)
            if (mock.period !== null && asked.period_from !== undefined) {
                const day = text => /^[0-9]{4}-[0-9]{2}-[0-9]{2}$/.test(text) && !isNaN(new Date(text + "T12:00:00Z").getTime()) ? text : ""
                const from = day(asked.period_from), to = day(asked.period_to)
                mock.period = from !== "" && to !== "" ? [from, to].sort() : [from || to, from || to]
            }
            if (mock.changeError !== "")
                return JSON.stringify({ error: mock.changeError, gone: mock.changeGone })
            return JSON.stringify(root.draftView(mock.required))
        }
        function putBackInvoiceTime(id) {
            return JSON.stringify(root.draftView(mock.required))
        }
        // A quantity or a rate, read as the English window reads a number, said without a currency.
        function readNumber(text) {
            const read = JSON.parse(mock.readAmount(text, ""))
            if (String(text).trim() === "")
                return JSON.stringify({ ok: false, value: 0, words: "invoices-number-missing" })
            return JSON.stringify(read.ok ? { ok: true, value: read.value, words: "= " + read.value } : read)
        }
        function setInvoiceClientTraits(id, kind, country) {
            return JSON.stringify(root.draftView(mock.required))
        }
        function discardInvoiceDraft(id) {
            return ""
        }
        function leaveInvoiceDraft(id) {
            mock.left = mock.left.concat([id])
        }
        function invoiceDraftRevision(id) {
            return mock.revision
        }
        // As the window's English reads an amount (`invoices::read_amount_in`): a comma groups thousands.
        function readAmount(text, currency) {
            const plain = String(text).trim()
            if (plain === "")
                return JSON.stringify({ ok: false, value: 0, words: "" })
            if (!/^-?\d{1,3}(,\d{3})*(\.\d+)?$|^-?\d+(\.\d+)?$/.test(plain))
                return JSON.stringify({ ok: false, value: 0, words: "invoices-amount-unread" })
            const value = Number(plain.replace(/,/g, ""))
            return JSON.stringify({ ok: true, value: value, words: "= €" + value.toFixed(2) })
        }
        function issueInvoiceDraft(id, revision) {
            mock.issuedWith = mock.issuedWith.concat([revision])
            // Asked with another revision than the draft's: it moved, nothing is issued.
            if (revision !== mock.revision)
                return JSON.stringify({ error: "invoice-draft-moved", moved: true })
            if (mock.issueError !== "")
                return JSON.stringify({ error: mock.issueError })
            mock.issuedIds = mock.issuedIds.concat([id])
            return JSON.stringify({ number: "2026-015", pdf: "/stand-in/Invoices/2026-015 Studio Lumen.pdf", said: "The client’s SIREN: asked from September 2027." })
        }
        function invoiceShown(number) {
            return JSON.stringify(mock.given)
        }
        function externalInvoiceShown(address) {
            return JSON.stringify(Object.assign({}, root.externalShown, { address: address, note: mock.externalNotes[address] || "" }))
        }
        function externalInvoiceFile(address) {
            return JSON.stringify({ pdf: "/stand-in/Invoices/F-2026-0042 Marie Exemple.pdf" })
        }
        function externalInvoiceAct(address, act) {
            mock.externalActs = mock.externalActs.concat([{ address: address, act: JSON.parse(act) }])
            return ""
        }
        function payInvoice(number, paying) {
            mock.paid = mock.paid.concat([{ number: number, paying: JSON.parse(paying) }])
            return ""
        }
        function paymentReached(number, payment, amount) {
            mock.reached = mock.reached.concat([[number, payment, amount]])
            return ""
        }
        function creditInvoice(number, lines) {
            mock.credited = mock.credited.concat([{ number: number, lines: JSON.parse(lines) }])
            return JSON.stringify({ draft: "20261117-100000-credit" })
        }
        function finalInvoice(number) {
            return JSON.stringify({ draft: "20261117-110000-final" })
        }
        function writeInvoiceMail(number) {
            return JSON.stringify({ draft: "mail-1", to: "billing@example.org" })
        }
        function invoiceClients(query) {
            return JSON.stringify([{ ref: "sioul:contact/lumen", name: "Studio Lumen", detail: "A business" }])
        }
        function invoiceAgain(number) {
            mock.printedAgain = mock.printedAgain.concat([number])
            if (mock.careUnset)
                return JSON.stringify({ ask: "care-folder", number: number })
            if (mock.shownAlone)
                return JSON.stringify({ pdf: "/stand-in/run/opened/2026-013.pdf", shown: true })
            return JSON.stringify({ pdf: "/stand-in/Invoices/2026-013 Silkworks Studio.pdf" })
        }
        // As the settings' writer: nothing answered at once, the write told after.
        function setSetting(key, value) {
            mock.settingsSet = mock.settingsSet.concat([[key, value]])
            if (key === "invoice.care_folder")
                mock.careUnset = false
            mock.settingWritten(key, "")
            return ""
        }
        function grabFolder() {
            return "/stand-in/pictures"
        }
        function takeInvoices() {
            return ""
        }
    }

    QtObject {
        id: fakeWindow

        property bool compact: false
        property var menuAt: null
        property var drafts: []

        function openThing(item) {
        }
        function openDraft(id) {
            fakeWindow.drafts = fakeWindow.drafts.concat([id])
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

    // A stand-in for Sioul's `ask` (asked.rs): what is asked kept, answered by the test.
    Component {
        id: askerComponent

        QtObject {
            property var asked: []

            signal answered(string key, string answer)

            function ask(kind, json) {
                asked = asked.concat([{ kind: kind, json: json }])
                return ""
            }
        }
    }

    TestCase {
        name: "Invoices"
        when: windowShown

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

        function named(item, name) {
            return all(item, i => i.objectName === name)
        }

        function shown(item, name) {
            return named(item, name).filter(i => i.visible)
        }

        function texts(item) {
            return all(item, i => i.text !== undefined && typeof i.text === "string" && i.visible).map(i => i.text)
        }

        function overlay(tab, name) {
            return all(tab.Overlay.overlay, i => i.objectName === name)
        }

        function cleanup() {
            testTheme.touch = false
            mock.period = null
            fakeWindow.compact = false
            fakeWindow.drafts = []
            mock.asked = []
            mock.changes = []
            mock.made = []
            mock.paid = []
            mock.credited = []
            mock.issuedIds = []
            mock.required = []
            mock.status = ""
            mock.revision = "r1"
            mock.readOnly = false
            mock.issueError = ""
            mock.left = []
            mock.changeError = ""
            mock.changeGone = false
            mock.issuedWith = []
            mock.otherLines = null
            mock.withExternal = false
            mock.externalActs = []
            mock.externalNotes = ({})
            mock.draftTokens = []
            mock.holdDrafts = false
            mock.madeHere = 0
            mock.careUnset = false
            mock.printedAgain = []
            mock.settingsSet = []
            mock.shownAlone = false
        }

        function editorOf(tab) {
            tryVerify(() => tab.editor !== null && tab.editor.view !== null, 3000, "the editor read its draft")
            return tab.editor
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            const tab = createTemporaryObject(tabComponent, root, { width: 412, height: 800 })
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            tryVerify(() => named(editor, "invoiceLine").length === 2, 3000)
            named(editor, "invoiceTimeFold")[0].clicked()
            compare(FormWalk.typingLost(this, 8, () => [editor]), [])
        }

        // Every draft and invoice, each with where it stands in words, never
        // "overdue"; the filters ask the core; what the files say besides.
        function test_the_list_says_where_each_stands() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tryVerify(() => named(tab, "invoiceRow").length === 3, 5000)
            const said = texts(tab).join("\n")
            verify(said.indexOf("not paid yet") >= 0 && said.indexOf("partly paid") >= 0 && said.indexOf("€200 left to pay") >= 0, said)
            verify(said.indexOf("invoices-changed-outside") >= 0, "a file changed outside Sioul said on its row")
            verify(said.indexOf("2026-012 has no record on this device.") >= 0, said)
            verify(said.toLowerCase().indexOf("overdue") < 0 && said.toLowerCase().indexOf("late") < 0)
            const last = () => mock.asked[mock.asked.length - 1]
            // Checkboxes in each filter: several ticked are asked together, any of them shows (22 December 2026).
            const status = named(tab, "invoicesStatusFilter")[0]
            verify(status.multi, "État: checkboxes")
            status.picked(["unpaid", "partly-paid"])
            compare(JSON.stringify(last().status), JSON.stringify(["unpaid", "partly-paid"]))
            named(tab, "invoicesClientFilter")[0].picked(["Fernhill Library"])
            named(tab, "invoicesYearFilter")[0].picked(["2026", "2025"])
            compare(JSON.stringify([last().client, last().year, last().status]), JSON.stringify([["Fernhill Library"], ["2026", "2025"], ["unpaid", "partly-paid"]]))
            verify(named(tab, "invoicesClientFilter")[0].multi && named(tab, "invoicesYearFilter")[0].multi)
            // The head (ViewHead.qml): the filters say their values; « Tout montrer » clears them.
            const head = named(tab, "invoicesHead")[0]
            compare(named(tab, "invoicesClientFilter")[0].said, "Fernhill Library")
            compare(head.filtersSet, 3)
            head.showAll()
            compare(JSON.stringify([last().client, last().year, last().status]), JSON.stringify([[], [], []]))
            // The words searched and the order, the order kept on this device.
            head.searchText = "lumen"
            head.searched("lumen")
            tryVerify(() => last().text === "lumen", 2000)
            named(tab, "invoicesSort")[0].picked("due")
            compare(last().sort, "due")
            compare(mock.kept.invoices.sort, "due")
            named(tab, "invoicesSort")[0].reversed(true)
            verify(last().reverse === true && mock.kept.invoices.reverse === true)
            let asked = ""
            tab.declarationAsked.connect(anchor => asked = "asked:" + anchor)
            compare(head.moreActions[0].objectName, "invoicesDeclaration", "in ⋮")
            head.moreActions[0].trigger()
            compare(asked, "asked:", "For the declaration: the page shows it")
        }

        // An external invoice: its source on its row and Sioul's calm words, never
        // "late"; its card read only, its client found by proof with "Not this
        // client", its projects offered with "This one", your note, its PDF
        // opened; an address from a link opens it too.
        function test_an_external_invoice_is_shown_calmly_with_its_ties() {
            mock.withExternal = true
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tryVerify(() => named(tab, "invoiceRow").length === 4, 5000)
            const said = texts(tab).join("\n")
            verify(said.indexOf("Ledger") >= 0 && said.indexOf("not paid yet") >= 0, said)
            verify(said.toLowerCase().indexOf("late") < 0 && said.toLowerCase().indexOf("overdue") < 0)
            tab.openRow(root.externalRow)
            const pane = named(tab, "externalInvoicePane")[0]
            tryVerify(() => pane.visible, 3000)
            verify(!named(tab, "invoicesList")[0].visible && !named(tab, "invoicePane")[0].visible)
            const words = texts(pane).join("\n")
            verify(words.indexOf("From Ledger, read only") >= 0 && words.indexOf("invoices-external-found") >= 0, words)
            verify(words.indexOf("Its number has the shape of yours") >= 0, "a conflict said on the card")
            compare(shown(pane, "externalNotThis").length, 3, "the client found, and each project offered")
            shown(pane, "externalNotThis")[0].clicked()
            compare(JSON.stringify(mock.externalActs[0].act), JSON.stringify({ act: "not", value: "sioul:client/c-marie" }))
            shown(pane, "externalThisOne")[0].clicked()
            compare(JSON.stringify(mock.externalActs[1].act), JSON.stringify({ act: "tie", value: "sioul:project/massages" }))
            const note = named(pane, "externalNote")[0]
            note.text = "Gift card."
            note.editingFinished()
            compare(JSON.stringify(mock.externalActs[2].act), JSON.stringify({ act: "note", value: "Gift card." }))
            named(pane, "externalOpenFile")[0].clicked()
            compare(mock.status, "invoice-written:/stand-in/Invoices/F-2026-0042 Marie Exemple.pdf")
            named(pane, "externalBack")[0].clicked()
            verify(named(tab, "invoicesList")[0].visible && tab.external === null)
            tab.openInvoice("sioul:external-invoice/ledger/0123456789abcdef0123456789abcdef")
            verify(tab.external !== null && pane.visible, "an address from another card's link opens its card")
        }

        // A day typed in one draft is not shown in the next one opened.
        function test_a_draft_s_day_is_its_own() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            const day = named(editor, "invoicePeriodFrom")[0]
            compare(day.date, "2026-11-17")
            day.date = "2026-11-03"
            tab.openDraft("20261117-090000-fedcba")
            tryCompare(day, "date", "2026-11-17")
        }

        // The period typed over digit by digit: the core answers each change, and takes one
        // readable day alone for both ends (`invoice/edit.rs`).
        function test_a_period_typed_over_is_the_one_typed_data() {
            return [{ tag: "the last day's month and day", field: "invoicePeriodTo", at: 5, typed: "1201", was: ["2026-11-02", "2026-11-30"], is: ["2026-11-02", "2026-12-01"] },
                    { tag: "the last day alone", field: "invoicePeriodTo", at: 8, typed: "05", was: ["2026-09-01", "2026-09-10"], is: ["2026-09-01", "2026-09-05"] },
                    { tag: "through a month that is none", field: "invoicePeriodTo", at: 5, typed: "1015", was: ["2026-09-01", "2026-09-15"], is: ["2026-09-01", "2026-10-15"] },
                    { tag: "the first day, past the last on the way", field: "invoicePeriodFrom", at: 8, typed: "03", was: ["2026-09-08", "2026-09-09"], is: ["2026-09-03", "2026-09-09"] },
                    { tag: "the first day after the last", field: "invoicePeriodFrom", at: 5, typed: "1002", was: ["2026-09-08", "2026-09-09"], is: ["2026-10-02", "2026-10-02"] },
                    { tag: "the last day, before the first on the way", field: "invoicePeriodTo", at: 8, typed: "15", was: ["2026-11-12", "2026-11-30"], is: ["2026-11-12", "2026-11-15"] },
                    { tag: "left half typed", field: "invoicePeriodTo", at: 5, typed: "19", was: ["2026-09-01", "2026-09-15"], is: ["2026-09-01", "2026-09-15"] }]
        }
        function test_a_period_typed_over_is_the_one_typed(row) {
            mock.period = row.was
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            const field = named(editor, row.field)[0]
            tryCompare(field, "date", row.was[row.field === "invoicePeriodTo" ? 1 : 0])
            const text = named(field, "dateText")[0]
            text.forceActiveFocus()
            text.deselect()
            text.cursorPosition = row.at
            for (const digit of row.typed)
                keyClick(digit)
            compare(mock.period, row.is)
            tab.forceActiveFocus()
            compare([named(editor, "invoicePeriodFrom")[0].date, named(editor, "invoicePeriodTo")[0].date], row.is)
            mock.period = null
        }

        // The same on a phone: the tap takes the whole date, whose first digit comes in two edits, the
        // date taken out, then the digit. The other date stays, but where the first goes past the last;
        // a date left half typed changes neither.
        function test_a_period_typed_over_on_a_phone_data() {
            const was = ["2026-11-02", "2026-11-30"]
            return [{ tag: "the last day", field: "invoicePeriodTo", typed: "20270115", is: ["2026-11-02", "2027-01-15"] },
                    { tag: "the last day, its keyboard's word written again", field: "invoicePeriodTo", typed: "20270115", again: true, is: ["2026-11-02", "2027-01-15"] },
                    { tag: "the last day, slashes, day first", field: "invoicePeriodTo", typed: "15/01/2027", is: ["2026-11-02", "2027-01-15"] },
                    { tag: "the first day", field: "invoicePeriodFrom", typed: "20261015", is: ["2026-10-15", "2026-11-30"] },
                    { tag: "the first day past the last", field: "invoicePeriodFrom", typed: "20270115", is: ["2027-01-15", "2027-01-15"] },
                    { tag: "the last day left half typed", field: "invoicePeriodTo", typed: "202", is: was },
                    { tag: "the first day left half typed", field: "invoicePeriodFrom", typed: "2027011", is: was }]
        }
        function test_a_period_typed_over_on_a_phone(row) {
            const was = ["2026-11-02", "2026-11-30"]
            testTheme.touch = true
            mock.period = was
            const tab = createTemporaryObject(tabComponent, root, { width: 400, height: 700 })
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            const field = named(editor, row.field)[0]
            const last = row.field === "invoicePeriodTo"
            tryCompare(field, "date", was[last ? 1 : 0])
            const text = named(field, "dateText")[0]
            text.forceActiveFocus()
            tryCompare(text, "selectedText", was[last ? 1 : 0])
            text.remove(text.selectionStart, text.selectionEnd)
            for (let i = 0; i < row.typed.length; ++i) {
                if (row.again)
                    text.remove(0, text.length)
                text.insert(text.cursorPosition, row.again ? row.typed.slice(0, i + 1) : row.typed[i])
                const shown = named(editor, last ? "invoicePeriodFrom" : "invoicePeriodTo")[0].date
                verify(shown === was[last ? 0 : 1] || !last && shown === row.is[1], "the other date on the way: " + shown)
            }
            tab.forceActiveFocus()
            compare(mock.period, row.is)
            compare([named(editor, "invoicePeriodFrom")[0].date, named(editor, "invoicePeriodTo")[0].date], row.is)
        }
        // Both dates emptied, one after the other: the day of issue again.
        function test_a_period_emptied_is_none() {
            mock.period = ["2026-11-02", "2026-11-30"]
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            for (const name of ["invoicePeriodFrom", "invoicePeriodTo"]) {
                const text = named(named(editor, name)[0], "dateText")[0]
                text.forceActiveFocus()
                text.selectAll()
                keyClick(Qt.Key_Delete)
            }
            tab.forceActiveFocus()
            compare(mock.period, ["", ""])
            compare(named(editor, "invoicePeriodFrom")[0].date, "")
            mock.period = null
        }

        // A note half written in one external invoice, and something else opened with the keyboard
        // still in it (a card beside, a notification, Back): written to its own, once; the other's
        // own note is shown, and stays.
        function test_a_note_is_its_own_invoice_s_data() {
            return [{ tag: "another external one", open: tab => tab.openExternal("sioul:external-invoice/ledger/b") },
                    { tag: "an address", open: tab => tab.openInvoice("sioul:external-invoice/ledger/b") },
                    { tag: "a draft", open: tab => tab.openDraft("20261117-090000-abcdef") },
                    { tag: "Back", open: tab => tab.back() }]
        }
        function test_a_note_is_its_own_invoice_s(row) {
            mock.externalNotes = { "sioul:external-invoice/ledger/a": "", "sioul:external-invoice/ledger/b": "Of b" }
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openExternal("sioul:external-invoice/ledger/a")
            const note = named(named(tab, "externalInvoicePane")[0], "externalNote")[0]
            tryVerify(() => note.visible, 3000)
            note.forceActiveFocus()
            keyClick("x")
            keyClick("y")
            // Read again meanwhile: nothing is ended.
            tab.reload()
            verify(note.activeFocus)
            compare(note.text, "xy")
            row.open(tab)
            compare(mock.externalActs, [{ address: "sioul:external-invoice/ledger/a", act: { act: "note", value: "xy" } }])
            if (tab.external !== null) {
                compare(note.text, "Of b")
                note.forceActiveFocus()
            }
            tab.back()
            compare(mock.externalActs.length, 1)
        }

        // New: a blank draft, opened in the editor; Back keeps it and gives the list.
        function test_new_opens_the_editor() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tryVerify(() => named(tab, "invoiceRow").length === 3, 5000)
            compare(named(tab, "invoicesNew").length, 0, "no « Nouvelle facture »: « Nouveau ▸ Une facture » makes one")
            tab.startNew()
            compare(mock.made.length, 1)
            tryCompare(tab, "draftId", "20261117-090000-abcdef")
            const editor = editorOf(tab)
            compare(shown(editor, "invoiceClientName")[0].text, "Studio Lumen")
            named(editor, "invoiceEditorBack")[0].clicked()
            compare(tab.draftId, "")
            verify(named(tab, "invoicesList")[0].visible)
            compare(mock.left, ["20261117-090000-abcdef"], "left: one never written in is taken out by the core")
        }

        // The editor (the review of phase 3, F2): the lines from time folded; a
        // line's words sent once the typing stops, that line alone, by its id,
        // with the revision read; a new line with no id; a line taken out by its id.
        function test_the_editor_sends_what_is_typed() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            tryVerify(() => named(editor, "invoiceLine").length === 2, 3000)
            compare(shown(editor, "invoiceLine").length, 1, "the line of time folded")
            named(editor, "invoiceTimeFold")[0].clicked()
            compare(shown(editor, "invoiceLine").length, 2)
            const field = named(editor, "invoiceLineDescription").find(f => f.text === "Printing")
            field.text = "Printing, two posters"
            field.textEdited()
            tryVerify(() => mock.changes.length === 1, 3000, "sent once the typing stops")
            const sent = mock.changes[0]
            compare(sent.revision, "r1", "against the draft as read")
            compare(sent.lines.length, 1, "only the line changed")
            compare(JSON.stringify(sent.lines[0]), JSON.stringify({ id: "l2", description: "Printing, two posters" }))
            verify(sent.notes === undefined && sent.order === undefined, "nothing else written over")
            compare(field.text, "Printing, two posters", "what was typed stays as typed")
            editor.addLine()
            const added = mock.changes[mock.changes.length - 1].lines
            compare(added.length, 1)
            verify(added[0].id === undefined, "a new line has no id yet")
            editor.removeLine(1)
            compare(JSON.stringify(mock.changes[mock.changes.length - 1].removed), JSON.stringify(["l2"]))
            verify(texts(editor).indexOf("•  This invoice’s PDF will carry no Factur-X data yet.") >= 0, "the notes said before the issue")
        }

        // Review 84 R84-7: who the invoice may bill is asked off the window's thread as the client's
        // name is typed (`ask("invoice-clients")`), the answer to what is typed now only taken.
        function test_the_client_picker_asks_off_the_window_s_thread() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            tryVerify(() => named(editor, "invoiceClientField").length === 1, 3000)
            const asker = createTemporaryObject(askerComponent, root)
            editor.clientChoices.sioul = asker
            const field = named(editor, "invoiceClientField")[0]
            field.text = "Lum"
            field.textEdited()
            tryVerify(() => asker.asked.length === 1, 2000, "asked once the typing stops")
            compare([asker.asked[0].kind, JSON.parse(asker.asked[0].json).query].join("|"), "invoice-clients|Lum")
            asker.answered("invoice-clients " + JSON.stringify({ query: "Lu" }), JSON.stringify([{ ref: "old", name: "Old", detail: "" }]))
            compare(editor.found.length, 0, "an older question's answer not taken")
            asker.answered("invoice-clients " + JSON.stringify({ query: "Lum" }), JSON.stringify([{ ref: "sioul:contact/lumen", name: "Studio Lumen", detail: "A business" }]))
            compare(editor.found.map(f => f.name).join(","), "Studio Lumen")
        }

        // Every field saves as it is typed, and what waits is written before
        // the draft is left (F11); an amount is read by the window's language,
        // what it reads as said beside it (F8).
        function test_every_field_is_written_before_leaving() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            const order = named(editor, "invoiceOrder")[0]
            order.text = "PO-77"
            order.textEdited()
            compare(mock.changes.length, 0, "the typing goes on")
            tab.back()
            compare(mock.changes.length, 1, "written as the list comes back")
            compare(mock.changes[0].order, "PO-77")
            compare(mock.left, ["20261117-090000-abcdef"])
            tab.openDraft("20261117-090000-abcdef")
            tryVerify(() => named(editor, "invoiceLine").length === 2, 3000)
            const price = named(editor, "invoiceLinePrice").find(f => f.visible && f.text === "30")
            price.text = "1,500"
            price.textEdited()
            tryVerify(() => mock.changes.length === 2, 3000)
            compare(mock.changes[1].lines[0].price, 1500, "a comma groups thousands in English")
            verify(named(editor, "invoiceLinePriceRead").some(l => l.visible && l.text === "= €1500.00"), "what it reads as, beside it")
            price.text = "1,50"
            price.textEdited()
            verify(named(editor, "invoiceLinePriceRead").some(l => l.visible && l.text === "invoices-amount-unread"), "no amount: said, not sent")
            editor.flush()
            compare(mock.changes.length, 2, "nothing sent for it")
        }

        // Every number says what it reads as, a quantity too; one that does
        // not read is said, kept as typed, and holds Issue back with its
        // reason under it (the second review of phase 3, R1).
        function test_a_number_that_does_not_read_holds_issue() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            tryVerify(() => named(editor, "invoiceLine").length === 2, 3000)
            const quantity = named(editor, "invoiceLineQuantity").find(f => f.visible && f.text === "2")
            quantity.text = "2.5"
            quantity.textEdited()
            verify(named(editor, "invoiceLineQuantityRead").some(l => l.visible && l.text === "= 2.5"), "what a quantity reads as, without a currency")
            quantity.text = "2,5"
            quantity.textEdited()
            verify(named(editor, "invoiceLineQuantityRead").some(l => l.visible && l.text === "invoices-amount-unread"), "said beside it")
            verify(!named(editor, "invoiceIssue")[0].enabled, "Issue waits")
            verify(shown(editor, "invoiceIssueHeld").length === 1, "and says why")
            // Another field's save lands: the unread text stays as typed.
            const field = named(editor, "invoiceLineDescription").find(f => f.text === "Printing")
            field.text = "Printing, two posters"
            field.textEdited()
            editor.flush()
            compare(quantity.text, "2,5", "never swapped for the draft's own without a word")
            verify(mock.changes.every(c => c.lines.every(l => l.quantity === undefined || l.quantity === 2.5)), "what does not read is never sent")
            quantity.text = ""
            quantity.textEdited()
            verify(named(editor, "invoiceLineQuantityRead").some(l => l.visible && l.text === "invoices-number-missing"), "emptied: asked for")
            quantity.text = "3"
            quantity.textEdited()
            verify(shown(editor, "invoiceIssueHeld").length === 0 && named(editor, "invoiceIssue")[0].enabled, "read again: Issue is offered")
        }

        // A save that fails keeps what was typed waiting and says why in the
        // status line; Back then stays once, and leaves at the second; a
        // draft gone or issued elsewhere is left at once, said (R5).
        function test_a_failed_save_keeps_what_was_typed() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            mock.changeError = "The folder cannot be written."
            const order = named(editor, "invoiceOrder")[0]
            order.text = "PO-77"
            order.textEdited()
            verify(!editor.flush(), "not kept")
            compare(mock.status, "The folder cannot be written.")
            compare(editor.pendingFields.order, "PO-77", "waiting again")
            tab.back()
            compare(tab.draftId, "20261117-090000-abcdef", "the editor stays once")
            verify(mock.status.indexOf("invoices-not-saved-stay") === 0, mock.status)
            mock.changeError = ""
            verify(editor.flush(), "tried again: kept")
            compare(mock.changes[mock.changes.length - 1].order, "PO-77")
            // Gone meanwhile: left at once, and said.
            order.text = "PO-78"
            order.textEdited()
            mock.changeError = "invoice-draft-issued"
            mock.changeGone = true
            tab.back()
            compare(tab.draftId, "")
            compare(mock.status, "invoices-not-saved:invoice-draft-issued")
            compare(mock.left.length, 0, "nothing to take out: it is gone")
        }

        // Money is never let go (PageKeeper.qml) while the editor holds changes not written: being
        // typed, or a save that failed (said in the status line); its flush says whether it wrote.
        // Its typed words are its own to keep, but a client looked for.
        function test_changes_not_written_keep_money() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            verify(!tab.unsaved(), "nothing typed")
            verify(editor.typedKept(), "nothing typed: nothing to hold")
            mock.changeError = "The folder cannot be written."
            const order = named(editor, "invoiceOrder")[0]
            order.text = "PO-79"
            order.textEdited()
            verify(tab.unsaved(), "being typed")
            verify(!tab.flush(), "a save that failed: said not written")
            compare(mock.status, "The folder cannot be written.", "said in the window")
            verify(tab.unsaved(), "what was typed still waits: Money kept")
            mock.changeError = ""
            verify(tab.flush(), "written")
            verify(!tab.unsaved(), "nothing waits: Money may go")
            named(editor, "invoiceClientField")[0].text = "Fernhill"
            verify(!editor.typedKept(), "a client looked for holds the page by its words")
            named(editor, "invoiceClientField")[0].text = ""
        }

        // A draft changed elsewhere while the tab was out of sight is read
        // again when it shows; Issue is asked with the revision read, and a
        // draft that moved is read again instead of issued (R6).
        function test_issue_issues_what_was_read() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            tryVerify(() => named(editor, "invoiceLine").length === 2, 3000)
            tab.visible = false
            mock.revision = "r2"
            mock.otherLines = [root.lines[1]]
            tab.visible = true
            tryVerify(() => named(editor, "invoiceLine").length === 1, 3000, "read again as it shows")
            compare(editor.revision, "r2")
            compare(mock.status, "invoices-read-again")
            // It moves again, unseen (no signal reached this window): Issue is refused, the draft read again.
            mock.revision = "r3"
            mock.otherLines = null
            named(editor, "invoiceIssue")[0].clicked()
            compare(JSON.stringify(mock.issuedWith), JSON.stringify(["r2"]))
            compare(mock.issuedIds.length, 0, "nothing issued")
            compare(editor.revision, "r3")
            tryVerify(() => named(editor, "invoiceLine").length === 2, 3000)
            compare(shown(editor, "invoiceIssueProblem")[0].text, "invoice-draft-moved")
            named(editor, "invoiceIssue")[0].clicked()
            compare(mock.issuedIds.length, 1, "issued as read")
        }

        // A newer Sioul's draft is read only in the list too: its row's menu offers no Discard (R13).
        function test_a_newer_draft_is_not_discarded_from_the_list() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tryVerify(() => named(tab, "invoiceRow").length === 3, 5000)
            tab.menuOf(Object.assign({}, root.rows[0], { read_only: true }))
            tryVerify(() => overlay(tab, "invoiceMenuDiscard").length === 1, 3000)
            verify(!overlay(tab, "invoiceMenuDiscard")[0].visible, "no Discard for it")
            tab.closeForms()
            tab.menuOf(root.rows[0])
            tryVerify(() => overlay(tab, "invoiceMenuDiscard")[0].visible, 3000, "a draft of this Sioul keeps its Discard")
            tab.closeForms()
        }

        // An invoice's words select and copy (CopyText.qml): its title, its total, each
        // payment and line; its row's menu copies its number, a draft's has none.
        function test_an_invoice_s_words_copy() {
            mock.copied = []
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openInvoice("2026-013")
            tryVerify(() => named(tab, "invoicePane")[0].visible, 2000)
            const title = shown(tab, "invoicePaneTitle")[0]
            verify(title.readOnly && title.selectByMouse)
            compare(title.text, "Invoice No. 2026-013")
            compare(shown(tab, "invoiceLineAmount").map(a => [a.kind, a.text]), [["amount", "€500"], ["amount", "€100"]])
            const payment = shown(tab, "invoicePayment")[0]
            payment.copy(payment.copied)
            compare(mock.copied, ["€399.50 received on 20 October 2026, by transfer"])
            tab.menuOf(root.rows[2])
            tryVerify(() => overlay(tab, "invoiceMenuCopyNumber").length === 1 && overlay(tab, "invoiceMenuCopyNumber")[0].visible, 3000)
            overlay(tab, "invoiceMenuCopyNumber")[0].triggered()
            compare(mock.copied[1], "2026-013")
            compare(mock.status, "ui-copied")
            tab.closeForms()
            tab.menuOf(root.rows[0])
            tryVerify(() => !overlay(tab, "invoiceMenuCopyNumber")[0].visible, 3000, "a draft has no number yet")
            tab.closeForms()
        }

        // A draft a newer Sioul wrote opens to be read only, saying why (F13).
        function test_a_newer_draft_is_read_only() {
            mock.readOnly = true
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            compare(shown(editor, "invoiceReadOnly")[0].text, "invoice-draft-newer")
            verify(!named(editor, "invoiceIssue")[0].enabled && !named(editor, "invoiceDiscard")[0].enabled)
            verify(named(editor, "invoiceLine").every(l => !l.enabled), "its lines kept as written")
        }

        // Issue waits while something required is missing; issued, its file
        // is said in the status line and its pane opens.
        function test_issue_waits_for_what_is_required() {
            mock.required = ["The client’s SIREN."]
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openDraft("20261117-090000-abcdef")
            let editor = editorOf(tab)
            verify(!named(editor, "invoiceIssue")[0].enabled, "required: Issue waits")
            compare(shown(editor, "invoiceRequired").length, 1)
            mock.required = []
            editor.load("20261117-090000-abcdef")
            tryVerify(() => named(editor, "invoiceIssue")[0].enabled, 2000)
            named(editor, "invoiceIssue")[0].clicked()
            compare(mock.issuedIds, ["20261117-090000-abcdef"])
            verify(mock.status.indexOf("invoice-written:/stand-in/Invoices/2026-015 Studio Lumen.pdf") >= 0, mock.status)
            verify(mock.status.indexOf("The client’s SIREN") >= 0, "the checks' notes said too")
            tryVerify(() => tab.invoice !== null && tab.draftId === "", 2000, "its pane opens")
        }

        // Issue refused: the reason beside Issue, in sight where it was
        // pressed, and in the status line (F14), on a phone too.
        function test_a_refused_issue_is_said_beside_it() {
            fakeWindow.compact = true
            mock.issueError = "Invoices are numbered on another device."
            const tab = createTemporaryObject(tabComponent, root, { width: 360 - 16, height: 640 })
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            const issue = named(editor, "invoiceIssue")[0]
            issue.clicked()
            compare(mock.status, "Invoices are numbered on another device.")
            const problem = shown(editor, "invoiceIssueProblem")[0]
            compare(problem.text, "Invoices are numbered on another device.")
            const below = () => problem.mapToItem(editor, 0, 0).y - issue.mapToItem(editor, 0, 0).y
            tryVerify(() => below() > 0 && below() < 160, 2000, "right under Issue")
        }

        // Paid…: today, by transfer, what is left; a part of it a partial payment.
        function test_paid_asks_the_day_and_the_means() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openInvoice("2026-013")
            tryVerify(() => named(tab, "invoicePane")[0].visible, 2000)
            verify(shown(tab, "invoiceOutside").length === 1, "changed outside Sioul, said")
            compare(shown(tab, "invoicePayment").length, 1)
            named(tab, "invoicePaid")[0].clicked()
            tryVerify(() => overlay(tab, "invoicePaidAmount").length === 1 && overlay(tab, "invoicePaidAmount")[0].visible, 3000)
            const amount = overlay(tab, "invoicePaidAmount")[0]
            compare(amount.text, "200.50", "what is left, as the window's language writes it")
            amount.text = "1,500"
            amount.textEdited()
            compare(overlay(tab, "invoicePaidReading")[0].text, "= €1500.00", "what it reads as, beside it (F8)")
            overlay(tab, "invoicePaidSave")[0].clicked()
            compare(mock.paid.length, 1)
            const paying = mock.paid[0].paying
            compare(paying.means, "transfer")
            compare(paying.amount, 1500, "a comma groups thousands in English")
            const now = new Date()
            const pad = n => n < 10 ? "0" + n : String(n)
            compare(paying.day, now.getFullYear() + "-" + pad(now.getMonth() + 1) + "-" + pad(now.getDate()))
        }

        // An invoice in another currency than the books': Paid… asks what the payment came to
        // there too, and may leave it for later; a payment already said takes it from its own line.
        function test_a_payment_in_another_currency_says_what_it_came_to() {
            const before = mock.given
            mock.given = Object.assign({}, root.shownInvoice, { currency: "USD", books_currency: "EUR", payments: [{ id: "hand:2026-013/x", words: "$399.50 received on 20 October 2026, by transfer", bank: false, reached: "", reached_text: "" }] })
            mock.paid = []
            try {
                const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
                tab.openInvoice("2026-013")
                tryVerify(() => named(tab, "invoicePane")[0].visible, 2000)
                named(tab, "invoicePaid")[0].clicked()
                tryVerify(() => overlay(tab, "invoicePaidReached").length === 1 && overlay(tab, "invoicePaidReached")[0].visible, 3000)
                overlay(tab, "invoicePaidSave")[0].clicked()
                compare(mock.paid.length, 1)
                verify(!("reached" in mock.paid[0].paying), "left for later")
                named(tab, "invoicePaid")[0].clicked()
                tryVerify(() => overlay(tab, "invoicePaidReached")[0].visible, 3000)
                overlay(tab, "invoicePaidReached")[0].text = "185.20"
                overlay(tab, "invoicePaidReached")[0].textEdited()
                overlay(tab, "invoicePaidSave")[0].clicked()
                compare(mock.paid[1].paying.reached, 185.2)
                shown(tab, "invoiceReached")[0].clicked()
                tryVerify(() => overlay(tab, "invoicePaidWhich")[0].visible, 3000)
                verify(!overlay(tab, "invoicePaidAmount")[0].visible, "its amount in the books' currency alone")
                overlay(tab, "invoicePaidSave")[0].clicked()
                compare(mock.reached.length, 0, "nothing typed: nothing said")
                overlay(tab, "invoicePaidReached")[0].text = "370"
                overlay(tab, "invoicePaidReached")[0].textEdited()
                overlay(tab, "invoicePaidSave")[0].clicked()
                compare(JSON.stringify(mock.reached), JSON.stringify([["2026-013", "hand:2026-013/x", 370]]))
            } finally {
                mock.given = before
            }
        }

        // An invoice marked for health printed while where such invoices go is not said: nothing
        // copied nor said written, asked once; « The invoices' folder, as the others » is the
        // setting, written by the settings' writer, and once written the invoice is printed again.
        // The ✕ leaves it unsaid: asked again at the next print.
        function test_a_care_invoice_asks_once_where_it_goes() {
            mock.careUnset = true
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.printAgain("2026-013")
            tryVerify(() => overlay(tab, "careFolderSame").length === 1 && overlay(tab, "careFolderSame")[0].visible, 3000, "asked")
            compare(mock.printedAgain, ["2026-013"])
            compare(mock.status, "", "nothing said written")
            verify(overlay(tab, "careFolderYours")[0].visible && overlay(tab, "careFolderNone")[0].visible, "three answers")
            overlay(tab, "careFolderSame")[0].clicked()
            compare(JSON.stringify(mock.settingsSet), JSON.stringify([["invoice.care_folder", JSON.stringify("same")]]))
            compare(mock.printedAgain, ["2026-013", "2026-013"], "printed again once written")
            tryVerify(() => overlay(tab, "careFolderSame").every(i => !i.visible), 2000, "the question closed")
            verify(mock.status.indexOf("invoice-written:") === 0, mock.status)
            // Said nowhere: shown from Sioul alone, never « written into ».
            mock.status = ""
            mock.shownAlone = true
            tab.printAgain("2026-013")
            compare(mock.status, "")
        }

        // Credit note…: every line cancels it ([]), some correct it (their places).
        function test_a_credit_note_takes_all_lines_or_some() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.openInvoice("2026-013")
            tab.askCredit(tab.invoice)
            tryVerify(() => overlay(tab, "invoiceCreditLine").length === 2, 3000)
            overlay(tab, "invoiceCreditSave")[0].clicked()
            compare(JSON.stringify(mock.credited[0]), JSON.stringify({ number: "2026-013", lines: [] }))
            tryVerify(() => tab.draftId === "20261117-100000-credit", 2000, "the credit note's draft in the editor")
            tab.back()
            tab.openInvoice("2026-013")
            tab.askCredit(tab.invoice)
            tryVerify(() => overlay(tab, "invoiceCreditLine").length === 2, 3000)
            const first = overlay(tab, "invoiceCreditLine")[0]
            first.checked = false
            first.toggled()
            overlay(tab, "invoiceCreditSave")[0].clicked()
            compare(JSON.stringify(mock.credited[1].lines), JSON.stringify([1]))
        }

        // A deposit invoice by a share of the draft; Write the mail opens its draft.
        function test_a_deposit_by_its_share_and_the_mail() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tab.askDeposit("20261117-090000-abcdef")
            tryVerify(() => overlay(tab, "invoiceDepositShare").length === 1 && overlay(tab, "invoiceDepositShare")[0].visible, 3000)
            overlay(tab, "invoiceDepositSave")[0].clicked()
            compare(JSON.stringify(mock.made[0]), JSON.stringify({ kind: "deposit", of: "20261117-090000-abcdef", description: "", amount: 0, share: 30 }))
            tryCompare(tab, "draftId", "20261117-090000-abcdef")
            tab.openInvoice("2026-013")
            named(tab, "invoiceMail")[0].clicked()
            compare(fakeWindow.drafts, ["mail-1"])
        }

        // New and Deposit invoice… make their drafts on the forms' thread and open them on their
        // answer (`makeInvoiceDraft` → `invoiceDraftMade`): a second press meanwhile makes none,
        // another asker's answer opens nothing, an error is said; nothing is made on the window's
        // thread (implementer 68's note).
        function test_drafts_are_made_off_the_window_s_thread() {
            mock.holdDrafts = true
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tryVerify(() => named(tab, "invoiceRow").length === 3, 5000)
            tab.startNew()
            tab.startNew()
            compare(mock.draftTokens.length, 1, "one draft per press")
            mock.invoiceDraftMade("another", JSON.stringify({ draft: "d-other" }))
            compare(tab.draftId, "", "another asker's answer")
            mock.invoiceDraftMade(mock.draftTokens[0], JSON.stringify({ error: "invoices-no-identity" }))
            compare(tab.problem, "invoices-no-identity")
            tab.startNew()
            compare(mock.draftTokens.length, 2, "asked again once answered")
            mock.invoiceDraftMade(mock.draftTokens[1], JSON.stringify({ draft: "d-1" }))
            compare(tab.draftId, "d-1", "opened on its answer")
            tab.back()
            // Deposit invoice…: Save waits for its answer; an error stays in the dialog.
            tab.askDeposit("d-1")
            tryVerify(() => overlay(tab, "invoiceDepositShare").length === 1 && overlay(tab, "invoiceDepositShare")[0].visible, 3000)
            const save = overlay(tab, "invoiceDepositSave")[0]
            save.clicked()
            compare(mock.draftTokens.length, 3)
            verify(!save.enabled, "one deposit per press")
            save.clicked()
            compare(mock.draftTokens.length, 3)
            const open = () => overlay(tab, "invoiceDepositShare").some(i => i.visible)
            mock.invoiceDraftMade("another", JSON.stringify({ draft: "d-other" }))
            verify(!save.enabled && open() && tab.draftId === "", "another asker's answer")
            mock.invoiceDraftMade(mock.draftTokens[2], JSON.stringify({ error: "invoices-deposit-gone" }))
            verify(save.enabled && open(), "its error said in the dialog")
            compare(all(tab.Overlay.overlay, i => i.visible && i.text === "invoices-deposit-gone").length, 1)
            save.clicked()
            mock.invoiceDraftMade(mock.draftTokens[3], JSON.stringify({ draft: "d-2" }))
            tryVerify(() => !open(), 3000, "closed")
            compare(tab.draftId, "d-2", "the deposit opened")
            compare(mock.madeHere, 0, "never made on the window's thread")
        }

        // A deposit's answer is heard whatever the dialog shows by then (review 69 R69-4): closed
        // by « Cancel » while it runs, its error goes to the status line; opened again meanwhile,
        // Make waits for the first answer (one press, one deposit), and the first draft is opened
        // without closing the new dialog, whose own answer then closes it.
        function test_a_deposit_s_answer_is_heard_once_its_dialog_moved_on() {
            mock.holdDrafts = true
            mock.status = ""
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tryVerify(() => named(tab, "invoiceRow").length === 3, 5000)
            const open = () => overlay(tab, "invoiceDepositShare").some(i => i.visible)
            const before = mock.draftTokens.length
            tab.askDeposit("d-1")
            tryVerify(open, 3000)
            const save = overlay(tab, "invoiceDepositSave")[0]
            const cancel = overlay(tab, "invoiceDepositCancel")[0]
            save.clicked()
            compare(mock.draftTokens.length, before + 1)
            cancel.clicked()
            tryVerify(() => !open(), 3000, "closed while it runs")
            mock.invoiceDraftMade(mock.draftTokens[before], JSON.stringify({ error: "invoices-deposit-gone" }))
            compare(mock.status, "invoices-deposit-gone", "its error said once its dialog closed")
            // Asked, then opened again before the answer: Make waits; the first draft is opened, the dialog stays.
            tab.askDeposit("d-1")
            tryVerify(open, 3000)
            verify(save.enabled, "its earlier deposit answered")
            save.clicked()
            compare(mock.draftTokens.length, before + 2)
            cancel.clicked()
            tryVerify(() => !open(), 3000)
            tab.askDeposit("d-1")
            tryVerify(open, 3000)
            verify(!save.enabled, "one deposit at a time")
            save.clicked()
            compare(mock.draftTokens.length, before + 2, "none made meanwhile")
            mock.invoiceDraftMade(mock.draftTokens[before + 1], JSON.stringify({ draft: "d-3" }))
            compare(tab.draftId, "d-3", "the first deposit opened")
            verify(open() && save.enabled, "the dialog opened again stays, free")
            save.clicked()
            compare(mock.draftTokens.length, before + 3)
            mock.invoiceDraftMade(mock.draftTokens[before + 2], JSON.stringify({ draft: "d-4" }))
            tryVerify(() => !open(), 3000, "its own answer closes it")
            compare(tab.draftId, "d-4")
            mock.holdDrafts = false
        }

        // At a phone's 360 points: the rows and the editor's fields within the screen.
        function test_a_phone_keeps_everything_within_its_width() {
            fakeWindow.compact = true
            const tab = createTemporaryObject(tabComponent, root, { width: 360 - 16, height: 700 })
            tryVerify(() => named(tab, "invoiceRow").length === 3, 5000)
            for (const row of named(tab, "invoiceRow"))
                verify(row.mapToItem(tab, row.width, 0).x <= 360 - 16 + 0.5, "a row within the screen")
            tab.openDraft("20261117-090000-abcdef")
            const editor = editorOf(tab)
            waitForRendering(editor)
            for (const field of shown(editor, "invoiceLineDescription").concat(shown(editor, "invoiceClientField")))
                verify(field.mapToItem(tab, field.width, 0).x <= 360 - 16 + 0.5, field.objectName + " within the screen: " + field.mapToItem(tab, field.width, 0).x)
            const issue = named(editor, "invoiceIssue")[0]
            verify(issue.mapToItem(tab, issue.width, 0).x <= 360 - 16 + 0.5, "Issue within the screen")
        }
    }
}
