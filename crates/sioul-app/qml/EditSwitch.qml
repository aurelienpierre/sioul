// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The switch between reading a card and editing it in place, the same card
// (a task's, an appointment's: docs/qt-quick.md, "Reading and editing a card
// in place"). One button in the card's head, where Edit was: its words stay
// "Edit", and it shows selected while the card is edited, as Select does on
// the Tasks page. A toggle's words never change with its state, so that a
// screen reader hears one button, pressed or not; its description says which
// way the card is shown and the keys, and a switch made otherwise than by a
// press (Ctrl+Enter, Escape, a phone's Back) is said aloud.
//
// A press switches; so does Ctrl+Enter, while the keyboard is in the card or
// in nothing that types: a field of the page keeps its own Ctrl+Enter (a
// reply's Send), and so does a phone's draft over the card (`covered`). No
// letter: the keys that come with Sioul sit where they do on every layout.
// The card does the switch (`switched`), saving what was typed first, and
// keeps its notes where they show (CardNotes.qml, `keepPlace`); Escape and a
// phone's Back leave editing through the card host (CardHost.qml, `stepBack`).
// On a card whose kind edits in its own form (`inPlace` false: a meal's, a
// date asked's, a meeting with others), it is that card's plain Edit, which
// opens the form (`formAsked`): one button in the head either way.
//
//     EditSwitch {
//         sioul: card.sioul
//         theme: card.theme
//         card: card
//         editing: card.editing
//         onSwitched: (editing, byKeys) => card.switchEditing(editing, byKeys)
//     }

import QtQuick
import QtQuick.Controls.Basic

Button {
    id: edit

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The card it switches: Ctrl+Enter acts while the keyboard is in it, or in nothing that types.
    property Item card: null
    // The card itself switches (else Edit opens its kind's own form: `formAsked`).
    property bool inPlace: true
    // The card is being edited.
    property bool editing: false
    // Something over the card takes Ctrl+Enter for itself (a phone's draft and its Send).
    property bool covered: false
    // A press is switching (the button says its own state): nothing more is said aloud.
    property bool pressing: false

    // The card asked to switch: `editing`, what it should be; `byKeys`, Ctrl+Enter asked.
    signal switched(bool editing, bool byKeys)
    // Edit pressed on a card that edits in its own form.
    signal formAsked

    // What has the keyboard, and whether it types outside the card (a field of the page;
    // a field read only types nothing).
    readonly property var focused: edit.Window.activeFocusItem
    readonly property bool typingElsewhere: edit.focused !== null && edit.focused !== undefined
                                            && edit.focused.cursorPosition !== undefined && typeof edit.focused.paste === "function"
                                            && edit.focused.readOnly !== true && !edit.holds(edit.focused)

    // Whether `item` is the card or inside it.
    function holds(item) {
        for (let at = item; at; at = at.parent) {
            if (at === edit.card)
                return true
        }
        return false
    }

    // Said aloud to a screen reader, where Qt can (6.8 and later).
    function announce(text) {
        if (text !== "" && typeof edit.Accessible.announce === "function")
            edit.Accessible.announce(text)
    }

    // The words of its state: which way the card is shown, and the keys.
    readonly property string said: edit.inPlace ? edit.sioul.text(edit.editing ? "card-edit-editing" : "card-edit-reading") : ""

    objectName: edit.inPlace ? "cardEditSwitch" : "cardEdit"
    checkable: edit.inPlace
    checked: edit.inPlace && edit.editing
    text: edit.sioul.text("ui-edit")
    icon.name: "document-edit"
    icon.color: edit.theme.text
    Accessible.name: edit.text
    Accessible.checkable: edit.inPlace
    Accessible.checked: edit.inPlace && edit.editing
    Accessible.description: edit.said
    ToolTip.visible: edit.hovered && edit.said !== ""
    ToolTip.text: edit.theme.plain(edit.said)
    ToolTip.delay: 400

    // Pressed: the card decides, and the button shows what the card is.
    onToggled: {
        const wanted = edit.checked
        edit.checked = Qt.binding(() => edit.inPlace && edit.editing)
        edit.pressing = true
        edit.switched(wanted, false)
        edit.pressing = false
    }
    onClicked: {
        if (!edit.inPlace)
            edit.formAsked()
    }
    // Switched by keys, Escape or Back: said aloud, the button not being where the keyboard is.
    onEditingChanged: {
        if (edit.inPlace && !edit.pressing)
            edit.announce(edit.sioul.text(edit.editing ? "card-now-editing" : "card-now-reading"))
    }

    Shortcut {
        sequences: ["Ctrl+Return", "Ctrl+Enter"]
        enabled: edit.inPlace && edit.visible && edit.enabled && !edit.covered && !edit.typingElsewhere
        onActivated: edit.switched(!edit.editing, true)
    }
}
