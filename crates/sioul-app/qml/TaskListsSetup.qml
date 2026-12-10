// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Tasks ⚙ ▸ Task lists (one canonical place per setting, 24 November 2026):
// each list that holds only tasks, where it comes from in words (its account
// and server, Sioul's own, an account no longer set up, the extensions that
// fill it), with what Agenda ⚙ ▸ Your agendas offers
// for a calendar, by the same calls: yours renamed here and on its server at
// the next sync (`renameAgenda`, `servers::rename`, with Undo); Remove…
// opens its card (RemovalCard.qml, 9 December 2026): what it holds, its
// tasks moved first into another list or removed with it, a copy set aside
// first; someone else's stopped showing, or hidden on this device when its
// server does not say whose it is; one of an account no longer set up
// removed from this device alone. New task list… makes one, on an account
// you choose, under the name you type (never by Sioul alone). A calendar
// that takes events too is renamed and removed in Your agendas; whose a
// list is, what it is for and who sees it stay there with the other agendas,
// where its card offers the same rename and Remove… (10 December 2026).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: lists

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The agendas as Your agendas reads them (`agendasSetup`): {agendas: [{id, name, place, colour, events, tasks, server}]}.
    property var view: ({ agendas: [] })
    property string problem: ""
    // "New task list…" open.
    property bool making: false
    // The lists that hold only tasks; a calendar of busy blocks Sioul keeps is never one.
    readonly property var shown: (lists.view.agendas || []).filter(a => a.tasks === true && a.events !== true && a.mirror !== true)

    // Off the window's thread (Asked.qml, issue #4).
    function read() {
        viewAsked.again()
    }
    readonly property Asked viewAsked: Asked {
        sioul: lists.sioul
        kind: "agendas-setup"
        direct: () => lists.sioul.agendasSetup() || "{}"
        onArrived: text => {
            try {
                lists.view = JSON.parse(text)
            } catch (e) {
                lists.view = { agendas: [] }
            }
            if (!lists.view.agendas)
                lists.view = { agendas: [] }
        }
    }

    // Remove…: its card (RemovalCard.qml), made the first time it is asked.
    function askRemoval(agenda) {
        removalCard.now().show(agenda.id, agenda.name)
    }

    // The card open now, or null (the tests).
    function card() {
        return removalCard.item
    }

    objectName: "taskListsSetup"
    spacing: lists.theme.rowGap
    Component.onCompleted: lists.read()

    Connections {
        target: lists.sioul

        // A list made, renamed, removed or changed, here or on another device.
        function onAgendasChanged() {
            lists.read()
        }
    }

    Repeater {
        model: lists.shown

        delegate: ColumnLayout {
            id: one

            required property var modelData
            readonly property bool own: one.modelData.server !== undefined && one.modelData.server !== null && one.modelData.server.own === true
            readonly property bool orphan: one.modelData.server !== undefined && one.modelData.server !== null && one.modelData.server.orphan === true

            objectName: "taskListLine"
            Layout.fillWidth: true
            spacing: 4

            RowLayout {
                Layout.fillWidth: true
                spacing: lists.theme.labelGap

                Rectangle {
                    Layout.preferredWidth: 10
                    Layout.preferredHeight: 10
                    radius: 5
                    color: one.modelData.colour || lists.theme.accent
                }
                // Yours: its name to change, sent by the next sync (with Undo on the status line).
                TextField {
                    objectName: "taskListRename"
                    visible: one.own
                    Layout.fillWidth: true
                    text: one.modelData.name
                    Accessible.name: lists.sioul.text("agenda-new-name")
                    onEditingFinished: if (text.trim() !== "" && text.trim() !== one.modelData.name) {
                        lists.problem = lists.sioul.renameAgenda(one.modelData.id, text.trim())
                        lists.read()
                    }
                }
                Label {
                    objectName: "taskListName"
                    visible: !one.own
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    text: one.modelData.name
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    color: lists.theme.text
                }
            }
            // Where it is kept: its icon (this device only, or a server), beside its place.
            RowLayout {
                visible: (one.modelData.place || "") !== ""
                Layout.fillWidth: true
                Layout.leftMargin: lists.theme.indent
                spacing: 4

                PlaceMark {
                    objectName: "taskListPlaceMark"
                    Layout.alignment: Qt.AlignTop
                    kept: one.modelData.kept || null
                }
                Label {
                    Layout.fillWidth: true
                    text: one.modelData.place || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: lists.theme.muted
                }
            }
            // Where it comes from, in words: its account and server, Sioul's own, an account no
            // longer set up, the extensions that fill it (`servers::origin`, 10 December 2026).
            Repeater {
                model: one.modelData.origin || []

                delegate: Label {
                    required property string modelData

                    objectName: "taskListOrigin"
                    Layout.fillWidth: true
                    Layout.leftMargin: lists.theme.indent
                    text: modelData
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: lists.theme.muted
                }
            }
            // Its server refused its last removal: it stays as it was, said.
            Label {
                objectName: "taskListRefused"
                visible: one.modelData.server && (one.modelData.server.refused || "") !== ""
                Layout.fillWidth: true
                Layout.leftMargin: lists.theme.indent
                text: one.modelData.server ? (one.modelData.server.refused || "") : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: lists.theme.warm
            }
            Button {
                objectName: "taskListRemove"
                visible: !!one.modelData.server && one.modelData.server.server !== undefined && (one.own || one.orphan || one.modelData.server.server !== "local")
                Layout.leftMargin: lists.theme.indent
                text: lists.sioul.text(one.own || one.orphan ? "agenda-remove" : "agenda-stop-showing")
                Accessible.name: text + " " + one.modelData.name
                onClicked: lists.askRemoval(one.modelData)
            }
        }
    }
    Label {
        visible: lists.problem !== ""
        Layout.fillWidth: true
        text: lists.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: lists.theme.warm
    }

    // A new list, on an account you choose, under the name you type.
    Button {
        objectName: "taskListNew"
        visible: !lists.making && (lists.view.accounts || []).length > 0
        text: lists.sioul.text("task-list-new")
        onClicked: {
            newList.begin("", "")
            lists.making = true
        }
    }
    NewAgendaForm {
        id: newList

        objectName: "taskListNewForm"
        visible: lists.making
        Layout.fillWidth: true
        Layout.maximumWidth: lists.theme.readable
        sioul: lists.sioul
        theme: lists.theme
        tasksOnly: true
        accounts: lists.view.accounts || []
        persons: lists.view.persons || ({})
        onMade: place => {
            lists.making = false
            lists.read()
        }
        onKept: lists.making = false
    }

    Later {
        id: removalCard

        sourceComponent: Component {
            RemovalCard {
                sioul: lists.sioul
                theme: lists.theme
                onRemoved: lists.read()
            }
        }
    }
}
