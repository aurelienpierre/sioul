// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A card's value, selectable and copied by kind (CopyText.qml): each kind's
// menu and what lands on the clipboard; a phone number as written and in the
// international format, for France and the United States; a postal address on
// one line and as a block; an account number copied as the screen masks it,
// never whole; the copy keys, the menu key and Shift+F10; the copy button on
// focus where there is room; "Copied." in the status line; one object until
// its menu is asked for. Run by tools/qml-test.sh. Invented values only.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 600
    height: 500

    Theme {
        id: light

        readonly property string chosen: ""
    }

    // Sioul's backend stands in: its words by their names, the clipboard as a list, the status line.
    QtObject {
        id: mock

        property var copied: []
        property bool refuse: false
        property string status: ""

        function text(id) {
            return id
        }
        function textWith(id, name, value) {
            return id + ":" + value
        }
        function copyText(words) {
            if (mock.refuse)
                return false
            mock.copied = mock.copied.concat([words])
            return true
        }
    }

    // In the test's own window, which the keys are sent to.
    Column {
        spacing: 6

        CopyText {
            id: plain

            width: 400
            sioul: mock
            theme: light
            text: "Ref. 2096-A-0042"
            kind: "reference"
        }
        CopyText {
            id: frPhone

            width: 400
            sioul: mock
            theme: light
            kind: "phone"
            region: "FR"
            text: "06 12 34 56 78"
        }
        CopyText {
            id: usPhone

            width: 400
            sioul: mock
            theme: light
            kind: "phone"
            region: "US"
            text: "(555) 010-0199"
        }
        CopyText {
            id: worldPhone

            width: 400
            sioul: mock
            theme: light
            kind: "phone"
            region: "FR"
            text: "+33612345678"
        }
        CopyText {
            id: postal

            width: 400
            sioul: mock
            theme: light
            kind: "address"
            wrapMode: TextEdit.Wrap
            text: "12 rue des Lilas\n75011 Paris\nFrance"
        }
        CopyText {
            id: postalLine

            width: 400
            sioul: mock
            theme: light
            kind: "address"
            text: "4 Elm Street, Springfield, 01101"
        }
        CopyText {
            id: account

            width: 400
            sioul: mock
            theme: light
            kind: "account"
            text: "FR76 •••• •••• 0189"
            // A card that would hand it the whole number: never copied.
            value: "FR7630006000011234567890189"
        }
        CopyText {
            id: tight

            sioul: mock
            theme: light
            text: "No room beside these words"
        }
    }

    Component {
        id: freshShape

        CopyText {}
    }

    TestCase {
        name: "CopyText"
        when: windowShown

        function init() {
            mock.copied = []
            mock.refuse = false
            mock.status = ""
        }

        function entry(menu, name) {
            for (let i = 0; i < menu.count; ++i) {
                const item = menu.itemAt(i)
                if (item && item.objectName === name)
                    return item
            }
            return null
        }

        // The entries a right click shows, by their names.
        function shown(field) {
            mouseClick(field, 5, 5, Qt.RightButton)
            const menu = field.menu
            verify(menu !== null, "a right click opens the menu")
            tryVerify(() => menu.opened)
            const names = []
            for (let i = 0; i < menu.count; ++i) {
                const item = menu.itemAt(i)
                if (item && item.visible)
                    names.push(item.objectName)
            }
            return names
        }

        function close(field) {
            field.menu.close()
            tryVerify(() => !field.menu.opened)
        }

        function test_a_reference_copies_itself_and_says_so() {
            compare(shown(plain), ["copyValue"])
            compare(entry(plain.menu, "copyValue").text, "ui-copy")
            entry(plain.menu, "copyValue").triggered()
            compare(mock.copied, ["Ref. 2096-A-0042"])
            compare(mock.status, "ui-copied", "said in the status line")
            close(plain)
        }

        function test_a_french_number_as_written_and_international() {
            compare(shown(frPhone), ["copyValue", "copyInternational"])
            compare(entry(frPhone.menu, "copyValue").text, "copy-as-written")
            compare(entry(frPhone.menu, "copyInternational").text, "copy-international:+33612345678")
            entry(frPhone.menu, "copyValue").triggered()
            entry(frPhone.menu, "copyInternational").triggered()
            compare(mock.copied, ["06 12 34 56 78", "+33612345678"])
            close(frPhone)
        }

        function test_an_american_number_as_written_and_international() {
            compare(shown(usPhone), ["copyValue", "copyInternational"])
            entry(usPhone.menu, "copyValue").triggered()
            entry(usPhone.menu, "copyInternational").triggered()
            compare(mock.copied, ["(555) 010-0199", "+15550100199"])
            close(usPhone)
        }

        // Written in the international format already: one copy, not the same twice.
        function test_an_international_number_offers_one_copy() {
            compare(shown(worldPhone), ["copyValue"])
            close(worldPhone)
        }

        function test_the_international_format() {
            const f = frPhone.international
            compare(f("06 12 34 56 78", "FR"), "+33612345678")
            compare(f("01.23.45.67.89", "FR"), "+33123456789")
            compare(f("+33 (0)6 12 34 56 78", "FR"), "+33612345678", "the (0) is not dialled from abroad")
            compare(f("0033 6 12 34 56 78", "US"), "+33612345678", "00 says its own country")
            compare(f("+1 555 010 0199", "FR"), "+15550100199")
            compare(f("(555) 010-0199", "US"), "+15550100199")
            compare(f("1-555-010-0199", "US"), "+15550100199")
            compare(f("555-010-0199", "CA"), "+15550100199")
            compare(f("011 33 6 12 34 56 78", "US"), "+33612345678", "011 dials abroad from North America")
            compare(f("06 12 34 56 78 ext. 12", "FR"), "+33612345678", "an extension is left out")
            compare(f("06 12 34 56 78", ""), "", "no country known")
            compare(f("06 12 34 56 78", "ZZ"), "", "a country Sioul does not know")
            compare(f("3631", "FR"), "", "a service's short number")
            compare(f("555-0199", "US"), "", "seven digits: no area code")
            compare(f("1-800-FLOWERS", "US"), "", "letters")
            compare(f("06 1234 5678", "IT"), "+390612345678", "Italy keeps its 0")
        }

        function test_an_address_on_lines_copies_on_one_line() {
            compare(shown(postal), ["copyValue", "copyOneLine"])
            entry(postal.menu, "copyValue").triggered()
            entry(postal.menu, "copyOneLine").triggered()
            compare(mock.copied, ["12 rue des Lilas\n75011 Paris\nFrance", "12 rue des Lilas, 75011 Paris, France"])
            close(postal)
        }

        function test_an_address_on_one_line_copies_as_a_block() {
            compare(shown(postalLine), ["copyValue", "copyBlock"])
            entry(postalLine.menu, "copyBlock").triggered()
            compare(mock.copied, ["4 Elm Street\nSpringfield\n01101"])
            close(postalLine)
        }

        function test_the_address_forms() {
            compare(postal.addressLine("  12 rue des Lilas,\n\n75011 Paris \nFrance"), "12 rue des Lilas, 75011 Paris, France")
            compare(postal.addressBlock("12 rue des Lilas, 75011 Paris, France"), "12 rue des Lilas\n75011 Paris\nFrance")
            compare(postal.addressBlock("12 rue des Lilas\r\n75011 Paris"), "12 rue des Lilas\n75011 Paris")
        }

        // Every way to copy an account number gives what the screen shows: the menu, the keys, the button.
        function test_a_masked_number_is_never_copied_whole() {
            compare(shown(account), ["copyValue"])
            entry(account.menu, "copyValue").triggered()
            close(account)
            account.forceActiveFocus()
            account.deselect()
            keySequence(StandardKey.Copy)
            account.selectAll()
            keySequence(StandardKey.Copy)
            compare(mock.copied, ["FR76 •••• •••• 0189", "FR76 •••• •••• 0189", "FR76 •••• •••• 0189"])
            tryVerify(() => account.button !== null && account.button.visible)
            mouseClick(account.button)
            compare(mock.copied[3], "FR76 •••• •••• 0189")
            for (const words of mock.copied)
                verify(words.indexOf("1234567890") < 0, "never the whole number: " + words)
            account.deselect()
        }

        function test_a_part_selected_copies_the_selection() {
            plain.select(0, 4)
            compare(shown(plain), ["copySelection", "copyValue"])
            entry(plain.menu, "copySelection").triggered()
            compare(mock.copied, ["Ref."])
            close(plain)
            plain.deselect()
        }

        // The keyboard alone: the copy keys copy the whole value with nothing
        // selected; the menu key and Shift+F10 open the menu on its first line.
        function test_the_keyboard_copies_and_opens_the_menu() {
            frPhone.forceActiveFocus()
            frPhone.deselect()
            keySequence(StandardKey.Copy)
            compare(mock.copied, ["06 12 34 56 78"])
            keyClick(Qt.Key_Menu)
            tryVerify(() => frPhone.menu.opened)
            compare(frPhone.menu.currentIndex, 1, "its first line shown chosen (the selection's is hidden)")
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
            tryVerify(() => !frPhone.menu.opened)
            compare(mock.copied, ["06 12 34 56 78", "+33612345678"], "chosen with the arrow keys and Enter")
            frPhone.forceActiveFocus()
            keyClick(Qt.Key_F10, Qt.ShiftModifier)
            tryVerify(() => frPhone.menu.opened)
            close(frPhone)
        }

        function test_the_screen_reader_names_it() {
            compare(plain.Accessible.name, "Ref. 2096-A-0042")
            compare(plain.Accessible.description, "copy-keys-help")
            plain.forceActiveFocus()
            tryVerify(() => plain.button !== null && plain.button.visible)
            compare(plain.button.Accessible.name, "ui-copy")
        }

        // A link drawn as rich text is named and copied by its address, never its markup.
        function test_a_rich_link_is_named_by_its_address() {
            const link = freshShape.createObject(root, { sioul: mock, theme: light, kind: "url", value: "https://example.org/a", textFormat: TextEdit.RichText, text: '<a href="https://example.org/a">https://example.org/a</a>' })
            compare(link.Accessible.name, "https://example.org/a")
            compare(link.copied, "https://example.org/a")
            link.destroy()
        }

        // The button only where the words leave it room, never over them; none on a touch screen.
        function test_the_button_shows_only_where_there_is_room() {
            tight.forceActiveFocus()
            wait(20)
            verify(tight.button === null || !tight.button.visible, "no room: no button")
            postalLine.forceActiveFocus()
            tryVerify(() => postalLine.button !== null && postalLine.button.visible)
            verify(postalLine.button.x >= postalLine.contentWidth, "after the words")
            light.touch = true
            try {
                verify(!postalLine.buttonShown, "a phone copies by its long press")
            } finally {
                light.touch = false
            }
        }

        // Where the system refuses the words, they are selected, to copy by hand; nothing is said.
        function test_a_refused_copy_selects_the_words() {
            mock.refuse = true
            plain.deselect()
            verify(!plain.copy(plain.copied))
            compare(plain.selectedText, "Ref. 2096-A-0042")
            compare(mock.status, "")
            plain.deselect()
        }

        // As light as a label until its menu or its button is asked for.
        function test_one_object_until_asked() {
            const fresh = freshShape.createObject(root, { sioul: mock, theme: light, text: "2096-10-01" })
            compare(fresh.children.length, 0)
            verify(fresh.menu === null && fresh.button === null)
            fresh.destroy()
        }
    }
}
