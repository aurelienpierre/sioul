// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Devices ▸ this phone's card ▸ On your computers (« Sur vos ordinateurs »), on a
// phone (docs/android.md, "Messages on your computers"): what this phone's
// notifications send to your computers' Porch, sealed through your sharing.
// The part's switch (off until you turn it on, here and on each computer
// that should show them), what never leaves the phone, then each app seen
// lately: not on your computers, who and when, or the words too. The SMS app
// sends its words unless you say otherwise; every other app sends nothing
// until you choose it. Last, "Ask me here first": what another device
// changes then waits here for Accept or Decline, above the apps, where its
// notification opens (docs/android.md, "Where the list lives"). Nothing here
// touches what reaches you on the phone.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: setup

    required property var sioul
    required property var theme

    // phonemsgs.rs's `setup`: {android, sharing, part: a SettingRow's row, apps: [rows],
    // ask: a row, asked: [{package, name, send, answers, line}]}.
    property var shown: ({ android: false, sharing: false, part: null, apps: [], ask: null, asked: [] })
    property string said: ""

    // Acts whose answer the tab waits for, made off the window's thread (ActsOff.qml).
    readonly property ActsOff actsOff: ActsOff {
        sioul: setup.sioul
    }

    // "setup", "set", "part", "ask", "answer": the choices' file read or written and Android asked off the
    // window's thread (`actOff` "phone-messages"); the tab shown again from the answer.
    function act(verb, args) {
        setup.actsOff.act("phone-messages", { verb: verb, args: args || {} }, () => setup.sioul.phoneMessages(verb, JSON.stringify(args || {})), answer => {
            if (answer && answer.apps !== undefined) {
                setup.shown = answer
                setup.said = answer.said || ""
            }
        })
    }

    visible: setup.shown.android === true
    spacing: 6
    Component.onCompleted: setup.act("setup", {})

    ManualHeading {
        Layout.topMargin: 18
        sioul: setup.sioul
        theme: setup.theme
        text: setup.sioul.text("phonemsgs-setup-title")
        manual: "notifications#other-apps-on-a-phone"
        notes: [
            { text: setup.sioul.text("phonemsgs-setup-help") },
            { text: setup.sioul.text("phonemsgs-setup-never") }
        ]
    }
    Label {
        Layout.fillWidth: true
        text: setup.sioul.text("phonemsgs-setup-short")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.text
    }
    Label {
        visible: setup.shown.sharing !== true
        Layout.fillWidth: true
        text: setup.sioul.text("phonemsgs-setup-no-sharing")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.muted
    }
    SettingRow {
        visible: setup.shown.sharing === true && setup.shown.part !== null
        Layout.fillWidth: true
        Layout.topMargin: 6
        setting: setup.shown.part || { key: "part", kind: "bool", label: "", help: "", value: false, choices: [] }
        sioul: setup.sioul
        theme: setup.theme
        heldUntilWritten: false
        onSave: (key, value) => setup.act("part", { on: value === true })
    }
    Label {
        visible: setup.said !== ""
        Layout.fillWidth: true
        text: setup.said
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.muted
    }

    // What another device asks, answered as it is shown.
    Label {
        visible: asks.count > 0
        Layout.fillWidth: true
        Layout.topMargin: 12
        text: setup.sioul.text("phonemsgs-setup-asked")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.bold: true
        color: setup.theme.text
    }
    Repeater {
        id: asks

        model: setup.shown.asked || []

        delegate: Flow {
            id: ask

            required property var modelData

            objectName: "asked-" + ask.modelData.package
            Layout.fillWidth: true
            spacing: 8

            Label {
                width: ask.width
                text: ask.modelData.line
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: setup.theme.text
            }
            Button {
                text: setup.sioul.text("phonemsgs-setup-accept")
                Accessible.name: text + ", " + ask.modelData.line
                onClicked: setup.act("answer", { asked: ask.modelData, yes: true })
            }
            Button {
                flat: true
                text: setup.sioul.text("phonemsgs-setup-decline")
                Accessible.name: text + ", " + ask.modelData.line
                onClicked: setup.act("answer", { asked: ask.modelData, yes: false })
            }
        }
    }

    ManualHeading {
        Layout.topMargin: 12
        sioul: setup.sioul
        theme: setup.theme
        text: setup.sioul.text("phonemsgs-setup-apps")
        minor: true
        notes: [{ text: setup.sioul.text("phonemsgs-setup-apps-help") }]
    }
    Label {
        visible: setup.shown.apps.length === 0
        Layout.fillWidth: true
        text: setup.sioul.text("phonemsgs-setup-none")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.muted
    }
    KeptRows {
        id: appRows

        keyOf: setting => setting.key
        list: setup.shown.apps

        delegate: SettingRow {
            required property int rowKey
            readonly property var modelData: appRows.entry(rowKey)

            Layout.fillWidth: true
            Layout.topMargin: 4
            setting: modelData
            sioul: setup.sioul
            theme: setup.theme
            heldUntilWritten: false
            onSave: (key, value) => setup.act("set", { key: key, value: value })
        }
    }
    SettingRow {
        visible: !!setup.shown.ask && setup.shown.sharing === true
        Layout.fillWidth: true
        Layout.topMargin: 12
        setting: setup.shown.ask || { key: "ask", kind: "bool", label: "", help: "", value: false, choices: [] }
        sioul: setup.sioul
        theme: setup.theme
        heldUntilWritten: false
        onSave: (key, value) => setup.act("ask", { on: value === true })
    }
}
