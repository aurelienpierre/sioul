// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One task: a circle to tick, its title, and below, quietly, what matters
// about it: the date asked as time left, how long it takes, what it waits
// for. Nothing is red; a date within a week is in a warmer tone. The same
// task looks the same everywhere: in the list, on the board, in a panel.
// A tick is written off the window's thread (backend `taskwrites`): the row
// shows it at once, says "Saving…" until it is written, and takes no second
// tick meanwhile; one that failed is said under the title, with Try again.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ItemDelegate {
    id: row

    // The task as the core's views give it (`taskview`): its uid, title, status and
    // the words of its details.
    required property var task
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // For the circle's name, said by screen readers in words.
    property var sioul: null
    // Acts whose answer the row waits for, made off the window's thread (ActsOff.qml): its
    // list's one, shared by every row (review 98 R98-4), so that an answer outlives a row made
    // anew; a row given none (a step on a task's card, a test) makes its own at Bring back.
    property var actsOff: null
    // Its details are open in the panel: the row is highlighted.
    property bool selected: false
    // Tighter, its words on one line: on the board, on a phone.
    property bool compact: false
    // Indent for steps, in levels.
    property int depth: 0
    // The view folds a task with steps into one row (List, Board: composed tasks §7.2):
    // its arrow opens its steps under it, or folds them again.
    property bool folds: false
    // A step in its task's form (Edit): a handle drawn, by which it is dragged into its place.
    property bool handle: false
    // The full list's selection, for batch edits (8 November 2026): its
    // Select button, then a click or a tap; Ctrl or Shift with a click, a
    // long press on a touch screen, pick it too (`pick`).
    property bool pickable: false
    property bool picked: false
    // Its list is choosing what to change (its Select, or something picked):
    // a box to tick before it, and a click or a tap picks it.
    property bool selecting: false
    // Its list carries a row by Alt with an arrow (`carry`); else the key goes on to what holds it.
    property bool carries: false
    // The first of its group (a project's tasks): Ctrl+Up and Ctrl+Down stop there (StyleItemDelegate.qml).
    property bool startsGroup: false
    // Pressed with Ctrl ("one") or Shift ("range"): the click that follows picks.
    property string modified: ""

    // A click: its details asked, by its UID.
    signal open(string uid)
    // Its circle ticked: done, or open again.
    signal tick(string uid)
    // A right click or a long press: its menu asked.
    signal menu(var task)
    // Its arrow pressed: its steps shown (`open`), or folded again.
    signal fold(string uid, bool open)
    // Picked or let go for a batch edit; `range`, every row from the last one picked.
    signal pick(string uid, bool range)
    // Shift+Up (-1) or Shift+Down (1): the rows picked from one to the next.
    signal pickNext(string uid, int by)
    // Alt with an arrow: the task itself carried one notch that way ("up", "down", "left",
    // "right"), where its list has one.
    signal carry(string uid, string way)

    // Its writes under way or failed, as the backend says them (`taskSaves`: {saving, problem,
    // failed, to}); null in the usual case, read only when something is saved at all.
    readonly property var save: row.sioul && typeof row.sioul.taskSaves === "string" && row.sioul.taskSaves !== "" ? (JSON.parse(row.sioul.taskSaves)[row.task.uid] || null) : null
    // A tick of its notes being written (`quiet`) changes nothing the row shows: no "Saving…" for it.
    readonly property bool saving: row.save !== null && row.save.saving === true && row.save.quiet !== true
    // Written, its plan not read yet: what was asked stays shown, and no second tick.
    readonly property bool settling: row.save !== null && row.save.settling === true
    // The status shown: a tick asked or written, until its plan is read, else the task's own.
    readonly property string status: row.save !== null && row.save.to ? row.save.to : row.task.status
    // Done or dropped: its circle filled, its title quieter.
    readonly property bool done: row.status === "completed" || row.status === "cancelled"
    // The words under its title that say something: the date asked, the length, the
    // steps, what it waits for, where you stopped.
    // Folded, its one line: its appointment's time and its next step, never a count.
    readonly property var details: row.task.folded ? [row.task.fold_line || "", row.task.comes_back || ""].filter(t => t !== "") : [row.task.comes_back || "", row.task.due, row.task.estimate, row.task.steps, row.task.waits, row.task.stopped].filter(t => t !== "")

    // Enter opens it; Ctrl+Enter ticks it, as its circle does.
    function entered(event) {
        if (!(event.modifiers & Qt.ControlModifier))
            row.open(row.task.uid)
        else if (circle.visible && circle.enabled && !event.isAutoRepeat)
            circle.clicked()
    }

    leftPadding: 8 + row.depth * 22
    padding: row.compact ? 4 : 8
    highlighted: row.selected || row.picked
    onClicked: {
        if (row.modified !== "") {
            row.pick(row.task.uid, row.modified === "range")
            row.modified = ""
            return
        }
        if (row.selecting && row.pickable)
            row.pick(row.task.uid, false)
        else
            row.open(row.task.uid)
    }
    // Space opens it (the button's own press), Ctrl+Space picks it.
    Keys.onSpacePressed: event => {
        event.accepted = row.pickable && (event.modifiers & Qt.ControlModifier) !== 0
        if (event.accepted && !event.isAutoRepeat)
            row.pick(row.task.uid, false)
    }
    Keys.onReturnPressed: event => row.entered(event)
    Keys.onEnterPressed: event => row.entered(event)
    Accessible.name: row.task.title
    Accessible.description: row.done ? "" : row.task.importance_said || ""

    background: Rectangle {
        color: row.highlighted || row.hovered ? row.theme.surface : "transparent"
        radius: row.theme.radius
        border.color: row.visualFocus ? row.theme.focus : row.picked ? row.theme.accent : row.highlighted ? row.theme.line : "transparent"
    }

    // The Menu key: its menu, by the row.
    Keys.onPressed: event => {
        if (row.theme.menuKey(event, row)) {
            row.menu(row.task)
            return
        }
        const held = event.modifiers & ~Qt.KeypadModifier
        const way = ({ [Qt.Key_Up]: "up", [Qt.Key_Down]: "down", [Qt.Key_Left]: "left", [Qt.Key_Right]: "right" })[event.key]
        // A key a button inside the row left is not the row's.
        if (way === undefined || row.Window.activeFocusItem !== row)
            return
        if (held === Qt.ShiftModifier && row.pickable && (way === "up" || way === "down")) {
            event.accepted = true
            row.pickNext(row.task.uid, way === "up" ? -1 : 1)
        } else if (held === Qt.AltModifier && row.carries) {
            event.accepted = true
            // Held down, one column alone: never carried through to the last.
            if (!event.isAutoRepeat || way === "up" || way === "down")
                row.carry(row.task.uid, way)
        }
    }
    // On a touch screen, the menu comes at a long press; letting go then opens nothing.
    // In the full list on a touch screen, a long press picks it instead.
    onPressAndHold: {
        if (row.pickable && row.theme.touch === true) {
            row.pick(row.task.uid, false)
            return
        }
        row.Window.window.menuAt = row.mapToItem(null, row.pressX, row.pressY)
        row.menu(row.task)
    }
    // Ctrl or Shift with a click: picked, never opened. The handlers only see
    // the press; the row's own click picks.
    TapHandler {
        enabled: row.pickable
        acceptedModifiers: Qt.ControlModifier
        onPressedChanged: if (pressed) row.modified = "one"
    }
    TapHandler {
        enabled: row.pickable
        acceptedModifiers: Qt.ShiftModifier
        onPressedChanged: if (pressed) row.modified = "range"
    }
    TapHandler {
        acceptedButtons: Qt.RightButton
        // A touch has no buttons: on a touch screen, the row's long press.
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onTapped: row.menu(row.task)
    }

    contentItem: RowLayout {
        spacing: 10

        // Choosing what to change: its box, ticked while it is picked. Made only then.
        Loader {
            active: row.selecting && row.pickable
            visible: active
            Layout.alignment: Qt.AlignTop
            sourceComponent: CheckBox {
                objectName: "taskRowPick"
                // Its tick follows the selection alone: a click asks, the list picks.
                checkable: false
                checked: row.picked
                padding: 0
                Accessible.name: row.task.title
                onClicked: row.pick(row.task.uid, false)
            }
        }

        // Ticked, it is done; a step started shows half full. While choosing
        // what to change, the box above stands in its place: Done is in the bar.
        // A task with steps is done with its last step: its circle, quieter, says
        // so when pressed (the status line) or hovered, and to screen readers.
        AbstractButton {
            id: circle

            readonly property string bySteps: row.task.has_steps && row.sioul ? row.sioul.text("task-done-by-steps") : ""

            // What a click does, in words: its tip and screen readers say it.
            readonly property string does: circle.bySteps !== "" ? circle.bySteps : row.sioul ? row.sioul.text(row.done ? "task-mark-open" : "task-mark-done") : ""

            objectName: "taskRowCircle"
            visible: !(row.selecting && row.pickable)
            Layout.alignment: Qt.AlignTop
            Layout.topMargin: 2
            implicitWidth: 20
            implicitHeight: 20
            // While its change is written, and until its plan is read, a second click sends nothing.
            enabled: !row.task.read_only && !row.saving && !row.settling
            Accessible.role: Accessible.CheckBox
            Accessible.checkable: true
            Accessible.checked: row.done
            Accessible.name: circle.does
            Accessible.description: row.task.title
            ToolTip.visible: circle.hovered && circle.does !== ""
            ToolTip.text: row.theme.plain(circle.does)
            ToolTip.delay: 400
            HoverHandler {
                cursorShape: circle.enabled && !row.task.has_steps ? Qt.PointingHandCursor : Qt.ArrowCursor
            }
            onClicked: {
                if (row.saving || row.settling)
                    return
                if (circle.bySteps !== "")
                    row.sioul.status = circle.bySteps
                else
                    row.tick(row.task.uid)
            }

            contentItem: Item {}
            background: Rectangle {
                radius: 10
                // A tick under way shows at once, lighter until it is written.
                color: row.done ? row.theme.accent : "transparent"
                opacity: row.saving ? 0.55 : 1
                border.width: (circle.hovered && !row.task.has_steps) || circle.visualFocus ? 2 : 1.5
                border.color: row.task.has_steps ? row.theme.line : circle.hovered ? row.theme.accent : row.theme.muted

                // Hovered, open: the tick it would make, faint, so that the circle reads as "mark done".
                Label {
                    anchors.centerIn: parent
                    visible: !row.done && circle.hovered && circle.enabled && !row.task.has_steps
                    text: "✓"
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    color: row.theme.accent
                }
                // Started: the left half filled.
                Rectangle {
                    visible: row.status === "in-process"
                    x: 3
                    y: 3
                    width: 7
                    height: 14
                    radius: 2
                    color: row.theme.accent
                }
                Label {
                    anchors.centerIn: parent
                    visible: row.done
                    text: row.status === "cancelled" ? "×" : "✓"
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    color: row.theme.accentText
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            // The room left: its words cut or wrapped, never widening the row (a phone's 412 points).
            Layout.preferredWidth: 0
            spacing: 1

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                // One place before the title, made only where it is needed: in the form, a
                // step's handle (it moves by a drag on its row); where the view folds, a task
                // with steps' arrow (composed tasks §7.2).
                Loader {
                    active: row.handle || (row.folds && !!row.task.has_steps)
                    visible: active
                    sourceComponent: ToolButton {
                        objectName: row.handle ? "taskRowHandle" : "taskRowFold"
                        implicitWidth: 24
                        implicitHeight: 24
                        padding: 0
                        // A handle is drawn only: the drag is its row's.
                        enabled: !row.handle
                        text: row.handle ? "⠿" : row.task.folded ? "▸" : "▾"
                        Accessible.name: row.handle || !row.sioul ? "" : row.sioul.text(row.task.folded ? "task-fold-open" : "task-fold-close")
                        onClicked: row.fold(row.task.uid, !!row.task.folded)
                    }
                }
                // Important, or can wait: a flag or a minus, never a colour alone nor an arrow (the
                // fold's); its tip and screen readers say the word. A normal one shows none.
                Loader {
                    active: !!row.task.importance_said && !row.done
                    visible: active
                    sourceComponent: Icon {
                        objectName: "taskRowImportance"
                        iconName: row.task.importance === "important" ? "mail-flag" : "list-remove"
                        size: 14
                        tip: row.task.importance_said || ""
                    }
                }
                // Its kind, quietly: a call, a form, going out…
                Icon {
                    visible: !!row.task.kind
                    iconName: row.task.kind ? row.theme.taskKindIcons[row.task.kind] || "" : ""
                    size: 14
                    opacity: 0.7
                }
                Label {
                    objectName: "taskRowTitle"
                    Layout.fillWidth: true
                    // Its words wrap within the room left, never widening the row.
                    Layout.preferredWidth: 0
                    text: row.task.title
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    font.pixelSize: row.compact ? 14 : 15
                    font.weight: row.task.has_steps ? Font.DemiBold : Font.Normal
                    font.strikeout: row.status === "cancelled"
                    color: row.done ? row.theme.muted : row.theme.text
                }
                // Pinned to a time (its block in your calendar, docs/tasks.md): a small pin and when, quietly.
                Icon {
                    visible: !!row.task.pinned_time && !row.done
                    iconName: "pin"
                    size: 12
                    color: row.theme.accent
                    tip: row.task.pinned || ""
                }
                Label {
                    visible: !!row.task.pinned_time && !row.done
                    text: row.task.pinned_time || ""
                    textFormat: Text.PlainText
                    font.pixelSize: 12
                    font.features: { "tnum": 1 }
                    color: row.theme.accent
                }
                // Its list's colour, named: its tip and screen readers say which list.
                Rectangle {
                    id: listDot

                    readonly property string named: row.sioul && row.task.list !== "" ? row.sioul.textWith("task-row-list", "list", row.task.list) : ""

                    visible: row.task.list !== ""
                    Layout.preferredWidth: 8
                    Layout.preferredHeight: 8
                    radius: 4
                    color: row.task.color ? row.task.color : row.theme.accent
                    Accessible.role: Accessible.StaticText
                    Accessible.name: listDot.named
                    ToolTip.visible: listHover.hovered
                    ToolTip.text: row.theme.plain(listDot.named)
                    ToolTip.delay: 400

                    HoverHandler {
                        id: listHover
                    }
                }
            }
            Label {
                visible: row.details.length > 0 && !row.done
                Layout.fillWidth: true
                text: row.details.join("  ·  ")
                textFormat: Text.PlainText
                elide: Text.ElideRight
                wrapMode: row.compact ? Text.NoWrap : Text.Wrap
                maximumLineCount: row.compact ? 1 : 3
                font.pixelSize: 12
                color: row.task.due_soon ? row.theme.warm : row.theme.muted
            }
            // When it was done: cut within its column, never widening the row (a board's column).
            Label {
                visible: row.done && !!row.task.done_on
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                text: row.task.done_on || ""
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.pixelSize: 12
                color: row.theme.muted
            }
            // Its change being written, said calmly; one that failed, with Try again and Leave it.
            // Made only then: every other row stays as light as before.
            Loader {
                active: row.save !== null && (row.saving || row.save.problem !== "")
                visible: active
                Layout.fillWidth: true
                sourceComponent: Flow {
                    spacing: 8
                    Label {
                        objectName: "taskRowSaving"
                        width: Math.min(implicitWidth, parent.width)
                        height: retryButton.visible ? retryButton.height : implicitHeight
                        verticalAlignment: Text.AlignVCenter
                        text: row.save === null ? "" : row.saving ? row.sioul.text("task-saving") : row.sioul.textWith(row.save.failed === "done" ? "task-save-failed-done" : row.save.failed === "check" ? "task-save-failed-check" : "task-save-failed", "problem", row.save.problem)
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: 12
                        color: row.save !== null && !row.saving ? row.theme.warm : row.theme.muted
                    }
                    Button {
                        id: retryButton

                        objectName: "taskRowRetry"
                        visible: row.save !== null && !row.saving && row.save.problem !== ""
                        flat: true
                        text: row.sioul ? row.sioul.text("task-save-try-again") : ""
                        onClicked: row.sioul.retryTaskSave(row.task.uid)
                    }
                    Button {
                        visible: retryButton.visible
                        flat: true
                        text: row.sioul ? row.sioul.text("task-save-leave") : ""
                        onClicked: row.sioul.setAsideTaskSave(row.task.uid)
                    }
                }
            }
            // Set aside by an appointment over (the done tasks list it, however old):
            // said so, with Bring back, which needs no card (review of 4d7bab4, later 8).
            // Made only then: every other row stays as light as before.
            Loader {
                active: !!row.task.set_aside
                visible: active
                Layout.fillWidth: true
                sourceComponent: RowLayout {
                    id: aside

                    // The list's acts, else its own, made at the first press (Bring back shows here alone).
                    readonly property var actsOff: row.actsOff !== null ? row.actsOff : aside.own
                    property var own: null

                    spacing: 8
                    Component {
                        id: ownActs

                        ActsOff {}
                    }
                    Label {
                        Layout.fillWidth: true
                        text: row.task.set_aside || ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: 12
                        color: row.theme.muted
                    }
                    Button {
                        objectName: "taskRowBringBack"
                        visible: !row.task.read_only && row.sioul !== null
                        flat: true
                        text: row.sioul ? row.sioul.text("appointment-bring-back") : ""
                        onClicked: {
                            const uid = row.task.uid, sioul = row.sioul
                            if (aside.actsOff === null)
                                aside.own = ownActs.createObject(aside, { sioul: sioul })
                            // Its answer said even when the row was made anew meanwhile.
                            aside.actsOff.act("bring-back", { uid: uid }, () => row.sioul.bringBack(uid), answer => {
                                if (answer.error)
                                    sioul.status = answer.error
                            })
                        }
                    }
                }
            }
        }
    }
}
