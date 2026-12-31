// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The agenda filter (AgendaFilter.qml, several agendas) on a stand-in for
// Sioul: its list grouped by whose the agendas are, a box per agenda and one
// per group, each group folded or open; what a box asks of the backend; "As
// the hours say" only while your word holds; on a phone, a sheet from the
// bottom within the screen's width. Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 860

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string status: ""
        property var turned: []
        property int hours: 0

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textArgs(key, args) { return key }
        function turnAgendas(ids, on) {
            mock.turned = mock.turned.concat([{ ids: JSON.parse(ids), on: on }])
            return ""
        }
        // From a full list of tasks: the hours aside (`turn_agendas_by_hand`).
        property var byHand: []
        function turnAgendasByHand(ids, on) {
            mock.byHand = mock.byHand.concat([{ ids: JSON.parse(ids), on: on }])
            return ""
        }
        function agendasAsHours() {
            mock.hours++
            return ""
        }
        // Sets (part 4): the set chosen, kept or forgotten, last.
        property string used: ""
        property var kept: null
        function useAgendaSet(name) {
            mock.used = name
            return ""
        }
        function keepAgendaSet(name, agendas, times) {
            mock.kept = { name: name, agendas: JSON.parse(agendas), times: JSON.parse(times) }
            return ""
        }
        // Who does what (part 4): the week asked, last.
        property var week: null
        function whoDoesWhat(from, child, mine) {
            mock.week = { from: from, child: child, mine: mine }
            return JSON.stringify({ from: "2026-11-02", previous: "2026-10-26", next: "2026-11-09", week: "holder-week-of", children: [{ id: "a/lea", name: "Léa" }], days: [{ label: "Tue 3 Nov", items: [{ kind: "event", key: "/c/lea/dentist.ics", start: 1, title: "Dentist", time: "10:00", child: "Léa", who: "Sam", yours: false, nobody: false }] }] })
        }
    }

    // Yours (home shown, work left out by the hours) and Léa's (school shown).
    readonly property var shown: ({
        chosen: false,
        until: "",
        groups: [
            { key: "yours:", title: "agendas-group-yours", agendas: [{ id: "a/home", name: "Home", colour: "#4c6b5c", on: true, usual: true }, { id: "a/work", name: "Work", on: false, usual: false }] },
            { key: "child:léa", title: "Léa", agendas: [{ id: "a/lea", name: "Léa's school", on: true, usual: true }] }
        ]
    })

    Component {
        id: filterComponent

        AgendaFilter {
            sioul: mock
            theme: testTheme
        }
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

    TestCase {
        id: test

        name: "AgendaFilter"
        when: windowShown

        function init() {
            mock.turned = []
            mock.hours = 0
            mock.used = ""
            mock.kept = null
            mock.week = null
        }

        function make(shown, narrow) {
            const filter = test.createTemporaryObject(filterComponent, root, { shown: shown, narrow: narrow === true })
            test.waitForRendering(filter)
            return filter
        }

        // The groups by whose, their boxes as their agendas stand; a box asks the
        // backend to turn its agenda, a group's box its whole group: all on unless
        // all are on. "As the hours say" only while your word holds.
        function test_the_boxes_turn_agendas_and_their_groups() {
            const filter = make(root.shown, false)
            const list = filter.open()
            wait(50)
            const groups = root.all(list.contentItem, c => c.objectName === "agendaGroup" && c.visible)
            compare(groups.map(g => g.text).join(" | "), "agendas-group-yours | Léa")
            compare(groups[0].checkState, Qt.PartiallyChecked, "yours: some shown")
            compare(groups[1].checkState, Qt.Checked, "Léa's: all shown")
            const lines = root.all(list.contentItem, c => c.objectName === "agendaLine" && c.visible)
            compare(lines.map(l => l.text + (l.checked ? "+" : "-")).join(" | "), "Home+ | Work- | Léa's school+")
            mouseClick(lines[1])
            compare(JSON.stringify(mock.turned[0]), JSON.stringify({ ids: ["a/work"], on: true }), "one agenda turned on")
            mouseClick(groups[0])
            compare(JSON.stringify(mock.turned[1]), JSON.stringify({ ids: ["a/home", "a/work"], on: true }), "a group half shown: all on")
            mouseClick(groups[1])
            compare(JSON.stringify(mock.turned[2]), JSON.stringify({ ids: ["a/lea"], on: false }), "a group all shown: all off")
            const hours = root.all(list.contentItem, c => c.objectName === "agendasAsHours")[0]
            verify(hours.visible && hours.checked, "nothing chosen: the hours decide, its box ticked")
            verify(hours instanceof CheckBox, "a box to tick, never a button")
            // R5-2: while the hours decide there is nothing to untick: the box is greyed, a
            // press does nothing and it stays ticked (never a box that springs back).
            verify(!hours.enabled, "the hours decide: ticked and greyed")
            mouseClick(hours)
            compare(mock.hours, 0, "a press on the greyed box asks nothing")
            verify(hours.checked)
            // On its own line under the title: « Agendas » keeps its width on a phone.
            const title = root.all(list.contentItem, c => c.text === "agendas-filter")[0]
            verify(hours.mapToItem(list.contentItem, 0, 0).y >= title.mapToItem(list.contentItem, 0, 0).y + title.height, "under the title")
            filter.close()
            const chosen = make(Object.assign({}, root.shown, { chosen: true, until: "17:00" }), false)
            const again = chosen.open()
            wait(50)
            const button = root.all(again.contentItem, c => c.objectName === "agendasAsHours")[0]
            verify(button.visible && !button.checked && button.enabled, "your word holds: the hours offered back, unticked and live")
            mouseClick(button)
            compare(mock.hours, 1)
        }

        // A full list's filter (the task list, 8 November 2026): its boxes ask
        // for your word against "shown unless kept hidden", never the hours'.
        function test_a_full_lists_filter_turns_by_hand() {
            const filter = make(root.shown, false)
            filter.byHand = true
            const list = filter.open()
            wait(50)
            const lines = root.all(list.contentItem, c => c.objectName === "agendaLine" && c.visible)
            const before = mock.turned.length
            mouseClick(lines[0])
            compare(JSON.stringify(mock.byHand[mock.byHand.length - 1]), JSON.stringify({ ids: ["a/home"], on: false }), "turned by hand")
            compare(mock.turned.length, before, "never the hours' way")
            filter.close()
        }

        // A group folds to its line, its box kept.
        function test_a_group_folds() {
            const filter = make(root.shown, false)
            const list = filter.open()
            wait(50)
            const lines = () => root.all(list.contentItem, c => c.objectName === "agendaLine" && c.visible).length
            compare(lines(), 3)
            filter.fold("yours:")
            wait(30)
            compare(lines(), 1, "yours folded, Léa's open")
            compare(root.all(list.contentItem, c => c.objectName === "agendaGroup" && c.visible).length, 2, "both groups' boxes stay")
        }

        // On a phone: the button its icon alone, the list a sheet from the bottom,
        // within the screen's 412 points.
        function test_on_a_phone_a_sheet_within_the_screen() {
            const filter = make(root.shown, true)
            compare(filter.display, AbstractButton.IconOnly)
            const list = filter.open()
            wait(80)
            verify(list.x >= 0 && list.x + list.width <= root.width, "within the width: " + list.x + " + " + list.width)
            verify(list.y + list.height <= root.height && list.y > root.height / 4, "from the bottom: " + list.y + " + " + list.height)
            const lines = root.all(list.contentItem, c => c.objectName === "agendaLine" && c.visible)
            verify(lines.every(l => l.mapToItem(root, 0, 0).x + l.width <= root.width + 1), "nothing past the right edge")
        }

        // « Temps libre commun » on a phone (shared availability §6): a headed part of the sheet,
        // a box and a colour for each person; ticking says the people ticked, the swatch asks the
        // next colour; the button takes the selected look while someone's time is drawn; none, no part.
        function test_on_a_phone_free_together_is_a_part_of_the_sheet() {
            const filter = make(root.shown, true)
            filter.together = [{ id: "person:sam", name: "Sam", colour: "#0072b2", on: false, said: "" }, { id: "card:lou", name: "Lou", colour: "#e69f00", on: true, said: "non lu" }]
            verify(filter.narrowed, "Lou's time drawn: the button says so")
            const list = filter.open()
            wait(80)
            verify(root.all(list.contentItem, c => c.objectName === "agendaTogetherTitle")[0].visible)
            const sam = root.all(list.contentItem, c => c.objectName === "agendaTogether:person:sam")[0]
            const lou = root.all(list.contentItem, c => c.objectName === "agendaTogether:card:lou")[0]
            verify(!sam.checked && lou.checked && lou.text.indexOf("non lu") > 0)
            verify(sam.mapToItem(root, 0, 0).x + sam.width <= root.width + 1, "nothing past the right edge")
            let picked = null
            let swatch = ""
            filter.togetherPicked.connect(ids => picked = ids)
            filter.togetherSwatch.connect(id => swatch = id)
            mouseClick(sam, 10, sam.height / 2)
            compare(picked, ["person:sam", "card:lou"])
            const samSwatch = root.all(list.contentItem, c => c.objectName === "agendaTogetherSwatch:person:sam")[0]
            verify(Qt.colorEqual(samSwatch.color, "#0072b2"))
            mouseClick(samSwatch, samSwatch.width / 2, samSwatch.height / 2)
            compare(swatch, "person:sam")
            filter.together = []
            verify(!root.all(list.contentItem, c => c.objectName === "agendaTogetherTitle")[0].visible, "nobody: no part")
        }

        // Shared availability step 5 at a phone's 412 × 891 points: with three people of long
        // names in « Temps libre commun », nothing past the screen's edge (the window's OVERFLOW
        // check), the sheet within the screen, and the head's button as tall as without them.
        function test_on_a_phone_free_together_overflows_nothing_and_keeps_the_head() {
            root.height = 891
            const filter = make(root.shown, true)
            const before = filter.height
            filter.together = [{ id: "person:sam", name: "Samuel-Alexandre de la Fontaine-Exemple", colour: "#0072b2", on: true, said: "lu il y a 3 jours" }, { id: "card:lou", name: "Lou", colour: "#e69f00", on: true, said: "non lu" }, { id: "card:kim", name: "Kim Exemple", colour: "#009e73", on: false, said: "" }]
            compare(filter.height, before, "the head's height unchanged")
            const list = filter.open()
            wait(80)
            verify(list.y >= 0 && list.y + list.height <= root.height + 1, "the sheet within the screen: " + list.y + " + " + list.height)
            const past = root.all(list.contentItem, c => c.visible && c.width > 0 && c.mapToItem(root, 0, 0).x + c.width > root.width + 1)
            compare(past.map(c => c.objectName || String(c)), [], "OVERFLOW: nothing past the right edge")
            filter.together = []
            root.height = 860
        }

        // Sets (part 4): each set a button, the one showing marked; a tap chooses it;
        // "Save this choice under a name…" names the agendas shown, with the times ticked; × forgets.
        // Beside a child's agenda alone, "Who does what" opens its week.
        function test_sets_and_who_does_what() {
            const sets = [{ name: "Tom and Léa", agendas: ["a/lea"], times: ["leisure"], by_time: true, showing: true }, { name: "My week", agendas: ["a/work"], times: [], by_time: false, showing: false }]
            const filter = make(Object.assign({}, root.shown, { sets: sets }), false)
            const list = filter.open()
            wait(50)
            const buttons = root.all(list.contentItem, c => c.objectName === "agendaSet" && c.visible)
            compare(buttons.map(b => b.text + (b.checked ? "*" : "")).join(" | "), "Tom and Léa · agendas-set-now* | My week")
            verify(buttons.every(b => b instanceof RadioButton), "one set at a time: radio buttons")
            mouseClick(buttons[1])
            compare(mock.used, "My week")
            const keep = root.all(list.contentItem, c => c.objectName === "agendasKeepSet")[0]
            mouseClick(keep)
            wait(30)
            const name = root.all(list.contentItem, c => c.objectName === "agendasSetName")[0]
            verify(name.visible)
            name.text = "Evenings"
            name.accepted()
            compare(JSON.stringify(mock.kept), JSON.stringify({ name: "Evenings", agendas: ["a/home", "a/lea"], times: [] }), "the agendas shown, no time ticked")
            mouseClick(keep)
            wait(30)
            const boxes = root.all(list.contentItem, c => c instanceof CheckBox && String(c.text).startsWith("area-"))
            compare(boxes.map(c => c.text.slice(5)).join(" "), testTheme.areaIds.join(" "), "a set's times: every area, and no other")
            boxes.forEach(c => c.checked = c.text === "area-household")
            name.text = "Chores"
            name.accepted()
            compare(mock.kept.times, ["household"])
            const who = root.all(list.contentItem, c => c.objectName === "agendaWhoDoesWhat" && c.visible)
            compare(who.length, 1, "beside Léa's agenda alone")
            mouseClick(who[0])
            wait(80)
            compare(JSON.stringify(mock.week), JSON.stringify({ from: "", child: "a/lea", mine: false }))
        }

        // Saving a set says what it does before it is pressed (the person's word of 15 December
        // 2026: « Garder ces agendas comme un ensemble » was not clear): its label names the
        // result, and a hint says where to find it again, while no set is saved; the sets saved
        // stand above it, at the top of the list.
        function test_saving_a_set_says_what_it_does() {
            const filter = make(root.shown, false)
            const list = filter.open()
            wait(50)
            const keep = root.all(list.contentItem, c => c.objectName === "agendasKeepSet")[0]
            compare(keep.text, "agendas-set-save")
            const hint = root.all(list.contentItem, c => c.objectName === "agendasKeepSetHint")[0]
            verify(hint.visible, "the hint while no set is saved")
            compare(hint.text, "agendas-set-hint")
            filter.close()
            const saved = make(Object.assign({}, root.shown, { sets: [{ name: "Work", agendas: ["a/work"], times: [], by_time: false, showing: false }] }), false)
            const again = saved.open()
            wait(50)
            verify(!root.all(again.contentItem, c => c.objectName === "agendasKeepSetHint")[0].visible, "a set saved: the button alone, the set above it")
            const first = root.all(again.contentItem, c => c.objectName === "agendaSet" && c.visible)[0]
            const button = root.all(again.contentItem, c => c.objectName === "agendasKeepSet")[0]
            verify(first.mapToItem(again.contentItem, 0, 0).y < button.mapToItem(again.contentItem, 0, 0).y, "the sets at the top")
        }

        // 16r: « Agendas » (the Agenda's head, and the Tasks' day and week, which show the
        // Agenda's) is a filter: square, as every drop-down filter. Its shape is the theme's,
        // by its declared `chooses` (Theme.qml's `corners`); never set by hand. Its role stays
        // a button's (R5-1: screen readers keep its press action). The other buttons that
        // choose what the Agenda and the views' heads show say the same.
        function test_the_agendas_button_is_square_as_a_filter() {
            const filter = make(root.shown, false)
            // Unset (0 offscreen): a Controls button answers a push button to a screen reader.
            verify(filter.Accessible.role === Accessible.NoRole || filter.Accessible.role === Accessible.Button, "heard as a button")
            verify(testTheme.chooses(filter))
            compare(testTheme.corners(filter), 0, "square")
            compare(testTheme.corners(null), testTheme.radius, "an action stays rounded")
            verify(testTheme.radius > 0)
            const read = name => {
                const file = new XMLHttpRequest()
                file.open("GET", Qt.resolvedUrl("../../qml/" + name), false)
                file.send()
                return file.responseText
            }
            // Each filter button, by the line that names it, then its role among its own lines.
            const filters = [["AgendaPage.qml", 'objectName: "agendaShow"'], ["AgendaPage.qml", "id: showButtonNarrow"], ["AgendaPage.qml", 'objectName: "agendaListFilter"'],
                             ["ViewHead.qml", 'objectName: "viewFilters"'], ["PageHead.qml", "objectName: head.filtersName"], ["MoneyMailTab.qml", 'objectName: "moneyMailFilters"'],
                             ["SitesList.qml", "id: filterButton"], ["RulesTab.qml", 'objectName: "rulesSort:"'], ["RulePresets.qml", 'objectName: "rulePresetsSort:"']]
            for (const [name, line] of filters) {
                const text = read(name)
                const at = text.indexOf(line)
                verify(at >= 0, name + ": " + line)
                // Up to its press: its own lines, never the next button's.
                const block = text.slice(at, text.indexOf("onClicked", at))
                verify(block.indexOf("property bool chooses: true") >= 0, name + " " + line + ": a filter, square")
                verify(block.indexOf("Accessible.role") < 0, name + " " + line + ": its role stays a button's")
            }
            // No page sets a button's corners by hand: the styles ask the theme.
            for (const name of ["style/StyleButton.qml", "style/StyleToolButton.qml", "BareButton.qml", "DropDown.qml", "LineButton.qml", "RailButton.qml"])
                verify(read(name).indexOf(".corners(") >= 0, name + " asks the theme for its corners")
        }

        // No agenda at all: no button.
        function test_no_agenda_no_button() {
            const filter = make({ chosen: false, groups: [] }, false)
            verify(!filter.visible)
        }
    }
}
