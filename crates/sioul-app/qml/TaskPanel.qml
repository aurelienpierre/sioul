// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One task, open on the right: its details first (its title, what to do
// with it now: start, done, not now; its steps, what it waits for and frees,
// its fields in words, its notes, everything tied to it), then "Edit" turns
// them into its form: every field, its dates, length, costs and gain, project
// and notes. Each change is saved as it is made: only the lines that changed
// are written. A task done asks, quietly, "How was it?".
//
// A new task opens here too, every field unfolded, its list and what it is
// for first, preset (`startNew`; the list decides who can see it), then its
// title: the fields are kept in the form until the title is given
// (Enter, or leaving the field: another field, ✕, Escape, Back); the task
// is made then, with all of them, and the panel goes on as any task's. Left
// with no title, nothing is made.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import com.aurelienpierre.sioul

Panel {
    id: panel

    required property var sioul
    required property var window
    property string uid: ""
    property var detail: null
    // The form as the panel last read or saved the task: each save says it, and
    // only what was changed since is written over the file as it is then (a
    // tick or a drag elsewhere meanwhile stays: `TaskEdit::changed_over`).
    property var readEdit: null
    property bool moreShown: false
    // The projects a task can belong to: [{id, title}].
    property var projects: []
    // The kinds of task, as you named them: {id, label}.
    property var kinds: []
    // Every tag in use, to choose one again.
    property var categories: []
    // A new task's form, not made yet: its title to give first.
    property bool making: false
    // A task's form, its fields open to change ("Edit" on its details).
    property bool editing: false
    // "How was it?" unfolded, on a task done: its fold's own state.
    property alias feltShown: feltFold.open
    // The task just made from the form: its form stays until it is read back.
    property string madeUid: ""
    // A new task's domain set by hand: a list chosen after no longer presets it.
    property bool areaByHand: false
    // Fields changed after the making, before the reading: saved once it is read.
    property bool unsaved: false
    readonly property var card: panel.detail ? panel.detail.card : null
    // Its line among what did not reach its server, read with its details; null when it has none.
    // (A page's stand-in for Sioul without it: none.)
    readonly property var refused: panel.uid !== "" && panel.detail !== null && typeof panel.sioul.refusedOf === "function" ? JSON.parse(panel.sioul.refusedOf("sioul:task/" + panel.uid) || "null") : null
    // Its writes under way or failed (backend `taskwrites`, `taskSaves`: {saving, problem,
    // failed, to}): every change is written off the window's thread, on the task's own line.
    readonly property var save: panel.uid !== "" && typeof panel.sioul.taskSaves === "string" && panel.sioul.taskSaves !== "" ? (JSON.parse(panel.sioul.taskSaves)[panel.uid] || null) : null
    readonly property bool saving: panel.save !== null && panel.save.saving === true
    // Written, or written and waiting for the plan that reads it (`settling`): the form keeps
    // what it asked, and no second order is sent; read again once its plan is published,
    // or at once after a failure, which shows the file as it is (review F1).
    readonly property bool busy: panel.saving || (panel.save !== null && panel.save.settling === true)
    onBusyChanged: {
        if (!panel.busy)
            panel.reload()
    }
    // The form of a task not read yet: new, or just made (`newTaskForm`, no card).
    readonly property bool fresh: panel.detail !== null && !panel.detail.card
    readonly property bool canEdit: panel.fresh || (panel.card !== null && !panel.card.read_only)
    // The form shows (a new task, one just made, or "Edit"); else its details.
    readonly property bool form: panel.making || panel.fresh || panel.editing
    readonly property bool done: panel.card !== null && (panel.card.status === "completed" || panel.card.status === "cancelled")
    // The four costs; the gain apart.
    readonly property var costs: ["cognitive", "emotional", "anxiety", "body"]
    // What its list does not keep (Google Tasks): greyed, never hidden.
    readonly property var limited: panel.detail && panel.detail.limited ? panel.detail.limited : []
    // The gap the next wait added takes, in minutes (the form's "Then wait"): 0, none;
    // in calendar months (`nextGapMonths`) when months are chosen, then 0 here.
    readonly property int nextGap: gapUnit.currentIndex === 2 ? 0 : gapCount.value * (gapUnit.currentIndex === 1 ? 7 : 1) * 1440
    readonly property int nextGapMonths: gapUnit.currentIndex === 2 ? gapCount.value : 0
    // Its natural width, which the page gives it beside the list (TasksPage.qml):
    // its fields at about 70 characters of the body font, a readable line, or
    // its tiles side by side, whichever is wider; no cap of its own
    // (docs/qt-quick.md, "An editing card's width").
    readonly property real naturalWidth: Math.ceil(Math.max(70 * body.averageCharacterWidth, ratingsTop.naturalWidth)) + panel.leftPadding + panel.rightPadding + 12
    // The costs' tiles (for the window's tests and pictures).
    readonly property alias costTiles: ratingsTop

    function keeps(field) {
        return panel.limited.indexOf(field) < 0
    }

    signal closed
    // Start chosen: the host starts the timer, and hands back what went wrong (`focusSaid`).
    signal focusRequested(string uid, int minutes)

    // The timer's start as Sioul answered it: what went wrong, said on the card
    // where Start was pressed; "" started (the focus panel shows at once), which
    // takes away only a refusal of an earlier Start, never another line still
    // to read (a change that could not be saved).
    property string startRefused: ""
    function focusSaid(said) {
        if (said) {
            error.text = said
            panel.startRefused = said
        } else if (error.text === panel.startRefused) {
            error.text = ""
        }
        if (!said)
            panel.startRefused = ""
    }
    // A new task made from the form, once its title was given.
    signal made(string uid)

    function reload() {
        if (panel.uid === "") {
            if (!panel.making)
                panel.detail = null
            return
        }
        // Its changes still being written or read: the form stays as kept; read once they are (`onBusyChanged`).
        if (panel.busy)
            return
        const text = panel.sioul.task(panel.uid)
        if (text === "")
            return
        const read = JSON.parse(text)
        // Changed while it was being read: saved over what was read, and shown as changed.
        if (panel.unsaved && panel.fresh) {
            panel.unsaved = false
            panel.sioul.saveTaskApart(panel.uid, JSON.stringify(Object.assign({}, panel.detail.edit, { read: read.edit })))
            read.edit = panel.detail.edit
        }
        panel.detail = read
        panel.readEdit = read.edit
    }

    // A new task's form: blank, or what Add ▾ makes from `source` (a card's
    // {uri, key, start}: its title, its tie). Returns what went wrong, else "".
    function startNew(source) {
        const blank = JSON.parse(panel.sioul.newTaskForm(source ? source.uri || "" : "", source ? source.key || "" : "", source ? source.start || 0 : 0, ""))
        if (blank.error)
            return blank.error
        if (panel.uid !== "")
            panel.uid = ""
        panel.madeUid = ""
        panel.unsaved = false
        panel.areaByHand = false
        panel.making = true
        panel.detail = blank
        panel.moreShown = true
        panel.rebind()
        error.text = ""
        scroll.contentItem.contentY = 0
        title.forceActiveFocus()
        title.selectAll()
        return ""
    }

    // A new task whose making failed (its list gone): its order set aside, its form again with
    // its fields, to choose a list; the card host starts the form (`remakeAsked`).
    signal remakeAsked(var edit)
    function makeAgain() {
        const edit = Object.assign({}, panel.detail.edit)
        panel.sioul.setAsideTaskSave(panel.uid)
        panel.remakeAsked(edit)
    }

    // A new task's form given back its fields (`makeAgain`): its list as the form starts, chosen again.
    function restoreEdit(edit) {
        if (!panel.making || !panel.detail)
            return
        title.text = edit.title || ""
        panel.areaByHand = true
        panel.hold(Object.assign({}, panel.detail.edit, edit))
    }

    // The title given: the task made from the form, in the list chosen. The
    // panel then goes on as any task's (the page opens it: `made`).
    function make() {
        const given = title.text.trim()
        if (!panel.making || given === "" || !panel.detail)
            return
        const edit = Object.assign({}, panel.detail.edit, { title: given })
        // Refused at once when it cannot be made; else its UID at once, written on its own line.
        const answer = JSON.parse(panel.sioul.makeTask(JSON.stringify(edit), panel.detail.list || ""))
        if (answer.error) {
            error.text = answer.error
            return
        }
        error.text = ""
        panel.making = false
        panel.editing = true
        panel.madeUid = answer.uid
        panel.detail = Object.assign({}, panel.detail, { edit: edit })
        panel.made(answer.uid)
    }

    // The form left (closed, another task opened): a title typed makes the
    // task, as leaving its field does; the panel does not go on with it.
    function leave() {
        if (panel.making && title.text.trim() !== "") {
            panel.make()
            panel.madeUid = ""
        }
        panel.making = false
    }

    // The field you are typing in (the title, the notes), saved now: the card
    // goes to another task, whose read takes the field away before its own
    // editingFinished could save it (review of 590eb18, later 9).
    function commit() {
        if (panel.making || !panel.detail)
            return
        if (title.activeFocus && title.text.trim() !== "" && title.text !== panel.detail.edit.title)
            panel.change("title", title.text.trim())
        else if (taskNotes.activeFocus && taskNotes.visible && taskNotes.text !== panel.detail.edit.notes)
            panel.change("notes", taskNotes.text)
    }

    // For the window's tests: the title typed (or the one given kept), then confirmed.
    function confirmTitle(text) {
        if (text) {
            title.clear()
            title.insert(0, text)
        }
        panel.make()
    }

    // For the window's pictures: the costs and the gain in view.
    function showRatings() {
        panel.moreShown = true
        const top = ratingsTop.mapToItem(column, 0, 0).y
        scroll.contentItem.contentY = Math.max(0, Math.min(top - 12, column.height - scroll.height))
    }

    // For the window's tests: a rating given as by hand.
    function rate(name, value) {
        panel.changeRating(name, value)
    }

    // For the window's tests: "Do at…" opened; then a time given there, as by hand
    // ("2026-10-06T16:00", minutes): it says what went wrong, else "".
    function askDoAt() {
        doAt.now().ask()
    }

    function pinAt(at, minutes) {
        doAt.close()
        return panel.sioul.pinTask(panel.uid, at, minutes)
    }

    // The fields whose own editing undoes their binding, bound again to the task shown.
    function rebind() {
        // A tag being chosen belongs to the task it was chosen for.
        newTag.currentIndex = -1
        newTag.editText = ""
        title.text = Qt.binding(() => panel.detail ? panel.detail.edit.title : "")
        startField.date = Qt.binding(() => panel.detail ? panel.detail.edit.start.slice(0, 10) : "")
        dueField.date = Qt.binding(() => panel.detail ? panel.detail.edit.due.slice(0, 10) : "")
        dueHour.text = Qt.binding(() => panel.detail ? panel.detail.edit.due.slice(11, 16) : "")
    }

    // The date asked as its two fields say it: "2026-10-30", or with its hour
    // "2026-10-30T16:00"; "" without a day. An hour that does not read whole adds nothing.
    function dueOf(day, hour) {
        const date = day.replace(/[-_ ]/g, "") === "" ? "" : day
        return date !== "" && panel.hourReads(hour) ? date + "T" + hour : date
    }

    function hourReads(hour) {
        return /^([01][0-9]|2[0-3]):[0-5][0-9]$/.test(hour)
    }

    // The form's own copy changed: a task not made yet, or not read yet. What
    // is typed in the title stays typed.
    function hold(edit, more) {
        if (panel.making)
            edit.title = title.text
        panel.detail = Object.assign({}, panel.detail, { edit: edit }, more || {})
        if (panel.uid !== "")
            panel.unsaved = true
    }

    // A new task's list, chosen before it is made: what that list keeps, greyed or not.
    function chooseList(id) {
        const blank = JSON.parse(panel.sioul.newTaskForm("", "", 0, id))
        if (blank.error)
            return
        const edit = Object.assign({}, panel.detail.edit)
        // Google Tasks discards the hour of a date (`capabilities::task_fields_lost`).
        if (blank.limited && blank.limited.indexOf("due_hour") >= 0)
            edit.due = edit.due.slice(0, 10)
        // What it is for follows the list chosen, unless set by hand (the list decides who sees it),
        // or said by its project or its tags, which it follows (review F8).
        const tagged = panel.detail.area_from === "tags"
        if (!panel.areaByHand && !tagged)
            edit.area = blank.edit.area
        panel.hold(edit, tagged ? { list: blank.list, limited: blank.limited } : { list: blank.list, limited: blank.limited, area_preset: blank.area_preset, area_how: blank.area_how, area_from: blank.area_from })
    }

    // What it waits for, in the form of a task not read yet; with a gap in
    // minutes, or in calendar months (`months`), written in the task waited
    // for once this one is (work.rs, `write_gaps`).
    function waitFor(other, otherTitle, wait, gap, months) {
        const edit = Object.assign({}, panel.detail.edit)
        edit.waits_for = edit.waits_for.filter(u => u !== other).concat(wait ? [other] : [])
        const gaps = Object.assign({}, edit.wait_gaps || {})
        const inMonths = Object.assign({}, edit.wait_months || {})
        delete gaps[other]
        delete inMonths[other]
        if (wait && months > 0)
            inMonths[other] = months
        else if (wait && gap > 0)
            gaps[other] = gap
        edit.wait_gaps = gaps
        edit.wait_months = inMonths
        const shown = panel.detail.waits_for.filter(w => w[0] !== other).concat(wait ? [[other, otherTitle, panel.gapWords(wait ? gap : 0, wait ? months : 0)]] : [])
        panel.hold(edit, { waits_for: shown })
    }

    // A wait's gap in words, as the details say it (taskview.rs, `gap_words`):
    // "two weeks after it", "two months after it" (calendar months).
    function gapWords(minutes, months) {
        if (months > 0)
            return panel.sioul.textCounted("task-waits-after-months", months)
        if (!(minutes > 0))
            return ""
        if (minutes % (7 * 1440) === 0)
            return panel.sioul.textCounted("task-waits-after-weeks", minutes / (7 * 1440))
        if (minutes % 1440 === 0)
            return panel.sioul.textCounted("task-waits-after-days", minutes / 1440)
        return panel.sioul.textCounted("task-waits-after-hours", Math.ceil(minutes / 60))
    }

    // Into another list: asked first when it would not keep everything.
    function moveTo(list, confirmed) {
        const answer = JSON.parse(panel.sioul.moveTask(panel.uid, list.id, confirmed))
        if (answer.losses) {
            moveAsk.list = list
            moveAsk.ask(list.name, panel.sioul.textArgs("task-move-ask", JSON.stringify({ place: list.name, list: answer.losses.join(", ") })), panel.sioul.text("move-anyway"))
            return
        }
        if (answer.error)
            error.text = answer.error
        else
            panel.reload()
    }

    // A box of its notes ticked (docs/tasks.md, "Checklists"): shown at once, its
    // notes as the tick leaves them in the card's own copy, then written off the
    // window's thread on the task's own line (`tickItem`), said with Undo. Only
    // its cards read it again once written (`onItemChanged`): no list, plan or
    // agenda is made again for it. Not written: the task read again from its
    // file puts the box back, and the line under its title says why.
    function tick(line, state) {
        if (!panel.detail || !panel.canEdit || panel.fresh)
            return
        const after = JSON.parse(panel.sioul.tickedNotes(panel.detail.edit.notes, line, state) || "{}")
        if (after.error !== undefined || after.notes === undefined) {
            error.text = after.error || ""
            return
        }
        panel.detail = Object.assign({}, panel.detail, { edit: Object.assign({}, panel.detail.edit, { notes: after.notes }) })
        // A form's save after it writes only what the form changed: never these notes back.
        if (panel.readEdit)
            panel.readEdit = Object.assign({}, panel.readEdit, { notes: after.notes })
        error.text = panel.sioul.tickItem("task", panel.uid, line, after.mark, after.words)
    }

    // Saves the form with one field changed; a task not made or not read yet keeps it in its form.
    function change(field, value) {
        if (!panel.detail || !panel.canEdit)
            return
        const edit = Object.assign({}, panel.detail.edit)
        edit[field] = value
        if (panel.fresh) {
            panel.hold(edit)
            return
        }
        // A date asked its start would make refused: said at once, nothing written (the field keeps what was typed).
        if (field === "start" || field === "due") {
            const refused = panel.sioul.taskDatesRefusal(edit.start, edit.due)
            if (refused !== "") {
                error.text = refused
                return
            }
        }
        // Written on its own line, off the window's thread: what fails is said under the title's
        // actions (`save`), and the task read again once its line ends (`onSavingChanged`).
        panel.sioul.saveTaskApart(panel.uid, JSON.stringify(Object.assign({}, edit, { read: panel.readEdit || panel.detail.edit })))
        error.text = ""
        // Kept as saved until it is read again: a second change at once (two
        // ratings given in a breath) goes on from this one, not from before it.
        panel.detail = Object.assign({}, panel.detail, { edit: edit })
        panel.readEdit = edit
    }

    readonly property var marginMinutes: [0, 5, 10, 15, 20, 30, 45, 60, 90, 120]

    // The time kept before or after it, saved.
    function changeMargin(side, minutes) {
        const margins = Object.assign({ before: 0, after: 0 }, panel.detail.edit.margins)
        margins[side] = minutes
        panel.change("margins", margins)
    }

    // A cost or the gain, 0 to 10; null when unsaid.
    function rating(name) {
        const value = panel.detail && panel.detail.edit.demands ? panel.detail.edit.demands[name] : null
        return value === undefined ? null : value
    }

    function changeRating(name, value) {
        const demands = Object.assign({ cognitive: null, emotional: null, anxiety: null, body: null, gain: null }, panel.detail.edit.demands)
        demands[name] = value
        panel.change("demands", demands)
    }

    // Several at once ("Looks right": what was felt before, for what was unsaid), in one save.
    function changeRatings(values) {
        const demands = Object.assign({ cognitive: null, emotional: null, anxiety: null, body: null, gain: null }, panel.detail.edit.demands, values)
        panel.change("demands", demands)
    }

    // What it takes, from its ratings once a cost is said (the plan's rule,
    // docs/tasks.md): light up to 3, the usual from 4 to 6, heavy from 7; it
    // gives back with a gain of 5 or more and no cost above 3. "" when no cost
    // is said: then it is chosen.
    function level() {
        const said = panel.costs.map(n => panel.rating(n)).filter(v => v !== null)
        if (said.length === 0)
            return ""
        const top = Math.max(...said)
        const gain = panel.rating("gain")
        if (gain !== null && gain >= 5 && top <= 3)
            return "rest"
        return top <= 3 ? "light" : top <= 6 ? "usual" : "heavy"
    }

    // A day as words: "Thursday 8 October".
    function dayText(text) {
        const day = new Date(text.slice(0, 10) + "T12:00:00")
        return isNaN(day.getTime()) ? text : day.toLocaleDateString(panel.window.sioulLocale, "dddd d MMMM")
    }

    // Its fields in words, for its details: only what is said; the date asked,
    // the length and what it waits for are said above, as the plan words them.
    function facts() {
        if (!panel.detail || !panel.detail.edit)
            return []
        const e = panel.detail.edit
        const rows = []
        const add = (key, value) => {
            if (value !== "" && value !== null && value !== undefined)
                rows.push({ label: panel.sioul.text(key), value: String(value) })
        }
        add("task-field-start", e.start ? panel.dayText(e.start) : "")
        if (e.margins && e.margins.before > 0)
            add("task-field-before", panel.minutesText(e.margins.before))
        if (e.margins && e.margins.after > 0)
            add("task-field-after", panel.minutesText(e.margins.after))
        // Each cost said, as its tile says it: "Worry: 7, very hard".
        for (const name of panel.costs.concat(["gain"])) {
            const value = panel.rating(name)
            if (value !== null)
                rows.push({ label: ratingsTop.title(name), value: value + ", " + ratingsTop.word(name, value) })
        }
        const level = panel.level()
        if (level !== "")
            add("task-field-energy", panel.sioul.textWith("task-energy-computed", "level", panel.sioul.text("task-energy-" + level)))
        else if (e.energy)
            add("task-field-energy", panel.sioul.text("task-energy-" + e.energy))
        const project = e.projects && e.projects.length > 0 ? panel.projects.find(c => c.id === e.projects[0]) : null
        add("task-field-project", project ? project.title : (e.projects && e.projects.length > 0 ? e.projects[0] : ""))
        add("task-field-billable", e.billable === true ? panel.sioul.text("task-billable-yes") : e.billable === false ? panel.sioul.text("task-billable-no") : "")
        const kind = e.kind ? panel.kinds.find(k => k.id === e.kind) : null
        add("task-kind", kind ? kind.label : (e.kind || ""))
        add("task-field-area", e.area ? e.area.split("+").map(a => panel.sioul.text("area-" + a)).join(", ") : "")
        if (e.office_hours)
            add("task-office-hours", e.office_times || (panel.detail.office && panel.detail.office.from === "card" ? panel.detail.office.name : panel.sioul.text("task-office-usual-short")))
        add("task-field-repeat", e.repeat ? panel.sioul.text("repeat-" + e.repeat) : "")
        const list = panel.detail.lists ? panel.detail.lists.find(l => l.id === panel.detail.list) : null
        add("task-field-list", list ? list.name : "")
        // The supplies it plans to use (docs/supplies.md); done, its section says what it used.
        if (!panel.done && panel.detail.supplies && panel.detail.supplies.planned.length > 0)
            add("supplies-section", panel.detail.supplies.planned.map(p => p.text).join(", "))
        return rows
    }

    // An instant (ms) as a date whose own clock reads the time zone Sioul shows
    // (`zone::current`, Settings ▸ Hours ▸ Time zone; `zoneOffset`, JavaScript's own offset back).
    function wall(ms) {
        return new Date(ms + (typeof panel.sioul.zoneOffset === "function" ? panel.sioul.zoneOffset(ms / 1000) + new Date(ms).getTimezoneOffset() * 60000 : 0))
    }

    // Today, as the backend dates what is felt: "2026-10-06".
    function today() {
        const d = panel.wall(Date.now())
        const pad = n => n < 10 ? "0" + n : String(n)
        return d.getFullYear() + "-" + pad(d.getMonth() + 1) + "-" + pad(d.getDate())
    }

    // Today's "How was it?" as kept so far; null when none today (an older turn's stays out).
    function feltToday() {
        if (!panel.detail || !panel.detail.edit || !panel.detail.edit.felt)
            return null
        return panel.detail.felt_on === panel.today() ? panel.detail.edit.felt : null
    }

    // How it was, kept as felt (only that, read from the file itself: what
    // else the task says is left as it is on disk).
    function keepFelt(values) {
        const said = panel.sioul.setFelt(panel.uid, JSON.stringify(values))
        if (said !== "") {
            error.text = said
            return
        }
        error.text = ""
        panel.detail = Object.assign({}, panel.detail, { edit: Object.assign({}, panel.detail.edit, { felt: values }), felt_on: panel.today() })
    }

    function minutesText(m) {
        if (m === 0)
            return "—"
        if (m < 60)
            return m + " min"
        return Math.floor(m / 60) + " h" + (m % 60 ? " " + (m % 60 < 10 ? "0" : "") + m % 60 : "")
    }

    function addStep() {
        panel.editing = true
        panel.moreShown = false
        steps.focusLine()
    }

    // Its steps in their order (docs/tasks.md, "Steps in order"): one dragged
    // with a mouse in the form, the step it is dropped before ("": after
    // them all); moved by its menu, or Alt+↑ and Alt+↓.
    property string dragStep: ""
    property string dropBefore: ""
    // The step whose menu is open, by its place; the one to give the keys back to once read again.
    property int menuStep: -1
    property string focusStep: ""
    readonly property bool canMoveSteps: panel.canEdit && panel.detail !== null && panel.detail.steps.length > 1

    // Its steps still open, in their order.
    function openSteps() {
        return (panel.detail ? panel.detail.steps : []).filter(s => s.status !== "completed" && s.status !== "cancelled")
    }

    // Its open steps as a sequence to go through step by step (RoutinePanel.qml): each
    // without minutes, so without a timer, each opening its step; nothing written.
    function stepByStep() {
        return { id: "task:" + panel.uid, title: panel.card !== null ? panel.card.title : "", auto: false, step: panel.openSteps().map(s => ({ title: s.title, minutes: 0, open: "sioul:task/" + s.uid })) }
    }

    // The step a drop at this height of the window comes before: the first
    // whose middle is below it; "" after them all.
    function stepAt(sceneY) {
        const list = panel.detail ? panel.detail.steps : []
        for (let k = 0; k < stepRows.count && k < list.length; ++k) {
            const item = stepRows.itemAt(k)
            if (item !== null && sceneY < item.mapToItem(null, 0, item.height / 2).y)
                return list[k].uid
        }
        return ""
    }

    function moveStep(uid, before) {
        const problem = panel.sioul.moveStep(uid, before)
        error.text = problem
        return problem === ""
    }

    function dropStep() {
        const moved = panel.dragStep
        const before = panel.dropBefore
        panel.dragStep = ""
        panel.dropBefore = ""
        if (moved !== "" && before !== moved)
            panel.moveStep(moved, before)
    }

    // The menu of the step at `index` (a right click, a long press; the window's pictures).
    function showStepMenu(index) {
        panel.menuStep = index
        stepMenu.now().popup()
    }

    // A change of a composed task that asks first (what it would lose): its
    // sentence, and what goes on when asked again; null when none waits.
    property var composedAsk: null

    // A composed task's change done ({"uid"}, {"error"}, {"losses", "said"}):
    // an error said, a question asked with `again` to go on.
    function composed(answer, again) {
        const read = JSON.parse(answer || "{}")
        panel.composedAsk = read.losses ? { said: read.said, again: again } : null
        error.text = read.error || ""
        return !read.error && !read.losses
    }

    // This task a step of `bigger` ("": a task of its own again).
    function makeStepOf(bigger) {
        const uid = panel.uid
        panel.composed(panel.sioul.makeStepOf(uid, bigger, false), () => panel.composed(panel.sioul.makeStepOf(uid, bigger, true), null))
    }

    // A step of this task folded into its list.
    function foldStep(uid) {
        panel.composed(panel.sioul.foldStep(uid, false), () => panel.composed(panel.sioul.foldStep(uid, true), null))
    }

    // "Make it a step of…" from a list's menu: its form, the field to find the bigger task.
    function askStepOf() {
        panel.editing = true
        stepOf.forceActiveFocus()
    }

    // The steps' menu, made (the window's pictures).
    function stepMenuItem() {
        return stepMenu.now()
    }

    // The step at `index` one place earlier (by -1) or later (by 1).
    function shiftStep(index, by) {
        const list = panel.detail ? panel.detail.steps : []
        const target = index + by
        if (!panel.canMoveSteps || index < 0 || index >= list.length || target < 0 || target >= list.length || list[index].read_only)
            return
        // Earlier: before the one above it; later: before the one after the next, or last.
        const before = by < 0 ? list[target].uid : (target + 1 < list.length ? list[target + 1].uid : "")
        if (panel.moveStep(list[index].uid, before))
            panel.focusStep = list[index].uid
    }

    onUidChanged: {
        // The task just made from the form: the form stays as it is until the task is read.
        if (panel.uid !== "" && panel.uid === panel.madeUid) {
            panel.madeUid = ""
            panel.reload()
            return
        }
        panel.madeUid = ""
        panel.making = false
        panel.editing = false
        panel.feltShown = false
        panel.unsaved = false
        panel.detail = null
        panel.moreShown = false
        panel.reload()
        panel.rebind()
    }

    Connections {
        target: panel.sioul
        function onTasksChanged() {
            panel.reload()
        }
    }
    // A new reading in place (`ties_read`, said with each plan, the first one too): what was
    // looked for before it found nothing on the window's thread (`work::loaded` reads nothing
    // there), so it is looked for again; no list opened that was not.
    Connections {
        target: panel.sioul
        ignoreUnknownSignals: true
        function onTiesRead() {
            if (appointmentOf.text.trim() !== "")
                appointmentOf.matches = JSON.parse(panel.sioul.searchThings(appointmentOf.text, "occurrence", "") || "[]")
            if (stepOf.text.trim() !== "")
                stepOf.matches = JSON.parse(panel.sioul.searchTasks(stepOf.text, panel.uid) || "[]")
            if (waitsFor.text.trim() !== "")
                waitsFor.matches = JSON.parse(panel.sioul.searchTasks(waitsFor.text, panel.uid) || "[]")
        }
    }
    // This task written, here or by another program (an agent, a sync, a box of its
    // notes ticked): read again, whatever the lists show (`items_changed`; `[]` for every item).
    Connections {
        target: panel.sioul
        ignoreUnknownSignals: true
        function onItemsChanged(kind, keys) {
            if (kind !== "calendars" || panel.uid === "")
                return
            const named = JSON.parse(keys || "[]")
            if (named.length === 0 || named.indexOf(panel.uid) >= 0)
                panel.reload()
        }
    }

    FontMetrics {
        id: body

        font: panel.font
    }

    ScrollView {
        id: scroll

        anchors.fill: parent
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            id: column

            width: scroll.availableWidth
            spacing: 10

            // Not on its server yet (docs/client.md, "What did not reach its server"): one calm
            // line, and Why, its card with the cause and the ways out (RefusedCard.qml).
            RowLayout {
                objectName: "taskRefused"
                visible: !panel.making && panel.refused !== null
                Layout.fillWidth: true
                spacing: 6

                Label {
                    text: panel.sioul.text("refused-item-line") + "  ·"
                    textFormat: Text.PlainText
                    color: panel.theme.muted
                }
                Link {
                    objectName: "taskRefusedWhy"
                    theme: panel.theme
                    text: panel.sioul.text("refused-item-why")
                    onActivated: refusedCard.now().showEntry(panel.refused)
                }
                Item {
                    Layout.fillWidth: true
                }
            }

            // Where it goes and what it is for, first (the test report of 30 November 2026): the list
            // decides who can see it, a list being shareable; what it is for, the hours it comes in.
            // The card's ✕ at the top right (CardClose.qml): beside these in the form, else beside its title.
            RowLayout {
                visible: panel.form && panel.detail !== null
                Layout.fillWidth: true
                spacing: 8

                GridLayout {
                    id: placeGrid

                    objectName: "taskPlace"
                    visible: panel.form && panel.detail !== null
                    Layout.fillWidth: true
                    columns: 2
                    columnSpacing: 10
                    rowSpacing: 6

                    Label {
                        text: panel.sioul.text("task-field-list")
                        color: panel.theme.muted
                        Layout.maximumWidth: 120
                        Layout.alignment: Qt.AlignLeft | Qt.AlignVCenter
                        wrapMode: Text.Wrap
                    }
                    // Another list moves it there, its steps with it; a calendar that keeps
                    // no task is shown greyed, with why.
                    PlainComboBox {
                        id: listChoice

                        readonly property var choices: panel.detail ? panel.detail.lists : []

                        objectName: "taskList"
                        Layout.fillWidth: true
                        // A task just made moves once it is read (a moment).
                        enabled: panel.canEdit && (panel.making || !panel.fresh)
                        model: choices.map(l => panel.theme.plain(l.tasks ? l.name : l.name + "  ·  " + panel.sioul.text("task-list-greyed")))
                        currentIndex: panel.detail ? Math.max(0, choices.findIndex(l => l.id === panel.detail.list)) : 0
                        // Where each is kept, its icon beside it: this device only, or a server.
                        whereKept: choices.map(l => l.kept || null)
                        onActivated: index => {
                            const list = listChoice.choices[index]
                            if (!list.tasks || list.id === panel.detail.list) {
                                listChoice.currentIndex = Math.max(0, listChoice.choices.findIndex(l => l.id === panel.detail.list))
                                return
                            }
                            // A new task is made there, once it has its title.
                            if (panel.making)
                                panel.chooseList(list.id)
                            else
                                panel.moveTo(list, false)
                        }

                        delegate: ItemDelegate {
                            required property var modelData
                            required property int index

                            width: listChoice.width
                            text: panel.theme.plain(modelData.replace(/&/g, "&&"))
                            enabled: listChoice.choices[index] ? listChoice.choices[index].tasks : true
                            highlighted: listChoice.highlightedIndex === index
                            // Where it is kept, before it (PlainComboBox's `whereKept`).
                            icon.name: listChoice.whereKept[index] ? (listChoice.whereKept[index].here ? "drive-harddisk" : "folder-cloud") : ""
                            icon.color: panel.theme.text
                            Accessible.description: listChoice.whereKept[index] ? listChoice.whereKept[index].words : ""
                        }
                    }
                    // What it is for: the hours it comes in (docs/areas.md). A new task's, preset
                    // from the hours and its list (`area_preset`) and said so, until set by hand;
                    // a task's with none of its own shows what its tags say, faintly.
                    Label {
                        text: panel.sioul.text("task-field-area")
                        color: panel.theme.muted
                        Layout.maximumWidth: 120
                        Layout.alignment: Qt.AlignLeft | Qt.AlignTop
                        Layout.topMargin: 10
                        wrapMode: Text.Wrap
                    }
                    Flow {
                        id: taskArea

                        readonly property string own: panel.detail !== null ? (panel.detail.edit.area || "") : ""
                        readonly property var on: (taskArea.own !== "" ? taskArea.own : (panel.detail !== null ? panel.detail.area_tags : "")).split("+")

                        objectName: "taskArea"
                        Layout.fillWidth: true
                        enabled: panel.canEdit
                        spacing: 4

                        Repeater {
                            model: ["work", "admin", "leisure"]

                            delegate: CheckBox {
                                required property string modelData

                                objectName: "taskArea:" + modelData
                                text: panel.sioul.text("area-" + modelData)
                                checked: taskArea.on.indexOf(modelData) >= 0
                                // Faint only on a task made whose domain its tags give; never on a new task's form,
                                // a blank profile's included (review F7).
                                opacity: taskArea.own === "" && !panel.fresh ? 0.6 : 1
                                onToggled: {
                                    const was = taskArea.on
                                    // Set by hand: a list chosen next no longer presets it.
                                    panel.areaByHand = true
                                    panel.change("area", ["work", "admin", "leisure"].filter(a => a === modelData ? checked : was.indexOf(a) >= 0).join("+"))
                                }
                            }
                        }
                        Label {
                            visible: taskArea.own === ""
                            text: panel.sioul.text("task-area-tags")
                            font.pixelSize: 12
                            color: panel.theme.muted
                        }
                        // Preset, and why: the list decides who can see the task.
                        CopyText {
                            objectName: "taskAreaPreset"
                            sioul: panel.sioul
                            theme: panel.theme
                            activeFocusOnTab: false
                            copyButton: false
                            visible: panel.fresh && (panel.detail.area_preset === true || panel.detail.area_from === "tags") && !panel.areaByHand
                            width: taskArea.width
                            text: panel.sioul.text(panel.detail && panel.detail.area_from === "tags" ? "task-new-area-said-tags" : panel.detail && panel.detail.area_how === "list" ? "task-new-area-said-list" : "task-new-area-said")
                            wrapMode: TextEdit.Wrap
                            font.pixelSize: 12
                            color: panel.theme.muted
                        }
                    }
                }
                CardClose {
                    Layout.alignment: Qt.AlignTop
                    sioul: panel.sioul
                    theme: panel.theme
                    onClicked: panel.closed()
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                TextField {
                    id: title

                    objectName: "taskTitle"
                    visible: panel.form
                    // Its own width, not its wrapped text's: the column gives it the rest
                    // (the text's width would follow the width it sets, a binding loop).
                    implicitWidth: 120
                    Layout.fillWidth: true
                    // Its own title as it was given (or kept, just saved); "Untitled" when it has none.
                    text: panel.detail ? panel.detail.edit.title : ""
                    readOnly: !panel.canEdit
                    placeholderText: panel.theme.plain(panel.making ? panel.sioul.text("task-new-title") : panel.card ? panel.card.title : "")
                    font.pixelSize: 20
                    wrapMode: TextInput.Wrap
                    // Like every field, a border: light, darker when it has the focus.
                    background: Rectangle {
                        color: panel.theme.field
                        radius: panel.theme.radius
                        border.color: title.activeFocus ? panel.theme.focusEdge : panel.theme.edge
                        border.width: title.activeFocus ? 2 : 1
                    }
                    Accessible.name: panel.making ? panel.sioul.text("task-new-title") : panel.sioul.text("task-title")
                    // A new task is made as its title is given; a task's title changed is saved.
                    onEditingFinished: {
                        if (panel.making)
                            panel.make()
                        else if (panel.detail && title.text.trim() !== "" && title.text !== panel.detail.edit.title)
                            panel.change("title", title.text.trim())
                    }
                }
                // Its details: the title, read, selected and copied (CopyText.qml); its own
                // width, not its text's, as the field's.
                CopyText {
                    objectName: "taskTitleRead"
                    visible: !panel.form
                    Layout.fillWidth: true
                    Layout.preferredWidth: 120
                    sioul: panel.sioul
                    theme: panel.theme
                    text: panel.card ? panel.card.title : ""
                    wrapMode: TextEdit.Wrap
                    font.pixelSize: 20
                }
                // Its details or its form, one click apart. A new task is a form.
                Button {
                    visible: panel.canEdit && !panel.fresh
                    Layout.alignment: Qt.AlignTop
                    flat: true
                    text: panel.form ? panel.sioul.text("ui-details") : panel.sioul.text("ui-edit")
                    icon.name: panel.form ? "view-list-details" : "document-edit"
                    icon.color: panel.theme.text
                    onClicked: {
                        panel.editing = !panel.editing
                        if (panel.editing)
                            panel.moreShown = true
                    }
                }
                CardClose {
                    visible: !(panel.form && panel.detail !== null)
                    Layout.alignment: Qt.AlignTop
                    sioul: panel.sioul
                    theme: panel.theme
                    onClicked: panel.closed()
                }
            }
            // The appointment it prepares, at the top with when to leave (composed tasks §7.2): opened by
            // a tap; in the form, untied (×), or one tied, found by its title (docs/tasks.md, "An appointment and its steps").
            RowLayout {
                visible: panel.detail !== null && !!panel.detail.appointment
                Layout.fillWidth: true
                spacing: 6

                Icon {
                    iconName: "view-calendar-day"
                    size: 16
                }
                Label {
                    objectName: "taskAppointment"
                    Layout.fillWidth: true
                    // The room left: its words wrap, never widening the card (a phone's 412 points).
                    Layout.preferredWidth: 0
                    text: !panel.detail || !panel.detail.appointment ? "" : panel.detail.appointment.turn ? panel.detail.appointment.turn.line : panel.detail.appointment.here ? panel.sioul.textArgs("pair-appointment", JSON.stringify({ event: panel.detail.appointment.title, when: panel.detail.appointment.when })) : panel.sioul.text("pair-appointment-gone")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: panel.theme.text

                    TapHandler {
                        onTapped: {
                            if (panel.detail.appointment.here || panel.detail.appointment.turn)
                                panel.window.openThing({ kind: "event", uri: "", key: panel.detail.appointment.key }, true)
                        }
                    }
                }
                ToolButton {
                    objectName: "taskDetach"
                    visible: panel.form && panel.canEdit
                    text: "×"
                    Accessible.name: panel.sioul.text("pair-detach")
                    ToolTip.visible: hovered
                    ToolTip.text: panel.sioul.text("pair-detach")
                    onClicked: error.text = panel.sioul.detachFromEvent(panel.uid)
                }
            }
            // That time passed or gone (docs/tasks.md, "One time of a repeating event"): the
            // next one, by this button alone; it never moves by itself.
            Button {
                objectName: "taskNextOne"
                visible: panel.canEdit && !panel.done && panel.detail !== null && !!panel.detail.appointment && !!panel.detail.appointment.turn && !!panel.detail.appointment.turn.next
                Layout.leftMargin: 22
                flat: true
                text: visible ? panel.theme.plain(panel.detail.appointment.turn.next.label) : ""
                onClicked: {
                    error.text = panel.sioul.attachToEvent(panel.uid, panel.detail.appointment.key, panel.detail.appointment.turn.next.rid)
                    panel.reload()
                }
            }
            // When to leave, and how, under it: "Leave at 13:10 · Bus 24" (composed tasks §7.2).
            CopyText {
                objectName: "taskAppointmentLeave"
                sioul: panel.sioul
                theme: panel.theme
                activeFocusOnTab: false
                copyButton: false
                visible: panel.detail !== null && !!panel.detail.appointment && panel.detail.appointment.here && !!panel.detail.appointment.leave
                Layout.fillWidth: true
                Layout.leftMargin: 22
                text: panel.detail && panel.detail.appointment ? panel.detail.appointment.leave || "" : ""
                wrapMode: TextEdit.Wrap
                color: panel.theme.muted
            }
            TextField {
                id: appointmentOf

                // The events found by their title, offered below.
                property var matches: []

                objectName: "taskAttach"
                // Never offered for a task of a list that keeps no tie (Google Tasks).
                visible: panel.form && panel.canEdit && !panel.fresh && panel.detail !== null && !panel.detail.appointment && panel.detail.keeps_ties !== false
                Layout.fillWidth: true
                placeholderText: panel.sioul.text("pair-attach-field")
                onTextEdited: {
                    // Every agenda's events, a repeating one by its next times (`links::World::search_events`).
                    appointmentOf.matches = appointmentOf.text.trim() === "" ? [] : JSON.parse(panel.sioul.searchThings(appointmentOf.text, "occurrence", "") || "[]")
                    if (appointmentOf.matches.length > 0)
                        appointmentFound.now().open()
                }
                Keys.onEscapePressed: {
                    appointmentOf.clear()
                    appointmentFound.close()
                }

                Later {
                    id: appointmentFound

                    sourceComponent: Component {
                        Popup {
                            id: appointmentFoundForm

                            y: appointmentOf.height
                            width: appointmentOf.width
                            padding: 4

                            ListView {
                                id: appointmentList

                                implicitHeight: Math.min(contentHeight, 240)
                                width: parent.width
                                clip: true
                                model: appointmentOf.matches

                                delegate: ItemDelegate {
                                    id: found

                                    required property var modelData

                                    width: appointmentList.width
                                    // "&" doubled: a button reads one as a key to underline.
                                    text: panel.theme.plain([found.modelData.title || "", found.modelData.when || "", found.modelData.detail || ""].filter(t => t !== "").join("  ·  ")).replace(/&/g, "&&")
                                    Accessible.description: found.modelData.turn || ""
                                    onClicked: {
                                        error.text = panel.sioul.attachToEvent(panel.uid, found.modelData.key, found.modelData.rid || "")
                                        appointmentOf.clear()
                                        appointmentFoundForm.close()
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Pinned to a time, near its title: a pin, and its block's day and
            // time in words. A click opens the block in the agenda; its menu
            // (right click, a long press, or ⋯) moves it or leaves it to the
            // plan (docs/tasks.md, "Pinned to a time"). Quiet: the accent only.
            RowLayout {
                id: pinned

                readonly property var pin: panel.detail && panel.detail.pin && !panel.done && !panel.making ? panel.detail.pin : null

                visible: pinned.pin !== null
                Layout.fillWidth: true
                spacing: 8

                Icon {
                    Layout.alignment: Qt.AlignVCenter
                    iconName: "pin"
                    size: 16
                    color: panel.theme.accent
                }
                // A link (Link.qml): a click, a tap, Enter: the block, in the agenda.
                Link {
                    id: pinnedText

                    objectName: "taskPinnedLink"
                    Layout.fillWidth: true
                    // Its own width, not its text's: it wraps on a phone.
                    Layout.preferredWidth: 120
                    Layout.alignment: Qt.AlignVCenter
                    theme: panel.theme
                    text: pinned.pin ? panel.sioul.textWith("task-pinned", "when", pinned.pin.when) : ""
                    onActivated: panel.window.openThing({ kind: "event", uri: "", key: pinned.pin.key }, true)
                    // A long press, on a touch screen: its menu, there.
                    onHeld: at => {
                        panel.window.menuAt = at
                        pinMenu.now().popup()
                    }

                    TapHandler {
                        acceptedButtons: Qt.RightButton
                        // A touch has no buttons: on a touch screen, the long press above.
                        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                        onTapped: pinMenu.now().popup()
                    }
                }
                ToolButton {
                    Layout.alignment: Qt.AlignVCenter
                    icon.name: "overflow-menu"
                    icon.color: panel.theme.text
                    Accessible.name: panel.sioul.text("task-pinned-menu")
                    ToolTip.visible: hovered
                    ToolTip.text: panel.sioul.text("task-pinned-menu")
                    ToolTip.delay: 600
                    onClicked: pinMenu.now().popup()
                }
            }
            Label {
                visible: pinned.pin !== null && pinned.pin.read_only
                Layout.fillWidth: true
                text: panel.sioul.text("task-pinned-read-only")
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: panel.theme.muted
            }
            // A new task: when it is made.
            Label {
                visible: panel.making
                Layout.fillWidth: true
                text: panel.sioul.text("task-new-made-when")
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: panel.theme.muted
            }

            // What to do with it now.
            Flow {
                visible: panel.card !== null && panel.card.status !== "completed" && panel.card.status !== "cancelled" && !panel.card.has_steps
                Layout.fillWidth: true
                spacing: 6

                Button {
                    text: panel.sioul.text("task-start")
                    icon.name: "chronometer-start"
                    icon.color: panel.theme.accentText
                    highlighted: true
                    enabled: panel.canEdit
                    onClicked: startMenu.now().popup()

                    Later {
                        id: startMenu

                        sourceComponent: Component {
                            SioulMenu {
                                id: startMenuForm

                                Repeater {
                                    model: [2, 15, 25, 45, 0]

                                    delegate: MenuItem {
                                        required property int modelData

                                        text: panel.theme.plain(modelData === 2 ? panel.sioul.text("focus-two") : modelData === 0 ? panel.sioul.text("focus-open-ended") : panel.sioul.textWith("focus-for", "minutes", String(modelData)))
                                        onTriggered: panel.focusRequested(panel.uid, modelData)
                                    }
                                }
                            }
                        }
                    }
                }
                Button {
                    text: panel.sioul.text("task-done")
                    icon.name: "task-complete"
                    icon.color: panel.theme.text
                    // While a change is written, a second order waits for it (a click sends nothing).
                    enabled: panel.canEdit && !panel.busy
                    onClicked: panel.sioul.setTaskStatus(panel.uid, "completed")
                }
                Button {
                    flat: true
                    text: panel.sioul.text("task-not-now")
                    onClicked: panel.sioul.notNow(panel.uid)
                }
                // Pinned to a time: a block in your calendar, where the plan lays it (docs/tasks.md, "Pinned to a time").
                Button {
                    visible: panel.detail !== null && !panel.detail.pin
                    flat: true
                    text: panel.sioul.text("task-do-at")
                    enabled: panel.canEdit
                    onClicked: doAt.now().ask()
                }
                // Not to be done after all: kept, struck out, out of the plan; "Open again" brings it back.
                Button {
                    flat: true
                    text: panel.sioul.text("task-drop")
                    enabled: panel.canEdit && !panel.busy
                    ToolTip.visible: hovered
                    ToolTip.text: panel.sioul.text("task-drop-help")
                    ToolTip.delay: 600
                    onClicked: panel.sioul.setTaskStatus(panel.uid, "cancelled")
                }
            }
            // Busy while you work on it (« Indisponible pendant que j'y travaille »): its timer
            // makes you busy; its time counts in the availability you share. A list
            // that keeps no such mark (Google Tasks) greys it, as its other fields.
            Switch {
                id: busySwitch

                objectName: "taskBusy"
                visible: panel.detail !== null && panel.card !== null && panel.card.status !== "completed" && panel.card.status !== "cancelled"
                enabled: panel.canEdit && panel.keeps("busy")
                opacity: panel.keeps("busy") ? 1 : 0.45
                text: panel.sioul.text("busy-task")
                checked: panel.detail !== null && panel.detail.edit.busy === true
                onToggled: {
                    panel.change("busy", busySwitch.checked)
                    busySwitch.checked = Qt.binding(() => panel.detail !== null && panel.detail.edit.busy === true)
                }
            }
            Label {
                visible: busySwitch.visible
                Layout.fillWidth: true
                text: panel.sioul.text("busy-task-help")
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: panel.theme.muted
            }
            // What the availability you share holds for it, or that its time is not known yet.
            CopyText {
                objectName: "taskBusyLine"
                sioul: panel.sioul
                theme: panel.theme
                activeFocusOnTab: false
                copyButton: false
                visible: busySwitch.visible && text !== ""
                Layout.fillWidth: true
                text: panel.detail !== null && panel.detail.busy_line ? panel.detail.busy_line : ""
                wrapMode: TextEdit.Wrap
                font.pixelSize: 12
                color: panel.theme.muted
            }
            // Not negotiable (« Non négociable », docs/tasks.md): kept, with its steps in their
            // order, on its date asked and before its hour, whatever the day holds. A list that
            // keeps no such mark (Google Tasks) greys it, as its other fields.
            Switch {
                id: firmSwitch

                objectName: "taskNonNegotiable"
                visible: busySwitch.visible
                enabled: panel.canEdit && panel.keeps("non_negotiable")
                opacity: panel.keeps("non_negotiable") ? 1 : 0.45
                text: panel.sioul.text("task-non-negotiable")
                checked: panel.detail !== null && panel.detail.edit.non_negotiable === true
                onToggled: {
                    panel.change("non_negotiable", firmSwitch.checked)
                    firmSwitch.checked = Qt.binding(() => panel.detail !== null && panel.detail.edit.non_negotiable === true)
                }
            }
            // What it holds, or what it needs to hold: a date asked.
            Label {
                objectName: "taskNonNegotiableHelp"
                visible: firmSwitch.visible
                Layout.fillWidth: true
                text: panel.sioul.text(firmSwitch.checked && panel.detail !== null && !panel.detail.edit.due ? "task-non-negotiable-no-date" : "task-non-negotiable-help")
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: panel.theme.muted
            }
            Button {
                visible: panel.card !== null && (panel.card.status === "completed" || panel.card.status === "cancelled")
                flat: true
                text: panel.sioul.text("task-open-again")
                enabled: panel.canEdit && !panel.busy
                onClicked: panel.sioul.setTaskStatus(panel.uid, "needs-action")
            }

            // What matters about it, in words.
            Repeater {
                // Its date, unless its line at the top says it already ("Before: …").
                model: panel.card ? [panel.detail.appointment && panel.detail.appointment.turn && panel.detail.appointment.turn.line === panel.card.due ? "" : panel.card.due, panel.detail.budget || "", panel.card.estimate, panel.card.waits, panel.card.unblocks, panel.card.stopped, panel.card.spent, panel.card.done_on, panel.detail.steps_total].filter(t => t !== "") : []

                // Each selected and copied (CopyText.qml).
                delegate: CopyText {
                    required property string modelData

                    objectName: "taskSaid"
                    Layout.fillWidth: true
                    sioul: panel.sioul
                    theme: panel.theme
                    text: modelData
                    wrapMode: TextEdit.Wrap
                    color: panel.theme.muted
                }
            }
            // How long things like it take you, against the first guess: on request only.
            BareButton {
                id: ratioAsk

                property bool shown: false

                visible: !panel.form && panel.detail !== null && (panel.detail.ratio_line || "") !== ""
                flat: true
                text: (ratioAsk.shown ? "▾  " : "▸  ") + panel.sioul.text("task-ratio-ask")
                onClicked: ratioAsk.shown = !ratioAsk.shown
            }
            CopyText {
                sioul: panel.sioul
                theme: panel.theme
                activeFocusOnTab: false
                copyButton: false
                visible: ratioAsk.visible && ratioAsk.shown
                Layout.fillWidth: true
                text: panel.detail ? (panel.detail.ratio_line || "") : ""
                wrapMode: TextEdit.Wrap
                color: panel.theme.muted
            }
            CopyText {
                sioul: panel.sioul
                theme: panel.theme
                activeFocusOnTab: false
                copyButton: false
                visible: panel.card !== null && panel.card.tight !== ""
                Layout.fillWidth: true
                text: panel.card ? panel.card.tight : ""
                wrapMode: TextEdit.Wrap
                color: panel.theme.warm
            }
            // Its tags: each taken off with ×, one more typed or chosen among those in use.
            Flow {
                visible: panel.detail !== null && ((panel.form && panel.canEdit) || panel.detail.edit.categories.length > 0)
                Layout.fillWidth: true
                spacing: 6
                opacity: panel.keeps("categories") ? 1 : 0.45

                Repeater {
                    model: panel.detail ? panel.detail.edit.categories : []

                    // Each with its icon and colour, if given (TagChip.qml, docs/looks.md).
                    delegate: TagChip {
                        id: tag

                        required property string modelData

                        theme: panel.theme
                        kind: "category"
                        name: tag.modelData
                        prefix: "#"
                        removable: panel.form && panel.canEdit && panel.keeps("categories")
                        removeName: panel.sioul.textWith("task-tag-remove", "tag", tag.modelData)
                        onRemoveAsked: panel.change("categories", panel.detail.edit.categories.filter(c => c !== tag.modelData))
                    }
                }
                PlainComboBox {
                    id: newTag

                    readonly property var others: panel.categories.filter(c => !panel.detail || panel.detail.edit.categories.indexOf(c) < 0)

                    visible: panel.form && panel.canEdit && panel.keeps("categories")
                    width: 170
                    editable: true
                    model: newTag.others.map(c => panel.theme.plain(c))
                    currentIndex: -1
                    displayText: ""
                    Accessible.name: panel.sioul.text("task-tag-add")

                    function add(text) {
                        const tag = text.trim().replace(/^#/, "")
                        if (tag !== "" && panel.detail.edit.categories.indexOf(tag) < 0)
                            panel.change("categories", panel.detail.edit.categories.concat([tag]))
                        newTag.editText = ""
                        newTag.currentIndex = -1
                    }

                    onAccepted: newTag.add(newTag.editText)
                    onActivated: index => newTag.add(newTag.others[index])

                    contentItem: TextField {
                        text: newTag.editText
                        placeholderText: "+ " + panel.sioul.text("task-tag-add")
                        font.pixelSize: 13
                        background: Item {}
                        onTextEdited: newTag.editText = text
                        onAccepted: newTag.add(text)
                    }
                }
            }
            // Whom it is assigned to (AssigneesRow.qml): each person copied as a message's people are.
            AssigneesRow {
                id: assigned

                objectName: "taskAssigned"
                Layout.fillWidth: true
                sioul: panel.sioul
                theme: panel.theme
                people: panel.detail ? (panel.detail.edit.assigned_to || []) : []
                editable: panel.detail !== null && panel.form && panel.canEdit && panel.keeps("assigned_to")
                visible: panel.detail !== null && (assigned.editable || assigned.people.length > 0)
                opacity: panel.keeps("assigned_to") ? 1 : 0.45
                onChanged: people => panel.change("assigned_to", people)
            }
            // Its change being written, said calmly; one that failed, with Try again and Leave it.
            Flow {
                objectName: "taskSaving"
                // A tick of its notes being written says nothing: its box shows it (`quiet`).
                visible: panel.save !== null && ((panel.saving && panel.save.quiet !== true) || panel.save.problem !== "")
                Layout.fillWidth: true
                spacing: 8

                CopyText {
                    sioul: panel.sioul
                    theme: panel.theme
                    activeFocusOnTab: false
                    copyButton: false
                    width: Math.min(implicitWidth, parent.width)
                    height: panelRetry.visible ? panelRetry.height : implicitHeight
                    verticalAlignment: Text.AlignVCenter
                    text: panel.save === null ? "" : panel.saving ? panel.sioul.text("task-saving") : panel.sioul.textWith(panel.save.failed === "done" ? "task-save-failed-done" : panel.save.failed === "check" ? "task-save-failed-check" : "task-save-failed", "problem", panel.save.problem)
                    wrapMode: TextEdit.Wrap
                    color: panel.save !== null && !panel.saving ? panel.theme.warm : panel.theme.muted
                }
                Button {
                    id: panelRetry

                    visible: panel.save !== null && !panel.saving && panel.save.problem !== ""
                    flat: true
                    text: panel.sioul.text("task-save-try-again")
                    onClicked: {
                        error.text = ""
                        panel.sioul.retryTaskSave(panel.uid)
                    }
                }
                // A new task not made (its list gone, a disk full): back to its form, its fields
                // kept, to choose another list (review F4).
                Button {
                    objectName: "taskMakeAgain"
                    visible: panelRetry.visible && panel.save.failed === "make"
                    flat: true
                    text: panel.sioul.text("task-make-again")
                    onClicked: panel.makeAgain()
                }
                // Left: the change set aside, the task as its file says; a new task never
                // made, its form closed (review m2).
                Button {
                    objectName: "taskSaveLeave"
                    visible: panelRetry.visible
                    flat: true
                    text: panel.sioul.text("task-save-leave")
                    onClicked: {
                        error.text = ""
                        const making = panel.save.failed === "make"
                        panel.sioul.setAsideTaskSave(panel.uid)
                        if (making)
                            panel.closed()
                        else
                            panel.reload()
                    }
                }
            }
            CopyText {
                id: error

                objectName: "taskError"
                sioul: panel.sioul
                theme: panel.theme
                activeFocusOnTab: false
                copyButton: false
                visible: text !== ""
                Layout.fillWidth: true
                wrapMode: TextEdit.Wrap
                color: panel.theme.warm
            }
            // What a change would lose, asked first.
            RowLayout {
                visible: panel.composedAsk !== null
                Layout.fillWidth: true
                spacing: 8

                CopyText {
                    sioul: panel.sioul
                    theme: panel.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: panel.composedAsk ? panel.composedAsk.said : ""
                    wrapMode: TextEdit.Wrap
                    color: panel.theme.text
                }
                Button {
                    objectName: "composedAnyway"
                    text: panel.sioul.text("composed-anyway")
                    onClicked: {
                        const again = panel.composedAsk ? panel.composedAsk.again : null
                        panel.composedAsk = null
                        if (again)
                            again()
                    }
                }
            }

            // The task it is a step of: opened by a tap; in the form, a task of its own
            // again (×), or a step of another, found by its title (docs/tasks.md, "Composed tasks").
            RowLayout {
                visible: panel.detail !== null && (panel.detail.parent_title || "") !== ""
                Layout.fillWidth: true
                spacing: 6

                // A link (Link.qml): that task, opened here.
                Link {
                    objectName: "taskStepOfLink"
                    Layout.fillWidth: true
                    theme: panel.theme
                    text: panel.detail && panel.detail.parent_title ? panel.sioul.textWith("task-step-of", "title", panel.detail.parent_title) : ""
                    wrapMode: Text.NoWrap
                    elide: Text.ElideRight
                    onActivated: panel.uid = panel.detail.edit.parent
                }
                ToolButton {
                    objectName: "taskMakeOwn"
                    visible: panel.form && panel.canEdit
                    text: "×"
                    Accessible.name: panel.sioul.text("task-make-own")
                    ToolTip.visible: hovered
                    ToolTip.text: panel.sioul.text("task-make-own")
                    onClicked: panel.makeStepOf("")
                }
            }
            TextField {
                id: stepOf

                // The tasks found by their title, offered below.
                property var matches: []

                objectName: "taskStepOf"
                visible: panel.form && panel.canEdit && !panel.fresh && panel.detail !== null && (panel.detail.parent_title || "") === ""
                Layout.fillWidth: true
                placeholderText: panel.sioul.text("task-step-of-field")
                onTextEdited: {
                    stepOf.matches = stepOf.text.trim() === "" ? [] : JSON.parse(panel.sioul.searchTasks(stepOf.text, panel.uid))
                    if (stepOf.matches.length > 0)
                        stepOfFound.now().open()
                }
                Keys.onEscapePressed: {
                    stepOf.clear()
                    stepOfFound.close()
                }

                Later {
                    id: stepOfFound

                    sourceComponent: Component {
                        Popup {
                            id: stepOfFoundForm

                            y: stepOf.height
                            width: stepOf.width
                            padding: 4

                            ListView {
                                id: stepOfList

                                implicitHeight: Math.min(contentHeight, 240)
                                width: parent.width
                                clip: true
                                model: stepOf.matches

                                delegate: ItemDelegate {
                                    id: bigger

                                    required property var modelData

                                    width: stepOfList.width
                                    // "&" doubled: a button reads one as a key to underline.
                                    text: panel.theme.plain(bigger.modelData.title).replace(/&/g, "&&")
                                    onClicked: {
                                        panel.makeStepOf(bigger.modelData.uid)
                                        stepOf.clear()
                                        stepOfFoundForm.close()
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Its steps, and one more.
            Label {
                visible: panel.form || (panel.detail !== null && panel.detail.steps.length > 0)
                text: panel.sioul.text("task-steps")
                font.weight: Font.DemiBold
                color: panel.theme.text
                Layout.topMargin: 6
            }
            // Its open steps played one at a time, the next one said (docs/tasks.md, "Step by step"):
            // nothing to write again, no timer, nothing recorded; Play pressed, nothing starts by itself.
            Button {
                objectName: "taskStepByStep"
                visible: !panel.form && panel.openSteps().length > 0
                flat: true
                icon.name: "media-playback-start"
                icon.color: panel.theme.text
                text: panel.sioul.text("task-step-by-step")
                onClicked: panel.window.playRoutine(panel.stepByStep())
            }
            Repeater {
                id: stepRows

                model: panel.detail ? panel.detail.steps : []

                delegate: Item {
                    id: stepHolder

                    required property var modelData
                    required property int index

                    objectName: "taskStep"
                    Layout.fillWidth: true
                    implicitHeight: stepRow.implicitHeight

                    TaskRow {
                        id: stepRow

                        width: parent.width
                        task: stepHolder.modelData
                        theme: panel.theme
                        sioul: panel.sioul
                        compact: true
                        // Edit turns the steps into drag handles (composed tasks §7.2).
                        handle: stepDrag.enabled
                        opacity: panel.dragStep === stepHolder.modelData.uid ? 0.4 : 1
                        onOpen: uid => panel.uid = uid
                        onTick: uid => panel.sioul.setTaskStatus(uid, stepHolder.modelData.status === "completed" ? "needs-action" : "completed")
                        onMenu: panel.showStepMenu(stepHolder.index)
                        Keys.onPressed: event => {
                            if ((event.modifiers & Qt.AltModifier) && (event.key === Qt.Key_Up || event.key === Qt.Key_Down)) {
                                panel.shiftStep(stepHolder.index, event.key === Qt.Key_Up ? -1 : 1)
                                event.accepted = true
                            }
                        }
                        Component.onCompleted: {
                            if (panel.focusStep === stepHolder.modelData.uid) {
                                panel.focusStep = ""
                                stepRow.forceActiveFocus()
                            }
                        }
                    }
                    // Where the step dragged would go: a line above the step it would come before, or under the last.
                    Rectangle {
                        readonly property bool last: stepHolder.index === stepRows.count - 1

                        visible: panel.dragStep !== "" && panel.dragStep !== stepHolder.modelData.uid && (panel.dropBefore === stepHolder.modelData.uid || (last && panel.dropBefore === ""))
                        y: panel.dropBefore === stepHolder.modelData.uid ? -1 : stepHolder.height - 1
                        width: parent.width
                        height: 2
                        color: panel.theme.accent
                    }
                    // With a mouse, in the form; on a touch screen a drag scrolls, and the step's
                    // menu (a long press) moves it.
                    DragHandler {
                        id: stepDrag

                        target: null
                        enabled: panel.form && panel.canMoveSteps && !stepHolder.modelData.read_only
                        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                        xAxis.enabled: false
                        onActiveChanged: {
                            if (stepDrag.active) {
                                panel.dragStep = stepHolder.modelData.uid
                                panel.dropBefore = panel.stepAt(stepDrag.centroid.scenePosition.y)
                            } else {
                                panel.dropStep()
                            }
                        }
                        onCentroidChanged: {
                            if (stepDrag.active)
                                panel.dropBefore = panel.stepAt(stepDrag.centroid.scenePosition.y)
                        }
                    }
                }
            }
            // A step needs its task: on a new one, once its title is typed (going
            // there gives the title, and makes the task).
            CaptureField {
                id: steps

                Layout.fillWidth: true
                visible: panel.form && panel.canEdit
                enabled: panel.keeps("steps") && (panel.uid !== "" || (panel.making && title.text.trim() !== ""))
                opacity: panel.keeps("steps") ? 1 : 0.45
                sioul: panel.sioul
                theme: panel.theme
                parentUid: panel.uid
                placeholder: panel.keeps("steps") ? panel.sioul.text("task-add-step") : panel.sioul.text("google-tasks-greyed")
            }

            // Its notes, under its steps with their checklist (composed tasks §7.2), their Markdown
            // drawn safely: a list shared with other applications may hold anything.
            Description {
                visible: !panel.form && panel.detail !== null && panel.detail.edit.notes !== ""
                Layout.fillWidth: true
                Layout.topMargin: 6
                sioul: panel.sioul
                theme: panel.theme
                window: panel.window
                markdown: panel.detail ? panel.detail.edit.notes : ""
                // Its checklist ticked here, when the task can be changed (docs/tasks.md, "Checklists").
                tickable: panel.canEdit && !panel.fresh
                // An item made a step of this task, or a task of its own.
                converts: panel.canEdit && !panel.fresh
                // Never a step of a step where its list keeps one level (Google Tasks: "steps" among what it loses).
                steps: panel.canEdit && !panel.fresh && !(panel.detail && panel.detail.limited && panel.detail.limited.indexOf("steps") >= 0)
                onCheck: (line, state) => panel.tick(line, state)
                onConvert: (line, to) => error.text = panel.sioul.convertItem("task", panel.uid, line, to)
            }

            // What it waits for: removable; and one more, found by its title.
            Label {
                visible: panel.form || (panel.detail !== null && panel.detail.waits_for.length > 0)
                text: panel.sioul.text("task-waits-title")
                font.weight: Font.DemiBold
                color: panel.theme.text
                Layout.topMargin: 6
            }
            Repeater {
                model: panel.detail ? panel.detail.waits_for : []

                delegate: RowLayout {
                    id: wait

                    required property var modelData

                    Layout.fillWidth: true
                    spacing: 6

                    Label {
                        Layout.fillWidth: true
                        // Its gap beside it: "Send the letter · two weeks after it".
                        text: wait.modelData[2] ? wait.modelData[1] + " · " + wait.modelData[2] : wait.modelData[1]
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        color: panel.theme.text

                        TapHandler {
                            onTapped: panel.uid = wait.modelData[0]
                        }
                    }
                    ToolButton {
                        visible: panel.form && panel.canEdit
                        text: "×"
                        Accessible.name: panel.sioul.text("task-waits-remove")
                        ToolTip.visible: hovered
                        ToolTip.text: panel.sioul.text("task-waits-remove")
                        onClicked: {
                            if (panel.fresh)
                                panel.waitFor(wait.modelData[0], wait.modelData[1], false, 0, 0)
                            else
                                panel.sioul.setWaits(panel.uid, wait.modelData[0], false, 0, 0)
                        }
                    }
                }
            }
            TextField {
                id: waitsFor

                // The tasks found by their title, offered below.
                property var matches: []

                visible: panel.form && panel.canEdit
                enabled: panel.keeps("waits")
                opacity: panel.keeps("waits") ? 1 : 0.45
                Layout.fillWidth: true
                placeholderText: panel.keeps("waits") ? panel.sioul.text("task-waits-add") : panel.sioul.text("google-tasks-greyed")
                onTextEdited: {
                    waitsFor.matches = waitsFor.text.trim() === "" ? [] : JSON.parse(panel.sioul.searchTasks(waitsFor.text, panel.uid))
                    if (waitsFor.matches.length > 0)
                        foundPopup.now().open()
                }
                Keys.onEscapePressed: {
                    waitsFor.clear()
                    foundPopup.close()
                }

                Later {
                    id: foundPopup

                    sourceComponent: Component {
                        Popup {
                            id: foundPopupForm

                            y: waitsFor.height
                            width: waitsFor.width
                            padding: 4

                            ListView {
                                id: found

                                implicitHeight: Math.min(contentHeight, 240)
                                width: parent.width
                                clip: true
                                model: waitsFor.matches

                                delegate: ItemDelegate {
                                    id: option

                                    required property var modelData

                                    width: found.width
                                    // "&" doubled: a button reads one as a key to underline.
                                    text: panel.theme.plain(option.modelData.title).replace(/&/g, "&&")
                                    onClicked: {
                                        if (panel.fresh)
                                            panel.waitFor(option.modelData.uid, option.modelData.title, true, panel.nextGap, panel.nextGapMonths)
                                        else
                                            error.text = panel.sioul.setWaits(panel.uid, option.modelData.uid, true, panel.nextGap, panel.nextGapMonths)
                                        // A gap is for the wait it was given to.
                                        gapCount.value = 0
                                        waitsFor.clear()
                                        foundPopupForm.close()
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // The gap the next wait added takes ("the answer comes within two
            // weeks"), as `sioul tasks import` writes it: in days or weeks, or
            // in calendar months ("two months' silence is a refusal"); 0, none.
            RowLayout {
                visible: panel.form && panel.canEdit
                enabled: panel.keeps("waits")
                opacity: panel.keeps("waits") ? 1 : 0.45
                Layout.fillWidth: true
                spacing: 6

                Label {
                    text: panel.sioul.text("task-waits-gap")
                    color: panel.theme.text
                }
                SpinBox {
                    id: gapCount

                    from: 0
                    to: 99
                    editable: true
                    Accessible.name: panel.sioul.text("task-waits-gap")
                }
                PlainComboBox {
                    id: gapUnit

                    Layout.fillWidth: true
                    model: [panel.sioul.textCounted("task-waits-gap-days", gapCount.value), panel.sioul.textCounted("task-waits-gap-weeks", gapCount.value), panel.sioul.textCounted("task-waits-gap-months", gapCount.value)]
                    Accessible.name: panel.sioul.text("task-waits-gap")
                }
            }
            Label {
                visible: panel.form && panel.canEdit && panel.keeps("waits")
                Layout.fillWidth: true
                text: panel.sioul.text("task-waits-gap-help")
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: panel.theme.muted
            }
            Repeater {
                model: panel.detail ? panel.detail.frees : []

                // A link each (Link.qml): the task it frees, opened here.
                delegate: Link {
                    id: freed

                    required property var modelData

                    objectName: "taskFreesLink"
                    Layout.fillWidth: true
                    theme: panel.theme
                    text: panel.sioul.textWith("task-frees-one", "title", freed.modelData[1])
                    wrapMode: Text.NoWrap
                    elide: Text.ElideRight
                    onActivated: panel.uid = freed.modelData[0]
                }
            }

            // Its details: its fields in words, what is said only; its notes.
            GridLayout {
                visible: !panel.form && facts.count > 0
                Layout.fillWidth: true
                Layout.topMargin: 6
                columns: 2
                columnSpacing: 10
                rowSpacing: 4

                Repeater {
                    id: facts

                    model: panel.form ? [] : panel.facts()

                    delegate: CopyText {
                        id: fact

                        required property var modelData
                        required property int index

                        sioul: panel.sioul
                        theme: panel.theme
                        activeFocusOnTab: false
                        copyButton: false
                        // A label, then its value: two cells a row.
                        Layout.row: fact.index
                        Layout.column: 0
                        Layout.maximumWidth: 150
                        Layout.alignment: Qt.AlignTop
                        text: fact.modelData.label
                        wrapMode: TextEdit.Wrap
                        color: panel.theme.muted
                    }
                }
                Repeater {
                    model: panel.form ? [] : panel.facts()

                    delegate: CopyText {
                        id: value

                        required property var modelData
                        required property int index

                        sioul: panel.sioul
                        theme: panel.theme
                        activeFocusOnTab: false
                        copyButton: false
                        Layout.row: value.index
                        Layout.column: 1
                        Layout.fillWidth: true
                        // Its own width, not its text's: it wraps on a phone.
                        Layout.preferredWidth: 120
                        text: value.modelData.value
                        wrapMode: TextEdit.Wrap
                        color: panel.theme.text
                    }
                }
            }
            // The office hours it follows, and whose (opening.rs): "Tax office: open until
            // 12:00", its hours day by day, read again each minute; its card opened from here,
            // and Call, as the card's own. Unticked, it says it does not follow them, and
            // "Follow them" ticks it.
            ColumnLayout {
                id: officeFollows

                readonly property var office: panel.detail !== null && panel.detail.office ? panel.detail.office : null

                objectName: "taskOfficeFollows"
                visible: officeFollows.office !== null && !panel.form
                Layout.fillWidth: true
                spacing: 4

                // What is true now moves on: the panel read again each minute while it shows them.
                Timer {
                    interval: 60000
                    repeat: true
                    running: officeFollows.visible && panel.visible && panel.uid !== ""
                    onTriggered: panel.reload()
                }

                // The hours it answers the phone, for a call, when its card has them.
                Label {
                    visible: officeFollows.office !== null && officeFollows.office.phone === true
                    Layout.fillWidth: true
                    text: panel.sioul.text("hours-phone-title")
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    color: panel.theme.muted
                }
                CopyText {
                    objectName: "taskOfficeNow"
                    sioul: panel.sioul
                    theme: panel.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: officeFollows.office ? officeFollows.office.now : ""
                    wrapMode: TextEdit.Wrap
                    font.weight: Font.DemiBold
                    color: panel.theme.text
                }
                Repeater {
                    model: officeFollows.office ? officeFollows.office.lines : []

                    delegate: CopyText {
                        required property string modelData

                        sioul: panel.sioul
                        theme: panel.theme
                        activeFocusOnTab: false
                        copyButton: false
                        Layout.fillWidth: true
                        text: modelData
                        wrapMode: TextEdit.Wrap
                        font.pixelSize: 13
                        color: panel.theme.muted
                    }
                }
                // Unticked, its office's card has hours: it does not follow them, said, with the link that makes it.
                CopyText {
                    objectName: "taskOfficeNotFollowed"
                    sioul: panel.sioul
                    theme: panel.theme
                    activeFocusOnTab: false
                    copyButton: false
                    visible: officeFollows.office !== null && officeFollows.office.from === "card" && officeFollows.office.follows === false
                    Layout.fillWidth: true
                    text: panel.sioul.text("hours-task-not-followed")
                    wrapMode: TextEdit.Wrap
                    font.pixelSize: 13
                    color: panel.theme.muted
                }
                Flow {
                    visible: officeFollows.office !== null && officeFollows.office.from === "card"
                    Layout.fillWidth: true
                    spacing: 6

                    Button {
                        objectName: "taskOfficeFollow"
                        visible: officeFollows.office !== null && officeFollows.office.follows === false && panel.canEdit
                        flat: true
                        text: panel.sioul.text("hours-task-follow")
                        icon.name: "go-next"
                        icon.color: panel.theme.text
                        onClicked: {
                            panel.change("office_hours", true)
                            panel.reload()
                        }
                    }

                    Button {
                        objectName: "taskOfficeCard"
                        flat: true
                        text: panel.sioul.text("hours-task-open-card")
                        icon.name: "go-next"
                        icon.color: panel.theme.text
                        Accessible.name: officeFollows.office ? panel.sioul.textWith("hours-task-open-card-name", "name", officeFollows.office.name) : ""
                        onClicked: panel.window.openThing({ kind: "contact", uri: "", key: officeFollows.office.key, title: officeFollows.office.name }, true)
                    }
                    Button {
                        objectName: "taskOfficeCall"
                        visible: officeFollows.office !== null && officeFollows.office.number !== ""
                        text: panel.sioul.text("ui-call")
                        icon.name: "call-start"
                        icon.color: panel.theme.text
                        Accessible.name: officeFollows.office ? panel.sioul.textWith("hours-task-call", "name", officeFollows.office.name) : ""
                        onClicked: Qt.openUrlExternally("tel:" + officeFollows.office.number.replace(/[^+0-9]/g, ""))
                    }
                }
            }
            // Done: how it was, if you want to say. Filled in with what was
            // foreseen; nothing is kept until one changes, or "As expected".
            // Folded, made the first time it unfolds (Fold.qml).
            Fold {
                id: feltFold

                objectName: "feltFold"
                visible: panel.done && !panel.form && panel.canEdit
                Layout.fillWidth: true
                theme: panel.theme
                title: panel.sioul.text("felt-ask")

                FeltRatings {
                    sioul: panel.sioul
                    theme: panel.theme
                    forecast: panel.detail && panel.detail.edit.demands ? panel.detail.edit.demands : ({})
                    kept: panel.feltToday()
                    onGiven: values => panel.keepFelt(values)
                }
            }
            // Done: what it really used of your supplies (docs/supplies.md), each line
            // changeable, "Add a supply"; kept on its card, to put right days later.
            // Made only when it shows: a task's card keeps few objects alive (tst_cards, the budget).
            Loader {
                id: suppliesUsed

                readonly property var supplies: panel.detail && panel.detail.supplies ? panel.detail.supplies : null

                objectName: "taskSuppliesUsed"
                active: !panel.form && panel.card !== null && panel.card.status === "completed" && suppliesUsed.supplies !== null && (suppliesUsed.supplies.keeps || suppliesUsed.supplies.used.length > 0)
                visible: suppliesUsed.active
                Layout.fillWidth: true

                sourceComponent: Section {
                    theme: panel.theme
                    title: panel.sioul.text("supplies-used-section")

                    SupplyLines {
                        Layout.fillWidth: true
                        sioul: panel.sioul
                        theme: panel.theme
                        editable: panel.canEdit
                        choices: suppliesUsed.supplies ? suppliesUsed.supplies.choices : []
                        value: suppliesUsed.supplies ? (suppliesUsed.supplies.used.length > 0 ? suppliesUsed.supplies.used : suppliesUsed.supplies.planned) : []
                        onEdited: value => {
                            const problem = panel.sioul.setSuppliesUsed(panel.uid, JSON.stringify(value))
                            error.text = problem
                            panel.reload()
                        }
                    }
                }
            }
            // Its supplies (docs/supplies.md): what it plans to use, a line each; shown once
            // you keep supplies, or when it has some. Applied when it is done, with no question.
            Loader {
                id: suppliesPlanned

                readonly property var supplies: panel.detail && panel.detail.supplies ? panel.detail.supplies : null

                objectName: "taskSupplies"
                active: panel.form && panel.canEdit && panel.detail !== null && suppliesPlanned.supplies !== null && (suppliesPlanned.supplies.keeps || (panel.detail.edit.supplies || []).length > 0)
                visible: suppliesPlanned.active
                Layout.fillWidth: true

                sourceComponent: Section {
                    theme: panel.theme
                    title: panel.sioul.text("supplies-section")

                    SupplyLines {
                        Layout.fillWidth: true
                        sioul: panel.sioul
                        theme: panel.theme
                        choices: suppliesPlanned.supplies ? suppliesPlanned.supplies.choices : []
                        value: panel.detail && panel.detail.edit.supplies ? panel.detail.edit.supplies : []
                        onEdited: value => panel.change("supplies", value)
                    }
                }
            }

            // The rest, folded, in the form.
            BareButton {
                visible: panel.form
                flat: true
                text: (panel.moreShown ? "▾  " : "▸  ") + panel.sioul.text("ui-more-details")
                onClicked: panel.moreShown = !panel.moreShown
            }
            Label {
                visible: panel.form && panel.moreShown && panel.limited.length > 0
                Layout.fillWidth: true
                text: panel.sioul.text("task-limited")
                wrapMode: Text.Wrap
                color: panel.theme.muted
            }
            GridLayout {
                id: moreGrid

                // A label's first line level with its field's words, however many lines it takes.
                readonly property real labelTop: Math.max(0, Math.round((startField.implicitHeight - moreLabels.height) / 2))

                visible: panel.form && panel.moreShown && panel.detail !== null
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 10
                rowSpacing: 6

                FontMetrics {
                    id: moreLabels
                }

                Label {
                    text: panel.sioul.text("task-field-start")
                    color: panel.theme.muted
                    Layout.maximumWidth: 120
                    Layout.alignment: Qt.AlignLeft | Qt.AlignTop
                    Layout.topMargin: moreGrid.labelTop
                    wrapMode: Text.Wrap
                    opacity: panel.keeps("start") ? 1 : 0.45
                }
                DateField {
                    id: startField

                    theme: panel.theme
                    sioul: panel.sioul
                    locale: panel.window.sioulLocale
                    enabled: panel.canEdit && panel.keeps("start")
                    opacity: panel.keeps("start") ? 1 : 0.45
                    date: panel.detail ? panel.detail.edit.start.slice(0, 10) : ""
                    pickLabel: panel.sioul.text("event-pick-day")
                    onEdited: {
                        if (date.length === 10 || date.replace(/[-_ ]/g, "") === "")
                            panel.change("start", date.replace(/[-_ ]/g, "") === "" ? "" : date)
                    }
                }
                Label {
                    text: panel.sioul.text("task-field-due")
                    color: panel.theme.muted
                    Layout.maximumWidth: 120
                    Layout.alignment: Qt.AlignLeft | Qt.AlignTop
                    Layout.topMargin: moreGrid.labelTop
                    wrapMode: Text.Wrap
                }
                // The date asked, and an hour when it has one: "done by", never a slot (docs/tasks.md,
                // "A date asked and its hour"). No hour by default, the word its way back; a list that keeps none (Google
                // Tasks) is told so once, by `task-limited`, and offers none. It wraps on a phone.
                Flow {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    spacing: 4

                    DateField {
                        id: dueField

                        theme: panel.theme
                        sioul: panel.sioul
                        locale: panel.window.sioulLocale
                        enabled: panel.canEdit
                        date: panel.detail ? panel.detail.edit.due.slice(0, 10) : ""
                        pickLabel: panel.sioul.text("event-pick-day")
                        hourField: dueHour
                        onEdited: {
                            if (date.length === 10 || date.replace(/[-_ ]/g, "") === "")
                                panel.change("due", panel.dueOf(date, dueHour.text))
                        }
                    }
                    // The hour and its word stay together: wrapped, they go under the day as one.
                    Row {
                        spacing: 4

                        ClockField {
                            id: dueHour

                            objectName: "taskDueHour"
                            readonly property bool given: panel.hourReads(dueHour.text)

                            theme: panel.theme
                            sioul: panel.sioul
                            visible: panel.keeps("due_hour")
                            // An hour of no day means nothing: a day first.
                            enabled: panel.canEdit && dueField.date.replace(/[-_ ]/g, "") !== ""
                            Accessible.name: panel.sioul.text("task-field-due-hour")
                            text: panel.detail ? panel.detail.edit.due.slice(11, 16) : ""
                            // Read here, not from `given`: `textEdited` comes before the text's change is told.
                            onTextEdited: {
                                if (panel.hourReads(dueHour.text))
                                    panel.change("due", panel.dueOf(dueField.date, dueHour.text))
                                // Emptied by hand, as by the button.
                                else if (dueHour.text.replace(/[^0-9]/g, "") === "" && panel.detail && panel.detail.edit.due.length > 10)
                                    panel.change("due", dueField.date)
                            }
                        }
                        // The word a day alone is said by, and the way back to it.
                        Label {
                            objectName: "taskNoHourLabel"
                            visible: panel.keeps("due_hour") && !dueHour.given
                            height: dueHour.height
                            verticalAlignment: Text.AlignVCenter
                            text: panel.sioul.text("task-no-hour")
                            color: panel.theme.muted
                        }
                        Button {
                            objectName: "taskNoHour"
                            visible: panel.keeps("due_hour") && dueHour.given
                            flat: true
                            // Its words' width, not a button's usual 100: it stays on the line of the hour.
                            implicitWidth: implicitContentWidth + 12
                            leftPadding: 6
                            rightPadding: 6
                            enabled: panel.canEdit
                            text: panel.sioul.text("task-no-hour")
                            onClicked: panel.change("due", dueField.date)
                        }
                    }
                }
                Label {
                    text: panel.sioul.text("task-field-estimate")
                    color: panel.theme.muted
                    Layout.maximumWidth: 120
                    Layout.alignment: Qt.AlignLeft | Qt.AlignTop
                    Layout.topMargin: moreGrid.labelTop
                    wrapMode: Text.Wrap
                    opacity: panel.keeps("estimate") ? 1 : 0.45
                }
                PlainComboBox {
                    readonly property var minutes: [0, 2, 5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 240]

                    Layout.fillWidth: true
                    enabled: panel.canEdit && panel.keeps("estimate")
                    opacity: panel.keeps("estimate") ? 1 : 0.45
                    model: minutes.map(m => panel.theme.plain(panel.minutesText(m)))
                    currentIndex: panel.detail ? Math.max(0, minutes.indexOf(panel.detail.edit.estimate)) : 0
                    onActivated: index => panel.change("estimate", minutes[index])
                }
                // Getting there and back, getting ready: kept free around it, never a pause.
                Label {
                    text: panel.sioul.text("task-field-before")
                    color: panel.theme.muted
                    Layout.maximumWidth: 120
                    Layout.alignment: Qt.AlignLeft | Qt.AlignTop
                    Layout.topMargin: moreGrid.labelTop
                    wrapMode: Text.Wrap
                    opacity: panel.keeps("margins") ? 1 : 0.45
                }
                PlainComboBox {
                    Layout.fillWidth: true
                    enabled: panel.canEdit && panel.keeps("margins")
                    opacity: panel.keeps("margins") ? 1 : 0.45
                    model: panel.marginMinutes.map(m => m === 0 ? panel.sioul.text("task-rating-unsaid") : panel.theme.plain(panel.minutesText(m)))
                    currentIndex: panel.detail && panel.detail.edit.margins ? Math.max(0, panel.marginMinutes.indexOf(panel.detail.edit.margins.before)) : 0
                    onActivated: index => panel.changeMargin("before", panel.marginMinutes[index])
                }
                Label {
                    text: panel.sioul.text("task-field-after")
                    color: panel.theme.muted
                    Layout.maximumWidth: 120
                    Layout.alignment: Qt.AlignLeft | Qt.AlignTop
                    Layout.topMargin: moreGrid.labelTop
                    wrapMode: Text.Wrap
                    opacity: panel.keeps("margins") ? 1 : 0.45
                }
                PlainComboBox {
                    Layout.fillWidth: true
                    enabled: panel.canEdit && panel.keeps("margins")
                    opacity: panel.keeps("margins") ? 1 : 0.45
                    model: panel.marginMinutes.map(m => m === 0 ? panel.sioul.text("task-rating-unsaid") : panel.theme.plain(panel.minutesText(m)))
                    currentIndex: panel.detail && panel.detail.edit.margins ? Math.max(0, panel.marginMinutes.indexOf(panel.detail.edit.margins.after)) : 0
                    onActivated: index => panel.changeMargin("after", panel.marginMinutes[index])
                }
                // What it costs, and what it gives back: four tiles and a row, 0 to 10
                // each, unsaid until said (CostTiles.qml); each value saved as it is
                // given, "Looks right" saving the faint ones at once.
                CostTiles {
                    id: ratingsTop

                    Layout.columnSpan: 2
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    Layout.bottomMargin: 4
                    sioul: panel.sioul
                    theme: panel.theme
                    enabled: panel.canEdit && panel.keeps("costs")
                    opacity: panel.keeps("costs") ? 1 : 0.45
                    values: panel.detail && panel.detail.edit.demands ? panel.detail.edit.demands : ({})
                    proposed: panel.detail && panel.detail.proposed ? panel.detail.proposed.values : ({})
                    proposedFrom: panel.detail && panel.detail.proposed ? panel.detail.proposed.from : ""
                    onEdited: (name, value) => panel.changeRating(name, value)
                    onTaken: values => panel.changeRatings(values)
                }
                Label {
                    text: panel.sioul.text("task-field-project")
                    color: panel.theme.muted
                    Layout.maximumWidth: 120
                    Layout.alignment: Qt.AlignLeft | Qt.AlignTop
                    Layout.topMargin: moreGrid.labelTop
                    wrapMode: Text.Wrap
                    opacity: panel.keeps("project") ? 1 : 0.45
                }
                PlainComboBox {
                    readonly property var choices: [{ id: "", title: "—" }].concat(panel.projects)

                    Layout.fillWidth: true
                    enabled: panel.canEdit && panel.keeps("project")
                    opacity: panel.keeps("project") ? 1 : 0.45
                    model: choices.map(c => panel.theme.plain(c.title))
                    currentIndex: panel.detail ? Math.max(0, choices.findIndex(c => c.id === (panel.detail.edit.projects[0] || ""))) : 0
                    onActivated: index => panel.change("projects", choices[index].id === "" ? [] : [choices[index].id])
                }
                Label {
                    text: panel.sioul.text("task-field-billable")
                    color: panel.theme.muted
                    Layout.maximumWidth: 120
                    Layout.alignment: Qt.AlignLeft | Qt.AlignTop
                    Layout.topMargin: moreGrid.labelTop
                    wrapMode: Text.Wrap
                    opacity: panel.keeps("billable") ? 1 : 0.45
                }
                // Its time billed or not; unsaid, as its project says (work for a client is billed).
                PlainComboBox {
                    readonly property var choices: [null, true, false]

                    Layout.fillWidth: true
                    enabled: panel.canEdit && panel.keeps("billable")
                    opacity: panel.keeps("billable") ? 1 : 0.45
                    model: [panel.sioul.text("task-billable-project"), panel.sioul.text("task-billable-yes"), panel.sioul.text("task-billable-no")]
                    currentIndex: panel.detail ? Math.max(0, choices.indexOf(panel.detail.edit.billable === undefined ? null : panel.detail.edit.billable)) : 0
                    onActivated: index => panel.change("billable", choices[index])
                }
                Label {
                    text: panel.sioul.text("task-field-energy")
                    color: panel.theme.muted
                    Layout.maximumWidth: 120
                    Layout.alignment: Qt.AlignLeft | Qt.AlignTop
                    Layout.topMargin: moreGrid.labelTop
                    wrapMode: Text.Wrap
                    opacity: panel.keeps("energy") ? 1 : 0.45
                }
                // What it takes: the day's weather says how many heavy ones a day holds;
                // what gives back is offered after a heavy one, never planned in.
                // Once a cost is said, it follows the ratings, shown, not chosen.
                Label {
                    visible: panel.level() !== ""
                    Layout.fillWidth: true
                    text: panel.level() !== "" ? panel.sioul.textWith("task-energy-computed", "level", panel.sioul.text("task-energy-" + panel.level())) : ""
                    wrapMode: Text.Wrap
                    color: panel.theme.text
                    opacity: panel.keeps("energy") ? 1 : 0.45
                }
                PlainComboBox {
                    readonly property var choices: ["", "light", "heavy", "rest"]

                    visible: panel.level() === ""
                    Layout.fillWidth: true
                    enabled: panel.canEdit && panel.keeps("energy")
                    opacity: panel.keeps("energy") ? 1 : 0.45
                    model: choices.map(c => panel.sioul.text("task-energy-" + (c === "" ? "usual" : c)))
                    currentIndex: panel.detail ? Math.max(0, choices.indexOf(panel.detail.edit.energy || "")) : 0
                    onActivated: index => panel.change("energy", choices[index])
                }
                Label {
                    text: panel.sioul.text("task-kind")
                    color: panel.theme.muted
                    Layout.maximumWidth: 120
                    Layout.alignment: Qt.AlignLeft | Qt.AlignTop
                    Layout.topMargin: moreGrid.labelTop
                    wrapMode: Text.Wrap
                    opacity: panel.keeps("kind") ? 1 : 0.45
                }
                PlainComboBox {
                    readonly property string current: panel.detail ? panel.detail.edit.kind : ""
                    // A kind taken away from the choices stays shown on the tasks that have it.
                    readonly property var choices: [{ id: "", label: panel.sioul.text("task-kind-none") }].concat(panel.kinds).concat(current !== "" && !panel.kinds.some(k => k.id === current) ? [{ id: current, label: current }] : [])

                    Layout.fillWidth: true
                    enabled: panel.canEdit && panel.keeps("kind")
                    opacity: panel.keeps("kind") ? 1 : 0.45
                    model: choices.map(k => panel.theme.plain(k.label))
                    currentIndex: Math.max(0, choices.findIndex(k => k.id === current))
                    ToolTip.visible: hovered
                    ToolTip.text: panel.sioul.text("task-kind-help")
                    ToolTip.delay: 600
                    onActivated: index => panel.change("kind", choices[index].id)
                }
                // A call to an office, a form at a counter: only when offices are open.
                CheckBox {
                    Layout.columnSpan: 2
                    opacity: panel.keeps("office") ? 1 : 0.45
                    enabled: panel.canEdit && panel.keeps("office")
                    text: panel.sioul.text("task-office-hours")
                    checked: panel.detail !== null && panel.detail.edit.office_hours
                    ToolTip.visible: hovered
                    ToolTip.text: panel.sioul.text("task-office-hours-help")
                    ToolTip.delay: 600
                    onToggled: panel.change("office_hours", checked)
                }
                // Its office's own hours, when they are not offices' usual ones: one range
                // of days, one or two of hours (a lunch break). Kept short on the task:
                // "mo-fr 09:00-12:00, 14:00-17:00".
                ColumnLayout {
                    id: officeTimes

                    readonly property string stored: panel.detail !== null ? (panel.detail.edit.office_times || "") : ""
                    readonly property var parts: /^([a-z]{2})(?:-([a-z]{2}))? (\d\d:\d\d)-(\d\d:\d\d)(?:, (\d\d:\d\d)-(\d\d:\d\d))?$/.exec(officeTimes.stored)
                    readonly property var days: ["mo", "tu", "we", "th", "fr", "sa", "su"]

                    function save() {
                        const from = officeTimes.days[fromDay.currentIndex]
                        const to = officeTimes.days[toDay.currentIndex]
                        let hours = opens.text + "-" + closes.text
                        if (lunch.checked && opensAgain.text !== "" && closesAgain.text !== "")
                            hours += ", " + opensAgain.text + "-" + closesAgain.text
                        panel.change("office_times", (from === to ? from : from + "-" + to) + " " + hours)
                    }

                    // Hours typed on the task: for an office with no card, and old tasks; one whose card has hours follows it.
                    visible: panel.detail !== null && panel.detail.edit.office_hours && !(panel.detail.office && panel.detail.office.from === "card")
                    enabled: panel.canEdit && panel.keeps("office")
                    Layout.columnSpan: 2
                    Layout.leftMargin: 28
                    spacing: 4

                    Flow {
                        Layout.fillWidth: true
                        spacing: 6

                        Label {
                            height: fromDay.height
                            verticalAlignment: Text.AlignVCenter
                            text: panel.sioul.text("task-office-open")
                            color: panel.theme.muted
                        }
                        PlainComboBox {
                            id: fromDay

                            implicitWidth: 120
                            model: [1, 2, 3, 4, 5, 6, 7].map(d => panel.sioul.text("weekday-" + d))
                            currentIndex: officeTimes.parts ? Math.max(0, officeTimes.days.indexOf(officeTimes.parts[1])) : 0
                            onActivated: officeTimes.save()
                        }
                        Label {
                            height: fromDay.height
                            verticalAlignment: Text.AlignVCenter
                            text: panel.sioul.text("task-office-to")
                            color: panel.theme.muted
                        }
                        PlainComboBox {
                            id: toDay

                            implicitWidth: 120
                            model: [1, 2, 3, 4, 5, 6, 7].map(d => panel.sioul.text("weekday-" + d))
                            currentIndex: officeTimes.parts ? Math.max(0, officeTimes.days.indexOf(officeTimes.parts[2] || officeTimes.parts[1])) : 4
                            onActivated: officeTimes.save()
                        }
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: 6

                        TextField {
                            id: opens

                            implicitWidth: 64
                            text: officeTimes.parts ? officeTimes.parts[3] : "09:00"
                            validator: RegularExpressionValidator { regularExpression: /^\d{0,2}([:h]\d{0,2})?$/ }
                            onEditingFinished: officeTimes.save()
                        }
                        Label {
                            height: opens.height
                            verticalAlignment: Text.AlignVCenter
                            text: "–"
                            color: panel.theme.muted
                        }
                        TextField {
                            id: closes

                            implicitWidth: 64
                            text: officeTimes.parts ? officeTimes.parts[4] : "17:00"
                            validator: opens.validator
                            onEditingFinished: officeTimes.save()
                        }
                        CheckBox {
                            id: lunch

                            text: panel.sioul.text("task-office-and")
                            checked: officeTimes.parts !== null && officeTimes.parts[5] !== undefined
                            onToggled: officeTimes.save()
                        }
                        TextField {
                            id: opensAgain

                            visible: lunch.checked
                            implicitWidth: 64
                            text: officeTimes.parts && officeTimes.parts[5] ? officeTimes.parts[5] : "14:00"
                            validator: opens.validator
                            onEditingFinished: officeTimes.save()
                        }
                        Label {
                            visible: lunch.checked
                            height: opens.height
                            verticalAlignment: Text.AlignVCenter
                            text: "–"
                            color: panel.theme.muted
                        }
                        TextField {
                            id: closesAgain

                            visible: lunch.checked
                            implicitWidth: 64
                            text: officeTimes.parts && officeTimes.parts[6] ? officeTimes.parts[6] : "17:00"
                            validator: opens.validator
                            onEditingFinished: officeTimes.save()
                        }
                    }
                    // Hours set otherwise (several ranges of days): shown as they are, kept until changed here.
                    // None typed: its office's card's when it has some (said below), else the usual ones.
                    CopyText {
                        sioul: panel.sioul
                        theme: panel.theme
                        activeFocusOnTab: false
                        copyButton: false
                        Layout.fillWidth: true
                        text: officeTimes.stored === "" ? (panel.detail !== null && panel.detail.office && panel.detail.office.from === "card" ? "" : panel.sioul.text("task-office-usual")) : officeTimes.parts ? "" : officeTimes.stored
                        visible: text !== ""
                        wrapMode: TextEdit.Wrap
                        font.pixelSize: 13
                        color: panel.theme.muted
                    }
                }
                Label {
                    text: panel.sioul.text("task-field-repeat")
                    color: panel.theme.muted
                    Layout.maximumWidth: 120
                    wrapMode: Text.Wrap
                    opacity: panel.keeps("repeat") ? 1 : 0.45
                }
                PlainComboBox {
                    readonly property var choices: ["", "daily", "weekly", "monthly", "yearly"]

                    Layout.fillWidth: true
                    enabled: panel.canEdit && panel.keeps("repeat")
                    opacity: panel.keeps("repeat") ? 1 : 0.45
                    model: choices.map(c => panel.sioul.text("repeat-" + (c === "" ? "none" : c)))
                    currentIndex: panel.detail ? Math.max(0, choices.indexOf(panel.detail.edit.repeat)) : 0
                    onActivated: index => panel.change("repeat", choices[index])
                }
            }
            TextArea {
                id: taskNotes

                // A field shows where it is: a border, darker when it has the focus.
                background: Rectangle {
                    color: panel.theme.field
                    radius: panel.theme.radius
                    border.color: taskNotes.activeFocus ? panel.theme.focusEdge : panel.theme.edge
                    border.width: taskNotes.activeFocus ? 2 : 1
                }
                visible: panel.form && panel.moreShown && panel.detail !== null
                Layout.fillWidth: true
                Layout.preferredHeight: Math.max(90, implicitHeight)
                enabled: panel.canEdit
                text: panel.detail ? panel.detail.edit.notes : ""
                placeholderText: panel.sioul.text("task-field-notes")
                wrapMode: TextArea.Wrap
                font.family: panel.theme.readingFamily || font.family
                font.pixelSize: panel.theme.readingSize

                TextSpacing {
                    document: taskNotes.textDocument
                    spacing: panel.theme.readingSpacing
                }
                onEditingFinished: {
                    if (panel.detail && text !== panel.detail.edit.notes)
                        panel.change("notes", text)
                }
            }
            // A list to tick, in the notes: one more item, its words to type (docs/tasks.md, "Checklists").
            Button {
                objectName: "taskAddChecklist"
                visible: taskNotes.visible && taskNotes.enabled
                flat: true
                text: "+  " + panel.sioul.text("checklist-add")
                onClicked: {
                    const before = taskNotes.text.replace(/\s+$/, "")
                    // After an item, one more under it; after words, a blank line first.
                    const afterItem = /(^|\n)\s*([-*+]|\d+[.)])\s+\[[ xX-]\][^\n]*$/.test(before)
                    taskNotes.text = before === "" ? "- [ ] " : before + (afterItem ? "\n" : "\n\n") + "- [ ] "
                    taskNotes.forceActiveFocus()
                    taskNotes.cursorPosition = taskNotes.length
                }
            }

            // A new task from a card (Add ▾): what it will be tied to, until it is read.
            CopyText {
                sioul: panel.sioul
                theme: panel.theme
                activeFocusOnTab: false
                copyButton: false
                visible: panel.fresh && (panel.detail.source || "") !== ""
                Layout.fillWidth: true
                Layout.topMargin: 6
                text: visible ? panel.sioul.textWith("task-new-tied", "title", panel.detail.source) : ""
                wrapMode: TextEdit.Wrap
                color: panel.theme.muted
            }
            // Where it comes from, when an extension brought it (GitHub's issue): "From GitHub",
            // its labels, who it is assigned to and why it is yours, the service's words as plain
            // text. Its link is among its ties below. Made only when it shows.
            Loader {
                id: brought

                readonly property var view: panel.detail && panel.detail.brought ? panel.detail.brought : null

                objectName: "taskBrought"
                active: !panel.form && brought.view !== null
                visible: brought.active
                Layout.fillWidth: true
                Layout.topMargin: 6

                sourceComponent: Section {
                    theme: panel.theme
                    title: brought.view ? brought.view.title : ""

                    GridLayout {
                        Layout.fillWidth: true
                        columns: 2
                        columnSpacing: 12
                        rowSpacing: 4

                        Repeater {
                            model: brought.view ? brought.view.rows.length * 2 : 0

                            delegate: CopyText {
                                required property int index

                                readonly property var row: brought.view.rows[Math.floor(index / 2)]
                                readonly property bool isLabel: index % 2 === 0

                                sioul: panel.sioul
                                theme: panel.theme
                                activeFocusOnTab: false
                                copyButton: false
                                Layout.fillWidth: !isLabel
                                Layout.alignment: Qt.AlignTop
                                text: isLabel ? row[0] : row[1]
                                wrapMode: TextEdit.Wrap
                                color: isLabel ? panel.theme.muted : panel.theme.text
                            }
                        }
                    }
                }
            }
            RelatedList {
                Layout.fillWidth: true
                Layout.topMargin: 6
                sioul: panel.sioul
                theme: panel.theme
                title: panel.sioul.text("related-title")
                uri: panel.uid !== "" ? "sioul:task/" + encodeURIComponent(panel.uid) : ""
                // Steps and waits show above, in their own place.
                leaveOut: [panel.sioul.text("how-step"), panel.sioul.text("how-part-of"), panel.sioul.text("how-waits-for"), panel.sioul.text("how-unblocks")]
                onOpenThing: item => panel.window.openThing(item, true)
            }

            Repeater {
                model: (!panel.form || panel.moreShown) && panel.detail ? panel.detail.sessions : []

                delegate: Label {
                    required property string modelData

                    text: modelData
                    textFormat: Text.PlainText
                    font.pixelSize: 12
                    color: panel.theme.muted
                }
            }

            // Something new tied to it, or a tie to something that exists; nothing
            // before it is made. Shown by what its buttons ask, never by its own
            // height: a hidden row tells nothing of its buttons coming back.
            Flow {
                id: taskFoot

                objectName: "taskFoot"
                visible: !panel.making || (panel.canEdit && !panel.fresh)
                Layout.fillWidth: true
                Layout.topMargin: 6
                spacing: 6

                ThingActions {
                    visible: !panel.making
                    sioul: panel.sioul
                    theme: panel.theme
                    window: panel.window
                    source: panel.uid !== "" && panel.card ? { uri: "sioul:task/" + encodeURIComponent(panel.uid), kind: "task", key: panel.uid, title: panel.card.title } : null
                }
                // Nothing to delete before it is made, and read.
                Button {
                    flat: true
                    visible: panel.canEdit && !panel.fresh
                    text: panel.sioul.text("ui-delete")
                    onClicked: {
                        panel.sioul.deleteTask(panel.uid)
                        panel.closed()
                    }
                }
            }
        }
    }

    ConfirmDialog {
        id: moveAsk

        property var list: null

        sioul: panel.sioul
        theme: panel.theme
        onConfirmed: panel.moveTo(moveAsk.list, true)
    }

    // A step's menu (a right click, a long press), made the first time: its
    // details, or one place earlier or later among its task's steps.
    // Its card among what did not reach its server: the cause and the ways out (RefusedCard.qml).
    Later {
        id: refusedCard

        sourceComponent: Component {
            RefusedCard {
                sioul: panel.sioul
                theme: panel.theme
            }
        }
    }

    Later {
        id: stepMenu

        sourceComponent: Component {
            SioulMenu {
                id: stepActions

                readonly property var step: panel.detail && panel.menuStep >= 0 && panel.menuStep < panel.detail.steps.length ? panel.detail.steps[panel.menuStep] : null

                MenuItem {
                    text: panel.sioul.text("ui-details")
                    onTriggered: {
                        if (stepActions.step !== null)
                            panel.uid = stepActions.step.uid
                    }
                }
                MenuItem {
                    objectName: "stepEarlier"
                    enabled: panel.canMoveSteps && panel.menuStep > 0
                    text: panel.sioul.text("task-step-earlier")
                    onTriggered: panel.shiftStep(panel.menuStep, -1)
                }
                MenuItem {
                    objectName: "stepLater"
                    enabled: panel.canMoveSteps && panel.detail !== null && panel.menuStep < panel.detail.steps.length - 1
                    text: panel.sioul.text("task-step-later")
                    onTriggered: panel.shiftStep(panel.menuStep, 1)
                }
                MenuSeparator {}
                // Steps of its own, opened with the line to add them (docs/tasks.md, "Composed tasks").
                MenuItem {
                    objectName: "stepBreakDown"
                    enabled: stepActions.step !== null && !stepActions.step.read_only
                    text: panel.sioul.text("task-break-down")
                    onTriggered: {
                        panel.uid = stepActions.step.uid
                        panel.addStep()
                    }
                }
                MenuItem {
                    objectName: "stepMakeOwn"
                    enabled: stepActions.step !== null && panel.canEdit && !stepActions.step.read_only
                    text: panel.sioul.text("task-make-own")
                    onTriggered: {
                        const uid = stepActions.step.uid
                        panel.composed(panel.sioul.makeStepOf(uid, "", false), null)
                    }
                }
                MenuItem {
                    objectName: "stepFold"
                    enabled: stepActions.step !== null && panel.canEdit && !stepActions.step.read_only
                    text: panel.sioul.text("task-fold")
                    onTriggered: panel.foldStep(stepActions.step.uid)
                }
                // A step of an appointment's task that comes after it (part E6): laid from its end,
                // said under Coming back, never dropped once it is over.
                MenuItem {
                    objectName: "stepAfter"
                    visible: stepActions.step !== null && panel.detail !== null && !!panel.detail.appointment
                    height: visible ? implicitHeight : 0
                    enabled: stepActions.step !== null && panel.canEdit && !stepActions.step.read_only
                    checkable: true
                    checked: stepActions.step !== null && stepActions.step.after === true
                    text: panel.sioul.text("task-step-after")
                    onTriggered: panel.composed(panel.sioul.setStepAfter(stepActions.step.uid, checked), null)
                }
            }
        }
    }

    // A pinned task's menu, made the first time: its block in the agenda,
    // moved, or left to the plan.
    Later {
        id: pinMenu

        sourceComponent: Component {
            SioulMenu {
                MenuItem {
                    text: panel.sioul.text("task-pinned-open")
                    onTriggered: panel.window.openThing({ kind: "event", uri: "", key: pinned.pin ? pinned.pin.key : "" }, true)
                }
                MenuItem {
                    enabled: pinned.pin !== null && !pinned.pin.read_only && panel.canEdit
                    text: panel.sioul.text("task-pinned-move")
                    onTriggered: doAt.now().ask()
                }
                MenuItem {
                    enabled: pinned.pin !== null && !pinned.pin.read_only && panel.canEdit
                    text: panel.sioul.text("day-let-plan")
                    onTriggered: error.text = panel.sioul.setTaskAt(panel.uid, "")
                }
            }
        }
    }

    // "Do at…": its day, its time and how long, made the first time it is
    // asked for. The task's block, an event, is made there or moved there;
    // "Undo" waits in the status line (docs/tasks.md, "Pinned to a time").
    Later {
        id: doAt

        sourceComponent: Component {
            SafeDialog {
                id: doAtForm

                readonly property var lengths: [5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 240]
                // The lengths offered: the usual ones, and the block's own.
                property var shown: doAtForm.lengths
                property string problem: ""
                readonly property bool ready: /^([01][0-9]|2[0-3]):[0-5][0-9]$/.test(timeField.text) && dayField.date.length === 10

                function pad(n) {
                    return n < 10 ? "0" + n : String(n)
                }

                // On its block when it has one; else the next quarter of an hour
                // (tomorrow at 9:00 late in the evening), as long as the plan lays it.
                function ask() {
                    const pin = panel.detail ? panel.detail.pin : null
                    let day = ""
                    let time = ""
                    let length = 30
                    if (pin) {
                        day = pin.at.slice(0, 10)
                        time = pin.at.slice(11, 16)
                        length = pin.minutes
                    } else {
                        const d = panel.wall(Date.now())
                        d.setMinutes(Math.ceil((d.getMinutes() + 1) / 15) * 15, 0, 0)
                        if (d.getHours() >= 22) {
                            d.setDate(d.getDate() + 1)
                            d.setHours(9, 0, 0, 0)
                        }
                        day = d.getFullYear() + "-" + doAtForm.pad(d.getMonth() + 1) + "-" + doAtForm.pad(d.getDate())
                        time = doAtForm.pad(d.getHours()) + ":" + doAtForm.pad(d.getMinutes())
                        length = panel.detail && panel.detail.pin_minutes > 0 ? panel.detail.pin_minutes : 30
                    }
                    doAtForm.shown = doAtForm.lengths.indexOf(length) < 0 ? doAtForm.lengths.concat([length]).sort((a, b) => a - b) : doAtForm.lengths
                    dayField.date = day
                    timeField.text = time
                    lengthField.currentIndex = doAtForm.shown.indexOf(length)
                    doAtForm.problem = ""
                    doAtForm.open()
                }

                function save() {
                    if (!doAtForm.ready)
                        return
                    const problem = panel.sioul.pinTask(panel.uid, dayField.date + "T" + timeField.text, doAtForm.shown[Math.max(0, lengthField.currentIndex)])
                    if (problem !== "") {
                        doAtForm.problem = problem
                        return
                    }
                    doAtForm.close()
                }

                parent: Overlay.overlay
                anchors.centerIn: parent
                modal: true
                width: Math.min(440, (parent ? doAtForm.roomWidth : 440) - 2 * panel.theme.gap)
                title: panel.sioul.text("task-do-at")

                ColumnLayout {
                    width: parent.width
                    spacing: 8

                    Label {
                        Layout.fillWidth: true
                        text: panel.sioul.text("task-do-at-help")
                        wrapMode: Text.Wrap
                        font.pixelSize: 13
                        color: panel.theme.muted
                    }
                    GridLayout {
                        Layout.fillWidth: true
                        columns: 2
                        columnSpacing: 10
                        rowSpacing: 6

                        Label {
                            text: panel.sioul.text("task-do-at-day")
                            color: panel.theme.muted
                        }
                        DateField {
                            id: dayField
                            hourField: timeField

                            theme: panel.theme
                            sioul: panel.sioul
                            locale: panel.window.sioulLocale
                            pickLabel: panel.sioul.text("event-pick-day")
                        }
                        Label {
                            text: panel.sioul.text("task-do-at-time")
                            color: panel.theme.muted
                        }
                        ClockField {
                            id: timeField

                            theme: panel.theme
                            sioul: panel.sioul
                            Accessible.name: panel.sioul.text("task-do-at-time")
                            onAccepted: doAtForm.save()
                        }
                        Label {
                            text: panel.sioul.text("task-do-at-length")
                            color: panel.theme.muted
                        }
                        PlainComboBox {
                            id: lengthField

                            Layout.fillWidth: true
                            model: doAtForm.shown.map(m => panel.theme.plain(panel.minutesText(m)))
                            Accessible.name: panel.sioul.text("task-do-at-length")
                        }
                    }
                    CopyText {
                        sioul: panel.sioul
                        theme: panel.theme
                        activeFocusOnTab: false
                        copyButton: false
                        visible: doAtForm.problem !== ""
                        Layout.fillWidth: true
                        text: doAtForm.problem
                        wrapMode: TextEdit.Wrap
                        color: panel.theme.warm
                    }
                    RowLayout {
                        Layout.fillWidth: true

                        Item {
                            Layout.fillWidth: true
                        }
                        Button {
                            text: panel.sioul.text("ui-cancel")
                            onClicked: doAtForm.close()
                        }
                        Button {
                            text: panel.sioul.text("task-do-at-save")
                            highlighted: true
                            enabled: doAtForm.ready
                            onClicked: doAtForm.save()
                        }
                    }
                }
            }
        }
    }
}
