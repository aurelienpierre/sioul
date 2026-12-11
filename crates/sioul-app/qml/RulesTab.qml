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
    // The words searched for, the "when" and the action the rows are narrowed to ("" any).
    property string query: ""
    property string whenFilter: ""
    property string thenFilter: ""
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
    // The local-only report (also exercised by the Rules page's test).
    readonly property var previewDialog: privatePreviewDialog

    // What happens and what is done, each once, for the filters: {id, name, available}.
    readonly property var triggers: tab.distinct("whenKey", "when", "whenOrder")
    readonly property var actions: tab.distinct("thenKey", "thenName", "thenName")
    // The rows the words and the filters keep, in the order chosen.
    readonly property var shown: {
        const words = tab.folded(tab.query.trim())
        const kept = (tab.view.rows || []).filter(r => (tab.whenFilter === "" || r.whenKey === tab.whenFilter) && (tab.thenFilter === "" || r.thenKey === tab.thenFilter) && (words === "" || tab.folded([r.sentence, r.when, r.conditions, r.then, r.markText].join(" ")).includes(words)))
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
        // Ties in what happens, then in the words: the same order every time.
        return kept.slice().sort((a, b) => way * by(a, b) || a.whenOrder - b.whenOrder || text(a.conditions, b.conditions) || text(a.then, b.then) || text(a.id, b.id))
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
        tab.findProject()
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
        const row = tab.shown[table.current]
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

    // A door from elsewhere: the rows narrowed to what happens (`when`, "" any) and to a few
    // words, or to one project's rules by its id (`project`), its name searched for once known.
    property string askedProject: ""
    function showDoor(when, words, project) {
        tab.whenFilter = when || ""
        tab.askedProject = project || ""
        tab.search(words || "")
        tab.findProject()
    }
    function search(words) {
        tab.query = words
        searchField.text = words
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

    Label {
        Layout.fillWidth: true
        Layout.maximumWidth: tab.theme.readable
        text: tab.sioul.text("rules-about")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 13
        lineHeight: 1.25
        color: tab.theme.muted
    }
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
            objectName: "rulesFilterWhen"
            sioul: tab.sioul
            theme: tab.theme
            width: tab.narrow ? tab.width : implicitWidth
            things: [{ id: "", name: tab.sioul.text("rules-filter-any-when"), available: true }].concat(tab.triggers)
            chosen: tab.whenFilter
            Accessible.name: tab.sioul.text("rules-filter-when")
            onPicked: id => tab.whenFilter = id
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
        visible: tab.view.rows.length > 0 && tab.shown.length === 0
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
        visible: tab.shown.length > 0
        Layout.fillWidth: true
        implicitHeight: rowsColumn.implicitHeight
        activeFocusOnTab: true
        Accessible.role: Accessible.Table
        Accessible.name: tab.sioul.text("ui-rules")
        Accessible.description: tab.sioul.text("rules-select-help")

        // The row the keyboard is on, by its place among the rows shown, and its rule.
        property int current: 0
        property string currentId: ""

        onCurrentChanged: table.currentId = tab.shown[table.current] ? tab.shown[table.current].id : ""

        // The rows moved: the keyboard on the same rule where it still shows, else within the rows.
        function follow() {
            const at = tab.shown.findIndex(r => r.id === table.currentId)
            table.current = at >= 0 ? at : Math.max(0, Math.min(tab.shown.length - 1, table.current))
            table.currentId = tab.shown[table.current] ? tab.shown[table.current].id : ""
        }

        // From the search field: the first row.
        function enter() {
            table.current = 0
            table.forceActiveFocus()
        }
        function move(by) {
            if (tab.shown.length === 0)
                return
            table.current = Math.max(0, Math.min(tab.shown.length - 1, table.current + by))
            Qt.callLater(() => tab.reveal(rowsRepeater.itemAt(table.current)))
        }

        // Shift with an arrow: the rows passed are chosen; Ctrl with an arrow: moves, the choice kept.
        function step(by, modifiers) {
            if (modifiers & Qt.ShiftModifier) {
                if (tab.anchorId === "" && tab.shown[table.current])
                    tab.anchorId = tab.shown[table.current].id
                table.move(by)
                tab.chooseTo(table.current)
            } else {
                table.move(by)
            }
        }
        Keys.onUpPressed: event => {
            if (table.current === 0 && !(event.modifiers & (Qt.ShiftModifier | Qt.ControlModifier)))
                searchField.forceActiveFocus()
            else
                table.step(-1, event.modifiers)
        }
        Keys.onDownPressed: event => table.step(1, event.modifiers)
        Keys.onEscapePressed: event => {
            event.accepted = tab.chosen.length > 0
            tab.chooseNone()
        }
        Keys.onPressed: event => {
            if (event.key === Qt.Key_Delete) {
                tab.removeCurrent()
                event.accepted = true
            } else if (event.key === Qt.Key_Menu || (event.key === Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier))) {
                const item = rowsRepeater.itemAt(table.current)
                if (item)
                    tab.menuFor(tab.shown[table.current], item, 24, item.height)
                event.accepted = true
            } else if (event.key === Qt.Key_Space && (event.modifiers & Qt.ControlModifier)) {
                const row = tab.shown[table.current]
                tab.choose(row, !(row && tab.selected[row.id]))
                event.accepted = true
            } else if (event.key === Qt.Key_Space && (event.modifiers & Qt.ShiftModifier)) {
                tab.chooseTo(table.current)
                event.accepted = true
            } else if (event.key === Qt.Key_Home) {
                table.move(-tab.shown.length)
                event.accepted = true
            } else if (event.key === Qt.Key_End) {
                table.move(tab.shown.length)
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
        }

        ColumnLayout {
            id: rowsColumn

            width: table.width
            spacing: 0

            Repeater {
                id: rowsRepeater

                model: tab.shown

                // One rule: on a computer one line of five columns, on a phone the same in two lines.
                delegate: Rectangle {
                    id: line

                    required property var modelData
                    required property int index
                    readonly property var row: line.modelData
                    readonly property bool isCurrent: table.current === line.index
                    readonly property bool on: line.row.on !== false
                    readonly property bool chosen: tab.selected[line.row.id] === true

                    objectName: "rule:" + line.row.id
                    Layout.fillWidth: true
                    implicitHeight: lineColumn.implicitHeight + 2 * tab.theme.labelGap
                    radius: tab.theme.radius
                    color: line.chosen || (line.isCurrent && table.activeFocus) ? tab.theme.chosenTint : hover.hovered ? tab.theme.hover : "transparent"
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
                            table.current = line.index
                            if (tab.chosen.length > 0 && tab.narrow)
                                tab.choose(line.row, !line.chosen)
                            else
                                tab.openRow(line.row)
                        }
                        // A long press: the row's menu, where the finger is.
                        onLongPressed: {
                            table.current = line.index
                            tab.menuFor(line.row, line, point.position.x, point.position.y)
                        }
                    }
                    // A right click: the row's menu.
                    TapHandler {
                        acceptedButtons: Qt.RightButton
                        onTapped: (point, button) => {
                            table.current = line.index
                            tab.menuFor(line.row, line, point.position.x, point.position.y)
                        }
                    }
                    // A click with Ctrl chooses this row or lets it go; with Shift, every row from the last chosen.
                    TapHandler {
                        acceptedModifiers: Qt.ControlModifier
                        onTapped: {
                            table.current = line.index
                            tab.choose(line.row, !line.chosen)
                        }
                    }
                    TapHandler {
                        acceptedModifiers: Qt.ShiftModifier
                        onTapped: {
                            table.current = line.index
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
                                        table.current = line.index
                                        tab.toggle(line.row)
                                    }
                                }
                            }
                            Label {
                                objectName: "ruleWhen"
                                Layout.preferredWidth: tab.widthOf("when")
                                Layout.alignment: Qt.AlignTop
                                text: line.row.when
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
                                text: line.row.then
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
                                    table.current = line.index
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
                                    table.current = line.index
                                    tab.toggle(line.row)
                                }
                            }
                            ColumnLayout {
                                Layout.fillWidth: true
                                // What the row leaves it: its words wrap, never widening the row.
                                Layout.preferredWidth: 0
                                spacing: 2

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: tab.theme.labelGap

                                    Label {
                                        Layout.fillWidth: true
                                        Layout.preferredWidth: 0
                                        text: line.row.when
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
                                Label {
                                    objectName: "ruleWords"
                                    Layout.fillWidth: true
                                    text: (line.row.conditions ? line.row.conditions + " → " : "") + line.row.then
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    font.pixelSize: 13
                                    lineHeight: 1.15
                                    color: line.on ? tab.theme.text : tab.theme.muted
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
                onSaved: tab.reload()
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
        interval: 2500
        repeat: true
        running: tab.visible
        onTriggered: tab.sioul.takePrivateRulePreviews()
    }

    SafeDialog {
        id: privatePreviewDialog

        objectName: "rulesPrivatePreview"
        modal: true
        width: Math.min(roomWidth, 720)
        height: Math.min(roomHeight, 720)
        title: tab.sioul.text("rules-private-preview-title")
        standardButtons: Dialog.Close
        onClosed: {
            tab.privatePreview = null
            Qt.callLater(() => tab.showNextPrivatePreview())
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
    }
}
