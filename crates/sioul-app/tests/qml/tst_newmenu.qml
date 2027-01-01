// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Nouveau » (NewMenu.qml) on a stand-in for Sioul: one entry for each type;
// the page's type hoisted first with its ways, above a filet, and not repeated
// below; a type made in several ways as a submenu on a computer, unfolding in
// place on a phone, one at a time; Enter makes the first line; → opens a
// submenu, ← closes it; no letter does anything. Each line shows, stays under
// the pointer and makes its type when clicked (16a, 22 December 2026: two
// lists on the menu's lines hid the first, moved them under the pointer and
// took every click).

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

        // The optional features (`sioul.features`): "" reads as every one on.
        property string features: ""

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
            mock.features = ""
        }

        // Optional features (docs/features.md): the kinds of a feature that is off are not
        // offered, not even hoisted by their page; every other type is; a reading that does not
        // parse hides nothing.
        function test_a_feature_off_leaves_its_kinds_out() {
            mock.features = JSON.stringify({ hidden: { places: ["ui-budgets"], kinds: ["movement", "budget"], views: [], sections: [], parts: [] } })
            const menu = made(["movement", "task"], false)
            const all = names(menu)
            for (const kind of ["movement", "budget"])
                verify(all.indexOf("new:" + kind) < 0, kind + " left out: " + all.join(","))
            compare(menu.hoisted, ["task"], "an off kind is never hoisted")
            compare(all.length, menu.types.length - 2 + 1, "every other type, and the filet")
            mock.features = "{not json"
            compare(names(made([], false)).length, menu.types.length, "fails open")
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
            for (const kind of ["bookmark", "supply", "invoice", "budget", "client"])
                verify(menu.typeOf(kind) !== null, kind + " is offered")
            compare(menu.typeOf("project").icon, "folder-documents", "a project has the projects' icon, not a new folder's")
            // 16s: « Nouveau » holds data objects alone: no act (« Où j'en suis » is in the card
            // « Maintenant »), no automation (a rule is added on the Rules page); a PDF form to
            // fill is a way of the paper letter.
            for (const kind of ["rule", "stopped", "form"])
                verify(menu.typeOf(kind) === null, kind + " is no entry of its own")
            compare(menu.typeOf("letter").ways.map(w => w.kind), ["letter-write", "letter-received", "form"])
        }

        // 16s: every top entry has an icon, ways or not, and one indent: the icons in one
        // column, the words in one column (the list looked dented); on a phone too.
        function test_every_entry_has_its_icon_and_one_indent() {
            for (const compact of [false, true]) {
                const menu = made([], compact)
                menu.popup(root, 10, 10)
                tryVerify(() => menu.opened)
                checkShown(menu, "compact " + compact)
                let padding = -1
                for (let i = 0; i < menu.count; ++i) {
                    const line = menu.itemAt(i)
                    verify(line.icon.name !== "", (line.subMenu ? line.subMenu.objectName : line.objectName) + " has its icon")
                    if (padding < 0)
                        padding = line.leftPadding
                    compare(line.leftPadding, padding, (line.subMenu ? line.subMenu.objectName : line.objectName) + ": the one indent")
                }
                verify(padding === menu.lineIndent)
                menu.close()
            }
        }

        function test_the_page_s_type_comes_first_with_its_ways_and_is_not_repeated() {
            const menu = made(["note"], false)
            const all = names(menu)
            // A line on today's page is a way of a note, never a type of its own (bullet journal 15o).
            compare(all.slice(0, 4), ["new:note-written", "new:memo", "new:day-line", "newFilet"])
            verify(all.indexOf("newSub:note") < 0, "the page's type is not repeated below")
            compare(all.length, menu.types.length - 1 + 4)
            const letters = names(made(["letter"], false))
            compare(letters.slice(0, 4), ["new:letter-write", "new:letter-received", "new:form", "newFilet"], "the letter to write first, the PDF form to fill with it")
            // A contact typed, or a place's card made from the map (places §4): two ways, data alone.
            const contacts = names(made(["contact"], false))
            compare(contacts.slice(0, 3), ["new:contact-card", "new:contact-place", "newFilet"])
            const bookmarks = names(made(["bookmark"], false))
            compare(bookmarks.slice(0, 3), ["new:bookmark-web", "new:bookmark-file", "newFilet"])
            const tasks = names(made(["task"], false))
            compare(tasks.slice(0, 2), ["new:task", "newFilet"])
            verify(tasks.indexOf("new:task", 1) < 0)
            const budgets = names(made(["invoice", "movement", "budget"], false))
            compare(budgets.slice(0, 4), ["new:invoice", "new:movement", "new:budget", "newFilet"], "the tab's type, then the page's two others")
        }

        // A phone's bookmark: its way from a file is hidden (backend.rs, `hide_what_has_no_page`),
        // so the type is its one line; every other type keeps its ways.
        function test_a_way_hidden_leaves_the_type_its_one_line() {
            const types = Qt.createComponent(Qt.resolvedUrl("../../qml/NewTypes.qml")).createObject(root, { features: JSON.stringify({ hidden: { kinds: ["bookmark-file"], places: [] } }) })
            const mark = types.typeOf("bookmark")
            compare([mark.kind, mark.words, mark.ways], ["bookmark", "new-bookmark", undefined])
            verify(types.offered.indexOf(mark) >= 0, "offered still")
            compare(types.typeOf("note").ways.length, 3)
            types.features = JSON.stringify({ hidden: { kinds: ["bookmark"], places: [] } })
            verify(!types.offered.some(t => t.kind === "bookmark"))
            types.destroy()
        }

        function test_a_type_with_ways_is_a_submenu_with_the_same_words() {
            const menu = made(["task"], false)
            let sub = null
            for (let i = 0; i < menu.count; ++i)
                if (menu.itemAt(i).subMenu && menu.itemAt(i).subMenu.objectName === "newSub:note")
                    sub = menu.itemAt(i).subMenu
            verify(sub)
            compare(sub.title, "new-note")
            compare(sub.count, 3)
            compare(sub.itemAt(0).objectName, "new:note-written")
            compare(sub.itemAt(0).text, "new-note-written", "a way has one name, hoisted or in its submenu")
            compare(sub.itemAt(1).objectName, "new:memo")
            compare(sub.itemAt(2).objectName, "new:day-line")
            compare(sub.itemAt(2).text, "new-note-day")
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


        // Every line drawn by the menu's one list: shown, in order, none under another.
        function checkShown(menu, tag) {
            const list = menu.contentItem
            // The list lays its lines out at its next frame after it opens.
            tryVerify(() => {
                for (let i = 0; i < menu.count; ++i)
                    if (menu.itemAt(i).parent !== list.contentItem)
                        return false
                return true
            }, 1000, tag + ": every line laid out by the menu's list")
            let bottom = -1
            for (let i = 0; i < menu.count; ++i) {
                const line = menu.itemAt(i)
                verify(line.visible, tag + ": line " + i + " (" + line.objectName + ") shown")
                compare(line.parent, list.contentItem, tag + ": line " + i + " in the menu's list")
                verify(line.y >= bottom - 0.5, tag + ": line " + i + " under the one before")
                bottom = line.y + line.height
            }
        }

        function test_every_line_shows_and_stays_under_the_pointer() {
            for (const hoisted of [[], ["task"], ["note"]]) {
                const menu = made(hoisted, false)
                menu.popup(root, 10, 10)
                tryVerify(() => menu.opened)
                checkShown(menu, "open " + hoisted)
                const places = []
                for (let i = 0; i < menu.count; ++i)
                    places.push(menu.itemAt(i).y)
                for (let i = 0; i < menu.count; ++i) {
                    const line = menu.itemAt(i)
                    mouseMove(line, line.width / 2, line.height / 2)
                    // The line under the pointer, and every other, where they were.
                    for (let j = 0; j < menu.count; ++j) {
                        verify(menu.itemAt(j).visible, "hovering " + i + ", line " + j + " still shown")
                        compare(menu.itemAt(j).y, places[j], "hovering " + i + ", line " + j + " in its place")
                    }
                    if (line.subMenu) {
                        // Its submenu opens under the pointer; it is closed again before the next line.
                        line.subMenu.close()
                        tryVerify(() => !line.subMenu.visible)
                    }
                }
                verify(menu.opened)
                menu.close()
            }
        }

        // Each line, clicked, makes its type and closes the menu; a way through its submenu.
        function test_a_click_on_each_line_makes_its_type() {
            const probe = made(["task"], false)
            const count = probe.count
            for (let i = 0; i < count; ++i) {
                const menu = made(["task"], false)
                menu.popup(root, 10, 10)
                tryVerify(() => menu.opened)
                checkShown(menu, "line " + i)
                const line = menu.itemAt(i)
                if (line.objectName === "newFilet") {
                    menu.close()
                    continue
                }
                if (!line.subMenu) {
                    shell.made = []
                    mouseClick(line, line.width / 2, line.height / 2)
                    compare(shell.made, [line.objectName.slice(4)], "line " + i + " makes its type")
                    tryVerify(() => !menu.visible, 1000, "line " + i + " closes the menu")
                    continue
                }
                const sub = line.subMenu
                for (let w = 0; w < sub.count; ++w) {
                    if (!menu.opened) {
                        menu.popup(root, 10, 10)
                        tryVerify(() => menu.opened)
                        checkShown(menu, "again")
                    }
                    mouseClick(line, line.width / 2, line.height / 2)
                    tryVerify(() => sub.opened, 1000, sub.objectName + " opens on a click")
                    checkShown(sub, sub.objectName)
                    const way = sub.itemAt(w)
                    shell.made = []
                    // The pointer over the way first, as a hand moves it (a press straight from the
                    // entry to a third way lands before the submenu takes the pointer).
                    mouseMove(way, way.width / 2, way.height / 2)
                    wait(50)
                    mouseClick(way, way.width / 2, way.height / 2)
                    compare(shell.made, [way.objectName.slice(4)], sub.objectName + ": way " + w + " makes its type")
                    tryVerify(() => !sub.visible && !menu.visible, 1000, "the way closes both menus")
                }
            }
        }

        // On a phone: a press unfolds an entry's ways in place, a press on a way makes it.
        function test_on_a_phone_a_press_unfolds_then_makes() {
            const menu = made(["task"], true)
            menu.popup(root, 10, 10)
            tryVerify(() => menu.opened)
            let at = -1
            for (let i = 0; i < menu.count; ++i)
                if (menu.itemAt(i).objectName === "newFold:bookmark")
                    at = i
            verify(at > 0)
            checkShown(menu, "phone")
            mouseClick(menu.itemAt(at), 20, menu.itemAt(at).height / 2)
            tryVerify(() => menu.opened && menu.count > at + 2 && menu.itemAt(at + 2).objectName === "new:bookmark-file", 1000, "its ways unfold, the menu stays")
            checkShown(menu, "unfolded")
            const way = menu.itemAt(at + 2)
            mouseClick(way, 20, way.height / 2)
            compare(shell.made, ["bookmark-file"])
            tryVerify(() => !menu.visible)
        }

        // A file of the window's, as text.
        function read(path) {
            const file = new XMLHttpRequest()
            file.open("GET", Qt.resolvedUrl(path), false)
            file.send()
            return file.responseText
        }

        // The routes of main.qml's `newThing`, one per branch: the kinds its condition names
        // and its code.
        function routes() {
            const main = read("../../qml/main.qml")
            const start = main.indexOf("    function newThing(kind) {")
            verify(start >= 0, "main.qml has newThing")
            const body = main.slice(start, main.indexOf("\n    }\n", start))
            return body.split(/\n        (?:\} else )?if \(/).slice(1).map(part => {
                const open = part.indexOf("{\n")
                const kinds = []
                const condition = part.slice(0, open)
                const named = /kind === "([a-z-]+)"/g
                for (let m = named.exec(condition); m !== null; m = named.exec(condition))
                    kinds.push(m[1])
                return { kinds: kinds, code: part.slice(open + 2) }
            })
        }

        // A phone's places stand over the page until they are put away: whatever « Nouveau » makes,
        // they go first, or the form would open under them and lose what is typed.
        function test_the_places_go_before_anything_is_made() {
            const main = read("../../qml/main.qml")
            const start = main.indexOf("    function newThing(kind) {")
            const body = main.slice(main.indexOf("{", start) + 1, main.indexOf("\n    }\n", start))
            // The window's own function, every name it uses answered by a stand-in.
            const kinds = []
            for (const type of made([], false).types)
                for (const way of type.ways || [type])
                    kinds.push(way.kind)
            verify(kinds.length > 15, kinds.join())
            for (const kind of kinds) {
                const shownAt = []
                const window = { placesOpen: true, page: 17 }
                const act = name => () => { shownAt.push(name + ":" + window.placesOpen); return { begin: act("begin"), edit: act("edit") } }
                const cards = { leaveTask: () => {}, startNewTask: act("task"), startNewEvent: act("event"), startNew: act("card"), show: act("card") }
                for (const name of ["compose", "makeInvoiceDraft", "askNeed", "fillForm"])
                    window[name] = act(name)
                window.bookmarksFolder = () => ""
                window.inventoryShown = () => false
                window.lettersPage = { place: "/letters", writeLetter: act("letter"), addScan: act("scan") }
                const tasks = { startNew: act("task"), startRoutine: act("routine"), startLine: act("line") }
                window.tasksPage = tasks
                const notes = { startNew: act("note"), startMemo: act("memo") }
                const later = { callLater: run => run() }
                new Function("kind", "window", "cardHost", "tasksPage", "notesPage", "placeSearch", "ruleEditor", "sioul", "Qt", body.replace(/ as [A-Z][A-Za-z]+/g, ""))(kind, window, cards, tasks, notes, { now: act("search") }, { now: act("rule") }, { text: k => k }, later)
                verify(shownAt.length > 0, kind + " makes something")
                verify(shownAt.every(said => said.endsWith(":false")), kind + " opens once the places are away: " + shownAt)
                compare(window.placesOpen, false, kind)
            }
        }

        // Card-unity step 14 (creation design, question 3): every kind of « Nouveau » that has a
        // card opens it where you are, `window.page` unchanged. Those written in their page keep
        // it, each named with why; one that stops changing page leaves this list, which only
        // shrinks.
        function test_every_card_opens_where_you_are() {
            const inTheirPage = {
                // What Sioul offers (fifty routines taken with one press) lives in Tasks ▸ Routines.
                "routine": "the offer",
                // A note is written in Notes, beside its list (card-unity §3.5); a memo is recorded there.
                "note-written": "the note", "memo": "the recorder",
                // A line of today's page, in Tasks ▸ « La journée ».
                "day-line": "the day's page",
                // Editors, not cards: an invoice's draft in Money, a letter's editor and scan in Letters.
                "invoice": "the draft's editor", "letter-write": "the letter's editor", "letter-received": "the scan"
            }
            const leaves = []
            for (const type of made([], false).types)
                for (const way of type.ways || [type])
                    leaves.push(way.kind)
            const all = routes()
            // An invoice's draft is made off the window's thread and its editor opened on the answer
            // (`window.makeInvoiceDraft`, `invoiceDraftHeard`): it changes page then.
            // Every page opener of the window (main.qml), so that a later route through one of them
            // never passes as « opens where you are » (review 65 R65-4).
            const pageChanged = /window\.page\s*=(?!=)|window\.open(InvoiceDraft|Invoice|Project|Supply|Site|Page|Person|Note|Contact|Letter|Mail|Draft|Task|Texts|AgendaSetup|Client)\(|window\.makeInvoiceDraft\(/
            for (const kind of leaves) {
                const route = all.find(r => r.kinds.indexOf(kind) >= 0)
                verify(route !== undefined, kind + " has its route")
                if (inTheirPage[kind] !== undefined) {
                    verify(pageChanged.test(route.code), kind + " no longer changes page: out of the list (" + inTheirPage[kind] + ")")
                    continue
                }
                verify(!pageChanged.test(route.code), kind + " opens where you are, the page unchanged:\n" + route.code)
                verify(/cardHost\.|window\.compose\(|placeSearch|window\.fillForm\(/.test(route.code), kind + " opens its card or its own window")
            }
            for (const kind in inTheirPage)
                verify(leaves.indexOf(kind) >= 0, kind + " is a kind of « Nouveau »")
            // A contact: its side card where you are (card-unity step 13e).
            const contact = all.find(r => r.kinds.indexOf("contact-card") >= 0).code
            verify(contact.indexOf("cardHost.startNew(\"contact\"") >= 0, contact)
            // A task: the host's card off Tasks; Tasks' own way on Tasks.
            const task = all.find(r => r.kinds.indexOf("task") >= 0).code
            verify(task.indexOf("cardHost.startNewTask(null)") >= 0 && /window\.page === 1\b/.test(task), task)
        }

    }
}
