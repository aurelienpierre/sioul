// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Préparer ce qu'il faut » (shared supplies B4, design §5): from an event's
// « Préparer… » (« Plus de choix… ») or from a selection of events and tasks
// in Agenda ▸ Liste or in Tasks. Nothing is typed: « Pour », the things chosen
// (each can be left out); « Les courses » or « La liste à emporter »; « Qui »,
// you alone until the events' guests are ticked, each then assigned, never
// invited; « Liste », the first event's own calendar when it keeps tasks,
// else the usual list. Sioul makes no list on a server. What it offers is
// read off the window's thread (`ask("prepare-sheet")`); « Préparer » makes
// the task there too (`prepareSuppliesAs`), said with Undo.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Dialog {
    id: sheet

    required property var sioul
    required property var theme

    // The addresses asked for (sioul:event/…, sioul:task/…).
    property var asked: []
    // What the sheet offers for them: {things, guests, lists, list}; null while it is read.
    property var offered: null
    // The things left out by a tick taken away, by address.
    property var leftOut: ({})
    property string what: "shopping"
    property bool guests: false
    property string list: ""

    readonly property var chosen: sheet.offered ? sheet.offered.things.filter(t => sheet.leftOut[t.uri] !== true).map(t => t.uri) : []

    // Opened on `uris`: what it offers read again, the choices back to their defaults.
    function begin(uris) {
        sheet.asked = uris
        sheet.offered = null
        sheet.leftOut = ({})
        sheet.what = "shopping"
        sheet.guests = false
        sheet.list = ""
        const kept = sheet.sioul.ask("prepare-sheet", sheet.key())
        if (kept !== "")
            sheet.take(kept)
        sheet.open()
    }

    function key() {
        return JSON.stringify({ for: sheet.asked })
    }

    function take(text) {
        sheet.offered = JSON.parse(text)
        if (sheet.list === "")
            sheet.list = sheet.offered.list || ""
    }

    function make() {
        const order = { for: sheet.chosen, what: sheet.what, guests: sheet.guests && sheet.offered ? sheet.offered.guests.map(g => g.address) : [], list: sheet.list }
        sheet.sioul.prepareSuppliesAs(JSON.stringify(order))
        sheet.close()
    }

    objectName: "prepareSheet"
    modal: true
    anchors.centerIn: Overlay.overlay
    width: Math.min(440, (Overlay.overlay ? Overlay.overlay.width : 440) - 24)
    title: sheet.sioul.text("prepare-title")

    header: DialogHead {
        sioul: sheet.sioul
        theme: sheet.theme
        title: sheet.title
        closes: false
    }

    Connections {
        target: sheet.sioul

        function onAnswered(key, answer) {
            if (key === "prepare-sheet " + sheet.key())
                sheet.take(answer)
        }
    }

    contentItem: ScrollView {
        id: sheetScroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: sheetScroll.availableWidth
            spacing: 6

            Label {
                text: sheet.sioul.text("prepare-for")
                color: sheet.theme.muted
            }
            Repeater {
                model: sheet.offered ? sheet.offered.things : []

                delegate: CheckBox {
                    required property var modelData

                    objectName: "prepareFor:" + modelData.uri
                    Layout.fillWidth: true
                    text: sheet.theme.plain(modelData.title)
                    checked: sheet.leftOut[modelData.uri] !== true
                    onToggled: {
                        const out = Object.assign({}, sheet.leftOut)
                        out[modelData.uri] = !checked
                        sheet.leftOut = out
                    }
                }
            }
            // What it makes: one or the other.
            RadioButton {
                objectName: "prepareShopping"
                text: sheet.sioul.text("needs-shopping")
                checked: sheet.what === "shopping"
                onToggled: sheet.what = "shopping"
            }
            RadioButton {
                objectName: "prepareBring"
                text: sheet.sioul.text("needs-bring")
                checked: sheet.what === "bring"
                onToggled: sheet.what = "bring"
            }
            Label {
                Layout.topMargin: 6
                text: sheet.sioul.text("prepare-who")
                color: sheet.theme.muted
            }
            CheckBox {
                objectName: "prepareYou"
                text: sheet.sioul.text("prepare-you")
                checked: true
                enabled: false
            }
            WrapCheckBox {
                objectName: "prepareGuests"
                Layout.fillWidth: true
                visible: sheet.offered !== null && sheet.offered.guests.length > 0
                text: sheet.sioul.text("prepare-guests")
                checked: sheet.guests
                onToggled: sheet.guests = checked
            }
            Label {
                Layout.topMargin: 6
                text: sheet.sioul.text("prepare-list")
                color: sheet.theme.muted
            }
            ComboBox {
                id: listBox

                objectName: "prepareList"
                Layout.fillWidth: true
                model: (sheet.offered ? sheet.offered.lists : []).map(list => Object.assign({}, list, { name: sheet.theme.plain(list.name) }))
                textRole: "name"
                valueRole: "id"
                currentIndex: sheet.offered ? Math.max(0, sheet.offered.lists.findIndex(l => l.id === sheet.list)) : -1
                onActivated: index => sheet.list = sheet.offered.lists[index].id
            }
        }
    }

    footer: DialogFoot {
        sioul: sheet.sioul
        theme: sheet.theme
        mainName: "prepareMake"
        mainText: sheet.sioul.text("prepare-make")
        mainEnabled: sheet.chosen.length > 0
        onAccepted: sheet.accept()
        onRejected: sheet.reject()
    }
    onAccepted: sheet.make()
}
