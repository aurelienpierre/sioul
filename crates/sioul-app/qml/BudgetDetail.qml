// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A budget opened: its period in words, its balance as a line
// (days, weeks, months or years; what is planned dotted), and its ledger:
// every movement of the period, newest first. Movements are added by hand
// here, once or recurring. Folded under them, the mail that counts here
// (ProjectMail.qml for a budget): the rules that propose its lines.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: detail

    required property var sioul
    required property var theme
    required property var window
    property string budget: ""
    property string step: "day"
    property date anchor: detail.wall(Date.now())
    property var shown: null
    // The view it scrolls in keeps its place as its movements change (ListPlace.qml).
    property var place: null
    function show(read) {
        if (detail.place === null) {
            detail.shown = read
            return
        }
        // Another budget: from the top.
        detail.place.scope = detail.budget
        detail.place.keep(() => detail.shown = read)
    }
    readonly property var steps: ["day", "week", "month", "year"]
    // A narrow screen (a phone): the title under the arrows, each date under its line.
    readonly property bool narrow: detail.width < 560
    readonly property string inOut: detail.shown ? detail.sioul.text("budget-in") + " " + detail.shown.money_in + "   " + detail.sioul.text("budget-out") + " " + detail.shown.money_out : ""

    signal back

    // An instant (ms) as a date whose own clock reads the time zone Sioul shows
    // (`zone::current`, Settings ▸ Hours ▸ Time zone; `zoneOffset`, JavaScript's own offset back).
    function wall(ms) {
        return new Date(ms + (typeof detail.sioul.zoneOffset === "function" ? detail.sioul.zoneOffset(ms / 1000) + new Date(ms).getTimezoneOffset() * 60000 : 0))
    }

    function iso(d) {
        const pad = n => n < 10 ? "0" + n : String(n)
        return d.getFullYear() + "-" + pad(d.getMonth() + 1) + "-" + pad(d.getDate())
    }

    // Made off the window's thread (`ask`, docs/store.md, "Threads"): the budget's
    // movements are read and counted there; what was last made for it shows at once.
    function asked() {
        return JSON.stringify({ id: detail.budget, anchor: detail.iso(detail.anchor), step: detail.step })
    }
    function reload() {
        if (detail.budget === "") {
            detail.shown = null
            return
        }
        // A stand-in for Sioul without `ask` (the window's tests) gives its own at once.
        if (typeof detail.sioul.ask !== "function") {
            detail.show(JSON.parse(detail.sioul.budgetDetail(detail.budget, detail.iso(detail.anchor), detail.step) || "null"))
            return
        }
        const kept = detail.sioul.ask("budget-detail", detail.asked())
        // Another budget or another stretch than the one shown: nothing of the other kept meanwhile.
        if (kept !== "")
            detail.show(JSON.parse(kept))
        else if (detail.shownKey !== detail.asked())
            detail.shown = null
        detail.shownKey = detail.asked()
    }
    property string shownKey: ""

    // A month or a year away, on the same day or on that month's last: from
    // 31 October, back is 30 September, never 1 October again.
    function move(steps) {
        const a = detail.anchor
        const months = detail.step === "year" || detail.step === "month" ? 12 * steps : steps
        const last = new Date(a.getFullYear(), a.getMonth() + months + 1, 0).getDate()
        detail.anchor = new Date(a.getFullYear(), a.getMonth() + months, Math.min(a.getDate(), last))
        detail.reload()
    }

    spacing: 12
    onBudgetChanged: detail.reload()
    onStepChanged: detail.reload()

    Connections {
        target: detail.sioul
        ignoreUnknownSignals: true

        function onBudgetsChanged() {
            detail.reload()
        }
        // Taken out on its side card: back to the list; changed there: read again.
        function onThingWritten(token, answer) {
            const read = JSON.parse(answer || "{}")
            if (read.kind !== "budget" || read.id !== detail.budget)
                return
            if (read.removed === true)
                detail.back()
            else
                detail.reload()
        }
        // The detail asked (`reload`), the answer to what is asked now only.
        function onAnswered(key, answer) {
            if (key === "budget-detail " + detail.asked() && answer !== "")
                detail.show(JSON.parse(answer))
        }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 6

        // Back to the budgets; on a phone the title bar's back does it: one way back.
        Button {
            visible: !detail.window.compact
            flat: true
            text: "◂  " + detail.sioul.text("budget-back")
            onClicked: detail.back()
        }
        // Its name and period, selected and copied (CopyText.qml), as its words below.
        CopyText {
            objectName: "budgetTitle"
            visible: !detail.narrow
            Layout.fillWidth: true
            sioul: detail.sioul
            theme: detail.theme
            text: detail.shown ? detail.shown.card.title + "  ·  " + detail.shown.period_title : ""
            font.pixelSize: 20
            wrapMode: TextEdit.Wrap
        }
        Item {
            visible: detail.narrow
            Layout.fillWidth: true
        }
        // Edit in words, on a phone too (an icon alone was named on hover only).
        Button {
            flat: true
            // As wide as its words: the style's buttons are 100 pixels at least.
            implicitWidth: implicitContentWidth + leftPadding + rightPadding
            text: detail.sioul.text("ui-edit")
            icon.name: "document-edit"
            icon.color: detail.theme.text
            // Its fields on its side card beside the page (side cards, step 5).
            onClicked: detail.window.openCard({ kind: "budget", itemId: detail.budget })
        }
        Button {
            implicitWidth: 40
            text: "◂"
            Accessible.name: detail.sioul.text("agenda-earlier")
            onClicked: detail.move(-1)
        }
        Button {
            text: detail.sioul.text("agenda-today")
            onClicked: {
                detail.anchor = detail.wall(Date.now())
                detail.reload()
            }
        }
        Button {
            implicitWidth: 40
            text: "▸"
            Accessible.name: detail.sioul.text("agenda-later")
            onClicked: detail.move(1)
        }
    }

    CopyText {
        visible: detail.narrow
        Layout.fillWidth: true
        sioul: detail.sioul
        theme: detail.theme
        text: detail.shown ? detail.shown.card.title + "  ·  " + detail.shown.period_title : ""
        font.pixelSize: 20
        wrapMode: TextEdit.Wrap
    }

    // The budget in words: what is paid, what is still to come, what is
    // left; then how its period should end. No percentage, no colour.
    Repeater {
        model: detail.shown ? detail.shown.card.words : []

        delegate: CopyText {
            required property string modelData

            objectName: "budgetWords"
            Layout.fillWidth: true
            sioul: detail.sioul
            theme: detail.theme
            text: modelData
            wrapMode: TextEdit.Wrap
        }
    }
    CopyText {
        visible: detail.shown !== null && detail.shown.card.verdict !== ""
        Layout.fillWidth: true
        sioul: detail.sioul
        theme: detail.theme
        text: detail.shown ? detail.shown.card.verdict : ""
        wrapMode: TextEdit.Wrap
        font.weight: Font.DemiBold
    }
    // What it is for, which says the hours it is in view; changed in its form ("Edit").
    Label {
        visible: detail.shown !== null
        Layout.fillWidth: true
        text: detail.shown === null ? "" : detail.sioul.textWith("budget-area-line", "areas", detail.shown.area === "" ? detail.sioul.text("area-admin") : detail.shown.area.split("+").map(a => detail.sioul.text("area-" + a)).join(", "))
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 13
        color: detail.theme.muted
    }
    GridLayout {
        Layout.fillWidth: true
        columns: 2
        columnSpacing: detail.theme.gap
        rowSpacing: 4

        Repeater {
            model: detail.shown ? detail.shown.card.figures.reduce((all, f) => all.concat([f.label, f.value]), []) : []

            delegate: Label {
                id: cell

                required property string modelData
                required property int index

                Layout.fillWidth: cell.index % 2 === 0
                Layout.alignment: cell.index % 2 === 0 ? Qt.AlignLeft : Qt.AlignRight
                // A figure keeps its width; its label wraps beside it, never runs under it (the real
                // profile's review of 24 December 2026, a phone: the totals over their labels).
                Layout.minimumWidth: cell.index % 2 === 0 ? 0 : cell.implicitWidth
                Layout.preferredWidth: cell.index % 2 === 0 ? 0 : cell.implicitWidth
                wrapMode: cell.index % 2 === 0 ? Text.Wrap : Text.NoWrap
                text: cell.modelData
                textFormat: Text.PlainText
                color: cell.index % 2 === 0 ? detail.theme.muted : detail.theme.text
                font.features: { "tnum": 1 }
            }
        }
    }

    // The balance.
    Flow {
        Layout.fillWidth: true
        spacing: 4

        Repeater {
            model: detail.steps

            delegate: Button {
                id: stepButton

                required property string modelData
                // It chooses what the balance shows: square, as every filter (Theme.corners).
                property bool chooses: true

                objectName: "budgetStep:" + stepButton.modelData
                text: detail.sioul.text("budget-step-" + stepButton.modelData)
                checkable: true
                checked: detail.step === stepButton.modelData
                flat: detail.step !== stepButton.modelData
                // A click on the step shown unticks it: its binding ticks it again.
                onClicked: {
                    detail.step = stepButton.modelData
                    stepButton.checked = Qt.binding(() => detail.step === stepButton.modelData)
                }
            }
        }
    }
    BalanceChart {
        Layout.fillWidth: true
        Layout.preferredHeight: 200
        theme: detail.theme
        points: detail.shown ? detail.shown.points : []
        low: detail.shown ? detail.shown.low_cents : 0
        high: detail.shown ? detail.shown.high_cents : 0
        target: detail.shown ? detail.shown.target_cents : 0
    }

    // The ledger.
    RowLayout {
        Layout.fillWidth: true
        Layout.topMargin: 6

        Label {
            Layout.fillWidth: true
            text: detail.sioul.text("budget-movements")
            font.weight: Font.DemiBold
            color: detail.theme.text
        }
        Label {
            visible: !detail.narrow
            text: detail.inOut
            textFormat: Text.PlainText
            color: detail.theme.muted
            font.features: { "tnum": 1 }
        }
        Button {
            text: detail.sioul.text("budget-add")
            icon.name: "list-add"
            icon.color: detail.theme.text
            // Its side card where you are, in this budget (card-unity step 11).
            onClicked: detail.window.openCard({ kind: "movement", making: true, fill: { budgets: detail.budget } })
        }
    }
    Label {
        visible: detail.narrow
        Layout.fillWidth: true
        text: detail.inOut
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: detail.theme.muted
        font.features: { "tnum": 1 }
    }
    Repeater {
        model: detail.shown ? detail.shown.movements : []

        delegate: RowLayout {
            id: move

            required property var modelData
            readonly property string placeKey: move.modelData.uri || [move.modelData.date, move.modelData.label, move.modelData.planned].join("\u001d")

            Layout.fillWidth: true
            spacing: 10
            opacity: move.modelData.planned ? 0.75 : 1

            // Right click on a line of the file: tie it to something new or something that exists.
            TapHandler {
                acceptedButtons: Qt.RightButton
                // A touch has no buttons: on a touch screen, the long press below.
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                enabled: move.modelData.uri !== ""
                onTapped: {
                    lineMenu.source = { uri: move.modelData.uri, kind: "budget", key: move.modelData.uri, title: move.modelData.label }
                    lineMenu.line = move.modelData
                    lineMenu.popup()
                }
            }
            // On a touch screen, the menu at a long press.
            TapHandler {
                id: moveHold

                acceptedDevices: PointerDevice.TouchScreen
                onLongPressed: {
                    move.Window.window.menuAt = moveHold.point.scenePosition
                    if (move.modelData.uri === "")
                        return
                    lineMenu.source = { uri: move.modelData.uri, kind: "budget", key: move.modelData.uri, title: move.modelData.label }
                    lineMenu.line = move.modelData
                    lineMenu.popup()
                }
            }

            Label {
                visible: !detail.narrow
                Layout.preferredWidth: 170
                text: move.modelData.date
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.pixelSize: 13
                color: detail.theme.muted
            }
            // The room left: its words cut, never widening the row past a phone's screen.
            ColumnLayout {
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                spacing: 0

                Label {
                    Layout.fillWidth: true
                    text: move.modelData.label + (move.modelData.recurring ? "  ·  " + detail.sioul.text("budget-recurring") : "") + (move.modelData.planned ? "  ·  " + detail.sioul.text("budget-planned") : "")
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    color: detail.theme.text
                }
                Label {
                    visible: detail.narrow
                    Layout.fillWidth: true
                    text: move.modelData.date
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    font.pixelSize: 12
                    color: detail.theme.muted
                }
            }
            Label {
                text: move.modelData.amount
                textFormat: Text.PlainText
                color: move.modelData.incoming ? detail.theme.accent : detail.theme.text
                font.features: { "tnum": 1 }
            }
        }
    }

    SioulMenu {
        id: lineMenu

        property var source: null
        property var line: null

        AddMenu {
            sioul: detail.sioul
            window: detail.window
            source: lineMenu.source
        }
        MenuItem {
            text: detail.sioul.text("ui-link-existing")
            onTriggered: detail.window.linkFrom(lineMenu.source)
        }
        MenuSeparator {}
        MenuItem {
            text: detail.sioul.text("budget-line-change")
            onTriggered: lineChange.now().begin(lineMenu.line)
        }
        MenuItem {
            text: detail.sioul.text("budget-line-remove")
            onTriggered: lineRemove.ask(lineMenu.source.title, detail.sioul.text("budget-line-remove-ask"), detail.sioul.text("budget-line-remove"))
        }
    }

    // A line changed in place: its label, amount and date; its links stay.
    Later {
        id: lineChange

        sourceComponent: Component {
            LineDialog {
                id: lineChangeForm

                sioul: detail.sioul
                theme: detail.theme
                window: detail.window
                onChanged: detail.reload()
            }
        }
    }

    // A line taken out of the file: asked once.
    ConfirmDialog {
        id: lineRemove

        sioul: detail.sioul
        theme: detail.theme
        onConfirmed: {
            // Found again by what its row showed: the file may have changed meanwhile.
            const line = lineMenu.line
            const problem = detail.sioul.removeLine(lineMenu.source.uri, JSON.stringify({ "day": line.day, "value": line.value, "label": line.label }))
            if (problem !== "")
                detail.sioul.status = problem
            detail.reload()
        }
    }

    // The mail that counts here: one block per rule that proposes (or plans) a line of this budget
    // when a message arrives, edited here or on the Rules page alike (ProjectMail.qml), folded.
    Fold {
        objectName: "budgetMailFold"
        visible: detail.budget !== ""
        Layout.fillWidth: true
        Layout.topMargin: detail.theme.labelGap
        theme: detail.theme
        title: detail.sioul.text("budget-mail")

        ProjectMail {
            sioul: detail.sioul
            theme: detail.theme
            window: detail.window
            budget: detail.budget
        }
    }
}
