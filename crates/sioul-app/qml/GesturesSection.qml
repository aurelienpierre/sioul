// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The gestures of the day, in Settings ▸ Hours under the meals, the naps and
// the night (NeedsSection.qml; docs/health.md, "A gesture of the day"): what
// the body needs each day, tied to a meal, to waking or to the evening. Each:
// its name, its moment, its weekdays, its one quiet notice. No length and no
// count: nothing is kept about it.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: gestures

    required property var sioul
    required property var theme
    // {list: [{id, name, moment, before, days, notice, lacks}], moments: [{key, text}]} (`health::gestures_page`).
    property var shown: ({ list: [], moments: [] })

    // One change of one gesture; read again once it is written (`gesturesSaved`).
    function save(change) {
        gestures.sioul.saveGesture(JSON.stringify(change))
    }

    spacing: 8

    Label {
        Layout.fillWidth: true
        text: gestures.sioul.text("gestures-title")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.weight: Font.DemiBold
        color: gestures.theme.text
        Accessible.role: Accessible.Heading
    }
    Label {
        Layout.fillWidth: true
        text: gestures.sioul.text("gestures-help")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 13
        color: gestures.theme.muted
    }
    Repeater {
        // By its place, so that a change of one leaves the others' fields, and the keyboard, where they are.
        model: gestures.shown.list.length

        delegate: Panel {
            id: editor

            required property int index
            readonly property var one: gestures.shown.list[editor.index] || ({ id: "", name: "", moment: "", before: 90, days: [], notice: true, lacks: "" })
            readonly property var moments: gestures.shown.moments
            readonly property int place: editor.moments.findIndex(moment => moment.key === editor.one.moment)

            function change(edit) {
                gestures.save(Object.assign({ id: editor.one.id }, edit))
            }

            Layout.fillWidth: true
            theme: gestures.theme

            ColumnLayout {
                anchors.fill: parent
                spacing: 6

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    TextField {
                        objectName: "gestureName"
                        Layout.fillWidth: true
                        text: editor.one.name
                        placeholderText: gestures.theme.plain(gestures.sioul.text("gesture-name-hint"))
                        Accessible.name: gestures.sioul.text("gesture-name-hint")
                        onEditingFinished: {
                            const name = text.trim()
                            if (name === "")
                                text = Qt.binding(() => editor.one.name)
                            else if (name !== editor.one.name)
                                editor.change({ name: name })
                        }
                    }
                    ToolButton {
                        id: remove

                        objectName: "gestureRemove"
                        icon.name: "user-trash"
                        icon.color: gestures.theme.text
                        Accessible.name: gestures.sioul.text("needs-remove")
                        ToolTip.visible: remove.hovered
                        ToolTip.text: gestures.sioul.text("needs-remove")
                        ToolTip.delay: 400
                        onClicked: editor.change({ remove: true })
                    }
                }
                PlainComboBox {
                    objectName: "gestureMoment"
                    Layout.fillWidth: true
                    model: editor.moments.map(moment => gestures.theme.plain(moment.text))
                    // A meal no longer kept: none chosen, said under it.
                    currentIndex: editor.place
                    Accessible.name: gestures.sioul.text("gesture-moment")
                    onActivated: index => editor.change({ moment: editor.moments[index].key })
                }
                Label {
                    objectName: "gestureLacks"
                    visible: editor.one.lacks !== ""
                    Layout.fillWidth: true
                    text: editor.one.lacks
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: gestures.theme.muted
                }
                RowLayout {
                    visible: editor.one.moment !== "waking"
                    Layout.fillWidth: true
                    spacing: 6

                    Label {
                        Layout.fillWidth: true
                        Layout.maximumWidth: implicitWidth
                        text: gestures.sioul.text(editor.one.moment === "evening" ? "gesture-before" : "gesture-before-fallback")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: gestures.theme.muted
                    }
                    SpinBox {
                        objectName: "gestureBefore"
                        from: 0
                        to: 360
                        stepSize: 5
                        editable: true
                        value: editor.one.before
                        Accessible.name: gestures.sioul.text(editor.one.moment === "evening" ? "gesture-before" : "gesture-before-fallback")
                        onValueModified: editor.change({ before: value })
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 4

                    Repeater {
                        model: 7

                        // Its weekdays, Monday first.
                        delegate: Button {
                            id: day

                            required property int index

                            objectName: "gestureDay" + day.index
                            implicitWidth: implicitContentWidth + leftPadding + rightPadding
                            checkable: true
                            checked: editor.one.days[day.index] === true
                            flat: !checked
                            text: gestures.sioul.text("weekday-" + (day.index + 1)).slice(0, 3)
                            Accessible.name: gestures.sioul.text("weekday-" + (day.index + 1))
                            onToggled: {
                                const days = editor.one.days.slice()
                                days[day.index] = checked
                                editor.change({ days: days })
                            }
                        }
                    }
                    WrapCheckBox {
                        objectName: "gestureNotice"
                        width: Math.min(implicitWidth, parent.width)
                        text: gestures.sioul.text("gesture-notice")
                        checked: editor.one.notice
                        onToggled: editor.change({ notice: checked })
                    }
                }
            }
        }
    }
    Button {
        objectName: "gestureAdd"
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        flat: true
        icon.name: "list-add"
        icon.color: gestures.theme.text
        text: gestures.sioul.text("gestures-add")
        onClicked: gestures.save({ name: gestures.sioul.text("gesture-new") })
    }
}
