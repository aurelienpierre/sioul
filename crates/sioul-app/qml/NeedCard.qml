// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A meal's, a nap's or the night's card, where you are (the unified agenda,
// part 3): that day's row as Health's list has it (`needItem(date, key)`),
// read from the health file and the days' changes alone, never a dose
// record. Its name, its times ("12:10 – 13:00, eating from 12:30"), how that
// day has it; Edit opens its form for that day (NeedDayForm); its own actions
// are the menu's (NeedMenu): had already (today, not begun), later, moved,
// no notice that day, the alarm at the end of that night or nap (a switch),
// back to usual. A day gone by, or one over:
// as it was, said so. Health
// things have no address: no "Tied to it", no Add, no Link.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

CardFrame {
    id: card

    required property var window
    // Its day ("2026-10-28") and its key ("meal:1", "nap:0", "sleep", "added-…").
    property string date: ""
    property string key: ""
    // What `needItem` read: {date, title, today, past, later, item: {…}}.
    property var need: null
    readonly property var item: card.need && card.need.item ? card.need.item : null
    readonly property bool changeable: card.item !== null && !card.need.past && !card.item.past
    // A night begun the day before and not over: its alarm alone.
    readonly property bool alarmOnly: card.item !== null && card.item.kind === "sleep" && !card.changeable && card.item.alarm_open === true && (card.item.alarm || "") !== ""

    function read() {
        const read = card.date !== "" && card.key !== "" ? JSON.parse(card.sioul.needItem(card.date, card.key) || "{}") : {}
        card.need = read.item ? read : null
        if (card.item)
            card.host.named("", card.item.name)
    }

    onDateChanged: card.read()
    onKeyChanged: card.read()
    Component.onCompleted: card.read()

    // That day changed (here, from Health, on another device): read again.
    Connections {
        target: card.sioul

        function onHealthViewChanged() {
            if (card.visible)
                card.read()
        }
        function onAgendaChanged() {
            if (card.visible)
                card.read()
        }
    }

    // That day's change (`changeNeed`): the card, Health and the plan follow.
    function act(action) {
        const problem = card.sioul.changeNeed(JSON.stringify({ date: card.date, key: card.key, action: action }))
        if (problem !== "")
            card.sioul.status = problem
        else
            card.read()
    }

    function edit(mode) {
        if (card.need)
            dayForm.now().edit(mode, card.need, card.item)
    }

    // Its kind as the timeline names it (the health file's "sleep" is the night).
    readonly property string kind: card.item === null ? "" : card.item.kind === "sleep" ? "night" : card.item.kind

    iconName: card.theme.kindIcons[card.kind] || ""
    // Its type's mark on the bar, as every card's (card-unity; the real profile's review of 24
    // December 2026: a meal's and a night's card had none).
    typeKind: card.kind
    typeWord: card.kind === "meal" ? card.sioul.text("card-kind-meal") : card.kind === "nap" ? card.sioul.text("card-kind-nap") : card.kind === "night" ? card.sioul.text("card-kind-night") : ""
    dot: card.theme.chartColors[card.item && card.item.kind === "nap" ? 2 : 1]
    title: card.item ? card.item.name : card.sioul.text("card-gone")
    when: card.need ? card.need.title + " · " + card.item.from + " – " + card.item.to + (card.item.detail ? ", " + card.item.detail : "") : ""
    from: card.item ? card.item.note : ""
    editable: card.changeable && !card.item.off
    // A day gone by, or a need over: as it was, no Edit and no action; no sentence on the card
    // to say so (the owner's rule of no notice rows, the real profile's review of 24 December 2026).
    why: ""
    onEditAsked: card.edit("times")

    // An action: a rounded button, never words to tap (the owner's rule of 22 December 2026).
    Button {
        objectName: "needCardUsual"
        Layout.maximumWidth: parent ? parent.width : implicitWidth
        flat: true
        text: card.sioul.text("card-needs-usual")
        onClicked: card.window.openThing({ kind: "needs", uri: "", key: "" })
    }

    actions: [
        // A meal or a nap of today not begun yet: had already, just now or at a time picked (HadAt.qml).
        Button {
            objectName: "needCardHad"
            visible: card.changeable && card.need.ahead === true && !card.item.off
            flat: true
            text: card.sioul.text("need-had-card")
            onClicked: card.host.askHadAt(card.date, card.key, card.kind, card.item.name)
        },
        Button {
            objectName: "needCardLater"
            visible: card.changeable && !card.item.off && card.item.kind !== "sleep"
            flat: true
            text: card.theme.plain(card.sioul.textWith("need-later-n", "minutes", String(card.need ? card.need.later : 15)))
            onClicked: card.act("later")
        },
        Button {
            visible: card.changeable && !card.item.off && card.item.kind !== "sleep"
            flat: true
            text: card.sioul.text("need-move-to") + "…"
            onClicked: card.edit("move")
        },
        // The night's bedtime and waking, said afterwards (health in the plan): « Je vais me
        // coucher » or « Je me lève » forgotten, typed now; never its alarm.
        Button {
            objectName: "needCardDown"
            visible: card.item !== null && card.item.kind === "sleep" && !card.item.off
            flat: true
            text: card.sioul.text("need-card-down") + "…"
            onClicked: card.edit("down")
        },
        Button {
            objectName: "needCardUp"
            visible: card.item !== null && card.item.kind === "sleep" && !card.item.off
            flat: true
            text: card.sioul.text("need-card-up") + "…"
            onClicked: card.edit("up")
        },
        // No notice that day, kept free all the same; or back.
        Button {
            visible: card.changeable && !card.item.off && card.item.kind !== "sleep"
            flat: true
            text: card.item === null ? "" : card.sioul.text(card.item.quiet ? (card.need.today ? "need-unskip" : "need-unskip-day") : (card.need.today ? "needs-not-today" : "need-not-that-day"))
            onClicked: card.act(card.item.quiet ? "loud" : "quiet")
        },
        // The alarm at its end, this night or this nap alone, whatever the usual days say. Never
        // wider than the card's foot: its sentence wraps (a phone's 360 points, in French).
        Switch {
            id: alarmSwitch

            objectName: "needCardAlarm"
            visible: card.item !== null && (card.item.kind === "sleep" || card.item.kind === "nap") && (card.item.waking || "") !== "" && !card.item.off && (card.changeable || card.alarmOnly)
            width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
            contentItem: Text {
                leftPadding: alarmSwitch.indicator && !alarmSwitch.mirrored ? alarmSwitch.indicator.width + alarmSwitch.spacing : 0
                rightPadding: alarmSwitch.indicator && alarmSwitch.mirrored ? alarmSwitch.indicator.width + alarmSwitch.spacing : 0
                text: alarmSwitch.text
                textFormat: Text.PlainText
                font: alarmSwitch.font
                color: alarmSwitch.palette.windowText
                wrapMode: Text.Wrap
                verticalAlignment: Text.AlignVCenter
            }
            checked: card.item !== null && card.item.rings === true
            text: card.item === null ? "" : card.theme.plain(card.sioul.textWith(card.item.kind === "sleep" ? "wake-this-night" : "wake-this-nap", "time", card.item.waking || ""))
            onToggled: {
                card.act(card.item.rings === true ? "no-alarm" : "alarm")
                // As the block says once read again: never the position a press left.
                alarmSwitch.checked = Qt.binding(() => card.item !== null && card.item.rings === true)
            }
        },
        Button {
            visible: card.changeable && card.item.changed && !card.item.off
            flat: true
            text: card.sioul.text("need-as-usual")
            onClicked: card.act("usual")
        },
        // Taken out that day (its time free for other things), or put back.
        Button {
            visible: card.changeable
            flat: true
            text: card.item === null ? "" : card.sioul.text(card.item.off ? "need-put-back" : card.item.added ? "needs-remove" : card.need.today ? "need-remove-today" : "need-remove-day")
            onClicked: card.act(card.item.off ? "on" : "off")
        }
    ]

    Later {
        id: dayForm

        sourceComponent: Component {
            NeedDayForm {
                sioul: card.sioul
                theme: card.theme
                keeper: card.host.keeper
            }
        }
    }
}
