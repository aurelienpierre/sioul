// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The status line (main.qml): one sentence about what happened last, with
// "Undo" for ten seconds after anything is moved, deleted or sent; what now
// is (quiet time, work kept late) and, behind a click, the way back, never
// suggested; the work day or the day offered to close at its time; the keys;
// what reaches you now (Reachable, As usual, Do not disturb, the card
// behind it), the sounds and the weather; at its end, Free time and
// Pause, always in the same place. On a computer, it is the window's title
// bar, at the top (TitleBar.qml); on a phone, it is at the bottom. Narrow (a
// phone, a window as narrow), every button is its icon alone (LineButton.qml),
// its name said to screen readers and at a long press, and the sentence takes
// the rest of the line; cut short, a tap or a long press shows it whole, as
// the pointer resting on it does.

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
    // Work time or quiet time, the day to close, the two pauses (main.qml).
    readonly property var moment: line.window.moment
    // What is offered to close at its time: the work day, or the day ({kind, date,
    // line, button}).
    readonly property var offer: line.window.offer
    // What Free time and the pauses offer now: whether there is nothing, the usual
    // end, the moved end, whether it can be kept.
    readonly property var pauses: line.window.pauses
    // What it says: what just happened (Undo's line while it waits). Narrow,
    // when nothing did, the day to close at its time, else what now is, whose
    // button is then its icon.
    readonly property string sentence: line.sioul.undoLine !== "" ? line.sioul.undoLine + line.undoMore : line.sioul.status !== "" ? line.sioul.status : !line.compact ? "" : line.offer.kind !== "" ? line.offer.line : line.moment.line
    // After a move on the agenda's timeline, what the plan moved around it ("2 tasks
    // moved around it."), said while its Undo is (main.qml's `undoMore`).
    readonly property string undoMore: line.window.undoMore && line.window.undoMore.line === line.sioul.undoLine ? " " + line.window.undoMore.more : ""
    // A meal, a nap or the night moved that day: "Every day" makes it the usual time.
    readonly property bool everyDayShown: line.sioul.undoLine !== "" && line.window.everyDay !== null && line.window.everyDay !== undefined && line.window.everyDay.line === line.sioul.undoLine
    // For the documentation's pictures (main.qml's grabber).
    readonly property alias weatherApplet: weatherApplet
    readonly property alias reachButton: reachButton
    // The moment's menu (made the first time), for the window's pictures.
    readonly property alias modeMenu: modeMenu
    // Which meal is now (made the first time), for the tests.
    readonly property alias mealMenu: mealMenu

    implicitHeight: 36

    // The moment's menu: from its line, or Free time's right click or long press.
    // Whether the next time for you begins before `end` (Unix seconds): an extension of work
    // that runs into it stops there, and its menu says so (docs/areas.md, "Time for you").
    function forYouBefore(end) {
        const next = line.moment.for_you_next
        return next !== undefined && next !== null && end > 0 && next.at < end && next.at > Date.now() / 1000
    }

    function openModeMenu() {
        modeMenu.active = true
        const menu = modeMenu.item as SioulMenu
        menu.popup()
    }

    // Free time's menu: back, the usual end kept, nothing at all; nothing
    // opens when none applies.
    function freeMenu() {
        if (line.moment.reason !== "free-time" && !line.pauses.can_keep)
            return
        line.openModeMenu()
    }

    // "I'm eating now" (docs/health.md): `key`'s meal ("" for the nearest) starts now;
    // what went wrong said on the line.
    function eatNow(key: string) {
        const problem = line.sioul.eatNow(key)
        if (problem !== "")
            line.sioul.status = problem
    }

    // "I've finished": the meal going on ends now.
    function doneEating() {
        const problem = line.sioul.doneEating()
        if (problem !== "")
            line.sioul.status = problem
    }

    // Which meal (made the first time): today's meals, from a right click or a long press.
    function openMealMenu() {
        mealMenu.active = true
        const menu = mealMenu.item as SioulMenu
        menu.popup()
    }

    // The sentence whole, for three seconds: a tap on it cut short (and the pictures').
    function sayWhole() {
        sentenceLabel.saying = true
        sentenceSaid.restart()
    }

    RowLayout {
        id: row

        anchors.fill: parent
        anchors.leftMargin: line.theme.gap
        // The pauses' place at the end is kept; what does not fit is cut, never over it.
        anchors.rightMargin: pausesRow.width + 2 * line.theme.gap
        spacing: line.compact ? 2 : line.theme.gap
        clip: true

        Label {
            id: sentenceLabel

            // Said whole after a tap on it, cut short.
            property bool saying: false

            Layout.fillWidth: true
            Layout.minimumWidth: 40
            // Narrow, it takes what the buttons leave, never asking for more.
            Layout.preferredWidth: line.compact ? 0 : -1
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
            // A finger has no pointer to rest: a tap or a long press says it whole.
            TapHandler {
                acceptedDevices: PointerDevice.TouchScreen
                onTapped: line.sayWhole()
                onLongPressed: line.sayWhole()
            }
            Timer {
                id: sentenceSaid

                interval: 3000
                onTriggered: sentenceLabel.saying = false
            }

            // Wide, when nothing else is said, what can be closed now
            // (DayReview.qml): whole or not at all, and out of the layout,
            // which it never widens.
            Label {
                anchors.fill: parent
                visible: !line.compact && parent.text === "" && line.offer.line !== "" && parent.width >= implicitWidth
                text: line.offer.line
                textFormat: Text.PlainText
                verticalAlignment: Text.AlignVCenter
                color: line.theme.muted
            }
        }
        // Quiet time, or work kept late: the line, and behind it the way back,
        // never suggested. Narrow, its icon alone (its line is the sentence
        // when nothing else is said).
        LineButton {
            id: modeButton

            visible: line.moment.line !== "" && line.sioul.undoLine === ""
            // Room shared with what just happened, when something did; narrower
            // when the row is full (the pauses' buttons stay whole at its end).
            Layout.fillWidth: !line.compact
            // Wide, a sentence: it gives way, cut short, when the line is full,
            // down to its icon, which its menu stays behind.
            Layout.minimumWidth: line.compact ? implicitWidth : 16 + leftPadding + rightPadding
            Layout.maximumWidth: line.compact ? -1 : Math.round(line.window.width * (line.sioul.status !== "" ? 0.3 : 0.55))
            theme: line.theme
            compact: line.compact
            icon.name: "chronometer"
            text: line.moment.line
            textColor: line.theme.muted
            menuOpen: modeMenu.item !== null && (modeMenu.item as SioulMenu).opened
            onChosen: {
                // A meal or sleep offers no way back to work: they come first.
                if ((line.moment.time === "meals" || line.moment.time === "sleep") && line.moment.work_now !== true)
                    return
                line.openModeMenu()
            }
        }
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
        // The work day, or the day, can be closed (DayReview.qml): offered,
        // never pressed for you; nothing at work or while you sleep. Wide, it
        // waits while Undo does; narrow, its icon stays beside Undo's.
        LineButton {
            visible: line.offer.kind !== "" && (line.sioul.undoLine === "" || line.compact)
            theme: line.theme
            compact: line.compact
            // The same icons as the places' buttons that close them at any hour (Places.qml).
            icon.name: line.offer.kind === "night" ? "system-suspend" : "task-complete"
            text: line.offer.button
            // Narrow, its name first: its icon alone says little.
            tip: line.compact ? line.offer.button + "\n" + line.offer.line : line.offer.line
            onChosen: line.window.reviewDay(line.offer.kind)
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
        // A meal started by hand going on: the nearest other one instead, in one press
        // ("Dinner instead"); the meal started a moment ago is put back.
        LineButton {
            readonly property var instead: line.moment.meal !== undefined && line.moment.meal.taken === true ? line.moment.meal.instead : null

            objectName: "mealInstead"
            visible: instead !== null && instead !== undefined
            theme: line.theme
            compact: line.compact
            icon.name: "food"
            text: visible ? line.theme.plain(line.sioul.textWith("meal-instead", "name", instead.name)) : ""
            onChosen: line.eatNow(instead.key)
        }
        // A rule just saved that the Rules page's search hides: "Show it" clears the search and
        // lands on its row (RulesTab.qml's `land`).
        LineButton {
            objectName: "lineShowIt"
            visible: line.sioul.undoLine !== "" && line.window.undoShow !== null && line.window.undoShow !== undefined && line.window.undoShow.line === line.sioul.undoLine
            theme: line.theme
            compact: line.compact
            icon.name: "edit-find"
            text: line.sioul.text("rules-show-it")
            onChosen: {
                const asked = line.window.undoShow
                line.window.undoShow = null
                line.window.undoMore = null
                asked.show()
            }
        }
        // Ten seconds to change your mind.
        LineButton {
            visible: line.sioul.undoLine !== ""
            theme: line.theme
            compact: line.compact
            raised: true
            icon.name: "edit-undo"
            icon.color: line.theme.text
            text: line.sioul.text("ui-undo")
            tip: line.sioul.text("ui-undo") + " (Ctrl+Z)"
            onChosen: line.sioul.undo()
        }
        // The keys, when nothing else needs the room; cut short before the
        // buttons beside them are. Where a keyboard is attached (KeysHint.qml).
        KeysHint {
            sioul: line.sioul
            theme: line.theme
            room: line.moment.line === "" && !line.compact && !howButton.visible
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            Layout.maximumWidth: implicitWidth
        }
        // What reaches you now (ReachButton.qml): Reachable, As usual or Do not
        // disturb, and the card behind it (the call screening there too), apart
        // from the pauses' buttons at the line's end.
        ReachButton {
            id: reachButton

            sioul: line.sioul
            theme: line.theme
            moment: line.moment
            compact: line.compact
            below: line.atTop
        }
        // Sounds to focus or to rest by, never on by themselves.
        SoundsApplet {
            sioul: line.sioul
            theme: line.theme
            compact: line.compact
            below: line.atTop
        }
        // The weather, in one colour, at the place you chose.
        WeatherApplet {
            id: weatherApplet

            sioul: line.sioul
            theme: line.theme
            compact: line.compact
            below: line.atTop
        }
    }

    // The two pauses (docs/pauses.md): a place of their own at the line's end,
    // the same every time, never pushed out by what the line holds.
    RowLayout {
        id: pausesRow

        anchors.right: parent.right
        anchors.rightMargin: line.theme.gap
        anchors.verticalCenter: parent.verticalCenter
        spacing: line.compact ? 2 : 4

        // "Work now" (the test report of 30 November 2026): during a meal, Free time, leisure or
        // admin's hours, work at once, until that time ends; the hours unchanged. Once on,
        // the moment's line says until when, and its menu goes back to the usual hours.
        LineButton {
            objectName: "workNow"
            visible: (line.moment.work_now_until || "") !== ""
            Layout.minimumWidth: implicitWidth
            theme: line.theme
            compact: line.compact
            icon.name: "chronometer-start"
            // During a time for you, said as what it does: over this time (docs/areas.md, "Time for you").
            text: line.sioul.text(line.moment.reason === "for-you" ? "mode-work-now-for-you" : "mode-work-now")
            tip: line.theme.plain(line.sioul.textWith("mode-work-now-tip", "until", line.moment.work_now_until || ""))
            onChosen: line.sioul.workNow()
        }
        // "I'm eating now" (docs/health.md): the meal nearest in time starts now, for its
        // usual length, whatever the clock says, even past its time or said "Not today";
        // a switch while a meal's eating goes on, whose press ends it ("I've finished").
        // Another meal at a right click or a long press. Shown while a meal is set.
        LineButton {
            id: mealButton

            readonly property var meal: line.moment.meal !== undefined ? line.moment.meal : ({})
            readonly property bool isOn: mealButton.meal.eating === true

            objectName: "mealNow"
            visible: mealButton.meal.offered === true
            Layout.minimumWidth: implicitWidth
            theme: line.theme
            compact: line.compact
            checkable: true
            checked: mealButton.isOn
            switchedOn: mealButton.isOn
            tipOnHold: false
            icon.name: "food"
            text: mealButton.isOn ? line.sioul.text("meal-done") : line.sioul.text("meal-now")
            tip: line.theme.plain(mealButton.isOn ? line.sioul.textWith("meal-done-tip", "name", mealButton.meal.name || "") : line.sioul.textWith("meal-now-tip", "name", mealButton.meal.next ? mealButton.meal.next.name : ""))
            menuOpen: mealMenu.item !== null && (mealMenu.item as SioulMenu).opened
            onChosen: {
                if (mealButton.isOn)
                    line.doneEating()
                else
                    line.eatNow("")
                mealButton.checked = Qt.binding(() => mealButton.isOn)
            }

            TapHandler {
                acceptedButtons: Qt.RightButton
                // A touch has no buttons: on a touch screen, the long press below.
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onTapped: line.openMealMenu()
            }
            TapHandler {
                id: mealHold

                acceptedDevices: PointerDevice.TouchScreen
                onLongPressed: {
                    mealButton.held = true
                    line.window.menuAt = mealHold.point.scenePosition
                    line.openMealMenu()
                }
            }
        }
        // Free time (docs/pauses.md): leisure whatever the hour, a switch
        // showing its state; its menu at a right click or a long press.
        LineButton {
            id: freeButton

            readonly property bool isOn: line.moment.reason === "free-time"

            // Never squeezed by a long status line: always reachable.
            Layout.minimumWidth: implicitWidth
            theme: line.theme
            compact: line.compact
            checkable: true
            checked: freeButton.isOn
            switchedOn: freeButton.isOn
            tipOnHold: false
            icon.name: "flower-shape"
            text: line.sioul.text("free-time")
            name: freeButton.isOn ? line.sioul.text("free-time-back") : line.sioul.text("free-time")
            tip: freeButton.isOn ? line.sioul.text("free-time-back") : line.sioul.text("free-time-tip")
            menuOpen: modeMenu.item !== null && (modeMenu.item as SioulMenu).opened
            onChosen: {
                line.window.setFreeTime(!freeButton.isOn)
                freeButton.checked = Qt.binding(() => freeButton.isOn)
            }

            TapHandler {
                acceptedButtons: Qt.RightButton
                // A touch has no buttons: on a touch screen, the long press below.
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onTapped: line.freeMenu()
            }
            TapHandler {
                id: freeHold

                acceptedDevices: PointerDevice.TouchScreen
                onLongPressed: {
                    freeButton.held = true
                    line.window.menuAt = freeHold.point.scenePosition
                    line.freeMenu()
                }
            }
        }
        // Pause (docs/pauses.md): apart from the rest, at the row's end, the
        // same place every time; it asks nothing.
        LineButton {
            Layout.leftMargin: line.compact ? 2 : line.theme.gap
            Layout.minimumWidth: implicitWidth
            theme: line.theme
            compact: line.compact
            icon.name: "media-playback-pause"
            text: line.sioul.text("pause-button")
            tip: line.sioul.text("pause-tip")
            onChosen: line.sioul.pauseNow()
        }
    }

    // Which meal is now (made the first time it is opened): today's meals, each started
    // now at a press; "I've finished" while one goes on.
    Loader {
        id: mealMenu

        active: false
        sourceComponent: SioulMenu {
            Repeater {
                model: line.moment.meal !== undefined ? line.moment.meal.choices : []

                delegate: MenuItem {
                    required property var modelData

                    text: line.theme.plain(line.sioul.textWith("meal-now-which", "name", modelData.name))
                    onTriggered: line.eatNow(modelData.key)
                }
            }
            MenuItem {
                visible: line.moment.meal !== undefined && line.moment.meal.eating === true
                height: visible ? implicitHeight : 0
                text: line.sioul.text("meal-done")
                onTriggered: line.doneEating()
            }
        }
    }

    // The moment's menu, made the first time it is opened.
    Loader {
        id: modeMenu

        active: false
        sourceComponent: SioulMenu {
            // Free time (docs/pauses.md): back from it, the usual end kept, nothing at all.
            MenuItem {
                visible: line.moment.reason === "free-time"
                height: visible ? implicitHeight : 0
                text: line.sioul.text("free-time-back")
                onTriggered: line.window.setFreeTime(false)
            }
            MenuItem {
                visible: line.pauses.can_keep
                height: visible ? implicitHeight : 0
                text: line.theme.plain(line.sioul.textWith("free-menu-keep", "time", line.pauses.usual_end))
                onTriggered: line.sioul.keepUsualEnd()
            }
            MenuItem {
                id: nothingItem

                visible: line.moment.reason === "free-time"
                height: visible ? implicitHeight : 0
                text: line.sioul.text("free-menu-nothing")
                checkable: true
                checked: line.pauses.nothing
                onTriggered: {
                    line.sioul.setFreeNothing(!line.pauses.nothing)
                    nothingItem.checked = Qt.binding(() => line.pauses.nothing)
                }
            }
            // The day closed today can be taken back, that day.
            MenuItem {
                visible: line.moment.reason === "done-for-the-day" && line.moment.today
                height: visible ? implicitHeight : 0
                text: line.sioul.text("mode-back-to-plan")
                onTriggered: line.sioul.usualHours()
            }
            // Working late, or an older Sioul's "Work now" (read until its end): back to the hours.
            MenuItem {
                visible: line.moment.reason === "working-late" || line.moment.reason === "work-now"
                height: visible ? implicitHeight : 0
                text: line.sioul.text("mode-usual-hours")
                onTriggered: line.sioul.usualHours()
            }
            // Work until tonight (part 3: "Work now" went, its work part here), while work
            // rests by day; not during a meal or sleep, which come first.
            MenuItem {
                objectName: "work-until-tonight"
                visible: line.moment.quiet && line.moment.time !== "meals" && line.moment.time !== "sleep" && line.moment.reason !== "free-time" && line.moment.reason !== "for-you" && line.moment.dnd !== undefined && line.moment.dnd.reach_at_night !== true && (line.moment.dnd.reach_tonight || 0) > 0
                height: visible ? implicitHeight : 0
                text: line.theme.plain(line.forYouBefore(line.moment.dnd !== undefined ? (line.moment.dnd.reach_tonight || 0) : 0) ? line.sioul.textWith("mode-work-then-for-you", "time", line.moment.for_you_next.said) : line.sioul.textWith("mode-work-until-tonight", "time", line.moment.dnd !== undefined ? (line.moment.dnd.reach_tonight_time || "") : ""))
                onTriggered: line.sioul.workUntilTonight()
            }
            Repeater {
                // Not during a time for you, which holds as a meal holds (docs/areas.md, "Time for you").
                model: line.moment.quiet && line.moment.time !== "meals" && line.moment.time !== "sleep" && line.moment.reason !== "free-time" && line.moment.reason !== "for-you" && !(line.moment.reason === "done-for-the-day" && line.moment.today) ? [30, 60, 120, 240] : []

                delegate: MenuItem {
                    required property int modelData

                    // A time for you inside it: said where it stops, and that the time for you follows.
                    text: line.forYouBefore(Date.now() / 1000 + modelData * 60) ? line.theme.plain(line.sioul.textWith("mode-work-then-for-you", "time", line.moment.for_you_next.said)) : line.sioul.text("mode-work-" + modelData)
                    onTriggered: line.sioul.workAWhile(modelData)
                }
            }
        }
    }
}
