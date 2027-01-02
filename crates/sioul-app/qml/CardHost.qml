// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The card host (the unified agenda, part 3): every object's card where you
// are, one host per window, beside the page on a computer (over its right
// part where the page would lose its room), the whole page on a phone. It
// opens by a reference that every row carries (`window.openCard(ref)`: its
// kind, its source's key and start or date, its task), and holds one card
// per kind, each made the first time it is needed (on a phone, an
// appointment's and a meal's unloaded once closed): an appointment's
// (EventCard), a task's (the window's one TaskPanel: a step, a time block
// and a task done open their task), a meal's, a nap's or the night's
// (NeedCard), a date asked's (DatedCard; a task's date opens its task), a call's (CallCard),
// a text's (TextCard), a dose's (DoseCard: the doses due at one minute, marked there; Health a link away),
// and every other type's one side card (ThingCard: a project, a paper… as `thingKinds` says, side cards 2026-12-23).
// It keeps the cards you came from, each opened from the one before (`follow`,
// `back`); Back and Escape close it first, and on a phone a place opened
// closes it (`leave`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

Item {
    id: host

    required property var sioul
    required property var theme
    required property var window

    // The card open: {card: "event" | "task" | "need" | "dated" | "call" | "text" | "dose" | "thing", kind, srcKey,
    // srcStart, srcDate, owner, date, itemId, title, when, at, until, certainty, making,
    // keys (a dose's: those due at its minute)}; else null.
    property var ref: null
    // The card it was opened from: Back goes there; and those before it, the oldest first.
    property var previous: null
    property var older: []
    readonly property bool open: host.ref !== null
    readonly property string kind: host.open ? host.ref.card : ""
    // The guide's section about the card open (docs/manual.md): on a phone, the window's bar's « ? ».
    readonly property string manual: {
        const card = host.shownCard()
        return card !== null && card.manual ? card.manual : ""
    }
    // As wide as the card reads, one width for every kind (card-unity, the real profile's review of
    // 24 December 2026: 572 points for a task, 519 for an event or a paper): about seventy
    // characters of the body's font, as the task's card says (TaskPanel.qml, `naturalWidth`).
    readonly property real naturalWidth: Math.ceil(70 * cardBody.averageCharacterWidth) + 2 * host.theme.cardPadding + 12

    // The window's font, as a card's controls inherit it (SioulWindow.qml).
    FontMetrics {
        id: cardBody

        font: host.window && host.window.font !== undefined ? host.window.font : Application.font
    }
    // The kinds' cards made so far (on a phone, an appointment's and a meal's unloaded once closed).
    property var made: ({})
    readonly property var taskPanel: taskLoader.item
    readonly property EventCard eventCard: eventLoader.item as EventCard
    readonly property NeedCard needCard: needLoader.item as NeedCard
    readonly property DatedCard datedCard: datedLoader.item as DatedCard
    readonly property DoseCard doseCard: doseLoader.item as DoseCard
    readonly property ThingCard thingCard: thingLoader.item as ThingCard
    // The types whose card is the one side card (ThingCard.qml), as `things::MOVED` says them.
    readonly property var thingKinds: ["project", "contract", "supply", "paper", "budget", "time", "routine", "movement", "site", "bookmark", "client", "person", "contact"]
    // A card naming health is open (a dose's, a prescription's date, an errand's task): the
    // phone's Recents keep Sioul's picture out meanwhile (RecentsGuard.qml, main.qml).
    readonly property bool healthShown: host.open && (host.ref.card === "dose"
        || (host.ref.card === "dated" && ["prescription-ends", "runs-out"].indexOf(host.ref.datedKind) >= 0)
        || (host.ref.card === "task" && typeof host.sioul.isErrand === "function" && host.sioul.isErrand(host.ref.owner || "")))
    // What you typed in a card's form closed without Save, by thing, until you save or cancel.
    readonly property QtObject keeper: QtObject {
        property var forms: ({})
    }
    // The acts a card asked and was put away before their answer (a phone unloads a closed
    // card: DatedCard.qml, an office's hours in OpeningHours.qml), by token: each answer said
    // here, its problem (or error) in the status line, else a date's or a person's lets the
    // agenda's marks follow (review 81 R81-N3).
    property var leftActs: ({})
    function actsLeft(tokens) {
        const left = Object.assign({}, host.leftActs)
        tokens.forEach(token => left[token] = true)
        host.leftActs = left
    }
    readonly property Connections leftHeard: Connections {
        target: host.sioul
        ignoreUnknownSignals: true

        function onThingWritten(token, answer) {
            if (!Object.prototype.hasOwnProperty.call(host.leftActs, token))
                return
            const left = Object.assign({}, host.leftActs)
            delete left[token]
            host.leftActs = left
            const read = JSON.parse(answer || "{}")
            const problem = read.problem || read.error || ""
            if (problem !== "")
                host.sioul.status = problem
            else if (read.kind === "dated" || read.kind === "person")
                host.window.agendaAgain()
        }
    }
    // What a task's card offers to choose from (`taskCardChoices`).
    property var choices: ({ projects: [], kinds: [], categories: [] })

    // An event's file and the time a reminder named ("…/yoga.ics#1793520000",
    // `remind::event_time`): {key, start}; the file alone, start 0 (its next time).
    function eventTime(key) {
        const named = /^(.*)#(\d+)$/.exec(key || "")
        return named ? { key: named[1], start: Number(named[2]) } : { key: key || "", start: 0 }
    }

    // The card a reference opens, by its kind; "" for none here.
    function cardOf(ref) {
        // Every type moved to the one side card (side cards, 23 December 2026): by its id, or new.
        if (host.thingKinds.indexOf(ref.kind) >= 0)
            return (ref.itemId || ref.srcKey || ref.key || "") !== "" || ref.making === true ? "thing" : ""
        // A leg (part E) is an event of its own: its card says what it is to its appointment.
        if (ref.kind === "event" || ref.kind === "leg" || (ref.kind === "block" && (ref.owner || "") === ""))
            return "event"
        if (ref.kind === "task" || ref.kind === "step" || ref.kind === "block" || ref.kind === "done")
            return (ref.owner || "") !== "" || ref.making === true ? "task" : ""
        if (ref.kind === "meal" || ref.kind === "nap" || ref.kind === "night")
            return "need"
        // A date asked: a task's opens its task; the others their dated card.
        if (ref.kind === "dated")
            return ref.datedKind === "task" ? ((ref.owner || "") !== "" ? "task" : "") : ((ref.datedKind || "") !== "" && (ref.srcKey || ref.key || "") !== "" ? "dated" : "")
        // A call of a phone, by its address (CallCard.qml).
        if (ref.kind === "call")
            return (ref.srcKey || ref.key || "") !== "" ? "call" : ""
        // A text of a phone, by its address (TextCard.qml).
        if (ref.kind === "text")
            return (ref.srcKey || ref.key || "") !== "" ? "text" : ""
        // A dose, by its day and the doses due at its minute (DoseCard.qml).
        if (ref.kind === "dose")
            return (ref.date || ref.srcDate || "") !== "" && host.keysOf(ref).length > 0 ? "dose" : ""
        return ""
    }

    // A dose's keys: all those due at its minute (`keys`, an array or its JSON), else its one key.
    function keysOf(ref) {
        let keys = ref.keys
        if (typeof keys === "string") {
            try {
                keys = JSON.parse(keys)
            } catch (broken) {
                keys = []
            }
        }
        const out = []
        for (let i = 0; keys && i < (keys.length || 0); i++) {
            if (typeof keys[i] === "string" && keys[i] !== "")
                out.push(keys[i])
        }
        return out.length > 0 ? out : (ref.srcKey || "") !== "" ? [ref.srcKey] : []
    }

    // A plain copy of what the card needs (a timeline's row is a live model row).
    function copyOf(ref, card) {
        return {
            card: card,
            kind: ref.kind || "",
            srcKey: ref.srcKey || ref.key || "",
            srcStart: ref.srcStart || ref.start || 0,
            srcDate: ref.srcDate || ref.date || "",
            owner: ref.owner || "",
            date: ref.date || "",
            itemId: ref.itemId || "",
            title: ref.title || "",
            when: ref.when || "",
            at: ref.at || 0,
            certainty: ref.certainty || "",
            datedKind: ref.datedKind || "",
            making: ref.making === true,
            fill: ref.fill || null,
            details: ref.details === true,
            // A bookmark's capture to read at once (the capture bar's « Lire »).
            read: ref.read || "",
            // A supply's code read from the Stocks page, for its block ({read, lookUp, made}).
            code: ref.code || null,
            // A new one's stand-in chooser first (a file's bookmark: "file").
            choose: ref.choose || "",
            keys: ref.kind === "dose" ? host.keysOf(ref) : []
        }
    }

    // Opened from a page: the card shown, nothing kept behind it.
    function show(ref) {
        return host.place(ref, false)
    }

    // Opened from a card (its task, its appointment): the one it came from kept.
    function follow(ref) {
        return host.place(ref, host.open)
    }

    function sameThing(a, b) {
        const named = ref => JSON.stringify([ref.card, ref.card === "thing" ? ref.kind : "", ref.datedKind, ref.owner, ref.srcKey, ref.srcKey !== "" ? "" : ref.itemId, ref.srcDate, ref.keys])
        return !b.making && named(a) === named(b) && (a.srcStart === b.srcStart || !a.srcStart || !b.srcStart)
    }

    function place(ref, keep) {
        const card = host.cardOf(ref)
        if (card === "")
            return false
        host.leaveTask()
        // A new thing's form is no card to go back to, nor is the very thing opened again (its
        // reminder tapped over it): what was behind them stays behind.
        if (!(keep && (host.ref.making === true || host.sameThing(host.ref, host.copyOf(ref, card))))) {
            host.older = keep && host.previous !== null ? host.older.concat([host.previous]).slice(-20) : []
            host.previous = keep ? host.ref : null
        }
        const made = Object.assign({}, host.made)
        made[card] = true
        // A phone keeps the card shown and the one Back goes to, no other; but
        // the task's card, once made, as the Tasks page kept its panel (made
        // again, some 700 items, at every tap on a step: review of 590eb18, later 1).
        if (host.window.compact) {
            for (const other of ["event", "need", "dated", "call", "text", "dose", "thing"]) {
                if (other !== card && (host.previous === null || host.previous.card !== other))
                    made[other] = false
            }
        }
        host.made = made
        if (card === "task")
            taskLoader.make()
        host.opened++
        host.ref = host.copyOf(ref, card)
        if (card === "task")
            host.readChoices()
        return true
    }

    // The side card shows the thing the reference names, or a new one of its type.
    function thingFollows() {
        Qt.callLater(() => {
            if (host.ref === null || host.ref.card !== "thing" || !host.thingCard)
                return
            // Once for each opening: a reference renamed, or followed by the card itself, keeps it.
            if (host.thingCard.openedAt === host.opened)
                return
            host.thingCard.openedAt = host.opened
            // A new one's chooser first, for what stands in for its asked field (a file's
            // bookmark from the Bookmarks page): taken once, as its card shows (set before it is
            // asked: its answer may come at once).
            host.thingCard.chooseAsked = host.ref.making ? host.ref.choose || "" : ""
            if (host.ref.making)
                host.thingCard.startNew(host.ref.kind, host.ref.fill || ({}), host.ref.details === true)
            else if (host.thingCard.kind !== host.ref.kind || host.thingCard.thingId !== (host.ref.itemId || host.ref.srcKey) || host.thingCard.making)
                host.thingCard.show(host.ref.kind, host.ref.itemId || host.ref.srcKey, host.ref.details === true)
            // The same thing opened again: every field shown as this opening asks (the
            // inventory's), never as the last one left it.
            else
                host.thingCard.allDetails = host.ref.details === true
            // A bookmark's capture to read as it opens (« Lire »), asked again at each opening.
            host.thingCard.readAsked = ""
            host.thingCard.readAsked = host.ref.read || ""
            // A supply's code read from the Stocks page, taken by its block once it shows; given
            // once: Back to this card (the same ref) offers it no more (review 85 R85-3).
            host.thingCard.codeAsked = null
            host.thingCard.codeAsked = host.ref.code || null
            if (host.ref.code)
                host.ref.code = null
        })
    }

    // « Un paiement… » from a message, a letter or a text: the new movement's fill from what
    // `paymentFrom` read (`payment`): who as its title, its source as its tie, and the amount,
    // the day and the budget it gives (main.qml's `askPayment`).
    function paymentFill(payment) {
        const p = payment || ({})
        const fill = { title: p.label || "", tie: p.source || "" }
        if (p.amount)
            fill.amount = p.amount
        if (p.day)
            fill.day = p.day
        if (p.budget)
            fill.budgets = p.budget
        return fill
    }

    // A new thing's side card where you are (side cards §2.3): `kind` one of `thingKinds`;
    // `fill` its title, a tie (`tie`), its fields; `details` every field shown at once.
    // `code`: a supply's code read from the Stocks page, its block's once it is made.
    function startNew(kind, fill, details, code) {
        return host.place({ kind: kind, making: true, fill: fill || ({}), details: details === true, code: code || null }, false)
    }

    // Each opening counted: a card's late answer is for the one it was asked of.
    property int opened: 0

    // Its kind's own words for the head, once its card read them: Back's "‹ Doctor", the agenda's outline.
    // (After the read that asked it: never while a card's own bindings are being made;
    // and only for the card still open, never one opened since.)
    function named(itemId, title) {
        Qt.callLater(host.rename, host.opened, itemId, title)
    }

    function rename(opened, itemId, title) {
        if (!host.open || opened !== host.opened)
            return
        if ((itemId !== "" && host.ref.itemId !== itemId) || (title !== "" && host.ref.title !== title))
            host.ref = Object.assign({}, host.ref, itemId !== "" ? { itemId: itemId } : {}, title !== "" ? { title: title } : {})
    }

    // Back: to the card it came from, else closed. A task's card being written in
    // (its title, its notes) goes back to reading first, saved.
    function back() {
        if (host.kind === "task" && host.taskPanel && host.taskPanel.stepBack())
            return
        if (host.kind === "event" && host.eventCard && host.eventCard.stepBack())
            return
        if (host.kind === "thing" && host.thingCard && host.thingCard.stepBack())
            return
        if (host.previous !== null) {
            host.leaveTask()
            host.opened++
            const shown = host.previous
            // A phone made the cards further behind go (`place`).
            if (host.made[shown.card] !== true)
                host.made = Object.assign({}, host.made, { [shown.card]: true })
            host.ref = shown
            host.previous = host.older.length > 0 ? host.older[host.older.length - 1] : null
            host.older = host.older.slice(0, -1)
        } else {
            host.close()
        }
    }

    function close() {
        host.leaveTask()
        const was = host.kind
        host.opened++
        host.ref = null
        host.previous = null
        host.older = []
        // A phone keeps what is shown only: the card made again at its next
        // opening; the task's card kept once made (`place`).
        if (host.window.compact && was !== "" && was !== "task") {
            const made = Object.assign({}, host.made)
            made[was] = false
            host.made = made
        }
    }

    // The page changes under the card, or a place opens (a message, a note, a
    // contact, a project): on a phone, where the card covers the page, it
    // closes, so that what opens shows; on a computer it stays beside the page
    // (review of 590eb18, M3).
    function leave() {
        if (host.window.compact && host.open) {
            host.leftRef = host.ref
            Qt.callLater(() => host.leftRef = null)
            host.close()
        }
    }
    // The card a place's opening just closed (`leave`), for the message opener's
    // Back (main.qml, `openMail`): the card shown again; gone at the next turn.
    property var leftRef: null

    // The card shown, null for none (or not made yet).
    function shownCard() {
        const place = { task: taskLoader, event: eventLoader, need: needLoader, dated: datedLoader, dose: doseLoader, thing: thingLoader, call: callLoader, text: textLoader }[host.kind]
        return place && place.item ? place.item : null
    }

    // The task's card left (another card, another task, Back, closed): a new
    // task's form with a title typed makes the task first; a task's field being
    // typed in is saved first.
    function leaveTask() {
        // First, for every kind: what is typed and what is open over the card, while it still shows
        // its thing (TypingEnds.qml).
        const shown = host.shownCard()
        if (shown !== null && typeof shown.endTyping === "function")
            shown.endTyping()
        // An appointment's title or notes being written: saved first, for the event shown.
        if (host.ref !== null && host.ref.card === "event" && host.eventCard)
            host.eventCard.leave()
        // A new thing with a title typed: made as the card is left; a title being typed, kept.
        if (host.ref !== null && host.ref.card === "thing" && host.thingCard)
            host.thingCard.leave()
        if (host.ref === null || host.ref.card !== "task" || !host.taskPanel)
            return
        if (host.ref.making)
            host.taskPanel.leave()
        else
            host.taskPanel.leaveTask()
    }

    // A new task's full form, its title first; from `source` (a card's Add ▾ ▸ A task), its tie given.
    function startNewTask(source) {
        host.place({ kind: "task", making: true }, false)
        const problem = host.taskPanel.startNew(source || null)
        if (problem !== "") {
            host.close()
            host.sioul.status = problem
        }
        return problem
    }

    // A new routine: a new task's card, back « quand je veux » until its rhythm is said.
    function startNewRoutine() {
        const problem = host.startNewTask(null)
        if (problem === "")
            host.taskPanel.change("rhythm", "when-wanted")
        return problem
    }

    // A new event's card (creation design §2), where you are, its times preset: `asked`
    // {day, hour, minutes, calendar}, or {start, end, all_day} given whole (a drag over hours);
    // `title`, `notes` and a tie (`tie`, an address) given when it comes from something.
    function startNewEvent(asked) {
        host.place({ kind: "event", making: true, title: "" }, false)
        if (host.eventCard)
            host.eventCard.startNew(asked || ({}))
    }

    // The task card shows the task the reference names (set, not bound: the
    // card goes to another task by itself, its bigger task, a step).
    // (By the reference itself: `kind`, bound to it, may not have followed yet.)
    function taskFollows() {
        if (host.ref !== null && host.ref.card === "task" && host.taskPanel && !host.ref.making && host.taskPanel.uid !== host.ref.owner)
            host.taskPanel.uid = host.ref.owner
    }

    onRefChanged: {
        host.taskFollows()
        host.thingFollows()
    }

    // An appointment's menu (a right click, a long press), from any view.
    function eventMenu(ref) {
        eventMenuLater.now().ask(host.copyOf(ref, "event"))
    }

    // A meal's, a nap's or the night's menu, from any view: that day's change, or its form in its card.
    function needMenu(ref) {
        const read = JSON.parse(host.sioul.needItem(ref.srcDate || ref.date || "", ref.srcKey || "") || "{}")
        if (!read.item)
            return
        const menu = needMenuLater.now()
        menu.ref = host.copyOf(ref, "need")
        menu.later = read.later || 15
        const alarmOnly = read.past && read.item.kind === "sleep" && read.item.alarm_open === true && (read.item.alarm || "") !== ""
        if ((read.past || read.item.past) && !alarmOnly)
            return
        menu.show(read, read.item, null, alarmOnly)
    }

    // A meal or a nap had already, today, before its time (its menu's or its card's "Had it"):
    // at `from` ("11:40"), or ending now when "" (`hadNeed`); watched on the agenda's timeline
    // as a move is, the tasks moved around it said.
    function hadNeed(date, key, kind, from) {
        const problem = host.sioul.hadNeed(JSON.stringify({ date: date, key: key, from: from }))
        if (problem !== "") {
            host.sioul.status = problem
            return
        }
        if (typeof host.window.watchMoved === "function")
            host.window.watchMoved({ srcDate: date, srcKey: key, kind: kind })
    }

    // "Had it at…": its time picked in two taps (HadAt.qml), then had then.
    function askHadAt(date, key, kind, name) {
        const ms = Date.now()
        const wall = new Date(ms + (typeof host.sioul.zoneOffset === "function" ? host.sioul.zoneOffset(ms / 1000) + new Date(ms).getTimezoneOffset() * 60000 : 0))
        // Made the first time only: a component, not an object more in every host.
        if (host.hadAt === null)
            host.hadAt = hadAtMade.createObject(host)
        const popup = host.hadAt
        popup.asked = { date: date, key: key, kind: kind }
        popup.ask(name, wall.getHours() * 60 + wall.getMinutes())
    }

    // For the window's pictures: the meal's menu, once asked.
    function needMenuNow() {
        return needMenuLater.item
    }

    function readChoices() {
        const read = JSON.parse(host.sioul.taskCardChoices() || "{}")
        host.choices = { projects: read.projects || [], kinds: read.kinds || [], categories: read.categories || [] }
        if (host.taskPanel) {
            host.taskPanel.projects = host.choices.projects
            host.taskPanel.kinds = host.choices.kinds
            host.taskPanel.categories = host.choices.categories
        }
    }

    Connections {
        target: host.sioul

        function onTasksChanged() {
            if (host.kind === "task")
                host.readChoices()
        }
    }

    // The card's ground: the window's colour, a line on its left where it meets the page.
    Rectangle {
        anchors.fill: parent
        color: host.theme.background
    }
    Rectangle {
        visible: !host.window.compact
        width: 1
        height: parent.height
        color: host.theme.line
    }

    // Where the card stands: a step's place in the plan, a block's pin; before its task.
    Label {
        id: placeLine

        objectName: "cardPlace"
        readonly property string day: host.open && host.ref.at > 0 ? new Date(host.ref.at * 1000 + (typeof host.sioul.zoneOffset === "function" ? host.sioul.zoneOffset(host.ref.at) + new Date(host.ref.at * 1000).getTimezoneOffset() * 60000 : 0)).toLocaleDateString(Qt.locale(host.sioul.text("qt-locale")), "dddd d MMMM") + ", " + host.ref.when : ""

        visible: host.kind === "task" && placeLine.text !== ""
        x: host.theme.gap
        y: host.theme.gap
        width: parent.width - 2 * host.theme.gap
        text: !host.open || placeLine.day === "" ? "" : host.ref.kind === "block" || host.ref.certainty === "held" ? host.sioul.textWith("card-pinned", "when", placeLine.day) : host.ref.kind === "step" ? host.sioul.textWith("card-plan-places", "when", placeLine.day) : ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: host.theme.muted
    }

    Loader {
        id: eventLoader

        anchors.fill: parent
        // No margin around the card (the cards' one frame, 16 December 2026): the ground and the line are the place's.
        anchors.margins: 0
        active: host.made.event === true
        visible: host.kind === "event"

        sourceComponent: Component {
            EventCard {
                sioul: host.sioul
                theme: host.theme
                window: host.window
                host: host
                key: host.kind === "event" ? host.ref.srcKey : ""
                start: host.kind === "event" ? host.ref.srcStart : 0
            }
        }
    }

    // The window's one task card (TaskPanel.qml), made the first time a task's card
    // opens; loaded by its file, so that the host itself never needs the window's
    // own types, which the task card imports (the QML tests load the host alone).
    Loader {
        id: taskLoader

        function make() {
            if (taskLoader.status === Loader.Null)
                taskLoader.setSource("TaskPanel.qml", { theme: host.theme, sioul: host.sioul, window: host.window, projects: host.choices.projects, kinds: host.choices.kinds, categories: host.choices.categories })
        }

        anchors.fill: parent
        anchors.topMargin: placeLine.visible ? placeLine.height + 2 * host.theme.gap : 0
        visible: host.kind === "task"
        onLoaded: {
            const panel = taskLoader.item
            panel.closed.connect(host.close)
            // « ‹ Tasks », or the card it came from: Back.
            panel.backAsked.connect(host.back)
            panel.backTitle = Qt.binding(() => host.previous !== null ? host.previous.title || "" : "")
            // Started at once, or why not said on the card itself.
            panel.focusRequested.connect((uid, minutes) => panel.focusSaid(host.sioul.focusStart(uid, minutes)))
            // The form's title given: the task made goes on in its card, unless it was being closed.
            panel.made.connect(uid => {
                if (host.ref !== null && host.ref.card === "task" && host.ref.making)
                    host.ref = Object.assign({}, host.ref, { owner: uid, making: false })
            })
            // A new task not made (its list gone): its form again, its fields kept, a list to choose.
            panel.remakeAsked.connect(edit => {
                if (host.startNewTask(null) === "")
                    host.taskPanel.restoreEdit(edit)
            })
            // Gone to another task by itself (its bigger task, a step, what it waits for): the reference follows.
            panel.uidChanged.connect(() => {
                if (host.ref !== null && host.ref.card === "task" && panel.uid !== "" && panel.uid !== host.ref.owner)
                    host.ref = Object.assign({}, host.ref, { owner: panel.uid, title: "", kind: "task", at: 0 })
            })
            host.taskFollows()
        }
    }

    Later {
        id: eventMenuLater

        sourceComponent: Component {
            EventMenu {
                sioul: host.sioul
                window: host.window
                host: host
            }
        }
    }

    Later {
        id: needMenuLater

        sourceComponent: Component {
            NeedMenu {
                id: needMenuForm

                property var ref: null

                sioul: host.sioul
                theme: host.theme
                onActed: action => {
                    const problem = host.sioul.changeNeed(JSON.stringify({ date: needMenuForm.day.date, key: needMenuForm.item.key, action: action }))
                    if (problem !== "")
                        host.sioul.status = problem
                }
                onFormAsked: mode => {
                    host.show(needMenuForm.ref)
                    if (host.needCard)
                        host.needCard.edit(mode)
                }
                onHadAsked: at => {
                    const kind = needMenuForm.item.kind === "sleep" ? "night" : needMenuForm.item.kind
                    if (at === "pick")
                        host.askHadAt(needMenuForm.day.date, needMenuForm.item.key, kind, needMenuForm.item.name)
                    else
                        host.hadNeed(needMenuForm.day.date, needMenuForm.item.key, kind, "")
                }
                onCookAsked: cookLater.now().ask(needMenuForm.day.date, needMenuForm.item.key, needMenuForm.item.name)
            }
        }
    }

    // « Cuisiner… » from a meal's menu: made the first time it is asked.
    Later {
        id: cookLater

        sourceComponent: Component {
            CookForm {
                sioul: host.sioul
                theme: host.theme
            }
        }
    }

    // "Had it at…": made the first time it is asked (`askHadAt`).
    property var hadAt: null

    Component {
        id: hadAtMade

        HadAt {
            property var asked: null

            sioul: host.sioul
            theme: host.theme
            onPicked: time => host.hadNeed(asked.date, asked.key, asked.kind, time)
        }
    }

    Loader {
        id: datedLoader

        anchors.fill: parent
        // No margin around the card (the cards' one frame, 16 December 2026): the ground and the line are the place's.
        anchors.margins: 0
        active: host.made.dated === true
        visible: host.kind === "dated"

        sourceComponent: Component {
            DatedCard {
                sioul: host.sioul
                theme: host.theme
                window: host.window
                host: host
                kind: host.kind === "dated" ? host.ref.datedKind : ""
                key: host.kind === "dated" ? host.ref.srcKey : ""
            }
        }
    }

    Loader {
        id: callLoader

        anchors.fill: parent
        // No margin around the card (the cards' one frame, 16 December 2026): the ground and the line are the place's.
        anchors.margins: 0
        active: host.made.call === true
        visible: host.kind === "call"

        sourceComponent: Component {
            CallCard {
                sioul: host.sioul
                theme: host.theme
                window: host.window
                host: host
                address: host.kind === "call" ? host.ref.srcKey : ""
            }
        }
    }

    Loader {
        id: textLoader

        anchors.fill: parent
        // No margin around the card (the cards' one frame, 16 December 2026): the ground and the line are the place's.
        anchors.margins: 0
        active: host.made.text === true
        visible: host.kind === "text"

        sourceComponent: Component {
            TextCard {
                sioul: host.sioul
                theme: host.theme
                window: host.window
                host: host
                address: host.kind === "text" ? host.ref.srcKey : ""
            }
        }
    }

    Loader {
        id: doseLoader

        anchors.fill: parent
        // No margin around the card (the cards' one frame, 16 December 2026): the ground and the line are the place's.
        anchors.margins: 0
        active: host.made.dose === true
        visible: host.kind === "dose"

        sourceComponent: Component {
            DoseCard {
                sioul: host.sioul
                theme: host.theme
                window: host.window
                host: host
                date: host.kind === "dose" ? host.ref.srcDate || host.ref.date : ""
                keys: host.kind === "dose" ? host.ref.keys : []
                at: host.kind === "dose" ? host.ref.when : ""
            }
        }
    }

    // Every other type's one side card (ThingCard.qml), made the first time one opens.
    Loader {
        id: thingLoader

        anchors.fill: parent
        anchors.margins: 0
        active: host.made.thing === true
        visible: host.kind === "thing"
        onLoaded: host.thingFollows()

        sourceComponent: Component {
            ThingCard {
                sioul: host.sioul
                theme: host.theme
                window: host.window
                host: host
            }
        }
    }

    Loader {
        id: needLoader

        anchors.fill: parent
        // No margin around the card (the cards' one frame, 16 December 2026): the ground and the line are the place's.
        anchors.margins: 0
        active: host.made.need === true
        visible: host.kind === "need"

        sourceComponent: Component {
            NeedCard {
                sioul: host.sioul
                theme: host.theme
                window: host.window
                host: host
                date: host.kind === "need" ? host.ref.srcDate || host.ref.date : ""
                key: host.kind === "need" ? host.ref.srcKey : ""
            }
        }
    }
}
