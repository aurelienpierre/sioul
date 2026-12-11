// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The people a message's header names (PersonText.qml, PeopleLine.qml): the
// words select with the mouse; a right click opens the menu of copies (the
// name, the address, "Name <address>"), the address alone without a name, and
// each puts its words on the clipboard; a long list shows its first people
// and "+N", which opens them all. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 600
    height: 400

    Theme {
        id: light

        readonly property string chosen: ""
    }

    // Sioul's backend stands in: its words by their names, the clipboard as a list.
    QtObject {
        id: mock

        property var copied: []

        function text(id) {
            return id
        }
        function textWith(id, name, value) {
            return id + ":" + value
        }
        function textCounted(id, n) {
            return id + ":" + n
        }
        function copyText(words) {
            mock.copied = mock.copied.concat([words])
            return true
        }
    }

    Window {
        id: sioulWindow

        readonly property var theme: light

        width: 600
        height: 400
        visible: true

        Column {
            spacing: 8

            PersonText {
                id: both

                sioul: mock
                theme: light
                name: "Jane Doe"
                address: "jane@example.org"
                text: "Jane Doe"
            }
            PersonText {
                id: bare

                sioul: mock
                theme: light
                address: "desk@example.net"
                text: "desk@example.net"
            }
            PeopleLine {
                id: many

                maxWidth: 400
                sioul: mock
                theme: light
                title: "To"
                shown: 1
                people: [{ name: "Ana", address: "ana@example.org" }, { name: "", address: "bo@example.org" }, { name: "Cy", address: "cy@example.org" }]
            }
        }
    }

    TestCase {
        name: "PersonText"
        when: windowShown

        // The menu of copies a person made at its first right click.
        function menuOf(person) {
            for (let i = 0; i < person.children.length; ++i) {
                const child = person.children[i]
                if (child.item && child.item.count !== undefined)
                    return child.item
            }
            return null
        }

        function entry(menu, name) {
            for (let i = 0; i < menu.count; ++i) {
                const item = menu.itemAt(i)
                if (item && item.objectName === name)
                    return item
            }
            return null
        }

        function test_the_three_copies() {
            mock.copied = []
            mouseClick(both, 5, 5, Qt.RightButton)
            const menu = menuOf(both)
            verify(menu !== null, "a right click opens the menu")
            tryVerify(() => menu.opened)
            verify(entry(menu, "personCopyName").visible && entry(menu, "personCopyAddress").visible && entry(menu, "personCopyBoth").visible)
            compare(entry(menu, "personCopyBoth").text, "person-copy-both:Jane Doe <⁠jane@example.org>", "the words themselves, kept plain")
            entry(menu, "personCopyName").triggered()
            entry(menu, "personCopyAddress").triggered()
            entry(menu, "personCopyBoth").triggered()
            compare(mock.copied, ["Jane Doe", "jane@example.org", "Jane Doe <jane@example.org>"])
            menu.close()
        }

        // A name with RFC 5322's specials is quoted, one person when pasted (review S9).
        function test_a_name_with_a_comma_is_quoted() {
            compare(both.quoted("Doe, Jane"), "\"Doe, Jane\"")
            compare(both.quoted("J. \"JJ\" Doe"), "\"J. \\\"JJ\\\" Doe\"")
            compare(both.quoted("support@bank.example <x@evil.example>"), "\"support@bank.example <x@evil.example>\"")
            compare(both.quoted("a\\b"), "\"a\\\\b\"")
            compare(both.quoted("Jane Doe"), "Jane Doe")
        }

        function test_an_address_alone_offers_the_address() {
            mouseClick(bare, 5, 5, Qt.RightButton)
            const menu = menuOf(bare)
            verify(menu !== null)
            tryVerify(() => menu.opened)
            verify(!entry(menu, "personCopyName").visible && entry(menu, "personCopyAddress").visible && !entry(menu, "personCopyBoth").visible)
            menu.close()
        }

        function test_the_words_select_with_the_mouse() {
            mouseDrag(both, 1, both.height / 2, both.width - 2, 0)
            verify(both.selectedText.length > 0, "selected: " + both.selectedText)
            verify(both.readOnly)
        }

        function test_a_long_list_opens_whole() {
            const more = findChild(many, "peopleMore")
            verify(more !== null && more.visible)
            compare(more.text, "+2")
            mouseClick(more)
            // Everyone, each a name or an address, in the list it opens.
            tryVerify(() => {
                for (let i = 0; i < many.children.length; ++i) {
                    const child = many.children[i]
                    if (child.item && child.item.opened)
                        return true
                }
                return false
            }, 3000, "the list opens")
        }
    }
}
