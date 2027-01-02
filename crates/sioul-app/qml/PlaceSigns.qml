// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a device recognises the person's own places by, on their page under their addresses
// (docs/tasks.md, "Where a task can be done"): each place with its Wi-Fi networks, the one this
// device is on added in one press, each taken off by its own; on a phone, its position too, and
// Android's question when the location is not allowed. Each press is an act of the page
// (`asked`), made off the window's thread (`here::act`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: signs

    required property var sioul
    required property var theme
    // here::signs: {places: [{id, name, networks, point}], phone, allowed}.
    required property var shown

    signal asked(string act, string place, string network)

    spacing: 4

    component Said: Label {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: signs.theme.muted
    }

    Said {
        objectName: "placeSignsWhy"
        text: signs.sioul.text("place-signs-why")
    }
    Said {
        objectName: "placeAllowWhy"
        visible: signs.shown.allowed !== true
        text: signs.sioul.text("place-allow-why")
    }
    Flow {
        visible: signs.shown.allowed !== true
        Layout.fillWidth: true
        spacing: 6

        Button {
            objectName: "placeAllow"
            text: signs.sioul.text("place-allow")
            onClicked: signs.asked("place-allow", "", "")
        }
        Button {
            objectName: "placeAllowPage"
            flat: true
            text: signs.sioul.text("place-allow-page")
            onClicked: signs.asked("place-allow-page", "", "")
        }
    }
    Repeater {
        model: signs.shown.places

        delegate: ColumnLayout {
            id: one

            required property var modelData

            Layout.fillWidth: true
            spacing: 2

            Label {
                objectName: "placeSignName:" + one.modelData.id
                Layout.fillWidth: true
                text: one.modelData.name
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: signs.theme.text
            }
            Repeater {
                model: one.modelData.networks

                delegate: Button {
                    id: network

                    required property string modelData

                    objectName: "placeNetwork"
                    Layout.fillWidth: true
                    Layout.maximumWidth: implicitWidth
                    flat: true
                    icon.name: "edit-delete-remove"
                    icon.color: signs.theme.muted
                    text: signs.theme.plain(network.modelData)
                    Accessible.name: signs.sioul.textWith("place-network-remove", "network", network.modelData)
                    onClicked: signs.asked("place-network-off", one.modelData.id, network.modelData)
                }
            }
            Button {
                objectName: "placePointOff:" + one.modelData.id
                visible: one.modelData.point === true
                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                flat: true
                icon.name: "edit-delete-remove"
                icon.color: signs.theme.muted
                text: signs.sioul.text("place-point")
                Accessible.name: signs.sioul.text("place-point-remove")
                onClicked: signs.asked("place-point-off", one.modelData.id, "")
            }
            Flow {
                Layout.fillWidth: true
                spacing: 6

                Button {
                    objectName: "placeNetworkAdd:" + one.modelData.id
                    flat: true
                    icon.name: "list-add"
                    icon.color: signs.theme.text
                    text: signs.sioul.text("place-network-add")
                    onClicked: signs.asked("place-network", one.modelData.id, "")
                }
                Button {
                    objectName: "placePointAdd:" + one.modelData.id
                    visible: signs.shown.phone === true && one.modelData.point !== true
                    flat: true
                    icon.name: "mark-location"
                    icon.color: signs.theme.text
                    text: signs.sioul.text("place-point-add")
                    onClicked: signs.asked("place-point", one.modelData.id, "")
                }
            }
        }
    }
}
