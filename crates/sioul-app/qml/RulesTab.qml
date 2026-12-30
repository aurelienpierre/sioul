// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Rules page's table (RulesPage.qml, « Règles »; docs/rules.md, "The view"): one table, a
// row per rule and five columns: on or off, When (what happens), its
// conditions, Then (what it does), and a mark. A click on a column's head
// sorts by it, a second click the other way round; a search field and two
// filters (by what happens, by what it does) narrow the rows. On a phone
// the same columns fold into a row of two lines, and the column sorted by
// is chosen in a list. The keyboard browses it without a letter (BÉPO): Tab
// from the search to the filters, the heads and the table; in the table, Up
// and Down, Home and End, Page Up and Page Down, Enter to open, Space to
// turn on or off; the keyboard stays on its rule when the rows move. The
// table takes the page's whole width, its When column
// as wide as its words (one line when every rule shares what happens).
// Every row shows its switch; one kept elsewhere is
// switched there, its switch greyed here. The table is made off the window's thread
// (`ask("rules-view")`, docs/store.md, "Threads"), and the switches are
// written there too. A row opens its card (RuleEditor.qml): the rule, what it
// did lately, and at its foot Remove (Undo in the status line; a rule a
// newer Sioul wrote, which cannot be put back, asked first). A rule kept in
// its own place (a project's route, a budget's mail rule, Mail's filters, a
// topic's senders) is a row too, marked ↗, opened where it is kept. A rule
// another one does already is marked = and says so under its row. What
// Sioul does by itself through the rules' engine (a preset: the calls'
// tasks, a refused payment's task…) is a row too, its switch here, its one
// place; its card holds its details and its choices. There is no presets'
// tab: "Add a rule…" opens a new rule's card, generic at first (RuleEditor.qml),
// whose first step offers the presets as templates that fill it.
// The mark column: ★ a rule as its preset has it, ☆ one made from a preset
// and changed since (its card offers "Put back as the preset has it"). A
// card also offers Duplicate: the copy opens new, to change before saving.
// A rule is turned off by its switch and stays in the table.
// Everything is done from the table alone: "Add a rule…" (Enter or Space
// on it) opens a new rule's card; a row opens its card (Enter, a click),
// which shows the rule, its switch and its parts, saves a change, duplicates
// or removes it; a row's menu (a right click, a long press, the Menu key or
// Shift+F10) opens it, turns it on or off, duplicates it or removes it; the
// Delete key removes the row the keyboard is on, or the rows chosen (asked
// once), each with Undo.
// Several rows at once: Shift with the arrows, Space or a click chooses
// from the row last chosen, Ctrl with Space or a click one more, Ctrl with
// the arrows moves without choosing, Escape chooses none; on a phone a check
// column, then a tap. A bar says how many and turns them on or off in one
// pass (one Undo), duplicates them (the copies off) or removes them, asked
// once, one Undo putting them all back; a preset's row is turned off, never
// removed, and a row kept elsewhere is never chosen.
// Every
// sentence comes from the core (`rulesView`, one function: the card and the
// status line say the same words).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: tab

    objectName: "rulesTab"

    required property var sioul
    required property var theme
    // The window, for the status line's "Show it" (RulesPage.qml); none in a test without one.
    property var window: null
    // The page's search, which Ctrl+F goes to (WindowKeys.qml).
    readonly property Item pageSearch: searchField

    // What `rulesView` gives: {rows: [{id, kind, on, switchable, when, whenKey, whenOrder, conditions, then,
    // thenKey, thenName, mark, markText, sentence, problem, unknown, rule, open, openText, lately}],
    // preset, choices, threshold}], readOnly, note, count, migrate, migrateText}.
    property var view: ({ rows: [], readOnly: false, note: "", count: 0 })
    // The first answer came: until then nothing says "no rule yet".
    property bool answered: false
    // A rule a newer Sioul wrote, waiting for its removal to be confirmed.
    property string removing: ""
    // What converting the older settings would do, once asked (`rulesMigratePlan`), and whether it is shown.
    property var migratePlan: null
    property bool migrateShown: false
    // A report computed in the app from an MCP request; never returned to the agent.
    property var privatePreview: null
    property var privatePreviewQueue: []
    // A rule just saved, waiting for the list to hold it ({id, section, said}), then landed on
    // (design of 11 December 2026, §4.4); the row tinted two seconds after, by its id.
    property var landing: null
    property string tinted: ""
    // The words searched for, and the action the rows are narrowed to ("" any). What happens has no
    // filter of its own: the sections are that filter, "Open only this one" its gesture.
    property string query: ""
    property string thenFilter: ""
    // Narrowed by words or by what it does: a section with no match is hidden, one with matches open.
    readonly property bool narrowed: tab.query.trim() !== "" || tab.thenFilter !== ""
    // The column sorted by, and which way.
    property string sortKey: "when"
    property bool sortUp: true
    // The rows chosen for the bar's acts (several at once), by id; the row a Shift range starts from.
    property var selected: ({})
    property string anchorId: ""
    // The chosen rows still shown (the search or a filter may hide some: they are let go).
    readonly property var chosen: tab.shown.filter(r => tab.selected[r.id] === true)
    // On a phone: two lines a row, the sort chosen in a list.
    readonly property bool narrow: tab.width < 520
    // The table's columns, in order.
    readonly property var columns: [{ id: "on", text: "rules-col-on" }, { id: "when", text: "rules-col-when" }, { id: "conditions", text: "rules-col-conditions" }, { id: "then", text: "rules-col-then" }, { id: "mark", text: "rules-col-mark" }]
    readonly property int cellGap: tab.theme.labelGap
    // The editor, once made.
    readonly property var editor: editorLater.item
    // A row's menu (tests and the window's pictures).
    readonly property var rowsMenu: rowMenu
    // A section's head's menu (tests).
    readonly property var headsMenu: headMenu
    // The local-only report (also exercised by the Rules page's test).
    readonly property var previewDialog: privatePreviewDialog

    // What happens and what is done, each once, for the filters: {id, name, available}.
    readonly property var actions: tab.distinct("thenKey", "thenName", "thenName")
    // The page's sections ({id, name, order, add, type}, `rulesView`'s, in their order), and which are
    // open on this device, by id: remembered there (`viewNumber("rules-open.<id>")`: 1 open, 2
    // closed), else open the first time when it holds a rule of yours (`settleSections`).
    readonly property var sectionsAll: (tab.view.sections || []).slice().sort((a, b) => a.order - b.order)
    property var opened: ({})
    // While the words or the filter narrow the rows, the sections closed by hand among those
    // that match: forgotten when the search is cleared, never remembered.
    property var narrowClosed: ({})
    onNarrowedChanged: tab.narrowClosed = ({})
    // The sections on the page: the first two always, a type's while it holds a row; while the
    // words or the filter narrow the rows, those with a match alone.
    readonly property var sectionsShown: tab.sectionsAll.filter(s => tab.narrowed ? tab.matching.some(r => r.section === s.id) : s.id === "sioul" || s.id === "reach" || (tab.view.rows || []).some(r => r.section === s.id))
    // The rows the words and the filters keep, whatever is open or closed.
    readonly property var matching: {
        const words = tab.folded(tab.query.trim())
        return (tab.view.rows || []).filter(r => (tab.thenFilter === "" || r.thenKey === tab.thenFilter) && (words === "" || tab.folded([r.sentence, r.when, r.conditions, r.then, r.markText].join(" ")).includes(words)))
    }
    // A section open now: while narrowed, whenever it holds a match and was not closed during the
    // search (what was open comes back after); else as this device left it.
    function isOpen(id) {
        return tab.narrowed ? tab.narrowClosed[id] !== true && tab.matching.some(r => r.section === id) : tab.opened[id] === true
    }
    // The rows shown: those kept in the sections open, section by section, in the order chosen
    // inside each (the sections keep their order whatever column sorts).
    readonly property var shown: {
        const kept = tab.matching.filter(r => tab.isOpen(r.section))
        const key = tab.sortKey
        const way = tab.sortUp ? 1 : -1
        const text = (a, b) => String(a).localeCompare(String(b))
        const by = (a, b) => {
            switch (key) {
            case "on":
                return (a.on === b.on ? 0 : a.on ? -1 : 1)
            case "conditions":
                return text(a.conditions, b.conditions)
            case "then":
                return text(a.then, b.then)
            case "mark":
                return tab.markOrder(a.mark) - tab.markOrder(b.mark)
            default:
                return a.whenOrder - b.whenOrder
            }
        }
        // Ties in what happens, then in what it does, then in its conditions (so that a project's
        // mappings sit together, the project named once): the same order every time.
        return kept.slice().sort((a, b) => (a.sectionOrder - b.sectionOrder) || way * by(a, b) || a.whenOrder - b.whenOrder || text(a.then, b.then) || text(a.conditions, b.conditions) || text(a.id, b.id))
    }
    // What the table draws, line by line: each section's head, then its rows shown while it is
    // open ({head: true, section} or {head: false, row, at: its place among the rows shown}).
    readonly property var lines: {
        const out = []
        for (const section of tab.sectionsShown) {
            out.push({ head: true, section: section })
            if (!tab.isOpen(section.id))
                continue
            for (let i = 0; i < tab.shown.length; i++)
                if (tab.shown[i].section === section.id)
                    out.push({ head: false, row: tab.shown[i], at: i })
        }
        return out
    }

    // Each section known once: open or closed as this device left it, else open when it holds a rule of yours.
    function settleSections() {
        const next = Object.assign({}, tab.opened)
        let changed = false
        for (const section of tab.view.sections || []) {
            if (next[section.id] !== undefined)
                continue
            const kept = tab.sioul.viewNumber("rules-open." + section.id)
            next[section.id] = kept === 1 ? true : kept === 2 ? false : (tab.view.rows || []).some(r => r.section === section.id && r.kind === "own")
            changed = true
        }
        if (changed)
            tab.opened = next
    }
    // A section opened or closed, remembered on this device (never shared); while a search
    // narrows the rows, only for as long as it lasts.
    function setOpen(id, open) {
        tab.setOpenMany([id], open)
    }
    function setOpenMany(ids, open) {
        if (tab.narrowed) {
            const closed = Object.assign({}, tab.narrowClosed)
            for (const id of ids)
                closed[id] = !open
            tab.narrowClosed = closed
            return
        }
        const next = Object.assign({}, tab.opened)
        for (const id of ids) {
            next[id] = open
            tab.sioul.setViewNumber("rules-open." + id, open ? 1 : 2)
        }
        tab.opened = next
    }
    // A section Sioul opens for you (a door, a rule landed after its save): remembered open, and
    // open in the search too.
    function keepOpen(id) {
        const closed = Object.assign({}, tab.narrowClosed)
        delete closed[id]
        tab.narrowClosed = closed
        const next = Object.assign({}, tab.opened)
        next[id] = true
        tab.sioul.setViewNumber("rules-open." + id, 1)
        tab.opened = next
    }
    function toggleSection(id) {
        tab.setOpen(id, !tab.isOpen(id))
    }
    // Only this one open, the others closed (Shift+click, Shift+Enter, "Open only this one").
    function openOnly(id) {
        tab.setOpenMany(tab.sectionsAll.filter(s => s.id !== id).map(s => s.id), false)
        tab.setOpen(id, true)
    }
    function openAll(open) {
        tab.setOpenMany(tab.sectionsAll.map(s => s.id), open)
    }
    // How many of a section's rules the words and the filter keep ("3 of 28"); -1 when nothing narrows.
    function matchedIn(id) {
        return tab.narrowed ? tab.matching.filter(r => r.section === id).length : -1
    }
    // The cell above a row's, in its section: its When and its Then are left empty when equal to it.
    function above(index) {
        const row = tab.shown[index]
        const prev = tab.shown[index - 1]
        return row && prev && prev.section === row.section ? prev : null
    }
    // A section's rules and those of them that are off, for its head.
    function countIn(id) {
        return (tab.view.rows || []).filter(r => r.section === id).length
    }
    function offIn(id) {
        return (tab.view.rows || []).filter(r => r.section === id && r.on === false).length
    }
    function rowAt(index) {
        return rowsRepeater.itemAt(index)
    }
    // A section's head, by its id (tests and the window's pictures).
    function head(id) {
        for (let i = 0; i < rowsRepeater.count; i++) {
            const item = tab.rowAt(i)
            if (item && item.objectName === "rulesHead:" + id)
                return item.head
        }
        return null
    }
    // The section a head's menu was opened on.
    function menuForHead(section, item, x, y) {
        headMenu.section = section
        headMenu.popup(item, x, y)
    }

    // The table asked again, made off the window's thread: the last one made shows at once,
    // the new one comes by `answered` (docs/store.md, "Threads").
    function reload() {
        tab.take(tab.sioul.ask("rules-view", ""))
    }

    function showPrivatePreview(found) {
        const report = JSON.parse(found || "{}")
        if (report.private !== true)
            return
        tab.privatePreviewQueue = tab.privatePreviewQueue.concat([report])
        tab.showNextPrivatePreview()
    }

    function showNextPrivatePreview() {
        if (tab.privatePreview !== null || tab.privatePreviewQueue.length === 0)
            return
        tab.privatePreview = tab.privatePreviewQueue[0]
        tab.privatePreviewQueue = tab.privatePreviewQueue.slice(1)
        privatePreviewDialog.open()
    }

    // The table's answer shown; a card open on a row given its row as it stands now.
    function take(answer) {
        const view = JSON.parse(answer || "null")
        if (!view)
            return
        tab.view = view
        tab.answered = true
        tab.settleSections()
        tab.findProject()
        tab.findSection()
        tab.findRule()
        tab.land()
        if (tab.editor && tab.editor.opened && tab.editor.row)
            tab.editor.row = (tab.view.rows || []).find(r => r.id === tab.editor.row.id) || tab.editor.row
    }

    // Words compared without case or accents.
    function folded(text) {
        let out = String(text || "").toLowerCase()
        try {
            out = out.normalize("NFD").replace(/[̀-ͯ]/g, "")
        } catch (e) {}
        return out
    }

    // Each value of a row's key once, named, in the order of `order`.
    function distinct(key, name, order) {
        const seen = {}
        const out = []
        for (const row of tab.view.rows || []) {
            if (seen[row[key]])
                continue
            seen[row[key]] = true
            out.push({ id: row[key], name: row[name], available: true, order: row[order] })
        }
        return out.sort((a, b) => (typeof a.order === "number" ? a.order - b.order : String(a.order).localeCompare(String(b.order))))
    }

    // What the When column needs: its longest words among the rows shown, and its head's.
    readonly property real whenNeed: {
        let most = cellFont.advanceWidth(tab.sioul.text("rules-col-when") + "  ▲") * 1.1 + 8
        for (const row of tab.shown)
            most = Math.max(most, cellFont.advanceWidth(row.when || ""))
        return Math.ceil(most) + 4
    }

    // A column's width on a computer: the switch's and the mark's fixed; When as wide as its
    // words need, at most a quarter of the room; the conditions and the action share the rest.
    function widthOf(id) {
        const fixed = { on: tab.headNeed("on", 64), mark: tab.headNeed("mark", 72) }
        if (fixed[id] !== undefined)
            return fixed[id]
        const words = Math.max(120, tab.width - fixed.on - fixed.mark - 4 * tab.cellGap)
        const when = Math.min(Math.floor(words * 0.24), tab.whenNeed)
        return id === "when" ? when : Math.floor((words - when) / 2)
    }

    // A fixed column's width: at least `least`, and its head whole with its ▲ or ▼.
    function headNeed(id, least) {
        const head = tab.columns.find(c => c.id === id)
        return Math.max(least, Math.ceil(cellFont.advanceWidth(tab.sioul.text(head.text) + "  ▲") * 1.1) + 12)
    }

    // A row's switch can be pressed here: yours (unless the list is a newer Sioul's) or a preset's.
    function canSwitch(row) {
        return row.switchable === true && !(tab.view.readOnly && row.kind === "own")
    }
    // What a row's switch says: on or off here, or where it is kept.
    function switchText(row) {
        return tab.sioul.text(row.kind === "kept" ? "rules-switch-kept" : "rules-switch")
    }

    // The marks' order when sorted by them: as its preset has it, changed since, a twin, kept elsewhere, none.
    function markOrder(mark) {
        const at = ["star", "changed", "twin", "agent", "kept"].indexOf(mark)
        return at < 0 ? 5 : at
    }

    // A mark as the table draws it.
    function glyph(mark) {
        return ({ twin: "=", agent: "◇", kept: "↗", star: "★", changed: "☆" })[mark] || ""
    }

    // A column's head pressed: sorted by it, or the other way round.
    function sortBy(id) {
        if (tab.sortKey === id)
            tab.sortUp = !tab.sortUp
        else {
            tab.sortKey = id
            tab.sortUp = true
        }
    }

    // The page's Flickable that scrolls the tab, if any.
    function pageFlick() {
        let up = tab.parent
        while (up && !(up instanceof Flickable))
            up = up.parent
        return up as Flickable
    }

    // A row kept in view in the page that scrolls it.
    function reveal(item) {
        if (!item)
            return
        const flick = tab.pageFlick()
        if (flick === null)
            return
        const top = item.mapToItem(flick.contentItem, 0, 0).y
        if (top < flick.contentY)
            flick.contentY = Math.max(0, top - 8)
        else if (top + item.height > flick.contentY + flick.height)
            flick.contentY = Math.min(flick.contentHeight - flick.height, top + item.height - flick.height + 8)
    }

    // Whether a row can be chosen for the bar: yours and presets' rows, never one kept elsewhere.
    function selectable(row) {
        return !!row && row.kind !== "kept" && !tab.view.readOnly
    }
    // One row chosen or let go (Ctrl with Space or a click; a phone's check box).
    function choose(row, on) {
        if (!tab.selectable(row))
            return
        const next = Object.assign({}, tab.selected)
        if (on)
            next[row.id] = true
        else
            delete next[row.id]
        tab.selected = next
        tab.anchorId = row.id
    }
    // Every row from the anchor to `index` chosen (Shift with the arrows, Space or a click).
    function chooseTo(index) {
        let from = tab.shown.findIndex(r => r.id === tab.anchorId)
        if (from < 0)
            from = index
        const next = Object.assign({}, tab.selected)
        for (let i = Math.min(from, index); i <= Math.max(from, index); i++)
            if (tab.selectable(tab.shown[i]))
                next[tab.shown[i].id] = true
        tab.selected = next
        if (tab.anchorId === "" && tab.shown[index])
            tab.anchorId = tab.shown[index].id
    }
    function chooseNone() {
        tab.selected = ({})
        tab.anchorId = ""
    }
    // The bar's acts on the chosen rows: on or off where a switch can, copies, removal asked once.
    // Turned on or off in one pass, said once with one Undo: only the rows that change.
    function switchChosen(on) {
        const rows = tab.chosen.filter(r => tab.canSwitch(r) && (r.on !== false) !== on)
        if (rows.length === 0)
            return
        tab.sioul.setRulesOn(JSON.stringify(rows.filter(r => r.kind !== "preset").map(r => r.id)), JSON.stringify(rows.filter(r => r.kind === "preset").map(r => r.preset)), on)
        tab.reload()
    }
    function removable() {
        return tab.chosen.filter(r => r.kind === "own" && !r.unknown)
    }
    function duplicateChosen() {
        tab.sioul.duplicateRules(JSON.stringify(tab.removable().map(r => r.id)))
        tab.chooseNone()
    }
    function removeChosen() {
        const ids = tab.removable().map(r => r.id)
        if (ids.length === 0)
            return
        tab.removing = JSON.stringify(ids)
        confirmLater.now().ask(tab.sioul.text("rules-remove-many-title"), tab.sioul.textWith("rules-remove-many", "count", String(ids.length)), tab.sioul.text("rules-select-remove"))
    }

    // A row's switch: the rule on or off (a preset's in its own setting), said by Sioul; the table read again.
    function toggle(row) {
        if (!tab.canSwitch(row))
            return
        if (row.kind === "preset")
            tab.sioul.setPresetOn(row.preset, !(row.on !== false))
        else
            tab.sioul.setRuleOn(row.id, !(row.on !== false))
        tab.reload()
    }

    // A row opened: yours in its card; one kept elsewhere where it is kept; one with nowhere
    // else to go (always on, or no page changes it yet) in its card, read-only, saying why.
    function openRow(row) {
        if (row.kind === "kept" && row.open) {
            tab.sioul.reminderOpened(row.open.kind, row.open.uri || "", row.open.key || "")
            return
        }
        if (row.kind === "kept") {
            editorLater.now().edit(row.rule, true, row)
            return
        }
        // A preset its own module keeps on every device (a series' pauses): shown, nothing changed in its card.
        editorLater.now().edit(row.rule, (tab.view.readOnly && row.kind === "own") || row.unknown === true || row.ownWay === true, row)
    }

    // A row's menu, at a point of the row (a right click, a long press) or under it (the keyboard).
    function menuFor(row, item, x, y) {
        if (!row || row.kind === "kept")
            return
        rowMenu.row = row
        rowMenu.popup(item, x, y)
    }

    // The Delete key: the rows chosen (asked once), else the row the keyboard is on (Undo in the
    // status line); a preset's row stays, said so; a row kept elsewhere is removed where it is kept.
    function removeCurrent() {
        if (tab.chosen.length > 0) {
            if (tab.removable().length > 0)
                tab.removeChosen()
            else
                tab.sioul.status = tab.sioul.text("rules-select-presets-stay")
            return
        }
        // On a section's head: nothing to remove.
        const row = table.head === "" ? tab.shown[table.current] : null
        if (!row || tab.view.readOnly)
            return
        if (row.kind === "own")
            tab.remove(row)
        else if (row.kind === "preset")
            tab.sioul.status = tab.sioul.text("rules-select-presets-stay")
    }

    // A copy of a row's rule, new, in the card, to change before saving (as its card's Duplicate).
    function duplicateRow(row) {
        const copy = JSON.parse(JSON.stringify(row.rule))
        copy.id = ""
        copy.on = true
        delete copy.since
        delete copy.origin
        tab.edit(copy)
    }

    // A door from elsewhere: a section opened and brought into view (`section`, "" none; nothing
    // else closed), a few words searched for, or one project's rules by its id (`project`), its
    // name searched for once known.
    property string askedProject: ""
    property string askedSection: ""
    property string askedRule: ""
    function showDoor(section, words, project, rule) {
        tab.askedSection = section || ""
        tab.askedProject = project || ""
        tab.askedRule = rule || ""
        tab.search(words || "")
        tab.findProject()
        tab.findSection()
        tab.findRule()
    }
    // A rule asked for by its id (a project's mail card's "Edit in Rules"): its section opened, the
    // keyboard on its row, its card open; waits for the list to hold it.
    function findRule() {
        const row = tab.askedRule !== "" ? (tab.view.rows || []).find(r => r.id === tab.askedRule) : undefined
        if (!row)
            return
        tab.askedRule = ""
        tab.search("")
        tab.thenFilter = ""
        tab.keepOpen(row.section)
        const at = tab.shown.findIndex(r => r.id === row.id)
        if (at >= 0)
            table.goTo(tab.lines.findIndex(l => !l.head && l.at === at))
        tab.openRow(row)
    }
    function findSection() {
        if (tab.askedSection === "" || !(tab.view.sections || []).some(s => s.id === tab.askedSection))
            return
        const id = tab.askedSection
        tab.askedSection = ""
        tab.keepOpen(id)
        Qt.callLater(() => tab.reveal(rowsRepeater.itemAt(tab.lines.findIndex(l => l.head && l.section.id === id))))
    }
    function search(words) {
        tab.query = words
        searchField.text = words
    }

    // What the table shows, held by the Rules page while it is let go (PageKeeper.qml) and given
    // back when it is made again: the words, the filter, the order, the sections closed while
    // narrowed and the rows chosen. The sections open are this device's already.
    function shownState() {
        return { query: tab.query, then: tab.thenFilter, sort: tab.sortKey, up: tab.sortUp, closed: tab.narrowClosed, selected: tab.selected, anchor: tab.anchorId }
    }
    function showState(state) {
        if (!state)
            return
        tab.search(state.query || "")
        tab.thenFilter = state.then || ""
        tab.sortKey = state.sort || "when"
        tab.sortUp = state.up !== false
        tab.narrowClosed = state.closed || ({})
        tab.selected = state.selected || ({})
        tab.anchorId = state.anchor || ""
    }

    // After a save (the editor's answer: the rule's id, its section, the status line's words): its
    // section opened, its row current and in view, tinted two seconds; a change from another device
    // never comes here, so it moves without a tint or a word. Hidden by the search or the filter,
    // the status line says so and offers "Show it", which clears them.
    function landOn(id, section, said) {
        tab.landing = { id: id, section: section, said: said || "" }
        tab.reload()
    }
    function land() {
        const asked = tab.landing
        const row = asked ? (tab.view.rows || []).find(r => r.id === asked.id) : undefined
        // Not in the list yet: the next answer lands it.
        if (!row)
            return
        tab.landing = null
        tab.keepOpen(row.section)
        if (tab.matching.some(r => r.id === row.id)) {
            tab.showOn(row.id)
            return
        }
        if (tab.window && asked.said !== "") {
            tab.window.undoMore = { line: asked.said, more: tab.sioul.text("rules-landed-hidden") }
            tab.window.undoShow = { line: asked.said, show: () => tab.showLanded(row.id), page: tab }
        }
    }
    function showLanded(id) {
        tab.search("")
        tab.thenFilter = ""
        tab.showOn(id)
    }
    function showOn(id) {
        const at = tab.shown.findIndex(r => r.id === id)
        if (at < 0)
            return
        table.goTo(tab.lines.findIndex(l => !l.head && l.at === at))
        table.forceActiveFocus()
        tab.tinted = id
        tintTimer.restart()
    }
    function findProject() {
        const name = tab.askedProject !== "" && tab.view.projects ? tab.view.projects[tab.askedProject] : undefined
        if (name === undefined)
            return
        tab.askedProject = ""
        tab.search(name)
    }

    // A rule to change, or a new one (null), or a draft made elsewhere.
    function edit(rule) {
        editorLater.now().edit(rule)
    }

    // Removed at once with Undo; one a newer Sioul wrote, which nothing here can put back, asked first.
    function remove(row) {
        if (row.unknown) {
            tab.removing = row.id
            confirmLater.now().ask(tab.sioul.text("rules-remove-newer-title"), tab.sioul.text("rules-remove-newer"), tab.sioul.text("rules-remove-for-good"))
            return
        }
        tab.sioul.removeRule(row.id)
    }

    // "Add a rule…": a new rule's card, generic at first (what happens, on any object).
    function add() {
        tab.edit(null)
    }
    // "Add a rule under …" in a section's menu: the card with that type chosen, its presets one press away.
    function addAbout(type) {
        editorLater.now().edit(null)
        editorLater.now().pickType(type)
    }

    // A rule's row, by its id (tests and the window's pictures).
    function line(id) {
        for (let i = 0; i < rowsRepeater.count; i++) {
            const item = rowsRepeater.itemAt(i)
            if (item && item.objectName === "rule:" + id)
                return item
        }
        return null
    }

    Layout.fillWidth: true
    spacing: tab.theme.rowGap
    Component.onCompleted: {
        tab.reload()
        tab.sioul.takePrivateRulePreviews()
    }
    // The page left within the status line's ten seconds: its "Show it" goes with it.
    Component.onDestruction: {
        if (tab.window && tab.window.undoShow && tab.window.undoShow.page === tab) {
            tab.window.undoShow = null
            tab.window.undoMore = null
        }
    }
    // The rows moved (sorted, narrowed, read again): the keyboard stays on its rule.
    onShownChanged: table.follow()

    // The cells' words, measured for the When column, in the font a cell's Label has.
    Label {
        id: cellProbe

        visible: false
        Layout.preferredWidth: 0
        Layout.preferredHeight: 0
    }
    FontMetrics {
        id: cellFont

        font: cellProbe.font
    }

    Connections {
        target: tab.sioul

        // The rules or what they did changed, here or on another device.
        function onRulesChanged() {
            tab.reload()
        }
        // Full results of a queued MCP request are delivered only to this page.
        function onRulesPreviewed(found) {
            tab.showPrivatePreview(found)
        }
        // The table, made off the window's thread.
        function onAnswered(key, answer) {
            if (key === "rules-view ")
                tab.take(answer)
        }
    }

    // No paragraph of help at its head: the guide says what rules are (no help text on a page's
    // head, decided in the owner's place on 24 December 2026; the real profile's review).
    // Written by a newer Sioul, or not read: said once, nothing changed here.
    Label {
        objectName: "rulesNote"
        visible: tab.view.note !== ""
        Layout.fillWidth: true
        text: tab.view.note
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: tab.theme.warm
    }

    // Older settings that can become rules: one calm line, what changes seen first, converted on a press.
    ColumnLayout {
        objectName: "rulesMigrate"
        visible: tab.view.migrate > 0 && !tab.view.readOnly
        Layout.fillWidth: true
        spacing: tab.theme.labelGap

        Label {
            Layout.fillWidth: true
            Layout.maximumWidth: tab.theme.readable
            text: tab.view.migrateText || ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.text
        }
        Flow {
            Layout.fillWidth: true
            spacing: tab.theme.labelGap

            Button {
                objectName: "rulesMigrateSee"
                text: tab.sioul.text("rules-migrate-see")
                onClicked: {
                    tab.migratePlan = JSON.parse(tab.sioul.rulesMigratePlan() || "null")
                    tab.migrateShown = true
                }
            }
            Button {
                objectName: "rulesMigrateConvert"
                text: tab.sioul.text("rules-migrate-convert")
                onClicked: {
                    tab.sioul.rulesMigrate()
                    tab.migrateShown = false
                    tab.reload()
                }
            }
        }
        // What changes: each setting that becomes a rule, then each that stays and why.
        Repeater {
            model: tab.migrateShown && tab.migratePlan ? tab.migratePlan.becomes : []

            delegate: Label {
                required property var modelData

                Layout.fillWidth: true
                text: "•  " + modelData.sentence
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: tab.theme.text
            }
        }
        Label {
            visible: tab.migrateShown && tab.migratePlan !== null && tab.migratePlan.stays.length > 0
            Layout.fillWidth: true
            text: tab.sioul.text("rules-migrate-stays")
            font.weight: Font.DemiBold
            color: tab.theme.muted
        }
        Repeater {
            model: tab.migrateShown && tab.migratePlan ? tab.migratePlan.stays : []

            delegate: Label {
                required property var modelData

                Layout.fillWidth: true
                text: "•  " + modelData.sentence + " " + modelData.why
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: tab.theme.muted
            }
        }
    }

    Button {
        objectName: "rulesAdd"
        enabled: !tab.view.readOnly
        Layout.alignment: Qt.AlignLeft
        implicitWidth: implicitContentWidth + leftPadding + rightPadding
        text: "+  " + tab.sioul.text("rules-add")
        onClicked: tab.add()
        Keys.onReturnPressed: tab.add()
        Keys.onEnterPressed: tab.add()
    }

    // Nothing yet: one line that invites.
    Label {
        objectName: "rulesNone"
        visible: tab.answered && tab.view.rows.length === 0
        Layout.fillWidth: true
        text: tab.sioul.text("rules-none")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: tab.theme.muted
    }


    // A few words, what happens and what it does: the rows shown narrowed.
    Flow {
        objectName: "rulesFind"
        visible: tab.view.rows.length > 0
        Layout.fillWidth: true
        spacing: tab.theme.labelGap

        TextField {
            id: searchField

            objectName: "rulesSearch"
            width: tab.narrow ? tab.width : Math.min(320, tab.width)
            placeholderText: tab.sioul.text("rules-search")
            Accessible.name: placeholderText
            onTextEdited: tab.query = text
            // Down: into the table, on its first row.
            Keys.onDownPressed: table.enter()
        }
        RuleCombo {
            objectName: "rulesFilterThen"
            sioul: tab.sioul
            theme: tab.theme
            width: tab.narrow ? tab.width : implicitWidth
            things: [{ id: "", name: tab.sioul.text("rules-filter-any-then"), available: true }].concat(tab.actions)
            chosen: tab.thenFilter
            Accessible.name: tab.sioul.text("rules-filter-then")
            onPicked: id => tab.thenFilter = id
        }
        // Every section open, or every one closed: two flat links.
        Row {
            objectName: "rulesOpenClose"
            height: searchField.height
            spacing: tab.theme.labelGap

            // Actions, rounded buttons, never links (the owner's rule of 22 December 2026).
            Button {
                objectName: "rulesOpenAll"
                anchors.verticalCenter: parent.verticalCenter
                flat: true
                text: tab.sioul.text("rules-open-all")
                onClicked: tab.openAll(true)
            }
            Button {
                objectName: "rulesCloseAll"
                anchors.verticalCenter: parent.verticalCenter
                flat: true
                text: tab.sioul.text("rules-close-all")
                onClicked: tab.openAll(false)
            }
        }
    }

    // The chosen rows' bar: how many, and what can be done to them all at once. It keeps to the top
    // of the page's view while rows are chosen further down, so that it is always in reach.
    Item {
        id: barPlace

        objectName: "rulesChosenPlace"
        visible: tab.chosen.length > 0
        Layout.fillWidth: true
        implicitHeight: barBack.height
        z: 2

        Rectangle {
            id: barBack

            objectName: "rulesChosenBack"

            width: parent.width
            height: barColumn.implicitHeight + 2 * tab.theme.labelGap
            color: tab.theme.background
            // Scrolled past: kept at the top of the view, never below the table's end.
            y: {
                const flick = tab.pageFlick()
                if (!flick || !barPlace.visible)
                    return 0
                const top = barPlace.mapToItem(flick.contentItem, 0, 0).y
                return Math.max(0, Math.min(flick.contentY - top, tab.height - barPlace.y - barBack.height))
            }

            Column {
                id: barColumn

                x: 0
                y: tab.theme.labelGap
                width: parent.width
                spacing: tab.theme.labelGap

                Flow {
                    id: chosenFlow

                    objectName: "rulesChosenBar"
                    width: parent.width
                    spacing: tab.theme.labelGap

                    Label {
                        objectName: "rulesChosenCount"
                        height: onButton.height
                        verticalAlignment: Text.AlignVCenter
                        text: tab.sioul.textWith("rules-selected", "count", String(tab.chosen.length))
                        textFormat: Text.PlainText
                        font.bold: true
                    }
                    Button {
                        id: onButton

                        objectName: "rulesChosenOn"
                        enabled: tab.chosen.some(r => tab.canSwitch(r) && r.on === false)
                        text: tab.sioul.text("rules-select-on")
                        onClicked: tab.switchChosen(true)
                        Keys.onReturnPressed: tab.switchChosen(true)
                        Keys.onEnterPressed: tab.switchChosen(true)
                    }
                    Button {
                        objectName: "rulesChosenOff"
                        enabled: tab.chosen.some(r => tab.canSwitch(r) && r.on !== false)
                        text: tab.sioul.text("rules-select-off")
                        onClicked: tab.switchChosen(false)
                        Keys.onReturnPressed: tab.switchChosen(false)
                        Keys.onEnterPressed: tab.switchChosen(false)
                    }
                    Button {
                        objectName: "rulesChosenDuplicate"
                        enabled: tab.removable().length > 0
                        text: tab.sioul.text("rules-select-duplicate")
                        onClicked: tab.duplicateChosen()
                        Keys.onReturnPressed: tab.duplicateChosen()
                        Keys.onEnterPressed: tab.duplicateChosen()
                    }
                    Button {
                        objectName: "rulesChosenRemove"
                        enabled: tab.removable().length > 0
                        text: tab.sioul.text("rules-select-remove")
                        onClicked: tab.removeChosen()
                        Keys.onReturnPressed: tab.removeChosen()
                        Keys.onEnterPressed: tab.removeChosen()
                    }
                    Button {
                        objectName: "rulesChosenNone"
                        flat: true
                        text: tab.sioul.text("rules-select-clear")
                        onClicked: tab.chooseNone()
                        Keys.onReturnPressed: tab.chooseNone()
                        Keys.onEnterPressed: tab.chooseNone()
                    }
                }
                // A preset's row among the chosen: it can be turned off, never removed; said once, under the bar.
                Label {
                    objectName: "rulesChosenPresets"
                    visible: tab.chosen.some(r => r.kind === "preset")
                    width: parent.width
                    text: tab.sioul.text("rules-select-presets-stay")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: tab.theme.muted
                }
            }
            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: 1
                visible: barBack.y > 0
                color: tab.theme.line
            }
        }
    }

    // The columns' heads: each sorts the table by its column, again the other way round.
    RowLayout {
        objectName: "rulesHead"
        visible: tab.view.rows.length > 0 && !tab.narrow
        Layout.fillWidth: true
        spacing: tab.cellGap

        Repeater {
            model: tab.columns

            delegate: Button {
                id: head

                required property var modelData

                objectName: "rulesSort:" + head.modelData.id
                // A filter: square corners (Theme.qml's `corners`); heard as a button.
                property bool chooses: true
                Layout.preferredWidth: tab.widthOf(head.modelData.id)
                flat: true
                leftPadding: 2
                rightPadding: 2
                font.weight: tab.sortKey === head.modelData.id ? Font.DemiBold : Font.Normal
                text: tab.sioul.text(head.modelData.text) + (tab.sortKey === head.modelData.id ? (tab.sortUp ? "  ▲" : "  ▼") : "")
                Accessible.name: tab.sioul.text(head.modelData.text) + ", " + tab.sioul.text("rules-sort-by")
                // The sort's arrow drawn from Sioul's arrows (Caret.qml), never a font.
                contentItem: RowLayout {
                    spacing: 6

                    Label {
                        Layout.fillWidth: true
                        text: tab.sioul.text(head.modelData.text)
                        textFormat: Text.PlainText
                        font: head.font
                        elide: Text.ElideRight
                        horizontalAlignment: Text.AlignLeft
                        color: tab.theme.muted
                    }
                    Caret {
                        visible: tab.sortKey === head.modelData.id
                        text: tab.sortUp ? "▲" : "▼"
                        font: head.font
                        color: tab.theme.muted
                    }
                }
                onClicked: tab.sortBy(head.modelData.id)
                Keys.onReturnPressed: tab.sortBy(head.modelData.id)
                Keys.onEnterPressed: tab.sortBy(head.modelData.id)
            }
        }
    }
    // On a phone: the column it is sorted by, chosen in a list, and its way round.
    RowLayout {
        objectName: "rulesSortNarrow"
        visible: tab.view.rows.length > 0 && tab.narrow
        Layout.fillWidth: true
        spacing: tab.theme.labelGap

        RuleCombo {
            Layout.fillWidth: true
            sioul: tab.sioul
            theme: tab.theme
            things: tab.columns.map(c => ({ id: c.id, name: tab.sioul.text("rules-sort-by") + " " + tab.sioul.text(c.text).toLowerCase(), available: true }))
            chosen: tab.sortKey
            Accessible.name: tab.sioul.text("rules-sort-by")
            onPicked: id => {
                tab.sortKey = id
                tab.sortUp = true
            }
        }
        Button {
            objectName: "rulesSortWay"
            text: tab.sortUp ? "▲" : "▼"
            Accessible.name: tab.sioul.text(tab.sortUp ? "rules-sort-up" : "rules-sort-down")
            onClicked: tab.sortUp = !tab.sortUp
        }
    }

    // Nothing the words or the filters keep: said once.
    Label {
        objectName: "rulesNoneFound"
        // The rows kept, not those shown: sections folded hide rows the words did keep.
        visible: tab.view.rows.length > 0 && tab.matching.length === 0
        Layout.fillWidth: true
        text: tab.sioul.text("rules-none-found")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: tab.theme.muted
    }

    // The rows. The keyboard: Tab reaches the table on its current row; Up and Down move,
    // Home and End go to the ends, Page Up and Page Down by ten; Enter opens the row's card;
    // Space turns the rule on or off; Delete removes it (or the rows chosen); the Menu key or
    // Shift+F10 opens its menu. No letter does anything (BÉPO).
    FocusScope {
        id: table

        objectName: "rulesTable"
        visible: tab.lines.length > 0
        Layout.fillWidth: true
        implicitHeight: rowsColumn.implicitHeight
        activeFocusOnTab: true
        Accessible.role: Accessible.Table
        Accessible.name: tab.sioul.text("ui-rules")
        Accessible.description: tab.sioul.text("rules-select-help")

        // The row the keyboard is on, by its place among the rows shown, and its rule; or the head
        // it is on, by its section's id ("" on a row).
        property int current: 0
        property string currentId: ""
        property string head: ""

        onCurrentChanged: table.currentId = tab.shown[table.current] ? tab.shown[table.current].id : ""

        // The rows moved: the keyboard on the same rule where it still shows, else within the rows;
        // on a head while its section still shows, else on the first line.
        function follow() {
            if (table.head !== "" && !tab.sectionsShown.some(s => s.id === table.head))
                table.head = tab.lines.length > 0 && tab.lines[0].head ? tab.lines[0].section.id : ""
            const at = tab.shown.findIndex(r => r.id === table.currentId)
            table.current = at >= 0 ? at : Math.max(0, Math.min(tab.shown.length - 1, table.current))
            table.currentId = tab.shown[table.current] ? tab.shown[table.current].id : ""
        }

        // From the search field: the first line, a head or a row.
        function enter() {
            table.goTo(0)
            table.forceActiveFocus()
        }
        // The keyboard on a row, by its place among the rows shown (a click, a tap).
        function pick(at) {
            table.head = ""
            table.current = at
        }
        // The keyboard's line among the table's lines (heads and rows).
        function position() {
            if (table.head !== "")
                return tab.lines.findIndex(l => l.head && l.section.id === table.head)
            return tab.lines.findIndex(l => !l.head && l.at === table.current)
        }
        // The keyboard on a line: a head, or a row.
        function goTo(index) {
            const line = tab.lines[Math.max(0, Math.min(tab.lines.length - 1, index))]
            if (!line)
                return
            if (line.head) {
                table.head = line.section.id
            } else {
                table.head = ""
                table.current = line.at
                table.currentId = line.row.id
            }
            Qt.callLater(() => tab.reveal(rowsRepeater.itemAt(table.position())))
        }
        // Heads and the rows of open sections walked as one list.
        function move(by) {
            if (tab.lines.length === 0)
                return
            table.goTo(Math.max(0, table.position()) + by)
        }

        // Shift with an arrow: the rows passed are chosen (a head never is); Ctrl with an arrow: moves, the choice kept.
        function step(by, modifiers) {
            if (modifiers & Qt.ShiftModifier) {
                if (tab.anchorId === "" && table.head === "" && tab.shown[table.current])
                    tab.anchorId = tab.shown[table.current].id
                table.move(by)
                if (table.head === "")
                    tab.chooseTo(table.current)
            } else {
                table.move(by)
            }
        }
        // The head the keyboard is on, as the page gives it ("" on a row).
        function headSection() {
            return tab.sectionsShown.find(s => s.id === table.head) || null
        }
        Keys.onUpPressed: event => {
            if (table.position() <= 0 && !(event.modifiers & (Qt.ShiftModifier | Qt.ControlModifier)))
                searchField.forceActiveFocus()
            else
                table.step(-1, event.modifiers)
        }
        Keys.onDownPressed: event => table.step(1, event.modifiers)
        // On a head: Right opens it, Left closes it. On a row: Left goes to its section's head.
        Keys.onRightPressed: event => {
            if (table.head !== "")
                tab.setOpen(table.head, true)
            event.accepted = table.head !== ""
        }
        Keys.onLeftPressed: event => {
            if (table.head !== "") {
                tab.setOpen(table.head, false)
            } else if (tab.shown[table.current]) {
                table.head = tab.shown[table.current].section
                Qt.callLater(() => tab.reveal(rowsRepeater.itemAt(table.position())))
            }
            event.accepted = true
        }
        // This Escape is the field's, before the card's or the page's beside it.
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Escape && tab.chosen.length > 0)
                event.accepted = true
        }
        Keys.onEscapePressed: event => {
            event.accepted = tab.chosen.length > 0
            tab.chooseNone()
        }
        Keys.onPressed: event => {
            if (event.key === Qt.Key_Delete) {
                tab.removeCurrent()
                event.accepted = true
            } else if (event.key === Qt.Key_Menu || (event.key === Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier))) {
                const item = rowsRepeater.itemAt(table.position())
                if (item && table.head !== "")
                    tab.menuForHead(table.headSection(), item, 24, item.height)
                else if (item)
                    tab.menuFor(tab.shown[table.current], item, 24, item.height)
                event.accepted = true
            } else if (table.head !== "" && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space)) {
                // A head: opened or closed; with Shift, opened alone.
                if ((event.modifiers & Qt.ShiftModifier) && event.key !== Qt.Key_Space)
                    tab.openOnly(table.head)
                else
                    tab.toggleSection(table.head)
                event.accepted = true
            } else if (event.key === Qt.Key_Space && (event.modifiers & Qt.ControlModifier)) {
                const row = tab.shown[table.current]
                tab.choose(row, !(row && tab.selected[row.id]))
                event.accepted = true
            } else if (event.key === Qt.Key_Space && (event.modifiers & Qt.ShiftModifier)) {
                tab.chooseTo(table.current)
                event.accepted = true
            } else if (event.key === Qt.Key_Home) {
                table.goTo(0)
                event.accepted = true
            } else if (event.key === Qt.Key_End) {
                table.goTo(tab.lines.length - 1)
                event.accepted = true
            } else if (event.key === Qt.Key_PageUp) {
                table.move(-10)
                event.accepted = true
            } else if (event.key === Qt.Key_PageDown) {
                table.move(10)
                event.accepted = true
            } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                if (tab.shown[table.current])
                    tab.openRow(tab.shown[table.current])
                event.accepted = true
            } else if (event.key === Qt.Key_Space) {
                if (tab.shown[table.current])
                    tab.toggle(tab.shown[table.current])
                event.accepted = true
            }
        }
        onActiveFocusChanged: {
            if (activeFocus && table.current >= tab.shown.length)
                table.current = Math.max(0, tab.shown.length - 1)
            // No row shown (every section closed): the keyboard on the first head.
            if (activeFocus && tab.shown.length === 0 && table.head === "" && tab.lines.length > 0)
                table.head = tab.lines[0].section.id
        }

        ColumnLayout {
            id: rowsColumn

            width: table.width
            spacing: 0

            Repeater {
                id: rowsRepeater

                model: tab.lines

                // A section's head (RulesSection.qml), or one rule: on a computer one line of five
                // columns, on a phone the same in two lines.
                delegate: ColumnLayout {
                    id: entry

                    required property var modelData
                    required property int index
                    readonly property bool isHead: entry.modelData.head === true
                    // Its head, when it is one.
                    readonly property var head: entry.isHead ? sectionHead : null

                    objectName: entry.isHead ? "rulesHead:" + entry.modelData.section.id : "rule:" + entry.modelData.row.id
                    Layout.fillWidth: true
                    spacing: 0

                    RulesSection {
                        id: sectionHead

                        visible: entry.isHead
                        sioul: tab.sioul
                        theme: tab.theme
                        narrow: tab.narrow
                        section: entry.isHead ? entry.modelData.section : ({ id: "", name: "" })
                        open: entry.isHead && tab.isOpen(entry.modelData.section.id)
                        count: entry.isHead ? tab.countIn(entry.modelData.section.id) : 0
                        off: entry.isHead ? tab.offIn(entry.modelData.section.id) : 0
                        matched: entry.isHead ? tab.matchedIn(entry.modelData.section.id) : -1
                        current: entry.isHead && table.head === entry.modelData.section.id && table.activeFocus
                        onToggled: {
                            table.head = sectionHead.section.id
                            tab.toggleSection(sectionHead.section.id)
                        }
                        onAlone: {
                            table.head = sectionHead.section.id
                            tab.openOnly(sectionHead.section.id)
                        }
                        onMenuAsked: (x, y) => {
                            table.head = sectionHead.section.id
                            tab.menuForHead(sectionHead.section, sectionHead, x, y)
                        }
                        // The feature's own switch, saved as Settings ▸ Features saves it; said on the status line.
                        onTurnOn: feature => tab.sioul.setSetting("features." + feature, JSON.stringify(true))
                    }

                    Rectangle {
                        id: line
                        objectName: "ruleLine"

                        readonly property var row: entry.isHead ? ({}) : entry.modelData.row
                        // Its place among the rows shown.
                        readonly property int index: entry.isHead ? -1 : entry.modelData.at
                        readonly property bool isCurrent: table.head === "" && table.current === line.index
                        readonly property bool on: line.row.on !== false
                        readonly property bool chosen: tab.selected[line.row.id] === true
                        // Just saved: tinted two seconds, then as any row; nothing moves.
                        readonly property bool landed: tab.tinted !== "" && tab.tinted === line.row.id
                        // The row above in its section: its When and its Then are not said again, unless
                        // the keyboard or the pointer is on this row (a screen reader always hears the
                        // whole sentence, below).
                        readonly property var above: entry.isHead ? null : tab.above(line.index)
                        readonly property bool whole: (line.isCurrent && table.activeFocus) || hover.hovered
                        readonly property string whenText: !line.whole && line.above !== null && line.above.when === line.row.when ? "" : line.row.when || ""
                        readonly property string thenText: !line.whole && line.above !== null && line.above.then === line.row.then ? "" : line.row.then || ""

                        visible: !entry.isHead
                        Layout.fillWidth: true
                        implicitHeight: lineColumn.implicitHeight + 2 * tab.theme.labelGap
                        radius: tab.theme.radius
                        color: line.landed ? Qt.alpha(tab.theme.selection, 0.35) : line.chosen || (line.isCurrent && table.activeFocus) ? tab.theme.chosenTint : hover.hovered ? tab.theme.hover : "transparent"
                        border.width: line.isCurrent && table.activeFocus ? 1 : 0
                        border.color: tab.theme.focusEdge
                        Accessible.role: Accessible.Row
                        Accessible.selectable: tab.selectable(line.row)
                        Accessible.selected: line.chosen
                        Accessible.name: line.row.sentence + (line.row.markText ? ". " + line.row.markText : "") + (line.on ? "" : ". " + tab.sioul.text("rules-off"))

                        HoverHandler {
                            id: hover

                            cursorShape: Qt.PointingHandCursor
                        }
                        TapHandler {
                            acceptedModifiers: Qt.NoModifier
                            onTapped: {
                                table.pick(line.index)
                                if (tab.chosen.length > 0 && tab.narrow)
                                    tab.choose(line.row, !line.chosen)
                                else
                                    tab.openRow(line.row)
                            }
                            // A long press: the row's menu, where the finger is.
                            onLongPressed: {
                                table.pick(line.index)
                                tab.menuFor(line.row, line, point.position.x, point.position.y)
                            }
                        }
                        // A right click: the row's menu.
                        TapHandler {
                            acceptedButtons: Qt.RightButton
                            onTapped: (point, button) => {
                                table.pick(line.index)
                                tab.menuFor(line.row, line, point.position.x, point.position.y)
                            }
                        }
                        // A click with Ctrl chooses this row or lets it go; with Shift, every row from the last chosen.
                        TapHandler {
                            acceptedModifiers: Qt.ControlModifier
                            onTapped: {
                                table.pick(line.index)
                                tab.choose(line.row, !line.chosen)
                            }
                        }
                        TapHandler {
                            acceptedModifiers: Qt.ShiftModifier
                            onTapped: {
                                table.pick(line.index)
                                tab.chooseTo(line.index)
                            }
                        }
                        // A line between rows.
                        Rectangle {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            height: 1
                            color: tab.theme.line
                        }

                        ColumnLayout {
                            id: lineColumn

                            x: 0
                            y: tab.theme.labelGap
                            width: line.width
                            spacing: 2

                            // A computer: the five columns.
                            RowLayout {
                                visible: !tab.narrow
                                Layout.fillWidth: true
                                spacing: tab.cellGap

                                Item {
                                    Layout.preferredWidth: tab.widthOf("on")
                                    Layout.alignment: Qt.AlignTop
                                    implicitHeight: wideSwitch.implicitHeight
                                    ToolTip.visible: switchHover.hovered
                                    ToolTip.text: tab.sioul.text(line.row.kind === "kept" ? "rules-switch-kept" : "rules-switch")
                                    ToolTip.delay: 400

                                    HoverHandler {
                                        id: switchHover
                                    }
                                    // Every row's state; one kept elsewhere greyed, switched where it is kept.
                                    Switch {
                                        id: wideSwitch

                                        objectName: "ruleSwitch"
                                        // Greyed where it is not pressed here (a rule kept elsewhere); none at all
                                        // for what is always on with nothing to set (its room kept).
                                        visible: line.row.fixed !== true
                                        opacity: enabled ? 1 : 0.45
                                        enabled: tab.canSwitch(line.row)
                                        focusPolicy: Qt.NoFocus
                                        checked: line.on
                                        Accessible.name: tab.switchText(line.row)
                                        onToggled: {
                                            table.pick(line.index)
                                            tab.toggle(line.row)
                                        }
                                    }
                                }
                                Label {
                                    objectName: "ruleWhen"
                                    Layout.preferredWidth: tab.widthOf("when")
                                    Layout.alignment: Qt.AlignTop
                                    text: line.whenText
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: line.on ? tab.theme.text : tab.theme.muted
                                }
                                Label {
                                    objectName: "ruleConditions"
                                    Layout.preferredWidth: tab.widthOf("conditions")
                                    Layout.alignment: Qt.AlignTop
                                    text: line.row.conditions || "—"
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: line.on ? tab.theme.text : tab.theme.muted
                                }
                                Label {
                                    objectName: "ruleThen"
                                    Layout.preferredWidth: tab.widthOf("then")
                                    Layout.alignment: Qt.AlignTop
                                    text: line.thenText
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: line.on ? tab.theme.text : tab.theme.muted
                                }
                                Label {
                                    objectName: "ruleMark"
                                    Layout.preferredWidth: tab.widthOf("mark")
                                    Layout.alignment: Qt.AlignTop
                                    horizontalAlignment: Text.AlignHCenter
                                    text: tab.glyph(line.row.mark)
                                    textFormat: Text.PlainText
                                    color: line.row.mark === "twin" ? tab.theme.warm : tab.theme.accent
                                    Accessible.name: line.row.markText || ""
                                    ToolTip.visible: markHover.hovered && text !== ""
                                    ToolTip.text: tab.theme.plain(line.row.markText || "")
                                    ToolTip.delay: 300

                                    HoverHandler {
                                        id: markHover
                                    }
                                }
                            }

                            // A phone: what happens and the mark, then its conditions and what it does.
                            RowLayout {
                                visible: tab.narrow
                                Layout.fillWidth: true
                                spacing: tab.theme.labelGap

                                // The check column: a row chosen for the bar's acts.
                                CheckBox {
                                    objectName: "ruleChoose"
                                    // A row that cannot be chosen keeps the column's room, so that every switch lines up.
                                    enabled: tab.selectable(line.row)
                                    opacity: enabled ? 1 : 0
                                    Accessible.ignored: !enabled
                                    Layout.alignment: Qt.AlignTop
                                    focusPolicy: Qt.NoFocus
                                    checked: line.chosen
                                    Accessible.name: tab.sioul.text("rules-select-row")
                                    onClicked: {
                                        table.pick(line.index)
                                        tab.choose(line.row, !line.chosen)
                                    }
                                }
                                Switch {
                                    objectName: "ruleSwitchNarrow"
                                    // Greyed where it is not pressed here (a rule kept elsewhere); none at all for
                                    // what is always on with nothing to set, its room kept so that the rows line up.
                                    opacity: line.row.fixed === true ? 0 : enabled ? 1 : 0.45
                                    Accessible.ignored: line.row.fixed === true
                                    enabled: tab.canSwitch(line.row)
                                    Layout.alignment: Qt.AlignTop
                                    focusPolicy: Qt.NoFocus
                                    checked: line.on
                                    Accessible.name: tab.switchText(line.row)
                                    onToggled: {
                                        table.pick(line.index)
                                        tab.toggle(line.row)
                                    }
                                }
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    // What the row leaves it: its words wrap, never widening the row.
                                    Layout.preferredWidth: 0
                                    spacing: 2

                                    // What happens, said once above the rows that share it.
                                    RowLayout {
                                        visible: line.whenText !== ""
                                        Layout.fillWidth: true
                                        spacing: tab.theme.labelGap

                                        Label {
                                            objectName: "ruleWhenNarrow"
                                            Layout.fillWidth: true
                                            Layout.preferredWidth: 0
                                            text: line.whenText
                                            textFormat: Text.PlainText
                                            wrapMode: Text.Wrap
                                            font.weight: Font.DemiBold
                                            color: line.on ? tab.theme.text : tab.theme.muted
                                        }
                                        Label {
                                            objectName: "ruleMarkNarrow"
                                            visible: text !== ""
                                            Layout.alignment: Qt.AlignTop
                                            text: tab.glyph(line.row.mark)
                                            textFormat: Text.PlainText
                                            color: line.row.mark === "twin" ? tab.theme.warm : tab.theme.accent
                                            Accessible.name: line.row.markText || ""
                                        }
                                    }
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: tab.theme.labelGap

                                        Label {
                                            objectName: "ruleWords"
                                            Layout.fillWidth: true
                                            Layout.preferredWidth: 0
                                            // What it does left out when the row above does the same.
                                            text: line.thenText === "" ? line.row.conditions || "—" : (line.row.conditions ? line.row.conditions + " → " : "") + line.thenText
                                            textFormat: Text.PlainText
                                            wrapMode: Text.Wrap
                                            font.pixelSize: 13
                                            lineHeight: 1.15
                                            color: line.on ? tab.theme.text : tab.theme.muted
                                        }
                                        // The mark, here when what happens is not said again above.
                                        Label {
                                            objectName: "ruleMarkWords"
                                            visible: line.whenText === "" && text !== ""
                                            Layout.alignment: Qt.AlignTop
                                            text: tab.glyph(line.row.mark)
                                            textFormat: Text.PlainText
                                            color: line.row.mark === "twin" ? tab.theme.warm : tab.theme.accent
                                            Accessible.ignored: true
                                        }
                                    }
                                }
                            }

                            // Why it cannot run, or that another rule does it already: under the row, whole.
                            Label {
                                objectName: "ruleProblem"
                                visible: text !== ""
                                Layout.fillWidth: true
                                Layout.leftMargin: tab.narrow ? 0 : tab.widthOf("on") + tab.cellGap
                                text: line.row.problem || ((line.row.mark === "twin" || line.row.mark === "agent") ? line.row.markText : "")
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                font.pixelSize: 13
                                color: tab.theme.warm
                            }
                        }
                    }
                }
            }
        }
    }

    // A section's head's menu: only this one open, all open, all closed; for a type, a new rule about it.
    SioulMenu {
        id: headMenu

        objectName: "rulesHeadMenu"

        property var section: null

        MenuItem {
            objectName: "rulesHeadOnly"
            text: tab.sioul.text("rules-head-only")
            onTriggered: tab.openOnly(headMenu.section.id)
        }
        MenuItem {
            objectName: "rulesHeadAll"
            text: tab.sioul.text("rules-open-all")
            onTriggered: tab.openAll(true)
        }
        MenuItem {
            objectName: "rulesHeadNone"
            text: tab.sioul.text("rules-close-all")
            onTriggered: tab.openAll(false)
        }
        MenuItem {
            objectName: "rulesHeadAdd"
            enabled: headMenu.section !== null && (headMenu.section.type || "") !== "" && !tab.view.readOnly
            height: enabled ? implicitHeight : 0
            visible: enabled
            text: tab.theme.plain(headMenu.section ? headMenu.section.add || "" : "")
            onTriggered: tab.addAbout(headMenu.section.type)
        }
    }

    // A row's menu: open it, turn it on or off, duplicate it, remove it (yours alone).
    SioulMenu {
        id: rowMenu

        objectName: "rulesRowMenu"

        property var row: null

        MenuItem {
            objectName: "rulesRowOpen"
            text: tab.sioul.text("rules-row-open")
            onTriggered: tab.openRow(rowMenu.row)
        }
        MenuItem {
            objectName: "rulesRowSwitch"
            enabled: rowMenu.row !== null && tab.canSwitch(rowMenu.row)
            text: tab.sioul.text(rowMenu.row && rowMenu.row.on !== false ? "rules-select-off" : "rules-select-on")
            onTriggered: tab.toggle(rowMenu.row)
        }
        MenuItem {
            objectName: "rulesRowDuplicate"
            // Never for what its module keeps on every device: its copy could never be saved.
            enabled: rowMenu.row !== null && rowMenu.row.unknown !== true && rowMenu.row.ownWay !== true && !tab.view.readOnly
            text: tab.sioul.text("rules-duplicate")
            onTriggered: tab.duplicateRow(rowMenu.row)
        }
        MenuItem {
            objectName: "rulesRowRemove"
            enabled: rowMenu.row !== null && rowMenu.row.kind === "own" && !tab.view.readOnly
            text: tab.sioul.text("ui-remove")
            onTriggered: tab.remove(rowMenu.row)
        }
    }

    Later {
        id: editorLater

        sourceComponent: Component {
            RuleEditor {
                sioul: tab.sioul
                theme: tab.theme
                onSaved: (id, section, said) => tab.landOn(id, section, said)
                onRemoveAsked: row => tab.remove(row)
                onDuplicateAsked: rule => Qt.callLater(() => tab.edit(rule))
            }
        }
    }

    // Removing a rule a newer Sioul wrote: asked once, since it cannot be put back.
    Later {
        id: confirmLater

        sourceComponent: Component {
            ConfirmDialog {
                sioul: tab.sioul
                theme: tab.theme
                onConfirmed: {
                    if (tab.removing.startsWith("[")) {
                        tab.sioul.removeRules(tab.removing)
                        tab.chooseNone()
                    } else {
                        tab.sioul.removeRule(tab.removing)
                    }
                    tab.removing = ""
                }
            }
        }
    }

    Timer {
        id: tintTimer

        interval: 2000
        onTriggered: tab.tinted = ""
    }

    Timer {
        interval: 2500
        repeat: true
        running: tab.visible
        onTriggered: tab.sioul.takePrivateRulePreviews()
    }

    SafeDialog {
        id: privatePreviewDialog

        objectName: "rulesPrivatePreview"
        modal: true
        // A pop-up is no item of the layout it is written in.
        width: Math.min(roomWidth, 720) // qmllint disable Quick.layout-positioning
        height: Math.min(roomHeight, 720) // qmllint disable Quick.layout-positioning
        title: tab.sioul.text("rules-private-preview-title")
        onClosed: {
            tab.privatePreview = null
            Qt.callLater(() => tab.showNextPrivatePreview())
        }

        header: DialogHead {
            sioul: tab.sioul
            theme: tab.theme
            title: privatePreviewDialog.title
            closes: false
        }

        contentItem: ScrollView {
            clip: true
            ScrollBar.vertical.policy: ScrollBar.AsNeeded

            ColumnLayout {
                width: privatePreviewDialog.width - 48
                spacing: tab.theme.rowGap

                Label {
                    objectName: "rulesPrivatePreviewIntro"
                    Layout.fillWidth: true
                    text: tab.sioul.text("rules-private-preview-intro")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.muted
                }
                Label {
                    visible: tab.privatePreview !== null
                    Layout.fillWidth: true
                    text: tab.privatePreview ? (tab.privatePreview.error || tab.privatePreview.text || "") : ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.privatePreview && tab.privatePreview.error ? tab.theme.warm : tab.theme.text
                }
                Label {
                    visible: tab.privatePreview !== null && !tab.privatePreview.error
                    objectName: "rulesPrivatePreviewChanged"
                    Layout.fillWidth: true
                    text: tab.sioul.text("rules-private-preview-changed")
                    font.weight: Font.DemiBold
                    color: tab.theme.text
                }
                Label {
                    visible: tab.privatePreview !== null && !tab.privatePreview.error && tab.privatePreview.changed.length === 0
                    Layout.fillWidth: true
                    text: tab.sioul.text("rules-private-preview-none")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.muted
                }
                Repeater {
                    model: tab.privatePreview && !tab.privatePreview.error ? tab.privatePreview.changed : []

                    delegate: Label {
                        required property var modelData

                        objectName: "rulesPrivateChanged:" + modelData.title
                        Layout.fillWidth: true
                        text: "•  " + modelData.title + " — " + modelData.does
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: tab.theme.text
                    }
                }
                Label {
                    visible: tab.privatePreview !== null && !tab.privatePreview.error
                    objectName: "rulesPrivatePreviewLeftAlone"
                    Layout.fillWidth: true
                    text: tab.sioul.text("rules-private-preview-left-alone")
                    font.weight: Font.DemiBold
                    color: tab.theme.text
                }
                Label {
                    visible: tab.privatePreview !== null && !tab.privatePreview.error && tab.privatePreview.leftAlone.length === 0
                    Layout.fillWidth: true
                    text: tab.sioul.text("rules-private-preview-none-left")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.theme.muted
                }
                Repeater {
                    model: tab.privatePreview && !tab.privatePreview.error ? tab.privatePreview.leftAlone : []

                    delegate: Label {
                        required property var modelData

                        objectName: "rulesPrivateLeftAlone:" + modelData.title
                        Layout.fillWidth: true
                        text: "•  " + modelData.title
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: tab.theme.muted
                    }
                }
            }
        }

        footer: DialogFoot {
            sioul: tab.sioul
            theme: tab.theme
            cancelText: tab.sioul.text("ui-close")
            onRejected: privatePreviewDialog.reject()
        }
    }
}
