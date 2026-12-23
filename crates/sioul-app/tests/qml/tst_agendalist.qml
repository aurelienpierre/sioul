// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Agenda's « Liste » (AgendaList.qml, 22 December 2026; « Chercher »
// before): the views' one head with the Agenda's tabs, ⋮ and ⚙; one line of
// Chercher, État, Domaine, Catégorie, Projet, Agendas, « Plus de critères… »
// and the order; what is chosen is the view's one display ("agenda"), shown at
// once and asked of Rust off the window's thread (`ask("agenda-list")`); the
// cancelled unticked as usual; a kept category nobody holds is cleared; the
// agenda filter's left-out line; a selection; on a phone the line folds; in
// French nothing is wider than a phone. Fiction only, the words read from
// fr/sioul.ftl. Run by tools/qml-test.sh; its pictures, set `pictures` below
// to a folder (a change of your own, not to commit).

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    // Where the pictures go; none when empty.
    readonly property string pictures: ""
    property bool compact: false

    // Sioul's window, with the theme's palette (SioulWindow.qml).
    ApplicationWindow {
        id: win

        width: 1384
        height: 640
        visible: true
        color: testTheme.background
        palette.window: testTheme.background
        palette.windowText: testTheme.text
        palette.base: testTheme.field
        palette.text: testTheme.text
        palette.button: testTheme.button
        palette.buttonText: testTheme.text
        palette.brightText: testTheme.accentText
        palette.dark: testTheme.accent
        palette.mid: testTheme.pressed
        palette.light: testTheme.hover
        palette.midlight: testTheme.line
        palette.highlight: testTheme.selection
        palette.highlightedText: testTheme.text
        palette.placeholderText: testTheme.muted
    }

    Theme {
        id: testTheme

        dark: true
        compact: root.compact
    }

    QtObject {
        id: shell

        property bool compact: root.compact
        property var opened: []
        function openCard(ref) { shell.opened.push(ref) }
        function showNewMenu(item) { shell.opened.push("new") }
    }

    QtObject {
        id: mock

        property var words: ({})
        property string status: ""
        property var calls: []
        property var display: ({})
        // As asked.rs keeps them: the last answer made for each question, given at once when asked
        // again while `stale` (made with whatever display was current then), the fresh one after.
        property var cache: ({})
        property bool stale: false
        // Agendas turned off by hand, by place.
        property var off: []
        signal answered(string key, string answer)
        signal agendaChanged
        signal viewDisplaysChanged

        readonly property var events: [
            { thing: "event", key: "/c/dav/home/controle.ics", uid: "controle", title: "Contrôle technique", place: "Garage du Centre", at: 4000000000, when: "coming", date: "mar. 15 déc., 16:00", projects: [], project_ids: [], categories: ["Voiture"], status: "confirmed", area: "admin", calendar: "dav/home" },
            { thing: "event", key: "/c/dav/home/yoga.ics", uid: "yoga", title: "Cours de yoga", place: "Salle des fêtes", at: 4000100000, when: "coming", date: "mer. 16 déc., 18:00", projects: [], project_ids: [], categories: ["Sport"], status: "tentative", area: "leisure", calendar: "dav/home" },
            { thing: "event", key: "/c/dav/work/chantier.ics", uid: "chantier", title: "Réunion de chantier", place: "12 rue des Tilleuls", at: 4000200000, when: "coming", date: "jeu. 17 déc., 10:30", projects: ["Atelier"], project_ids: ["atelier"], categories: [], status: "confirmed", area: "work", calendar: "dav/work" },
            { thing: "event", key: "/c/dav/home/rando.ics", uid: "rando", title: "Randonnée", place: "Départ du lavoir", at: 4000300000, when: "coming", date: "sam. 19 déc., 15:00", projects: [], project_ids: [], categories: ["Sport"], status: "cancelled", area: "leisure", calendar: "dav/home" },
            { thing: "event", key: "/c/dav/work/point.ics", uid: "point", title: "Point hebdomadaire", place: "Salle 2", at: 3999000000, when: "past", date: "lun. 14 déc., 09:30", projects: ["Atelier"], project_ids: ["atelier"], categories: [], status: "confirmed", area: "work", calendar: "dav/work" }
        ]

        function text(key) { return mock.words[key] || key }
        function fill(text, args) {
            let out = text
            for (const name in args)
                out = out.replace(new RegExp("\\{ ?\\$" + name + " ?\\}", "g"), args[name])
            return out
        }
        function textWith(key, name, value) { return mock.fill(mock.text(key), { [name]: value }) }
        function textArgs(key, args) { return mock.fill(mock.text(key), JSON.parse(args)) }
        function textCounted(key, n) {
            if (key === "ui-filters")
                return n > 0 ? "Filtres (" + n + ")" : "Filtres"
            return key === "ui-selected" ? n + " sélectionnés" : mock.fill(mock.text(key), { n: n })
        }
        function viewDisplay(view) { return view === "agenda" ? JSON.stringify(mock.display) : "{}" }
        function setViewDisplay(view, text) {
            mock.calls.push({ what: "display", view: view, display: JSON.parse(text) })
            mock.display = JSON.parse(text)
        }
        function turnAgendasByHand(ids, on) {
            const turned = JSON.parse(ids)
            mock.calls.push({ what: "agendas", ids: turned, on: on })
            mock.off = on ? mock.off.filter(id => turned.indexOf(id) < 0) : mock.off.concat(turned)
            Qt.callLater(() => mock.agendaChanged())
            return ""
        }
        function changeThings(things, change) { return JSON.stringify({ said: "Fait.", left: [] }) }

        // As `thingsearch::agenda_list` answers: the view's display, the words, the guests and the agendas.
        function answer(json) {
            const asked = JSON.parse(json)
            const d = mock.display
            const states = d.states || ["confirmed", "tentative"]
            const categories = (d.categories || []).map(c => c.toLowerCase())
            const words = (asked.words || "").toLowerCase().split(" ").filter(w => w !== "")
            const matching = mock.events.filter(e => words.every(w => e.title.toLowerCase().indexOf(w) >= 0)
                && states.indexOf(e.status) >= 0
                && (!d.areas || d.areas.indexOf(e.area) >= 0)
                && (categories.length === 0 || (e.categories.length === 0 ? categories.indexOf("none") >= 0 : e.categories.some(c => categories.indexOf(c.toLowerCase()) >= 0)))
                && (!d.project || (d.project === "none" ? e.project_ids.length === 0 : e.project_ids.indexOf(d.project) >= 0)))
            const off = asked.every_agenda ? [] : mock.off
            const found = matching.filter(e => off.indexOf(e.calendar) < 0)
            const known = ["Sport", "Voiture"]
            const gone = (d.categories || []).filter(c => c !== "none" && !known.some(k => k.toLowerCase() === c.toLowerCase()))
            return JSON.stringify({ projects: [{ id: "atelier", label: "Atelier" }], kinds: [], categories: known, lists: [], found: found, left_out: matching.length - found.length, display: d, gone: gone,
                agendas: { chosen: mock.off.length > 0, groups: [{ key: "yours:", title: "Les vôtres", agendas: [{ id: "dav/home", name: "Maison", on: mock.off.indexOf("dav/home") < 0, usual: true }, { id: "dav/work", name: "Atelier", on: mock.off.indexOf("dav/work") < 0, usual: true }] }] } })
        }
        // Made off the window's thread: the last answer at once, the new one said after (`answered`).
        function ask(kind, json) {
            if (kind !== "agenda-list")
                return ""
            mock.calls.push({ what: "ask", query: JSON.parse(json) })
            const made = mock.answer(json)
            const key = kind + " " + json
            const before = mock.cache[key]
            mock.cache[key] = made
            Qt.callLater(() => mock.answered(key, made))
            return mock.stale && before !== undefined ? before : made
        }
    }

    Component {
        id: listComponent

        AgendaList {
            anchors.fill: parent
            sioul: mock
            theme: testTheme
            window: shell
            tabs: ["agenda", "day", "week", "month", "list"].map(m => ({ id: m, text: mock.text("agenda-mode-" + m) }))
        }
    }

    function all(item, test, into) {
        const found = into || []
        if (!item)
            return found
        if (test(item) && found.indexOf(item) < 0)
            found.push(item)
        for (const kid of item.children || [])
            root.all(kid, test, found)
        return found
    }

    TestCase {
        name: "AgendaList"
        when: windowShown

        function initTestCase() {
            const file = new XMLHttpRequest()
            file.open("GET", Qt.resolvedUrl("../../../sioul-core/locales/fr/sioul.ftl"), false)
            file.send()
            const words = {}
            for (const line of file.responseText.split("\n")) {
                const said = /^([a-z][a-z0-9-]*) = (.+)$/.exec(line)
                if (said)
                    words[said[1]] = said[2]
            }
            verify(Object.keys(words).length > 1000, "the French words read")
            words["qt-locale"] = "fr_FR"
            mock.words = words
        }

        function init() {
            mock.calls = []
            mock.display = {}
            mock.cache = {}
            mock.stale = false
            mock.off = []
            shell.opened = []
            root.compact = false
            win.width = 1384
            win.height = 640
        }

        function open() {
            const list = createTemporaryObject(listComponent, win.contentItem)
            waitForRendering(list)
            tryVerify(() => list.answered !== null, 2000, "the first answer")
            wait(30)
            return list
        }
        function named(item, name) { return root.all(item, i => i.objectName === name && i.visible)[0] || null }
        function uids(list) { return list.found.map(f => f.uid) }
        function last(what) { return mock.calls.filter(c => c.what === what).pop() }
        function save(name) {
            if (root.pictures === "")
                return
            wait(150)
            grabImage(win.contentItem.parent).save(root.pictures + "/" + name + ".png")
        }

        // The tabs with ⋮ and ⚙ at their right; one line: the search, then État, Domaine,
        // Catégorie, Projet, Agendas, « Plus de critères… » in that order, the order apart.
        function test_the_views_one_head() {
            const list = open()
            const head = list.head
            compare(head.tabsCaught.model.map(t => t.text), ["Ce qui vient", "Jour", "Semaine", "Mois", "Liste"])
            compare(head.tabsCaught.current, "list")
            verify(head.searchField.visible, "Chercher")
            verify(!head.folded, "every filter in sight at a computer's width")
            const order = ["agendaListState", "agendaListAreas", "agendaListCategory", "agendaListProject", "agendaListAgendas", "agendaListMore"]
            const xs = order.map(n => named(head, n)).map(f => f.mapToItem(head, 0, 0).x)
            for (let i = 1; i < xs.length; ++i)
                verify(xs[i] > xs[i - 1], order[i] + " after " + order[i - 1])
            verify(named(head, "agendaListSort").mapToItem(head, 0, 0).x > xs[xs.length - 1], "the order last")
            compare(named(head, "agendaListSort").said, "Par date")
            compare(named(head, "agendaListState").said, "Confirmé · À confirmer", "the state's value always said")
            verify(list.results.mapToItem(win.contentItem, 0, 0).y <= 120, "the list starts high: " + list.results.mapToItem(win.contentItem, 0, 0).y)
            compare(uids(list), ["controle", "yoga", "chantier", "point"], "the cancelled unticked as usual, the past last")
            save("agenda-list-computer")
            // A tab chosen is the page's.
            let chosen = ""
            list.chosen.connect(id => chosen = id)
            head.tabsCaught.chosen("week")
            compare(chosen, "week")
        }

        // A category ticked: kept as the view's display, the list asked again and narrowed;
        // « Sans catégorie »; « Tout montrer » puts the usual state back.
        function test_a_category_narrows_the_view() {
            const list = open()
            const category = named(list.head, "agendaListCategory")
            compare(category.options.map(o => o.text), ["Sport", "Voiture", "Sans catégorie"])
            category.picked(["Sport"])
            compare(last("display").view, "agenda")
            compare(last("display").display.categories, ["Sport"])
            compare(last("display").display.states, null, "the usual states kept as none")
            compare(list.display.categories, ["Sport"], "shown at once")
            tryVerify(() => JSON.stringify(uids(list)) === JSON.stringify(["yoga"]), 2000, "narrowed: " + uids(list))
            verify(category.isSet && list.head.filtersSet === 1)
            category.picked(["none"])
            tryVerify(() => JSON.stringify(uids(list)) === JSON.stringify(["chantier", "point"]), 2000, "« Sans catégorie »: " + uids(list))
            list.head.showAll()
            tryVerify(() => uids(list).length === 4, 2000)
            compare(last("display").display.categories, [])
        }

        // État: the cancelled ticked shows them, struck; the states kept.
        function test_the_state_shows_the_cancelled_once_ticked() {
            const list = open()
            named(list.head, "agendaListState").picked(["confirmed", "tentative", "cancelled"])
            compare(last("display").display.states, ["confirmed", "tentative", "cancelled"])
            tryVerify(() => uids(list).indexOf("rando") >= 0, 2000)
            tryVerify(() => root.all(list.results.contentItem, i => i.objectName === "agendaListRow" && i.modelData.uid === "rando").length === 1, 2000, "its row drawn")
        }

        // A domain, a project: the event's agenda's domain, its own project.
        function test_the_domain_and_the_project() {
            const list = open()
            named(list.head, "agendaListAreas").ticked("work")
            compare(last("display").display.areas, ["work"])
            tryVerify(() => JSON.stringify(uids(list)) === JSON.stringify(["chantier", "point"]), 2000, uids(list).join(","))
            named(list.head, "agendaListAreas").ticked("work+admin+household+leisure")
            compare(last("display").display.areas, null, "every domain: none kept")
            named(list.head, "agendaListProject").picked(["atelier"])
            tryVerify(() => JSON.stringify(uids(list)) === JSON.stringify(["chantier", "point"]), 2000, uids(list).join(","))
        }

        // No state ticked is no filter (review-1 A1): kept as none, the usual two shown ticked, the
        // list as usual; the same for `states: []` written by an agent.
        function test_no_state_ticked_is_no_filter() {
            const list = open()
            const state = named(list.head, "agendaListState")
            state.picked([])
            compare(last("display").display.states, null, "kept as none, as the usual two")
            compare(list.display.states, ["confirmed", "tentative"])
            tryVerify(() => uids(list).length === 4, 2000, "the list as usual: " + uids(list))
            verify(!state.isSet)
            mock.display = { states: [] }
            mock.viewDisplaysChanged()
            compare(list.display.states, ["confirmed", "tentative"], "an agent's empty states read as the usual")
            compare(list.head.filtersSet, 0)
        }

        // An answer kept for other words (« Chercher » typed, cleared, typed again) was made with an
        // older display: it never brings that display back, and a tick then writes the display
        // kept now (review-1 A2).
        function test_an_answer_kept_for_other_words_never_brings_back_its_display() {
            const list = open()
            mock.stale = true
            list.words = "yoga"
            list.run()
            tryVerify(() => JSON.stringify(uids(list)) === JSON.stringify(["yoga"]), 2000, uids(list).join(","))
            list.words = ""
            list.run()
            tryVerify(() => uids(list).length === 4, 2000)
            named(list.head, "agendaListCategory").picked(["Sport"])
            tryVerify(() => list.held === null && JSON.stringify(uids(list)) === JSON.stringify(["yoga"]), 2000, uids(list).join(","))
            list.words = "yoga"
            list.run()
            // The answer kept for "yoga" came at once, made before Sport was ticked.
            compare(list.answered.display.categories || [], [], "the stale answer is the one shown")
            compare(list.display.categories, ["Sport"], "the display stays the one kept now")
            named(list.head, "agendaListAreas").ticked("work")
            compare(last("display").display.categories, ["Sport"], "a tick in the gap writes the display kept now")
            compare(last("display").display.areas, ["work"])
        }

        // A kept category nobody holds any more (renamed elsewhere): cleared, the list never empty for it.
        function test_a_kept_category_gone_is_cleared() {
            mock.display = { categories: ["Chorale"] }
            const list = open()
            tryVerify(() => list.display.categories.length === 0, 2000, "cleared: " + JSON.stringify(list.display.categories))
            compare(last("display").display.categories, [])
            tryVerify(() => uids(list).length === 4, 2000)
        }

        // The agenda filter: an agenda unticked from « Agendas », what it holds counted on one
        // quiet line, « Les afficher tous » for this visit.
        function test_the_agendas_and_the_left_out_line() {
            const list = open()
            const agendas = named(list.head, "agendaListAgendas")
            verify(agendas !== null, "two agendas: the filter shows")
            agendas.picked(["dav/home"])
            compare(last("agendas").ids, ["dav/work"])
            compare(last("agendas").on, false)
            tryVerify(() => list.leftOut === 2, 2000)
            compare(uids(list), ["controle", "yoga"])
            list.showEveryAgenda(true)
            tryVerify(() => uids(list).length === 4, 2000)
            compare(last("ask").query.every_agenda, true)
        }

        // « Plus de critères… »: with or without guests, two days; counted on its button.
        function test_more_criteria_are_counted_and_asked() {
            const list = open()
            list.guests = "no"
            list.from = "2026-12-16"
            list.run()
            compare(last("ask").query.guests, false)
            compare(last("ask").query.from, "2026-12-16")
            compare(named(list.head, "agendaListMore").setCount, 2)
            compare(list.head.filtersSet, 2)
        }

        // The words searched, after a pause; a row opens its event's card; ⋮ ▸ « Sélectionner »,
        // then a row picked, its count in the head.
        function test_words_a_card_and_a_selection() {
            const list = open()
            list.head.searched("yoga")
            tryVerify(() => JSON.stringify(uids(list)) === JSON.stringify(["yoga"]), 2000)
            compare(last("ask").query.words, "yoga")
            const row = root.all(list.results.contentItem, i => i.objectName === "agendaListRow")[0]
            mouseClick(row)
            compare(shell.opened[0].kind, "event")
            compare(shell.opened[0].srcKey, "/c/dav/home/yoga.ics")
            list.head.selectAsked()
            verify(list.choosing)
            mouseClick(row)
            compare(list.pickedList.length, 1)
            compare(list.head.selectionCount, 1)
            list.head.letGo()
            compare(list.pickedList.length, 0)
        }

        // « Par catégorie »: the parts are the categories, none last.
        function test_by_category() {
            const list = open()
            named(list.head, "agendaListSort").picked("category")
            compare(last("display").display.sort, "category")
            tryVerify(() => list.rows.length > 0 && list.rows[0].part === "Voiture", 2000, list.rows.map(r => r.part).join(","))
            verify(list.rows.some(r => r.part === "Sans catégorie"))
        }

        // On a phone: the line folds to the search, « Filtres », « + » and ⋮; nothing wider than
        // the phone, in French.
        function test_on_a_phone() {
            root.compact = true
            win.width = 412
            win.height = 891
            const list = open()
            verify(list.head.folded)
            // Shown for real: no folded holder (no room, no opacity) above it, no row of tabs (they scroll).
            const shown = i => {
                for (let at = i; at && at !== list; at = at.parent)
                    if (!at.visible || at.opacity === 0 || (at.clip && at.width === 0) || at === list.head.tabsCaught)
                        return false
                // An empty holder draws nothing (a list's own spacer).
                return i.width > 0 && !(String(i).indexOf("QQuickItem(") === 0 && i.children.length === 0)
            }
            const wide = root.all(list, i => shown(i) && i.mapToItem(list, i.width, 0).x > 412.5)
            compare(wide.map(i => (i.objectName || String(i)) + " " + i.mapToItem(list, 0, 0).x + "+" + i.width), [], "nothing past the phone's edge")
            save("agenda-list-phone")
        }
    }
}
