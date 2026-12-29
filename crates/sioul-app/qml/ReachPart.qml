// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What reaches you now, the part « Ce qui vous joint » of the card
// « Maintenant » (NowCard.qml; until the redesign of « now » of 15 December
// 2026, a card of its own behind the bell, ReachCard.qml; part 5 of "What
// reaches you"). In order:
// 1. what comes at once (`reaches::now_card`'s second sentence; the first,
//    what the time is for, is the status line's own button: never repeated
//    here, Settings ▸ What reaches you keeps it);
// 2. the three states side by side, Reachable, As usual, Do not disturb:
//    choosing Reachable or Do not disturb shows its lengths, in rows that
//    wrap; As usual applies at once; why it holds, and on each of your
//    devices, folded;
// 3. Let everything through, a quarter of an hour or until stopped, on every
//    device (it left the Porch's head: the redesign's choice 19);
// 4. what the phone holds, by app, with Let them through now, then its
//    held conversations by their titles, each with Let it through now and
//    Let them through then (part 6; the titles never leave the phone); on a
//    computer, Let what your phone holds through, without saying what;
// 5. Fetch mail every minute (Real time);
// 6. the call screening, under its own heading, while a phone of yours
//    screens calls: its rule in a sentence, Expecting a call (1 h) or Screen
//    calls again, and, on the phone, its settings. Its on/off switch stays in
//    Settings ▸ Devices ▸ this phone's card: one tap in a card opened often never turns spam
//    protection off.
// Every control is named for screen readers; nothing is drawn past the
// screen's edge at 412 points, in either language.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: part

    required property var sioul
    required property var theme
    // The window's moment and its `dnd` part (everywhere.rs's `moment`).
    property var moment: ({})
    readonly property var dnd: part.moment && part.moment.dnd ? part.moment.dnd : ({ on: false, line: "", why_line: "", details: [], end_time: "", state: "usual", reachable: null, paused: false })
    // "reachable", "usual" or "dnd".
    readonly property bool reachable: part.dnd.state === "reachable" && part.dnd.on !== true && part.dnd.reachable !== null && part.dnd.reachable !== undefined
    readonly property string reachState: part.dnd.on === true ? "dnd" : part.reachable ? "reachable" : "usual"
    // The state and its end, in a sentence.
    readonly property string stateLine: part.dnd.on === true ? part.dnd.line : part.reachable ? part.dnd.reachable.line : part.sioul.text("reach-usual")
    // What `reaches::now_card` said when the card opened ({now, held, realtime, screening, calls, talks}).
    property var view: ({ now: [], held: "", realtime: false, screening: "", calls: { shown: false, through: false, line: "" } })
    // The state whose lengths are shown: "reachable", "dnd", or none.
    property string choosing: ""
    readonly property bool android: Qt.platform.os === "android"
    readonly property bool paused: part.dnd.paused === true
    // "Let everything through", while it lasts: its end and its line.
    readonly property var through: part.dnd.through !== undefined ? part.dnd.through : null

    // Asked to open the call screening's settings (the card closes first).
    signal screeningSettings

    // Read again: when the card opens, and when the moment changes while it is open.
    function read() {
        try {
            part.view = JSON.parse(part.sioul.reachCard())
        } catch (e) {
            part.view = { now: [], held: "", realtime: false, screening: "", calls: { shown: false, through: false, line: "" } }
        }
    }

    function usual() {
        part.choosing = ""
        if (part.dnd.on === true)
            part.sioul.dndToggle(false, 0)
        else if (part.reachState === "reachable")
            part.sioul.reachChoose("usual", "")
    }

    // A length chosen: the state pressed for it.
    function chooseLength(kind, length) {
        if (kind === "reachable")
            part.sioul.reachChoose("reachable", length)
        else
            part.sioul.dndToggle(true, parseInt(length))
        part.choosing = ""
    }

    // The lengths offered for a state ({key, label, name}), as the bar's menu offers them.
    function lengths(kind) {
        const out = []
        if (kind === "reachable") {
            const capped = part.dnd.reach_capped || []
            const minutes = ["30", "60", "120"]
            for (let i = 0; i < minutes.length; ++i)
                out.push({ key: minutes[i], label: part.sioul.text("reach-len-" + minutes[i]), name: capped[i] === true ? part.sioul.textWith("reach-for-" + minutes[i] + "-latest", "time", part.dnd.reach_tonight_time || "") : part.sioul.text("reach-for-" + minutes[i]) })
            if ((part.dnd.reach_hours || 0) > 0)
                out.push({ key: "hours", label: part.sioul.textWith("reach-len-until", "time", part.dnd.reach_hours_time || ""), name: part.sioul.textWith("reach-until-time", "time", part.dnd.reach_hours_time || "") })
            if ((part.dnd.reach_tonight || 0) > 0) {
                const night = part.dnd.reach_at_night === true
                out.push({ key: "tonight", label: part.sioul.text(night ? "reach-len-waking" : "reach-len-tonight"), name: part.sioul.textWith(night ? "reach-until-waking" : "reach-until-tonight", "time", part.dnd.reach_tonight_time || "") })
                if (!night)
                    out.push({ key: "off", label: part.sioul.text("reach-len-off"), name: part.sioul.textWith("reach-until-off", "time", part.dnd.reach_tonight_time || "") })
            }
        } else {
            for (const m of ["30", "60", "120"])
                out.push({ key: m, label: part.sioul.text("reach-len-" + m), name: part.sioul.text("dnd-switch") + ", " + part.sioul.text("dnd-for-" + m) })
            if ((part.dnd.end_time || "") !== "")
                out.push({ key: "-1", label: part.sioul.textWith("reach-len-until", "time", part.dnd.end_time), name: part.sioul.text("dnd-switch") + ", " + part.sioul.textWith("dnd-until-time", "time", part.dnd.end_time) })
            out.push({ key: "0", label: part.sioul.text("reach-len-off"), name: part.sioul.text("dnd-switch") + ", " + part.sioul.text("dnd-until-off") })
        }
        return out
    }

    spacing: 8

    // 1. What comes at once; what the time is for is the status line's button, never said again.
    Repeater {
        objectName: "reach-now"
        model: (part.view.now || []).slice(1)

        delegate: CopyText {
            required property string modelData

            sioul: part.sioul
            theme: part.theme
            activeFocusOnTab: false
            copyButton: false
            Layout.fillWidth: true
            text: modelData
            wrapMode: TextEdit.Wrap
            color: part.theme.muted
        }
    }

    // 2. The three states, side by side.
    RowLayout {
        Layout.fillWidth: true
        spacing: 6

        Repeater {
            model: [
                { id: "reachable", label: "reach-state-reachable", help: "reach-state-reachable-help" },
                { id: "usual", label: "reach-usual", help: "reach-state-usual-help" },
                { id: "dnd", label: "dnd-switch", help: "reach-state-dnd-help" },
            ]

            delegate: Button {
                id: stateButton

                required property var modelData
                readonly property bool current: part.reachState === stateButton.modelData.id

                objectName: "state-" + stateButton.modelData.id
                Layout.fillWidth: true
                // Three equal parts, whatever their words.
                Layout.preferredWidth: 1
                Layout.minimumWidth: 0
                // Reachable is never offered during a pause.
                enabled: !(stateButton.modelData.id === "reachable" && part.paused)
                checkable: false
                highlighted: stateButton.current
                Accessible.name: part.theme.plain(part.sioul.text(stateButton.modelData.label))
                // The state now said with its end; the others, what they do.
                Accessible.description: part.theme.plain(stateButton.current ? part.stateLine : part.sioul.text(stateButton.modelData.help))
                ToolTip.visible: hovered
                ToolTip.text: part.theme.plain(stateButton.enabled ? part.sioul.text(stateButton.modelData.help) : part.sioul.text("reach-not-in-pause"))
                ToolTip.delay: 600
                contentItem: Label {
                    text: part.sioul.text(stateButton.modelData.label)
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    font.weight: stateButton.current ? Font.DemiBold : Font.Normal
                    color: stateButton.current ? part.theme.accent : stateButton.enabled ? part.theme.text : part.theme.muted
                }
                background: Rectangle {
                    radius: part.theme.radius
                    color: stateButton.down ? part.theme.pressed : stateButton.current ? Qt.rgba(part.theme.accent.r, part.theme.accent.g, part.theme.accent.b, part.theme.dark ? 0.24 : 0.16) : part.choosing === stateButton.modelData.id ? part.theme.hover : part.theme.button
                    border.width: stateButton.visualFocus ? 2 : part.choosing === stateButton.modelData.id ? 1 : 0
                    border.color: stateButton.visualFocus ? part.theme.focus : part.theme.accent
                }
                onClicked: {
                    if (stateButton.modelData.id === "usual")
                        part.usual()
                    else
                        part.choosing = part.choosing === stateButton.modelData.id ? "" : stateButton.modelData.id
                }
            }
        }
    }
    // Its lengths, once Reachable or Do not disturb is chosen: rows that wrap.
    Label {
        visible: part.choosing !== ""
        Layout.fillWidth: true
        text: part.sioul.text("reach-lengths")
        wrapMode: Text.Wrap
        font.pixelSize: 12
        color: part.theme.muted
    }
    Flow {
        id: lengthsFlow

        visible: part.choosing !== ""
        Layout.fillWidth: true
        spacing: 6

        Repeater {
            model: part.choosing !== "" ? part.lengths(part.choosing) : []

            delegate: Button {
                id: lengthButton

                required property var modelData

                objectName: "length-" + part.choosing + "-" + lengthButton.modelData.key
                leftPadding: 10
                rightPadding: 10
                topPadding: 4
                bottomPadding: 4
                text: part.theme.plain(lengthButton.modelData.label)
                Accessible.name: part.theme.plain(lengthButton.modelData.name)
                ToolTip.visible: hovered
                ToolTip.text: part.theme.plain(lengthButton.modelData.name)
                ToolTip.delay: 600
                // Never wider than the part.
                width: Math.min(implicitWidth, lengthsFlow.width)
                onClicked: part.chooseLength(part.choosing, lengthButton.modelData.key)
            }
        }
    }
    // Do not disturb: why it holds, where, and this device's own system.
    CopyText {
        sioul: part.sioul
        theme: part.theme
        activeFocusOnTab: false
        copyButton: false
        visible: part.dnd.on === true && (part.dnd.why_line || "") !== ""
        Layout.fillWidth: true
        text: part.dnd.why_line || ""
        wrapMode: TextEdit.Wrap
        font.pixelSize: 12
        color: part.theme.muted
    }
    Button {
        objectName: "dnd-again"
        visible: part.dnd.on === true && part.dnd.here_off === true
        Layout.fillWidth: true
        flat: true
        text: part.theme.plain(part.sioul.text("dnd-again"))
        Accessible.name: part.theme.plain(part.sioul.text("dnd-again"))
        onClicked: part.sioul.dndChange("again", "{}")
    }
    // On each of your devices (the bar says the state and its end alone, the redesign's choice 2):
    // how the sharing spread it, then each device's own words, folded.
    Fold {
        objectName: "reach-devices"
        visible: part.dnd.on === true && ((part.dnd.line || "") !== "" || (part.dnd.details || []).length > 0)
        Layout.fillWidth: true
        theme: part.theme
        title: part.sioul.text("now-devices")

        ColumnLayout {
            spacing: 2

            Repeater {
                model: [part.dnd.line || ""].concat(part.dnd.details || []).filter(l => l !== "")

                delegate: CopyText {
                    required property string modelData

                    sioul: part.sioul
                    theme: part.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: modelData
                    wrapMode: TextEdit.Wrap
                    font.pixelSize: 12
                    color: part.theme.muted
                }
            }
        }
    }

    // 3. Let everything through (docs/do-not-disturb.md): a quarter of an hour, or until you stop
    // it; while on, what lets through until when, and Stop. On every device: a bank's
    // confirmation app held on the phone comes at once. Never during « C'est trop ».
    Flow {
        id: throughRow

        objectName: "reach-through"
        visible: !part.paused
        Layout.fillWidth: true
        spacing: 6

        Label {
            visible: part.through !== null
            width: Math.min(implicitWidth, throughRow.width)
            text: visible ? part.through.line : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: part.theme.text
        }
        Button {
            objectName: "through-stop"
            visible: part.through !== null
            flat: true
            width: Math.min(implicitWidth, throughRow.width)
            // The short word beside the line that says what passes; its name says it whole.
            text: part.sioul.text("through-stop-short")
            Accessible.name: part.theme.plain(part.sioul.text("through-stop-short") + ", " + part.sioul.text("through-stop"))
            onClicked: part.sioul.letEverythingThrough(false, 0)
        }
        Button {
            objectName: "through-quarter"
            visible: part.through === null
            flat: true
            width: Math.min(implicitWidth, throughRow.width)
            text: part.sioul.text("through-quarter")
            Accessible.name: part.theme.plain(part.sioul.text("through-quarter"))
            Accessible.description: part.theme.plain(part.sioul.text("through-help"))
            ToolTip.visible: hovered
            ToolTip.text: part.theme.plain(part.sioul.text("through-help"))
            ToolTip.delay: 400
            onClicked: part.sioul.letEverythingThrough(true, 15)
        }
        Button {
            objectName: "through-open"
            visible: part.through === null
            flat: true
            width: Math.min(implicitWidth, throughRow.width)
            text: part.sioul.text("through-open")
            Accessible.name: part.theme.plain(part.sioul.text("through-open"))
            Accessible.description: part.theme.plain(part.sioul.text("through-help"))
            ToolTip.visible: hovered
            ToolTip.text: part.theme.plain(part.sioul.text("through-help"))
            ToolTip.delay: 400
            onClicked: part.sioul.letEverythingThrough(true, 0)
        }
    }

    // 4. What the phone holds.
    CopyText {
        sioul: part.sioul
        theme: part.theme
        activeFocusOnTab: false
        copyButton: false
        visible: part.android && (part.view.held || "") !== ""
        Layout.fillWidth: true
        Layout.topMargin: 4
        text: part.view.held || ""
        wrapMode: TextEdit.Wrap
        color: part.theme.text
    }
    Button {
        objectName: "let-through"
        visible: !part.paused && (part.android ? (part.view.held || "") !== "" : true)
        Layout.fillWidth: true
        flat: true
        text: part.theme.plain(part.sioul.text(part.android ? "reach-card-let-now" : "reach-let-through"))
        Accessible.name: part.theme.plain(part.sioul.text(part.android ? "reach-card-let-now" : "reach-let-through"))
        contentItem: Label {
            text: part.theme.plain(part.sioul.text(part.android ? "reach-card-let-now" : "reach-let-through"))
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: part.theme.accent
        }
        onClicked: {
            part.sioul.letPhoneThrough()
            part.read()
        }
    }

    // The held conversations by their titles, on the phone alone (part 6): each let through now, or
    // at this time from now on (the person's own row when a card or a number knows them, else the
    // conversation's). Their titles never leave the phone.
    Label {
        visible: (part.view.talks || []).length > 0
        Layout.fillWidth: true
        Layout.topMargin: 4
        text: part.sioul.text("reach-card-held-title")
        font.weight: Font.DemiBold
        wrapMode: Text.Wrap
        color: part.theme.text
        Accessible.role: Accessible.Heading
    }
    Repeater {
        model: part.view.talks || []

        delegate: ColumnLayout {
            id: talk

            required property var modelData
            required property int index

            Layout.fillWidth: true
            spacing: 2

            CopyText {
                sioul: part.sioul
                theme: part.theme
                activeFocusOnTab: false
                copyButton: false
                Layout.fillWidth: true
                text: talk.modelData.title + (talk.modelData.app !== "" && talk.modelData.app !== talk.modelData.title ? " · " + talk.modelData.app : "")
                wrapMode: TextEdit.Wrap
                color: part.theme.text
            }
            Flow {
                id: talkFlow

                Layout.fillWidth: true
                spacing: 6

                Button {
                    objectName: "talk-now-" + talk.index
                    width: Math.min(implicitWidth, talkFlow.width)
                    flat: true
                    text: part.theme.plain(part.sioul.text("reach-card-let-it-now"))
                    Accessible.name: part.theme.plain(part.sioul.text("reach-card-let-it-now")) + ", " + part.theme.plain(talk.modelData.title)
                    onClicked: {
                        part.sioul.reachTalk("now", talk.modelData.key)
                        part.read()
                    }
                }
                Button {
                    objectName: "talk-then-" + talk.index
                    width: Math.min(implicitWidth, talkFlow.width)
                    flat: true
                    text: part.theme.plain(part.sioul.text("reach-card-let-then"))
                    Accessible.name: part.theme.plain(part.sioul.text("reach-card-let-then")) + ", " + part.theme.plain(talk.modelData.title)
                    onClicked: {
                        part.sioul.reachTalk("then", talk.modelData.key)
                        part.read()
                    }
                }
            }
        }
    }

    // 5. Mail every minute.
    Switch {
        id: everyMinute

        objectName: "mail-every-minute"
        Layout.fillWidth: true
        text: part.sioul.text("reach-card-mail")
        checked: part.sioul.realtime
        Accessible.name: part.theme.plain(part.sioul.text("reach-card-mail"))
        Accessible.description: part.theme.plain(part.sioul.text("ui-realtime-help"))
        ToolTip.visible: hovered
        ToolTip.text: part.theme.plain(part.sioul.text("ui-realtime-help"))
        ToolTip.delay: 600
        contentItem: Label {
            leftPadding: everyMinute.indicator.width + everyMinute.spacing
            text: everyMinute.text
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            verticalAlignment: Text.AlignVCenter
            color: part.theme.text
        }
        onToggled: {
            part.sioul.setRealtimeMode(everyMinute.checked)
            everyMinute.checked = Qt.binding(() => part.sioul.realtime)
        }
    }

    // 6. The call screening, apart.
    ColumnLayout {
        visible: part.view.calls !== undefined && part.view.calls.shown === true
        Layout.fillWidth: true
        Layout.topMargin: 4
        spacing: 4

        Label {
            Layout.fillWidth: true
            text: part.sioul.text("screening-title")
            font.weight: Font.DemiBold
            wrapMode: Text.Wrap
            color: part.theme.text
            Accessible.role: Accessible.Heading
        }
        CopyText {
            sioul: part.sioul
            theme: part.theme
            activeFocusOnTab: false
            copyButton: false
            Layout.fillWidth: true
            text: part.view.screening || ""
            wrapMode: TextEdit.Wrap
            color: part.theme.muted
        }
        CopyText {
            sioul: part.sioul
            theme: part.theme
            activeFocusOnTab: false
            copyButton: false
            visible: part.view.calls !== undefined && part.view.calls.through === true
            Layout.fillWidth: true
            text: part.view.calls !== undefined ? (part.view.calls.line || "") : ""
            wrapMode: TextEdit.Wrap
            color: part.theme.accent
        }
        Flow {
            id: screeningFlow

            Layout.fillWidth: true
            spacing: 6

            Button {
                objectName: "expecting"
                readonly property bool through: part.view.calls !== undefined && part.view.calls.through === true

                width: Math.min(implicitWidth, screeningFlow.width)
                flat: true
                text: part.theme.plain(part.sioul.text(through ? "calls-note-again" : "calls-note-hour"))
                Accessible.name: part.theme.plain(part.sioul.text(through ? "calls-note-again" : "calls-note-hour"))
                Accessible.description: through ? "" : part.theme.plain(part.sioul.text("calls-switch-tip-off"))
                onClicked: {
                    part.sioul.callsThrough(!through, through ? 0 : 60)
                    part.read()
                }
            }
            Button {
                objectName: "screening-settings"
                visible: part.android
                width: Math.min(implicitWidth, screeningFlow.width)
                flat: true
                text: part.theme.plain(part.sioul.text("reach-card-screening-settings"))
                Accessible.name: part.theme.plain(part.sioul.text("reach-card-screening-settings"))
                onClicked: part.screeningSettings()
            }
        }
    }
}
