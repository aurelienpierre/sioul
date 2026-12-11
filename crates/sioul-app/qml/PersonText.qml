// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One person as a message's header names them (Reader.qml): a name or an
// address you can select with the mouse and copy with the system's copy
// keys, as plain text. A right click, or a long press on a phone, opens a
// menu of three copies: the name, the address, and "Name <address>"; with no
// name, the address alone. The long press selects the words too, as a phone
// selects text. What the message says of itself stays plain text: a "<"
// opens no tag.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

TextEdit {
    id: person

    // Sioul's backend: its words and the clipboard (`copyText`).
    required property var sioul
    required property var theme
    // The person: a name ("" for none) and an address ("" for none).
    property string name: ""
    property string address: ""
    // The longest it may be: beyond, it is cut (`clip`) and selecting scrolls it.
    property real widest: Number.MAX_VALUE

    // "Name <address>", as a mail program writes it; the address alone without a name.
    // A name holding a comma, a dot or another of RFC 5322's specials is quoted, its
    // quotes and backslashes escaped: "Doe, Jane" <jane@example.org> is one person,
    // pasted anywhere (review S9).
    readonly property string both: person.name !== "" && person.address !== "" ? person.quoted(person.name) + " <" + person.address + ">" : person.name || person.address

    function quoted(name) {
        return /[()<>\[\]:;@\\,."]/.test(name) ? "\"" + name.replace(/\\/g, "\\\\").replace(/"/g, "\\\"") + "\"" : name
    }

    // The words on the clipboard; where the system refuses them, they are selected, to copy by hand.
    function copy(words) {
        if (!person.sioul.copyText(words)) {
            person.forceActiveFocus()
            person.selectAll()
        }
    }

    // The menu of copies, at the point pressed.
    function menuAt(x, y) {
        const menu = copies.now()
        if (menu)
            menu.popup(person, x, y)
    }

    // As wide as its words, `widest` at most (a TextEdit's implicit width is its own:
    // read-only); a layout that sizes it sets its width instead.
    width: Math.min(person.implicitWidth, person.widest)
    readOnly: true
    selectByMouse: true
    persistentSelection: false
    textFormat: TextEdit.PlainText
    wrapMode: TextEdit.NoWrap
    clip: true
    color: person.theme.text
    selectionColor: person.theme.accent
    selectedTextColor: person.theme.accentText
    activeFocusOnTab: true
    Accessible.role: Accessible.StaticText
    Accessible.name: person.both

    // The pointer says the words can be selected.
    HoverHandler {
        cursorShape: Qt.IBeamCursor
    }
    TapHandler {
        acceptedButtons: Qt.RightButton
        onTapped: (eventPoint, button) => person.menuAt(eventPoint.position.x, eventPoint.position.y)
    }
    TapHandler {
        acceptedDevices: PointerDevice.TouchScreen
        onLongPressed: {
            person.selectAll()
            person.menuAt(point.position.x, point.position.y)
        }
    }

    Later {
        id: copies

        sourceComponent: Component {
            SioulMenu {
                MenuItem {
                    objectName: "personCopyName"
                    visible: person.name !== ""
                    height: visible ? implicitHeight : 0
                    text: person.sioul.text("person-copy-name")
                    onTriggered: person.copy(person.name)
                }
                MenuItem {
                    objectName: "personCopyAddress"
                    visible: person.address !== ""
                    height: visible ? implicitHeight : 0
                    text: person.sioul.text("person-copy-address")
                    onTriggered: person.copy(person.address)
                }
                MenuItem {
                    objectName: "personCopyBoth"
                    visible: person.name !== "" && person.address !== ""
                    height: visible ? implicitHeight : 0
                    // The words themselves, as they go on the clipboard: a word joiner keeps "<" plain.
                    text: person.theme.plain(person.sioul.textWith("person-copy-both", "both", person.both))
                    onTriggered: person.copy(person.both)
                }
            }
        }
    }
}
