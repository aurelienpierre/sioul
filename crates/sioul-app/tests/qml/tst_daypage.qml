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

        property string status: ""
        property var asked: []
        property var writes: []
        property var settings: []
        property var views: ({})
        property string pageText: JSON.stringify(root.page)
        property string focusSession: ""
        // Sioul keeps no reading yet: `ask` answers "" and the page waits for `answered`,
        // as on every first opening of the real window.
        property bool keepsNothing: false

        signal answered(string key, string answer)
        signal tasksChanged()

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textArgs(key, args) {
            const given = JSON.parse(args)
            return key + ":" + Object.keys(given).map(name => given[name]).join("|")
        }
        function ask(kind, args) {
            mock.asked = mock.asked.concat([kind + " " + args])
            return kind === "day-page" && !mock.keepsNothing ? mock.pageText : ""
        }
        function dayWrite(order) { mock.writes = mock.writes.concat([JSON.parse(order)]) }
        property var statuses: []
        function setTaskStatus(uid, status) {
            mock.statuses = mock.statuses.concat([[uid, status]])
            return ""
        }
        property var moves: []
        function moveInDay(uid, to) { mock.moves = mock.moves.concat([uid + " " + to]) }
        property int planned: 0
        function planAgain() { mock.planned += 1 }
        function notNow(uid) { mock.statuses = mock.statuses.concat([[uid, "not-now"]]) }
        function notToday(uid) { mock.statuses = mock.statuses.concat([[uid, "not-today"]]) }
        function setSetting(key, value) {
            mock.settings = mock.settings.concat([[key, value]])
            return ""
        }
        property var display: ({})
        property int displaysRead: 0
        signal viewDisplaysChanged()
        function reloadViewDisplays() { mock.displaysRead += 1 }
        function viewDisplay(view) { return view === "day" ? JSON.stringify(mock.display) : "{}" }
        function setViewDisplay(view, text) {
            verifyView.view = view
            mock.display = JSON.parse(text)
        }
        function viewText(name) { return mock.views[name] || "" }
        function setViewText(name, value) {
            const views = Object.assign({}, mock.views)
            views[name] = value
            mock.views = views
        }
    }

    QtObject {
        id: verifyView

        property string view: ""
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
            mock.statuses = []
            mock.moves = []
            mock.planned = 0
            mock.settings = []
            mock.views = ({})
            mock.display = ({})
            mock.pageText = JSON.stringify(root.page)
            mock.keepsNothing = false
            shell.opened = []
        }

        function made() {
            const page = createTemporaryObject(pageComponent, root)
            verify(page)
            waitForRendering(page)
            return page
        }

        // TODO 15ed: what was asked before today and is still open, under « D'avant », each with its
        // date; the filter hides it or keeps it alone, kept on this device; nothing from before, no filter.
        function test_what_was_asked_before_today_is_shown_hidden_or_alone() {
            const read = mock.displaysRead
            const without = made()
            verify(mock.displaysRead > read, "the kept choice is read as the page opens")
            verify(!find(without, "dayPassed").visible, "nothing from before: no filter")
            without.destroy()
            const day = JSON.parse(JSON.stringify(root.page))
            day.placed.push({ kind: "task", uri: "sioul:task/zz-laid", key: "zz-laid", title: "Zz laid", start: 1798020000, end: 1798021200, all_day: false, done: false, minutes: 20, asked: "2026-12-20", asked_said: "asked for Sunday" })
            day.before = [{ kind: "task", uri: "sioul:task/zz-form", key: "zz-form", title: "Zz form", start: 0, all_day: false, done: false, minutes: 0, asked: "2026-12-14", asked_said: "asked for Monday 14" }]
            mock.pageText = JSON.stringify(day)
            const page = made()
            const keys = () => page.rows.filter(r => !r.shown).map(r => r.type === "head" ? r.title : r.key || r.words)
            compare(keys(), ["Monday 21 December", "Zz batteries", "/c/zz-dentist.ics", "zz-laid", "zz-bin", "Zz the plumber comes", "zz-call", "day-from-before", "zz-form"])
            compare(page.wordsOf(page.rows.find(r => r.key === "zz-form")), "asked for Monday 14")
            const drop = find(page, "dayPassed")
            verify(drop.visible && !drop.isSet)
            compare(drop.said, "view-filter-passed")
            drop.asked("hidden")
            compare(keys().slice(2), ["/c/zz-dentist.ics", "zz-bin", "Zz the plumber comes", "zz-call"])
            compare(mock.display, { passed: "hidden" })
            compare(verifyView.view, "day")
            verify(drop.visible && drop.isSet, "still offered, to bring them back")
            drop.asked("only")
            compare(keys().slice(2), ["zz-laid", "day-from-before", "zz-form"])
            // An agent set it back.
            mock.display = {}
            mock.viewDisplaysChanged()
            compare(page.passed, "")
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

        // Three tasks the day places, and one done.
        function ordered(more) {
            const task = (key, hour, done) => ({ kind: "task", uri: "sioul:task/" + key, key: key, title: key, start: 1798016400 + hour * 3600, end: 1798016400 + hour * 3600 + 1200, all_day: false, done: done, minutes: 20 })
            return JSON.stringify(Object.assign({}, root.page, { earlier: [], lines: [], placed: [task("zz-done", -1, true), task("zz-a", 1, false), task("zz-b", 2, false), task("zz-c", 3, false)] }, more || {}))
        }

        // The day's order by hand: a grip by each task still to do, dragged over the others.
        function test_a_task_s_grip_changes_its_place_in_the_day() {
            mock.pageText = ordered()
            const page = made()
            verify(!find(page, "dayGrip:zz-done").visible, "a task done keeps its place")
            const grip = find(page, "dayGrip:zz-c")
            verify(grip.visible)
            compare(grip.Accessible.name, "day-order-grip:zz-c")
            const over = (key, part) => {
                const other = find(page, "dayGrip:" + key)
                return other.mapToItem(grip, 0, other.height * part).y
            }
            const go = y => {
                mousePress(grip, 5, grip.height / 2)
                for (let i = 1; i <= 6; ++i)
                    mouseMove(grip, 5, grip.height / 2 + (y - grip.height / 2) * i / 6)
            }
            go(over("zz-b", 0.2))
            compare(page.dragKey, "zz-c")
            verify(!page.dropAt.after && page.rows[page.dropAt.index].key === "zz-b", "a line where it would go")
            mouseRelease(grip, 5, over("zz-b", 0.2))
            compare(mock.moves, ["zz-c before zz-b"])
            compare(page.dragKey, "")
            const first = find(page, "dayGrip:zz-a")
            mousePress(first, 5, first.height / 2)
            mouseMove(first, 5, first.height / 2 + 20)
            mouseMove(first, 5, first.height * 8)
            mouseRelease(first, 5, first.height * 8)
            compare(mock.moves.slice(1), ["zz-a after zz-c"])
            // Pressed and let go in place: nothing, and no card opens.
            mouseClick(grip)
            compare(mock.moves.length, 2)
            compare(shell.opened.length, 0)
            // Another day's order is not set by hand.
            page.take(ordered({ today: false }))
            verify(!find(page, "dayGrip:zz-a").visible)
        }

        // Dropped above an appointment that is over: before the first thing still to come.
        function test_a_drag_over_what_is_over_goes_before_what_is_to_come() {
            const placed = JSON.parse(ordered()).placed
            placed.unshift({ kind: "event", uri: "sioul:event/zz-over", key: "/c/zz-over.ics", title: "Zz over", start: 1798016400, end: 1798018200, all_day: false, done: false })
            mock.pageText = ordered({ placed: placed })
            const page = made()
            const grip = find(page, "dayGrip:zz-c")
            const top = grip.mapFromItem(page, 0, 0).y
            mousePress(grip, 5, grip.height / 2)
            for (let i = 1; i <= 6; ++i)
                mouseMove(grip, 5, grip.height / 2 + (top - grip.height / 2) * i / 6)
            mouseRelease(grip, 5, top)
            compare(mock.moves, ["zz-c before zz-a"])
        }

        // The same by the keyboard and by the menu; « Plan again » in ⋮ once a hand ordered the day.
        function test_keys_and_menu_change_the_place_in_the_day() {
            mock.pageText = ordered()
            const page = made()
            let item = find(page, "dayGrip:zz-b")
            while (item && item.row === undefined)
                item = item.parent
            item.forceActiveFocus()
            keyClick(Qt.Key_Up, Qt.AltModifier)
            keyClick(Qt.Key_Down, Qt.AltModifier)
            compare(mock.moves, ["zz-b earlier", "zz-b later"])
            page.taskMenuFor(page.rows.find(r => r.key === "zz-a"), item)
            find(page, "dayTaskEarlier").triggered()
            find(page, "dayTaskLater").triggered()
            compare(mock.moves.slice(2), ["zz-a earlier", "zz-a later"])
            verify(!find(page, "dayPlanAgain").visible || !page.shown.by_hand)
            page.take(ordered({ by_hand: true }))
            find(page, "dayPlanAgain").triggered()
            compare(mock.planned, 1)
        }

        // The reading comes later than the ask, as on every first opening: the page takes it by
        // the very question it asked, the folder told included, and no answer to another
        // question. Regression of 25 December: R28-14 added the folder to the question and not
        // to the key, every later answer was dropped and the page stayed blank on both devices.
        function test_a_reading_that_comes_later_fills_the_page() {
            mock.keepsNothing = true
            const page = made()
            compare(page.shown, null, "nothing kept yet: the page waits")
            mock.answered("day-page " + JSON.stringify({ date: "", earlier: 7 }), mock.pageText)
            compare(page.shown, null, "an answer to another question is not taken")
            mock.answered(mock.asked[0], mock.pageText)
            verify(page.shown !== null, "the answer to the question asked is taken")
            compare(page.shown.date, "2026-12-23")
            compare(page.rows.filter(r => r.type === "placed").length, 2, "the day's appointment and task shown")
            // A folder told at the first line goes with the next question, and its answer is taken too.
            page.toldFolder = "Zz days"
            const before = mock.asked.length
            mock.answered("day-written 1", "")
            compare(mock.asked.length, before + 1, "the page asks again after its write")
            verify(mock.asked[before].indexOf("Zz days") > 0, "the folder told goes with the question")
            const later = JSON.parse(mock.pageText)
            later.lines = later.lines.concat([{ at: 5, was: "- Zz new line", words: "Zz new line", link: "", struck: false, kind: "line", done: false, key: "", start: 0 }])
            mock.answered(mock.asked[before], JSON.stringify(later))
            compare(page.shown.lines.length, 3, "the line just written shows, not the reading before it")
        }

        // An appointment over several days, placed on each (25 December: a stay from the 25th
        // 16:00 to the 27th 17:00 read « jusqu'à 17:00 » on the 25th, as if it ended that day).
        // The day it begins: its hour, and its end with its day. A day it covers whole: a whole
        // day, first, no hour, its end with its day. The day it ends: no hour, first, its end's hour.
        function test_an_appointment_over_several_days_says_the_day_it_ends() {
            const at = text => new Date(text).getTime() / 1000
            const stay = { kind: "event", uri: "sioul:event/zz-stay", key: "/c/zz-stay.ics", title: "Zz stay", start: at("2026-12-25T16:00:00"), end: at("2026-12-27T17:00:00"), all_day: false, done: false }
            const meal = date => ({ kind: "event", uri: "sioul:event/zz-meal", key: "/c/zz-meal.ics", title: "Zz meal", start: at(date + "T09:00:00"), end: at(date + "T10:00:00"), all_day: false, done: false })
            const pageOf = date => JSON.stringify(Object.assign({}, root.page, { date: date, title: date, today: false, earlier: [], lines: [], placed: [meal(date), stay] }))
            const endDay = new Date(stay.end * 1000).toLocaleDateString(Qt.locale("qt-locale"), "dddd d")
            const order = page => page.rows.filter(r => r.type === "placed").map(r => r.title)
            const stayOf = page => page.rows.find(r => r.key === "/c/zz-stay.ics")

            mock.pageText = pageOf("2026-12-25")
            const page = made()
            compare(page.hourOf(stayOf(page)), "16:00", "the day it begins: its hour")
            compare(page.wordsOf(stayOf(page)), "day-row-until-day:" + endDay + "|17:00", "its end says its day")
            compare(order(page), ["Zz meal", "Zz stay"], "by its hour")

            page.take(pageOf("2026-12-26"))
            compare(stayOf(page).rank, 0, "a day it covers whole: a whole day")
            compare(page.hourOf(stayOf(page)), "", "no hour it began on another day")
            compare(page.wordsOf(stayOf(page)), "day-row-until-day:" + endDay + "|17:00")
            compare(order(page), ["Zz stay", "Zz meal"], "first, as a whole day")

            page.take(pageOf("2026-12-27"))
            compare(page.hourOf(stayOf(page)), "", "the day it ends: no hour of its own")
            compare(page.wordsOf(stayOf(page)), "day-row-until:17:00", "its end's hour, the day being this one")
            compare(order(page), ["Zz stay", "Zz meal"], "first, begun before the day")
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

        // Tasks-availability §6.1 and the decision of 23 December 2026: one list by time.
        // A task at the hour the day lays it, an appointment between two tasks, a written line
        // that starts with an hour among them, then the task the hours do not hold (« – »),
        // then the other lines; a task dated today has its diamond and « avant 19:00 »; a line
        // whose hour changes moves.
        function test_one_list_by_time_with_the_lines_that_start_with_an_hour() {
            const base = 1798016400
            const timed = Object.assign({}, root.page, {
                placed: [{ kind: "event", uri: "sioul:event/zz-dentist", key: "/c/zz-dentist.ics", title: "Zz dentist", start: base + 7200, end: base + 9000, all_day: false, done: false },
                         { kind: "task", uri: "sioul:task/zz-first", key: "zz-first", title: "Zz first", start: base, end: base + 900, all_day: false, done: false, minutes: 15, dated: false, by: 0, put_back: false, fits: true },
                         { kind: "task", uri: "sioul:task/zz-shop", key: "zz-shop", title: "Zz shop", start: base + 18000, end: base + 19800, all_day: false, done: false, minutes: 30, dated: true, by: base + 36000, put_back: true, fits: true },
                         { kind: "task", uri: "sioul:task/zz-unfit", key: "zz-unfit", title: "Zz unfit", start: 0, end: 0, all_day: false, done: false, minutes: 20, dated: true, by: 0, put_back: false, fits: false }],
                lines: [{ at: 3, was: "- 15:00 Zz call the bank", words: "15:00 Zz call the bank", link: "", struck: false, kind: "line", done: false, key: "", start: 0, hour: base + 21600 },
                        { at: 4, was: "- Zz plain", words: "Zz plain", link: "", struck: false, kind: "line", done: false, key: "", start: 0, hour: 0 }]
            })
            mock.pageText = JSON.stringify(timed)
            const page = made()
            const order = () => page.rows.filter(r => r.date === "2026-12-23" || r.type === "placed").filter(r => r.type !== "head").map(r => r.type === "placed" ? r.key : r.words)
            compare(order(), ["zz-first", "/c/zz-dentist.ics", "zz-shop", "15:00 Zz call the bank", "zz-unfit", "Zz plain"])
            const shop = page.rows.find(r => r.key === "zz-shop")
            compare(page.wordsOf(shop), "day-row-by:" + page.clock(base + 36000) + " · day-row-minutes:30 · day-row-later")
            // Its moment said (T7): the same words as Now's fold.
            compare(page.wordsOf(Object.assign({}, shop, { put_back_said: "after Oven, 09:15" })), "day-row-by:" + page.clock(base + 36000) + " · day-row-minutes:30 · after Oven, 09:15")
            // Laid past the hour it is asked by: said on its row.
            compare(page.wordsOf(Object.assign({}, shop, { by: shop.start + 60, put_back: false })), "day-row-past:" + page.clock(shop.start + 60) + " · day-row-minutes:30")
            compare(page.hourOf(page.rows.find(r => r.key === "zz-unfit")), "–", "a task the hours do not hold")
            compare(page.wordsOf(page.rows.find(r => r.key === "/c/zz-dentist.ics")), "day-row-until:" + page.clock(base + 9000))
            // The line's hour changed: it moves.
            timed.lines[0] = Object.assign({}, timed.lines[0], { words: "08:00 Zz call the bank", hour: base - 3600 })
            mock.pageText = JSON.stringify(timed)
            page.load()
            compare(order()[0], "08:00 Zz call the bank")
        }

        // Tasks-availability T8 (§4.6): a day with a task dated today with an hour says in one
        // line whether it fits; a day without, nothing.
        function test_the_head_says_whether_the_hour_holds() {
            mock.pageText = JSON.stringify(Object.assign({}, root.page, { by_hour: "By 18:15: about 1 h 35 of steps, 2 h 40 of room." }))
            const page = made()
            const line = find(page, "dayByHour")
            verify(line.visible)
            compare(line.text, "By 18:15: about 1 h 35 of steps, 2 h 40 of room.")
            mock.pageText = JSON.stringify(root.page)
            page.load()
            verify(!line.visible, "no task dated today with an hour: no line")
        }

        // Tasks-availability T10: on a wide window the clock shows the hours beside the page, the
        // page's list and its field kept; on a narrow one the hours take the page's place.
        function test_a_wide_window_shows_the_page_and_the_hours_side_by_side() {
            const page = made()
            verify(!page.wide, "900 points: not wide")
            root.width = 1200
            page.hoursShown = true
            verify(page.sideBySide && page.pageShown)
            verify(find(page, "dayLines").visible, "the page beside the hours")
            verify(find(page, "dayField").visible)
            root.width = 800
            verify(!page.sideBySide && !page.pageShown)
            verify(!find(page, "dayLines").visible, "narrow: the hours in its place")
            page.hoursShown = false
            root.width = 900
        }

        // A task's circle ticks it done and does not open its card; its menu says « Pas maintenant ».
        function test_a_tick_does_not_open_the_card() {
            const page = made()
            const tick = find(page, "dayTick:zz-bin")
            verify(tick && tick.visible)
            mouseClick(tick)
            compare(mock.statuses, [["zz-bin", "completed"]])
            compare(shell.opened.length, 0, "no card opened")
            const bin = page.rows.find(r => r.key === "zz-bin")
            page.taskMenuFor(bin, page)
            verify(find(page, "dayTaskNotToday").visible, "« Pas aujourd'hui » on a task that can wait")
            find(page, "dayTaskNotNow").triggered()
            compare(mock.statuses[1], ["zz-bin", "not-now"])
            // « Non négociable »: no « Pas aujourd'hui » (review 32 R32-13).
            page.taskMenuFor(Object.assign({}, bin, { firm: true }), page)
            verify(!find(page, "dayTaskNotToday").visible, "never on a task that cannot wait")
            verify(find(page, "dayTaskNotNow").visible)
            // A routine that skips, minutes on its turn or its timer a minute in: the press ends it done, and says so.
            const word = (row, timer) => {
                mock.focusSession = timer ? JSON.stringify(timer) : ""
                page.taskMenuFor(Object.assign({}, bin, row), page)
                return find(page, "dayTaskNotToday").text
            }
            const since = seconds => ({ task: "zz-step", of: ["zz-step", "zz-bin"], start: Math.floor(Date.now() / 1000) - seconds, paused_at: null, paused: 0 })
            compare(word({ skips: true }, null), "task-not-today")
            compare(word({ skips: true, worked: true }, null), "task-enough-today")
            compare(word({ skips: true }, since(120)), "task-enough-today")
            compare(word({ skips: true }, since(10)), "task-not-today")
            compare(word({}, since(120)), "task-not-today", "a turn that waits is put off, never ended")
            mock.focusSession = ""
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

        // The line « Zz the plumber comes » being changed, « ab » typed over it.
        function changing() {
            const page = made()
            page.menuFor(page.rows[5], page)
            find(page, "dayChangeLine").triggered()
            wait(10)
            keyClick(Qt.Key_A, Qt.ControlModifier)
            keyClick("a")
            keyClick("b")
            return page
        }
        // Today's lines as another device left them.
        function readAgain(page, lines) {
            mock.pageText = JSON.stringify(Object.assign({}, root.page, { lines: lines }))
            mock.tasksChanged()
            wait(10)
        }
        function lineAt(at, words) {
            return { at: at, was: "- " + words, words: words, link: "", struck: false, kind: "line", done: false, key: "", start: 0 }
        }

        // Another device writes a line above the one being changed: what is typed stays in its own.
        function test_a_line_added_above_leaves_the_change_in_its_own() {
            const page = changing()
            readAgain(page, [lineAt(3, "Zz new one"), lineAt(4, "Zz the plumber comes")])
            keyClick("c")
            keyClick(Qt.Key_Return)
            compare(mock.writes.map(w => [w.action, w.at, w.was, w.words].join()), ["change,4,- Zz the plumber comes,abc"])
        }
        // The line being changed taken out elsewhere: what was typed is in the field below, written nowhere.
        function test_a_change_of_a_line_gone_stays_in_sight_data() {
            return [{ tag: "typing", away: false }, { tag: "the keyboard gone elsewhere", away: true }]
        }
        function test_a_change_of_a_line_gone_stays_in_sight(row) {
            const page = changing()
            if (row.away)
                find(page, "dayLines").forceActiveFocus()
            readAgain(page, [lineAt(3, "Zz another")])
            compare(find(page, "dayField").text, "ab")
            compare(mock.status, "day-line-gone")
            compare(page.changing, "")
            compare(mock.writes.length, 0)
        }
        // Another day shown by a button that takes no focus: written on its line first.
        function test_another_day_ends_the_change() {
            const page = changing()
            page.shift(1)
            compare(mock.writes.map(w => [w.action, w.date, w.was, w.words].join()), ["change,2026-12-23,- Zz the plumber comes,ab"])
        }
        // Escape gives it up; changed again, the line shows its own words.
        function test_escape_gives_the_change_up() {
            const page = changing()
            keyClick(Qt.Key_Escape)
            compare(mock.writes.length, 0)
            page.menuFor(page.rows[5], page)
            find(page, "dayChangeLine").triggered()
            wait(10)
            keyClick(Qt.Key_End)
            keyClick("!")
            keyClick(Qt.Key_Return)
            compare(mock.writes.map(w => w.words), ["Zz the plumber comes!"])
        }
        // A write refused (the line changed since it was read): the words are in sight again.
        function test_refused_words_are_in_sight_again() {
            const page = changing()
            keyClick(Qt.Key_Return)
            compare(find(page, "dayField").text, "")
            mock.answered("day-written " + mock.writes[0].token, JSON.stringify({ problem: "no" }))
            compare(find(page, "dayField").text, "ab")
            page.writeField("add")
            mock.answered("day-written " + mock.writes[1].token, JSON.stringify({ problem: "" }))
            compare(find(page, "dayField").text, "")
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
