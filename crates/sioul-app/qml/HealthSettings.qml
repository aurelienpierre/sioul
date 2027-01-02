// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Health page's settings (its ⚙), set once or rarely, made the first
// time they open: where the pharmacy and renewal errands go, how often a
// dose not marked is reminded again (every medicine's, unless it says its
// own), the pause to move, the limit on chats. The usual meals, naps and night are Settings ▸
// Hours' alone, since every page reads the time now. The medicines and the prescriptions are the page's content,
// changed there (MedicinesSection.qml), as is a day that differs, that day
// only. On the right of the window, all of a phone's; Escape or a click
// outside closes it.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafePopup {
    id: panel

    // A sheet: edge to edge within the safe area, as it was within the window.
    safeGap: 0

    required property var sioul
    required property var theme
    // As the backend gives it (`health::settings_view`).
    property var shown: ({ movement: { enabled: true, minutes: 45 }, chats: { enabled: false, minutes: 60, locked_minutes: 30 }, errands_list: "", lists: [], sleep_noted: true })
    // A watch's reading came once, as the page's own view says it (its `watch` line, made off the
    // window's thread): the watch's section shows. Never a readings file read here.
    property bool readingsAny: false

    // Something changed that the page shows: it reads its days again.
    signal changed

    function reload() {
        panel.shown = JSON.parse(panel.sioul.healthSettings())
    }

    // A setting changed.
    function saved() {
        panel.reload()
        panel.changed()
    }

    function setting(key, value) {
        const problem = panel.sioul.setHealth(key, String(value))
        if (problem !== "")
            panel.sioul.status = problem
        panel.saved()
    }

    // The panel's end brought into view: the pause to move and the limit on
    // chats (the window's pictures).
    function showEnd() {
        const flick = scroll.contentItem as Flickable
        if (flick)
            flick.contentY = Math.max(0, column.implicitHeight - flick.height)
    }

    parent: Overlay.overlay
    x: parent ? parent.width - width : 0
    y: 0
    // As every page's settings: two fifths of the window and a little more, 520 to 760 pixels; all of a phone's (Theme.qml).
    width: !parent ? 560 : panel.theme.sideWidth(panel.roomWidth)
    height: parent ? panel.roomHeight : 600
    padding: panel.theme.gap
    modal: true
    dim: false
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    onAboutToShow: panel.reload()

    background: Rectangle {
        color: panel.theme.surface
        border.color: panel.theme.line

        Rectangle {
            width: 1
            height: parent.height
            color: panel.theme.line
        }
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            id: column

            width: scroll.availableWidth
            spacing: 8

            RowLayout {
                Layout.fillWidth: true

                Label {
                    Layout.fillWidth: true
                    text: panel.sioul.text("ui-settings")
                    font.pixelSize: 18
                    color: panel.theme.text
                }
                CardClose {
                    sioul: panel.sioul
                    theme: panel.theme
                    onClicked: panel.close()
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: panel.sioul.text("health-local-short")
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: panel.theme.muted
                }
                ManualButton {
                    sioul: panel.sioul
                    theme: panel.theme
                    notes: [{ text: panel.sioul.text("health-local") }]
                }
            }

            // Where the pharmacy and the renewals go: a list your phone has.
            RowLayout {
                visible: panel.shown.lists.length > 0
                Layout.fillWidth: true
                spacing: 8

                Label {
                    text: panel.sioul.text("health-errands-list")
                    color: panel.theme.muted
                }
                PlainComboBox {
                    readonly property var lists: panel.shown.lists

                    Layout.fillWidth: true
                    model: lists.map(l => panel.theme.plain(l.name))
                    // Where each is kept, its icon beside it: this device only, or a server.
                    whereKept: lists.map(l => l.kept || null)
                    currentIndex: Math.max(0, lists.findIndex(l => l.id === panel.shown.errands_list))
                    onActivated: index => panel.setting("errands_list", lists[index].id)
                }
            }

            // A dose reminded and not marked: reminded again every 15 or 30 minutes, or never.
            // Every medicine's, unless its own form says otherwise. Shown once Sioul says it.
            RowLayout {
                visible: panel.shown.repeat !== undefined
                Layout.fillWidth: true
                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: panel.sioul.text("dose-repeat-default")
                    wrapMode: Text.Wrap
                    color: panel.theme.muted
                }
                PlainComboBox {
                    readonly property var every: [15, 30, 0]

                    objectName: "healthRepeat"
                    model: [panel.sioul.textWith("dose-repeat-minutes", "minutes", "15"), panel.sioul.textWith("dose-repeat-minutes", "minutes", "30"), panel.sioul.text("dose-repeat-never")]
                    currentIndex: Math.max(0, every.indexOf(panel.shown.repeat))
                    Accessible.name: panel.sioul.text("dose-repeat-default")
                    onActivated: index => panel.setting("repeat", every[index])
                }
            }

            // A pause to move, while focusing.
            Section {
                Layout.fillWidth: true
                Layout.topMargin: 12
                theme: panel.theme
                title: panel.sioul.text("health-moving")

                // The minutes under the sentence when the screen is narrow (a phone).
                Flow {
                    id: movingRow

                    Layout.fillWidth: true
                    spacing: 8

                    // A sentence longer than the row wraps in it, rather than run past the screen.
                    WrapCheckBox {
                        width: Math.min(implicitWidth, movingRow.width)
                        text: panel.sioul.text("health-moving-every")
                        checked: panel.shown.movement.enabled
                        onToggled: panel.setting("movement.enabled", checked)
                    }
                    SpinBox {
                        id: movingMinutes

                        from: 10
                        to: 240
                        stepSize: 5
                        editable: true
                        value: panel.shown.movement.minutes
                        enabled: panel.shown.movement.enabled
                        Accessible.name: panel.sioul.text("health-moving-every")
                        onValueModified: panel.setting("movement.minutes", value)
                    }
                    Label {
                        height: movingMinutes.height
                        verticalAlignment: Text.AlignVCenter
                        text: panel.sioul.text("health-minutes")
                        color: panel.theme.muted
                    }
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 4

                    Label {
                        Layout.fillWidth: true
                        text: panel.sioul.text("health-moving-help-short")
                        wrapMode: Text.Wrap
                        font.pixelSize: 13
                        color: panel.theme.muted
                    }
                    ManualButton {
                        sioul: panel.sioul
                        theme: panel.theme
                        notes: [{ text: panel.sioul.text("health-moving-help") }]
                    }
                }
            }

            // Chats, a limit a day.
            Section {
                Layout.fillWidth: true
                Layout.topMargin: 12
                theme: panel.theme
                title: panel.sioul.text("health-chats")

                WrapCheckBox {
                    Layout.fillWidth: true
                    text: panel.sioul.text("health-chats-limit")
                    checked: panel.shown.chats.enabled
                    onToggled: panel.setting("chats.enabled", checked)
                }
                GridLayout {
                    enabled: panel.shown.chats.enabled
                    columns: 3
                    columnSpacing: 8
                    rowSpacing: 4

                    Label {
                        text: panel.sioul.text("health-chats-after")
                        color: panel.theme.muted
                    }
                    SpinBox {
                        from: 5
                        to: 600
                        stepSize: 5
                        editable: true
                        value: panel.shown.chats.minutes || 60
                        onValueModified: panel.setting("chats.minutes", value)
                    }
                    Label {
                        text: panel.sioul.text("health-minutes-a-day")
                        color: panel.theme.muted
                    }
                    Label {
                        text: panel.sioul.text("health-chats-for")
                        color: panel.theme.muted
                    }
                    SpinBox {
                        from: 5
                        to: 600
                        stepSize: 5
                        editable: true
                        value: panel.shown.chats.locked_minutes || 30
                        onValueModified: panel.setting("chats.locked_minutes", value)
                    }
                    Label {
                        text: panel.sioul.text("health-minutes")
                        color: panel.theme.muted
                    }
                }
                Label {
                    Layout.fillWidth: true
                    text: panel.sioul.text("health-chats-help")
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: panel.theme.muted
                }
            }

            // The record of sleep: the nights and naps said, noted (`[sleep] noted`, on as shipped).
            // Written off the window's thread; the box shows what was chosen at once.
            Section {
                Layout.fillWidth: true
                Layout.topMargin: 12
                theme: panel.theme
                title: panel.sioul.text("sleep-noted-title")

                WrapCheckBox {
                    objectName: "healthSleepNotedSwitch"
                    Layout.fillWidth: true
                    text: panel.sioul.text("sleep-noted-switch")
                    checked: panel.shown.sleep_noted !== false
                    onToggled: {
                        const problem = panel.sioul.setHealth("sleep.noted", String(checked))
                        if (problem !== "")
                            panel.sioul.status = problem
                        panel.shown = Object.assign({}, panel.shown, { sleep_noted: checked })
                    }
                }
            }

            // The names of medicines by their boxes' codes (`[medicines] renew`): the official
            // list's source, its day, and whether a newer one is fetched once a month.
            Section {
                visible: panel.shown.medicine_list !== undefined
                Layout.fillWidth: true
                Layout.topMargin: 12
                theme: panel.theme
                title: panel.sioul.text("medicine-list-title")

                WrapCheckBox {
                    objectName: "healthMedicineListSwitch"
                    Layout.fillWidth: true
                    text: panel.sioul.text("medicine-list-renew")
                    checked: panel.shown.medicine_list !== undefined && panel.shown.medicine_list.renew === true
                    onToggled: {
                        const problem = panel.sioul.setHealth("medicines.renew", String(checked))
                        if (problem !== "")
                            panel.sioul.status = problem
                        panel.shown = Object.assign({}, panel.shown, { medicine_list: Object.assign({}, panel.shown.medicine_list, { renew: checked }) })
                    }
                }
                Label {
                    objectName: "healthMedicineListDay"
                    Layout.fillWidth: true
                    text: panel.shown.medicine_list !== undefined ? panel.shown.medicine_list.words || "" : ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: panel.theme.muted
                }
            }

            // Your watch (preset J.4 « Votre montre allège la journée »), once a reading came: its one
            // choice, « Le dire seulement »; its switch is its row on the Rules page.
            Section {
                visible: panel.readingsAny
                Layout.fillWidth: true
                Layout.topMargin: 12
                theme: panel.theme
                title: panel.sioul.text("readings-title")

                WrapCheckBox {
                    objectName: "healthReadingSayOnly"
                    Layout.fillWidth: true
                    text: panel.sioul.text("readings-say-only")
                    checked: panel.shown.reading_say_only === true
                    onToggled: {
                        const problem = panel.sioul.setHealth("readings.say_only", String(checked))
                        if (problem !== "")
                            panel.sioul.status = problem
                        panel.shown = Object.assign({}, panel.shown, { reading_say_only: checked })
                    }
                }
            }

            Item {
                Layout.preferredHeight: panel.theme.gap
            }
        }
    }
}
