// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The status line (main.qml; the redesign of « now », candidate A,
// docs/design.md "The status line"). On a computer it is the window's title
// bar, at the top (TitleBar.qml); on a phone it is at the bottom, 44 points
// high. Left to right:
// - the one door (NowDoor.qml): what now is for, until when, and the need
//   that follows; what reaches you only when it is not As usual; never cut.
//   It opens the card « Maintenant » (NowCard.qml), where everything about
//   now is said, the way back included, and what reaches you;
// - on a computer, one sentence about what happened last, with "Undo" for ten
//   seconds after anything is moved, deleted or sent, and the follow-ups of
//   the last act (How was it, Every day…): it gives way first. On a phone they
//   show above the line for their ten seconds, never in the door's place;
// - the work day or the day offered to close at its time; the keys;
// - the sounds (a phone's are in the card) and the weather, now alone, its
//   wind and its air in words where there is room;
// - at its end, apart, the same place every time, « C'est trop »: everything
//   held on every device, the window covered; a gap and a thin line on each
//   side, never flush against the window's buttons; the keyboard's Pause key
//   too, where there is one. Never inside the card: one press away.
// Narrow, the line's buttons are their icons alone (LineButton.qml), their
// names said to screen readers and at a long press; the door and « C'est
// trop » keep their words.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: line

    // The main window (main.qml), which opens what is asked of it. The moment it says
    // is the window's.
    required property var window
    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // At the window's top: the pop-ups of its buttons open under it.
    property bool atTop: false
    // Icons alone: a phone, a window as narrow.
    readonly property bool compact: line.window.compact
    // What now is (main.qml): the time, the card's offers, the day to close.
    readonly property var moment: line.window.moment
    // What is offered to close at its time: the work day, or the day ({kind, date,
    // line, button}).
    readonly property var offer: line.window.offer
    // What Free time and the pauses offer now: whether there is nothing, the usual
    // end, the moved end, whether it can be kept.
    readonly property var pauses: line.window.pauses
    // A writer's refusal of a file that does not read, answered by the backend off the window's
    // thread ({of, key, line}, `askUnreadable`): null for any other line, or for an answer to an
    // older line. While it is composed, its key and line are empty: neither the English error
    // nor the button shows (review 40 R40-3).
    readonly property var unreadableAnswer: {
        const text = line.sioul.unreadableAnswer
        if (typeof text !== "string" || text === "")
            return null
        try {
            const answer = JSON.parse(text)
            return answer.of === line.sioul.status ? answer : null
        } catch (e) {
            return null
        }
    }
    // That refusal in the window's words with what can be done; "" for any other line.
    readonly property string unreadable: line.unreadableAnswer !== null ? line.unreadableAnswer.line : ""
    // « Set it aside » only for Sioul's own memories that do not travel: a file the sharing
    // carries is kept as it is, its sentence (key file-unreadable-kept) with no button (review
    // 41 R41-1). The key alone is tested: nothing read here.
    readonly property bool setAsideOffered: line.unreadable !== "" && line.unreadableAnswer.key === "file-unreadable"
    // What happened last: Undo's line while it waits, else what a process said.
    readonly property string sentence: line.sioul.undoLine !== "" ? line.sioul.undoLine + line.undoMore : (line.unreadableAnswer !== null ? line.unreadable : line.sioul.status)
    // After a move on the agenda's timeline, what the plan moved around it ("2 tasks
    // moved around it."), said while its Undo is (main.qml's `undoMore`).
    readonly property string undoMore: line.window.undoMore && line.window.undoMore.line === line.sioul.undoLine ? " " + line.window.undoMore.more : ""
    // What else can be done of the change Undo waits for (main.qml's `undoShow`), while its line is said.
    readonly property var undoShown: line.sioul.undoLine !== "" && line.window.undoShow && line.window.undoShow.line === line.sioul.undoLine ? line.window.undoShow : null
    // A meal, a nap or the night moved that day: "Every day" makes it the usual time.
    readonly property bool everyDayShown: line.sioul.undoLine !== "" && line.window.everyDay !== null && line.window.everyDay !== undefined && line.window.everyDay.line === line.sioul.undoLine
    // A phone: what happened last shows above the line for ten seconds (Undo's own ten), never in the door's place.
    readonly property bool above: !line.atTop
    // The status said lately (ten seconds), for the computer's sentence.
    property bool statusFresh: false
    // The status said lately and no background line: the phone's bar shows it. Decided once, when
    // the status changes, from the backend's two properties as they are then: the kind, set right
    // before the line, never moves the bar by itself, and no binding found half made again shows
    // the bar and hides it in one step (the page moved twice for a new account's problem).
    property bool statusAbove: false
    // The room the bar above the line takes while it shows: whoever holds the line gives it that
    // room over it (main.qml's bottom room), so that the bar never lies over a page's field.
    readonly property real aboveRoom: aboveBar.visible ? aboveBar.height : 0
    // A background sync's line (an account's or a calendar's problem, or its server's wait), said
    // again at each sync: the backend sets `statusBackground` to that very line, in the same step
    // as the status and right before it (backend.rs `set_status_background`), so the line's kind is
    // known from its first moment, whatever came first. A phone gives it no bar of its own: it
    // stays on the account's card, and a warm dot on the places' button and on Accounts says when
    // it needs you (main.qml's `accountTrouble`). Anything else said, by the backend or a page,
    // differs from it and shows; so does Undo. The person's own answer in that very line's words
    // (an act on the account meets its watcher's problem) comes with the kind cleared (backend.rs
    // `set_status`) and shows too, even when the line itself does not change (`ownAnswer`).
    readonly property bool backgroundSaid: line.saidInBackground()
    // A computer's sentence, said lately (its ten seconds, or while Undo waits), gets at least
    // `sentenceLeast` points, or its whole width when shorter: the sounds and the weather give it
    // their room meanwhile (the real profile's reviews of 24 and 25 December 2026: a notice cut
    // to two words in the title bar, « home : … », said nothing). Reckoned from what each part
    // asks (implicit widths), never from what is shown: no loop.
    readonly property int sentenceLeast: 360
    readonly property real sentenceRoomBeside: row.width - door.implicitWidth - (offerButton.visible ? offerButton.implicitWidth + row.spacing : 0)
        - (followUpsTop.item ? (followUpsTop.item as Item).implicitWidth + row.spacing : 0) - soundsApplet.implicitWidth - weatherApplet.leastWidth - 3 * row.spacing
    readonly property bool sentenceFirst: line.atTop && line.sentence !== "" && (line.sioul.undoLine !== "" || line.statusFresh)
        && line.sentenceRoomBeside < Math.min(sentenceLabel.implicitWidth, line.sentenceLeast)
    // For the documentation's pictures and the tests (main.qml's grabber): the door holds
    // the card, and the card the reach part that the bell's card was.
    readonly property alias weatherApplet: weatherApplet
    // What a computer's sentence keeps beside the weather: its room while it is said lately,
    // its first words after; nothing said, the line of what can be closed now, where it fits whole.
    readonly property real sentenceKept: line.sentence === "" ? (line.offer.line !== "" && offerLine.implicitWidth <= line.sentenceRoomBeside ? offerLine.implicitWidth : 0) : Math.min(sentenceLabel.implicitWidth, line.sioul.undoLine !== "" || line.statusFresh ? line.sentenceLeast : 160)
    // The room left for the weather beside the door, what is offered, the sounds and, on a
    // computer, the sentence: the wind and good air show only within it (WeatherApplet.qml).
    // Reckoned as above, never from what is shown.
    readonly property real weatherRoom: line.atTop ? line.sentenceRoomBeside + weatherApplet.leastWidth - line.sentenceKept - row.spacing : row.width - door.implicitWidth - (offerButton.visible ? offerButton.implicitWidth + row.spacing : 0) - (soundsApplet.visible ? soundsApplet.implicitWidth + row.spacing : 0) - row.spacing
    readonly property alias nowDoor: door
    readonly property alias reachButton: door
    readonly property alias tooMuch: tooMuchButton
    readonly property alias soundsApplet: soundsApplet
    // The last connections' pop-up, null until it first opens.
    readonly property var connections: connectionsLoader.item

    implicitHeight: line.atTop ? 36 : 44

    // Free time's choices, and every other way back: the card (main.qml's `freeMenu`).
    function freeMenu() {
        door.openCard()
    }

    // The last connections (ConnectionsPopup.qml), by the sentence pressed, whole at its head.
    function openConnections(by) {
        connectionsLoader.active = true
        line.connections.anchor = by
        line.connections.sentence = line.sentence
        line.connections.open()
    }

    // The sentence whole, for three seconds: a long press on it cut short (and the pictures').
    function sayWhole() {
        sentenceLabel.saying = true
        sentenceSaid.restart()
    }

    // Whether the status is a background sync's line (`backgroundSaid`), read from the backend's
    // own properties each time.
    function saidInBackground() {
        return line.sioul.undoLine === "" && typeof line.sioul.statusBackground === "string"
            && line.sioul.statusBackground !== "" && line.sioul.statusBackground === line.sioul.status
    }

    // The sounds' pop-up (a phone's « Sons… » in the card).
    function openSounds() {
        soundsApplet.chosen()
    }

    // The kind cleared while the line stays: the person's own answer said the background line's
    // very words, and the line is theirs now: shown, as any line said lately (review 47, R47-1).
    // Called once the backend's step is over (`Qt.callLater`): a step that says another line
    // after clearing the kind has decided through `onStatusChanged` by then, and nothing moves twice.
    function ownAnswer() {
        const said = line.sioul.status !== ""
        if (!said || line.statusAbove || (typeof line.sioul.statusBackground === "string" && line.sioul.statusBackground === line.sioul.status))
            return
        line.statusAbove = true
        line.statusFresh = true
        statusFor.restart()
    }

    // The backend's answer for the line asked (`unreadableAnswer`), off the window's thread.
    function askUnreadable() {
        if (typeof line.sioul.askUnreadable === "function")
            line.sioul.askUnreadable(line.sioul.status)
    }

    Component.onCompleted: line.askUnreadable()

    Connections {
        target: line.sioul

        function onStatusChanged() {
            line.askUnreadable()
            const said = line.sioul.status !== ""
            line.statusAbove = said && !(typeof line.sioul.statusBackground === "string" && line.sioul.statusBackground === line.sioul.status)
            line.statusFresh = said
            if (said)
                statusFor.restart()
        }
    }
    // Its own connection: a backend without the kind (an older stand-in) has no such signal.
    Connections {
        target: line.sioul
        ignoreUnknownSignals: true

        function onStatusBackgroundChanged() {
            if (line.sioul.statusBackground === "")
                Qt.callLater(line.ownAnswer)
        }
        // A task put elsewhere in the day, or why it stays: to a screen reader too.
        function onDayOrdered(said) {
            if (said !== "" && typeof line.Accessible.announce === "function")
                line.Accessible.announce(said)
        }
    }
    Timer {
        id: statusFor

        interval: 10000
        onTriggered: {
            line.statusAbove = false
            line.statusFresh = false
        }
    }

    // The card « Maintenant », the keyboard on its first line; again, closed (F8: Commands.qml).
    function toggleNow() {
        door.toggleCard()
    }

    // What follows the last act, in the line on a computer, above it on a phone.
    Component {
        id: followUps

        RowLayout {
            spacing: line.compact ? 2 : line.theme.gap

            // A task just done: how it was, if you want to say; never asked again.
            LineButton {
                id: howButton

                visible: line.window.lastDone !== "" && line.sioul.undoLine === "" && line.sioul.status !== "" && line.sioul.status === line.window.lastDoneSaid
                theme: line.theme
                compact: line.compact
                icon.name: "smiley-add"
                text: line.sioul.text("felt-ask")
                onChosen: line.window.howWasIt(line.window.lastDone)
            }
            // A call just done: what was said, confirmed in writing (docs/written-kit.md).
            LineButton {
                id: confirmButton

                // The task last found to be a call.
                property string callOf: ""
                readonly property string doneNow: line.window.lastDone
                readonly property ActsOff acts: ActsOff {
                    sioul: line.sioul
                }

                function look() {
                    const uid = confirmButton.doneNow
                    if (uid !== "")
                        confirmButton.acts.act("written-kit", { verb: "call", uid: uid }, () => line.sioul.writtenKit ? line.sioul.writtenKit(JSON.stringify({ verb: "call", uid: uid })) : "{}", answer => confirmButton.callOf = answer.call === true ? uid : "")
                }
                onDoneNowChanged: confirmButton.look()
                Component.onCompleted: confirmButton.look()

                objectName: "lineConfirmCall"
                visible: howButton.visible && confirmButton.callOf !== "" && confirmButton.callOf === line.window.lastDone
                theme: line.theme
                compact: line.compact
                icon.name: "mail-send"
                text: line.sioul.text("call-confirm")
                tip: line.sioul.text("call-confirm-about")
                onChosen: line.window.confirmCall(line.window.lastDone)
            }
            // « Fait » says its minutes (tasks-availability §4.5): « 25 min » measured, « environ
            // 20 min » from its estimate, « Noter le temps… » with none; a press corrects them.
            LineButton {
                id: minutesButton

                readonly property var said: line.window.lastDoneMinutes || null

                objectName: "lineDoneMinutes"
                visible: howButton.visible && minutesButton.said !== null && minutesButton.said.uid === line.window.lastDone
                theme: line.theme
                compact: line.compact
                icon.name: "chronometer"
                text: minutesButton.said === null ? "" : minutesButton.said.minutes <= 0 ? line.sioul.text("done-minutes-note") : line.sioul.textWith(minutesButton.said.measured ? "done-minutes-measured" : "done-minutes-about", "minutes", String(minutesButton.said.minutes))
                onChosen: line.window.timeSpent(minutesButton, minutesButton.said.uid, minutesButton.said.minutes)
            }
            // What it used of your supplies, applied with no question: changed in one optional
            // press ("Change…"); for a task that planned none, "Supplies used…", once you keep some.
            LineButton {
                readonly property var supplies: line.window.lastDoneSupplies

                objectName: "lineSuppliesUsed"
                visible: howButton.visible && supplies !== null && (supplies.used.length > 0 || (supplies.keeps && supplies.done && supplies.planned.length === 0))
                theme: line.theme
                compact: line.compact
                // A line icon: the line's buttons tint theirs, and a colour box tinted is a plain square.
                icon.name: "sioul-supplies"
                text: supplies !== null && supplies.used.length > 0 ? line.sioul.text("supplies-change") : line.sioul.text("supplies-used-button")
                onChosen: line.window.suppliesAsk(line.window.lastDone, "used")
            }
            // Back from free time, the end of work said once: one key keeps the usual end, no reason asked.
            LineButton {
                visible: line.window.freeSaid !== "" && line.sioul.undoLine === "" && line.sioul.status === line.window.freeSaid && line.pauses.can_keep
                theme: line.theme
                compact: line.compact
                icon.name: "chronometer-reset"
                text: line.sioul.text("free-keep-end")
                onChosen: line.sioul.keepUsualEnd()
            }
            // A file that does not read, refused by its writer: set aside whole, at the person's
            // word, so that the next try starts it new (a sealed store's file cannot be mended by hand).
            LineButton {
                objectName: "lineSetAside"
                visible: line.sioul.undoLine === "" && line.setAsideOffered
                theme: line.theme
                compact: line.compact
                icon.name: "archive-insert"
                text: line.sioul.text("file-set-aside-button")
                tip: line.sioul.text("file-set-aside-tip")
                onChosen: line.sioul.setAsideUnreadable(line.sioul.status)
            }
            // A meal, a nap or the night moved that day: that time every day (Settings ▸ Hours).
            LineButton {
                objectName: "lineEveryDay"
                visible: line.everyDayShown
                theme: line.theme
                compact: line.compact
                icon.name: "view-calendar-day"
                text: line.sioul.text("agenda-every-day")
                tip: line.sioul.text("agenda-every-day-tip")
                onChosen: {
                    const asked = line.window.everyDay
                    line.window.everyDay = null
                    const problem = line.sioul.needEveryDay(JSON.stringify({ date: asked.date, key: asked.key }))
                    if (problem !== "")
                        line.sioul.status = problem
                }
            }
            // A rule just saved that the Rules page's search hides: "Show it" clears the search and
            // lands on its row (RulesTab.qml's `land`). Another follow-up says its own words (`words`,
            // `icon`), on a phone too: « Autre jour… » of a routine just added.
            LineButton {
                objectName: "lineShowIt"
                visible: line.undoShown !== null
                theme: line.theme
                compact: line.compact && !(line.undoShown && line.undoShown.words)
                icon.name: line.undoShown && line.undoShown.icon || "edit-find"
                text: line.undoShown && line.undoShown.words || line.sioul.text("rules-show-it")
                onChosen: {
                    const asked = line.window.undoShow
                    line.window.undoShow = null
                    line.window.undoMore = null
                    asked.show()
                }
            }
            // Ten seconds to change your mind.
            LineButton {
                objectName: "lineUndo"
                visible: line.sioul.undoLine !== ""
                theme: line.theme
                compact: false
                raised: true
                icon.name: "edit-undo"
                icon.color: line.theme.text
                text: line.sioul.text("ui-undo")
                tip: line.sioul.text("ui-undo") + " (Ctrl+Z)"
                onChosen: line.sioul.undo()
            }
        }
    }

    RowLayout {
        id: row

        anchors.fill: parent
        anchors.leftMargin: line.theme.gap
        // « C'est trop »'s place at the end is kept; what does not fit is cut, never over it.
        anchors.rightMargin: tooMuchRow.width + line.theme.gap
        spacing: line.compact ? 2 : line.theme.gap
        clip: true

        // What now is for, and the one door to change it: whole, always.
        NowDoor {
            id: door

            Layout.minimumWidth: implicitWidth
            sioul: line.sioul
            theme: line.theme
            window: line.window
            compact: line.compact
            below: line.atTop
            bar: line
            onSoundsAsked: line.openSounds()
        }
        // What happened last: on a computer, after the door, giving way first.
        Label {
            id: sentenceLabel

            // Said whole after a tap on it, cut short.
            property bool saying: false

            objectName: "lineSentence"
            visible: line.atTop
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            text: line.sentence
            // Server answers and file names: never read as rich text.
            textFormat: Text.PlainText
            color: line.sioul.undoLine !== "" ? line.theme.text : line.theme.muted
            elide: Text.ElideRight
            // Never over the line beside it, however little room is left.
            clip: true
            ToolTip.visible: sentenceLabel.truncated && (sentenceHover.hovered || sentenceLabel.saying)
            ToolTip.text: line.theme.plain(sentenceLabel.text)
            ToolTip.delay: sentenceLabel.saying ? 0 : 600

            HoverHandler {
                id: sentenceHover
            }
            Accessible.role: Accessible.Button
            Accessible.name: line.theme.plain(sentenceLabel.text)
            Accessible.description: line.sioul.text("connections-tip")
            Accessible.onPressAction: line.openConnections(sentenceLabel)

            // A press opens the last connections, the sentence whole at their head; a finger has
            // no pointer to rest: its long press says the sentence whole.
            TapHandler {
                enabled: line.sentence !== ""
                onTapped: line.openConnections(sentenceLabel)
                onLongPressed: line.sayWhole()
            }
            Timer {
                id: sentenceSaid

                interval: 3000
                onTriggered: sentenceLabel.saying = false
            }

            // When nothing else is said, what can be closed now (DayReview.qml): whole or
            // not at all, and out of the layout, which it never widens.
            Label {
                id: offerLine

                objectName: "offerLine"
                anchors.fill: parent
                visible: parent.text === "" && line.offer.line !== "" && parent.width >= implicitWidth
                text: line.offer.line
                textFormat: Text.PlainText
                verticalAlignment: Text.AlignVCenter
                color: line.theme.muted
            }
        }
        Loader {
            id: followUpsTop

            active: line.atTop
            visible: active
            sourceComponent: followUps
        }
        // A phone: the room between the door and what follows it.
        Item {
            visible: !line.atTop
            Layout.fillWidth: true
        }
        // The work day, or the day, can be closed (DayReview.qml): offered,
        // never pressed for you; nothing at work or while you sleep. It waits while Undo does.
        LineButton {
            id: offerButton

            objectName: "lineOffer"
            visible: line.offer.kind !== "" && (line.sioul.undoLine === "" || !line.atTop)
            theme: line.theme
            compact: line.compact
            // The same icons as the places' buttons that close them at any hour (Places.qml).
            icon.name: line.offer.kind === "night" ? "system-suspend" : "task-complete"
            text: line.offer.button
            // Narrow, its name first: its icon alone says little.
            tip: line.compact ? line.offer.button + "\n" + line.offer.line : line.offer.line
            onChosen: line.window.reviewDay(line.offer.kind)
        }
        // The keys, when nothing else needs the room; cut short before the
        // buttons beside them are. Where a keyboard is attached (KeysHint.qml).
        KeysHint {
            sioul: line.sioul
            commands: line.window.commands || null
            theme: line.theme
            room: line.atTop && line.sentence === "" && line.offer.line === "" && !line.compact
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            Layout.maximumWidth: implicitWidth
        }
        // Sounds to focus or to rest by, never on by themselves; a phone's are in the card.
        SoundsApplet {
            id: soundsApplet

            visible: (!line.compact || line.atTop) && !line.sentenceFirst
            Layout.maximumWidth: visible ? -1 : 0
            sioul: line.sioul
            theme: line.theme
            compact: line.compact
            below: line.atTop
            bar: line
        }
        // The weather, in one colour, at the place you chose: now alone, its hours on a click. On
        // a phone's line, only where it fits beside the door and what is offered, never past the
        // screen's edge (the real profile's review of 24 December 2026: it ended at 426 of 412).
        WeatherApplet {
            id: weatherApplet

            visible: (!line.compact || line.atTop || line.weatherRoom >= weatherApplet.leastWidth) && !line.sentenceFirst
            room: line.weatherRoom
            sioul: line.sioul
            theme: line.theme
            compact: line.compact
            below: line.atTop
            bar: line
        }
    }

    // « C'est trop » (docs/pauses.md): a place of its own at the line's end, the same
    // every time, never pushed out, a gap and a thin line on each side.
    Row {
        id: tooMuchRow

        anchors.right: parent.right
        anchors.rightMargin: line.atTop ? 0 : line.theme.gap
        anchors.verticalCenter: parent.verticalCenter
        spacing: line.theme.gap

        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: 1
            height: 20
            color: line.theme.line
        }
        LineButton {
            id: tooMuchButton

            objectName: "tooMuch"
            anchors.verticalCenter: parent.verticalCenter
            // A phone's line is 44 points high: so is its target.
            height: line.atTop ? implicitHeight : 44
            theme: line.theme
            compact: false
            display: AbstractButton.TextBesideIcon
            icon.name: "sioul-too-much"
            text: line.sioul.text("too-much")
            name: line.sioul.text("too-much-name")
            tip: line.sioul.text("pause-tip")
            onChosen: line.sioul.pauseNow()
        }
        Rectangle {
            visible: line.atTop
            anchors.verticalCenter: parent.verticalCenter
            width: 1
            height: 20
            color: line.theme.line
        }
    }

    // A phone: what happened last, above the line for ten seconds (Undo's own ten), never in
    // the door's place and never over the line; in room of its own (`aboveRoom`), never over the page.
    // As high as its sentence: one that says what to type is read to its end.
    Rectangle {
        id: aboveBar

        objectName: "lineAbove"
        visible: line.above && (line.sioul.undoLine !== "" || line.statusAbove)
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.top
        height: Math.max(40, Math.ceil(aboveSentence.implicitHeight) + 12)
        color: line.theme.surface
        z: 2

        Rectangle {
            width: parent.width
            height: 1
            color: line.theme.line
        }
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: line.theme.gap
            anchors.rightMargin: line.theme.gap
            spacing: 6

            Label {
                id: aboveSentence

                objectName: "lineAboveSentence"
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                text: line.sentence
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                // Beside Undo and the follow-ups, which narrow it, two lines at most; whole beside one that says its words.
                maximumLineCount: line.sioul.undoLine !== "" && !(line.undoShown && line.undoShown.words) ? 2 : 4
                elide: Text.ElideRight
                color: line.theme.text

                Accessible.role: Accessible.Button
                Accessible.name: line.theme.plain(aboveSentence.text)
                Accessible.description: line.sioul.text("connections-tip")
                Accessible.onPressAction: line.openConnections(aboveSentence)

                // A tap opens the last connections, as the computer's sentence does; a long press
                // says it whole for three seconds.
                ToolTip.visible: truncated && aboveSaid.running
                ToolTip.timeout: aboveSaid.interval
                ToolTip.text: line.theme.plain(text)
                ToolTip.delay: 0

                TapHandler {
                    onTapped: line.openConnections(aboveSentence)
                    onLongPressed: aboveSaid.restart()
                }
                Timer {
                    id: aboveSaid

                    interval: 3000
                }
            }
            Loader {
                active: line.above
                visible: active
                sourceComponent: followUps
            }
        }
    }

    // Made the first time it opens, its rows with it.
    Loader {
        id: connectionsLoader

        active: false
        sourceComponent: ConnectionsPopup {
            sioul: line.sioul
            theme: line.theme
            anchor: line
            edgeItem: line
            below: line.atTop
        }
    }
}
