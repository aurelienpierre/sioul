// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Budgets page's Movements tab (docs/accounting.md, "Movements tab";
// the money ledger's design §4): every movement, newest first, the days as
// the list's sections, in pages of 60 (one ListView, as Mail's). The views'
// one head (ViewHead.qml): Chercher, Domaine, Comptes and « Plus de critères… »
// (the page's own sheet), each filter saying its own value; a typed search
// reaches every area. No running total, no count, no red: a sum only when
// the filters ask a question that has one.
// A row opens on a tap, in a pane of its own with Back: every field, where
// each fee was read, what told of it (each opens), what it is tied to. Its
// menu (⋮, a long press, a right click) runs the acts, each with Undo.
// « Nouveau » makes a movement; ⋮ ▸ For the declaration shows the books of a
// declaration's period (sioul_core::books): what to declare and by when, the
// VAT summary, the thresholds, and the receipts book, saved as CSV and PDF;
// each declaration and each DES whose period is over has its "Declared"
// (kept in the invoices' life on every device, with Undo).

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
    // What the filters ask: {text, from, to, account, budget, way, at_least, at_most, told_by}.
    property var asked: ({ text: "", from: "", to: "", account: [], budget: "", way: "", at_least: null, at_most: null, told_by: [] })
    // The last page's answer without its rows: {page, more, total, chips, filter, accounts, budgets, declares}.
    property var shown: ({ page: 0, more: false, total: "", chips: [], filter: null, accounts: [], budgets: [], declares: [] })
    // The movement open in its pane, as `movementDetail` gives it; null for the list.
    property var detail: null
    // The declaration shown, as `declaration` gives it; null for none.
    property var declaration: null
    property string problem: ""
    readonly property bool compact: tab.window.compact === true

    // The rare criteria set (« Plus de critères (n) »): budget, way, days, amount, what told of it.
    readonly property int moreSet: (tab.shown.chips || []).filter(c => c.id !== "account").length

    // The declaration view closed by its Back: the page gives back the tab it came from.
    signal declarationClosed

    // The list read again from its first page, as the filters ask.
    function reload() {
        tab.read(0)
        if (tab.detail !== null)
            tab.openMovement(tab.detail.address)
        if (tab.declaration !== null)
            tab.showDeclaration(tab.declaration.budget, tab.declaration.anchor)
    }

    function read(page) {
        const answer = JSON.parse(tab.sioul.movements(JSON.stringify(Object.assign({}, tab.asked, { page: page }))) || "{}")
        tab.problem = answer.problem || ""
        const rows = answer.rows || []
        // Its rows changed in place: the list keeps its place (ListPlace.qml); other filters, from its top.
        listPlace.keep(() => {
            if (page === 0 && rows.length === 0)
                model.clear()
            for (let i = 0; i < rows.length; ++i) {
                const at = page * 60 + i
                if (at < model.count)
                    model.set(at, rows[i])
                else
                    model.append(rows[i])
            }
            if (page === 0 && model.count > rows.length)
                model.remove(rows.length, model.count - rows.length)
        })
        delete answer.rows
        tab.shown = Object.assign({ page: 0, more: false, total: "", chips: [], filter: null, accounts: [], budgets: [], declares: [] }, answer)
    }

    // The list's end in sight: its next page, while there is one.
    function moreRows() {
        if (tab.shown.more)
            tab.read(tab.shown.page + 1)
    }

    // A filter changed: {its field: its value}.
    function ask(change) {
        tab.asked = Object.assign({}, tab.asked, change)
        tab.read(0)
    }

    // A filter's × pressed: that filter forgotten.
    function forget(id) {
        const cleared = { account: { account: [] }, budget: { budget: "" }, way: { way: "" }, days: { from: "", to: "" }, amount: { at_least: null, at_most: null }, told: { told_by: [] } }
        tab.ask(cleared[id] || {})
    }

    // A movement opened in its pane, by its address (a row, a link, a notice).
    function openMovement(address) {
        const answer = JSON.parse(tab.sioul.movementDetail(address) || "{}")
        if (answer.problem) {
            tab.problem = answer.problem
            tab.detail = null
            return
        }
        tab.declaration = null
        tab.detail = answer
    }

    // A row's menu, at the finger on a phone: its movement in full first, for what it allows.
    function menuOf(address, item, x, y) {
        const row = JSON.parse(tab.sioul.movementDetail(address) || "{}")
        if (row.problem) {
            tab.problem = row.problem
            return
        }
        if (item && x !== undefined)
            item.Window.window.menuAt = item.mapToItem(null, x, y)
        actions.show(row)
    }

    // The declaration view closed: its Back, a phone's Back (BudgetsPage's `back`).
    function closeDeclaration() {
        tab.declaration = null
        tab.declarationClosed()
    }

    // "For the declaration": a declaring budget's period holding `anchor` ("" for today's).
    function showDeclaration(budget, anchor) {
        const answer = JSON.parse(tab.sioul.declaration(budget || "", anchor || "") || "{}")
        if (answer.problem) {
            tab.problem = answer.problem
            return
        }
        tab.detail = null
        tab.declaration = answer
    }

    // "New movement": its side card where you are (card-unity step 11), on the account the
    // tab shows when it shows one.
    function startNew() {
        const accounts = tab.asked.account || []
        tab.window.openCard({ kind: "movement", making: true, fill: accounts.length === 1 ? { account: accounts[0] } : {} })
    }

    // For the window's pictures: the new movement's every detail shown; the first row with fees
    // or a payout (else the first); every form and menu closed.
    function moreNew() {
        const host = tab.window.cardHost
        if (host && host.thingCard && host.thingCard.kind === "movement")
            host.thingCard.allDetails = true
    }

    function firstTold() {
        for (let i = 0; i < model.count; ++i)
            if (model.get(i).second !== "")
                return model.get(i).address
        return model.count > 0 ? model.get(0).address : ""
    }

    function closeForms() {
        const host = tab.window.cardHost
        if (host && host.open && host.kind === "thing")
            host.close()
        actions.closeAll()
    }

    // Opens what a link names: a movement's address, a mail's.
    function open(address) {
        if (address === "")
            return
        if (address.startsWith("sioul:movement/")) {
            tab.openMovement(address)
            return
        }
        tab.window.openThing(JSON.parse(tab.sioul.linkTarget("", address) || "null") || { uri: address, kind: address.startsWith("mid:") ? "mail" : "", key: "" })
    }

    Component.onCompleted: tab.read(0)
    onVisibleChanged: if (tab.visible) tab.reload()

    // Money changed, here or elsewhere: read again while shown.
    Connections {
        target: tab.sioul

        function onMoneyChanged() {
            if (tab.visible)
                tab.reload()
        }

        function onBudgetsChanged() {
            if (tab.visible && tab.detail === null && tab.declaration === null)
                tab.read(0)
        }
    }

    ListModel {
        id: model
    }
    ListPlace {
        id: listPlace

        view: list
        rows: model
        key: "address"
        scope: tab.asked
    }

    Timer {
        id: typing

        interval: 300
        onTriggered: tab.ask({ text: head.searchText })
    }

    // The list, its search and its filters.
    ColumnLayout {
        visible: tab.detail === null && tab.declaration === null
        anchors.fill: parent
        spacing: 6

        // The views' one head (ViewHead.qml), under the Budgets page's tabs: Chercher, Domaine,
        // Comptes, « Plus de critères… » (budget, way, days, amount, what told of it: the
        // page's own sheet), then ⋮ (« Pour la déclaration »). No « new » button (« Nouveau »
        // makes a movement); the filters' chips are gone: each filter says its own value.
        ViewHead {
            id: head

            objectName: "movementsHead"
            Layout.fillWidth: true
            sioul: tab.sioul
            theme: tab.theme
            manual: "budgets#movements"
            manualAbout: tab.sioul.text("money-tab-movements")
            filtersSet: (tab.asked.account.length > 0 ? 1 : 0) + tab.moreSet + (areaDrop.visible && areaDrop.isSet ? 1 : 0)
            onSearched: typing.restart()
            onNewAsked: tab.window.showNewMenu(head.toolsLine)
            onShowAll: {
                head.searchText = ""
                tab.asked = { text: "", from: "", to: "", account: [], budget: "", way: "", at_least: null, at_most: null, told_by: [] }
                tab.sioul.tickBudgetAreas("work+admin+household+leisure")
                tab.read(0)
            }
            moreActions: tab.shown.declares.length > 0 ? [declarationAct] : []

            // What shows: every area until you tick others, at any hour (docs/areas.md); a
            // typed search reaches every area, so the filter steps aside while words are typed.
            AreaDrop {
                id: areaDrop

                objectName: "movementsAreas"
                view: "budgets"
                visible: tab.shown.filter !== null && head.searchText.trim() === ""
                sioul: tab.sioul
                theme: tab.theme
                shown: tab.shown.filter
                onTicked: areas => {
                    tab.sioul.tickBudgetAreas(areas)
                    tab.read(0)
                }
                onHoursKept: {
                    tab.sioul.budgetAreasAsHours()
                    tab.read(0)
                }
            }
            FilterDrop {
                objectName: "movementsAccounts"
                visible: tab.shown.accounts.length > 1
                sioul: tab.sioul
                theme: tab.theme
                kind: "accounts"
                name: tab.sioul.text("view-filter-accounts")
                // Checkboxes: several ticked show the movements of any of them (22 December 2026).
                multi: true
                options: tab.shown.accounts.map(a => ({ id: a.id, text: a.title }))
                chosen: tab.asked.account
                usual: []
                onPicked: ids => tab.ask({ account: ids })
            }
            MoreCriteria {
                objectName: "movementsFilters"
                sioul: tab.sioul
                theme: tab.theme
                setCount: tab.moreSet
                onWanted: filters.now().edit()
            }
        }
        Action {
            id: declarationAct

            objectName: "movementsDeclaration"
            text: tab.sioul.text("receipts-for-declaration")
            onTriggered: tab.showDeclaration(tab.shown.declares[0].id, "")
        }
        // A sum, only when the filters ask a question that has one.
        Label {
            objectName: "movementsTotal"
            visible: tab.shown.total !== ""
            Layout.fillWidth: true
            text: tab.shown.total
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.text
        }
        Label {
            visible: tab.problem !== ""
            Layout.fillWidth: true
            text: tab.problem
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.warm
        }
        Label {
            visible: model.count === 0 && tab.problem === ""
            Layout.fillWidth: true
            text: tab.sioul.text("movements-none")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.muted
        }

        ListView {
            id: list

            objectName: "movementsList"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: model
            reuseItems: true
            ScrollBar.vertical: ScrollBar {}
            onAtYEndChanged: {
                if (list.atYEnd)
                    tab.moreRows()
            }

            section.property: "section"
            section.delegate: Label {
                required property string section

                width: list.width - 12
                topPadding: 10
                bottomPadding: 4
                text: section
                textFormat: Text.PlainText
                font.pixelSize: 13
                font.weight: Font.DemiBold
                color: tab.theme.muted
            }

            delegate: ItemDelegate {
                id: line

                required property string address
                required property string who
                required property string amount
                required property string way
                required property string budget
                required property string standing
                required property string second
                required property string note

                objectName: "movementRow"
                width: list.width - 12
                padding: 4
                leftPadding: 0
                Accessible.name: [line.who, line.amount, line.budget, line.standing].join(", ")
                onClicked: tab.openMovement(line.address)
                // The Menu key: its menu, by the row.
                Keys.onPressed: event => {
                    if (tab.theme.menuKey(event, line))
                        tab.menuOf(line.address)
                }
                onPressAndHold: tab.menuOf(line.address, line, line.pressX, line.pressY)

                TapHandler {
                    acceptedButtons: Qt.RightButton
                    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                    onTapped: tab.menuOf(line.address)
                }

                contentItem: ColumnLayout {
                    spacing: 0

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Label {
                            Layout.preferredWidth: 80
                            Layout.fillWidth: true
                            text: line.who
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: tab.theme.text
                        }
                        Label {
                            text: line.amount
                            textFormat: Text.PlainText
                            horizontalAlignment: Text.AlignRight
                            font.features: { "tnum": 1 }
                            font.weight: line.way === "in" ? Font.DemiBold : Font.Normal
                            color: tab.theme.text
                        }
                        // Its menu, on a phone too (a long press opens it as well): ⋮, the one sign for more.
                        ToolButton {
                            icon.name: "overflow-menu"
                            icon.color: tab.theme.text
                            Accessible.name: tab.sioul.text("movements-menu")
                            onClicked: tab.menuOf(line.address)
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        text: [line.budget, line.standing].filter(t => t !== "").join("  ·  ")
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        font.pixelSize: 12
                        color: tab.theme.muted
                    }
                    // Only when there are fees, or a payout: never a line of its own for nothing.
                    Label {
                        visible: line.second !== "" || line.note !== ""
                        Layout.fillWidth: true
                        text: [line.second, line.note !== "" ? "“" + line.note + "”" : ""].filter(t => t !== "").join("  ·  ")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: 12
                        color: tab.theme.muted
                    }
                }
            }
        }
    }

    // The links toolbar, fixed at the bottom of a movement opened (the light cards, 15 December
    // 2026): Add, Link to…, Links (its ties as a chain, ChainPage.qml), and Delete, its removal
    // by what it is made from (asked once for a deletion; each with Undo); greyed for one put
    // aside already, or one that cannot be removed.
    // Made only while a movement is open: the page keeps its objects few.
    Loader {
        id: movementToolbar

        objectName: "movementToolbar"
        active: tab.detail !== null && (tab.detail.address || "") !== ""
        visible: active
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom

        sourceComponent: Component {
            ThingActions {
                sioul: tab.sioul
                theme: tab.theme
                window: tab.window
                source: tab.detail !== null && (tab.detail.address || "") !== "" ? { uri: tab.detail.address, kind: "budget", key: tab.detail.address, title: tab.detail.who } : null
                deletable: tab.detail !== null && !!tab.detail.allowed && !!tab.detail.allowed.removal && tab.detail.gone !== true
                onDeleteAsked: actions.removeRow(tab.detail)
            }
        }
    }

    // A movement opened: every field, its sources, what it carried, its acts.
    ScrollView {
        id: pane

        objectName: "movementDetail"
        visible: tab.detail !== null
        anchors.fill: parent
        // The links toolbar under it, fixed (the light cards).
        anchors.bottomMargin: movementToolbar.visible ? movementToolbar.height : 0
        contentWidth: availableWidth

        ColumnLayout {
            width: pane.availableWidth
            spacing: 8

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                // Each button as wide as its name, never the style's 100 points: the row
                // fits a phone's 360 points (10 November 2026: ⋮ was past its edge).
                Button {
                    objectName: "movementBack"
                    flat: true
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    text: tab.sioul.text("ui-back")
                    icon.name: "go-previous"
                    icon.color: tab.theme.text
                    onClicked: tab.detail = null
                }
                Item {
                    Layout.fillWidth: true
                }
                Button {
                    visible: tab.detail !== null && tab.detail.allowed.fields.length > 0 && !tab.detail.gone
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    text: tab.sioul.text("movement-change")
                    onClicked: actions.changeNow(tab.detail)
                }
                Button {
                    visible: tab.detail !== null && tab.detail.gone === true
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    text: tab.sioul.text("movement-put-back-button")
                    onClicked: actions.done(tab.sioul.putBackMovement(tab.detail.address))
                }
                ToolButton {
                    visible: tab.detail !== null
                    icon.name: "overflow-menu"
                    icon.color: tab.theme.text
                    Accessible.name: tab.sioul.text("movements-menu")
                    onClicked: actions.show(tab.detail)
                }
            }
            Label {
                Layout.fillWidth: true
                text: tab.detail ? tab.detail.who + "  ·  " + tab.detail.amount : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 19
                color: tab.theme.text
            }
            Repeater {
                model: tab.detail ? tab.detail.lines : []

                delegate: Label {
                    required property string modelData

                    Layout.fillWidth: true
                    text: modelData
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.text
                }
            }
            // What told of it, each opened.
            Flow {
                Layout.fillWidth: true
                spacing: 6

                Repeater {
                    model: tab.detail ? tab.detail.sources.filter(s => s.address !== "") : []

                    delegate: Button {
                        required property var modelData

                        flat: true
                        text: tab.sioul.text("ui-open") + " · " + tab.theme.plain(modelData.words)
                        onClicked: tab.open(modelData.address)
                    }
                }
                Button {
                    visible: tab.detail !== null && tab.detail.carried_by !== ""
                    flat: true
                    text: tab.sioul.text("movement-open-payout")
                    onClicked: tab.openMovement(tab.detail.carried_by)
                }
            }
            // A payout: the payments it carried, each opened.
            Repeater {
                model: tab.detail ? tab.detail.carried : []

                delegate: ItemDelegate {
                    id: carriedRow

                    required property var modelData

                    objectName: "carriedRow"
                    Layout.fillWidth: true
                    onClicked: tab.openMovement(carriedRow.modelData.address)

                    // On a phone its fee goes to the next line, never cut.
                    contentItem: Label {
                        text: carriedRow.modelData.words
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: tab.theme.text
                    }
                }
            }
        }
    }

    // For the declaration: the turnover, then the register's rows.
    ScrollView {
        id: declared

        objectName: "declarationView"
        visible: tab.declaration !== null
        anchors.fill: parent
        contentWidth: availableWidth

        ColumnLayout {
            width: declared.availableWidth
            spacing: 8

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Button {
                    objectName: "declarationBack"
                    flat: true
                    text: tab.sioul.text("ui-back")
                    icon.name: "go-previous"
                    icon.color: tab.theme.text
                    onClicked: tab.closeDeclaration()
                }
                Item {
                    Layout.fillWidth: true
                }
                ToolButton {
                    text: "‹"
                    Accessible.name: tab.sioul.text("receipts-previous")
                    onClicked: tab.showDeclaration(tab.declaration.budget, tab.declaration.previous)
                }
                ToolButton {
                    enabled: tab.declaration !== null && tab.declaration.next !== ""
                    text: "›"
                    Accessible.name: tab.sioul.text("receipts-next")
                    onClicked: tab.showDeclaration(tab.declaration.budget, tab.declaration.next)
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: tab.declaration ? tab.declaration.title : ""
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    font.pixelSize: 19
                    color: tab.theme.text
                }
                PlainComboBox {
                    visible: tab.declaration !== null && tab.declaration.declares.length > 1
                    model: tab.declaration ? tab.declaration.declares.map(b => tab.theme.plain(b.title)) : []
                    currentIndex: tab.declaration ? tab.declaration.declares.findIndex(b => b.id === tab.declaration.budget) : -1
                    onActivated: index => tab.showDeclaration(tab.declaration.declares[index].id, "")
                }
            }
            Repeater {
                model: tab.declaration ? tab.declaration.sentences : []

                delegate: Label {
                    required property string modelData

                    objectName: "declarationSentence"
                    Layout.fillWidth: true
                    text: modelData
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.text
                }
            }
            // "Declared": each declaration and DES of these days whose period is over.
            Repeater {
                model: tab.declaration ? (tab.declaration.marks || []) : []

                delegate: Flow {
                    id: mark

                    required property var modelData

                    objectName: "declarationMark"
                    Layout.fillWidth: true
                    spacing: 6

                    Label {
                        height: declaredButton.height
                        verticalAlignment: Text.AlignVCenter
                        text: mark.modelData.on !== "" ? tab.sioul.textWith("books-declared-on", "what", mark.modelData.what) + " " + mark.modelData.on : mark.modelData.what
                        textFormat: Text.PlainText
                        color: mark.modelData.on !== "" ? tab.theme.muted : tab.theme.text
                    }
                    Button {
                        id: declaredButton

                        objectName: "declaredButton"
                        text: tab.sioul.text(mark.modelData.on !== "" ? "books-not-declared" : "books-declared")
                        flat: mark.modelData.on !== ""
                        icon.name: mark.modelData.on !== "" ? "" : "dialog-ok-apply"
                        icon.color: tab.theme.text
                        onClicked: {
                            tab.problem = tab.sioul.setDeclared(mark.modelData.key, mark.modelData.on === "")
                            tab.showDeclaration(tab.declaration.budget, tab.declaration.anchor)
                        }
                    }
                }
            }
            Button {
                objectName: "receiptsSave"
                text: tab.sioul.text("receipts-save")
                icon.name: "document-save"
                icon.color: tab.theme.text
                onClicked: receiptsFolder.open()
            }
            // The receipts book: day, client, what was paid; its invoice, the nature of what
            // was sold, the means of payment (cash said), and under VAT what is without it.
            Repeater {
                model: tab.declaration ? tab.declaration.rows : []

                delegate: ItemDelegate {
                    id: receipt

                    required property var modelData

                    objectName: "receiptRow"
                    Layout.fillWidth: true
                    padding: 4
                    leftPadding: 0
                    onClicked: tab.openMovement(receipt.modelData.address)

                    contentItem: ColumnLayout {
                        spacing: 0

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8

                            Label {
                                text: receipt.modelData.day
                                textFormat: Text.PlainText
                                font.features: { "tnum": 1 }
                                color: tab.theme.muted
                            }
                            Label {
                                Layout.preferredWidth: 80
                                Layout.fillWidth: true
                                text: receipt.modelData.client
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: tab.theme.text
                            }
                            Label {
                                text: receipt.modelData.gross
                                textFormat: Text.PlainText
                                horizontalAlignment: Text.AlignRight
                                font.features: { "tnum": 1 }
                                color: receipt.modelData.known ? tab.theme.text : tab.theme.muted
                            }
                        }
                        Label {
                            Layout.fillWidth: true
                            text: [receipt.modelData.invoice, receipt.modelData.nature, receipt.modelData.means, receipt.modelData.without].filter(t => !!t).join("  ·  ")
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.pixelSize: 12
                            color: tab.theme.muted
                        }
                    }
                }
            }
        }
    }

    MovementActions {
        id: actions

        sioul: tab.sioul
        theme: tab.theme
        // The window's own, which opens a movement's side card (Change…).
        window: tab.window
        budgets: tab.shown.budgets
        accounts: tab.shown.accounts
        onSaid: (text, ask) => {
            tab.problem = text
            tab.reload()
        }
    }

    // "Filters…": what the list is narrowed to, folded away; a sheet on a phone.
    Later {
        id: filters

        sourceComponent: Component {
            SafeDialog {
                id: sheet

                readonly property var tellers: ["bank", "mail", "plan", "hand"]
                // What told of it, as ticked in the sheet.
                property var told: []

                function edit() {
                    budget.currentIndex = Math.max(0, tab.shown.budgets.findIndex(b => b.id === tab.asked.budget) + 1)
                    way.currentIndex = Math.max(0, ["", "in", "out"].indexOf(tab.asked.way))
                    fromOn.checked = tab.asked.from !== ""
                    from.date = tab.asked.from || new Date().toISOString().slice(0, 10)
                    toOn.checked = tab.asked.to !== ""
                    to.date = tab.asked.to || new Date().toISOString().slice(0, 10)
                    least.text = tab.asked.at_least === null ? "" : String(tab.asked.at_least)
                    most.text = tab.asked.at_most === null ? "" : String(tab.asked.at_most)
                    sheet.told = tab.asked.told_by.slice()
                    sheet.open()
                }

                function amount(text) {
                    const plain = text.replace(/[\s€\u202f\u00a0]/g, "").replace(",", ".")
                    return plain === "" || Number.isNaN(Number(plain)) ? null : Math.abs(Number(plain))
                }

                function apply() {
                    const told = sheet.tellers.filter(t => sheet.told.indexOf(t) >= 0)
                    tab.ask({
                        budget: budget.currentIndex > 0 ? tab.shown.budgets[budget.currentIndex - 1].id : "",
                        way: ["", "in", "out"][way.currentIndex],
                        from: fromOn.checked ? from.date : "",
                        to: toOn.checked ? to.date : "",
                        at_least: sheet.amount(least.text),
                        at_most: sheet.amount(most.text),
                        told_by: told
                    })
                    sheet.close()
                }

                parent: Overlay.overlay
                anchors.centerIn: parent
                modal: true
                width: Math.min(460, (parent ? sheet.roomWidth : 460) - 2 * tab.theme.gap)
                title: tab.sioul.text("movements-filters")

                header: DialogHead {
                    sioul: tab.sioul
                    theme: tab.theme
                    title: sheet.title
                    closes: false
                }

                contentItem: ScrollView {
                    id: sheetScroll

                    contentWidth: availableWidth
                    clip: true

                    GridLayout {
                        width: sheetScroll.availableWidth
                        columns: 2
                        columnSpacing: 10
                        rowSpacing: 8

                        // The account is the head's filter alone (Comptes, checkboxes): one place for it.
                        Label {
                            text: tab.sioul.text("movements-filter-budget")
                            color: tab.theme.muted
                        }
                        PlainComboBox {
                            id: budget

                            Layout.fillWidth: true
                            model: [tab.sioul.text("movements-filter-any")].concat(tab.shown.budgets.map(b => tab.theme.plain(b.title)))
                        }
                        Label {
                            text: tab.sioul.text("movements-filter-way")
                            color: tab.theme.muted
                        }
                        PlainComboBox {
                            id: way

                            Layout.fillWidth: true
                            model: [tab.sioul.text("movements-filter-any"), tab.sioul.text("movements-filter-in"), tab.sioul.text("movements-filter-out")]
                        }
                        CheckBox {
                            id: fromOn

                            text: tab.sioul.text("movements-filter-from-day")
                        }
                        DateField {
                            id: from

                            enabled: fromOn.checked
                            theme: tab.theme
                            sioul: tab.sioul
                            locale: Qt.locale(tab.sioul.text("qt-locale"))
                            pickLabel: tab.sioul.text("event-pick-day")
                        }
                        CheckBox {
                            id: toOn

                            text: tab.sioul.text("movements-filter-to-day")
                        }
                        DateField {
                            id: to

                            enabled: toOn.checked
                            theme: tab.theme
                            sioul: tab.sioul
                            locale: Qt.locale(tab.sioul.text("qt-locale"))
                            pickLabel: tab.sioul.text("event-pick-day")
                        }
                        Label {
                            text: tab.sioul.text("movements-filter-amount")
                            color: tab.theme.muted
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6

                            TextField {
                                id: least

                                Layout.fillWidth: true
                                placeholderText: tab.sioul.text("movements-filter-at-least")
                                horizontalAlignment: Text.AlignRight
                                inputMethodHints: Qt.ImhFormattedNumbersOnly
                            }
                            TextField {
                                id: most

                                Layout.fillWidth: true
                                placeholderText: tab.sioul.text("movements-filter-at-most")
                                horizontalAlignment: Text.AlignRight
                                inputMethodHints: Qt.ImhFormattedNumbersOnly
                            }
                        }
                        Label {
                            Layout.alignment: Qt.AlignTop
                            text: tab.sioul.text("movements-filter-told")
                            color: tab.theme.muted
                        }
                        Flow {
                            Layout.fillWidth: true
                            spacing: 4

                            Repeater {
                                model: sheet.tellers

                                delegate: CheckBox {
                                    required property string modelData

                                    text: tab.sioul.text("movements-told-" + modelData)
                                    checked: sheet.told.indexOf(modelData) >= 0
                                    onToggled: sheet.told = checked ? sheet.told.concat([modelData]) : sheet.told.filter(t => t !== modelData)
                                }
                            }
                        }
                    }
                }

                footer: DialogFoot {
                    sioul: tab.sioul
                    theme: tab.theme
                    mainText: tab.sioul.text("movements-filters-apply")
                    onAccepted: sheet.apply()
                    onRejected: sheet.close()
                }
            }
        }
    }

    // "Save the receipts register…": where, then the CSV written there and its PDF beside it.
    PdfWriter {
        id: pdf
    }
    FolderDialog {
        id: receiptsFolder

        onAccepted: {
            // On Windows the address is file:///C:/…, on Android a folder of the phone's storage (Theme.localPath).
            const folder = tab.theme.localPath(receiptsFolder.selectedFolder)
            if (folder === "" || tab.declaration === null) {
                tab.sioul.status = tab.sioul.text("folder-not-on-device")
                return
            }
            const made = JSON.parse(tab.sioul.saveReceipts(tab.declaration.budget, tab.declaration.anchor, folder) || "{}")
            if (made.error) {
                tab.sioul.status = made.error
                return
            }
            const failed = pdf.write(made.html, made.pdf)
            tab.sioul.status = failed !== "" ? tab.sioul.textWith("invoice-not-written", "path", failed) : tab.sioul.textWith("receipts-saved", "path", made.folder)
        }
    }
}
