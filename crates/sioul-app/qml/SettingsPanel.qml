// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The settings of one page, on the right of it: each with what it changes,
// in a sentence. A change is saved at once, into the configuration file, its
// comments kept. Escape or a click outside closes it.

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
    // "porch", "mail", "agenda", "tasks", "notes", "contacts", "time", "general".
    property string view: ""
    // A line under the settings, read each time the panel opens (a function, or null):
    // the Sites page's web engine (`aboutLine`).
    property var about: null
    property string aboutLine: ""
    property var rows: []
    property string problem: ""
    // The rows, gathered by heading, in their order: one frame each (Section.qml).
    readonly property var groups: {
        const groups = []
        for (const row of panel.rows) {
            const last = groups.length > 0 ? groups[groups.length - 1] : null
            if (last !== null && last.group === row.group)
                last.rows.push(row)
            else
                groups.push({ group: row.group, rows: [row] })
        }
        return groups
    }

    // The rows, made off the window's thread (Asked.qml, issue #4): the panel opens at
    // once, its rows when they come, a line saying they are being read meanwhile.
    // `said`: asked after a write this panel waits on: the reading comes even unchanged.
    function reload(said) {
        if (panel.view === "")
            panel.rows = []
        else
            rowsAsked.again(said === true)
    }
    readonly property Asked rowsAsked: Asked {
        sioul: panel.sioul
        kind: "settings-" + panel.view
        direct: () => panel.sioul.settings(panel.view)
        onArrived: text => {
            panel.rows = JSON.parse(text)
            // A value written that this reading does not hold: one more reading, at once (R12-5).
            if (panel.pendingSettings.arrived(panel.rows))
                panel.reload(true)
            if (panel.wanted !== "")
                panel.place()
        }
    }

    // What this panel asked and has not read back yet: its rows show it meanwhile (R10-4).
    readonly property PendingSettings pendingSettings: PendingSettings {}

    // A setting at the top of the panel, its group's title above it (a door by
    // its key, the window's images). The first time the panel opens its rows are
    // not laid out yet: the setting asked for is kept in view while they are,
    // then left to the hand (the first move of the hand ends it at once).
    property string wanted: ""

    function scrollTo(key) {
        panel.wanted = key
        panel.place()
        settled.restart()
    }

    // The setting's own row, or, when it is the first of its heading, its frame with the heading.
    function placeOf(key) {
        const at = panel.groups.findIndex(group => group.rows.some(row => row.key === key))
        const section = at < 0 ? null : shownGroups.itemAt(at)
        if (section === null)
            return null
        if (panel.groups[at].rows[0].key === key)
            return section
        const find = item => {
            if (item.objectName === "setting:" + key)
                return item
            for (let i = 0; i < item.children.length; i++) {
                const found = find(item.children[i])
                if (found)
                    return found
            }
            return null
        }
        return find(section)
    }

    function place() {
        const row = panel.placeOf(panel.wanted)
        const flick = scroll.contentItem as Flickable
        if (row === null || flick === null)
            return
        const top = row.mapToItem(flick.contentItem, 0, 0).y
        flick.contentY = Math.max(0, Math.min(top - 8, flick.contentHeight - flick.height))
    }

    Timer {
        id: settled

        interval: 400
        onTriggered: panel.wanted = ""
    }

    // Placed again at each frame of the layout's work, a row's place moving after
    // the panel's height said it changed; the setting kept a moment once still.
    Timer {
        interval: 40
        repeat: true
        running: panel.wanted !== "" && panel.opened
        onTriggered: panel.place()
    }

    Connections {
        target: scroll.contentItem as Flickable

        function onContentHeightChanged() {
            if (panel.wanted !== "")
                settled.restart()
        }
        function onMovementStarted() {
            panel.wanted = ""
        }
    }

    // An item of the panel (a part's own line) at the top of the panel (the window's images).
    function scrollToItem(item) {
        const flick = scroll.contentItem as Flickable
        if (item === null || flick === null)
            return
        const top = item.mapToItem(flick.contentItem, 0, 0).y
        flick.contentY = Math.max(0, Math.min(top - 8, flick.contentHeight - flick.height))
    }

    // A setting changed by another program or device (an agent, the command line, the
    // sharing: `config_changed`): the rows read again while the panel shows, never under a
    // text being typed (what was typed is kept; the panel shows the change when it opens again).
    Connections {
        target: panel.sioul
        ignoreUnknownSignals: true

        function onConfigChanged(kind) {
            if (!panel.visible)
                return
            const focused = panel.contentItem ? panel.contentItem.Window.activeFocusItem : null
            if (focused && focused.cursorVisible === true)
                return
            panel.reload()
        }

        // A change asked here, written (`change_setting`'s writer): the rows read again, as above,
        // or what went wrong said; another page's key is not this panel's (review 10 R10-14).
        function onSettingWritten(key, problem) {
            if (!panel.pendingSettings.holds(key))
                return
            if (problem !== "")
                panel.problem = problem
            if (!panel.pendingSettings.heard(key, problem) || !panel.visible)
                return
            const focused = panel.contentItem ? panel.contentItem.Window.activeFocusItem : null
            if (focused && focused.cursorVisible === true)
                return
            panel.reload(true)
        }
    }

    // `shown`: the value the row showed: a list's change is set over the files as they are now.
    // Written by the settings' writer, off the window's thread: the row keeps what it shows, and
    // the rows are read again once it is written, or its problem said (`onSettingWritten`).
    function save(key, value, shown) {
        panel.pendingSettings.asked(key, value)
        panel.problem = shown === undefined ? panel.sioul.setSetting(key, JSON.stringify(value)) : panel.sioul.changeSetting(key, JSON.stringify(shown), JSON.stringify(value))
        // Refused at once (unreadable, not allowed here): never written, the files' value shown.
        if (panel.problem !== "")
            panel.pendingSettings.forget(key)
    }

    parent: Overlay.overlay
    x: parent ? parent.width - width : 0
    y: 0
    // Two fifths of the window and a little more, 520 to 760 pixels; all of a phone's (Theme.qml).
    // A panel that holds a table at a glance (Agenda ⚙'s agendas, 26 November 2026) spans the
    // view, a margin left on the page under it; its other settings keep a readable width.
    readonly property bool wide: panel.rows.some(row => row.kind === "agendas")
    width: !parent ? 520 : panel.wide && panel.roomWidth >= 720 ? panel.roomWidth - (panel.roomWidth >= 1100 ? 48 : 0) : panel.theme.sideWidth(panel.roomWidth)
    height: parent ? panel.roomHeight : 600
    padding: panel.theme.gap
    modal: false
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    onAboutToShow: {
        panel.reload()
        panel.aboutLine = typeof panel.about === "function" ? panel.about() : ""
    }
    onOpened: if (panel.wanted !== "") panel.place()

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
            width: scroll.availableWidth
            spacing: 6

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
            // The rows not come yet (`rowsAsked`): said calmly, in their place.
            Label {
                objectName: "settingsReading"
                visible: !panel.rowsAsked.known && panel.view !== ""
                Layout.fillWidth: true
                text: panel.sioul.text("settings-reading")
                wrapMode: Text.Wrap
                color: panel.theme.muted
            }
            Label {
                visible: panel.problem !== ""
                Layout.fillWidth: true
                text: panel.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: panel.theme.warm
            }

            // Each heading's rows in a frame of their own (Section.qml), as Settings shows them.
            KeptRows {
                id: shownGroups

                keyOf: group => group.group
                list: panel.groups

                delegate: Section {
                    id: group

                    required property int rowKey
                    readonly property var modelData: shownGroups.entry(group.rowKey)
                    required property int index
                    // A group with no heading of its own: each row's « ? » stands beside its name,
                    // not alone above the frame (as on the Settings page, ParametersPage.qml).
                    readonly property bool heads: group.title !== "" || group.modelData.rows.some(row => panel.theme.settingSilent(row))

                    // A group with no heading whose rows draw nothing (Mail ⚙'s row that leaves the
                    // lists of the mail you called spam, while there are none): no empty frame.
                    visible: group.title !== "" || rowsShown.count !== 1 || rowsShown.itemAt(0) === null || !(rowsShown.itemAt(0) as SettingRow).blank
                    Layout.fillWidth: true
                    Layout.topMargin: group.index === 0 ? 6 : 12
                    theme: panel.theme
                    title: panel.theme.plain(group.modelData.group)
                    sioul: panel.sioul
                    notes: group.heads ? panel.theme.settingNotes(group.modelData.rows) : []
                    headingOnly: group.modelData.rows.every(row => panel.theme.settingSilent(row))
                    body.spacing: 12

                    KeptRows {
                        id: rowsShown

                        keyOf: setting => setting.key
                        list: group.modelData.rows

                        delegate: SettingRow {
                            required property int rowKey
                            readonly property var modelData: rowsShown.entry(rowKey)

                            objectName: "setting:" + modelData.key
                            explained: group.heads
                            visible: !panel.theme.settingSilent(modelData)
                            Layout.fillWidth: true
                            // Beside a table at a glance, a setting of one value keeps a readable width.
                            Layout.maximumWidth: panel.wide && ["agendas", "tasklists", "conflicts"].indexOf(modelData.kind) < 0 ? panel.theme.readable : -1
                            setting: modelData
                            pending: panel.pendingSettings.values
                            sioul: panel.sioul
                            theme: panel.theme
                            onSave: (key, value, shown) => panel.save(key, value, shown)
                            onGoTo: key => panel.scrollTo(key)
                            onDoorPressed: panel.close()
                            onChangedElsewhere: panel.reload()
                        }
                    }
                }
            }
            // The page's own line under its settings (`about`): the Sites page's web engine.
            Label {
                objectName: "settingsAbout"
                visible: panel.aboutLine !== ""
                Layout.fillWidth: true
                Layout.topMargin: 12
                text: panel.aboutLine
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: panel.theme.muted
            }
        }
    }
}
