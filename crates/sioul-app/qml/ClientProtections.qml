// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What protects the clients' files that a start by trade proposes
// (ClientTemplates.qml; `clients::template::start_from`'s `proposes`), once it
// is written: each with its sentence and the control of the one setting it is,
// nothing set by the start. What is tied to a client kept from agents
// (Settings ▸ AI agents), the clients' files kept on this device (Settings ▸
// Sharing, the part « Clients' files »), the two keeping times (Clients ▸ ⚙):
// each written by the same door as there, and changed there later.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: protections

    required property var sioul
    required property var theme
    // What the start proposes: "keep-tied", "stay-here", "keeping".
    property var proposes: []
    // The templates as last read, and how the two first stand (`clients-templates`).
    property var shown: ({})

    // The templates are to be read again: one of the two first was written.
    signal readAsked
    signal refused(string problem)

    readonly property string tiedKey: "clients.protect.keep_tied"
    readonly property var keepingKeys: ["clients.protect.archive_by_itself", "clients.protect.kept_years"]
    readonly property PendingSettings pendingSettings: PendingSettings {}
    readonly property ShareActs shareActs: ShareActs {
        sioul: protections.sioul
    }
    // Whether the files stay here, as answered and not read again yet; null else.
    property var staysHeld: null
    readonly property bool stays: protections.staysHeld !== null ? protections.staysHeld : protections.shown.stays_here === true
    // « Stay here » unticked: what switching on again does is said, and waits for a word.
    property bool sharesAsks: false
    property var keeping: []
    readonly property Asked keepingAsk: Asked {
        sioul: protections.sioul
        kind: protections.proposes.indexOf("keeping") >= 0 ? "settings-clients" : ""
        direct: () => protections.sioul.settings("clients")
        onArrived: text => {
            protections.keeping = JSON.parse(text).filter(row => protections.keepingKeys.indexOf(row.key) >= 0)
            if (protections.pendingSettings.arrived(protections.keeping, true))
                protections.keepingAsk.again(true)
        }
    }

    onProposesChanged: if (protections.proposes.indexOf("keeping") >= 0) Qt.callLater(() => protections.keepingAsk.again())
    onShownChanged: {
        protections.staysHeld = null
        if (protections.pendingSettings.arrived([{ key: protections.tiedKey, value: protections.shown.tied_kept === true }], true))
            protections.readAsked()
    }

    function stay(stays) {
        protections.shareActs.act("part", { part: "clients", on: !stays }, () => protections.sioul.setSharePart("clients", !stays), problem => {
            if (problem === "")
                protections.staysHeld = stays
            else
                protections.refused(problem)
            protections.readAsked()
        })
    }
    function save(key, value) {
        protections.pendingSettings.asked(key, value)
        const problem = protections.sioul.setSetting(key, JSON.stringify(value))
        if (problem !== "") {
            protections.pendingSettings.forget(key)
            protections.refused(problem)
        }
    }

    Connections {
        target: protections.sioul
        ignoreUnknownSignals: true

        function onSettingWritten(key, problem) {
            if (!protections.pendingSettings.holds(key))
                return
            if (problem !== "")
                protections.refused(problem)
            if (!protections.pendingSettings.heard(key, problem))
                return
            if (key === protections.tiedKey)
                protections.readAsked()
            else
                protections.keepingAsk.again(true)
        }
    }

    objectName: "clientProtections"
    visible: protections.proposes.length > 0
    spacing: 6

    DetailHead {
        theme: protections.theme
        text: protections.sioul.text("clients-proposed")
    }
    WrapCheckBox {
        objectName: "protectTied"
        visible: protections.proposes.indexOf("keep-tied") >= 0
        Layout.fillWidth: true
        text: protections.sioul.text("clients-propose-keep-tied")
        checked: protections.pendingSettings.holds(protections.tiedKey) ? protections.pendingSettings.values[protections.tiedKey] === true : protections.shown.tied_kept === true
        onToggled: protections.save(protections.tiedKey, checked)
    }
    WrapCheckBox {
        readonly property var asked: protections.shareActs.asked("part", "clients")

        objectName: "protectHere"
        visible: protections.proposes.indexOf("stay-here") >= 0
        enabled: asked === null
        Layout.fillWidth: true
        text: protections.sioul.text("clients-propose-stay-here")
        checked: asked !== null ? asked.on === false : protections.stays && !protections.sharesAsks
        onToggled: {
            protections.sharesAsks = !checked
            if (checked && !protections.stays)
                protections.stay(true)
        }
    }
    // Travelling again, said first: whose version stands.
    Label {
        objectName: "protectShareSays"
        visible: protections.sharesAsks
        Layout.fillWidth: true
        text: protections.sioul.text("clients-share-again")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: protections.theme.muted
    }
    Button {
        objectName: "protectShare"
        visible: protections.sharesAsks
        text: protections.sioul.text("share-switch-on")
        onClicked: {
            protections.sharesAsks = false
            protections.stay(false)
        }
    }
    Label {
        objectName: "protectKeeping"
        visible: keepingRows.list.length > 0
        Layout.fillWidth: true
        text: protections.sioul.text("clients-propose-keeping")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: protections.theme.text
    }
    KeptRows {
        id: keepingRows

        keyOf: setting => setting.key
        list: protections.proposes.indexOf("keeping") >= 0 ? protections.keeping : []

        delegate: ColumnLayout {
            id: setting

            required property int rowKey
            readonly property var modelData: keepingRows.entry(setting.rowKey)
            readonly property var choices: setting.modelData.choices || []
            readonly property var value: protections.pendingSettings.holds(setting.modelData.key) ? protections.pendingSettings.values[setting.modelData.key] : setting.modelData.value

            objectName: "protectSetting:" + setting.modelData.key
            Layout.fillWidth: true
            spacing: 2

            Label {
                Layout.fillWidth: true
                text: setting.modelData.label
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: protections.theme.muted
            }
            PlainComboBox {
                objectName: "protectYears"
                Layout.fillWidth: true
                model: setting.choices.map(c => protections.theme.plain(c.label))
                currentIndex: setting.choices.findIndex(c => c.value === setting.value)
                Accessible.name: setting.modelData.label
                onActivated: index => protections.save(setting.modelData.key, setting.choices[index].value)
            }
        }
    }
}
