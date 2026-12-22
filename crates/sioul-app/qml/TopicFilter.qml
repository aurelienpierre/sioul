// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Mail's filter by topic (docs/topics.md, "Where topics show"), beside the
// filter by area: a drop-down (DropDown.qml) saying which topics show (its name,
// « Catégorie », until one is ticked) that unfolds the topics as boxes ticked
// together: a message in any one ticked shows (topics never exclude each other,
// the owner's rule of 22 December 2026); none ticked, every message. A topic is a
// way to look at the one mailbox, never a place: nothing moves.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: filter

    required property var sioul
    required property var theme
    // The topics shown, by id; none for all.
    property var chosen: []
    // The topics (`topics::view`), read again each time the list unfolds.
    property var topics: []

    // The topics now ticked, by id, in the list's order; none for every message.
    signal picked(var topics)

    // The ticked ones that are still topics, in the list's order.
    readonly property var chosenTopics: filter.topics.filter(t => (filter.chosen || []).indexOf(t.id) >= 0)
    // What the button says: its name at rest, the names ticked, or its name and how many.
    readonly property string said: {
        const names = filter.chosenTopics.map(t => String(t.name))
        if (names.length === 0)
            return filter.sioul.text("view-filter-category")
        const joined = names.join(" · ")
        return joined.length > 28 && names.length > 1 ? filter.sioul.textArgs("view-filter-counted", JSON.stringify({ name: filter.sioul.text("view-filter-category"), n: names.length })) : joined
    }

    // One topic ticked or not.
    function toggle(id, on) {
        const now = (filter.chosen || []).filter(x => x !== id)
        if (on)
            now.push(id)
        filter.picked(filter.topics.map(t => t.id).filter(x => now.indexOf(x) >= 0))
    }

    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight
    Component.onCompleted: filter.topics = JSON.parse(filter.sioul.topics() || "[]")

    // A topic renamed or removed, here or on another device: its name on the button follows.
    Connections {
        target: filter.sioul

        function onTopicsChanged() {
            filter.topics = JSON.parse(filter.sioul.topics() || "[]")
        }
    }

    function unfold() {
        filter.topics = JSON.parse(filter.sioul.topics() || "[]")
        const at = button.mapToItem(list.parent, 0, button.height)
        list.x = Math.max(list.leftMargin, Math.min(at.x, list.parent.width - list.width - list.rightMargin))
        list.y = at.y + 2
        list.open()
    }

    // A value chosen in a list: the window's one drop-down (DropDown.qml), the field's box and ⇕.
    DropDown {
        id: button

        objectName: "topicFilter"
        anchors.fill: parent
        theme: filter.theme
        // At rest its name, « Catégorie », with the filters' one icon (FilterIcons.js); set, the
        // category chosen in the selected look (the views' one head, 22 December 2026: « Tous les
        // thèmes » made Courriels' head fold in a 1600-point window).
        iconName: "tag"
        chosen: filter.chosenTopics.length > 0
        // Your own words: plain text all the same.
        text: filter.theme.plain(filter.said)
        Accessible.name: filter.chosenTopics.length > 0 ? filter.sioul.textWith("topic-filter-name", "topic", filter.chosenTopics.map(t => String(t.name)).join(", ")) : filter.sioul.text("topic-filter-all")
        onClicked: {
            if (list.opened)
                list.close()
            else if (Date.now() - list.closedAt > 300)
                filter.unfold()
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
        width: Math.min(Math.max(choices.implicitWidth + 2 * list.padding, 200), (list.parent ? list.roomWidth : 412) - 2 * list.safeGap)
        onClosed: list.closedAt = Date.now()

        background: Rectangle {
            color: filter.theme.surface
            radius: filter.theme.radius
            border.color: filter.theme.line
        }

        contentItem: ColumnLayout {
            id: choices

            spacing: 2

            // Each topic a box, ticked together; its icon and colour as every list shows
            // the topic (docs/looks.md). The list stays open while you tick.
            Repeater {
                model: filter.topics

                delegate: CheckBox {
                    id: one

                    required property var modelData

                    objectName: "topicFilter:" + one.modelData.id
                    Layout.fillWidth: true
                    checked: (filter.chosen || []).indexOf(one.modelData.id) >= 0
                    Accessible.name: one.modelData.name
                    contentItem: Item {
                        // Past the box, as a box's own words sit.
                        readonly property real before: one.indicator ? one.indicator.width + one.spacing : 0

                        implicitWidth: before + topicChip.implicitWidth
                        implicitHeight: topicChip.implicitHeight

                        TagChip {
                            id: topicChip

                            x: parent.before
                            anchors.verticalCenter: parent.verticalCenter
                            theme: filter.theme
                            kind: "topic"
                            key: one.modelData.id
                            name: one.modelData.name
                            framed: false
                            pixelSize: 14
                        }
                    }
                    onToggled: {
                        filter.toggle(one.modelData.id, one.checked)
                        one.checked = Qt.binding(() => (filter.chosen || []).indexOf(one.modelData.id) >= 0)
                    }
                }
            }
            // Every message again: an action that clears the ticks, shown while some are ticked.
            Button {
                objectName: "topicFilter:all"
                visible: filter.chosenTopics.length > 0
                Layout.fillWidth: true
                flat: true
                text: filter.sioul.text("topic-filter-all")
                onClicked: {
                    filter.picked([])
                    list.close()
                }
            }
        }
    }
}
