// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The tab « Routines » of Tasks (chores-routines §5.1, step R5): today's open
// turns, each ticked done for today in one press; those at rest, each saying
// when it comes back; those stopped, folded;
// and the routines Sioul offers, each taken by « Ajouter »; ▶ on a row that
// has steps or a checklist plays them one at a time (« Pas à pas »). Made with
// the Tasks views on the plan's thread (`TasksShown.routines`), narrowed by
// the head as « Liste » is, never a file on the window's thread; every act is
// written off it, said with Undo. No count of days, no colour of alert.
// « Prévoir… » plans one run (PlanRun.qml): the one button of a row at rest beside ▶
// (left empty, it is done today), and the grey line under the name of today's. An
// offer has « Ajouter » alone, and says the day of its first run.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

ColumnLayout {
    id: view

    objectName: "routinesView"
    required property var sioul
    required property var theme
    // The tab as the Tasks views were made (`routines::View`): today, resting, stopped, offered.
    property var model: ({})
    // « Arrêtées » ticked in the head's État: the stopped ones unfolded.
    property bool stoppedShown: false
    // A task's card asked for (its UID).
    signal opened(string uid)
    // ▶: its steps and its checklist, played one at a time (RoutinePanel.qml's sequence).
    signal played(var routine)
    // ▶ on « Le créneau des démarches », made by Sioul from what is there each time (R7).
    signal playAdmin()
    // « Nouvelle routine »: one of your own, its card with a title to type.
    signal newAsked()
    // « Ajouter » on a routine taken through a form (the bins: « Collectes »), by the form's name.
    signal formAsked(string form)
    // « Prévoir… »: one run of a routine (PlanRun.qml); `run`, the one planned already, or null.
    signal planAsked(string uid, string title, var run)
    // The routines taken here meanwhile, until the list says so: « ajoutée ». The tab made again
    // forgets them: a routine taken leaves the offer by itself, one taken back by Undo (or whose
    // take failed) is offered again (review 23 R23-12).
    property var added: ({})
    onModelChanged: view.added = ({})
    property bool offeredOpen: false
    // The words searched in the head: what they find in the offer is unfolded, folded by hand until
    // other words. The person's own fold is left as it was, and is there again once they are cleared.
    property string words: ""
    property bool foundFolded: false
    onWordsChanged: view.foundFolded = false
    readonly property bool offeredShown: view.words !== "" ? !view.foundFolded : view.offeredOpen || view.empty
    property bool stoppedOpen: false
    readonly property var today: view.model.today || []
    readonly property var resting: view.model.resting || []
    readonly property var stopped: view.model.stopped || []
    readonly property var offered: view.model.offered || []
    // Nothing taken yet, whatever the head leaves out: the offer is the whole page, open.
    readonly property bool empty: view.model.any !== true && view.today.length === 0 && view.resting.length === 0 && view.stopped.length === 0

    spacing: 6

    // ▶ « Pas à pas » on a row: shown only when it has something open to play.
    component PlayButton: Button {
        property var play: null

        objectName: "routinePlay"
        visible: play !== null
        flat: true
        icon.name: "media-playback-start"
        icon.color: view.theme.text
        display: AbstractButton.IconOnly
        Accessible.name: view.sioul.text("task-step-by-step")
        ToolTip.visible: hovered
        ToolTip.text: view.sioul.text("task-step-by-step")
        onClicked: view.played(play)
    }

    // « Prévoir… » on a row.
    component PlanButton: Button {
        property string uid: ""
        property string named: ""
        property var run: null

        objectName: "routinePlan"
        flat: true
        implicitHeight: view.theme.touch ? 48 : implicitContentHeight + topPadding + bottomPadding
        text: view.sioul.text("run-plan")
        Accessible.name: view.sioul.textWith("run-plan-title", "title", named)
        onClicked: view.planAsked(uid, named, run)
    }

    // What is said of a routine of today, under its name: pressed, it plans this run. Whole at every
    // width: when to begin is at its end.
    component PlanLine: ItemDelegate {
        id: planLine

        property string uid: ""
        property string named: ""
        property var run: null
        property string said: ""

        objectName: "routineSaid"
        focusPolicy: Qt.StrongFocus
        leftPadding: 48
        topPadding: 2
        bottomPadding: 6
        implicitHeight: Math.max(view.theme.touch ? 48 : 0, lineText.implicitHeight + topPadding + bottomPadding)
        Accessible.name: said + ". " + view.sioul.textWith("run-plan-title", "title", named)
        ToolTip.visible: hovered
        ToolTip.text: view.sioul.text("run-plan")
        onClicked: view.planAsked(uid, named, run)
        Keys.onReturnPressed: planLine.clicked()
        Keys.onEnterPressed: planLine.clicked()
        contentItem: Label {
            id: lineText

            // It ends with the word it acts by, in the links' colour (rich on purpose: every word escaped).
            text: view.theme.escaped(planLine.said) + (planLine.said === "" ? "" : " · ") + "<font color=\"" + view.theme.accent + "\">" + view.theme.escaped(view.sioul.text("run-plan")) + "</font>"
            textFormat: Text.StyledText
            verticalAlignment: Text.AlignVCenter
            color: view.theme.muted
            wrapMode: Text.Wrap
        }
    }

    function markAdded(id) {
        const added = Object.assign({}, view.added)
        added[id] = true
        view.added = added
    }

    function take(id) {
        view.markAdded(id)
        view.sioul.takeRoutine(id)
    }

    RowLayout {
        Layout.fillWidth: true

        Label {
            objectName: "routinesToday"
            visible: view.today.length > 0
            Layout.fillWidth: true
            text: view.model.today_said || ""
            textFormat: Text.PlainText
            font.bold: true
            color: view.theme.text
            elide: Text.ElideRight
        }
        Item {
            visible: view.today.length === 0
            Layout.fillWidth: true
        }
        Button {
            objectName: "routinesNew"
            text: view.sioul.text("routine-tab-new")
            icon.name: "list-add"
            onClicked: view.newAsked()
        }
    }

    // Routines never done that fall together: spread when asked, never by themselves.
    Flow {
        id: spreadLine

        objectName: "routinesSpread"
        // « Ne plus proposer », kept with how this device's pages were left.
        property bool away: typeof view.sioul.viewFlag === "function" && view.sioul.viewFlag("routines-spread-away")

        visible: (view.model.spread || "") !== "" && !away
        Layout.fillWidth: true
        spacing: 6

        Label {
            width: Math.min(implicitWidth, spreadLine.width)
            height: Math.max(implicitHeight, view.theme.touch ? 48 : 32)
            verticalAlignment: Text.AlignVCenter
            text: view.model.spread || ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: view.theme.text
        }
        Row {
            spacing: 6

            Button {
                objectName: "routinesSpreadDo"
                implicitHeight: view.theme.touch ? 48 : implicitContentHeight + topPadding + bottomPadding
                text: view.sioul.text("routine-spread")
                onClicked: view.sioul.spreadRoutines()
            }
            Button {
                objectName: "routinesSpreadNever"
                flat: true
                implicitHeight: view.theme.touch ? 48 : implicitContentHeight + topPadding + bottomPadding
                text: view.sioul.text("routine-spread-never")
                onClicked: {
                    view.sioul.setViewFlag("routines-spread-away", true)
                    spreadLine.away = true
                }
            }
        }
    }

    Repeater {
        model: view.today

        ColumnLayout {
            id: todayRow

            required property var modelData
            objectName: "routineToday_" + modelData.uid
            Layout.fillWidth: true
            spacing: 0

            RowLayout {
                Layout.fillWidth: true

                CheckBox {
                    objectName: "routineDone"
                    checked: false
                    Accessible.name: todayRow.modelData.title
                    onClicked: view.sioul.setTaskStatus(todayRow.modelData.uid, "completed")
                }
                ItemDelegate {
                    id: todayName

                    Layout.fillWidth: true
                    text: view.theme.plain(todayRow.modelData.title)
                    onClicked: view.opened(todayRow.modelData.uid)
                }
                PlayButton {
                    play: todayRow.modelData.play || null
                }
            }
            PlanLine {
                Layout.fillWidth: true
                // Under the name.
                leftPadding: todayName.x + todayName.leftPadding
                uid: todayRow.modelData.uid
                named: todayRow.modelData.title
                run: todayRow.modelData.run || null
                said: [todayRow.modelData.length, todayRow.modelData.word].filter(t => t).join(" · ")
            }
        }
    }

    Label {
        visible: view.resting.length > 0
        text: view.sioul.text("routine-tab-resting")
        font.bold: true
        color: view.theme.text
        topPadding: 8
    }
    Repeater {
        model: view.resting

        ColumnLayout {
            id: restRow

            required property var modelData
            objectName: "routineResting_" + modelData.uid
            Layout.fillWidth: true
            spacing: 0

            RowLayout {
                Layout.fillWidth: true

                ItemDelegate {
                    Layout.fillWidth: true
                    text: view.theme.plain(restRow.modelData.title)
                    onClicked: view.opened(restRow.modelData.uid)
                }
                PlayButton {
                    play: restRow.modelData.play || null
                }
                Label {
                    visible: !view.theme.compact
                    text: restRow.modelData.word
                    textFormat: Text.PlainText
                    color: view.theme.muted
                    elide: Text.ElideRight
                    Layout.maximumWidth: 240
                }
                PlanButton {
                    visible: !view.theme.compact
                    uid: restRow.modelData.uid
                    named: restRow.modelData.title
                    run: restRow.modelData.run || null
                }
            }
            // A phone's width: its word on a line of their own, with « Prévoir… ».
            RowLayout {
                visible: view.theme.compact
                Layout.fillWidth: true

                Label {
                    objectName: "routineSaid"
                    Layout.fillWidth: true
                    leftPadding: 12
                    text: restRow.modelData.word
                    textFormat: Text.PlainText
                    color: view.theme.muted
                    wrapMode: Text.Wrap
                }
                PlanButton {
                    uid: restRow.modelData.uid
                    named: restRow.modelData.title
                    run: restRow.modelData.run || null
                }
            }
        }
    }

    // « Vos démarches »: the admin hours' sequence, made from what is there each time, ▶ alone;
    // nothing of it is recorded (chores-routines §4.2).
    Label {
        visible: view.model.admin === true
        text: view.sioul.text("area-admin")
        font.bold: true
        color: view.theme.text
        topPadding: 8
    }
    RowLayout {
        objectName: "routineAdmin"
        visible: view.model.admin === true
        Layout.fillWidth: true

        Label {
            Layout.fillWidth: true
            leftPadding: 12
            text: view.sioul.text("routine-admin")
            color: view.theme.text
            elide: Text.ElideRight
        }
        Button {
            objectName: "routinePlayAdmin"
            flat: true
            icon.name: "media-playback-start"
            icon.color: view.theme.text
            display: AbstractButton.IconOnly
            Accessible.name: view.sioul.text("task-step-by-step")
            ToolTip.visible: hovered
            ToolTip.text: view.sioul.text("task-step-by-step")
            onClicked: view.playAdmin()
        }
    }

    // Stopped: folded, found again, unfolded by « Arrêtées » in the head's État; « Reprendre » is the card's.
    ItemDelegate {
        objectName: "routinesStopped"
        visible: view.stopped.length > 0
        Layout.fillWidth: true
        text: view.sioul.text("routine-tab-stopped") + " · " + view.stopped.length
        onClicked: view.stoppedOpen = !view.stoppedOpen
    }
    Repeater {
        model: view.stoppedOpen || view.stoppedShown ? view.stopped : []

        ItemDelegate {
            required property var modelData
            Layout.fillWidth: true
            text: view.theme.plain(modelData.title)
            onClicked: view.opened(modelData.uid)
        }
    }

    // What Sioul offers, folded; open while nothing is taken: the empty state is the offer itself.
    ItemDelegate {
        objectName: "routinesOffered"
        Layout.fillWidth: true
        text: view.sioul.textWith("routine-tab-offered", "count", view.offered.length)
        font.bold: true
        onClicked: {
            if (view.words !== "")
                view.foundFolded = !view.foundFolded
            else
                view.offeredOpen = !view.offeredOpen
        }
    }
    Repeater {
        model: view.offeredShown ? view.offered : []

        RowLayout {
            id: offeredRow

            required property var modelData
            required property int index
            objectName: "routineOffered_" + modelData.id
            Layout.fillWidth: true

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0

                Label {
                    // Its group, a heading before its first row.
                    objectName: "routineGroup"
                    Layout.fillWidth: true
                    visible: offeredRow.index === 0 || view.offered[offeredRow.index - 1].group !== offeredRow.modelData.group
                    text: offeredRow.modelData.group
                    textFormat: Text.PlainText
                    color: view.theme.text
                    font.bold: true
                    wrapMode: Text.Wrap
                    topPadding: 12
                    bottomPadding: 4
                    Accessible.role: Accessible.Heading
                }
                Label {
                    Layout.fillWidth: true
                    text: offeredRow.modelData.title
                    textFormat: Text.PlainText
                    color: view.theme.text
                    wrapMode: Text.Wrap
                }
                Label {
                    Layout.fillWidth: true
                    objectName: "routineOfferSaid"
                    text: [offeredRow.modelData.said, offeredRow.modelData.first_said].filter(t => t).join(" · ")
                    textFormat: Text.PlainText
                    color: view.theme.muted
                    wrapMode: Text.Wrap
                }
            }
            Label {
                visible: view.added[offeredRow.modelData.id] === true
                text: view.sioul.text("routine-tab-added")
                color: view.theme.muted
            }
            Button {
                objectName: "routineAdd"
                // Beside its routine, never beside the heading above it.
                Layout.alignment: Qt.AlignBottom
                Layout.minimumWidth: 88
                visible: view.added[offeredRow.modelData.id] !== true
                implicitHeight: view.theme.touch ? 48 : implicitContentHeight + topPadding + bottomPadding
                text: view.sioul.text("routine-tab-add")
                // One with a form opens it: the form says when it is taken (the bins' days first).
                onClicked: offeredRow.modelData.form ? view.formAsked(offeredRow.modelData.form) : view.take(offeredRow.modelData.id)
            }
        }
    }
}
