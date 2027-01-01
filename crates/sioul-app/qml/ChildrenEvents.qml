// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Agenda ⚙ ▸ Children's events (several agendas, part 3): where your stand-in
// of each kind of a child's event goes, the months between two, and the
// follow-up tasks. Shown once an agenda is a child's (`agenda::setup`'s
// `children`), each change saved at once.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: block

    required property var sioul
    required property var theme
    property var view: ({ children: { kinds: [], yours: [], follow_ups: true, any: false } })
    property string problem: ""
    // Something to show: an agenda is a child's.
    readonly property bool any: block.view.children.any === true

    function read() {
        asked.again()
    }
    readonly property Asked asked: Asked {
        sioul: block.sioul
        kind: "agendas-setup"
        direct: () => block.sioul.agendasSetup() || "{}"
        onArrived: text => {
            const read = JSON.parse(text || "{}")
            if (read.children)
                block.view = read
        }
    }

    objectName: "childrenEvents"
    visible: block.any
    spacing: 4
    Component.onCompleted: block.read()

    Connections {
        target: block.sioul

        // An agenda made a child's, or no longer, here or on another device.
        function onAgendasChanged() {
            block.read()
        }
    }

    Label {
        text: block.sioul.text("children-events")
        font.bold: true
        color: block.theme.text
    }
    Label {
        text: block.sioul.text("children-stand-ins")
        color: block.theme.text
    }
    KeptRows {
        id: kindRows

        keyOf: kind => kind.id
        list: block.view.children.kinds

        delegate: RowLayout {
            id: kind

            required property int rowKey
            readonly property var modelData: kindRows.entry(kind.rowKey)
            readonly property var choices: [""].concat(block.view.children.yours.map(a => a.id))

            Layout.fillWidth: true
            spacing: 8

            Label {
                Layout.preferredWidth: 110
                text: kind.modelData.label
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: block.theme.text
            }
            PlainComboBox {
                objectName: "childrenStandIn"
                Layout.fillWidth: true
                model: [block.sioul.text("children-stand-in-usual")].concat(block.view.children.yours.map(a => block.theme.plain(a.name)))
                currentIndex: Math.max(0, kind.choices.indexOf(kind.modelData.stand_in))
                Accessible.name: block.sioul.text("children-stand-ins") + " · " + kind.modelData.label
                onActivated: index => {
                    block.problem = block.sioul.setStandInAgenda(kind.modelData.id, kind.choices[index])
                    block.read()
                }
            }
            SpinBox {
                visible: kind.modelData.usual_months > 0 || kind.modelData.months > 0
                from: 0
                to: 60
                value: kind.modelData.months
                Accessible.name: block.sioul.text("children-months") + " · " + kind.modelData.label
                onValueModified: {
                    block.problem = block.sioul.setRhythm(kind.modelData.id, value === kind.modelData.usual_months ? -1 : value)
                    block.read()
                }
            }
        }
    }
    CheckBox {
        objectName: "childrenFollowUps"
        Layout.fillWidth: true
        text: block.sioul.text("children-follow-ups")
        checked: block.view.children.follow_ups === true
        onToggled: {
            block.problem = block.sioul.setFollowUps(checked)
            block.read()
        }
    }
    Label {
        visible: block.problem !== ""
        Layout.fillWidth: true
        text: block.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: block.theme.warm
    }
}
