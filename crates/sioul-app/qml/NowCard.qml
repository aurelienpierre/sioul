// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The card « Maintenant » (docs/design.md, "The status line"): behind the bar's
// one door (NowDoor.qml), one list of the things you say about now, each a
// line made alike (SayRow.qml): its name, the end it takes, « ⇕ » for the
// others; one press says it and closes the card; lit, it shows the one word
// that ends it. Lines never move. In order: what you do (« Je mange », « Je
// dors », « Je travaille », « Temps libre », « Travail fini », « Où j'en
// suis… », then the gestures of the day whose moment came), a thin line and the ⚙ of what reaches you, then what comes
// through (« Ne pas déranger », « Tout laisser passer », « J'attends un
// appel », the held notifications shown once), and a phone's « Sons… ». No
// title, no sentence, and nothing the door already says. While everything is
// held, one line: « C'est trop », and « Revenir ».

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
    // The key of a command (Commands.qml), as the person set it; the usual one in a stand-in.
    function keyOf(id, usual) {
        return card.window && card.window.commands ? card.window.commands.held[id] || "" : usual
    }
    readonly property var moment: card.window && card.window.moment ? card.window.moment : ({})
    readonly property var now: card.moment.now || ({ short: "", then: "", kind: "any", by_you: false, next: "", work: [], free: false, free_after: "", done: false, back: "", eat_until: "", everywhere: true })
    readonly property var meal: card.moment.meal || ({ offered: false, eating: false, choices: [] })
    // The moment of a meal, a nap or the night (health in the plan): what may be said first and besides.
    readonly property var need: card.moment.need || ({ first: [], rest: [], sleep: [] })
    // The gestures of the day whose line shows now ([{key: "gesture:…", name}]).
    readonly property var gestures: card.need.gestures || []
    // Compared as words: the moment read again with the same gestures leaves the lines alone.
    readonly property string gestureKeys: JSON.stringify(card.gestures.map(gesture => gesture.key))
    // Tonight's waking as planned ("09:00"), offered to change beside the rest (« Réveil à… »).
    readonly property bool wakeOffered: typeof card.need.wake === "string" && card.need.wake !== ""
    // « Réveil jeudi 8 octobre à… »: the morning it is for.
    readonly property string wakeMenu: card.need.wake_text || card.sioul.text("need-wake-menu")
    readonly property var pauses: card.window && card.window.pauses ? card.window.pauses : ({ nothing: false, usual_end: "", can_keep: false })
    // A phone, or a window as narrow: « Sons… » here.
    property bool compact: false
    // Escape closed it.
    property bool byKey: false
    // Tonight's waking (« Réveil à… »), for the tests.
    readonly property alias wakePopup: wakePopup
    readonly property var dnd: card.moment.dnd || ({ on: false, state: "usual", reachable: null, paused: false })
    // What `reaches::now_card` said when the card opened ({now, held, held_count, phone_holds, calls…}).
    property var view: ({ now: [], held: "", held_count: 0, phone_holds: false, calls: { shown: false, through: false, line: "", until: "" } })
    property bool android: Qt.platform.os === "android"
    // The lines offered now, by their name (`SayRow.line`); one not offered is not there.
    readonly property var lines: card.offered()
    // Everything is held: that line alone.
    readonly property bool held: card.now.kind === "hold"
    readonly property Item overlay: Overlay.overlay
    readonly property real room: card.overlay ? card.overlay.width : 412

    // Asked for the sounds (a phone's « Sons… »).
    signal soundsAsked

    // Read again: when it opens, and when the moment changes while it is open.
    function read() {
        try {
            card.view = JSON.parse(card.sioul.reachCard())
        } catch (e) {
            card.view = { now: [], held: "", held_count: 0, phone_holds: false, calls: { shown: false, through: false, line: "", until: "" } }
        }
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

    // « Je travaille »: the words of one length.
    function workLabel(work) {
        if (work.length === "this-time")
            return card.sioul.textWith("work-len-until", "time", work.end)
        if (work.length === "tonight")
            return card.sioul.text("work-len-tonight")
        return card.sioul.text("reach-len-" + work.length)
    }

    // The four ends, the same for the three lines of what comes through; the third left out when
    // what now is for has no end.
    function ends() {
        const out = [{ key: "15", text: card.sioul.text("reach-len-15") }, { key: "60", text: card.sioul.text("reach-len-60") }]
        if ((card.dnd.end_time || "") !== "")
            out.push({ key: "end", text: card.sioul.textWith("reach-len-until", "time", card.dnd.end_time) })
        out.push({ key: "0", text: card.sioul.text("reach-len-off") })
        return out
    }

    // An end's minutes: 0 until stopped; the end of what now is for, from now.
    function minutes(key) {
        if (key !== "end")
            return parseInt(key)
        return Math.max(1, Math.ceil(((card.dnd.end_at || 0) - Date.now() / 1000) / 60))
    }

    // The moment's statements of one kind of need, by their action.
    function needSays(kind) {
        const says = {}
        if (card.need.kind === kind)
            for (const say of card.need.first || [])
                says[say.action] = say
        return says
    }

    // Until when, on a phone alone: its door shows a bell and no end.
    function until(time) {
        return card.compact && (time || "") !== "" ? card.sioul.textWith("work-len-until", "time", time) : ""
    }

    // Every line of the card offered now, {id: SayRow's line}.
    function offered() {
        const s = card.sioul
        const lines = {}
        if (card.held) {
            lines.hold = { text: s.text("too-much"), lit: true, back: s.text("pause-back") }
            return lines
        }
        const stop = s.text("through-stop-short")
        const plan = s.text("now-back-plan")
        const pick = (says, actions) => actions.filter(a => says[a] !== undefined).map(a => ({ key: a, text: says[a].text }))

        // « Je mange », or the meal that goes on.
        const meal = card.meal
        const food = card.needSays("meal")
        if (meal.eating === true || food.finished !== undefined) {
            const others = meal.taken === true && meal.instead ? [{ key: "eat:" + meal.instead.key, text: s.textWith("meal-instead", "name", card.lower(meal.instead.name)) }] : []
            lines.eat = { text: s.text("meal-say"), lit: true, back: s.text("meal-done"), help: s.textWith("meal-done-tip", "name", meal.name || card.need.name || ""), choices: others.concat(pick(food, ["take-back"])) }
        } else if (meal.offered === true && card.now.kind !== "night" && card.now.kind !== "nap") {
            const next = meal.next ? meal.next.key : ""
            const others = (meal.choices || []).filter(m => m.key !== next).map(m => ({ key: "eat:" + m.key, text: s.textWith("meal-now-which", "name", m.name) }))
            lines.eat = { text: s.text("meal-say"), end: meal.next ? s.textArgs("meal-say-until", JSON.stringify({ name: card.lower(meal.next.name), until: card.now.eat_until || "" })) : "", choices: pick(food, ["shorter", "later", "not-today"]).concat(others) }
        }

        // « Je dors »: by day the nap first, in the evening the night; or the sleep said.
        const night = card.needSays("sleep")
        const nap = card.needSays("nap")
        const asleep = night.up !== undefined ? night : nap.up !== undefined ? nap : null
        const rests = card.need.sleep || []
        if (asleep !== null) {
            lines.sleep = { text: s.text("sleep-say"), lit: true, back: asleep.up.text, choices: pick(asleep, ["take-back"]) }
        } else if (rests.length > 0) {
            const wake = card.wakeOffered ? [{ key: "wake", text: card.wakeMenu }] : []
            lines.sleep = { text: s.text("sleep-say"), end: rests[0].end || "", choices: rests.slice(1).map(r => ({ key: "rest:" + r.action, text: r.text })).concat(pick(nap, ["later", "not-today"]), wake) }
        }

        // « Je travaille », outside work's hours.
        const work = card.now.work || []
        const lengths = work.map(w => ({ key: "work:" + w.length, text: card.workLabel(w) }))
        if (card.now.back === "usual-hours")
            lines.work = { text: s.text("work-say"), lit: true, back: plan, choices: lengths }
        else if (work.length > 0)
            lines.work = { text: s.text(card.now.over_for_you ? "work-say-for-you" : "work-say"), end: card.workLabel(work[0]), choices: lengths.slice(1) }

        // « Temps libre »; its usual end kept, where today's was moved.
        const keep = card.pauses.can_keep === true ? [{ key: "keep-end", text: s.textWith("free-menu-keep", "time", card.pauses.usual_end || "") }] : []
        if (card.now.back === "free-time")
            lines.free = { text: s.text("free-time"), lit: true, back: plan, choices: keep }
        else if (card.now.free === true)
            lines.free = { text: s.text("free-time"), end: s.text((card.now.free_after || "") !== "" ? "free-after-meal" : "free-until-back"), choices: keep }

        // « Travail fini ».
        if (card.now.back === "todays-plan")
            lines.done = { text: s.text("review-close-work"), lit: true, back: plan }
        else if (card.now.done === true)
            lines.done = { text: s.text("review-close-work"), help: s.text("review-close-work-tip") }
        lines.stopped = { text: s.text("new-stopped") }

        // The gestures of the day whose moment came: one press puts the line away until the next one.
        for (const gesture of card.gestures)
            lines[gesture.key] = { text: gesture.name, end: s.text("gesture-done") }

        // What comes through: never both closed and open. « Joignable », which an older Sioul on
        // another device may still say, lights the open one.
        const through = card.dnd.through || null
        const open = through !== null ? through : card.dnd.on !== true && card.dnd.state === "reachable" ? card.dnd.reachable || {} : null
        const closed = open === null && card.dnd.on === true
        const why = closed && card.dnd.manual !== true ? ({ "busy": "now-why-busy", "sleep": "reach-word-sleep", "free-time": "now-why-free" })[card.dnd.why] : undefined
        lines.dnd = { text: s.text("dnd-switch"), end: s.text("reach-len-60"), lit: closed, back: stop, help: closed ? [card.dnd.line || ""].concat(card.dnd.details || []).filter(l => l !== "").join("\n") : s.text("reach-state-dnd-help"),
            note: closed ? [why !== undefined ? s.text(why) : "", card.until(card.dnd.until)].filter(w => w !== "").join(", ") : "",
            choices: (closed && card.dnd.here_off === true ? [{ key: "again", text: s.text("dnd-again") }] : []).concat(card.ends()) }
        lines.through = { text: s.text("through-say"), end: s.text("reach-len-15"), lit: open !== null, back: stop, help: open !== null ? open.line || "" : s.text("through-help"), note: open !== null ? card.until(open.until) : "", choices: card.ends() }
        const calls = card.view.calls || ({})
        if (calls.shown === true)
            lines.call = { text: s.text("calls-switch"), end: s.text("reach-len-60"), lit: calls.through === true, back: stop, help: calls.through === true ? calls.line || "" : s.text("now-call-help"),
                // In no door, on any device: its end is said here.
                note: calls.through === true && (calls.until || "") !== "" ? s.textWith("work-len-until", "time", calls.until) : "", choices: card.ends() }
        // The held notifications, shown once: nothing is held while everything passes.
        if (open === null && card.dnd.paused !== true) {
            if (card.android && (card.view.held_count || 0) > 0)
                lines.notes = { text: s.textCounted("now-held-show", card.view.held_count) }
            else if (!card.android && card.view.phone_holds === true)
                lines.notes = { text: s.text("reach-let-through") }
        }
        if (card.compact)
            lines.sounds = { text: s.text("now-sounds") }
        return lines
    }

    // A line said with its own end, or lit and ended: what it does.
    function say(id) {
        const s = card.sioul
        const food = card.needSays("meal")
        const work = card.now.work || []
        switch (id) {
        case "eat":
            card.said(food.eat !== undefined ? s.sayNeed("eat", card.needKey(food.eat)) : s.eatNow(""))
            break
        case "sleep":
            card.said(s.sayNeed(card.need.sleep[0].action, ""))
            break
        case "work":
            card.said(s.sayWork(work[0].length))
            break
        case "free":
            card.window.setFreeTime(true)
            break
        case "dnd":
            s.dndToggle(true, 60)
            break
        case "through":
            s.letEverythingThrough(true, 15)
            break
        case "call":
            s.callsThrough(true, 60)
            break
        case "notes":
            s.letPhoneThrough()
            break
        default:
            if (id.startsWith("gesture:"))
                s.sayNeed("gesture-done", id)
        }
        card.close()
        // What takes the card's place opens once it is closed.
        if (id === "done")
            card.window.reviewDay("work")
        else if (id === "stopped")
            card.window.askNeed("")
        else if (id === "sounds")
            card.soundsAsked()
    }

    function needKey(say) {
        return say.key || card.need.key || ""
    }

    function end(id) {
        const s = card.sioul
        switch (id) {
        case "hold":
            s.comeBack()
            break
        case "eat":
            card.said(card.meal.eating === true ? s.doneEating() : s.sayNeed("finished", card.needKey(card.needSays("meal").finished)))
            break
        case "sleep":
            card.said(s.sayNeed("up", card.need.key || ""))
            break
        case "free":
            card.window.setFreeTime(false)
            break
        case "work":
        case "done":
            s.usualHours()
            break
        case "dnd":
            s.dndToggle(false, 0)
            break
        case "through":
            if (card.dnd.through)
                s.letEverythingThrough(false, 0)
            else
                s.reachChoose("usual", "")
            break
        case "call":
            s.callsThrough(false, 0)
            break
        }
        card.close()
    }

    // A choice of a line's « ⇕ ».
    function choose(id, key) {
        const s = card.sioul
        if (key === "wake") {
            wakePopup.open()
            return
        }
        const at = key.indexOf(":")
        const value = at < 0 ? "" : key.slice(at + 1)
        if (key.startsWith("eat:")) {
            card.said(s.eatNow(value))
        } else if (key.startsWith("rest:")) {
            card.said(s.sayNeed(value, ""))
        } else if (key.startsWith("work:")) {
            card.said(s.sayWork(value))
        } else if (key === "keep-end") {
            s.keepUsualEnd()
        } else if (key === "again") {
            s.dndChange("again", "{}")
        } else if (id === "dnd") {
            // The backend knows the end of these hours itself (-1).
            s.dndToggle(true, key === "end" ? -1 : card.minutes(key))
        } else if (id === "through") {
            s.letEverythingThrough(true, card.minutes(key))
        } else if (id === "call") {
            s.callsThrough(true, card.minutes(key))
        } else {
            // « Plus tard », « Pas aujourd'hui », « Annuler », « Plus court »: the moment's own.
            const say = (card.need.first || []).find(w => w.action === key)
            if (say !== undefined)
                card.said(s.sayNeed(key, card.needKey(say)))
        }
        card.close()
    }

    // A line drawn, by its name, or null (the documentation's pictures, the tests).
    function lineOf(id): SayRow {
        for (const lines of [firstLines, secondLines, lastLines]) {
            const at = lines.model.indexOf(id)
            if (at >= 0)
                return lines.itemAt(at) as SayRow
        }
        return null
    }

    // The keyboard on the first line.
    function toFirst(reason) {
        for (const lines of [firstLines, secondLines, lastLines]) {
            for (let i = 0; i < lines.count; ++i) {
                const line = lines.itemAt(i) as SayRow
                if (line !== null && line.visible) {
                    line.row.forceActiveFocus(reason)
                    return
                }
            }
        }
    }

    onAboutToShow: {
        card.byKey = false
        card.read()
    }
    onClosed: {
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

    background: PopupGround {
        theme: card.theme
    }

    onOpened: card.toFirst(card.openedByKey ? Qt.TabFocusReason : Qt.PopupFocusReason)
    // Opened with a key: the ring shows where the keyboard is.
    property bool openedByKey: false

    Component {
        id: lineComponent

        SayRow {
            id: line

            required property string modelData

            objectName: "now-" + line.modelData
            theme: card.theme
            tall: card.compact || card.theme.touch
            others: card.sioul.text("now-others")
            line: card.lines[modelData] || null
            onSaid: card.say(line.modelData)
            onEnded: card.end(line.modelData)
            onChose: key => card.choose(line.modelData, key)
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

        // The status line's two keys, which an open pop-up keeps from it.
        Shortcut {
            sequence: card.keyOf("now", "F8")
            enabled: card.visible && sequence !== ""
            onActivated: {
                card.byKey = true
                card.close()
            }
        }
        Shortcut {
            sequence: card.keyOf("too-much", "Pause")
            enabled: card.visible && sequence !== ""
            onActivated: {
                card.close()
                card.sioul.pauseNow()
            }
        }

        ColumnLayout {
            id: column

            width: flick.width
            spacing: 2

            // What you do.
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                Accessible.role: Accessible.Grouping
                Accessible.name: card.sioul.text("now-doing")

                Repeater {
                    id: firstLines

                    model: ["hold", "eat", "sleep", "work", "free", "done", "stopped"].concat(JSON.parse(card.gestureKeys))

                    delegate: lineComponent
                }
            }

            // The thin line between the two, the settings of what reaches you at its end; said on it,
            // only when what you say here holds on this device alone.
            RowLayout {
                visible: !card.held
                Layout.fillWidth: true
                spacing: 6

                Label {
                    objectName: "now-scope"
                    visible: card.now.everywhere === false
                    Layout.maximumWidth: column.width - 60
                    text: card.sioul.text("now-here-only")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 12
                    color: card.theme.muted
                }
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 1
                    color: card.theme.line
                }
                ToolButton {
                    id: settingsButton

                    objectName: "now-settings"
                    icon.name: "settings-configure"
                    icon.color: card.theme.muted
                    display: AbstractButton.IconOnly
                    Accessible.name: card.theme.plain(card.sioul.text("now-settings"))
                    ToolTip.visible: settingsButton.hovered
                    ToolTip.text: card.theme.plain(card.sioul.text("now-settings"))
                    ToolTip.delay: 600
                    onClicked: {
                        card.close()
                        card.window.showParameters("attention")
                    }
                }
            }

            // What comes through.
            ColumnLayout {
                visible: !card.held
                Layout.fillWidth: true
                spacing: 2
                Accessible.role: Accessible.Grouping
                Accessible.name: card.sioul.text("now-passing")

                Repeater {
                    id: secondLines

                    model: ["dnd", "through", "call", "notes"]

                    delegate: lineComponent
                }
            }

            // A phone's sounds: no room for them in its line.
            Rectangle {
                visible: card.compact && !card.held
                Layout.fillWidth: true
                Layout.topMargin: 4
                Layout.bottomMargin: 4
                implicitHeight: 1
                color: card.theme.line
            }
            Repeater {
                id: lastLines

                model: ["sounds"]

                delegate: lineComponent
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
            if (wakeField.clock === "") {
                card.sioul.status = wakeField.refusal() || card.sioul.text("dose-time-wrong")
                return
            }
            card.said(card.sioul.changeNeed(JSON.stringify({ date: "", key: "sleep", action: "wake", to: wakeField.clock })))
            wakePopup.close()
            card.close()
        }

        background: PopupGround {
            theme: card.theme
        }

        contentItem: RowLayout {
            spacing: 8

            ClockField {
                id: wakeField

                objectName: "now-wake-field"
                theme: card.theme
                sioul: card.sioul
                exact: true
                Accessible.name: card.theme.plain(card.wakeMenu)
                onAccepted: wakePopup.keep()
            }
            Button {
                objectName: "now-wake-set"
                text: card.sioul.text("need-wake-set")
                enabled: /[0-9]/.test(wakeField.text)
                onClicked: wakePopup.keep()
            }
        }
    }
}
