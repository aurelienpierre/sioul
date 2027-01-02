// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Step by step (« Pas à pas »; docs/tasks.md, "Step by step"): a sequence
// played in a small panel on top, one step at a time, the next one said
// before it comes, the whole sequence as a row of dots. A step given minutes
// has its time draining in a neutral colour; when it is up, the sequence
// moves on by itself if it was asked to, else it waits, saying so, never
// ringing. A step without minutes has no timer at all: Done moves on (a
// countdown is pressure for someone who avoids demands; design 11.4). Done,
// skip, five more minutes, pause, stop: none of them is counted. A step that
// is a task can be timed, when its button is pressed and never by itself
// (the card's own timer, counting up): moving on, or closing, stops it, its
// minutes kept. On a
// computer in a window of its own (RoutinePlayer.qml), on a phone over the
// main window's pages (main.qml), so that a phone's Sioul never has a second
// window (docs/android.md, "One window").

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: player

    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // Over the main window's pages (a phone): edged, as a card.
    property bool inside: false
    // {id, title, auto, step: [{title, minutes, open}]}; null when none plays.
    property var routine: null
    property int index: 0
    property real stepStart: 0
    property real extra: 0
    property real pausedAt: 0
    property real pausedFor: 0
    property real now: Date.now()
    readonly property var steps: player.routine ? player.routine.step : []
    readonly property var step: player.index < player.steps.length ? player.steps[player.index] : null
    readonly property bool finished: player.routine !== null && player.index >= player.steps.length
    readonly property bool paused: player.pausedAt > 0
    readonly property real elapsed: ((player.paused ? player.pausedAt : player.now) - player.stepStart - player.pausedFor) / 1000
    // A step with minutes (or given five more) has a timer; one without has none.
    readonly property bool timed: player.step !== null && (player.step.minutes > 0 || player.extra > 0)
    // At least a second: a timer's time is shared by its length.
    readonly property real length: player.step ? Math.max(1, player.step.minutes * 60 + player.extra) : 1
    readonly property real remaining: player.length - player.elapsed
    readonly property bool over: player.timed && player.remaining <= 0

    // The task this step is, by its UID; "" for a step that is none: no timer of its own then.
    readonly property string stepTask: player.step !== null && (player.step.open || "").startsWith("sioul:task/") ? decodeURIComponent(player.step.open.slice("sioul:task/".length)) : ""
    // The timer running, as Sioul keeps it (`focusSession`), when it is this step's; else null.
    readonly property var timer: player.timerOf(player.sioul.focusSession)
    readonly property int timerMinutes: player.timer === null ? 0 : Math.floor(Math.max(0, (player.timer.paused_at ? player.timer.paused_at : player.now / 1000) - player.timer.start - (player.timer.paused || 0)) / 60)

    onTimerChanged: player.now = Date.now()

    function timerOf(session) {
        if (player.stepTask === "" || typeof session !== "string" || session === "")
            return null
        const read = JSON.parse(session)
        return read.task === player.stepTask ? read : null
    }

    // "12 min", "1 h 05".
    function timeText(m) {
        return m < 60 ? m + " min" : Math.floor(m / 60) + " h" + (m % 60 ? " " + (m % 60 < 10 ? "0" : "") + m % 60 : "")
    }

    // Whether `session` is the timer this panel shows: no other panel does then (main.qml).
    function times(session) {
        return player.timerOf(session) !== null
    }

    // This step left: its timer stops, its minutes kept (said with Undo, as every Stop).
    function endTimer() {
        if (player.timer !== null)
            player.sioul.focusStop(false, "", "")
    }

    // What a step opens: "porch", "sioul:task/<UID>".
    signal openThing(string what)
    // Played: brought to the front (its window shown and raised).
    signal wantsFront()
    // Stopped: its window closes.
    signal stopped()

    function play(routine) {
        player.endTimer()
        player.routine = routine
        player.begin(0)
        player.visible = true
        player.wantsFront()
    }

    // Done, or Skip: the next one, this one's timer stopped.
    function moveOn() {
        player.endTimer()
        player.begin(player.index + 1)
    }

    function begin(index) {
        player.index = index
        player.stepStart = Date.now()
        player.now = player.stepStart
        player.extra = 0
        player.pausedAt = 0
        player.pausedFor = 0
    }

    // Pause, Resume: this step's timer with it, so that the break is not in its minutes.
    function pause() {
        if (player.timer !== null && (player.timer.paused_at > 0) === player.paused)
            player.sioul.focusPause()
        if (player.paused) {
            player.pausedFor += Date.now() - player.pausedAt
            player.pausedAt = 0
        } else {
            player.pausedAt = Date.now()
        }
    }

    function stop() {
        player.endTimer()
        player.routine = null
        player.visible = false
        player.stopped()
    }

    width: 340
    implicitHeight: column.implicitHeight + 32
    height: player.implicitHeight
    visible: false

    Timer {
        running: player.visible && player.timed && !player.paused
        interval: 1000
        repeat: true
        onTriggered: {
            player.now = Date.now()
            if (player.over && player.routine.auto)
                player.moveOn()
        }
    }
    // The minutes of the step's timer, moved on while it runs.
    Timer {
        running: player.visible && player.timer !== null && !player.timer.paused_at && !player.timed
        interval: 15000
        repeat: true
        onTriggered: player.now = Date.now()
    }

    // What the window shows, for the window's images.
    property alias face: face

    Rectangle {
        id: face

        anchors.fill: parent
        color: player.theme.background
        radius: player.inside ? player.theme.radius : 0
        border.width: player.inside ? 1 : 0
        border.color: player.theme.line

        ColumnLayout {
            id: column

            anchors.fill: parent
            anchors.margins: 16
            spacing: 10

            Label {
                Layout.fillWidth: true
                text: player.routine ? player.routine.title : ""
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.pixelSize: 13
                color: player.theme.muted
            }
            // The whole routine: done, now, to come.
            Row {
                spacing: 6

                Repeater {
                    model: player.steps.length

                    delegate: Rectangle {
                        required property int index

                        width: 10
                        height: 10
                        radius: 5
                        color: index < player.index ? player.theme.accent : "transparent"
                        border.color: index <= player.index ? player.theme.accent : player.theme.line
                        border.width: index === player.index ? 2 : 1
                    }
                }
            }
            Label {
                Layout.fillWidth: true
                text: player.finished ? player.sioul.text("routine-finished") : player.step ? player.step.title : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 18
                color: player.theme.text
            }
            // The time left, draining; neutral, whatever is left. None without minutes.
            Rectangle {
                objectName: "routineDrain"
                visible: !player.finished && player.timed
                Layout.fillWidth: true
                Layout.preferredHeight: 6
                radius: 3
                color: player.theme.line

                Rectangle {
                    width: parent.width * Math.max(0, Math.min(1, player.remaining / player.length))
                    height: parent.height
                    radius: 3
                    color: player.theme.accent
                    opacity: 0.6
                }
            }
            Label {
                objectName: "routineLeft"
                visible: !player.finished && player.timed
                Layout.fillWidth: true
                text: player.paused ? player.sioul.text("focus-paused") : player.over ? player.sioul.text("routine-over") : player.sioul.textWith("routine-left", "minutes", String(Math.max(1, Math.ceil(player.remaining / 60))))
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: player.theme.muted
            }
            Label {
                visible: !player.finished
                Layout.fillWidth: true
                text: player.index + 1 < player.steps.length ? player.sioul.textWith("routine-next", "title", player.steps[player.index + 1].title) : player.sioul.text("routine-last")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: player.theme.muted
            }
            RowLayout {
                visible: !player.finished
                Layout.fillWidth: true
                spacing: 6

                Button {
                    objectName: "routineDone"
                    highlighted: true
                    text: player.sioul.text("routine-done")
                    onClicked: player.moveOn()
                }
                Button {
                    visible: player.step !== null && player.step.open !== undefined && player.step.open !== ""
                    text: player.sioul.text("routine-open")
                    onClicked: player.openThing(player.step.open)
                }
                Button {
                    objectName: "routineMore"
                    visible: player.timed
                    flat: true
                    text: player.sioul.text("routine-more")
                    onClicked: player.extra += 300
                }
            }
            // Its timer, when wanted: « Chronométrer cette étape », then its time, a press stops it.
            Button {
                objectName: "routineTime"
                visible: !player.finished && player.stepTask !== ""
                flat: true
                Layout.maximumWidth: parent.width
                icon.name: player.timer !== null ? "media-playback-stop" : "chronometer-start"
                icon.color: player.theme.text
                text: player.theme.plain(player.timer !== null ? player.sioul.textWith(player.timer.paused_at ? "task-timer-paused" : "task-timer-running", "time", player.timeText(player.timerMinutes)) : player.sioul.text("task-time-step"))
                Accessible.name: player.timer !== null ? player.sioul.textWith(player.timer.paused_at ? "task-timer-paused-stop" : "task-timer-running-stop", "time", player.timeText(player.timerMinutes)) : player.sioul.text("task-time-step")
                onClicked: {
                    if (player.timer !== null)
                        player.endTimer()
                    else
                        player.sioul.focusStart(player.stepTask, 0)
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Button {
                    objectName: "routineSkip"
                    visible: !player.finished
                    flat: true
                    text: player.sioul.text("routine-skip")
                    onClicked: player.moveOn()
                }
                Button {
                    objectName: "routinePause"
                    visible: !player.finished && player.timed
                    flat: true
                    text: player.sioul.text(player.paused ? "routine-resume" : "routine-pause")
                    onClicked: player.pause()
                }
                Item {
                    Layout.fillWidth: true
                }
                Button {
                    objectName: "routineStop"
                    flat: !player.finished
                    highlighted: player.finished
                    text: player.sioul.text(player.finished ? "ui-close" : "routine-stop")
                    onClicked: player.stop()
                }
            }
        }
    }
}
