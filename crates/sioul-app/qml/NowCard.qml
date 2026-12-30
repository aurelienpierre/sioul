// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The card « Maintenant » (the redesign of « now », candidate A; docs/design.md,
// "The status line"): behind the bar's one door (NowDoor.qml), everything you
// can say about now, and what reaches you. On a computer under the title bar,
// at its end; on a phone from the bottom, across the screen. In order:
// 1. now: what it is for, until when, said by you or as planned, what comes
//    next, and the way back from what you said (« J'ai fini », « Plutôt :
//    déjeuner », « Revenir du temps libre », « Revenir aux heures
//    habituelles », « Reprendre le plan du jour »), never suggested in the bar;
// 2. « Vous pouvez dire »: « Je mange », « Je travaille » with its lengths,
//    « Temps libre », « Travail fini pour aujourd'hui », each with where it ends
//    before the press (what the core offers now: `statements::offers`); a press
//    says it at once, with Undo for ten seconds, nothing confirmed;
// 3. « Ce qui vous joint » (ReachPart.qml);
// 4. on a phone, « Sons… » (the bar has no room for them there);
// 5. the scope, said once: what you say here holds on all your devices (or on
//    this one alone, when it does not share the time), and "?" for the rule of
//    what comes first.
// « C'est trop » is never inside it: it stays one press away, at the bar's end.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Popup {
    id: card

    required property var sioul
    required property var theme
    // The door that opens it, which it is placed by, and gives the focus back to.
    required property Item anchor
    // Under the anchor (a computer's title bar), else above it (a phone's line at the bottom).
    property bool below: false
    // The window (main.qml): its moment, Free time's and the day's review's doors.
    property var window: null
    readonly property var moment: card.window && card.window.moment ? card.window.moment : ({})
    readonly property var now: card.moment.now || ({ short: "", then: "", kind: "any", by_you: false, next: "", work: [], free: false, free_after: "", done: false, back: "", eat_until: "", everywhere: true })
    readonly property var meal: card.moment.meal || ({ offered: false, eating: false, choices: [] })
    // The moment of a meal, a nap or the night (health in the plan): what may be said first and besides.
    readonly property var need: card.moment.need || ({ first: [], rest: [], sleep: [] })
    // Tonight's waking as planned ("09:00"), offered to change beside the rest (« Réveil à… »).
    readonly property bool wakeOffered: typeof card.need.wake === "string" && card.need.wake !== ""
    // « Réveil jeudi 8 octobre à… »: the morning it is for.
    readonly property string wakeMenu: card.need.wake_text || card.sioul.text("need-wake-menu")
    readonly property var pauses: card.window && card.window.pauses ? card.window.pauses : ({ nothing: false, usual_end: "", can_keep: false })
    // A phone, or a window as narrow: « Sons… » here.
    property bool compact: false
    // The rule of what comes first, shown under the scope.
    property bool orderShown: false
    // Escape closed it.
    property bool byKey: false
    // The reach part's own (ReachPart.qml), for the tests and the window's pictures.
    readonly property alias reach: reachPart
    // Today's meals behind ⇕ (made with the card), for the tests.
    readonly property alias mealMenu: mealMenu
    // The rest's menu behind ⇕ and tonight's waking (« Réveil à… »), for the tests.
    readonly property alias restMenu: restMenu
    readonly property alias wakePopup: wakePopup
    property alias choosing: reachPart.choosing
    readonly property alias view: reachPart.view
    readonly property Item overlay: Overlay.overlay
    readonly property real room: card.overlay ? card.overlay.width : 412

    // Asked for the sounds (a phone's « Sons… »).
    signal soundsAsked

    // Read again: when it opens, and when the moment changes while it is open.
    function read() {
        reachPart.read()
    }

    function usual() {
        reachPart.usual()
    }

    function chooseLength(kind, length) {
        reachPart.chooseLength(kind, length)
    }

    function lengths(kind) {
        return reachPart.lengths(kind)
    }

    // "Lunch" → "lunch", inside the row's words.
    function lower(text) {
        return text && text.length > 0 ? text.charAt(0).toLowerCase() + text.slice(1) : ""
    }

    // What went wrong, on the status line; the card stays as the moment now says.
    function said(problem) {
        if (problem !== undefined && problem !== null && problem !== "")
            card.sioul.status = problem
    }

    // « Je travaille »: the words of one length, and its whole name.
    function workLabel(work) {
        if (work.length === "this-time")
            return card.sioul.textWith("work-len-until", "time", work.end)
        if (work.length === "tonight")
            return card.sioul.text("work-len-tonight")
        return card.sioul.text("work-len-" + work.length)
    }

    onAboutToShow: {
        card.byKey = false
        card.read()
    }
    onClosed: {
        reachPart.choosing = ""
        card.orderShown = false
        // Closed with Escape: the focus back to the door (the menu button pattern); closed by a
        // press elsewhere, the focus stays where that press put it.
        if (card.byKey && card.anchor && card.anchor.visible)
            card.anchor.forceActiveFocus()
    }

    Connections {
        target: card.window
        ignoreUnknownSignals: true

        function onMomentChanged() {
            if (card.opened)
                card.read()
        }
    }

    parent: card.overlay
    width: Math.min(440, card.room - 2 * card.theme.gap)
    // A narrow window (a phone's): across its width; a wide one: under the door, at its start.
    x: card.room < 600 || !card.overlay ? Math.round((card.room - card.width) / 2) : Math.max(card.theme.gap, Math.min(card.at.x, card.room - card.width - card.theme.gap))
    // The door's place in the window, read again whenever the card is placed.
    readonly property point at: card.opened || card.visible || card.room > 0 ? card.anchor.mapToItem(card.overlay, 0, 0) : Qt.point(0, 0)
    // What it keeps clear of, above or under: the whole status line (NowDoor's `bar`), else the door.
    property Item edgeItem: null
    readonly property Item edge2: card.edgeItem ? card.edgeItem : card.anchor
    readonly property point edgeAt: card.opened || card.visible || card.room > 0 ? card.edge2.mapToItem(card.overlay, 0, 0) : Qt.point(0, 0)
    // The room above the door (a bottom line), or under it (a title bar): never over the line.
    readonly property var safe: card.overlay ? card.overlay.SafeArea.margins : null
    readonly property real spaceUnder: (card.overlay ? card.overlay.height : 800) - (card.edgeAt.y + card.edge2.height + 6) - card.theme.gap - (card.safe ? card.safe.bottom : 0)
    readonly property real spaceOver: card.edgeAt.y - 6 - card.theme.gap - (card.safe ? card.safe.top : 0)
    readonly property real needed: column.implicitHeight + card.topPadding + card.bottomPadding
    // Its side: the one asked, unless the other has more room and this one is too short.
    readonly property bool under: card.below ? (card.spaceUnder >= card.needed || card.spaceUnder >= card.spaceOver) : !(card.spaceOver >= card.needed || card.spaceOver >= card.spaceUnder)
    readonly property real space: card.under ? card.spaceUnder : card.spaceOver
    y: card.under ? card.edgeAt.y + card.edge2.height + 6 : card.edgeAt.y - card.height - 6
    height: Math.max(0, Math.min(card.needed, card.space))
    // Qt's own guard as well: nothing of it past the window's edges (LinePopup.qml).
    margins: card.theme.gap
    padding: 12
    modal: false
    focus: true
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside

    background: Rectangle {
        color: card.theme.surface
        radius: card.theme.radius
        border.color: card.theme.line
    }

    // One thing you can say: its words, where it ends, said before the press. An inline
    // component sees none of the card's ids: its theme is given.
    component SayRow: ItemDelegate {
        id: row

        required property var theme
        // Where it ends, or what it waits for: "until 12:15", "after the meal".
        property string end: ""

        Layout.fillWidth: true
        leftPadding: 4
        rightPadding: 4
        topPadding: 6
        bottomPadding: 6
        Accessible.name: row.theme.plain(row.end !== "" ? row.text + ", " + row.end : row.text)
        contentItem: RowLayout {
            spacing: 8

            Label {
                Layout.fillWidth: true
                text: row.text
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: row.theme.text
            }
            Label {
                visible: row.end !== ""
                Layout.maximumWidth: Math.round(row.width * 0.5)
                text: row.end
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                horizontalAlignment: Text.AlignRight
                color: row.theme.muted
            }
        }
        background: Rectangle {
            radius: row.theme.radius
            color: row.down ? row.theme.pressed : row.hovered ? row.theme.hover : "transparent"
            border.width: row.visualFocus ? 2 : 0
            border.color: row.theme.focus
        }
    }

    contentItem: Flickable {
        id: flick

        Accessible.role: Accessible.Dialog
        Accessible.name: card.sioul.text("now-card-title")
        contentWidth: width
        contentHeight: column.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        // Escape, from anything in it: said, then left to the card, which closes.
        Keys.onEscapePressed: event => {
            card.byKey = true
            event.accepted = false
        }

        ColumnLayout {
            id: column

            width: flick.width
            spacing: 14

            // 1. Now.
            Section {
                objectName: "now-head"
                Layout.fillWidth: true
                theme: card.theme
                framed: false
                title: card.sioul.text("now-card-title")

                Label {
                    objectName: "now-line"
                    visible: card.now.kind !== "any"
                    Layout.fillWidth: true
                    text: card.sioul.textArgs("now-head", JSON.stringify({ line: card.now.short, who: card.sioul.text(card.now.by_you ? "now-by-you" : "now-as-planned") }))
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.theme.text
                }
                // Free time says once who reaches you and when work comes back (GP5, GP16).
                Label {
                    objectName: "now-free-line"
                    visible: card.moment.reason === "free-time" && (card.moment.line || "") !== ""
                    Layout.fillWidth: true
                    text: card.moment.line || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.theme.muted
                }
                Label {
                    objectName: "now-next"
                    visible: (card.now.next || "") !== "" && card.now.kind !== "hold"
                    Layout.fillWidth: true
                    text: card.sioul.textWith("now-next", "line", card.lower(card.now.next || ""))
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.theme.muted
                }
                // The way back, always here, never suggested in the bar.
                Flow {
                    id: backRow

                    Layout.fillWidth: true
                    spacing: 6

                    Button {
                        objectName: "now-meal-done"
                        visible: card.meal.eating === true
                        width: Math.min(implicitWidth, backRow.width)
                        text: card.sioul.text("meal-done")
                        Accessible.name: card.theme.plain(card.sioul.textWith("meal-done-tip", "name", card.meal.name || ""))
                        onClicked: card.said(card.sioul.doneEating())
                    }
                    Button {
                        objectName: "now-meal-instead"
                        visible: card.meal.taken === true && card.meal.instead !== null && card.meal.instead !== undefined
                        width: Math.min(implicitWidth, backRow.width)
                        text: visible ? card.theme.plain(card.sioul.textWith("meal-instead", "name", card.lower(card.meal.instead.name))) : ""
                        onClicked: card.said(card.sioul.eatNow(card.meal.instead.key))
                    }
                    // What may be said first of the moment: « Je mange », « Plus tard », « Pas
                    // aujourd'hui » at its time; « Je me lève », « Annuler » while a night or a nap
                    // said goes on. « J'ai fini » is the button above while a meal goes on.
                    Repeater {
                        model: (card.need.first || []).filter(say => say.action !== "finished" || card.meal.eating !== true)

                        delegate: Button {
                            required property var modelData

                            objectName: "now-need-" + modelData.action
                            width: Math.min(implicitWidth, backRow.width)
                            text: card.theme.plain(modelData.text)
                            onClicked: card.sioul.sayNeed(modelData.action, modelData.key || card.need.key || "")
                        }
                    }
                    Button {
                        objectName: "now-back-free"
                        visible: card.now.back === "free-time"
                        width: Math.min(implicitWidth, backRow.width)
                        text: card.sioul.text("free-time-back")
                        onClicked: card.window.setFreeTime(false)
                    }
                    Button {
                        objectName: "now-keep-end"
                        visible: card.pauses.can_keep === true
                        width: Math.min(implicitWidth, backRow.width)
                        text: card.theme.plain(card.sioul.textWith("free-menu-keep", "time", card.pauses.usual_end || ""))
                        onClicked: card.sioul.keepUsualEnd()
                    }
                    Switch {
                        id: nothingSwitch

                        objectName: "now-nothing"
                        visible: card.now.back === "free-time"
                        width: Math.min(implicitWidth, backRow.width)
                        text: card.sioul.text("free-menu-nothing")
                        checked: card.pauses.nothing === true
                        Accessible.name: card.theme.plain(card.sioul.text("free-menu-nothing"))
                        onToggled: {
                            card.sioul.setFreeNothing(nothingSwitch.checked)
                            nothingSwitch.checked = Qt.binding(() => card.pauses.nothing === true)
                        }
                    }
                    Button {
                        objectName: "now-back-usual"
                        visible: card.now.back === "usual-hours" || card.now.back === "todays-plan"
                        width: Math.min(implicitWidth, backRow.width)
                        text: card.sioul.text(card.now.back === "todays-plan" ? "mode-back-to-plan" : "mode-usual-hours")
                        onClicked: card.sioul.usualHours()
                    }
                }
            }

            // 2. What you can say now, each with its end.
            Section {
                id: saySection

                readonly property bool eatShown: card.meal.offered === true && card.meal.eating !== true && card.now.kind !== "hold" && card.now.kind !== "night" && card.now.kind !== "nap"

                objectName: "now-say"
                // « Où j'en suis… » is always there: the section always shows.
                visible: true
                Layout.fillWidth: true
                theme: card.theme
                framed: false
                title: card.sioul.text("now-say")

                // « Je mange »: the meal nearest in time, for its usual length; another at ⇕.
                RowLayout {
                    visible: saySection.eatShown
                    Layout.fillWidth: true
                    spacing: 4

                    SayRow {
                        objectName: "now-eat"
                        theme: card.theme
                        text: card.sioul.text("meal-say")
                        end: card.meal.next ? card.theme.plain(card.sioul.textArgs("meal-say-until", JSON.stringify({ name: card.lower(card.meal.next.name), until: card.now.eat_until || "" }))) : ""
                        onClicked: card.said(card.sioul.eatNow(""))
                    }
                    ToolButton {
                        id: otherMeal

                        objectName: "now-eat-other"
                        visible: (card.meal.choices || []).length > 1
                        text: "⇕"
                        Accessible.name: card.theme.plain(card.sioul.text("meal-say-other"))
                        ToolTip.visible: hovered
                        ToolTip.text: card.theme.plain(card.sioul.text("meal-say-other"))
                        ToolTip.delay: 600
                        onClicked: mealMenu.popup()

                        SioulMenu {
                            id: mealMenu

                            Repeater {
                                model: card.meal.choices || []

                                delegate: MenuItem {
                                    required property var modelData

                                    text: card.theme.plain(card.sioul.textWith("meal-now-which", "name", modelData.name))
                                    onTriggered: card.said(card.sioul.eatNow(modelData.key))
                                }
                            }
                        }
                    }
                }
                // « Je dors » beside « Je mange », always (`need.sleep`, `Needs::sleep_words`): by day
                // « sieste, jusqu'à 14:30 », in the evening « nuit, jusqu'à 7:00 »; the other at ⇕
                // (« Je fais la sieste », « Je vais me coucher »). Nothing while asleep.
                RowLayout {
                    visible: (card.need.sleep || []).length > 0 && card.now.kind !== "hold"
                    Layout.fillWidth: true
                    spacing: 4

                    SayRow {
                        objectName: "now-rest"
                        theme: card.theme
                        text: card.sioul.text("sleep-say")
                        end: (card.need.sleep || []).length > 0 ? (card.need.sleep[0].end || "") : ""
                        onClicked: card.sioul.sayNeed(card.need.sleep[0].action, "")
                    }
                    ToolButton {
                        objectName: "now-rest-other"
                        // The other rest, and tonight's waking (« Réveil à… », that night alone).
                        visible: (card.need.sleep || []).length > 1 || card.wakeOffered
                        text: "⇕"
                        Accessible.name: visible ? card.theme.plain((card.need.sleep || []).length > 1 ? card.need.sleep[1].text : card.wakeMenu) : ""
                        ToolTip.visible: hovered
                        ToolTip.text: card.theme.plain(Accessible.name)
                        ToolTip.delay: 600
                        onClicked: restMenu.popup()

                        SioulMenu {
                            id: restMenu

                            objectName: "now-rest-menu"

                            Repeater {
                                model: (card.need.sleep || []).slice(1)

                                delegate: MenuItem {
                                    required property var modelData

                                    text: card.theme.plain(modelData.text)
                                    onTriggered: card.sioul.sayNeed(modelData.action, "")
                                }
                            }
                            MenuItem {
                                objectName: "now-wake-at"
                                visible: card.wakeOffered
                                height: visible ? implicitHeight : 0
                                text: card.theme.plain(card.wakeMenu)
                                onTriggered: wakePopup.open()
                            }
                        }
                    }
                }
                // The waking to come, that night alone (B12): its alarm rings then, the night ends then.
                Popup {
                    id: wakePopup

                    objectName: "now-wake-popup"
                    parent: card.contentItem
                    x: Math.round((parent ? parent.width - width : 0) / 2)
                    y: 0
                    modal: false
                    focus: true
                    padding: 10
                    onOpened: {
                        wakeField.text = card.need.wake || ""
                        wakeField.forceActiveFocus()
                        wakeField.selectAll()
                    }

                    function keep() {
                        if (wakeField.clock === "")
                            return
                        card.said(card.sioul.changeNeed(JSON.stringify({ date: "", key: "sleep", action: "wake", to: wakeField.clock })))
                        wakePopup.close()
                    }

                    contentItem: RowLayout {
                        spacing: 8

                        ClockField {
                            id: wakeField

                            objectName: "now-wake-field"
                            theme: card.theme
                            sioul: card.sioul
                            Accessible.name: card.theme.plain(card.wakeMenu)
                            onAccepted: wakePopup.keep()
                        }
                        Button {
                            objectName: "now-wake-set"
                            text: card.sioul.text("need-wake-set")
                            enabled: wakeField.clock !== ""
                            onClicked: wakePopup.keep()
                        }
                    }
                }
                // « Je travaille », its lengths as choices, each with its end (each length keeps its
                // rule: the end of this time goes over a usual meal and a time for you, the others stop there).
                ColumnLayout {
                    visible: (card.now.work || []).length > 0
                    Layout.fillWidth: true
                    spacing: 4

                    Label {
                        Layout.fillWidth: true
                        Layout.leftMargin: 4
                        text: card.sioul.text(card.now.over_for_you ? "work-say-for-you" : "work-say")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: card.theme.text
                    }
                    Flow {
                        id: lengthsFlow

                        objectName: "now-work"
                        Layout.fillWidth: true
                        Layout.leftMargin: 4
                        spacing: 6

                        Repeater {
                            model: card.now.work || []

                            delegate: Button {
                                id: lengthButton

                                required property var modelData

                                objectName: "now-work-" + lengthButton.modelData.length
                                width: Math.min(implicitWidth, lengthsFlow.width)
                                text: card.theme.plain(card.workLabel(lengthButton.modelData))
                                Accessible.name: card.theme.plain(card.sioul.textWith("work-len-name", "time", lengthButton.modelData.end))
                                ToolTip.visible: hovered
                                ToolTip.text: card.theme.plain(card.sioul.textWith("work-len-name", "time", lengthButton.modelData.end))
                                ToolTip.delay: 600
                                onClicked: card.said(card.sioul.sayWork(lengthButton.modelData.length))
                            }
                        }
                    }
                }
                SayRow {
                    objectName: "now-free"
                    theme: card.theme
                    visible: card.now.free === true
                    text: card.sioul.text("free-time")
                    end: card.sioul.text((card.now.free_after || "") !== "" ? "free-after-meal" : "free-until-back")
                    onClicked: card.window.setFreeTime(true)
                }
                SayRow {
                    objectName: "now-done"
                    theme: card.theme
                    visible: card.now.done === true
                    text: card.sioul.text("review-close-work")
                    onClicked: {
                        card.close()
                        card.window.reviewDay("work")
                    }
                }
                // « Où j'en suis… »: one line on where you stopped, for when you are back, global
                // to the app (the owner's word of 22 December 2026: not a « Nouveau » entry, not
                // a task's). A meal and the day's end ask it too (Interruption.qml).
                SayRow {
                    objectName: "now-stopped"
                    theme: card.theme
                    text: card.sioul.text("new-stopped")
                    onClicked: {
                        card.close()
                        card.window.askNeed("")
                    }
                }
            }

            // 3. What reaches you.
            Section {
                objectName: "now-reach"
                Layout.fillWidth: true
                theme: card.theme
                framed: false
                title: card.sioul.text("now-reach")

                ReachPart {
                    id: reachPart

                    Layout.fillWidth: true
                    sioul: card.sioul
                    theme: card.theme
                    moment: card.moment
                    onScreeningSettings: {
                        const window = card.window
                        card.close()
                        if (window && window.showParameters)
                            window.showParameters("calls")
                    }
                }
            }

            // 4. A phone's sounds: no room for them in its line.
            SayRow {
                objectName: "now-sounds"
                theme: card.theme
                visible: card.compact
                text: card.sioul.text("now-sounds")
                onClicked: {
                    card.close()
                    card.soundsAsked()
                }
            }

            // 5. The scope, said once, and the rule of what comes first.
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 1
                color: card.theme.line
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Label {
                    objectName: "now-scope"
                    Layout.fillWidth: true
                    text: card.sioul.text(card.now.everywhere === false ? "now-scope-here" : "now-scope-all")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 12
                    color: card.theme.muted
                }
                ToolButton {
                    objectName: "now-order"
                    text: "?"
                    checkable: true
                    checked: card.orderShown
                    Accessible.name: card.theme.plain(card.sioul.text("now-order-name"))
                    ToolTip.visible: hovered && !card.orderShown
                    ToolTip.text: card.theme.plain(card.sioul.text("now-order-name"))
                    ToolTip.delay: 600
                    onClicked: card.orderShown = !card.orderShown
                }
            }
            Label {
                objectName: "now-order-help"
                visible: card.orderShown
                Layout.fillWidth: true
                text: card.sioul.text("now-order-help")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: card.theme.muted
            }
        }
    }
}
