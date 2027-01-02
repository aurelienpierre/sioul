// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Sioul as the cards of an event, a task, a meal and a date asked see it (tst_cards.qml,
// tst_rowheights.qml, tst_typing.qml): little data, and what each card asks kept in `calls`.
// Made up: no real calendar, no real person.

import QtQuick

QtObject {
    id: mock

    property string status: ""
    property var calls: []
    property bool past: false
    // What was put on the clipboard.
    property var copied: []

    function copyText(words) {
        mock.copied = mock.copied.concat([words])
        return true
    }

    // What the cards follow.
    signal agendaChanged()
    signal tasksChanged()
    signal linksChanged()
    signal healthViewChanged()
    // A new reading published, or its tie index made: the cards' ties read again.
    signal tiesRead()
    // Things made from a mail (Add…), each tied to it once a reading holds it (`madeRead`):
    // the task made from the form ("t9"), and one of every other kind Add… ties to a mail.
    readonly property string offer: "mid:offer@example.org"
    readonly property var madeFromMail: ["sioul:task/t9", "sioul:event/fit-shelves", "sioul:note/Inbox%2Fquote.md", "sioul:contact/ana", "sioul:person/ana", "sioul:project/shelves", "sioul:paper/quote", "sioul:contract/shelves", "sioul:movement/deposit", "sioul:budget/home", "sioul:supply/screws", "sioul:bookmark/shop", "sioul:site/shop"]
    property bool madeRead: false
    // A weekly appointment's two times, s1 and s2: its card read by its time.
    readonly property real s1: 4000172800
    readonly property real s2: 4000777600
    // What the event's form reads now (moved since, by a drag or another device).
    property string formStart: "2096-10-01T09:00"
    property string formEnd: "2096-10-01T10:00"
    // The meal's times that day as they are now.
    property string mealFrom: "12:10"
    property string mealTo: "13:00"
    property var events: ({
        "/c/bus.ics": { id: "event:c/bus.ics", key: "/c/bus.ics", uid: "bus", start: 3999997800, end: 3999999300, all_day: false, summary: "Bus 24", when: "Monday · 08:30 – 08:55", before: 0, after: 0, location: "", categories: ["Health", "Errands"], calendar: "Personal", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "" },
        "/c/car.ics": { id: "event:c/car.ics", key: "/c/car.ics", uid: "car", start: 3999997800, end: 3999999300, all_day: false, summary: "By car", when: "Monday · 08:30 – 08:55", before: 0, after: 0, location: "", categories: ["Health", "Errands"], calendar: "Personal", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "" },
        "/c/ride.ics": { id: "event:c/ride.ics", key: "/c/ride.ics", uid: "ride", start: 3999997800, end: 3999999300, all_day: false, summary: "Ride", when: "Monday · 08:30 – 08:55", before: 0, after: 0, location: "", categories: ["Health", "Errands"], calendar: "Personal", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "" },
        "/c/lesson.ics": { id: "event:c/lesson.ics", key: "/c/lesson.ics", uid: "lesson", start: 4000020000, end: 4000023600, all_day: false, summary: "Lesson", when: "Monday · 14:33 – 15:33", before: 0, after: 0, location: "", calendar: "Lessons", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "", marked_busy: false, busy_writable: true, busy_why: "", whose: "Kim's agenda", another_persons: true },
        "/c/dentist.ics": { id: "event:c/dentist.ics", key: "/c/dentist.ics", uid: "dentist", start: 4000000000, end: 4000003600, all_day: false, summary: "Dentist", when: "Monday · 09:00 – 10:00", before: 15, after: 0, location: "Rue Blanche", calendar: "Personal", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "", marked_busy: true, busy_writable: true },
        "/c/board.ics": { id: "event:c/board.ics", key: "/c/board.ics", uid: "board", start: 4000172800, end: 4000176400, all_day: false, summary: "Board", when: "Wednesday · 09:00 – 10:00", before: 0, after: 0, location: "", calendar: "Personal", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: true, task: "", list: "", notes: "", organizer: "chair@example.org", attendees: [], why: "", marked_busy: true, busy_writable: false },
        "/c/lea/swim.ics": { id: "event:c/lea/swim.ics", key: "/c/lea/swim.ics", uid: "swim", start: 4000010000, end: 4000013600, all_day: false, summary: "Swimming", when: "Monday · 11:46 – 12:46", before: 0, after: 0, location: "Pool", calendar: "Léa", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "",
            child: { kind: "activity", kinds: [{ id: "activity", label: "holder-kind-activity" }, { id: "dentist", label: "holder-kind-dentist" }], state: "nobody", line: "holder-line-nobody", back: "", other: "Sam", proposal: "other", why: "holder-why-custody", busy: "holder-busy", writable: true } },
        // A meeting with others, to be confirmed, at a place with its point (the event card, 5 November 2026).
        "/c/review.ics": { id: "event:c/review.ics", key: "/c/review.ics", uid: "review", start: 4000260000, end: 4000263600, all_day: false, summary: "Review", when: "Thursday · 09:00 – 10:00", before: 0, after: 0, location: "Rue Blanche", calendar: "Work", color: null, recurring: false, cancelled: false, tentative: true, read_only: false, with_others: true, task: "", list: "", notes: "", organizer: "Chair", attendees: [], why: "", status: "tentative", own_answer: "needs-action", geo: "48.880000;2.330000", for_you: false, for_you_line: "This falls in your time for you (09:00 to 10:30).",
            people: [{ name: "Chair", address: "chair@example.org", answer: "", organizer: true, optional: false, contact: "", you: false }, { name: "Anne Exemple", address: "anne@example.org", answer: "accepted", organizer: false, optional: false, contact: "/contacts/anne.vcf", you: false }, { name: "bob@example.net", address: "bob@example.net", answer: "needs-action", organizer: false, optional: true, contact: "", you: false }] },
        // A weekly meeting you organize: its status and its times deleted say first who hears of it.
        "/c/planning.ics": { id: "event:c/planning.ics", key: "/c/planning.ics", uid: "planning", start: 4000346400, end: 4000350000, all_day: false, summary: "Planning", when: "Friday · 10:00 – 11:00", before: 0, after: 0, location: "", calendar: "Work", color: null, recurring: true, cancelled: false, tentative: false, read_only: false, with_others: true, organized: true, task: "", list: "", notes: "", organizer: "You", attendees: [], why: "", status: "confirmed", people: [] },
        "/c/holidays.ics": { id: "event:c/holidays.ics", key: "/c/holidays.ics", uid: "holidays", start: 4000086400, end: 4000090000, all_day: false, summary: "Town fair", when: "Tuesday · 09:00 – 10:00", before: 0, after: 0, location: "", calendar: "Holidays", color: null, recurring: false, cancelled: false, tentative: false, read_only: true, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "This calendar can only be read." }
    })

    // The keys, but the card's faint pills in their English words: a phone's first row of pills
    // is measured (`test_a_card_read_keeps_its_bars_and_title_in_sight`), and three keys
    // longer than their words wrapped it where the words fit (« Corvée ou soin de soi », 15g).
    readonly property var pillWords: ({ "task-pill-area-empty": "Domain", "task-pill-meaning-empty": "Chore or self-care", "task-pill-category-empty": "Category" })
    // A language's words for a test that measures them (review 41 R41-3: « Fait », « Temporiser… »).
    property var words: ({})
    function text(key) { return mock.words[key] || mock.pillWords[key] || key }
    // The event card's place, status and suggestions (5 November 2026): what was asked, recorded.
    property var kept: ({})
    property var saidOnce: []
    signal placesChanged
    signal addressesSuggested(string typed, string suggested)
    // A change asked of an event from its card, recorded under its field, ended at once.
    signal eventWritten(string key, string at, string problem)
    function changeEvent(key, order) {
        const asked = JSON.parse(order)
        mock.calls.push(Object.assign({ what: "change:" + asked.field, key: key }, asked))
        mock.eventWritten(key, key, "")
    }
    function statusSaid(key, status) { return key === "/c/planning.ics" ? JSON.stringify({ ask: "invite-ask-drafts" }) : "{}" }
    // A meeting you organize: its invitation's line (`invitationLine`), and Send the invitation now.
    property string inviteAct: ""
    property int invitationsSent: 0
    function invitationLine(key) { return JSON.stringify(key === "/c/planning.ics" && mock.inviteAct !== "" ? { line: "invite-send-now-line", act: mock.inviteAct } : { line: "", act: "" }) }
    function invitationAct(key, act) { mock.invitationsSent += 1; mock.inviteAct = ""; return "invite-send-now-done" }
    function deleteSaid(key, start, onlyThis) { return key === "/c/planning.ics" ? JSON.stringify({ ask: onlyThis ? "invite-delete-time-tells" : "invite-delete-tells" }) : "{}" }
    function eventPoint(geo, location) {
        if (geo !== "")
            return JSON.stringify({ lat: Number(geo.split(";")[0]), lon: Number(geo.split(";")[1]), from: "event" })
        return mock.kept[location] ? JSON.stringify(Object.assign({ from: "kept" }, mock.kept[location])) : "{}"
    }
    // A task tied « Avant » a meal from its card (`set_task_meal`).
    function setTaskMeal(uid, key, on) { mock.calls.push({ what: "setTaskMeal", uid: uid, key: key, on: on }) }
    function locatePlace(location) { mock.calls.push({ what: "locatePlace", location: location }); return "" }
    function firstTime(which) {
        if (mock.saidOnce.indexOf(which) >= 0)
            return false
        mock.saidOnce = mock.saidOnce.concat([which])
        return true
    }
    // A port nothing listens on: no tile is ever asked of a real server.
    function mapTiles() { return "http://127.0.0.1:9/" }
    function suggestsAddresses() { return true }
    function addressService() { return "Photon (komoot)" }
    function suggestAddresses(typed) {
        mock.calls.push({ what: "suggestAddresses", typed: typed })
        mock.addressesSuggested(typed, JSON.stringify({ used: ["Rue Blanche"], found: [{ label: "Rue Blanche", lat: 1, lon: 2 }, { label: "3 Rue des Exemples 99999 Exempleville", lat: 45.5, lon: 4.25 }], service: "Photon (komoot)" }))
    }
    function keepPoint(label, lat, lon) { mock.calls.push({ what: "keepPoint", label: label, lat: lat, lon: lon }) }
    function zoneName() { return "Europe/Paris" }
    // The line of a time for you its hours fall in (`for_you::falls_line`): none here.
    function forYouFalls(start, end, clock) { return "" }
    function clockLine(start, end, clock) { return "" }
    function textWith(key, name, value) {
        // The timer's words on Start, as they read (their width is what the bar is about).
        const timer = mock.french ? { "task-timer-running": "En cours · ", "task-timer-paused": "En pause · ", "task-timer-running-short": "", "task-timer-paused-short": "‖ " }
                                  : { "task-timer-running": "Running · ", "task-timer-paused": "Paused · ", "task-timer-running-short": "", "task-timer-paused-short": "‖ " }
        if (timer[key] !== undefined)
            return timer[key] + value
        return mock.french && key === "wake-this-nap" ? "Réveil à la fin de cette sieste, à " + value : key + ":" + value
    }
    // The French sentence of a nap's alarm, the longest of the card's foot.
    property bool french: false
    function textArgs(key, args) { return key }
    // The event card's whole answer, as `ask("event-card")` makes it off the window's thread
    // (`agenda::event_card_whole`): made of this stand-in's readers, said by `answered`.
    signal answered(string key, string answer)
    property int cardAsks: 0
    // A date asked's card, as `ask("dated-card")` reads it off the window's thread
    // (`dated::card`): answered at once by `answered`, or held (`holdDated`) until
    // `answerDated()`.
    property int datedAsks: 0
    property bool holdDated: false
    property var datedHeld: []
    function answerDated() {
        const held = mock.datedHeld
        mock.datedHeld = []
        held.forEach(json => mock.answered("dated-card " + json, mock.datedCard(JSON.parse(json).kind, JSON.parse(json).key)))
    }
    function ask(kind, json) {
        // A task's card (TaskPanel.qml `taskAsk`): as `task` reads it, at once.
        if (kind === "task-card") {
            const answer = mock.task(JSON.parse(json).uid)
            mock.answered(kind + " " + json, answer)
            return answer
        }
        if (kind === "dated-card") {
            mock.datedAsks += 1
            if (mock.holdDated) {
                mock.datedHeld = mock.datedHeld.concat([json])
                return ""
            }
            const asked = JSON.parse(json)
            const answer = mock.datedCard(asked.kind, asked.key)
            mock.answered(kind + " " + json, answer)
            return answer
        }
        // An event's menu (EventMenu.qml): its file's card, as `agenda::event_card` reads it.
        if (kind === "event-menu") {
            const asked = JSON.parse(json)
            const answer = mock.eventCard(asked.key, asked.start) || "{}"
            mock.answered(kind + " " + json, answer)
            return answer
        }
        if (kind !== "event-card")
            return ""
        mock.cardAsks += 1
        const asked = JSON.parse(json)
        let read = JSON.parse(mock.eventCard(asked.key, asked.start) || "{}")
        if (read.key === undefined && asked.moved)
            read = JSON.parse(mock.eventCard(asked.key, 0) || "{}")
        const whole = { card: read }
        if (read.key !== undefined) {
            whole.reminder = JSON.parse(mock.eventReminder(read.key, read.start) || "{}")
            if ((read.task || "") === "") {
                whole.pairing = JSON.parse(mock.eventPairing(read.key) || "null")
                whole.appointment = JSON.parse(mock.appointmentView(read.key, read.start) || "{}")
            }
            whole.form = { edit: { title: read.summary, demands: {} }, calendar: "local/personal" }
            whole.calendars = JSON.parse(mock.calendars())
            whole.categories = ["Health"]
            whole.reminds = JSON.parse(mock.reminderChoices(""))
            whole.invitation = read.with_others === true ? mock.invitationOf(read.key) : ""
            whole.invitation_line = read.organized === true ? JSON.parse(mock.invitationLine(read.key) || "{}") : null
        }
        const answer = JSON.stringify(whole)
        mock.answered(kind + " " + json, answer)
        return answer
    }
    // An event's time by its start (0: its next), as `agenda::event_card` reads it.
    function eventCard(key, start) {
        // One changed time of a series (its RECURRENCE-ID), and an event of a calendar free as a whole (review B7).
        if (key === "/c/choir.ics")
            return JSON.stringify({ id: "event:c/choir.ics", key: key, uid: "choir", start: 4000400000, end: 4000403600, all_day: false, summary: "Choir", when: "Friday", before: 0, after: 0, location: "", calendar: "Personal", color: null, recurring: true, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "", marked_busy: true, busy_writable: true, busy_why: "", rid: "20961005T090000Z" })
        // A booking service's placeholder, marked busy, left out of an availability by its word.
        if (key === "/c/closed.ics")
            return JSON.stringify({ id: "event:c/closed.ics", key: key, uid: "closed", start: 4000600000, end: 4000636000, all_day: false, summary: "Indisponible", when: "Monday", before: 0, after: 0, location: "", calendar: "Bookings", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "", marked_busy: true, busy_writable: true, busy_why: "", rid: "", busy_left_out: "Busy, except for “For Sam”" })
        if (key === "/c/market.ics")
            return JSON.stringify({ id: "event:c/market.ics", key: key, uid: "market", start: 4000500000, end: 4000503600, all_day: false, summary: "Market", when: "Saturday", before: 0, after: 0, location: "", calendar: "Holidays", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "", marked_busy: false, busy_writable: false, busy_why: "Its calendar is free as a whole.", rid: "" })
        if (key === "/c/yoga.ics") {
            const at = start === 0 ? mock.s1 : start
            if (at !== mock.s1 && at !== mock.s2)
                return "{}"
            return JSON.stringify({ id: "event:c/yoga.ics@" + at, key: key, uid: "yoga", start: at, end: at + 3600, all_day: false, summary: "Yoga", when: at === mock.s1 ? "Wednesday" : "Next Wednesday", before: 0, after: 0, location: "", calendar: "Personal", color: null, recurring: true, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "" })
        }
        const event = mock.events[key]
        return event && (start === 0 || start === event.start) ? JSON.stringify(event) : "{}"
    }
    // A free event of yours (`remind::of_event`): no reminder as usual, its Remind writable.
    function eventReminder(key, start) { return key === mock.remindKey ? JSON.stringify({ line: "event-reminds-none", remind: "", writable: true, free: mock.remindFree }) : "{}" }
    property string remindKey: ""
    property bool remindFree: true
    // As `remind::choices` gives them: "As usual" with its words for a free event beside.
    function ownReminderChoices(current, leave) { return JSON.stringify({ chips: JSON.parse(current).map(o => ({ label: o.when + ":" + o.how, own: o })), offers: [{ label: "own-offer", own: { when: "before", minutes: 15, how: "tell" } }] }) }
    function reminderChoices(current) { return JSON.stringify([{ value: "", label: "event-remind-usual", free: "event-remind-usual-free" }, { value: "none", label: "event-remind-none" }]) }
    function eventPairing(key) { return "null" }
    function related(uri) {
        // A thing made from a mail: the mail, once a reading holds the thing.
        if (mock.madeFromMail.indexOf(uri) >= 0)
            return JSON.stringify(mock.madeRead ? [{ uri: mock.offer, kind: "mail", title: "Two small changes", detail: "Ana Exemple", how: uri === "sioul:task/t9" ? "Made from" : "Linked", when: "", found: true, key: "/mail/offer.eml" }] : [])
        // A text's ties: the task made from it.
        if (uri === "sioul:text/0123456789abcdef0123456789abcdef")
            return JSON.stringify([{ uri: "sioul:task/sioul-text-1", kind: "task", title: "Fetch the parcel", detail: "Tasks", how: "made", found: true, key: "/tasks/parcel.ics" }])
        // A call's ties: the card of whom it was with, the task it made.
        if (uri.startsWith("sioul:call/"))
            return JSON.stringify([{ uri: "sioul:contact/noa", kind: "contact", title: "Noa Linden", detail: "", how: "contact", found: true, key: "/books/noa.vcf" }, { uri: "sioul:task/sioul-call-1", kind: "task", title: "Call back Noa Linden", detail: "Tasks", how: "made", found: true, key: "/tasks/call.ics" }])
        // A task with five ties: its card lists three, then "and 2 others".
        if (uri === "sioul:task/t61")
            return JSON.stringify([1, 2, 3, 4, 5].map(n => ({ uri: "sioul:note/tie-" + n + ".md", kind: "note", title: "Tie " + n, detail: "", how: "Linked", when: "", found: true, key: "tie-" + n })))
        return "[]"
    }
    // A text's card (`textCard`): one shown here, one gone (made up: fiction numbers only).
    function textCard(address) {
        if (address === "sioul:text/0123456789abcdef0123456789abcdef")
            return JSON.stringify({ there: true, address: address, conversation: "+33199001234", title: "A text from Noa Linden", when: "Wed 4 Nov 09:30", fields: ["From", "Noa Linden", "text-card-number", "01 99 00 12 34", "Written", "Wednesday 4 November 2026 at 09:30", "On the phone", "Pocket"], words: "The parcel waits at the shop until Friday.", parts: ["A picture (220 KB)"], deleted: true, number: "+33199001234" })
        return JSON.stringify({ there: false, gone: "text-card-gone" })
    }
    // A call's card (`callCard`): one still kept, one gone.
    function callCard(address) {
        if (address === "sioul:call/phone-1:1793000000000-in")
            return JSON.stringify({ there: true, address: address, title: "Missed call from Noa Linden", when: "Wed 4 Nov 09:30", fields: ["With", "Noa Linden", "call-card-number", "01 99 00 12 34", "When", "Wednesday 4 November 2026 at 09:30", "Which way", "They called you", "Answered", "No", "On the phone", "Pocket"] })
        return JSON.stringify({ there: false, gone: "Each phone keeps its calls a month: this one is no longer here." })
    }
    function deleteEvent(key, start, onlyThis) {
        mock.calls.push({ what: "deleteEvent", key: key, start: start, onlyThis: onlyThis })
        return ""
    }
    // A child's event (part 3): who takes it answered, its kind chosen.
    function takeChild(key, start, who) {
        mock.calls.push({ what: "takeChild", key: key, start: start, who: who })
        return ""
    }
    function setChildKind(key, kind) {
        mock.calls.push({ what: "setChildKind", key: key, kind: kind })
        return ""
    }
    function needItem(date, key) {
        // A night and a nap, their alarm at their end ringing that day or not (`rings`).
        const ends = { sleep: { key: "sleep", kind: "sleep", name: "Night", from: "22:00", to: "07:00", at: "23:00", detail: "winding down, bed at 23:00", minutes: 0, before: 60, after: 0, waking: "07:00" }, "nap:0": { key: "nap:0", kind: "nap", name: "Nap", from: "14:00", to: "14:35", at: "14:00", detail: "then 15 min to come back", minutes: 20, before: 0, after: 15, waking: "14:20" } }
        if (ends[key])
            return JSON.stringify({ date: date, title: "Monday 5 October", today: true, past: false, later: 15, ahead: false, item: Object.assign({ date: date, note: "", changed: false, added: false, quiet: false, off: false, past: false, alarm: mock.rings ? ends[key].waking : "", alarm_skipped: false, alarm_open: mock.rings, rings: mock.rings }, ends[key]) })
        if (key !== "meal:1")
            return "{}"
        return JSON.stringify({ date: date, title: "Monday 5 October", today: !mock.past, past: mock.past, later: 15, ahead: mock.ahead, item: { key: "meal:1", kind: "meal", name: "Lunch", from: mock.mealFrom, to: mock.mealTo, at: "12:30", detail: "eating from 12:30", note: "", changed: false, added: false, quiet: false, off: false, past: mock.past, minutes: 30, before: 20, after: 0, alarm: "", alarm_skipped: false, alarm_open: false } })
    }
    function changeNeed(edit) {
        mock.calls.push({ what: "changeNeed", edit: JSON.parse(edit) })
        return ""
    }
    // A meal of today not begun yet ("Had it" offered), and had.
    property bool ahead: false
    // The night's and the nap's alarm rings that day.
    property bool rings: false
    function hadNeed(edit) {
        mock.calls.push({ what: "hadNeed", edit: JSON.parse(edit) })
        return ""
    }
    function taskCardChoices() { return "{}" }
    function calendars() { return JSON.stringify([{ id: "local/personal", name: "Personal", color: null }]) }
    // The form's guests (decision 7 of the event card): suggested from this device, said before saving.
    function guestCompletions(typed) { return JSON.stringify(typed.toLowerCase().indexOf("an") === 0 ? ["Anne Exemple <anne@example.org>"] : []) }
    function inviteSaid(key, edit, calendar) {
        const e = JSON.parse(edit)
        mock.calls.push({ what: "inviteSaid", key: key, guests: e.guests })
        return JSON.stringify({ ask: (e.guests || []).length > 0 ? "invite-ask-server" : "" })
    }
    function eventForm(key) {
        mock.calls.push({ what: "eventForm", key: key })
        if (key === "/c/board.ics")
            return JSON.stringify({ edit: { title: "Board", location: "", notes: "", start: "2096-10-02T09:00", end: "2096-10-02T10:00", all_day: false, repeat: "", margins: { before: 0, after: 0 }, demands: {}, remind: "" }, calendar: "local/personal", calendar_name: "Personal", here_only: "", stays: "event-change-with-others", read_only: false, with_others: true, organized: false, guests: [] })
        // An away day its file says busy (TRANSP:OPAQUE): a mark said (review B13).
        if (key === "/c/away.ics")
            return JSON.stringify({ edit: { title: "Away", location: "", notes: "", start: "2096-10-06", end: "2096-10-06", all_day: true, repeat: "", margins: { before: 0, after: 0 }, demands: {}, remind: "", busy: true }, calendar: "local/personal", calendar_name: "Personal", here_only: "", stays: "", read_only: false, with_others: false, organized: false, guests: [] })
        // Another person's lesson (a co-worker's agenda): it reminds you of nothing, so no Remind (second review, item 7).
        if (key === "/c/lesson.ics")
            return JSON.stringify({ edit: { title: "Lesson", location: "", notes: "", start: "2096-10-04T09:00", end: "2096-10-04T10:00", all_day: false, repeat: "", margins: { before: 0, after: 0 }, demands: {}, remind: "" }, calendar: "local/lessons", calendar_name: "Lessons", here_only: "", stays: "", read_only: false, with_others: false, organized: false, guests: [], theirs: true })
        if (key === "/c/planning.ics")
            return JSON.stringify({ edit: { title: "Planning", location: "", notes: "", start: "2096-10-03T09:00", end: "2096-10-03T10:00", all_day: false, repeat: "", margins: { before: 0, after: 0 }, demands: {}, remind: "" }, calendar: "local/personal", calendar_name: "Personal", here_only: "", stays: "", read_only: false, with_others: false, organized: true, guests: [{ address: "anne@example.org", name: "Anne Exemple" }] })
        return JSON.stringify({ edit: { title: "Dentist", location: "Rue Blanche", notes: "", start: mock.formStart, end: mock.formEnd, all_day: false, repeat: "", margins: { before: 15, after: 0 }, demands: {}, remind: "" }, calendar: "local/personal", calendar_name: "Personal", here_only: "", stays: "", read_only: false })
    }
    function saveEvent(key, edit, calendar) {
        mock.calls.push({ what: "saveEvent", key: key, edit: JSON.parse(edit) })
        return ""
    }
    function eventToTaskLosses(key) { return "" }
    // Part F's view of an appointment: the dentist's, when to leave and its next step.
    property var appointments: ({})
    function appointmentView(key, start) {
        if (mock.appointments[key] !== undefined)
            return JSON.stringify(mock.appointments[key])
        // A leg's own card: what it is to its appointment (part E).
        // Journeys J5: a car journey whose driver, asked, cannot see it; one asked of the person.
        if (key === "/c/car.ics")
            return JSON.stringify({ uid: "car", key: key, title: "By car", line: "", before: [], more: 0, bring: [], getting_there: [], coming_back: [], steps_after: [], also: [], leg_of: { uid: "dentist", key: "/c/dentist.ics", title: "Dentist", start: 4000000000, side: "before", unconfirmed: false, line: "Before Dentist (09:00) · moves with it", way: "car", driver: { name: "Sam", address: "sam@example.org", answer: "needs-action" }, driver_mine: false, driver_sees: false, stuck: "The appointment moved to 10:00: this journey, with a guest, did not move." } })
        if (key === "/c/ride.ics")
            return JSON.stringify({ uid: "ride", key: key, title: "Ride", line: "", before: [], more: 0, bring: [], getting_there: [], coming_back: [], steps_after: [], also: [], leg_of: { uid: "dentist", key: "/c/dentist.ics", title: "Dentist", start: 4000000000, side: "before", unconfirmed: false, line: "Before Dentist (09:00) · moves with it", way: "car", driver: { name: "Me", address: "me@example.org", answer: "needs-action" }, driver_mine: true, driver_sees: true, stuck: "" } })
        if (key === "/c/bus.ics")
            return JSON.stringify({ uid: "bus", key: key, title: "Bus 24", line: "", before: [], more: 0, bring: [], getting_there: [], coming_back: [], steps_after: [], also: [], leg_of: { uid: "dentist", key: "/c/dentist.ics", title: "Dentist", start: 4000000000, side: "before", unconfirmed: true, line: "Before Dentist (09:00) · moves with it", way: "bus" } })
        if (key !== "/c/dentist.ics")
            return "{}"
        return JSON.stringify({ uid: "dentist", key: key, rid: mock.withToDo ? "20261110T100000Z" : "", to_do_before: mock.withToDo ? [{ uid: "slides", title: "Bring the slides" }] : [], title: "Dentist", leave_at: 3999999100, line: "Leave at 08:45 · Next: Find the card", preparation: { uid: "prep", title: "Prepare the dentist" }, before: [{ uid: "card", title: "Find the card" }], more: 2, bring: [{ name: "Bring", items: [{ task: "prep", line: 3, text: "Carte Vitale", done: false }], more: 0 }], getting_there: mock.withLegs ? [{ uid: "bus", key: "/c/bus.ics", title: "Bus 24", start: 3999997800, end: 3999999300, when: "08:30 – 08:55", unconfirmed: true }] : [], coming_back: mock.withLegs ? [{ uid: "home", key: "/c/home.ics", title: "Walk home", start: 4000004200, end: 4000005400, when: "10:10 – 10:30", unconfirmed: false }] : [], steps_after: mock.withLegs ? [{ uid: "next", title: "Book the next one" }] : [], also: mock.withLegs ? [{ uid: "papers", title: "The papers" }] : [], set_aside: mock.withAside ? [{ uid: "early", title: "Send the prescription" }] : [], leg_of: null })
    }
    property bool withToDo: false
    property bool withLegs: false
    property bool withAside: false
    function bringBack(uid) {
        mock.calls.push({ what: "bringBack", uid: uid })
        return JSON.stringify({ uid: uid })
    }
    function saveJourney(key, journey) {
        mock.calls.push({ what: "saveJourney", key: key, journey: JSON.parse(journey) })
        return ""
    }
    function untieLeg(key) {
        mock.calls.push({ what: "untieLeg", key: key })
        return ""
    }
    // « Trajet pour… » (journeys J2): the events around it, then its day.
    function journeyTargets(key) {
        return JSON.stringify(key === "/c/dentist.ics" ? [{ key: "/c/lunch.ics", title: "Lunch", when: "12:00 – 13:00" }, { key: "/c/evening.ics", title: "Evening", when: "20:00 – 21:00" }] : [])
    }
    function tieJourney(key, target) {
        mock.calls.push({ what: "tieJourney", key: key, target: target })
    }
    function setJourneyWay(key, way) {
        mock.calls.push({ what: "setJourneyWay", key: key, way: way })
    }
    function setJourneyDriver(key, name, address) {
        mock.calls.push({ what: "setJourneyDriver", key: key, name: name, address: address })
    }
    function answerDrive(key, yes) {
        mock.calls.push({ what: "answerDrive", key: key, yes: yes })
    }
    function invitationOf(key) { return key === "/c/board.ics" ? "/mail/board.eml" : "" }
    function answerInvitation(key, answer) { mock.calls.push({ what: "answerInvitation", key: key, answer: answer }) }
    function checkItem(kind, key, line, state) {
        mock.calls.push({ what: "checkItem", kind: kind, key: key, line: line, state: state })
        return ""
    }
    // A box of a task's notes ticked, written apart (`tickItem`); its cards told once written.
    signal itemsChanged(string kind, string keys)
    function tickItem(kind, key, line, state, words) {
        mock.calls.push({ what: "tickItem", kind: kind, key: key, line: line, state: state, words: words })
        return ""
    }
    // The notes as a tick leaves them (`tickedNotes`): the box on `line` given its mark.
    function tickedNotes(notes, line, state) {
        const rows = notes.split("\n")
        const found = /^(\s*[-*] \[)([ xX-])(\] )(.*)$/.exec(rows[line] || "")
        if (!found)
            return JSON.stringify({ error: "checklist-stale" })
        const was = found[2] === " " ? "open" : found[2] === "-" ? "skipped" : "done"
        const mark = state === "toggle" ? (was === "done" ? "open" : "done") : state
        rows[line] = found[1] + (mark === "done" ? "x" : mark === "skipped" ? "-" : " ") + found[3] + found[4]
        return JSON.stringify({ notes: rows.join("\n"), mark: mark, words: found[4] })
    }
    // A date asked's card (`datedCard`): a letter read from its scan, a paper, an invoice.
    function datedCard(kind, key) {
        if (kind === "letter" && key === "caf-1")
            return JSON.stringify({ there: true, kind: kind, key: key, title: "CAF", mark: "Date asked · four days left", when: "Friday 30 October", filled: true, read: true, lines: ["A request", "By Friday 30 October (“within two months”)"], edit: mock.letterTask ? "task" : "letter-dates", task: mock.letterTask, task_open: mock.letterTask !== "", into_agenda: true, can_task: true, file: "/notes/letters/caf.pdf", project: "", item: { deadline: "2096-10-30", appointment: "", time: "" } })
        if (kind === "invoice" && key === "2026-002")
            return JSON.stringify({ there: true, kind: kind, key: key, title: "2026-002 · Fernhill · €480", mark: "Invoice due · tomorrow", when: "Tuesday", filled: false, lines: [], edit: "none", why: "dated-invoice-record", number: "2026-002", paid: false })
        // Two papers whose holder text names nobody of the household: « Make a person of “…” ».
        if (kind === "paper" && (key === "pa-1" || key === "pa-2"))
            return JSON.stringify({ there: true, kind: kind, key: key, title: key === "pa-1" ? "Library card" : "School card", mark: "Valid until · in five days", when: "Friday", filled: true, lines: [], edit: "paper", item: { id: key }, texts: [key === "pa-1" ? "Noé Exemple" : "Kim Exemple"] })
        return JSON.stringify({ there: false })
    }
    // A person's acts (`personAct`), made by the forms' thread and told by `thingWritten`:
    // recorded, answered by the test itself.
    signal thingWritten(string token, string answer)
    property var personActs: []
    function personAct(token, act, json) {
        mock.personActs = mock.personActs.concat([{ token: token, act: act, args: JSON.parse(json) }])
    }
    property string letterTask: ""
    // A date asked's acts (`datedAct`), made by the forms' thread and told by `thingWritten`:
    // recorded, answered by the test itself.
    property var datedActs: []
    function datedAct(token, act, json) {
        mock.datedActs = mock.datedActs.concat([{ token: token, act: act, args: JSON.parse(json) }])
    }
    function letterDates(id, edit) {
        mock.calls.push({ what: "letterDates", id: id, edit: JSON.parse(edit) })
        return ""
    }

    // Two tasks, as `task(uid)` reads them; a task made from the form is "t9".
    function taskDetail(uid, title) {
        return { card: { title: title, status: "needs-action", read_only: false, due: "", estimate: 30, has_steps: false, spent: 0, stopped: "", tight: false, unblocks: [], waits: [], done_on: "" }, edit: { title: title, notes: "", area: "", billable: null, categories: [], demands: {}, due: "", energy: "", estimate: 30, felt: {}, kind: "", margins: { before: 0, after: 0 }, office_hours: "", office_times: [], parent: "", projects: [], repeat: "", start: "" }, steps: [], steps_total: "", waits_for: [], frees: [], sessions: [], related: [], area_tags: "", level: "", felt_on: "", ratio_line: "", pin: null, pin_minutes: 0, list: "Tasks", lists: [], parent_title: "", appointment: null, budget: null, limited: null, proposed: null, source: null, keeps_ties: false }
    }
    // A task's title as another program left it since the card opened (live refresh, `items_changed`).
    property string retitled: ""
    // The minutes spent on each of t3's steps in this turn (taskview.rs `step_minutes`).
    property var stepMinutes: [0, 0]
    // The first of t3's steps starts a wait (taskview.rs `step_waits`, `spread_said`).
    property bool spread: false
    function task(uid) {
        const titles = { t1: "Write the letter", t2: mock.retitled !== "" ? mock.retitled : "Call the office", t9: "Book the room", t3: "Going to the doctor", t4: "Bring the form", t5: "Fill the form", t6: "On a list of Google's", t7: "Bring the keys", t8: "Bring the key" }
        if (uid === "t4") {
            const detail = mock.taskDetail(uid, titles[uid])
            detail.keeps_ties = true
            return JSON.stringify(detail)
        }
        if (uid === "t5") {
            const detail = mock.taskDetail(uid, titles[uid])
            detail.keeps_ties = true
            detail.edit.due = "2096-11-10"
            return JSON.stringify(detail)
        }
        if (uid === "t6") {
            const detail = mock.taskDetail(uid, titles[uid])
            detail.edit.due = "2096-11-10"
            detail.limited = ["start", "due_hour", "estimate"]
            return JSON.stringify(detail)
        }
        if (uid === "t11" || uid === "t12") {
            // Supplies (docs/supplies.md): t11 open, planning a stamp and an envelope; t12 done, its use said.
            const detail = mock.taskDetail(uid, uid === "t11" ? "Send a gift card" : "Sent a gift card")
            const choices = [{ id: "stamps", name: "Stamps", unit: "", quantity: 0, text: "Stamps" }, { id: "envelopes", name: "Envelopes", unit: "", quantity: 0, text: "Envelopes" }]
            detail.edit.supplies = [{ id: "stamps", quantity: 1 }, { id: "envelopes", quantity: 1 }]
            const lines = [{ id: "stamps", name: "Stamps", unit: "", quantity: 1, text: "1 Stamps" }, { id: "envelopes", name: "Envelopes", unit: "", quantity: 1, text: "1 Envelopes" }]
            detail.supplies = { keeps: true, choices: choices, planned: lines, used: uid === "t12" ? lines : [], done: uid === "t12", turn: false, said: "", resupply: null }
            if (uid === "t12")
                detail.card.status = "completed"
            return JSON.stringify(detail)
        }
        if (uid === "t40") {
            // Shared supplies B4: a task that gathers for a meal, two lines of its working list.
            const detail = mock.taskDetail(uid, "Courses : Dîner chez Sam")
            detail.edit.gathers = true
            detail.edit.supplies_needed = [{ name: "Sacs-poubelle", quantity: null }]
            detail.gathered = { things: [{ uri: "sioul:event/dinner", title: "Dîner chez Sam", missing: 1 }], rows: [{ name: "Beurre doux", key: "Beurre doux\tg", needed: "250\u00a0g", missing: "manque 150\u00a0g", done: false, held: "Camille 100\u00a0g" }, { name: "Œufs", needed: "6", missing: "", done: true, held: "Noé 6" }], to_buy: 1, there: 1 }
            return JSON.stringify(detail)
        }
        if (uid === "t50" || uid === "t51") {
            // A cooking tied to dinner (t50), and one tied to nothing yet (t51): the card's « Avant » line.
            const detail = mock.taskDetail(uid, uid === "t50" ? "Gratin" : "Soupe")
            const choices = [{ key: "meal@2", on: "2099-01-05", label: "Dinner, today" }, { key: "meal@1", on: "2099-01-06", label: "Lunch, tomorrow" }]
            detail.meal = uid === "t50" ? { key: "meal@2", on: "2099-01-05", said: "Dinner, today", choices: choices } : { key: "", on: null, said: "", choices: choices }
            return JSON.stringify(detail)
        }
        if (uid === "t13") {
            // Two rounds that say what was done in them (16z).
            const detail = mock.taskDetail(uid, "Write the report")
            detail.rounds = [{ said: "Tuesday: 25 minutes", did: "the second part" }, { said: "Monday: 40 minutes", did: "the plan" }]
            return JSON.stringify(detail)
        }
        if (uid === "t14") {
            // Windows to clean at home, in daylight and dry weather, two hours dry after (places §3, conditions §3).
            const detail = mock.taskDetail(uid, "Clean the windows")
            Object.assign(detail.edit, { location: "12 Example Road", place: { mine: ["home"] }, daylight: true, dry: true, dry_after: 120 })
            detail.place_shown = { name: "Home", address: "12 Example Road", card: "", mine: true }
            detail.place_said = "No dry or daylight slot before its date: laid on 24 December, at the least bad time."
            return JSON.stringify(detail)
        }
        if (uid === "t15") {
            // A task at a shop's card that has its point.
            const detail = mock.taskDetail(uid, "Buy the bread")
            Object.assign(detail.edit, { location: "Corner Shop", place: { contact: "sioul:contact/shop", address: "" } })
            detail.place_shown = { name: "Corner Shop", address: "3 Market Lane, 99999 Exampletown", card: "shop", mine: false, geo: "45.5;4.5" }
            return JSON.stringify(detail)
        }
        if (uid === "t10") {
            // A call tied to an office whose card has hours, unticked: it does not follow them.
            const detail = mock.taskDetail(uid, "Call the tax office")
            detail.edit.kind = "call"
            detail.edit.office_hours = mock.followed
            detail.office = { from: "card", name: "Example tax office", key: "/b/tax.vcf", number: "01 23 45 67 89", phone: false, now: "Example tax office: open until 12:00", lines: ["Monday to Friday: 9:00–12:00"], follows: mock.followed }
            return JSON.stringify(detail)
        }
        if (uid === "t7" || uid === "t8") {
            const detail = mock.taskDetail(uid, titles[uid])
            detail.keeps_ties = true
            const past = uid === "t7"
            detail.appointment = { uid: "series", key: "/c/series.ics", title: "Morning routine", when: "", here: true, leave_at: 0, leave: "", line: "", rid: past ? "20261103T100000Z" : "20261110T100000Z", turn: { line: past ? "Was before: Morning routine, Tue 3 Nov 11:00" : "Before: Morning routine, Tue 10 Nov 11:00", state: past ? "passed" : "coming", next: past ? { rid: "20261112T100000Z", start: 0, label: "Next one: Thu 12 Nov" } : null } }
            return JSON.stringify(detail)
        }
        if (uid === "t60") {
            // The light cards' budget: a short title, a description of sixty boxes, 12 minutes spent.
            const detail = mock.taskDetail(uid, "Pack the case")
            detail.edit.notes = Array.from({ length: 60 }, (_, n) => "- [ ] Item " + (n + 1)).join("\n")
            detail.edit.due = "2096-11-13"
            detail.edit.area = "leisure"
            detail.edit.categories = ["Travel"]
            detail.spent_said = "12 min spent"
            detail.lists = [{ id: "dav/work", name: "Work tasks", tasks: true, kept: null }, { id: "dav/home", name: "Home", tasks: true, kept: null }]
            return JSON.stringify(detail)
        }
        if (uid === "t61" || uid === "t62") {
            // A task that comes back (makeup, its turn today timed) and one done once (the shoes).
            const detail = mock.taskDetail(uid, uid === "t61" ? "Makeup" : "Polish the shoes")
            detail.edit.repeat = uid === "t61" ? "daily" : ""
            detail.edit.due = uid === "t62" ? "2096-11-12" : ""
            detail.edit.estimate = 20
            detail.spent_said = uid === "t61" ? "8 min today" : ""
            detail.worked = uid === "t61" ? 8 : 0
            return JSON.stringify(detail)
        }
        if (uid === "t64") {
            // A « quand je veux » routine at rest that skips: its grey label says its usual
            // length and last time, nothing was worked on a turn (review 23 R23-11).
            const detail = mock.taskDetail(uid, "Cook")
            detail.edit.rhythm = "when-wanted"
            detail.edit.tight = "skips"
            detail.spent_said = "35 min usually, last time Saturday"
            detail.worked = 0
            detail.play = { id: "task:t64", title: "Cook", auto: false, step: [{ title: "Chop", minutes: 10, open: "" }] }
            return JSON.stringify(detail)
        }
        if (uid === "t63") {
            // A routine done today, its next turn tomorrow (chores-routines §4.4): « Refaire » alone.
            const detail = mock.taskDetail(uid, "Wash the dishes")
            detail.edit.repeat = "daily"
            detail.done_today = true
            detail.plannable = true
            detail.run = { note: "T-shirts", by: null }
            return JSON.stringify(detail)
        }
        if (uid === "t3") {
            // A composed task (§7.2): its appointment, two steps, a list to tick in its notes.
            const detail = mock.taskDetail(uid, titles[uid])
            detail.card.has_steps = true
            detail.edit.notes = "Bring:\n- [ ] Health card"
            detail.edit.margins = { before: 10, after: 0 }
            detail.card.due = "Asked for Thursday 29 October"
            const step = (id, title) => ({ uid: id, title: title, status: "needs-action", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "", done_on: "", read_only: false, has_steps: false })
            detail.steps = [step("s1", "Brush teeth"), step("s2", "Check the bag")]
            detail.step_minutes = mock.stepMinutes
            if (mock.spread) {
                detail.step_waits = ["then 30 min, at most 1 h", ""]
                detail.spread_said = "45 min of work over 2 h"
                detail.start_said = "Started now: “Check the bag” would come during “Doctor”. Started at 15:00, all of it fits."
            }
            detail.appointment = { uid: "dentist", key: "/c/dentist.ics", title: "Doctor", when: "on Thursday 29 October at 14:00", here: true, leave_at: 0, leave: "Leave at 13:10 · Bus 24", line: "" }
            return JSON.stringify(detail)
        }
        return titles[uid] ? JSON.stringify(mock.taskDetail(uid, titles[uid])) : ""
    }
    // A new task's form: two lists, a work one and a personal one, the domain preset as the
    // hours (working hours here) say within each (`areas::new_task_area`); `blankProfile`: none at all.
    property bool blankProfile: false
    function newTaskForm(uri, key, start, list) {
        const blank = mock.taskDetail("", "")
        blank.card = null
        if (mock.blankProfile) {
            Object.assign(blank, { list: "", lists: [], area_preset: false, area_how: "hours" })
            return JSON.stringify(blank)
        }
        const chosen = list === "" ? "dav/work" : list
        blank.lists = [{ id: "dav/work", name: "Work tasks", tasks: true, kept: null }, { id: "dav/home", name: "Home", tasks: true, kept: null }]
        blank.list = chosen
        // From a message (Add ▾ ▸ A task): its subject as the title, which Sioul never reads.
        if (uri === "mid:subject@example.org")
            blank.edit.title = "Meeting tomorrow ~20m"
        // From a client's project (Add ▾ ▸ A task): its project says work, nothing preset over it.
        if (uri.indexOf("sioul:project/") === 0) {
            blank.edit.projects = ["client"]
            blank.area_tags = "work"
            Object.assign(blank, { area_preset: false, area_how: "hours", area_from: "tags" })
            return JSON.stringify(blank)
        }
        blank.edit.area = chosen === "dav/work" ? "work" : "admin+leisure"
        blank.area_preset = true
        blank.area_how = "hours"
        blank.area_from = "preset"
        return JSON.stringify(blank)
    }
    // The routines the line offers (TODO 15z; chores-routines R6): "Piano" for "pi…", nothing
    // while nothing is typed (the five most used left the line: the tab « Routines » holds them).
    property bool hasTemplates: false
    function templates(typed) {
        const t = typed.trim().toLowerCase()
        return JSON.stringify(mock.hasTemplates && t.length > 1 && "piano".startsWith(t) ? [{ uid: "t-piano", title: "Piano" }] : [])
    }
    // A typed line read as the core reads it (`capture`), for the words these tests type:
    // "tomorrow" a day to start, "~20m" a length, "#client" the project, "#word" a category.
    function capture(line) {
        const words = line.split(/\s+/).filter(w => w !== "")
        const chips = []
        const edit = { title: "", start: "", due: "", estimate: 0, kind: "", projects: [], categories: [] }
        while (words.length > 0) {
            const last = words[words.length - 1]
            if (/^~\d+m$/.test(last) && edit.estimate === 0) {
                edit.estimate = parseInt(last.slice(1), 10)
                chips.unshift({ kind: "estimate", text: last, value: String(edit.estimate) })
            } else if (/^#[^0-9]/.test(last)) {
                const tag = last.slice(1)
                if (tag === "client")
                    edit.projects.push(tag)
                else
                    edit.categories.push(tag)
                chips.unshift({ kind: tag === "client" ? "project" : "tag", text: last, value: tag })
            } else if (last === "tomorrow" && edit.start === "") {
                edit.start = "2096-10-02"
                chips.unshift({ kind: "start", text: last, value: edit.start })
            } else {
                break
            }
            words.pop()
        }
        edit.title = words.join(" ")
        return JSON.stringify({ chips: chips, edit: edit })
    }
    // The places « @ » names (`capture::places_named`): a card with two addresses.
    // Nothing typed in a task's editor: the person's own places, then « with a computer ».
    function placesNamed(word, event) {
        mock.calls.push({ what: "placesNamed", word: word })
        if (word === "")
            return JSON.stringify(event === false ? [{ typed: "", name: "Home", address: "12 Example Road", place: { mine: ["home"] } }, { typed: "", name: "Workshop", address: "", place: { mine: ["me/w"] } }, { typed: "", name: "With a computer", address: "", place: { mine: ["computer"] } }] : [])
        return JSON.stringify("example bakery".startsWith(word.toLowerCase()) ? [{ typed: "@" + word, name: "Example bakery · shop", address: "3 High Street", place: { contact: "sioul:contact/b1", address: "shop" } }, { typed: "@" + word, name: "Example bakery · stall", address: "Market square", place: { contact: "sioul:contact/b1", address: "stall" } }] : [])
    }
    // « Chercher un lieu » (PlaceSearchDialog.qml) from a place's last row: « Où » read as the
    // home's town, each search and each card made recorded; answers sent by the test.
    signal placeSearchSaid(string said)
    function placeSearchBegin() { Qt.callLater(() => mock.placeSearchSaid(JSON.stringify({ kind: "begin", where: "Exampletown", map: "", map_name: "OpenStreetMap", offline: false }))) }
    function searchPlaces(asked) { mock.calls.push({ what: "searchPlaces", asked: JSON.parse(asked) }) }
    function makePlaceCard(place, press) { mock.calls.push({ what: "makePlaceCard", place: JSON.parse(place), press: press }) }
    // The form's dates refused, as `work::save` says it.
    property bool refuseDates: false
    // Task t10 follows its office's hours (ticked "Needs an open office").
    property bool followed: false
    // A sum to pay, as pay.rs reads one typed and shows it: « 2.1 EUR bus ».
    function payTyped(text) {
        const found = /^(\d+(?:[.,]\d+)?)\s*(?:EUR)?\s*(.*)$/.exec(text)
        return found ? JSON.stringify({ amount: Number(found[1].replace(",", ".")), about: false, means: "", words: found[2], currency: "EUR" }) : ""
    }
    function payText(pay) {
        const p = JSON.parse(pay)
        return (p.amount + " EUR " + (p.words || "")).trim()
    }
    function saveTask(uid, edit, list) {
        mock.calls.push({ what: "saveTask", uid: uid, edit: JSON.parse(edit) })
        if (mock.refuseDates)
            return JSON.stringify({ error: "task-due-before-start" })
        return JSON.stringify(uid === "" ? { uid: "t9" } : {})
    }
    // Written apart (`taskwrites`): recorded as the saves were.
    // Today's turn told by the card's pills (TODO 15g): recorded.
    function pinTask(uid, at, minutes) {
        mock.calls.push({ what: "pinTask", uid: uid, at: at, minutes: minutes })
        return ""
    }
    function setTaskTurn(uid, what, value) {
        mock.calls.push({ what: "setTaskTurn", uid: uid, turn: what, value: value })
    }
    function saveTaskApart(uid, edit) {
        mock.calls.push({ what: "saveTask", uid: uid, edit: JSON.parse(edit) })
    }
    // As the real one: its UID at once, the task written later by the queue, so that a
    // call naming it at once finds nothing (review 7, B1).
    property var unread: []
    function makeTask(edit, list) {
        mock.calls.push({ what: "saveTask", uid: "", edit: JSON.parse(edit), list: list })
        mock.unread = mock.unread.concat(["t9"])
        Qt.callLater(() => mock.unread = mock.unread.filter(u => u !== "t9"))
        return JSON.stringify({ uid: "t9" })
    }
    function retryTaskSave(uid) { mock.calls.push({ what: "retryTaskSave", uid: uid }) }
    function setAsideTaskSave(uid) { mock.calls.push({ what: "setAsideTaskSave", uid: uid }) }
    function taskDatesRefusal(start, due) { return mock.refuseDates ? "task-due-before-start" : "" }
    // The writes under way or failed, by UID (`taskSaves`): "" when none.
    property string taskSaves: ""
    // How many times a field looked for tasks by their title.
    property int tasksSearched: 0
    function searchTasks(text) {
        mock.tasksSearched += 1
        return "[]"
    }
    function tickNeed(uid, name, on) {
        mock.calls.push({ what: "tickNeed", uid: uid, name: name, on: on })
        return ""
    }
    function setSuppliesUsed(uid, uses) {
        mock.calls.push({ what: "setSuppliesUsed", uid: uid, uses: JSON.parse(uses) })
        return ""
    }
    // A line each, as the core draws a checklist (`description::description_html`).
    function descriptionHtml(markdown, tickable) { return "<p>" + markdown.split("\n").join("<br>") + "</p>" }
    // The events the task form's field finds: a repeating one by its next times, each row its agenda.
    property string lastSearchKind: ""
    function searchThings(text, kind) {
        mock.lastSearchKind = kind || ""
        return JSON.stringify(text === "morning" ? [
            { uri: "sioul:event/series", kind: "event", title: "Morning routine", detail: "Cloud", when: "Tue 10 Nov 11:00", key: "/c/series.ics", rid: "20261110T100000Z", turn: "This one: Tue 10 Nov" },
            { uri: "sioul:event/series", kind: "event", title: "Morning routine", detail: "Cloud", when: "Thu 12 Nov 11:00", key: "/c/series.ics", rid: "20261112T100000Z", turn: "This one: Thu 12 Nov" },
            { uri: "sioul:event/one", kind: "event", title: "Morning routine at the desk", detail: "Here", when: "Tue 1 Sep 12:00", key: "/c/one.ics", rid: "" }
        ] : [])
    }
    // The appointments a task's « Libère » field finds, answered later, as the window's
    // thread never waits for them (`ask_appointments`, `appointments_found`).
    signal appointmentsFound(string query, string json)
    property int appointmentsAsked: 0
    function askAppointments(text, from) {
        mock.appointmentsAsked += 1
        const json = mock.searchThings(text, "occurrence")
        Qt.callLater(() => mock.appointmentsFound(text, json))
    }
    function attachToEvent(uid, key, rid) {
        mock.calls.push({ what: "attachToEvent", uid: uid, key: key, rid: rid })
        return ""
    }
    function textCounted(key, n) { return key }
    // What starting the timer answers: "" started, else why not.
    property string focusAnswer: ""
    function focusStart(uid, minutes) {
        mock.calls.push({ what: "focusStart", uid: uid, minutes: minutes })
        if (mock.focusAnswer === "")
            mock.focusSession = JSON.stringify({ task: uid, title: "", start: Math.floor(Date.now() / 1000) - 12 * 60, planned: minutes * 60, paused_at: null, paused: 0, stopped: false })
        return mock.focusAnswer
    }
    // The timer running, as `focus_said` writes it; "" when none runs. Stop clears it.
    property string focusSession: ""
    function sayRound(uid, start, did) { mock.calls.push({ what: "sayRound", uid: uid, start: start, did: did }) }
    function focusBack(uid) { mock.calls.push({ what: "focusBack", uid: uid }); return "" }
    function focusStop(done, note, did) {
        mock.calls.push({ what: "focusStop", done: done, note: note, did: did })
        mock.focusSession = ""
        return ""
    }
    // The Time page's form, opened from Start's menu (TODO 16l): its choices, and Save recorded.
    function projectRows() { return "[]" }
    function taskChoices(keep) { return JSON.stringify([{ uid: "t1", title: "Write to the bank", project: "" }]) }
    function zoneOffset(seconds) { return 0 }
    // What the task card's top bar and Put off… ask (the light cards): recorded.
    // A step typed under a task (`add_step`): made at once.
    function addStep(line, parent) {
        mock.calls.push({ what: "addStep", line: line, parent: parent })
        return JSON.stringify({ uid: "t9" })
    }
    function setTaskStatus(uid, status) {
        mock.calls.push({ what: "setTaskStatus", uid: uid, status: status })
        return ""
    }
    function notNow(uid) { mock.calls.push({ what: "notNow", uid: uid }) }
    function notToday(uid) { mock.calls.push({ what: "notToday", uid: uid }) }
    function deleteTask(uid) { mock.calls.push({ what: "deleteTask", uid: uid }) }
    // A wait taken away or written (« + Detail » ▸ Waits for): recorded.
    // « Libère »: `other` waits for `uid`, on `uid`'s line; a task only read refused at once.
    function setFrees(uid, other, frees, gap, months, most, end) {
        mock.calls.push({ what: "setFrees", uid: uid, other: other, frees: frees, gap: gap, months: months, most: most, end: end })
        return other === "t-read" ? "Read only." : ""
    }
    function setWaits(uid, other, wait, gap, months, most, end) {
        mock.calls.push({ what: "setWaits", uid: uid, other: other, wait: wait, gap: gap, months: months, most: most, end: end })
        return mock.unread.indexOf(uid) >= 0 || mock.unread.indexOf(other) >= 0 ? "task-gone" : ""
    }
}

// The window, as the cards see it.
