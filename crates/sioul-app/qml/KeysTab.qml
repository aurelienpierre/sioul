// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Keys: the key of each of the window's commands (Commands.qml),
// changed by pressing another, taken away, or given back as it was. A key
// that another command has is given only once that is said and accepted; that
// command is then without a key, until this one lets go of it. Only what
// differs from the usual is written (`keys.<id>`, the core's `shortcuts`),
// and travels with the settings.
//
// While a key is waited for, the window's keys rest: the next one pressed is
// read, never done. Escape leaves things as they were.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: tab

    required property var sioul
    required property var theme
    // The window's commands (Commands.qml).
    required property var commands

    // The command whose key is waited for ("" none); why the last one pressed was refused; and
    // the key another command has, asked about: { sequence, holder }.
    property string waiting: ""
    property string refused: ""
    property var asked: null

    // Those whose key changes: the places' digits follow the places' order, and stay.
    readonly property var rows: tab.commands.all.filter(c => c.fixed !== true)

    // A key's change asked of the settings' writer (ParametersPage.qml's `save`).
    signal wanted(string key, string value)

    function wait(id) {
        tab.waiting = id
        tab.refused = ""
        tab.asked = null
    }
    function rest() {
        tab.wait("")
    }
    function give(id, sequence) {
        const command = tab.commands.find(id)
        // Those given it by a change of their own: such a change would win over this one, or over
        // the usual key given back; it goes first. A usual key only leaves, and comes back by itself.
        for (const other of tab.commands.all)
            if (other.id !== id && tab.commands.changed[other.id] === sequence)
                tab.wanted("keys." + other.id, "none")
        tab.wanted("keys." + id, command.usual === sequence ? "" : sequence)
        tab.rest()
    }
    // A key pressed while one is waited for.
    function heard(id, event) {
        if ([Qt.Key_Control, Qt.Key_Shift, Qt.Key_Alt, Qt.Key_Meta, Qt.Key_AltGr].indexOf(event.key) >= 0)
            return
        if (event.key === Qt.Key_Escape) {
            tab.rest()
            return
        }
        const sequence = tab.commands.pressed(event)
        tab.asked = null
        tab.refused = tab.commands.refusal(id, sequence)
        if (tab.refused !== "")
            return
        const holder = tab.commands.holder(sequence)
        if (holder !== "" && holder !== id)
            tab.asked = { sequence: sequence, holder: holder }
        else
            tab.give(id, sequence)
    }

    spacing: 2

    Label {
        Layout.fillWidth: true
        Layout.bottomMargin: 8
        text: tab.sioul.text("keys-about")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: tab.theme.muted
    }

    Repeater {
        model: tab.rows

        delegate: ColumnLayout {
            id: row

            required property var modelData
            readonly property bool waits: tab.waiting === row.modelData.id
            readonly property bool changed: tab.commands.changed[row.modelData.id] !== undefined
            readonly property string said: tab.commands.keyOf(row.modelData.id)
            readonly property string name: tab.sioul.text(row.modelData.words)

            objectName: "keysRow:" + row.modelData.id
            Layout.fillWidth: true
            spacing: 0

            Flow {
                Layout.fillWidth: true
                spacing: 8

                Label {
                    width: Math.min(300, row.width)
                    height: change.height
                    verticalAlignment: Text.AlignVCenter
                    text: row.name
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    color: tab.theme.text
                }
                Label {
                    objectName: "keysKey"
                    width: 150
                    height: change.height
                    verticalAlignment: Text.AlignVCenter
                    text: row.said !== "" ? row.said : tab.sioul.text("keys-none")
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    font.bold: row.changed
                    color: row.said !== "" ? tab.theme.text : tab.theme.muted
                }
                Button {
                    id: change

                    objectName: "keysChange"
                    text: tab.sioul.text(row.waits ? "keys-press" : "keys-change")
                    highlighted: row.waits
                    Accessible.name: [change.text, row.name, row.said].filter(t => t !== "").join(", ")
                    onClicked: row.waits ? tab.rest() : tab.wait(row.modelData.id)
                    // Another place takes the keyboard: nothing is waited for any more.
                    onActiveFocusChanged: {
                        if (!change.activeFocus && row.waits && tab.asked === null)
                            tab.rest()
                    }
                    // Kept from the window's keys and from the button's own, while one is waited for.
                    Keys.onShortcutOverride: event => {
                        if (row.waits)
                            event.accepted = true
                    }
                    Keys.onPressed: event => {
                        if (!row.waits)
                            return
                        event.accepted = true
                        if (!event.isAutoRepeat)
                            tab.heard(row.modelData.id, event)
                    }
                }
                Button {
                    objectName: "keysNone"
                    visible: row.said !== "" && !row.waits
                    flat: true
                    text: tab.sioul.text("keys-take")
                    Accessible.name: [text, row.name].join(", ")
                    onClicked: {
                        change.forceActiveFocus(Qt.TabFocusReason)
                        tab.wanted("keys." + row.modelData.id, "none")
                    }
                }
                Button {
                    objectName: "keysUsual"
                    visible: row.changed && !row.waits
                    flat: true
                    text: tab.theme.plain(tab.sioul.textWith("keys-usual", "key", tab.commands.said(row.modelData.usual)))
                    Accessible.name: [text, row.name].join(", ")
                    onClicked: {
                        change.forceActiveFocus(Qt.TabFocusReason)
                        const usual = row.modelData.usual
                        const holder = tab.commands.holder(usual)
                        // Another command has it now: whether to take it from there is asked first.
                        if (holder !== "" && holder !== row.modelData.id && tab.commands.changed[holder] !== undefined) {
                            tab.wait(row.modelData.id)
                            tab.asked = { sequence: usual, holder: holder }
                            return
                        }
                        tab.wanted("keys." + row.modelData.id, "")
                    }
                }
            }
            // Why the key pressed is not taken, or whose it is.
            Label {
                id: saidWhy

                objectName: "keysSaid"
                visible: row.waits && saidWhy.text !== ""
                Layout.fillWidth: true
                Layout.bottomMargin: 4
                text: !row.waits ? "" : tab.asked !== null
                    ? tab.sioul.textArgs("keys-had", JSON.stringify({ key: tab.commands.said(tab.asked.sequence), command: tab.sioul.text(tab.commands.find(tab.asked.holder).words) }))
                    : tab.refused === "keys-refused-form" ? tab.sioul.text("keys-refused-form")
                    : tab.refused === "keys-refused-kept" ? tab.sioul.text("keys-refused-kept") : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: tab.theme.muted
                onTextChanged: {
                    if (saidWhy.visible && typeof change.Accessible.announce === "function")
                        change.Accessible.announce(saidWhy.text)
                }
            }
            Flow {
                visible: row.waits && tab.asked !== null
                Layout.fillWidth: true
                Layout.bottomMargin: 4
                spacing: 8
                Keys.onEscapePressed: {
                    change.forceActiveFocus(Qt.TabFocusReason)
                    tab.rest()
                }

                Button {
                    objectName: "keysGive"
                    text: tab.sioul.text("keys-give")
                    // The keyboard comes to it once the question is asked, and goes back to the row once answered.
                    onVisibleChanged: {
                        if (visible)
                            forceActiveFocus(Qt.TabFocusReason)
                    }
                    onClicked: {
                        const sequence = tab.asked.sequence
                        change.forceActiveFocus(Qt.TabFocusReason)
                        tab.give(row.modelData.id, sequence)
                    }
                }
                Button {
                    objectName: "keysKeep"
                    text: tab.sioul.text("keys-keep")
                    onClicked: {
                        change.forceActiveFocus(Qt.TabFocusReason)
                        tab.rest()
                    }
                }
            }
        }
    }

    // The keys that stay.
    Label {
        Layout.fillWidth: true
        Layout.topMargin: 8
        text: tab.sioul.text("keys-places")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: tab.theme.muted
    }
}
