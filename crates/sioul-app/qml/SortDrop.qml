// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The sort of a view's head (ViewHead.qml; docs/qt-quick.md, rule 14): one
// drop-down, the sort's icon before the order it says ("Par projet"), a
// little apart from the filters, since it hides nothing. Its list: the
// orders the type stores a date for, as radio buttons, then "Ordre inverse",
// a checkbox. It
// always says its value and never takes the selected look: a sort is not a
// filter.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: sort

    required property var sioul
    required property var theme
    // The orders offered: { id, text }.
    property var options: []
    // The order shown, by id.
    property string chosen: ""
    // Reversed.
    property bool reverse: false
    // "Ordre inverse" offered (a grouped order may not take it).
    property bool offersReverse: true

    signal picked(string id)
    signal reversed(bool on)

    readonly property alias unfolded: list.opened
    readonly property string said: {
        const found = sort.options.find(o => o.id === sort.chosen)
        return found ? String(found.text) : ""
    }

    // How the list shows its rows beside the order, ticked in the same list under a filet
    // ([{id, text, checked}]: Courriels' « Par conversation »), never a button of their own on
    // the head's line; the button keeps saying the order, at its one width.
    property var extras: []
    signal extraToggled(string id, bool on)

    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight

    function fold() {
        list.close()
    }

    function unfold() {
        const at = button.mapToItem(list.parent, 0, button.height)
        list.x = Math.max(list.leftMargin, Math.min(at.x, list.parent.width - list.width - list.rightMargin))
        list.y = at.y + 2
        list.open()
        return list
    }

    // The widest order's words: the box as wide whatever order is chosen, so that the
    // head's line neither folds nor unfolds as the order changes (17 December 2026).
    // FontMetrics measures without being changed: a TextMetrics whose text the binding set
    // made it depend on itself (a binding loop, 17 December 2026).
    FontMetrics {
        id: metrics

        font: button.font
    }
    readonly property real widest: {
        let most = 0
        for (const one of sort.options)
            most = Math.max(most, metrics.advanceWidth(sort.theme.plain(String(one.text))))
        return Math.ceil(most)
    }

    DropDown {
        id: button

        objectName: "sort"
        anchors.fill: parent
        wordsWidth: sort.widest
        theme: sort.theme
        iconName: "view-sort"
        text: sort.theme.plain(sort.said)
        Accessible.name: sort.said
        onClicked: {
            if (list.opened)
                list.close()
            else if (Date.now() - list.closedAt > 300)
                sort.unfold()
        }
    }

    SafePopup {
        id: list

        property real closedAt: 0

        parent: Overlay.overlay
        modal: false
        focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        padding: 8
        width: Math.min(Math.max(lines.implicitWidth + 2 * list.padding, 200), (list.parent ? list.roomWidth : 412) - 2 * list.safeGap)
        onClosed: list.closedAt = Date.now()

        background: Rectangle {
            color: sort.theme.surface
            radius: sort.theme.radius
            border.color: sort.theme.line
        }

        contentItem: ColumnLayout {
            id: lines

            spacing: 2

            Repeater {
                model: sort.options

                // One order at a time: radio buttons, never a menu of buttons (FilterDrop.qml).
                delegate: RadioButton {
                    id: one

                    required property var modelData

                    objectName: "sort:" + one.modelData.id
                    Layout.fillWidth: true
                    checked: sort.chosen === one.modelData.id
                    text: sort.theme.plain(String(one.modelData.text))
                    onClicked: {
                        sort.picked(one.modelData.id)
                        one.checked = Qt.binding(() => sort.chosen === one.modelData.id)
                        list.close()
                    }
                }
            }
            Rectangle {
                visible: sort.extras.length > 0
                Layout.fillWidth: true
                Layout.preferredHeight: 1
                color: sort.theme.line
            }
            Repeater {
                model: sort.extras

                delegate: CheckBox {
                    id: extra

                    required property var modelData

                    objectName: "sort:" + extra.modelData.id
                    Layout.fillWidth: true
                    text: sort.theme.plain(String(extra.modelData.text))
                    checked: extra.modelData.checked === true
                    onToggled: {
                        sort.extraToggled(extra.modelData.id, extra.checked)
                        extra.checked = Qt.binding(() => extra.modelData.checked === true)
                    }
                }
            }
            Rectangle {
                visible: sort.offersReverse
                Layout.fillWidth: true
                Layout.preferredHeight: 1
                color: sort.theme.line
            }
            CheckBox {
                id: reverseBox

                objectName: "sort:reverse"
                visible: sort.offersReverse
                Layout.fillWidth: true
                text: sort.sioul.text("view-sort-reverse")
                checked: sort.reverse
                onToggled: {
                    sort.reversed(reverseBox.checked)
                    reverseBox.checked = Qt.binding(() => sort.reverse)
                }
            }
        }
    }
}
