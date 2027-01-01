// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Devices ▸ this phone's card ▸ Calls (docs/android.md, "Calls"): what Sioul does
// with calls, what it never does, what always rings; then this phone: Sioul
// as Android's "Caller ID & spam app" (Android 10 and later, asked in
// Android's own dialog), reading the contacts, reading the call history (the
// calls missed, those of yours that did not reach them); the call screening, apart from
// do-not-disturb (its switch, its hours, what becomes of each kind of number
// nobody knows: calls.rs's `screening_rows`); where a declined call goes (the
// operator's voicemail, read with the codes the phone app dials), and what
// Sioul leaves to Android (texts, its own blocked numbers). When the people
// you know ring is What reaches you's (By person ▸ Calls; Exceptions ▸ Always through).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: setup

    required property var sioul
    required property var theme
    // In this phone's card in Settings ▸ Devices: the role, the contacts and the call history are its
    // checklist's (AllowList.qml), and who may call when its section Calls: not said here again.
    property bool inCard: false

    // calls.rs's `setup`: {android, state: {api, available, held, contacts, history, table, emergency_at}, moment,
    // screening: {title, intro, rows, line, hears, expecting}}; `line`, null unless this phone has its
    // own calls line, which then decides alone: `rows` are its switches, `line` its two rows.
    property var shown: ({ android: false, state: null, moment: {}, screening: {} })
    readonly property var phone: setup.shown.state || ({})
    readonly property var screening: setup.shown.screening || ({})
    readonly property bool held: setup.phone.held === true
    readonly property bool available: setup.phone.available === true
    readonly property bool tooOld: (setup.phone.api || 0) > 0 && setup.phone.api < 29

    function reload() {
        setup.shown = JSON.parse(setup.sioul.callsSetup() || "null") || setup.shown
    }

    function act(verb, args) {
        const answer = JSON.parse(setup.sioul.callsSetupChange(verb, JSON.stringify(args || {})) || "null")
        if (answer)
            setup.shown = answer
    }

    spacing: 6
    Component.onCompleted: setup.reload()
    onVisibleChanged: if (visible) setup.reload()

    // Back from Android's question or its settings: what it allows, read again.
    Connections {
        target: Qt.application

        function onStateChanged() {
            if (Application.state === Qt.ApplicationActive && setup.visible)
                setup.reload()
        }
    }

    component Heading: ManualHeading {
        Layout.topMargin: 18
        sioul: setup.sioul
        theme: setup.theme
    }
    component Said: Label {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.text
    }
    component Note: Label {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 13
        color: setup.theme.muted
    }

    // ---------------------------------------------------------------- what Sioul does
    Heading {
        text: setup.sioul.text("calls-setup-what-title")
        manual: "calls#setting-it-up"
        notes: [
            { text: setup.sioul.text("calls-setup-what") },
            { text: setup.sioul.text("calls-setup-never") }
        ]
    }
    Said {
        text: setup.sioul.text("calls-setup-short")
    }
    Heading {
        text: setup.sioul.text("calls-setup-always-title")
        notes: [
            { text: setup.sioul.text("calls-setup-always") },
            { text: setup.sioul.text("calls-setup-emergency-doubt") },
            { text: setup.sioul.text("calls-setup-dnd") }
        ]
    }

    // Left out of Settings ▸ Devices' card (`inCard`): its checklist and its section Calls say it.
    ColumnLayout {
        visible: !setup.inCard
        Layout.fillWidth: true
        spacing: 6

        // ---------------------------------------------------------------- this phone
        Heading {
            text: setup.sioul.text("calls-setup-here")
            notes: [
                !setup.held && setup.available ? { text: setup.sioul.text("calls-setup-ask-help") } : null,
                !setup.held && setup.available ? { text: setup.sioul.text("calls-setup-replaces") } : null,
                setup.held ? { text: setup.sioul.text("calls-setup-android-block") } : null,
                setup.held ? { text: setup.sioul.text("calls-setup-change-help") } : null
            ]
        }
        Said {
            text: setup.sioul.text(setup.held ? "calls-setup-on" : setup.tooOld ? "calls-setup-too-old" : !setup.available ? "calls-setup-unavailable" : "calls-setup-off")
        }
        Note {
            visible: setup.held && setup.phone.table !== true
            text: setup.sioul.text("calls-setup-no-table")
        }
        Button {
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            visible: !setup.held && setup.available
            text: setup.sioul.text("calls-setup-ask")
            icon.name: "call-start"
            icon.color: setup.theme.text
            onClicked: setup.act("ask-role", {})
        }
        // Without reading the contacts, Android does not ask Sioul about their calls.
        Said {
            visible: setup.held && setup.phone.contacts !== true
            text: setup.sioul.text("calls-setup-contacts-off")
        }
        Button {
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            visible: setup.held && setup.phone.contacts !== true
            text: setup.sioul.text("calls-setup-contacts-allow")
            onClicked: setup.act("allow-contacts", {})
        }
        // The call history, read once allowed: the calls you missed, those of yours that did
        // not reach them, and their tasks (Porch ⚙ ▸ Calls), with or without the screening.
        Said {
            visible: setup.shown.android === true && setup.phone.history !== true
            text: setup.sioul.text("calls-setup-history-off")
        }
        Button {
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            visible: setup.shown.android === true && setup.phone.history !== true
            text: setup.sioul.text("calls-setup-history-allow")
            onClicked: setup.act("ask-history", {})
        }
        Button {
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            visible: setup.held || (!setup.available && !setup.tooOld)
            flat: true
            text: setup.sioul.text("calls-setup-change")
            onClicked: setup.act("open-roles", {})
        }
    }

    // ---------------------------------------------------------------- the call screening, apart
    Heading {
        text: setup.screening.title || ""
        notes: [
            { text: setup.screening.intro || "" },
            { text: setup.screening.expecting || "" },
            { text: setup.screening.hears || "" }
        ]
    }
    // Once this phone has its own calls line, every setting below is that line's (its switches in
    // the screening's rows' place, then its two rows): said in one line, first.
    Note {
        objectName: "screening-line-said"
        visible: setup.screening.line !== null && setup.screening.line !== undefined
        Layout.topMargin: 6
        text: setup.screening.line ? setup.screening.line.said || "" : ""
    }
    KeptRows {
        id: settingRows

        keyOf: setting => setting.key
        list: setup.screening.rows || []

        delegate: SettingRow {
            required property int rowKey
            readonly property var modelData: settingRows.entry(rowKey)

            objectName: "screening-row-" + modelData.key
            Layout.fillWidth: true
            Layout.topMargin: 6
            setting: modelData
            sioul: setup.sioul
            theme: setup.theme
            heldUntilWritten: false
            onSave: (key, value) => setup.act("set", { key: key, value: value })
        }
    }
    // Once this phone has its own calls line, numbers not in your contacts and hidden numbers are
    // that line's rows (calls.rs's `line_rows`): set here moment by moment, the same setting as
    // its table under Calls.
    KeptRows {
        id: lineRows

        keyOf: line => line.row
        list: setup.screening.line ? setup.screening.line.rows || [] : []

        delegate: ColumnLayout {
            id: lineRow

            required property int rowKey
            readonly property var modelData: lineRows.entry(lineRow.rowKey)

            objectName: "screening-line-" + lineRow.modelData.row
            Layout.fillWidth: true
            Layout.topMargin: 6
            spacing: 4

            ManualHeading {
                sioul: setup.sioul
                theme: setup.theme
                text: lineRow.modelData.label
                minor: true
                notes: [{ text: lineRow.modelData.help || "" }]
            }
            GridLayout {
                Layout.fillWidth: true
                columns: setup.width < 520 ? 1 : 2
                columnSpacing: 12
                rowSpacing: 4

                KeptRows {
                    id: cellRows

                    keyOf: cell => cell.when
                    list: lineRow.modelData.cells || []

                    delegate: RowLayout {
                        id: moment

                        required property int rowKey
                        readonly property var modelData: cellRows.entry(moment.rowKey)

                        Layout.fillWidth: true
                        spacing: 6

                        Label {
                            Layout.preferredWidth: 150
                            text: moment.modelData.label
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: setup.theme.text
                        }
                        PlainComboBox {
                            objectName: "screening-cell-" + lineRow.modelData.row + "-" + moment.modelData.when
                            Layout.fillWidth: true
                            id: momentBox

                            readonly property var choices: moment.modelData.choices || []

                            model: momentBox.choices.map(c => setup.theme.plain(c.label))
                            currentIndex: momentBox.choices.findIndex(c => c.value === moment.modelData.value)
                            Accessible.name: lineRow.modelData.label + ", " + moment.modelData.label
                            onActivated: index => setup.act("cell", { row: lineRow.modelData.row, when: moment.modelData.when, value: momentBox.choices[index].value })
                        }
                    }
                }
            }
        }
    }

    // Left out of Settings ▸ Devices' card (`inCard`): its checklist and its section Calls say it.
    ColumnLayout {
        visible: !setup.inCard
        Layout.fillWidth: true
        spacing: 6

        // ---------------------------------------------------------------- who may call when
        Heading {
            text: setup.sioul.text("calls-setup-when-title")
            notes: [{ text: setup.sioul.text("calls-setup-when") }]
        }
        // Each phone's table in Settings ▸ Devices, and the Always through people.
        Flow {
            Layout.fillWidth: true
            spacing: 6

            Button {
                width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
                flat: true
                text: setup.sioul.text("calls-setup-when-open")
                onClicked: setup.sioul.reminderOpened("settings:devices.calls", "", "")
            }
            Button {
                width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
                flat: true
                text: setup.sioul.text("calls-setup-people-open")
                onClicked: setup.sioul.reminderOpened("settings:attention.circles", "", "")
            }
        }
    }

    // ---------------------------------------------------------------- where a declined call goes
    Heading {
        text: setup.sioul.text("calls-setup-voicemail-title")
        notes: [
            { text: setup.sioul.text("calls-setup-voicemail") },
            { text: setup.sioul.text("calls-setup-greeting") },
            { text: setup.sioul.text("calls-setup-free") }
        ]
    }
    Flow {
        Layout.fillWidth: true
        spacing: 6

        Repeater {
            model: ["*#67#", "*#61#"]

            delegate: Button {
                id: code

                required property string modelData

                width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
                text: setup.theme.plain(setup.sioul.textWith("calls-setup-dial", "code", code.modelData))
                onClicked: setup.act("dial", { number: code.modelData })
            }
        }
    }
    // Where the operator is named: Settings ▸ Words ▸ Voicemail by mail (docs/words.md).
    Button {
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        flat: true
        text: setup.sioul.text("calls-setup-voicemail-words")
        onClicked: setup.sioul.reminderOpened("settings:words.voicemail.operators", "", "")
    }

    // ---------------------------------------------------------------- texts, and Android's own list
    Heading {
        text: setup.sioul.text("calls-setup-texts-title")
        notes: [
            { text: setup.sioul.text("calls-setup-texts") },
            { text: setup.sioul.text("calls-setup-try") }
        ]
    }
    Button {
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        flat: true
        text: setup.sioul.text("calls-open-blocked")
        onClicked: setup.act("open-blocked", {})
    }
}
