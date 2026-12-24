// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The views' one head (ViewHead.qml), its filters (FilterDrop.qml), its sort
// (SortDrop.qml) and the selection without a mode (ListSelection.qml), on a
// stand-in for Sioul: the tabs' line with the actions at its right, the
// tools' line in the paradigm's order, each drop-down with its icon, its name
// at rest and its value once set, "Tout montrer" only then, the checkbox
// list staying open, the selection's bar and the memo's line at the tools'
// height, the fold to "Filtres" on a phone and in a narrow head.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml" as App

Item {
    id: root

    App.FilterIcons {
        id: filterIcons
    }

    width: 1400
    height: 800

    App.Theme {
        id: look
    }

    QtObject {
        id: mock

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textCounted(key, n) { return key + ":" + n }
        function textArgs(key, args) {
            const a = JSON.parse(args)
            return key === "view-filter-counted" ? a.name + " (" + a.n + ")" : key + ":" + Object.values(a).join(",")
        }
    }

    property var areas: ["work", "admin", "leisure"]
    property var states: ["todo"]
    property string sortBy: "project"
    property int shows: 0
    property int stops: 0

    Component {
        id: sortComponent

        App.SortDrop {
            sioul: mock
            theme: look
            options: [{ id: "date", text: "Par date" }, { id: "topic", text: "Par catégorie" }]
            chosen: "date"
        }
    }

    Component {
        id: headComponent

        App.ViewHead {
            id: head

            property alias stateFilter: stateFilter
            property alias areaFilter: areaFilter
            property alias sorter: sorter

            width: root.width
            sioul: mock
            theme: look
            filtersSet: (stateFilter.isSet ? 1 : 0) + (areaFilter.isSet ? 1 : 0)
            selectable: true
            onShowAll: {
                root.shows += 1
                root.areas = ["work", "admin", "leisure"]
                root.states = ["todo"]
            }
            onStopRecording: root.stops += 1
            tabs: App.Tabs {
                theme: look
                model: [{ id: "now", text: "Maintenant" }, { id: "list", text: "Liste" }]
                current: "list"
            }
            actions: Button {
                objectName: "stepByStep"
                text: "Pas à pas"
            }
            settings: ToolButton {
                objectName: "pageSettings"
                icon.name: "settings-configure"
                property int shown: 0
                function show(open) { shown += 1 }
            }
            sort: App.SortDrop {
                id: sorter

                sioul: mock
                theme: look
                options: [{ id: "project", text: "Par projet" }, { id: "created", text: "Par création" }]
                chosen: root.sortBy
                onPicked: id => root.sortBy = id
            }

            App.FilterDrop {
                id: stateFilter

                sioul: mock
                theme: look
                kind: "state"
                name: "État"
                alwaysValue: true
                options: [{ id: "todo", text: "À faire" }, { id: "done", text: "Faite" }]
                chosen: root.states
                usual: ["todo"]
                onPicked: ids => root.states = ids
            }
            App.FilterDrop {
                id: areaFilter

                sioul: mock
                theme: look
                kind: "areas"
                name: "Domaine"
                options: [{ id: "work", text: "Travail" }, { id: "admin", text: "Démarches" }, { id: "leisure", text: "Loisirs" }]
                chosen: root.areas
                usual: ["work", "admin", "leisure"]
                extras: [{ id: "hours", text: "Selon vos heures", checked: false }]
                onPicked: ids => root.areas = ids
            }
        }
    }

    function find(item, name) {
        if (item.objectName === name)
            return item
        for (let i = 0; i < item.children.length; ++i) {
            const found = root.find(item.children[i], name)
            if (found)
                return found
        }
        if (item.contentItem && item.contentItem !== item) {
            const inside = root.find(item.contentItem, name)
            if (inside)
                return inside
        }
        return null
    }

    TestCase {
        name: "ViewHead"
        when: windowShown

        function init() {
            root.width = 1400
            root.areas = ["work", "admin", "leisure"]
            root.states = ["todo"]
            root.sortBy = "project"
            root.shows = 0
            root.stops = 0
            look.compact = false
        }

        function make() {
            const head = createTemporaryObject(headComponent, root)
            waitForRendering(head)
            wait(50)
            return head
        }

        // The sort's box as wide as its widest order, measured without a binding loop (17
        // December 2026: a TextMetrics written inside the binding said "Binding loop detected
        // for property widest" again and again in the log).
        function test_the_sort_measures_its_widest_order_without_a_loop() {
            failOnWarning(/Binding loop/)
            const sort = createTemporaryObject(sortComponent, root)
            verify(sort !== null)
            const before = sort.widest
            verify(before > 0, "the widest order measured")
            sort.options = sort.options.concat([{ id: "long", text: "Par catégorie, la plus longue des façons de ranger" }])
            verify(sort.widest > before, "a longer order widens the box")
        }

        // A head whose theme is undone (taken down, a log of 24 December 2026, ViewHead.qml:584):
        // shown or hidden then, it measures nothing and says no error.
        function test_a_head_without_its_theme_measures_nothing() {
            // Its other bindings may say their own words as the theme goes; the measure says none.
            failOnWarning(/labelGap/)
            const head = make()
            const before = head.naturalWidth
            head.theme = null
            head.measure()
            head.visible = false
            head.visible = true
            compare(head.naturalWidth, before, "as it was")
        }

        function test_the_actions_sit_at_the_right_of_the_tabs() {
            const head = make()
            const tabsLine = find(head, "viewHeadTabsLine")
            verify(tabsLine.visible)
            const action = find(head, "stepByStep")
            const more = find(head, "viewMore")
            const settings = find(head, "pageSettings")
            verify(action && more && settings)
            const a = action.mapToItem(head, 0, 0), m = more.mapToItem(head, 0, 0), s = settings.mapToItem(head, 0, 0)
            verify(a.x < m.x && m.x < s.x, "one action in words, then ⋮, then ⚙ last")
            verify(s.y < find(head, "viewHeadToolsLine").y, "the actions are on the tabs' line")
            verify(s.x > head.width - 80, "⚙ at the right end: " + s.x + " of " + head.width + ", tabs " + find(head, "viewHeadTabsLine").width)
        }

        // A page with no tools' line (a door) has nothing to fold: its ⚙ stays in sight, not in ⋮.
        function test_a_door_keeps_its_settings_out_of_the_more_menu() {
            const head = createTemporaryObject(headComponent, root, { tools: false, selectable: false })
            waitForRendering(head)
            wait(20)
            verify(!head.folded, "nothing to fold")
            verify(findChild(head, "pageSettings").visible, "⚙ in sight")
            verify(!findChild(head, "viewMore").visible, "no ⋮: it has no line")
        }

        // At 412 points, tabs that fit take their whole width: none scrolls out of sight.
        function test_tabs_that_fit_a_phone_do_not_scroll() {
            const head = createTemporaryObject(headComponent, root, { width: 412 })
            const tabs = head.tabsCaught
            findChild(head, "stepByStep").visible = false
            tabs.model = [{ id: "now", text: "Maintenant" }, { id: "day", text: "Jour" }, { id: "list", text: "Liste" }]
            waitForRendering(head)
            wait(20)
            verify(tabs.implicitWidth > 412 / 2 && tabs.implicitWidth < 340, "three tabs that fit, wider than half the line: " + tabs.implicitWidth)
            verify(tabs.width >= tabs.implicitWidth - 0.5, "whole: " + tabs.width + " of " + tabs.implicitWidth)
        }

        function test_the_tools_come_in_the_paradigm_s_order() {
            const head = make()
            const search = find(head, "viewSearch")
            const state = find(head, "filter:state")
            const areas = find(head, "filter:areas")
            const sort = find(head, "sort")
            const xs = [search, state, areas, sort].map(item => item.mapToItem(head, 0, 0).x)
            for (let i = 1; i < xs.length; ++i)
                verify(xs[i - 1] < xs[i], "the order: search, État, Domaine, the sort")
            verify(!find(head, "viewShowAll").visible, "nothing set: no « Tout montrer »")
        }

        // One height for every object on the tools' line (a report of 17 December 2026: the
        // search and the drop-downs beside it were misaligned): the search, a FilterDrop, the
        // SortDrop and a button share the theme's `controlHeight` and one vertical centre.
        function test_the_tools_share_one_height_and_one_centre() {
            root.areas = ["work"]
            const head = make()
            const parts = ["viewSearch", "filter:state", "filter:areas", "sort", "viewShowAll"].map(name => find(head, name))
            for (const part of parts)
                verify(part !== null && part.visible, "every part shown")
            for (const part of parts) {
                fuzzyCompare(part.height, look.controlHeight, 1, part.objectName + "'s height")
                const centre = part.mapToItem(head, 0, part.height / 2).y
                const first = parts[0].mapToItem(head, 0, parts[0].height / 2).y
                fuzzyCompare(centre, first, 1, part.objectName + "'s centre")
            }
            verify(look.controlHeight >= 32, "never under 32: " + look.controlHeight)
        }

        function test_each_drop_down_has_its_icon_and_says_its_name_at_rest() {
            const head = make()
            compare(find(head, "filter:areas").iconName, filterIcons.of("areas"))
            compare(filterIcons.of("areas"), "sioul-areas")
            compare(filterIcons.of("category"), "tag")
            compare(find(head, "filter:state").iconName, "task-complete")
            compare(find(head, "sort").iconName, "view-sort")
            compare(head.areaFilter.said, "Domaine")
            verify(!find(head, "filter:areas").chosen, "at rest: not the selected look")
            compare(head.stateFilter.said, "À faire", "État says its value at rest")
            verify(!find(head, "filter:state").chosen)
            compare(head.sorter.said, "Par projet")
        }

        function test_a_set_filter_says_its_value_in_the_selected_look_and_show_all_puts_it_back() {
            const head = make()
            root.areas = ["work", "admin"]
            wait(20)
            compare(head.areaFilter.said, "Travail · Démarches")
            verify(find(head, "filter:areas").chosen)
            compare(head.filtersSet, 1)
            const showAll = find(head, "viewShowAll")
            verify(showAll.visible)
            mouseClick(showAll)
            compare(root.shows, 1)
            compare(head.areaFilter.said, "Domaine")
            verify(!find(head, "viewShowAll").visible)
        }

        // « Temps libre commun » (shared availability): a value with a colour draws its swatch at
        // the end of its line; pressing it asks for another colour, never ticks the box; a value
        // without one draws none.
        function test_a_value_s_colour_is_a_swatch_to_press() {
            const head = make()
            head.areaFilter.options = [{ id: "work", text: "Sam", colour: "#0072b2" }, { id: "admin", text: "Démarches" }]
            let pressed = ""
            head.areaFilter.swatchPicked.connect(id => pressed = id)
            const list = head.areaFilter.unfold()
            tryVerify(() => list.opened)
            const swatch = find(list.contentItem, "swatch:areas:work")
            verify(swatch && swatch.visible && Qt.colorEqual(swatch.color, "#0072b2"))
            verify(!find(list.contentItem, "swatch:areas:admin").visible, "no colour, no swatch")
            const before = root.areas
            verify(swatch.mapToItem(list.contentItem, 0, 0).x + swatch.width <= list.contentItem.width + 1, "within the list")
            // Its own press (the offscreen runner's synthetic click on a button inside this popup's
            // row did not arrive here; the phone's sheet tests a real tap: tst_agendafilter.qml).
            swatch.clicked()
            compare(pressed, "work")
            compare(root.areas, before, "the box is not ticked by its swatch")
            list.close()
        }

        function test_the_checkbox_list_holds_several_ticks_and_stays_open() {
            const head = make()
            const list = head.areaFilter.unfold()
            tryVerify(() => list.opened)
            const leisure = find(list.contentItem, "filter:areas:leisure")
            verify(leisure)
            mouseClick(leisure)
            compare(root.areas, ["work", "admin"])
            verify(list.opened, "the list stays open while ticking")
            const admin = find(list.contentItem, "filter:areas:admin")
            mouseClick(admin)
            compare(root.areas, ["work"])
            compare(head.areaFilter.said, "Travail")
            const all = find(list.contentItem, "filter:areas:all")
            verify(!all.checked)
            mouseClick(all)
            compare(root.areas, ["work", "admin", "leisure"], "« Tout » ticks every one")
            verify(find(list.contentItem, "filter:areas:hours"), "« Selon vos heures » is a line of Domaine")
            list.close()
        }

        function test_a_plain_list_takes_one_value_and_closes() {
            const head = make()
            const list = head.sorter.unfold()
            tryVerify(() => list.opened)
            mouseClick(find(list.contentItem, "sort:created"))
            compare(root.sortBy, "created")
            tryVerify(() => !list.opened)
            compare(head.sorter.said, "Par création")
        }

        function test_the_selection_bar_takes_the_tools_place_at_the_same_height() {
            const head = make()
            const line = find(head, "viewHeadToolsLine")
            const before = line.mapToItem(root, 0, 0).y
            const height = line.height
            head.selectionCount = 3
            head.selectionTotal = 8
            wait(20)
            verify(find(head, "viewSelectionBar").visible)
            verify(!find(head, "viewHeadTools").visible)
            compare(line.mapToItem(root, 0, 0).y, before, "the list does not move")
            compare(line.height, height)
            compare(find(head, "viewSelected").text, "ui-selected:3")
            verify(find(head, "viewSelectAll").visible)
            head.selectionCount = 0
            wait(20)
            verify(find(head, "viewHeadTools").visible)
        }

        function test_the_memo_takes_the_tools_place_and_enter_stops_it() {
            const head = make()
            const line = find(head, "viewHeadToolsLine")
            const before = line.mapToItem(root, 0, 0).y
            head.recording = true
            head.recordingSeconds = 12
            wait(20)
            verify(find(head, "viewRecording").visible)
            compare(line.mapToItem(root, 0, 0).y, before)
            const stop = find(head, "viewStopRecording")
            compare(stop.text, "note-memo-stop:0:12")
            stop.forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(root.stops, 1)
        }

        function test_select_lives_in_the_more_menu() {
            const head = make()
            const menu = head.openMore(find(head, "viewMore"))
            tryVerify(() => menu.opened)
            let found = false
            for (let i = 0; i < menu.count; ++i)
                if (menu.itemAt(i).objectName === "viewMoreSelect" && menu.itemAt(i).visible)
                    found = true
            verify(found, "« Sélectionner » in ⋮")
            menu.close()
        }

        function test_a_phone_folds_the_tools_into_one_sheet() {
            look.compact = true
            root.width = 412
            const head = make()
            verify(head.folded)
            const filters = find(head, "viewFilters")
            verify(filters.visible)
            compare(filters.icon.name, "view-filter")
            verify(find(head, "viewNew").visible, "« + » on the phone's line")
            verify(find(head, "viewMore").visible)
            verify(!find(head, "viewSettingsSlot").visible, "⚙ goes into ⋮")
            const sheet = head.openSheet()
            tryVerify(() => sheet.opened)
            verify(find(sheet.contentItem, "filter:areas"), "every filter is in the sheet")
            verify(find(sheet.contentItem, "sort"), "and the sort")
            sheet.close()
            const menu = head.openMore(find(head, "viewMore"))
            tryVerify(() => menu.opened)
            let settings = null
            for (let i = 0; i < menu.count; ++i)
                if (menu.itemAt(i).objectName === "viewMoreSettings")
                    settings = menu.itemAt(i)
            verify(settings && settings.visible, "« Réglages de cette page » in ⋮")
            menu.close()
        }

        // Joinable (Temps, the Agenda's grids): the tabs and the tools on one line when both
        // fit, the actions' group at its end, the tabs first; two lines when they do not;
        // never joined on a phone.
        function test_the_lines_join_when_both_fit() {
            const head = make()
            verify(!head.joined, "not joinable: two lines")
            head.joinable = true
            tryVerify(() => head.joined, 2000)
            verify(!find(head, "viewHeadTabsLine").visible, "one line")
            const tabs = head.tabsCaught
            const search = find(head, "viewSearch")
            const settings = find(head, "pageSettings")
            tryVerify(() => tabs.visible && tabs.width > 100 && tabs.mapToItem(head, 0, 0).x + tabs.width <= search.mapToItem(head, 0, 0).x, 2000, "the tabs first, whole")
            compare(tabs.mapToItem(head, 0, 0).y, find(head, "viewHeadToolsLine").y, "on the tools' line")
            verify(settings.mapToItem(head, 0, 0).x > head.width - 80, "⚙ at its right end")
            root.width = 800
            tryVerify(() => !head.joined, 2000, "no room: two lines again")
            verify(find(head, "viewHeadTabsLine").visible && tabs.parent !== find(head, "viewJoinedTabs"))
            root.width = 1400
            tryVerify(() => head.joined, 2000)
            look.compact = true
            tryVerify(() => !head.joined, 2000, "never on a phone")
        }

        function test_a_narrow_head_folds_as_a_phone_does() {
            root.width = 500
            const head = make()
            tryVerify(() => head.folded, 2000, "natural " + head.naturalWidth + " in " + head.toolsLine.width)
            verify(find(head, "viewFilters").visible)
            root.width = 1400
            tryVerify(() => !head.folded)
        }
    }

    TestCase {
        name: "ListSelection"

        App.ListSelection {
            id: selection
        }

        function init() {
            selection.order = ["a", "b", "c", "d", "e"]
            selection.clear()
        }

        function test_ctrl_shift_ctrl_a_and_escape() {
            verify(!selection.click("b", Qt.NoModifier), "a plain click opens the row")
            verify(selection.click("b", Qt.ControlModifier))
            compare(selection.ids, ["b"])
            verify(selection.click("d", Qt.ShiftModifier))
            compare(selection.ids.slice().sort(), ["b", "c", "d"])
            verify(selection.click("c", Qt.ControlModifier))
            compare(selection.ids.slice().sort(), ["b", "d"])
            verify(selection.key({ key: Qt.Key_A, modifiers: Qt.ControlModifier }))
            compare(selection.count, 5)
            verify(selection.key({ key: Qt.Key_Escape, modifiers: Qt.NoModifier }))
            verify(!selection.active)
            verify(!selection.key({ key: Qt.Key_A, modifiers: Qt.NoModifier }), "a letter alone does nothing")
        }

        function test_a_long_press_starts_it_then_a_press_adds() {
            selection.longPress("c")
            compare(selection.ids, ["c"])
            verify(selection.click("a", Qt.NoModifier, true))
            compare(selection.ids, ["c", "a"])
            selection.order = ["a", "b"]
            compare(selection.ids, ["a"], "rows no longer shown leave it")
        }
    }
}
