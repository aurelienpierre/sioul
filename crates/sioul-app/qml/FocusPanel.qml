// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The focus session: a small panel that stays on top while you work in
// another window (a form, a letter): on a computer in a window of its own
// (FocusWindow.qml), on a phone over the main window's pages (main.qml), so
// that a phone's Sioul never has a second window (docs/android.md, "One window"). A soft disc drains as the time chosen
// passes, in a neutral colour; there is no ticking and no sound. Two minutes
// before the end, the disc and a line say it is time to find a stopping point.
// At the end, nothing rings: "Keep going" or "Stop here, it counts". Stopping
// offers one line, "next time, start by…", kept with the task (docs/tasks.md:
// time made visible, transitions as steps, a breadcrumb to come back to).
// « En fond » beside Pause and Stop puts the task in hand in the background
// (docs/tasks.md, "In the background"): it goes on without your hands and
// stays on your mind; under the task in hand, one line per task in the
// background, which a touch takes back in hand. Its menu is made when asked.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: focusWindow

    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // Over the main window's pages (a phone): edged, as a card.
    property bool inside: false
    // The session, as the core keeps it (`focusSession`), parsed.
    property var session: null
    property real now: Date.now() / 1000
    property bool stopping: false
    // A task in hand; without one, the tasks in the background alone.
    readonly property bool inHand: focusWindow.session !== null && focusWindow.session.task !== ""
    // One line per task in the background: {task, title, line, asks, back_at}.
    readonly property var held: focusWindow.session !== null && focusWindow.session.background ? focusWindow.session.background : []
    // The menu of « En fond »: when to come back, where you stopped.
    property bool choosing: false
    // What to do meanwhile, once asked: [{uid, title, line}]; null until asked.
    property var meanwhile: null
    // Why the last act on the background did not go through, else "".
    property string backgroundSaid: ""
    readonly property bool openEnded: focusWindow.inHand && focusWindow.session.planned === 0
    readonly property real elapsed: !focusWindow.inHand ? 0 : Math.max(0, (focusWindow.session.paused_at !== null ? focusWindow.session.paused_at : focusWindow.now) - focusWindow.session.start - focusWindow.session.paused)
    readonly property real remaining: !focusWindow.inHand ? 0 : focusWindow.session.planned * 60 - focusWindow.elapsed
    readonly property bool paused: focusWindow.inHand && focusWindow.session.paused_at !== null
    readonly property bool closing: !focusWindow.openEnded && focusWindow.remaining > 0 && focusWindow.remaining <= 120
    readonly property bool over: !focusWindow.openEnded && focusWindow.remaining <= 0
    // A slow fill, then a drain: the share of the time chosen still left.
    readonly property real leftShare: focusWindow.openEnded || !focusWindow.inHand ? 1 : Math.max(0, Math.min(1, focusWindow.remaining / (focusWindow.session.planned * 60)))

    // Stopped here, and the day closed: the main window says where everything went.
    signal closeDay()
    // Time to move: brought to the front (its window raised).
    signal wantsFront()

    function minutes(seconds) {
        return Math.max(0, Math.ceil(seconds / 60))
    }

    function line() {
        if (focusWindow.paused)
            return focusWindow.sioul.text("focus-paused")
        if (focusWindow.openEnded)
            return focusWindow.sioul.textWith("focus-so-far", "minutes", String(Math.floor(focusWindow.elapsed / 60)))
        if (focusWindow.over)
            return focusWindow.sioul.text("focus-over")
        if (focusWindow.closing)
            return focusWindow.sioul.text("focus-two-left")
        return focusWindow.sioul.textWith("focus-left", "minutes", String(focusWindow.minutes(focusWindow.remaining)))
    }

    // The task in hand put in the background: back in `minutes`, or at `at` ("10:45"), else when you want.
    function putInBackground(minutes, at) {
        const line = focusWindow.choosing && menu.made ? menu.made.line : ""
        // Closed first: the answer may bring another session.
        focusWindow.choosing = false
        focusWindow.backgroundSaid = focusWindow.sioul.focusBackground("", minutes, at, line)
        focusWindow.meanwhile = null
    }

    // A task the last Start ended, kept in the background after all.
    function keepInBackground(task) {
        focusWindow.backgroundSaid = focusWindow.sioul.focusBackground(task, 0, "", "")
    }

    // A line touched: its task back in hand.
    function takeBack(task) {
        focusWindow.backgroundSaid = focusWindow.sioul.focusBack(task)
        focusWindow.meanwhile = null
    }

    // « Que faire en attendant ? »: the minutes until the soonest return, else a quarter of an hour.
    function askMeanwhile() {
        let left = 0
        for (const h of focusWindow.held) {
            if (h.back_at > 0) {
                const minutes = Math.floor((h.back_at - focusWindow.now) / 60)
                if (minutes > 0 && (left === 0 || minutes < left))
                    left = minutes
            }
        }
        focusWindow.meanwhile = JSON.parse(focusWindow.sioul.focusMeanwhile(left > 0 ? left : 15))
    }

    function stop(done) {
        const note = breadcrumb.text
        const did = roundDid.text
        // Cleared first: the answer may bring another session.
        breadcrumb.clear()
        roundDid.clear()
        focusWindow.stopping = false
        return focusWindow.sioul.focusStop(done, note, did)
    }

    // The round in hand, {task, start}: what is typed here is its own.
    property var round: null
    // It ended elsewhere (a Start on another task, another device's Stop): what was being typed is
    // written on it, and the forms close, before the next one is in hand.
    function leaveRound(): void {
        const left = focusWindow.round
        focusWindow.round = null
        if (left === null)
            return
        Qt.inputMethod.commit()
        let note = ""
        if (focusWindow.stopping)
            note = breadcrumb.text
        else if (focusWindow.choosing && menu.made)
            note = menu.made.line
        else if (focusWindow.breaking && stoppedLine.text !== stoppedLine.before)
            note = stoppedLine.text
        const did = focusWindow.stopping ? roundDid.text : ""
        breadcrumb.clear()
        roundDid.clear()
        focusWindow.stopping = false
        focusWindow.choosing = false
        if (note.trim() !== "" || did.trim() !== "")
            focusWindow.sioul.leaveRound(left.task, left.start, note, did)
    }

    width: 320
    implicitHeight: column.implicitHeight + 32
    height: focusWindow.implicitHeight
    visible: focusWindow.session !== null

    // The pause to move: minutes of focus between two (Health page), 0 when off;
    // the focus counted at the last offer; offered now; taken now.
    property int moveEvery: 0
    property real movedAt: 0
    property bool moving: false
    property bool breaking: false
    property real sessionStart: 0

    // A new session counts from zero, with the pause as the Health page sets it now.
    onSessionChanged: {
        const inHand = focusWindow.session !== null && focusWindow.session.task !== "" ? { task: focusWindow.session.task, start: focusWindow.session.start } : null
        if (focusWindow.round !== null && (inHand === null || inHand.task !== focusWindow.round.task || inHand.start !== focusWindow.round.start))
            focusWindow.leaveRound()
        focusWindow.round = inHand
        if (focusWindow.session === null || focusWindow.session.task === "") {
            focusWindow.choosing = false
            focusWindow.moving = false
            focusWindow.breaking = false
            focusWindow.sessionStart = 0
            return
        }
        if (focusWindow.session.start !== focusWindow.sessionStart) {
            focusWindow.sessionStart = focusWindow.session.start
            focusWindow.movedAt = 0
            focusWindow.moving = false
            focusWindow.breaking = false
            focusWindow.moveEvery = focusWindow.sioul.movementMinutes()
        }
    }

    // Time to move: asked, never imposed. The session goes on until you pause
    // it: something urgent may come first, and a pause missed must not stop
    // the time counted. Unanswered, it stays asked; "Not now" asks again later.
    function checkMove() {
        if (focusWindow.moveEvery <= 0 || focusWindow.paused || focusWindow.moving || !focusWindow.inHand)
            return
        if (focusWindow.elapsed - focusWindow.movedAt >= focusWindow.moveEvery * 60) {
            focusWindow.moving = true
            focusWindow.movedAt = focusWindow.elapsed
            focusWindow.wantsFront()
        }
    }

    // Paused for it: a line on where you stopped, for when you are back.
    function takeBreak() {
        focusWindow.breaking = true
        if (!focusWindow.paused)
            focusWindow.sioul.focusPause()
        stoppedLine.before = focusWindow.session ? focusWindow.session.stopped : ""
        stoppedLine.text = stoppedLine.before
        stoppedLine.forceActiveFocus()
    }

    function notNow() {
        focusWindow.moving = false
    }

    function backFromMoving() {
        if (focusWindow.breaking && stoppedLine.text.trim() !== "")
            focusWindow.sioul.setStopped(stoppedLine.text)
        focusWindow.moving = false
        focusWindow.breaking = false
        if (focusWindow.paused)
            focusWindow.sioul.focusPause()
    }

    // Nothing runs any more: this panel goes with its round.
    Component.onDestruction: {
        if (focusWindow.sioul && focusWindow.sioul.focusSession === "")
            focusWindow.leaveRound()
    }

    Timer {
        running: focusWindow.visible && (!focusWindow.paused || focusWindow.held.length > 0)
        interval: 1000
        repeat: true
        onTriggered: {
            focusWindow.now = Date.now() / 1000
            focusWindow.checkMove()
        }
    }

    // What the window shows, for the window's images.
    property alias face: face

    Rectangle {
        id: face

        anchors.fill: parent
        color: focusWindow.theme.background
        radius: focusWindow.inside ? focusWindow.theme.radius : 0
        border.width: focusWindow.inside ? 1 : 0
        border.color: focusWindow.theme.line

        ColumnLayout {
            id: column

            anchors.fill: parent
            anchors.margins: 16
            spacing: 10

            Label {
                visible: focusWindow.inHand
                Layout.fillWidth: true
                text: focusWindow.session ? focusWindow.session.title : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                maximumLineCount: 3
                elide: Text.ElideRight
                font.pixelSize: 16
                color: focusWindow.theme.text
            }
            // A pause to move and stretch, offered: the session goes on until you take it.
            ColumnLayout {
                visible: focusWindow.moving
                Layout.fillWidth: true
                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: focusWindow.sioul.text(focusWindow.breaking ? "focus-move" : "focus-move-ask")
                    wrapMode: Text.Wrap
                    font.pixelSize: 15
                    color: focusWindow.theme.text
                }
                RowLayout {
                    visible: !focusWindow.breaking
                    Layout.fillWidth: true
                    spacing: 8

                    Button {
                        Layout.fillWidth: true
                        text: focusWindow.sioul.text("focus-move-now")
                        highlighted: true
                        onClicked: focusWindow.takeBreak()
                    }
                    Button {
                        Layout.fillWidth: true
                        flat: true
                        text: focusWindow.sioul.text("focus-move-not-now")
                        onClicked: focusWindow.notNow()
                    }
                }
                // Where you stopped: one line, shown again when you are back.
                TextField {
                    id: stoppedLine

                    objectName: "focusStoppedLine"
                    // Its words as the pause began.
                    property string before: ""

                    visible: focusWindow.breaking
                    Layout.fillWidth: true
                    placeholderText: focusWindow.sioul.text("stopped-hint")
                    onAccepted: focusWindow.backFromMoving()
                }
                Button {
                    visible: focusWindow.breaking
                    Layout.fillWidth: true
                    text: focusWindow.sioul.text("focus-move-back")
                    highlighted: true
                    onClicked: focusWindow.backFromMoving()
                }
            }
            Label {
                visible: focusWindow.inHand && focusWindow.session.stopped !== ""
                Layout.fillWidth: true
                text: focusWindow.session ? focusWindow.sioul.textWith("task-stopped", "text", focusWindow.session.stopped) : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: focusWindow.theme.muted
            }

            // The time left, as a disc that drains; open-ended, a dot that breathes.
            Item {
                visible: focusWindow.inHand
                Layout.alignment: Qt.AlignHCenter
                Layout.preferredWidth: 120
                Layout.preferredHeight: 120

                Canvas {
                    id: disc

                    anchors.fill: parent
                    visible: !focusWindow.openEnded
                    property real share: focusWindow.leftShare
                    property color fill: focusWindow.closing || focusWindow.over ? focusWindow.theme.warm : focusWindow.theme.accent
                    property color track: focusWindow.theme.line

                    onShareChanged: requestPaint()
                    onFillChanged: requestPaint()
                    onPaint: {
                        const ctx = getContext("2d")
                        const r = Math.min(width, height) / 2
                        ctx.reset()
                        ctx.fillStyle = disc.track
                        ctx.beginPath()
                        ctx.arc(r, r, r, 0, 2 * Math.PI)
                        ctx.fill()
                        if (disc.share > 0) {
                            ctx.fillStyle = disc.fill
                            ctx.beginPath()
                            ctx.moveTo(r, r)
                            ctx.arc(r, r, r, -Math.PI / 2, -Math.PI / 2 + 2 * Math.PI * disc.share)
                            ctx.closePath()
                            ctx.fill()
                        }
                    }
                }
                Rectangle {
                    visible: focusWindow.openEnded
                    anchors.centerIn: parent
                    width: 60
                    height: 60
                    radius: 30
                    color: focusWindow.theme.accent
                    opacity: 0.6

                    SequentialAnimation on scale {
                        running: focusWindow.openEnded && !focusWindow.paused && focusWindow.visible
                        loops: Animation.Infinite
                        NumberAnimation {
                            from: 0.85
                            to: 1.1
                            duration: 4000
                            easing.type: Easing.InOutSine
                        }
                        NumberAnimation {
                            from: 1.1
                            to: 0.85
                            duration: 4000
                            easing.type: Easing.InOutSine
                        }
                    }
                }
            }

            Label {
                visible: focusWindow.inHand
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                text: focusWindow.line()
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: focusWindow.closing || focusWindow.over ? focusWindow.theme.text : focusWindow.theme.muted
            }

            // At the end: go on, or stop, and it counts.
            RowLayout {
                visible: focusWindow.inHand && focusWindow.over && !focusWindow.stopping && !focusWindow.choosing
                Layout.fillWidth: true
                spacing: 6

                Button {
                    Layout.fillWidth: true
                    text: focusWindow.sioul.text("focus-keep-going")
                    onClicked: focusWindow.sioul.focusExtend(5)
                }
                Button {
                    Layout.fillWidth: true
                    text: focusWindow.sioul.text("focus-stop-counts")
                    highlighted: true
                    onClicked: focusWindow.stopping = true
                }
            }
            RowLayout {
                visible: focusWindow.inHand && !focusWindow.over && !focusWindow.stopping && !focusWindow.choosing
                Layout.fillWidth: true
                spacing: 6

                Button {
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    text: focusWindow.paused ? focusWindow.sioul.text("focus-resume") : focusWindow.sioul.text("focus-pause")
                    icon.name: focusWindow.paused ? "media-playback-start" : "media-playback-pause"
                    icon.color: focusWindow.theme.text
                    onClicked: focusWindow.sioul.focusPause()
                }
                Button {
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    visible: !focusWindow.openEnded
                    text: "+5"
                    Accessible.name: focusWindow.sioul.text("focus-plus-five")
                    ToolTip.visible: hovered
                    ToolTip.text: focusWindow.sioul.text("focus-plus-five")
                    onClicked: focusWindow.sioul.focusExtend(5)
                }
                // In the background: it goes on without your hands; its menu says when to come back.
                Button {
                    objectName: "backgroundButton"
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    text: focusWindow.sioul.text("focus-background")
                    onClicked: focusWindow.choosing = true
                }
                Item {
                    Layout.fillWidth: true
                }
                Button {
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    text: focusWindow.sioul.text("focus-stop")
                    flat: true
                    onClicked: focusWindow.stopping = true
                }
            }

            // « En fond »'s menu, made when asked: when to come back, and where you stopped.
            Loader {
                id: menu

                // What it holds, once made.
                readonly property var made: menu.item

                active: focusWindow.choosing
                visible: active
                Layout.fillWidth: true
                sourceComponent: Component {
                    ColumnLayout {
                        readonly property alias line: lineField.text

                        spacing: 6

                        Button {
                            objectName: "backIn15"
                            Layout.fillWidth: true
                            text: focusWindow.sioul.text("focus-background-15")
                            onClicked: focusWindow.putInBackground(15, "")
                        }
                        Button {
                            objectName: "backIn30"
                            Layout.fillWidth: true
                            text: focusWindow.sioul.text("focus-background-30")
                            onClicked: focusWindow.putInBackground(30, "")
                        }
                        // A time of day, as 10:45: today, or tomorrow once past.
                        TextField {
                            objectName: "backAt"
                            Layout.fillWidth: true
                            placeholderText: focusWindow.sioul.text("focus-background-at")
                            Accessible.name: focusWindow.sioul.text("focus-background-at-hint")
                            inputMethodHints: Qt.ImhPreferNumbers
                            onAccepted: focusWindow.putInBackground(0, text)
                        }
                        Button {
                            objectName: "backWhenever"
                            Layout.fillWidth: true
                            text: focusWindow.sioul.text("focus-background-whenever")
                            onClicked: focusWindow.putInBackground(0, "")
                        }
                        TextField {
                            id: lineField

                            objectName: "backLine"
                            Layout.fillWidth: true
                            placeholderText: focusWindow.sioul.text("focus-background-line")
                        }
                        Button {
                            Layout.fillWidth: true
                            flat: true
                            text: focusWindow.sioul.text("ui-cancel")
                            onClicked: focusWindow.choosing = false
                        }
                    }
                }
            }

            // The tasks in the background, and a task the last Start ended: made only while there are some.
            Loader {
                active: focusWindow.held.length > 0 || (focusWindow.session !== null && focusWindow.session.task !== "" && focusWindow.session.ended !== undefined)
                visible: active
                Layout.fillWidth: true
                sourceComponent: Component {
                    ColumnLayout {
                        spacing: 10

                        // A task the last Start ended: kept in the background after all, if you say so.
                        RowLayout {
                            visible: focusWindow.session !== null && focusWindow.session.task !== "" && focusWindow.session.ended !== undefined
                            Layout.fillWidth: true
                            spacing: 6

                            Label {
                                Layout.fillWidth: true
                                text: visible ? focusWindow.session.ended.line : ""
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                font.pixelSize: 12
                                color: focusWindow.theme.muted
                            }
                            Button {
                                objectName: "keepInBackground"
                                flat: true
                                text: focusWindow.sioul.text("focus-keep-in-background")
                                onClicked: focusWindow.keepInBackground(focusWindow.session.ended.task)
                            }
                        }

                        // One line per task in the background: a touch takes it back in hand.
                        Repeater {
                            model: focusWindow.held

                            delegate: ItemDelegate {
                                id: heldLine

                                required property var modelData

                                objectName: "backgroundLine"
                                Layout.fillWidth: true
                                Accessible.name: lineWords.text
                                Accessible.description: focusWindow.sioul.text("focus-background-touch")
                                onClicked: focusWindow.takeBack(heldLine.modelData.task)
                                // Someone else's words may be in it: drawn as plain text.
                                contentItem: Label {
                                    id: lineWords

                                    text: heldLine.modelData.line
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    font.bold: heldLine.modelData.asks
                                    color: focusWindow.theme.text
                                }
                            }
                        }
                        // What to do meanwhile: three tasks at most, shown only when asked.
                        Button {
                            objectName: "meanwhile"
                            visible: focusWindow.held.length > 0 && focusWindow.meanwhile === null
                            Layout.fillWidth: true
                            flat: true
                            text: focusWindow.sioul.text("focus-background-meanwhile")
                            onClicked: focusWindow.askMeanwhile()
                        }
                        Label {
                            visible: focusWindow.meanwhile !== null && focusWindow.meanwhile.length === 0
                            Layout.fillWidth: true
                            text: focusWindow.sioul.text("focus-background-meanwhile-none")
                            wrapMode: Text.Wrap
                            font.pixelSize: 12
                            color: focusWindow.theme.muted
                        }
                        Repeater {
                            model: focusWindow.meanwhile !== null ? focusWindow.meanwhile : []

                            delegate: Label {
                                required property var modelData

                                objectName: "meanwhileTask"
                                Layout.fillWidth: true
                                text: modelData.line
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                font.pixelSize: 12
                                color: focusWindow.theme.text
                            }
                        }
                    }
                }
            }
            Label {
                objectName: "backgroundSaid"
                visible: focusWindow.backgroundSaid !== ""
                Layout.fillWidth: true
                text: focusWindow.backgroundSaid
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: focusWindow.theme.warm
            }

            // Stopping: what was done in this round (« Ce qui a été fait », 16z), one line to
            // come back to (« Où j'en étais »), each optional and kept apart; then done or not.
            ColumnLayout {
                visible: focusWindow.stopping
                Layout.fillWidth: true
                spacing: 6

                TextField {
                    id: roundDid

                    objectName: "focusRoundDid"
                    Layout.fillWidth: true
                    placeholderText: focusWindow.sioul.text("task-round-did")
                    Accessible.name: focusWindow.sioul.text("task-round-did")
                    // Enter goes on to where to start next time; only that line's Enter stops
                    // (review 6, R6-6).
                    onAccepted: breadcrumb.forceActiveFocus()
                }
                TextField {
                    id: breadcrumb

                    objectName: "focusBreadcrumb"
                    Layout.fillWidth: true
                    placeholderText: focusWindow.sioul.text("focus-breadcrumb")
                    onAccepted: focusWindow.stop(false)
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Button {
                        Layout.fillWidth: true
                        text: focusWindow.sioul.text("focus-done")
                        icon.name: "task-complete"
                        icon.color: focusWindow.theme.text
                        onClicked: focusWindow.stop(true)
                    }
                    Button {
                        Layout.fillWidth: true
                        text: focusWindow.sioul.text("focus-keep")
                        highlighted: true
                        onClicked: focusWindow.stop(false)
                    }
                }
                // The line to start from next time (« Où j'en étais ») becomes the first step when work comes back.
                Button {
                    Layout.fillWidth: true
                    flat: true
                    text: focusWindow.sioul.text("done-button")
                    icon.name: "task-complete"
                    icon.color: focusWindow.theme.text
                    onClicked: {
                        focusWindow.stop(false)
                        focusWindow.closeDay()
                    }
                }
            }
        }
    }
}
