// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A value a card shows, which you can select and copy: a name, an email
// address, a phone number, a postal address, a web address, an account
// number as the screen masks it, a date, an amount, a reference, or any
// words (`kind`). Grown from the mail reader's sender (PersonText.qml, which
// is this with the kind "person").
//
// The words select with the mouse, and with a long press on a phone; the
// system's copy keys copy the selection, or the whole value when nothing is
// selected. A right click, a long press or the menu key (Shift+F10 too) opens
// a menu of copies that fits the kind:
//   - every kind: Copy, the value as it is written;
//   - a phone number: as written, and in the international format (+33…);
//   - a postal address: on one line, and as a block of lines;
//   - a person: the name, the address, and "Name <address>";
//   - a part selected: the selection.
// A small copy button shows after the words while the pointer is on them or
// they have the keyboard's focus, where the card leaves room beside them
// (`copyButton`, `buttonShown`). What was copied is said in the status line ("Copied."),
// never in a dialog.
//
// An account number is copied as the screen shows it, masked: its `value` is
// never read, so a card cannot copy more than it displays.
//
// Light enough to stand for a label in any card: one object until its menu or
// its button is first asked for (each made then, once), so that a card's
// object budget (tst_cards.qml) counts it as the label it replaces. What the
// words say stays plain text: a "<" opens no tag.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

TextEdit {
    id: person

    // Sioul's backend: its words (`text`, `textWith`), the clipboard
    // (`copyText`) and the status line (`status`).
    required property var sioul
    required property var theme
    // What the words are: "plain", "name", "email", "phone", "address", "url",
    // "account" (masked), "date", "amount", "reference" or "person".
    property string kind: "plain"
    // What Copy puts on the clipboard when it is not the words shown ("" for
    // the words themselves). Never read for an account: the words are copied.
    property string value: ""
    // A person: their name ("" for none) and their address ("" for none).
    property string name: ""
    property string address: ""
    // The country a phone number without its country code is from ("FR",
    // "US"…): the system's own unless the card knows better.
    property string region: (Qt.locale().name.split("_")[1] || "").toUpperCase()
    // The copy button at the words' end, on hover or focus; off where the card has no room.
    property bool copyButton: true
    // The longest it may be: beyond, it is cut (`clip`) and selecting scrolls it.
    property real widest: Number.MAX_VALUE

    // What Copy puts on the clipboard: the words shown for an account, else the value or the words.
    readonly property string copied: person.kind === "account" || person.value === "" ? person.text : person.value
    // A person's "Name <address>", as a mail program writes it; the address alone without a name.
    // A name holding a comma, a dot or another of RFC 5322's specials is quoted, its
    // quotes and backslashes escaped: "Doe, Jane" <jane@example.org> is one person,
    // pasted anywhere (review S9).
    readonly property string both: person.name !== "" && person.address !== "" ? person.quoted(person.name) + " <" + person.address + ">" : person.name || person.address
    // A phone number in the international format, "" when it cannot be known.
    readonly property string worldwide: person.kind === "phone" ? person.international(person.copied, person.region) : ""
    // A postal address on one line, and as a block of lines.
    readonly property string oneLine: person.kind === "address" ? person.addressLine(person.copied) : ""
    readonly property string block: person.kind === "address" ? person.addressBlock(person.copied) : ""
    // The menu of copies and the copy button, each made the first time it is asked for.
    property SioulMenu menu: null
    property Item button: null
    // Shown on hover or focus, where the words leave it room: never over them.
    readonly property bool buttonShown: person.copyButton && !person.theme.touch && person.width - person.contentWidth >= 28 && (pointer.hovered || person.activeFocus)

    function quoted(name) {
        return /[()<>\[\]:;@\\,."]/.test(name) ? "\"" + name.replace(/\\/g, "\\\\").replace(/"/g, "\\\"") + "\"" : name
    }

    // A phone number in the international format (E.164: "+", the country's
    // code, then the number without the 0 a country dials before it at home):
    // "06 12 34 56 78" in France is "+33612345678", "(555) 010-0199" in the
    // United States "+15550100199". A number written with "+" or "00" keeps its
    // own country; one without is read as `region`'s. "" for what cannot be
    // known: a short number (a service's), a country Sioul does not know, letters.
    function international(number, region) {
        // An extension ("x12", "ext. 12", ";12", ",12") is not part of the number.
        const main = number.replace(/(?:[;,]|\s*(?:ext\.?|x)\s*\d).*$/i, "").replace(/\(0\)/g, "")
        if (/[a-z]/i.test(main))
            return ""
        const digits = main.replace(/[^0-9]/g, "")
        const own = rest => rest.length >= 7 && rest.length <= 15 ? "+" + rest : ""
        if (/^\s*\+/.test(main))
            return own(digits)
        if (digits.startsWith("00"))
            return own(digits.slice(2))
        const codes = { FR: "33", US: "1", CA: "1", GB: "44", IE: "353", DE: "49", AT: "43", CH: "41", BE: "32", NL: "31", LU: "352", IT: "39", ES: "34", PT: "351", MC: "377", DK: "45", SE: "46", NO: "47", FI: "358", PL: "48", AU: "61", NZ: "64", JP: "81" }
        const code = codes[region]
        if (code === undefined)
            return ""
        if (code === "1") {
            // North America dials 011 abroad and 1 before the area code at home.
            if (digits.startsWith("011"))
                return own(digits.slice(3))
            if (digits.length === 10)
                return "+1" + digits
            return digits.length === 11 && digits.startsWith("1") ? "+" + digits : ""
        }
        // Italy keeps its 0 abroad; these countries dial none before a number at home.
        const keeps = ["IT", "ES", "PT", "DK", "NO", "LU", "MC"].indexOf(region) >= 0
        const national = keeps ? digits : digits.replace(/^0/, "")
        return national.length >= 6 ? "+" + code + national : ""
    }

    // A postal address's lines: those it is written on, else its parts between commas.
    function addressLines(address) {
        const byLine = address.split(/\r?\n/).map(line => line.trim().replace(/,$/, "").trim()).filter(line => line !== "")
        return byLine.length > 1 ? byLine : address.split(",").map(part => part.trim()).filter(part => part !== "")
    }
    function addressLine(address) {
        return person.addressLines(address).join(", ")
    }
    function addressBlock(address) {
        return person.addressLines(address).join("\n")
    }

    // The words on the clipboard, said in the status line; where the system
    // refuses them, they are selected, to copy by hand.
    function copy(words) {
        if (person.sioul.copyText(words)) {
            person.sioul.status = person.sioul.text("ui-copied")
            return true
        }
        person.forceActiveFocus()
        person.selectAll()
        return false
    }

    // The menu of copies, at the point pressed; from the keyboard, its first line chosen.
    function menuAt(x, y, byKeys) {
        if (person.menu === null)
            person.menu = copies.createObject(person) as SioulMenu
        person.menu.popup(person, x, y)
        if (byKeys)
            person.menu.currentIndex = person.firstShown()
        return person.menu
    }

    // The menu's first line shown.
    function firstShown() {
        for (let i = 0; i < person.menu.count; ++i) {
            const line = person.menu.itemAt(i)
            if (line && line.visible)
                return i
        }
        return -1
    }

    // As wide as its words, `widest` at most (a TextEdit's implicit width is its own:
    // read-only); a layout that sizes it sets its width instead.
    width: Math.min(person.implicitWidth, person.widest)
    readOnly: true
    selectByMouse: true
    persistentSelection: false
    textFormat: TextEdit.PlainText
    wrapMode: TextEdit.NoWrap
    // Cut only when it is wider than it may be.
    clip: person.implicitWidth > person.width + 0.5
    color: person.theme.text
    selectionColor: person.theme.accent
    selectedTextColor: person.theme.accentText
    // The size and the font of the window's labels (SioulWindow.qml, « Police »), which a
    // TextEdit does not inherit.
    font.family: person.theme.windowFamily || Qt.application.font.family
    font.pixelSize: 15
    activeFocusOnTab: true
    Accessible.role: Accessible.StaticText
    // Its words; a link drawn as rich text, by the address it copies, never its markup.
    Accessible.name: person.kind === "person" ? person.both : person.textFormat === TextEdit.PlainText ? person.text : person.copied
    Accessible.description: person.sioul.text("copy-keys-help")

    onButtonShownChanged: {
        if (person.buttonShown && person.button === null)
            person.button = copyButtonShape.createObject(person) as Item
    }

    // The copy keys copy the selection, or the whole value; the menu key opens the menu.
    Keys.onPressed: event => {
        if (event.matches(StandardKey.Copy)) {
            person.copy(person.selectedText !== "" ? person.selectedText : person.copied)
            event.accepted = true
        } else if (event.key === Qt.Key_Menu || (event.key === Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier))) {
            person.menuAt(0, person.height, true)
            event.accepted = true
        }
    }

    // The pointer says the words can be selected.
    HoverHandler {
        id: pointer

        cursorShape: Qt.IBeamCursor
    }
    TapHandler {
        acceptedButtons: Qt.RightButton
        onTapped: (eventPoint, button) => person.menuAt(eventPoint.position.x, eventPoint.position.y, false)
    }
    TapHandler {
        acceptedDevices: PointerDevice.TouchScreen
        onLongPressed: {
            person.selectAll()
            person.menuAt(point.position.x, point.position.y, false)
        }
    }

    Component {
        id: copyButtonShape

        ToolButton {
            objectName: "copyButton"
            visible: person.buttonShown
            // After the words, in the room they leave (`buttonShown`).
            x: Math.min(person.contentWidth + 4, person.width - width)
            y: Math.max(0, (Math.min(person.height, person.contentHeight + person.topPadding + person.bottomPadding) - height) / 2)
            width: 24
            height: 24
            padding: 4
            focusPolicy: Qt.NoFocus
            icon.name: "edit-copy"
            icon.color: person.theme.muted
            icon.width: 16
            icon.height: 16
            background: Rectangle {
                radius: 4
                color: person.theme.background
                opacity: 0.9
            }
            Accessible.name: person.sioul.text("ui-copy")
            ToolTip.visible: hovered
            ToolTip.text: person.sioul.text("ui-copy")
            ToolTip.delay: 400
            onClicked: person.copy(person.copied)
        }
    }

    Component {
        id: copies

        SioulMenu {
            MenuItem {
                objectName: "copySelection"
                visible: person.selectedText !== "" && person.selectedText !== person.text
                height: visible ? implicitHeight : 0
                text: person.sioul.text("copy-selection")
                onTriggered: person.copy(person.selectedText)
            }
            MenuItem {
                objectName: "copyValue"
                visible: person.kind !== "person"
                height: visible ? implicitHeight : 0
                text: person.sioul.text(person.kind === "phone" ? "copy-as-written" : "ui-copy")
                onTriggered: person.copy(person.copied)
            }
            MenuItem {
                objectName: "copyInternational"
                visible: person.worldwide !== "" && person.worldwide !== person.copied
                height: visible ? implicitHeight : 0
                text: person.theme.plain(person.sioul.textWith("copy-international", "number", person.worldwide))
                onTriggered: person.copy(person.worldwide)
            }
            MenuItem {
                objectName: "copyOneLine"
                visible: person.oneLine !== "" && person.oneLine !== person.copied
                height: visible ? implicitHeight : 0
                text: person.sioul.text("copy-one-line")
                onTriggered: person.copy(person.oneLine)
            }
            MenuItem {
                objectName: "copyBlock"
                visible: person.block !== "" && person.block !== person.copied
                height: visible ? implicitHeight : 0
                text: person.sioul.text("copy-block")
                onTriggered: person.copy(person.block)
            }
            MenuItem {
                objectName: "personCopyName"
                visible: person.kind === "person" && person.name !== ""
                height: visible ? implicitHeight : 0
                text: person.sioul.text("person-copy-name")
                onTriggered: person.copy(person.name)
            }
            MenuItem {
                objectName: "personCopyAddress"
                visible: person.kind === "person" && person.address !== ""
                height: visible ? implicitHeight : 0
                text: person.sioul.text("person-copy-address")
                onTriggered: person.copy(person.address)
            }
            MenuItem {
                objectName: "personCopyBoth"
                visible: person.kind === "person" && person.name !== "" && person.address !== ""
                height: visible ? implicitHeight : 0
                // The words themselves, as they go on the clipboard: a word joiner keeps "<" plain.
                text: person.theme.plain(person.sioul.textWith("person-copy-both", "both", person.both))
                onTriggered: person.copy(person.both)
            }
        }
    }
}
