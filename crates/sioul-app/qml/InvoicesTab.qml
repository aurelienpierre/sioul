// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Money ▸ Invoices (docs/projects.md, "Invoices in the window"; the
// invoicing design §9): every draft, then every invoice by its day, the
// newest first, each with where it stands in words (a draft, not paid yet,
// partly paid, paid, credited, to pay back: nothing "overdue", nothing red),
// searched, filtered by state, client and year, in the order chosen (the
// views' one head, ViewHead.qml); ⋮ ▸ For the declaration, the receipts book
// and the declarations beside them; « Nouveau » makes one. A draft opens in its
// editor (InvoiceEditor.qml); an issued invoice in its pane, with Back:
// what it holds, its payments, what changed outside Sioul, and its acts
// (Print again, Paid…, Credit note…, Write the mail, a deposit's final
// invoice), its menu the same on a long press, a right click or "⋯".
//
// The list is every invoice once, whatever store it is in (docs/projects.md,
// "One list"): Sioul's own, a service's, and those filed from a file, received
// or issued elsewhere, which open their card (FiledInvoicePane.qml). « The
// same invoice? » is asked over it, one at a time. It is read off the window's
// thread, at each change; what is shown stays until the new reading comes. A
// file is filed by ⋮ ▸ « File an invoice… », or dropped on the list.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import com.aurelienpierre.sioul

Item {
    id: tab

    required property var sioul
    required property var theme
    required property var window
    // What the head asks: {client, year, status} ("" for any), the words searched, the order.
    // The states, clients and years ticked (several show what matches at least one; none: every one).
    property var asked: ({ client: [], year: [], status: [], direction: [], text: "", sort: "", reverse: false })
    // The list's answer: {rows, clients, years, statuses, directions, questions, said, declares}.
    readonly property var nothing: ({ rows: [], clients: [], years: [], statuses: [], directions: [], questions: [], said: [], declares: false })
    property var shown: tab.nothing
    // An issued invoice in its pane (`invoiceShown`); null for none.
    property var invoice: null
    // An external invoice (an extension's, issued at a service) in its card (`externalInvoiceShown`); null for none.
    property var external: null
    // A filed invoice in its card, by its address; "" for none.
    property string filed: ""
    // An invoice, a card or a draft over the list.
    readonly property bool somethingOpen: tab.draftId !== "" || tab.invoice !== null || tab.external !== null || tab.filed !== ""
    // A draft in the editor, by its id; "" for none.
    property string draftId: ""
    property string problem: ""
    readonly property bool compact: tab.window.compact === true
    readonly property var editor: editorLoader.item

    // "For the declaration": the page shows the declaration view, on `anchor` ("" today's).
    signal declarationAsked(string anchor)

    function reload() {
        tab.read()
        if (tab.invoice !== null)
            tab.openInvoice(tab.invoice.number)
        if (tab.external !== null)
            tab.openExternal(tab.external.address)
        if (tab.filed !== "")
            tab.filedAsk.again()
    }

    // The order chosen, kept on this device (`viewdisplay`, "invoices"), and the list in it.
    function keepOrder(sort, reverse) {
        const kept = JSON.parse(tab.sioul.viewDisplay("invoices") || "{}")
        kept.sort = sort === "date" ? "" : sort
        kept.reverse = reverse
        tab.sioul.setViewDisplay("invoices", JSON.stringify(kept))
        tab.ask({ sort: kept.sort, reverse: reverse })
    }

    function read() {
        tab.listAsk.again()
    }
    readonly property Asked listAsk: Asked {
        sioul: tab.sioul
        kind: "invoices-list"
        args: JSON.stringify(tab.asked)
        direct: () => tab.sioul.invoices(JSON.stringify(tab.asked))
        onArrived: text => tab.shown = Object.assign({}, tab.nothing, JSON.parse(text))
    }
    // The card of the filed invoice open.
    property var filedView: null
    readonly property Asked filedAsk: Asked {
        sioul: tab.sioul
        kind: "filed-invoice"
        args: JSON.stringify({ address: tab.filed })
        onArrived: text => {
            const answer = JSON.parse(text)
            if (tab.filed === "" || answer.address !== tab.filed)
                return
            if (!answer.error) {
                tab.filedView = answer
                return
            }
            tab.problem = answer.error
            tab.filed = ""
        }
    }
    // How else the invoice in its pane came, and the questions about it: of any store but the filed, whose card says its own.
    property string beside: ""
    property var besideSaid: null
    readonly property Asked besideAsk: Asked {
        sioul: tab.sioul
        kind: "invoice-line"
        args: JSON.stringify({ address: tab.beside })
        onArrived: text => tab.besideSaid = JSON.parse(text)
    }
    function askBeside(address) {
        if (tab.beside !== address)
            tab.besideSaid = null
        tab.beside = address
        if (address !== "")
            tab.besideAsk.again()
    }
    // « The same invoice? » answered: what is shown is read again.
    function sameAnswered(verb, one, other) {
        tab.actsOff.act("filed-invoice", { verb: verb, one: one, other: other }, () => "{}", answer => {
            tab.problem = answer.problem || ""
            tab.reload()
        })
    }

    // Files filed as invoices, by their addresses: one alone opens its card.
    property bool filing: false
    function fileInvoices(files) {
        if (tab.filing || files.length === 0)
            return
        tab.filing = true
        tab.actsOff.act("invoice-file", { files: files }, () => "{}", answer => {
            tab.filing = false
            tab.read()
            if (answer.address && tab.draftId === "")
                tab.openFiled(answer.address)
            tab.problem = answer.problem || ""
        })
    }

    // A filter changed: {its field: its value}.
    function ask(change) {
        tab.asked = Object.assign({}, tab.asked, change)
        tab.read()
    }

    // Before another one takes its place: what was typed in the one open is its own.
    readonly property TypingEnds typing: TypingEnds {
        of: tab
    }
    // `kept`: the one to show is the one shown, read again.
    function leaveOpen(kept: bool): void {
        if (!kept && tab.somethingOpen)
            tab.typing.end()
    }

    function openRow(row) {
        if (row.external)
            tab.openExternal(row.external)
        else if (row.filed)
            tab.openFiled(row.filed)
        else if (row.draft !== "")
            tab.openDraft(row.draft)
        else
            tab.openInvoice(row.number)
    }

    // A filed invoice in its card, by its address: what was typed in another one's is saved first.
    function openFiled(address) {
        tab.leaveOpen(tab.filed === address)
        if (tab.filed !== address) {
            tab.saveFiled()
            tab.filedView = null
        }
        tab.draftId = ""
        tab.invoice = null
        tab.external = null
        tab.askBeside("")
        tab.problem = ""
        tab.filed = address
        tab.filedAsk.again()
    }
    function saveFiled() {
        if (tab.filed !== "" && filedPane.unsaved)
            filedPane.save(false)
        filedPane.forget()
    }

    // An external invoice in its card, by its address.
    function openExternal(address) {
        tab.leaveOpen(tab.external !== null && tab.external.address === address)
        const answer = JSON.parse(tab.sioul.externalInvoiceShown(address) || "{}")
        if (answer.error) {
            tab.problem = answer.error
            tab.external = null
            return
        }
        tab.draftId = ""
        tab.invoice = null
        tab.saveFiled()
        tab.filed = ""
        tab.problem = ""
        tab.external = answer
        tab.askBeside(address)
    }

    // A draft in the editor: read by it at once when it is made already,
    // else when it is made (the Loader's onLoaded), never twice.
    function openDraft(id) {
        tab.leaveOpen(tab.draftId === id)
        tab.invoice = null
        tab.external = null
        tab.saveFiled()
        tab.filed = ""
        tab.askBeside("")
        tab.problem = ""
        const made = tab.editor !== null
        tab.draftId = id
        if (made)
            (tab.editor as InvoiceEditor).load(id)
    }

    // An issued invoice in its pane.
    function openInvoice(number) {
        // An external invoice's address, from a link of another card: its own card.
        if (String(number).indexOf("sioul:external-invoice/") === 0) {
            tab.openExternal(number)
            return
        }
        if (String(number).indexOf("sioul:filed-invoice/") === 0) {
            tab.openFiled(number)
            return
        }
        tab.leaveOpen(tab.invoice !== null && tab.invoice.number === number)
        const answer = JSON.parse(tab.sioul.invoiceShown(number) || "{}")
        if (answer.error) {
            tab.problem = answer.error
            tab.invoice = null
            return
        }
        tab.draftId = ""
        tab.external = null
        tab.saveFiled()
        tab.filed = ""
        tab.invoice = answer
        tab.askBeside(answer.address || "")
    }

    // Back to the list: what was typed in the draft written first, a draft
    // made and never written in taken out (the editor's `leave`).
    function back() {
        tab.leaveOpen(false)
        // What was typed in a filed invoice's card is saved first; refused, the card stays once (its `leave`).
        if (tab.filed !== "" && filedPane.unsaved && !filedPane.refused) {
            filedPane.leave()
            return
        }
        // A save that failed keeps the editor open once (its `leave`, R5).
        if (tab.draftId !== "" && tab.editor !== null && !(tab.editor as InvoiceEditor).leave())
            return
        tab.closeAll()
    }
    function closeAll() {
        filedPane.forget()
        tab.draftId = ""
        tab.invoice = null
        tab.external = null
        tab.filed = ""
        tab.askBeside("")
        tab.read()
    }

    // What was typed in the editor, written now (Quit, Sioul put away). Returns whether it was:
    // false when a save failed (what was typed then waits in the editor, its reason said).
    function flush() {
        if (tab.draftId !== "" && tab.editor !== null)
            return (tab.editor as InvoiceEditor).flush()
        if (tab.filed !== "" && filedPane.unsaved)
            filedPane.save(false)
        return true
    }
    // Changes of the draft open not written yet (InvoiceEditor's `unsaved`), or a new draft asked
    // and not yet made: Money is kept made meanwhile (PageKeeper.qml).
    function unsaved() {
        return tab.newAsked !== "" || tab.filing || (tab.filed !== "" && filedPane.unsaved) || (tab.draftId !== "" && tab.editor !== null && (tab.editor as InvoiceEditor).unsaved())
    }

    // New: a blank draft, its client chosen in the editor, made by the forms' thread
    // (`makeInvoiceDraft`) and opened on its answer; a second press meanwhile makes none.
    property string newAsked: ""
    function startNew() {
        if (tab.newAsked !== "")
            return
        tab.newAsked = "invoices-new " + Date.now()
        tab.sioul.makeInvoiceDraft(tab.newAsked, "{}")
    }

    // A draft made elsewhere (a credit note, a deposit, a final invoice): opened, the list read again.
    function made(answer) {
        const made = typeof answer === "string" ? JSON.parse(answer || "{}") : answer
        if (made.error) {
            tab.problem = made.error
            return
        }
        tab.read()
        tab.openDraft(made.draft)
        // What it found to say: the time Final invoice… added to the draft.
        if (made.said)
            tab.sioul.status = made.said
    }

    // An issued invoice's file: the one kept, copied where invoices go; an
    // invoice from before November 2026, which kept none, printed from its page.
    // One marked for health while where such invoices go is not said yet:
    // nothing copied, asked once (CareFolderAsk.qml), then printed again; said
    // to go nowhere, shown from Sioul alone, no « written into » said.
    function printed(made) {
        if (made.ask === "care-folder") {
            if (made.said)
                tab.sioul.status = made.said
            careAsk.begin(made.number)
            return
        }
        const failed = made.html ? pdf.write(made.html, made.pdf) : ""
        if (failed !== "") {
            tab.problem = tab.sioul.textWith("invoice-not-written", "path", failed)
            return
        }
        const said = []
        if (made.pdf && !made.shown)
            said.push(tab.sioul.textWith("invoice-written", "path", made.pdf))
        if (made.said)
            said.push(made.said)
        tab.sioul.status = said.join(" ")
        // Shown in your PDF reader, except while the window takes its own pictures.
        if (made.pdf && tab.sioul.grabFolder() === "")
            Qt.openUrlExternally(tab.theme.fileUrl(made.pdf))
    }

    // Its kept file read and copied off the window's thread (`actOff` "invoice-again").
    readonly property ActsOff actsOff: ActsOff {
        sioul: tab.sioul
    }
    function printAgain(number) {
        tab.actsOff.act("invoice-again", { number: number }, () => tab.sioul.invoiceAgain(number), again => {
            const problem = again.error || again.problem || ""
            if (problem !== "")
                tab.problem = problem
            else
                tab.printed(again)
        })
    }

    // Issued from the editor: its file shown, its pane opened.
    function issued(made) {
        tab.printed(made)
        tab.read()
        tab.openInvoice(made.number)
    }

    function writeMail(number) {
        const answer = JSON.parse(tab.sioul.writeInvoiceMail(number) || "{}")
        if (answer.error) {
            tab.problem = answer.error
            return
        }
        tab.window.openDraft(answer.draft)
    }

    // Paid… (Paid back… on a credit note), Credit note…, a deposit invoice: their forms.
    function askPaid(invoice) {
        paidForm.now().ask(invoice)
    }

    function askCredit(invoice) {
        creditForm.now().ask(invoice)
    }

    function askDeposit(of) {
        depositForm.now().ask(of)
    }

    // A row's menu: at the finger on a phone.
    function menuOf(row, item, x, y) {
        if (item && x !== undefined)
            item.Window.window.menuAt = item.mapToItem(null, x, y)
        rowMenu.now().show(row)
    }

    // Every form and menu closed (the window's pictures).
    function closeForms() {
        paidForm.close()
        creditForm.close()
        depositForm.close()
        rowMenu.close()
    }

    // The order this device kept, then the list.
    Component.onCompleted: {
        const kept = typeof tab.sioul.viewDisplay === "function" ? JSON.parse(tab.sioul.viewDisplay("invoices") || "{}") : {}
        tab.asked = Object.assign({}, tab.asked, { sort: kept.sort || "", reverse: kept.reverse === true })
        tab.read()
    }
    // Back in view: the list read again, and the draft open in the editor
    // when it changed elsewhere meanwhile (the second review of phase 3, R6).
    onVisibleChanged: {
        if (!tab.visible)
            return
        tab.reload()
        if (tab.draftId !== "" && tab.editor !== null)
            (tab.editor as InvoiceEditor).changedElsewhere()
    }

    Connections {
        target: tab.sioul
        ignoreUnknownSignals: true

        // New's draft made (`startNew`): another asker's answer is not this tab's.
        function onInvoiceDraftMade(token, answer) {
            if (token === "" || token !== tab.newAsked)
                return
            tab.newAsked = ""
            tab.made(answer)
        }
    }

    Connections {
        target: tab.sioul

        // An invoice, a draft or a client profile written here or on another
        // device: the list read again; the draft in the editor read again
        // while nothing typed waits, else at its next save (its revision).
        function onInvoicesChanged() {
            if (!tab.visible)
                return
            if (tab.draftId === "")
                tab.reload()
            else if (tab.editor !== null)
                (tab.editor as InvoiceEditor).changedElsewhere()
        }

        function onMoneyChanged() {
            if (tab.visible && tab.draftId === "")
                tab.reload()
        }
    }

    PdfWriter {
        id: pdf
    }

    CareFolderAsk {
        id: careAsk

        objectName: "invoicesCareAsk"
        sioul: tab.sioul
        theme: tab.theme
        onAnswered: number => tab.printAgain(number)
    }

    // The list, its filters, New and the declaration.
    ColumnLayout {
        objectName: "invoicesList"
        visible: !tab.somethingOpen
        anchors.fill: parent
        spacing: 6

        // The views' one head (ViewHead.qml), under the Budgets page's tabs: Chercher, État,
        // Client, Année and the order (by day, by number, by due day; kept on this device),
        // then ⋮ (« Pour la déclaration »). No « new » button: « Nouveau » makes an invoice.
        ViewHead {
            id: head

            objectName: "invoicesHead"
            Layout.fillWidth: true
            sioul: tab.sioul
            theme: tab.theme
            manual: "time#invoices"
            manualAbout: tab.sioul.text("money-tab-invoices")
            filtersSet: ["client", "year", "status", "direction"].filter(k => (tab.asked[k] || []).length > 0).length
            onSearched: words => typing.restart()
            onNewAsked: tab.window.showNewMenu(head.toolsLine)
            onShowAll: tab.ask({ client: [], year: [], status: [], direction: [] })
            moreActions: tab.shown.declares ? [declarationAct, fileAct] : [fileAct]
            sort: SortDrop {
                objectName: "invoicesSort"
                sioul: tab.sioul
                theme: tab.theme
                options: [{ id: "date", text: tab.sioul.text("view-sort-date") }, { id: "number", text: tab.sioul.text("view-sort-number") }, { id: "due", text: tab.sioul.text("view-sort-due") }]
                chosen: tab.asked.sort || "date"
                reverse: tab.asked.reverse === true
                onPicked: id => tab.keepOrder(id, tab.asked.reverse === true)
                onReversed: on => tab.keepOrder(tab.asked.sort || "date", on)
            }

            FilterDrop {
                objectName: "invoicesStatusFilter"
                visible: tab.shown.statuses.length > 1 || tab.asked.status.length > 0
                sioul: tab.sioul
                theme: tab.theme
                kind: "state"
                name: tab.sioul.text("view-filter-state")
                // Checkboxes: several ticked show the invoices of any of them (22 December 2026).
                multi: true
                options: tab.shown.statuses.map(s => ({ id: s.id, text: s.label }))
                chosen: tab.asked.status
                usual: []
                onPicked: ids => tab.ask({ status: ids })
            }
            // Issued and received, told apart once both are there.
            FilterDrop {
                objectName: "invoicesDirectionFilter"
                visible: tab.shown.directions.length > 1 || (tab.asked.direction || []).length > 0
                sioul: tab.sioul
                theme: tab.theme
                kind: "type"
                name: tab.sioul.text("invoice-file-direction")
                multi: true
                options: tab.shown.directions.map(d => ({ id: d.id, text: d.label }))
                chosen: tab.asked.direction || []
                usual: []
                onPicked: ids => tab.ask({ direction: ids })
            }
            FilterDrop {
                objectName: "invoicesClientFilter"
                visible: tab.shown.clients.length > 1
                sioul: tab.sioul
                theme: tab.theme
                kind: "client"
                name: tab.sioul.text(tab.shown.directions.some(d => d.id !== "issued") ? "invoice-file-party" : "view-filter-client")
                // Checkboxes: several ticked show the invoices of any of them (22 December 2026).
                multi: true
                options: tab.shown.clients.map(c => ({ id: c, text: c }))
                chosen: tab.asked.client
                usual: []
                onPicked: ids => tab.ask({ client: ids })
            }
            FilterDrop {
                objectName: "invoicesYearFilter"
                visible: tab.shown.years.length > 1
                sioul: tab.sioul
                theme: tab.theme
                kind: "year"
                name: tab.sioul.text("view-filter-year")
                // Checkboxes: several ticked show the invoices of any of them (22 December 2026).
                multi: true
                options: tab.shown.years.map(y => ({ id: y, text: y }))
                chosen: tab.asked.year
                usual: []
                onPicked: ids => tab.ask({ year: ids })
            }
        }
        Action {
            id: declarationAct

            objectName: "invoicesDeclaration"
            text: tab.sioul.text("receipts-for-declaration")
            onTriggered: tab.declarationAsked("")
        }
        Action {
            id: fileAct

            objectName: "invoicesFile"
            text: tab.sioul.text("invoice-file-ask")
            enabled: !tab.filing
            onTriggered: fileChooser.open()
        }
        Timer {
            id: typing

            interval: 250
            onTriggered: tab.ask({ text: head.searchText })
        }
        Label {
            visible: tab.problem !== ""
            Layout.fillWidth: true
            text: tab.problem
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.warm
        }
        // What the files say besides: a number with no record here, one given twice.
        Repeater {
            model: tab.shown.said

            delegate: Label {
                required property string modelData

                Layout.fillWidth: true
                text: modelData
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: tab.theme.muted
            }
        }
        InvoiceSameAsk {
            objectName: "invoicesSame"
            Layout.fillWidth: true
            sioul: tab.sioul
            theme: tab.theme
            question: tab.shown.questions.length > 0 ? tab.shown.questions[0] : null
            onAnswered: (verb, one, other) => tab.sameAnswered(verb, one, other)
        }
        Label {
            objectName: "invoicesNone"
            visible: tab.listAsk.known && tab.shown.rows.length === 0
            Layout.fillWidth: true
            text: tab.sioul.text("invoices-none") + "\n" + tab.sioul.text("invoice-file-none")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.muted
        }

        // An invoice made, sent, paid or deleted: the list keeps its place (ListPlace.qml); other
        // filters, from its top.
        ListPlace {
            id: listPlace

            view: list
            source: tab.shown.rows
            scope: tab.asked
        }
        ListView {
            id: list

            objectName: "invoicesRows"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: listPlace.rows
            reuseItems: true
            ScrollBar.vertical: ScrollBar {}

            delegate: ItemDelegate {
                id: line

                required property var modelData

                objectName: "invoiceRow"
                width: list.width - 12
                padding: 4
                leftPadding: 0
                readonly property bool menus: !line.modelData.external && !line.modelData.filed
                // Under its name: its number, its day, where it stands; then how else it came and what it lacks.
                readonly property string second: [line.modelData.number !== "" ? line.modelData.number : line.modelData.filed && line.modelData.client === "" ? "" : line.modelData.title, line.modelData.date, line.modelData.status_words, line.modelData.left, line.modelData.sent].concat(line.modelData.remarks || [], [line.modelData.outside ? tab.sioul.text("invoices-changed-outside") : "", line.modelData.source || "", line.modelData.gone ? tab.sioul.text("invoices-external-gone-short") : ""], line.modelData.also || []).filter(t => t !== "").join("  ·  ")
                readonly property string third: [line.modelData.to_complete || ""].concat(line.modelData.differs || [], line.modelData.says || [], [line.modelData.asks ? tab.sioul.text("invoice-file-asks") : ""]).filter(t => t !== "").join("  ·  ")

                Accessible.name: [line.modelData.title, line.modelData.client, line.modelData.total, line.modelData.status_words, line.third].filter(t => (t || "") !== "").join(", ")
                onClicked: tab.openRow(line.modelData)
                // The Menu key: its menu, by the row.
                Keys.onPressed: event => {
                    if (line.menus && tab.theme.menuKey(event, line))
                        tab.menuOf(line.modelData)
                }
                onPressAndHold: {
                    if (line.menus)
                        tab.menuOf(line.modelData, line, line.pressX, line.pressY)
                }

                TapHandler {
                    acceptedButtons: Qt.RightButton
                    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                    onTapped: {
                        if (line.menus)
                            tab.menuOf(line.modelData)
                    }
                }

                contentItem: ColumnLayout {
                    spacing: 0

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Label {
                            Layout.preferredWidth: 80
                            Layout.fillWidth: true
                            text: line.modelData.client !== "" ? line.modelData.client : line.modelData.title
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: tab.theme.text
                        }
                        Label {
                            text: line.modelData.total
                            textFormat: Text.PlainText
                            horizontalAlignment: Text.AlignRight
                            font.features: { "tnum": 1 }
                            color: tab.theme.text
                        }
                        // Its menu, on a phone too (a long press opens it as well); an external or a filed invoice has none.
                        ToolButton {
                            visible: line.menus
                            icon.name: "overflow-menu"
                            icon.color: tab.theme.text
                            Accessible.name: tab.sioul.text("invoices-menu")
                            onClicked: tab.menuOf(line.modelData)
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        text: line.second
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        font.pixelSize: 12
                        color: line.modelData.status === "draft" ? tab.theme.accent : tab.theme.muted
                    }
                    Label {
                        objectName: "invoiceRowMore"
                        visible: line.third !== ""
                        Layout.fillWidth: true
                        text: line.third
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        font.pixelSize: 12
                        color: tab.theme.warm
                    }
                }
            }
        }
    }

    // An external invoice: read only, its ties, its note, its PDF.
    ExternalInvoicePane {
        objectName: "externalInvoicePane"
        visible: tab.external !== null
        anchors.fill: parent
        sioul: tab.sioul
        theme: tab.theme
        view: tab.external
        onBack: tab.back()
        onActed: tab.openExternal(tab.external.address)
        about: tab.external !== null ? tab.besideSaid : null
        onSameAnswered: (verb, one, other) => tab.sameAnswered(verb, one, other)
    }

    // A filed invoice: what was read, to check, its original, its payment, its ties.
    FiledInvoicePane {
        id: filedPane

        objectName: "filedInvoicePane"
        visible: tab.filed !== ""
        anchors.fill: parent
        sioul: tab.sioul
        theme: tab.theme
        view: tab.filedView
        onBack: tab.closeAll()
        onActed: tab.filedAsk.againSaid()
        onRemoved: tab.closeAll()
    }

    // A file of this device dropped on the list: filed as an invoice.
    DropArea {
        id: drop

        anchors.fill: parent
        enabled: !tab.somethingOpen
        keys: ["text/uri-list"]
        onDropped: event => {
            if (!event.hasUrls)
                return
            event.accept(Qt.CopyAction)
            tab.fileInvoices(Array.from(event.urls, u => u.toString()))
        }

        Rectangle {
            visible: drop.containsDrag
            anchors.fill: parent
            color: tab.theme.surface
            opacity: 0.94
            border.color: tab.theme.accent
            border.width: 2
            radius: 8

            Label {
                anchors.centerIn: parent
                width: parent.width - 24
                horizontalAlignment: Text.AlignHCenter
                text: tab.sioul.text("invoice-file-drop")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: tab.theme.text
            }
        }
    }
    FileDialog {
        id: fileChooser

        title: tab.sioul.text("invoice-file-choose")
        fileMode: FileDialog.OpenFiles
        onAccepted: tab.fileInvoices(Array.from(fileChooser.selectedFiles, f => f.toString()))
    }

    // An issued invoice: what it holds, where it stands, its acts.
    ScrollView {
        id: pane

        objectName: "invoicePane"
        visible: tab.invoice !== null
        anchors.fill: parent
        contentWidth: availableWidth

        ColumnLayout {
            width: pane.availableWidth
            spacing: 8

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                BackButton {
                    objectName: "invoicePaneBack"
                    sioul: tab.sioul
                    theme: tab.theme
                    compact: tab.compact
                    onClicked: tab.back()
                }
                // Its words, each selected and copied (CopyText.qml); its number by the menu too.
                CopyText {
                    objectName: "invoicePaneTitle"
                    Layout.fillWidth: true
                    sioul: tab.sioul
                    theme: tab.theme
                    text: tab.invoice ? tab.invoice.title : ""
                    wrapMode: TextEdit.Wrap
                    font.pixelSize: 19
                }
                ToolButton {
                    icon.name: "overflow-menu"
                    icon.color: tab.theme.text
                    Accessible.name: tab.sioul.text("invoices-menu")
                    onClicked: tab.menuOf({ number: tab.invoice.number, draft: "", kind: tab.invoice.kind, title: tab.invoice.title, status: tab.invoice.status })
                }
            }
            CopyText {
                Layout.fillWidth: true
                sioul: tab.sioul
                theme: tab.theme
                text: tab.invoice ? [tab.invoice.client.split("\n")[0], tab.invoice.project, tab.invoice.date].filter(t => t !== "").join("  ·  ") : ""
                wrapMode: TextEdit.Wrap
                color: tab.theme.muted
            }
            CopyText {
                objectName: "invoicePaneStatus"
                Layout.fillWidth: true
                sioul: tab.sioul
                theme: tab.theme
                text: tab.invoice ? [tab.invoice.total, tab.invoice.status_words, tab.invoice.left_words, tab.invoice.sent].filter(t => t !== "").join("  ·  ") : ""
                wrapMode: TextEdit.Wrap
                font.pixelSize: 17
            }
            CopyText {
                visible: tab.invoice !== null && (tab.invoice.due !== "" && tab.invoice.acts.paid || tab.invoice.corrects !== "")
                Layout.fillWidth: true
                sioul: tab.sioul
                theme: tab.theme
                text: tab.invoice ? [tab.invoice.corrects, tab.invoice.acts.paid && tab.invoice.due !== "" ? tab.sioul.textWith("invoices-due-on", "day", tab.invoice.due) : ""].filter(t => t !== "").join("  ·  ") : ""
                wrapMode: TextEdit.Wrap
                color: tab.theme.muted
            }
            Label {
                visible: tab.problem !== ""
                Layout.fillWidth: true
                text: tab.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: tab.theme.warm
            }
            InvoiceAlso {
                objectName: "invoiceAlso"
                Layout.fillWidth: true
                sioul: tab.sioul
                theme: tab.theme
                about: tab.invoice !== null ? tab.besideSaid : null
                onAnswered: (verb, one, other) => tab.sameAnswered(verb, one, other)
            }
            // Changed outside Sioul since it was issued: said calmly, once.
            Repeater {
                model: tab.invoice ? tab.invoice.outside : []

                delegate: Label {
                    required property string modelData

                    objectName: "invoiceOutside"
                    Layout.fillWidth: true
                    text: modelData
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.warm
                }
            }
            // Its acts.
            Flow {
                Layout.fillWidth: true
                spacing: 6

                Button {
                    objectName: "invoicePaid"
                    visible: tab.invoice !== null && tab.invoice.acts.paid
                    text: tab.sioul.text("invoices-paid-ask")
                    highlighted: true
                    onClicked: tab.askPaid(tab.invoice)
                }
                Button {
                    objectName: "invoicePaidBack"
                    visible: tab.invoice !== null && tab.invoice.acts.paid_back
                    text: tab.sioul.text("invoices-paid-back-ask")
                    highlighted: true
                    onClicked: tab.askPaid(tab.invoice)
                }
                Button {
                    objectName: "invoiceMail"
                    visible: tab.invoice !== null && tab.invoice.acts.mail
                    text: tab.sioul.text("invoices-write-mail")
                    icon.name: "mail-message-new"
                    icon.color: tab.theme.text
                    onClicked: tab.writeMail(tab.invoice.number)
                }
                Button {
                    objectName: "invoicePrint"
                    text: tab.sioul.text("invoice-print")
                    onClicked: tab.printAgain(tab.invoice.number)
                }
                Button {
                    objectName: "invoiceCredit"
                    visible: tab.invoice !== null && tab.invoice.acts.credit
                    flat: true
                    text: tab.sioul.text("invoices-credit-ask")
                    onClicked: tab.askCredit(tab.invoice)
                }
                Button {
                    objectName: "invoiceFinal"
                    visible: tab.invoice !== null && tab.invoice.acts.final
                    flat: true
                    text: tab.sioul.text("invoices-final-ask")
                    onClicked: tab.made(tab.sioul.finalInvoice(tab.invoice.number))
                }
            }
            // Its payments, each on its day.
            Label {
                visible: tab.invoice !== null && tab.invoice.payments.length > 0
                Layout.topMargin: 4
                text: tab.sioul.text(tab.invoice && tab.invoice.kind === "credit-note" ? "invoices-paid-back-list" : "invoices-payments")
                font.weight: Font.DemiBold
                color: tab.theme.text
            }
            Repeater {
                model: tab.invoice ? tab.invoice.payments : []

                delegate: ColumnLayout {
                    id: payment

                    required property var modelData

                    Layout.fillWidth: true
                    spacing: 2

                    CopyText {
                        objectName: "invoicePayment"
                        Layout.fillWidth: true
                        sioul: tab.sioul
                        theme: tab.theme
                        text: payment.modelData.words + ((payment.modelData.reached || "") !== "" ? "  ·  " + payment.modelData.reached : "")
                        wrapMode: TextEdit.Wrap
                    }
                    // Billed in another currency: what it came to in the books', said or corrected.
                    Button {
                        objectName: "invoiceReached"
                        Layout.fillWidth: true
                        Layout.maximumWidth: implicitWidth
                        visible: tab.invoice !== null && (tab.invoice.books_currency || "") !== ""
                        flat: true
                        text: visible ? tab.theme.plain(tab.sioul.textWith("invoices-reached-ask", "currency", tab.invoice.books_currency)) : ""
                        onClicked: paidForm.now().askReached(tab.invoice, payment.modelData)
                    }
                }
            }
            Label {
                visible: tab.invoice !== null && (tab.invoice.credit_notes.length > 0 || tab.invoice.deducted_by.length > 0)
                Layout.fillWidth: true
                text: tab.invoice ? [tab.invoice.credit_notes.length > 0 ? tab.sioul.textWith("invoices-credited-by", "numbers", tab.invoice.credit_notes.join(", ")) : "", tab.invoice.deducted_by.length > 0 ? tab.sioul.textWith("invoices-deducted-by", "numbers", tab.invoice.deducted_by.join(", ")) : ""].filter(t => t !== "").join("  ·  ") : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: tab.theme.muted
            }
            // What it bills.
            Label {
                Layout.topMargin: 4
                text: tab.sioul.text("invoices-lines")
                font.weight: Font.DemiBold
                color: tab.theme.text
            }
            Repeater {
                model: tab.invoice ? tab.invoice.lines : []

                delegate: RowLayout {
                    id: billed

                    required property var modelData

                    Layout.fillWidth: true
                    spacing: 8

                    CopyText {
                        Layout.preferredWidth: 80
                        Layout.fillWidth: true
                        sioul: tab.sioul
                        theme: tab.theme
                        text: [billed.modelData.description, billed.modelData.time].filter(t => t !== "").join("  ·  ")
                        wrapMode: TextEdit.Wrap
                    }
                    CopyText {
                        objectName: "invoiceLineAmount"
                        sioul: tab.sioul
                        theme: tab.theme
                        kind: "amount"
                        copyButton: false
                        text: billed.modelData.amount
                        font.features: { "tnum": 1 }
                    }
                }
            }
        }
    }

    // A draft in its editor: made the first time one opens.
    Loader {
        id: editorLoader

        visible: tab.draftId !== ""
        anchors.fill: parent
        active: tab.draftId !== "" || editorLoader.item !== null

        sourceComponent: Component {
            InvoiceEditor {
                sioul: tab.sioul
                theme: tab.theme
                window: tab.window
                onClosed: tab.back()
                onIssued: made => tab.issued(made)
                onDepositAsked: id => tab.askDeposit(id)
            }
        }
        onLoaded: {
            if (tab.draftId !== "")
                (editorLoader.item as InvoiceEditor).load(tab.draftId)
        }
    }

    // A row's menu: Open, Paid…, Write the mail, Print again, Credit note…, Discard.
    Later {
        id: rowMenu

        sourceComponent: Component {
            SioulMenu {
                id: menu

                property var row: null
                readonly property bool draft: menu.row !== null && menu.row.draft !== ""

                function show(row) {
                    menu.row = row
                    menu.popup()
                }

                MenuItem {
                    objectName: "invoiceMenuOpen"
                    text: menu.draft ? tab.theme.plain(menu.row.title) : tab.sioul.text("ui-open")
                    onTriggered: tab.openRow(menu.row)
                }
                MenuItem {
                    objectName: "invoiceMenuPaid"
                    visible: !menu.draft && menu.row !== null && (menu.row.status === "unpaid" || menu.row.status === "partly-paid" || menu.row.status === "to-pay-back")
                    height: visible ? implicitHeight : 0
                    text: tab.sioul.text(menu.row && menu.row.kind === "credit-note" ? "invoices-paid-back-ask" : "invoices-paid-ask")
                    onTriggered: {
                        const shown = JSON.parse(tab.sioul.invoiceShown(menu.row.number) || "{}")
                        if (!shown.error)
                            tab.askPaid(shown)
                    }
                }
                MenuItem {
                    visible: !menu.draft
                    height: visible ? implicitHeight : 0
                    text: tab.sioul.text("invoices-write-mail")
                    onTriggered: tab.writeMail(menu.row.number)
                }
                // Its number, as it is printed, on the clipboard.
                MenuItem {
                    objectName: "invoiceMenuCopyNumber"
                    visible: !menu.draft && menu.row !== null && (menu.row.number || "") !== ""
                    height: visible ? implicitHeight : 0
                    text: tab.sioul.text("copy-reference")
                    onTriggered: {
                        if (tab.sioul.copyText(menu.row.number))
                            tab.sioul.status = tab.sioul.text("ui-copied")
                    }
                }
                MenuItem {
                    visible: !menu.draft
                    height: visible ? implicitHeight : 0
                    text: tab.sioul.text("invoice-print")
                    onTriggered: tab.printAgain(menu.row.number)
                }
                MenuItem {
                    visible: !menu.draft && menu.row !== null && menu.row.kind !== "credit-note" && menu.row.status !== "credited"
                    height: visible ? implicitHeight : 0
                    text: tab.sioul.text("invoices-credit-ask")
                    onTriggered: {
                        const shown = JSON.parse(tab.sioul.invoiceShown(menu.row.number) || "{}")
                        if (!shown.error)
                            tab.askCredit(shown)
                    }
                }
                MenuItem {
                    objectName: "invoiceMenuDiscard"
                    // Never a draft a newer Sioul wrote: read only here (R13).
                    visible: menu.draft && menu.row.read_only !== true
                    height: visible ? implicitHeight : 0
                    text: tab.sioul.text("invoices-discard")
                    onTriggered: {
                        tab.problem = tab.sioul.discardInvoiceDraft(menu.row.draft)
                        tab.read()
                    }
                }
            }
        }
    }

    Later {
        id: paidForm

        sourceComponent: Component {
            InvoicePaidDialog {
                sioul: tab.sioul
                theme: tab.theme
                onPaid: tab.reload()
            }
        }
    }

    Later {
        id: creditForm

        sourceComponent: Component {
            InvoiceCreditDialog {
                sioul: tab.sioul
                theme: tab.theme
                onMade: id => {
                    tab.read()
                    tab.openDraft(id)
                }
            }
        }
    }

    Later {
        id: depositForm

        sourceComponent: Component {
            InvoiceDepositDialog {
                sioul: tab.sioul
                theme: tab.theme
                onMade: id => {
                    tab.read()
                    tab.openDraft(id)
                }
            }
        }
    }
}
