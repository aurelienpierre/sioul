// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Problems (docs/issues.md): what does not work and needs fixing,
// on this device and on the others of the sharing. Read only: a line for
// each, the open ones first; pressed, its every field in plain text
// (IssueText.qml). Each leaves by itself once it works again. No count in a
// menu, no badge: it is looked at when something is wrong. Read off the
// window's thread (Asked.qml, "issues").

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: tab

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The device shown, "" for all.
    property string device: ""
    // The settled ones too.
    property bool closed: false
    readonly property var view: {
        try {
            return JSON.parse(asked.text || "{}")
        } catch (e) {
            return {}
        }
    }
    readonly property var lists: tab.view.lists || []
    readonly property var devices: tab.view.devices || []

    // The agents' own page of the settings asked for.
    signal agentsAsked

    function read() {
        asked.args = JSON.stringify({ device: tab.device, closed: tab.closed })
        asked.again()
    }

    spacing: tab.theme.rowGap
    Component.onCompleted: tab.read()

    readonly property Asked asked: Asked {
        id: asked

        sioul: tab.sioul
        kind: "issues"
    }
    // The report without names, made when it is asked for.
    readonly property Asked report: Asked {
        id: report

        property bool wanted: false

        sioul: tab.sioul
        kind: "issues-report"
        onArrived: text => {
            if (!report.wanted)
                return
            report.wanted = false
            tab.card.show(tab.sioul.text("issues-report-title"), tab.sioul.text("issues-report-about"), text)
        }
    }
    readonly property IssueText card: IssueText {
        sioul: tab.sioul
        theme: tab.theme
    }

    readonly property ConnectionsPopup connections: ConnectionsPopup {
        id: connections

        sioul: tab.sioul
        theme: tab.theme
        anchor: connectionsOpen
        below: true
    }

    Label {
        Layout.fillWidth: true
        text: tab.sioul.text("issues-about")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: tab.theme.muted
    }
    // Who else reads it, said where it is read, with the way to change it.
    Flow {
        Layout.fillWidth: true
        visible: asked.known
        spacing: 8

        Label {
            objectName: "issuesAgents"
            width: Math.min(implicitWidth, parent.width)
            height: Math.max(implicitHeight, agentsWhere.height)
            verticalAlignment: Text.AlignVCenter
            text: tab.sioul.text(tab.view.agents === true ? "issues-agents-read" : "issues-agents-read-not")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.muted
        }
        Button {
            id: agentsWhere

            objectName: "issuesAgentsWhere"
            flat: true
            text: tab.sioul.text("issues-agents-where")
            onClicked: tab.agentsAsked()
        }
    }
    Flow {
        Layout.fillWidth: true
        spacing: 8

        PlainComboBox {
            objectName: "issuesDevice"
            visible: tab.devices.length > 1
            width: Math.min(280, parent.width)
            model: [{ id: "", name: tab.sioul.text("issues-device-all") }].concat(tab.devices.map(d => ({ id: d.id, name: tab.theme.plain(d.name) })))
            textRole: "name"
            valueRole: "id"
            currentIndex: Math.max(0, model.findIndex(d => d.id === tab.device))
            Accessible.name: tab.sioul.text("settings-tab-devices")
            onActivated: {
                tab.device = currentValue
                tab.read()
            }
        }
        CheckBox {
            objectName: "issuesClosed"
            text: tab.sioul.text("issues-closed-too")
            checked: tab.closed
            onToggled: {
                tab.closed = checked
                tab.read()
            }
        }
        Button {
            objectName: "issuesReport"
            text: tab.sioul.text("issues-copy-report")
            onClicked: {
                report.wanted = true
                // Made afresh, said even when it did not change.
                report.text = ""
                report.textKey = ""
                report.again(true)
            }
        }
        // What left this device, whether it went through or not.
        Button {
            id: connectionsOpen

            objectName: "issuesConnections"
            text: tab.sioul.text("connections-open")
            onClicked: connections.open()
        }
    }
    Label {
        visible: !asked.known
        Layout.fillWidth: true
        text: tab.sioul.text("settings-reading")
        textFormat: Text.PlainText
        color: tab.theme.muted
    }

    Repeater {
        model: tab.lists

        delegate: ColumnLayout {
            id: list

            required property var modelData

            Layout.fillWidth: true
            Layout.topMargin: 10
            spacing: 2

            Label {
                objectName: "issuesHead"
                Layout.fillWidth: true
                text: list.modelData.head
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.weight: Font.DemiBold
                color: tab.theme.text
                Accessible.role: Accessible.Heading
            }
            Label {
                objectName: "issuesNone"
                visible: list.modelData.issues.length === 0 && list.modelData.unsaid !== true
                Layout.fillWidth: true
                text: tab.sioul.text("issues-none")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: tab.theme.muted
            }
            Repeater {
                model: list.modelData.issues

                delegate: ItemDelegate {
                    id: line

                    required property var modelData

                    objectName: "issueLine"
                    Layout.fillWidth: true
                    Accessible.name: tab.theme.plain(line.modelData.says)
                    Accessible.description: tab.theme.plain(line.modelData.line)
                    onClicked: tab.card.show(tab.sioul.text("settings-tab-issues"), "", line.modelData.text)

                    contentItem: ColumnLayout {
                        spacing: 2

                        Label {
                            Layout.fillWidth: true
                            text: line.modelData.says
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: line.modelData.open ? tab.theme.text : tab.theme.muted
                        }
                        Label {
                            Layout.fillWidth: true
                            text: line.modelData.line
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font.pixelSize: 13
                            color: tab.theme.muted
                        }
                    }
                }
            }
        }
    }
}
