// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Batch edits in the full lists (8 November 2026): above the task list and
// the Search tab while their Select button is on (10 November 2026: nothing
// showed that a selection existed) or tasks or events are selected (Ctrl or
// Shift with a click, a long press on a touch screen). How many, then what
// changes for all of them in one act, with Undo on the status line: project,
// type, importance, category, day, status, list, Done, Delete; each waits for a first
// row ticked. What a batch leaves out, a meeting with others above all, is
// said under it, each with why (`batch.rs`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: bar

    required property var sioul
    required property var theme
    // What is selected: [{thing, key, uid, title}].
    property var things: []
    // The choices: [{id, label}] for projects and kinds, names for categories,
    // [{id, label, tasks, events}] for lists and calendars.
    property var projects: []
    property var kinds: []
    property var categories: []
    property var lists: []
    // What the last act left out: [{title, why}].
    property var leftOut: []
    // Its list's Select is on: the bar shows, nothing ticked yet.
    property bool selecting: false
    // What its list holds, for the acts offered before a first row is ticked:
    // "tasks", "events" or "both".
    property string offers: "both"

    // In a view's head (ViewHead.qml, `selectionActs`): the acts alone, on one line, since the
    // head says how many and lets go; what does not fit `room` waits in ⋮, in words; what the
    // act left out is said on the status line.
    property bool inHead: false
    property real room: 0
    readonly property bool folded: bar.inHead && acts.wanted > bar.room

    readonly property bool any: bar.things.length > 0
    // An act asked and not answered yet (made off the window's thread, `actOff` "batch"): no second one.
    property bool acting: false
    readonly property bool ready: bar.any && !bar.acting
    readonly property ActsOff acts: ActsOff {
        sioul: bar.sioul
    }
    readonly property bool hasTasks: bar.any ? bar.things.some(t => t.thing === "task") : bar.offers !== "events"
    readonly property bool hasEvents: bar.any ? bar.things.some(t => t.thing === "event") : bar.offers !== "tasks"

    // The selection is to be emptied: after an act, or asked.
    signal cleared
    // « Préparer ce qu'il faut… » for the things picked: their addresses (the host opens the sheet).
    signal prepare(var uris)

    spacing: 4
    visible: bar.any || bar.selecting || bar.leftOut.length > 0

    // One act on everything selected, made off the window's thread (`actOff` "batch", data-loss
    // brief 3: it reads and writes every file selected); what it left out kept to be said.
    function change(asked) {
        if (bar.acting)
            return
        const things = bar.things.map(t => ({ thing: t.thing, key: t.key, uid: t.uid }))
        bar.acting = true
        bar.acts.act("batch", { things: things, asked: asked }, () => bar.sioul.changeThings(JSON.stringify(things), JSON.stringify(asked)), answer => {
            bar.acting = false
            bar.answered(answer)
        })
    }

    function answered(answer) {
        if (answer.error)
            bar.sioul.status = answer.error
        else if (answer.said)
            bar.sioul.status = answer.said
        if (bar.inHead && (answer.left || []).length > 0)
            bar.sioul.status = [answer.said || "", bar.sioul.text("batch-left-title")].concat(answer.left.map(l => l.line)).filter(t => t !== "").join(" ")
        else
            bar.leftOut = answer.left || []
        if (!answer.error)
            bar.cleared()
    }

    function counted(id, n) {
        return typeof bar.sioul.textCounted === "function" ? bar.sioul.textCounted(id, n) : id + ":" + n
    }

    Flow {
        id: acts

        // Its acts side by side at their ease, measured on what is offered, folded or not
        // (« Faites », which folds to its icon, counted at its words' width), ⋮ with them.
        readonly property real wanted: [projectAct, kindAct, areaAct, categoryAct, dateAct, statusAct, listAct, deleteAct].filter(a => a.offered).reduce((sum, a) => sum + a.implicitWidth + acts.spacing, moreActs.implicitWidth + (bar.hasTasks ? Math.max(110, doneWords.width + 64) : 0))
        readonly property TextMetrics doneWords: TextMetrics {
            font: doneAct.font
            text: doneAct.text
        }

        visible: bar.any || bar.selecting
        Layout.fillWidth: true
        spacing: 6

        Label {
            objectName: "batchCount"
            visible: !bar.inHead
            height: clearButton.height
            verticalAlignment: Text.AlignVCenter
            text: bar.any ? bar.counted("batch-selected", bar.things.length) : bar.sioul.text("batch-pick")
            textFormat: Text.PlainText
            color: bar.any ? bar.theme.text : bar.theme.muted
            font.weight: bar.any ? Font.DemiBold : Font.Normal
        }
        Button {
            id: projectAct

            readonly property bool offered: true

            objectName: "batchProject"
            visible: projectAct.offered && !bar.folded
            enabled: bar.ready
            text: bar.sioul.text("batch-project") + " ▾"
            onClicked: projectMenu.popup()

            SioulMenu {
                id: projectMenu

                MenuItem {
                    text: bar.sioul.text("things-no-project")
                    onTriggered: bar.change({ project: ":none" })
                }
                Repeater {
                    model: bar.projects

                    delegate: MenuItem {
                        required property var modelData

                        text: bar.theme.plain(modelData.label)
                        onTriggered: bar.change({ project: modelData.id })
                    }
                }
            }
        }
        Button {
            id: kindAct

            readonly property bool offered: bar.hasTasks

            objectName: "batchKind"
            visible: kindAct.offered && !bar.folded
            enabled: bar.ready
            text: bar.sioul.text("batch-kind") + " ▾"
            onClicked: kindMenu.popup()

            SioulMenu {
                id: kindMenu

                MenuItem {
                    text: bar.sioul.text("things-no-kind")
                    onTriggered: bar.change({ kind: ":none" })
                }
                Repeater {
                    model: bar.kinds

                    delegate: MenuItem {
                        required property var modelData

                        text: bar.theme.plain(modelData.label)
                        onTriggered: bar.change({ kind: modelData.id })
                    }
                }
            }
        }
        // « Domaine » (journeys-chores B6, M3): a domain for every task picked, in one act with Undo.
        Button {
            id: areaAct

            readonly property bool offered: bar.hasTasks

            objectName: "batchArea"
            visible: areaAct.offered && !bar.folded
            enabled: bar.ready
            text: bar.sioul.text("batch-area") + " ▾"
            onClicked: areaMenu.popup()

            SioulMenu {
                id: areaMenu

                MenuItem {
                    text: bar.sioul.text("batch-area-none")
                    onTriggered: bar.change({ area: ":none" })
                }
                Repeater {
                    model: ["work", "admin", "household", "leisure"]

                    delegate: MenuItem {
                        required property string modelData

                        objectName: "batchArea:" + modelData
                        text: bar.sioul.text("area-filter-" + modelData)
                        onTriggered: bar.change({ area: modelData })
                    }
                }
            }
        }
        // How important they are: one word for every task picked. In ⋮ alone, so that the others keep their words.
        Button {
            id: importanceAct

            readonly property bool offered: bar.hasTasks

            objectName: "batchImportance"
            visible: false
            enabled: bar.ready
            text: bar.sioul.text("task-importance") + " ▾"
            onClicked: importanceMenu.popup()

            SioulMenu {
                id: importanceMenu

                Repeater {
                    model: ["important", "normal", "can-wait"]

                    delegate: MenuItem {
                        required property string modelData

                        objectName: "batchImportance:" + modelData
                        text: bar.sioul.text("task-importance-" + modelData)
                        onTriggered: bar.change({ importance: modelData })
                    }
                }
            }
        }
        Button {
            id: categoryAct

            readonly property bool offered: true

            objectName: "batchCategory"
            visible: categoryAct.offered && !bar.folded
            enabled: bar.ready
            text: bar.sioul.text("batch-category") + " ▾"
            onClicked: categoryMenu.popup()

            SioulMenu {
                id: categoryMenu

                MenuItem {
                    text: bar.sioul.text("things-no-category")
                    onTriggered: bar.change({ category: ":none" })
                }
                Repeater {
                    model: bar.categories

                    delegate: MenuItem {
                        required property string modelData

                        text: bar.theme.plain(modelData)
                        onTriggered: bar.change({ category: modelData })
                    }
                }
            }
        }
        Button {
            id: dateAct

            readonly property bool offered: true

            objectName: "batchDate"
            visible: dateAct.offered && !bar.folded
            enabled: bar.ready
            text: bar.sioul.text("batch-date")
            onClicked: datePopup.open()

            Popup {
                id: datePopup

                y: parent.height
                padding: 10
                // Escape, and a phone's Back, close it (SafePopup.qml).
                focus: true
                // Its field lets the focus go, as SafePopup.qml's.
                onClosed: {
                    datePopup.background.focus = true
                    datePopup.background.focus = false
                }

                background: PopupGround {
                    theme: bar.theme
                }

                ColumnLayout {
                    spacing: 6

                    DateField {
                        id: dayField

                        objectName: "batchDay"
                        Layout.preferredWidth: 180
                        theme: bar.theme
                        sioul: bar.sioul
                    }
                    RowLayout {
                        spacing: 6

                        Button {
                            objectName: "batchDateSet"
                            enabled: /^\d{4}-\d{2}-\d{2}$/.test(dayField.date)
                            highlighted: true
                            text: bar.sioul.text("ui-ok")
                            onClicked: {
                                datePopup.close()
                                bar.change({ date: dayField.date })
                            }
                        }
                        Button {
                            objectName: "batchDateNone"
                            visible: bar.hasTasks
                            flat: true
                            text: bar.sioul.text("batch-date-none")
                            onClicked: {
                                datePopup.close()
                                bar.change({ date: "" })
                            }
                        }
                    }
                }
            }
        }
        Button {
            id: statusAct

            readonly property bool offered: true

            objectName: "batchStatus"
            visible: statusAct.offered && !bar.folded
            enabled: bar.ready
            text: bar.sioul.text("batch-status") + " ▾"
            onClicked: statusMenu.popup()

            SioulMenu {
                id: statusMenu

                Repeater {
                    model: bar.hasTasks ? ["needs-action", "in-process", "completed", "cancelled"] : []

                    delegate: MenuItem {
                        required property string modelData

                        text: bar.sioul.text("batch-task-status-" + modelData)
                        onTriggered: bar.change({ status: modelData })
                    }
                }
                MenuSeparator {
                    visible: bar.hasTasks && bar.hasEvents
                    height: visible ? implicitHeight : 0
                }
                Repeater {
                    model: bar.hasEvents ? ["confirmed", "tentative", "cancelled"] : []

                    delegate: MenuItem {
                        required property string modelData

                        text: bar.sioul.text("things-status-" + modelData)
                        onTriggered: bar.change({ status: modelData })
                    }
                }
            }
        }
        Button {
            id: listAct

            readonly property bool offered: bar.lists.length > 0

            objectName: "batchList"
            visible: listAct.offered && !bar.folded
            enabled: bar.ready
            text: bar.sioul.text(bar.hasEvents ? "batch-list" : "task-field-list") + " ▾"
            onClicked: listMenu.popup()

            SioulMenu {
                id: listMenu

                Repeater {
                    // Only where every thing selected can go.
                    model: bar.lists.filter(l => (!bar.hasTasks || l.tasks) && (!bar.hasEvents || l.events))

                    delegate: MenuItem {
                        required property var modelData

                        text: bar.theme.plain(modelData.label)
                        // Where it is kept, its icon before it: this device only, or a server.
                        icon.name: modelData.kept ? (modelData.kept.here ? "drive-harddisk" : "folder-cloud") : ""
                        Accessible.description: modelData.kept ? modelData.kept.words : ""
                        onTriggered: bar.change({ list: modelData.id })
                    }
                }
            }
        }
        Button {
            id: doneAct

            readonly property bool offered: bar.hasTasks

            objectName: "batchDone"
            visible: doneAct.offered
            enabled: bar.ready
            text: bar.sioul.text("batch-done")
            Accessible.name: bar.sioul.text("batch-done")
            // Beside ⋮ on a short line: its icon alone.
            display: bar.folded ? AbstractButton.IconOnly : AbstractButton.TextBesideIcon
            implicitWidth: bar.folded ? 40 : Math.max(implicitBackgroundWidth, implicitContentWidth + leftPadding + rightPadding)
            icon.name: "checkbox"
            onClicked: bar.change({ status: "completed" })
        }
        // The things picked, prepared for in one sheet (shared supplies B4): a shopping or a list to bring.
        // Rarer than the others: in ⋮ alone, never a button of its own in the row (no room taken).
        Button {
            id: prepareAct

            readonly property bool offered: true

            objectName: "batchPrepare"
            visible: false
            enabled: bar.ready
            text: bar.sioul.text("batch-prepare")
            onClicked: bar.prepare(bar.things.map(t => t.thing === "task" ? "sioul:task/" + t.uid : "sioul:event/" + t.uid))
        }
        Button {
            id: deleteAct

            readonly property bool offered: true

            objectName: "batchDelete"
            visible: deleteAct.offered && !bar.folded
            enabled: bar.ready
            text: bar.sioul.text("batch-delete")
            icon.name: "edit-delete"
            onClicked: bar.change({ delete: true })
        }
        // The acts without room, in words; those that set a value open their own menu here.
        ToolButton {
            id: moreActs

            objectName: "batchMore"
            visible: bar.folded || bar.any
            icon.name: "overflow-menu"
            display: AbstractButton.IconOnly
            Accessible.name: bar.sioul.text("view-more-actions")
            onClicked: foldedMenu.popup(moreActs, 0, moreActs.height)

            SioulMenu {
                id: foldedMenu

                objectName: "batchMoreMenu"

                component Act: MenuItem {
                    id: act

                    required property var of
                    property var opens: null

                    objectName: "more:" + act.of.objectName
                    // Unfolded, ⋮ holds what has no button in the row: « Préparer ce qu'il faut… ».
                    visible: act.of.offered && (bar.folded || !act.of.visible)
                    height: visible ? implicitHeight : 0
                    text: bar.theme.plain(act.of.text)
                    onTriggered: act.opens ? act.opens.popup(moreActs, 0, moreActs.height) : act.of.clicked()
                }

                Act {
                    of: statusAct
                    opens: statusMenu
                }
                Act {
                    of: projectAct
                    opens: projectMenu
                }
                Act {
                    of: categoryAct
                    opens: categoryMenu
                }
                Act {
                    of: kindAct
                    opens: kindMenu
                }
                Act {
                    of: importanceAct
                    opens: importanceMenu
                }
                MenuItem {
                    objectName: "more:batchDate"
                    visible: bar.folded
                    height: visible ? implicitHeight : 0
                    text: bar.theme.plain(dateAct.text)
                    onTriggered: {
                        datePopup.parent = moreActs
                        datePopup.x = moreActs.width - datePopup.width
                        datePopup.open()
                    }
                }
                Act {
                    of: listAct
                    opens: listMenu
                }
                Act {
                    of: prepareAct
                }
                Act {
                    of: deleteAct
                }
            }
        }
        ToolButton {
            id: clearButton

            objectName: "batchClear"
            visible: !bar.inHead
            text: "×"
            Accessible.name: bar.sioul.text("batch-clear")
            ToolTip.visible: hovered
            ToolTip.text: bar.sioul.text("batch-clear")
            onClicked: {
                bar.leftOut = []
                bar.cleared()
            }
        }
    }

    // What the last act left as it was, each with why.
    Label {
        visible: bar.leftOut.length > 0
        Layout.fillWidth: true
        text: bar.sioul.text("batch-left-title")
        color: bar.theme.muted
    }
    Repeater {
        model: bar.leftOut

        delegate: Label {
            required property var modelData

            objectName: "batchLeft"
            Layout.fillWidth: true
            text: modelData.line
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: bar.theme.muted
        }
    }
}
