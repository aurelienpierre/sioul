// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Nouveau » (NewMenu.qml) on a stand-in for Sioul: one entry for each type;
// the page's type hoisted first with its ways, above a filet, and not repeated
// below; a type made in several ways as a submenu on a computer, unfolding in
// place on a phone, one at a time; Enter makes the first line; → opens a
// submenu, ← closes it; no letter does anything.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml" as App

Item {
    id: root

    width: 1200
    height: 900

    QtObject {
        id: mock

        function text(key) { return key }
    }

    QtObject {
        id: shell

        property var made: []

        function newThing(kind) { shell.made = shell.made.concat([kind]) }
    }

    Component {
        id: menuComponent

        App.NewMenu {
            sioul: mock
            window: shell
        }
    }

    TestCase {
        name: "NewMenu"
        when: windowShown

        function init() {
            shell.made = []
        }

        function made(hoisted, compact) {
            const menu = createTemporaryObject(menuComponent, root)
            menu.prepare(hoisted, compact)
            return menu
        }

        function names(menu) {
            const all = []
            for (let i = 0; i < menu.count; ++i)
                all.push(menu.itemAt(i).subMenu ? menu.itemAt(i).subMenu.objectName : menu.itemAt(i).objectName)
            return all
        }

        function test_every_type_has_one_entry() {
            const menu = made([], false)
            gc()
            const all = names(menu)
            compare(all.length, menu.types.length)
            for (const type of menu.types)
                verify(all.indexOf(type.ways ? "newSub:" + type.kind : "new:" + type.kind) >= 0, type.kind + " in " + all.join(","))
            verify(all.indexOf("newFilet") < 0, "no page type: no filet")
            verify(all.indexOf("new:bookmark") < 0 && all.indexOf("newSub:bookmark") >= 0, "a bookmark has its submenu")
            for (const kind of ["bookmark", "supply", "invoice", "budget"])
                verify(menu.typeOf(kind) !== null, kind + " is offered")
            compare(menu.typeOf("project").icon, "folder-documents", "a project has the projects' icon, not a new folder's")
        }

        function test_the_page_s_type_comes_first_with_its_ways_and_is_not_repeated() {
            const menu = made(["note"], false)
            const all = names(menu)
            compare(all.slice(0, 3), ["new:note-written", "new:memo", "newFilet"])
            verify(all.indexOf("newSub:note") < 0, "the page's type is not repeated below")
            compare(all.length, menu.types.length - 1 + 3)
            const letters = names(made(["letter"], false))
            compare(letters.slice(0, 3), ["new:letter-write", "new:letter-received", "newFilet"], "the letter to write first")
            const bookmarks = names(made(["bookmark"], false))
            compare(bookmarks.slice(0, 3), ["new:bookmark-web", "new:bookmark-file", "newFilet"])
            const tasks = names(made(["task"], false))
            compare(tasks.slice(0, 2), ["new:task", "newFilet"])
            verify(tasks.indexOf("new:task", 1) < 0)
            const budgets = names(made(["invoice", "movement", "budget"], false))
            compare(budgets.slice(0, 4), ["new:invoice", "new:movement", "new:budget", "newFilet"], "the tab's type, then the page's two others")
        }

        function test_a_type_with_ways_is_a_submenu_with_the_same_words() {
            const menu = made(["task"], false)
            let sub = null
            for (let i = 0; i < menu.count; ++i)
                if (menu.itemAt(i).subMenu && menu.itemAt(i).subMenu.objectName === "newSub:note")
                    sub = menu.itemAt(i).subMenu
            verify(sub)
            compare(sub.title, "new-note")
            compare(sub.count, 2)
            compare(sub.itemAt(0).objectName, "new:note-written")
            compare(sub.itemAt(0).text, "new-note-written", "a way has one name, hoisted or in its submenu")
            compare(sub.itemAt(1).objectName, "new:memo")
        }

        function test_enter_makes_the_first_line() {
            const menu = made(["note"], false)
            menu.popup(root, 10, 10)
            tryVerify(() => menu.opened)
            keyClick(Qt.Key_Return)
            compare(shell.made, ["note-written"])
        }

        function test_down_then_enter_makes_the_second_way() {
            const menu = made(["note"], false)
            menu.popup(root, 10, 10)
            tryVerify(() => menu.opened)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
            compare(shell.made, ["memo"])
        }

        function test_right_opens_a_submenu_and_left_closes_it() {
            const menu = made(["task"], false)
            menu.popup(root, 10, 10)
            tryVerify(() => menu.opened)
            let at = -1
            for (let i = 0; i < menu.count; ++i)
                if (menu.itemAt(i).subMenu && menu.itemAt(i).subMenu.objectName === "newSub:letter")
                    at = i
            verify(at > 0)
            const sub = menu.itemAt(at).subMenu
            // ↓ skips the filet: the entry is reached by index here.
            menu.currentIndex = at
            keyClick(Qt.Key_Right)
            tryVerify(() => sub.opened, 1000, "→ opens the submenu")
            keyClick(Qt.Key_Left)
            tryVerify(() => !sub.opened, 1000, "← closes it")
            verify(menu.opened, "the menu stays")
            keyClick(Qt.Key_Right)
            tryVerify(() => sub.opened)
            keyClick(Qt.Key_Return)
            compare(shell.made, ["letter-write"], "its first way ready")
        }

        function test_no_letter_does_anything() {
            const menu = made(["note"], false)
            menu.popup(root, 10, 10)
            tryVerify(() => menu.opened)
            for (const key of [Qt.Key_A, Qt.Key_E, Qt.Key_N, Qt.Key_U])
                keyClick(key)
            compare(shell.made, [])
        }

        function test_on_a_phone_an_entry_unfolds_in_place_one_at_a_time() {
            const menu = made(["task"], true)
            let all = names(menu)
            verify(all.indexOf("newFold:note") > 0)
            verify(all.indexOf("new:note-written") < 0)
            for (let i = 0; i < menu.count; ++i)
                verify(!menu.itemAt(i).subMenu, "no submenu on a phone")
            menu.fold("note")
            all = names(menu)
            const at = all.indexOf("newFold:note")
            compare(all.slice(at, at + 3), ["newFold:note", "new:note-written", "new:memo"])
            verify(menu.itemAt(at + 1).leftPadding > menu.itemAt(at).leftPadding, "its ways indented")
            menu.fold("letter")
            all = names(menu)
            verify(all.indexOf("new:note-written") < 0, "one entry unfolded at a time")
            verify(all.indexOf("new:letter-write") > 0)
            menu.fold("letter")
            verify(names(menu).indexOf("new:letter-write") < 0, "a press again folds it")
        }

        function test_a_phone_s_menu_shows_whole_at_rest() {
            root.width = 412
            root.height = 891
            const menu = made(["note"], true)
            menu.popup(root, 10, 104)
            tryVerify(() => menu.opened)
            verify(menu.height <= 891 - 104 + 8, "height " + menu.height)
            verify(menu.width <= 412, "width " + menu.width)
            menu.close()
            root.width = 1200
            root.height = 900
        }
    }
}
