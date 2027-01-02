// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// An appointment's card, where you are, on the task card's anatomy (the event
// card's design of 17 December 2026, docs/qt-quick.md): the bar with what is
// done with it, its title, then two rows of pills, what files it (its agenda,
// its domain, its category, its state when it is not « Confirmé ») and its
// time, then what is its own (its repeat, its place, its guests, « + »). Each
// pill edits itself under it; one with no frame is not changed here, and a
// press shows its whole value and why. Then what it says of itself, what to
// do before it, its notes, written in place (CardNotes.qml), the details it
// has, its first three ties, and the links' bar.
//
// A new event opens as this same card (creation design §2, `startNew`): its
// times preset, its title a field; every pill and every line of « + » works,
// each change held on the card, and Enter in the title (or the card left with
// a title) makes it with all of them in one order (`makeEvent`), off the
// window's thread; from then on it is the event's card. The form over the
// window stays for an event with guests (« Invités… »), which takes what was
// typed here.
//
// Read whole, off the window's thread (`ask("event-card")`); each change is
// one order of one field, written off it too (`changeEvent`), shown at once,
// and the event read again once it ended (`eventWritten`). A meeting someone
// else organizes keeps its organizer's fields; one you organize opens its
// form for them, so that its guests are told once. A time block of a task
// known here says the task it is, and opens it. Gone, or its deletion
// waiting for "Undo": it says so, and offers nothing.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

CardFrame {
    // The type's word on the bar (the cards' one frame, 16 December 2026).
    typeKind: "event"
    id: card

    required property var window
    // Its file and the time asked (Unix seconds); 0: the next time it comes.
    property string key: ""
    property real start: 0
    // What `eventCard` read: {id, key, uid, start, end, summary, when, before,
    // after, location, categories, calendar, color, recurring, cancelled, tentative,
    // read_only, with_others, task, list, notes, organizer, attendees, why}.
    property var event: null
    readonly property bool there: card.event !== null && card.event.key !== undefined
    readonly property bool isTask: card.there && (card.event.task || "") !== ""
    readonly property bool narrow: card.width < 480
    // When it is reminded, and its own choice: {line, remind, writable}.
    property var reminder: ({})
    property var reminds: []
    // « Trouver un moment… »: the other people with an agenda here (`find_time`), each ticked
    // when the event names them among its people (review 29 R29-7: by their cards' addresses,
    // as the people change in the form); nobody named: no line.
    property var findAll: []
    readonly property var eventPeople: card.event && card.event.people ? card.event.people : []
    readonly property var findPeople: card.findAll.map(p => Object.assign({}, p, { on: (p.addresses || []).some(a => card.eventPeople.some(q => !q.you && String(q.address || "").toLowerCase() === a)) }))
    // A work thing is searched inside work hours first (its domain work alone).
    readonly property bool findForWork: card.event !== null && String(card.event.area || "") === "work"
    // Its form's fields, the agendas it can go to, the categories in use, the reminder's choices.
    property var form: null
    property var calendars: []
    property var categories: []
    // The details asked in « + », shown until the card goes to another event.
    property var added: ({})
    // Its notes being written in place.
    property bool editing: false
    // Orders on their way, by the event's file: while one is, the card keeps what was asked.
    property var waits: ({})
    // The event being made a task, asked about first.
    property string converting: ""

    // A new event, before its title makes it (creation design §2): its title as typed, the
    // card's orders held until it is made (its category, its state, its tasks before it…), the
    // ties « Lier à… » held ({uri, title, kind}), and once asked, the order's token and the
    // host's opening it was asked in (the card then follows the event made, unless left).
    // (`making` is the frame's own: CardFrame.qml.)
    property string typedTitle: ""
    property var heldOrders: []
    // Orders given once the make was asked, while the event is on its way: sent as the made
    // event's own changes (review 9 R9-9), held again if it is not made.
    property var lateOrders: []
    property var heldTies: []
    property string makingToken: ""
    property int makingOpened: -1
    // What it was opened with: {day, hour, minutes, calendar, start, end, all_day, title, notes, tie}.
    property var newAsked: null
    // Its first answer taken: later ones (a time or an agenda changed) give their times alone.
    property bool newRead: false
    // Enter pressed before the new event's form was read: made as soon as it is (review 9 N9-a).
    property bool makeAsked: false
    // Its map, once Map was pressed: {lat, lon} found, "asking", "missing", or "" not asked.
    property var point: null
    property string mapState: ""
    // "To draw the map, the address goes to OpenStreetMap's servers.", the first time only.
    property string mapSaid: ""

    // Map pressed: its point from its own GEO or the places kept, else asked of
    // OpenStreetMap's geocoder once (`locatePlace`); the map drawn when it is known.
    function showMap() {
        if (!card.there || card.event.location === "")
            return
        if (card.mapSaid === "" && card.sioul.firstTime("map"))
            card.mapSaid = card.sioul.text("map-said")
        card.readPoint(true)
        // Its map shows in its place's popup, opened here when it was asked from elsewhere.
        if (!placeEditor.shown)
            placeEditor.now().ask(placePill)
    }

    // Its point as known now; `ask`: asked of the geocoder when it is not.
    function readPoint(ask) {
        const found = JSON.parse(card.sioul.eventPoint(card.event.geo || "", card.placeWords) || "{}")
        if (found.lat !== undefined) {
            card.point = { lat: found.lat, lon: found.lon }
            card.mapState = "found"
        } else if (found.asked) {
            card.mapState = "missing"
        } else if (ask) {
            card.mapState = "asking"
            card.said(card.sioul.locatePlace(card.placeWords))
        }
    }

    // The way there (Directions.qml, shared with a contact's addresses).
    readonly property Directions way: Directions {
        sioul: card.sioul
    }

    // Acts whose answer the card waits for, made off the window's thread (ActsOff.qml).
    readonly property ActsOff actsOff: ActsOff {
        sioul: card.sioul
    }

    // The way there, for `os` (Qt.platform.os): {geo, page} (`Directions.uris`).
    function directionsOf(point, place, os) {
        return card.way.uris(point, place, os)
    }

    // The web address its place holds (a video call's), "" for none; `placeOnline`: it holds
    // nothing else, so that no map is asked for it.
    readonly property string placeLink: {
        let link = card.there ? (/https?:\/\/[^\s<>"]+/i.exec(card.event.location || "") || [""])[0] : ""
        // Without what ends its sentence; a bracket is its own when it opens in it.
        while (/[.,;:!?\]]$/.test(link) || link.endsWith(")") && link.split(")").length > link.split("(").length)
            link = link.slice(0, -1)
        return link
    }
    // The place without that address: what a map is asked for.
    readonly property string placeWords: !card.there ? "" : card.placeLink === "" ? card.event.location : card.event.location.replace(card.placeLink, "").replace(/\(\s*\)|<\s*>|\[\s*\]/g, "").replace(/^[\s.,;:–-]+|[\s.,;:–-]+$/g, "")
    // The words beside it may only name the call ("Zoom:", "Google Meet").
    readonly property bool placeOnline: card.placeLink !== "" && (card.placeWords === "" || card.callNamed.test(card.placeWords) && card.placeWords.split(/[\s.,;:!?()\[\]<>–-]+/).every(word => /^\d*$/.test(word) || card.callNamed.test(word) || /^(microsoft|ms|google|cisco|en|ligne|id|r[ée]union|code|link|lien|appel|password|passcode|join|via|on|sur)$/i.test(word)))
    readonly property var callNamed: /^(.*\s)?(zoom|teams|meet|meeting|webex|jitsi|skype|whereby|visio|visioconf[ée]rence|video|vid[ée]o|call|online|en ligne)([\s.,;:!?)-].*)?$/i
    // Where that address leads, after any "name@" put before it to mislead.
    readonly property string placeHost: (/^https?:\/\/(?:[^\/?#]*@)?([^\/?#:]*)/i.exec(card.placeLink) || ["", ""])[1]

    // Directions pressed: its point when known (its GEO, the places kept), else its words (`Directions.open`).
    function directions() {
        if (!card.there || card.event.location === "")
            return
        if (card.placeOnline) {
            card.window.openOutside(card.placeLink)
            return
        }
        card.way.open(card.point || JSON.parse(card.sioul.eventPoint(card.event.geo || "", card.placeWords) || "{}"), card.placeWords)
    }

    // Its own status set ("confirmed", "tentative", "cancelled"), by its own writer; for a
    // meeting you organize, who hears of it said first (`statusSaid`), Save or Cancel.
    function setStatus(status) {
        if (!card.there || status === (card.status || "confirmed"))
            return
        if (card.event.organized === true) {
            const said = JSON.parse(card.sioul.statusSaid(card.event.key, status) || "{}")
            if (said.error) {
                card.said(said.error)
                return
            }
            if (said.ask) {
                card.statusAsked = status
                tellsStatus.now().ask(card.event.summary, said.ask, card.sioul.text("invite-save"))
                return
            }
        }
        card.setStatusNow(status)
    }

    function setStatusNow(status) {
        card.change({ field: "status", value: status }, { status: status, cancelled: status === "cancelled", tentative: status === "tentative" })
    }

    // Whose it is to change: yours, in place; a meeting you organize, through its form; its
    // time alone, a task's block; else nothing but what is yours around it (`around`).
    readonly property bool mine: card.there && !card.isTask && !card.event.read_only && card.event.with_others !== true
    readonly property bool organized: card.there && !card.isTask && !card.event.read_only && card.event.organized === true
    readonly property bool timed: card.mine || (card.isTask && !card.event.read_only)
    readonly property bool around: card.there && !card.isTask && card.event.another_persons !== true && (card.mine || card.event.with_others === true)
    // Why a pill does not edit, in one line.
    readonly property string reason: !card.there ? "" : card.isTask ? card.sioul.text("event-is-task-time") : card.event.with_others === true && !card.organized ? (card.organizer !== "" ? card.sioul.textWith("event-set-by", "name", card.organizer) : card.event.why || "") : card.event.read_only ? card.event.why || card.sioul.text("agenda-read-only") : ""
    readonly property var people: card.there ? card.event.people || [] : []
    readonly property string organizer: (card.people.find(p => p.organizer && !p.you) || { name: card.there ? card.event.organizer || "" : "" }).name
    // Its guests' pill: the organizer's name, else the first guest's, and how many more; never you.
    readonly property var others: card.people.filter(p => !p.you && p.organizer).concat(card.people.filter(p => !p.you && !p.organizer))
    // Invited, its message still in the mail: your answer, from here.
    readonly property string answer: card.invitation !== "" ? card.event && card.event.own_answer || "needs-action" : ""
    readonly property var fields: card.form && card.form.edit ? card.form.edit : ({})
    readonly property var margins: card.there ? { before: card.event.before || 0, after: card.event.after || 0 } : { before: 0, after: 0 }
    // The widest a pill's words may be before they are cut, as on a task's card (card-unity).
    readonly property real wordsRoom: card.width - 3 * card.pad - 40

    // One field changed: `shown` on the card at once, `order` written off the window's thread.
    // While it is being made: its form's fields kept in the form, the rest held until it is.
    function change(order, shown) {
        if (!card.there)
            return
        if (card.making) {
            card.hold(order, shown)
            return
        }
        const key = card.event.key
        if (shown)
            card.event = Object.assign({}, card.event, shown)
        card.waits = Object.assign({}, card.waits, { [key]: (card.waits[key] || 0) + 1 })
        card.sioul.changeEvent(key, JSON.stringify(order))
    }

    // An order on a new event (`change` while `making`): shown at once; its times, its agenda
    // and its form's fields kept in its form (read again for its pill's words: `newAsk`); its
    // notes kept as shown (taken whole when it is made); « À faire avant » listed as it will be;
    // every other order held, sent with it.
    function hold(order, shown) {
        if (shown)
            card.event = Object.assign({}, card.event, shown)
        if (card.makingToken !== "" && card.makingToken !== "form") {
            card.lateOrders = card.lateOrders.concat([order])
            return
        }
        const into = fields => card.form = Object.assign({}, card.form, { edit: Object.assign({}, card.form.edit, fields) })
        switch (order.field) {
        case "edit":
            into(order.value)
            return
        case "when":
            into({ start: order.start, end: order.end, all_day: order.all_day === true })
            card.askNew()
            return
        case "calendar":
            card.form = Object.assign({}, card.form, { calendar: order.value })
            card.askNew()
            return
        case "notes":
        case "check":
            return
        case "before":
            card.heldOrders = card.heldOrders.filter(o => !(o.field === "before" && o.task === order.task))
            if (order.tie)
                card.heldOrders = card.heldOrders.concat([order])
            card.listHeld()
            return
        case "before-new":
            card.heldOrders = card.heldOrders.concat([order])
            card.listHeld()
            return
        }
        // One of each kind but the tasks before it: the last word counts.
        card.heldOrders = card.heldOrders.filter(o => o.field !== order.field).concat([order])
    }

    // « À faire avant » on a new event: the tasks held, as the card will list them once made; a
    // task to make is marked by its title alone (no UID yet).
    function listHeld() {
        const rows = card.heldOrders.filter(o => o.field === "before" || o.field === "before-new").map(o => o.field === "before" ? { uid: o.task, title: o.title || "", done: false, read_only: false, steps: [], held: true } : { uid: "new:" + o.title, title: o.title, done: false, read_only: false, steps: [], held: true, fresh: true })
        part.shown = { before_tasks: rows }
    }

    // A new event's card (creation design §2): blank, its times preset (`asked`: {day, hour,
    // minutes, calendar}, or {start, end, all_day} given whole), its title and notes given when it
    // comes from something (`title`, `notes`), a tie given (`tie`, an address, held as « Lier à… »'s).
    // Read off the window's thread (`ask("new-event")`); the title's field waits for words.
    function startNew(asked) {
        card.titleEditing = false
        card.making = true
        card.newRead = false
        card.makeAsked = false
        card.typedTitle = asked && asked.title ? asked.title : ""
        card.heldOrders = []
        card.lateOrders = []
        card.heldTies = asked && asked.tie ? [{ uri: asked.tie, title: "", kind: "" }] : []
        card.makingToken = ""
        card.makingOpened = -1
        card.newAsked = asked || ({})
        card.added = ({})
        card.editing = false
        card.point = null
        card.mapState = ""
        card.mapSaid = ""
        card.event = null
        part.shown = null
        pairing.shown = null
        newAsk.args = JSON.stringify({ day: card.newAsked.day || "", hour: card.newAsked.hour === undefined ? -1 : card.newAsked.hour, minutes: card.newAsked.minutes || 0, calendar: card.newAsked.calendar || "", start: card.newAsked.start || "", end: card.newAsked.end || "", all_day: card.newAsked.all_day === true })
        newAsk.again()
    }

    // Its times or its agenda changed before it is made: its pill's words and its agenda's
    // domain read again, with its times as its form says them.
    function askNew() {
        const edit = card.form.edit
        newAsk.args = JSON.stringify({ start: edit.start, end: edit.end, all_day: edit.all_day === true, calendar: card.form.calendar || "" })
        newAsk.again()
    }

    readonly property Asked newAsk: Asked {
        sioul: card.sioul
        kind: "new-event"
        onArrived: text => card.takeNew(text)
    }

    // The new card's answer: the whole card the first time; then its times' words and its
    // agenda's own (colour, domain while none was said here), nothing typed lost.
    function takeNew(text) {
        if (!card.making)
            return
        const whole = JSON.parse(text || "{}")
        if (whole.problem) {
            card.said(whole.problem)
            card.making = false
            card.host.close()
            return
        }
        const read = whole.card || {}
        if (read.making !== true)
            return
        if (card.newRead) {
            const times = { start: read.start, end: read.end, all_day: read.all_day, when_pill: read.when_pill, when: read.when, area_agenda: read.area_agenda, calendar: read.calendar, color: read.color }
            if (card.event.area_own !== true)
                times.area = read.area
            card.event = Object.assign({}, card.event, times)
            return
        }
        card.newRead = true
        const given = card.newAsked || ({})
        card.form = Object.assign({}, whole.form, { edit: Object.assign({}, whole.form.edit, given.notes ? { notes: given.notes } : {}) })
        card.calendars = whole.calendars || []
        card.categories = whole.categories || []
        card.reminder = whole.reminder || ({})
        card.findAll = whole.find_time || []
        card.reminds = []
        card.invitation = ""
        card.refused = null
        invitation.shown = { line: "", act: "" }
        card.event = Object.assign({}, read, { summary: card.typedTitle, notes: given.notes || "" })
        part.shown = { before_tasks: [] }
        card.writeTitle()
        Qt.callLater(() => {
            if (card.making && card.titleEditing)
                card.titleFocus()
        })
        if (card.makeAsked) {
            card.makeAsked = false
            Qt.callLater(card.makeNow)
        }
    }

    // The title's field given the focus (the card may have been made hidden a moment ago).
    function titleFocus() {
        const field = card.findField(card)
        if (field)
            field.forceActiveFocus()
    }

    function findField(item) {
        if (!item)
            return null
        if (item.objectName === "cardTitleField")
            return item
        for (const kid of item.children || []) {
            const found = card.findField(kid)
            if (found)
                return found
        }
        return item.contentItem && item.contentItem !== item ? card.findField(item.contentItem) : null
    }

    // A thing chosen by « Lier à… » on a new event: held once, tied when it is made.
    function holdTie(item) {
        if (!card.making || !item || !item.uri || card.heldTies.some(t => t.uri === item.uri))
            return
        card.heldTies = card.heldTies.concat([{ uri: item.uri, title: item.title || "", kind: item.kind || "" }])
    }

    // Its title given (Enter, or the card left with words in it): made with everything held,
    // in one order of the event writes' thread (`makeEvent`); told by `eventMade`. Asked once.
    function makeNow() {
        const title = card.typedTitle.trim()
        if (card.making && card.makingToken === "" && title !== "" && !card.newRead) {
            card.makeAsked = true
            return
        }
        if (!card.making || card.makingToken !== "" || title === "" || !card.form || !card.newRead)
            return
        const edit = Object.assign({}, card.form.edit, { title: title, notes: card.event.notes || "" })
        card.makingToken = "new-event-" + Date.now() + "-" + Math.floor(Math.random() * 1e9)
        card.makingOpened = card.host.opened
        card.sioul.makeEvent(card.makingToken, JSON.stringify(edit), card.form.calendar || "", JSON.stringify(card.heldOrders), JSON.stringify(card.heldTies.map(t => t.uri)))
    }

    // The new event made (`eventMade`): the card goes on as its card, unless it was left meanwhile;
    // not made, what went wrong is said (the status line) and the card stays, its fields kept.
    function madeEvent(token, key, problem) {
        if (token === "" || token !== card.makingToken)
            return
        card.makingToken = ""
        const late = card.lateOrders
        card.lateOrders = []
        if (key === "") {
            card.said(problem)
            if (card.makingOpened !== card.host.opened)
                card.making = false
            else
                // Kept for the next Enter, as if given before it.
                for (const order of late)
                    card.hold(order)
            return
        }
        const stays = card.makingOpened === card.host.opened && card.host.ref !== null && card.host.ref.card === "event" && card.host.ref.making === true
        card.making = false
        card.heldOrders = []
        card.heldTies = []
        // What was changed on the card while it was being made: the made event's own changes.
        for (const order of late) {
            card.waits = Object.assign({}, card.waits, { [key]: (card.waits[key] || 0) + 1 })
            card.sioul.changeEvent(key, JSON.stringify(order))
        }
        if (stays)
            card.host.ref = Object.assign({}, card.host.ref, { srcKey: key, srcStart: 0, making: false, title: card.typedTitle })
    }

    // « Invités… » (or « Plus » of its time) on a new event: the form over the window, which tells
    // its guests once, given everything typed here; the card closes, nothing made by it.
    // The card stays under the form until it closes (a phone's card, unloaded once closed, would
    // take its form with it), and makes nothing itself: the form saves it, or nothing is.
    function toForm() {
        card.endTitle()
        const edit = Object.assign({}, card.form.edit, { title: card.typedTitle, notes: card.event.notes || "" })
        card.makingToken = "form"
        const form = eventDialog.now()
        form.edit("", edit.start.slice(0, 10))
        form.applyForm(Object.assign({}, edit, { calendar: card.form.calendar || "", links: card.heldTies.map(t => t.uri) }))
    }

    // The form a new event went to closed (saved or not): the card it came from closes too.
    function formClosed() {
        if (!card.making || card.makingToken !== "form")
            return
        card.making = false
        card.makingToken = ""
        if (card.host.ref !== null && card.host.ref.card === "event" && card.host.ref.making === true)
            card.host.close()
    }

    // Fields of its form changed (`EventEdit`'s names).
    function edits(fields, shown) {
        if (card.form && card.form.edit)
            card.form = Object.assign({}, card.form, { edit: Object.assign({}, card.form.edit, fields) })
        card.change({ field: "edit", value: fields }, shown)
    }

    // Its time's editor from a pill that shows it: a press that closes it (the popup's own, a press
    // outside it) never opens it again, on the hours read before those it just saved.
    property bool whenClosing: false
    function askWhen(): void {
        const closing = card.whenClosing
        card.whenClosing = false
        if (whenEditor.shown)
            whenEditor.close()
        else if (!closing)
            whenEditor.now().ask(whenPill)
    }

    // New hours: a repeating event asks which times first.
    function setTimes(times) {
        if (card.event.recurring && times.all_day === (card.event.all_day === true)) {
            card.timesAsked = { key: card.event.key, at: card.event.start, times: times }
            whichTimes.now().ask(card.event.summary, "")
            return
        }
        card.change(Object.assign({ field: "when", at: card.event.start, only_this: false }, times), null)
    }
    // The hours waiting for that answer, with the event they are for: the card may show another
    // thing once it comes.
    property var timesAsked: null
    function answerTimes(onlyThis) {
        const asked = card.timesAsked
        card.timesAsked = null
        const order = Object.assign({ field: "when", at: asked.at, only_this: onlyThis }, asked.times)
        if (card.there && !card.making && card.event.key === asked.key)
            card.change(order, null)
        else
            card.sioul.changeEvent(asked.key, JSON.stringify(order))
    }

    function setCategory(name, at) {
        const now = card.event.categories || []
        const clean = name.trim().replace(/^#/, "")
        const next = clean === "" ? [] : now.length > at ? now.map((c, i) => i === at ? clean : c) : now.concat([clean])
        const once = next.filter((c, i) => next.findIndex(o => o.toLowerCase() === c.toLowerCase()) === i)
        if (JSON.stringify(once) !== JSON.stringify(now))
            card.change({ field: "categories", value: once }, { categories: once })
    }

    // Notes written in place: the text they began from, and whether they were emptied on
    // purpose, go with them (`guarded_notes`: an empty field never writes over notes).
    function saveNotes(text) {
        card.change({ field: "notes", value: text, base: notesBlock.started, cleared: notesBlock.cleared }, { notes: text })
    }

    // The card goes elsewhere: the title, the notes being written saved first.
    function leave() {
        // Words typed in a line or a pop-up end first, while the card still shows their event.
        card.endTyping()
        card.endTitle()
        if (card.editing)
            notesBlock.commit()
        card.editing = false
        // A new event left with a title: made, as Enter makes it; with none, nothing made.
        if (card.making)
            card.makeNow()
    }

    // Put away on a phone with a title typed and no Enter: made now, as leaving the card makes
    // it, before Android may end Sioul and take what was typed with it (review 9 N9-b). The card
    // stays open; coming back, it is the event's.
    function goneAway() {
        if (!card.making || card.makingToken !== "")
            return
        card.endTitle()
        if (card.typedTitle.trim() !== "")
            card.makeNow()
    }

    Connections {
        target: Qt.application
        enabled: Qt.platform.os === "android" && card.making

        function onStateChanged() {
            if (Application.state === Qt.ApplicationSuspended || Application.state === Qt.ApplicationHidden)
                card.goneAway()
        }
    }

    // Back while something is being written: to reading, first.
    function stepBack() {
        // A new event's title is its field until it is made: Back closes the card (made when typed).
        if (card.making)
            return false
        if (!card.editing && !card.titleEditing)
            return false
        card.leave()
        return true
    }

    // Tasks can come before it (creation design §4): any event but a task's block, a leg,
    // another person's own, one cancelled; a meeting with others and a calendar only read
    // too, whose files are never written (the tasks hold the tie).
    readonly property bool tiesBefore: card.there && !card.isTask && card.event.another_persons !== true && card.event.cancelled !== true && !(part.shown && part.shown.leg_of)

    // A task tied before it, or untied (×, never deleted), as one of the card's orders, off the
    // window's thread (`eventwrites`, "before"), for the time this card shows.
    function beforeTie(uid, title, tie) {
        // A task to make, held on a new event, let go before it is made.
        if (card.making && uid.indexOf("new:") === 0) {
            card.heldOrders = card.heldOrders.filter(o => !(o.field === "before-new" && "new:" + o.title === uid))
            card.listHeld()
            return
        }
        card.change({ field: "before", task: uid, tie: tie, title: title, rid: card.turnRid() }, null)
    }

    // Which time of a series the card shows: its own RECURRENCE-ID (the occurrence's, kept when
    // it was moved), else the one its appointment's view gives; "" for one not repeating. Found
    // from the start it shows, a time moved onto another's original start was taken for that
    // other (review 10 R10-13).
    function turnRid() {
        if (card.event && card.event.rid)
            return card.event.rid
        return part.shown ? part.shown.rid || "" : ""
    }

    // « Créer la tâche « … » » under « À faire avant »: made in the list for new tasks, then tied.
    function beforeMade(title) {
        if (title.trim() === "")
            return
        card.change({ field: "before-new", title: title.trim(), rid: card.turnRid() }, null)
    }

    // A detail of « + » the event has, or that was asked.
    function has(key) {
        if (!card.there)
            return false
        switch (key) {
        case "margins":
            return card.margins.before > 0 || card.margins.after > 0
        case "costs":
            return Object.keys(card.fields.demands || {}).some(n => card.fields.demands[n] !== null && card.fields.demands[n] !== undefined)
        case "busy":
            // Only when it departs from the usual: hours that leave you free, a whole day that keeps you busy;
            // or busy and left out of an availability's busy times by a word of its agenda (a booking
            // service's placeholder), which its switch's own words say (`busy_left_out`).
            return (card.event.busy_why || "") === "" && card.event.marked_busy !== undefined && ((card.event.marked_busy === true) === (card.event.all_day === true) || (card.event.busy_left_out || "") !== "")
        case "for-you":
            return card.event.for_you === true
        }
        return false
    }

    function shows(key) {
        return card.has(key) || card.added[key] === true
    }

    function add(key) {
        if (card.added[key] === true)
            return
        card.added = Object.assign({}, card.added, { [key]: true })
    }

    // « Itinéraire » on the bar: an event with a place, and nothing to answer first.
    readonly property bool wayShown: card.there && !card.isTask && card.event.location !== "" && card.invitation === ""

    // The status a meeting you organize waits for, while who hears of it is asked.
    property string statusAsked: ""
    // Which times a deletion that tells its guests waits for, while it is asked.
    property bool deleteOnlyThis: false

    // Its own status (`STATUS`), chosen here for an event you may write.
    readonly property var statuses: ["confirmed", "tentative", "cancelled"]
    readonly property string status: !card.there ? "" : card.event.status ? card.event.status : card.event.cancelled ? "cancelled" : card.event.tentative ? "tentative" : ""
    readonly property bool statusChosen: card.there && !card.event.read_only && (card.event.with_others !== true || card.event.organized === true) && !card.isTask

    // The open event, as what new things are tied to.
    readonly property var source: card.there && card.event.uid ? { uri: "sioul:event/" + encodeURIComponent(card.event.uid), kind: "event", key: card.event.key, title: card.event.summary, start: card.event.start } : null

    // The card read off the window's thread, whole (`ask("event-card")`, the event card's
    // step 3): its event, reminder, pairing, appointment, invitation and refused line.
    readonly property Asked cardAsk: Asked {
        sioul: card.sioul
        kind: "event-card"
        onArrived: text => card.took(text)
    }

    // The clients' records written on this time of it (`clientsview::records_on`).
    readonly property Asked recordsAsk: Asked {
        sioul: card.sioul
        kind: "event-records"
        onArrived: text => card.records = JSON.parse(text || "[]")
    }
    property var records: []

    function read() {
        // Being made: nothing to read yet (its answer is `newAsk`'s).
        if (card.making)
            return
        if (card.key === "") {
            card.event = null
            return
        }
        // A single event moved since it opened: the same event, at its new time.
        card.cardAsk.args = JSON.stringify({ key: card.key, start: card.start, moved: card.event !== null && card.event.recurring === false })
        card.cardAsk.again()
    }

    // The card's answer: everything it shows of the event, at once.
    function took(text) {
        if (card.making)
            return
        // A change on its way: what was asked stays until it is written (`onEventWritten`).
        if (card.event !== null && (card.waits[card.event.key] || 0) > 0)
            return
        const whole = JSON.parse(text || "{}")
        const read = whole.card || {}
        card.event = read.key === undefined ? null : read
        // The time read stays in `event.start`, which every action uses: `start`
        // is the host's binding to what was tapped, never assigned here (review
        // of 590eb18, M1).
        if (card.event !== null)
            card.host.named(card.event.id, card.event.summary)
        card.reminder = card.event !== null && whole.reminder ? whole.reminder : ({})
        card.form = card.event !== null && whole.form ? whole.form : null
        card.calendars = whole.calendars || []
        card.categories = whole.categories || []
        card.reminds = card.reminder.writable && whole.reminds ? whole.reminds : []
        card.findAll = whole.find_time || []
        card.turn = card.there && whole.turn ? whole.turn : null
        pairing.shown = card.there && !card.isTask && whole.pairing !== undefined ? whole.pairing : null
        part.shown = card.there && !card.isTask ? whole.appointment || ({}) : null
        if (card.there && !card.isTask && card.source !== null) {
            const args = JSON.stringify({ uri: card.source.uri, start: card.event.start })
            if (card.recordsAsk.args !== args)
                card.records = []
            card.recordsAsk.args = args
            card.recordsAsk.again()
        } else {
            card.records = []
        }
        card.invitation = card.there && card.event.with_others === true ? whole.invitation || "" : ""
        card.refused = card.there && whole.refused ? whole.refused : null
        card.gathering = card.there && !card.isTask && whole.gathering ? whole.gathering : null
        invitation.shown = card.there && card.event.organized === true && whole.invitation_line ? whole.invitation_line : ({ line: "", act: "" })
    }

    // The host's opening the card last read a key for.
    property int readOpened: -1

    onKeyChanged: {
        // The same event in its new file (another agenda): what is open or typed stays its own.
        if (card.key !== "" && !card.making && card.event !== null && card.readOpened === card.host.opened) {
            card.event = Object.assign({}, card.event, { key: card.key })
            card.read()
            return
        }
        card.readOpened = card.host.opened
        // Gone to an event that exists (made, or another opened): no longer a new one.
        if (card.key !== "")
            card.making = false
        card.added = ({})
        card.editing = false
        card.titleEditing = false
        card.point = null
        card.mapState = ""
        card.mapSaid = ""
        card.read()
    }
    onStartChanged: {
        if (card.event === null || card.event.start !== card.start)
            card.read()
    }
    Component.onCompleted: card.read()

    // Read again as the agenda changes (its list ticked, its time moved, its file gone).
    Connections {
        target: card.sioul
        ignoreUnknownSignals: true

        // A new event made from this card (`makeNow`): its card from now on.
        function onEventMade(token, key, problem) {
            card.madeEvent(token, key, problem)
        }
        function onEventWritten(key, at, problem) {
            const left = Math.max(0, (card.waits[key] || 0) - 1)
            card.waits = Object.assign({}, card.waits, { [key]: left })
            if (key !== card.key || left > 0)
                return
            // Gone to another agenda: the same event, in its new file.
            if (at !== "" && at !== key && card.host.ref !== null)
                card.host.ref = Object.assign({}, card.host.ref, { srcKey: at })
            else
                card.read()
        }
        function onAgendaChanged() {
            if (card.visible)
                card.read()
        }
        function onTasksChanged() {
            card.read()
        }
        function onTaskSavesChanged() {
            if (card.visible)
                part.tickFailed()
        }
        // The geocoder answered: the map drawn, or "not found" said.
        function onPlacesChanged() {
            if (card.mapState === "asking")
                card.readPoint(false)
        }
    }

    // Items written, here or by another program (`items_changed`; `[]` for every item):
    // this event or task read again when it is one of them; a task its appointment's Bring
    // holds (a box of its notes ticked), its Bring alone.
    Connections {
        target: card.sioul
        ignoreUnknownSignals: true

        function onItemsChanged(kind, keys) {
            if (kind !== "calendars")
                return
            const named = JSON.parse(keys || "[]")
            const every = named.length === 0
            if (card.visible && card.event !== null && (every || named.indexOf(card.key) >= 0 || named.indexOf(card.event.uid) >= 0))
                card.read()
            else if (every || named.some(key => part.holds(key)))
                part.read()
        }
    }

    // A writer's answer, said in the status line when something stops it.
    function said(problem) {
        if (problem !== "")
            card.sioul.status = problem
    }

    // A box of its notes ticked, shown at once and written off the window's
    // thread: a task's (`tickItem`, docs/tasks.md, "Checklists"), an event's (`changeEvent`).
    function tick(line, state) {
        const after = JSON.parse(card.sioul.tickedNotes(card.event.notes || "", line, state) || "{}")
        if (after.notes === undefined) {
            card.said(after.error || "")
            return
        }
        if (!card.isTask) {
            card.change({ field: "check", line: line, state: state }, { notes: after.notes })
            return
        }
        card.event = Object.assign({}, card.event, { notes: after.notes })
        card.said(card.sioul.tickItem("task", card.event.task, line, after.mark, after.words))
    }

    // Who takes a child's event (several agendas, part 3): "me", "other", "accept", "decline".
    function take(who) {
        card.said(card.sioul.takeChild(card.event.key, card.event.recurring ? card.event.start : 0, who))
        card.read()
    }

    // What you may answer of a child's event, by where its asking stands.
    function childAnswers(info) {
        if (!info)
            return []
        const other = info.other || ""
        switch (info.state) {
        case "nobody":
        case "reopened":
        case "declined":
            return [{ who: "me", label: card.sioul.text("holder-me"), proposed: info.proposal === "me" }].concat(other !== "" ? [{ who: "other", label: other, proposed: info.proposal === "other" }] : [])
        case "proposed":
            return [{ who: "accept", label: card.sioul.text("holder-take-it"), proposed: false }, { who: "decline", label: card.sioul.text("holder-not-this-time"), proposed: false }]
        case "yours":
            return (other !== "" ? [{ who: "other", label: card.sioul.textWith("holder-ask-other", "who", other), proposed: false }] : []).concat([{ who: "decline", label: card.sioul.text("holder-not-this-time"), proposed: false }])
        default:
            return [{ who: "me", label: card.sioul.text("holder-i-take-it"), proposed: false }]
        }
    }

    // An event of your own that could be a task instead: not a task's time
    // already, not a meeting with others (others expect you there), not read only.
    readonly property bool canBeTask: card.there && !card.making && !card.isTask && !card.event.read_only && !card.event.with_others

    // A task made an appointment (the event form, its block's time), or an appointment made a task.
    function changeKind() {
        if (card.isTask) {
            eventDialog.now().makeFromTask(card.event.task, card.event.key, card.event.start, card.event.end)
            return
        }
        // What it cannot keep as a task, asked first.
        const losses = card.sioul.eventToTaskLosses(card.event.key)
        if (losses !== "") {
            card.converting = card.event.key
            convertChoice.now().ask(card.event.summary, losses, card.sioul.text("agenda-make-task"))
            return
        }
        card.toTask(card.event.key)
    }

    function toTask(key) {
        const problem = card.sioul.eventToTask(key)
        if (problem === "")
            card.host.close()
        else
            card.sioul.status = problem
    }

    // Deleted: a repeating one asks this time or every time; a single one goes at once;
    // a meeting you organize then says first who hears of it (`deleteSaid`).
    function askDelete() {
        if (!card.event.recurring) {
            card.chosenDelete(false)
            return
        }
        deleteChoice.now().ask(card.event.summary, "")
    }

    function chosenDelete(onlyThis) {
        if (card.event.organized !== true) {
            card.deleteNow(onlyThis)
            return
        }
        const said = JSON.parse(card.sioul.deleteSaid(card.event.key, card.event.start, onlyThis) || "{}")
        if (said.error) {
            card.said(said.error)
            return
        }
        if (!said.ask) {
            card.deleteNow(onlyThis)
            return
        }
        card.deleteOnlyThis = onlyThis
        tellsDelete.now().ask(card.event.summary, said.ask, card.sioul.text("ui-delete"))
    }

    function deleteNow(onlyThis) {
        if (!card.there)
            return
        const problem = card.sioul.deleteEvent(card.event.key, card.event.start, onlyThis)
        card.said(problem)
        if (problem === "")
            card.host.close()
    }

    function edit() {
        if (card.making && card.newRead)
            card.toForm()
        else if (card.there && !card.making)
            eventDialog.now().edit(card.event.key, "")
    }

    // For the window's tests and pictures: its form closed; its form as it is now.
    function eventDialogClose() {
        eventDialog.close()
    }
    function eventFormNow() {
        return eventDialog.item
    }

    title: card.making ? card.typedTitle : card.there ? card.event.summary : card.sioul.text("card-gone")
    struck: card.there && card.event.cancelled
    pilled: true
    titleWritable: card.mine || card.organized
    onTitleWritten: title => {
        if (card.making)
            card.typedTitle = title
        else
            card.edits({ title: title }, { summary: title })
    }
    // A title typed then emptied: closing makes nothing (design « closed with nothing typed », review 9 R9-3).
    onTitleCleared: {
        if (card.making)
            card.typedTitle = ""
    }
    onTitleAccepted: card.makeNow()
    typeWord: card.making ? card.sioul.text("ui-new-event") : ""
    titlePlaceholder: card.making ? card.sioul.text("event-new-title") : ""
    heldCount: card.heldTies.length
    onLinkAsked: card.tiePicker().show({ uri: "" }, "")
    // A meeting you organize: its form, which tells its guests once.
    editable: card.organized
    onEditAsked: card.edit()
    light: true
    toolSource: card.source
    deletable: card.there && !card.event.read_only && (card.event.with_others !== true || card.event.organized === true)
    deleteWhy: card.there ? (card.event.why || "") : ""
    onDeleteAsked: card.askDelete()

    // Not on its server yet (docs/client.md, "What did not reach its server"): one calm
    // line, and Why, its card with the cause and the ways out (RefusedCard.qml).
    // Made only when the event has such a line: an empty card keeps its objects few.
    Loader {
        active: card.refused !== null
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            RowLayout {
                objectName: "eventRefused"
                spacing: 6

                Label {
                    text: card.sioul.text("refused-item-line") + "  ·"
                    textFormat: Text.PlainText
                    color: card.theme.muted
                }
                Link {
                    objectName: "eventRefusedWhy"
                    theme: card.theme
                    text: card.sioul.text("refused-item-why")
                    onActivated: refusedCard.now().showEntry(card.refused)
                }
                Item {
                    Layout.fillWidth: true
                }
            }
        }
    }

    // A rotation's turn (custody planner, phase 1; `rotations::turn_card`): whose it is until
    // when, what the pattern had when it differs, and its holder changed as agreed already
    // (`changeTurn`, with Undo). Nothing for any other event: made only on a turn (the card's
    // budget of objects).
    property var turn: null
    Loader {
        objectName: "eventTurn"
        active: card.there && card.turn !== null
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            RowLayout {
                spacing: 8

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0

                    Label {
                        objectName: "eventTurnLine"
                        Layout.fillWidth: true
                        text: card.turn ? card.turn.line : ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: card.theme.text
                    }
                    Label {
                        objectName: "eventTurnHad"
                        visible: text !== ""
                        Layout.fillWidth: true
                        text: card.turn ? card.turn.had : ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: 12
                        color: card.theme.muted
                    }
                }
                PlainComboBox {
                    objectName: "eventTurnHolder"
                    visible: card.turn !== null && card.event !== null && card.event.read_only !== true
                    Layout.minimumWidth: 0
                    model: (card.turn ? card.turn.holders : []).map(holder => card.theme.plain(holder))
                    currentIndex: card.turn ? card.turn.holder : -1
                    Accessible.name: card.turn ? card.turn.line : ""
                    onActivated: index => {
                        if (card.turn && index !== card.turn.holder)
                            card.sioul.changeTurn(card.event.key, index)
                    }
                }
            }
        }
    }

    // The pills, in one order: what files it, then its time and what is its own.
    CardPills {
        id: pills

        theme: card.theme
        kind: "event"
        visible: card.there

        // Its agenda: hidden when there is one it could be in; a task's block, its list.
        Pill {
            id: agendaPill

            objectName: "eventAgenda"
            theme: card.theme
            wordsWidth: card.wordsRoom
            visible: card.there && (!card.mine || card.calendars.length > 1 || (card.event.whose || "") !== "")
            readOnly: !card.mine
            dot: card.there && card.event.color ? card.event.color : card.theme.accent
            // The one chosen by its short name (`vdir::short_names`): no owner nor place, unless two are the same.
            readonly property var held: card.there && card.mine && !card.isTask && card.form !== null ? card.calendars.find(c => c.id === card.form.calendar) || null : null
            word: !card.there ? "" : card.isTask ? card.event.list : agendaPill.held && agendaPill.held.short ? agendaPill.held.short : card.event.calendar
            Accessible.name: card.sioul.text("event-calendar") + ": " + agendaPill.word
            Accessible.description: agendaPill.readOnly ? card.reason : ""
            chosen: agendaPill.readOnly ? whyPopup.at(agendaPill) : agendaMenu.shown
            onClicked: agendaPill.readOnly ? whyPopup.ask(agendaPill, [agendaPill.word, card.event.whose || "", card.event.brought_by || ""].filter(t => t !== "").join("  ·  "), card.reason) : agendaMenu.now().popup(agendaPill, 0, agendaPill.height)
        }
        // What it is for (16u): its agenda's at first, faint; your own word for this event
        // chosen here, as on a task (work, admin, leisure, several), kept in your own file,
        // never in the event's; « Comme son agenda » gives it back.
        AreaPill {
            id: areaPill

            name: "eventArea"
            readonly property var areas: card.there ? (card.event.area || "").split("+").filter(a => a !== "") : []
            readonly property bool own: card.there && card.event.area_own === true
            // Your own word, kept in your own file: any event of an agenda of yours, a meeting
            // with others and a calendar you only read too; never another person's own.
            readonly property bool sayable: card.there && !card.isTask && card.event.another_persons !== true

            theme: card.theme
            sioul: card.sioul
            wordsWidth: card.wordsRoom
            visible: card.there && !card.isTask && (areaPill.areas.length > 0 || areaPill.sayable)
            readOnly: !areaPill.sayable
            faint: !areaPill.own
            domains: areaPill.areas
            word: areaPill.areas.length > 0 ? areaPill.areas.map(a => card.sioul.text("area-" + a)).join(", ") : card.sioul.text("task-pill-area-empty")
            Accessible.name: card.sioul.textWith("task-pill-area", "names", areaPill.word)
            Accessible.description: card.there && !areaPill.own ? card.sioul.textWith("event-area-from", "agenda", card.event.calendar) : ""
            // « Comme son agenda »: its agenda's again.
            backWord: card.sioul.textWith("event-area-as-agenda", "agenda", card.there ? card.event.calendar : "")
            backOn: card.there && card.event.area_own === true
            chosen: areaPill.readOnly ? whyPopup.at(areaPill) : areaPill.menu.shown
            // Another person's own event: what it is for, and why it is not changed here.
            onClicked: {
                if (areaPill.readOnly)
                    whyPopup.ask(areaPill, areaPill.word, card.sioul.textWith("event-area-from", "agenda", card.event.calendar))
            }
            onAreaToggled: (id, on) => card.setArea(id, on)
            onBackAsked: card.change({ field: "area", value: "" }, { area: card.event.area_agenda || "", area_own: false })
        }
        // Self-care or chore (card-unity step 7), as on a task: your own word for it, kept in your
        // own file, never in the event's; a repeating event's for this time alone. On a phone,
        // while unsaid, no pill: its two lines are in « + ».
        MeaningPill {
            id: meaningPill

            theme: card.theme
            sioul: card.sioul
            wordsWidth: card.wordsRoom
            name: "eventMeaning"
            meaning: card.there ? card.event.meaning || "" : ""
            visible: card.there && !card.isTask && areaPill.sayable && (!card.theme.compact || meaningPill.meaning !== "")
            onSaid: word => card.setMeaning(word)
        }
        // Its category, on any event, another's meeting too (`event_categories`); faint while unsaid:
        // the pills and the one picker every card shares (CategoryPills.qml, card-unity step 6).
        CategoryPills {
            sioul: card.sioul
            theme: card.theme
            name: "eventCategory"
            prefix: "event"
            shown: card.there && !card.isTask
            said: card.there ? (card.event.categories || []) : []
            inUse: card.categories
            wordsWidth: card.wordsRoom
            pickerWidth: Math.min(320, card.width - 2 * card.pad)
            onCategoryChosen: (name, at) => card.setCategory(name, at)
        }
        // Its state, only when it is not « Confirmé »; always in ⋮.
        Pill {
            id: statePill

            objectName: "eventState"
            theme: card.theme
            visible: card.status === "tentative" || card.status === "cancelled"
            readOnly: !card.statusChosen
            iconName: "task-complete"
            word: card.status !== "" ? card.sioul.text("event-status-" + card.status) : ""
            Accessible.name: card.sioul.text("event-status") + ": " + statePill.word
            Accessible.description: statePill.readOnly ? card.reason : ""
            chosen: statePill.readOnly ? whyPopup.at(statePill) : stateMenu.shown
            onClicked: statePill.readOnly ? whyPopup.ask(statePill, statePill.word, card.reason) : stateMenu.now().popup(statePill, 0, statePill.height)
        }

        // Its time's pills: their own row on a computer, the first row's flow on a phone.
        timeParts: [
            // Its time; a small bell when its reminder is not the usual one, or not its only one.
            Pill {
                id: whenPill

                // On a phone, in the first row's flow: one flow of pills, no row of its own (card-unity step 6).
                parent: pills.timePlace
                objectName: "eventWhen"
                theme: card.theme
                wordsWidth: card.width - 3 * card.pad - 60
                readOnly: !card.timed && !card.organized
                iconName: "view-calendar-day"
                endIcon: (card.reminder.remind || "") !== "" || card.reminder.more === true ? "notification-active" : ""
                word: card.there ? card.event.when_pill || card.event.when : ""
                // You in two places, or too close to another (several agendas): one sentence each in
                // its time's editor, where it is moved, and to a screen reader here; no notice row on a
                // card, and no colour (docs: the Day's and the Week's bracket is where you look).
                readonly property var conflicts: card.there ? card.event.conflicts || [] : []
                Accessible.name: card.there ? card.event.when : ""
                Accessible.description: [whenPill.readOnly ? card.reason : ""].concat(whenPill.conflicts).filter(t => t !== "").join(" ")
                chosen: whenEditor.shown
                // A meeting you organize opens its form, where its guests are told; while it has a
                // conflict, its time's editor first, which says it and leads to the form (review 39 R39-4).
                onClicked: card.organized && whenPill.conflicts.length === 0 ? card.edit() : card.askWhen()
                onPressed: card.whenClosing = whenEditor.closedJustNow()
            },
            // How it repeats, only when it does: in its time's editor.
            Pill {
                id: repeatPill

                // On a phone, in the first row's flow: one flow of pills, no row of its own (card-unity step 6).
                parent: pills.timePlace
                objectName: "eventRepeatPill"
                theme: card.theme
                wordsWidth: card.wordsRoom
                visible: card.there && card.event.recurring === true
                readOnly: !card.mine && !card.organized
                iconName: "view-refresh"
                word: card.there ? card.event.repeats || card.sioul.text("agenda-repeats") : ""
                Accessible.description: repeatPill.readOnly ? card.reason : ""
                chosen: whyPopup.at(repeatPill)
                onClicked: card.organized ? card.edit() : repeatPill.readOnly ? whyPopup.ask(repeatPill, repeatPill.word, card.reason) : card.askWhen()
                onPressed: card.whenClosing = whenEditor.closedJustNow()
            },
            // Its place.
            Pill {
                id: placePill

                // On a phone, in the first row's flow: one flow of pills, no row of its own (card-unity step 6).
                parent: pills.timePlace
                objectName: "eventPlacePill"
                theme: card.theme
                wordsWidth: card.wordsRoom
                visible: card.there && (card.event.location !== "" || card.added.place === true)
                readOnly: !card.mine && !card.organized
                iconName: "mark-location"
                faint: card.there && card.event.location === ""
                word: !card.there ? "" : card.event.location !== "" ? card.event.location.replace(/\s*\n\s*/g, ", ") : card.sioul.text("event-where")
                Accessible.name: card.sioul.text("event-where") + ": " + placePill.word
                Accessible.description: placePill.readOnly ? card.reason : ""
                chosen: placeEditor.shown
                onClicked: placeEditor.now().ask(placePill)
            },
            // Its people, you never counted.
            Pill {
                id: guestsPill

                // On a phone, in the first row's flow: one flow of pills, no row of its own (card-unity step 6).
                parent: pills.timePlace
                objectName: "eventGuestsPill"
                theme: card.theme
                wordsWidth: card.wordsRoom
                visible: card.others.length > 0
                readOnly: !card.organized && !card.mine
                iconName: "system-users"
                word: card.others.length > 0 ? card.others[0].name + (card.others.length > 1 ? " +" + (card.others.length - 1) : "") : ""
                Accessible.description: guestsPill.readOnly ? card.reason : ""
                chosen: guestsEditor.shown
                onClicked: guestsEditor.now().ask(guestsPill)
            },
            // « + »: what the event has not yet.
            Pill {
                id: addPill

                // On a phone, in the first row's flow: one flow of pills, no row of its own (card-unity step 6).
                parent: pills.timePlace
                objectName: "eventAddDetail"
                theme: card.theme
                visible: card.mine || card.organized || card.around
                plain: true
                word: "+"
                Accessible.name: card.sioul.text("task-pill-add")
                chosen: moreMenu.shown
                onClicked: moreMenu.now().popup(addPill, 0, addPill.height)
            }
        ]
    }
    // What prepares it (`pairing`): its task's steps are « À faire avant »; steps to add, or a
    // task to take as its steps, are offered in « + ».
    QtObject {
        id: pairing

        // {task, adoptable, can}, read with the event.
        property var shown: null
    }
    // A series that pauses: its next pause, and when it resumes (`series::pause_line`).
    CopyText {
        objectName: "eventPauseLine"
        sioul: card.sioul
        theme: card.theme
        activeFocusOnTab: false
        copyButton: false
        visible: card.there && (card.event.pause || "") !== ""
        Layout.fillWidth: true
        text: card.there ? card.event.pause || "" : ""
        wrapMode: TextEdit.Wrap
        color: card.theme.muted
    }
    // Invited, its message no longer in the mail: your answer, said (the bar says it else).
    Label {
        objectName: "eventCardYourAnswer"
        visible: card.there && card.invitation === "" && (card.event.own_answer || "") !== ""
        Layout.fillWidth: true
        text: card.there && (card.event.own_answer || "") !== "" ? card.sioul.text("event-you-" + card.event.own_answer) : ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: card.theme.muted
    }
    // An invitation whose hours fall in a time for you (docs/areas.md), said once, nothing
    // answered by itself.
    Label {
        objectName: "eventCardForYou"
        visible: card.there && ((card.event.for_you_line || "") !== "")
        Layout.fillWidth: true
        text: card.there ? card.event.for_you_line || "" : ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: card.theme.muted
    }
    // A child's event (part 3): who takes it and since when, who brings the child back,
    // what Sioul proposes and why, your answers, its kind. Made only for a child's event.
    Loader {
        active: card.there && !!card.event.child
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                id: child

                readonly property var info: card.there && card.event.child ? card.event.child : null
                readonly property bool open: child.info !== null && ["nobody", "reopened", "declined"].indexOf(child.info.state) >= 0

                spacing: 4

                CopyText {
                    objectName: "eventHolder"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: child.info ? child.info.line : ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.text
                }
                CopyText {
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    visible: child.info !== null && child.info.back !== ""
                    Layout.fillWidth: true
                    text: child.info ? child.info.back : ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.muted
                }
                CopyText {
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    visible: child.open && (child.info.why !== "" || (child.info.busy || "") !== "")
                    Layout.fillWidth: true
                    text: child.info ? [child.info.why, child.info.busy || ""].filter(w => w !== "").join(" ") : ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.muted
                }
                Flow {
                    visible: child.info !== null && child.info.writable === true
                    Layout.fillWidth: true
                    spacing: 8

                    Repeater {
                        model: card.childAnswers(child.info)

                        delegate: Button {
                            id: answer

                            required property var modelData

                            objectName: "eventHolderAnswer"
                            text: card.theme.plain(answer.modelData.label)
                            highlighted: answer.modelData.proposed === true
                            onClicked: card.take(answer.modelData.who)
                        }
                    }
                }
                // Who brings the child back, when another than who takes it (PART=BACK).
                PlainComboBox {
                    readonly property var choices: ["none", "me", "other"]

                    objectName: "eventChildBack"
                    visible: child.info !== null && child.info.writable === true && !child.open && (child.info.other || "") !== ""
                    Layout.fillWidth: card.narrow
                    Layout.preferredWidth: card.narrow ? -1 : 260
                    model: child.info ? [card.sioul.text("holder-back-same"), card.sioul.text("holder-me"), card.theme.plain(child.info.other || "")] : []
                    currentIndex: child.info ? Math.max(0, choices.indexOf(child.info.back_who || "none")) : 0
                    Accessible.name: child.info ? card.sioul.textWith("holder-back", "child", child.info.child || "") : ""
                    onActivated: index => card.take("back-" + choices[index])
                }
                PlainComboBox {
                    readonly property var choices: child.info ? [""].concat(child.info.kinds.map(k => k.id)) : [""]

                    objectName: "eventChildKind"
                    visible: child.info !== null && child.info.writable === true
                    Layout.fillWidth: card.narrow
                    Layout.preferredWidth: card.narrow ? -1 : 260
                    model: child.info ? [card.sioul.text("holder-kind-none")].concat(child.info.kinds.map(k => card.theme.plain(k.label))) : []
                    currentIndex: child.info ? Math.max(0, choices.indexOf(child.info.kind)) : 0
                    Accessible.name: card.sioul.text("holder-kind")
                    onActivated: index => {
                        card.said(card.sioul.setChildKind(card.event.key, choices[index]))
                        card.read()
                    }
                }
            }
        }
    }
    // When to leave, Before, Getting there, Bring and Coming back (composed tasks'
    // part F, the unified agenda's parts 4 and 6): one next step named, the others
    // folded; the legs as they will be once moved with it, a doubt said plainly;
    // nothing asks to tick, and a step left open costs nothing. A leg's own card:
    // what it is to its appointment, and × to untie it.
    ColumnLayout {
        id: part

        objectName: "eventCardBefore"

        // `appointmentView` (pairs.rs `AppointmentView`): {leave_at, line, preparation, before, more,
        // bring, to_do_before, before_tasks, getting_there, coming_back, steps_after, set_aside, leg_of}.
        property var shown: null
        readonly property var legOf: part.shown && part.shown.leg_of ? part.shown.leg_of : null
        // What to do before it: the tasks tied to this time of it, its preparation's steps, else
        // the preparation itself while it has none open.
        readonly property var before: {
            const steps = part.shown ? (part.shown.to_do_before || []).concat(part.shown.before || []) : []
            return steps.length === 0 && pairing.shown && pairing.shown.task ? [pairing.shown.task] : steps
        }
        // « À faire avant » (creation design §4): every task before this time of it, its box,
        // its open steps under it, × to untie it (never deleting it). Read as the pairing lists
        // them (`before_tasks`); an older answer's steps alone, else.
        readonly property var rows: part.shown && part.shown.before_tasks !== undefined ? part.shown.before_tasks : part.before.map(t => ({ uid: t.uid, title: t.title, done: false, read_only: false, steps: [] }))
        // Those ticked here, kept ticked until the event is read again without them.
        property var done: ({})
        // Never on an appointment that will not be (cancelled, declined), nor a task's block opened
        // as an event (review of ab7daa4, later 15). A series and a whole day take journeys (J4).
        readonly property bool legsTaken: card.there && !card.making && !card.isTask && part.legOf === null && card.event.cancelled !== true && card.event.declined !== true && (card.event.task || "") === ""

        function read() {
            card.read()
        }

        // Whether its Bring lists an item of the task `uid`.
        function holds(uid) {
            return (part.shown && part.shown.bring ? part.shown.bring : []).some(group => group.items.some(item => item.task === uid))
        }

        // A box of Bring not written (`taskSaves`, "check"): said, set aside so that the
        // task's later changes go on, and the box back as its task's file says.
        function tickFailed() {
            const saves = card.sioul.taskSaves ? JSON.parse(card.sioul.taskSaves) : {}
            for (const uid in saves) {
                if (saves[uid].failed === "check" && part.holds(uid)) {
                    card.sioul.status = card.sioul.textWith("task-save-failed-check", "problem", saves[uid].problem)
                    card.sioul.setAsideTaskSave(uid)
                    part.read()
                    return
                }
            }
        }

        // "13:10 – 13:35 Bus 24", its doubt said.
        function legText(leg) {
            return leg.when + "  " + (leg.unconfirmed ? card.sioul.textWith("legs-unconfirmed", "leg", leg.title) : leg.title) + ((leg.stuck || "") !== "" ? "\n" + leg.stuck : "")
        }

        // « + » ▸ « Trajet » (journeys J2): the journey's editor in place, made at the choice of
        // its way; the modal leg form is no longer opened from here.
        function addLeg() {
            const editor = journeyEditor.now() as JourneyEditor
            editor.ask(part, card.event.key, card.event.start, card.event.end)
        }

        visible: part.shown !== null && ((part.shown.line || "") !== "" || part.rows.length > 0 || part.legOf !== null || (card.tiesBefore && card.added.before === true))
        Layout.fillWidth: true
        spacing: 4

        CopyText {
            objectName: "eventCardLeave"
            sioul: card.sioul
            theme: card.theme
            activeFocusOnTab: false
            copyButton: false
            visible: !!part.shown && (part.shown.line || "") !== ""
            Layout.fillWidth: true
            text: part.shown ? part.shown.line || "" : ""
            wrapMode: TextEdit.Wrap
            color: card.theme.text
        }
        // A leg: "Before Doctor (14:00) · moves with it", opened by a tap; its doubt; × unties it.
        // Made only on a leg's card.
        Loader {
            objectName: "eventCardLegPart"
            active: part.legOf !== null
            visible: active
            Layout.fillWidth: true

            sourceComponent: Component {
                ColumnLayout {
                    spacing: 4

                    RowLayout {
                        objectName: "eventCardLegOf"
                        visible: part.legOf !== null
                        Layout.fillWidth: true

                        // Its way (journeys J2), at the head of its line: how it goes; faint while
                        // unsaid; its menu writes another.
                        Pill {
                            id: wayPill

                            readonly property string way: part.legOf !== null ? part.legOf.way || "" : ""

                            objectName: "eventWayPill"
                            theme: card.theme
                            wordsWidth: card.wordsRoom
                            readOnly: !card.mine
                            faint: wayPill.way === ""
                            iconName: "go-next"
                            word: card.sioul.text(wayPill.way !== "" ? "journey-way-" + wayPill.way : "journey-way")
                            Accessible.name: card.sioul.text("journey-way") + ": " + wayPill.word
                            Accessible.description: wayPill.readOnly ? card.reason : ""
                            chosen: wayPill.readOnly ? whyPopup.at(wayPill) : card.wayMenu !== null && card.wayMenu.visible
                            onClicked: wayPill.readOnly ? whyPopup.ask(wayPill, wayPill.word, card.reason) : card.menuOf("way").popup(wayPill, 0, wayPill.height)
                        }
                        Label {
                            Layout.fillWidth: true
                            text: part.legOf ? part.legOf.line : ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: card.theme.accent

                            TapHandler {
                                cursorShape: Qt.PointingHandCursor
                                onTapped: card.host.follow({ kind: "event", srcKey: part.legOf.key, srcStart: part.legOf.start, title: part.legOf.title })
                            }
                        }
                        RemoveButton {
                            objectName: "eventCardUntieLeg"
                            visible: card.editable
                            what: card.sioul.text("leg-untie")
                            onClicked: {
                                card.said(card.sioul.untieLeg(card.event.key))
                                part.read()
                            }
                        }
                    }
                    // Who drives (journeys J5, « Qui conduit »): offered by car or another way, or
                    // once said; one person, asked on the holder line (never a guest).
                    AssigneesRow {
                        objectName: "eventDriver"
                        readonly property var driver: part.legOf !== null ? part.legOf.driver || null : null
                        visible: driver !== null || (card.mine && part.legOf !== null && ["car", "other"].indexOf(part.legOf.way || "") >= 0)
                        Layout.fillWidth: true
                        sioul: card.sioul
                        theme: card.theme
                        title: card.sioul.text("journey-driver")
                        editable: card.mine
                        people: driver !== null ? [{ name: driver.name || "", address: driver.address || "", contact: "" }] : []
                        onChanged: people => {
                            const last = people.length > 0 ? people[people.length - 1] : null
                            card.sioul.setJourneyDriver(card.event.key, last ? last.name : "", last ? last.address : "")
                            part.shown = Object.assign({}, part.shown, { leg_of: Object.assign({}, part.legOf, { driver: last ? { name: last.name, address: last.address, answer: "needs-action" } : null, driver_mine: false }) })
                        }
                    }
                    // Asked of the person: « On vous demande de conduire. », and the two answers.
                    RowLayout {
                        objectName: "eventDriveAsked"
                        visible: part.legOf !== null && part.legOf.driver_mine === true && (part.legOf.driver || {}).answer === "needs-action"
                        Layout.fillWidth: true

                        Label {
                            Layout.fillWidth: true
                            text: card.sioul.text("journey-driver-asks")
                            wrapMode: Text.Wrap
                            color: card.theme.text
                        }
                        Button {
                            objectName: "eventDriveYes"
                            text: card.sioul.text("holder-i-take-it")
                            onClicked: card.sioul.answerDrive(card.event.key, true)
                        }
                        Button {
                            objectName: "eventDriveNo"
                            text: card.sioul.text("holder-not-this-time")
                            onClicked: card.sioul.answerDrive(card.event.key, false)
                        }
                    }
                    // Someone else's answer, in a word; « L'inviter… » when they cannot see the journey
                    // (no agenda they share): the event's form, its guests, by the person's own press.
                    RowLayout {
                        objectName: "eventDriverState"
                        readonly property var driver: part.legOf !== null ? part.legOf.driver || null : null
                        visible: driver !== null && part.legOf.driver_mine !== true
                        Layout.fillWidth: true

                        Label {
                            Layout.fillWidth: true
                            readonly property string who: parent.driver ? parent.driver.name || parent.driver.address || "" : ""
                            text: !parent.driver ? "" : card.sioul.textWith(parent.driver.answer === "accepted" ? "journey-driver-takes" : parent.driver.answer === "declined" ? "journey-driver-declined" : "journey-driver-asked", "who", who)
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: card.theme.muted
                        }
                        Button {
                            objectName: "eventDriverInvite"
                            visible: card.mine && part.legOf !== null && part.legOf.driver_sees !== true
                            text: card.sioul.text("journey-invite")
                            onClicked: card.edit()
                        }
                    }
                    // A journey with a guest its appointment moved away from (J5): said, never moved.
                    CopyText {
                        objectName: "eventJourneyStuck"
                        sioul: card.sioul
                        theme: card.theme
                        activeFocusOnTab: false
                        copyButton: false
                        visible: part.legOf !== null && (part.legOf.stuck || "") !== ""
                        Layout.fillWidth: true
                        text: part.legOf ? part.legOf.stuck || "" : ""
                        wrapMode: TextEdit.Wrap
                        color: card.theme.muted
                    }
                    CopyText {
                        sioul: card.sioul
                        theme: card.theme
                        activeFocusOnTab: false
                        copyButton: false
                        visible: part.legOf !== null && part.legOf.unconfirmed === true
                        Layout.fillWidth: true
                        text: card.sioul.text("leg-unconfirmed")
                        wrapMode: TextEdit.Wrap
                        color: card.theme.muted
                    }

                }
            }
        }
        // What to do before it, each task with its box, which says it done; its words open it;
        // × unties it, never deleting it; its open steps under it, each with its box.
        DetailHead {
            theme: card.theme
            objectName: "eventBeforeHead"
            visible: part.rows.length > 0 || (card.tiesBefore && card.added.before === true)
            text: card.sioul.text("appointment-to-do-before")
        }
        // One row each, a task's open steps under it, indented (one flat list: a card keeps its
        // objects few, tst_cards.qml's budget).
        Repeater {
            model: part.rows.reduce((all, r) => all.concat([Object.assign({}, r, { step: false })]).concat((r.steps || []).map(st => ({ uid: st.uid, title: st.title, step: true, done: false, read_only: st.read_only === true || r.read_only === true }))), [])

            delegate: RowLayout {
                id: toDo

                required property var modelData
                readonly property bool ticked: part.done[toDo.modelData.uid] !== undefined ? part.done[toDo.modelData.uid] === true : toDo.modelData.done === true

                Layout.fillWidth: true
                Layout.leftMargin: toDo.modelData.step ? 24 : 0
                spacing: 4

                CheckBox {
                    objectName: toDo.modelData.step ? "eventCardToDoStepBox" : "eventCardToDoBox"
                    padding: 0
                    // A task still to make (a new event's, held) has nothing to tick yet.
                    enabled: toDo.modelData.read_only !== true && toDo.modelData.fresh !== true
                    checked: toDo.ticked
                    Accessible.name: toDo.modelData.title
                    onToggled: {
                        part.done = Object.assign({}, part.done, { [toDo.modelData.uid]: checked })
                        card.sioul.setTaskStatus(toDo.modelData.uid, checked ? "completed" : "needs-action")
                    }
                }
                Label {
                    objectName: toDo.modelData.step ? "eventCardToDoStep" : "eventCardToDoBefore"
                    Layout.fillWidth: true
                    text: toDo.modelData.title
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: toDo.ticked ? card.theme.muted : card.theme.text

                    TapHandler {
                        cursorShape: Qt.PointingHandCursor
                        onTapped: {
                            if (toDo.modelData.fresh !== true)
                                card.host.follow({ kind: "task", owner: toDo.modelData.uid, title: toDo.modelData.title })
                        }
                    }
                }
                // × on a task's row, made only where it unties.
                Loader {
                    // Never on a task only read: its tie cannot be taken away there (review 8 R8-9).
                    active: !toDo.modelData.step && toDo.modelData.read_only !== true && card.tiesBefore && !!part.shown && part.shown.before_tasks !== undefined
                    visible: active

                    sourceComponent: Component {
                        RemoveButton {
                            objectName: "eventBeforeUntie"
                            what: card.sioul.text("pair-untie-task")
                            onClicked: card.beforeTie(toDo.modelData.uid, toDo.modelData.title, false)
                        }
                    }
                }
            }
        }
        // One field: finds an open task by its title (never one listed), or makes one from the
        // words typed (« Créer la tâche « … » »), in the list for new tasks, for this time of it.
        Loader {
            id: beforeLoader

            objectName: "eventBeforeDetail"
            // Made where the pairing lists its tasks (an older answer lists steps alone), or asked.
            // No appointment's view read yet (its pairing's task alone): none (a TypeError in a log of 24 December).
            active: card.tiesBefore && ((part.rows.length > 0 && !!part.shown && part.shown.before_tasks !== undefined) || card.added.before === true)
            visible: active
            Layout.fillWidth: true

            sourceComponent: Component {
                TextField {
                    id: beforeField

                    property var matches: []
                    // Words typed for one event are not another's.
                    readonly property int opened: card.host.opened

                    onOpenedChanged: {
                        beforeField.clear()
                        beforeField.matches = []
                        beforeFound.close()
                    }

                    function take(line) {
                        if (line.create)
                            card.beforeMade(line.title)
                        else
                            card.beforeTie(line.uid, line.title, true)
                        beforeField.clear()
                        beforeField.matches = []
                        beforeFound.close()
                    }

                    objectName: "eventBeforeField"
                    placeholderText: card.sioul.text("event-before-add")
                    onTextEdited: {
                        const words = beforeField.text.trim()
                        const listed = part.rows.map(r => r.uid)
                        // Those listed left out before the search counts its twelve; a task only read is
                        // never offered, its tie could not be written (review 8 N6).
                        beforeField.matches = words === "" ? [] : JSON.parse(card.sioul.searchTasks(beforeField.text, listed.join("\n")) || "[]").filter(t => listed.indexOf(t.uid) < 0 && t.read_only !== true).concat([{ uid: "", title: words, create: true }])
                        if (beforeField.matches.length > 0)
                            beforeFound.open()
                        else
                            beforeFound.close()
                    }
                    Keys.onReturnPressed: {
                        if (beforeField.matches.length > 0)
                            beforeField.take(beforeField.matches[0])
                    }
                    Keys.onEnterPressed: {
                        if (beforeField.matches.length > 0)
                            beforeField.take(beforeField.matches[0])
                    }
                    // This Escape is the field's, before the card's or the page's beside it.
                    Keys.onShortcutOverride: event => {
                        if (event.key === Qt.Key_Escape && beforeField.text !== "")
                            event.accepted = true
                    }
                    Keys.onEscapePressed: {
                        beforeField.clear()
                        beforeFound.close()
                    }

                    Popup {
                        id: beforeFound

                        y: beforeField.height
                        width: beforeField.width
                        padding: 4

                        background: PopupGround {
                            theme: card.theme
                        }

                        ListView {
                            id: beforeList

                            implicitHeight: Math.min(contentHeight, 240)
                            width: parent.width
                            clip: true
                            model: beforeField.matches

                            delegate: ItemDelegate {
                                id: beforeOption

                                required property var modelData

                                objectName: beforeOption.modelData.create ? "eventBeforeCreate" : "eventBeforeFound"
                                width: beforeList.width
                                // "&" doubled: a button reads one as a key to underline.
                                text: (beforeOption.modelData.create ? card.sioul.textWith("task-waits-create", "title", card.theme.plain(beforeOption.modelData.title)) : card.theme.plain(beforeOption.modelData.title)).replace(/&/g, "&&")
                                onClicked: beforeField.take(beforeOption.modelData)
                            }
                        }
                    }
                }
            }
        }
        Label {
            visible: !!part.shown && (part.shown.more || 0) > 0
            text: card.sioul.textArgs("appointment-more", JSON.stringify({ n: part.shown ? part.shown.more || 0 : 0 }))
            textFormat: Text.PlainText
            color: card.theme.muted
        }
    }
    // Its notes, read, ticked and written in the same place; an invitation's are its sender's
    // words: read only, no box to tick.
    CardNotes {
        id: notesBlock

        objectName: "eventNotes"
        visible: card.there && notesBlock.shown
        Layout.fillWidth: true
        sioul: card.sioul
        theme: card.theme
        window: card.window
        markdown: card.there ? card.event.notes || "" : ""
        editing: card.editing
        writable: card.mine
        tickable: card.there && !card.event.read_only && (card.isTask || card.event.with_others !== true)
        // An item made a task of its own; a step, of a task's list.
        converts: tickable
        steps: card.isTask
        onConvert: (line, to) => card.making ? null : card.said(card.isTask ? card.sioul.convertItem("task", card.event.task, line, to) : card.sioul.convertItem("event", card.event.key, line, to))
        onCheck: (line, state) => card.tick(line, state)
        onSaveAsked: text => card.saveNotes(text)
        onEditAsked: card.editing = true
        onDoneAsked: card.editing = false
    }
    // What it needs (« Ce qu'il faut », shared supplies B4), after its notes: shown on an event
    // that has some, or chosen in « + ». At its heading's right, one thing: « Préparer… » while
    // no task gathers for it, then the words that open that task (« il manque 4 », « tout y est »).
    // Made only on an event that shows it (the card's budget of objects).
    Loader {
        objectName: "eventNeeds"
        active: card.there && !card.isTask && !card.making && ((card.event.needs || []).length > 0 || card.added.needs === true)
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                spacing: 2

                RowLayout {
                    Layout.fillWidth: true

                    DetailHead {
                        theme: card.theme
                        text: card.sioul.text("needs-section")
                    }
                    Button {
                        objectName: "eventNeedsPrepare"
                        visible: card.there && (card.event.needs || []).length > 0
                        flat: true
                        text: card.theme.plain(card.gathering === null ? card.sioul.text("needs-prepare") : card.gathering.missing > 0 ? card.sioul.textArgs("needs-missing-count", JSON.stringify({ n: card.gathering.missing })) : card.sioul.text("needs-all-there"))
                        onClicked: {
                            if (card.gathering !== null)
                                card.host.follow({ kind: "task", owner: card.gathering.uid, title: "" })
                            else
                                prepareMenu.popup()
                        }

                        SioulMenu {
                            id: prepareMenu

                            objectName: "eventNeedsPrepareMenu"

                            MenuItem {
                                objectName: "eventPrepare:shopping"
                                text: card.sioul.text("needs-shopping")
                                onTriggered: card.said(card.sioul.prepareSupplies(JSON.stringify(["sioul:event/" + card.event.uid]), "shopping"))
                            }
                            MenuItem {
                                objectName: "eventPrepare:bring"
                                text: card.sioul.text("needs-bring")
                                onTriggered: card.said(card.sioul.prepareSupplies(JSON.stringify(["sioul:event/" + card.event.uid]), "bring"))
                            }
                            // « Qui » and « Liste » chosen, other things added from a selection: the sheet.
                            MenuItem {
                                objectName: "eventPrepare:sheet"
                                text: card.sioul.text("needs-prepare-more")
                                onTriggered: {
                                    if (typeof card.window.openPrepareSheet === "function")
                                        card.window.openPrepareSheet(["sioul:event/" + card.event.uid])
                                }
                            }
                        }
                    }
                }
                NeedLines {
                    objectName: "eventNeedLines"
                    Layout.fillWidth: true
                    sioul: card.sioul
                    theme: card.theme
                    // The person's own words: in the event, or their own file for one that may not be written.
                    editable: card.there && (card.mine || card.event.with_others === true || card.event.read_only === true)
                    value: card.there ? card.event.needs || [] : []
                    whose: card.host.opened
                    onBegun: card.add("needs")
                    onEdited: value => card.change({ field: "needs", value: value }, { needs: value })
                }
            }
        }
    }

    // What there is to pay (« À payer »), as what it needs: shown on an event that has some, or chosen in « + ».
    Loader {
        objectName: "eventPays"
        active: card.there && !card.isTask && !card.making && ((card.event.to_pay || []).length > 0 || card.added.pay === true)
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                spacing: 2

                DetailHead {
                    theme: card.theme
                    text: card.sioul.text("pay-section")
                }
                PayLines {
                    objectName: "eventPayLines"
                    Layout.fillWidth: true
                    sioul: card.sioul
                    theme: card.theme
                    // The person's own: in the event, or their own file for one that may not be written.
                    editable: card.there && (card.mine || card.event.with_others === true || card.event.read_only === true)
                    value: card.there ? card.event.to_pay || [] : []
                    whose: card.host.opened
                    onBegun: card.add("pay")
                    onEdited: value => card.change({ field: "pay", value: value }, { to_pay: value })
                }
            }
        }
    }

    // The details it has, each under its heading: getting there, what to bring, coming back.
    ColumnLayout {
        visible: part.shown !== null && ((part.shown.set_aside || []).length > 0 || (part.shown.bring || []).length > 0 || (part.shown.getting_there || []).length > 0 || (part.shown.coming_back || []).length > 0 || (part.shown.steps_after || []).length > 0)
        Layout.fillWidth: true
        spacing: 4

        // Getting there: the legs before it, in time order; a tap opens the leg. Made only when it has some.
        Loader {
            active: !!part.shown && (part.shown.getting_there || []).length > 0
            visible: active
            Layout.fillWidth: true

            sourceComponent: Component {
                ColumnLayout {
                    spacing: 4

                    DetailHead {
                        theme: card.theme
                        visible: !!part.shown && ((part.shown.getting_there || []).length > 0)
                        text: card.sioul.text("appointment-getting-there")
                    }
                    Repeater {
                        model: part.shown ? part.shown.getting_there || [] : []

                        delegate: Label {
                            id: going

                            required property var modelData

                            objectName: "eventCardLeg"
                            Layout.fillWidth: true
                            text: part.legText(going.modelData)
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: card.theme.accent
                            font.italic: going.modelData.unconfirmed

                            TapHandler {
                                cursorShape: Qt.PointingHandCursor
                                onTapped: card.host.follow({ kind: "event", srcKey: going.modelData.key, srcStart: going.modelData.start, title: going.modelData.title })
                            }
                        }
                    }
                }
            }
        }
        Repeater {
            model: part.shown ? part.shown.bring || [] : []

            delegate: ColumnLayout {
                id: group

                required property var modelData

                Layout.fillWidth: true
                spacing: 2

                Label {
                    Layout.topMargin: 4
                    text: group.modelData.name !== "" ? group.modelData.name : card.sioul.text("appointment-bring")
                    textFormat: Text.PlainText
                    font.bold: true
                    color: card.theme.text
                }
                Repeater {
                    model: group.modelData.items

                    delegate: CheckBox {
                        id: bring

                        required property var modelData

                        objectName: "eventCardBring"
                        Layout.fillWidth: true
                        text: card.theme.plain(bring.modelData.text)
                        checked: bring.modelData.done
                        // Ticked in its task's notes, the box showing it at once: written off the
                        // window's thread (`tickItem`); read again once written (`part.holds`).
                        onToggled: card.said(card.sioul.tickItem("task", bring.modelData.task, bring.modelData.line, bring.checked ? "done" : "open", bring.modelData.text))
                    }
                }
                Label {
                    visible: group.modelData.more > 0
                    text: card.sioul.textArgs("appointment-more", JSON.stringify({ n: group.modelData.more }))
                    textFormat: Text.PlainText
                    color: card.theme.muted
                }
            }
        }
        // Coming back: the legs after it, then the steps that come after it; another task tied
        // to it. Made only when there is one of them.
        Loader {
            active: !!part.shown && ((part.shown.coming_back || []).length > 0 || (part.shown.steps_after || []).length > 0)
            visible: active
            Layout.fillWidth: true

            sourceComponent: Component {
                ColumnLayout {
                    spacing: 4

                    DetailHead {
                        theme: card.theme
                        visible: !!part.shown && ((part.shown.coming_back || []).concat(part.shown.steps_after || []).length > 0)
                        text: card.sioul.text("appointment-coming-back")
                    }
                    Repeater {
                        model: part.shown ? part.shown.coming_back || [] : []

                        delegate: Label {
                            id: back

                            required property var modelData

                            objectName: "eventCardLeg"
                            Layout.fillWidth: true
                            text: part.legText(back.modelData)
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: card.theme.accent
                            font.italic: back.modelData.unconfirmed

                            TapHandler {
                                cursorShape: Qt.PointingHandCursor
                                onTapped: card.host.follow({ kind: "event", srcKey: back.modelData.key, srcStart: back.modelData.start, title: back.modelData.title })
                            }
                        }
                    }
                    Repeater {
                        model: part.shown ? part.shown.steps_after || [] : []

                        delegate: Label {
                            id: later

                            required property var modelData

                            Layout.fillWidth: true
                            text: "·  " + later.modelData.title
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: card.theme.accent

                            TapHandler {
                                cursorShape: Qt.PointingHandCursor
                                onTapped: card.host.follow({ kind: "task", owner: later.modelData.uid, title: later.modelData.title })
                            }
                        }
                    }
                }
            }
        }
        // What it set aside by itself once over (its steps before it left open, its task): each
        // can come back, and is never set aside again by it. Made only when there is one.
        Loader {
            objectName: "eventCardSetAside"
            active: !!part.shown && (part.shown.set_aside || []).length > 0
            visible: active
            Layout.fillWidth: true

            sourceComponent: Component {
                ColumnLayout {
                    spacing: 4

                    Label {
                        Layout.topMargin: 4
                        text: card.sioul.text(card.status === "cancelled" ? "appointment-cancelled-with" : "appointment-set-aside")
                        textFormat: Text.PlainText
                        font.bold: true
                        color: card.theme.text
                    }
                    Repeater {
                        model: part.shown ? part.shown.set_aside || [] : []

                        delegate: RowLayout {
                            id: aside

                            required property var modelData

                            Layout.fillWidth: true

                            CopyText {
                                sioul: card.sioul
                                theme: card.theme
                                activeFocusOnTab: false
                                copyButton: false
                                Layout.fillWidth: true
                                text: aside.modelData.title
                                wrapMode: TextEdit.Wrap
                                color: card.theme.muted
                            }
                            Button {
                                objectName: "eventCardBringBack"
                                flat: true
                                text: card.sioul.text("appointment-bring-back")
                                onClicked: {
                                    const uid = aside.modelData.uid
                                    card.actsOff.act("bring-back", { uid: uid }, () => card.sioul.bringBack(uid), answer => {
                                        card.said(answer.error || "")
                                        part.read()
                                    })
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    // Getting there and getting ready: kept free around it.
    Loader {
        objectName: "eventMarginsDetail"
        active: card.around && card.shows("margins")
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                id: kept

                // The minutes offered, its own among them.
                function minutes(own) {
                    const all = [0, 5, 10, 15, 20, 30, 45, 60, 90, 120]
                    return all.indexOf(own) >= 0 ? all : all.concat([own]).sort((a, b) => a - b)
                }

                function words(m) {
                    return m < 60 ? m + " min" : Math.floor(m / 60) + " h" + (m % 60 ? " " + (m % 60 < 10 ? "0" : "") + m % 60 : "")
                }

                function keep(side, m) {
                    const next = Object.assign({}, card.margins, { [side]: m })
                    card.edits({ margins: next }, next)
                }

                spacing: 4

                // Time before and after reserved for the event itself (16u); getting there is a
                // journey of its own, an event (« Trajet », below).
                DetailHead {
                    theme: card.theme
                    text: card.sioul.text("event-margins")
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 10

                    Repeater {
                        model: ["before", "after"]

                        delegate: Row {
                            id: side

                            required property string modelData
                            readonly property var choices: kept.minutes(card.margins[side.modelData])

                            spacing: 10

                            Label {
                                height: minutesBox.height
                                verticalAlignment: Text.AlignVCenter
                                text: card.sioul.text("event-kept-" + side.modelData)
                                color: card.theme.muted
                            }
                            PlainComboBox {
                                id: minutesBox

                                objectName: "eventMargin:" + side.modelData
                                width: 110
                                model: side.choices.map(m => card.theme.plain(kept.words(m)))
                                currentIndex: side.choices.indexOf(card.margins[side.modelData])
                                Accessible.name: card.sioul.text("task-field-" + side.modelData)
                                onActivated: index => kept.keep(side.modelData, side.choices[index])
                            }
                        }
                    }
                }
            }
        }
    }
    // What it asks and gives back (CostTiles.qml), each saved as given.
    Loader {
        objectName: "eventCostsDetail"
        active: card.around && card.shows("costs")
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                id: costs

                function give(values) {
                    card.edits({ demands: Object.assign({ cognitive: null, emotional: null, anxiety: null, body: null, gain: null }, card.fields.demands, values) }, null)
                }

                spacing: 6

                DetailHead {
                    theme: card.theme
                    text: card.sioul.text("task-detail-costs")
                }
                CostTiles {
                    Layout.fillWidth: true
                    sioul: card.sioul
                    theme: card.theme
                    values: card.fields.demands || ({})
                    onEdited: (name, value) => costs.give({ [name]: value })
                }
            }
        }
    }
    // Busy or free (« Indisponible », its TRANSP), when it departs from the usual.
    Loader {
        objectName: "eventBusyDetail"
        active: card.there && !card.isTask && card.shows("busy")
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            Switch {
                id: busySwitch

                objectName: "eventCardBusy"
                enabled: card.event.busy_writable === true
                // Busy, yet left out of an availability's busy times by a word of its agenda (Agenda ⚙ ▸
                // Your availability ▸ What these busy times show): said in the switch's own words, no row.
                text: card.theme.plain(card.event.marked_busy === true && (card.event.busy_left_out || "") !== "" ? card.event.busy_left_out : card.sioul.text("busy"))
                checked: card.there && card.event.marked_busy === true
                onToggled: {
                    card.add("busy")
                    // One changed time of a series: that time alone (its RECURRENCE-ID, review B7).
                    card.change({ field: "busy", value: busySwitch.checked, rid: card.event.rid || "" }, { marked_busy: busySwitch.checked })
                    busySwitch.checked = Qt.binding(() => card.there && card.event.marked_busy === true)
                }
            }
        }
    }
    // It counts as time for you (docs/areas.md, "Time for you"): yours, on another's meeting too.
    Loader {
        objectName: "eventForYouDetail"
        active: card.around && card.shows("for-you")
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            WrapSwitch {
                id: forYouSwitch

                objectName: "eventCardForYouSwitch"
                text: card.sioul.text("event-for-you")
                checked: card.there && card.event.for_you === true
                onToggled: {
                    card.add("for-you")
                    card.edits({ for_you: forYouSwitch.checked }, { for_you: forYouSwitch.checked })
                    forYouSwitch.checked = Qt.binding(() => card.there && card.event.for_you === true)
                }
            }
        }
    }
    // A meeting you organize: what its invitation does now, in one line (`invitationLine`):
    // waiting for an account, with the way to Accounts; not known to have left, with "Send it
    // again"; about to leave; guests its server gave no sign for, with "Send it by mail"; or
    // made before Sioul sent invitations itself, with "Send the invitation now".
    // Made only while it has something to say: an event's card keeps its objects few.
    Loader {
        id: invitation

        property var shown: ({ line: "", act: "" })

        function read() {
            card.read()
        }

        active: (invitation.shown.line || "") !== ""
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                spacing: 4

                CopyText {
                    objectName: "eventCardInviteLine"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: invitation.shown.line || ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.text
                    font.pixelSize: 13
                }
                Button {
                    objectName: "eventCardInviteAct"
                    Layout.fillWidth: true
                    Layout.maximumWidth: implicitWidth
                    // Each act's button: Open Accounts, Send the invitation now, Send it by mail, Send it again.
                    readonly property var words: ({ "accounts": "invite-waiting-open", "send-now": "invite-send-now", "send-by-mail": "invite-send-by-mail", "send-again": "invite-send-again" })

                    visible: (invitation.shown.act || "") !== ""
                    text: card.sioul.text(words[invitation.shown.act] || "invite-send-now")
                    onClicked: {
                        if (invitation.shown.act === "accounts") {
                            card.window.openAccounts()
                            return
                        }
                        card.said(card.sioul.invitationAct(card.event.key, invitation.shown.act))
                        invitation.read()
                    }
                }
            }
        }
    }
    // The record a client has of it, which opens over their page.
    Repeater {
        model: card.records

        delegate: Button {
            id: record

            required property var modelData

            objectName: "eventCardRecord"
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            flat: true
            text: card.theme.plain(record.modelData.words)
            onClicked: card.window.showClientRecord(record.modelData.client, record.modelData.row)
        }
    }
    // What it is tied to: its first three, then "and 2 others", which opens the chain of ties,
    // the frame's (`tiesUri`); Add, Link to… and Links are the toolbar at the card's bottom.
    tiesUri: card.source ? card.source.uri : ""
    tiesName: "eventTies"

    // From the right: ⋮, then what is done with the event, with its words.
    actions: [
        ToolButton {
            id: moreButton

            objectName: "eventCardMore"
            visible: card.there && (card.statusChosen || card.canBeTask || card.isTask || card.invitation !== "")
            implicitWidth: 36
            flat: true
            icon.name: "overflow-menu"
            icon.color: card.theme.text
            Accessible.name: card.sioul.text("ui-more-details")
            onClicked: barMenu.now().popup(moreButton, 0, moreButton.height)
        },
        Button {
            objectName: "eventCardTask"
            visible: card.isTask
            text: card.sioul.text("agenda-open-task")
            onClicked: card.host.follow({ kind: "task", owner: card.event.task, title: card.event.summary })
        },
        Button {
            objectName: "eventCardDirections"
            visible: card.wayShown && !card.placeOnline
            icon.name: "go-next"
            icon.color: card.theme.text
            text: card.sioul.text("map-directions")
            onClicked: card.directions()
        },
        // Held online: its call's page, in the browser.
        Button {
            objectName: "eventCardPlaceLink"
            visible: card.wayShown && card.placeLink !== ""
            icon.name: "go-next"
            icon.color: card.theme.text
            text: card.theme.plain(card.sioul.textWith("event-open-link", "host", card.placeHost))
            onClicked: card.window.openOutside(card.placeLink)
        },
        // Invited, its message still in the mail: your answer, from here; once given, what it
        // is, and the three again. Made only then: two objects on any other card.
        Loader {
            active: card.invitation !== "" && card.answer !== "needs-action"
            visible: active

            sourceComponent: Component {
                Button {
                    id: answerButton

                    objectName: "eventCardAnswer"
                    text: card.sioul.text("event-answered-" + card.answer) + "  ▾"
                    onClicked: answerMenu.now().popup(answerButton, 0, answerButton.height)
                }
            }
        },
        Loader {
            active: card.invitation !== "" && card.answer === "needs-action"
            visible: active

            sourceComponent: Component {
                Row {
                    spacing: 6

                    Button {
                        objectName: "eventCardAccept"
                        highlighted: true
                        icon.name: "dialog-ok-apply"
                        icon.color: card.theme.text
                        text: card.sioul.text("invite-accept")
                        onClicked: card.reply("accepted")
                    }
                    Button {
                        objectName: "eventCardDecline"
                        icon.name: "dialog-cancel"
                        icon.color: card.theme.text
                        text: card.sioul.text("invite-decline")
                        onClicked: card.reply("declined")
                    }
                }
            }
        }
    ]

    // Your answer to its invitation ("accepted", "tentative", "declined"), shown at once.
    function reply(answer) {
        card.sioul.answerInvitation(card.invitation, answer)
        card.event = Object.assign({}, card.event, { own_answer: answer })
    }

    // The message that brought its invitation, while it is in your mail (`invitationOf`); "" for none.
    property string invitation: ""

    // Its line among what did not reach its server, read with the event; null when it has none.
    // (A page's stand-in for Sioul without it: none.)
    property var refused: null
    // An open task that gathers for it (« Les courses », shared supplies B4): {uid, missing}; null for none.
    property var gathering: null

    // Its card among what did not reach its server: the cause and the ways out (RefusedCard.qml).
    Later {
        id: refusedCard

        sourceComponent: Component {
            RefusedCard {
                sioul: card.sioul
                theme: card.theme
            }
        }
    }

    // A meeting you organize deleted, the whole of it or one time: who hears of it. Made the first time.
    Later {
        id: tellsDelete

        sourceComponent: Component {
            ConfirmDialog {
                objectName: "eventCardDeleteTells"
                sioul: card.sioul
                theme: card.theme
                onConfirmed: card.deleteNow(card.deleteOnlyThis)
            }
        }
    }

    // A meeting you organize given a status: who hears of it. Made the first time.
    Later {
        id: tellsStatus

        sourceComponent: Component {
            ConfirmDialog {
                objectName: "eventCardStatusTells"
                sioul: card.sioul
                theme: card.theme
                onConfirmed: card.setStatusNow(card.statusAsked)
            }
        }
    }

    // A repeating event deleted: this time, or every time.
    Later {
        id: deleteChoice

        sourceComponent: Component {
            WhichTimes {
                sioul: card.sioul
                theme: card.theme
                onChosen: onlyThis => card.chosenDelete(onlyThis)
            }
        }
    }

    Later {
        id: convertChoice

        sourceComponent: Component {
            ConfirmDialog {
                sioul: card.sioul
                theme: card.theme
                onConfirmed: card.toTask(card.converting)
            }
        }
    }

    Later {
        id: eventDialog

        sourceComponent: Component {
            EventDialog {
                sioul: card.sioul
                theme: card.theme
                keeper: card.host.keeper
                onClosed: card.formClosed()
            }
        }
    }

    // « Lier à… » on a new event: the thing chosen is held (`heldTies`), nothing tied until it is
    // made. Made at its first press (`tiePicker`): no item on a card that never asks it.
    property var tiePickerMade: null
    function tiePicker() {
        if (card.tiePickerMade === null)
            card.data.push(card.tiePickerMade = tiePickerForm.createObject(card))
        return card.tiePickerMade
    }

    Component {
        id: tiePickerForm

        LinkPicker {
            objectName: "eventTiePicker"
            sioul: card.sioul
            theme: card.theme
            chooseOnly: true
            onChosen: item => card.holdTie(item)
        }
    }

    // « + » ▸ « Trajet »: the journey's editor (JourneyEditor.qml, journeys J2).
    Later {
        id: journeyEditor

        sourceComponent: Component {
            JourneyEditor {
                sioul: card.sioul
                theme: card.theme
                width: Math.min(400, card.width - 2 * card.pad)
                onMade: part.read()
            }
        }
    }

    // A pill that does not edit, pressed: its whole value, then one line of why.
    Popup {
        id: whyPopup

        property string whole: ""
        property string why: ""

        function at(pill) {
            return whyPopup.visible && whyPopup.parent === pill
        }

        function ask(pill, whole, why) {
            whyPopup.parent = pill
            whyPopup.y = pill.height
            whyPopup.whole = whole
            whyPopup.why = why
            whyPopup.open()
        }

        objectName: "eventWhy"
        padding: 10
        background: PopupGround {
            theme: card.theme
        }
        margins: card.pad
        width: Math.min(320, card.width - 2 * card.pad)

        contentItem: ColumnLayout {
            spacing: 6

            Label {
                Layout.fillWidth: true
                text: whyPopup.whole
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: card.theme.text
            }
            Label {
                objectName: "eventWhyLine"
                visible: whyPopup.why !== ""
                Layout.fillWidth: true
                text: whyPopup.why
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: card.theme.muted
            }
        }
    }

    // What it is for (16u): work, admin, leisure, several ticked; « Comme son agenda » last.
    // Self-care or chore said on its pill or in « + »: a repeating event's for this time (`rid`).
    function setMeaning(word) {
        card.change({ field: "meaning", value: word, rid: card.event.rid || "" }, { meaning: word })
    }

    function setArea(area, on) {
        const was = (card.event.area || "").split("+").filter(a => a !== "")
        const now = ["work", "admin", "household", "leisure"].filter(a => a === area ? on : was.indexOf(a) >= 0).join("+")
        card.change({ field: "area", value: now }, { area: now !== "" ? now : (card.event.area_agenda || ""), area_own: now !== "" && now !== (card.event.area_agenda || "") })
    }

    // The agendas it can go to (`calendars`).
    Later {
        id: agendaMenu

        sourceComponent: Component {
            SioulMenu {
                id: agendas

                objectName: "eventAgendaMenu"

                Instantiator {
                    model: card.calendars

                    delegate: MenuItem {
                        required property var modelData

                        objectName: "eventAgenda:" + modelData.id
                        text: card.theme.plain(modelData.short || modelData.name)
                        checkable: true
                        checked: card.form !== null && card.form.calendar === modelData.id
                        onTriggered: {
                            if (card.form === null || card.form.calendar !== modelData.id)
                                card.change({ field: "calendar", value: modelData.id }, { calendar: modelData.short || modelData.name, color: modelData.color || null })
                        }
                    }

                    onObjectAdded: (index, object) => agendas.insertItem(index, object)
                    onObjectRemoved: (index, object) => agendas.removeItem(object)
                }
            }
        }
    }

    // Its three states: their pill's menu, and the first lines of ⋮.
    component StateItem: MenuItem {
        id: stateItem

        property string value: ""

        objectName: "eventCardStatus-" + stateItem.value
        visible: card.statusChosen
        height: visible ? implicitHeight : 0
        text: card.sioul.text("event-status-" + stateItem.value)
        checkable: true
        checked: (card.status || "confirmed") === stateItem.value
        onTriggered: card.setStatus(stateItem.value)
    }

    // A journey's way, one of six (exclusive): written at once, on a thread, said with Undo;
    // and « + » ▸ « Trajet pour… » (journeys A3): the events around it, then its day, one
    // chosen making this event its journey (`tieJourney`, on a thread, said with Undo). Each
    // made the first time it is asked for (`menuOf`), never with the card.
    property SioulMenu wayMenu: null
    property SioulMenu journeyForMenu: null

    function menuOf(which) {
        // In the card's `data`, where leaving the card finds them to close (TypingEnds.qml).
        if (which === "way") {
            if (card.wayMenu === null)
                card.data.push(card.wayMenu = wayMenuMade.createObject(card) as SioulMenu)
            return card.wayMenu
        }
        if (card.journeyForMenu === null)
            card.data.push(card.journeyForMenu = journeyForMade.createObject(card) as SioulMenu)
        return card.journeyForMenu
    }

    Component {
        id: wayMenuMade

        SioulMenu {
            id: ways

            objectName: "eventWayMenu"

            Instantiator {
                model: ["walk", "bike", "car", "bus", "train", "other"]

                delegate: MenuItem {
                    required property string modelData

                    objectName: "eventWay:" + modelData
                    text: card.sioul.text("journey-way-" + modelData)
                    checkable: true
                    checked: part.legOf !== null && (part.legOf.way || "") === modelData
                    onTriggered: {
                        if (part.legOf !== null && (part.legOf.way || "") !== modelData) {
                            card.sioul.setJourneyWay(card.event.key, modelData)
                            part.shown = Object.assign({}, part.shown, { leg_of: Object.assign({}, part.legOf, { way: modelData }) })
                        }
                    }
                }

                onObjectAdded: (index, object) => ways.insertItem(index, object)
                onObjectRemoved: (index, object) => ways.removeItem(object)
            }
        }
    }

    Component {
        id: journeyForMade

        SioulMenu {
            id: targets

            property var found: []

            function ask(at) {
                targets.found = JSON.parse(card.sioul.journeyTargets(card.event.key) || "[]")
                targets.popup(at, 0, at.height)
            }

            objectName: "eventJourneyForMenu"

            MenuItem {
                objectName: "eventJourneyForNone"
                visible: targets.found.length === 0
                height: visible ? implicitHeight : 0
                enabled: false
                text: card.sioul.text("journey-for-none")
            }
            Instantiator {
                model: targets.found

                delegate: MenuItem {
                    required property var modelData

                    objectName: "eventJourneyFor:" + modelData.key
                    text: card.theme.plain(modelData.when + "  " + card.theme.plain(modelData.title))
                    onTriggered: card.sioul.tieJourney(card.event.key, modelData.key)
                }

                onObjectAdded: (index, object) => targets.insertItem(index + 1, object)
                onObjectRemoved: (index, object) => targets.removeItem(object)
            }
        }
    }

    Later {
        id: stateMenu

        sourceComponent: Component {
            SioulMenu {
                StateItem {
                    value: "confirmed"
                }
                StateItem {
                    value: "tentative"
                }
                StateItem {
                    value: "cancelled"
                }
            }
        }
    }

    Later {
        id: whenEditor

        // When it last closed (ms): the press under way is the one that did, just before.
        property real closedAt: 0
        function closedJustNow(): bool {
            return Date.now() - whenEditor.closedAt < 100
        }

        sourceComponent: Component {
            EventWhenEditor {
                sioul: card.sioul
                theme: card.theme
                locale: card.window.sioulLocale
                width: Math.min(440, card.width - 2 * card.pad)
                whose: card.host.opened
                event: card.event
                form: card.form
                reminds: card.reminds
                remind: card.reminder.remind || ""
                remindFree: card.reminder.free === true
                writable: card.timed
                repeatable: card.mine
                formOffered: card.mine || card.organized
                formOnly: card.organized
                why: card.reason
                conflicts: whenPill.conflicts
                findPeople: card.findPeople
                findForWork: card.findForWork
                onTimesChanged: times => card.setTimes(times)
                onAboutToHide: whenEditor.closedAt = Date.now()
                onRepeatChanged: fields => card.edits(fields, null)
                onRemindChosen: value => {
                    card.reminder = Object.assign({}, card.reminder, { remind: value })
                    card.change({ field: "reminder", value: value }, null)
                }
                onFormAsked: card.edit()
            }
        }
    }

    Later {
        id: placeEditor

        sourceComponent: Component {
            EventPlaceEditor {
                sioul: card.sioul
                theme: card.theme
                width: Math.min(400, card.width - 2 * card.pad)
                whose: card.host.opened
                location: card.there ? card.event.location : ""
                title: card.title
                calendar: card.form !== null ? card.form.calendar || "" : ""
                writable: card.mine
                why: card.organized ? "" : card.reason
                mapState: card.mapState
                mapSaid: card.mapSaid
                point: card.point
                onPlaceWritten: (place, geo) => {
                    card.point = null
                    card.mapState = ""
                    // Nothing written takes its place off, its pointer too (review 19, R19-4).
                    card.edits(place === "" ? { location: "", geo: geo, place: {} } : { location: place, geo: geo }, { location: place, geo: geo })
                }
                // A place named with « @ » (places §2.3): one of the person's by its id, or a card's address.
                onPointerChosen: (place, words) => {
                    card.point = null
                    card.mapState = ""
                    card.edits({ location: words, geo: "", place: place }, { location: words, geo: "" })
                }
                onMapAsked: card.showMap()
                onDirectionsAsked: card.directions()
                formOffered: card.organized
                onFormAsked: card.edit()
            }
        }
    }

    Later {
        id: guestsEditor

        sourceComponent: Component {
            EventGuests {
                sioul: card.sioul
                theme: card.theme
                width: Math.min(400, card.width - 2 * card.pad)
                people: card.people
                invited: card.invitation !== ""
                writable: card.mine || card.organized
                why: card.organized || card.mine ? "" : card.reason
                onContactAsked: key => card.window.openContact(key)
                onInvitationAsked: card.openInvitation()
                onInviteAsked: card.edit()
            }
        }
    }

    // The message that invited you, in Mail's reader through the window's one opener, by the
    // event's UID as the mail's index knows it (the unified mailbox's part 2).
    function openInvitation() {
        card.window.openMail({ invitation: card.event.uid || "", organizer: card.event.organizer || "", file: card.invitation })
    }

    Later {
        id: answerMenu

        sourceComponent: Component {
            SioulMenu {
                MenuItem {
                    text: card.sioul.text("invite-accept")
                    onTriggered: card.reply("accepted")
                }
                MenuItem {
                    text: card.sioul.text("invite-maybe")
                    onTriggered: card.reply("tentative")
                }
                MenuItem {
                    text: card.sioul.text("invite-decline")
                    onTriggered: card.reply("declined")
                }
            }
        }
    }

    // ⋮: its states, then what is rarer.
    Later {
        id: barMenu

        sourceComponent: Component {
            SioulMenu {
                objectName: "eventCardMenu"

                StateItem {
                    value: "confirmed"
                }
                StateItem {
                    value: "tentative"
                }
                StateItem {
                    value: "cancelled"
                }
                MenuItem {
                    objectName: "eventCardMaybe"
                    visible: card.answer === "needs-action"
                    height: visible ? implicitHeight : 0
                    text: card.sioul.text("invite-maybe")
                    onTriggered: card.reply("tentative")
                }
                // The message that invited you, while it is in your mail.
                MenuItem {
                    objectName: "eventCardInvitation"
                    visible: card.invitation !== ""
                    height: visible ? implicitHeight : 0
                    text: card.sioul.text("event-its-invitation")
                    onTriggered: card.openInvitation()
                }
                MenuItem {
                    visible: card.there && card.event.location !== "" && !card.wayShown && !card.placeOnline
                    height: visible ? implicitHeight : 0
                    text: card.sioul.text("map-directions")
                    onTriggered: card.directions()
                }
                MenuItem {
                    visible: card.placeLink !== "" && !card.wayShown
                    height: visible ? implicitHeight : 0
                    text: card.theme.plain(card.sioul.textWith("event-open-link", "host", card.placeHost))
                    onTriggered: card.window.openOutside(card.placeLink)
                }
                // Which it is, a task or an appointment, is yours to say.
                MenuItem {
                    objectName: "agenda-change-kind"
                    visible: card.isTask || card.canBeTask
                    height: visible ? implicitHeight : 0
                    text: card.isTask ? card.sioul.text("agenda-make-appointment") : card.sioul.text("agenda-make-task")
                    onTriggered: card.changeKind()
                }
            }
        }
    }

    // « + »: what the event has not yet, a line each.
    Later {
        id: moreMenu

        sourceComponent: Component {
            SioulMenu {
                id: adds

                component Add: MenuItem {
                    property bool offered: false

                    visible: offered
                    height: visible ? implicitHeight : 0
                }

                objectName: "eventMoreMenu"

                Add {
                    objectName: "eventAdd:place"
                    offered: (card.mine || card.organized) && card.event.location === ""
                    text: card.sioul.text("event-where")
                    onTriggered: {
                        if (card.organized) {
                            card.edit()
                            return
                        }
                        card.add("place")
                        placeEditor.now().ask(placePill)
                    }
                }
                Add {
                    objectName: "eventAdd:guests"
                    offered: card.mine && card.others.length === 0
                    text: card.sioul.text("invite-field")
                    onTriggered: card.edit()
                }
                Add {
                    objectName: "eventAdd:repeat"
                    offered: card.mine && card.event.recurring !== true
                    text: card.sioul.text("task-detail-repeat")
                    onTriggered: whenEditor.now().ask(whenPill)
                }
                Add {
                    objectName: "eventAdd:remind"
                    offered: card.reminds.length > 0 && (card.reminder.remind || "") === ""
                    text: card.sioul.text("event-remind")
                    onTriggered: whenEditor.now().ask(whenPill)
                }
                // Self-care or chore, on a phone while unsaid: its pill is not shown there (`meaningPill`).
                Repeater {
                    model: card.theme.compact && meaningPill.meaning === "" && card.there && !card.isTask && areaPill.sayable ? ["chore", "care"] : []

                    delegate: Add {
                        required property string modelData

                        objectName: "eventAdd:meaning-" + modelData
                        offered: true
                        text: card.sioul.text("task-meaning-" + modelData)
                        onTriggered: card.setMeaning(modelData)
                    }
                }
                Add {
                    objectName: "eventAdd:notes"
                    offered: card.mine && !card.editing && (card.event.notes || "") === ""
                    text: card.sioul.text("task-detail-notes")
                    onTriggered: {
                        card.editing = true
                        Qt.callLater(notesBlock.focusText)
                    }
                }
                // « À faire avant » (creation design §4): its field, to find or make the tasks; it
                // replaces « Ajouter des étapes et une liste » and « Prendre « … » comme ses étapes ».
                Add {
                    objectName: "eventAdd:before"
                    offered: card.tiesBefore && part.rows.length === 0 && card.added.before !== true
                    text: card.sioul.text("appointment-to-do-before")
                    onTriggered: {
                        card.add("before")
                        Qt.callLater(() => {
                            const before = beforeLoader.item as Item
                            if (before)
                                before.forceActiveFocus()
                        })
                    }
                }
                // « Ce qu'il faut » (shared supplies B4): what it needs, a line each.
                Add {
                    objectName: "eventAdd:needs"
                    offered: card.there && !card.isTask && !card.shows("needs") && (card.event.needs || []).length === 0
                    text: card.sioul.text("needs-section")
                    onTriggered: card.add("needs")
                }
                // « À payer »: a line a sum, beside the time kept around it.
                Add {
                    objectName: "eventAdd:pay"
                    offered: card.there && !card.isTask && card.added.pay !== true && (card.event.to_pay || []).length === 0
                    text: card.sioul.text("pay-section")
                    onTriggered: card.add("pay")
                }
                Add {
                    objectName: "eventAdd:margins"
                    offered: card.around && !card.shows("margins")
                    text: card.sioul.text("event-margins")
                    onTriggered: card.add("margins")
                }
                Add {
                    objectName: "eventAdd:costs"
                    offered: card.around && !card.shows("costs")
                    text: card.sioul.text("task-detail-costs")
                    onTriggered: card.add("costs")
                }
                Add {
                    objectName: "eventAdd:busy"
                    offered: card.event !== null && card.event.busy_writable === true && !card.shows("busy")
                    text: card.sioul.text("busy")
                    onTriggered: card.add("busy")
                }
                Add {
                    objectName: "eventAdd:for-you"
                    offered: card.around && !card.shows("for-you")
                    text: card.sioul.text("event-for-you")
                    onTriggered: card.add("for-you")
                }
                // A ride or a walk before or after it (part E5): an event of its own, which holds
                // the time of getting there (16u), never the margins above.
                Add {
                    objectName: "eventCardAddLeg"
                    offered: part.shown !== null && part.legsTaken
                    text: card.sioul.text("event-add-journey")
                    onTriggered: part.addLeg()
                }
                // An event already there made a journey of another (a train ticket's): never
                // one that has journeys of its own, nor a meeting with others (`mine`).
                Add {
                    objectName: "eventCardJourneyFor"
                    offered: part.shown !== null && card.mine && part.legOf === null && (part.shown.getting_there || []).length === 0 && (part.shown.coming_back || []).length === 0 && card.event.recurring !== true && card.event.cancelled !== true && (card.event.task || "") === ""
                    text: card.sioul.text("journey-for")
                    onTriggered: card.menuOf("journeyFor").ask(addPill)
                }
            }
        }
    }

    // A repeating event's hours changed: this time, or every time.
    Later {
        id: whichTimes

        sourceComponent: Component {
            WhichTimes {
                objectName: "eventWhichTimes"
                sioul: card.sioul
                theme: card.theme
                // It names its event, and answers for it whatever the card shows then.
                readonly property bool keepsItsThing: true
                onChosen: onlyThis => card.answerTimes(onlyThis)
            }
        }
    }
}
