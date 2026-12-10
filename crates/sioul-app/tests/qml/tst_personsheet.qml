// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A person's sheet (PersonSheet.qml) after a block and its Undo (review R4
// of 28 November 2026): an open sheet reads itself again at each Undo
// (`personPutBack`), a second one too, and never at another status line,
// which keeps the sheet's own line ("… taken off Always through"). Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "cardcheck.js" as CardCheck

Item {
    id: root

    width: 600
    height: 700

    Theme {
        id: testTheme
    }

    // A stand-in for Sioul: the sheet as Rust gives it, its reads counted.
    QtObject {
        id: mock

        property string status: ""
        property int reads: 0
        property string who: "neutral"

        signal personPutBack

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + value
        }
        function sheetOf(note) {
            return { title: "How Ann reaches you", name: "Ann", who: mock.who, said: "", choice: mock.who, choices: [{ value: "neutral", label: "Your contacts" }, { value: "blocked", label: "Blocked" }], own: [], always: false, always_help: "", lines: [], note: note, calls_title: "", calls: [], texts_title: "", texts: [] }
        }
        function personSheet(key, addresses) {
            mock.reads += 1
            return JSON.stringify(mock.sheetOf(""))
        }
        function personSheetChange(key, addresses, verb, value) {
            mock.who = value
            return JSON.stringify({ sheet: mock.sheetOf("Ann is taken off Always through."), line: "Ann: blocked." })
        }
    }

    TestCase {
        name: "PersonSheet"
        when: windowShown

        function test_an_undo_reads_the_sheet_again_and_nothing_else_does() {
            const component = Qt.createComponent("../../qml/PersonSheet.qml")
            verify(component.status === Component.Ready, component.errorString())
            const sheet = component.createObject(root, { sioul: mock, theme: testTheme })
            verify(sheet !== null)
            sheet.ask("ann.vcf", "")
            tryCompare(sheet, "opened", true)
            compare(mock.reads, 1)
            sheet.change("list", "blocked")
            compare(sheet.shown.who, "blocked")
            compare(sheet.shown.note, "Ann is taken off Always through.")
            // Another status line: the sheet keeps its own line, read nothing again.
            mock.status = "Synced at 10:02."
            compare(mock.reads, 1)
            compare(sheet.shown.note, "Ann is taken off Always through.")
            // Undo: read again, as the lists now say.
            mock.who = "neutral"
            mock.personPutBack()
            compare(mock.reads, 2)
            compare(sheet.shown.who, "neutral")
            // Blocked again, then a second Undo (the same status line, "Undone."): read again too.
            sheet.change("list", "blocked")
            compare(sheet.shown.who, "blocked")
            mock.who = "neutral"
            mock.personPutBack()
            compare(mock.reads, 3)
            compare(sheet.shown.who, "neutral")
            sheet.close()
            sheet.destroy()
        }

        // The sheet closes by its ✕ at its top right (DialogHead.qml): no foot of Close alone.
        function test_the_sheet_closes_by_its_cross() {
            const component = Qt.createComponent("../../qml/PersonSheet.qml")
            verify(component.status === Component.Ready, component.errorString())
            const sheet = component.createObject(root, { sioul: mock, theme: testTheme })
            sheet.ask("ann.vcf", "")
            tryCompare(sheet, "opened", true)
            compare(sheet.header.children[0].text, "How Ann reaches you", "its title in its head")
            compare(CardCheck.problems(sheet.contentItem.parent, { body: sheet.contentItem }), [])
            CardCheck.all(sheet.header, c => c.visible === true && CardCheck.cross(c, "ui-close"))[0].clicked()
            tryCompare(sheet, "visible", false)
            sheet.destroy()
        }
    }
}
