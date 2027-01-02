// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Put off… (« Temporiser… », the light cards of 15 December 2026): four lines
// under its button, each saying on its right what it does. Not now: later
// today, after the day's other steps. Not today: back tomorrow with its
// stream (or this turn skipped, for a task that comes back and can be
// skipped), absent for a task that is not negotiable. Do at…: choose the
// time. Give up, set apart by a line, since it is final and not a delay: kept
// struck out, or, on a task that comes back, it will not come back. One menu
// for every place that puts a task off: a task's card (TaskPanel.qml) and
// Now's card (TasksPage.qml). The place does each act (its signals).
//
//     PutOffMenu {
//         sioul: card.sioul
//         theme: card.theme
//         firm: task.non_negotiable
//         repeats: task.repeats
//         uid: task.uid
//         onNotNow: card.sioul.notNow(uid)
//         onNotToday: card.sioul.notToday(uid)
//         onDoAt: card.askDoAt()
//         onGiveUp: card.sioul.setTaskStatus(uid, "cancelled")
//     }

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SioulMenu {
    id: putOff

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // Not negotiable: no « Not today ».
    property bool firm: false
    // It comes back (a repeat).
    property bool repeats: false
    // A task that comes back and can be skipped on a tight day loses its turn with « Not today »
    // (the next branch, chores-model, says it; none can yet).
    property bool skippable: false
    // Give up can be pressed (the task can be changed, and nothing of it is being written).
    property bool canGiveUp: true
    // Its open steps: Give up gives them up too, and its line says how many.
    property int openSteps: 0
    // A routine (chores-routines §4.5, R6): its second line reads the turn, « Pas aujourd'hui » or,
    // once some minutes were spent on it, « Assez pour aujourd'hui », its right side saying what
    // its undone turn does (`tight`: "waits", "skips", "adds"); its last line stops the routine.
    property bool routine: false
    property bool worked: false
    property string tight: ""
    // Its run is planned with a limit: never skipped nor ended here, it comes back tomorrow (`turns::not_today`).
    property bool limited: false
    // The task it is for: its timer running, or a step's, counts as minutes spent once a whole
    // minute is in (`turns::enough_now`), so that the line says what its press does.
    property string uid: ""
    property real nowMs: Date.now()
    readonly property var timer: typeof putOff.sioul.focusSession === "string" && putOff.sioul.focusSession !== "" ? JSON.parse(putOff.sioul.focusSession) : null
    readonly property bool timed: putOff.timer !== null && putOff.uid !== "" && (putOff.timer.of || [putOff.timer.task]).includes(putOff.uid)
                                  && (putOff.timer.paused_at ? putOff.timer.paused_at : putOff.nowMs / 1000) - putOff.timer.start - (putOff.timer.paused || 0) >= 60
    readonly property bool enough: putOff.worked || putOff.timed
    property Timer clock: Timer {
        running: putOff.visible && putOff.timer !== null
        interval: 1000
        repeat: true
        triggeredOnStart: true
        onTriggered: putOff.nowMs = Date.now()
    }

    // « Après… » offered (tasks-availability §6.4): where the place can ask the moment (Now).
    property bool canAfter: false

    signal notNow
    // « Après… »: the place asks the moment (AfterChooser.qml).
    signal after
    signal notToday
    signal doAt
    signal giveUp

    objectName: "taskPutOffMenu"

    // A line of the menu: what it does, and on its right what that means.
    component SaidItem: MenuItem {
        id: said

        property string word: ""
        property string means: ""

        text: said.word
        Accessible.name: said.word + (said.means !== "" ? ", " + said.means : "")
        contentItem: RowLayout {
            spacing: 16

            Label {
                Layout.fillWidth: true
                text: said.word
                textFormat: Text.PlainText
                color: said.enabled ? putOff.theme.text : putOff.theme.muted
            }
            Label {
                visible: said.means !== ""
                text: said.means
                textFormat: Text.PlainText
                font.pixelSize: 13
                color: putOff.theme.muted
            }
        }
    }

    SaidItem {
        objectName: "taskNotNow"
        word: putOff.sioul.text("task-not-now")
        means: putOff.sioul.text("task-not-now-said")
        onTriggered: putOff.notNow()
    }
    // After a moment chosen: what is still to come today, or an hour (§6.4).
    SaidItem {
        objectName: "taskAfter"
        visible: putOff.canAfter
        height: visible ? implicitHeight : 0
        word: putOff.sioul.text("task-after")
        means: putOff.sioul.text("task-after-said")
        onTriggered: putOff.after()
    }
    // Not today: absent for a task that is not negotiable.
    SaidItem {
        objectName: "taskNotToday"
        visible: !putOff.firm
        height: visible ? implicitHeight : 0
        word: putOff.sioul.text(putOff.routine && putOff.enough && !putOff.limited ? "task-enough-today" : "task-not-today")
        means: putOff.limited ? putOff.sioul.text("task-not-today-said")
                              : putOff.routine ? putOff.sioul.text((putOff.enough ? "task-enough-" : "task-not-today-") + (putOff.tight === "skips" || putOff.tight === "adds" ? putOff.tight : "waits"))
                              : putOff.repeats && putOff.skippable ? putOff.sioul.text("task-skip-turn-said") : putOff.sioul.text("task-not-today-said")
        onTriggered: putOff.notToday()
    }
    SaidItem {
        objectName: "taskDoAt"
        word: putOff.sioul.text("task-do-at")
        means: putOff.sioul.text("task-do-at-said")
        onTriggered: putOff.doAt()
    }
    MenuSeparator {}
    SaidItem {
        objectName: "taskGiveUp"
        word: putOff.sioul.text(putOff.routine ? "task-stop-routine" : "task-give-up")
        means: putOff.routine ? putOff.sioul.text("task-stop-routine-said") : putOff.openSteps > 0 ? putOff.sioul.textCounted("task-give-up-said-steps", putOff.openSteps) : putOff.repeats ? putOff.sioul.text("task-give-up-said-repeat") : putOff.sioul.text("task-give-up-said-once")
        enabled: putOff.canGiveUp
        onTriggered: putOff.giveUp()
    }
}
