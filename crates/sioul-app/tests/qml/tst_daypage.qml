// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Tasks ▸ « La journée », the page one writes on (DayPage.qml; bullet journal
// 15o), on a stand-in for Sioul: what Sioul places on the day above the lines
// written, an earlier written day above them; Enter writes a line on the day
// shown, off the window's thread (`dayWrite`), and the page reads itself again
// when its write is told; the two buttons say beforehand what they would make
// once words are typed; the first line ever asks once where the days go, and
// the line waits for the answer; a line's menu strikes it, naming the line it
// means and the words seen; a tied line opens its card; the clock is a filter
// (square), the field writes for the day shown. Invented lines.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml" as App

Item {
    id: root

    width: 900
    height: 700

    App.Theme {
        id: testTheme
    }

    readonly property var page: ({
        date: "2026-12-23", title: "Today, Wednesday 23 December", today: true,
        placed: [{ kind: "event", uri: "sioul:event/zz-dentist", key: "/c/zz-dentist.ics", title: "Zz dentist", start: 1798016400, all_day: false, done: false },
                 { kind: "task", uri: "sioul:task/zz-bin", key: "zz-bin", title: "Zz take the bin out", start: 0, all_day: false, done: false }],
        lines: [{ at: 3, was: "- Zz the plumber comes", words: "Zz the plumber comes", link: "", struck: false, kind: "line", done: false, key: "", start: 0 },
                { at: 4, was: "- [Zz call](sioul:task/zz-call)", words: "Zz call the bank", link: "sioul:task/zz-call", struck: false, kind: "task", done: true, key: "zz-call", start: 0 }],
        earlier: [{ date: "2026-12-21", title: "Monday 21 December", lines: [{ at: 3, was: "- Zz batteries", words: "Zz batteries", link: "", struck: false, kind: "line", done: false, key: "", start: 0 }] }],
        more: false, folder_said: true, proposed: "", enter: "line", problem: ""
    })

    QtObject {
        id: mock

        property var asked: []
        property var writes: []
        property var settings: []
        property var views: ({})
        property string pageText: JSON.stringify(root.page)

        signal answered(string key, string answer)
        signal tasksChanged()

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function ask(kind, args) {
            mock.asked = mock.asked.concat([kind + " " + args])
            return kind === "day-page" ? mock.pageText : ""
        }
        function dayWrite(order) { mock.writes = mock.writes.concat([JSON.parse(order)]) }
        function setSetting(key, value) {
            mock.settings = mock.settings.concat([[key, value]])
            return ""
        }
        function viewText(name) { return mock.views[name] || "" }
        function setViewText(name, value) {
            const views = Object.assign({}, mock.views)
            views[name] = value
            mock.views = views
        }
    }

    QtObject {
        id: shell

        property var opened: []

        function openThing(item) { shell.opened = shell.opened.concat([item]) }
    }

    Component {
        id: pageComponent

        App.DayPage {
            anchors.fill: parent
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    TestCase {
        name: "DayPage"
        when: windowShown

        function init() {
            mock.asked = []
            mock.writes = []
            mock.settings = []
            mock.views = ({})
            mock.pageText = JSON.stringify(root.page)
            shell.opened = []
        }

        function made() {
            const page = createTemporaryObject(pageComponent, root)
            verify(page)
            waitForRendering(page)
            return page
        }

        // An object by its name among an item's children, its resources (menus and dialogs are
        // popups, outside the tree of children) and their contents.
        function find(item, name, seen) {
            seen = seen || []
            if (!item || seen.indexOf(item) >= 0)
                return null
            seen.push(item)
            if (item.objectName === name)
                return item
            for (const list of [item.children, item.data, item.contentData]) {
                if (!list)
                    continue
                for (let i = 0; i < list.length; ++i) {
                    const found = find(list[i], name, seen)
                    if (found)
                        return found
                }
            }
            if (item.contentItem && item.contentItem !== item)
                return find(item.contentItem, name, seen)
            return null
        }

        // What Sioul places comes before the lines, an earlier written day above them all.
        function test_the_page_places_the_day_above_the_lines_written() {
            const page = made()
            compare(mock.asked[0], "day-page " + JSON.stringify({ date: "", earlier: 7, folder: "" }), "read off the window's thread, today, seven days before")
            const types = page.rows.map(r => r.type + ":" + (r.type === "placed" ? r.key : r.date))
            compare(types, ["head:2026-12-21", "line:2026-12-21", "head:2026-12-23", "placed:/c/zz-dentist.ics", "placed:zz-bin", "line:2026-12-23", "line:2026-12-23"])
            compare(find(page, "dayTitle").text, "Today, Wednesday 23 December")
            verify(!find(page, "dayToday").visible, "today: no button back to today")
            verify(find(page, "dayHours").chooses === true, "the clock chooses what is shown: a filter, square")
            compare(find(page, "dayField").placeholderText, "day-write")
        }

        // Enter writes a plain line on the day shown, and the page reads itself again once told.
        function test_enter_writes_a_line_and_the_page_reads_again() {
            const page = made()
            const field = find(page, "dayField")
            field.forceActiveFocus()
            field.text = "Zz buy bread"
            keyClick(Qt.Key_Return)
            compare(mock.writes.length, 1)
            compare([mock.writes[0].action, mock.writes[0].at, mock.writes[0].words, mock.writes[0].date, mock.writes[0].folder], ["add", -1, "Zz buy bread", "2026-12-23", ""])
            compare(field.text, "", "the field is free again")
            const before = mock.asked.length
            mock.answered("day-written " + mock.writes[0].token, JSON.stringify({ problem: "" }))
            compare(mock.asked.length, before + 1, "read again")
        }

        // Words typed: two buttons, their words said beforehand from the answer, each making its kind.
        function test_the_two_buttons_say_what_they_would_make() {
            const page = made()
            const field = find(page, "dayField")
            field.text = "Zz dentist thursday 14:00"
            const task = find(page, "dayMakeTask")
            const event = find(page, "dayMakeEvent")
            verify(task.visible && event.visible)
            mock.answered("day-offer x", JSON.stringify({ words: "Zz dentist thursday 14:00", task: "Task Thursday", event: "Appointment Thursday, 14:00" }))
            compare(task.text, "Task Thursday")
            compare(event.text, "Appointment Thursday, 14:00")
            mock.answered("day-offer y", JSON.stringify({ words: "older words", task: "Task", event: "Appointment" }))
            compare(task.text, "Task Thursday", "an answer for other words is not taken")
            mouseClick(event)
            compare(mock.writes[0].action, "event")
            compare(mock.writes[0].words, "Zz dentist thursday 14:00")
            field.text = ""
            verify(!task.visible, "no words: no buttons")
        }

        // The very first line asks where the days go; the line waits, then goes with the folder.
        function test_the_first_line_asks_the_folder_once() {
            mock.pageText = JSON.stringify(Object.assign({}, root.page, { folder_said: false, proposed: "Daily" }))
            const page = made()
            const field = find(page, "dayField")
            field.forceActiveFocus()
            field.text = "Zz first"
            keyClick(Qt.Key_Return)
            compare(mock.writes.length, 0, "the line waits for the folder")
            const dialog = find(page, "dayFolderDialog")
            tryVerify(() => dialog.opened)
            compare(find(dialog, "dayFolder").text, "Daily", "Obsidian's folder proposed")
            dialog.accept()
            compare(mock.settings, [["days_folder", JSON.stringify("Daily")]])
            compare(mock.writes.length, 1)
            compare([mock.writes[0].words, mock.writes[0].folder], ["Zz first", "Daily"])
            field.text = "Zz second"
            field.forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(mock.writes.length, 2, "asked once")
            // Until the settings hold it, every write and every reading carries the folder told (review 28 R28-14).
            compare(mock.writes[1].folder, "Daily", "the second line too, while the settings' writer has not saved")
            page.load()
            verify(mock.asked[mock.asked.length - 1].indexOf('"folder":"Daily"') > 0, mock.asked[mock.asked.length - 1])
            mock.pageText = JSON.stringify(Object.assign({}, root.page, { folder_said: true, folder_kept: true }))
            page.load()
            page.load()
            verify(mock.asked[mock.asked.length - 1].indexOf('"folder":""') > 0, "the settings hold it: no longer sent")
        }

        // Review 28 R28-9: the folder's question cancelled, the words typed are still in the field.
        function test_cancelling_the_folder_question_keeps_the_line() {
            mock.pageText = JSON.stringify(Object.assign({}, root.page, { folder_said: false, proposed: "Daily" }))
            const page = made()
            const field = find(page, "dayField")
            field.forceActiveFocus()
            field.text = "Zz call the mutual"
            keyClick(Qt.Key_Return)
            const dialog = find(page, "dayFolderDialog")
            tryVerify(() => dialog.opened)
            dialog.reject()
            compare(mock.writes.length, 0, "nothing written")
            compare(field.text, "Zz call the mutual", "the words are back in the field")
        }

        // A line's menu strikes it, naming its line in the file and the words seen; a tied line opens its card.
        function test_a_line_is_struck_by_its_menu_and_a_tied_line_opens() {
            const page = made()
            page.menuFor(page.rows[5], page)
            const strike = find(page, "dayStrike")
            verify(strike)
            strike.triggered()
            compare([mock.writes[0].action, mock.writes[0].at, mock.writes[0].was], ["strike", 3, "- Zz the plumber comes"])
            page.openRow(page.rows[6])
            compare(shell.opened[0].kind, "task")
            compare(shell.opened[0].key, "zz-call")
        }

        // A past day's plain line can be taken up today; the old one stays.
        function test_a_past_line_is_taken_up_today() {
            const page = made()
            page.menuFor(page.rows[1], page)
            const again = find(page, "dayAgain")
            verify(again && again.visible, "offered for a past day's line")
            again.triggered()
            compare([mock.writes[0].action, mock.writes[0].words, mock.writes[0].date], ["again", "Zz batteries", "2026-12-21"])
            page.menuFor(page.rows[5], page)
            verify(!find(page, "dayAgain").visible, "not for today's own lines")
        }

        // Another day: the field says which day it writes for, and a way back to today shows.
        function test_another_day_says_its_day_in_the_field() {
            mock.pageText = JSON.stringify(Object.assign({}, root.page, { date: "2026-12-24", title: "Tomorrow, Thursday 24 December", today: false }))
            const page = made()
            compare(find(page, "dayField").placeholderText, "day-write-for:Tomorrow, Thursday 24 December")
            verify(find(page, "dayToday").visible)
        }
    }
}
