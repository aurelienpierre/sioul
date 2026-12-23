// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « N de plus » (tasks-availability §6.2; invariant 2: no count without a
// way in): the count of a day's whole-day things and dates asked that its
// band does not show is a square button (it chooses what is shown) that
// opens what it counts. A pop-up under it on a computer, a sheet across the
// window on a phone (LinePopup.qml). Each row has its mark (a date asked's
// diamond, filled within seven days), its words, a task's tick, and opens
// its card (`chosen`). One component for the Day's and the Week's bands
// (WeekPlanning.qml) and a phone's head line (DayHead.qml).
//
// Keys, none a letter (BÉPO): Tab reaches it, Enter or Space opens it,
// Escape closes it.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Button {
    id: more

    // Sioul's backend: its words, and a task ticked.
    required property var sioul
    required property var theme
    // The agenda's timeline, whose words a date asked takes (`datedWords`).
    required property var planning
    // The things the band does not show, as `days` gives them: each {item, when, …}.
    property var chips: []
    // It chooses what is shown: square (Theme.qml, "Actions round, filters square").
    readonly property bool chooses: true
    readonly property alias list: list

    // A row pressed: its card.
    signal chosen(var chip)

    objectName: "moreChips"
    visible: more.chips.length > 0
    flat: true
    padding: 2
    font.pixelSize: 11
    text: more.sioul.textArgs("agenda-chips-more", JSON.stringify({ n: more.chips.length }))
    Accessible.name: more.text
    onClicked: list.open()
    Keys.onReturnPressed: list.open()
    Keys.onEnterPressed: list.open()

    function wordsOf(chip) {
        const item = chip.item
        if (item.kind !== "dated")
            return item.title
        const hour = item.time && item.time.type === "at" ? chip.when || "" : ""
        return more.planning ? more.planning.datedWords({ title: item.title, when: hour, line: item.line || "" }) : item.title
    }

    // A date asked of a task: its task, to tick there.
    function taskOf(chip) {
        return chip.item.kind === "dated" && chip.item.owner ? chip.item.owner : ""
    }

    LinePopup {
        id: list

        objectName: "moreChipsList"
        theme: more.theme
        anchor: more
        below: true

        Repeater {
            model: more.chips

            delegate: ItemDelegate {
                id: row

                required property var modelData
                required property int index
                readonly property string task: more.taskOf(row.modelData)

                objectName: "moreChip:" + row.index
                Layout.fillWidth: true
                Accessible.name: more.wordsOf(row.modelData)
                onClicked: {
                    list.close()
                    more.chosen(row.modelData)
                }
                contentItem: RowLayout {
                    spacing: 8

                    // A task's tick: done, without opening its card.
                    AbstractButton {
                        id: tick

                        objectName: "moreChipTick:" + row.index
                        visible: row.task !== ""
                        Layout.preferredWidth: 24
                        Layout.preferredHeight: 24
                        Accessible.role: Accessible.CheckBox
                        Accessible.name: more.sioul.textWith("day-row-tick", "title", row.modelData.item.title)
                        onClicked: more.sioul.setTaskStatus(row.task, "completed")
                        contentItem: Item {
                            Rectangle {
                                anchors.centerIn: parent
                                width: 14
                                height: 14
                                radius: 7
                                color: "transparent"
                                border.color: tick.activeFocus ? more.theme.accent : more.theme.edge
                                border.width: tick.activeFocus ? 2 : 1
                            }
                        }
                        background: Item {}
                    }
                    Rectangle {
                        objectName: "moreChipDiamond"
                        visible: row.modelData.item.kind === "dated"
                        Layout.preferredWidth: 7
                        Layout.preferredHeight: 7
                        Layout.alignment: Qt.AlignVCenter
                        rotation: 45
                        color: row.modelData.item.tone !== "quiet" ? more.theme.text : "transparent"
                        border.color: more.theme.text
                        border.width: 1
                    }
                    Label {
                        Layout.fillWidth: true
                        text: more.wordsOf(row.modelData)
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: more.theme.text
                    }
                }
            }
        }
    }
}
