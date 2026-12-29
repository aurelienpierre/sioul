// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The routines: the admin window's, made from what is there now, then yours;
// each played, changed on its side card or taken out with « Annuler »; a new
// one written on its side card, one step a line.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: routines

    required property var sioul
    required property var theme
    // The window: a sequence is written on the one side card (ThingCard.qml, side cards step 11).
    property var window: null
    property var list: []

    signal play(var routine)

    // A new reading in place (`ties_read`, the first one too): read again while open; a
    // sequence written or taken out on its card too.
    readonly property Connections reread: Connections {
        target: routines.sioul
        ignoreUnknownSignals: true

        function onTiesRead() {
            if (routines.opened)
                routines.list = JSON.parse(routines.sioul.routines())
        }
        function onThingWritten(token, answer) {
            if (routines.opened && JSON.parse(answer || "{}").kind === "routine")
                routines.list = JSON.parse(routines.sioul.routines())
        }
        function onThingMade(token, answer) {
            if (routines.opened && JSON.parse(answer || "{}").kind === "routine")
                routines.list = JSON.parse(routines.sioul.routines())
        }
    }

    function show() {
        routines.list = JSON.parse(routines.sioul.routines())
        routines.open()
    }

    // A sequence on its side card: one there by its id, a new one (`routine` null) where you are.
    function edit(routine) {
        routines.close()
        if (!routines.window)
            return
        if (routine)
            routines.window.openCard({ kind: "routine", itemId: routine.id, title: routine.title })
        else
            routines.window.openCard({ kind: "routine", making: true, fill: {} })
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(560, (parent ? routines.roomWidth : 560) - 2 * routines.theme.gap)
    title: routines.sioul.text("routines")

    header: DialogHead {
        sioul: routines.sioul
        theme: routines.theme
        title: routines.title
        closes: false
    }

    contentItem: ScrollView {
        id: routinesScroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: routinesScroll.availableWidth
            spacing: 8

            // What a routine is, and what it is for.
            RowLayout {
                Layout.fillWidth: true
                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: routines.sioul.text("routines-what-short")
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: routines.theme.muted
                }
                ManualButton {
                    sioul: routines.sioul
                    theme: routines.theme
                    notes: [{ text: routines.sioul.text("routines-what") }]
                }
            }

            // The list.
            Repeater {
                model: routines.list

                delegate: Rectangle {
                    id: row

                    required property var modelData

                    Layout.fillWidth: true
                    implicitHeight: rowLayout.implicitHeight + 14
                    color: routines.theme.surface
                    border.color: routines.theme.line
                    radius: 4

                    RowLayout {
                        id: rowLayout

                        anchors.fill: parent
                        anchors.margins: 7
                        spacing: 8

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2

                            Label {
                                Layout.fillWidth: true
                                text: row.modelData.title
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: routines.theme.text
                            }
                            Label {
                                Layout.fillWidth: true
                                text: row.modelData.builtin ? routines.sioul.text("routines-builtin") : row.modelData.step.map(s => s.title).join(" → ")
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                maximumLineCount: 2
                                elide: Text.ElideRight
                                font.pixelSize: 12
                                color: routines.theme.muted
                            }
                        }
                        Button {
                            highlighted: true
                            text: routines.sioul.text("routines-play")
                            onClicked: {
                                routines.close()
                                routines.play(row.modelData)
                            }
                        }
                        Button {
                            objectName: "routineChange-" + row.modelData.id
                            visible: !row.modelData.builtin
                            flat: true
                            text: routines.sioul.text("routines-change")
                            onClicked: routines.edit(row.modelData)
                        }
                        // Taken out by the cards' own thread, with « Annuler » (`removeThing`).
                        Button {
                            objectName: "routineRemove-" + row.modelData.id
                            visible: !row.modelData.builtin
                            flat: true
                            text: routines.sioul.text("routines-remove")
                            onClicked: routines.sioul.removeThing("routine-" + Date.now(), "routine", row.modelData.id)
                        }
                    }
                }
            }
        }
    }

    footer: DialogFoot {
        sioul: routines.sioul
        theme: routines.theme
        cancelText: routines.sioul.text("ui-close")
        onRejected: routines.close()

        Button {
            objectName: "routineNew"
            text: routines.sioul.text("routines-new")
            icon.name: "list-add"
            onClicked: routines.edit(null)
        }
    }
}
