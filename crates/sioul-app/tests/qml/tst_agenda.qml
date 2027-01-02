// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The agenda's page on a stand-in for Sioul and its window (the unified
// agenda, part 5): What comes (today in full and its doses as the Porch lists
// them, unnamed, a press opening their card; other days what differs; the plan's line
// opening its day), the Month (dates, then appointments; a phone's marks and
// list), and a phone's Day head (DayHead.qml, as the page uses it). Fiction
// only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    height: 860

    // 5 January 2099, 10:00, in the tests' time zone.
    readonly property real monday: new Date(2099, 0, 5).getTime() / 1000

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string agenda: ""
        // How the page was left on this device (`viewText`): its way, kept between starts.
        property var texts: ({})
        function viewText(name) {
            return mock.texts[name] || ""
        }
        function setViewText(name, value) {
            const next = Object.assign({}, mock.texts)
            next[name] = value
            mock.texts = next
        }
        property string doseMarks: ""
        property real doseReadAt: 0
        property string overlaps: "[]"
        property string status: ""
        property bool replanDue: false
        property var asked: []
        // What the page asks of the Health job and of today's layout (review of 21436bf, M2).
        property int healthAsked: 0
        property int relaid: 0

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textCounted(key, n) { return key + ":" + n }
        // « Liste »'s answer (`thingsearch::agenda_list`): one event coming, nothing left out.
        readonly property string listAnswer: JSON.stringify({ projects: [], kinds: [], categories: ["Musique"], lists: [], found: [{ thing: "event", key: "/c/home/choir.ics", uid: "choir", title: "Choir", place: "", at: 4000000000, when: "coming", date: "Sat 14 Nov, 18:00", projects: [], project_ids: [], categories: ["Musique"], status: "confirmed" }], left_out: 0, agendas: { chosen: false, groups: [] }, display: {}, gone: [] })
        // Its words with their arguments, long as real ones, when a test asks.
        property bool longWords: false
        function textArgs(key, args) { return mock.longWords ? key + ": " + args : key }
        function agendaView() { return "{}" }
        // Show's last word, as the page gave it.
        property var viewSaved: null
        function setAgendaView(view) { mock.viewSaved = JSON.parse(view); return "" }
        function showDays(from, count, upcoming) { mock.asked.push(count) }
        // The grids' words, as Rust takes them (`agenda::search_days`).
        property var searched: []
        function searchDays(words) { mock.searched = mock.searched.concat([words]) }
        function refreshHealth() { mock.healthAsked++ }
        function relayToday() { mock.relaid++ }
        // What the last "Don't mention it again" gave.
        property string asideGiven: ""
        function setOverlapAside(key) { mock.asideGiven = key }
        function setTaskAt(uid, at) { return "" }
        property var moves: []
        function moveInDay(uid, to) { mock.moves = mock.moves.concat([uid + " " + to]) }
        // The agenda filter's word: what the page asked, last.
        property var turned: null
        function turnAgendas(ids, on) { mock.turned = { ids: JSON.parse(ids), on: on }; return "" }
        // The full views' turn (`turn_agendas_by_hand`): the same word, by hand.
        function turnAgendasByHand(ids, on) { return mock.turnAgendas(ids, on) }
        function agendasAsHours() { mock.turned = "hours"; return "" }
        // The Day's and the Week's steps by area.
        property var stepAreas: []
        function tickStepAreas(areas) { mock.stepAreas = mock.stepAreas.concat([areas]); return "" }
        function stepAreasEverything() { mock.stepAreas = mock.stepAreas.concat(["everything"]); return "" }
        function stepAreasAsHours() { mock.stepAreas = mock.stepAreas.concat(["hours"]); return "" }
        // Children's events asked about (part 3): none here.
        function holderQuestions() { return "[]" }
        // Answers made off the window's thread (`ask`, `answered`): given at once here.
        signal answered(string key, string answer)
        function ask(kind, json) { return kind === "holder-questions" ? holderQuestions() : kind === "agenda-list" ? mock.listAnswer : "" }
    }

    QtObject {
        id: shell

        property string today: "2099-01-05"
        // The places at the window's left, New at their top (main.qml); false folded into ☰.
        property bool railShown: true
        // A phone's window (main.qml's `compact`): the views' tabs ride in its bar.
        property bool compact: false
        property real now: root.monday + 10 * 3600
        property real backAt: 0
        property var cardRef: null
        property var opened: []
        property var menuAt: null
        // The window's place shown and its Agenda (main.qml), for Tasks ▸ The day's way to « Liste ».
        property int page: 0
        property var agendaPage: null
        function linkLeaves(title) {
        }
        property var cardHost: QtObject {
            function eventMenu(row) {}
            function needMenu(row) {}
        }

        function openCard(ref) {
            shell.opened.push(ref)
        }

        function openTask(uid) {}
    }

    Component {
        id: pageComponent

        AgendaPage {
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    // Tasks ▸ The day's own declaration (TasksPage.qml): its window through a
    // binding, its way given as a literal, which Qt sets first.
    QtObject {
        id: tasksPage

        property var window: shell
    }

    Component {
        id: embeddedComponent

        AgendaPage {
            sioul: mock
            theme: testTheme
            window: tasksPage.window
            modes: ["day"]
            mode: "day"
            embedded: true
        }
    }

    function find(item, name) {
        if (!item)
            return null
        if (item.objectName === name)
            return item
        for (let i = 0; i < item.children.length; i++) {
            const found = root.find(item.children[i], name)
            if (found)
                return found
        }
        return null
    }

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

    function count(item) {
        let n = 1
        for (let i = 0; i < item.children.length; i++)
            n += root.count(item.children[i])
        return n
    }

    // A day of the agenda's JSON (version 3), `offset` days after Monday.
    function day(offset, more) {
        const start = root.monday + offset * 86400
        const d = new Date(start * 1000)
        const pad = n => n < 10 ? "0" + n : String(n)
        const date = d.getFullYear() + "-" + pad(d.getMonth() + 1) + "-" + pad(d.getDate())
        return Object.assign({ date: date, title: offset === 0 ? "Today" : date, today: offset === 0, past: false, start: start, hours_from: -1, hours_to: -1, head: [], timed: [], planned: true }, more || {})
    }

    function placed(id, kind, start, from, to, more, itemMore) {
        const t = m => start + m * 60
        const item = Object.assign({ id: id, kind: kind, time: { type: "span", start: t(from), at: t(from), until: t(to), end: t(to) }, source: { type: "calendar", key: id + ".ics", uid: id, start: t(from), recurring: false, calendar: "c", collection: "local/c" }, can: { edit: "event", drag: "event", ends: true }, title: id }, itemMore || {})
        return Object.assign({ item: item, when: "", from_minute: from, to_minute: to }, more || {})
    }

    function dated(id, start, tone) {
        return placed(id, "dated", start, 0, 1440, { all_day: true, when: "All day" }, { time: { type: "day", date: "2099-01-05", until: "2099-01-05" }, source: { type: "dated", kind: "task", key: id }, can: { edit: "task", drag: "none" }, tone: tone, owner: id, line: "Date asked · today" })
    }

    function makePage(width) {
        const page = test.createTemporaryObject(pageComponent, root, { width: width || 1000, height: 860 })
        test.waitForRendering(page)
        return page
    }

    TestCase {
        id: test

        name: "Agenda"
        when: windowShown

        function init() {
            // Each test opens the page as on a first start: no way kept from the one before.
            mock.texts = {}
            mock.asked = []
            shell.opened = []
            mock.doseMarks = ""
            mock.agenda = ""
            shell.now = root.monday + 10 * 3600
            shell.backAt = 0
            mock.healthAsked = 0
            mock.relaid = 0
            mock.longWords = false
            mock.overlaps = "[]"
            mock.asideGiven = ""
            shell.railShown = true
            shell.page = 0
            shell.agendaPage = null
        }

        // The page let go whole (PageKeeper.qml) while What comes shows its days: each day's
        // `Component.onDestruction` asks nothing of a page already gone, no TypeError said.
        function test_the_page_let_go_whole_says_no_error() {
            failOnWarning(/TypeError/)
            const page = makePage()
            page.mode = "agenda"
            const today = day(0)
            today.comes = { rows: [placed("Doctor", "event", today.start, 840, 870, { when: "14:00 – 14:30" })], doses: [], plan: "" }
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", hidden: [], filter: { chosen: false, groups: [] }, days: [today] })
            tryVerify(() => root.all(page, c => c.timeWidth !== undefined && c.known !== undefined && c.visible).length > 0, 2000, "its day shown")
            page.destroy()
            wait(50)
        }

        // A turn of the agenda filter shows at once, from what the page holds (15 December 2026:
        // seconds on a phone): its agenda's things leave the days before Sioul writes anything,
        // and its box says so; the agenda's JSON that agrees drops the turn kept meanwhile.
        function test_a_turn_of_the_filter_shows_at_once() {
            const page = makePage()
            page.mode = "agenda"
            const today = day(0)
            const choir = placed("Choir", "event", today.start, 1080, 1140, { when: "18:00 – 19:00" }, { source: { type: "calendar", key: "choir.ics", uid: "choir", start: today.start + 1080 * 60, recurring: false, calendar: "Leisure", collection: "local/leisure" } })
            today.comes = { rows: [placed("Doctor", "event", today.start, 840, 870, { when: "14:00 – 14:30" }), choir], doses: [], plan: "" }
            const filter = (on) => ({ chosen: false, groups: [{ key: "yours:", title: "agendas-group-yours", agendas: [{ id: "local/leisure", name: "Leisure", on: on, usual: true }] }] })
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", hidden: [], filter: filter(true), days: [today] })
            wait(50)
            const rows = () => root.all(page, c => c.timeWidth !== undefined && c.known !== undefined && c.visible).map(r => r.title).join(" | ")
            compare(rows(), "Doctor | Choir")
            mock.turned = null
            root.find(page, "agendaFilter").turn(["local/leisure"], false)
            compare(rows(), "Doctor", "left out at once")
            compare(mock.turned.on, false, "asked of Sioul too")
            verify(!page.filterShown.groups[0].agendas[0].on, "its box says so at once")
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", hidden: ["local/leisure"], filter: filter(false), days: [today] })
            wait(50)
            compare(Object.keys(page.turnedNow).length, 0, "the JSON says it: nothing kept meanwhile")
            compare(rows(), "Doctor")
        }

        // The Week narrows beside an open card down to three days in view, the others sideways
        // (394 points), where a card lay over its right part on a computer of 1400 points with a
        // card about 585 wide (the real profile's reviews of 24 and 25 December 2026: 830, then 600,
        // were more than the 1184 points of pages less the card).
        function test_the_week_keeps_room_beside_a_card_as_narrow_as_it_lays_its_days() {
            const page = makePage(1200)
            page.mode = "week"
            const room = page.cardRoom
            compare(room, 2 * page.theme.gap + 40 + 12 + 3 * 110)
            verify(1400 - 216 - 585 >= room, "beside a card of 585 on a window of 1400 with its places named")
            page.mode = "day"
            compare(page.cardRoom, 480)
            // Laid at that room, a week of seven days (review 45, R45-9): narrow (its hours'
            // column 40), three days in view at least, the rest sideways, all within the page.
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", hidden: [], days: [0, 1, 2, 3, 4, 5, 6].map(n => day(n)) })
            const beside = makePage(room)
            beside.mode = "week"
            wait(50)
            const planning = (function look(item) {
                if (!item)
                    return null
                if (item.daysInView !== undefined && item.dayWidth !== undefined)
                    return item
                for (const kid of item.children || []) {
                    const found = look(kid)
                    if (found)
                        return found
                }
                return null
            })(beside)
            verify(planning !== null && planning.visible, "the week laid")
            verify(planning.width <= room + 0.5, "within the room: " + planning.width)
            verify(planning.narrow && planning.gutter === 40, "narrow, its hours' column 40")
            verify(planning.daysInView >= 3, planning.daysInView + " days in view, " + planning.width + " wide, gutter " + planning.gutter + ", room " + planning.dayRoom)
            verify(planning.sideways, "the rest sideways")
            verify(planning.gutter + planning.daysInView * planning.dayWidth <= planning.width + 0.5, "the days in view within it")
            mock.agenda = ""
        }

        // What now is for and what comes next (`timeline::head_line`): said on the Day and in the
        // Agenda; the Week says no such line (decided in the owner's place, 24 December 2026: no
        // notice rows; the guide says how the week reads).
        function test_the_week_says_no_head_line() {
            const page = makePage()
            const now = page.window.now
            const head = [{ from: now - 60, until: now + 3600, text: "Work until 18:00. Then: 19:00 Choir.", said: "Work until 18:00. Then: 19:00 Choir." }]
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", hidden: [], days: [day(0)], head: head })
            page.mode = "week"
            wait(50)
            verify(page.headNow !== null, "a line to say now")
            verify(!root.find(page, "agendaHeadNow").visible, "the Week: no line")
            page.mode = "day"
            wait(50)
            tryVerify(() => root.find(page, "agendaHeadNow").visible, 2000, "the Day says it")
            mock.agenda = ""
        }

        // Show's « Tasks with a date » (the person's word of 15 December 2026): off unless said;
        // ticked, the view's choice is saved with it on, the other parts as they were.
        function test_show_offers_tasks_with_a_date_off_unless_said() {
            const page = makePage()
            mock.viewSaved = null
            const list = page.openShow()
            tryVerify(() => list.opened)
            const item = root.find(list.contentItem, "filter:show:dated_tasks")
            verify(item !== null && !item.checked, "off unless said")
            verify(item instanceof CheckBox, "a box to tick, as every filter's choice, never a menu's line")
            const reads = mock.asked.length
            mouseClick(item)
            verify(mock.viewSaved !== null && mock.viewSaved.dated_tasks === true, JSON.stringify(mock.viewSaved))
            compare([mock.viewSaved.steps, mock.viewSaved.legs], [true, false], "the other parts as they were")
            compare(mock.asked.length, reads + 1, "the days read once, not twice (R5-8)")
            page.closeShow()
            // « Afficher » pressed while its list is open closes it; the next press opens it again.
            tryVerify(() => !list.opened)
            wait(320)
            page.pressShow()
            tryVerify(() => list.opened)
            page.pressShow()
            tryVerify(() => !list.opened, 1000, "pressed again: closed")
        }

        // New event: none on the page beside the places' New; where they fold into ☰
        // (a phone, a narrow window), the page keeps its own (5 November 2026).
        // The way this device showed last (the Week) given back at the start, and each way
        // chosen kept, « Liste » too; Tasks ▸ The day neither reads nor writes it; « Chercher »,
        // kept by an older Sioul, opens « Liste ».
        function test_the_way_left_is_given_back() {
            mock.texts = { "agenda-mode": "week" }
            const page = makePage()
            compare(page.mode, "week", "given back")
            page.mode = "month"
            compare(mock.texts["agenda-mode"], "month", "kept")
            page.mode = "list"
            compare(mock.texts["agenda-mode"], "list", "« Liste » kept")
            const day = test.createTemporaryObject(pageComponent, root, { width: 1000, height: 860, modes: ["day"], mode: "day", embedded: true })
            test.waitForRendering(day)
            compare(day.mode, "day", "Tasks ▸ The day keeps its own")
            compare(mock.texts["agenda-mode"], "list", "and writes nothing")
            mock.texts = { "agenda-mode": "search" }
            compare(makePage().mode, "list", "« Chercher » of an older Sioul is « Liste »")
            mock.texts = {}
        }

        // The Week's head line (a report of 17 December 2026: its buttons far too big): Today,
        // ◂ ▸, the search, the filters and the buttons at the theme's one height and centre.
        function test_the_head_line_shares_one_height() {
            const page = makePage(1200)
            page.mode = "week"
            wait(50)
            const line = root.find(page, "agendaHeadLine")
            verify(line !== null && line.visible)
            const parts = []
            for (let i = 0; i < line.children.length; i++) {
                const c = line.children[i]
                if (c.visible && (c.icon !== undefined || c.placeholderText !== undefined))
                    parts.push(c)
            }
            verify(parts.length >= 4, "Today, ◂, ▸ and more: " + parts.length)
            const centre = c => c.mapToItem(line, 0, c.height / 2).y
            for (const c of parts) {
                fuzzyCompare(c.height, testTheme.controlHeight, 1, (c.objectName || c.text) + "'s height")
                fuzzyCompare(centre(c), centre(parts[0]), 1, (c.objectName || c.text) + "'s centre")
            }
        }

        function test_new_event_only_where_new_is_out_of_sight() {
            const wide = makePage()
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", can_add: true, days: [day(0)] })
            wait(50)
            const button = root.find(wide, "agendaNewEvent")
            verify(button !== null && !button.visible, "the places' New makes events")
            shell.railShown = false
            verify(button.visible, "the places folded: a new event from the page")
            const phone = makePage(412)
            wait(50)
            verify(root.find(phone, "agendaNewEvent").visible, "a phone's")
        }

        // Tasks ▸ The day as TasksPage.qml declares it: its way, a literal, is set before
        // the binding that gives its window, and the change of way read nothing before the
        // page was whole (10 November 2026: "Cannot read property 'today' of undefined"
        // in the phone demo). It asks for its one day once made, without an error.
        function test_the_tasks_day_made_as_tasks_declares_it() {
            failOnWarning(/TypeError|ReferenceError/)
            mock.asked = []
            const page = test.createTemporaryObject(embeddedComponent, root, { width: 1000, height: 860 })
            test.waitForRendering(page)
            compare(page.mode, "day")
            compare(mock.asked, [1], "its one day asked, once")
        }

        // Tasks ▸ The day is this page given the Day alone: no switch to the other ways, no
        // Agenda ⚙; it asks for its one day while in sight only, and never draws days asked
        // for another way or stretch, the window's agenda being one (8 November 2026).
        function test_the_tasks_day_is_this_page_given_the_day() {
            const page = test.createTemporaryObject(pageComponent, root, { width: 1000, height: 860, modes: ["day"], mode: "day", embedded: true })
            test.waitForRendering(page)
            verify(root.all(page, c => typeof c.objectName === "string" && c.objectName.indexOf("agendaModes") === 0 && c.visible).length === 0, "no switch to the other ways")
            verify(!root.all(page, o => o.view === "agenda" && o.visible).length, "no Agenda ⚙")
            compare(mock.asked[mock.asked.length - 1], 1, "its one day asked")
            // What comes' fifteen days, asked by the Agenda: not laid as the Day's columns.
            const from = page.asked.from
            mock.agenda = JSON.stringify({ version: 3, from: from, count: 15, sentence: "", days: [day(0), day(1), day(2)] })
            wait(20)
            compare(page.shown.days.length, 0, "another stretch's days never drawn")
            mock.agenda = JSON.stringify({ version: 3, from: from, count: 1, sentence: "", days: [day(0)] })
            wait(20)
            compare(page.shown.days.length, 1, "its own drawn")
            // Out of sight: its reading waits until it shows again.
            page.visible = false
            mock.asked = []
            page.load()
            compare(mock.asked.length, 0, "nothing asked out of sight")
            page.visible = true
            compare(mock.asked, [1], "asked once shown")
            // The Agenda's own page keeps its switch.
            const agenda = makePage()
            verify(root.find(agenda, "agendaModes").visible, "the Agenda's switch")
        }

        // What comes, all of it (8 November 2026): a month asked first, never two weeks; while
        // the list does not fill the page it loads on by itself, to a month past the next thing
        // beyond it (`next`), its days drawn meanwhile; nothing more once nothing comes next;
        // ◂ back to a month.
        function test_what_comes_loads_on_never_cut_at_two_weeks() {
            const page = makePage()
            wait(20)
            compare(mock.asked[mock.asked.length - 1], 31, "a month first")
            verify(page.asked.comes, "What comes asked as such")
            const from = page.asked.from
            const later = new Date(from + "T12:00:00")
            later.setDate(later.getDate() + 100)
            mock.asked = []
            mock.agenda = JSON.stringify({ version: 3, from: from, count: 31, comes: true, next: page.iso(later), sentence: "", days: [day(0)] })
            wait(50)
            compare(mock.asked, [132], "on to a month past the next thing")
            compare(page.shown.days.length, 1, "its days drawn while it loads on")
            mock.asked = []
            const far = day(100)
            far.comes = { rows: [placed("Far", "event", far.start, 600, 660, { when: "10:00 – 11:00" })] }
            mock.agenda = JSON.stringify({ version: 3, from: from, count: 132, comes: true, sentence: "", days: [day(0), far] })
            wait(50)
            compare(page.shown.days.length, 2)
            verify(root.all(page, o => o.title === "Far" && o.visible).length > 0, "the far appointment listed")
            compare(mock.asked, [], "nothing next: nothing more asked")
            page.move(-1)
            compare(mock.asked[mock.asked.length - 1], 31, "◂: a month again")
        }

        // What comes showing today asks for the doses' reading as the Day does: when
        // shown, at each minute's turn and on coming back; and lays today again at
        // each five minutes' turn. Showing last week, it asks nothing (review of
        // 21436bf, M2 and later 9).
        function test_what_comes_asks_for_the_doses_each_minute() {
            const page = makePage()
            page.mode = "agenda"
            const today = day(0)
            today.comes = { rows: [], doses: [{ minute: 1200, when: "20:00", title: "Dose", keys: ["a@2"] }] }
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [today, day(1, { comes: { rows: [] } })] })
            wait(20)
            mock.healthAsked = 0
            mock.relaid = 0
            page.visible = false
            page.visible = true
            compare(mock.healthAsked, 1, "shown: asked")
            shell.now += 60
            compare(mock.healthAsked, 2, "a minute later: asked again")
            shell.backAt = shell.now
            compare(mock.healthAsked, 3, "back on the screen: asked at once")
            shell.now = (Math.floor(shell.now / 300) + 1) * 300 + 1
            compare(mock.relaid, 1, "at the five minutes' turn: today laid again")
            verify(page.todayShown, "today shown in What comes")
            // Last week: nothing of today shown, nothing asked.
            mock.agenda = JSON.stringify({ version: 3, from: "2098-12-29", sentence: "", days: [day(-7), day(-6)] })
            wait(20)
            verify(!page.todayShown)
            const asked = mock.healthAsked
            shell.now += 60
            compare(mock.healthAsked, asked, "nothing asked")
        }

        // What comes with Show leaving the doses out: no reading asked of the Health job for
        // rows it would not show; the medicines unread, said there as in the Day (review of
        // 679f96a, later 9).
        function test_what_comes_asks_no_doses_while_show_leaves_them_out() {
            const page = makePage()
            page.mode = "agenda"
            const today = day(0)
            today.comes = { rows: [], doses: [{ minute: 1200, when: "20:00", title: "Dose", keys: ["a@2"] }] }
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", doses_note: "The medicines could not be read here.", days: [today, day(1, { comes: { rows: [] } })] })
            wait(20)
            const note = () => root.all(page, o => o.text === "The medicines could not be read here.")
            verify(note().some(o => o.visible), "the note in What comes")
            page.view = { doses: false, needs: true, steps: true, calendars: [] }
            wait(20)
            mock.healthAsked = 0
            page.visible = false
            page.visible = true
            shell.now += 60
            shell.backAt = shell.now
            compare(mock.healthAsked, 0, "nothing asked while Show leaves the doses out")
            verify(!note().some(o => o.visible), "nor the note")
            page.view = { doses: true, needs: true, steps: true, calendars: [] }
            wait(20)
            shell.now += 60
            compare(mock.healthAsked, 1, "asked again once shown")
        }

        // What comes (§4.6): today's rows in order, tonight's night last; a dose
        // marked taken left out, one still to come plain, one come with its mark
        // and what is known; never a name, nothing to press (a tap opens its day
        // in Health); the plan's line opens the day; another day its own rows.
        function test_what_comes_lists_today_and_what_differs() {
            const page = makePage()
            page.mode = "agenda"
            const today = day(0)
            today.comes = {
                rows: [placed("Doctor", "event", today.start, 840, 870, { when: "14:00 – 14:30" }), placed("Lunch", "meal", today.start, 750, 780, { when: "12:30 – 13:00" }, { privacy: "health" }), placed("Night", "night", today.start, 1380, 1440, { when: "From 23:00" }, { privacy: "health" })],
                doses: [{ minute: 480, when: "08:00", title: "Dose", keys: ["a@1"] }, { minute: 720, when: "12:00", title: "Dose", keys: ["b@1"] }, { minute: 1200, when: "20:00", title: "Two doses", keys: ["a@2", "b@2"] }],
                plan: "The plan: Write, then Sort"
            }
            const thursday = day(3)
            thursday.comes = { rows: [placed("Dentist", "event", thursday.start, 600, 630, { when: "10:00 – 10:30" })], plan: "The plan: Call first" }
            const tuesday = day(1)
            tuesday.comes = { rows: [] }
            const state = (key, minute, given) => ({ key: key, day: "2099-01-05", minute: minute, states: [{ from: 0, state: given, words: given.state === "taken" ? "Taken at 08:02" : given.come ? "Due at 12:00" : "Due at 20:00" }] })
            mock.doseReadAt = shell.now - 30
            mock.doseMarks = JSON.stringify({ rows: [state("a@1", 480, { state: "taken" }), state("b@1", 720, { state: "open", come: true }), state("a@2", 1200, { state: "open", come: false }), state("b@2", 1200, { state: "open", come: false })], reading: "Reading", holds: 120, old: "Old" })
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [today, tuesday, day(2, { comes: { rows: [] } }), thursday] })
            wait(50)
            const rows = root.all(page, c => c.timeWidth !== undefined && c.known !== undefined && c.visible)
            compare(rows.map(r => r.title).join(" | "), "Dose | Lunch | Doctor | Two doses | Night | Dentist", "today's in time order, the night last; the taken dose left out; days without anything left out")
            const come = rows.find(r => r.when === "12:00")
            compare([come.known, come.line].join(" "), "come Due at 12:00")
            const later = rows.find(r => r.title === "Two doses")
            compare(later.known, "", "still to come: plainly")
            // A dose row says Rust's words alone, never a key or a name (review of 21436bf, later 9).
            compare(rows.filter(r => r.kind === "dose").map(r => r.title).join(" | "), "Dose | Two doses")
            verify(rows.every(r => r.title.indexOf("@") < 0 && r.line.indexOf("@") < 0), "never a dose's key")
            mouseClick(come)
            compare(shell.opened.length, 1)
            compare([shell.opened[0].kind, shell.opened[0].date, shell.opened[0].srcKey].join(" "), "dose 2099-01-05 b@1")
            // Its card's reference (DoseCard.qml): every dose due at its minute, and its time.
            mouseClick(later)
            compare(shell.opened.length, 2)
            compare([shell.opened[1].kind, shell.opened[1].date, shell.opened[1].keys.join(" "), shell.opened[1].when].join(" | "), "dose | 2099-01-05 | a@2 b@2 | 20:00")
            const plans = root.all(page, c => c.objectName === "comesPlan" && c.visible)
            compare(plans.map(p => p.text).join(" | "), "The plan: Write, then Sort | The plan: Call first")
            mouseClick(plans[1])
            compare(page.mode, "day", "its day opens")
        }

        // What comes after midnight: the night going on (its evening the day before) at its place by
        // time, first, never after the evening (review of the branch `wake`, L1); this evening's last.
        function test_what_comes_puts_the_night_going_on_first() {
            const page = makePage()
            page.mode = "agenda"
            const today = day(0)
            const needs = (date) => ({ privacy: "health", source: { type: "needs", date: date, key: "sleep" } })
            today.comes = { rows: [placed("Lunch", "meal", today.start, 750, 780, { when: "12:30 – 13:00" }, { privacy: "health" }), placed("Last night", "night", today.start, 0, 450, { when: "Until 07:30" }, needs(day(-1).date)), placed("Night", "night", today.start, 1380, 1440, { when: "From 23:00" }, needs(today.date))], doses: [] }
            mock.agenda = JSON.stringify({ version: 3, from: today.date, sentence: "", days: [today] })
            wait(50)
            const rows = root.all(page, c => c.timeWidth !== undefined && c.known !== undefined && c.visible)
            compare(rows.map(r => r.title).join(" | "), "Last night | Lunch | Night")
        }

        // An event over several days and its line (`ongoing::Through`, the ongoing round), Monday to Wednesday.
        function trip(lane, more) {
            const line = (first, last) => ({ id: "Trip", uid: "trip", colour: "#3d6b8f", lane: lane || 0, first: first, last: last })
            const spans = [placed("Trip", "event", root.monday, 480, 1440, { when: "Mon 5 Jan 08:00 → Wed 7 Jan 19:00" }, { colour: "#3d6b8f" })]
            const monday = day(0, { comes: { rows: [] }, through: { lines: [line(true, false)], more: more || 0, rows: [{ id: "Trip", mark: "first", when: "08:00", line: "Mon 5 Jan 08:00 → Wed 7 Jan 19:00", minute: 480, lane: lane || 0 }] } })
            const tuesday = day(1, { comes: { rows: [] }, through: { lines: [line(false, false)], more: 0, rows: [] } })
            const wednesday = day(2, { through: { lines: [line(false, true)], more: 0, rows: [{ id: "Trip", mark: "end", when: "19:00", line: "until 19:00", minute: 1140, lane: lane || 0 }] } })
            wednesday.comes = { rows: [placed("Dentist", "event", wednesday.start, 600, 630, { when: "10:00 – 10:30" })] }
            return { days: [monday, tuesday, wednesday], spans: spans }
        }

        // What comes writes an event over several days once, on its first day, its
        // whole span under its title; its line runs down the list's left edge, in its
        // lane, from that row through the days shown to its end mark on its last day,
        // whose row says "until 19:00" with no mark of its own; a tap on the line opens
        // the event; beyond three lines, « 2 more » after the day's title, which lists
        // the two and opens each (review 32 R32-17: a count with no way in before).
        function test_what_comes_draws_an_event_over_several_days_once() {
            const page = makePage()
            page.mode = "agenda"
            const shown = trip(1, 2)
            shown.spans.push(placed("Course", "event", root.monday, 840, 1440, { when: "Mon 5 Jan 14:00 → Fri 9 Jan 12:00" }), placed("Guests", "event", root.monday, 0, 1440, { when: "Mon 5 Jan → Sun 11 Jan", all_day: true }))
            shown.days[0].through.beyond = ["Course", "Guests"]
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: shown.days, spans: shown.spans })
            wait(50)
            const rows = root.all(page, c => c.timeWidth !== undefined && c.known !== undefined && c.visible)
            compare(rows.map(r => r.title + (r.ending ? " (end)" : "")).join(" | "), "Trip | Dentist | Trip (end)", "the trip once, its end mark's row on Wednesday; Tuesday, with nothing else, left out")
            compare([rows[0].when, rows[0].line].join(" "), "08:00 Mon 5 Jan 08:00 → Wed 7 Jan 19:00")
            compare([rows[2].when, rows[2].line].join(" "), "19:00 until 19:00")
            const lines = root.all(page, c => c.objectName === "spanLine" && c.visible)
            compare(lines.length, 2, "its line on each day row shown")
            verify(lines.every(l => l.x === 4 + 7 - 5), "in its lane, 1")
            const middle = item => item.mapToItem(page, 0, item.height / 2).y
            const top = l => l.mapToItem(page, 0, 0).y
            const bottom = l => l.mapToItem(page, 0, l.height).y
            fuzzyCompare(top(lines[0]), middle(rows[0]), 1, "from its row on its first day")
            fuzzyCompare(bottom(lines[1]), middle(rows[2]), 1, "to its end mark on its last")
            verify(bottom(lines[0]) >= top(lines[1]) - 1, "through the gap between the days")
            const ends = root.all(page, c => c.objectName === "spanEnd" && c.visible)
            compare(ends.length, 1, "one end mark")
            verify(rows.every(r => r.mapToItem(page, 0, 0).x >= page.lineRoom), "the rows beside the lines")
            mouseClick(lines[1], 6, 4)
            compare(shell.opened.length, 1)
            compare([shell.opened[0].kind, shell.opened[0].itemId].join(" "), "event Trip", "the line opens the event")
            // Beyond three lines: « 2 more » after Monday's title alone, square, listing the two; a row opens its card.
            const more = root.all(page, c => c.objectName === "agendaLinesMore" && c.visible)
            compare(more.length, 1, "after Monday's title alone")
            verify(more[0].chooses === true, "square: it chooses what is shown")
            compare(more[0].text, "agenda-chips-more")
            compare(more[0].chips.map(c => c.item.title).join(" | "), "Course | Guests")
            more[0].clicked()
            tryVerify(() => more[0].list.opened, 2000, "its list")
            const second = root.find(more[0].list.column, "moreChip:1")
            verify(second !== null)
            second.clicked()
            compare(shell.opened.length, 2)
            compare([shell.opened[1].kind, shell.opened[1].itemId].join(" "), "event Guests", "the row opens its event")
            verify(!more[0].list.opened, "the list closed")
        }

        // A list starting after an event began: "Ongoing since …" at its first day's head,
        // its line from there (`ongoing::Mark::Since`).
        function test_what_comes_says_ongoing_since() {
            const page = makePage()
            page.mode = "agenda"
            const shown = trip(0, 0)
            const today = shown.days[1]
            today.through.lines[0].first = true
            today.through.rows = [{ id: "Trip", mark: "since", when: "", line: "Ongoing since Mon 5 Jan, until Wed 7 Jan", minute: -1, lane: 0 }]
            today.comes.rows = [placed("Call", "event", today.start, 540, 570, { when: "09:00 – 09:30" })]
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-06", sentence: "", days: [today, shown.days[2]], spans: shown.spans })
            wait(50)
            const rows = root.all(page, c => c.timeWidth !== undefined && c.known !== undefined && c.visible)
            compare(rows.map(r => [r.title, r.line].filter(t => t !== "").join(": ")).join(" | "), "Trip: Ongoing since Mon 5 Jan, until Wed 7 Jan | Call | Dentist | Trip: until 19:00", "at the head of its first day")
            const lines = root.all(page, c => c.objectName === "spanLine" && c.visible)
            fuzzyCompare(lines[0].mapToItem(page, 0, 0).y, rows[0].mapToItem(page, 0, rows[0].height / 2).y, 1, "its line from there")
        }

        // No list of conflicts on the agenda (several agendas, §5.3 of the research): whatever
        // the notices hold (the Porch's), the page lists none and counts none; a conflict of
        // the Day is a thin bracket joining its pair, both drawn, nothing else.
        function test_no_list_of_conflicts_and_a_bracket_in_the_day() {
            const page = makePage()
            mock.overlaps = JSON.stringify([{ key: "k1", day: "2099-01-05", today: true, first: { key: "a.ics", start: root.monday, title: "A", from: "10:00", to: "11:00" }, second: { key: "b.ics", start: root.monday, title: "B", from: "10:30", to: "11:30" }, gap: -30, needed: 0, at_once: true, source: "", notice: true, answers: ["keep"] }])
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [day(0, { comes: { rows: [] } })] })
            wait(50)
            compare(root.all(page, c => c.text === "overlap-set-aside" && c.visible).length, 0, "no list above the agenda")
            compare(root.all(page, c => c.objectName === "overlapsMore").length, 0, "no count")
            page.mode = "day"
            const today = day(0)
            const a = placed("Dentist", "event", today.start, 600, 660, { when: "10:00 – 11:00", columns: 2 })
            const b = placed("Swim", "event", today.start, 630, 690, { when: "10:30 – 11:30", column: 1, columns: 2 }, { source: { type: "calendar", key: "swim.ics", uid: "swim", start: today.start + 630 * 60, recurring: false, calendar: "Léa", collection: "local/lea" } })
            today.timed = [a, b]
            today.conflicts = [{ a: a.item.id, b: b.item.id }]
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", frame: { from: 420, to: 1320 }, days: [today] })
            wait(80)
            const brackets = root.all(page, c => c.objectName === "conflictBracket" && c.visible)
            compare(brackets.length, 1, "one bracket, joining the pair")
            verify(brackets[0].across, "side by side: across the gap")
            // An agenda the filter leaves out is never joined: its pair is not drawn.
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", frame: { from: 420, to: 1320 }, hidden: ["local/lea"], days: [today] })
            wait(80)
            compare(root.all(page, c => c.objectName === "conflictBracket" && c.visible).length, 0, "left out: no bracket")
        }

        // A grid's bar of the trip (`ongoing::Bar`) on a week's row.
        function tripBar(row, from, to, more) {
            return Object.assign({ id: "Trip", uid: "trip", title: "Trip", colour: "#3d6b8f", row: row, from_column: from, to_column: to, lane: 0, from: "08:00", to: "19:00", cut_before: false, cut_after: false, line: "Trip, Mon 5 Jan 08:00 → Wed 7 Jan 19:00" }, more || {})
        }

        // The grids (the ongoing round): the Week draws an event of 24 hours or more as one
        // bar across its days at the top, its times at its two ends; "+2" under a day beyond
        // three; a tap opens it; an evening past midnight keeps its two hour blocks. The Day
        // says its head line. The Month: one bar a week's row, its title in each.
        function test_the_grids_draw_long_events_as_bars() {
            const page = makePage()
            page.mode = "week"
            const shown = trip(0, 0)
            const days = [0, 1, 2, 3, 4, 5, 6].map(n => day(n))
            days[3].timed = [placed("Concert", "event", days[3].start, 1320, 1440, { when: "From 22:00", spans: true })]
            days[4].timed = [placed("Concert", "event", days[4].start, 0, 120, { when: "Until 02:00", spans: true })]
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: days, spans: shown.spans, bars: [tripBar(0, 0, 2)], bars_more: [0, 0, 0, 0, 2, 0, 0] })
            wait(50)
            const planning = root.all(page, o => typeof o.thingAt === "function" && typeof o.rowOf === "function")[0]
            // Drawn as a grid once the page has its width (a list until then).
            tryVerify(() => !planning.listed && root.all(page, c => c.objectName === "weekBar" && c.visible).length === 1, 3000, "one bar")
            const bars = root.all(page, c => c.objectName === "weekBar" && c.visible)
            fuzzyCompare(bars[0].width, 3 * planning.dayWidth - 3, 1, "across its three days")
            fuzzyCompare(bars[0].mapToItem(planning, 0, 0).x, planning.gutter, 1, "from Monday")
            verify(root.all(bars[0], c => c.text === "19:00").length === 1 && root.all(bars[0], c => String(c.text).indexOf("08:00") === 0).length === 1, "its times at its two ends")
            const beyond = root.all(page, c => c.objectName === "weekBarsMore" && c.visible)
            compare(beyond.map(l => l.text).join(" "), "agenda-lines-more", "+2 under Friday")
            verify(root.all(page, c => c.text === "Concert" && c.visible).length >= 2, "the evening's two blocks in the hours")
            mouseClick(bars[0])
            compare([shell.opened[0].kind, shell.opened[0].itemId].join(" "), "event Trip", "a tap opens it")
            // "+2" opens its day, whose head says every long event (fix W3).
            mouseClick(beyond[0])
            compare([page.mode, page.iso(page.anchor)].join(" "), "day 2099-01-09")
            // The Day: its head line.
            page.mode = "day"
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-06", sentence: "", days: [day(1)], spans: shown.spans, bars: [tripBar(0, 0, 0, { cut_before: true, cut_after: true, line: "Ongoing: Trip, until Wed 7 Jan 19:00" })], bars_more: [0] })
            wait(50)
            compare(root.all(page, c => c.objectName === "dayBar" && c.visible).map(l => l.text).join(" | "), "Ongoing: Trip, until Wed 7 Jan 19:00")
            compare(root.all(page, c => c.objectName === "weekBar" && c.visible).length, 0, "no week band in the Day")
            // The Month: one bar a week's row, over its cells.
            page.mode = "month"
            const weeks = []
            for (let n = 0; n < 42; n++)
                weeks.push(day(n))
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: weeks, spans: shown.spans, bars: [tripBar(0, 5, 6, { cut_after: true }), tripBar(1, 0, 1, { cut_before: true })] })
            wait(50)
            const pieces = root.all(page, c => c.objectName === "monthBar" && c.visible)
            compare(pieces.length, 2, "one a week's row")
            verify(pieces.every(b => root.all(b, c => c.text === "Trip").length === 1), "its title in each")
            const cells = root.all(page, c => c.objectName === "monthCell")
            const left = item => item.mapToItem(page, 0, 0).x
            fuzzyCompare(left(pieces[0]), left(cells[5]) + 3, 1, "from Saturday")
            fuzzyCompare(left(pieces[1]), left(cells[7]) + 3, 1, "the next row from Monday")
            verify(pieces[1].mapToItem(page, 0, 0).y > cells[7].mapToItem(page, 0, 0).y, "within its row")
        }

        // A phone's Week (a day planner since 6 December 2026) draws the trip as one bar over its
        // days in the head band, as a computer's does, and the evening's copies as blocks in the
        // hours; the Month's list (the ongoing round): the trip once, its line through the days,
        // its end mark; an evening's copies (`spans`) never written again.
        function test_a_phone_s_lists_write_an_event_over_several_days_once() {
            const page = makePage(412)
            page.mode = "week"
            const shown = trip(0, 0)
            const days = [0, 1, 2, 3, 4, 5, 6].map(n => day(n))
            days[3].timed = [placed("Concert", "event", days[3].start, 1320, 1440, { when: "From 22:00", spans: true })]
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: days, spans: shown.spans, bars: [tripBar(0, 0, 2)], bars_more: [0, 0, 0, 0, 0, 0, 0] })
            wait(50)
            const planning = root.all(page, o => typeof o.thingAt === "function" && typeof o.rowOf === "function")[0]
            tryVerify(() => !planning.listed && planning.sideways, 3000, "a day planner, its days sideways")
            tryVerify(() => root.all(page, c => c.objectName === "weekBar" && c.visible).length === 1, 3000, "the trip: one bar")
            fuzzyCompare(root.all(page, c => c.objectName === "weekBar" && c.visible)[0].width, 3 * planning.dayWidth - 3, 1, "across its three days")
            // The Month's list.
            page.mode = "month"
            const month = shown.days.concat([3, 4, 5, 6].map(n => day(n)))
            month[0].lines = []
            month[3].lines = [placed("Concert", "event", month[3].start, 1320, 1440, { when: "From 22:00", spans: true })]
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: month, spans: shown.spans })
            wait(50)
            const rows = root.all(page, c => c.timeWidth !== undefined && c.known !== undefined && c.visible)
            compare(rows.map(r => r.title + ": " + r.line).join(" | "), "Trip: Mon 5 Jan 08:00 → Wed 7 Jan 19:00 | Trip: until 19:00", "once, and its end mark")
            compare(root.all(page, c => c.objectName === "spanLine" && c.visible).length, 2, "on Monday and Wednesday, the days listed")
            const cells = root.all(page, c => c.objectName === "monthCell")
            verify(root.all(cells[1], c => c.objectName === "monthDot" && c.visible).length === 1, "Tuesday's dot: the trip passes")
        }

        // « Liste » (22 December 2026; « Chercher » before): the views' one head with the Agenda's
        // tabs, in the page's room, the grids' line and the page's own tabs gone; its event found;
        // left and shown again, the same list (reported on a real session, 19 November 2026:
        // the tab showed nothing).
        function test_the_list_tab_draws_the_views_one_head() {
            const page = makePage()
            page.mode = "list"
            const loader = root.find(page, "agendaSearch")
            verify(loader !== null, "the tab's loader")
            tryVerify(() => loader.item !== null, 2000, "the list made")
            wait(50)
            verify(loader.visible && loader.width > 300 && loader.height > 200, "the tab has room: " + loader.width + " x " + loader.height)
            const head = root.find(loader.item, "agendaListHead")
            verify(head !== null && head.visible, "the views' one head")
            compare(head.tabsCaught.model.map(t => t.id), ["agenda", "day", "week", "month", "list"], "the Agenda's tabs, « Liste » last")
            verify(!root.find(page, "agendaHeadLine").visible, "the grids' line gone")
            verify(root.all(page, c => c.objectName === "agendaModes" && c.visible).length === 1, "one row of tabs")
            for (const name of ["agendaListState", "agendaListAreas", "agendaListCategory", "agendaListProject", "agendaListMore", "agendaListSort"])
                verify(root.find(loader.item, name) !== null, name)
            tryVerify(() => loader.item.found.length === 1, 2000, "its event found")
            // A tab chosen from its head is the page's.
            head.tabsCaught.chosen("week")
            compare(page.mode, "week")
            verify(!loader.visible && root.find(page, "agendaHeadLine").visible)
            const made = loader.item
            page.mode = "list"
            verify(loader.visible && loader.item === made, "kept, not made again")
        }

        // Design B on a phone: the views' tabs ride in the window's bar (`barTabs`), the page
        // and « Liste »'s head drawing none; on a computer the page keeps its own.
        function test_a_phone_s_tabs_ride_in_the_window_s_bar() {
            const wide = makePage()
            compare(wide.barTabs, null, "a computer's page keeps its tabs")
            // On a computer, the tabs and the tools on one row (design B).
            wait(50)
            const rows = root.all(wide, c => c.objectName === "agendaModes" && c.visible)
            compare(rows.length, 1)
            compare(rows[0].parent.objectName, "agendaHeadLine", "on the tools' row")
            shell.compact = true
            const phone = makePage(412)
            wait(50)
            verify(phone.barTabs !== null)
            compare(phone.barTabs.model.map(t => t.id), ["agenda", "day", "week", "month", "list"])
            verify(root.all(phone, c => c.objectName === "agendaModes" && c.visible).length === 0, "no row of tabs on the page")
            phone.barTabs.choose("week")
            compare(phone.mode, "week")
            compare(phone.barTabs.current, "week")
            phone.mode = "list"
            const loader = root.find(phone, "agendaSearch")
            tryVerify(() => loader.item !== null, 2000, "the list made")
            wait(50)
            verify(root.all(phone, c => c.objectName === "agendaModes" && c.visible).length === 0, "« Liste »'s head draws none either")
            verify(root.find(loader.item, "agendaListHead").visible, "« Liste » keeps its head")
            shell.compact = false
        }

        // The grids' short search (the views' one head): in Jour, Semaine and Mois, never in
        // What comes; its words go to Rust after a pause; nothing found in the period offers
        // « Chercher dans toutes les dates », which opens « Liste » with the same words.
        function test_the_grids_search_in_place() {
            const page = makePage()
            mock.searched = []
            const field = root.find(page, "agendaGridSearch")
            verify(!field.visible, "What comes: a door, no search")
            page.mode = "week"
            tryVerify(() => field.visible)
            field.text = "choir"
            field.textEdited()
            tryCompare(mock, "searched", ["choir"], 2000)
            compare(page.gridWords, "choir")
            verify(!root.find(page, "agendaSearchEveryDate").visible)
            mock.agenda = JSON.stringify(Object.assign(JSON.parse(mock.agenda || "{}"), { found_none: true }))
            page.takeShown()
            tryVerify(() => root.find(page, "agendaSearchEveryDate").visible, 2000)
            root.find(page, "agendaSearchEveryDate").clicked()
            compare(page.mode, "list")
            const loader = root.find(page, "agendaSearch")
            tryVerify(() => loader.item !== null && loader.item.words === "choir", 2000, "« Liste » with the words")
        }

        // Jour, Semaine and Mois follow the filters set in « Liste » (decided on 22 December
        // 2026, 16o): the tag in their head, plain while nothing narrows them, in the accent while
        // a filter does (Rust's `narrowed`), its name saying so; a press opens « Liste »; What comes
        // has none; on a phone the tag sits on the title's line and opens « Liste »'s sheet of filters.
        function test_the_grids_follow_the_list_s_filters_with_a_tinted_tag() {
            const page = makePage()
            const tag = () => root.find(page, "agendaListFilter")
            verify(!tag().visible, "What comes follows none of it")
            page.mode = "week"
            tryVerify(() => tag().visible)
            verify(!page.listFiltered)
            compare(String(tag().icon.color), String(testTheme.text), "nothing narrows: plain")
            compare(tag().text, "agenda-list-filters")
            compare(tag().display, AbstractButton.IconOnly, "no word of its own")
            // Review-3 T2: a symbolic icon, which Sioul's button style tints; Breeze's "tag" kept its colours.
            verify(!testTheme.ownColours(tag().icon.name), tag().icon.name)
            mock.agenda = JSON.stringify(Object.assign(JSON.parse(mock.agenda || "{}"), { narrowed: true }))
            page.takeShown()
            tryVerify(() => page.listFiltered, 2000)
            compare(String(tag().icon.color), String(testTheme.accent), "tinted while a filter narrows the grid")
            compare(tag().text, "agenda-list-filtered")
            for (const way of ["day", "month"]) {
                page.mode = way
                verify(tag().visible && page.listFiltered, way)
            }
            page.mode = "agenda"
            verify(!tag().visible && !page.listFiltered, "What comes: never")
            page.mode = "week"
            tag().clicked()
            compare(page.mode, "list", "a press opens « Liste »")
            // A phone: on the title's line, and « Liste »'s filters open as its sheet.
            const phone = makePage(400)
            phone.mode = "week"
            const narrowTag = root.find(phone, "agendaListFilterNarrow")
            tryVerify(() => narrowTag.visible && !root.find(phone, "agendaListFilter").visible, 2000)
            narrowTag.clicked()
            compare(phone.mode, "list")
            const loader = root.find(phone, "agendaSearch")
            tryVerify(() => loader.item !== null && loader.item.head.folded, 2000)
            tryVerify(() => loader.item.head.filtersSheet.opened, 2000, "« Liste »'s filters opened")
        }

        // Back after a link (LinkTrail.qml): the view as it was left.
        function test_back_gives_the_view_again() {
            const page = makePage()
            page.mode = "month"
            const left = page.keptState()
            page.mode = "week"
            page.restoreState(left)
            compare(page.mode, "month")
        }

        // Tasks ▸ The day is the Agenda's Day: the same tag, which opens the Agenda's « Liste ».
        // Review-3 T3: the window makes the Agenda's page the first time it is shown, so it is
        // not there before the press: the press shows the Agenda first, then finds its page.
        function test_the_tasks_day_s_tag_opens_the_agenda_s_list() {
            const agenda = makePage()
            verify(shell.agendaPage === null, "the Agenda never shown this session")
            const made = () => {
                if (shell.page === 4)
                    shell.agendaPage = agenda
            }
            shell.pageChanged.connect(made)
            const day = test.createTemporaryObject(embeddedComponent, root, { width: 1000, height: 860 })
            test.waitForRendering(day)
            const tag = root.find(day, "agendaListFilter")
            verify(tag.visible, "on its head")
            mock.agenda = JSON.stringify(Object.assign(JSON.parse(mock.agenda || "{}"), { narrowed: true }))
            day.takeShown()
            tryVerify(() => day.listFiltered, 2000)
            tag.clicked()
            shell.pageChanged.disconnect(made)
            compare(shell.page, 4, "the Agenda shown")
            compare(agenda.mode, "list")
            verify(day.mode === "day", "the day itself stays the day")
        }

        // Show leaves out of What comes and the Month what it leaves out of the Day
        // and the Week, on this device: doses, meals and rest, the plan's line with
        // the steps; never a date asked (review of 21436bf, later 2). The agenda
        // filter leaves out an agenda by its place (the agenda's `hidden`). Its
        // button shows there too, and the filter's when there are agendas.
        // The Day and the Week filter their steps by area (the owner's word, 18 November,
        // evening): the filter on the header, every area ticked, "Everything" and "As the hours
        // say" one tap each; gone while Show leaves the steps out, and in What comes and the Month.
        function test_the_day_and_the_week_filter_their_steps_by_area() {
            const page = makePage()
            page.mode = "week"
            mock.stepAreas = []
            const every = { work: true, admin: true, household: true, leisure: true, label: "All areas", own: true }
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [0, 1, 2, 3, 4, 5, 6].map(n => day(n)), steps_areas: every })
            wait(50)
            const filter = root.find(page, "agendaStepAreas")
            verify(filter !== null && filter.visible, "on the Week's header")
            compare(filter.shown.label, "All areas")
            filter.tick("work", false)
            compare(mock.stepAreas, ["admin+household+leisure"], "the three others as they then stand")
            filter.unfold()
            const everything = root.all(filter.Overlay.overlay, o => o.objectName === "areaFilterEverything")[0]
            verify(everything !== undefined && everything.visible && everything.checked, "every area ticked: « Tout » ticked, a state box (R5-9)")
            everything.toggle()
            everything.toggled()
            compare(mock.stepAreas[mock.stepAreas.length - 1], "", "« Tout » unticked: none")
            const asHours = root.all(filter.Overlay.overlay, o => o.objectName === "areaFilterAsHours")[0]
            asHours.toggle()
            asHours.toggled()
            compare(mock.stepAreas[mock.stepAreas.length - 1], "hours")
            filter.fold()
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [0, 1, 2, 3, 4, 5, 6].map(n => day(n)), steps_areas: { work: false, admin: false, leisure: true, label: "Leisure", own: false } })
            wait(50)
            filter.unfold()
            const offered = root.all(filter.Overlay.overlay, o => o.objectName === "areaFilterEverything")[0]
            verify(offered.visible && !offered.checked, "an area unticked: « Tout » unticked")
            offered.toggle()
            offered.toggled()
            compare(mock.stepAreas[mock.stepAreas.length - 1], "everything")
            filter.fold()
            // Show ▸ Steps off: the filter goes with them.
            page.view = { steps: false }
            verify(!filter.visible, "no steps drawn, no filter for them")
            page.view = { steps: true }
            verify(filter.visible)
            // What comes: no such filter.
            page.mode = "agenda"
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", comes: true, days: [day(0)] })
            wait(50)
            verify(!filter.visible, "What comes keeps the hours")
        }

        function test_show_holds_in_what_comes_and_the_month() {
            const page = makePage()
            page.mode = "agenda"
            page.view = { doses: false, needs: false, steps: false }
            const today = day(0)
            const other = placed("Choir", "event", today.start, 1080, 1140, { when: "18:00 – 19:00" }, { source: { type: "calendar", key: "choir.ics", uid: "choir", start: today.start + 1080 * 60, recurring: false, calendar: "Leisure", collection: "local/leisure" } })
            today.comes = {
                rows: [placed("Doctor", "event", today.start, 840, 870, { when: "14:00 – 14:30" }), placed("Lunch", "meal", today.start, 750, 780, { when: "12:30 – 13:00" }, { privacy: "health" }), other, dated("CAF", today.start, "plain")],
                doses: [{ minute: 1200, when: "20:00", title: "Dose", keys: ["a@2"] }],
                plan: "The plan: Write, then Sort"
            }
            const filter = { chosen: false, groups: [{ key: "yours:", title: "agendas-group-yours", agendas: [{ id: "local/c", name: "c", on: false, usual: false }, { id: "local/leisure", name: "Leisure", on: true, usual: true }] }] }
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", hidden: ["local/c"], filter: filter, days: [today] })
            wait(50)
            const rows = root.all(page, c => c.timeWidth !== undefined && c.known !== undefined && c.visible)
            compare(rows.map(r => r.title).join(" | "), "CAF | Choir", "the agenda left out, the meal and the dose left out; the date kept")
            compare(root.all(page, c => c.objectName === "comesPlan" && c.visible).length, 0, "the plan's line with the steps")
            verify(root.find(page, "agendaShow").visible, "Show offered in What comes")
            verify(root.find(page, "agendaFilter").visible, "the agenda filter offered")
            page.mode = "month"
            const monday = day(0)
            monday.lines = [dated("CAF", monday.start, "plain"), placed("Doctor", "event", monday.start, 840, 870), other]
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", hidden: ["local/c"], filter: filter, days: [monday] })
            wait(50)
            compare(root.all(page, c => c.objectName === "monthLine").map(l => l.modelData.item.title).join(" | "), "CAF | Choir")
        }

        // The Month on a computer (§4.5): a cell's dates first, then its
        // appointments, as many lines as its room holds, then "…"; a tap on a
        // line opens its card; a day off shaded.
        function test_month_on_a_computer() {
            const page = makePage()
            page.mode = "month"
            const monday = day(0)
            monday.lines = [dated("CAF", monday.start, "plain"), placed("Fair", "event", monday.start, 0, 1440, { all_day: true }), placed("Doctor", "event", monday.start, 840, 870), placed("Yoga", "event", monday.start, 1080, 1140)]
            const tuesday = day(1, { off: true })
            const wednesday = day(2)
            // More than any cell's room (a week alone: one row, the whole page high).
            wednesday.lines = Array.from({ length: 60 }, (_, i) => placed("E" + i, "event", wednesday.start, 480 + i * 10, 485 + i * 10))
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [monday, tuesday, wednesday].concat([3, 4, 5, 6].map(n => day(n))) })
            wait(50)
            const cells = root.all(page, c => c.objectName === "monthCell")
            compare(cells.length, 7)
            const lines = root.all(cells[0], c => c.objectName === "monthLine")
            compare(lines.length, 4, "every line its room holds")
            compare(root.all(cells[0], c => c.text === "…" && c.visible).length, 0, "nothing hidden: no …")
            compare(lines[0].modelData.item.title, "CAF", "its date first")
            const crowded = root.all(cells[2], c => c.objectName === "monthLine")
            verify(crowded.length > 4 && crowded.length < 60, "as many as fit: " + crowded.length)
            verify(root.all(cells[2], c => c.text === "…" && c.visible).length === 1, "then …")
            const last = crowded[crowded.length - 1]
            verify(last.mapToItem(cells[2], 0, last.height).y <= cells[2].height, "within its cell")
            verify(String(cells[1].color) !== String(cells[2].color), "a day off shaded")
            mouseClick(lines[1])
            compare(shell.opened.length, 1)
            compare([shell.opened[0].kind, shell.opened[0].srcKey].join(" "), "event Fair.ics")
        }

        // The Month on a phone: two marks a cell, a diamond for a date and a dot
        // for appointments; under the grid, the month's dates and appointments
        // from today on, day by day; a cell's tap brings its day to the list's top.
        function test_month_on_a_phone() {
            const page = makePage(412)
            page.mode = "month"
            const monday = day(0)
            monday.lines = [dated("CAF", monday.start, "plain"), placed("Doctor", "event", monday.start, 840, 870, { when: "14:00 – 14:30" })]
            const friday = day(4)
            friday.lines = [placed("Dentist", "event", friday.start, 600, 630, { when: "10:00 – 10:30" })]
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [monday, day(1), day(2), day(3), friday, day(5), day(6)] })
            wait(50)
            const cells = root.all(page, c => c.objectName === "monthCell")
            verify(root.all(cells[0], c => c.objectName === "monthDiamond" && c.visible).length === 1 && root.all(cells[0], c => c.objectName === "monthDot" && c.visible).length === 1)
            compare(root.all(cells[4], c => c.objectName === "monthDiamond" && c.visible).length, 0)
            compare(root.all(page, c => c.objectName === "monthLine").length, 0, "no words in a phone's cell")
            const listed = root.all(page, c => c.timeWidth !== undefined && c.known !== undefined && c.visible)
            compare(listed.map(r => r.title).join(" | "), "CAF | Doctor | Dentist")
            mouseClick(listed[2])
            compare([shell.opened[0].kind, shell.opened[0].srcKey].join(" "), "event Dentist.ics")
            // A cell's tap brings its day to the top of the list (review of 21436bf, later 9).
            const busy = [0, 1, 2, 3, 4, 5, 6].map(n => {
                const d = day(n)
                d.lines = [placed("Morning " + n, "event", d.start, 540, 570, { when: "09:00 – 09:30" }), placed("Noon " + n, "event", d.start, 720, 750, { when: "12:00 – 12:30" }), placed("Evening " + n, "event", d.start, 1080, 1110, { when: "18:00 – 18:30" })]
                return d
            })
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: busy })
            wait(50)
            const list = root.all(page, c => c.positionViewAtIndex !== undefined && c.visible)[0]
            verify(list.contentHeight > list.height, "a list longer than its room")
            compare(list.contentY, 0)
            const busyCells = root.all(page, c => c.objectName === "monthCell")
            mouseClick(busyCells[2])
            wait(50)
            verify(list.contentY > 0, "scrolled to its day")
            compare(list.itemAtIndex(2).y, list.contentY, "Wednesday at the top")
        }

        // A phone's Day head as the page uses it (review of e5bd27b, later 7):
        // the day's chips, the date first with its diamond and words, within
        // its share of the line; a tap opens the date's card. The phone's Day
        // page's objects, counted.
        // Part 6: a leg is a quiet line in its appointment's lead in the Day (no card of its
        // own), its row left out of a phone's week list (said on the appointment's line
        // there); Show's choice for the legs reads the days again.
        // A press at the end of an appointment's box, on its Coming back line, in the Week: the
        // appointment's body, never its end's handle, which would stretch it (review of
        // 4d7bab4, later 14).
        function test_a_leg_s_line_never_takes_the_end_handle() {
            const page = makePage()
            page.mode = "week"
            const span = { type: "span", start: root.monday + 840 * 60, at: root.monday + 840 * 60, until: root.monday + 870 * 60, end: root.monday + 900 * 60 }
            const monday = day(0, { timed: [placed("doctor", "event", root.monday, 840, 870, { when: "14:00 – 14:30" }, { time: span }), placed("walk", "leg", root.monday, 870, 900, { when: "14:30 – 15:00" }, { owner: "doctor" })] })
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [monday, day(1), day(2), day(3), day(4), day(5), day(6)] })
            wait(50)
            const planning = root.all(page, o => typeof o.thingAt === "function" && typeof o.rowOf === "function")[0]
            // Laid as a grid once the page has its width: a list (no box) until then.
            tryVerify(() => !planning.listed, 3000, "the Week as a grid")
            const box = planning.boxOf(planning.rowOf(monday.timed[1], monday, 0))
            const thing = planning.thingAt({ x: box.x + box.width / 2, y: box.y + box.height - 2 })
            compare(thing.row.kind + " " + thing.part, "event body")
        }

        function test_a_leg_is_a_quiet_line() {
            const page = makePage()
            page.mode = "day"
            const monday = day(0, { timed: [placed("doctor", "event", root.monday, 840, 870, { when: "14:00 – 14:30" }, { line: "Leave at 13:10 · Bus 24", time: { type: "span", start: root.monday + 790 * 60, at: root.monday + 840 * 60, until: root.monday + 870 * 60, end: root.monday + 870 * 60 } }), placed("bus", "leg", root.monday, 790, 815, { when: "13:10 – 13:35" }, { owner: "doctor", certainty: "unconfirmed" })] })
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [monday] })
            wait(50)
            const lines = root.all(page, o => o.objectName === "planning-leg" && o.visible)
            compare(lines.length, 1, "one quiet line")
            verify(lines[0].opacity < 0.5, "fainter while its timetable was not checked")
            // Design B: a stem in the gap before the cards, its leaving time first in its words.
            verify(lines[0].x < 0, "in the gap between the lane and the cards")
            verify(root.all(page, o => o.text === "13:10 · bus" && o.visible).length === 1, "its leaving time and means")
            // A press on the leg's line: the leg's in the Day; in the Week, its appointment's,
            // whose lead it lies in (review of ab7daa4, later 8).
            const pressedOn = () => {
                const planning = root.all(page, o => typeof o.thingAt === "function" && typeof o.rowOf === "function")[0]
                const box = planning.boxOf(planning.rowOf(monday.timed[1], monday, 0))
                const thing = planning.thingAt({ x: box.x + box.width / 2, y: box.y + box.height / 2 })
                return thing ? thing.row.kind : ""
            }
            compare(pressedOn(), "leg", "the Day: the leg")
            page.mode = "week"
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [monday, day(1), day(2), day(3), day(4), day(5), day(6)] })
            wait(50)
            tryVerify(() => !root.all(page, o => typeof o.thingAt === "function" && typeof o.rowOf === "function")[0].listed, 3000, "the Week as a grid")
            compare(pressedOn(), "event", "the Week: its appointment")
            // A phone's week (a day planner since 6 December 2026): the leg a quiet line in
            // the hours, as on a computer; a press there is its appointment's.
            const phone = makePage(412)
            phone.mode = "week"
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [monday, day(1), day(2), day(3), day(4), day(5), day(6)] })
            wait(50)
            const onPhone = root.all(phone, o => typeof o.thingAt === "function" && typeof o.rowOf === "function")[0]
            tryVerify(() => !onPhone.listed && onPhone.sideways, 3000, "the Week as a day planner")
            compare(root.all(phone, o => o.objectName === "planning-leg" && o.visible).length, 1, "the leg's quiet line")
            // Show: each leg as an event, the days read again.
            const asked = mock.asked.length
            page.showPart("legs", true)
            page.readAgain()
            verify(mock.asked.length > asked, "the days read again")
        }

        // Design B: an appointment with something still open before it starts with one small
        // empty box, no number, and says so to screen readers; one with nothing open has none.
        function test_an_appointment_to_prepare_shows_its_box() {
            const page = makePage()
            page.mode = "day"
            const monday = day(0, { timed: [placed("doctor", "event", root.monday, 840, 870, { when: "14:00 – 14:30" }), placed("dentist", "event", root.monday, 900, 960, { when: "15:00 – 16:00" })] })
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [monday], preparing: ["doctor"] })
            wait(50)
            verify(root.all(page, o => o.text === "\u2610\u00a0doctor" && o.visible).length === 1, "the box before its title")
            verify(root.all(page, o => o.text === "dentist" && o.visible).length === 1, "none where nothing waits")
            verify(root.all(page, o => o.Accessible && String(o.Accessible.name).indexOf("doctor, agenda-to-prepare") === 0).length === 1, "said to screen readers")
        }

        // A step's menu on the hours: « Earlier » and « Later » for one of today's the plan lays,
        // not for a pinned one nor for another day's.
        function test_a_step_s_menu_changes_its_place_in_the_day() {
            const page = test.createTemporaryObject(pageComponent, root, { width: 1000, height: 860, modes: ["day"], mode: "day" })
            test.waitForRendering(page)
            const step = { kind: "step", owner: "letter", title: "Letter", certainty: "planned", mover: "order", date: shell.today }
            const inMenu = name => root.all(page.Overlay.overlay, o => o.objectName === name)[0] || null
            page.menuRow(step)
            tryVerify(() => inMenu("stepEarlier") !== null && inMenu("stepEarlier").visible)
            const rows = ["stepEarlier", "stepLater"].map(name => inMenu(name))
            compare(rows.map(row => row !== null), [true, true])
            rows.forEach(row => row.triggered())
            compare(mock.moves, ["letter earlier", "letter later"])
            page.menuRow(Object.assign({}, step, { certainty: "held", mover: "pin" }))
            verify(!page.stepTarget.ordered)
            page.menuRow(Object.assign({}, step, { date: "2099-01-06" }))
            verify(!page.stepTarget.ordered)
            keyClick(Qt.Key_Escape)
        }

        // The Day's short blocks (review of 24 November 2026): a card shorter than a line
        // is drawn a line tall, and the next one, minutes later, starts within it: the
        // first one's words stop there, never written over the next. A narrow Week's
        // titles wrap at words, or keep one line and "…": never broken inside a word.
        function test_short_cards_never_write_over_each_other() {
            const page = makePage()
            page.mode = "day"
            // A five-minute snack, the next thing two minutes after it: no room for a line.
            const monday = day(0, { timed: [placed("Snack", "event", root.monday, 960, 965, { when: "16:00 – 16:05" }), placed("Write to the landlord", "event", root.monday, 967, 1027, { when: "16:07 – 17:07" })] })
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [monday] })
            wait(50)
            const planning = root.all(page, o => typeof o.thingAt === "function" && typeof o.rowOf === "function")[0]
            const next = planning.boxOf(planning.rowOf(monday.timed[1], monday, 0))
            const snack = planning.boxOf(planning.rowOf(monday.timed[0], monday, 0))
            verify(next.y - snack.y < planning.titleLine, "the next card starts within the first one's line: " + (next.y - snack.y))
            verify(next.y < snack.y + snack.height, "and within its box")
            compare(root.all(page, o => o.text === "Snack" && o.visible).length, 0, "no room for a line: its words left out, never under the next")
            verify(root.all(page, o => o.text === "Write to the landlord" && o.visible).length === 1, "the next one's words")
            // An appointment with time kept after it (getting back), the next thing inside that
            // time: its words show, and stop above the next card.
            const span = { type: "span", start: root.monday + 840 * 60, at: root.monday + 840 * 60, until: root.monday + 870 * 60, end: root.monday + 960 * 60 }
            const tuesday = day(0, { timed: [placed("Dentist", "event", root.monday, 840, 870, { when: "14:00 – 14:30" }, { time: span }), placed("Call the bank", "event", root.monday, 880, 910, { when: "14:40 – 15:10" })] })
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [tuesday] })
            wait(50)
            const dentist = planning.boxOf(planning.rowOf(tuesday.timed[0], tuesday, 0))
            const after = planning.boxOf(planning.rowOf(tuesday.timed[1], tuesday, 0))
            verify(after.y < dentist.y + dentist.height, "the next card starts within the first one's kept time")
            const card = root.all(page, o => o.box !== undefined && o.itemId === "Dentist")[0]
            const words = root.all(card, o => o.text === "Dentist" && o.visible)
            compare(words.length, 1, "its words shown")
            const bottom = words[0].mapToItem(card, 0, words[0].height).y
            verify(bottom <= after.y - card.y + 0.5, "they stop above the next card: " + bottom + " > " + (after.y - card.y))
            // The Week: a title whose word is wider than its card keeps one line ended by "…";
            // one whose words fit wraps at words.
            page.mode = "week"
            const wednesday = day(2, { timed: [placed("Unsubscribable-newsletters-everywhere", "event", root.monday + 2 * 86400, 1020, 1080, { when: "17:00 – 18:00", column: 1, columns: 2 }), placed("Read the tax notice", "event", root.monday + 2 * 86400, 1020, 1080, { when: "17:00 – 18:00", column: 0, columns: 2 })] })
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", days: [day(0), day(1), wednesday, day(3), day(4), day(5), day(6)] })
            wait(50)
            const grid = root.all(page, o => typeof o.thingAt === "function" && typeof o.rowOf === "function")[0]
            tryVerify(() => !grid.listed, 3000, "the Week as a grid")
            const long = root.all(page, o => o.text === "Unsubscribable-newsletters-everywhere" && o.visible)[0]
            verify(long !== undefined, "its title")
            verify(!grid.wordsFit(long.text, long.width), "its word wider than its card")
            compare(long.wrapMode, Text.NoWrap, "never broken inside")
            verify(long.lineCount === 1 && long.truncated, "one line, ended by …")
            const short = root.all(page, o => o.text === "Read the tax notice" && o.visible)[0]
            verify(grid.wordsFit(short.text, short.width), "each word fits")
            compare(short.wrapMode, Text.WordWrap, "wrapped at words")
            verify(short.lineCount > 1, "on more than one line: " + short.lineCount)
        }

        function test_a_phone_s_day_head_on_the_page() {
            // Laid out once: never a line rearranged by what it holds (found here, 29 October 2026).
            failOnWarning(/recursive rearrange/)
            const page = makePage(412)
            page.mode = "day"
            const monday = day(0, { head: [dated("CAF", root.monday, "plain"), placed("Fair", "event", root.monday, 0, 1440, { all_day: true, when: "All day" })] })
            mock.agenda = JSON.stringify({ version: 3, from: "2099-01-05", sentence: "", head: [{ from: shell.now - 60, until: shell.now + 3600, text: "Work until 17:00.", said: "Work until 17:00." }], days: [monday] })
            wait(100)
            const diamond = root.find(page, "agendaDayDiamond")
            const words = root.find(page, "agendaDayChips")
            verify(diamond !== null && diamond.visible, "its diamond")
            compare(words.text, "CAF · Date asked · today")
            verify(root.find(page, "agendaDayMore").visible, "the others behind a count that opens them")
            verify(words.parent.width <= page.width * 0.4 + 1, "within its share: " + words.parent.width)
            mouseClick(words)
            compare(shell.opened.length, 1)
            compare([shell.opened[0].kind, shell.opened[0].datedKind, shell.opened[0].owner].join(" "), "dated task CAF")
            console.warn("sioul-objects: a phone's agenda page, its Day " + root.count(page))
        }
    }
}
