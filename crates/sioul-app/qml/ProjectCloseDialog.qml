// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Closing or archiving a project (ProjectsPage.qml: its page and its row's
// menu), asked in one calm line: where it goes and how it comes back; that
// its routes stop bringing new mail into it; and, when it has open tasks,
// how many and what becomes of them: left as they are (the default), marked
// done, or taken out of the project. One press does it, with Undo in the
// status line (`sioul.setProjectState`, docs/projects.md).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: dialog

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    property string projectId: ""
    property string projectTitle: ""
    // "closed" or "archived".
    property string target: "closed"
    // Its open tasks, as its row or page counts them.
    property int openTasks: 0
    // It was current (open or waiting): its routes stop with this; an archive of a closed one says nothing of them.
    property bool current: true
    // What becomes of its open tasks: "leave", "complete", "move".
    property string tasks: "leave"
    property string problem: ""

    // Done: the status line says it, with Undo.
    signal done(string said)

    // Asks to close (`target` "closed") or archive ("archived") the project of `row` ({id, title, state, open_tasks}).
    function ask(row, target) {
        dialog.projectId = row.id
        dialog.projectTitle = row.title
        dialog.target = target
        dialog.openTasks = row.open_tasks || 0
        dialog.current = (row.state || "open") === "open" || row.state === "waiting"
        dialog.tasks = "leave"
        dialog.problem = ""
        dialog.title = dialog.sioul.text(target === "archived" ? "project-archive" : "project-close").replace("…", "")
        dialog.open()
    }

    function confirm() {
        const answer = JSON.parse(dialog.sioul.setProjectState(dialog.projectId, dialog.target, dialog.tasks) || "{}")
        if (answer.error) {
            dialog.problem = answer.error
            return
        }
        dialog.close()
        dialog.done(answer.said || "")
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(460, (parent ? dialog.roomWidth : 460) - 2 * dialog.theme.gap)

    contentItem: ColumnLayout {
        spacing: 8

        Label {
            objectName: "projectCloseAsk"
            Layout.fillWidth: true
            text: dialog.sioul.textWith(dialog.target === "archived" ? "project-archive-ask" : "project-close-ask", "title", dialog.projectTitle)
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: dialog.theme.text
        }
        // Its mail: what came before stays, nothing new comes in.
        Label {
            objectName: "projectCloseRoutes"
            visible: dialog.current
            Layout.fillWidth: true
            text: dialog.sioul.text("project-close-routes")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: dialog.theme.muted
        }
        // Its open tasks: how many, and what becomes of them; left as they are unless you choose.
        Label {
            objectName: "projectCloseTasks"
            visible: dialog.openTasks > 0
            Layout.fillWidth: true
            Layout.topMargin: 4
            text: dialog.sioul.textArgs("project-close-tasks", JSON.stringify({ n: dialog.openTasks }))
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: dialog.theme.text
        }
        Repeater {
            model: dialog.openTasks > 0 ? ["leave", "complete", "move"] : []

            delegate: RadioButton {
                required property string modelData

                objectName: "projectCloseTasks_" + modelData
                Layout.fillWidth: true
                text: dialog.sioul.text("project-tasks-" + modelData)
                checked: dialog.tasks === modelData
                onToggled: {
                    if (checked)
                        dialog.tasks = modelData
                }
            }
        }
        Label {
            visible: dialog.problem !== ""
            Layout.fillWidth: true
            text: dialog.problem
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: dialog.theme.warm
        }
    }

    // The buttons inside an Item: a DialogButtonBox as the footer itself closes
    // the dialog even when the change fails, and what went wrong is never read.
    footer: Item {
        implicitWidth: buttons.implicitWidth
        implicitHeight: buttons.implicitHeight

        DialogButtonBox {
            id: buttons

            anchors.fill: parent

            Button {
                objectName: "projectCloseConfirm"
                text: dialog.sioul.text(dialog.target === "archived" ? "project-archive" : "project-close").replace("…", "")
                highlighted: true
                DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
            }
            Button {
                text: dialog.sioul.text("ui-cancel")
                DialogButtonBox.buttonRole: DialogButtonBox.RejectRole
            }
            onAccepted: dialog.confirm()
            onRejected: dialog.close()
        }
    }
}
