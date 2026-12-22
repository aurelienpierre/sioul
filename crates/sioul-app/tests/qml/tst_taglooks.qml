// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Tags' looks (docs/looks.md): the chip every list shows (TagChip.qml),
// monochrome and without an icon by default; the one editing block
// (TagLookEditor.qml) and the categories' block that opens it
// (TagLooksSettings.qml), at a phone's width and a computer's; another
// type's block, its own set of tags; the field a paper's and a letter's
// tags are written in (TagField.qml). A stand-in
// for Sioul keeps the looks as the shared settings would and gives them back
// to the theme. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1280
    height: 800

    Theme {
        id: testTheme
    }

    // Made up: no real tag of anyone's.
    QtObject {
        id: mock

        property var asked: []
        // The agenda's days as the window gives them (`agenda`): an event with two categories, one a task's too.
        property string agenda: JSON.stringify({ days: [{ date: "2026-10-05", comes: { rows: [{ item: { kind: "event", title: "Check-up" }, detail: { categories: ["Dentist", "garden"] } }] } }] })

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        // What a task's card offers (`work::task_choices`, the invokable `task_card_choices`):
        // {projects, kinds, categories}, the categories tasks use.
        function taskCardChoices() {
            return JSON.stringify({ projects: [], kinds: [], categories: ["Errands", "Garden"] })
        }
        // The time dialog's list of tasks (`projects::task_choices`): an array, no categories.
        // The block once called it by mistake (F-SA3): it must not list from it.
        function taskChoices(keep) {
            return JSON.stringify([{ uid: "t1", title: "Water the plants", project: "" }])
        }
        // Each type's own tags in use (`work::tags_in_use`).
        function tagsInUse(kind) {
            return JSON.stringify(kind === "note" ? ["recipes", "school"] : [])
        }
        function iconSearch(query) {
            return query === "bank" ? JSON.stringify([{ name: "view-bank", folder: "actions", coloured: false }, { name: "view-bank-add", folder: "actions", coloured: false }]) : "[]"
        }
        // As the settings would: kept, and given back to the theme (`tag_looks`).
        function setTagLook(kind, name, icon, colour) {
            mock.asked = mock.asked.concat([[kind, name, icon, colour]])
            const looks = JSON.parse(JSON.stringify(testTheme.tagLooks || {}))
            looks[kind] = looks[kind] || {}
            const key = testTheme.tagKey(kind, name)
            if (icon === "" && colour === "")
                delete looks[kind][key]
            else
                looks[kind][key] = { icon: icon, colour: colour, coloured: false }
            testTheme.tagLooks = looks
            return ""
        }
    }

    Component {
        id: chipComponent

        TagChip {
            theme: testTheme
            kind: "category"
            name: "Errands"
        }
    }

    Component {
        id: editorComponent

        TagLookEditor {
            sioul: mock
            theme: testTheme
            kind: "category"
            name: "Errands"
            width: 400
        }
    }

    Component {
        id: blockComponent

        TagLooksSettings {
            sioul: mock
            theme: testTheme
            kind: "category"
        }
    }

    Component {
        id: fieldComponent

        TagField {
            sioul: mock
            theme: testTheme
            kind: "paper"
            width: 400
        }
    }

    TestCase {
        name: "TagLooks"
        when: windowShown

        function named(item, name) {
            if (item === null || item === undefined)
                return null
            if (item.objectName === name)
                return item
            const kids = (item.children || []).concat(item.contentItem && item.contentItem !== item ? [item.contentItem] : [])
            for (let i = 0; i < kids.length; ++i) {
                const found = named(kids[i], name)
                if (found !== null)
                    return found
            }
            return null
        }

        function init() {
            testTheme.tagLooks = ({})
            mock.asked = []
        }

        // No look: its name alone, in the text's colour, its edge the theme's line.
        function test_a_tag_is_monochrome_without_an_icon_by_default() {
            const chip = createTemporaryObject(chipComponent, root)
            verify(!named(chip, "tagIcon").visible, "no icon")
            compare(chip.tint, testTheme.text, "the text's colour")
            compare(chip.border.color, testTheme.line)
        }

        // A look: the icon before the name, the colour on the edge and the name; a
        // palette's colour drawn as this theme's accent; the same look whatever the case.
        function test_a_look_shows_its_icon_and_colour() {
            testTheme.tagLooks = ({ category: { errands: { icon: "package", colour: "#0072b2", coloured: false } } })
            const chip = createTemporaryObject(chipComponent, root, { name: "ERRANDS" })
            verify(named(chip, "tagIcon").visible)
            compare(String(named(chip, "tagIcon").source), "qrc:/tags/package.svg")
            compare(chip.tint, Qt.color(testTheme.accents[0]))
        }

        // The block: icons found by words, one chosen, "No icon"; the colour off,
        // then a palette's; each written at once.
        function test_the_editing_block_writes_each_choice() {
            const editor = createTemporaryObject(editorComponent, root)
            const search = named(editor, "lookSearch")
            search.text = "bank"
            editor.search()
            tryVerify(() => named(editor, "lookIcon:view-bank") !== null)
            named(editor, "lookIcon:view-bank").clicked()
            compare(mock.asked[0], ["category", "Errands", "view-bank", ""])
            compare(editor.icon, "view-bank")
            verify(!named(editor, "lookColour").checked, "the colour off by default")
            named(editor, "lookColour").toggle()
            named(editor, "lookColour").toggled()
            tryVerify(() => named(editor, "lookSwatch:2") !== null && named(editor, "lookSwatch:2").visible)
            named(editor, "lookSwatch:2").clicked()
            compare(mock.asked[1], ["category", "Errands", "view-bank", testTheme.tagPalette[2]])
            named(editor, "lookNoIcon").clicked()
            compare(mock.asked[2], ["category", "Errands", "", testTheme.tagPalette[2]])
        }

        // Tasks ⚙ and Agenda ⚙'s block, on a phone and a computer: the categories in
        // use, each with "Icon and colour…", which opens the one editing block.
        function test_the_categories_block_opens_the_editor_at_both_widths() {
            for (const width of [412, 1280]) {
                const block = createTemporaryObject(blockComponent, root, { width: width })
                tryVerify(() => named(block, "tagLooksRow:Errands") !== null && named(block, "tagLooksRow:Garden") !== null)
                const edit = named(block, "tagLooksEdit:Garden")
                verify(edit.x + edit.width <= width + 1, "within the width: " + width)
                edit.clicked()
                let dialog = null
                for (let i = 0; i < block.data.length; ++i) {
                    if (block.data[i] && block.data[i].objectName === "tagLookDialog")
                        dialog = block.data[i]
                }
                verify(dialog !== null)
                tryCompare(dialog, "opened", true)
                compare(dialog.name, "Garden")
                verify(named(dialog.contentItem, "lookSearch") !== null, "the one editing block")
                dialog.close()
                tryCompare(dialog, "visible", false)
            }
        }
    
        // F-SA3: Tasks ⚙ / Agenda ⚙ ▸ Catégories listed only the categories with a look,
        // never those tasks use: it read `taskChoices` (an array of tasks, no `categories`).
        function test_the_categories_block_lists_the_categories_tasks_use() {
            const block = createTemporaryObject(blockComponent, root, { width: 412 })
            block.read()
            compare(block.inUse.slice(0, 2), ["Errands", "Garden"], "the tasks' categories, read from a task card's choices (the events' after them)")
            tryVerify(() => named(block, "tagLooksRow:Errands") !== null && named(block, "tagLooksRow:Garden") !== null)
        }

        // Each function the mock stands in for is a real invokable of the window's backend
        // (src/backend.rs, its snake_case name under #[qinvokable]), and each one these files
        // call is in the mock: a renamed or a wrong invokable fails here, not in the window.
        function test_the_mock_names_the_backend_s_real_invokables() {
            const read = path => {
                const file = new XMLHttpRequest()
                file.open("GET", Qt.resolvedUrl(path), false)
                file.send()
                return file.responseText
            }
            const backend = read("../../src/backend.rs")
            verify(backend.length > 100000, "the backend read")
            const snake = name => name.replace(/[A-Z]/g, c => "_" + c.toLowerCase())
            const called = {}
            for (const name of ["TagLooksSettings.qml", "TagLookEditor.qml", "TagField.qml"]) {
                const source = read("../../qml/" + name)
                const found = /\bsioul\.([a-z][A-Za-z]*)\(/g
                let match
                while ((match = found.exec(source)) !== null)
                    called[match[1]] = true
            }
            verify(called["taskCardChoices"], "the categories read from a task card's choices")
            verify(!called["taskChoices"], "never from the time dialog's list of tasks")
            for (const name of Object.keys(called)) {
                compare(typeof mock[name], "function", name + ": stood in for by the mock")
                verify(new RegExp("\\bfn " + snake(name) + "\\(self").test(backend), name + ": an invokable of backend.rs (fn " + snake(name) + ")")
            }
            verify(/#\[qinvokable\]\s*fn task_card_choices\(self: &Sioul\) -> QString;/.test(backend), "task_card_choices takes nothing and gives a string")
        }

        // Agenda ⚙'s block: the events' categories as well as the tasks', each
        // once whatever its case (the sync audit of 12 December 2026: an
        // event's category could not be given a look).
        function test_the_categories_block_lists_the_events_categories_too() {
            const block = createTemporaryObject(blockComponent, root, { width: 412 })
            block.read()
            tryVerify(() => named(block, "tagLooksRow:Dentist") !== null)
            compare(block.names, ["Errands", "Garden", "Dentist"])
        }

        // Notes ⚙'s block: the notes' own tags in use, and those given a look,
        // never the categories tasks and events share; the empty line its own.
        function test_each_type_s_block_lists_its_own_tags() {
            testTheme.tagLooks = ({ note: { garden: { icon: "love", colour: "", coloured: false } }, category: { errands: { icon: "package", colour: "", coloured: false } } })
            const block = createTemporaryObject(blockComponent, root, { width: 412, kind: "note" })
            block.read()
            tryVerify(() => named(block, "tagLooksRow:recipes") !== null)
            compare(block.names, ["recipes", "school", "garden"])
            verify(named(block, "tagLooksRow:Errands") === null, "the categories are Tasks ⚙'s")
            const none = createTemporaryObject(blockComponent, root, { width: 412, kind: "letter" })
            none.read()
            compare(none.names, [])
        }

        // A paper's tags being written: typed with commas, added on Enter, each
        // once; × takes one off; what is still typed counts on Save.
        function test_tags_are_written_each_once() {
            testTheme.tagLooks = ({ paper: { car: { icon: "love", colour: "", coloured: false } } })
            const field = createTemporaryObject(fieldComponent, root, { tags: ["Car"] })
            const input = named(field, "tagFieldInput")
            input.text = "home, car , Taxes"
            input.accepted()
            compare(field.tags, ["Car", "home", "Taxes"])
            compare(input.text, "")
            const chips = []
            const flow = named(field, "tagFieldChips")
            for (let i = 0; i < flow.children.length; ++i)
                if (flow.children[i].objectName === "tagChip")
                    chips.push(flow.children[i])
            compare(chips.length, 3)
            compare(chips[0].iconName, "love", "its look in the form too")
            chips[1].removeAsked()
            compare(field.tags, ["Car", "Taxes"])
            input.text = "garage"
            compare(field.written(), "Car, Taxes, garage")
        }
    }
}
