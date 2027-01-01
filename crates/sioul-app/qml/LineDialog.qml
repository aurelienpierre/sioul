// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A line of a budget changed in place: its label, amount and date. Its links,
// its budget and the comment saying where it came from stay.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: lineChange

    // It keeps the key of its thing from its opening: it stays as the card under it goes on (TypingEnds.qml).
    readonly property bool keepsItsThing: true

    required property var sioul
    required property var theme
    required property var window

    signal changed

    property string uri: ""
    // The line as its row showed it (day, value, label): found again by it in
    // the file, which may have changed meanwhile (budget.rs, `SeenLine`).
    property string shown: ""
    property string problem: ""

    function begin(line) {
        lineChange.uri = line.uri
        lineChange.shown = JSON.stringify({ "day": line.day, "value": line.value, "label": line.label })
        lineChange.problem = ""
        changeLabel.text = line.label
        changeAmount.text = String(line.value).replace(".", lineChange.window.sioulLocale.decimalPoint)
        changeDay.date = line.day
        lineChange.open()
    }

    // Written into the file when the amount is one; else said here, the form kept open.
    function save() {
        const amount = Number(changeAmount.text.replace(/[\s€]/g, "").replace(",", ".").replace("−", "-"))
        if (!amount) {
            lineChange.problem = lineChange.sioul.text("budget-add-bad-amount")
            return
        }
        const problem = lineChange.sioul.changeLine(lineChange.uri, lineChange.shown, changeLabel.text, amount, changeDay.date)
        if (problem !== "") {
            lineChange.problem = problem
            return
        }
        lineChange.close()
        lineChange.changed()
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(460, (parent ? lineChange.roomWidth : 460) - 2 * lineChange.theme.gap)
    title: lineChange.sioul.text("budget-line-change")

    header: DialogHead {
        sioul: lineChange.sioul
        theme: lineChange.theme
        title: lineChange.title
        closes: false
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        GridLayout {
            width: scroll.availableWidth
            columns: 2
            columnSpacing: 10
            rowSpacing: 8

            Label {
                text: lineChange.sioul.text("budget-add-label")
                color: lineChange.theme.muted
            }
            TextField {
                id: changeLabel

                Layout.fillWidth: true
            }
            Label {
                text: lineChange.sioul.text("budget-add-amount")
                color: lineChange.theme.muted
            }
            TextField {
                id: changeAmount

                Layout.fillWidth: true
                placeholderText: lineChange.sioul.text("budget-add-amount-hint")
                onAccepted: lineChange.save()
            }
            Label {
                text: lineChange.sioul.text("budget-add-date")
                color: lineChange.theme.muted
            }
            DateField {
                id: changeDay

                theme: lineChange.theme
                sioul: lineChange.sioul
                locale: lineChange.window.sioulLocale
                pickLabel: lineChange.sioul.text("event-pick-day")
            }
            Label {
                visible: lineChange.problem !== ""
                Layout.columnSpan: 2
                Layout.fillWidth: true
                text: lineChange.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: lineChange.theme.warm
            }
        }
    }

    // "Save" closes only what was saved.
    footer: DialogFoot {
        sioul: lineChange.sioul
        theme: lineChange.theme
        mainText: lineChange.sioul.text("ui-save")
        onAccepted: lineChange.save()
        onRejected: lineChange.close()
    }
}
