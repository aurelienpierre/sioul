// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Back closes what is open on top first (24 November 2026: with a page's ⚙
// open, Android's Back sent Sioul to the home screen). Qt's popups close on
// Escape, and on Android's Back, only while they hold the keyboard's focus
// (QQuickPopup::keyPressEvent: Android's build compares the key with
// Qt::Key_Back beside QKeySequence::Cancel), and while one that closes on
// Escape is open, the window's own Back shortcut is held back
// (QQuickShortcutContext). So each kind of popup must take the focus as it
// opens: a page's ⚙ (SettingsPanel.qml through SettingsButton.qml), a
// SafePopup (the Porch's "?"), a SafeDialog, a menu (SioulMenu.qml). Here,
// on a computer's Qt, Escape stands for Back: the same branch of Qt's code,
// and the page under the popup must never hear it. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 891

    // What reached the page under the popups: the keys a popup left to it.
    property var heard: []

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + value
        }
        function viewFlag(name) {
            return false
        }
        function settings(view) {
            return JSON.stringify([{ key: "row.0", kind: "bool", label: "Row 0", help: "What it changes.", value: false, choices: [], group: "Group", section: "", min: 0, max: 0, step: 1, unit: "" }])
        }
        function setSetting(key, value) {
            return ""
        }
        function changeSetting(key, shown, value) {
            return ""
        }
    }

    // The page: it holds the keyboard's focus until a popup takes it, and says what reached it.
    Rectangle {
        id: page

        anchors.fill: parent
        focus: true
        color: "white"
        Keys.onPressed: event => root.heard = root.heard.concat([event.key])
    }

    Component {
        id: buttonKind

        SettingsButton {
            sioul: mock
            theme: testTheme
            view: "tasks"
        }
    }

    Component {
        id: popupKind

        // As the Porch's "?" (PorchPage.qml): modal, over the window, nothing set for the focus.
        SafePopup {
            parent: Overlay.overlay
            modal: true
            width: 300
            height: 200

            Label {
                text: "Help"
            }
        }
    }

    Component {
        id: dialogKind

        // As most forms (ConfirmDialog.qml, LineDialog.qml…): nothing set for the focus.
        SafeDialog {
            property bool cancelled: false

            parent: Overlay.overlay
            modal: true
            standardButtons: Dialog.Cancel | Dialog.Ok
            onRejected: cancelled = true

            Label {
                text: "A question"
            }
        }
    }

    // The window's frame (main.qml's), on a stand-in for the window: whether something
    // was open to go back from, and how many times Back was asked of it.
    QtObject {
        id: standIn

        property bool open: true
        property int asked: 0

        function backTaken() {
            standIn.asked += 1
            return standIn.open
        }
    }

    Component {
        id: frameKind

        BackFrame {
            property alias field: field

            host: standIn
            anchors.fill: parent

            TextField {
                id: field

                width: 200
            }
        }
    }

    Component {
        id: fieldKind

        TextField {
            width: 200
        }
    }

    // As a sounds' or a weather's popup on the status line (SoundsApplet.qml,
    // WeatherApplet.qml): a plain Popup, not a SafePopup, which says its focus itself.
    Component {
        id: plainKind

        Popup {
            focus: true
            closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
            width: 200
            height: 100
        }
    }

    Component {
        id: menuKind

        SioulMenu {
            MenuItem {
                text: "One"
            }
            MenuItem {
                text: "Two"
            }
        }
    }

    // The window's Escape (main.qml's): the card open beside closes, whatever holds the keyboard.
    property bool cardOpen: false
    property int cardClosed: 0

    Shortcut {
        sequence: "Escape"
        enabled: root.cardOpen
        onActivated: root.cardClosed += 1
    }

    // A page's list with a selection: the list hears its rows' keys.
    Component {
        id: listKind

        FocusScope {
            id: listItem

            property bool selecting: true
            property alias row: row

            width: 200
            height: 100
            Keys.onShortcutOverride: event => {
                if (event.key === Qt.Key_Escape && listItem.selecting)
                    event.accepted = true
            }
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Escape && listItem.selecting) {
                    listItem.selecting = false
                    event.accepted = true
                }
            }

            ItemDelegate {
                id: row

                width: 200
                text: "A row"
            }
        }
    }

    Component {
        id: headKind

        ViewHead {
            property string words: ""

            width: 400
            sioul: mock
            theme: testTheme
            searchable: true
            onSearched: text => words = text
        }
    }

    TestCase {
        name: "BackKey"
        when: windowShown

        function init() {
            root.heard = []
            root.cardOpen = false
            root.cardClosed = 0
            page.forceActiveFocus()
        }

        function named(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; i++) {
                const found = named(kids[i], name)
                if (found)
                    return found
            }
            return null
        }

        // A card open beside a page's search: Escape clears the search the keyboard is in, and
        // the next one, with nothing left to give back there, closes the card.
        function test_a_search_s_escape_comes_before_the_card_s() {
            const head = createTemporaryObject(headKind, page)
            const field = named(head, "viewSearch")
            verify(field !== null && field.visible)
            root.cardOpen = true
            field.forceActiveFocus()
            keyClick(Qt.Key_A)
            compare(head.words, "a")
            keyClick(Qt.Key_Escape)
            compare([field.text, head.words, root.cardClosed], ["", "", 0])
            keyClick(Qt.Key_Escape)
            compare(root.cardClosed, 1)
        }

        // The same for a list's selection, its Escape heard from a row.
        function test_a_selection_s_escape_comes_before_the_card_s() {
            const list = createTemporaryObject(listKind, page)
            root.cardOpen = true
            list.row.forceActiveFocus()
            keyClick(Qt.Key_Escape)
            compare([list.selecting, root.cardClosed], [false, 0])
            keyClick(Qt.Key_Escape)
            compare(root.cardClosed, 1)
        }

        function panelOf(button) {
            for (let i = 0; i < button.children.length; i++) {
                if (button.children[i].item !== undefined && button.children[i].item !== null)
                    return button.children[i].item
            }
            return null
        }

        // A page's ⚙: the panel made in its Loader, over the overlay, not modal.
        function test_a_page_s_settings_take_the_focus_and_close_first() {
            const button = createTemporaryObject(buttonKind, page)
            button.show(true)
            tryVerify(() => panelOf(button) !== null && panelOf(button).opened)
            const panel = panelOf(button)
            tryVerify(() => panel.activeFocus, 2000, "the panel holds the focus")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !panel.visible, 2000, "closed first")
            compare(root.heard.length, 0, "the page under it heard nothing")
        }

        function test_a_popup_takes_the_focus_and_closes_first() {
            const popup = createTemporaryObject(popupKind, root)
            popup.open()
            tryVerify(() => popup.opened)
            verify(popup.activeFocus, "the popup holds the focus")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !popup.visible, 2000, "closed first")
            compare(root.heard.length, 0, "the page under it heard nothing")
        }

        function test_a_dialog_takes_the_focus_and_is_cancelled_first() {
            const dialog = createTemporaryObject(dialogKind, root)
            dialog.open()
            tryVerify(() => dialog.opened)
            verify(dialog.activeFocus, "the dialog holds the focus")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !dialog.visible, 2000, "closed first")
            verify(dialog.cancelled, "as Cancel: nothing done")
            compare(root.heard.length, 0, "the page under it heard nothing")
        }

        function test_a_menu_takes_the_focus_and_closes_first() {
            const menu = createTemporaryObject(menuKind, page)
            menu.popup(10, 10)
            tryVerify(() => menu.opened)
            verify(menu.activeFocus, "the menu holds the focus")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !menu.visible, 2000, "closed first")
            compare(root.heard.length, 0, "the page under it heard nothing")
        }

        function test_a_status_line_popup_takes_the_focus_and_closes_first() {
            const popup = createTemporaryObject(plainKind, page)
            popup.open()
            tryVerify(() => popup.opened)
            verify(popup.activeFocus, "the popup holds the focus")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !popup.visible, 2000, "closed first")
            compare(root.heard.length, 0, "the page under it heard nothing")
        }

        // The window's last stop (BackFrame.qml): a Back that nothing took, from a field
        // holding the focus, goes back when something is open, and is left to Android
        // (not accepted: it goes on up) when nothing is.
        function test_the_frame_takes_a_back_nothing_took() {
            standIn.asked = 0
            standIn.open = true
            const frame = createTemporaryObject(frameKind, page)
            frame.field.forceActiveFocus()
            keyClick(Qt.Key_Back)
            compare(standIn.asked, 1, "the window asked to go back")
            compare(root.heard.length, 0, "taken: it goes no further")
            standIn.open = false
            keyClick(Qt.Key_Back)
            compare(standIn.asked, 2)
            compare(root.heard, [Qt.Key_Back], "nothing open: left to go on, to Android")
            standIn.open = true
        }

        // A popup opened from a field being typed into gives the focus back to it once closed.
        function test_the_focus_goes_back_to_the_field() {
            const field = createTemporaryObject(fieldKind, page)
            field.forceActiveFocus()
            verify(field.activeFocus)
            const popup = createTemporaryObject(popupKind, root)
            popup.open()
            tryVerify(() => popup.opened && popup.activeFocus)
            verify(!field.activeFocus, "the popup took it")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !popup.visible)
            tryVerify(() => field.activeFocus, 2000, "back on the field")
        }

        // Two at once (a dialog over a page's ⚙): the top one first, then the one under it.
        function test_the_top_most_closes_first() {
            const button = createTemporaryObject(buttonKind, page)
            button.show(true)
            tryVerify(() => panelOf(button) !== null && panelOf(button).opened)
            const panel = panelOf(button)
            const dialog = createTemporaryObject(dialogKind, root)
            dialog.open()
            tryVerify(() => dialog.opened && dialog.activeFocus)
            keyClick(Qt.Key_Escape)
            tryVerify(() => !dialog.visible, 2000, "the dialog first")
            verify(panel.visible, "the panel stays")
            tryVerify(() => panel.activeFocus, 2000, "the focus back on the panel")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !panel.visible, 2000, "then the panel")
            compare(root.heard.length, 0, "the page under them heard nothing")
        }
    }
}
