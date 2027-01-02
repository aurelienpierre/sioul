// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One task's card (the light cards, 15 December 2026; docs/tasks.md, "A
// task's card"). It shows what the task has, never the fields it could have.
// Three parts stay in place while the rest scrolls:
//
// - the top bar: « ‹ Tasks » (the card it came from, else the Tasks page),
//   then what is done with the task, each with its words: Start, Done and
//   Put off…, whose menu says on each line what it does (Not now, later
//   today; Not today, tomorrow, absent when the task is not negotiable; Do
//   at…, choose the time; Give up, set apart, with Undo). Where the width is
//   short, « Tasks » gives up its word first, the arrow stays;
// - the title, whole at the top of the scroll and two lines at most once
//   scrolled, never out of sight (someone whose short-term memory fails has
//   it before them at the end of a long description); the time spent
//   follows its last word in grey, text only, hidden once the card scrolls;
// - the links toolbar at the bottom (ThingActions.qml): Add, Link to…,
//   Links and Delete.
//
// Between them one scrolling area: the pills in one fixed order, what files
// the task first (its list, hidden when there is one list only; its domain;
// its category, faint while empty), its time second (its length, its repeat
// or its date asked, and « + », which adds a detail); each pill edits
// itself where it is. Then its description, its checklist ticked there
// without moving the scroll, written in place (CardNotes.qml); then the
// details it has, each edited where it is, and the first three of its ties.
// A rarely used field is a line of « + Detail », shown on the card only once
// chosen or once the task has it. Each change is saved as it is made: only
// the lines that changed are written.
//
// A new task is one line, read as it is typed ("Polish the shoes tomorrow
// ~20m": docs/tasks.md, "One line makes a task"), its pills under it,
// preset, and « + Detail » for the rest; Enter makes it (or leaving the
// line: another field, Back, Escape), and the card goes on as the task's.
// Left with nothing typed, nothing is made.

pragma ComponentBehavior: Bound

import QtQml
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import com.aurelienpierre.sioul

CardFrame {
    id: panel

    // Sioul's backend is the frame's `sioul`.
    required property var window
    property string uid: ""
    property var detail: null
    // The form as the panel last read or saved the task: each save says it, and
    // only what was changed since is written over the file as it is then (a
    // tick or a drag elsewhere meanwhile stays: `TaskEdit::changed_over`).
    property var readEdit: null
    // The projects a task can belong to: [{id, title}].
    property var projects: []
    // The kinds of task, as you named them: {id, label}.
    property var kinds: []
    // Every category in use, to choose one again.
    property var categories: []
    // Back's word: the card this one was opened from ("" for the Tasks page).
    property string backTitle: ""
    // A new task's line, not made yet: the frame's `making`.
    // Its notes being written in place (CardNotes.qml).
    property bool editing: false
    // Its title being written in place (a tap on it): the frame's `titleEditing`.
    // Its timer just stopped here: one optional line on what was done in that round
    // (« Ce qui a été fait », 16z), offered at the top until it is said or the card changes.
    property bool roundOffered: false
    // The start of the round that Stop ended (its timer's, Unix seconds): the line is
    // written on that round alone, never on another of the task (review 6, R6-5).
    property real roundStart: 0
    // A task not made yet: what « Lier à… » holds, each {uri, title, kind}, tied in its one
    // write once its title makes it (creation design §2; `work::held_ties`).
    property var heldTies: []
    // The details chosen in « + Detail » since the card opened: shown though still empty.
    property var added: ({})
    // For the window's pictures and tests: every line of « + Detail » shown at once
    // (what "More" unfolded before the light cards).
    property bool moreShown: false
    onMoreShownChanged: {
        if (!panel.moreShown)
            return
        const all = {}
        for (const key of panel.detailLines) {
            if (key !== "notes")
                all[key] = true
        }
        panel.added = all
    }
    // A new task's pills set by hand: the line typed no longer sets them.
    property var byHand: ({})
    // "How was it?" unfolded, on a task done: its fold's own state.
    property bool feltShown: false
    // The task just made from the line: its card waits until it is read back.
    property string madeUid: ""
    // A new task's domain set by hand: a list chosen after no longer presets it.
    property bool areaByHand: false
    // Fields changed after the making, before the reading: saved once it is read.
    property bool unsaved: false
    // The details' editors, made again for each task shown (their own editing undoes their bindings).
    property bool sectionsOn: true
    // The next wait added ("Then wait", TODO 15at.1): at least a count of a unit (0 minutes,
    // 1 hours, 2 days, 3 weeks, 4 months), at most a count of a unit (0 minutes, 1 hours,
    // 2 days, 3 weeks; 0, unsaid), and what happens at its end (0 tell, 1 ring, 2 quiet).
    property int gapCount: 0
    property int gapUnit: 2
    property int mostCount: 0
    property int mostUnit: 1
    property int endChoice: 0
    // Minutes in each unit, months apart.
    readonly property var unitMinutes: [1, 60, 1440, 7 * 1440]
    readonly property var endWords: ["tell", "ring", "quiet"]
    readonly property var card: panel.detail ? panel.detail.card : null
    // Its line among what did not reach its server, read with its details; null when it has none.
    // (A page's stand-in for Sioul without it: none.)
    readonly property var refused: panel.uid !== "" && panel.detail !== null && typeof panel.sioul.refusedOf === "function" ? JSON.parse(panel.sioul.refusedOf("sioul:task/" + panel.uid) || "null") : null
    // Its writes under way or failed (backend `taskwrites`, `taskSaves`: {saving, problem,
    // failed, to}): every change is written off the window's thread, on the task's own line.
    readonly property var save: panel.uid !== "" && typeof panel.sioul.taskSaves === "string" && panel.sioul.taskSaves !== "" ? (JSON.parse(panel.sioul.taskSaves)[panel.uid] || null) : null
    readonly property bool saving: panel.save !== null && panel.save.saving === true
    // Written, or written and waiting for the plan that reads it (`settling`): the card keeps
    // what it asked, and no second order is sent; read again once its plan is published,
    // or at once after a failure, which shows the file as it is (review F1).
    readonly property bool busy: panel.saving || (panel.save !== null && panel.save.settling === true)
    onBusyChanged: {
        if (!panel.busy)
            panel.reload()
    }
    // A task not read yet: new, or just made (`newTaskForm`, no card).
    readonly property bool fresh: panel.detail !== null && !panel.detail.card
    // « Prévoir… »'s panel, null until it is asked for.
    readonly property var planRunForm: planRun.form
    readonly property bool canEdit: panel.fresh || (panel.card !== null && !panel.card.read_only)
    // A new task's line, or one just made and not read yet: what it holds is kept in the card.
    readonly property bool form: panel.making || panel.fresh
    readonly property bool done: panel.card !== null && (panel.card.status === "completed" || panel.card.status === "cancelled")
    // A routine done today with no turn open today (chores-routines §4.4, §5.3): its bar offers
    // « Refaire » alone, one more turn today. Its timer running keeps the timer's button.
    readonly property bool doneToday: !panel.done && panel.detail !== null && panel.detail.done_today === true && !panel.timerHere
    // The four costs; the gain apart.
    readonly property var costs: ["cognitive", "emotional", "anxiety", "body"]
    // What its list does not keep (Google Tasks): greyed, never hidden.
    readonly property var limited: panel.detail && panel.detail.limited ? panel.detail.limited : []
    // The gap the next wait added takes, in minutes: 0, none; in calendar months
    // (`nextGapMonths`) when months are chosen, then 0 here.
    readonly property int nextGap: panel.gapUnit === 4 ? 0 : panel.gapCount * panel.unitMinutes[panel.gapUnit]
    readonly property int nextGapMonths: panel.gapUnit === 4 ? panel.gapCount : 0
    // Its longest time in minutes: 0, unsaid; what happens at its end.
    readonly property int nextMost: panel.mostCount * panel.unitMinutes[panel.mostUnit]
    readonly property string nextEnd: panel.endWords[panel.endChoice]
    // Its natural width, which the page gives it beside the list (TasksPage.qml):
    // about 70 characters of the body font, a readable line; no cap of its own
    // (docs/qt-quick.md, "An editing card's width").
    readonly property real naturalWidth: Math.ceil(70 * body.averageCharacterWidth) + 2 * panel.pad + 12
    // The costs' tiles, once their detail shows (for the window's tests and pictures).
    readonly property var costTiles: costsLoader.item ? costsLoader.item.tiles : null
    // Inside the card's parts the frame's `pad`: the bars reach its edges, the rest keeps it from
    // them. The area under the title scrolled (`scrolled`, the frame's): the title on two lines at
    // most, the time spent hidden. The scrolling area itself, the frame's, whose place the keys'
    // focus and the window's pictures move.
    readonly property Flickable flick: panel.scrollItem ? panel.scrollItem.contentItem as Flickable : null
    // The task's fields as the card shows them: a new task's with what its line says.
    readonly property var edit: panel.detail === null ? null : panel.making ? panel.merged(panel.detail.edit, panel.lineEdit) : panel.detail.edit
    // What a new task's line says (`capture`, docs/tasks.md, "One line makes a task").
    // A title Sioul gave the new task itself (a message's subject, any Add ▾): never read,
    // only what is typed after it (the review of the light cards, 2).
    property string givenTitle: ""
    // What the line understood and the person keeps as words (each chip's ✕), for this task:
    // "kind\u0000words".
    property var keptWords: []
    // The part of the line typed by the person: after a given title, else the whole line.
    readonly property string typedLine: !panel.making ? "" : panel.givenTitle === "" ? title.text : title.text.startsWith(panel.givenTitle) ? title.text.slice(panel.givenTitle.length) : ""
    // The typed part read (`capture`, docs/tasks.md, "One line makes a task"): {chips, edit}.
    readonly property var lineRead: panel.making && panel.typedLine.trim() !== "" && typeof panel.sioul.capture === "function" ? JSON.parse(panel.sioul.capture(panel.typedLine) || "{}") : ({ chips: [], edit: {} })
    // What it understood and the person did not keep as words, each shown as a pill with its ✕.
    readonly property var lineChips: (panel.lineRead.chips || []).filter(c => panel.keptWords.indexOf(c.kind + "\u0000" + c.text) < 0)
    // The fields those chips set.
    readonly property var lineEdit: {
        const e = {}
        for (const c of panel.lineChips) {
            if (c.kind === "start" || c.kind === "due" || c.kind === "kind")
                e[c.kind] = c.value
            else if (c.kind === "estimate")
                e.estimate = Number(c.value)
            else if (c.kind === "project")
                e.projects = (e.projects || []).concat([c.value])
            else if (c.kind === "tag")
                e.categories = (e.categories || []).concat([c.value])
            else if (c.kind === "repeat") {
                // "weekly 2 since-done", "monthly 1 fixed 2026-11-05" (`capture::Comes`, TODO 15y).
                const parts = c.value.split(" ")
                e.repeat = parts[0]
                e.every = Number(parts[1])
                e.rhythm = parts[2]
                if (parts[3] && !e.start)
                    e.start = parts[3]
            }
        }
        return e
    }
    // It comes back (a repeat): Put off… and the time spent speak of today's turn.
    readonly property bool repeats: panel.edit !== null && (panel.edit.repeat || "") !== ""
    // Not negotiable: no « Not today ».
    readonly property bool firm: panel.edit !== null && panel.edit.non_negotiable === true
    // A repeating task that can be skipped on a tight day loses its turn with « Not today »
    // (the next branch, chores-model, says it; none can yet).
    readonly property bool skippable: false
    // A routine: whatever comes back, by a rhythm or « quand je veux » (chores-routines §4.1).
    readonly property bool comesBack: panel.edit !== null && ((panel.edit.repeat || "") !== "" || panel.edit.rhythm === "when-wanted")
    // What a new one's line is called: a routine's has its own words.
    readonly property string newLine: panel.sioul.text(panel.comesBack ? "routine-new-line" : "task-new-line")
    // The lists that keep tasks: its list's pill is hidden when there is one only.
    readonly property int listCount: panel.detail && panel.detail.lists ? panel.detail.lists.filter(l => l.tasks).length : 0
    // The timer running, as Sioul keeps it (`focusSession`: {task, start, planned, paused_at,
    // paused}); null when none runs. Read again at once when it changes anywhere (a press on
    // its notification, another device: `focus_said`).
    readonly property var timer: typeof panel.sioul.focusSession === "string" && panel.sioul.focusSession !== "" ? JSON.parse(panel.sioul.focusSession) : null
    // This task's timer runs (another task's leaves Start as it is).
    readonly property bool timerHere: panel.timer !== null && panel.uid !== "" && panel.timer.task === panel.uid
    // This task goes on in the background ({task, title, line, asks, back_at}, a second in Unix
    // time, 0 for « when I want »); null when it does not. Its Start then reads what it waits for.
    readonly property var heldHere: panel.timer !== null && panel.uid !== "" && !panel.timerHere ? (panel.timer.background || []).find(h => h.task === panel.uid) || null : null
    // When it comes back ("14:10"); "" without a time, or once it asked for you.
    readonly property string heldUntil: panel.heldHere !== null && panel.heldHere.back_at > 0 && panel.heldHere.asks !== true ? Qt.formatTime(new Date(panel.heldHere.back_at * 1000), "HH:mm") : ""
    // Now, moved on each half minute while this task's timer runs, and at once when the timer
    // changes (a stale now counted a minute short).
    property real timerNow: Date.now() / 1000
    onTimerChanged: panel.timerNow = Date.now() / 1000
    // Its minutes so far, pauses left out.
    readonly property int timerMinutes: panel.minutesOf(panel.timerHere ? panel.timer : null)

    // The minutes of `timer` so far, pauses left out; none, 0: a binding may ask of one that
    // just went (a TypeError in the tests' log).
    function minutesOf(timer) {
        return timer === null ? 0 : Math.floor(Math.max(0, (timer.paused_at ? timer.paused_at : panel.timerNow) - timer.start - (timer.paused || 0)) / 60)
    }

    // Its time, as the Start button says it: « En cours · 12 min », « En pause · 12 min ».
    readonly property string timerTime: panel.timerMinutes === 0 ? "0 min" : panel.minutesText(panel.timerMinutes)

    Timer {
        interval: 30000
        repeat: true
        running: panel.timerHere && !panel.timer.paused_at
        triggeredOnStart: true
        onTriggered: panel.timerNow = Date.now() / 1000
    }

    // The time spent, said after the title while the card is not scrolled: "12 min spent".
    readonly property string spentShown: !panel.scrolled && !panel.making && panel.detail !== null ? (panel.detail.spent_said || "") : ""
    // The lines of « + Detail »: each a detail the card shows once chosen or once the task has it.
    // The block « Attend / Libère »'s way (creation design §3): false, what it waits for; true, what it frees.
    property bool freeing: false
    // « Libère autre chose » finds an appointment too: « Avant un rendez-vous » is no line of
    // its own (creation design §3).
    readonly property var detailLines: ["steps", "notes", "project", "assigned", "waits", "frees", "margins", "costs", "where", "billing", "kind", "busy", "supplies", "needs", "pay", "stepOf", "meal"]
    // The pairing's mark of a task's appointment (`pairs::APPOINTMENT`), held on a new task.
    readonly property string appointmentRel: "tag:aurelienpierre.com,2026:sioul/rel/appointment"

    function keeps(field) {
        return panel.limited.indexOf(field) < 0
    }

    // What its bigger task says of it while it says nothing itself.
    readonly property string importanceAbove: panel.detail !== null ? panel.detail.importance_above || "normal" : "normal"

    // Its word, from its number (`tasks::Importance`): 1 to 4 important, 5 normal, 6 to 9 can
    // wait; none, its bigger task's.
    function importanceNow() {
        const number = panel.edit !== null ? panel.edit.priority || 0 : 0
        return number === 0 ? panel.importanceAbove : number < 5 ? "important" : number === 5 ? "normal" : "can-wait"
    }

    // Another word alone writes a number (`tasks::number_for`): another program's 3 stays 3.
    function setImportance(word) {
        if (word !== panel.importanceNow())
            panel.change("priority", word === "important" ? 1 : word === "can-wait" ? 9 : panel.importanceAbove === "normal" ? 0 : 5)
    }

    // Whether one of the person's own places is left to add beside `held`.
    function ownPlaceLeft(held) {
        return typeof panel.sioul.placesNamed === "function" && JSON.parse(panel.sioul.placesNamed("", false) || "[]").some(c => held.indexOf((c.place.mine || [])[0]) < 0)
    }

    // Whether a place holds a pointer: the person's places or a card's address.
    function hasPlace(place) {
        return !!place && ((place.mine || []).length > 0 || (place.contact || "") !== "")
    }

    // The place written from the shared editor: words typed (a pointer they no longer name goes,
    // Sioul drops it), a place chosen with « @ » (its pointer and its address as the words), or
    // nothing, which takes the place off (review 19, R19-4).
    // Both in one edit, one save (review 20, R20-1: two saves dropped the card's pointer).
    function setPlace(words, pointer) {
        const fields = { location: words }
        if (pointer !== null)
            fields.place = pointer
        else if (words === "")
            fields.place = {}
        panel.changeMany(fields)
    }

    signal closed
    // « ‹ Tasks »: back to the card it came from, else closed.
    signal backAsked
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
    // A new task made from its line.
    signal made(string uid)

    // A new task's fields with what its line says, unless set by hand on its pills.
    function merged(edit, line) {
        const out = Object.assign({}, edit)
        for (const field of ["due", "start", "kind", "repeat"]) {
            if ((line[field] || "") !== "" && panel.byHand[field] !== true)
                out[field] = line[field]
        }
        if (line.estimate > 0 && panel.byHand.estimate !== true)
            out.estimate = line.estimate
        // How it comes back goes with its number and its rhythm.
        if ((line.repeat || "") !== "" && panel.byHand.repeat !== true) {
            out.every = line.every
            out.rhythm = line.rhythm
        }
        // Added to what the task has (a project it was made from stays), never replacing it.
        for (const field of ["projects", "categories"]) {
            if ((line[field] || []).length > 0 && panel.byHand[field] !== true)
                out[field] = (edit[field] || []).concat(line[field].filter(v => (edit[field] || []).indexOf(v) < 0))
        }
        return out
    }

    // The title a new task gets: its given title, then the words typed, less those the line
    // understood and the person did not keep as words.
    function lineTitle() {
        const line = title.text.trim()
        if (panel.typedLine.trim() === "" || typeof panel.sioul.capture !== "function")
            return line
        let typed = panel.typedLine
        if (panel.keptWords.length === 0 && panel.lineRead.edit && panel.lineRead.edit.title !== undefined) {
            typed = panel.lineRead.edit.title
        } else {
            for (const c of panel.lineChips) {
                const at = c.text !== "" ? typed.lastIndexOf(c.text) : -1
                if (at >= 0)
                    typed = typed.slice(0, at) + typed.slice(at + c.text.length)
            }
        }
        const made = (panel.givenTitle + " " + typed.replace(/\s+/g, " ")).trim()
        return made !== "" ? made : line
    }

    // The templates the line offers (TODO 15z): those whose title starts with what is typed,
    // none while nothing is typed. Read from what Sioul holds, no file. A new routine is offered
    // none: what is typed names it, and Enter makes it, never another routine's turn.
    readonly property var lineTemplates: panel.making && !panel.comesBack && typeof panel.sioul.templates === "function" ? JSON.parse(panel.sioul.templates(panel.typedLine) || "[]") : []

    // A template called for today from the line: its turn opens (written off the window's
    // thread), and its card opens in place of the new task's.
    function callTemplate(uid) {
        panel.sioul.setTaskTurn(uid, "call", "")
        error.text = ""
        panel.making = false
        panel.heldTies = []
        panel.byHand = ({})
        panel.keptWords = []
        panel.givenTitle = ""
        title.text = ""
        panel.made(uid)
    }

    // A chip's ✕: what it understood goes back into the title as words, for this task.
    function keepAsWords(chip) {
        panel.keptWords = panel.keptWords.concat([chip.kind + "\u0000" + chip.text])
    }

    // A chip in words, as its pill says it.
    function chipWords(chip) {
        switch (chip.kind) {
        case "start":
            return panel.dayWords(chip.value)
        case "due":
            return panel.sioul.textWith("task-pill-due", "date", panel.dayWords(chip.value))
        case "estimate":
            return panel.minutesText(Number(chip.value))
        case "repeat": {
            const parts = chip.value.split(" ")
            const words = panel.repeatWords({ repeat: parts[0], every: Number(parts[1]), rhythm: parts[2] })
            return parts[3] ? words + " · " + panel.dayWords(parts[3]) : words
        }
        case "project": {
            const project = panel.projects.find(p => p.id === chip.value)
            return project ? project.title : chip.value
        }
        case "kind": {
            const kind = panel.kinds.find(k => k.id === chip.value)
            return kind ? kind.label : chip.value
        }
        }
        return chip.value
    }

    // What the task has of a detail of « + Detail ».
    function has(key) {
        const e = panel.edit
        if (!e || !panel.detail)
            return false
        switch (key) {
        case "steps":
            return panel.detail.steps.length > 0
        case "notes":
            return (e.notes || "") !== ""
        case "project":
            return (e.projects || []).length > 0
        case "assigned":
            return (e.assigned_to || []).length > 0
        case "waits":
            return panel.detail.waits_for.length > 0
        case "frees":
            return (panel.detail.frees || []).length > 0
        case "margins":
            return !!e.margins && (e.margins.before > 0 || e.margins.after > 0)
        case "costs":
            return panel.costs.concat(["gain"]).some(n => panel.rating(n) !== null) || (e.energy || "") !== ""
        // « Où et quand » (places §3): its place, its open hours followed, its conditions.
        case "where":
            return e.office_hours === true || (e.location || "") !== "" || panel.hasPlace(e.place) || e.daylight === true || e.dry === true || (panel.detail.office || null) !== null
        case "billing":
            return e.billable === true || e.billable === false
        case "kind":
            return (e.kind || "") !== ""
        case "busy":
            return e.busy === true
        case "supplies":
            return (e.supplies || []).length > 0
        // « Ce qu'il faut » (shared supplies B4): shown on a task that needs something, or gathers.
        case "needs":
            return (e.supplies_needed || []).length > 0 || e.gathers === true
        // « À payer » (docs/tasks.md): shown on a task that asks some money.
        case "pay":
            return (e.to_pay || []).length > 0
        case "appointment":
            return !!panel.detail.appointment
        case "stepOf":
            return (panel.detail.parent_title || "") !== ""
        // « Avant un repas » (a cooking, model §7.3.1): its tie, by the meal's own name.
        case "meal":
            return !!panel.detail.meal && (panel.detail.meal.key || "") !== ""
        }
        return false
    }

    // A detail shown: the task has it, or it was chosen in « + Detail ».
    function shows(key) {
        return panel.has(key) || panel.added[key] === true
    }

    // A detail offered in « + Detail »: not shown yet, and one the task can take.
    function offers(key) {
        if (key === "notes")
            return panel.canEdit && !panel.editing
        if (panel.shows(key))
            return false
        switch (key) {
        case "steps":
            return panel.keeps("steps")
        case "supplies":
            return panel.detail !== null && !!panel.detail.supplies && panel.detail.supplies.keeps === true
        case "appointment":
            return !panel.form && panel.detail !== null && panel.detail.keeps_ties !== false
        case "stepOf":
            // On a new task too: the bigger task held until it is made (creation design §2).
            return panel.making || !panel.form
        // A task read (made already), which can have one: a meal to tie it to.
        case "meal":
            return !panel.form && panel.detail !== null && !!panel.detail.meal && (panel.detail.meal.choices || []).length > 0
        case "busy":
            return !panel.done
        }
        return true
    }

    // A detail typed in stays shown, its last line taken out elsewhere too.
    function keepShown(key) {
        if (panel.added[key] !== true)
            panel.added = Object.assign({}, panel.added, { [key]: true })
    }

    // A line of « + Detail » chosen: the detail shown, its field ready.
    function addDetail(key) {
        if (key === "notes") {
            panel.editing = true
            Qt.callLater(() => notesBlock.focusText())
            return
        }
        panel.added = Object.assign({}, panel.added, { [key]: true })
        // « Attend autre chose » and « Libère autre chose » open the one block, its way chosen.
        if (key === "waits" || key === "frees")
            panel.freeing = key === "frees"
        if (key === "steps")
            Qt.callLater(() => {
                if (stepsLoader.item)
                    stepsLoader.item.focusLine()
            })
    }

    // The task read whole off the window's thread (`ask("task-card")`, `work::task`), as the
    // other cards read theirs: `reload` asks, `took` shows the answer. A stand-in without `ask`
    // (the window's tests) reads it at once.
    readonly property Asked taskAsk: Asked {
        sioul: panel.sioul
        kind: "task-card"
        direct: () => panel.sioul.task(panel.uid)
        onArrived: text => panel.took(text)
    }

    function reload() {
        if (panel.uid === "") {
            if (!panel.making)
                panel.detail = null
            return
        }
        // Its changes still being written or read: the card stays as kept; read once they are (`onBusyChanged`).
        if (panel.busy)
            return
        panel.taskAsk.args = JSON.stringify({ uid: panel.uid })
        panel.taskAsk.againSaid()
    }

    // The task's answer (`taskAsk`): its card, its form and its ties, at once.
    function took(text) {
        // A change on its way since it was asked: the card stays as kept, read again once written.
        if (text === "" || panel.uid === "" || panel.busy)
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

    // A thing chosen by « Lier à… » on a task not made yet: held once, tied when it is made.
    function holdTie(item) {
        if (!panel.making || !item || !item.uri || panel.heldTies.some(t => t.uri === item.uri))
            return
        panel.heldTies = panel.heldTies.concat([{ uri: item.uri, title: item.title || "", kind: item.kind || "" }])
    }

    // A new task's line: blank, or what Add ▾ makes from `source` (a card's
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
        panel.byHand = ({})
        panel.keptWords = []
        panel.added = ({})
        panel.editing = false
        panel.titleEditing = false
        // A title Sioul gives is kept as it is: only what is typed after it is read.
        panel.givenTitle = blank.edit.title || ""
        panel.heldTies = []
        panel.making = true
        panel.detail = blank
        title.text = blank.edit.title || ""
        error.text = ""
        panel.flick.contentY = 0
        title.forceActiveFocus()
        title.selectAll()
        return ""
    }

    // A new task whose making failed (its list gone): its order set aside, its line again with
    // its fields, to choose a list; the card host starts the line (`remakeAsked`).
    signal remakeAsked(var edit)
    // The ties « Lier à… » held when it was made: given back with its fields if it must be made
    // again (review 8 R8-8).
    property var madeTies: []
    function makeAgain() {
        const edit = Object.assign({}, panel.detail.edit, panel.madeTies.length > 0 ? { ties: panel.madeTies } : {})
        panel.sioul.setAsideTaskSave(panel.uid)
        panel.remakeAsked(edit)
    }

    // A new task's line given back its fields (`makeAgain`): its list as the line starts, chosen again.
    function restoreEdit(edit) {
        if (!panel.making || !panel.detail)
            return
        title.text = edit.title || ""
        // Made once already: its title is kept as it is, nothing read again.
        panel.givenTitle = edit.title || ""
        panel.areaByHand = true
        // Its held ties back on « Liens », never among its fields.
        panel.heldTies = (edit.ties || []).map(uri => ({ uri: uri, title: "", kind: "" }))
        const fields = Object.assign({}, edit)
        delete fields.ties
        panel.hold(Object.assign({}, panel.detail.edit, fields))
    }

    // The line given: the task made from it, in the list chosen. The card then
    // goes on as any task's (the page opens it: `made`).
    function make() {
        const line = title.text.trim()
        if (!panel.making || line === "" || !panel.detail)
            return
        const given = panel.lineTitle()
        const edit = Object.assign({}, panel.edit, { title: given })
        // Refused at once when it cannot be made; else its UID at once, written on its own line,
        // with the ties « Lier à… » held (`ties`, read beside its fields).
        panel.madeTies = panel.heldTies.map(t => t.uri)
        const asked = panel.heldTies.length > 0 ? Object.assign({}, edit, { ties: panel.madeTies }) : edit
        const answer = JSON.parse(panel.sioul.makeTask(JSON.stringify(asked), panel.detail.list || ""))
        if (answer.error) {
            error.text = answer.error
            return
        }
        error.text = ""
        panel.making = false
        panel.byHand = ({})
        panel.keptWords = []
        panel.givenTitle = ""
        panel.madeUid = answer.uid
        title.text = given
        panel.detail = Object.assign({}, panel.detail, { edit: edit })
        panel.made(answer.uid)
    }

    // The line left (closed, another task opened): a line typed makes the
    // task, as leaving it does; the card does not go on with it.
    function leave() {
        if (panel.making && title.text.trim() !== "") {
            panel.make()
            panel.madeUid = ""
        }
        panel.making = false
    }

    // Put away on a phone with a title typed and no Enter: made now, as leaving the card makes
    // it, before Android may end Sioul and take what was typed with it (review 9 N9-b, as the
    // event card's). The card stays open; coming back, it is the task's. A task already made:
    // the title or notes being written saved now.
    function goneAway() {
        if (panel.making) {
            if (title.text.trim() !== "") {
                // A place or another pop-up being typed in: given to the new task before it is made.
                panel.endTyping()
                panel.make()
            }
            return
        }
        panel.commit()
    }

    Connections {
        target: Qt.application
        enabled: Qt.platform.os === "android" && panel.detail !== null

        function onStateChanged() {
            if (Application.state === Qt.ApplicationSuspended || Application.state === Qt.ApplicationHidden)
                panel.goneAway()
        }
    }

    // The card leaves its task (another one, another card, closed): what was typed in any of its
    // lines and pop-ups is given to this task first. The next one's read takes the fields away, and
    // what changed the card took no keyboard from them.
    function leaveTask() {
        if (panel.making || !panel.detail)
            return
        panel.endTyping()
        if (stepsLoader.item)
            stepsLoader.item.giveLine()
        if (panel.roundOffered && roundDid.text.trim() !== "")
            panel.sioul.sayRound(panel.uid, panel.roundStart, roundDid.text)
        roundDid.text = ""
        panel.commit()
    }

    // To another task from this one (its bigger task, a step, what it waits for).
    function goTo(uid) {
        panel.leaveTask()
        panel.uid = uid
    }

    // What you are typing (the title, the notes), saved now, the card staying as it is.
    function commit() {
        if (panel.making || !panel.detail)
            return
        // The word a phone's keyboard still composes counts as typed.
        Qt.inputMethod.commit()
        if (panel.titleEditing && title.text.trim() !== "" && title.text.trim() !== panel.detail.edit.title)
            panel.change("title", title.text.trim())
        else if (panel.editing)
            notesBlock.commit()
    }

    // Back and Escape leave writing first (the title, the notes), saved; then the card goes back.
    function stepBack() {
        if (panel.titleEditing) {
            panel.endTitle()
            return true
        }
        if (panel.editing) {
            notesBlock.commit()
            panel.editing = false
            return true
        }
        return false
    }

    // The title written in place, saved, and read again.
    function endTitle() {
        if (panel.detail && !panel.form && title.text.trim() !== "" && title.text.trim() !== panel.detail.edit.title)
            panel.change("title", title.text.trim())
        panel.titleEditing = false
    }

    // A tap on the title: written in place.
    function editTitle() {
        if (!panel.canEdit || panel.form)
            return
        title.text = panel.detail ? panel.detail.edit.title : ""
        panel.titleEditing = true
        title.forceActiveFocus()
    }

    // Notes written from the card: saved with Undo (`notes_undo`, the branch card-edit-toggle).
    function saveNotes(text) {
        if (!panel.detail || !panel.canEdit)
            return
        if (panel.fresh) {
            panel.change("notes", text)
            return
        }
        const edit = Object.assign({}, panel.detail.edit, { notes: text })
        // The notes the writing began from: changed meanwhile elsewhere, the backend keeps
        // their ticks on what was typed, or says another version was there, with Undo. Emptied,
        // they are written empty only when the person emptied them (`cleared`): an empty field
        // never writes over notes (16 December 2026).
        panel.sioul.saveTaskApart(panel.uid, JSON.stringify(Object.assign({}, edit, { read: panel.readEdit || panel.detail.edit, notes_undo: true, notes_base: notesBlock.started, notes_cleared: notesBlock.cleared })))
        panel.detail = Object.assign({}, panel.detail, { edit: edit })
        panel.readEdit = edit
    }

    // For the window's tests: the line typed (or the one given kept), then confirmed.
    function confirmTitle(text) {
        if (text) {
            title.clear()
            title.insert(0, text)
        }
        panel.make()
    }

    // For the window's pictures: the costs and the gain in view.
    function showRatings() {
        panel.added = Object.assign({}, panel.added, { costs: true })
        Qt.callLater(() => {
            if (costsLoader.item) {
                const top = costsLoader.mapToItem(panel.bodyItem, 0, 0).y
                panel.flick.contentY = Math.max(0, Math.min(top - 12, panel.flick.contentHeight - panel.flick.height))
            }
        })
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

    // For the window's tests: the menus and editors of the card, made, by name
    // ("putOff", "when", "length", "category", "area", "list", "more", "start").
    function menu(name) {
        const later = { putOff: putOffMenu, when: whenEditor, length: lengthMenu, category: categoryPills.editor, area: areaPill.menu, importance: importanceMenu, list: listMenu, more: moreMenu, start: startMenu, meaning: meaningPill.menu }[name]
        return later ? later.now() : null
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

    // The card's own copy changed: a task not made yet, or not read yet. What
    // is typed in the line stays typed.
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

    // Its domain: `area` ("work", "admin", "household", "leisure") ticked or not, set by hand.
    function setArea(area, on) {
        const was = panel.areaOn()
        panel.areaByHand = true
        panel.change("area", ["work", "admin", "household", "leisure"].filter(a => a === area ? on : was.indexOf(a) >= 0).join("+"))
    }

    // Its domains as shown: its own, else what its tags say.
    function areaOn() {
        if (!panel.edit)
            return []
        const own = panel.edit.area || ""
        return (own !== "" ? own : (panel.detail.area_tags || "")).split("+").filter(a => a !== "")
    }

    // Its one category (TODO 15e): the first of those it has; another chosen takes its
    // place, the others it may have kept as they are; "" takes it away.
    // Its categories (TODO 15e: one, typed or chosen): `name` takes the place of the one at
    // `index` (after the others when it has none there); "" takes them all away, said with
    // Undo (the review of the light cards, 11).
    function setCategory(name, index) {
        const now = panel.edit ? (panel.edit.categories || []) : []
        const clean = name.trim().replace(/^#/, "")
        if (clean === "") {
            if (now.length > 0)
                panel.change("categories", [], { categories_undo: true })
            return
        }
        const at = index === undefined || index < 0 || index >= now.length ? now.length : index
        const next = now.slice()
        next.splice(at, at < now.length ? 1 : 0, clean)
        panel.change("categories", next.filter((c, i) => next.indexOf(c) === i))
    }

    // Self-care or chore as it holds now: a new task's form, else the task's
    // own or today's turn's (`DetailView::meaning_now`); "" unsaid.
    function meaningNow() {
        const said = panel.form ? (panel.edit ? (panel.edit.meaning || "") : "") : (panel.detail ? (panel.detail.meaning_now || "") : "")
        return said === "unsaid" ? "" : said
    }

    // Said from its pill: a new task's form, or a task done once, holds it as its own
    // field; a task that comes back says it for today's turn, written off the window's
    // thread (`setTaskTurn`); shown at once.
    function setMeaning(word) {
        // A task done once: its own field, saved as the form's others are.
        if (panel.form || !panel.repeats) {
            panel.change("meaning", word === "" ? "unsaid" : word)
            if (!panel.form)
                panel.detail = Object.assign({}, panel.detail, { meaning_now: word })
            return
        }
        panel.sioul.setTaskTurn(panel.uid, "meaning", word)
        panel.detail = Object.assign({}, panel.detail, { meaning_now: word })
    }

    // Short or long for today (`DetailView::long_now`), written off the window's thread.
    function setLength(word) {
        panel.sioul.setTaskTurn(panel.uid, "length", word)
        panel.detail = Object.assign({}, panel.detail, { long_now: word === "long" })
    }

    // The repeat's units, as its editor lists them (TODO 15y).
    readonly property var repeatUnits: ["daily", "weekly", "monthly", "yearly"]

    // Comes back every `every` of the unit at `unit` (`repeatUnits`); 0, it does not come back.
    // The unit after the four, « quand je veux », makes it a template (TODO 15z): no repeat of its
    // own, at rest until called from the new-task line.
    function setRepeat(every, unit) {
        if (unit === panel.repeatUnits.length) {
            if (panel.edit && panel.edit.repeat)
                panel.change("repeat", "")
            panel.change("rhythm", "when-wanted")
            return
        }
        if (panel.edit && panel.edit.rhythm === "when-wanted")
            panel.change("rhythm", "fixed")
        if (every <= 0) {
            panel.change("repeat", "")
            return
        }
        const repeat = panel.repeatUnits[Math.max(0, unit)]
        if (!panel.edit || panel.edit.repeat !== repeat)
            panel.change("repeat", repeat)
        if (!panel.edit || panel.edit.every !== every)
            panel.change("every", every)
    }

    // A template (« Quand je veux », TODO 15z).
    readonly property bool template: panel.edit !== null && panel.edit.rhythm === "when-wanted"

    // How it comes back, in words: « Tous les 14 jours », « Toutes les semaines, depuis la dernière fois ».
    function repeatWords(edit) {
        const every = Math.max(1, edit.every || 1)
        const words = panel.sioul.textCounted("repeat-every-" + edit.repeat, every)
        return edit.rhythm === "since-done" ? panel.sioul.textArgs("repeat-since-done", JSON.stringify({ repeat: words })) : words
    }

    // Whether it has two versions: a short length and a longer one.
    function twoLengths() {
        return panel.edit !== null && panel.edit.estimate > 0 && panel.edit.estimate_long > panel.edit.estimate
    }

    // The length pill's words: « Courte, 20 min » or « Longue, 45 min » with two versions
    // (the one that holds today), else its length, else « Durée ».
    function lengthWords() {
        // A routine that adds up: what waits of its turn, « environ 30 min » (chores-routines §4.6, R6).
        if (!panel.form && panel.detail !== null && (panel.detail.amount_said || "") !== "")
            return panel.detail.amount_said
        if (!panel.edit || !(panel.edit.estimate > 0))
            return panel.sioul.text("task-pill-length-empty")
        if (!panel.twoLengths())
            return panel.minutesText(panel.edit.estimate)
        const isLong = !panel.form && panel.detail !== null && panel.detail.long_now === true
        return panel.sioul.textArgs(isLong ? "task-length-long" : "task-length-short", JSON.stringify({ length: panel.minutesText(isLong ? panel.edit.estimate_long : panel.edit.estimate) }))
    }

    // What it waits for, in a task not read yet; with a gap in minutes, or in
    // calendar months (`months`), written in the task waited for once this one
    // is (work.rs, `write_gaps`).
    function waitFor(other, otherTitle, wait, gap, months, most, end) {
        const edit = Object.assign({}, panel.detail.edit)
        edit.waits_for = (edit.waits_for || []).filter(u => u !== other).concat(wait ? [other] : [])
        const gaps = Object.assign({}, edit.wait_gaps || {})
        const inMonths = Object.assign({}, edit.wait_months || {})
        const longest = Object.assign({}, edit.wait_at_most || {})
        const ends = Object.assign({}, edit.wait_at_end || {})
        delete gaps[other]
        delete inMonths[other]
        delete longest[other]
        delete ends[other]
        if (wait && months > 0)
            inMonths[other] = months
        else if (wait && gap > 0)
            gaps[other] = gap
        if (wait && most > 0)
            longest[other] = most
        if (wait && end && end !== "tell")
            ends[other] = end
        edit.wait_gaps = gaps
        edit.wait_months = inMonths
        edit.wait_at_most = longest
        edit.wait_at_end = ends
        const shown = panel.detail.waits_for.filter(w => w[0] !== other).concat(wait ? [[other, otherTitle, panel.gapWords(gap, months, most, end)]] : [])
        panel.hold(edit, { waits_for: shown })
    }

    // What it frees, in a task not made yet (« Libère », creation design §3): written
    // in the task it frees once this one is (work.rs, `frees_of_new`).
    function freeOf(other, otherTitle, free) {
        const edit = Object.assign({}, panel.detail.edit)
        edit.frees = (edit.frees || []).filter(u => u !== other).concat(free ? [other] : [])
        const shown = (panel.detail.frees || []).filter(f => f[0] !== other).concat(free ? [[other, otherTitle]] : [])
        panel.hold(edit, { frees: shown })
    }

    // A task found in the block's field, or made from it, tied the way chosen: « Attend » (it
    // waits for that one) or « Libère » (that one waits for it); the same line either way
    // (work.rs, `set_waits`), held on a task not made yet.
    function tieFound(other, otherTitle) {
        const held = panel.fresh || panel.making
        if (panel.freeing && held)
            panel.freeOf(other, otherTitle, true)
        else if (panel.freeing)
            // On this card's own line: a refusal shows here (review 10 R10-8).
            error.text = panel.sioul.setFrees(panel.uid, other, true, panel.nextGap, panel.nextGapMonths, panel.nextMost, panel.nextEnd)
        else if (held)
            panel.waitFor(other, otherTitle, true, panel.nextGap, panel.nextGapMonths, panel.nextMost, panel.nextEnd)
        else
            error.text = panel.sioul.setWaits(panel.uid, other, true, panel.nextGap, panel.nextGapMonths, panel.nextMost, panel.nextEnd)
        panel.forgetNextWait()
    }

    // An appointment found under « Libère » (creation design §3): this task comes before it, as
    // the pairing ties them (its date asked the appointment's start); a repeating one, the
    // time chosen. On a task not made yet, held in its links and tied once it is made
    // (`work::held_appointment`).
    function tieAppointment(line) {
        // Held only on a task not made: a fresh one has its file and UID, and is tied by the event
        // writes' order as a made one is; held, its save would write the `#<rid>` link raw (review 9 R9-5).
        if (panel.making) {
            const edit = Object.assign({}, panel.detail.edit)
            // The time chosen goes with the held link, after a "#" (`work::held_appointment`,
            // review 7 S2 / review 8 R8-12): never its next time instead.
            const uri = line.uri + ((line.rid || "") !== "" ? "#" + line.rid : "")
            edit.links = (edit.links || []).filter(l => l.rel !== panel.appointmentRel).concat([{ uri: uri, label: line.title || "", rel: panel.appointmentRel }])
            panel.hold(edit, { appointment: { title: line.title || "", when: line.when || "", key: line.key || "", here: true, held: true } })
            return
        }
        panel.tieBefore(line.key, line.rid || "")
    }

    // This task tied before the appointment in `key` (its time `rid`, "" its next), as the event
    // card's « À faire avant » ties it: an order of the event writes, off the window's thread
    // (review 8 R8-10); what went wrong said on the status line, the card read again once written.
    function tieBefore(key, rid) {
        error.text = ""
        panel.sioul.changeEvent(key, JSON.stringify({ field: "before", task: panel.uid, tie: true, rid: rid }))
    }

    // « Créer la tâche « … » »: a task made from the words typed, in this task's list and
    // project, tied the way chosen. On a task made, the tie is in the new task's own form,
    // written by the same order that makes it (review 7, B1: `makeTask` only queues the
    // write, so a second call could not find the new task yet): « Libère », it waits for this
    // one (`waits_for`, with the gap chosen); « Attend », it frees this one (`frees`). On a
    // task not made yet, the new one is made first and held as a tie (`tieFound`), written
    // after it in the same queue.
    function makeAndTie(words) {
        const blank = JSON.parse(panel.sioul.newTaskForm("", "", 0, panel.detail.list || ""))
        if (blank.error) {
            error.text = blank.error
            return
        }
        const held = panel.fresh || panel.making
        let edit = Object.assign({}, blank.edit, { title: words, projects: (panel.edit && panel.edit.projects) || [] })
        if (!held && panel.freeing) {
            const me = panel.uid
            edit.waits_for = [me]
            edit.wait_gaps = panel.nextGapMonths > 0 || !(panel.nextGap > 0) ? {} : { [me]: panel.nextGap }
            edit.wait_months = panel.nextGapMonths > 0 ? { [me]: panel.nextGapMonths } : {}
            edit.wait_at_most = panel.nextMost > 0 ? { [me]: panel.nextMost } : {}
            edit.wait_at_end = panel.nextEnd && panel.nextEnd !== "tell" ? { [me]: panel.nextEnd } : {}
        } else if (!held) {
            edit.frees = [panel.uid]
        }
        const answer = JSON.parse(panel.sioul.makeTask(JSON.stringify(edit), panel.detail.list || ""))
        if (answer.error) {
            error.text = answer.error
            return
        }
        if (held)
            panel.tieFound(answer.uid, words)
        else
            panel.forgetNextWait()
    }

    // The next wait's choices back to none, once given to a wait or as another task shows.
    function forgetNextWait() {
        panel.gapCount = 0
        panel.gapUnit = 2
        panel.mostCount = 0
        panel.mostUnit = 1
        panel.endChoice = 0
    }

    // A wait's gap in words, as the card says it (taskview.rs, `gap_words`):
    // "two weeks after it", "two months after it" (calendar months).
    // Its longest time and its end after it, as the card says them (TODO 15at.1):
    // "30 min after it, at most 45 min, rings at the end".
    function gapWords(minutes, months, most, end) {
        let least = ""
        if (months > 0)
            least = panel.sioul.textCounted("task-waits-after-months", months)
        else if (!(minutes > 0))
            least = ""
        else if (minutes % (7 * 1440) === 0)
            least = panel.sioul.textCounted("task-waits-after-weeks", minutes / (7 * 1440))
        else if (minutes % 1440 === 0)
            least = panel.sioul.textCounted("task-waits-after-days", minutes / 1440)
        else if (minutes % 60 === 0)
            least = panel.sioul.textCounted("task-waits-after-hours", minutes / 60)
        else
            least = panel.sioul.textArgs("task-waits-after-time", JSON.stringify({ time: panel.spanWords(minutes) }))
        const parts = least === "" ? [] : [least]
        if (most > 0 && most > (months > 0 ? 0 : minutes))
            parts.push(panel.sioul.textArgs("task-waits-at-most", JSON.stringify({ time: panel.spanWords(most) })))
        if (end === "ring")
            parts.push(panel.sioul.text("task-waits-end-ring"))
        else if (end === "quiet")
            parts.push(panel.sioul.text("task-waits-end-quiet"))
        return parts.join(", ")
    }

    // "45 min", "1 h 30", "3 days" (taskview.rs, `span_words`).
    function spanWords(minutes) {
        if (minutes >= 1440 && minutes % 1440 === 0)
            return (minutes / 1440) + " " + panel.sioul.textCounted("task-waits-gap-days", minutes / 1440)
        const hours = Math.floor(minutes / 60), rest = minutes % 60
        if (hours === 0)
            return panel.sioul.textArgs("task-minutes-short", JSON.stringify({ minutes: String(rest) }))
        if (rest === 0)
            return panel.sioul.textArgs("task-hours-short", JSON.stringify({ hours: String(hours) }))
        return panel.sioul.textArgs("task-hours-minutes-short", JSON.stringify({ hours: String(hours), minutes: (rest < 10 ? "0" : "") + rest }))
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
    // file puts the box back, and the line under its title says why. The scroll
    // stays where it is: the box ticked stays under the finger.
    function tick(line, state) {
        if (!panel.detail || !panel.canEdit || panel.fresh)
            return
        const after = JSON.parse(panel.sioul.tickedNotes(panel.detail.edit.notes, line, state) || "{}")
        if (after.error !== undefined || after.notes === undefined) {
            error.text = after.error || ""
            return
        }
        const at = panel.flick.contentY
        panel.detail = Object.assign({}, panel.detail, { edit: Object.assign({}, panel.detail.edit, { notes: after.notes }) })
        // A save after it writes only what the card changed: never these notes back.
        if (panel.readEdit)
            panel.readEdit = Object.assign({}, panel.readEdit, { notes: after.notes })
        error.text = panel.sioul.tickItem("task", panel.uid, line, after.mark, after.words)
        panel.flick.contentY = at
        Qt.callLater(() => panel.flick.contentY = Math.max(0, Math.min(at, panel.flick.contentHeight - panel.flick.height)))
    }

    // Saves the card with one field changed; a task not made or not read yet keeps it in its card.
    function change(field, value, said) {
        panel.changeMany({ [field]: value }, said)
    }

    // Several fields changed by one act, written in one save.
    function changeMany(fields, said) {
        if (!panel.detail || !panel.canEdit)
            return
        // A new task's own fields, never what its line says: words taken out of the line take
        // what they set with them, unless it was set by hand (`byHand`).
        const edit = Object.assign({}, panel.detail.edit, fields)
        if (panel.making) {
            const hand = Object.assign({}, panel.byHand)
            for (const field of Object.keys(fields))
                hand[field] = true
            panel.byHand = hand
        }
        if (panel.fresh) {
            panel.hold(edit)
            return
        }
        // A date asked its start would make refused: said at once, nothing written (the field keeps what was typed).
        if ("start" in fields || "due" in fields) {
            const refused = panel.sioul.taskDatesRefusal(edit.start, edit.due)
            if (refused !== "") {
                error.text = refused
                return
            }
        }
        // Written on its own line, off the window's thread: what fails is said under the title
        // (`save`), and the task read again once its line ends (`onBusyChanged`).
        // `said`: what the save asks besides (`categories_undo`: said with Undo).
        panel.sioul.saveTaskApart(panel.uid, JSON.stringify(Object.assign({}, edit, { read: panel.readEdit || panel.detail.edit }, said || {})))
        error.text = ""
        // Kept as saved until it is read again: a second change at once (two
        // ratings given in a breath) goes on from this one, not from before it.
        panel.detail = Object.assign({}, panel.detail, { edit: edit })
        panel.readEdit = edit
    }

    // Another program's alarm taken off with ✕: gone from the card at once, from its file with the save.
    function takeAlarmOff(at) {
        if (!panel.detail || !panel.canEdit)
            return
        panel.change("alarms_off", [at])
        panel.detail = Object.assign({}, panel.detail, { alarms: (panel.detail.alarms || []).filter(a => a.at !== at) })
    }

    readonly property var marginMinutes: [0, 5, 10, 15, 20, 30, 45, 60, 90, 120]
    // The lengths its pill offers, as the form did; « Another length… » for the rest.
    readonly property var lengths: [2, 5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 240]

    // The time kept before or after it, saved.
    function changeMargin(side, minutes) {
        const margins = Object.assign({ before: 0, after: 0 }, panel.edit.margins)
        margins[side] = minutes
        panel.change("margins", margins)
    }

    // A cost or the gain, 0 to 10; null when unsaid.
    function rating(name) {
        const value = panel.edit && panel.edit.demands ? panel.edit.demands[name] : null
        return value === undefined ? null : value
    }

    function changeRating(name, value) {
        const demands = Object.assign({ cognitive: null, emotional: null, anxiety: null, body: null, gain: null }, panel.edit.demands)
        demands[name] = value
        panel.change("demands", demands)
    }

    // Several at once ("Looks right": what was felt before, for what was unsaid), in one save.
    function changeRatings(values) {
        const demands = Object.assign({ cognitive: null, emotional: null, anxiety: null, body: null, gain: null }, panel.edit.demands, values)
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

    // A day as its pill says it: its weekday within the week ahead, else "30 October";
    // with its hour when it has one.
    function dayWords(text) {
        if (!text)
            return ""
        const day = new Date(text.slice(0, 10) + "T12:00:00")
        if (isNaN(day.getTime()))
            return text
        const now = new Date(panel.today() + "T12:00:00")
        const ahead = Math.round((day.getTime() - now.getTime()) / 86400000)
        const words = day.toLocaleDateString(panel.window.sioulLocale, ahead >= 0 && ahead < 7 ? "dddd" : "d MMMM")
        return text.length > 10 ? words + " " + text.slice(11, 16) : words
    }

    // Today's "How was it?" as kept so far; null when none today (an older turn's stays out).
    function feltToday() {
        if (!panel.detail || !panel.detail.edit || !panel.detail.edit.felt)
            return null
        return panel.detail.felt_on === panel.today() ? panel.detail.edit.felt : null
    }

    // How it was, kept as felt (only that, read from the file itself: what
    // else the task says is left as it is on disk).
    // Shown at once, so that a second tile tapped meanwhile keeps the first; not written, said,
    // and the task read again as it is.
    readonly property ActsOff feltActs: ActsOff {
        sioul: panel.sioul
    }
    function keepFelt(values) {
        const uid = panel.uid
        error.text = ""
        panel.detail = Object.assign({}, panel.detail, { edit: Object.assign({}, panel.detail.edit, { felt: values }), felt_on: panel.today() })
        panel.feltActs.act("felt", { uid: uid, felt: values }, () => JSON.stringify({ problem: panel.sioul.setFelt(uid, JSON.stringify(values)) }), answer => {
            const said = answer.problem || ""
            if (said === "")
                return
            if (panel.uid !== uid) {
                panel.sioul.status = said
                return
            }
            error.text = said
            panel.reload()
        })
    }

    function minutesText(m) {
        if (m === 0)
            return "—"
        if (m < 60)
            return m + " min"
        return Math.floor(m / 60) + " h" + (m % 60 ? " " + (m % 60 < 10 ? "0" : "") + m % 60 : "")
    }

    // Its steps shown, the line to add one ready (a step's menu: "Break it down").
    function addStep() {
        panel.addDetail("steps")
    }

    // Its steps in their order (docs/tasks.md, "Steps in order"): one dragged
    // with a mouse, the step it is dropped before ("": after them all); moved
    // by its menu (a right click, a long press), or Alt+↑ and Alt+↓.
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
    // A new task's bigger task, held until the task is made (`TaskEdit::parent`); "" none.
    function holdStepOf(bigger, biggerTitle) {
        const edit = Object.assign({}, panel.detail.edit, { parent: bigger })
        panel.hold(edit, { parent_title: biggerTitle })
    }

    function makeStepOf(bigger) {
        const uid = panel.uid
        panel.composed(panel.sioul.makeStepOf(uid, bigger, false), () => panel.composed(panel.sioul.makeStepOf(uid, bigger, true), null))
    }

    // A step of this task folded into its list.
    function foldStep(uid) {
        panel.composed(panel.sioul.foldStep(uid, false), () => panel.composed(panel.sioul.foldStep(uid, true), null))
    }

    // "Make it a step of…" from a list's menu: its line, to find the bigger task.
    function askStepOf() {
        panel.added = Object.assign({}, panel.added, { stepOf: true })
        Qt.callLater(() => {
            if (stepOfLoader.item)
                stepOfLoader.item.forceActiveFocus()
        })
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

    // Put off…: "Not now", later today; "Not today", tomorrow (or this turn skipped);
    // "Give up", with Undo (TODO 15j).
    function notNow() {
        panel.sioul.notNow(panel.uid)
    }

    function notToday() {
        // « Assez pour aujourd'hui » on a turn that is skipped ends it done with its minutes: decided
        // by Sioul from the routine itself (`turns::enough_ends_done`), as on Now's card.
        if (typeof panel.sioul.notToday === "function")
            panel.sioul.notToday(panel.uid)
        else
            panel.sioul.notNow(panel.uid)
    }

    function giveUp() {
        panel.sioul.setTaskStatus(panel.uid, "cancelled")
    }

    onUidChanged: {
        // The task just made from the line: the card stays as it is until the task is read.
        if (panel.uid !== "" && panel.uid === panel.madeUid) {
            panel.madeUid = ""
            panel.reload()
            return
        }
        panel.madeUid = ""
        panel.making = false
        panel.editing = false
        panel.titleEditing = false
        panel.roundOffered = false
        panel.feltShown = false
        panel.unsaved = false
        panel.added = ({})
        panel.byHand = ({})
        panel.forgetNextWait()
        panel.detail = null
        // Its details' editors made again, bound to this task.
        panel.sectionsOn = false
        panel.reload()
        panel.sectionsOn = true
        panel.flick.contentY = 0
    }

    Connections {
        target: panel.sioul
        function onTasksChanged() {
            panel.reload()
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

    // The cards' one frame (CardFrame.qml, card-unity step 8): its bar with the type's mark, what is
    // done with the task and ✕ last, the line under it; the task's own title in the title's place
    // (`head`); the pills, the description, the details and the first ties in the frame's scrolling
    // body; the links' bar at the very bottom. CardHost is its place: « ‹ » and ✕ ask it to go back.
    host: QtObject {
        readonly property var window: panel.window
        // « ‹ Doctor » only when opened from another card; a new task's line keeps its way back
        // (« ‹ Tâches »); on a phone the window's « ‹ » goes back as this one does (review 38 R38-7).
        readonly property var previous: panel.making || panel.backTitle !== "" ? { title: panel.making ? panel.sioul.text("task-new-back") : panel.backTitle } : null

        function back() {
            panel.backAsked()
        }
        function close() {
            panel.backAsked()
        }
    }
    typeKind: "task"
    pilled: true
    // A routine's mark: two arrows in a circle, « Routine » (chores-routines §5.3, R6).
    typeWord: panel.comesBack && !panel.making ? panel.sioul.text("routine-mark") : ""
    barIcon: panel.comesBack && !panel.making ? "view-refresh" : panel.theme.kindIcons["task"] || ""
    barCompact: panel.theme.compact
    barName: "taskTopBar"
    lineName: "taskBarLine"
    bodyName: "taskScroll"
    title: panel.card ? panel.card.title : ""
    // On a phone the window's bar holds « ‹ », which closes the card: no ✕ beside it; none while made.
    closeShown: !panel.making && panel.window.compact !== true
    // The links toolbar, fixed at the bottom of the card being read: Add, Link to…, Links, Delete
    // (ThingActions.qml); while it is made too (creation design §2): « Lier à… » holds its ties,
    // « Liens » counts them, « Ajouter » waits for a title, « Supprimer » is greyed. While its
    // notes are written on a phone, the keyboard takes its place.
    toolSource: !panel.making && panel.uid !== "" && panel.card ? { uri: "sioul:task/" + encodeURIComponent(panel.uid), kind: "task", key: panel.uid, title: panel.card.title } : null
    toolbarShown: (panel.making || (panel.uid !== "" && panel.card !== null)) && !(panel.theme.compact && (panel.editing || panel.titleEditing))
    heldCount: panel.heldTies.length
    // One bar from a new line to the task made and read: never made anew between them.
    toolbarKept: true
    // Nothing to delete before it is made, and read.
    deletable: panel.canEdit && !panel.fresh
    onLinkAsked: tiePicker.now().show({ uri: "" }, "")
    onDeleteAsked: {
        panel.sioul.deleteTask(panel.uid)
        panel.closed()
    }

    // What is done with the task, each with its words, between the type's mark and ✕.
    // The bar's parts at their full width, words included (`acts.wordsWidth`): the bar says the
    // type's word only beside them, and they give way when the room is short (review 40 R40-6).
    barNeed: acts.visible ? acts.wordsWidth : 0
    barParts: [
        RowLayout {
            id: acts

            // Their full width with their words, whatever they show: Start's, Done's and Put off's
            // words measured, the ⋮, the spaces between.
            readonly property real wordsWidth: {
                // Put off's icon comes only when short: never counted, so that the measure does not
                // change as the buttons give way.
                const button = (b, words, icon) => b.visible ? Math.max(b.implicitBackgroundWidth + b.leftInset + b.rightInset, Math.ceil(words) + b.leftPadding + b.rightPadding + (icon ? b.icon.width + b.spacing : 0)) + acts.spacing : 0
                return button(startButton, startWidth.advanceWidth, true) + button(doneButton, doneWords.advanceWidth, true) + button(putOffButton, putOffWords.advanceWidth, false) + (taskMoreButton.visible ? 36 : 0) + 2
            }
            // A side card too short for their words (a computer's card of 520 points in a long
            // language): Done and Put off say their icons alone, their words in their tooltip and for
            // a screen reader, so that ⋮ and ✕ stay at the bar's edge. A phone keeps their words
            // where they fit, as they do at 412 points.
            readonly property bool iconsOnly: panel.barRoom > 0 && panel.barRoom < acts.wordsWidth

            visible: !panel.making && panel.card !== null
            spacing: 6

            TextMetrics {
                id: doneWords

                font: doneButton.font
                text: doneButton.text
            }
            TextMetrics {
                id: putOffWords

                font: putOffButton.font
                text: putOffButton.text
            }

            // Start: its focus menu (two minutes, 15, 25, 45, open-ended). While this task's
            // timer runs (here, from its notification, on another device), it says so,
            // « En cours · 12 min » or « En pause · 12 min », and a press stops it, as the
            // notification's Stop does (`focusStop`, said with Undo). Another task's timer
            // leaves it Start. Its width is the wider of its two states: nothing jumps.
            // While the task goes on in the background, it reads « En attente · 14:10 » (« Y
            // retourner » without a time, or once it asked for you), and a press takes it back
            // in hand, early or not (tasks' model §4.3).
            Button {
                id: startButton

                readonly property string startWords: panel.sioul.text("task-start")
                // Room for the words of its state beside the time (« En pause · 12 min »);
                // else, a phone's short width, the time alone (« 12 min », « ‖ 12 min »).
                readonly property real around: startButton.icon.width + startButton.spacing + startButton.leftPadding + startButton.rightPadding + 2
                readonly property real room: panel.width - 2 * (panel.pad - panel.theme.cardBarInset) - 36 - 3 * acts.spacing - (doneButton.visible ? doneButton.implicitWidth : 0) - (putOffButton.visible ? putOffButton.implicitWidth : 0) - (taskMoreButton.visible ? 36 + acts.spacing : 0)
                readonly property bool roomy: Math.max(startWidth.advanceWidth, timerWidth.advanceWidth, heldWidth.advanceWidth) + startButton.around <= startButton.room
                readonly property string timerKey: panel.timerHere ? (panel.timer.paused_at ? "task-timer-paused" : "task-timer-running") : ""

                readonly property string heldWords: panel.heldHere === null ? "" : panel.heldUntil !== "" ? panel.sioul.textWith("task-timer-waiting", "time", panel.heldUntil) : panel.sioul.text("background-back")
                readonly property string heldShort: panel.heldUntil !== "" ? panel.heldUntil : startButton.heldWords

                objectName: "taskStart"
                visible: !panel.done && !panel.doneToday && panel.card !== null && !panel.card.has_steps
                text: panel.timerHere ? panel.theme.plain(panel.sioul.textWith(startButton.roomy ? startButton.timerKey : startButton.timerKey + "-short", "time", panel.timerTime)) : startButton.heldWords !== "" ? panel.theme.plain(startButton.roomy ? startButton.heldWords : startButton.heldShort) : panel.sioul.text("task-start")
                icon.name: panel.timerHere ? "media-playback-stop" : panel.heldHere !== null ? "media-playback-start" : "chronometer-start"
                icon.color: panel.theme.accentText
                highlighted: true
                enabled: panel.canEdit
                // The wider of its states as they are said here: nothing jumps.
                Layout.preferredWidth: Math.ceil(Math.max(startWidth.advanceWidth, startButton.roomy ? Math.max(timerWidth.advanceWidth, heldWidth.advanceWidth) : Math.max(shortWidth.advanceWidth, panel.heldHere !== null ? heldShortWidth.advanceWidth : 0))) + startButton.around
                Accessible.name: panel.timerHere ? panel.sioul.textWith(startButton.timerKey + "-stop", "time", panel.timerTime) : panel.heldUntil !== "" ? panel.sioul.textWith("task-timer-waiting-back", "time", panel.heldUntil) : panel.heldHere !== null ? startButton.heldWords : startButton.startWords
                onClicked: {
                    if (panel.timerHere) {
                        const begun = panel.timer.start
                        panel.sioul.focusStop(false, "", "")
                        // Stopped at once (with Undo); what was done, if you want, after,
                        // on that round. A phone raises no keyboard for it: a tap does.
                        panel.roundStart = begun
                        panel.roundOffered = true
                        if (!panel.theme.compact)
                            Qt.callLater(() => roundDid.forceActiveFocus())
                    } else if (panel.heldHere !== null)
                        panel.focusSaid(panel.sioul.focusBack(panel.uid))
                    else
                        startMenu.now().popup(startButton, 0, startButton.height)
                }

                TextMetrics {
                    id: startWidth

                    font: startButton.font
                    text: startButton.startWords
                }
                TextMetrics {
                    id: heldWidth

                    font: startButton.font
                    text: startButton.heldWords
                }
                TextMetrics {
                    id: heldShortWidth

                    font: startButton.font
                    text: startButton.heldShort
                }
                // The widest its running states read: their words with "88 min".
                TextMetrics {
                    id: timerWidth

                    readonly property string running: panel.sioul.textWith("task-timer-running", "time", "88 min")
                    readonly property string paused: panel.sioul.textWith("task-timer-paused", "time", "88 min")

                    font: startButton.font
                    text: timerWidth.paused.length > timerWidth.running.length ? timerWidth.paused : timerWidth.running
                }
                TextMetrics {
                    id: shortWidth

                    font: startButton.font
                    text: panel.sioul.textWith("task-timer-paused-short", "time", "88 min")
                }
            }
            Button {
                id: doneButton

                objectName: "taskDone"
                visible: !panel.done && !panel.doneToday && panel.card !== null && !panel.card.has_steps
                text: panel.sioul.text("task-done")
                display: acts.iconsOnly ? AbstractButton.IconOnly : AbstractButton.TextBesideIcon
                // Its icon's width alone, the style's least width for a button with words aside.
                Layout.preferredWidth: acts.iconsOnly ? Math.max(36, implicitContentWidth + leftPadding + rightPadding) : -1
                ToolTip.visible: acts.iconsOnly && hovered
                ToolTip.text: panel.theme.plain(text)
                icon.name: "task-complete"
                icon.color: panel.theme.text
                // While a change is written, a second order waits for it (a click sends nothing).
                enabled: panel.canEdit && !panel.busy
                onClicked: panel.sioul.setTaskStatus(panel.uid, "completed")
            }
            Button {
                id: putOffButton

                objectName: "taskPutOff"
                visible: !panel.done && !panel.doneToday
                text: panel.sioul.text("task-put-off")
                display: acts.iconsOnly ? AbstractButton.IconOnly : AbstractButton.TextBesideIcon
                Layout.preferredWidth: acts.iconsOnly ? Math.max(36, implicitContentWidth + leftPadding + rightPadding) : -1
                icon.name: acts.iconsOnly ? "chronometer-pause" : ""
                icon.color: panel.theme.text
                ToolTip.visible: acts.iconsOnly && hovered
                ToolTip.text: panel.theme.plain(text)
                enabled: panel.canEdit && !panel.fresh
                checked: putOffMenu.item !== null && putOffMenu.item.visible
                onClicked: putOffMenu.now().popup(panel, panel.width - putOffMenu.now().implicitWidth - panel.pad / 2, panel.barItem.height)
            }
            // A routine done today: one more turn today, its rhythm kept (« Refaire », §4.4).
            Button {
                objectName: "routineAgain"
                visible: panel.doneToday
                text: panel.sioul.text("routine-again")
                icon.name: "view-refresh"
                icon.color: panel.theme.text
                enabled: panel.canEdit && !panel.busy
                onClicked: panel.sioul.setTaskTurn(panel.uid, "again", "")
            }
            // Done or given up: open again.
            Button {
                objectName: "taskOpenAgain"
                visible: panel.done
                // A routine stopped: « Reprendre » (chores-routines §4.4, R6).
                text: panel.sioul.text(panel.comesBack ? "routine-take-up" : "task-open-again")
                enabled: panel.canEdit && !panel.busy
                onClicked: panel.sioul.setTaskStatus(panel.uid, "needs-action")
            }
            // ⋮ last, just before ✕, at the place of the event's and the message's (review 40 R40-6):
            // what the task does beyond the words of its bar, a line each.
            ToolButton {
                id: taskMoreButton

                objectName: "taskMore"
                visible: panel.canEdit
                implicitWidth: 36
                Layout.preferredWidth: 36
                flat: true
                icon.name: "overflow-menu"
                icon.color: panel.theme.text
                Accessible.name: panel.sioul.text("ui-more-details")
                onClicked: taskMoreMenu.now().popup(taskMoreButton, 0, taskMoreButton.height)
            }
        }
    ]

    // The title, never out of sight: whole at the top, two lines at most once scrolled;
    // the time spent after its last word, in grey, while not scrolled. A tap writes it
    // in place. A new task: its one line, read as it is typed. In the frame's title's place.
    head: [
        Item {
            id: titleBlock

            objectName: "taskTitleBlock"
            // The frame's title's place: `pad` from each side, `cardTitleGap` above and below.
            width: parent ? parent.width : 0
            height: title.visible ? title.implicitHeight + 4 : titleRead.shownHeight

            CardTitle {
                id: titleRead

                objectName: "taskTitleRead"
                visible: !title.visible
                width: parent.width
                sioul: panel.sioul
                theme: panel.theme
                words: panel.card ? panel.card.title : ""
                extra: panel.spentShown
                scrolled: panel.scrolled
                struck: panel.card !== null && panel.card.status === "cancelled"
                writable: panel.canEdit && !panel.form
                onWriteAsked: panel.editTitle()
            }
            // A new task's one line, or the title written in place.
            TextField {
                id: title

                objectName: "taskTitle"
                visible: panel.making || panel.titleEditing || panel.fresh
                y: 2
                width: parent.width
                readOnly: !panel.canEdit
                placeholderText: panel.theme.plain(panel.making ? panel.newLine : panel.card ? panel.card.title : "")
                font.pixelSize: 19
                wrapMode: TextInput.Wrap
                // Like every field, a border: light, darker when it has the focus.
                background: Rectangle {
                    color: panel.theme.field
                    radius: panel.theme.radius
                    border.color: title.activeFocus ? panel.theme.focusEdge : panel.theme.edge
                    border.width: title.activeFocus ? 2 : 1
                }
                Accessible.name: panel.making ? panel.newLine : panel.sioul.text("task-title-field")
                // A new task is made by Enter, or as the card is left (`leave`), never because a pill,
                // a menu or the phone's going to the background takes the focus: what was typed
                // stays in the line (the review of the light cards, 1). A title written in place
                // is saved as it is left.
                onAccepted: {
                    // What is typed starts a template's title: Enter calls it (TODO 15z).
                    if (panel.making && panel.typedLine.trim() !== "" && panel.lineTemplates.length > 0)
                        panel.callTemplate(panel.lineTemplates[0].uid)
                    else if (panel.making)
                        panel.make()
                }
                onEditingFinished: {
                    if (panel.making)
                        return
                    if (panel.fresh)
                        panel.change("title", title.text.trim())
                    else if (panel.titleEditing)
                        panel.endTitle()
                }
                // This Escape is the field's, before the card's or the page's beside it.
                Keys.onShortcutOverride: event => {
                    if (event.key === Qt.Key_Escape && panel.titleEditing)
                        event.accepted = true
                }
                Keys.onEscapePressed: event => {
                    if (panel.titleEditing) {
                        title.text = panel.detail ? panel.detail.edit.title : ""
                        panel.titleEditing = false
                        event.accepted = true
                    } else {
                        event.accepted = false
                    }
                }
            }
        }
    ]

    // Everything else, in the frame's one scrolling area: the pills, the description, the
    // details it has, its first ties. No box that scrolls inside it.

    // Its timer just stopped here: what was done in that round, one optional line
    // (16z), written beside the round (« Ce qui a été fait » below); Enter keeps it,
    // Escape or nothing typed leaves the round as it is. Apart from where you
    // stopped (« Où j'en étais »), the line to start from next time.
    TextField {
        id: roundDid

        objectName: "taskRoundDid"
        // Gone while its timer runs again (the Stop undone, or started anew).
        visible: panel.roundOffered && !panel.making && !panel.timerHere
        Layout.fillWidth: true
        placeholderText: panel.sioul.text("task-round-did")
        Accessible.name: panel.sioul.text("task-round-did")
        onAccepted: {
            if (roundDid.text.trim() !== "")
                panel.sioul.sayRound(panel.uid, panel.roundStart, roundDid.text)
            roundDid.text = ""
            panel.roundOffered = false
        }
        // This Escape is the field's, before the card's or the page's beside it.
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Escape)
                event.accepted = true
        }
        Keys.onEscapePressed: {
            roundDid.text = ""
            panel.roundOffered = false
        }
        // Left with nothing typed: nothing to say (a phone has no Escape).
        onActiveFocusChanged: {
            if (!roundDid.activeFocus && roundDid.text.trim() === "")
                panel.roundOffered = false
        }
    }
    // Its timer running again: the line offered for the round before is withdrawn.
    Connections {
        target: panel
        function onTimerHereChanged() {
            if (panel.timerHere) {
                roundDid.text = ""
                panel.roundOffered = false
            }
        }
    }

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

    // The pills, in one order: what files it, then its time; each edits itself.
    // The way to its place, as an event's and a contact's (Directions.qml): its point
    // from the place's card (its GEO) or the places kept (`eventPoint`), else its address.
    readonly property Directions way: Directions {
        sioul: panel.sioul
    }
    function directions() {
        const place = panel.detail !== null && panel.detail.place_shown ? panel.detail.place_shown : null
        if (!place || (place.address || "") === "")
            return ""
        return panel.way.open(JSON.parse(panel.sioul.eventPoint(place.geo || "", place.address) || "{}"), place.address)
    }

    CardPills {
        id: pills

        theme: panel.theme
        kind: "task"
        visible: panel.detail !== null

        // What its line understood, and its templates, before the rows.
        lead: [
            // A new task: what its line understood, a pill each with its ✕, which puts the
            // words back into the title for good, for this task.
            Flow {
                objectName: "taskLineChips"
                visible: panel.making && panel.lineChips.length > 0
                Layout.fillWidth: true
                Layout.bottomMargin: 2
                spacing: panel.theme.pillGap

                Repeater {
                    model: panel.making ? panel.lineChips : []

                    delegate: Pill {
                        id: chip

                        required property var modelData

                        theme: panel.theme
                        wordsWidth: panel.width - 3 * panel.pad - 40
                        objectName: "taskLineChip:" + chip.modelData.kind
                        plain: true
                        word: panel.chipWords(chip.modelData) + "  ✕"
                        Accessible.name: panel.sioul.textWith("task-line-keep", "words", chip.modelData.text !== "" ? chip.modelData.text : panel.chipWords(chip.modelData))
                        onClicked: panel.keepAsWords(chip.modelData)
                    }
                }
            },
            Flow {
                objectName: "taskLineTemplates"
                visible: panel.making && panel.lineTemplates.length > 0
                Layout.fillWidth: true
                Layout.bottomMargin: 2
                spacing: panel.theme.pillGap

                Repeater {
                    model: panel.lineTemplates

                    delegate: Pill {
                        id: templateChip

                        required property var modelData

                        theme: panel.theme
                        wordsWidth: panel.width - 3 * panel.pad - 40
                        objectName: "taskLineTemplate:" + templateChip.modelData.uid
                        plain: true
                        word: panel.sioul.textWith("task-line-template", "title", templateChip.modelData.title)
                        Accessible.name: templateChip.word
                        onClicked: panel.callTemplate(templateChip.modelData.uid)
                    }
                }
            }
        ]

        // The list it is saved in (who can see it): hidden when there is one only.
        Pill {
            id: listPill
            theme: panel.theme
            wordsWidth: panel.width - 3 * panel.pad - 40

            objectName: "taskList"
            iconName: "view-calendar-tasks"
            readonly property var shown: panel.detail && panel.detail.lists ? panel.detail.lists.find(l => l.id === panel.detail.list) : null

            visible: panel.listCount > 1
            // A task just made moves once it is read (a moment).
            enabled: panel.canEdit && (panel.making || !panel.fresh)
            // Its name alone: no owner nor place, unless two are the same (`vdir::short_names`).
            word: listPill.shown ? listPill.shown.short || listPill.shown.name : ""
            Accessible.name: panel.sioul.textWith("task-pill-list", "name", listPill.word)
            chosen: listMenu.item !== null && listMenu.item.visible
            onClicked: listMenu.now().popup(listPill, 0, listPill.height)
        }
        // What it is for (docs/areas.md): one domain or several; a new task's preset from the
        // hours and its list; a task's with none of its own shows what its tags say, faintly.
        AreaPill {
            id: areaPill
            theme: panel.theme
            sioul: panel.sioul
            wordsWidth: panel.width - 3 * panel.pad - 40

            name: "taskArea"
            domains: panel.areaOn()
            enabled: panel.canEdit
            word: panel.areaOn().length > 0 ? panel.areaOn().map(a => panel.sioul.text("area-" + a)).join(", ") : panel.sioul.text("task-pill-area-empty")
            faint: panel.areaOn().length === 0 || (panel.edit !== null && (panel.edit.area || "") === "" && !panel.form)
            Accessible.name: panel.sioul.textWith("task-pill-area", "names", areaPill.word)
            // A new task's preset, said where it came from (its tags, its list, the hours).
            head: panel.form && panel.detail !== null && (panel.detail.area_preset === true || panel.detail.area_from === "tags") && !panel.areaByHand ? panel.sioul.text(panel.detail.area_from === "tags" ? "task-new-area-said-tags" : panel.detail.area_how === "list" ? "task-new-area-said-list" : "task-new-area-said") : ""
            onAreaToggled: (id, on) => panel.setArea(id, on)
        }
        // How important it is (docs/tasks.md, "Important, normal, can wait"): faint while it is
        // normal, and on a phone not there then, where it wrapped its row: in ⋮ (`moreMenu`). No
        // date and no hour is asked for it.
        Pill {
            id: importancePill
            theme: panel.theme
            wordsWidth: panel.width - 3 * panel.pad - 40

            objectName: "taskImportance"
            iconName: ({ "important": "mail-flag", "can-wait": "list-remove" })[panel.importanceNow()] || "view-sort"
            visible: !panel.theme.compact || panel.form || !importancePill.faint
            enabled: panel.canEdit && panel.keeps("priority")
            word: panel.sioul.text("task-importance-" + panel.importanceNow())
            faint: panel.importanceNow() === "normal"
            Accessible.name: panel.sioul.textWith("task-pill-importance", "name", panel.sioul.text("task-importance-" + panel.importanceNow()))
            chosen: importanceMenu.item !== null && importanceMenu.item.visible
            onClicked: importanceMenu.now().popup(importancePill, 0, importancePill.height)
        }
        // Its place (places §3): its short name, the editor under it; only when it has one.
        Pill {
            id: placePill
            theme: panel.theme
            wordsWidth: Math.min(panel.width < 500 ? 190 : 230, panel.width - 3 * panel.pad - 40)

            objectName: "taskPlace"
            iconName: "mark-location"
            visible: panel.detail !== null && !!panel.detail.place_shown
            enabled: panel.canEdit
            word: placePill.visible ? panel.detail.place_shown.name : ""
            Accessible.name: panel.sioul.textWith("task-pill-place", "name", placePill.word)
            onClicked: placeEditor.now().ask(placePill)
        }
        // Self-care or chore (TODO 15g): « Corvée », « Soin de
        // soi », « Ne pas le dire »; faint « Corvée ou soin de soi » while unsaid. A task
        // done once says it for itself; one that comes back, for today's turn. On a phone,
        // while unsaid, no pill: it wrapped the row (a row added, 16 December 2026); the
        // length's menu offers « Corvée » and « Soin de soi » there instead.
        MeaningPill {
            id: meaningPill
            theme: panel.theme
            sioul: panel.sioul
            wordsWidth: panel.width - 3 * panel.pad - 40

            name: "taskMeaning"
            meaning: panel.meaningNow()
            visible: !panel.theme.compact || panel.meaningNow() !== ""
            enabled: panel.canEdit && panel.keeps("meaning")
            onSaid: word => panel.setMeaning(word)
        }
        // Its categories (TODO 15e), each a pill, typed or chosen as for contacts and mail;
        // a pill tapped changes that one; faint « Category » while it has none: the
        // pills and the one picker every card shares (CategoryPills.qml, card-unity step 6).
        CategoryPills {
            id: categoryPills

            sioul: panel.sioul
            theme: panel.theme
            name: "taskCategory"
            prefix: "task"
            said: panel.edit ? (panel.edit.categories || []) : []
            inUse: panel.categories
            canEdit: panel.canEdit && panel.keeps("categories")
            wordsWidth: panel.width - 3 * panel.pad - 40
            pickerWidth: Math.min(320, panel.width - 2 * panel.pad)
            onCategoryChosen: (name, at) => panel.setCategory(name, at)
        }

        // Its time's pills: their own row on a computer, the first row's flow on a phone.
        timeParts: [
            // Its length, planned: lengths and nothing else (the time spent is the title's grey label).
            Pill {
                id: lengthPill

                // On a phone, in the first row's flow: one flow of pills, no row of its own (card-unity step 6).
                parent: pills.timePlace
                theme: panel.theme
                wordsWidth: panel.width - 3 * panel.pad - 40

                objectName: "taskLength"
                iconName: "chronometer"
                enabled: panel.canEdit && panel.keeps("estimate")
                word: panel.lengthWords()
                faint: !(panel.edit && panel.edit.estimate > 0)
                Accessible.name: panel.sioul.textWith("task-pill-length", "length", lengthPill.word)
                chosen: lengthMenu.item !== null && lengthMenu.item.visible
                onClicked: lengthMenu.now().popup(lengthPill, 0, lengthPill.height)
            },
            // How it comes back, else its date asked, else the day it can start;
            // its editor holds the three, and « Not negotiable » (a date gives it its sense).
            Pill {
                id: whenPill

                // On a phone, in the first row's flow: one flow of pills, no row of its own (card-unity step 6).
                parent: pills.timePlace
                theme: panel.theme
                wordsWidth: panel.width - 3 * panel.pad - 40

                objectName: "taskWhen"
                iconName: (whenPill.e && (whenPill.e.repeat || "") !== "") ? "view-refresh" : "view-calendar-day"
                readonly property var e: panel.edit
                enabled: panel.canEdit
                word: !whenPill.e ? "" : panel.template && (whenPill.e.start || "") === "" ? panel.sioul.text("repeat-when-wanted") : (whenPill.e.repeat || "") !== "" ? panel.repeatWords(whenPill.e) : (whenPill.e.due || "") !== "" ? panel.sioul.textWith("task-pill-due", "date", panel.dayWords(whenPill.e.due)) : (whenPill.e.start || "") !== "" ? panel.dayWords(whenPill.e.start) : panel.sioul.text("task-pill-when-empty")
                // A small bell when it has reminders of its own, or another program's alarm.
                endIcon: whenPill.e && (whenPill.e.due || "") !== "" && ((whenPill.e.also_remind || []).length > 0 || (panel.detail && (panel.detail.alarms || []).length > 0)) ? "notification-active" : ""
                faint: !whenPill.e || (!panel.template && (whenPill.e.repeat || "") === "" && (whenPill.e.due || "") === "" && (whenPill.e.start || "") === "")
                // A date the plan cannot keep at its pace: the pill in warm, the sentence in
                // its editor, where the date is changed (no notice row on a card, 16 December 2026).
                readonly property string tight: panel.card && panel.card.tight ? panel.card.tight : ""
                tint: whenPill.tight !== "" ? panel.theme.warm : "transparent"
                Accessible.name: panel.sioul.textWith("task-pill-when", "when", whenPill.word)
                // Why today gives it no time (`plan::WhyNot`): in the same editor, never a row of the card's.
                readonly property string noTime: panel.card && panel.card.no_time ? panel.card.no_time : ""
                Accessible.description: whenPill.tight !== "" ? whenPill.tight : whenPill.noTime
                chosen: whenEditor.item !== null && whenEditor.item.visible
                onClicked: whenEditor.now().ask(whenPill)
            },
            // « + »: a detail added (« + Detail » on a new task).
            Pill {
                id: addPill

                // On a phone, in the first row's flow: one flow of pills, no row of its own (card-unity step 6).
                parent: pills.timePlace
                theme: panel.theme
                wordsWidth: panel.width - 3 * panel.pad - 40

                objectName: "taskAddDetail"
                plain: true
                enabled: panel.canEdit
                word: panel.form ? "+ " + panel.sioul.text("task-detail-more") : "+"
                Accessible.name: panel.sioul.text("task-pill-add")
                chosen: moreMenu.item !== null && moreMenu.item.visible
                onClicked: moreMenu.now().popup(addPill, 0, addPill.height)
            }
        ]
    }

    // Its place's address and « Itinéraire », under its pills: the card's address, your
    // place's, or its words.
    RowLayout {
        objectName: "taskPlaceLine"
        visible: panel.detail !== null && !!panel.detail.place_shown && (panel.detail.place_shown.address || "") !== ""
        Layout.fillWidth: true
        spacing: 6

        Label {
            objectName: "taskPlaceAddress"
            Layout.fillWidth: true
            // The room left: its words wrap, never widening the card (a phone's 412 points).
            Layout.preferredWidth: 0
            text: panel.detail !== null && panel.detail.place_shown ? panel.detail.place_shown.address || "" : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: panel.theme.muted
        }
        Button {
            objectName: "taskDirections"
            icon.name: "go-next"
            icon.color: panel.theme.text
            text: panel.sioul.text("map-directions")
            onClicked: panel.directions()
        }
    }

    // The appointment it prepares, with when to leave (composed tasks §7.2): opened by
    // a tap (docs/tasks.md, "An appointment and its steps").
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
        RemoveButton {
            objectName: "taskDetach"
            visible: panel.canEdit && !panel.form
            what: panel.sioul.text("pair-detach")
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
        onClicked: panel.tieBefore(panel.detail.appointment.key, panel.detail.appointment.turn.next.rid)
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

    // Pinned to a time: a pin, and its block's day and time in words. A click opens the
    // block in the agenda; its menu (right click, a long press, or ⋯) moves it or leaves it
    // to the plan (docs/tasks.md, "Pinned to a time"). Quiet: the accent only.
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
        Link {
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
            width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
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
        // A new task not made (its list gone, a disk full): back to its line, its fields
        // kept, to choose another list (review F4).
        Button {
            objectName: "taskMakeAgain"
            visible: panelRetry.visible && panel.save.failed === "make"
            flat: true
            text: panel.sioul.text("task-make-again")
            onClicked: panel.makeAgain()
        }
        // Left: the change set aside, the task as its file says; a new task never
        // made, its card closed (review m2).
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

    // A call: what to say first, the references, its confirmation once done (CallTaskCard.qml).
    Loader {
        objectName: "taskCall"
        active: panel.detail !== null && !!panel.detail.call && !panel.making
        visible: active
        Layout.fillWidth: true
        sourceComponent: Component {
            CallTaskCard {
                sioul: panel.sioul
                theme: panel.theme
                window: panel.window
                uid: panel.uid
                about: panel.detail && panel.detail.call ? panel.detail.call : ({ say_first: "", references: [] })
                called: panel.doneToday || (panel.card !== null && panel.card.status === "completed")
            }
        }
    }
    // Its description first, its checklist ticked here (docs/tasks.md, "Checklists"),
    // written in place (CardNotes.qml, from the branch card-edit-toggle).
    CardNotes {
        id: notesBlock

        objectName: "taskNotes"
        visible: panel.detail !== null && notesBlock.shown
        Layout.fillWidth: true
        // As wide as the card: the notes inside keep their own readable measure.
        Layout.maximumWidth: panel.bodyItem.width
        sioul: panel.sioul
        theme: panel.theme
        window: panel.window
        markdown: panel.detail ? panel.detail.edit.notes : ""
        editing: panel.editing
        writable: panel.canEdit
        // Its checklist ticked here, when the task can be changed.
        tickable: panel.canEdit && !panel.fresh
        // An item made a step of this task, or a task of its own.
        converts: panel.canEdit && !panel.fresh
        // Never a step of a step where its list keeps one level (Google Tasks: "steps" among what it loses).
        steps: panel.canEdit && !panel.fresh && panel.keeps("steps")
        onCheck: (line, state) => panel.tick(line, state)
        onConvert: (line, to) => error.text = panel.sioul.convertItem("task", panel.uid, line, to)
        onSaveAsked: text => panel.saveNotes(text)
        onEditAsked: panel.editing = true
        onDoneAsked: panel.editing = false
    }
    // A checklist and no open step: ▶ goes through its open items one at a time, as a
    // sequence's steps (chores-routines R7, `routines::played`); with steps, their own ▶ plays all.
    BareButton {
        objectName: "taskChecklistPlay"
        visible: !panel.form && panel.detail !== null && panel.detail.play !== null && panel.detail.play !== undefined && panel.openSteps().length === 0
        icon.name: "media-playback-start"
        icon.color: panel.theme.text
        text: panel.sioul.text("task-step-by-step")
        onClicked: panel.window.playRoutine(panel.detail.play)
    }

    // What it says of itself in words: a date it has from its appointment (its own date
    // asked is its pill's), what it waits for and frees, where you stopped, when it was
    // done, its steps' total, its time budget, and a date it cannot keep.
    Repeater {
        readonly property string tiedDate: panel.card && panel.edit && (panel.edit.due || "") === "" && !(panel.detail.appointment && panel.detail.appointment.turn && panel.detail.appointment.turn.line === panel.card.due) ? panel.card.due || "" : ""

        model: panel.card ? [tiedDate, panel.detail.budget || "", panel.card.waits, panel.card.unblocks, panel.card.stopped, panel.card.done_on, panel.detail.steps_total].filter(t => t !== "" && t !== undefined && t !== null) : []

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
    // « Prévoir… »: one run of this routine, or the one planned changed (PlanRun.qml).
    BareButton {
        objectName: "taskPlanRun"
        visible: !panel.form && panel.canEdit && panel.detail !== null && panel.detail.plannable === true
        enabled: !panel.busy
        implicitHeight: panel.theme.touch ? 48 : implicitContentHeight + topPadding + bottomPadding
        text: panel.sioul.text("run-plan")
        onClicked: planRun.now().show(panel.uid, panel.edit.title, panel.detail.run || null)
    }
    // How long things like it take you, against the first guess: on request only.
    BareButton {
        id: ratioAsk

        property bool shown: false

        objectName: "taskRatioAsk"
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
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

    // The task it is a step of: opened by a tap; a task of its own again (×).
    RowLayout {
        visible: panel.detail !== null && (panel.detail.parent_title || "") !== ""
        Layout.fillWidth: true
        spacing: 6

        Link {
            objectName: "taskStepOfLink"
            Layout.fillWidth: true
            theme: panel.theme
            text: panel.detail && panel.detail.parent_title ? panel.sioul.textWith("task-step-of", "title", panel.detail.parent_title) : ""
            wrapMode: Text.NoWrap
            elide: Text.ElideRight
            onActivated: panel.goTo(panel.detail.edit.parent)
        }
        RemoveButton {
            objectName: "taskMakeOwn"
            visible: panel.canEdit && (panel.making || !panel.form)
            what: panel.sioul.text("task-make-own")
            onClicked: {
                if (panel.making)
                    panel.holdStepOf("", "")
                else
                    panel.makeStepOf("")
            }
        }
    }
    // The meal it is tied « Avant » (a cooking; docs/tasks.md, « A cooking and its meal »): its
    // words, a press choosing another of today's or tomorrow's meals, each day's for a routine, or
    // « Retirer »; chosen in « + Detail », the same choice before any tie. Written off the window's
    // thread (`setTaskMeal`); the card reads the task again once it is written.
    RowLayout {
        visible: panel.detail !== null && !!panel.detail.meal && panel.shows("meal")
        Layout.fillWidth: true
        spacing: 6

        Link {
            id: mealLink

            objectName: "taskMealLink"
            Layout.fillWidth: true
            theme: panel.theme
            text: !panel.detail || !panel.detail.meal ? "" : (panel.detail.meal.said || "") !== "" ? panel.sioul.textWith("meal-tie-line", "meal", panel.detail.meal.said) : panel.sioul.text("task-detail-meal") + "…"
            wrapMode: Text.NoWrap
            elide: Text.ElideRight
            onActivated: mealMenu.popup(mealLink, 0, mealLink.height)
        }
        SioulMenu {
            id: mealMenu

            objectName: "taskMealMenu"

            Repeater {
                model: panel.detail && panel.detail.meal ? panel.detail.meal.choices || [] : []

                delegate: MenuItem {
                    required property var modelData

                    objectName: "taskMealChoice"
                    checkable: true
                    checked: !!panel.detail && !!panel.detail.meal && panel.detail.meal.key === modelData.key && (panel.detail.meal.on || null) === (modelData.on || null)
                    text: panel.theme.plain(modelData.label)
                    onTriggered: panel.sioul.setTaskMeal(panel.uid, modelData.key, modelData.on || "")
                }
            }
            MenuItem {
                objectName: "taskMealRemove"
                visible: !!panel.detail && !!panel.detail.meal && (panel.detail.meal.key || "") !== ""
                height: visible ? implicitHeight : 0
                text: panel.sioul.text("meal-tie-remove")
                onTriggered: {
                    panel.sioul.setTaskMeal(panel.uid, "", "")
                    panel.added = Object.assign({}, panel.added, { meal: false })
                }
            }
        }
    }
    // A step of another task, found by its title (« + Detail » ▸ A step of another task).
    Loader {
        id: stepOfLoader

        active: panel.sectionsOn && panel.added.stepOf === true && !panel.has("stepOf") && (panel.making || !panel.form)
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            TextField {
                id: stepOf

                // The tasks found by their title, offered below.
                property var matches: []

                function search() {
                    stepOf.matches = stepOf.text.trim() === "" ? [] : JSON.parse(panel.sioul.searchTasks(stepOf.text, panel.uid) || "[]")
                }

                objectName: "taskStepOf"
                placeholderText: panel.sioul.text("task-step-of-field")
                onTextEdited: {
                    stepOf.search()
                    if (stepOf.matches.length > 0)
                        stepOfFound.open()
                }

                // A new reading in place (`ties_read`, said with each plan, the first one too):
                // what was looked for before it found nothing on the window's thread
                // (`work::loaded` reads nothing there), so it is looked for again; no list
                // opened that was not. Each field listens in its own component: the panel
                // never reaches an id inside a Loader.
                Connections {
                    target: panel.sioul
                    ignoreUnknownSignals: true

                    function onTiesRead() {
                        stepOf.search()
                    }
                }
                // This Escape is the field's, before the card's or the page's beside it.
                Keys.onShortcutOverride: event => {
                    if (event.key === Qt.Key_Escape && stepOf.text !== "")
                        event.accepted = true
                }
                Keys.onEscapePressed: {
                    stepOf.clear()
                    stepOfFound.close()
                }

                Popup {
                    id: stepOfFound

                    y: stepOf.height
                    width: stepOf.width
                    padding: 4

                    background: PopupGround {
                        theme: panel.theme
                    }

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
                                if (panel.making)
                                    panel.holdStepOf(bigger.modelData.uid, bigger.modelData.title)
                                else
                                    panel.makeStepOf(bigger.modelData.uid)
                                stepOf.clear()
                                stepOfFound.close()
                            }
                        }
                    }
                }
            }
        }
    }

    // Its steps, in their order, and one more in a line; played one at a time
    // (docs/tasks.md, "Step by step"): nothing written, no timer but the one
    // pressed on a step's row.
    Loader {
        id: stepsLoader

        objectName: "taskStepsDetail"
        // On a new task too, chosen in « + Detail »: its line waits for the task to be made.
        active: panel.sectionsOn && panel.shows("steps")
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                function focusLine() {
                    steps.focusLine()
                }

                // A step typed and left without Enter is made too.
                function giveLine() {
                    if (steps.visible && steps.enabled)
                        steps.give()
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

                spacing: 6

                DetailHead {
                    theme: panel.theme
                    text: panel.sioul.text("task-steps")
                }
                // Spread by the waits between its steps: its minutes of hands, and the time in all.
                Label {
                    objectName: "taskSpread"
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: panel.detail ? panel.theme.plain(panel.detail.spread_said || "") : ""
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: panel.theme.muted
                }
                // When to start it, when a step would fall badly started now. Start is never refused.
                Label {
                    objectName: "taskStartSaid"
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: panel.detail ? panel.theme.plain(panel.detail.start_said || "") : ""
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: panel.theme.muted
                }
                Button {
                    objectName: "taskStepByStep"
                    visible: panel.openSteps().length > 0
                    flat: true
                    icon.name: "media-playback-start"
                    icon.color: panel.theme.text
                    text: panel.sioul.text("task-step-by-step")
                    // Its open steps, then its checklist's open items (`DetailView::play`).
                    onClicked: panel.window.playRoutine(panel.detail && panel.detail.play ? panel.detail.play : panel.stepByStep())
                }
                Repeater {
                    id: stepRows

                    model: panel.detail ? panel.detail.steps : []

                    delegate: Item {
                        id: stepHolder

                        required property var modelData
                        required property int index

                        // Its own timer running, as Sioul keeps it; null for none, or another's.
                        readonly property var timer: panel.timer !== null && panel.timer.task === stepHolder.modelData.uid ? panel.timer : null
                        readonly property bool timed: stepHolder.timer !== null
                        // Its minutes of this turn, those of its timer running now with them.
                        readonly property int minutes: (panel.detail && panel.detail.step_minutes ? panel.detail.step_minutes[stepHolder.index] || 0 : 0) + panel.minutesOf(stepHolder.timer)
                        readonly property real rowHeight: Math.max(stepRow.implicitHeight, stepTimer.visible ? stepTimer.implicitHeight : 0)

                        objectName: "taskStep"
                        Layout.fillWidth: true
                        implicitHeight: stepHolder.rowHeight + (stepWait.visible ? stepWait.implicitHeight + 2 : 0)

                        Timer {
                            interval: 30000
                            repeat: true
                            running: stepHolder.timer !== null && !stepHolder.timer.paused_at
                            triggeredOnStart: true
                            onTriggered: panel.timerNow = Date.now() / 1000
                        }

                        // The wait its end starts, or until when at most it can be done (taskview.rs `step_waits`).
                        Label {
                            id: stepWait

                            objectName: "taskStepWait"
                            y: stepHolder.rowHeight
                            x: 32
                            width: parent.width - 32
                            visible: text !== ""
                            text: panel.detail && panel.detail.step_waits ? panel.theme.plain(panel.detail.step_waits[stepHolder.index] || "") : ""
                            wrapMode: Text.Wrap
                            font.pixelSize: 12
                            color: panel.theme.muted
                        }
                        TaskRow {
                            id: stepRow

                            y: (stepHolder.rowHeight - stepRow.implicitHeight) / 2
                            width: parent.width - (stepTime.visible ? stepTime.implicitWidth + 6 : 0) - (stepTimer.visible ? stepTimer.width + 2 : 0)
                            task: stepHolder.modelData
                            theme: panel.theme
                            sioul: panel.sioul
                            compact: true
                            opacity: panel.dragStep === stepHolder.modelData.uid ? 0.4 : 1
                            onOpen: uid => panel.goTo(uid)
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
                        // Its minutes of this turn, quietly; none, nothing.
                        Label {
                            id: stepTime

                            objectName: "taskStepTime"
                            anchors.right: stepTimer.visible ? stepTimer.left : parent.right
                            anchors.rightMargin: panel.theme.cardBarInset
                            height: stepHolder.rowHeight
                            verticalAlignment: Text.AlignVCenter
                            visible: stepHolder.minutes > 0 || stepHolder.timed
                            text: panel.theme.plain(stepHolder.minutes > 0 ? panel.minutesText(stepHolder.minutes) : "0 min")
                            font.pixelSize: 12
                            font.features: { "tnum": 1 }
                            color: stepHolder.timed ? panel.theme.accent : panel.theme.muted
                        }
                        // Its timer: the card's Start and Stop, counting up, on this step. One with steps of
                        // its own is timed by them, as its card's.
                        ToolButton {
                            id: stepTimer

                            readonly property string does: stepHolder.timer !== null ? panel.sioul.textWith(stepHolder.timer.paused_at ? "task-timer-paused-stop" : "task-timer-running-stop", "time", stepTime.text) : panel.sioul.text("task-time-step")

                            objectName: "taskStepTimer"
                            anchors.right: parent.right
                            width: stepTimer.implicitWidth
                            height: stepTimer.implicitHeight
                            y: (stepHolder.rowHeight - stepTimer.height) / 2
                            implicitWidth: panel.theme.touch ? 48 : 32
                            implicitHeight: panel.theme.touch ? 48 : 32
                            visible: panel.canEdit && !stepRow.done && !stepHolder.modelData.has_steps && !stepHolder.modelData.read_only
                            focusPolicy: Qt.StrongFocus
                            display: AbstractButton.IconOnly
                            icon.name: stepHolder.timed ? "media-playback-stop" : "chronometer-start"
                            icon.color: stepHolder.timed ? panel.theme.accent : panel.theme.muted
                            Accessible.name: stepTimer.does
                            Accessible.description: stepHolder.modelData.title
                            ToolTip.visible: stepTimer.hovered
                            ToolTip.text: panel.theme.plain(stepTimer.does)
                            ToolTip.delay: 400
                            onClicked: {
                                if (stepHolder.timed)
                                    panel.sioul.focusStop(false, "", "")
                                else
                                    panel.focusRequested(stepHolder.modelData.uid, 0)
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
                        // With a mouse; on a touch screen a drag scrolls, and the step's
                        // menu (a long press) moves it.
                        DragHandler {
                            id: stepDrag

                            target: null
                            enabled: panel.canMoveSteps && !stepHolder.modelData.read_only
                            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                            xAxis.enabled: false
                            onActiveChanged: {
                                if (stepDrag.active) {
                                    panel.dragStep = stepHolder.modelData.uid
                                    panel.dropBefore = stepsLoader.item.stepAt(stepDrag.centroid.scenePosition.y)
                                } else {
                                    panel.dropStep()
                                }
                            }
                            onCentroidChanged: {
                                if (stepDrag.active)
                                    panel.dropBefore = stepsLoader.item.stepAt(stepDrag.centroid.scenePosition.y)
                            }
                        }
                    }
                }
                // A step needs its task: made once its line is given.
                CaptureField {
                    id: steps

                    Layout.fillWidth: true
                    visible: panel.canEdit
                    enabled: panel.keeps("steps") && panel.uid !== ""
                    opacity: panel.keeps("steps") ? 1 : 0.45
                    sioul: panel.sioul
                    theme: panel.theme
                    parentUid: panel.uid
                    placeholder: panel.keeps("steps") ? panel.sioul.text("task-add-step") : panel.sioul.text("google-tasks-greyed")
                }
            }
        }
    }

    // « Attend » and « Libère » (creation design §3): what it waits for and what waits
    // for it, each removable; one field that finds a task or makes one, the way chosen
    // before it; "Then wait" for the next wait's gap.
    Loader {
        id: waitsLoader

        objectName: "taskWaitsDetail"
        active: panel.sectionsOn && (panel.shows("waits") || panel.shows("frees"))
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                spacing: 6

                DetailHead {
                    theme: panel.theme
                    objectName: "taskWaitsHead"
                    visible: !!panel.detail && panel.detail.waits_for.length > 0
                    text: panel.sioul.text("task-waits-title")
                }
                Repeater {
                    model: panel.detail ? panel.detail.waits_for : []

                    delegate: ColumnLayout {
                        id: wait

                        required property var modelData
                        // Given up for good (TODO 15m): it holds this task, which says so and
                        // offers its two ways out instead of ×.
                        readonly property bool givenUp: (panel.detail.given_up || []).indexOf(wait.modelData[0]) >= 0

                        Layout.fillWidth: true
                        spacing: 2

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6

                            Link {
                                Layout.fillWidth: true
                                theme: panel.theme
                                // Its gap beside it: "Send the letter · two weeks after it"; given up: "Wash · given up".
                                text: [wait.modelData[1], wait.modelData[2], wait.givenUp ? panel.sioul.text("task-waits-given-up") : ""].filter(t => t !== "").join(" · ")
                                wrapMode: Text.NoWrap
                                elide: Text.ElideRight
                                onActivated: panel.goTo(wait.modelData[0])
                            }
                            RemoveButton {
                                objectName: "taskWaitsRemove"
                                // Its line only in lists read only: nothing to take away (review 7 S6).
                                visible: panel.canEdit && !wait.givenUp && (panel.detail.fixed || []).indexOf(wait.modelData[0]) < 0
                                what: panel.sioul.text("task-waits-remove")
                                onClicked: {
                                    if (panel.fresh || panel.making)
                                        panel.waitFor(wait.modelData[0], wait.modelData[1], false, 0, 0, 0, "tell")
                                    else
                                        panel.sioul.setWaits(panel.uid, wait.modelData[0], false, 0, 0, 0, "tell")
                                }
                            }
                        }
                        // « Abandonner aussi » gives this one up too, with Undo; « N'en a plus
                        // besoin » takes the wait away, as × does.
                        Flow {
                            objectName: "taskWaitGivenUp"
                            visible: wait.givenUp && panel.canEdit && !panel.fresh && !panel.making
                            Layout.fillWidth: true
                            spacing: 6

                            Button {
                                objectName: "taskWaitGiveUpToo"
                                flat: true
                                text: panel.sioul.text("task-waits-give-up-too")
                                onClicked: panel.giveUp()
                            }
                            Button {
                                objectName: "taskWaitNoLongerNeeded"
                                flat: true
                                text: panel.sioul.text("task-waits-no-longer-needed")
                                onClicked: panel.sioul.setWaits(panel.uid, wait.modelData[0], false, 0, 0, 0, "tell")
                            }
                        }
                    }
                }
                // What waits for it (« Libère »): a link each, opened here, and ×.
                DetailHead {
                    theme: panel.theme
                    objectName: "taskFreesHead"
                    visible: !!panel.detail && (panel.detail.frees || []).length > 0
                    text: panel.sioul.text("task-frees-title")
                }
                Repeater {
                    model: panel.detail ? panel.detail.frees || [] : []

                    delegate: RowLayout {
                        id: freed

                        required property var modelData

                        objectName: "taskFreesRow"
                        Layout.fillWidth: true
                        spacing: 6

                        Link {
                            objectName: "taskFreesLink"
                            Layout.fillWidth: true
                            theme: panel.theme
                            text: freed.modelData[1]
                            wrapMode: Text.NoWrap
                            elide: Text.ElideRight
                            onActivated: panel.goTo(freed.modelData[0])
                        }
                        RemoveButton {
                            objectName: "taskFreesRemove"
                            visible: panel.canEdit && (panel.detail.fixed || []).indexOf(freed.modelData[0]) < 0
                            what: panel.sioul.text("task-frees-remove")
                            onClicked: {
                                if (panel.fresh || panel.making)
                                    panel.freeOf(freed.modelData[0], freed.modelData[1], false)
                                else
                                    error.text = panel.sioul.setFrees(panel.uid, freed.modelData[0], false, 0, 0, 0, "tell")
                            }
                        }
                    }
                }
                // On one line while the field keeps 180 points; else « Puis attendre » goes under it.
                GridLayout {
                    id: waitLine

                    readonly property bool oneLine: !thenWait.offered || waitLine.width >= waitWay.implicitWidth + thenWait.implicitWidth + 180 + 2 * waitLine.columnSpacing

                    visible: panel.canEdit
                    Layout.fillWidth: true
                    columns: waitLine.oneLine ? 3 : 2
                    columnSpacing: 6
                    rowSpacing: 6

                    // The way: « Attend » or « Libère ».
                    PlainComboBox {
                        id: waitWay

                        objectName: "taskWaitWay"
                        // As wide as its longer word, never the usual 140 pt: the field beside it
                        // keeps the room on a phone (review 7 N2).
                        implicitContentWidthPolicy: ComboBox.WidestText
                        Layout.preferredWidth: implicitContentWidth + leftPadding + rightPadding
                        enabled: panel.keeps("waits")
                        model: [panel.sioul.text("task-waits-title"), panel.sioul.text("task-frees-title")]
                        currentIndex: panel.freeing ? 1 : 0
                        Accessible.name: panel.sioul.text("task-waits-way")
                        onActivated: index => {
                            panel.freeing = index === 1
                            // A task not made yet holds no gap for what it frees: the one chosen
                            // goes with its button, never kept unseen for a later wait (review 7 N6).
                            if (panel.freeing && (panel.fresh || panel.making))
                                panel.forgetNextWait()
                        }
                    }
                TextField {
                    id: waitsFor

                    // What was found, offered below: tasks by their title (never one already
                    // under « Attend » or « Libère », nor this one), under « Libère » the
                    // appointments too, then « Créer la tâche « … » ».
                    property var matches: []
                    property var tasksFound: []
                    property var eventsFound: []
                    // The last search came from the person's keys, not from a new reading.
                    property bool typed: false

                    // The tasks already listed under either heading: never offered again,
                    // so that one card never makes a loop of two (review 7, S8).
                    function listed() {
                        if (!panel.detail)
                            return []
                        return (panel.detail.waits_for || []).map(w => w[0]).concat((panel.detail.frees || []).map(f => f[0]))
                    }
                    // `show`: the list opens with what was found (the person's keys); else
                    // only an open list follows.
                    function gather(show) {
                        const words = waitsFor.text.trim()
                        waitsFor.matches = words === "" ? [] : waitsFor.tasksFound.concat(panel.freeing ? waitsFor.eventsFound : []).concat([{ uid: "", title: words, create: true }])
                        if (waitsFor.matches.length === 0)
                            foundPopup.close()
                        else if (show)
                            foundPopup.open()
                    }
                    // The tasks found by their title, and the appointments asked for again under
                    // « Libère »; `typed`: the person's keys, which open the list.
                    function search(typed) {
                        const words = waitsFor.text.trim()
                        const listed = waitsFor.listed()
                        // Itself and those listed left out before the search counts its twelve (review 8 N6).
                        waitsFor.tasksFound = words === "" ? [] : JSON.parse(panel.sioul.searchTasks(waitsFor.text, [panel.uid].concat(listed).join("\n")) || "[]").filter(t => listed.indexOf(t.uid) < 0)
                        if (typed)
                            waitsFor.eventsFound = []
                        // The appointments, looked for off the window's thread (`appointmentsFound`), once
                        // the typing pauses: one search, never one per key (review 8 R8-7).
                        if (panel.freeing && words !== "")
                            appointmentsAsked.restart()
                        else
                            appointmentsAsked.stop()
                        waitsFor.typed = typed
                        waitsFor.gather(typed)
                    }

                    objectName: "taskWaitsField"
                    enabled: panel.keeps("waits")
                    opacity: panel.keeps("waits") ? 1 : 0.45
                    Layout.fillWidth: true
                    placeholderText: !panel.keeps("waits") ? panel.sioul.text("google-tasks-greyed") : panel.freeing ? panel.sioul.text("task-frees-add") : panel.sioul.text("task-waits-add")
                    onTextEdited: waitsFor.search(true)

                    Timer {
                        id: appointmentsAsked

                        interval: 200
                        onTriggered: {
                            const words = waitsFor.text.trim()
                            if (panel.freeing && words !== "")
                                panel.sioul.askAppointments(words, panel.uid === "" ? "" : "sioul:task/" + encodeURIComponent(panel.uid))
                        }
                    }

                    Connections {
                        target: panel.sioul
                        ignoreUnknownSignals: true

                        function onAppointmentsFound(query, json) {
                            if (!panel.freeing || query !== waitsFor.text.trim())
                                return
                            waitsFor.eventsFound = JSON.parse(json || "[]").map(e => Object.assign({}, e, { event: true }))
                            waitsFor.gather(waitsFor.typed)
                        }
                        // A new reading in place (`ties_read`): the tasks and the appointments
                        // looked for again, as `stepOf`; no list opened that was not.
                        function onTiesRead() {
                            if (waitsFor.text.trim() !== "")
                                waitsFor.search(false)
                        }
                    }
                    Keys.onReturnPressed: {
                        const first = waitsFor.matches[0]
                        if (first)
                            waitsFor.take(first)
                    }
                    Keys.onEnterPressed: {
                        const first = waitsFor.matches[0]
                        if (first)
                            waitsFor.take(first)
                    }

                    // A line of what was found taken: tied, or made then tied.
                    function take(line) {
                        if (line.create)
                            panel.makeAndTie(line.title)
                        else if (line.event)
                            panel.tieAppointment(line)
                        else
                            panel.tieFound(line.uid, line.title)
                        waitsFor.clear()
                        waitsFor.matches = []
                        foundPopup.close()
                    }
                    // This Escape is the field's, before the card's or the page's beside it.
                    Keys.onShortcutOverride: event => {
                        if (event.key === Qt.Key_Escape && waitsFor.text !== "")
                            event.accepted = true
                    }
                    Keys.onEscapePressed: {
                        waitsFor.clear()
                        foundPopup.close()
                    }

                    Popup {
                        id: foundPopup

                        y: waitsFor.height
                        width: waitsFor.width
                        padding: 4

                        background: PopupGround {
                            theme: panel.theme
                        }

                        ListView {
                            id: found

                            implicitHeight: Math.min(contentHeight, 240)
                            width: parent.width
                            clip: true
                            model: waitsFor.matches

                            delegate: ItemDelegate {
                                id: option

                                required property var modelData

                                objectName: option.modelData.create ? "taskWaitsCreate" : option.modelData.event ? "taskWaitsAppointment" : "taskWaitsFound"
                                width: found.width
                                // An appointment by its time and its agenda; "&" doubled: a button reads
                                // one as a key to underline.
                                text: (option.modelData.create ? panel.sioul.textWith("task-waits-create", "title", panel.theme.plain(option.modelData.title)) : option.modelData.event ? panel.theme.plain([option.modelData.title || "", option.modelData.when || "", option.modelData.detail || ""].filter(t => t !== "").join("  ·  ")) : panel.theme.plain(option.modelData.title)).replace(/&/g, "&&")
                                icon.name: option.modelData.event ? "view-calendar-day" : ""
                                Accessible.description: option.modelData.turn || ""
                                onClicked: waitsFor.take(option.modelData)
                            }
                        }
                    }
                }
                // The next wait added (« Puis attendre », TODO 15at.1, docs/tasks.md,
                // "A wait's longest time and its end"): one button on its line, saying what it will be, and its popup:
                // « Au moins » (minutes to calendar months: "the answer comes within two
                // weeks", "two months' silence is a refusal"), « Au plus » (0: unsaid, the
                // wait can stretch), « À la fin » (tell, ring, say nothing). No row added.
                Button {
                    id: thenWait

                    objectName: "taskThenWait"
                    // A gap is said from either end of a task made; not held for what a new one frees.
                    readonly property bool offered: panel.canEdit && !(panel.freeing && (panel.fresh || panel.making))
                    visible: thenWait.offered
                    Layout.columnSpan: waitLine.oneLine ? 1 : 2
                    enabled: panel.keeps("waits")
                    opacity: panel.keeps("waits") ? 1 : 0.45
                    flat: true
                    readonly property string said: panel.gapWords(panel.nextGap, panel.nextGapMonths, panel.nextMost, panel.nextEnd)
                    text: panel.theme.plain(panel.sioul.text("task-waits-gap") + (thenWait.said === "" ? "" : " · " + thenWait.said))
                    Accessible.name: text
                    onClicked: thenWaitPopup.open()

                    Popup {
                        id: thenWaitPopup

                        objectName: "taskThenWaitPopup"
                        y: thenWait.height
                        padding: 10

                        background: PopupGround {
                            theme: panel.theme
                        }

                        GridLayout {
                            columns: 3
                            columnSpacing: 6
                            rowSpacing: 6

                            Label {
                                text: panel.sioul.text("task-waits-least")
                                color: panel.theme.text
                            }
                            SpinBox {
                                objectName: "taskWaitLeast"
                                from: 0
                                to: 999
                                editable: true
                                value: panel.gapCount
                                Accessible.name: panel.sioul.text("task-waits-least")
                                onValueModified: panel.gapCount = value
                            }
                            PlainComboBox {
                                objectName: "taskWaitLeastUnit"
                                model: [panel.sioul.textCounted("task-waits-gap-minutes", panel.gapCount), panel.sioul.textCounted("task-waits-gap-hours", panel.gapCount), panel.sioul.textCounted("task-waits-gap-days", panel.gapCount), panel.sioul.textCounted("task-waits-gap-weeks", panel.gapCount), panel.sioul.textCounted("task-waits-gap-months", panel.gapCount)]
                                currentIndex: panel.gapUnit
                                Accessible.name: panel.sioul.text("task-waits-least")
                                onActivated: index => panel.gapUnit = index
                            }
                            Label {
                                text: panel.sioul.text("task-waits-most")
                                color: panel.theme.text
                            }
                            SpinBox {
                                objectName: "taskWaitMost"
                                from: 0
                                to: 999
                                editable: true
                                value: panel.mostCount
                                Accessible.name: panel.sioul.text("task-waits-most")
                                onValueModified: panel.mostCount = value
                            }
                            PlainComboBox {
                                objectName: "taskWaitMostUnit"
                                model: [panel.sioul.textCounted("task-waits-gap-minutes", panel.mostCount), panel.sioul.textCounted("task-waits-gap-hours", panel.mostCount), panel.sioul.textCounted("task-waits-gap-days", panel.mostCount), panel.sioul.textCounted("task-waits-gap-weeks", panel.mostCount)]
                                currentIndex: panel.mostUnit
                                Accessible.name: panel.sioul.text("task-waits-most")
                                onActivated: index => panel.mostUnit = index
                            }
                            Label {
                                text: panel.sioul.text("task-waits-end")
                                color: panel.theme.text
                            }
                            PlainComboBox {
                                objectName: "taskWaitEnd"
                                Layout.columnSpan: 2
                                Layout.fillWidth: true
                                model: [panel.sioul.text("task-waits-end-tell"), panel.sioul.text("task-waits-end-ring-choice"), panel.sioul.text("task-waits-end-quiet-choice")]
                                currentIndex: panel.endChoice
                                Accessible.name: panel.sioul.text("task-waits-end")
                                onActivated: index => panel.endChoice = index
                            }
                        }
                    }
                }
                }
            }
        }
    }
    // Its project.
    Loader {
        objectName: "taskProjectDetail"
        active: panel.sectionsOn && panel.shows("project")
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                spacing: 4

                DetailHead {
                    theme: panel.theme
                    text: panel.sioul.text("task-field-project")
                }
                PlainComboBox {
                    readonly property var choices: [{ id: "", title: "—" }].concat(panel.projects)

                    Layout.fillWidth: true
                    enabled: panel.canEdit && panel.keeps("project")
                    opacity: panel.keeps("project") ? 1 : 0.45
                    model: choices.map(c => panel.theme.plain(c.title))
                    currentIndex: panel.edit ? Math.max(0, choices.findIndex(c => c.id === ((panel.edit.projects || [])[0] || ""))) : 0
                    onActivated: index => panel.change("projects", choices[index].id === "" ? [] : [choices[index].id])
                }
            }
        }
    }
    // Whom it is assigned to (AssigneesRow.qml): each person copied as a message's people are.
    Loader {
        objectName: "taskAssignedDetail"
        active: panel.sectionsOn && panel.shows("assigned")
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                spacing: 4

                DetailHead {
                    theme: panel.theme
                    text: panel.sioul.text("task-detail-assigned")
                }
                AssigneesRow {
                    objectName: "taskAssigned"
                    Layout.fillWidth: true
                    sioul: panel.sioul
                    theme: panel.theme
                    people: panel.edit ? (panel.edit.assigned_to || []) : []
                    guests: panel.detail && panel.detail.appointment ? (panel.detail.appointment.guests || []) : []
                    editable: panel.canEdit && panel.keeps("assigned_to")
                    opacity: panel.keeps("assigned_to") ? 1 : 0.45
                    onChanged: people => panel.change("assigned_to", people)
                }
            }
        }
    }
    // Getting there and back, getting ready: kept free around it, never a pause.
    Loader {
        objectName: "taskMarginsDetail"
        active: panel.sectionsOn && panel.shows("margins")
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            GridLayout {
                columns: 2
                columnSpacing: 10
                rowSpacing: 6

                DetailHead {
                    theme: panel.theme
                    Layout.columnSpan: 2
                    text: panel.sioul.text("task-detail-margins")
                }
                Label {
                    text: panel.sioul.text("task-field-before")
                    color: panel.theme.muted
                    Layout.maximumWidth: 140
                    wrapMode: Text.Wrap
                    opacity: panel.keeps("margins") ? 1 : 0.45
                }
                PlainComboBox {
                    Layout.fillWidth: true
                    enabled: panel.canEdit && panel.keeps("margins")
                    opacity: panel.keeps("margins") ? 1 : 0.45
                    model: panel.marginMinutes.map(m => m === 0 ? panel.sioul.text("task-rating-unsaid") : panel.theme.plain(panel.minutesText(m)))
                    currentIndex: panel.edit && panel.edit.margins ? Math.max(0, panel.marginMinutes.indexOf(panel.edit.margins.before)) : 0
                    onActivated: index => panel.changeMargin("before", panel.marginMinutes[index])
                }
                Label {
                    text: panel.sioul.text("task-field-after")
                    color: panel.theme.muted
                    Layout.maximumWidth: 140
                    wrapMode: Text.Wrap
                    opacity: panel.keeps("margins") ? 1 : 0.45
                }
                PlainComboBox {
                    Layout.fillWidth: true
                    enabled: panel.canEdit && panel.keeps("margins")
                    opacity: panel.keeps("margins") ? 1 : 0.45
                    model: panel.marginMinutes.map(m => m === 0 ? panel.sioul.text("task-rating-unsaid") : panel.theme.plain(panel.minutesText(m)))
                    currentIndex: panel.edit && panel.edit.margins ? Math.max(0, panel.marginMinutes.indexOf(panel.edit.margins.after)) : 0
                    onActivated: index => panel.changeMargin("after", panel.marginMinutes[index])
                }
            }
        }
    }
    // What it costs and gives back, one detail: what it takes (light, usual, heavy, or
    // what gives back), and the five scales inside it (CostTiles.qml), each saved as given.
    Loader {
        id: costsLoader

        objectName: "taskCostsDetail"
        active: panel.sectionsOn && panel.shows("costs")
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                readonly property alias tiles: ratingsTop

                spacing: 6

                DetailHead {
                    theme: panel.theme
                    text: panel.sioul.text("task-detail-costs")
                }
                // Once a cost is said, what it takes follows the ratings, shown, not chosen.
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
                    currentIndex: panel.edit ? Math.max(0, choices.indexOf(panel.edit.energy || "")) : 0
                    Accessible.name: panel.sioul.text("task-field-energy")
                    onActivated: index => panel.change("energy", choices[index])
                }
                CostTiles {
                    id: ratingsTop

                    Layout.fillWidth: true
                    sioul: panel.sioul
                    theme: panel.theme
                    enabled: panel.canEdit && panel.keeps("costs")
                    opacity: panel.keeps("costs") ? 1 : 0.45
                    values: panel.edit && panel.edit.demands ? panel.edit.demands : ({})
                    proposed: panel.detail && panel.detail.proposed ? panel.detail.proposed.values : ({})
                    proposedFrom: panel.detail && panel.detail.proposed ? panel.detail.proposed.from : ""
                    onEdited: (name, value) => panel.changeRating(name, value)
                    onTaken: values => panel.changeRatings(values)
                }
            }
        }
    }
    // « Où et quand » (places §3, conditions §3): its place, through the editor an
    // event's place has too; only while it is open; in daylight; in dry weather.
    Loader {
        objectName: "taskOfficeDetail"
        active: panel.sectionsOn && panel.shows("where")
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                spacing: 6

                DetailHead {
                    theme: panel.theme
                    text: panel.sioul.text("task-detail-where")
                }
                Button {
                    id: placeButton

                    objectName: "taskPlaceField"
                    Layout.fillWidth: true
                    enabled: panel.canEdit
                    icon.name: "mark-location"
                    icon.color: panel.theme.text
                    text: panel.theme.plain(panel.detail !== null && panel.detail.place_shown ? panel.detail.place_shown.name : (panel.edit !== null && (panel.edit.location || "") !== "" ? panel.edit.location : panel.sioul.text("task-place-none")))
                    Accessible.name: panel.sioul.text("task-detail-where")
                    onClicked: placeEditor.now().ask(placeButton)
                }
                // The other shops where it may be done as well: the plan takes the one on the way
                // (docs/tasks.md, "Trips"); one pressed is taken off.
                Repeater {
                    model: panel.edit !== null ? (panel.edit.other_places || []) : []

                    delegate: Button {
                        id: otherPlace

                        required property var modelData
                        required property int index

                        objectName: "taskOtherPlace"
                        Layout.fillWidth: true
                        flat: true
                        enabled: panel.canEdit
                        icon.name: "edit-delete-remove"
                        icon.color: panel.theme.muted
                        text: panel.theme.plain(panel.sioul.textWith("task-place-or", "place", otherPlace.modelData.words || ""))
                        Accessible.name: panel.sioul.textWith("task-place-or-remove", "place", otherPlace.modelData.words || "")
                        onClicked: panel.change("other_places", panel.edit.other_places.filter((o, i) => i !== otherPlace.index))
                    }
                }
                Button {
                    id: anotherPlace

                    objectName: "taskAnotherPlace"
                    Layout.fillWidth: true
                    Layout.maximumWidth: implicitWidth
                    visible: panel.edit !== null && !!panel.edit.place && (((panel.edit.place.contact || "") !== "" && (panel.edit.other_places || []).length < 3) || ((panel.edit.place.mine || []).length > 0 && panel.edit.place.mine.length < 4 && panel.ownPlaceLeft(panel.edit.place.mine)))
                    flat: true
                    enabled: panel.canEdit
                    icon.name: "list-add"
                    icon.color: panel.theme.text
                    text: panel.sioul.text("task-place-another")
                    onClicked: anotherPlaceEditor.now().ask(anotherPlace)
                }
                // How one goes there, when not as usual (Tasks ⚙, « Getting around »).
                RowLayout {
                    visible: panel.edit !== null && ((panel.edit.location || "") !== "" || (panel.edit.way || "") !== "")
                    spacing: 8

                    Label {
                        text: panel.sioul.text("task-way")
                        color: panel.theme.muted
                    }
                    PlainComboBox {
                        id: wayChoice

                        readonly property var ways: ["", "walk", "bike", "car", "bus", "train", "other"]

                        objectName: "taskWay"
                        Layout.fillWidth: true
                        enabled: panel.canEdit
                        model: wayChoice.ways.map(w => panel.sioul.text(w === "" ? "task-way-usual" : "journey-way-" + w))
                        currentIndex: panel.edit !== null ? Math.max(0, wayChoice.ways.indexOf(panel.edit.way || "")) : 0
                        Accessible.name: panel.sioul.text("task-way")
                        onActivated: index => panel.change("way", wayChoice.ways[index])
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 12

                    WrapCheckBox {
                        objectName: "taskOpenOnly"
                        width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                        opacity: panel.keeps("office") ? 1 : 0.45
                        enabled: panel.canEdit && panel.keeps("office")
                        text: panel.sioul.text("task-office-hours")
                        checked: panel.edit !== null && panel.edit.office_hours === true
                        onToggled: panel.change("office_hours", checked)
                    }
                    CheckBox {
                        objectName: "taskDaylight"
                        enabled: panel.canEdit
                        text: panel.sioul.text("task-daylight")
                        checked: panel.edit !== null && panel.edit.daylight === true
                        onToggled: panel.change("daylight", checked)
                    }
                    CheckBox {
                        objectName: "taskDry"
                        enabled: panel.canEdit
                        text: panel.sioul.text("task-dry")
                        checked: panel.edit !== null && panel.edit.dry === true
                        onToggled: panel.change("dry", checked)
                    }
                }
                // « sec encore N h après »: windows, laundry that must dry (conditions §1.1).
                RowLayout {
                    visible: panel.edit !== null && panel.edit.dry === true
                    spacing: 8

                    Label {
                        text: panel.sioul.text("task-dry-after")
                        color: panel.theme.muted
                    }
                    SpinBox {
                        objectName: "taskDryAfter"
                        enabled: panel.canEdit
                        from: 0
                        to: 24
                        value: panel.edit !== null ? Math.round((panel.edit.dry_after || 0) / 60) : 0
                        // « 2 h », its space the language's own (review 20, R20-9.6).
                        textFromValue: (value, locale) => panel.sioul.textWith("task-dry-after-hours", "hours", String(value))
                        valueFromText: (text, locale) => parseInt(text) || 0
                        Accessible.name: panel.sioul.text("task-dry-after")
                        onValueModified: panel.change("dry_after", value * 60)
                    }
                }
                // What the plan says once of its place and its conditions (places §5, conditions §2).
                Label {
                    objectName: "taskPlaceSaid"
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: panel.detail !== null ? (panel.detail.place_said || "") : ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: panel.theme.muted
                }
                // Its office's own hours, when they are not offices' usual ones: one range
                // of days, one or two of hours (a lunch break). Kept short on the task:
                // "mo-fr 09:00-12:00, 14:00-17:00".
                ColumnLayout {
                    id: officeTimes

                    readonly property string stored: panel.edit !== null ? (panel.edit.office_times || "") : ""
                    readonly property var parts: /^([a-z]{2})(?:-([a-z]{2}))? (\d\d:\d\d)-(\d\d:\d\d)(?:, (\d\d:\d\d)-(\d\d:\d\d))?$/.exec(officeTimes.stored)
                    readonly property var days: ["mo", "tu", "we", "th", "fr", "sa", "su"]

                    // An hour half typed (« 9:3 », « 1 ») or that is none is never completed, nor left out with
                    // the other hours: said here and in the status line, as typed; emptied, the one kept shown again.
                    property string wrong: ""
                    // Another task shown, its own hours.
                    readonly property string whose: panel.uid
                    onWhoseChanged: officeTimes.giveUp()
                    onVisibleChanged: {
                        if (!officeTimes.visible)
                            officeTimes.giveUp()
                    }

                    function giveUp() {
                        officeTimes.wrong = ""
                        for (const field of [opens, closes, opensAgain, closesAgain])
                            field.kept.giveUp()
                    }

                    function reads(field) {
                        const hour = /^(\d{1,2})(?:h|[:h]([0-5]\d))$/.exec(field.text)
                        if (hour && (Number(hour[1]) < 24 || (Number(hour[1]) === 24 && !Number(hour[2] || 0))))
                            return true
                        officeTimes.wrong = /[0-9]/.test(field.text) ? panel.sioul.textWith("health-take-unreadable", "time", field.text) : panel.sioul.text("dose-time-wrong")
                        panel.sioul.status = officeTimes.wrong
                        if (/[0-9]/.test(field.text))
                            field.kept.refused = true
                        else
                            field.kept.giveUp()
                        return false
                    }

                    function save() {
                        // Its reason goes from the status line too, unless it is said again below.
                        if (officeTimes.wrong !== "" && panel.sioul.status === officeTimes.wrong)
                            panel.sioul.status = ""
                        officeTimes.wrong = ""
                        // Beside one that does not read, the others are written with the hour kept for it.
                        const kept = officeTimes.parts || []
                        const all = [opens, closes].concat(lunch.checked ? [opensAgain, closesAgain] : []).map((field, i) => officeTimes.reads(field) ? field.text : kept[i + 3] || "")
                        if (all.indexOf("") >= 0)
                            return
                        const from = officeTimes.days[fromDay.currentIndex]
                        const to = officeTimes.days[toDay.currentIndex]
                        let hours = all[0] + "-" + all[1]
                        if (lunch.checked)
                            hours += ", " + all[2] + "-" + all[3]
                        const times = (from === to ? from : from + "-" + to) + " " + hours
                        if (officeTimes.wrong === "" || times !== officeTimes.stored)
                            panel.change("office_times", times)
                    }

                    // Hours typed on the task, an older task's (places §3: no longer offered, still followed and shown).
                    visible: officeTimes.stored !== "" && panel.edit !== null && panel.edit.office_hours === true && !(panel.detail.office && panel.detail.office.from === "card")
                    enabled: panel.canEdit && panel.keeps("office")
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

                        FormField {
                            id: opens

                            implicitWidth: 64
                            given: [officeTimes.parts ? officeTimes.parts[3] : "09:00"]
                            validator: RegularExpressionValidator { regularExpression: /^\d{0,2}([:h]\d{0,2})?$/ }
                            onEditingFinished: officeTimes.save()
                        }
                        Label {
                            height: opens.height
                            verticalAlignment: Text.AlignVCenter
                            text: "–"
                            color: panel.theme.muted
                        }
                        FormField {
                            id: closes

                            implicitWidth: 64
                            given: [officeTimes.parts ? officeTimes.parts[4] : "17:00"]
                            validator: opens.validator
                            onEditingFinished: officeTimes.save()
                        }
                        CheckBox {
                            id: lunch

                            text: panel.sioul.text("task-office-and")
                            checked: officeTimes.parts !== null && officeTimes.parts[5] !== undefined
                            onToggled: officeTimes.save()
                        }
                        FormField {
                            id: opensAgain

                            visible: lunch.checked
                            implicitWidth: 64
                            given: [officeTimes.parts && officeTimes.parts[5] ? officeTimes.parts[5] : "14:00"]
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
                        FormField {
                            id: closesAgain

                            visible: lunch.checked
                            implicitWidth: 64
                            given: [officeTimes.parts && officeTimes.parts[6] ? officeTimes.parts[6] : "17:00"]
                            validator: opens.validator
                            onEditingFinished: officeTimes.save()
                        }
                    }
                    ClockWrong {
                        Layout.fillWidth: true
                        fields: [officeTimes]
                        theme: panel.theme
                    }
                    // Hours set otherwise (several ranges of days): shown as they are, kept until changed here.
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
                // The office hours it follows, and whose (opening.rs): "Tax office: open until
                // 12:00", its hours day by day, read again each minute; its card opened from
                // here, and Call. Unticked, it says it does not follow them, and "Follow them".
                ColumnLayout {
                    id: officeFollows

                    readonly property var office: panel.detail !== null && panel.detail.office ? panel.detail.office : null

                    objectName: "taskOfficeFollows"
                    visible: officeFollows.office !== null && !panel.form
                    Layout.fillWidth: true
                    spacing: 4

                    // What is true now moves on: the card read again each minute while it shows them.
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
                    // Unticked, its office's card has hours: it does not follow them, said, with the button that makes it.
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
            }
        }
    }
    // « Facturation » (places §3): its time billed or not, apart from its place.
    Loader {
        objectName: "taskBillingDetail"
        active: panel.sectionsOn && panel.shows("billing")
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                spacing: 6

                DetailHead {
                    theme: panel.theme
                    text: panel.sioul.text("task-detail-billing")
                }
                // Its time billed or not; unsaid, as its project says (work for a client is billed).
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    Label {
                        text: panel.sioul.text("task-field-billable")
                        color: panel.theme.muted
                        opacity: panel.keeps("billable") ? 1 : 0.45
                    }
                    PlainComboBox {
                        readonly property var choices: [null, true, false]

                        Layout.fillWidth: true
                        enabled: panel.canEdit && panel.keeps("billable")
                        opacity: panel.keeps("billable") ? 1 : 0.45
                        model: [panel.sioul.text("task-billable-project"), panel.sioul.text("task-billable-yes"), panel.sioul.text("task-billable-no")]
                        currentIndex: panel.edit ? Math.max(0, choices.indexOf(panel.edit.billable === undefined ? null : panel.edit.billable)) : 0
                        Accessible.name: panel.sioul.text("task-field-billable")
                        onActivated: index => panel.change("billable", choices[index])
                    }
                }
            }
        }
    }
    // Its kind of task, as you named them (Tasks ⚙).
    Loader {
        objectName: "taskKindDetail"
        active: panel.sectionsOn && panel.shows("kind")
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                spacing: 4

                DetailHead {
                    theme: panel.theme
                    text: panel.sioul.text("task-detail-kind")
                }
                PlainComboBox {
                    readonly property string current: panel.edit ? (panel.edit.kind || "") : ""
                    // A kind taken away from the choices stays shown on the tasks that have it.
                    readonly property var choices: [{ id: "", label: panel.sioul.text("task-kind-none") }].concat(panel.kinds).concat(current !== "" && !panel.kinds.some(k => k.id === current) ? [{ id: current, label: current }] : [])

                    Layout.fillWidth: true
                    enabled: panel.canEdit && panel.keeps("kind")
                    opacity: panel.keeps("kind") ? 1 : 0.45
                    model: choices.map(k => panel.theme.plain(k.label))
                    currentIndex: Math.max(0, choices.findIndex(k => k.id === current))
                    Accessible.name: panel.sioul.text("task-kind")
                    onActivated: index => panel.change("kind", choices[index].id)
                }
            }
        }
    }
    // Busy while you work on it (« Indisponible pendant que j'y travaille »): its timer
    // makes you busy; its time counts in the availability you share. A list that keeps
    // no such mark (Google Tasks) greys it, as its other fields.
    Loader {
        objectName: "taskBusyDetail"
        active: panel.sectionsOn && panel.shows("busy") && !panel.done
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                spacing: 2

                Switch {
                    id: busySwitch

                    objectName: "taskBusy"
                    Layout.fillWidth: true
                    Layout.maximumWidth: implicitWidth
                    Layout.topMargin: 6
                    enabled: panel.canEdit && panel.keeps("busy")
                    opacity: panel.keeps("busy") ? 1 : 0.45
                    text: panel.sioul.text("busy-task")
                    checked: panel.edit !== null && panel.edit.busy === true
                    onToggled: {
                        panel.change("busy", busySwitch.checked)
                        busySwitch.checked = Qt.binding(() => panel.edit !== null && panel.edit.busy === true)
                    }
                }
                // What the availability you share holds for it, or that its time is not known yet.
                CopyText {
                    objectName: "taskBusyLine"
                    sioul: panel.sioul
                    theme: panel.theme
                    activeFocusOnTab: false
                    copyButton: false
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: panel.detail !== null && panel.detail.busy_line ? panel.detail.busy_line : ""
                    wrapMode: TextEdit.Wrap
                    font.pixelSize: 12
                    color: panel.theme.muted
                }
            }
        }
    }
    // Its supplies (docs/supplies.md): what it plans to use, a line each; applied when
    // it is done, with no question.
    Loader {
        id: suppliesPlanned

        readonly property var supplies: panel.detail && panel.detail.supplies ? panel.detail.supplies : null

        objectName: "taskSupplies"
        active: panel.sectionsOn && !panel.done && panel.canEdit && suppliesPlanned.supplies !== null && panel.shows("supplies")
        visible: suppliesPlanned.active
        Layout.fillWidth: true

        sourceComponent: ColumnLayout {
            spacing: 4

            DetailHead {
                theme: panel.theme
                text: panel.sioul.text("supplies-section")
            }
            SupplyLines {
                Layout.fillWidth: true
                sioul: panel.sioul
                theme: panel.theme
                choices: suppliesPlanned.supplies ? suppliesPlanned.supplies.choices : []
                value: panel.edit && panel.edit.supplies ? panel.edit.supplies : []
                onEdited: value => panel.change("supplies", value)
            }
        }
    }
    // What it needs (« Ce qu'il faut », shared supplies B4): its own lines, typed in
    // one go; a task that gathers shows its working list first, a box a line.
    Loader {
        id: needsSection

        readonly property var gathered: panel.detail && panel.detail.gathered ? panel.detail.gathered : null

        objectName: "taskNeeds"
        active: panel.sectionsOn && panel.edit !== null && panel.shows("needs")
        visible: needsSection.active
        Layout.fillWidth: true

        sourceComponent: ColumnLayout {
            spacing: 4

            RowLayout {
                Layout.fillWidth: true

                DetailHead {
                    theme: panel.theme
                    text: panel.sioul.text("needs-section")
                }
                Label {
                    objectName: "taskNeedsCount"
                    visible: needsSection.gathered !== null
                    text: needsSection.gathered === null ? "" : needsSection.gathered.to_buy > 0 ? panel.sioul.textArgs("needs-to-buy", JSON.stringify({ n: needsSection.gathered.to_buy })) : panel.sioul.text("needs-all-there")
                    textFormat: Text.PlainText
                    color: panel.theme.muted
                    Layout.topMargin: 10
                }
            }
            Repeater {
                model: needsSection.gathered !== null ? needsSection.gathered.rows : []

                delegate: ColumnLayout {
                    id: row

                    required property var modelData
                    required property int index

                    Layout.fillWidth: true
                    spacing: 0

                    RowLayout {
                        Layout.fillWidth: true

                        CheckBox {
                            objectName: "taskNeedTick:" + row.index
                            checked: row.modelData.done === true
                            enabled: panel.canEdit
                            text: panel.theme.plain((row.modelData.needed !== "" ? row.modelData.needed + " " : "") + row.modelData.name)
                            Layout.fillWidth: true
                            Accessible.name: text + (row.modelData.missing !== "" ? ", " + row.modelData.missing : "")
                            onToggled: panel.sioul.tickNeed(panel.uid, row.modelData.key || row.modelData.name, checked)
                        }
                        Label {
                            visible: row.modelData.missing !== ""
                            text: row.modelData.missing
                            textFormat: Text.PlainText
                            color: panel.theme.muted
                        }
                    }
                    Label {
                        visible: row.modelData.held !== ""
                        text: panel.theme.plain(row.modelData.held)
                        font.pixelSize: 12
                        color: panel.theme.muted
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                        Layout.leftMargin: 30
                    }
                }
            }
            NeedLines {
                Layout.fillWidth: true
                sioul: panel.sioul
                theme: panel.theme
                editable: panel.canEdit
                // Words as just typed here, until the task is read again.
                value: (panel.edit.supplies_needed || []).map(n => typeof n === "string" ? n : (n.quantity !== null && n.quantity !== undefined ? String(n.quantity).replace(".", Qt.locale(panel.sioul.text("qt-locale")).decimalPoint) + " " + (n.unit ? n.unit + " " : "") : "") + n.name)
                onBegun: panel.keepShown("needs")
                onEdited: value => panel.change("supplies_needed", value)
            }
        }
    }
    // What there is to pay (« À payer »): a line a sum, typed in one go.
    Loader {
        objectName: "taskPays"
        active: panel.sectionsOn && panel.edit !== null && panel.shows("pay")
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                spacing: 4

                DetailHead {
                    theme: panel.theme
                    text: panel.sioul.text("pay-section")
                }
                PayLines {
                    Layout.fillWidth: true
                    opacity: panel.keeps("pay") ? 1 : 0.45
                    sioul: panel.sioul
                    theme: panel.theme
                    // A Google Tasks list keeps none of Sioul's lines.
                    editable: panel.canEdit && panel.keeps("pay")
                    value: panel.edit !== null ? panel.edit.to_pay || [] : []
                    onBegun: panel.keepShown("pay")
                    onEdited: value => panel.change("to_pay", value)
                }
            }
        }
    }
    // Done: how it was, if you want to say. Filled in with what was foreseen; nothing
    // is kept until one changes, or "As expected". Folded, made the first time it unfolds.
    Fold {
        id: feltFold

        objectName: "feltFold"
        visible: panel.done && panel.canEdit
        Layout.fillWidth: true
        theme: panel.theme
        title: panel.sioul.text("felt-ask")
        controlled: true
        open: panel.feltShown
        onToggled: open => panel.feltShown = open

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
    Loader {
        id: suppliesUsed

        readonly property var supplies: panel.detail && panel.detail.supplies ? panel.detail.supplies : null

        objectName: "taskSuppliesUsed"
        active: panel.card !== null && panel.card.status === "completed" && suppliesUsed.supplies !== null && (suppliesUsed.supplies.keeps || suppliesUsed.supplies.used.length > 0)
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

    // What was done in its rounds (« Ce qui a été fait », 16z), each beside its round,
    // newest first; made only when a round says something.
    Loader {
        id: rounds

        readonly property var list: panel.detail && panel.detail.rounds ? panel.detail.rounds : []

        objectName: "taskRounds"
        active: !panel.making && !panel.form && rounds.list.length > 0
        visible: rounds.active
        Layout.fillWidth: true

        sourceComponent: Section {
            theme: panel.theme
            title: panel.sioul.text("task-rounds")

            Repeater {
                model: rounds.list

                delegate: Label {
                    required property var modelData

                    objectName: "taskRound"
                    Layout.fillWidth: true
                    text: modelData.said + " · " + modelData.did
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: panel.theme.text
                }
            }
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
    // Its first three ties, each opening its thing, then "and 5 others", which opens the chain of
    // ties, the frame's (`tiesUri`); none, nothing; its steps and waits show above, left out here.
    tiesUri: panel.uid !== "" ? "sioul:task/" + encodeURIComponent(panel.uid) : ""
    tiesName: "taskTies"
    tiesLeaveOut: [panel.sioul.text("how-step"), panel.sioul.text("how-part-of"), panel.sioul.text("how-waits-for"), panel.sioul.text("how-unblocks")]

    ConfirmDialog {
        id: moveAsk

        property var list: null

        sioul: panel.sioul
        theme: panel.theme
        onConfirmed: panel.moveTo(moveAsk.list, true)
    }

    // « Lier à… » on a task not made yet: the thing chosen is held (`heldTies`), nothing tied
    // until the task is made.
    Later {
        id: tiePicker

        sourceComponent: Component {
            LinkPicker {
                objectName: "taskTiePicker"
                sioul: panel.sioul
                theme: panel.theme
                chooseOnly: true
                onChosen: item => panel.holdTie(item)
            }
        }
    }

    // Start: its focus, for two minutes, 15, 25, 45, or open-ended.
    Later {
        id: startMenu

        sourceComponent: Component {
            SioulMenu {
                Repeater {
                    model: [2, 15, 25, 45, 0]

                    delegate: MenuItem {
                        required property int modelData

                        text: panel.theme.plain(modelData === 2 ? panel.sioul.text("focus-two") : modelData === 0 ? panel.sioul.text("focus-open-ended") : panel.sioul.textWith("focus-for", "minutes", String(modelData)))
                        onTriggered: panel.focusRequested(panel.uid, modelData)
                    }
                }
                // Time spent without the timer (TODO 16l): the Time page's own form, on this task,
                // from when to when on a day; under a line, as it starts nothing.
                MenuSeparator {}
                MenuItem {
                    objectName: "taskNoteTime"
                    text: panel.theme.plain(panel.sioul.text("task-note-time"))
                    // Its side card over this one (Back comes here), its task this one, the half hour just gone.
                    onTriggered: panel.window.openCard({ kind: "time", making: true, fill: { task: panel.uid, minutes: 30 } }, true)
                }
            }
        }
    }

    Later {
        id: planRun

        sourceComponent: Component {
            PlanRun {
                sioul: panel.sioul
                theme: panel.theme
            }
        }
    }

    // ⋮: the time spent noted by hand, and Give up (Stop, for a routine), as the event's ⋮ holds
    // its states; Start, Done and Put off keep their words in the bar.
    Later {
        id: taskMoreMenu

        sourceComponent: Component {
            SioulMenu {
                objectName: "taskMoreMenu"

                MenuItem {
                    objectName: "taskMoreNoteTime"
                    text: panel.theme.plain(panel.sioul.text("task-note-time"))
                    onTriggered: panel.window.openCard({ kind: "time", making: true, fill: { task: panel.uid, minutes: 30 } }, true)
                }
                MenuItem {
                    objectName: "taskMoreGiveUp"
                    visible: !panel.done
                    height: visible ? implicitHeight : 0
                    enabled: panel.canEdit && !panel.busy
                    text: panel.sioul.text(panel.comesBack ? "task-stop-routine" : "task-give-up")
                    onTriggered: panel.giveUp()
                }
            }
        }
    }

    // Put off…: four lines under its button, each saying on its right what it does; Give up set
    // apart by a line, since it is final and not a delay (PutOffMenu.qml, Now's card's too).
    Later {
        id: putOffMenu

        sourceComponent: Component {
            PutOffMenu {
                sioul: panel.sioul
                theme: panel.theme
                // Planned for an evening to come, one that is not negotiable is put off too (`runs::firm`).
                firm: panel.firm && !(panel.detail && panel.detail.run && panel.detail.run.by && panel.card && panel.card.non_negotiable === false)
                repeats: panel.repeats
                skippable: panel.skippable
                canGiveUp: panel.canEdit && !panel.busy
                openSteps: panel.openSteps().length
                routine: panel.comesBack
                uid: panel.uid
                worked: panel.detail !== null && (panel.detail.worked || 0) > 0
                tight: panel.edit ? panel.edit.tight || "" : ""
                limited: Boolean(panel.detail && panel.detail.run && panel.detail.run.by)
                onNotNow: panel.notNow()
                onNotToday: panel.notToday()
                onDoAt: doAt.now().ask()
                onGiveUp: panel.giveUp()
            }
        }
    }

    // The place's editor, an event's own (places §3: one editor for both cards): the words, « @ »
    // and its choices, the addresses suggested; made at its first use.
    Later {
        id: placeEditor

        sourceComponent: Component {
            EventPlaceEditor {
                sioul: panel.sioul
                theme: panel.theme
                width: Math.min(400, panel.width - 2 * panel.pad)
                whose: panel.uid
                location: panel.edit !== null ? (panel.edit.location || "") : ""
                writable: panel.canEdit
                mapOffered: false
                forEvent: false
                placed: panel.edit !== null && panel.hasPlace(panel.edit.place)
                onPlaceWritten: (place, geo) => panel.setPlace(place, null)
                onPointerChosen: (place, words) => panel.setPlace(words, place)
            }
        }
    }
    // The same editor for another possible place: a card alone beside a card, words name none; one
    // more of the person's own places beside theirs.
    Later {
        id: anotherPlaceEditor

        sourceComponent: Component {
            EventPlaceEditor {
                sioul: panel.sioul
                theme: panel.theme
                width: Math.min(400, panel.width - 2 * panel.pad)
                whose: panel.uid
                location: ""
                writable: panel.canEdit
                mapOffered: false
                forEvent: false
                held: panel.edit !== null && panel.edit.place ? panel.edit.place.mine || [] : []
                ownOnly: held.length > 0
                onPointerChosen: (place, words) => {
                    if (ownOnly)
                        panel.change("place", Object.assign({}, panel.edit.place, { mine: held.concat(place.mine || []) }))
                    else if (panel.edit !== null && (place.contact || "") !== "")
                        panel.change("other_places", (panel.edit.other_places || []).concat([{ contact: place.contact, address: place.address || "", words: words }]))
                }
            }
        }
    }
    // The lists that keep tasks: another moves it there, its steps with it; a calendar that
    // keeps no task is shown greyed, with why. A new task is made there once it has its line.
    Later {
        id: listMenu

        sourceComponent: Component {
            SioulMenu {
                Repeater {
                    model: panel.detail ? panel.detail.lists : []

                    delegate: MenuItem {
                        required property var modelData

                        text: panel.theme.plain(modelData.tasks ? modelData.short || modelData.name : (modelData.short || modelData.name) + "  ·  " + panel.sioul.text("task-list-greyed")).replace(/&/g, "&&")
                        enabled: modelData.tasks === true
                        checkable: true
                        checked: panel.detail !== null && modelData.id === panel.detail.list
                        // Where it is kept, its icon beside it: this device only, or a server.
                        icon.name: modelData.kept ? (modelData.kept.here ? "drive-harddisk" : "folder-cloud") : ""
                        icon.color: panel.theme.text
                        Accessible.description: modelData.kept ? modelData.kept.words : ""
                        onTriggered: {
                            if (!modelData.tasks || modelData.id === panel.detail.list)
                                return
                            if (panel.making)
                                panel.chooseList(modelData.id)
                            else
                                panel.moveTo(modelData, false)
                        }
                    }
                }
            }
        }
    }

    // What it is for: work, your own admin, leisure; several can be ticked. A new task's is
    // preset, and the menu says why.
    // Its length: with two versions, short or long for today first; the lengths (the short
    // one's), and « Another length… », which holds the long one too (no other word here:
    // the time spent is the title's label).
    Later {
        id: lengthMenu

        sourceComponent: Component {
            SioulMenu {
                // On a phone, self-care or chore while unsaid: its pill is not shown there (`meaningPill`).
                Repeater {
                    model: panel.theme.compact && panel.meaningNow() === "" && panel.canEdit && panel.keeps("meaning") ? ["chore", "care"] : []

                    delegate: MenuItem {
                        required property string modelData

                        objectName: "taskLengthMeaning:" + modelData
                        text: panel.sioul.text("task-meaning-" + modelData)
                        onTriggered: panel.setMeaning(modelData)
                    }
                }
                MenuSeparator {
                    visible: panel.theme.compact && panel.meaningNow() === "" && panel.canEdit && panel.keeps("meaning")
                    height: visible ? implicitHeight : 0
                }
                MenuItem {
                    objectName: "taskLengthShort"
                    visible: panel.twoLengths() && !panel.form
                    height: visible ? implicitHeight : 0
                    text: panel.twoLengths() ? panel.theme.plain(panel.sioul.textArgs("task-length-short", JSON.stringify({ length: panel.minutesText(panel.edit.estimate) }))) : ""
                    checkable: true
                    checked: panel.detail !== null && panel.detail.long_now !== true
                    onTriggered: panel.setLength("short")
                }
                MenuItem {
                    objectName: "taskLengthLong"
                    visible: panel.twoLengths() && !panel.form
                    height: visible ? implicitHeight : 0
                    text: panel.twoLengths() ? panel.theme.plain(panel.sioul.textArgs("task-length-long", JSON.stringify({ length: panel.minutesText(panel.edit.estimate_long) }))) : ""
                    checkable: true
                    checked: panel.detail !== null && panel.detail.long_now === true
                    onTriggered: panel.setLength("long")
                }
                MenuSeparator {
                    visible: panel.twoLengths() && !panel.form
                    height: visible ? implicitHeight : 0
                }
                Repeater {
                    model: panel.lengths

                    delegate: MenuItem {
                        required property int modelData

                        text: panel.theme.plain(panel.minutesText(modelData))
                        checkable: true
                        checked: panel.edit !== null && panel.edit.estimate === modelData
                        onTriggered: panel.change("estimate", modelData)
                    }
                }
                MenuSeparator {}
                MenuItem {
                    objectName: "taskLengthOther"
                    text: panel.sioul.text("task-length-other")
                    onTriggered: otherLength.now().ask()
                }
            }
        }
    }

    // Its three words.
    Later {
        id: importanceMenu

        sourceComponent: Component {
            SioulMenu {
                Repeater {
                    model: ["important", "normal", "can-wait"]

                    delegate: MenuItem {
                        required property string modelData

                        objectName: "taskImportance:" + modelData
                        text: panel.sioul.text("task-importance-" + modelData)
                        checkable: true
                        checked: panel.importanceNow() === modelData
                        onTriggered: panel.setImportance(modelData)
                    }
                }
            }
        }
    }

    // « Another length… »: its minutes, typed.
    Later {
        id: otherLength

        sourceComponent: Component {
            Popup {
                id: otherForm

                function ask() {
                    minutes.value = panel.edit && panel.edit.estimate > 0 ? panel.edit.estimate : 30
                    longMinutes.value = panel.edit && panel.edit.estimate_long > 0 ? panel.edit.estimate_long : 0
                    otherForm.open()
                    minutes.forceActiveFocus()
                }

                parent: lengthPill
                y: lengthPill.height
                padding: 10
                modal: false

                background: PopupGround {
                    theme: panel.theme
                }

                GridLayout {
                    columns: 2
                    columnSpacing: 8
                    rowSpacing: 6

                    Label {
                        text: panel.sioul.text("task-length-other-minutes")
                        color: panel.theme.muted
                    }
                    SpinBox {
                        id: minutes

                        objectName: "taskLengthMinutes"
                        from: 1
                        to: 24 * 60
                        stepSize: 5
                        editable: true
                        Accessible.name: panel.sioul.text("task-length-other-minutes")
                    }
                    // The long version (TODO 15g): longer than the short one, else none.
                    Label {
                        text: panel.sioul.text("task-length-other-long")
                        color: panel.theme.muted
                    }
                    SpinBox {
                        id: longMinutes

                        objectName: "taskLengthLongMinutes"
                        from: 0
                        to: 24 * 60
                        stepSize: 5
                        editable: true
                        enabled: panel.keeps("estimate_long")
                        Accessible.name: panel.sioul.text("task-length-other-long")
                    }
                    Button {
                        Layout.columnSpan: 2
                        Layout.alignment: Qt.AlignRight
                        text: panel.sioul.text("ui-ok")
                        highlighted: true
                        onClicked: {
                            panel.change("estimate", minutes.value)
                            const longEstimate = longMinutes.value > minutes.value ? longMinutes.value : 0
                            if (panel.edit !== null && (panel.edit.estimate_long || 0) !== longEstimate)
                                panel.change("estimate_long", longEstimate)
                            otherForm.close()
                        }
                    }
                }
            }
        }
    }

    // When: its date asked and its hour ("done by", never a slot: docs/tasks.md, "A date asked
    // and its hour"), the day it can start, how it comes back, and « Not negotiable », which a
    // date gives its sense (the branch forced-tasks' switch, moved here from every card).
    Later {
        id: whenEditor

        sourceComponent: Component {
            Popup {
                id: whenForm

                // Its fields as the task says them, each time it opens; an hour that does not read, left
                // in this task's as it closed, is still there with why.
                function ask(pill) {
                    whenForm.parent = pill
                    whenForm.y = pill.height
                    const e = panel.edit
                    dueField.date = e ? (e.due || "").slice(0, 10) : ""
                    if (dueHour.refusal() === "" || dueField.date === "")
                        dueHour.text = e ? (e.due || "").slice(11, 16) : ""
                    startField.date = e ? (e.start || "").slice(0, 10) : ""
                    whenForm.open()
                }

                readonly property Connections shownWith: Connections {
                    target: panel

                    // Another task, or the card closed: that hour goes, and its reason.
                    function onUidChanged() {
                        dueHour.letGo(() => dueHour.text = "")
                    }
                    function onVisibleChanged() {
                        if (!panel.visible)
                            dueHour.letGo(() => dueHour.text = "")
                    }
                }

                // Its date asked and its hour on one line where the window has room (a computer's,
                // 16 December 2026), however narrow the card: as wide as that line, never past the
                // window, kept inside it (`margins`). A phone's narrower window wraps the hour under
                // the day, as one.
                readonly property real dayLine: 120 + 10 + dueField.implicitWidth + 4 + dueHourRow.implicitWidth
                readonly property real room: (panel.Window.width > 0 ? panel.Window.width : panel.width) - 2 * panel.pad

                objectName: "taskWhenEditor"
                width: Math.min(Math.max(380, whenForm.dayLine + 2 * whenForm.padding + 2), whenForm.room)
                margins: panel.pad
                padding: 10

                background: PopupGround {
                    theme: panel.theme
                }

                GridLayout {
                    width: parent.width
                    columns: 2
                    columnSpacing: 10
                    rowSpacing: 6

                    // A date the plan cannot keep at its pace, and what would keep it: said here, where
                    // the date is changed, rather than in a row of the card's own.
                    Label {
                        objectName: "taskWhenTight"
                        visible: whenPill.tight !== ""
                        Layout.columnSpan: 2
                        Layout.fillWidth: true
                        Layout.preferredWidth: 0
                        text: whenPill.tight
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: panel.theme.warm
                    }
                    Label {
                        objectName: "taskWhenNoTime"
                        visible: whenPill.noTime !== ""
                        Layout.columnSpan: 2
                        Layout.fillWidth: true
                        Layout.preferredWidth: 0
                        text: whenPill.noTime
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: panel.theme.muted
                    }
                    Label {
                        text: panel.sioul.text("task-field-due")
                        color: panel.theme.muted
                        Layout.maximumWidth: 120
                        wrapMode: Text.Wrap
                    }
                    // The day, then its hour and its word; wrapped, they go under the day as one.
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
                            pickLabel: panel.sioul.text("event-pick-day")
                            hourField: dueHour
                            onEdited: {
                                if (settled())
                                    // An hour still being typed: the one the task keeps, until it reads.
                                    panel.change("due", panel.dueOf(date, dueHour.clock !== "" || !/[0-9]/.test(dueHour.text) ? dueHour.said() : (panel.edit.due || "").slice(11, 16)))
                            }
                        }
                        Row {
                            id: dueHourRow

                            spacing: 4

                            ClockField {
                                id: dueHour

                                objectName: "taskDueHour"
                                readonly property bool hasHour: panel.hourReads(dueHour.text)

                                theme: panel.theme
                                sioul: panel.sioul
                                visible: panel.keeps("due_hour")
                                // An hour of no day means nothing: a day first.
                                enabled: panel.canEdit && dueField.date.replace(/[-_ ]/g, "") !== ""
                                Accessible.name: panel.sioul.text("task-field-due-hour")
                                // Read here, not from `hasHour`: `textEdited` comes before the text's change is told.
                                onTextEdited: {
                                    // A day still being typed: once it is whole, it goes with this hour.
                                    if (!dueField.settled())
                                        return
                                    if (dueHour.whole() !== "")
                                        panel.change("due", panel.dueOf(dueField.date, dueHour.whole()))
                                    // Emptied by hand, as by the button.
                                    else if (!dueHour.untold && dueHour.text.replace(/[^0-9]/g, "") === "" && panel.edit && (panel.edit.due || "").length > 10)
                                        panel.change("due", dueField.date)
                                }
                            }
                            // The word a day alone is said by, and the way back to it.
                            Label {
                                objectName: "taskNoHourLabel"
                                visible: panel.keeps("due_hour") && !dueHour.hasHour && dueHour.wrong === ""
                                height: dueHour.height
                                verticalAlignment: Text.AlignVCenter
                                text: panel.sioul.text("task-no-hour")
                                color: panel.theme.muted
                            }
                            Button {
                                objectName: "taskNoHour"
                                visible: panel.keeps("due_hour") && (dueHour.hasHour || dueHour.wrong !== "")
                                flat: true
                                // Its words' width, not a button's usual 100: it stays on the line of the hour.
                                implicitWidth: implicitContentWidth + 12
                                leftPadding: 6
                                rightPadding: 6
                                enabled: panel.canEdit
                                text: panel.sioul.text("task-no-hour")
                                onClicked: {
                                    dueHour.text = ""
                                    if (dueField.settled())
                                        panel.change("due", dueField.date)
                                }
                            }
                        }
                        // An hour that does not read stays as typed, the task's own kept, and why.
                        ClockWrong {
                            width: Math.min(implicitWidth, parent.width)
                            fields: [dueHour]
                            theme: panel.theme
                        }
                    }
                    // Its own reminders (docs/reminders.md, "Your own reminders"), counted from its
                    // date asked: a chip each (a press chooses « Me prévenir » or « Sonner », × takes it
                    // off) and « + »; only once it has a date asked.
                    Label {
                        visible: dueField.date !== "" || (panel.detail !== null && (panel.detail.alarms || []).length > 0)
                        text: panel.sioul.text("event-remind")
                        color: panel.theme.muted
                        Layout.maximumWidth: 120
                        wrapMode: Text.Wrap
                    }
                    Flow {
                        id: taskReminders

                        readonly property var own: panel.edit && panel.edit.also_remind ? panel.edit.also_remind : []
                        readonly property var said: JSON.parse(panel.sioul.ownReminderChoices(JSON.stringify(taskReminders.own), false) || "{}")

                        objectName: "taskReminders"
                        visible: dueField.date !== "" || (panel.detail !== null && (panel.detail.alarms || []).length > 0)
                        Layout.fillWidth: true
                        spacing: 6

                        Repeater {
                            model: taskReminders.said.chips || []

                            delegate: TagChip {
                                id: taskOwnChip

                                required property var modelData
                                required property int index

                                objectName: "taskOwnReminder"
                                room: parent ? parent.width : 0
                                theme: panel.theme
                                name: modelData.label
                                removable: panel.canEdit
                                removeName: panel.sioul.text("ui-remove")
                                onRemoveAsked: panel.change("also_remind", taskReminders.own.filter((_, i) => i !== taskOwnChip.index))

                                TapHandler {
                                    enabled: panel.canEdit
                                    onTapped: taskHowMenu.popup()
                                }
                                SioulMenu {
                                    id: taskHowMenu

                                    MenuItem {
                                        text: panel.sioul.text("task-waits-end-tell")
                                        checkable: true
                                        checked: taskOwnChip.modelData.own.how !== "ring"
                                        onTriggered: panel.change("also_remind", taskReminders.own.map((own, i) => i === taskOwnChip.index ? Object.assign({}, own, { how: "tell" }) : own))
                                    }
                                    MenuItem {
                                        text: panel.sioul.text("task-waits-end-ring-choice")
                                        checkable: true
                                        checked: taskOwnChip.modelData.own.how === "ring"
                                        onTriggered: panel.change("also_remind", taskReminders.own.map((own, i) => i === taskOwnChip.index ? Object.assign({}, own, { how: "ring" }) : own))
                                    }
                                }
                            }
                        }
                        // Other programs' alarms on it: grey, each with its ✕, which takes it out of the file.
                        Repeater {
                            model: (panel.detail && panel.detail.alarms) || []

                            delegate: TagChip {
                                id: otherAlarm

                                required property var modelData

                                objectName: "taskOtherAlarm"
                                room: parent ? parent.width : 0
                                theme: panel.theme
                                quiet: true
                                name: modelData.label
                                removable: panel.canEdit
                                removeName: panel.sioul.text("other-alarm-remove")
                                Accessible.description: panel.sioul.text("other-alarm")
                                onRemoveAsked: panel.takeAlarmOff(otherAlarm.modelData.at)

                                HoverHandler {
                                    id: otherHover
                                }
                                ToolTip.visible: otherHover.hovered
                                ToolTip.text: panel.sioul.text("other-alarm")
                            }
                        }
                        ToolButton {
                            objectName: "taskAddReminder"
                            visible: panel.canEdit && dueField.date !== "" && (taskReminders.said.offers || []).length > 0
                            icon.name: "list-add"
                            Accessible.name: panel.sioul.text("own-remind-add")
                            ToolTip.visible: hovered
                            ToolTip.text: panel.sioul.text("own-remind-add")
                            onClicked: taskAddMenu.popup()

                            SioulMenu {
                                id: taskAddMenu

                                Instantiator {
                                    model: taskReminders.said.offers || []

                                    delegate: MenuItem {
                                        required property var modelData

                                        text: panel.theme.plain(modelData.label)
                                        onTriggered: panel.change("also_remind", taskReminders.own.concat([modelData.own]))
                                    }

                                    onObjectAdded: (index, object) => taskAddMenu.insertItem(index, object)
                                    onObjectRemoved: (index, object) => taskAddMenu.removeItem(object)
                                }
                            }
                        }
                    }
                    Label {
                        text: panel.sioul.text("task-field-start")
                        color: panel.theme.muted
                        Layout.maximumWidth: 120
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
                        pickLabel: panel.sioul.text("event-pick-day")
                        onEdited: {
                            if (settled())
                                panel.change("start", date.replace(/[-_ ]/g, "") === "" ? "" : date)
                        }
                    }
                    Label {
                        text: panel.sioul.text("task-field-repeat")
                        color: panel.theme.muted
                        Layout.maximumWidth: 120
                        wrapMode: Text.Wrap
                        opacity: panel.keeps("repeat") ? 1 : 0.45
                    }
                    // A number and a unit (TODO 15y, task-templates/design.md part 1): every 14 days,
                    // every 2 weeks; 0, it does not come back.
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        enabled: panel.canEdit && panel.keeps("repeat")
                        opacity: panel.keeps("repeat") ? 1 : 0.45

                        SpinBox {
                            id: repeatEvery

                            objectName: "taskRepeatEvery"
                            visible: !panel.template
                            from: 0
                            to: 999
                            editable: true
                            value: panel.repeats ? Math.max(1, panel.edit.every || 1) : 0
                            Accessible.name: panel.sioul.text("task-repeat-every")
                            onValueModified: {
                                panel.setRepeat(repeatEvery.value, repeatUnit.currentIndex)
                                repeatEvery.value = Qt.binding(() => panel.repeats ? Math.max(1, panel.edit.every || 1) : 0)
                            }
                        }
                        PlainComboBox {
                            id: repeatUnit

                            objectName: "taskRepeatUnit"
                            Layout.fillWidth: true
                            // « quand je veux » only in a routine's own window: a task given a repeat here
                            // becomes a routine with a rhythm; one « quand je veux » is made as a routine,
                            // in the tab « Routines » (chores-routines §4.2, R6).
                            model: [panel.sioul.textCounted("task-waits-gap-days", repeatEvery.value), panel.sioul.textCounted("task-waits-gap-weeks", repeatEvery.value), panel.sioul.textCounted("task-waits-gap-months", repeatEvery.value), panel.sioul.textCounted("task-repeat-unit-years", repeatEvery.value)].concat(panel.comesBack ? [panel.sioul.text("task-repeat-unit-when-wanted")] : [])
                            currentIndex: panel.template ? panel.repeatUnits.length : panel.edit ? Math.max(0, panel.repeatUnits.indexOf(panel.edit.repeat || "")) : 0
                            Accessible.name: panel.sioul.text("task-field-repeat")
                            onActivated: index => {
                                panel.setRepeat(Math.max(1, repeatEvery.value), index)
                                repeatUnit.currentIndex = Qt.binding(() => panel.template ? panel.repeatUnits.length : panel.edit ? Math.max(0, panel.repeatUnits.indexOf(panel.edit.repeat || "")) : 0)
                            }
                        }
                    }
                    // How its next turn is counted: on fixed dates, or from the day the last turn was done.
                    Label {
                        visible: panel.repeats
                        text: panel.sioul.text("task-rhythm")
                        color: panel.theme.muted
                        Layout.maximumWidth: 120
                        wrapMode: Text.Wrap
                        opacity: panel.keeps("rhythm") ? 1 : 0.45
                    }
                    PlainComboBox {
                        readonly property var choices: ["fixed", "since-done"]

                        objectName: "taskRhythm"
                        visible: panel.repeats
                        Layout.fillWidth: true
                        enabled: panel.canEdit && panel.keeps("rhythm")
                        opacity: panel.keeps("rhythm") ? 1 : 0.45
                        model: [panel.sioul.text("task-rhythm-fixed"), panel.sioul.text("task-rhythm-since-done")]
                        currentIndex: panel.edit && panel.edit.rhythm === "since-done" ? 1 : 0
                        Accessible.name: panel.sioul.text("task-rhythm")
                        onActivated: index => panel.change("rhythm", choices[index])
                    }
                    // A delay since the last time that follows the season (the amendment of 23 December
                    // 2026): ticked, a second number, the winter one; the first is the summer one.
                    Item {
                        visible: panel.repeats && !!panel.edit && panel.edit.rhythm === "since-done"
                        implicitWidth: 1
                    }
                    RowLayout {
                        objectName: "taskSeason"
                        readonly property int winter: panel.edit ? panel.edit.every_winter || 0 : 0
                        visible: panel.repeats && !!panel.edit && panel.edit.rhythm === "since-done"
                        Layout.fillWidth: true

                        CheckBox {
                            objectName: "taskSeasonOn"
                            text: panel.sioul.text("task-rhythm-season")
                            checked: parent.winter > 0
                            enabled: panel.canEdit
                            onClicked: panel.change("every_winter", parent.winter > 0 ? 0 : Math.max(1, (panel.edit.every || 1) * 2))
                        }
                        SpinBox {
                            objectName: "taskSeasonWinter"
                            visible: parent.winter > 0
                            from: 1
                            to: 365
                            value: Math.max(1, parent.winter)
                            enabled: panel.canEdit
                            Accessible.name: panel.sioul.text("task-rhythm-winter")
                            // Which number is winter's, said in the box itself: no row added (review 22 R22-19).
                            textFromValue: (v, locale) => panel.sioul.textWith("task-rhythm-winter-days", "n", v)
                            valueFromText: (text, locale) => parseInt(text) || 1
                            onValueModified: panel.change("every_winter", value)
                        }
                    }
                    // If it is not done that day (TODO 15g, chores-routines §4.5, `X-SIOUL-TIGHT`), for a
                    // task that comes back: its turn waits (unsaid, as before), is skipped once its day
                    // is over, or adds up to the next time (its length grows; never days).
                    Label {
                        visible: panel.repeats
                        text: panel.sioul.text("task-tight-day")
                        color: panel.theme.muted
                        Layout.maximumWidth: 120
                        wrapMode: Text.Wrap
                        opacity: panel.keeps("tight") ? 1 : 0.45
                    }
                    PlainComboBox {
                        readonly property var choices: ["waits", "skips", "adds"]

                        objectName: "taskTight"
                        visible: panel.repeats
                        Layout.fillWidth: true
                        enabled: panel.canEdit && panel.keeps("tight")
                        opacity: panel.keeps("tight") ? 1 : 0.45
                        model: [panel.sioul.text("task-tight-day-waits"), panel.sioul.text("task-tight-day-skips"), panel.sioul.text("task-tight-day-adds")]
                        currentIndex: panel.edit ? Math.max(0, choices.indexOf(panel.edit.tight)) : 0
                        Accessible.name: panel.sioul.text("task-tight-day")
                        onActivated: index => panel.change("tight", choices[index])
                    }
                    // Not negotiable (« Non négociable », docs/tasks.md): kept, with its steps in their
                    // order, on its date asked and before its hour, whatever the day holds. A list that
                    // keeps no such mark (Google Tasks) greys it.
                    Switch {
                        id: firmSwitch

                        objectName: "taskNonNegotiable"
                        Layout.columnSpan: 2
                        enabled: panel.canEdit && panel.keeps("non_negotiable")
                        opacity: panel.keeps("non_negotiable") ? 1 : 0.45
                        text: panel.sioul.text("task-non-negotiable")
                        checked: panel.edit !== null && panel.edit.non_negotiable === true
                        onToggled: {
                            panel.change("non_negotiable", firmSwitch.checked)
                            firmSwitch.checked = Qt.binding(() => panel.edit !== null && panel.edit.non_negotiable === true)
                        }
                    }
                    // Someone in your care depends on it (docs/tasks.md, "Someone depends on it"): its
                    // reminders press until its list is all ticked. Yours to say, never guessed.
                    Switch {
                        id: dependantSwitch

                        objectName: "taskDependant"
                        Layout.columnSpan: 2
                        enabled: panel.canEdit && panel.keeps("dependant")
                        opacity: panel.keeps("dependant") ? 1 : 0.45
                        text: panel.sioul.text("task-dependant")
                        checked: panel.edit !== null && panel.edit.dependant === true
                        onToggled: {
                            panel.change("dependant", dependantSwitch.checked)
                            dependantSwitch.checked = Qt.binding(() => panel.edit !== null && panel.edit.dependant === true)
                        }
                    }
                    Label {
                        objectName: "taskDependantHelp"
                        Layout.columnSpan: 2
                        Layout.fillWidth: true
                        text: panel.sioul.text(dependantSwitch.checked && panel.edit !== null && !panel.edit.due ? "task-dependant-no-date" : "task-dependant-help")
                        wrapMode: Text.Wrap
                        font.pixelSize: 12
                        color: panel.theme.muted
                    }
                    // What it holds, or what it needs to hold: a date asked.
                    Label {
                        objectName: "taskNonNegotiableHelp"
                        Layout.columnSpan: 2
                        Layout.fillWidth: true
                        text: panel.sioul.text(firmSwitch.checked && panel.edit !== null && !panel.edit.due ? "task-non-negotiable-no-date" : "task-non-negotiable-help")
                        wrapMode: Text.Wrap
                        font.pixelSize: 12
                        color: panel.theme.muted
                    }
                }
            }
        }
    }

    // « + Detail »: the details the card does not show yet, a line each; chosen, it shows
    // on the card, ready to fill. Notes, when it has some, are written in place from here.
    Later {
        id: moreMenu

        sourceComponent: Component {
            SioulMenu {
                objectName: "taskMoreMenu"

                // A normal task's importance on a phone, where its pill is not shown.
                MenuItem {
                    objectName: "taskDetail:importance"
                    visible: !importancePill.visible && panel.canEdit && panel.keeps("priority")
                    height: visible ? implicitHeight : 0
                    text: panel.sioul.text("task-importance") + "…"
                    onTriggered: Qt.callLater(() => importanceMenu.now().popup(pills, 0, 0))
                }
                Repeater {
                    model: panel.detailLines

                    delegate: MenuItem {
                        required property string modelData

                        objectName: "taskDetail:" + modelData
                        visible: panel.offers(modelData)
                        height: visible ? implicitHeight : 0
                        text: modelData === "notes" && panel.has("notes") ? panel.sioul.text("card-notes-edit") : modelData === "busy" ? panel.sioul.text("busy-task") : modelData === "stepOf" ? panel.sioul.text("task-detail-step-of") : panel.sioul.text("task-detail-" + modelData)
                        onTriggered: panel.addDetail(modelData)
                    }
                }
                // How it comes back: in the editor of when, beside its date.
                MenuItem {
                    objectName: "taskDetail:repeat"
                    visible: !panel.repeats
                    height: visible ? implicitHeight : 0
                    text: panel.sioul.text("task-detail-repeat")
                    onTriggered: whenEditor.now().ask(whenPill)
                }
                // A task made a routine (« quand je veux », its rhythm given later), or a routine made
                // a plain task again: the same file (chores-routines §5.2, R6).
                MenuItem {
                    objectName: "taskMakeRoutine"
                    readonly property bool offered: !panel.making && panel.canEdit && !panel.comesBack
                    visible: offered
                    height: visible ? implicitHeight : 0
                    text: panel.sioul.text("routine-make")
                    onTriggered: panel.change("rhythm", "when-wanted")
                }
                // « Moves on by itself » (`play_auto`): ▶'s next step starts when a step's time is up (review 24 R24-17).
                MenuItem {
                    objectName: "taskPlayAuto"
                    readonly property bool offered: !panel.making && panel.canEdit && panel.comesBack && panel.edit !== null
                    visible: offered
                    height: visible ? implicitHeight : 0
                    checkable: true
                    checked: panel.edit !== null && panel.edit.play_auto === true
                    text: panel.sioul.text("routine-play-auto")
                    onTriggered: panel.change("play_auto", checked)
                }
                MenuItem {
                    objectName: "taskMakePlain"
                    readonly property bool offered: !panel.making && panel.canEdit && panel.comesBack
                    visible: offered
                    height: visible ? implicitHeight : 0
                    text: panel.sioul.text("routine-make-plain")
                    onTriggered: {
                        if ((panel.edit.repeat || "") !== "")
                            panel.change("repeat", "")
                        panel.change("rhythm", "fixed")
                    }
                }
            }
        }
    }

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

    // A step's menu (a right click, a long press), made the first time: its
    // card, or one place earlier or later among its task's steps.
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
                            panel.goTo(stepActions.step.uid)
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
                // Time spent on it without the timer: the same form as its own card's.
                MenuItem {
                    objectName: "stepNoteTime"
                    enabled: stepActions.step !== null && !stepActions.step.read_only
                    text: panel.theme.plain(panel.sioul.text("task-note-time"))
                    onTriggered: panel.window.openCard({ kind: "time", making: true, fill: { task: stepActions.step.uid, minutes: 30 } }, true)
                }
                MenuSeparator {}
                // Steps of its own, opened with the line to add them (docs/tasks.md, "Composed tasks").
                MenuItem {
                    objectName: "stepBreakDown"
                    enabled: stepActions.step !== null && !stepActions.step.read_only
                    text: panel.sioul.text("task-break-down")
                    onTriggered: {
                        panel.goTo(stepActions.step.uid)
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
                readonly property bool ready: /[0-9]/.test(timeField.text) && dayField.date !== "" && dayField.settled()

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
                    if (!panel.hourReads(timeField.said())) {
                        doAtForm.problem = timeField.refusal() || panel.sioul.text("dose-time-wrong")
                        return
                    }
                    const problem = panel.sioul.pinTask(panel.uid, dayField.date + "T" + timeField.said(), doAtForm.shown[Math.max(0, lengthField.currentIndex)])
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

                header: DialogHead {
                    sioul: panel.sioul
                    theme: panel.theme
                    title: doAtForm.title
                    closes: false
                }

                contentItem: ScrollView {
                    id: doAtFormScroll

                    contentWidth: availableWidth
                    clip: true

                    ColumnLayout {
                        width: doAtFormScroll.availableWidth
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
                                exact: true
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
                    }
                }

                footer: DialogFoot {
                    sioul: panel.sioul
                    theme: panel.theme
                    mainText: panel.sioul.text("task-do-at-save")
                    mainEnabled: doAtForm.ready
                    onAccepted: doAtForm.save()
                    onRejected: doAtForm.close()
                }
            }
        }
    }
}
