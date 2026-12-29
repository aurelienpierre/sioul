// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What did not reach its server, item by item (docs/client.md, "What did
// not reach its server"; 10 December 2026): this device's one log for every
// synced type (events, tasks, contacts, notes, papers, letters), opened from
// an account's card in Settings ▸ Accounts and from a list's "Did not go
// through" in Agenda ⚙. Each line: the item, its type and where it lives,
// and when it was last tried; a press opens its card (RefusedCard.qml) with
// the cause and the ways out. Calm: no count, no badge, no red; a line
// leaves by itself once its item reaches its server.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: log

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // Whose lines: all (""), an account's ("<account>"), a calendar's or list's ("<account>/<id>").
    property string filter: ""
    // The lines (`refusedLog`), the last tried first.
    property var lines: []
    // A line's card: its cause and its ways out; a way taken, the lines read again.
    readonly property RefusedCard card: RefusedCard {
        sioul: log.sioul
        theme: log.theme
        onActed: log.read()
    }

    function read() {
        log.lines = JSON.parse(log.sioul.refusedLog(log.filter) || "[]")
    }

    // Opened afresh, for an account, a list, or everything.
    function show(filter) {
        log.filter = filter || ""
        log.read()
        log.open()
    }

    objectName: "refusedLog"
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(640, (parent ? log.roomWidth : 640) - 2 * log.theme.gap)
    title: log.theme.plain(log.sioul.text("refused-title"))

    header: DialogHead {
        sioul: log.sioul
        theme: log.theme
        title: log.title
        closes: false
    }

    contentItem: ScrollView {
        id: scroll

        implicitHeight: Math.min(column.implicitHeight, (log.parent ? log.roomHeight : 700) - 160)
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            id: column

            width: scroll.availableWidth
            spacing: log.theme.rowGap

            RowLayout {
                Layout.fillWidth: true
                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: log.sioul.text("refused-about-short")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: log.theme.muted
                }
                ManualButton {
                    sioul: log.sioul
                    theme: log.theme
                    notes: [{ text: log.sioul.text("refused-about") }]
                }
            }
            Label {
                objectName: "refusedEmpty"
                visible: log.lines.length === 0
                Layout.fillWidth: true
                text: log.sioul.text("refused-empty")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: log.theme.text
            }
            Repeater {
                model: log.lines

                delegate: ItemDelegate {
                    id: line

                    required property var modelData

                    objectName: "refusedLine"
                    Layout.fillWidth: true
                    Accessible.name: log.theme.plain(line.modelData.title)
                    onClicked: log.card.showEntry(line.modelData)

                    contentItem: ColumnLayout {
                        spacing: 2

                        Label {
                            Layout.fillWidth: true
                            text: line.modelData.title
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font.weight: Font.DemiBold
                            color: log.theme.text
                        }
                        Label {
                            Layout.fillWidth: true
                            text: line.modelData.what + "  ·  " + line.modelData.place
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: log.theme.text
                        }
                        Label {
                            Layout.fillWidth: true
                            text: line.modelData.held ? line.modelData.held_line : line.modelData.when
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: log.theme.muted
                        }
                    }
                }
            }
        }
    }

    footer: DialogFoot {
        objectName: "refusedLogFoot"
        sioul: log.sioul
        theme: log.theme
        cancelText: log.sioul.text("ui-close")
        onRejected: log.close()
    }

}
