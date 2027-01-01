// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Projects page's filter by area (ProjectsPage.qml; docs/areas.md, "A
// page's filter by area"), on a stand-in for Sioul: the list holds the
// projects Rust says the ticks show, the filter's button says what shows; a
// tick, or "As the hours say", goes to Rust and the list is read again; the
// time changing reads it again; asleep, no cover and no "Show anyway": the
// filter says what shows, and one sentence when it shows none. « Nouveau projet » and « Modifier »
// open the project's side card beside the page (ThingCard.qml).
// The list shows the current projects; closed and archived ones one choice
// away, every one by the search; a row's menu (⋮, a right click, a long
// press on a phone) closes, archives or reopens it, the close asking once
// what becomes of its open tasks; an archived project shows read-only.
// The Time page has the same filter, its ticks the same, in place of its
// cover; one project chosen shows whatever the ticks, the filter put away.
// Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 412
    height: 891

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal linksChanged
        signal tasksChanged
        signal projectsChanged
        signal invoicesChanged
        signal papersChanged
        signal lettersChanged
        signal suppliesChanged
        signal sharedIn(string stores)
        // An invoice's « Payée » (`datedAct`), made by the forms' thread and told by
        // `thingWritten`: recorded, answered by the test itself.
        signal thingWritten(string token, string answer)
        property var datedActs: []
        function datedAct(token, act, json) {
            mock.datedActs = mock.datedActs.concat([{ token: token, act: act, args: JSON.parse(json) }])
        }

        // What Rust's filter shows now ("leisure" as the hours say in the evening).
        property string ticked: "leisure"
        property bool own: false
        property var ticks: []
        property int asHours: 0
        property int reads: 0
        property var saved: null
        readonly property string budgets: JSON.stringify({ choices: [] })
        // Where each project stands, and what `setProjectState` was asked.
        property var states: ({})
        property var stateCalls: []
        // The settings a page's words lead to (`reminderOpened("settings:…")`).
        property var opened: []
        function reminderOpened(kind, uri, key) { mock.opened = mock.opened.concat([kind]) }
        function stateOf(id) { return mock.states[id] || "open" }
        function setProjectState(id, state, tasks) {
            mock.stateCalls = mock.stateCalls.concat([[id, state, tasks]])
            const states = Object.assign({}, mock.states)
            states[id] = state
            mock.states = states
            return JSON.stringify({ said: "project-closed-said: " + id })
        }

        // What the views' heads show, kept on this device (`viewdisplay`): here in memory.
        property var displays: ({})
        signal viewDisplaysChanged
        function viewDisplay(view) { return JSON.stringify(mock.displays[view] || {}) }
        function setViewDisplay(view, text) {
            const next = Object.assign({}, mock.displays)
            next[view] = JSON.parse(text)
            mock.displays = next
        }
        function reloadViewDisplays() { mock.viewDisplaysChanged() }
        function textCounted(key, n) { return key + ":" + n }
        function text(key) { return key }
        function textWith(key, name, value) { return key + ": " + value }
        function textArgs(key, args) { return key }
        function grabFolder() { return "" }
        function settings(key) { return "[]" }
        function projectPage(id) { return "null" }
        function clientProfile(client) { return "null" }
        // The optional features as the window reads them (`sioul.features`); "" hides nothing.
        property string features: ""
        // What a test adds to the project open (a client's, its invoices).
        property var shownExtra: ({})
        // The page as Rust makes it off the window's thread (`showProjectsPage`), here at once.
        property string projectsView: ""
        function showProjectsPage(open) {
            const got = JSON.parse(mock.projectsPage())
            got.open = open
            got.shown = open === "" ? null : Object.assign({ title: open, for_client: false, client: "", state: mock.stateOf(open), open_tasks: 2, done_tasks: 0, time: "", unbilled: "", ai: false, moments: [], invoices: [], standing: mock.standings[open] || null }, mock.shownExtra)
            got.routes = []
            got.profile = null
            // As Rust's `page_view`: the same state gives the same string, and its setter then says nothing.
            mock.projectsView = JSON.stringify(got)
        }

        function projectsPage() {
            mock.reads++
            const on = mock.ticked === "" ? [] : mock.ticked.split("+")
            const row = (id, title, area) => ({ id: id, title: title, for_client: area === "work", status: "", state: mock.stateOf(id), client: "", open_tasks: id === "garden" ? 3 : 0, unbilled: "", area: area, ai: false, waiting: id === "garden", look_now: id === "taxes", shown: area.split("+").some(a => on.indexOf(a) >= 0) })
            return JSON.stringify({
                rows: [row("lumen", "Studio Lumen site", "work"), row("garden", "Community garden", "admin+leisure"), row("taxes", "Tax return", "admin"), row("move", "Moving house", "admin+leisure"), row("thesis", "Old thesis", "work")],
                filter: { work: on.indexOf("work") >= 0, admin: on.indexOf("admin") >= 0, leisure: on.indexOf("leisure") >= 0, label: mock.ticked === "" ? "area-filter-none" : on.join(" · "), own: mock.own }
            })
        }
        function tickProjectAreas(areas) {
            mock.ticks = mock.ticks.concat([areas])
            mock.ticked = areas
            mock.own = true
        }
        function projectAreasAsHours() {
            mock.asHours++
            mock.ticked = "leisure"
            mock.own = false
        }
        function zoneOffset(seconds) { return 0 }
        function projectRows() { return "[]" }
        // The Time page: what its filter folds is Rust's; the filter's button, as the Projects page's.
        property var asked: []
        property string timeView: ""
        // A test's own days of bars (a month's 31), else none.
        property var bars: []
        function showTimePage(period, anchor, project) {
            mock.asked = mock.asked.concat([project])
            const shown = JSON.parse(mock.projectsPage())
            mock.timeView = JSON.stringify({ title: "", sentence: "", total: "1 h", total_line: "1 h in all", most: mock.bars.length > 0 ? 60 : 0, bars: mock.bars, entries: [], projects: [], filter: shown.filter, by_area: [{ area: "work", spent: "1 h 30", estimated: "1 h", spent_minutes: 90, estimated_minutes: 60 }, { area: "leisure", spent: "40 min", estimated: "45 min", spent_minutes: 40, estimated_minutes: 45 }], routines: [{ area: "household", minutes: 70, estimated: 40, said: "1 h 10 · of which 40 min estimated", routines: [{ uid: "dishes", title: "Dishes", minutes: 70, estimated: 40, said: "1 h 10 · of which 40 min estimated" }] }] })
        }
        // Where things stand, by project, as Rust makes it (`projectview::Standing`).
        property var standings: ({})
        // The note chooser's search ("Link to…" choosing): nothing found here.
        function searchThings(words, kind, uri) { return "[]" }
    }

    QtObject {
        id: shell

        property var moment: ({ quiet: true, sleep: false, line: "Leisure until 22:00: what you enjoy." })
        property bool compact: true
        property string sioulLocale: "en_GB"
        property string today: "2099-01-05"
        function openInvoiceDraft(draft) {}
        // What the page opened: a thing where Sioul shows it, a file by the system.
        property var opened: []
        function openThing(item) { shell.opened = shell.opened.concat([item.kind + " " + item.uri]) }
        // The side cards the page opened (side cards, step 4).
        property var cards: []
        function openCard(ref) { shell.cards = shell.cards.concat([ref]) }
        function openSupply(id) { shell.opened = shell.opened.concat(["supply " + id]) }
        function openFile(url) { shell.opened = shell.opened.concat(["file " + url]) }
    }

    Component {
        id: pageComponent

        ProjectsPage {
            width: root.width
            height: root.height
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    Component {
        id: timeComponent

        TimePage {
            width: root.width
            height: root.height
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    TestCase {
        id: test

        name: "Projects"
        when: windowShown

        function init() {
            mock.displays = {}
            mock.ticked = "leisure"
            mock.own = false
            mock.ticks = []
            mock.asHours = 0
            mock.reads = 0
            mock.saved = null
            mock.states = { move: "closed", thesis: "archived" }
            mock.stateCalls = []
            mock.opened = []
            mock.standings = {}
            shell.opened = []
            shell.compact = true
            root.width = 412
            shell.moment = { quiet: true, sleep: false, line: "Leisure until 22:00: what you enjoy." }
        }

        // A row of the list, by its title, once the list has made it.
        function rowOf(page, title) {
            const find = () => all(page, i => i.modelData !== undefined && i.modelData !== null && i.modelData.title === title && i.pressAndHold !== undefined)[0] || null
            tryVerify(() => find() !== null, 2000, "the row of " + title)
            return find()
        }

        // The close dialog asked by the row menu's item `item`, `choice` for its open tasks, confirmed.
        function closeWith(page, item, choice) {
            const menuItem = named(page, item)
            tryVerify(() => menuItem !== null && menuItem.visible, 2000, item + " in the menu")
            menuItem.triggered()
            const ask = named(page, "projectCloseAsk")
            tryVerify(() => ask !== null && ask.visible, 2000, "the calm question")
            if (choice !== "") {
                const radio = named(page, "projectCloseTasks_" + choice)
                verify(radio !== null && radio.visible, choice)
                // Laid out under the first choice before it is clicked.
                tryVerify(() => radio.y > named(page, "projectCloseTasks_leave").y, 2000, "laid out")
                mouseClick(radio)
                verify(radio.checked, choice + " chosen")
            }
            mouseClick(named(page, "projectCloseConfirm"))
        }

        function all(item, test, into) {
            const found = into || []
            if (!item)
                return found
            if (test(item))
                found.push(item)
            for (let i = 0; i < (item.children || []).length; ++i)
                all(item.children[i], test, found)
            return found
        }

        function named(item, name) {
            const found = all(item, i => i.objectName === name)[0] || all(item.Overlay.overlay, i => i.objectName === name)[0] || null
            if (found !== null)
                return found
            // On a phone the head's filters are in its sheet (ViewHead.qml): opened, then looked for.
            const head = all(item, i => i.objectName === "projectsHead")[0]
            if (!head || !head.folded)
                return null
            head.openSheet()
            return all(item.Overlay.overlay, i => i.objectName === name)[0] || null
        }

        // The titles the list shows, in its order.
        function listed(page) {
            return page.listed.map(r => r.title)
        }

        // The one head (ViewHead.qml): no title, no "new" button (« Nouveau » makes a
        // project), the search, État, Domaine and the order; the order kept on this device.
        function test_the_head_is_the_views_one_head() {
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            verify(named(page, "projectsHead") !== null)
            compare(all(page, i => i.visible && (i.text === "project-new" || i.text === "ui-projects")).length, 0, "no title, no new button")
            verify(named(page, "viewSearch").visible)
            const state = named(page, "filter:state")
            compare(state.iconName, "task-complete")
            compare(named(page, "filter:areas").iconName, "sioul-areas")
            const sort = named(page, "sort").parent
            sort.picked("name")
            compare(listed(page), ["Community garden"])
            compare(mock.displays.projects.sort, "name", "the order kept")
            mock.ticked = "work+admin+household+leisure"
            page.reload()
            compare(listed(page), ["Community garden", "Studio Lumen site", "Tax return"], "by name")
            sort.reversed(true)
            compare(listed(page), ["Tax return", "Studio Lumen site", "Community garden"], "reversed")
            // By creation and by modification: the newest first, a record without the date last.
            compare(sort.options.map(o => o.id), ["own", "name", "area", "created", "changed"])
            const rows = [{ title: "A", created: "2025-01-01T00:00:00Z", changed: "" }, { title: "B", created: "", changed: "2026-12-01T09:00:00Z" }, { title: "C", created: "2026-03-01", changed: "2026-11-01T09:00:00Z" }]
            sort.reversed(false)
            sort.picked("created")
            compare(page.sorted(rows).map(r => r.title), ["C", "A", "B"])
            sort.picked("changed")
            compare(page.sorted(rows).map(r => r.title), ["B", "C", "A"])
            sort.reversed(true)
            compare(page.sorted(rows).map(r => r.title), ["C", "B", "A"], "reversed, the undated still last")
        }

        function test_the_list_shows_what_the_filter_ticks() {
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            compare(listed(page), ["Community garden"], "in the evening, leisure's")
            const filter = named(page, "projectAreas")
            verify(filter !== null && filter.visible, "the filter above the list")
            compare(filter.shown.label, "leisure")
            verify(!filter.shown.own)
        }

        function test_a_tick_reads_the_list_again_and_the_hours_bring_it_back() {
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            const filter = named(page, "projectAreas")
            // Work ticked too, to manage a client's project in the evening.
            filter.toggle("work", true)
            compare(mock.ticks, ["work+leisure"], "the three as they then stand, to Rust")
            compare(listed(page), ["Studio Lumen site", "Community garden"], "read again at once")
            verify(filter.shown.own, "your ticks hold")
            // « Tout montrer »: every area again, the list's usual state (a full list never follows the hours).
            named(page, "projectsHead").showAll()
            compare(mock.ticks[mock.ticks.length - 1], "work+admin+household+leisure")
            compare(listed(page), ["Studio Lumen site", "Community garden", "Tax return"], "every area's current projects")
        }

        // Review of 0.2.6: Rust's answer for a project already shown once is the same
        // string, and cxx-qt's setter says nothing for an equal value.
        function test_review_a_project_opened_again_after_back_shows() {
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            page.open("lumen")
            verify(page.shown !== null, "first open shows the project")
            page.back()
            page.open("lumen")
            verify(page.shown !== null, "opened again after Back: the project is shown")
        }

        // Let go after a while unseen (PageKeeper.qml), Projects made again opens the project that
        // was open; asked another then, it opens that one.
        function test_projects_made_again_open_the_project_then_the_one_asked() {
            const first = createTemporaryObject(pageComponent, root)
            waitForRendering(first)
            first.open("lumen")
            const state = JSON.parse(JSON.stringify(first.keptState()))
            compare(state.open, "lumen")
            const again = createTemporaryObject(pageComponent, root)
            again.restoreState(state)
            compare(again.openId, "lumen", "the project open")
            verify(again.shown !== null, "and shown")
            again.open("garden")
            compare(again.openId, "garden", "asked another: that one")
        }

        function test_the_time_changing_reads_it_again() {
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            const before = mock.reads
            mock.ticked = "work"
            shell.moment = { quiet: false, sleep: false, line: "" }
            compare(mock.reads, before + 1, "read as the time changes")
            compare(listed(page), ["Studio Lumen site"], "work's in working hours")
        }

        // A link made anywhere reads the list again only while the page shows (the Windows
        // hang of 8 December 2026: every link read every store for a page nobody saw);
        // shown again, it reads once. What it asks is made off the window's thread
        // (`showProjectsPage`), its answer taken when it comes.
        function test_a_hidden_page_waits_to_be_shown_to_read_again() {
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            page.visible = false
            const before = mock.reads
            mock.linksChanged()
            mock.tasksChanged()
            mock.projectsChanged()
            compare(mock.reads, before, "nothing read while hidden")
            mock.ticked = "admin"
            page.visible = true
            compare(mock.reads, before + 1, "read once, shown again")
            compare(listed(page), ["Community garden", "Tax return"], "the answer taken when it came")
            mock.linksChanged()
            compare(mock.reads, before + 2, "shown, a link reads it again")
        }

        function test_asleep_no_cover_the_filter_says_what_shows() {
            mock.ticked = ""
            shell.moment = { quiet: true, sleep: true, line: "Sleep: nothing disturbs until 07:00." }
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            compare(listed(page), [], "nothing ticked")
            verify(named(page, "projectsNoneTicked").visible, "said: no project for what is ticked")
            compare(all(page, i => i.objectName === "" && i.text === "ui-show-anyway").length, 0, "no Show anyway")
            verify(all(page, i => i.text === "project-resting").length === 0, "no resting line")
            verify(named(page, "projectAreas").visible, "the filter, everything one tick away")
            named(page, "projectAreas").toggle("admin", true)
            compare(listed(page), ["Community garden", "Tax return"])
            verify(!named(page, "projectsNoneTicked").visible)
        }

        // A month at a phone's width (the real profile's review of 24 December 2026): the days'
        // labels never overlap (one in so many shown, today's always); the heading by area wraps
        // in its column, never under the column heads beside it.
        function test_a_month_s_days_and_headings_stand_apart_on_a_phone() {
            const bars = []
            for (let d = 1; d <= 31; d++)
                bars.push({ label: String(d), minutes: 30, parts: [30], today: d === 24 })
            mock.bars = bars
            try {
                const page = createTemporaryObject(timeComponent, root)
                waitForRendering(page)
                tryVerify(() => page.shown !== null && page.shown.bars.length === 31, 2000, "a month's days")
                waitForRendering(page)
                const labels = all(page, i => i.objectName === "timeDayLabel" && i.opacity > 0)
                verify(labels.length > 1 && labels.length < 31, labels.length + " labels shown")
                const at = labels.map(l => [l.mapToItem(page, 0, 0).x, l.mapToItem(page, l.width, 0).x]).sort((a, b) => a[0] - b[0])
                for (let i = 1; i < at.length; i++)
                    verify(at[i][0] >= at[i - 1][1] - 0.5, "labels apart: " + JSON.stringify(at))
                verify(labels.some(l => l.text === "24"), "today's shown")
                const title = named(page, "timeByAreaTitle")
                verify(title.contentWidth <= title.width + 0.5, "the heading within its column: " + title.contentWidth + " in " + title.width)
            } finally {
                mock.bars = []
            }
        }

        function test_the_time_page_has_the_same_filter_and_no_cover() {
            shell.moment = { quiet: true, sleep: true, line: "Sleep: nothing disturbs until 07:00." }
            const page = createTemporaryObject(timeComponent, root)
            waitForRendering(page)
            const filter = named(page, "timeAreas")
            verify(filter !== null && filter.visible, "the filter over the time")
            compare(page.shown.total_line, "1 h in all", "the view asked, taken when it came")
            // Where estimates are off, by area: a line an area, time spent beside the first estimate.
            const table = named(page, "timeByArea")
            verify(table !== null && table.visible, "the comparison by area")
            const words = all(table, i => i.text !== undefined && i.visible).map(i => i.text)
            verify(words.indexOf("area-filter-work") >= 0 && words.indexOf("1 h 30") >= 0 && words.indexOf("1 h") >= 0 && words.indexOf("area-filter-leisure") >= 0 && words.indexOf("45 min") >= 0, words.join(" | "))
            verify(words.indexOf("area-filter-admin") < 0, "no line for an area with nothing done")
            // No help sentence under it: the guide says what its columns are (decided in the
            // owner's place, 24 December 2026).
            verify(words.indexOf("time-by-area-help") < 0, "no help sentence")
            // R8: the routines' time by domain, a line a routine under it, the estimated part said.
            const routines = named(page, "timeRoutines")
            verify(routines !== null && routines.visible, "the routines by domain")
            const said = all(routines, i => i.text !== undefined && i.visible).map(i => i.text)
            verify(said.indexOf("area-filter-household") >= 0 && said.indexOf("Dishes") >= 0 && said.indexOf("1 h 10 · of which 40 min estimated") >= 0, said.join(" | "))
            compare(all(page, i => i.text === "ui-show-anyway").length, 0, "no cover, no Show anyway")
            const reads = mock.asked.length
            filter.toggle("work", true)
            compare(mock.ticks, ["work+leisure"], "the projects' ticks")
            compare(mock.asked.length, reads + 1, "read again")
            compare(filter.shown.label, "work · leisure")
            // One project chosen: shown whatever the ticks, the filter put away.
            page.project = "lumen"
            page.reload()
            compare(mock.asked[mock.asked.length - 1], "lumen")
            verify(!filter.visible)
            // The pictures' way: every area ticked.
            page.project = ""
            page.showAll()
            compare(mock.ticks[mock.ticks.length - 1], "work+admin+household+leisure")
        }

        // Temps has the views' one head, on one line on a wide computer: the tabs, the
        // period's arrows and name, Projet, Domaine, then « Exporter… » in words; no « new »
        // button nor icon alone; a project chosen is « Tout montrer »'s to undo.
        function test_the_time_head_is_one_line() {
            const wide = root.width
            root.width = 1500
            testTheme.compact = false
            const page = createTemporaryObject(timeComponent, root)
            waitForRendering(page)
            const head = named(page, "timeHead")
            tryVerify(() => head.joined, 2000, "one line: natural " + head.naturalWidth + " in " + head.toolsLine.width)
            const x = name => named(head, name).mapToItem(head, 0, 0).x
            verify(x("timePeriods") < x("timeTitle") && x("timeTitle") < x("timeProject") && x("timeProject") < x("timeAreas") && x("timeAreas") < x("timeExport"), "tabs, period, Projet, Domaine, then the action")
            compare(named(head, "timeExport").text, "view-export", "in words")
            compare(all(page, i => i.visible && i.text === "time-add").length, 0, "no « new » button")
            named(head, "timeProject").picked(["lumen"])
            compare(mock.asked[mock.asked.length - 1], "lumen")
            compare(head.filtersSet, 1)
            head.showAll()
            compare(page.project, "")
            root.width = wide
            testTheme.compact = true
        }


        // « Nouveau projet », « Ajouter » and « Modifier » open the project's side card beside the
        // page (side cards, step 4): its fields there, each written at once with « Annuler »; the
        // page stays as it is.
        function test_new_and_edit_open_the_side_card() {
            shell.cards = []
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            page.startNew({ title: "Garden shed", tie: "mid:devis@example.org" })
            compare(shell.cards.length, 1)
            compare(shell.cards[0].kind, "project")
            verify(shell.cards[0].making, "a new one's card")
            compare(shell.cards[0].fill.title, "Garden shed")
            compare(shell.cards[0].fill.tie, "mid:devis@example.org")
            page.open("garden")
            page.editOpen()
            compare(shell.cards.length, 2)
            compare(shell.cards[1].itemId, "garden")
            verify(shell.cards[1].making !== true)
            compare(page.openId, "garden", "the page as it was")
        }

        // Closed and archived projects leave the default view, one choice away each; the
        // search finds every project, whatever its state and the areas ticked.
        function test_closed_and_archived_are_one_choice_away_and_searched() {
            mock.ticked = "work+admin+household+leisure"
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            compare(listed(page), ["Studio Lumen site", "Community garden", "Tax return"], "the current ones")
            const states = named(page, "filter:state").parent
            states.picked(["closed"])
            compare(listed(page), ["Moving house"])
            compare(mock.displays.projects.states, ["closed"], "kept on this device")
            states.picked(["archived"])
            compare(listed(page), ["Old thesis"])
            compare(rowOf(page, "Old thesis").current, false, "dimmed, its state said")
            states.picked(["current", "closed"])
            compare(listed(page), ["Studio Lumen site", "Community garden", "Tax return", "Moving house"], "several states together")
            states.picked(["current"])
            const search = named(page, "viewSearch")
            search.text = "THESIS"
            search.textEdited()
            compare(listed(page), [], "the search looks among the states shown")
            const everywhere = named(page, "projectsSearchAll")
            verify(everywhere.visible, "one flat line to look in every state")
            everywhere.clicked()
            compare(listed(page), ["Old thesis"], "found in every state")
            search.text = "nothing like it"
            search.textEdited()
            compare(named(page, "projectsNoneTicked").text, "projects-none-found")
        }

        // On a computer: the row's ⋮ opens its menu; Close… asks once, says its routes stop and
        // how many tasks are open; leaving them is the default, completing or moving them a choice.
        function test_the_row_menu_closes_with_each_choice_for_open_tasks() {
            shell.compact = false
            mock.ticked = "work+admin+household+leisure"
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            const row = rowOf(page, "Community garden")
            verify(row !== null)
            const dots = all(row, i => i.objectName === "projectRowMenu")[0]
            verify(dots !== null && dots.visible, "a ⋮ on the row")
            mouseClick(dots)
            const close = named(page, "projectMenuClose")
            tryVerify(() => close !== null && close.visible, 2000, "Close… in the menu")
            verify(!named(page, "projectMenuReopen").visible, "nothing to reopen")
            close.triggered()
            const ask = named(page, "projectCloseAsk")
            tryVerify(() => ask !== null && ask.visible, 2000, "the calm question")
            compare(named(page, "projectCloseRoutes").text, "project-close-routes", "its routes stop: said")
            compare(named(page, "projectCloseTasks").text, "project-close-tasks", "how many, said")
            verify(named(page, "projectCloseTasks_leave").checked, "left as they are unless chosen")
            mouseClick(named(page, "projectCloseConfirm"))
            compare(mock.stateCalls, [["garden", "closed", "leave"]], "left as they are by default")
            compare(listed(page), ["Studio Lumen site", "Tax return"], "out of the current list")
            for (const choice of ["complete", "move"]) {
                mock.states = { move: "closed", thesis: "archived" }
                mock.stateCalls = []
                page.reload()
                mouseClick(all(rowOf(page, "Community garden"), i => i.objectName === "projectRowMenu")[0])
                closeWith(page, "projectMenuClose", choice)
                compare(mock.stateCalls, [["garden", "closed", choice]], choice)
            }
        }

        // On a phone: a long press opens the same menu; Archive… a closed project, then Reopen.
        function test_a_long_press_opens_the_menu_on_a_phone() {
            mock.ticked = "work+admin+household+leisure"
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            named(page, "filter:state").parent.picked(["closed"])
            const row = rowOf(page, "Moving house")
            row.pressAndHold()
            const reopen = named(page, "projectMenuReopen")
            tryVerify(() => reopen !== null && reopen.visible, 2000, "Reopen for a closed one")
            verify(!named(page, "projectMenuClose").visible, "closed already")
            closeWith(page, "projectMenuArchive", "")
            compare(mock.stateCalls, [["move", "archived", "leave"]])
            compare(listed(page), [], "archived: out of Closed too")
            named(page, "filter:state").parent.picked(["archived"])
            rowOf(page, "Moving house").pressAndHold()
            const again = named(page, "projectMenuReopen")
            tryVerify(() => again !== null && again.visible, 2000)
            again.triggered()
            compare(mock.stateCalls[1], ["move", "open", ""], "reopened at once, Undo in the status line")
        }

        // Where things stand (B48), at the top of a project's page, on a phone and on a
        // computer: what should be true when it is done, the one next step, one thing it
        // waits for, the next date, its main note or file first, its other files one fold
        // away; each opens where Sioul shows it, a file by the system.
        function test_where_things_stand_at_the_top_on_a_phone_and_a_computer() {
            const named_ = (title, kind, uri, key, detail) => ({ title: title, kind: kind, uri: uri, key: key, detail: detail || "", date: "", when: 0 })
            mock.standings = {
                garden: {
                    outcome: "The garden is planted.",
                    next: named_("Buy seeds", "task", "sioul:task/seeds", "/lists/seeds.ics"),
                    blocker: named_("Put up the fence", "task", "sioul:task/fence", "/lists/fence.ics", "Waits for “Get the permit”."),
                    waiting: false, waiting_for: "", look_again: "", look_now: false,
                    next_date: { title: "Planting day", kind: "event", uri: "sioul:event/plant", key: "/cal/plant.ics", detail: "", date: "Saturday 10 April", when: 1 },
                    record: named_("Garden plan", "note", "sioul:note/Garden/plan.md", "/notes/Garden/plan.md"),
                    others: [named_("Garden", "folder", "", "/notes/Garden"), named_("inventory.pdf", "missing", "", "/notes/inventory.pdf", "project-record-missing")]
                }
            }
            for (const compact of [true, false]) {
                shell.compact = compact
                root.width = compact ? 412 : 1000
                shell.opened = []
                const page = createTemporaryObject(pageComponent, root)
                waitForRendering(page)
                page.open("garden")
                const block = named(page, "projectStanding")
                verify(block !== null && block.visible, "where things stand, shown")
                tryVerify(() => block.width > 0 && block.width <= page.width, 2000, "within the page's width")
                tryVerify(() => block.y < named(page, "projectMailFold").y, 2000, "above the rest of the page")
                verify(all(named(page, "projectOutcome"), i => i.text === "The garden is planted.").length === 1, "the outcome")
                const next = named(page, "projectNextStep")
                verify(next.visible && !named(page, "projectNextNone").visible)
                mouseClick(next)
                compare(shell.opened, ["task sioul:task/seeds"], "the next step opens its card")
                compare(named(page, "projectBlockerText").text, "Put up the fence  ·  Waits for “Get the permit”.")
                verify(named(page, "projectNextDate").visible)
                const record = named(page, "projectRecord")
                verify(record.visible && record.enabled && record.text === "Garden plan", "its main note, first")
                verify(!named(page, "projectRecordSaid").visible)
                mouseClick(record)
                compare(shell.opened[1], "note sioul:note/Garden/plan.md")
                compare(all(page, i => i.objectName === "projectOther").length, 0, "its other files folded")
                mouseClick(named(page, "projectOthersFold"))
                const others = all(page, i => i.objectName === "projectOther")
                compare(others.length, 2)
                mouseClick(others[0])
                verify(shell.opened[2].startsWith("file ") && shell.opened[2].endsWith("/notes/Garden/"), "a folder, by the system: " + shell.opened[2])
                verify(!others[1].enabled, "a file not found here opens nothing")
                page.othersShown = false
            }
        }

        // Nothing said and no step free: said calmly, no record, its form names one; a closed
        // project keeps its outcome and its record alone; a row says it waits or it is time
        // to look at it again.
        function test_where_things_stand_with_little_said() {
            mock.ticked = "work+admin+household+leisure"
            mock.standings = {
                taxes: { outcome: "", next: null, blocker: { title: "The tax office's answer", detail: "project-look-now", kind: "", uri: "", key: "", date: "", when: 0 }, waiting: true, waiting_for: "The tax office's answer", look_again: "2099-01-05", look_now: true, next_date: null, record: null, others: [] },
                move: { outcome: "Moved in.", next: null, blocker: null, waiting: false, waiting_for: "", look_again: "", look_now: false, next_date: null, record: null, others: [] }
            }
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            verify(all(rowOf(page, "Tax return"), i => typeof i.text === "string" && i.text.indexOf("project-row-look-now") >= 0).length === 1, "its row: time to look again")
            verify(all(rowOf(page, "Community garden"), i => typeof i.text === "string" && i.text.indexOf("project-status-waiting") >= 0).length === 1, "its row: waiting")
            page.open("taxes")
            verify(!named(page, "projectOutcome").visible, "no outcome said: nothing shown")
            compare(named(page, "projectNextNone").text, "project-next-none", "open steps, none can start")
            compare(named(page, "projectBlockerText").text, "The tax office's answer  ·  project-look-now")
            // No main note: no heading and no sentence saying so (a page shows what a thing has).
            verify(!named(page, "projectRecord").visible && !named(page, "projectRecordBlock").visible)
            verify(!named(page, "projectRecordSaid").visible)
            // No step at all: no « next step » saying there is none.
            mock.shownExtra = Object.assign({}, mock.shownExtra, { open_tasks: 0 })
            page.open("move")
            page.open("taxes")
            verify(!named(page, "projectNext").visible, "no step: nothing said")
            mock.shownExtra = Object.assign({}, mock.shownExtra, { open_tasks: 2 })
            verify(!named(page, "projectOthersFold").visible)
            page.open("move")
            verify(named(page, "projectOutcome").visible, "closed: its outcome stays")
            verify(!named(page, "projectNext").visible && !named(page, "projectBlocker").visible && !named(page, "projectNextDate").visible, "closed: no next step, nothing waited for")
        }

        // An archived project shows as it was, read-only: no Edit, no Add…, no time; Reopen.
        // Open to AI agents or kept, in words that lead to the switch's one place, Settings ▸ AI
        // agents (the owner's plan of 14 December 2026): the projects' rows, or the tab itself for
        // one put away, which is not among them.
        function test_a_project_says_whether_agents_reach_it() {
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            page.open("lumen")
            const agents = named(page, "projectAgents")
            tryVerify(() => agents !== null && agents.visible, 2000, "said on its page")
            compare(agents.text, "project-ai-state-kept")
            verify(agents.checked === undefined, "words that lead, not a switch")
            agents.activated()
            compare(mock.opened, ["settings:project"])
            page.open("thesis")
            named(page, "projectAgents").activated()
            compare(mock.opened, ["settings:project", "settings:ai"])
        }

        // Its letters, papers, drafts and contracts in one flat list, and its supplies with how many
        // are left (B18, TODO 33): each opens its thing; neither heading without any; a letter tied
        // to it elsewhere reads the page again.
        function test_a_project_s_papers_and_supplies() {
            const row = (kind, title, detail, date) => ({ title: title, detail: detail, date: date, when: 0, kind: kind, uri: "sioul:" + kind + "/x", key: "x", about: "" })
            mock.shownExtra = { papers: [row("contract", "Power", "Contract", "5 January"), row("letter", "Town hall", "Letter", ""), row("draft", "Hello", "Draft", ""), row("paper", "Permit", "Paper", "")], supplies: [row("supply", "Stamps", "3 left", "")] }
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            page.open("lumen")
            tryVerify(() => all(page, i => i.objectName === "projectPaper").length === 4, 2000, "a letter, a paper, a draft and a contract each show")
            verify(named(page, "projectPapersHead").visible && named(page, "projectSuppliesHead").visible)
            const papers = all(page, i => i.objectName === "projectPaper")
            papers[1].clicked()
            named(page, "projectSupply").clicked()
            compare(shell.opened, ["letter sioul:letter/x", "supply x"])
            const reads = mock.reads
            mock.lettersChanged()
            verify(mock.reads > reads, "read again")
            mock.shownExtra = ({})
            page.open("garden")
            tryVerify(() => !named(page, "projectPapersHead").visible && !named(page, "projectSuppliesHead").visible, 2000, "nothing tied, no heading")
        }

        // Invoices switched off (Settings ▸ Features): a client's project offers no invoice to
        // make and lists none; on again, both come back (implementer 14's left-over, `hidden.parts`).
        function test_invoices_off_hide_the_project_s_invoices() {
            mock.shownExtra = { for_client: true, client: "Example", unbilled: "2 h", invoices: [{ number: "F-1", date: "2099-01-02", total: "100 €", note: "" }] }
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            page.open("lumen")
            tryVerify(() => named(page, "projectMakeInvoice") !== null && named(page, "projectMakeInvoice").visible, 2000, "on: Make the invoice")
            verify(named(page, "projectInvoicesHead").visible, "on: its invoices")
            mock.features = JSON.stringify({ hidden: { places: [], kinds: [], views: [], sections: [], parts: ["clients", "invoices"] } })
            verify(!page.invoicesShown && !page.clientsShown)
            verify(!named(page, "projectMakeInvoice").visible && !named(page, "projectInvoicesHead").visible, "off: neither")
            mock.features = "{ not json"
            verify(page.invoicesShown, "fails open")
            mock.features = ""
            mock.shownExtra = ({})
        }

        // A client's project says its rate as its side card does, in its client's currency
        // (Rust's `rate_words`), never in euros worked out here (review 58 R58-11); no rate, none said.
        // An invoice's « Payée » is made by the forms' thread (`datedAct("invoice-paid")`): the
        // answer comes later; the box toggled again while it is asked makes nothing more; its
        // problem is said; answered, the page is read again.
        function test_an_invoice_paid_waits_for_its_answer_once() {
            mock.datedActs = []
            mock.shownExtra = { for_client: true, client: "Example", unbilled: "2 h", invoices: [{ number: "F-1", date: "2099-01-02", total: "100 €", note: "", kind: "invoice", paid: false }] }
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            page.open("lumen")
            tryVerify(() => named(page, "projectInvoicePaid") !== null, 2000, "its box")
            const box = named(page, "projectInvoicePaid")
            box.checked = true
            box.toggled()
            box.toggled()
            compare(mock.datedActs.length, 1, "one while it is asked")
            compare(mock.datedActs[0].act, "invoice-paid")
            compare(JSON.stringify(mock.datedActs[0].args), JSON.stringify({ number: "F-1", paid: true }))
            const reads = mock.reads
            mock.thingWritten("another", JSON.stringify({ kind: "dated", act: "invoice-paid", key: "F-1", problem: "x" }))
            compare(page.problem, "", "another asker's answer")
            mock.thingWritten(mock.datedActs[0].token, JSON.stringify({ kind: "dated", act: "invoice-paid", key: "F-1", problem: "invoice-gone" }))
            compare(page.problem, "invoice-gone", "its problem said")
            verify(mock.reads > reads, "the page read again")
            mock.shownExtra = ({})
        }

        // Ticked, then clicked again before the answer (review 83 R83-3): the box waits while its
        // invoice is asked, so the second click changes nothing and sends nothing; once answered,
        // an untick is sent as such, never lost.
        function test_an_invoice_s_box_waits_while_it_is_asked() {
            mock.datedActs = []
            mock.shownExtra = { for_client: true, client: "Example", unbilled: "2 h", invoices: [{ number: "F-1", date: "2099-01-02", total: "100 €", note: "", kind: "invoice", paid: false }] }
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            page.open("lumen")
            tryVerify(() => named(page, "projectInvoicePaid") !== null && named(page, "projectInvoicePaid").visible, 2000, "its box")
            let box = named(page, "projectInvoicePaid")
            verify(box.enabled, "open before anything is asked")
            box.toggle()
            box.toggled()
            compare(mock.datedActs.length, 1, "the tick asked")
            compare(JSON.stringify(mock.datedActs[0].args), JSON.stringify({ number: "F-1", paid: true }))
            verify(!box.enabled, "it waits while asked: no untick can be made and lost")
            verify(box.checked, "the tick shown, as asked")
            mock.shownExtra = { for_client: true, client: "Example", unbilled: "2 h", invoices: [{ number: "F-1", date: "2099-01-02", total: "100 €", note: "", kind: "invoice", paid: true }] }
            mock.thingWritten(mock.datedActs[0].token, JSON.stringify({ kind: "dated", act: "invoice-paid", key: "F-1", problem: "" }))
            tryVerify(() => named(page, "projectInvoicePaid") !== null && named(page, "projectInvoicePaid").enabled, 2000, "open again once answered")
            box = named(page, "projectInvoicePaid")
            verify(box.checked, "paid, as read again")
            box.toggle()
            box.toggled()
            compare(mock.datedActs.length, 2, "the untick asked")
            compare(JSON.stringify(mock.datedActs[1].args), JSON.stringify({ number: "F-1", paid: false }))
            mock.shownExtra = ({})
        }

        function test_the_rate_is_said_in_its_client_s_currency() {
            mock.shownExtra = { for_client: true, client: "ACME", rate: 60, rate_words: "60,00 CHF" }
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            page.open("lumen")
            const head = named(page, "projectHeadLine")
            tryVerify(() => head !== null && head.text.indexOf("project-rate: 60,00 CHF") >= 0, 2000, "the card's words: " + (head ? head.text : ""))
            verify(head.text.indexOf("money-positive") < 0, "never worked out in euros: " + head.text)
            mock.shownExtra = { for_client: true, client: "ACME", rate: 0, rate_words: "" }
            page.open("thesis")
            page.open("lumen")
            tryVerify(() => named(page, "projectHeadLine").text.indexOf("project-rate") < 0, 2000, "no rate: none said")
            mock.shownExtra = ({})
        }

        function test_an_archived_project_is_read_only_and_reopens() {
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            page.open("thesis")
            verify(page.archived, "its state read")
            verify(!named(page, "projectEdit").visible, "no Edit")
            verify(named(page, "projectStateNote").visible && named(page, "projectStateNote").text === "project-archived-note")
            verify(!named(page, "projectMailFold").visible, "its routes not edited")
            const reopen = named(page, "projectReopen")
            verify(reopen.visible)
            tryVerify(() => reopen.y > 0 && reopen.height > 0, 2000, "laid out")
            mouseClick(reopen)
            compare(mock.stateCalls, [["thesis", "open", ""]])
            page.open("lumen")
            verify(!page.archived && named(page, "projectEdit").visible && !named(page, "projectReopen").visible)
        }
    }

    // A project's mail card over its rules (ProjectMail.qml; design of 11 December 2026, part 10):
    // a stand-in that answers as `projectMail` and `setProjectMail` do.
    QtObject {
        id: mailMock

        signal rulesChanged

        property var calls: []
        property var card: ({ blocks: [], others: [], routes: 0, readOnly: false })
        property var answer: ({ id: "m1", error: "" })
        property string foldAnswer: ""

        function text(key) { return key }
        function textWith(key, name, value) { return key + ": " + value }
        function projectMail(project) {
            mailMock.calls.push({ what: "projectMail", project: project })
            return JSON.stringify(mailMock.card)
        }
        // Whether what is set is read back, as Sioul does.
        property bool keeps: false
        function setProjectMail(project, id, lists) {
            if (mailMock.keeps)
                mailMock.card = Object.assign({}, mailMock.card, { blocks: mailMock.card.blocks.map(b => b.id === id ? Object.assign({}, b, { lists: JSON.parse(lists) }) : b) })
            mailMock.calls.push({ what: "setProjectMail", project: project, id: id, lists: JSON.parse(lists) })
            return JSON.stringify(mailMock.answer)
        }
        function budgetMail(budget) {
            mailMock.calls.push({ what: "budgetMail", budget: budget })
            return JSON.stringify(mailMock.card)
        }
        function setBudgetMail(budget, id, lists, way) {
            mailMock.calls.push({ what: "setBudgetMail", budget: budget, id: id, lists: JSON.parse(lists), way: way })
            return JSON.stringify(mailMock.answer)
        }
        function setRuleOn(id, on) {
            mailMock.calls.push({ what: "setRuleOn", id: id, on: on })
        }
        function foldBudgetMail(budget) {
            mailMock.calls.push({ what: "foldBudgetMail", budget: budget })
            return mailMock.foldAnswer
        }
        function removeRule(id) {
            mailMock.calls.push({ what: "removeRule", id: id })
        }
        function reminderOpened(kind, uri, key) {
            mailMock.calls.push({ what: "reminderOpened", kind: kind })
        }
    }

    QtObject {
        id: mailShell

        property var asked: []
        function editRuleScoped(rule, scope) {
            mailShell.asked.push({ rule: rule, scope: scope })
        }
    }

    Component {
        id: mailComponent

        ProjectMail {
            width: root.width
            sioul: mailMock
            theme: testTheme
            window: mailShell
            project: "taxes"
        }
    }

    Component {
        id: budgetMailComponent

        ProjectMail {
            width: root.width
            sioul: mailMock
            theme: testTheme
            window: mailShell
            budget: "home"
        }
    }

    // The same card on a computer's width.
    Component {
        id: wideBudgetMailComponent

        ProjectMail {
            width: 900
            sioul: mailMock
            theme: testTheme
            window: mailShell
            budget: "home"
        }
    }

    TestCase {
        name: "ProjectMail"
        when: windowShown

        readonly property var tieRule: ({ id: "m1", on: true, when: { type: "message", event: "arrives", if: [{ field: "sender-domain", test: "is", value: ["impots.example"] }] }, then: { type: "message", action: "tie-to-project", with: { project: "taxes" } } })

        function init() {
            mailMock.calls = []
            mailMock.answer = { id: "m1", error: "" }
            mailShell.asked = []
            mailMock.card = {
                blocks: [{ id: "m1", on: true, lists: { "sender-domain": ["impots.example"], subject: ["tax notice"] }, sentence: "When a message arrives from anyone at impots.example: tie it to the project Taxes.", rule: tieRule, route: false },
                         { id: "route-r1", on: true, lists: { sender: ["notary@office.example"] }, sentence: "When a message arrives from notary@office.example: tie it to the project Taxes.", rule: Object.assign({}, tieRule, { id: "route-r1", origin: "project/taxes/route/r1" }), route: true }],
                others: [{ id: "weekday", on: true, sentence: "When a message arrives on a Monday: tie it to the project Taxes." }],
                routes: 1, readOnly: false }
        }

        function all(item, test, into) {
            const found = into || []
            if (!item)
                return found
            if (test(item))
                found.push(item)
            for (let i = 0; i < (item.children || []).length; ++i)
                all(item.children[i], test, found)
            return found
        }
        function named(item, name) {
            return all(item, i => i.objectName === name)[0] || null
        }
        function made() {
            const card = createTemporaryObject(mailComponent, root)
            verify(card !== null)
            waitForRendering(card)
            return card
        }
        // One typed, Enter, the next typed: the same field, the keyboard kept as the card is read again.
        function test_several_are_typed_one_after_the_other() {
            mailMock.card = Object.assign({}, mailMock.card, { blocks: [{ id: "m1", on: true, lists: { "sender-domain": ["a.example"] }, sentence: "", rule: tieRule, route: false }] })
            mailMock.keeps = true
            const card = made()
            const field = all(card, i => FormWalk.isField(i) && i.visible && i.enabled)[0]
            field.forceActiveFocus()
            for (const key of ["b", "c", Qt.Key_Return, "d"]) {
                keyClick(key)
                wait(10)
                verify(field.activeFocus, "the keyboard kept after " + key)
            }
            compare(field.text, "d", "the next one begun")
            verify(Object.values(mailMock.card.blocks[0].lists).some(list => list.indexOf("bc") >= 0), JSON.stringify(mailMock.card.blocks[0].lists))
            mailMock.keeps = false
        }

        function blockOf(id, word) {
            return { id: id, on: true, lists: { subject: [word] }, sentence: "", rule: Object.assign({}, tieRule, { id: id }), route: false }
        }
        function written() {
            return mailMock.calls.filter(c => c.what === "setProjectMail")
        }
        // A word typed in the second of three rules; `after`: the rules left by another device.
        function typed_in_the_second(after) {
            mailMock.card = Object.assign({}, mailMock.card, { blocks: [blockOf("a", "one"), blockOf("b", "two"), blockOf("c", "three")] })
            const card = made()
            const field = named(named(card, "projectMailBlock:1"), "projectMailField")
            field.forceActiveFocus()
            keyClick("x")
            keyClick("y")
            mailMock.card = Object.assign({}, mailMock.card, { blocks: after })
            mailMock.rulesChanged()
            wait(10)
            return card
        }
        // A rule above removed elsewhere: the word goes on in its own rule.
        function test_a_rule_removed_above_leaves_the_word_in_its_own() {
            typed_in_the_second([blockOf("b", "two"), blockOf("c", "three")])
            keyClick("z")
            keyClick(Qt.Key_Return)
            compare(written().map(c => c.id + " " + c.lists.subject.join()), ["b two,xyz"])
        }
        // Its own rule removed elsewhere: the word stays in sight, in a rule of its own.
        function test_a_word_of_a_removed_rule_goes_into_none_other() {
            const card = typed_in_the_second([blockOf("a", "one"), blockOf("c", "three")])
            verify(all(card, i => i.objectName === "projectMailField" && i.visible && i.text === "xy").length === 1, "the word in sight")
            keyClick(Qt.Key_Return)
            compare(written().map(c => c.id + " " + c.lists.subject.join()), [" xy"])
        }
        // A word refused stays in its field.
        function test_a_refused_word_stays() {
            const card = made()
            const field = named(named(card, "projectMailBlock:0"), "projectMailField")
            mailMock.answer = { id: "", error: "rules-face-out-of-shape" }
            field.forceActiveFocus()
            keyClick("x")
            keyClick(Qt.Key_Return)
            compare(field.text, "x")
        }
        // A new block's rule made at its first word: the same row goes on, the keyboard in it.
        function test_a_new_block_keeps_the_keyboard_once_its_rule_is_made() {
            mailMock.card = Object.assign({}, mailMock.card, { blocks: [blockOf("a", "one")] })
            const card = made()
            card.adding = true
            const field = named(named(card, "projectMailBlock:1"), "projectMailField")
            field.forceActiveFocus()
            keyClick("x")
            mailMock.answer = { id: "n", error: "" }
            mailMock.card = Object.assign({}, mailMock.card, { blocks: [blockOf("a", "one"), blockOf("n", "x")] })
            keyClick(Qt.Key_Return)
            wait(10)
            verify(field.activeFocus)
            keyClick("y")
            keyClick(Qt.Key_Return)
            compare(written().map(c => c.id), ["", "n"])
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            const card = made()
            named(card, "projectMailFold")
            compare(FormWalk.typingLost(this, 2, () => [card]), [])
        }

        // A budget's mail card (phase 10): the same blocks over its rules, read and written
        // through `budgetMail` and `setBudgetMail`; each block says its way; no task to make, no
        // line about replies; "These as rules" opens Mail's section.
        function test_a_budget_s_mail_card() {
            const plan = { id: "b1", on: true, when: { type: "message", event: "arrives", if: [{ field: "sender-domain", test: "is", value: ["phone.example"] }] }, then: { type: "movement", action: "plan", with: { budget: "home", direction: "credit", amount: { from: "amount" }, propose: true } } }
            mailMock.card = { blocks: [{ id: "b1", on: true, lists: { "sender-domain": ["phone.example"] }, sentence: "", rule: plan, route: false }], others: [{ id: "read:budget/mail-rule/2", on: true, sentence: "When a message arrives with refund in its text: propose money coming into the budget Home." }], routes: 0, readOnly: false }
            const card = createTemporaryObject(budgetMailComponent, root)
            verify(card !== null)
            waitForRendering(card)
            compare(mailMock.calls[0].what, "budgetMail")
            compare(mailMock.calls[0].budget, "home")
            compare(named(card, "projectMailWay").currentText, "budget-mail-in")
            verify(named(card, "projectMailReplies") === null && named(card, "projectMailAsRules").Accessible.description === "")
            verify(named(card, "projectMailOther:read:budget/mail-rule/2") !== null, "a mail rule not folded yet, read-only")
            const field = all(named(card, "projectMailBlock:0"), i => i.objectName === "projectMailField")[0]
            field.text = "bills.example"
            field.accepted()
            const written = mailMock.calls.filter(c => c.what === "setBudgetMail")
            compare(written.length, 1)
            compare(written[0].budget, "home")
            compare(written[0].id, "b1")
            compare(written[0].way, "", "a value typed keeps the way")
            named(card, "projectMailAsRules").clicked()
            compare(mailMock.calls.filter(c => c.what === "reminderOpened").map(c => c.kind), ["settings:rules.section:message"])
        }

        // A budget's block switches its way above the block, on a phone's width and a computer's:
        // the rule written at once with its lists as they are; choosing the way it has writes
        // nothing; a new block's way is chosen before its first value and goes with it, money out
        // when none is chosen; a project's card has no way.
        function test_a_budget_s_block_switches_its_way() {
            const plan = { id: "b1", on: true, when: { type: "message", event: "arrives", if: [{ field: "sender-domain", test: "is", value: ["phone.example"] }] }, then: { type: "movement", action: "plan", with: { budget: "home", direction: "debit", amount: { from: "amount" }, propose: true } } }
            for (const component of [budgetMailComponent, wideBudgetMailComponent]) {
                mailMock.calls = []
                mailMock.answer = { id: "b1", error: "" }
                mailMock.card = { blocks: [{ id: "b1", on: true, lists: { "sender-domain": ["phone.example"] }, sentence: "", rule: plan, route: false }], others: [], routes: 0, readOnly: false }
                const card = createTemporaryObject(component, root)
                verify(card !== null)
                waitForRendering(card)
                compare(card.narrow, component === budgetMailComponent, "a phone's width, then a computer's")
                const way = named(named(card, "projectMailBlock:0"), "projectMailWay")
                verify(way.visible && way.enabled)
                compare(way.currentText, "budget-mail-out")
                compare(way.Accessible.name, "budget-mail-way")
                verify(way.width > 0 && way.x >= 0 && way.x + way.width <= card.width, "within the card")
                way.activated(0)
                compare(mailMock.calls.filter(c => c.what === "setBudgetMail").length, 0, "the way it has: nothing written")
                way.activated(1)
                let written = mailMock.calls.filter(c => c.what === "setBudgetMail")
                compare(written.length, 1)
                compare([written[0].id, written[0].way], ["b1", "credit"])
                compare(JSON.stringify(written[0].lists), JSON.stringify({ "sender-domain": ["phone.example"] }), "its lists as they are")
                // A new block: money in chosen first, then its first value.
                mailMock.answer = { id: "b2", error: "" }
                // Actions, rounded buttons, never underlined links (the owner's rule of 22 December 2026).
                verify(named(card, "projectMailAdd") instanceof Button && named(card, "projectMailAsRules") instanceof Button, "its actions are buttons")
                named(card, "projectMailAdd").clicked()
                waitForRendering(card)
                const fresh = named(card, "projectMailBlock:1")
                verify(fresh !== null)
                const freshWay = named(fresh, "projectMailWay")
                compare(freshWay.currentText, "budget-mail-out", "money out unless chosen")
                freshWay.activated(1)
                compare(mailMock.calls.filter(c => c.what === "setBudgetMail").length, 1, "nothing written before a value")
                const field = all(fresh, i => i.objectName === "projectMailField")[0]
                field.text = "refunds.example"
                field.accepted()
                written = mailMock.calls.filter(c => c.what === "setBudgetMail")
                compare(written.length, 2)
                compare([written[1].id, written[1].way], ["", "credit"])
                compare(card.newWay, "debit", "the next new block starts as money out again")
            }
            // A project's card: no way.
            mailMock.calls = []
            const project = made()
            const projectWay = named(named(project, "projectMailBlock:0"), "projectMailWay")
            verify(projectWay === null || !projectWay.visible)
        }

        // A budget's mail rules kept in the budgets' file since their move into rules was undone:
        // said once under their sentences, "Make them rules" asks for them and reads the card again;
        // what went wrong is said; nothing of it when none is kept, nor on a project's card; on a
        // list of a newer format said, not offered. On a phone's width and a computer's.
        function test_a_budget_s_kept_mail_rules_become_rules_again() {
            for (const component of [budgetMailComponent, wideBudgetMailComponent]) {
                mailMock.calls = []
                mailMock.foldAnswer = ""
                mailMock.card = { blocks: [], others: [{ id: "read:budget/mail-rule/r-1", on: true, sentence: "When a message arrives from anyone at phone.example: propose a payment in the budget Home." }], routes: 0, readOnly: false, stays: 1 }
                const card = createTemporaryObject(component, root)
                verify(card !== null)
                waitForRendering(card)
                const said = named(card, "budgetMailStays")
                verify(said.visible)
                compare(said.text, "budget-mail-stays")
                verify(said.width <= card.width, "within the card")
                const make = named(card, "budgetMailMakeRules")
                verify(make.visible)
                make.activated()
                compare(mailMock.calls.filter(c => c.what === "foldBudgetMail").map(c => c.budget), ["home"])
                compare(mailMock.calls.filter(c => c.what === "budgetMail").length, 2, "read again")
                verify(!named(card, "projectMailRefused").visible)
                mailMock.foldAnswer = "The budgets' file cannot be written."
                make.activated()
                compare(named(card, "projectMailRefused").text, "The budgets' file cannot be written.")
                mailMock.card = { blocks: [], others: [], routes: 0, readOnly: false, stays: 0 }
                card.reload()
                verify(!named(card, "budgetMailStays").visible && !named(card, "budgetMailMakeRules").visible, "none kept")
                mailMock.card = { blocks: [], others: [], routes: 0, readOnly: true, stays: 1 }
                card.reload()
                verify(named(card, "budgetMailStays").visible && !named(card, "budgetMailMakeRules").visible, "a newer list: said, not offered")
            }
            mailMock.card = { blocks: [], others: [], routes: 0, readOnly: false, stays: 1 }
            const project = made()
            verify(!named(project, "budgetMailStays").visible && !named(project, "budgetMailMakeRules").visible, "a project's card has none")
        }

        function writes() {
            return mailMock.calls.filter(c => c.what === "setProjectMail")
        }

        // One block per rule, its lists as chips, the first two lists shown; a route's block too;
        // a rule the card cannot say listed as its sentence, with Edit in Rules; the foot.
        function test_blocks_chips_and_the_others() {
            const card = made()
            const first = named(card, "projectMailBlock:0")
            verify(first !== null && named(card, "projectMailBlock:1") !== null)
            compare(all(first, i => i.objectName === "projectMailChip").map(c => c.Accessible.name).join(","), "tax notice,impots.example", "the subject's words first, then the domain")
            verify(!named(first, "projectMailList:sender").visible, "the other lists folded while empty")
            verify(named(named(card, "projectMailBlock:1"), "projectMailList:sender").visible, "one filled: shown")
            const other = named(card, "projectMailOther:weekday")
            verify(other !== null)
            named(other, "projectMailEditInRules").activated()
            compare(mailMock.calls.filter(c => c.what === "reminderOpened").map(c => c.kind).join(","), "settings:rules.rule:weekday")
            // That the answers follow: the link's tooltip, no sentence of its own.
            verify(named(card, "projectMailReplies") === null)
            compare(named(card, "projectMailAsRules").Accessible.description, "project-mail-replies")
            named(card, "projectMailAsRules").clicked()
            compare(mailMock.calls.filter(c => c.what === "reminderOpened")[1].kind, "settings:rules.project:taxes")
        }

        // A chip typed and entered changes the rule, its id kept; × takes one off; a comma enters.
        function test_a_chip_changes_the_rule() {
            const card = made()
            const field = all(named(card, "projectMailBlock:0"), i => i.objectName === "projectMailField")[0]
            field.text = "property tax"
            field.accepted()
            compare(writes().length, 1)
            compare([writes()[0].project, writes()[0].id].join("|"), "taxes|m1", "the same rule")
            compare(writes()[0].lists.subject.join(","), "tax notice,property tax")
            compare(writes()[0].lists["sender-domain"].join(","), "impots.example", "the other lists as they were")
            all(named(card, "projectMailBlock:0"), i => i.objectName === "projectMailChipRemove")[0].clicked()
            compare(writes()[1].lists.subject.join(","), "", "taken off")
        }

        // "Another way mail comes here": a block with no rule yet, which makes its rule at its first
        // chip; an empty one writes nothing.
        function test_a_block_makes_its_rule_at_its_first_chip() {
            const card = made()
            named(card, "projectMailAdd").clicked()
            const block = named(card, "projectMailBlock:2")
            verify(block !== null)
            verify(!named(block, "projectMailSwitch").visible, "no rule yet: no switch")
            const field = all(block, i => i.objectName === "projectMailField")[1]
            field.text = "dgfip.example"
            field.accepted()
            compare(writes().length, 1)
            compare([writes()[0].id, writes()[0].lists["sender-domain"].join(",")].join("|"), "|dgfip.example")
            verify(!card.adding, "made: one of the rules now")
        }

        // A route not converted yet: its switch, Remove and a chip first convert it, by the same
        // write, then act on its rule.
        function test_a_route_s_block_is_converted_first() {
            const card = made()
            const block = named(card, "projectMailBlock:1")
            card.switchTo(card.blocks[1], false)
            compare(writes().map(w => w.id).join(","), "route-r1", "converted by its own lists")
            compare(mailMock.calls.filter(c => c.what === "setRuleOn").map(c => c.id + ":" + c.on).join(","), "route-r1:false")
            card.remove(card.blocks[0])
            compare(writes().length, 1, "a rule already: nothing to convert")
            compare(mailMock.calls.filter(c => c.what === "removeRule").map(c => c.id).join(","), "m1")
            verify(block !== null)
        }

        // The menu: More conditions… and Make a task… open the rules' editor with what it does fixed.
        function test_the_menu_opens_the_scoped_editor() {
            const card = made()
            card.moreConditions(card.blocks[0])
            compare(mailShell.asked.length, 1)
            compare([mailShell.asked[0].rule.id, mailShell.asked[0].scope.action.type, mailShell.asked[0].scope.action.action].join("|"), "m1|message|tie-to-project")
            card.makeTask(card.blocks[0])
            const task = mailShell.asked[1]
            compare([task.rule.id, task.rule.then.type, task.rule.then.action, task.rule.then.with.project].join("|"), "|task|make|taxes")
            compare(task.rule.when.if[0].value[0], "impots.example", "the block's own conditions")
        }

        // A refusal said in place; the card read again when the rules change anywhere.
        function test_a_refusal_is_said_and_changes_read_again() {
            const card = made()
            mailMock.answer = { id: "", error: "rules-face-out-of-shape" }
            card.add(card.blocks[0], "subject", "reminder")
            compare(named(card, "projectMailRefused").text, "rules-face-out-of-shape")
            const reads = mailMock.calls.filter(c => c.what === "projectMail").length
            mailMock.rulesChanged()
            compare(mailMock.calls.filter(c => c.what === "projectMail").length, reads + 1)
        }
    }
}
