// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The agenda's timeline's drags, by mouse and by touch (WeekPlanning.qml;
// Health's and Tasks ▸ The day's timelines went in part 5, each of their ways
// held here first), on a stand-in for Sioul that records what
// each drop asks: a meal or the night moved or stretched, an event moved or
// its end dragged, a repeating one asking first, one that can only be read
// or a meeting with others staying, a step pinned to a time; each kind by its
// own writer (Paths.qml). On the agenda's timeline too: a publish changing
// one thing in place, the doses' marks under a fake clock, a tap and the
// keyboard opening a mark's card (DoseCard.qml). Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    height: 800

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property bool away: false
        property string status: ""
        property var calls: []
        // A re-plan due after a write (`work::replan_asked`): the days wait for it.
        property bool replanDue: false
        // The status line's Undo line, as a write sets it.
        property string undoLine: ""
        // The time zone shown, when a test gives one (ms at an instant).
        property var zoneOffset: undefined
        function text(key) { return key }
        function textWith(key, name, value) { return key + "(" + value + ")" }
        // The arguments last given to words, for the checks of what a layer says.
        property var argsSaid: null
        function textArgs(key, args) {
            mock.argsSaid = args
            return key
        }
        function dayStart() { return 7 }
        function dragNeed(json) { mock.calls.push({ what: "dragNeed", edit: JSON.parse(json) }); return "" }
        function moveEvent(key, start, newStart, newEnd, onlyThis) { mock.calls.push({ what: "moveEvent", key: key, start: start, newStart: newStart, newEnd: newEnd, onlyThis: onlyThis }); return "" }
        function pinTask(uid, at, minutes) { mock.calls.push({ what: "pinTask", uid: uid, at: at, minutes: minutes }); return "" }
        function moveInDay(uid, to) { mock.calls.push({ what: "moveInDay", uid: uid, to: to }) }
        function setTaskStatus(uid, status) { mock.calls.push({ what: "setTaskStatus", uid: uid, status: status }); return "" }
        // The zoom kept on this device (`work::view_number`): {name: value}.
        property var numbers: ({})
        function viewNumber(name) { return mock.numbers[name] || 0 }
        function setViewNumber(name, value) { const kept = Object.assign({}, mock.numbers); kept[name] = value; mock.numbers = kept }
    }

    function iso(d) {
        const pad = n => n < 10 ? "0" + n : String(n)
        return d.getFullYear() + "-" + pad(d.getMonth() + 1) + "-" + pad(d.getDate())
    }

    Component {
        id: planningComponent

        WeekPlanning {
            sioul: mock
            theme: testTheme
            locale: Qt.locale("en_GB")
            // The whole frame in view, as these tests' points expect: the zoom's first
            // value (a working day of 10 hours) is tested on its own (test_agenda_zoom_…).
            workingHours: 24
        }
    }

    Component {
        id: dayHeadComponent

        DayHead {
            sioul: mock
            theme: testTheme
        }
    }

    Component {
        id: pathsComponent

        Paths {
            sioul: mock
        }
    }

    // A finger's places as a handler sees them, one per event it gets.
    Component {
        id: fingerComponent

        Item {
            id: pad

            property var seen: []

            width: 200
            height: 200

            PointHandler {
                id: finger

                acceptedDevices: PointerDevice.TouchScreen
                onPointChanged: {
                    if (finger.active)
                        pad.seen = pad.seen.concat([finger.point.position.y])
                }
            }
        }
    }

    // The item named `name` under `item`, its visual children searched.
    function find(item, name) {
        for (let i = 0; i < item.children.length; i++) {
            const child = item.children[i]
            if (child.objectName === name)
                return child
            const found = root.find(child, name)
            if (found)
                return found
        }
        return null
    }

    // Every item under `item` that `test` takes.
    function all(item, test, out) {
        out = out || []
        for (let i = 0; i < item.children.length; i++) {
            const child = item.children[i]
            if (test(child))
                out.push(child)
            root.all(child, test, out)
        }
        return out
    }

    function flickIn(item) {
        for (let i = 0; i < item.children.length; i++) {
            const child = item.children[i]
            if (child.flicking !== undefined && child.contentY !== undefined)
                return child
            const found = root.flickIn(child)
            if (found)
                return found
        }
        return null
    }

    TestCase {
        id: test

        name: "TimelineDrags"
        when: windowShown

        function init() {
            mock.calls = []
            // The zoom kept on this device, reset before each test: a pinch test that fails before
            // its own reset left 160 points an hour, which put the next tests' points out of view.
            mock.numbers = {}
            mock.replanDue = false
            mock.status = ""
            mock.undoLine = ""
        }

        function drag(item, from, to) {
            mousePress(item, from.x, from.y)
            const steps = 8
            for (let i = 1; i <= steps; i++)
                mouseMove(item, from.x + (to.x - from.x) * i / steps, from.y + (to.y - from.y) * i / steps)
            mouseRelease(item, to.x, to.y)
        }

        // The agenda's days as its job gives them (version 3): each thing a
        // `timeline::Placed` row, its item saying what may move it.
        function v3day(date) {
            const d = new Date(date + "T00:00:00")
            return { date: date, title: date, today: false, past: false, start: d.getTime() / 1000, hours_from: -1, hours_to: -1, head: [], timed: [], edges: [], doses: [], planned: true }
        }

        function span(day, from, to, lead, tail) {
            const t = m => day.start + m * 60
            return { type: "span", start: t(lead === undefined ? from : lead), at: t(from), until: t(to), end: t(tail === undefined ? to : tail) }
        }

        function placed(item, day, from, to, more) {
            return Object.assign({ item: item, when: "", from_minute: Math.max(0, from), to_minute: Math.min(1440, to) }, more || {})
        }

        function event(key, day, from, to, extra) {
            extra = extra || {}
            const fixed = extra.read_only === true || extra.with_others === true
            const time = span(day, from, to)
            return placed({ id: "event:" + key, kind: "event", time: time, source: { type: "calendar", key: key, uid: key, start: time.at, recurring: extra.recurring === true, calendar: "c", collection: extra.collection || "local/c" }, can: { edit: fixed ? "none" : "event", drag: fixed ? "none" : "event", ends: !fixed }, title: key }, day, from, to, { detail: Object.assign({ end: time.until }, extra) })
        }

        function step(uid, day, from, to, held) {
            return placed({ id: "step:" + uid + "@" + day.date, kind: "step", time: span(day, from, to), certainty: held ? "held" : "planned", source: { type: "plan", uid: uid, date: day.date, part: 0 }, can: { edit: "task", drag: held ? "pin" : "order" }, owner: uid, title: uid }, day, from, to)
        }

        function meal(key, day, lead, from, to, tail) {
            return placed({ id: "need:" + day.date + "/" + key, kind: "meal", time: span(day, from, to, lead, tail), certainty: "usual", source: { type: "needs", date: day.date, key: key }, can: { edit: "need", drag: "need", ends: true }, privacy: "health", title: "Lunch" }, day, from, to)
        }

        // The night from `evening` to `morning`: its winding down and bedtime on the evening, its waking on the morning.
        function night(evening, morning, wind, bed, wake) {
            const time = { type: "span", start: evening.start + wind * 60, at: evening.start + bed * 60, until: morning.start + wake * 60, end: morning.start + wake * 60 }
            const item = { id: "need:" + evening.date + "/sleep", kind: "night", time: time, certainty: "usual", source: { type: "needs", date: evening.date, key: "sleep" }, can: { edit: "need", drag: "need", ends: true }, privacy: "health", title: "Night" }
            evening.edges.push(placed(item, evening, bed, 1440))
            morning.edges.push(placed(item, morning, 0, wake))
        }

        function dose(key, day, minute, edge) {
            return placed({ id: "dose:" + key, kind: "dose", time: { type: "at", at: day.start + minute * 60 }, certainty: { dose: { state: "reading" } }, source: { type: "dose", key: key }, can: { edit: "none", drag: "none" }, privacy: "health", title: "Dose" }, day, minute, minute, { edge: edge || "" })
        }

        // Three days far ahead: appointments (one repeating, one only read, a
        // meeting with others), a step of the plan, lunch, the night between.
        function week() {
            const days = [v3day("2099-01-05"), v3day("2099-01-06"), v3day("2099-01-07")]
            days[0].timed = [event("a.ics", days[0], 600, 660), event("ro.ics", days[0], 720, 780, { read_only: true }), event("r.ics", days[0], 840, 900, { recurring: true }), event("m.ics", days[0], 960, 1020, { with_others: true })]
            days[1].timed = [step("letter", days[1], 540, 570, false), meal("meal:1", days[1], 730, 750, 780, 780)]
            night(days[0], days[1], 1350, 1380, 420)
            return days
        }

        function planningPoint(planning, column, minute, dy) {
            const flick = root.flickIn(planning)
            const content = Qt.point(planning.gutter + column * planning.dayWidth + planning.dayWidth / 2, planning.yOf(minute) + (dy || 0))
            return flick.contentItem.mapToItem(planning, content.x, content.y)
        }

        function makeWeek(more) {
            const planning = createTemporaryObject(planningComponent, root, Object.assign({ width: 900, height: 760, days: week(), frame: { from: 360, to: 1440 } }, more || {}))
            waitForRendering(planning)
            return planning
        }

        // Shared availability, step 5 (the amendment of 23 December 2026): the other people's busy
        // time drawn over the hours in their colours, as the job added them up; two busy at once
        // brighter than one; a time free for everyone untouched; each layer named for a screen reader.
        function test_agenda_others_busy_time_is_drawn_in_their_colours() {
            const days = week()
            const at = m => days[1].start + m * 60
            days[1].together = [
                { start: at(600), end: at(660), busy: ["person:sam"], maybe: [], colour: "#0072b2", colour_light: "#0072b2", alpha: 52 },
                { start: at(660), end: at(720), busy: ["person:sam", "card:lou"], maybe: [], colour: "#e6ffb2", colour_light: "#004700", alpha: 80 },
                { start: at(900), end: at(960), busy: [], maybe: ["card:lou"], colour: "#734f00", colour_light: "#f2cf7f", alpha: 38 }
            ]
            const planning = makeWeek({ days: days, together: [{ id: "person:sam", name: "Sam", colour: "#0072b2", on: true }, { id: "card:lou", name: "Lou", colour: "#e69f00", on: true }] })
            const layers = root.all(planning, c => c.objectName === "togetherLayer" && c.visible)
            compare(layers.length, 3, "one per stretch where someone is busy, nothing where everyone is free")
            const one = layers.find(l => l.modelData.busy.length === 1)
            const two = layers.find(l => l.modelData.busy.length === 2)
            verify(two.color.a > one.color.a, "two busy at once are brighter than one")
            // A light page (this file's theme): the colours multiplied, darker; the edge the text's colour.
            verify(!testTheme.dark)
            verify(Qt.colorEqual(Qt.rgba(two.color.r, two.color.g, two.color.b, 1), "#004700"), "the colour the job multiplied, on a light page")
            verify(Qt.colorEqual(Qt.rgba(two.border.color.r, two.border.color.g, two.border.color.b, 1), testTheme.text), "an edge of its own, whatever the fill")
            testTheme.dark = true
            verify(Qt.colorEqual(Qt.rgba(two.color.r, two.color.g, two.color.b, 1), "#e6ffb2"), "the colour the job added up, on a dark page")
            testTheme.dark = false
            compare(two.y, one.y + one.height, "one after the other, at their hours")
            compare(one.Accessible.name, "together-busy")
            compare(layers.find(l => l.modelData.busy.length === 0).Accessible.name, "together-maybe")
            compare(planning.layerSaid({ busy: ["person:sam", "card:lou"], maybe: [], start: at(660), end: at(720) }), "together-busy")
            // Review 29 R29-16: its hours from its day's start in Sioul's zone, never the system's clock.
            planning.layerSaid({ busy: ["person:sam"], maybe: [], start: at(660), end: at(720) }, days[1].start)
            const said = JSON.parse(mock.argsSaid)
            compare([said.from, said.to], ["11:00", "12:00"])
            // Time not known (R29-2): said so, never free.
            compare(planning.layerSaid({ busy: [], maybe: ["card:lou"], unknown: ["card:lou"], start: at(660), end: at(720) }), "together-unknown")
        }

        // M4, the Week's band: « Ménage » takes the chart's fifth colour, the three others theirs.
        function test_agenda_household_hours_take_their_own_colour() {
            const planning = makeWeek()
            compare(planning.areaColor("household"), testTheme.chartColors[4])
            compare([planning.areaColor("work"), planning.areaColor("admin"), planning.areaColor("leisure")], testTheme.chartColors.slice(0, 3))
        }

        // A date asked at the head of its day (the unified agenda, part 4): a
        // diamond, filled within seven days and outlined beyond; in the Day its
        // words with it, in the Week its title alone; a tap opens its card.
        function test_agenda_dates_at_their_day_s_head() {
            const days = week()
            const date = (key, tone) => placed({ id: "dated:task:" + key, kind: "dated", time: { type: "day", date: days[0].date, until: days[0].date }, source: { type: "dated", kind: "task", key: key }, can: { edit: "task", drag: "none" }, title: key === "caf" ? "CAF form" : "Insurance", line: "Date asked · four days left", tone: tone, owner: key }, days[0], 0, 1440)
            days[0].head = [date("caf", "plain"), date("box", "quiet")]
            const planning = makeWeek({ days: days })
            const diamonds = root.all(planning, c => c.objectName === "datedDiamond" && c.visible)
            compare(diamonds.length, 2)
            verify(String(diamonds[0].color) !== "#00000000", "within seven days: filled")
            compare(String(diamonds[1].color), "#00000000", "beyond: outlined")
            const words = () => root.all(planning, c => c.text !== undefined && typeof c.text === "string" && c.text.indexOf("CAF form") === 0).map(c => c.text)
            compare(words()[0], "CAF form", "the Week: its title alone")
            let opened = ""
            planning.open.connect(row => opened = row.kind + " " + row.datedKind + " " + row.srcKey)
            mouseClick(diamonds[0].parent)
            compare(opened, "dated task caf", "its card opens by its kind and key")
            // The Day: its words too.
            const day = makeWeek({ days: [days[0]] })
            verify(root.all(day, c => c.text !== undefined && typeof c.text === "string" && c.text === "CAF form · Date asked · four days left").length === 1)
            // With its hour: said in its chip (review of part 4, later 10).
            const timed = week()
            const at = placed({ id: "dated:task:form", kind: "dated", time: { type: "at", at: timed[0].start + 17 * 3600 }, source: { type: "dated", kind: "task", key: "form" }, can: { edit: "task", drag: "none" }, title: "Form", line: "Date asked · today", tone: "plain", owner: "form" }, timed[0], 0, 1440)
            at.when = "17:00"
            timed[0].head = [at]
            const hours = makeWeek({ days: timed })
            verify(root.all(hours, c => c.text !== undefined && typeof c.text === "string" && c.text === "Form · 17:00").length === 1, "the Week: its title and its hour")
        }

        // Tasks-availability T4 (§6.2): in the Week, a day's band shows two of its whole days
        // and a square « N de plus » that opens the others, each opening its card.
        function test_agenda_the_week_s_count_opens_what_it_counts() {
            const days = week()
            const whole = (title) => placed({ id: "event:" + title, kind: "event", time: { type: "day", date: days[0].date, until: days[0].date }, source: { type: "calendar", key: title, uid: title, start: days[0].start, recurring: false, calendar: "c", collection: "local/c" }, can: { edit: "event", drag: "none" }, title: title }, days[0], 0, 1440)
            days[0].head = [whole("Fair"), whole("Holidays"), whole("Market"), whole("Concert")]
            const planning = makeWeek({ days: days })
            const more = root.all(planning, c => c.objectName === "moreChips" && c.visible)[0]
            verify(more !== undefined, "a count that opens")
            verify(more.chooses === true, "square: it chooses what is shown")
            compare(more.chips.length, 2)
            let opened = ""
            planning.open.connect(row => opened = row.srcKey)
            more.clicked()
            tryVerify(() => more.list.opened, 2000, "its list")
            const row = root.find(more.list.column, "moreChip:1")
            verify(row !== null)
            row.clicked()
            compare(opened, "Concert", "the row opens its card")
        }

        // On a phone, the Week's day planner draws a date asked at its day's head, its
        // diamond and its title, beside the whole days of that day, as a computer's Week does.
        function test_agenda_a_phone_s_week_draws_a_date_at_its_day_s_head() {
            const days = week().concat(["2099-01-08", "2099-01-09", "2099-01-10", "2099-01-11"].map(v3day))
            const whole = (title) => placed({ id: "event:" + title, kind: "event", time: { type: "day", date: days[0].date, until: days[0].date }, source: { type: "calendar", key: title, uid: title, start: days[0].start, recurring: false, calendar: "c", collection: "local/c" }, can: { edit: "event", drag: "none" }, title: title }, days[0], 0, 1440)
            const date = placed({ id: "dated:task:caf", kind: "dated", time: { type: "day", date: days[0].date, until: days[0].date }, source: { type: "dated", kind: "task", key: "caf" }, can: { edit: "task", drag: "none" }, title: "CAF form", line: "Date asked · four days left", tone: "plain", owner: "caf" }, days[0], 0, 1440)
            days[0].head = [date, whole("School holidays")]
            const planning = makeWeek({ width: 412, days: days, today: days[0].date })
            verify(!planning.listed && planning.sideways)
            const diamonds = root.all(planning, c => c.objectName === "datedDiamond" && c.visible)
            compare(diamonds.length, 1)
            verify(root.all(planning, c => c.visible && c.text === "CAF form").length === 1, "its title")
            verify(root.all(planning, c => c.visible && c.text === "School holidays").length === 1, "the whole day beside it")
        }

        // A phone's Day head (`DayHead`, AgendaPage's line above the hours): a date
        // asked first draws its diamond, filled within seven days, and its words with
        // its hour, then "more"; a whole day first, its title alone; a tap opens the
        // first (re-check of 857c39e, §3.6).
        function test_agenda_a_phone_s_day_head_draws_a_date_with_its_words() {
            const days = week()
            const planning = makeWeek({ width: 412, days: days })
            const at = placed({ id: "dated:task:form", kind: "dated", time: { type: "at", at: days[0].start + 17 * 3600 }, source: { type: "dated", kind: "task", key: "form" }, can: { edit: "task", drag: "none" }, title: "Form", line: "Date asked · today", tone: "plain", owner: "form" }, days[0], 0, 1440)
            at.when = "17:00"
            const whole = placed({ id: "event:trip", kind: "event", time: { type: "day", date: days[0].date, until: days[0].date }, source: { type: "calendar", key: "trip", uid: "trip", start: days[0].start, recurring: false, calendar: "c", collection: "local/c" }, can: { edit: "event", drag: "none" }, title: "Trip" }, days[0], 0, 1440)
            const head = createTemporaryObject(dayHeadComponent, root, { planning: planning, chips: [at, whole], width: 380 })
            waitForRendering(head)
            const diamond = root.find(head, "agendaDayDiamond")
            const words = root.find(head, "agendaDayChips")
            verify(diamond.visible && diamond.color !== "transparent", "its diamond, filled")
            compare(words.text, "Form · 17:00 · Date asked · today", "its words, its hour")
            let opened = 0
            head.opened.connect(() => opened++)
            mouseClick(words)
            compare(opened, 1)
            // Tasks-availability T4: « N de plus » is a square button that opens what it counts,
            // a sheet on a phone; each row opens its card, a date asked of a task ticks there.
            const more = root.find(head, "agendaDayMore")
            verify(more !== null && more.visible && more.chooses === true, "a count that opens: square")
            compare(more.text, "agenda-chips-more")
            compare(more.Accessible.name, "agenda-chips-more")
            const chosen = []
            head.chosen.connect(chip => chosen.push(chip))
            more.forceActiveFocus()
            keyClick(Qt.Key_Return)
            tryVerify(() => more.list.opened)
            const row = root.find(more.list.column, "moreChip:0")
            verify(row !== null, "the one not shown is listed")
            mouseClick(row)
            compare(chosen.length, 1)
            compare(chosen[0].item.title, "Trip")
            tryVerify(() => !more.list.opened, 2000, "closed once chosen")
            head.chips = [whole, at]
            more.clicked()
            tryVerify(() => more.list.opened)
            const tick = root.find(more.list.column, "moreChipTick:0")
            verify(tick !== null && tick.visible, "a date asked of a task: its tick")
            mouseClick(tick)
            compare(mock.calls[mock.calls.length - 1].what + " " + mock.calls[mock.calls.length - 1].uid + " " + mock.calls[mock.calls.length - 1].status, "setTaskStatus form completed")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !more.list.opened, 2000, "Escape closes it")
            head.chips = [whole]
            verify(!diamond.visible && words.text === "Trip", "a whole day: its title alone")
            head.chips = []
            verify(!head.visible)
        }

        // What was let go stays drawn where it went while its re-plan is due
        // (the days wait for it), then goes (review of 590eb18, later 2).
        function test_agenda_landed_stays_while_the_replan_is_due() {
            const planning = makeWeek({ landedFor: 100 })
            drag(planning, planningPoint(planning, 0, 630), planningPoint(planning, 1, 720))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            verify(planning.landed !== null, "drawn where it went")
            mock.replanDue = true
            wait(400)
            verify(planning.landed !== null, "the re-plan due: still drawn there")
            mock.replanDue = false
            wait(400)
            verify(planning.landed === null, "the re-plan over: gone")
        }

        // Home, in the timeline: back to today; with a modifier, nothing. The Menu key: the menu of the
        // thing the keyboard is on, none on nothing.
        function test_agenda_home_and_the_menu_key() {
            const planning = makeWeek()
            const asked = [], menus = []
            planning.toNow.connect(() => asked.push(1))
            planning.menu.connect(row => menus.push(row.key))
            planning.forceActiveFocus()
            keyClick(Qt.Key_Home)
            keyClick(Qt.Key_Home, Qt.ControlModifier)
            compare(asked.length, 1)
            keyClick(Qt.Key_Menu)
            compare(menus.length, 0)
            keyClick(Qt.Key_Down)
            const on = planning.focused()
            verify(on !== null)
            keyClick(Qt.Key_Menu)
            compare(menus, [on.key])
        }

        function test_agenda_move_end_and_repeating() {
            const planning = makeWeek()
            const days = planning.days
            // 10:00–11:00 to the next day at 11:30, an hour still.
            drag(planning, planningPoint(planning, 0, 630), planningPoint(planning, 1, 720))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare(mock.calls[0].what, "moveEvent")
            compare(mock.calls[0].key, "a.ics")
            compare(mock.calls[0].onlyThis, false)
            compare(mock.calls[0].newStart, days[1].start + 690 * 60)
            compare(mock.calls[0].newEnd - mock.calls[0].newStart, 3600)
            // Its end, 11:00 to 11:45.
            mock.calls = []
            drag(planning, planningPoint(planning, 0, 660, -3), planningPoint(planning, 0, 705, -3))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare(mock.calls[0].newStart, days[0].start + 600 * 60)
            compare(mock.calls[0].newEnd, days[0].start + 705 * 60)
            // A calendar that can only be read, a meeting with others: they stay.
            mock.calls = []
            drag(planning, planningPoint(planning, 0, 750), planningPoint(planning, 0, 800))
            drag(planning, planningPoint(planning, 0, 990), planningPoint(planning, 0, 1050))
            compare(mock.calls.length, 0, JSON.stringify(mock.calls))
            // ... and open on a double click, as they are.
            let opened = ""
            planning.open.connect(row => opened = row.srcKey)
            mouseDoubleClickSequence(planning, planningPoint(planning, 0, 750).x, planningPoint(planning, 0, 750).y)
            compare(opened, "ro.ics")
            // A repeating one asks first; "Only this time" moves that time alone.
            drag(planning, planningPoint(planning, 0, 870), planningPoint(planning, 0, 900))
            compare(mock.calls.length, 0, "asked before")
            verify(planning.landed !== null)
            let question = null
            for (let i = 0; i < planning.children.length; i++)
                if (planning.children[i].item && planning.children[i].item.ask)
                    question = planning.children[i].item
            verify(question !== null && question.opened, "the question is open")
            question.answer(true)
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare(mock.calls[0].key, "r.ics")
            compare(mock.calls[0].onlyThis, true)
            compare(mock.calls[0].newStart, days[0].start + 870 * 60)
            // Its end dragged asks too; "Every time" changes every time's end.
            mock.calls = []
            planning.days = week()
            wait(20)
            drag(planning, planningPoint(planning, 0, 900, -3), planningPoint(planning, 0, 930, -3))
            compare(mock.calls.length, 0, "asked before")
            verify(question.opened, "the question is open again")
            question.answer(false)
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].key, mock.calls[0].newStart, mock.calls[0].newEnd, mock.calls[0].onlyThis].join(" "), ["r.ics", days[0].start + 840 * 60, days[0].start + 930 * 60, false].join(" "))
        }

        // A question waiting for its answer keeps what was let go, whatever the
        // days published meanwhile: the answer moves the event let go, as it was.
        function test_agenda_publish_while_asked() {
            const planning = makeWeek()
            const days = planning.days
            drag(planning, planningPoint(planning, 0, 870), planningPoint(planning, 0, 900))
            compare(mock.calls.length, 0, "asked before")
            // A publish meanwhile, the repeating event gone from it (deleted elsewhere, say).
            const again = week()
            again[0].timed = again[0].timed.filter(p => p.item.id !== "event:r.ics")
            planning.days = again
            wait(20)
            let question = null
            for (let i = 0; i < planning.children.length; i++)
                if (planning.children[i].item && planning.children[i].item.ask)
                    question = planning.children[i].item
            verify(question !== null && question.opened)
            question.answer(true)
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].key, mock.calls[0].start, mock.calls[0].newStart, mock.calls[0].onlyThis].join(" "), ["r.ics", days[0].start + 840 * 60, days[0].start + 870 * 60, true].join(" "))
        }

        // The plan's step, lunch and the night, each by its own writer.
        function test_agenda_step_meal_and_night() {
            const days = week()
            days[1].timed.push(step("call", days[1], 600, 620, true))
            const planning = makeWeek({ days: days, today: "2099-01-06" })
            // The step pinned at 10:00, an hour and a half later: pinned there, as long as it is.
            drag(planning, planningPoint(planning, 1, 610), planningPoint(planning, 1, 700))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].what, mock.calls[0].uid, mock.calls[0].at, mock.calls[0].minutes].join(" "), "pinTask call 2099-01-06T11:30 20")
            // The step the plan laid, 09:00, an hour and a half later: today's order, nothing pinned.
            mock.calls = []
            drag(planning, planningPoint(planning, 1, 550), planningPoint(planning, 1, 640))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].what, mock.calls[0].uid, mock.calls[0].to].join(" "), "moveInDay letter at " + (days[1].start + 660 * 60))
            verify(planning.landed === null, "the day draws it once laid again")
            // Lunch by its middle, 35 minutes down: moved from its getting ready, that day.
            mock.calls = []
            drag(planning, planningPoint(planning, 1, 755), planningPoint(planning, 1, 790))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare(mock.calls[0].what, "dragNeed")
            compare([mock.calls[0].edit.date, mock.calls[0].edit.key, mock.calls[0].edit.action, mock.calls[0].edit.from].join(" "), "2099-01-06 meal:1 move 12:45")
            // Its end, 13:00 to 14:00: its times.
            mock.calls = []
            drag(planning, planningPoint(planning, 1, 780, -3), planningPoint(planning, 1, 840, -3))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].edit.action, mock.calls[0].edit.from, mock.calls[0].edit.to].join(" "), "times 12:10 14:00")
            // A meal never goes to another day: dragged to the next column, it stays on its own.
            mock.calls = []
            drag(planning, planningPoint(planning, 1, 755), planningPoint(planning, 2, 785))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare(mock.calls[0].edit.date, "2099-01-06")
            // The night's top, on its evening: bedtime half an hour later, its winding down with it, waking as it was.
            mock.calls = []
            drag(planning, planningPoint(planning, 0, 1350, 3), planningPoint(planning, 0, 1380, 3))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].edit.date, mock.calls[0].edit.key, mock.calls[0].edit.action].join(" "), "2099-01-05 sleep times")
            compare([mock.calls[0].edit.from, mock.calls[0].edit.bed, mock.calls[0].edit.to].join(" "), "23:00 23:30 07:00")
            // Its bottom, on the morning: waking half an hour later, the evening as it was.
            mock.calls = []
            drag(planning, planningPoint(planning, 1, 420, -3), planningPoint(planning, 1, 450, -3))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].edit.date, mock.calls[0].edit.from, mock.calls[0].edit.bed, mock.calls[0].edit.to].join(" "), "2099-01-05 22:30 23:00 07:30")
        }

        // A step of the plan changes the order of today alone: sooner by its start, later by
        // its end; another day's, or one let go on another day, stays and says why. Alt+↑ and
        // Alt+↓ go by one place, at once.
        function test_agenda_a_step_changes_the_order_of_today() {
            const days = week()
            days[2].timed = [step("tomorrow", days[2], 540, 570, false)]
            const planning = makeWeek({ days: days, today: "2099-01-06" })
            drag(planning, planningPoint(planning, 1, 550), planningPoint(planning, 1, 490))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].what, mock.calls[0].to].join(" "), "moveInDay at " + (days[1].start + 480 * 60), "sooner: by its start")
            mock.calls = []
            drag(planning, planningPoint(planning, 1, 550), planningPoint(planning, 2, 640))
            compare(mock.calls.length, 0, JSON.stringify(mock.calls))
            compare(mock.status, "day-order-not-today")
            mock.status = ""
            drag(planning, planningPoint(planning, 2, 550), planningPoint(planning, 2, 640))
            compare(mock.calls.length, 0, JSON.stringify(mock.calls))
            compare(mock.status, "day-order-not-today")
            const on = planningPoint(planning, 1, 550)
            mouseClick(planning, on.x, on.y)
            keyClick(Qt.Key_Up, Qt.AltModifier)
            keyClick(Qt.Key_Down, Qt.AltModifier)
            compare(mock.calls.map(c => [c.what, c.uid, c.to].join(" ")), ["moveInDay letter earlier", "moveInDay letter later"])
            mock.calls = []
            mock.status = ""
            keyClick(Qt.Key_Right, Qt.AltModifier)
            compare(mock.calls.length, 0)
            compare(mock.status, "day-order-not-today")
        }

        // A publish that changes one thing changes that card in place: no
        // other card is made again, and the view stays where it was.
        function test_agenda_publish_changes_in_place() {
            const planning = makeWeek()
            const repeater = root.find(planning, "planningThings")
            verify(repeater !== null)
            const before = {}
            for (let i = 0; i < repeater.count; i++)
                before[repeater.itemAt(i).key] = repeater.itemAt(i)
            const flick = root.flickIn(planning)
            flick.contentY = planning.yOf(800)
            const scrolled = flick.contentY
            const again = week()
            again[0].timed[0].item.title = "a.ics, moved to the big room"
            planning.days = again
            wait(50)
            compare(repeater.count, Object.keys(before).length)
            for (let i = 0; i < repeater.count; i++) {
                const card = repeater.itemAt(i)
                verify(before[card.key] === card, "made again: " + card.key)
            }
            compare(before["event:a.ics|2099-01-05"].title, "a.ics, moved to the big room")
            compare(flick.contentY, scrolled, "nothing scrolled")
            // Other days shown: opened on their first hour.
            const later = week().map(d => Object.assign(d, { date: d.date.replace("2099-01", "2099-02") }))
            planning.days = later
            wait(50)
            compare(flick.contentY, 0)
        }

        // Each kind's drop sends its own writer's call, and nothing else (Paths.qml).
        function test_paths_call_each_kind_s_writer() {
            const paths = createTemporaryObject(pathsComponent, root)
            const day = v3day("2099-01-06")
            const rowOf = (p, more) => Object.assign({ kind: p.item.kind, mover: p.item.can.drag, owner: p.item.owner || "", srcKey: p.item.source.key || "", srcStart: p.item.source.start || 0, srcDate: p.item.source.date || "", start: p.item.time.start, at: p.item.time.at, until: p.item.time.until, end: p.item.time.end }, more || {})
            const to = { start: day.start + 600 * 60, end: day.start + 660 * 60 }
            compare(paths.drop(rowOf(event("a.ics", day, 540, 600)), "body", to, false), "")
            compare(paths.drop(rowOf(step("letter", day, 540, 600, true)), "body", to, false), "")
            compare(paths.drop(rowOf(meal("meal:1", day, 730, 750, 780, 780)), "body", to, false), "")
            compare(paths.drop(rowOf(event("ro.ics", day, 540, 600, { read_only: true })), "body", to, false), "")
            compare(paths.drop(rowOf(dose("m@1", day, 480)), "body", to, false), "")
            compare(paths.drop(rowOf(step("plan", day, 540, 570)), "body", to, false), "")
            compare(mock.calls.map(c => c.what).join(" "), "moveEvent pinTask dragNeed moveInDay")
            compare(mock.calls[3].to, "at " + to.end)
            compare([mock.calls[0].key, mock.calls[0].newStart, mock.calls[0].newEnd].join(" "), ["a.ics", to.start, to.end].join(" "))
            compare([mock.calls[1].uid, mock.calls[1].at, mock.calls[1].minutes].join(" "), "letter 2099-01-06T10:00 60")
            compare([mock.calls[2].edit.date, mock.calls[2].edit.key, mock.calls[2].edit.action, mock.calls[2].edit.from].join(" "), "2099-01-06 meal:1 move 10:00")
        }

        // Today's doses as the Health job read them, under a fake clock: taken
        // stays taken; open turns "come" at its time and "check" when the
        // reading grows old; being read since Sioul came back; another day's,
        // a tick; several at one minute, one mark in the state asking the most
        // care; a 05:00 dose inside the night at the top edge, in each state.
        function test_agenda_dose_marks() {
            const days = week()
            const t = m => days[1].start + m * 60
            days[1].today = true
            days[1].doses = [dose("m@5", days[1], 300, "top"), dose("m@12", days[1], 720), dose("n@12", days[1], 720)]
            days[2].doses = [dose("m@8", days[2], 480)]
            // Yesterday's, as the days have them in the seconds after midnight, before the next publish.
            days[0].doses = [dose("y@8", days[0], 480)]
            const open = (from, come) => ({ from: from, state: { state: "open", come: come, late: false }, words: come ? "due" : "later" })
            const marks = { date: "2099-01-06", holds: 120, reading: "reading", old: "old", rows: [
                { key: "m@5", day: "2099-01-06", minute: 300, at: t(300), states: [open(0, true)] },
                { key: "m@12", day: "2099-01-06", minute: 720, at: t(720), states: [open(0, false), open(t(720), true)] },
                { key: "n@12", day: "2099-01-06", minute: 720, at: t(720), states: [{ from: 0, state: { state: "taken", at: t(700) }, words: "taken" }] }
            ] }
            const planning = makeWeek({ days: days, today: "2099-01-06", now: t(600), marks: null, readAt: 0 })
            const state = (key, date) => planning.doseState(key, date || "2099-01-06", planning.now).state
            // Nothing read yet: being read, never "not taken".
            compare(state("m@12"), "reading")
            planning.marks = marks
            planning.readAt = t(600) - 10
            compare(state("m@12"), "not-come")
            compare(state("n@12"), "taken")
            compare(state("m@5"), "come")
            compare(state("m@8", "2099-01-07"), "ahead")
            // Its time come, read a moment ago.
            planning.now = t(725)
            planning.readAt = t(724)
            compare(state("m@12"), "come")
            // The reading grown old: check.
            planning.now = t(724) + 121
            compare(state("m@12"), "check")
            compare(state("m@5"), "check")
            // Back on the screen after the reading: being read; taken stays taken.
            planning.now = t(726)
            planning.backAt = t(725)
            compare(state("m@12"), "reading")
            compare(state("n@12"), "taken")
            // To the millisecond (review of 3a2fbd4, later 3): a reading begun a moment after the
            // return holds; one begun as it came back may be older, so being read.
            planning.readAt = t(725) + 0.3
            compare(state("m@12"), "come")
            planning.readAt = t(725)
            compare(state("m@12"), "reading", "the same moment: towards doubt")
            planning.readAt = t(724)
            // A reading of another day is no reading, its "taken" included.
            planning.backAt = 0
            planning.marks = Object.assign({}, marks, { rows: marks.rows.map(r => Object.assign({}, r, { day: "2099-01-05" })) })
            compare(state("n@12"), "reading")
            planning.marks = marks
            // One mark at 12:00 for two doses, in the state asking the most care; the 05:00 one at the top edge.
            const drawn = root.all(planning, c => c.keys !== undefined && c.minute !== undefined && c.known !== undefined)
            const at12 = drawn.filter(c => c.minute === 720 && c.date === "2099-01-06")
            compare(at12.length, 1)
            compare(JSON.parse(at12[0].keys).sort().join(" "), "m@12 n@12")
            compare(at12[0].known.state, "come")
            const at5 = drawn.filter(c => c.minute === 300)
            compare(at5.length, 1)
            compare(at5[0].edge, "top")
            compare(at5[0].y, 0)
            for (const when of [{ now: t(600), readAt: t(599), backAt: 0, is: "come" }, { now: t(800), readAt: t(600), backAt: 0, is: "check" }, { now: t(800), readAt: t(790), backAt: t(795), is: "reading" }]) {
                planning.now = when.now
                planning.readAt = when.readAt
                planning.backAt = when.backAt
                compare(at5[0].known.state, when.is)
                compare(at5[0].y, 0)
            }
            const ahead = drawn.filter(c => c.date === "2099-01-07")
            compare(ahead.length, 1)
            compare(ahead[0].known.state, "ahead")
            // A day gone by has no mark (review of 3a2fbd4, later 7).
            compare(drawn.filter(c => c.date === "2099-01-05").length, 0)
            // The 05:00 mark lies over the night's shading: a tap opens the dose, not the night
            // (review of 3a2fbd4, later 16).
            let opened = null
            planning.open.connect(row => opened = row)
            const flick = root.flickIn(planning)
            flick.contentY = 0
            wait(20)
            const mark = flick.contentItem.mapToItem(planning, planning.gutter + planning.dayWidth + 1 + planning.lane / 2, 8)
            mouseClick(planning, mark.x, mark.y)
            verify(opened !== null, "opened")
            compare(opened.kind, "dose")
            compare(opened.srcKey, "m@5")
            // Its card's reference: its day, every dose due at its minute, its time (DoseCard.qml).
            compare([opened.date, opened.keys.join(" "), opened.when].join(" | "), "2099-01-06 | m@5 | 05:00")
        }

        // The keyboard reaches the doses' marks (DoseCard.qml, 14 December 2026): ↓ goes
        // from thing to thing in time order, the marks among them, a ring on the one it is
        // on and its words said; Enter opens its card with every dose due at its minute;
        // Alt+↓ never moves a dose.
        function test_agenda_dose_marks_by_keyboard() {
            const days = week()
            days[1].today = true
            days[1].doses = [dose("m@12", days[1], 720), dose("n@12", days[1], 720)]
            const planning = makeWeek({ days: days, today: "2099-01-06", now: days[1].start + 600 * 60, marks: null, readAt: 0 })
            let opened = null
            planning.open.connect(row => opened = row)
            planning.forceActiveFocus()
            const ring = root.find(root.flickIn(planning).contentItem, "doseMarkFocus")
            verify(ring !== null)
            verify(!ring.visible, "no ring before the keyboard reaches a mark")
            let steps = 0
            while (!planning.focusKey.startsWith("dose|") && steps < 20) {
                keyClick(Qt.Key_Down)
                steps++
            }
            compare(planning.focusKey, "dose|2099-01-06|720", "a dose's mark reached, in time order")
            const before = planning.ordered().map(r => r.key)
            verify(before.indexOf("dose|2099-01-06|720") > before.indexOf(planning.ordered().find(r => r.kind === "step").key), "after the morning's step")
            verify(ring.visible, "its ring")
            const box = planning.markBox(planning.focused())
            compare([ring.x + 2, ring.y + 2].join(" "), [box.x, box.y].join(" "))
            keyClick(Qt.Key_Down, Qt.AltModifier)
            compare(planning.nudge, null, "a dose is never moved")
            keyClick(Qt.Key_Return)
            verify(opened !== null, "Enter opens it")
            compare([opened.kind, opened.date, opened.keys.slice().sort().join(" "), opened.when].join(" | "), "dose | 2099-01-06 | m@12 n@12 | 12:00")
        }

        // A card taken by the hand fades where it was while it moves (review of 3a2fbd4, later 6).
        function test_agenda_card_fades_while_dragged() {
            const planning = makeWeek()
            const card = root.all(planning, c => c.key === "event:a.ics|2099-01-05" && c.away !== undefined)[0]
            verify(card !== undefined)
            verify(!card.away)
            const from = planningPoint(planning, 0, 630)
            const to = planningPoint(planning, 0, 700)
            mousePress(planning, from.x, from.y)
            for (let i = 1; i <= 8; i++)
                mouseMove(planning, from.x, from.y + (to.y - from.y) * i / 8)
            verify(card.away, "faded while it moves")
            compare(card.opacity, 0.3)
            mouseRelease(planning, to.x, to.y)
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
        }

        // One row a key (review of 3a2fbd4, later 14): a second copy of a key, given or already
        // in the model, is dropped, never left as a ghost.
        function test_agenda_one_row_a_key() {
            const planning = makeWeek()
            const model = Qt.createQmlObject("import QtQuick; ListModel {}", root)
            planning.diff(model, [{ key: "a", v: 1 }, { key: "a", v: 2 }, { key: "b", v: 3 }])
            compare(model.count, 2)
            compare([model.get(0).key, model.get(0).v, model.get(1).key].join(" "), "a 1 b")
            model.append({ key: "b", v: 4 })
            planning.diff(model, [{ key: "a", v: 1 }, { key: "b", v: 3 }])
            compare(model.count, 2)
            compare([model.get(0).key, model.get(1).key, model.get(1).v].join(" "), "a b 3")
            model.destroy()
        }

        // Show leaves out what it is told, on this device: the plan's steps,
        // meals and the night, doses, a calendar.
        function test_agenda_show_leaves_out() {
            const days = week()
            days[1].doses = [dose("m@8", days[1], 480)]
            const planning = makeWeek({ days: days })
            const repeater = root.find(planning, "planningThings")
            const kinds = () => {
                const out = []
                for (let i = 0; i < repeater.count; i++)
                    out.push(repeater.itemAt(i).kind)
                return out.sort().join(" ")
            }
            const marks = () => root.all(planning, c => c.keys !== undefined && c.minute !== undefined && c.known !== undefined).length
            compare(kinds(), "event event event event meal night night step")
            compare(marks(), 1)
            planning.hide = { steps: true }
            compare(kinds(), "event event event event meal night night")
            planning.hide = { needs: true, doses: true }
            compare(kinds(), "event event event event step")
            compare(marks(), 0)
            planning.hide = { calendars: ["local/c"] }
            compare(kinds(), "meal night night step")
            // Two calendars named alike: the one hidden alone, by its place (review of 3a2fbd4, later 11).
            const twins = week()
            twins[0].timed.push(event("twin.ics", twins[0], 1080, 1110, { collection: "remote/c" }))
            planning.days = twins
            wait(20)
            compare(kinds(), "event meal night night step")
        }

        // A time for you (docs/areas.md, "Time for you"): a band at its place with no words
        // drawn (the person's word of 15 December 2026), its title and the person's words said
        // to screen readers, its hours never written on it; no box, no grip, nothing dragged;
        // shown and hidden with meals and the night; on a computer and on a phone.
        function test_agenda_a_time_for_you_is_a_soft_band_data() {
            return [{ tag: "computer", width: 900 }, { tag: "phone", width: 412 }]
        }

        function test_agenda_a_time_for_you_is_a_soft_band(data) {
            const days = week()
            const band = placed({ id: "for-you:" + days[1].date + "/m", kind: "for-you", time: span(days[1], 1080, 1170), certainty: "usual", source: { type: "frame" }, can: { edit: "none", drag: "none" }, privacy: "frame", title: "capacity-gain-slot", line: "Music", owner: "for-you:m", tone: "quiet" }, days[1], 1080, 1170)
            days[1].timed.push(band)
            const planning = makeWeek({ width: data.width, days: days, today: days[1].date })
            const repeater = root.find(planning, "planningThings")
            let card = null
            for (let i = 0; i < repeater.count; i++) {
                if (repeater.itemAt(i).kind === "for-you")
                    card = repeater.itemAt(i)
            }
            verify(card !== null, "drawn")
            verify(card.isQuiet, "a soft band, as the plan's time for you")
            const words = root.all(card, c => c.visible && c.text !== undefined && String(c.text).indexOf("Music") >= 0)
            compare(words.length, 0, "the person's words are not drawn on it")
            verify(card.Accessible.name.indexOf("capacity-gain-slot, Music") === 0, "said to screen readers: " + card.Accessible.name)
            const hours = root.all(card, c => c.visible && c.text !== undefined && /18:00|19:30/.test(String(c.text)))
            compare(hours.length, 0, "its hours are not written on it")
            // Nothing to drag: pressed and moved, it asks nothing.
            const from = planningPoint(planning, data.width < 600 ? 0 : 1, 1100)
            drag(planning, from, Qt.point(from.x, from.y + 60))
            compare(mock.calls.length, 0, "nothing moved")
            // With meals and the night.
            const kinds = () => {
                const out = []
                for (let i = 0; i < repeater.count; i++)
                    out.push(repeater.itemAt(i).kind)
                return out
            }
            planning.hide = { steps: true }
            verify(kinds().indexOf("for-you") >= 0, "not a step")
            planning.hide = { needs: true }
            verify(kinds().indexOf("for-you") < 0, "hidden with meals and the night")
        }

        // The quiet bands (time for you, the time kept free in case steps take longer, the
        // plan's time for you) draw no words in the Day nor in the Week: they sat behind the
        // cards laid over them (the person's word of 15 December 2026). Each keeps its place,
        // its name for screen readers, and its words on hover.
        function test_agenda_quiet_bands_draw_no_words_data() {
            return [{ tag: "day", one: true }, { tag: "week", one: false }]
        }

        function test_agenda_quiet_bands_draw_no_words(data) {
            const days = week()
            const band = (kind, from, to, title, line, owner) => placed({ id: kind + ":" + days[1].date + "/" + from, kind: kind, time: span(days[1], from, to), certainty: "usual", source: { type: "frame" }, can: { edit: "none", drag: "none" }, privacy: "frame", title: title, line: line, owner: owner, tone: "quiet" }, days[1], from, to)
            days[1].timed.push(band("for-you", 420, 500, "capacity-gain-slot", "Music", "for-you:m"))
            days[1].timed.push(band("slack", 600, 660, "capacity-slack", "", ""))
            days[1].timed.push(band("gain", 660, 720, "capacity-gain-slot", "", ""))
            days[1].timed.push(band("travel", 720, 745, "travel-band", "", ""))
            const planning = makeWeek(data.one ? { days: [days[1]], today: days[1].date } : { days: days, today: days[1].date })
            compare(planning.single, data.one)
            const repeater = root.find(planning, "planningThings")
            const cardOf = kind => {
                for (let i = 0; i < repeater.count; i++) {
                    if (repeater.itemAt(i).kind === kind)
                        return repeater.itemAt(i)
                }
                return null
            }
            const said = { "for-you": "capacity-gain-slot, Music", slack: "capacity-slack", gain: "capacity-gain-slot", travel: "travel-band" }
            const tipped = { "for-you": "capacity-gain-slot · Music", slack: "capacity-slack", gain: "capacity-gain-slot", travel: "travel-band" }
            for (const kind of ["for-you", "slack", "gain", "travel"]) {
                const card = cardOf(kind)
                verify(card !== null, kind + ": drawn")
                verify(card.isQuiet, kind + ": a quiet band")
                verify(card.height > 0 && card.width > 0, kind + ": at its place")
                const drawn = root.all(card, c => c.visible && c.text !== undefined && String(c.text) !== "")
                compare(drawn.length, 0, kind + ": no words drawn: " + drawn.map(c => c.text))
                verify(card.Accessible.name.indexOf(said[kind] + ", ") === 0, kind + ": its name for screen readers: " + card.Accessible.name)
                const tip = root.find(card, "quietBandTip")
                verify(tip !== null, kind + ": its words on hover")
                compare(tip.ToolTip.text, tipped[kind])
            }
            // The other cards keep their words.
            verify(root.all(cardOf("step"), c => c.visible && c.text === "letter").length === 1, "a step still says its title")
            verify(root.find(cardOf("step"), "quietBandTip") === null, "a card that says its words has no tip")
            // The pointer resting on a band: its words in a tip; moved off it, gone.
            for (const kind of ["slack", "for-you"]) {
                const card = cardOf(kind)
                const tip = root.find(card, "quietBandTip")
                verify(!tip.ToolTip.visible, kind + ": no tip before the pointer comes")
                mouseMove(card, card.width / 2, card.height / 2)
                tryVerify(() => tip.ToolTip.visible, 3000, kind + ": hovered, its words show")
                compare(planning.tipKey, card.key)
                mouseMove(planning, 1, 1)
                tryVerify(() => !tip.ToolTip.visible, 3000, kind + ": the pointer gone, the tip goes")
            }
            const stepCard = cardOf("step")
            mouseMove(stepCard, stepCard.width / 2, stepCard.height / 2)
            wait(20)
            compare(planning.tipKey, "", "a card that says its words gets no tip")
            mouseMove(planning, 1, 1)
        }

        // On a phone the Week is a day planner (the person's word of 26 November, built 6 December
        // 2026): hours down, days across, three in view and the rest sideways, opening on
        // today; a swipe goes to the other days, the hours' words staying at the left; a
        // day's title opens it, a thing opens as on a computer, a tap on an empty stretch
        // shows the "+", and a long press carries a thing to another day.
        function test_agenda_a_phone_s_week_is_a_day_planner() {
            const days = week().concat(["2099-01-08", "2099-01-09", "2099-01-10", "2099-01-11"].map(v3day))
            days[3].today = true
            days[3].doses = [dose("m@8", days[3], 480)]
            const planning = makeWeek({ width: 412, height: 800, days: days, today: days[3].date })
            verify(!planning.listed, "never a list")
            verify(planning.sideways)
            compare(planning.daysInView, 3)
            verify(planning.dayWidth >= planning.dayLeast, "a day keeps its width: " + planning.dayWidth)
            verify(root.find(planning, "planningThings").count > 0, "the hours are made")
            const flick = root.flickIn(planning)
            tryCompare(flick, "contentX", 3 * planning.dayWidth, 2000, "opened on today, first in view")
            compare(flick.width, planning.width, "the days going sideways never widen the view")
            verify(root.find(planning, "hoursGutter").visible, "the hours' words stay at the left")
            // A swipe to the left: the days before.
            flick.contentX = 0
            compare(planning.sideX, 0)
            // A day's title opens that day, its column scrolled with the hours.
            let day = "", opened = ""
            planning.openDay.connect(d => day = d)
            planning.open.connect(row => opened = row.kind + " " + row.srcKey)
            const title = root.all(planning, c => c.text !== undefined && typeof c.text === "string" && c.text.indexOf("Tue") === 0 && c.visible)[0]
            verify(title !== undefined, "Tuesday's title")
            mouseClick(title, title.width / 2, title.height / 2)
            compare(day, days[1].date)
            // A double tap on an appointment opens it, as on a computer.
            const at = planningPoint(planning, 0, 630)
            mouseDoubleClickSequence(planning, at.x, at.y)
            compare(opened, "event a.ics")
            // A tap on an empty stretch: the "+" there.
            planning.plus = null
            const empty = planningPoint(planning, 2, 900)
            mouseClick(planning, empty.x, empty.y)
            verify(planning.plus !== null && planning.plus.column === 2, JSON.stringify(planning.plus))
            planning.plus = null
            // A long press carries Monday's appointment to Tuesday.
            mock.calls = []
            const from = planningPoint(planning, 0, 630)
            const to = planningPoint(planning, 1, 630)
            touchEvent(planning).press(0, planning, from.x, from.y).commit()
            wait(700)
            for (let i = 1; i <= 6; i++)
                touchEvent(planning).move(0, planning, from.x + (to.x - from.x) * i / 6, from.y).commit()
            touchEvent(planning).release(0, planning, to.x, to.y).commit()
            wait(50)
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare(mock.calls[0].what, "moveEvent", JSON.stringify(mock.calls))
        }

            // Health's timeline's ways, on the agenda before it goes (the unified
        // agenda, part 5): a meal let go where it was changes nothing; a click
        // chooses it, a double click opens it, a right click asks for its
        // menu, none changes anything.
        function test_agenda_a_meal_let_go_in_place_tapped_or_asked() {
            const planning = makeWeek()
            drag(planning, planningPoint(planning, 1, 760), planningPoint(planning, 1, 761))
            compare(mock.calls.length, 0, JSON.stringify(mock.calls))
            let opened = "", menu = ""
            planning.open.connect(row => opened = row.kind + " " + row.srcKey)
            planning.menu.connect(row => menu = row.kind + " " + row.srcKey)
            const lunch = planningPoint(planning, 1, 760)
            // Past the double-click time since the press let go just before.
            wait(600)
            mouseClick(planning, lunch.x, lunch.y)
            compare(planning.timesKey, "need:2099-01-06/meal:1|2099-01-06", "a click chooses it")
            compare(opened, "", "a click opens nothing")
            mouseDoubleClickSequence(planning, lunch.x, lunch.y)
            mouseClick(planning, lunch.x, lunch.y, Qt.RightButton)
            compare([opened, menu].join(" | "), "meal meal:1 | meal meal:1")
            compare(mock.calls.length, 0)
        }

        // Tasks ▸ The day's way, on the agenda before it goes: an appointment
        // taken by the time kept before it (its lighter end) moves whole, its
        // length kept.
        function test_agenda_an_appointment_taken_by_its_lead_moves_whole() {
            const days = week()
            const time = span(days[2], 600, 660, 570, 660)
            days[2].timed = [placed({ id: "event:m.ics", kind: "event", time: time, source: { type: "calendar", key: "m.ics", uid: "m", start: time.at, recurring: false, calendar: "c", collection: "local/c" }, can: { edit: "event", drag: "event", ends: true }, title: "Meeting" }, days[2], 600, 660, { detail: { end: time.until } })]
            const planning = makeWeek({ days: days })
            drag(planning, planningPoint(planning, 2, 580), planningPoint(planning, 2, 610))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].what, mock.calls[0].key, mock.calls[0].newStart - days[2].start, mock.calls[0].newEnd - mock.calls[0].newStart].join(" "), ["moveEvent", "m.ics", 630 * 60, 3600].join(" "))
        }

        // A meeting you organize (decision 8 of the event card) moves, once "Moving it
        // tells every guest" is answered Move; Cancel leaves it where it was.
        function test_agenda_a_meeting_you_organize_says_first_it_tells_every_guest() {
            const days = week()
            const time = span(days[2], 600, 660)
            days[2].timed = [placed({ id: "event:o.ics", kind: "event", time: time, source: { type: "calendar", key: "o.ics", uid: "o", start: time.at, recurring: false, calendar: "c", collection: "local/c" }, can: { edit: "event", drag: "event", ends: true, tells: true }, title: "Planning" }, days[2], 600, 660, { detail: { end: time.until, with_others: true } })]
            const planning = makeWeek({ days: days })
            const asked = () => {
                for (let i = 0; i < planning.children.length; i++)
                    if (planning.children[i].item && planning.children[i].item.objectName === "agendaMoveTells")
                        return planning.children[i].item
                return null
            }
            drag(planning, planningPoint(planning, 2, 610), planningPoint(planning, 2, 640))
            compare(mock.calls.length, 0, "asked first")
            verify(asked() !== null && asked().opened)
            compare(asked().sentence, "invite-move-tells")
            asked().accept()
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].what, mock.calls[0].key, mock.calls[0].newStart - days[2].start].join(" "), ["moveEvent", "o.ics", 630 * 60].join(" "))
            mock.calls = []
            planning.days = week()
            wait(20)
            planning.days = days
            wait(20)
            drag(planning, planningPoint(planning, 2, 610), planningPoint(planning, 2, 660))
            verify(asked().opened)
            asked().reject()
            compare(mock.calls.length, 0, "Cancel: nothing moved")
            verify(planning.landed === null)
        }

        // Nothing moves to before now, nor on a day gone by: a pinned step dragged to
        // before now is given a time from now on (`blocks::pin`'s rule); a meal
        // its writer says cannot move (a day past, or over: `can.drag` none) stays.
        function test_agenda_nothing_moves_before_now() {
            const days = week()
            days[1].timed[0] = step("letter", days[1], 540, 570, true)
            days[1].timed[1].item.can = { edit: "none", drag: "none", ends: false, why: "need-past" }
            const planning = makeWeek({ days: days, now: days[1].start + 600 * 60, today: days[1].date })
            drag(planning, planningPoint(planning, 1, 550), planningPoint(planning, 1, 480))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].what, mock.calls[0].at].join(" "), "pinTask 2099-01-06T10:00")
            mock.calls = []
            drag(planning, planningPoint(planning, 1, 760), planningPoint(planning, 1, 800))
            compare(mock.calls.length, 0, JSON.stringify(mock.calls))
        }

        // A phone's Day reads as Health's readable timeline did: an hour of 56
        // points at least; a swipe up scrolls and moves nothing; a long press
        // picks a meal up, the view holding still, and lets it go where the
        // finger lifts; a long press let go in place asks for its menu.
        function test_agenda_phone_day_holds_and_scrolls() {
            const days = [week()[1]]
            const planning = makeWeek({ width: 412, height: 400, days: days })
            verify(planning.hourHeight >= 56, "an hour: " + planning.hourHeight)
            const flick = root.flickIn(planning)
            flick.contentY = planning.yOf(700) - 40
            const before = flick.contentY
            const lunch = planningPoint(planning, 0, 760)
            touchEvent(planning).press(0, planning, lunch.x, lunch.y).commit()
            for (let i = 1; i <= 6; i++)
                touchEvent(planning).move(0, planning, lunch.x, lunch.y - 20 * i).commit()
            touchEvent(planning).release(0, planning, lunch.x, lunch.y - 120).commit()
            wait(50)
            verify(flick.contentY > before + 20, "scrolled: " + before + " → " + flick.contentY)
            compare(mock.calls.length, 0, JSON.stringify(mock.calls))
            flick.contentY = planning.yOf(700) - 40
            const held = planningPoint(planning, 0, 760)
            touchEvent(planning).press(0, planning, held.x, held.y).commit()
            wait(700)
            const scroll = flick.contentY
            const down = planning.yOf(790) - planning.yOf(760)
            for (let i = 1; i <= 6; i++)
                touchEvent(planning).move(0, planning, held.x, held.y + down * i / 6).commit()
            touchEvent(planning).release(0, planning, held.x, held.y + down).commit()
            wait(50)
            compare(flick.contentY, scroll, "the view held still")
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].what, mock.calls[0].edit.action, mock.calls[0].edit.from].join(" "), "dragNeed move 12:40")
            mock.calls = []
            let menu = ""
            planning.menu.connect(row => menu = row.kind + " " + row.srcKey)
            const again = planningPoint(planning, 0, 760)
            touchEvent(planning).press(0, planning, again.x, again.y).commit()
            wait(700)
            touchEvent(planning).release(0, planning, again.x, again.y).commit()
            wait(50)
            compare(menu, "meal meal:1")
            compare(mock.calls.length, 0)
        }

        // A phone's Day: a swipe across goes to the next day or the one before; up and down scrolls.
        function test_agenda_phone_day_swipes() {
            const days = [week()[1]]
            const planning = makeWeek({ width: 412, height: 800, days: days })
            verify(planning.single && planning.narrow)
            let turned = 0
            planning.turn.connect(steps => turned += steps)
            const swipe = (dx, dy) => {
                const at = Qt.point(250, 400)
                touchEvent(planning).press(0, planning, at.x, at.y).commit()
                for (let i = 1; i <= 8; i++)
                    touchEvent(planning).move(0, planning, at.x + dx * i / 8, at.y + dy * i / 8).commit()
                touchEvent(planning).release(0, planning, at.x + dx, at.y + dy).commit()
                wait(50)
            }
            swipe(-200, 0)
            compare(turned, 1)
            swipe(200, 10)
            compare(turned, 0)
            swipe(10, -200)
            compare(turned, 0, "a scroll turns no day")
            compare(mock.calls.length, 0)
        }

        // Every block says its name (decision 10): meals, naps and the night in the
        // Week as in the Day; never its times, which its accessible name keeps.
        function test_timeline_every_block_is_named_never_timed() {
            const days = week()
            days[1].timed[1].when = "12:30 – 13:00"
            days[0].timed[0].when = "10:00 – 11:00"
            const planning = makeWeek({ days: days })
            const shown = () => root.all(planning, c => typeof c.text === "string" && c.visible && c.text !== "").map(c => c.text)
            verify(shown().indexOf("Lunch") >= 0, "the Week names lunch: " + JSON.stringify(shown()))
            verify(shown().filter(t => t === "Night").length >= 2, "both parts of the night named: " + JSON.stringify(shown()))
            verify(!shown().some(t => t.indexOf("10:00 – 11:00") >= 0 || t.indexOf("12:30 – 13:00") >= 0), "no times on the cards: " + JSON.stringify(shown()))
            const repeater = root.find(planning, "planningThings")
            let named = ""
            for (let i = 0; i < repeater.count; i++)
                if (repeater.itemAt(i).key === "event:a.ics|2099-01-05")
                    named = repeater.itemAt(i).Accessible.name
            compare(named, "a.ics, 10:00 – 11:00", "its times said to screen readers")
            const day = makeWeek({ days: [days[1]] })
            verify(root.all(day, c => c.text === "Lunch" && c.visible).length === 1, "and in the Day")
        }

        // A click shows a block's times over it (with what is kept around it) and
        // chooses it; a double click opens it; Esc lets go (decision 9).
        function test_timeline_a_click_shows_the_times_a_double_click_opens() {
            const days = week()
            const time = span(days[2], 600, 660, 575, 690)
            days[2].timed = [placed({ id: "event:far.ics", kind: "event", time: time, source: { type: "calendar", key: "far.ics", uid: "far", start: time.at, recurring: false, calendar: "c", collection: "local/c" }, can: { edit: "event", drag: "event", ends: true }, title: "Far" }, days[2], 600, 660, { detail: { end: time.until } })]
            const planning = makeWeek({ days: days })
            let opened = ""
            planning.open.connect(row => opened = row.srcKey)
            const times = root.find(planning, "timelineTimes")
            verify(!times.visible)
            const at = planningPoint(planning, 0, 630)
            mouseClick(planning, at.x, at.y)
            compare(planning.timesKey, "event:a.ics|2099-01-05")
            verify(times.visible)
            compare(times.children[0].text, "10:00 – 11:00")
            compare(root.all(planning, c => c.objectName === "timelineGrip").length, 2, "its two grips")
            wait(600)
            compare(opened, "", "a click opens nothing")
            mouseDoubleClickSequence(planning, at.x, at.y)
            compare(opened, "a.ics")
            // What is kept around it, on a second line.
            const far = planningPoint(planning, 2, 630)
            mouseClick(planning, far.x, far.y)
            compare(times.children[0].text, "10:00 – 11:00\nagenda-times-leave(09:35) · agenda-times-back(11:30)")
            planning.forceActiveFocus()
            keyClick(Qt.Key_Escape)
            compare(planning.timesKey, "")
            verify(!times.visible)
        }

        // An edge by its top or its bottom, by five minutes, fifteen at least
        // (decision 3): an event's start, a meal's getting ready.
        function test_timeline_edges_top_and_bottom_fifteen_minutes_at_least() {
            const planning = makeWeek()
            const days = planning.days
            drag(planning, planningPoint(planning, 0, 600, 3), planningPoint(planning, 0, 570, 3))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].newStart - days[0].start, mock.calls[0].newEnd - days[0].start].join(" "), [570 * 60, 660 * 60].join(" "))
            mock.calls = []
            planning.days = week()
            wait(20)
            // Its end dragged above its start: fifteen minutes long.
            drag(planning, planningPoint(planning, 0, 660, -3), planningPoint(planning, 0, 560, -3))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare(mock.calls[0].newEnd - mock.calls[0].newStart, 900)
            mock.calls = []
            planning.days = week()
            wait(20)
            // Lunch's top: its getting ready from 11:40, its end kept.
            drag(planning, planningPoint(planning, 1, 730, 3), planningPoint(planning, 1, 700, 3))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].what, mock.calls[0].edit.action, mock.calls[0].edit.from, mock.calls[0].edit.to].join(" "), "dragNeed times 11:40 13:00")
        }

        // What may not move says why when dragged (a calendar only read, a meeting with others).
        function test_timeline_a_fixed_thing_says_why() {
            const days = week()
            days[0].timed[1].item.can.why = "agenda-read-only"
            const planning = makeWeek({ days: days })
            drag(planning, planningPoint(planning, 0, 750), planningPoint(planning, 0, 800))
            compare(mock.calls.length, 0)
            compare(mock.status, "agenda-read-only")
        }

        // An empty stretch: a click shows the "+" from its quarter, as long as a new
        // event; a second click makes it; a double click makes it at once (decision 5).
        function test_timeline_the_plus_of_an_empty_stretch() {
            const planning = makeWeek()
            let asked = []
            planning.newRange.connect((day, from, to) => asked.push([day, from, to].join(" ")))
            const plus = root.find(planning, "timelinePlus")
            const at = planningPoint(planning, 0, 487)
            mouseClick(planning, at.x, at.y)
            verify(plus.visible)
            compare([planning.plus.column, planning.plus.minute, planning.plus.length].join(" "), "0 480 30")
            compare(asked.length, 0)
            wait(600)
            mouseClick(planning, at.x, at.y)
            compare(asked, ["2099-01-05 480 510"])
            verify(!plus.visible, "gone once made")
            // A click on a thing lets go of it.
            wait(600)
            mouseClick(planning, at.x, at.y)
            verify(plus.visible)
            const thing = planningPoint(planning, 0, 630)
            mouseClick(planning, thing.x, thing.y)
            verify(!plus.visible)
            wait(600)
            // A double click on an empty stretch: at once.
            const later = planningPoint(planning, 1, 1100)
            mouseDoubleClickSequence(planning, later.x, later.y)
            compare(asked[1], "2099-01-06 1095 1125")
        }

        // Without a mouse (decision 8): Down chooses the first thing; Alt+Down moves it by
        // five minutes, written once the keys rest; Alt+Shift+Down its end; Right shows the
        // "+", which the arrows move by quarters, and Enter makes its event.
        function test_timeline_the_keyboard_moves_and_makes() {
            const planning = makeWeek()
            const days = planning.days
            planning.forceActiveFocus()
            keyClick(Qt.Key_Down)
            compare(planning.timesKey, "event:a.ics|2099-01-05")
            keyClick(Qt.Key_Down, Qt.AltModifier)
            keyClick(Qt.Key_Down, Qt.AltModifier)
            compare(mock.calls.length, 0, "not while the keys go")
            verify(planning.nudge !== null)
            tryVerify(() => mock.calls.length === 1, 3000)
            compare([mock.calls[0].what, mock.calls[0].newStart - days[0].start, mock.calls[0].newEnd - days[0].start].join(" "), ["moveEvent", 610 * 60, 670 * 60].join(" "))
            mock.calls = []
            planning.days = week()
            wait(20)
            keyClick(Qt.Key_Down, Qt.AltModifier | Qt.ShiftModifier)
            tryVerify(() => mock.calls.length === 1, 3000)
            compare([mock.calls[0].newStart - days[0].start, mock.calls[0].newEnd - days[0].start].join(" "), [600 * 60, 665 * 60].join(" "))
            let asked = ""
            planning.newRange.connect((day, from, to) => asked = [day, from, to].join(" "))
            keyClick(Qt.Key_Right)
            verify(planning.plus !== null)
            compare(planning.plus.minute, 600)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Return)
            compare(asked, "2099-01-06 615 645")
        }

        // Two moves without a rest between: the first is written as the second begins; the
        // same thing's end then moves from where the first left it.
        function test_timeline_two_moves_at_once_are_both_written() {
            const planning = makeWeek()
            const days = planning.days
            planning.forceActiveFocus()
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Down, Qt.AltModifier)
            keyClick(Qt.Key_Down, Qt.AltModifier | Qt.ShiftModifier)
            compare(mock.calls.length, 1, "the first written")
            compare([mock.calls[0].newStart - days[0].start, mock.calls[0].newEnd - days[0].start].join(" "), [605 * 60, 665 * 60].join(" "))
            tryVerify(() => mock.calls.length === 2, 3000)
            compare([mock.calls[1].newStart - days[0].start, mock.calls[1].newEnd - days[0].start].join(" "), [605 * 60, 670 * 60].join(" "))
        }

        // Alt+→ and Alt+←: a day later, a day before, at the same hour, one write once the keys rest;
        // on a day not shown, drawn where it was and its times saying the day; a meal stays on its day.
        function test_timeline_the_keyboard_moves_a_thing_by_days() {
            const planning = makeWeek()
            const days = planning.days
            planning.forceActiveFocus()
            keyClick(Qt.Key_Down)
            compare(planning.timesKey, "event:a.ics|2099-01-05")
            keyClick(Qt.Key_Left, Qt.AltModifier)
            verify(planning.plus === null, "not the + of an empty stretch")
            verify(planning.nudged().text.indexOf(", ") > 0, "its day said: " + planning.nudged().text)
            compare(planning.nudged().start + planning.nudged().drawn, days[0].start + 600 * 60, "drawn at its hour")
            keyClick(Qt.Key_Right, Qt.AltModifier)
            keyClick(Qt.Key_Right, Qt.AltModifier)
            keyClick(Qt.Key_Down, Qt.AltModifier)
            compare(planning.nudged().column, 1)
            compare(mock.calls.length, 0, "not while the keys go")
            tryVerify(() => mock.calls.length === 1, 3000)
            compare([mock.calls[0].what, mock.calls[0].newStart - days[1].start, mock.calls[0].newEnd - days[1].start].join(" "), ["moveEvent", 605 * 60, 665 * 60].join(" "))
        }

        // The hour stays across a change of hour (the last Sunday of October: a day of 25 hours).
        function test_timeline_a_day_away_keeps_its_hour() {
            const planning = makeWeek()
            const change = 1792890000 // 2026-10-25 01:00 UTC
            mock.zoneOffset = at => at < change ? 7200000 : 3600000
            const morning = 1792828800 // 2026-10-24 10:00 in Paris (08:00 UTC)
            compare(planning.dayAway(morning, 1) - morning, 25 * 3600)
            compare(planning.dayAway(planning.dayAway(morning, 1), -1), morning)
            compare(planning.dayAway(morning, -1) - morning, -24 * 3600)
            mock.zoneOffset = undefined
        }

        // A move watched until the plan answers (decision 7): the tasks of its day whose
        // steps moved, said with its line, with "Every day" for a meal.
        function test_timeline_tasks_moved_around_it_are_said() {
            const planning = makeWeek()
            let said = []
            planning.moveSaid.connect((line, more, everyDay) => said.push([line, more, everyDay ? everyDay.date + " " + everyDay.key : ""].join(" | ")))
            drag(planning, planningPoint(planning, 1, 755), planningPoint(planning, 1, 790))
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            mock.undoLine = "Lunch moved"
            compare(said[said.length - 1], "Lunch moved |  | 2099-01-06 meal:1", "its line, Every day")
            // The plan answers: the step of that day moved.
            const again = week()
            again[1].timed[0] = step("letter", again[1], 600, 630, false)
            planning.days = again
            wait(20)
            compare(said[said.length - 1], "Lunch moved | agenda-tasks-moved | 2099-01-06 meal:1")
            // Undo, or another act: no longer this move's.
            mock.undoLine = ""
            planning.days = week()
            wait(20)
            verify(planning.watch === null)
        }

        // A phone (decision 6): a long press shows a block's grips; a finger on one
        // takes that edge at once, the view holding still.
        function test_timeline_a_phone_s_grips() {
            const days = [week()[1]]
            const planning = makeWeek({ width: 412, height: 400, days: days })
            const flick = root.flickIn(planning)
            flick.contentY = planning.yOf(700) - 40
            const held = planningPoint(planning, 0, 760)
            touchEvent(planning).press(0, planning, held.x, held.y).commit()
            wait(700)
            touchEvent(planning).release(0, planning, held.x, held.y).commit()
            wait(50)
            compare(planning.timesKey, "need:2099-01-06/meal:1|2099-01-06")
            compare(root.all(planning, c => c.objectName === "timelineGrip" && c.visible).length, 2)
            mock.calls = []
            const scroll = flick.contentY
            const bottom = planningPoint(planning, 0, 780)
            const down = planning.yOf(810) - planning.yOf(780)
            touchEvent(planning).press(0, planning, bottom.x, bottom.y).commit()
            for (let i = 1; i <= 6; i++)
                touchEvent(planning).move(0, planning, bottom.x, bottom.y + down * i / 6).commit()
            touchEvent(planning).release(0, planning, bottom.x, bottom.y + down).commit()
            wait(50)
            compare(flick.contentY, scroll, "the view held still")
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].what, mock.calls[0].edit.action, mock.calls[0].edit.from, mock.calls[0].edit.to].join(" "), "dragNeed times 12:10 13:30")
        }

        // A tentative event (to be confirmed) is drawn with a dashed outline, one shape for
        // the whole timeline; a cancelled one struck through (the event card, 5 November 2026).
        function test_timeline_tentative_dashed_cancelled_struck() {
            const days = week()
            days[0].timed[0].detail.tentative = true
            days[0].timed[2].detail.cancelled = true
            const planning = makeWeek({ days: days })
            compare(planning.tentativeOutlines.length, 1)
            verify(root.find(planning, "tentativeOutlines").visible)
            verify(root.all(planning, c => c.font !== undefined && c.font.strikeout === true && c.text === "r.ics").length === 1, "struck through")
        }

        // A busy week far ahead, as the stand-in profile's: each day three
        // appointments, two steps, lunch and dinner, the night, two doses; a
        // nap on two days, an all-day appointment on one.
        // An event on another clock says both its times over it once chosen, on a
        // phone's Week as anywhere (`Placed.both`, which the Week's list said before
        // 6 December 2026); one on the zone shown, its own times alone.
        function test_an_event_on_another_clock_says_both_times() {
            const days = week().concat(["2099-01-08", "2099-01-09", "2099-01-10", "2099-01-11"].map(v3day))
            const there = event("call.ics", days[1], 600, 660)
            there.both = "10:00 – 11:00 here · 09:00 – 10:00 UTC"
            days[1].timed = [there, event("here.ics", days[1], 720, 780)]
            const planning = makeWeek({ width: 412, height: 800, days: days, today: days[1].date })
            verify(!planning.listed, "a phone's Week: a day planner")
            const at = planningPoint(planning, 1, 630)
            mouseClick(planning, at.x, at.y)
            const times = root.find(planning, "timelineTimes")
            tryVerify(() => times.visible, 2000)
            compare(times.children[0].text, "10:00 – 11:00\n10:00 – 11:00 here · 09:00 – 10:00 UTC")
            const here = planningPoint(planning, 1, 750)
            mouseClick(planning, here.x, here.y)
            compare(times.children[0].text, "12:00 – 13:00")
        }

        // The zoom of the Day and the Week: its first value from the view's height (a
        // working day of 10 hours fits); Ctrl and the wheel, Ctrl and + or −, − and +, and a
        // pinch change it, the hour under the pointer or the fingers staying in place; never
        // under legible hours nor past four points a minute; kept on this device and read
        // again by the next timeline made.
        function test_agenda_zoom_keeps_its_hour_and_its_value() {
            mock.numbers = {}
            const planning = makeWeek({ workingHours: 10, days: [week()[1]] })
            const flick = root.flickIn(planning)
            compare(planning.zoomHour, 0, "none kept yet")
            verify(Math.abs(planning.hourHeight - flick.height / 10) < 1, "a working day fits: " + planning.hourHeight + " for " + flick.height)
            // Ctrl and the wheel over 12:00: closer, 12:00 still under the pointer.
            flick.contentY = planning.yOf(600)
            const at = planningPoint(planning, 0, 720)
            const before = flick.contentItem.mapToItem(planning, 0, planning.yOf(720)).y
            const first = planning.hourHeight
            mouseWheel(planning, at.x, at.y, 0, 240, Qt.NoButton, Qt.ControlModifier)
            verify(planning.hourHeight > first, "closer: " + first + " → " + planning.hourHeight)
            verify(Math.abs(flick.contentItem.mapToItem(planning, 0, planning.yOf(720)).y - before) <= 2, "12:00 stayed under the pointer")
            // The keys, with their modifier only.
            planning.forceActiveFocus()
            const wheeled = planning.hourHeight
            keyClick(Qt.Key_Minus, Qt.ControlModifier)
            verify(planning.hourHeight < wheeled, "Ctrl and −: farther")
            keyClick(Qt.Key_Minus)
            const kept = planning.hourHeight
            verify(Math.abs(kept - wheeled / 1.2) < 0.5, "− alone does nothing")
            keyClick(Qt.Key_Plus, Qt.ControlModifier)
            verify(Math.abs(planning.hourHeight - wheeled) < 0.5, "Ctrl and +: closer")
            // The buttons, and the bounds.
            for (let i = 0; i < 30; i++)
                root.find(planning, "agendaZoomOut").clicked()
            compare(planning.hourHeight, planning.zoomLeast, "never under legible hours")
            verify(!root.find(planning, "agendaZoomOut").enabled)
            verify(planning.zoomLeast >= 24)
            for (let i = 0; i < 40; i++)
                root.find(planning, "agendaZoomIn").clicked()
            compare(planning.hourHeight, planning.zoomMost, "never past four points a minute")
            compare(planning.zoomMost, 240)
            // A pinch with two fingers: farther, the hour between them staying. Its six moves each
            // arrive on their own (tools/qml-test.sh): merged by a busy computer's frames, the pinch
            // began on the last of them and zoomed nothing (« pinched: farther 160 »).
            planning.zoomTo(160)
            flick.contentY = planning.yOf(600)
            // Beside the Day's column, capped at a readable width since design B: the fingers on
            // the hours' empty room, never on a card (which a press would take).
            const middle = Qt.point(planningPoint(planning, 0, 690).x + planning.dayWidth / 2 + 40, planningPoint(planning, 0, 690).y)
            const between = flick.contentItem.mapToItem(planning, 0, planning.yOf(690)).y
            const seq = touchEvent(planning)
            seq.press(0, planning, middle.x - 10, middle.y - 80).press(1, planning, middle.x + 10, middle.y + 80).commit()
            for (let i = 1; i <= 6; i++)
                seq.move(0, planning, middle.x - 10, middle.y - 80 + i * 5).move(1, planning, middle.x + 10, middle.y + 80 - i * 5).commit()
            seq.release(0, planning, middle.x - 10, middle.y - 50).release(1, planning, middle.x + 10, middle.y + 50).commit()
            verify(planning.hourHeight < 160, "pinched: farther " + planning.hourHeight)
            verify(Math.abs(flick.contentItem.mapToItem(planning, 0, planning.yOf(690)).y - between) <= 6, "the hour between the fingers stayed: " + between + " → " + flick.contentItem.mapToItem(planning, 0, planning.yOf(690)).y + " hour " + planning.hourHeight + " y " + flick.contentY)
            // Kept on this device, and read by the next timeline.
            tryVerify(() => Math.abs((mock.numbers["agenda-hour"] || 0) - planning.hourHeight) < 0.01, 2000, "kept: " + JSON.stringify(mock.numbers))
            const next = makeWeek({ days: [week()[1]] })
            compare(next.hourHeight, planning.hourHeight, "read again")
            mock.numbers = {}
        }

        // Each move a test commits reaches the window as it was sent (tools/qml-test.sh turns Qt's
        // touch compression off). Merged into one by the window's next frame, the six moves of a pinch
        // came at once on a busy computer: the pinch began on its last move and had none left to zoom
        // with, and this file's pinches failed now and then.
        function test_each_touch_move_a_test_commits_arrives_on_its_own() {
            const pad = createTemporaryObject(fingerComponent, root)
            waitForRendering(pad)
            const seq = touchEvent(pad)
            seq.press(0, pad, 100, 20).commit()
            for (let i = 1; i <= 5; i++)
                seq.move(0, pad, 100, 20 + i * 20).commit()
            seq.release(0, pad, 100, 140).commit()
            const moves = [40, 60, 80, 100, 120]
            compare(moves.filter(y => pad.seen.indexOf(y) >= 0), moves, "every move seen: " + JSON.stringify(pad.seen))
        }

        function busyWeek() {
            const dates = ["2099-01-05", "2099-01-06", "2099-01-07", "2099-01-08", "2099-01-09", "2099-01-10", "2099-01-11", "2099-01-12"]
            const days = dates.map(v3day)
            for (let i = 0; i < 7; i++) {
                const day = days[i]
                day.hours_from = 540
                day.hours_to = 1020
                day.timed = [event("a" + i + ".ics", day, 600, 660), event("b" + i + ".ics", day, 840, 900, { recurring: true }), event("c" + i + ".ics", day, 960, 1020, { read_only: true }),
                    step("letter" + i, day, 540, 570, false), step("form" + i, day, 690, 720, i % 2 === 0),
                    meal("meal:1", day, 730, 750, 780, 780), meal("meal:2", day, 1140, 1150, 1200, 1210)]
                if (i % 3 === 0)
                    day.timed.push(placed({ id: "need:" + day.date + "/nap:0", kind: "nap", time: span(day, 870, 900), certainty: "usual", source: { type: "needs", date: day.date, key: "nap:0" }, can: { edit: "need", drag: "need", ends: true }, privacy: "health", title: "Nap" }, day, 870, 900))
                if (i === 2)
                    day.head = [placed({ id: "event:fair.ics", kind: "event", time: { type: "days", start: day.start, end: day.start + 86400 }, source: { type: "calendar", key: "fair.ics", uid: "fair", start: day.start, recurring: false, calendar: "c", collection: "local/c" }, can: { edit: "event", drag: "none", ends: false }, title: "Fair" }, day, 0, 1440)]
                day.doses = [dose("m@8|" + i, day, 480), dose("m@20|" + i, day, 1200)]
                night(day, days[i + 1], 1350, 1380, 420)
            }
            return days.slice(0, 7)
        }

        // Review 25 R25-20: a pinch whose fingers start on a card (10:00 to 11:00, the common case
        // on a phone, where cards cover most of the column) zooms, as one on the empty room does.
        // Review 29 R29-18: on the real card (`a.ics`, the first day's 10:00–11:00), both fingers
        // inside it; the view's readiness waited for, never a fixed pause. One pinch: each move
        // arrives on its own (test_each_touch_move_a_test_commits_arrives_on_its_own), where the
        // window's frames once merged them under load and the pinch had to be tried three times.
        function test_a_pinch_that_starts_on_a_card_zooms() {
            mock.numbers = {}
            const planning = makeWeek({ workingHours: 10, days: [week()[0]] })
            const flick = root.flickIn(planning)
            tryVerify(() => flick.height > 0 && flick.contentHeight > flick.height, 2000, "the view laid out")
            planning.zoomTo(160)
            flick.contentY = planning.yOf(600)
            tryCompare(planning, "hourHeight", 160)
            const onCard = planningPoint(planning, 0, 630)
            // Both fingers inside the card: 10:30 ± 40 points at 160 points an hour, 10:15 to 10:45.
            const onIt = dy => {
                const thing = planning.thingAt(flick.contentItem.mapFromItem(planning, onCard.x, onCard.y + dy))
                return thing !== null && thing.row.kind === "event" && JSON.stringify(thing.row).indexOf("a.ics") >= 0
            }
            verify(onIt(-40) && onIt(40), "both fingers on the card")
            const seq = touchEvent(planning)
            seq.press(0, planning, onCard.x - 10, onCard.y - 40).press(1, planning, onCard.x + 10, onCard.y + 40).commit()
            for (let i = 1; i <= 6; i++)
                seq.move(0, planning, onCard.x - 10, onCard.y - 40 + i * 4).move(1, planning, onCard.x + 10, onCard.y + 40 - i * 4).commit()
            seq.release(0, planning, onCard.x - 10, onCard.y - 16).release(1, planning, onCard.x + 10, onCard.y + 16).commit()
            verify(planning.hourHeight < 160, "pinched on a card: farther " + planning.hourHeight)
            mock.numbers = {}
        }

        // Design B's grid (agenda-views §6 items 10, 12, 13): the Day's column no wider than a
        // line reads (668 points); overlaps side by side while each keeps 80 points, else each
        // later card 14 points further right, from its own start; « now » under the cards, its dot.
        function test_design_b_grid() {
            const wide = makeWeek({ width: 1600, height: 900, days: [week()[1]] })
            compare(wide.dayWidth, 668, "the Day capped")
            const row = (column, columns) => ({ kind: "event", day: 0, from: 600, to: 660, lead: 600, tail: 660, column: column, columns: columns, edge: "" })
            verify(!wide.cascades(row(1, 2)), "668 points: side by side")
            verify(Math.abs(wide.boxOf(row(1, 2)).x - wide.boxOf(row(0, 2)).x - wide.slotWidth / 2) < 0.5)
            const phone = makeWeek({ width: 412, height: 800 })
            verify(phone.cascades(row(1, 2)), "a phone's week: cascaded")
            compare(phone.boxOf(row(1, 2)).x - phone.boxOf(row(0, 2)).x, 14)
            verify(phone.boxOf(row(1, 2)).width >= 60, "the later card keeps its room: " + phone.boxOf(row(1, 2)).width)
            // Regression (review 25 R25-15): eight that overlap on a phone's week, the last keeps its least width.
            const last = phone.boxOf(row(7, 8))
            verify(last.width >= phone.cascadeLeast - 2, "the 8th keeps " + last.width)
            verify(last.x + last.width <= phone.boxOf(row(0, 8)).x + phone.slotWidth + 0.5, "inside its day")
            const line = root.find(phone, "nowLine")
            verify(line.z < 2, "« now » passes under the cards")
            verify(root.find(line, "nowDot") !== null, "its dot")
        }

        // The items the timeline keeps alive, per mode (review of 3a2fbd4,
        // later 9): a computer's Day and Week, a phone's Day and its Week (a day
        // planner since 6 December 2026, a list before), on the busy week above,
        // within the counts measured and a tenth more. (The grabber counts the whole page
        // on the stand-in profile: its "sioul-objects" lines.)
        function test_agenda_objects_stay_within_their_budget() {
            const count = item => {
                let n = 1
                for (let i = 0; i < item.children.length; i++)
                    n += count(item.children[i])
                return n
            }
            const days = busyWeek()
            const measured = {}
            const modes = [["computerDay", { days: [days[1]] }], ["computerWeek", { days: days }], ["phoneDay", { width: 412, height: 800, days: [days[1]] }], ["phoneWeek", { width: 412, height: 800, days: days, today: "2099-01-06" }]]
            for (const [mode, more] of modes) {
                const planning = makeWeek(more)
                wait(50)
                measured[mode] = count(planning)
                planning.destroy()
            }
            console.warn("sioul-objects: timeline " + JSON.stringify(measured))
            for (const mode in measured)
                verify(measured[mode] <= Math.ceil(timelineBudget[mode] * 1.1), mode + ": " + measured[mode] + " for " + timelineBudget[mode])
        }
    }

    // Measured on the busy week above, 28 October 2026; again 6 December 2026, with the
    // zoom's − and +, the gutter's masks over the heads and the sideways bar (and a phone's
    // Week a day planner, no longer a list); again 23 December 2026, design B: one loader a card
    // (a leg's words) and « now »'s dot, the cascaded card's edge its own border (review 25 R25-16).
    QtObject {
        id: timelineBudget

        readonly property int computerDay: 224
        readonly property int computerWeek: 911
        readonly property int phoneDay: 224
        readonly property int phoneWeek: 933
    }
}
