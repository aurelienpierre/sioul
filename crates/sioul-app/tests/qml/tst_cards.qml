// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Every object's card where you are (CardHost.qml, EventCard.qml,
// NeedCard.qml; the unified agenda, part 3), on a stand-in for Sioul that
// records what each card asks: which card a reference opens (a dose's its
// own, DoseCard.qml, tested in tst_dosecard.qml); an appointment's card read from its file,
// Edit offered where its writer allows it, the reason in its place where
// nothing can change; Delete through its own writer; the card you came from
// kept one level deep, Back going there and then closing; a meal's card and
// its actions through that day's writer, a day gone by said and offering
// nothing; what you typed in a form closed without Save given back at its
// next opening over what changed since, gone with Cancel; a phone's card
// closing for a place opened; the task's card (TaskPanel, the window's
// module stood in for) saving a field typed in before it moves on, and
// making a new task; a thing made from a mail, of every kind Add… makes,
// showing the mail on its card once Sioul says its ties were read. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "cardcheck.js" as CardCheck
import "cardunity.js" as CardUnity

Item {
    id: root

    width: 1000
    height: 800

    Theme {
        id: testTheme
    }

    // Made up: no real calendar, no real person.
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
        function appointmentView(key, start) {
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
        function placesNamed(word) {
            mock.calls.push({ what: "placesNamed", word: word })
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
    QtObject {
        id: shell

        property bool compact: false
        property var opened: []
        readonly property var sioulLocale: Qt.locale("en_GB")
        property int agendaAsked: 0
        function openThing(item, fromCard) { shell.opened.push(item) }
        function openCard(ref, fromCard) { shell.opened.push({ kind: "card", ref: ref, fromCard: fromCard === true }) }
        function openTexts(id, text) { shell.opened.push({ kind: "texts", id: id, text: text }) }
        // Step by step (RoutinePanel.qml): the sequence asked to play.
        property var played: null
        function playRoutine(routine) { shell.played = routine }
        function openMail(ref) { shell.opened.push({ kind: "openMail", ref: ref }) }
        function agendaAgain() { shell.agendaAsked += 1 }
        function openPage(kind, key) { shell.opened.push({ kind: kind, key: key }) }
        function openContact(key) { shell.opened.push({ kind: "contact", key: key }) }
        function openAccounts() { shell.opened.push({ kind: "accounts" }) }
        function menuAt(menu, item) {}
        function linkFrom(source) {}
        function addLinked(kind, source) {}
    }

    Component {
        id: hostComponent

        CardHost {
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    Component {
        id: relatedComponent

        RelatedList {
            width: 400
            sioul: mock
            theme: testTheme
        }
    }

    Component {
        id: taskRowComponent

        TaskRow {
            theme: testTheme
            sioul: mock
        }
    }

    Component {
        id: timelineComponent

        TaskTimeline {
            sioul: mock
            theme: testTheme
            today: "2099-01-05"
            opened: ""
        }
    }

    Component {
        id: dialogComponent

        EventDialog {
            sioul: mock
            theme: testTheme
        }
    }

    Component {
        id: needFormComponent

        NeedDayForm {
            sioul: mock
            theme: testTheme
        }
    }

    QtObject {
        id: keeper

        property var forms: ({})
    }

    function find(item, name) {
        if (!item)
            return null
        if (item.objectName === name)
            return item
        const kids = item.children || []
        for (let i = 0; i < kids.length; ++i) {
            const found = root.find(kids[i], name)
            if (found)
                return found
        }
        if (item.contentItem && item.contentItem !== item)
            return root.find(item.contentItem, name)
        return null
    }

    // A part of a popup of the card, by the popup's name and its own; null while it is not made.
    function within(card, popup, name) {
        const made = root.all(card, c => c.objectName === popup)[0]
        return made ? root.find(made.contentItem, name) : null
    }

    // Every object under `item` that `test` takes, its children and its popups' own searched.
    // A field typed into, key by key, from its start.
    function typeInto(field, text) {
        field.forceActiveFocus()
        field.cursorPosition = 0
        for (const key of text)
            cards.keyClick(key)
    }

    function all(item, test, out) {
        out = out || []
        if (!item)
            return out
        const kids = (item.children || []).concat(item.data || [])
        const seen = []
        for (let i = 0; i < kids.length; ++i) {
            const kid = kids[i]
            if (!kid || seen.indexOf(kid) >= 0)
                continue
            seen.push(kid)
            if (test(kid))
                out.push(kid)
            if (kid.children !== undefined || kid.data !== undefined)
                root.all(kid, test, out)
            // A Loader's form (a Dialog is no child of it).
            if (kid.item !== undefined && kid.item !== null && typeof kid.item === "object" && kid.status !== undefined) {
                if (test(kid.item))
                    out.push(kid.item)
                root.all(kid.item, test, out)
            }
        }
        return out
    }

    // Every item under `item`, counted (the objects a card keeps alive).
    function count(item) {
        let n = 1
        for (let i = 0; i < item.children.length; ++i)
            n += root.count(item.children[i])
        return n
    }

    TestCase {
        id: cards

        name: "Cards"
        when: windowShown

        function init() {
            mock.madeRead = false
            mock.withLegs = false
            mock.withAside = false
            mock.letterTask = ""
            mock.datedActs = []
            mock.holdDated = false
            mock.datedHeld = []
            mock.calls = []
            mock.focusSession = ""
            mock.status = ""
            mock.past = false
            mock.ahead = false
            mock.rings = false
            mock.french = false
            mock.words = {}
            mock.saidOnce = []
            mock.kept = {}
            shell.opened = []
            shell.compact = false
            keeper.forms = {}
        }

        function makeHost() {
            const host = createTemporaryObject(hostComponent, root, { width: 520, height: 760 })
            waitForRendering(host)
            return host
        }

        // Each reference opens its kind's card; a dose's by its day and the doses at its minute (tst_dosecard.qml).
        function test_a_reference_opens_its_kind_s_card() {
            const host = makeHost()
            compare(host.cardOf({ kind: "event" }), "event")
            compare(host.cardOf({ kind: "block", owner: "" }), "event", "a block of a task not known here: its event")
            compare(host.cardOf({ kind: "block", owner: "t1" }), "task", "a block opens its task")
            compare(host.cardOf({ kind: "step", owner: "t1" }), "task")
            compare(host.cardOf({ kind: "done", owner: "t1" }), "task")
            compare(host.cardOf({ kind: "meal" }), "need")
            compare(host.cardOf({ kind: "night" }), "need")
            compare(host.cardOf({ kind: "dose" }), "", "no day, no dose: nothing to show")
            compare(host.cardOf({ kind: "dose", date: "2096-10-01", keys: ["lumiel@1", "iron@1"] }), "dose")
            compare(host.cardOf({ kind: "dose", date: "2096-10-01", srcKey: "lumiel@1" }), "dose", "its one key")
            compare(host.cardOf({ kind: "dose", date: "2096-10-01", keys: "[\"lumiel@1\"]" }), "dose", "its keys as a mark keeps them")
            verify(!host.show({ kind: "dose", srcKey: "lumiel@1" }), "no day: no card")
            verify(!host.open)
        }

        // An appointment's card from its file: Edit where its writer allows it,
        // the reason in its place where it cannot change; Delete by its own writer.
        function test_an_event_s_card() {
            const host = makeHost()
            verify(host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 }))
            const card = host.eventCard
            verify(card !== null)
            compare(card.title, "Dentist")
            // The cards' one frame (16 December 2026): no margin, the type's mark first on the bar, ✕ last.
            compare(card.x, 0, "no margin around the card")
            const bar = root.find(card, "cardBar")
            const mark = root.find(bar, "cardType")
            const close = root.find(bar, "cardClose")
            verify(mark !== null && mark.visible && close !== null && close.visible)
            compare(root.find(mark, "cardTypeWord").text, "chain-kind-event")
            verify(close.mapToItem(bar, 0, 0).x > mark.mapToItem(bar, 0, 0).x, "✕ last on the bar")
            verify(!root.find(card, "cardEdit").visible, "no Edit: each pill edits itself")
            verify(root.find(card, "eventMarginsDetail").active, "the time kept before it, a detail")
            // Its form, for what is rare, read by its own key.
            card.edit()
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare(mock.calls[0].what + " " + mock.calls[0].key, "eventForm /c/dentist.ics")
            mock.calls = []
            card.askDelete()
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].what, mock.calls[0].key, mock.calls[0].start, mock.calls[0].onlyThis].join(" "), "deleteEvent /c/dentist.ics 4000000000 false")
            verify(!host.open, "deleted: the card closes")
            // A calendar that can only be read: no Edit, its reason in Edit's place, no Delete.
            host.show({ kind: "event", srcKey: "/c/holidays.ics", srcStart: 4000086400 })
            wait(20)
            const why = root.find(host.eventCard, "eventAgenda")
            verify(why.readOnly && root.find(host.eventCard, "eventWhen").readOnly)
            compare(why.Accessible.description, "This calendar can only be read.")
            verify(!root.find(host.eventCard, "eventCategory").readOnly, "its category is yours")
            verify(!host.eventCard.deletable, "no Delete: greyed in its place on the toolbar")
            verify(root.find(host.eventCard, "thingActions").visible, "the links toolbar at its bottom")
            // Gone from its file: said so, nothing offered.
            host.show({ kind: "event", srcKey: "/c/gone.ics", srcStart: 1 })
            wait(20)
            compare(host.eventCard.title, "card-gone")
            verify(!root.find(host.eventCard, "cardEdit").visible)
        }

        // An event's categories on its card, each with its look (TagChip.qml, docs/looks.md):
        // the icon given to one shows before its name, the other plain; none, no row.
        function test_an_event_s_categories_show_with_their_looks() {
            testTheme.tagLooks = { category: { health: { icon: "love", colour: "", coloured: false } } }
            const host = makeHost()
            verify(host.show({ kind: "event", srcKey: "/c/bus.ics", srcStart: 3999997800 }))
            const health = root.find(host.eventCard, "eventCategory"), errands = root.find(host.eventCard, "eventCategory:1")
            compare([health.word, errands.word], ["Health", "Errands"])
            compare(health.tagIcon, "love", "the look given: its icon")
            compare([errands.tagIcon, errands.iconName], ["", "tag"], "no look: the filter's icon")
            // No categories: one faint pill, to give it one.
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            verify(root.find(host.eventCard, "eventCategory").faint && root.find(host.eventCard, "eventCategory:1") === null)
            testTheme.tagLooks = ({})
        }

        // A meeting you organize: its status offered, who hears of it said first, set on Save
        // alone; a time of it deleted asks which, then says who hears of it, then goes.
        function test_a_meeting_you_organize_says_first_who_hears_of_it() {
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/planning.ics", srcStart: 4000346400 })
            wait(20)
            const card = host.eventCard
            verify(card.statusChosen, "yours to change, through its door")
            mock.calls = []
            card.setStatus("cancelled")
            wait(20)
            compare(mock.calls.filter(c => c.what === "change:status").length, 0, "asked first")
            const asked = root.all(card, c => typeof c.now === "function" && c.item && c.item.objectName === "eventCardStatusTells")[0].item
            verify(asked.opened)
            asked.confirmed()
            asked.close()
            compare(JSON.stringify(mock.calls.filter(c => c.what === "change:status")), JSON.stringify([{ what: "change:status", key: "/c/planning.ics", field: "status", value: "cancelled" }]))
            mock.calls = []
            card.chosenDelete(true)
            wait(20)
            compare(mock.calls.filter(c => c.what === "deleteEvent").length, 0, "asked first")
            const tells = root.all(card, c => typeof c.now === "function" && c.item && c.item.objectName === "eventCardDeleteTells")[0].item
            verify(tells.opened)
            tells.confirmed()
            tells.close()
            const deleted = mock.calls.filter(c => c.what === "deleteEvent")
            compare(deleted.length, 1)
            compare([deleted[0].key, deleted[0].start, deleted[0].onlyThis].join(" "), "/c/planning.ics 4000346400 true")
        }

        // A meeting made before Sioul sent invitations itself: its card says so in one line,
        // with Send the invitation now, which sends it and then says nothing more; one whose
        // invitation waits for an account offers Open Accounts instead; another, nothing.
        function test_a_meeting_s_invitation_line() {
            mock.inviteAct = ""
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/planning.ics", srcStart: 4000346400 })
            wait(20)
            const none = root.find(host.eventCard, "eventCardInviteLine")
            verify(none === null || !none.visible, "nothing to say: nothing made")
            mock.inviteAct = "send-now"
            host.eventCard.read()
            wait(20)
            const line = root.find(host.eventCard, "eventCardInviteLine")
            const act = root.find(host.eventCard, "eventCardInviteAct")
            verify(line.visible && act.visible)
            compare(line.text, "invite-send-now-line")
            compare(act.text, "invite-send-now")
            mouseClick(act)
            wait(20)
            compare(mock.invitationsSent, 1)
            const gone = root.find(host.eventCard, "eventCardInviteLine")
            verify(gone === null || !gone.visible, "sent: nothing more")
            mock.inviteAct = "accounts"
            host.eventCard.read()
            wait(20)
            compare(root.find(host.eventCard, "eventCardInviteAct").text, "invite-waiting-open")
            mock.inviteAct = ""
        }

        // The event card (5 November 2026): its own status chosen when it is yours, said
        // when it is a meeting with others, with your answer; its people, the organizer
        // first, each with their answer and role, a row with a contact opening it.
        function test_an_event_s_status_and_people() {
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            verify(!root.find(host.eventCard, "eventState").visible, "« Confirmé » is not said")
            root.find(host.eventCard, "eventCardMore").clicked()
            wait(20)
            const menu = root.all(host.eventCard, c => c.objectName === "eventCardMenu")[0]
            verify(menu !== undefined && menu.opened)
            root.all(menu.contentItem, c => c.objectName === "eventCardStatus-tentative")[0].triggered()
            const set = mock.calls.filter(c => c.what === "change:status")
            compare(JSON.stringify(set), JSON.stringify([{ what: "change:status", key: "/c/dentist.ics", field: "status", value: "tentative" }]))
            menu.close()
            // A meeting with others: said, never chosen; your answer; its people.
            host.show({ kind: "event", srcKey: "/c/review.ics", srcStart: 4000260000 })
            wait(20)
            const card = host.eventCard
            const state = root.find(card, "eventState")
            verify(state.visible && state.readOnly, "its organizer's to change")
            compare(state.word, "event-status-tentative")
            compare(root.find(card, "eventCardYourAnswer").text, "event-you-needs-action")
            // An invitation whose hours fall in a time for you: said once, nothing answered by itself.
            compare(root.find(card, "eventCardForYou").text, "This falls in your time for you (09:00 to 10:30).")
            verify(root.find(card, "eventCardForYou").visible)
            compare(root.find(card, "eventGuestsPill").word, "Chair +2")
            root.find(card, "eventGuestsPill").clicked()
            wait(20)
            const list = root.all(card, c => c.objectName === "eventGuests")[0].contentItem
            const people = root.all(list, c => c.objectName === "eventCardPerson")
            compare(people.map(c => c.text), ["Chair", "Anne Exemple", "bob@example.net"])
            compare(root.all(list, c => c.objectName === "eventCardPersonSaid").map(c => c.text), ["event-organizer-role", "answer-accepted", "event-optional, answer-needs-action"])
            const anne = people[1]
            shell.opened = []
            mouseClick(anne, 5, anne.height / 2)
            compare(JSON.stringify(shell.opened), JSON.stringify([{ kind: "contact", key: "/contacts/anne.vcf" }]))
        }

        // Map pressed: its own GEO draws it at once; else the places kept, else one
        // question (`locatePlace`), the map drawn once it answered; said the first time.
        // Directions: a geo: link, or the page of each system when no app takes it.
        // An event's card selects and copies (CopyText.qml): its title and time, its place on
        // one line or as a block, each person by name, address or both; a guest whose
        // contact a tap opens is copied by its menu, not selected by the mouse.
        function test_an_event_s_values_copy() {
            mock.copied = []
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            const title = root.find(host.eventCard, "cardTitle")
            verify(title.readOnly && title.selectByMouse)
            compare(title.text, "Dentist")
            // A place that is not yours to write is copied whole from its popup.
            host.show({ kind: "event", srcKey: "/c/review.ics", srcStart: 4000260000 })
            wait(20)
            root.find(host.eventCard, "eventPlacePill").clicked()
            wait(20)
            const place = root.within(host.eventCard, "eventPlaceEditor", "eventCardLocation")
            verify(place.visible)
            compare([place.kind, place.copied, place.block], ["address", "Rue Blanche", "Rue Blanche"])
            place.copy(place.copied)
            compare(mock.copied, ["Rue Blanche"])
            // Its other words select and copy too, as every card's read-only words, without
            // a stop for Tab or a button: the values above keep those.
            const pause = root.all(host.eventCard, c => c.objectName === "eventPauseLine")[0]
            verify(pause !== undefined && pause.selectByMouse && pause.readOnly && !pause.activeFocusOnTab, "a card's sentence selects, without a Tab stop")
            compare(mock.status, "ui-copied")
            host.show({ kind: "event", srcKey: "/c/review.ics", srcStart: 4000260000 })
            wait(20)
            root.find(host.eventCard, "eventGuestsPill").clicked()
            wait(20)
            const people = root.all(root.all(host.eventCard, c => c.objectName === "eventGuests")[0].contentItem, c => c.objectName === "eventCardPerson")
            compare(people.map(p => p.both), ["Chair <chair@example.org>", "Anne Exemple <anne@example.org>", "bob@example.net"])
            compare(people.map(p => p.copied), ["chair@example.org", "anne@example.org", "bob@example.net"])
            compare(people.map(p => p.selectByMouse), [true, false, true])
            mouseClick(people[1], 5, people[1].height / 2, Qt.RightButton)
            tryVerify(() => people[1].menu !== null && people[1].menu.opened)
            const both = root.all(people[1].menu.contentItem, c => c.objectName === "personCopyBoth")[0]
            both.triggered()
            people[1].menu.close()
            compare(mock.copied[1], "Anne Exemple <anne@example.org>")
        }

        function test_an_event_s_map_and_directions() {
            mock.kept = {}
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            const card = host.eventCard
            const part = name => root.within(host.eventCard, "eventPlaceEditor", name)
            root.find(card, "eventPlacePill").clicked()
            wait(20)
            const map = part("eventCardMap")
            verify(map.visible)
            map.clicked()
            compare(card.mapState, "asking")
            compare(JSON.stringify(mock.calls.filter(c => c.what === "locatePlace")), JSON.stringify([{ what: "locatePlace", location: "Rue Blanche" }]))
            compare(part("eventCardMapSaid").text, "map-said map-finding", "said the first time")
            verify(!part("eventCardMapView").active, "nothing drawn before it is known")
            mock.kept = { "Rue Blanche": { lat: 48.88, lon: 2.33 } }
            mock.placesChanged()
            compare(card.mapState, "found")
            verify(part("eventCardMapView").active, "drawn")
            // The way there, by system.
            const point = { lat: 48.88, lon: 2.33 }
            compare(JSON.stringify(card.directionsOf(point, "Rue Blanche", "linux")), JSON.stringify({ geo: "geo:48.88,2.33?q=Rue%20Blanche", page: "https://www.openstreetmap.org/directions?route=%3B48.88%2C2.33" }))
            compare(card.directionsOf(point, "Rue Blanche", "osx").page, "https://maps.apple.com/?daddr=48.88,2.33")
            compare(JSON.stringify(card.directionsOf(null, "Rue Blanche", "windows")), JSON.stringify({ geo: "geo:0,0?q=Rue%20Blanche", page: "https://www.openstreetmap.org/directions?to=Rue%20Blanche" }))
            compare(card.directionsOf(null, "Rue Blanche", "android").geo, "geo:0,0?q=Rue%20Blanche")
            // Its own GEO: no question asked, and said once only.
            mock.calls = []
            host.show({ kind: "event", srcKey: "/c/review.ics", srcStart: 4000260000 })
            wait(20)
            root.find(host.eventCard, "eventPlacePill").clicked()
            wait(20)
            part("eventCardMap").clicked()
            compare(host.eventCard.mapState, "found")
            compare(mock.calls.filter(c => c.what === "locatePlace").length, 0)
            compare(part("eventCardMapSaid").text, "", "said once only")
        }

        // A place typed in the event form: after a pause, the places used before and the
        // service's, each once; one chosen keeps its point, written as its GEO; where what
        // is typed goes, said once; typing again forgets the point.
        function test_the_place_s_suggestions() {
            const dialog = createTemporaryObject(dialogComponent, root, { keeper: keeper })
            dialog.edit("", "2096-10-01")
            dialog.typePlace("Rue")
            tryVerify(() => mock.calls.some(c => c.what === "suggestAddresses" && c.typed === "Rue"), 2000)
            const rows = () => root.all(dialog.contentItem, c => c.objectName === "eventPlaceSuggestion")
            tryVerify(() => rows().length === 2, 2000)
            compare(rows().map(r => r.text), ["Rue Blanche", "3 Rue des Exemples 99999 Exempleville"], "each once, used before first")
            verify(root.find(dialog.contentItem, "eventPlaceSaid").text.indexOf("suggest-said") === 0)
            rows()[1].clicked()
            compare(dialog.form().location, "3 Rue des Exemples 99999 Exempleville")
            compare(dialog.form().geo, "45.500000;4.250000")
            compare(JSON.stringify(mock.calls.filter(c => c.what === "keepPoint")), JSON.stringify([{ what: "keepPoint", label: "3 Rue des Exemples 99999 Exempleville", lat: 45.5, lon: 4.25 }]))
            compare(rows().length, 0, "the list gone once chosen")
            dialog.typePlace("Rue B")
            compare(dialog.form().geo, "", "typed again: the point no longer holds")
            dialog.close()
        }

        // Guests invited from the form (decision 7 of the event card): suggested from this
        // device, added by Enter or a comma, only what reads as an address, taken off by
        // their button; Save says first who hears of it, and saves on its Save, the guests
        // with it. A meeting someone else organizes offers no guests; one you organize lists its own.
        function test_guests_invited_from_the_form() {
            const dialog = createTemporaryObject(dialogComponent, root, { keeper: keeper })
            dialog.edit("", "2096-10-01")
            dialog.fill("Planning", "09:00", "10:00", "")
            const invite = root.find(dialog.contentItem, "eventInvite")
            verify(invite.visible)
            dialog.typeGuest("An")
            const offered = () => root.all(dialog.contentItem, c => c.objectName === "eventGuestSuggestion")
            invite.forceActiveFocus()
            tryVerify(() => offered().length === 1, 2000)
            offered()[0].clicked()
            compare(JSON.stringify(dialog.guests), JSON.stringify([{ address: "anne@example.org", name: "Anne Exemple" }]))
            dialog.typeGuest("bob@example.net,")
            dialog.typeGuest("not an address,")
            compare(dialog.guests.map(g => g.address).join(" "), "anne@example.org bob@example.net", "only addresses, each once")
            compare(invite.text, "not an address,", "what is no address stays typed")
            root.all(dialog.contentItem, c => c.objectName === "eventGuestOff")[1].clicked()
            compare(dialog.guests.length, 1, "taken off")
            mock.calls = []
            dialog.save()
            compare(mock.calls.filter(c => c.what === "saveEvent").length, 0, "asked first")
            verify(dialog.inviteQuestion.opened)
            compare(dialog.inviteQuestion.sentence, "invite-ask-server")
            dialog.inviteQuestion.accept()
            const saved = mock.calls.filter(c => c.what === "saveEvent")
            compare(saved.length, 1, JSON.stringify(mock.calls))
            compare(JSON.stringify(saved[0].edit.guests), JSON.stringify([{ address: "anne@example.org", name: "Anne Exemple" }]))
            // A meeting someone else organizes: no guests offered.
            dialog.edit("/c/board.ics", "")
            verify(!root.find(dialog.contentItem, "eventInvite").visible)
            compare(dialog.form().guests.length, 0)
            // One you organize: its guests listed, every field yours.
            dialog.edit("/c/planning.ics", "")
            verify(root.find(dialog.contentItem, "eventInvite").visible && dialog.organized && !dialog.withOthers)
            compare(root.all(dialog.contentItem, c => c.objectName === "eventGuest").length, 1)
            dialog.close()
        }

        // A child's event (part 3): who takes it, the proposal and why first, the
        // answers that fit (Me, Sam), its kind; an answer goes to takeChild.
        function test_a_child_s_event_says_who_takes_it() {
            const host = makeHost()
            verify(host.show({ kind: "event", srcKey: "/c/lea/swim.ics", srcStart: 4000010000 }))
            const card = host.eventCard
            compare(root.find(card, "eventHolder").text, "holder-line-nobody")
            // A Loader's item is found as its child and as its item: each once.
            const found = root.all(card, c => c.objectName === "eventHolderAnswer" && c.visible)
            const answers = found.filter((a, i) => found.indexOf(a) === i)
            compare(answers.map(a => a.text + (a.highlighted ? "*" : "")).join(" | "), "holder-me | Sam*", "the proposal marked")
            answers[1].clicked()
            compare(JSON.stringify(mock.calls[0]), JSON.stringify({ what: "takeChild", key: "/c/lea/swim.ics", start: 0, who: "other" }))
            verify(root.find(card, "eventChildKind").visible, "its kind offered")
        }

        // The card you came from, one level deep: Back goes to it, then closes.
        function test_back_goes_to_the_card_it_came_from() {
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            host.follow({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
            wait(20)
            compare(host.kind, "need")
            verify(host.previous !== null && host.previous.card === "event")
            verify(root.find(host.needCard, "barBack").visible, "‹ Dentist, on a computer")
            host.back()
            compare(host.kind, "event")
            compare(host.eventCard.title, "Dentist")
            verify(host.previous === null)
            host.back()
            verify(!host.open, "then closed")
            // Opened from a page: nothing kept behind it.
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            host.show({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
            verify(host.previous === null)
            verify(host.eventCard !== null, "a computer keeps the cards it made")
        }

        // A phone keeps the card shown and the one Back goes to, no other, and
        // none once closed; but the task's card, once made, as the Tasks page
        // kept its panel (review of 590eb18, later 1).
        function test_a_phone_keeps_what_it_shows() {
            shell.compact = true
            try {
                const host = makeHost()
                host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
                wait(20)
                host.follow({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
                wait(20)
                verify(host.eventCard !== null && host.needCard !== null, "Back's card kept")
                host.show({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
                wait(20)
                verify(host.eventCard === null, "opened from a page: the appointment's card unloaded")
                verify(host.needCard !== null)
                host.close()
                wait(20)
                verify(host.needCard === null, "closed: unloaded")
                host.show({ kind: "step", owner: "t1" })
                wait(20)
                const panel = host.taskPanel
                verify(panel !== null)
                host.show({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
                wait(20)
                verify(host.taskPanel === panel, "the task's card kept beside another card")
                host.close()
                wait(20)
                verify(host.taskPanel === panel, "and once closed")
            } finally {
                shell.compact = false
            }
        }

        // A meal's card: that day's row, its actions by that day's writer; a day gone by said, nothing offered.
        function test_a_meal_s_card() {
            const host = makeHost()
            host.show({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
            wait(20)
            const card = host.needCard
            compare(card.title, "Lunch")
            verify(card.when.indexOf("12:10 – 13:00") >= 0, card.when)
            verify(root.find(card, "cardEdit").visible)
            const later = root.find(card, "needCardLater")
            verify(later.visible)
            // Edit opens that day's form for its times.
            root.find(card, "cardEdit").clicked()
            wait(20)
            const form = root.all(card, c => c.keptKey !== undefined)
            compare(form.length, 1)
            compare(form[0].keptKey, "need:2096-10-01|meal:1|times")
            verify(form[0].visible || form[0].opened, "its form open")
            form[0].close()
            later.clicked()
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].what, mock.calls[0].edit.date, mock.calls[0].edit.key, mock.calls[0].edit.action].join(" "), "changeNeed 2096-10-01 meal:1 later")
            // A day gone by: as it was; no Edit, no action, and no sentence to say so (no notice rows).
            mock.past = true
            card.read()
            verify(!root.find(card, "cardEdit").visible)
            verify(root.find(card, "cardWhy") === null || !root.find(card, "cardWhy").visible, "no « Ce jour est passé… » on the card")
            verify(!root.find(card, "needCardLater").visible)
        }

        // Health in the plan: the night's bedtime and waking said afterwards, from its card, one
        // time each in the day's form, sent as that night's « down » and « up »; a meal has neither.
        function test_the_night_s_bed_and_waking_typed_afterwards() {
            const host = makeHost()
            host.show({ kind: "night", srcDate: "2096-10-01", srcKey: "sleep" })
            wait(20)
            verify(root.find(host.needCard, "needCardDown").visible && root.find(host.needCard, "needCardUp").visible)
            const form = createTemporaryObject(needFormComponent, root, { keeper: keeper })
            const day = { date: "2096-10-01", title: "Monday", today: true }
            const night = JSON.parse(mock.needItem("2096-10-01", "sleep")).item
            form.edit("down", day, night)
            verify(form.oneTime)
            compare(form.fromWords, "need-form-down")
            mock.calls = []
            // The one time field shown: « Coucher » (the hidden ones, waking and bedtime, are not).
            const from = root.all(form.contentItem, c => c.inputMethodHints === Qt.ImhTime && c.visible)[0]
            verify(from !== undefined)
            from.text = "1:30"
            form.save()
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].edit.key, mock.calls[0].edit.action, mock.calls[0].edit.from].join(" "), "sleep down 01:30")
            form.edit("up", day, night)
            compare(form.fromWords, "need-form-up")
            host.show({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
            wait(20)
            verify(!root.find(host.needCard, "needCardDown").visible)
        }

        // The alarm at the end of a night or of a nap, that one alone: a switch in its card and its
        // menu, on when it rings that day; pressed, that day's writer is asked the other way
        // (`changeNeed`, "alarm" or "no-alarm"), for the card's own day; a meal has none.
        function test_the_alarm_switch_of_a_night_and_a_nap() {
            mock.rings = false
            const host = makeHost()
            host.show({ kind: "night", srcDate: "2096-10-01", srcKey: "sleep" })
            wait(20)
            const night = root.find(host.needCard, "needCardAlarm")
            verify(night.visible)
            verify(!night.checked)
            compare(night.text, "wake-this-night:07:00")
            mouseClick(night)
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].what, mock.calls[0].edit.date, mock.calls[0].edit.key, mock.calls[0].edit.action].join(" "), "changeNeed 2096-10-01 sleep alarm")
            verify(!night.checked, "as the night says until it is read again, never the position the press left")
            mock.rings = true
            host.needCard.read()
            verify(night.checked, "read again: on, its binding kept after the press")
            mouseClick(night)
            compare(mock.calls[1].edit.action, "no-alarm")
            verify(night.checked, "on until read again")
            // A nap: the same switch, at its end.
            mock.calls = []
            mock.rings = false
            host.show({ kind: "nap", srcDate: "2096-10-01", srcKey: "nap:0" })
            wait(20)
            const nap = root.find(host.needCard, "needCardAlarm")
            verify(nap.visible && !nap.checked)
            compare(nap.text, "wake-this-nap:14:20")
            mouseClick(nap)
            compare([mock.calls[0].edit.key, mock.calls[0].edit.action].join(" "), "nap:0 alarm")
            // Its menu: the same, ticked when it rings.
            mock.calls = []
            mock.rings = true
            host.needMenu({ kind: "nap", srcDate: "2096-10-01", srcKey: "nap:0" })
            wait(20)
            const menu = host.needMenuNow()
            const item = root.all(menu.contentItem, c => c.objectName === "needAlarm")
            verify(item.length === 1 && item[0].visible && item[0].checkable && item[0].checked)
            compare(item[0].text, "wake-this-nap:14:20")
            item[0].triggered()
            compare([mock.calls[0].what, mock.calls[0].edit.date, mock.calls[0].edit.key, mock.calls[0].edit.action].join(" "), "changeNeed 2096-10-01 nap:0 no-alarm")
            menu.close()
            // A meal has no alarm.
            mock.rings = false
            host.show({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
            wait(20)
            verify(!root.find(host.needCard, "needCardAlarm").visible)
        }

        // At a phone's 360 points, in French, the nap's alarm switch stays within the card: its
        // sentence wraps (review of the branch `wake`, L3).
        function test_the_alarm_switch_fits_a_phone() {
            mock.french = true
            const host = createTemporaryObject(hostComponent, root, { width: 360, height: 760 })
            waitForRendering(host)
            host.show({ kind: "nap", srcDate: "2096-10-01", srcKey: "nap:0" })
            wait(20)
            const nap = root.find(host.needCard, "needCardAlarm")
            verify(nap.visible)
            compare(nap.text, "Réveil à la fin de cette sieste, à 14:20")
            const right = nap.mapToItem(host, nap.width, 0).x
            verify(right <= host.width + 0.5, "past the card: " + right)
            verify(nap.width < nap.implicitWidth || nap.implicitWidth <= nap.parent.width, "within its row")
        }

        // "Had it" (the agenda's timeline, decision 4): a meal of today not begun offers it
        // in its card and its menu; just now, or at a time picked in two taps (HadAt.qml),
        // by its writer (`hadNeed`); one begun or over offers nothing of it.
        function test_a_meal_had_before_its_time() {
            mock.ahead = true
            const host = makeHost()
            host.show({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
            wait(20)
            const had = root.find(host.needCard, "needCardHad")
            verify(had.visible)
            had.clicked()
            wait(20)
            const popup = host.hadAt
            verify(popup !== null && popup.opened, "the time asked")
            const hours = root.all(popup.contentItem, c => c.objectName === "hadHour")
            verify(hours.length > 0)
            const hour = hours[0].modelData
            hours[0].clicked()
            wait(20)
            const minutes = root.all(popup.contentItem, c => c.objectName === "hadMinute")
            verify(minutes.length > 0)
            minutes[0].clicked()
            verify(!popup.opened, "two taps, then closed")
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].what, mock.calls[0].edit.date, mock.calls[0].edit.key, mock.calls[0].edit.from].join(" "), "hadNeed 2096-10-01 meal:1 " + (hour < 10 ? "0" : "") + hour + ":00")
            // Just now, from its menu.
            mock.calls = []
            host.needMenu({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
            wait(20)
            const menu = host.needMenuNow()
            const now = root.all(menu.contentItem, c => c.objectName === "needHadNow")
            verify(now.length === 1 && now[0].visible)
            now[0].triggered()
            compare(mock.calls.length, 1, JSON.stringify(mock.calls))
            compare([mock.calls[0].what, mock.calls[0].edit.from].join(" "), "hadNeed ")
            menu.close()
            // Begun, or over: not offered.
            mock.ahead = false
            host.needCard.read()
            verify(!had.visible)
        }

        // What you typed in a form closed without Save: given back at its next
        // opening, said so, over the event as it is then (a time moved since
        // stays where it went: review of 590eb18, M2); Save and Cancel forget it.
        function test_typed_text_is_kept() {
            const dialog = createTemporaryObject(dialogComponent, root, { keeper: keeper })
            dialog.edit("/c/dentist.ics", "")
            compare(dialog.keptLine, "")
            const title = root.find(dialog.contentItem, "eventTitle")
            verify(title !== null)
            title.text = "Dentist, the new one"
            dialog.close()
            verify(keeper.forms["/c/dentist.ics"] !== undefined, "kept when closed without Save")
            const typedAlone = JSON.stringify(Object.keys(keeper.forms["/c/dentist.ics"].form))
            // Moved meanwhile (a drag, the other device): the new times stay.
            mock.formStart = "2096-10-01T11:00"
            mock.formEnd = "2096-10-01T12:00"
            dialog.edit("/c/dentist.ics", "")
            compare(dialog.form().title, "Dentist, the new one", "given back")
            compare(dialog.form().start, "2096-10-01T11:00", "its new time, not the one read before")
            verify(dialog.keptLine.indexOf("card-typed-back") === 0, dialog.keptLine)
            compare(typedAlone, JSON.stringify(["title"]), "the field typed alone kept")
            dialog.save()
            const saved = mock.calls[mock.calls.length - 1].edit
            compare(saved.title + " " + saved.start + " " + saved.end, "Dentist, the new one 2096-10-01T11:00 2096-10-01T12:00")
            verify(keeper.forms["/c/dentist.ics"] === undefined, "saved: forgotten")
            // Its times typed: start, end, all day and the clock they are on kept as one.
            dialog.edit("/c/dentist.ics", "")
            compare(dialog.form().title, "Dentist")
            dialog.applyForm({ end: "2096-10-01T12:30" })
            dialog.close()
            compare(JSON.stringify(Object.keys(keeper.forms["/c/dentist.ics"].form).sort()), JSON.stringify(["all_day", "clock", "end", "start"]))
            dialog.edit("/c/dentist.ics", "")
            compare(dialog.form().end, "2096-10-01T12:30")
            const cancel = root.find(dialog.footer, "eventCancel")
            verify(cancel !== null)
            cancel.clicked()
            verify(keeper.forms["/c/dentist.ics"] === undefined, "cancelled: forgotten")
            // A meal's form for its day, the same.
            const form = createTemporaryObject(needFormComponent, root, { keeper: keeper })
            const day = { date: "2096-10-01", title: "Monday", today: true }
            const lunch = () => JSON.parse(mock.needItem("2096-10-01", "meal:1")).item
            form.edit("times", day, lunch())
            form.close()
            verify(keeper.forms["need:2096-10-01|meal:1|times"] === undefined, "nothing typed: nothing kept")
            form.edit("times", day, lunch())
            const before = root.all(form.contentItem, c => c.objectName === "needBefore")[0]
            verify(before !== undefined)
            before.value = before.value + 5
            form.close()
            const kept = keeper.forms["need:2096-10-01|meal:1|times"]
            verify(kept !== undefined, "typed: kept")
            // Moved meanwhile by a drag: its new times, the minutes typed.
            mock.mealFrom = "13:10"
            mock.mealTo = "14:00"
            form.edit("times", day, lunch())
            verify(form.keptLine.indexOf("card-typed-back") === 0)
            compare(form.typed().from + " " + form.typed().to + " " + form.typed().before, "13:10 14:00 25", "its new times, the minutes typed")
            compare(JSON.stringify(Object.keys(kept.form)), JSON.stringify(["before"]), "the field typed alone kept")
        }

        // On a phone the card covers the page: a place opened from it (a tie,
        // a notification) closes it, so that the place shows; on a computer it
        // stays beside the page (review of 590eb18, M3).
        function test_a_phone_s_card_leaves_for_a_place() {
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            host.leave()
            verify(host.open, "a computer keeps it beside the page")
            shell.compact = true
            try {
                host.leave()
                verify(!host.open, "a phone closes it")
            } finally {
                shell.compact = false
            }
        }

        // A repeating appointment's card shows the time tapped, whatever card
        // was shown before; its menu acts on that time (review of 590eb18, M1).
        function test_an_appointment_s_card_follows_the_time_tapped() {
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/yoga.ics", srcStart: mock.s2 })
            wait(20)
            compare(host.eventCard.event.start, mock.s2)
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            compare(host.eventCard.title, "Dentist")
            host.close()
            host.show({ kind: "event", srcKey: "/c/yoga.ics", srcStart: mock.s1 })
            wait(20)
            verify(host.eventCard.event !== null, "not gone")
            compare(host.eventCard.event.start, mock.s1)
            // Its menu on the other time, Delete, only this time: in the card, at that time.
            host.eventMenu({ srcKey: "/c/yoga.ics", srcStart: mock.s2 })
            const menu = root.all(host, c => c.inCard !== undefined && c.ask !== undefined)[0]
            verify(menu !== undefined)
            menu.close()
            menu.inCard(card => {
                compare(card.event.start, mock.s2, "the menu's own time in the card")
                card.deleteNow(true)
            })
            const asked = mock.calls.filter(c => c.what === "deleteEvent")
            compare(asked.length, 1, JSON.stringify(mock.calls))
            compare([asked[0].key, asked[0].start, asked[0].onlyThis].join(" "), "/c/yoga.ics " + mock.s2 + " true")
            // A reminder names its file and its time (`remind::event_time`; review of 590eb18, later 6).
            compare(JSON.stringify(host.eventTime("/c/yoga.ics#" + mock.s2)), JSON.stringify({ key: "/c/yoga.ics", start: mock.s2 }))
            compare(JSON.stringify(host.eventTime("/c/dentist.ics")), JSON.stringify({ key: "/c/dentist.ics", start: 0 }), "its file alone: its next time")
        }

        // The task's card: a field being typed in is saved before the card goes
        // to another task (review of 590eb18, later 9); a new task's form makes
        // the task when its title is given, and goes on as its card.
        // Busy (« Indisponible ») on an event's card: its mark shown, changed at once; a
        // meeting with others keeps its organizer's, shown, never written.
        function test_busy_on_an_event_s_card() {
            const host = makeHost()
            verify(host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 }))
            verify(!root.find(host.eventCard, "eventBusyDetail").active, "busy, as a time is unless said free: not said")
            host.eventCard.add("busy")
            const busy = root.find(host.eventCard, "eventCardBusy")
            verify(busy !== null && busy.visible && busy.enabled && busy.checked)
            busy.toggle()
            busy.toggled()
            const asked = mock.calls.filter(c => c.what === "change:busy")
            compare(asked.length, 1, JSON.stringify(mock.calls))
            compare(asked[0].key + " " + asked[0].value, "/c/dentist.ics false")
            // One changed time: its RECURRENCE-ID goes with it, so that only that time changes (review B7).
            verify(host.show({ kind: "event", srcKey: "/c/choir.ics", srcStart: 4000400000 }))
            wait(20)
            mock.calls = []
            host.eventCard.add("busy")
            const choir = root.find(host.eventCard, "eventCardBusy")
            choir.toggle()
            choir.toggled()
            compare(mock.calls.filter(c => c.what === "change:busy")[0].rid, "20961005T090000Z")
            // A placeholder left out of an availability by a word of its agenda: busy as usual, yet its
            // switch shows, saying in its own words where it is not counted (no row of its own).
            verify(host.show({ kind: "event", srcKey: "/c/closed.ics", srcStart: 4000600000 }))
            wait(20)
            verify(root.find(host.eventCard, "eventBusyDetail").active, "left out somewhere: shown")
            const closed = root.find(host.eventCard, "eventCardBusy")
            verify(closed.visible && closed.checked, "the event as it is: busy")
            compare(closed.text, "Busy, except for “For Sam”")
            verify(root.all(host.eventCard, c => c.objectName === "eventCardBusyLeftOut").length === 0, "no row of its own")
            // A calendar free as a whole, a meeting with others: nothing shown, nothing offered.
            for (const other of [{ srcKey: "/c/market.ics", srcStart: 4000500000 }, { srcKey: "/c/board.ics", srcStart: 4000172800 }]) {
                verify(host.show(Object.assign({ kind: "event" }, other)))
                wait(20)
                verify(!root.find(host.eventCard, "eventBusyDetail").active, other.srcKey)
                root.find(host.eventCard, "eventAddDetail").clicked()
                wait(20)
                const more = root.all(host.eventCard, c => c.objectName === "eventMoreMenu")[0]
                verify(!root.all(more.contentItem, c => c.objectName === "eventAdd:busy")[0].offered, other.srcKey)
                more.close()
            }
        }

        // "As usual" says what it gives for an event that leaves you free (none), in
        // the card and in the form, while Busy is off; busy again, the usual words.
        function test_as_usual_says_none_for_a_free_event() {
            mock.remindKey = "/c/dentist.ics"
            mock.remindFree = true
            const host = makeHost()
            verify(host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 }))
            wait(20)
            root.find(host.eventCard, "eventWhen").clicked()
            wait(20)
            const remind = root.within(host.eventCard, "eventWhenEditor", "eventCardRemind")
            verify(remind !== null && remind.visible)
            compare(remind.model[0].label, "event-remind-usual-free", "free: none as usual, said")
            mock.remindFree = false
            host.eventCard.read()
            compare(remind.model[0].label, "event-remind-usual", "busy: the usual words")
            mock.remindKey = ""
            const dialog = createTemporaryObject(dialogComponent, root, { keeper: keeper })
            dialog.edit("/c/dentist.ics", "")
            const usual = root.find(dialog.contentItem, "eventRemind")
            compare(usual.model[0].label, "event-remind-usual", "busy")
            const busy = root.find(dialog.contentItem, "eventBusy")
            busy.toggle()
            busy.toggled()
            compare(usual.model[0].label, "event-remind-usual-free", "Busy off: none as usual, said")
            dialog.close()
        }

        // Your own reminders (reminders model, step 6): the usual one rings by its button, each
        // further one a chip on the same line, « + » adds one, a chip's how changes; the form
        // sends them; a meeting with others sends none (kept as its file has them).
        function test_own_reminders_are_chips_on_the_remind_line() {
            const dialog = createTemporaryObject(dialogComponent, root, { keeper: keeper })
            dialog.edit("/c/dentist.ics", "")
            const rings = root.find(dialog.contentItem, "eventRemindRings")
            verify(rings !== null && rings.visible && !rings.checked)
            rings.toggle()
            rings.toggled()
            verify(dialog.remindRings, "the usual one rings")
            dialog.alsoRemind = [{ when: "days-before", days: 1, at: 1140, how: "tell" }]
            compare(dialog.ownSaid.chips.length, 1)
            const chip = root.find(dialog.contentItem, "eventOwnReminder")
            verify(chip !== null && chip.visible, "a chip on the line")
            compare(chip.name, "days-before:tell")
            dialog.setOwnHow(0, "ring")
            compare(dialog.alsoRemind[0].how, "ring")
            verify(root.find(dialog.contentItem, "eventAddReminder").visible, "« + » while something is offered")
            const sent = dialog.form()
            compare(JSON.stringify([sent.remind_rings, sent.also_remind]), JSON.stringify([true, [{ when: "days-before", days: 1, at: 1140, how: "ring" }]]))
            chip.removeAsked()
            compare(dialog.alsoRemind.length, 0, "× takes it off")
            // Another program's alarm: a grey chip, its ✕ kept until Save.
            dialog.alarms = [{ label: "15 minutes before", at: -900 }, { label: "1 day before", at: -86400 }]
            const other = root.find(dialog.contentItem, "eventOtherAlarm")
            verify(other !== null && other.visible && other.quiet && other.removable, "a grey chip with its ✕")
            compare(other.name, "15 minutes before")
            compare(dialog.form().alarms_off.length, 0)
            other.removeAsked()
            compare(dialog.alarms.map(a => a.at), [-86400])
            compare(dialog.form().alarms_off, [-900])
            dialog.withOthers = true
            compare(JSON.stringify([dialog.form().remind_rings, dialog.form().also_remind]), "[null,null]", "a meeting with others: unsaid, kept")
            dialog.close()
        }

        // Another person's event (second review, item 7): its form offers no Remind; its card
        // says whose agenda it is and nothing of your rules for busy time.
        function test_another_person_s_event_offers_no_remind_nor_your_busy_rules() {
            const dialog = createTemporaryObject(dialogComponent, root, { keeper: keeper })
            dialog.edit("/c/lesson.ics", "")
            verify(dialog.theirs, "read from the form")
            verify(!root.find(dialog.contentItem, "eventRemind").visible, "no Remind")
            dialog.close()
            const mine = createTemporaryObject(dialogComponent, root, { keeper: keeper })
            mine.edit("/c/dentist.ics", "")
            verify(!mine.theirs, "yours")
            mine.close()
            const host = makeHost()
            verify(host.show({ kind: "event", srcKey: "/c/lesson.ics", srcStart: 4000020000 }))
            wait(20)
            const card = host.eventCard
            verify(root.find(card, "eventAgenda").visible, "its agenda said, whose it is at a press")
            verify(!card.around, "no reminder nor time of yours around it")
        }

        // Busy in an event's form: a time busy, a whole day free, unless the switch was
        // pressed; saved with the form; a meeting with others' greyed.
        function test_busy_in_an_event_s_form() {
            const dialog = createTemporaryObject(dialogComponent, root, { keeper: keeper })
            dialog.edit("/c/dentist.ics", "")
            const busy = root.find(dialog.contentItem, "eventBusy")
            verify(busy !== null && busy.visible && busy.enabled && busy.checked)
            busy.toggle()
            busy.toggled()
            mock.calls = []
            dialog.save()
            const saved = mock.calls.filter(c => c.what === "saveEvent")
            compare(saved.length, 1, JSON.stringify(mock.calls))
            compare(saved[0].edit.busy, false, "said free")
            // A new event made a whole day: free, as Google makes it; once pressed, the switch stays.
            dialog.edit("", "2096-10-05")
            const allDay = root.find(dialog.contentItem, "eventAllDay")
            verify(busy.checked)
            allDay.toggle()
            allDay.toggled()
            verify(!busy.checked, "a whole day: free")
            busy.toggle()
            busy.toggled()
            allDay.toggle()
            allDay.toggled()
            verify(busy.checked, "pressed: kept as said")
            dialog.close()
            // Untouched, nothing said of Busy: no mark frozen when the kind changes (B6).
            const quiet = createTemporaryObject(dialogComponent, root, { keeper: keeper })
            quiet.edit("/c/dentist.ics", "")
            const quietAllDay = root.find(quiet.contentItem, "eventAllDay")
            quietAllDay.toggle()
            quietAllDay.toggled()
            mock.calls = []
            quiet.save()
            compare(mock.calls.filter(c => c.what === "saveEvent")[0].edit.busy, null, "unsaid, left unsaid")
            quiet.close()
            // A whole day its file says busy: All day off and on again keeps it busy (B13).
            const away = createTemporaryObject(dialogComponent, root, { keeper: keeper })
            away.edit("/c/away.ics", "")
            const awayBusy = root.find(away.contentItem, "eventBusy")
            const awayAllDay = root.find(away.contentItem, "eventAllDay")
            verify(awayBusy.checked, "said busy")
            awayAllDay.toggle()
            awayAllDay.toggled()
            awayAllDay.toggle()
            awayAllDay.toggled()
            verify(awayBusy.checked, "still busy")
            mock.calls = []
            away.save()
            compare(mock.calls.filter(c => c.what === "saveEvent")[0].edit.busy, true)
            away.close()
            const meeting = createTemporaryObject(dialogComponent, root, { keeper: keeper })
            meeting.edit("/c/board.ics", "")
            verify(!root.find(meeting.contentItem, "eventBusy").enabled, "a meeting with others: greyed")
        }

        // Regression (review of the light cards, 1): a tap on a pill of a new task made the task
        // at once, in the list preset (the line lost the focus). It is made by Enter, or as the
        // card is left; the list stays choosable until then, by a tap on its pill; the line losing
        // the focus (a menu, the phone going to the background) makes nothing and keeps the words.
        function test_a_pill_tapped_never_makes_the_new_task() {
            const host = makeHost()
            mock.calls = []
            compare(host.startNewTask(null), "")
            wait(20)
            const panel = host.taskPanel
            const title = root.find(panel, "taskTitle")
            title.text = "Prepare the board meeting"
            title.forceActiveFocus()
            const list = root.find(panel, "taskList")
            mouseClick(list)
            const menu = panel.menu("list")
            tryVerify(() => menu.visible, 2000, "its menu under it")
            compare(mock.calls.filter(c => c.what === "saveTask").length, 0, "nothing made by the tap")
            verify(list.enabled, "the list still choosable")
            const home = root.all(menu.contentItem, c => c.text === "Home" && c.triggered !== undefined)[0]
            home.triggered()
            menu.close()
            tryVerify(() => !menu.visible)
            compare(panel.detail.list, "dav/home")
            // The focus gone elsewhere, as when the phone goes to the background: nothing made, the words kept.
            root.forceActiveFocus()
            wait(10)
            compare(mock.calls.filter(c => c.what === "saveTask").length, 0, "nothing made by the focus leaving")
            compare(title.text, "Prepare the board meeting")
            verify(host.ref.making)
            title.accepted()
            const made = mock.calls.filter(c => c.what === "saveTask" && c.uid === "")
            compare(made.length, 1, "made by Enter")
            compare([made[0].edit.title, made[0].list].join(" | "), "Prepare the board meeting | dav/home")
        }

        // Put away on a phone with a title typed and no Enter: the new task is made at once, once,
        // the card staying open as the task's; nothing typed, nothing made (implementer 9's
        // decision 6, as N9-b for events).
        function test_put_away_with_a_title_typed_makes_the_new_task() {
            const host = makeHost()
            mock.calls = []
            compare(host.startNewTask(null), "")
            wait(20)
            const panel = host.taskPanel
            panel.goneAway()
            compare(mock.calls.filter(c => c.what === "saveTask").length, 0, "nothing typed: nothing made")
            verify(panel.making)
            root.find(panel, "taskTitle").text = "Renew the passport"
            panel.goneAway()
            panel.goneAway()
            const made = mock.calls.filter(c => c.what === "saveTask" && c.uid === "")
            compare(made.length, 1, "made once")
            compare(made[0].edit.title, "Renew the passport")
            verify(!panel.making, "the card is the task's now")
        }

        // A routine « quand je veux » (TODO 15z): the empty line offers nothing (chores-routines R6),
        // a typed beginning of its title does; Enter, or its chip, calls it for today instead of
        // making a new task.
        function test_the_line_calls_a_template() {
            const host = makeHost()
            mock.hasTemplates = true
            mock.calls = []
            compare(host.startNewTask(null), "")
            wait(20)
            const panel = host.taskPanel
            const title = root.find(panel, "taskTitle")
            const offers = root.find(panel, "taskLineTemplates")
            verify(offers === null || !offers.visible, "the empty line offers nothing")
            title.text = "Pia"
            wait(10)
            verify(root.find(panel, "taskLineTemplate:t-piano") !== null, "a beginning of its title")
            title.accepted()
            compare(JSON.stringify(mock.calls.filter(c => c.what === "setTaskTurn").map(c => [c.uid, c.turn])), JSON.stringify([["t-piano", "call"]]))
            compare(mock.calls.filter(c => c.what === "saveTask" && c.uid === "").length, 0, "no new task made")
            verify(!panel.making)
            // Another title: a new task, as before.
            mock.calls = []
            compare(host.startNewTask(null), "")
            wait(20)
            title.text = "Polish the shoes"
            wait(10)
            verify(!root.find(panel, "taskLineTemplates").visible)
            title.accepted()
            compare(mock.calls.filter(c => c.what === "saveTask" && c.uid === "").length, 1)
            mock.hasTemplates = false
        }

        // Regression (review of the light cards, 2): the line cut words out of the title with no
        // way back, read a title Sioul gave (a message's subject), replaced the project a task was
        // made from with a "#word", and kept what deleted words had set. Each understood item now
        // shows as a pill whose ✕ puts its words back into the title for good; a given title is
        // never read; a "#word" adds a category; words deleted take what they set with them,
        // unless it was set by hand.
        function test_the_line_s_words_can_be_kept() {
            const host = makeHost()
            mock.calls = []
            compare(host.startNewTask(null), "")
            wait(20)
            const panel = host.taskPanel
            const title = root.find(panel, "taskTitle")
            title.text = "Polish the shoes tomorrow ~20m #shoes"
            wait(10)
            compare(panel.lineChips.length, 3)
            compare([panel.edit.start, panel.edit.estimate, panel.edit.categories.join(",")].join(" "), "2096-10-02 20 shoes")
            // Pressed as by hand (a popup of an earlier test may lie over its place).
            root.find(panel, "taskLineChip:start").clicked()
            compare(panel.edit.start, "", "kept as words: no day to start")
            verify(root.find(panel, "taskLineChip:start") === null || !root.find(panel, "taskLineChip:start").visible, "its pill gone")
            title.accepted()
            let made = mock.calls.filter(c => c.what === "saveTask" && c.uid === "").pop()
            compare([made.edit.title, made.edit.start, made.edit.estimate, made.edit.categories.join(",")].join(" | "), "Polish the shoes tomorrow |  | 20 | shoes")
            // Words deleted take what they set with them; what was set by hand stays.
            compare(host.startNewTask(null), "")
            wait(20)
            title.text = "Polish tomorrow"
            wait(10)
            compare(panel.edit.start, "2096-10-02")
            panel.change("estimate", 45)
            title.text = "Polish"
            wait(10)
            compare([panel.edit.start, panel.edit.estimate].join(" "), " 45", "the day gone with its word, the length set by hand kept")
            host.close()
            // A title Sioul gives (a message's subject) is never read.
            mock.calls = []
            compare(host.startNewTask({ uri: "mid:subject@example.org", key: "", start: 0 }), "")
            wait(20)
            compare(title.text, "Meeting tomorrow ~20m")
            compare(panel.lineChips.length, 0, "nothing read in it")
            title.accepted()
            made = mock.calls.filter(c => c.what === "saveTask" && c.uid === "").pop()
            compare([made.edit.title, made.edit.start, made.edit.estimate].join(" | "), "Meeting tomorrow ~20m |  | 30")
            // A "#word" adds a category; the project it was made from stays.
            mock.calls = []
            compare(host.startNewTask({ uri: "sioul:project/client", key: "", start: 0 }), "")
            wait(20)
            title.text = "Invoice #urgent"
            title.accepted()
            made = mock.calls.filter(c => c.what === "saveTask" && c.uid === "").pop()
            compare([made.edit.title, made.edit.projects.join(","), made.edit.categories.join(",")].join(" | "), "Invoice | client | urgent")
        }

        // Notes written on a card say what their writing began from (review of the light cards,
        // 6): changed meanwhile elsewhere, the backend keeps their ticks or says another version
        // was there, with Undo. Back leaves the writing, saved.
        function test_notes_written_say_what_they_began_from() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t3" })
            wait(50)
            const panel = host.taskPanel
            panel.editing = true
            wait(20)
            const field = root.find(panel, "cardNotesField")
            verify(field !== null && field.visible, "written in place")
            field.text = "Bring:\n- [ ] Health card\n- [ ] Glasses"
            mock.calls = []
            verify(panel.stepBack(), "Back leaves the writing first")
            const saved = mock.calls.filter(c => c.what === "saveTask")
            compare(saved.length, 1, JSON.stringify(mock.calls))
            compare([saved[0].edit.notes_undo, saved[0].edit.notes_base].join(" | "), "true | Bring:\n- [ ] Health card")
            verify(!panel.editing)
        }

        // « For the call » (docs/written-kit.md): on a call alone, folded; what to say first, each
        // reference to copy, and « Confirm in writing » once it is done.
        function test_a_call_task_s_card() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t2" })
            wait(50)
            const panel = host.taskPanel
            compare(root.find(panel, "callTaskCard"), null, "no call")
            panel.detail = Object.assign({}, panel.detail, { call: { say_first: "Hello, I am Camille.", references: [{ what: "Water Board", reference: "C-100", uri: "sioul:contract/w" }, { what: "", reference: "File 48", uri: "sioul:letter/l" }] } })
            wait(20)
            const card = root.find(panel, "callTaskCard")
            verify(card !== null && card.visible, "the card")
            verify(!card.open, "folded")
            card.open = true
            wait(20)
            compare(root.find(card, "callSayFirst").text, "Hello, I am Camille.")
            compare(root.find(card, "callReference").text, "C-100")
            const confirm = root.find(card, "callConfirm")
            verify(!confirm.visible, "not done yet")
            card.called = true
            verify(confirm.visible, "done")
        }

        // Regression (16 December 2026: a double tap opened the notes in an empty field, and
        // its save wiped a task's): the notes open in the field with their text, by « Edit the
        // notes », a double tap or F2; saved unchanged, nothing is written; a field that never
        // showed them saves nothing; emptied on purpose, the save says so; the list stays.
        function test_the_notes_open_with_their_text() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t3" })
            wait(50)
            const panel = host.taskPanel
            const notes = "Bring:\n- [ ] Health card"
            const block = root.find(panel, "taskNotes")
            // Said in words, under them.
            const edit = root.find(panel, "cardNotesEdit")
            verify(edit !== null && edit.visible && edit.text.length > 0 && edit.icon.name !== "", "a worded action with its icon")
            edit.clicked()
            wait(20)
            verify(panel.editing, "written in place")
            let field = root.find(panel, "cardNotesField")
            compare(field.text, notes, "the field opens with the notes")
            // Saved unchanged: nothing written.
            mock.calls = []
            verify(panel.stepBack())
            compare(mock.calls.filter(c => c.what === "saveTask").length, 0, JSON.stringify(mock.calls))
            // A double tap on them read.
            root.find(panel, "cardNotesRead").plainDoubleTap()
            wait(20)
            verify(panel.editing)
            compare(root.find(panel, "cardNotesField").text, notes)
            panel.stepBack()
            // F2 on the notes focused, never a letter.
            block.forceActiveFocus()
            keyClick(Qt.Key_E)
            verify(!panel.editing, "no letter opens them")
            keyClick(Qt.Key_F2)
            wait(20)
            verify(panel.editing, "F2 opens them")
            field = root.find(panel, "cardNotesField")
            compare(field.text, notes)
            // A field that never showed them: nothing it holds is saved.
            block.loaded = false
            field.text = ""
            mock.calls = []
            verify(!block.commit(), "refused")
            compare(mock.calls.filter(c => c.what === "saveTask").length, 0)
            panel.editing = false
            wait(10)
            // A word changed: the list kept, line for line.
            panel.editing = true
            wait(20)
            field = root.find(panel, "cardNotesField")
            compare(field.text, notes, "loaded again")
            field.text = notes.replace("Bring:", "Bring along:")
            mock.calls = []
            panel.stepBack()
            let saved = mock.calls.filter(c => c.what === "saveTask")
            compare(saved.length, 1)
            compare(saved[0].edit.notes, "Bring along:\n- [ ] Health card")
            compare(saved[0].edit.notes_cleared, false)
            // No-break spaces: opened and left, nothing written; a word typed, they stay.
            const french = "À prendre\u00a0:\n- [ ] Carte\u00a0: verte"
            panel.detail = Object.assign({}, panel.detail, { edit: Object.assign({}, panel.detail.edit, { notes: french }) })
            panel.editing = true
            wait(20)
            mock.calls = []
            panel.stepBack()
            compare(mock.calls.filter(c => c.what === "saveTask").length, 0, "nobody typed anything")
            panel.editing = true
            wait(20)
            field = root.find(panel, "cardNotesField")
            field.insert(field.length, " claire")
            mock.calls = []
            panel.stepBack()
            saved = mock.calls.filter(c => c.what === "saveTask")
            compare(saved.length, 1)
            compare(saved[0].edit.notes, french + " claire")
            // Emptied on purpose: the save says so.
            panel.detail = Object.assign({}, panel.detail, { edit: Object.assign({}, panel.detail.edit, { notes: notes }) })
            panel.editing = true
            wait(20)
            root.find(panel, "cardNotesField").text = ""
            mock.calls = []
            panel.stepBack()
            saved = mock.calls.filter(c => c.what === "saveTask")
            compare(saved.length, 1)
            compare([saved[0].edit.notes, saved[0].edit.notes_cleared].join(" | "), " | true")
        }

        // Busy while I work on it, a line of « + Detail » (the light cards): absent from a task
        // that is not busy, shown once chosen, saved at once with the task's fields.
        // Review 40 R40-6: the task's bar has the event's ⋮, at the same place, last before ✕;
        // Start, Done and Put off keep their words beside it; its menu holds the time noted by
        // hand and Give up. The message's stands there too (tst_cardunity.qml).
        function test_the_task_s_more_stands_where_the_event_s_does_data() {
            return [{ tag: "computer", compact: false, width: 900 }, { tag: "phone", compact: true, width: 412 }]
        }
        function test_the_task_s_more_stands_where_the_event_s_does(data) {
            shell.compact = data.compact
            testTheme.compact = data.compact
            const host = makeHost()
            host.width = data.width
            const lastBeforeClose = (card, more) => {
                const bar = card.barItem
                const end = bar.closeItem.visible ? bar.closeItem.mapToItem(card, 0, 0).x - bar.spacing : bar.mapToItem(card, bar.width, 0).x
                verify(end <= card.width + 0.5, "the bar within the card: " + end + " of " + card.width)
                return [Math.round(card.width - more.mapToItem(card, more.width, 0).x), Math.round(card.width - end)]
            }
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            const eventMore = root.find(host.eventCard, "eventCardMore")
            verify(eventMore !== null && eventMore.visible)
            const eventAt = lastBeforeClose(host.eventCard, eventMore)
            // A phone shows one card at a time: the event's goes once the task's shows.
            const eventWidth = eventMore.width
            compare(eventAt[0], eventAt[1], "the event's ⋮ last before ✕")
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            const more = root.find(panel, "taskMore")
            verify(more !== null && more.visible, "the task's ⋮")
            const taskAt = lastBeforeClose(panel, more)
            compare(taskAt[0], taskAt[1], "the task's ⋮ last before ✕")
            compare(taskAt, eventAt, "at the event's place")
            fuzzyCompare(more.width, eventWidth, 1, "the same ⋮'s width")
            for (const name of ["taskStart", "taskDone", "taskPutOff"]) {
                const act = root.find(panel, name)
                verify(act !== null && act.visible && act.text !== "", name + " keeps its words in the bar")
            }
            more.clicked()
            wait(20)
            const menu = root.all(panel, c => c.objectName === "taskMoreMenu")[0]
            verify(menu !== undefined && menu.opened, "its menu")
            mock.calls = []
            root.all(menu.contentItem, c => c.objectName === "taskMoreGiveUp")[0].triggered()
            const set = mock.calls.filter(c => c.what === "status" || c.what === "setTaskStatus")
            verify(set.length === 1 && JSON.stringify(set[0]).indexOf("cancelled") >= 0, JSON.stringify(mock.calls))
            menu.close()
            shell.compact = false
            testTheme.compact = false
        }

        // The coordinator's tour of 24 December 2026 (a computer's side card of 520 points): the
        // task's Start, Done and Put off pushed ✕ and ⋮ past the card's edge. The frame's bar keeps
        // ⋮ and ✕ at its right edge on every card, the actions taking what is left: at 520 the
        // task's Done and Put off say their icons alone (the stand-in's words are long), at 1280
        // and on a phone's 412 points they keep their words.
        function test_the_bar_keeps_more_and_close_at_its_edge_data() {
            return [{ tag: "side card", compact: false, width: 520, short: true }, { tag: "narrow side card", compact: false, width: 400, short: true, icons: true }, { tag: "computer", compact: false, width: 1280, short: false }, { tag: "phone", compact: true, width: 412, short: false }]
        }
        function test_the_bar_keeps_more_and_close_at_its_edge(data) {
            shell.compact = data.compact
            testTheme.compact = data.compact
            try {
                const host = makeHost()
                host.width = data.width
                const atEdge = (card, more, what) => {
                    const bar = card.barItem
                    const close = bar.closeItem
                    const end = close.visible ? close.mapToItem(card, close.width, 0).x : bar.mapToItem(card, bar.width, 0).x
                    verify(end <= card.width + 0.5, what + ": ✕ inside the card, " + end + " of " + card.width)
                    verify(close.visible === !data.compact, what + ": ✕ on a computer, the window's ‹ on a phone")
                    const moreEnd = more.mapToItem(card, more.width, 0).x
                    verify(moreEnd <= (close.visible ? close.mapToItem(card, 0, 0).x : end) + 0.5, what + ": ⋮ before ✕, " + moreEnd)
                    verify(more.mapToItem(card, 0, 0).x >= 0, what + ": ⋮ inside the card")
                }
                host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
                wait(20)
                atEdge(host.eventCard, root.find(host.eventCard, "eventCardMore"), "the event")
                host.show({ kind: "step", owner: "t1" })
                wait(50)
                const panel = host.taskPanel
                waitForRendering(panel)
                atEdge(panel, root.find(panel, "taskMore"), "the task")
                const done = root.find(panel, "taskDone")
                const putOff = root.find(panel, "taskPutOff")
                verify(done.visible && putOff.visible && root.find(panel, "taskStart").visible)
                // Where the bar is short, the type's word gives way first, then Done's and Put off's words.
                const word = root.find(panel.barItem, "cardTypeWord")
                if (data.icons)
                    compare([word.visible, done.display === AbstractButton.IconOnly, putOff.display === AbstractButton.IconOnly], [false, true, true], "no word, then icons alone")
                else if (data.short)
                    verify(!word.visible || done.display === AbstractButton.IconOnly, "the side card's bar gives way")
                else
                    compare([done.display === AbstractButton.IconOnly, putOff.display === AbstractButton.IconOnly], [false, false], "their words where they fit")
                for (const act of [root.find(panel, "taskStart"), done, putOff])
                    verify(act.mapToItem(panel, act.width, 0).x <= root.find(panel, "taskMore").mapToItem(panel, 0, 0).x + 0.5, act.objectName + " before ⋮, never under it")
                compare([done.text, putOff.text], ["task-done", "task-put-off"], "their words kept for a tooltip and a screen reader")
            } finally {
                shell.compact = false
                testTheme.compact = false
            }
        }

        // Review 41 R41-3: a card opened from another card shows « ‹ previous title », which fills
        // as the actions do. With a long title Qt shrank both in proportion and cut ⋮, Put off and
        // Done off a computer's card. The actions keep their room; « ‹ » gives way first, its title
        // elided, and the task's words give way only to the room « ‹ » keeps at its arrow alone.
        function test_a_long_back_gives_way_to_the_actions_data() {
            const rows = []
            for (const lang of ["en", "fr"]) {
                for (const width of [520, 400, 1280])
                    rows.push({ tag: lang + " " + width, lang: lang, width: width })
            }
            return rows
        }
        function test_a_long_back_gives_way_to_the_actions(data) {
            mock.words = data.lang === "fr" ? { "task-start": "Commencer", "task-done": "Fait", "task-put-off": "Temporiser…", "chain-kind-task": "Tâche", "chain-kind-event": "Événement", "ui-back": "Retour" }
                                            : { "task-start": "Start", "task-done": "Done", "task-put-off": "Put off…", "chain-kind-task": "Task", "chain-kind-event": "Event", "ui-back": "Back" }
            const long = data.lang === "fr" ? "Rédiger un devis pour la Coopérative des Ateliers du Rhône et l’envoyer avant vendredi"
                                            : "Write a quote for the Cooperative of the Rhône Workshops and send it before Friday 18"
            verify(long.length >= 80, "a previous title of 80 characters")
            const host = makeHost()
            host.width = data.width
            const inside = (card, what) => {
                const bar = card.barItem
                const back = root.find(bar, "barBack")
                verify(back !== null && back.visible, what + ": « ‹ » shown")
                compare(back.text, long, what + ": « ‹ » says the previous card")
                const close = bar.closeItem
                verify(close.visible, what + ": ✕ on a computer")
                const closeAt = close.mapToItem(card, 0, 0).x
                verify(close.mapToItem(card, close.width, 0).x <= card.width + 0.5, what + ": ✕ inside the card")
                const slot = root.find(bar, "cardBarActions")
                verify(slot.width + 0.5 >= slot.childrenRect.width, what + ": the actions keep their room, " + slot.width + " of " + slot.childrenRect.width)
                verify(back.mapToItem(card, back.width, 0).x <= slot.mapToItem(card, 0, 0).x + 0.5, what + ": « ‹ » ends before the actions")
                if (back.width < back.implicitWidth - 0.5) {
                    const word = root.find(back, "barBackWord")
                    verify(!word.visible || word.truncated, what + ": the title elided where « ‹ » gives way")
                }
                return closeAt
            }
            const whole = (card, act, closeAt, what) => {
                verify(act !== null && act.visible, what + " shown")
                verify(act.mapToItem(card, 0, 0).x >= -0.5, what + " inside the card")
                verify(act.mapToItem(card, act.width, 0).x <= closeAt + 0.5, what + " whole, before ✕: " + act.mapToItem(card, act.width, 0).x + " of " + closeAt)
            }
            // The task, opened from an event whose title is long.
            // (The card read renames the card kept behind with its own title: the long one is given after.)
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            host.follow({ kind: "step", owner: "t1" })
            wait(50)
            verify(host.previous !== null)
            host.previous = Object.assign({}, host.previous, { title: long })
            const panel = host.taskPanel
            waitForRendering(panel)
            const taskClose = inside(panel, "the task")
            for (const name of ["taskStart", "taskDone", "taskPutOff", "taskMore"])
                whole(panel, root.find(panel, name), taskClose, "the task's " + name)
            // The event, opened from a task whose title is long.
            host.close()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            host.follow({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            verify(host.previous !== null)
            host.previous = Object.assign({}, host.previous, { title: long })
            waitForRendering(host.eventCard)
            const eventClose = inside(host.eventCard, "the event")
            whole(host.eventCard, root.find(host.eventCard, "eventCardMore"), eventClose, "the event's ⋮")
        }

        function test_busy_on_a_task() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            verify(root.find(panel, "taskBusy") === null, "not on the card of a task that is not busy")
            verify(panel.offers("busy"), "a line of « + Detail »")
            panel.addDetail("busy")
            wait(20)
            const busy = root.find(panel, "taskBusy")
            verify(busy !== null && busy.visible && busy.enabled && !busy.checked, "not busy unless said")
            mock.calls = []
            busy.toggle()
            busy.toggled()
            const saved = mock.calls.filter(c => c.what === "saveTask")
            compare(saved.length, 1, JSON.stringify(mock.calls))
            compare(saved[0].uid + " " + saved[0].edit.busy, "t1 true")
            verify(busy.checked)
            // What the availability holds for it, under the switch (review B4); nothing to say, no line.
            const none = root.find(panel, "taskBusyLine")
            verify(none === null || !none.visible, "no line when there is nothing to say")
            panel.detail = Object.assign({}, panel.detail, { busy_line: "Its time is not known yet." })
            wait(10)
            const line = root.find(panel, "taskBusyLine")
            verify(line !== null && line.visible && line.text === "Its time is not known yet.")
        }

        // A wait for a task given up for good (TODO 15m): its row says so, and × gives way to
        // « Give up too » and « No longer needs it »: the first gives this task up, the second
        // takes the wait away. A wait for a task not given up keeps × alone.
        function test_a_wait_for_a_task_given_up() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            panel.detail = Object.assign({}, panel.detail, { waits_for: [["t2", "Call the office", ""]], given_up: ["t2"] })
            wait(20)
            const ways = root.find(panel, "taskWaitGivenUp")
            verify(ways !== null && ways.visible, "its two ways out")
            mock.calls = []
            root.find(panel, "taskWaitNoLongerNeeded").clicked()
            const waits = mock.calls.filter(c => c.what === "setWaits")
            compare(waits.length, 1, JSON.stringify(mock.calls))
            compare(waits[0].uid + " " + waits[0].other + " " + waits[0].wait + " " + waits[0].most + " " + waits[0].end, "t1 t2 false 0 tell")
            root.find(panel, "taskWaitGiveUpToo").clicked()
            const status = mock.calls.filter(c => c.what === "setTaskStatus")
            compare(status.length, 1, JSON.stringify(mock.calls))
            compare(status[0].uid + " " + status[0].status, "t1 cancelled")
            panel.detail = Object.assign({}, panel.detail, { given_up: [] })
            wait(20)
            const none = root.find(panel, "taskWaitGivenUp")
            verify(none === null || !none.visible, "not given up: × alone")
        }

        // « Attend » and « Libère » in one block (creation design §3, §8 step 4): « + » ▸ « Libère
        // autre chose » opens it its way chosen; each list under its heading only when it has a
        // line; × on a task freed takes the wait away from this end (the same call, ends
        // swapped); a task found is tied the way chosen; the field's last line makes the task
        // from the words typed, in this task's list, and ties it; a task not made yet holds
        // what it frees in its form.
        function test_waits_and_frees_in_one_block() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            panel.addDetail("frees")
            wait(20)
            verify(panel.freeing, "its way chosen")
            compare(root.find(panel, "taskWaitWay").currentIndex, 1)
            const head = root.find(panel, "taskFreesHead")
            verify(head === null || !head.visible, "no heading without a line")
            panel.detail = Object.assign({}, panel.detail, { waits_for: [["t2", "Call the office", ""]], frees: [["t3", "Send the form"]] })
            wait(20)
            verify(root.find(panel, "taskWaitsHead").visible && root.find(panel, "taskFreesHead").visible, "both headings")
            mock.calls = []
            root.find(panel, "taskFreesRemove").clicked()
            let waits = mock.calls.filter(c => c.what === "setFrees")
            compare(waits.length, 1, JSON.stringify(mock.calls))
            compare([waits[0].uid, waits[0].other, waits[0].frees].join(" "), "t1 t3 false", "taken away from this end, on its own line")
            // Found and tied, « Libère »: the other one waits for this one, asked on this card's line.
            mock.calls = []
            panel.tieFound("t4", "Post it")
            waits = mock.calls.filter(c => c.what === "setFrees")
            compare([waits[0].uid, waits[0].other, waits[0].frees].join(" "), "t1 t4 true")
            // Refused at once (review 10 R10-8): said on this card.
            panel.tieFound("t-read", "Read only")
            compare(root.find(panel, "taskError").text, "Read only.")
            // « Attend »: this one waits for it.
            root.find(panel, "taskWaitWay").activated(0)
            verify(!panel.freeing)
            mock.calls = []
            panel.tieFound("t5", "Find the papers")
            waits = mock.calls.filter(c => c.what === "setWaits")
            compare([waits[0].uid, waits[0].other, waits[0].wait].join(" "), "t1 t5 true")
            // The field: what it finds, then « Créer la tâche « … » » last, which makes and ties.
            const field = root.find(panel, "taskWaitsField")
            field.text = "Buy stamps"
            field.textEdited()
            const last = field.matches[field.matches.length - 1]
            verify(last.create === true && last.title === "Buy stamps", JSON.stringify(field.matches))
            mock.calls = []
            field.take(last)
            let made = mock.calls.filter(c => c.what === "saveTask")
            compare(made.length, 1, JSON.stringify(mock.calls))
            compare(made[0].edit.title, "Buy stamps")
            // « Attend »: the tie is in the new task's own form, made by the same order (B1).
            compare(JSON.stringify(made[0].edit.frees), JSON.stringify(["t1"]), "it frees this one")
            compare(mock.calls.filter(c => c.what === "setWaits").length, 0, "no second call that could not find it")
            compare(root.find(panel, "taskError").text, "", "nothing refused")
            compare(field.text, "", "the field emptied")
            // « Libère », a gap chosen: it waits for this one, its gap with it.
            root.find(panel, "taskWaitWay").activated(1)
            panel.gapCount = 2
            panel.gapUnit = 3
            mock.calls = []
            field.text = "Post the parcel"
            field.textEdited()
            field.take(field.matches[field.matches.length - 1])
            made = mock.calls.filter(c => c.what === "saveTask")
            compare(JSON.stringify(made[0].edit.waits_for), JSON.stringify(["t1"]))
            compare(made[0].edit.wait_gaps.t1, 2 * 7 * 1440, "two weeks after it")
            compare(mock.calls.filter(c => c.what === "setWaits").length, 0)
            root.find(panel, "taskWaitWay").activated(0)
            // A task not made yet: what it frees held in its form, shown, taken away by ×.
            panel.detail = Object.assign({}, panel.detail, { card: null, edit: Object.assign({}, panel.detail.edit, { frees: [] }), frees: [] })
            wait(20)
            verify(panel.fresh)
            mock.calls = []
            panel.freeing = true
            panel.tieFound("t6", "Wrap the gift")
            compare(JSON.stringify(panel.detail.edit.frees), JSON.stringify(["t6"]))
            compare(panel.detail.frees.length, 1)
            compare(mock.calls.filter(c => c.what === "setWaits").length, 0, "nothing written before it is made")
            verify(!root.find(panel, "taskThenWait").visible, "no gap held for what a new task frees")
            // A gap chosen under « Attend », then the way switched: forgotten with its button (review 7 N6).
            root.find(panel, "taskWaitWay").activated(0)
            panel.gapCount = 2
            root.find(panel, "taskWaitWay").activated(1)
            compare(panel.gapCount, 0, "no gap kept unseen")
            root.find(panel, "taskFreesRemove").clicked()
            compare(JSON.stringify(panel.detail.edit.frees), "[]")
        }

        // A wait whose line sits only in lists read only (review 7 S6, `tasks::wait_fixed`): its
        // row, under « Attend » or « Libère », offers no ×; the others keep theirs.
        function test_a_wait_held_only_where_it_is_read_offers_no_remove() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            panel.detail = Object.assign({}, panel.detail, { waits_for: [["t2", "Call the office", ""]], frees: [["t3", "Send the form"]], fixed: ["t2", "t3"] })
            wait(20)
            verify(!root.find(panel, "taskWaitsRemove").visible, "no × under « Attend »")
            verify(!root.find(panel, "taskFreesRemove").visible, "no × under « Libère »")
            panel.detail = Object.assign({}, panel.detail, { fixed: [] })
            wait(20)
            verify(root.find(panel, "taskWaitsRemove").visible && root.find(panel, "taskFreesRemove").visible, "× where the line can go")
        }

        // « Puis attendre » (TODO 15at.1): one button on its line, its popup says at least,
        // at most and what happens at the end; the button says the next wait in words; a
        // fresh task holds them in its form, by the task waited for; given, they are forgotten.
        function test_then_wait_says_at_least_at_most_and_the_end() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            panel.addDetail("waits")
            wait(20)
            const button = root.find(panel, "taskThenWait")
            verify(button !== null && button.visible, "on the waits' line")
            compare(button.text, "task-waits-gap", "nothing said yet")
            button.clicked()
            // The popup is the button's own (data, not children).
            const popup = Array.from(button.data).find(o => o.objectName === "taskThenWaitPopup")
            tryVerify(() => popup.opened, 2000)
            const least = root.find(popup.contentItem, "taskWaitLeast")
            least.value = 30
            least.valueModified()
            const unit = root.find(popup.contentItem, "taskWaitLeastUnit")
            unit.currentIndex = 0
            unit.activated(0)
            const most = root.find(popup.contentItem, "taskWaitMost")
            most.value = 45
            most.valueModified()
            const mostUnit = root.find(popup.contentItem, "taskWaitMostUnit")
            mostUnit.currentIndex = 0
            mostUnit.activated(0)
            const end = root.find(popup.contentItem, "taskWaitEnd")
            end.currentIndex = 1
            end.activated(1)
            compare([panel.nextGap, panel.nextGapMonths, panel.nextMost, panel.nextEnd].join(" "), "30 0 45 ring")
            verify(button.text.indexOf("task-waits-gap · ") === 0, button.text)
            popup.close()
            // A wait held in the form of a task not read yet, by the task waited for.
            panel.detail = Object.assign({}, panel.detail, { edit: Object.assign({}, panel.detail.edit || {}), waits_for: [] })
            panel.waitFor("t2", "Take the bread out", true, panel.nextGap, panel.nextGapMonths, panel.nextMost, panel.nextEnd)
            compare([panel.detail.edit.wait_gaps.t2, panel.detail.edit.wait_at_most.t2, panel.detail.edit.wait_at_end.t2].join(" "), "30 45 ring")
            compare(panel.detail.waits_for.length, 1)
            panel.forgetNextWait()
            compare([panel.nextGap, panel.nextMost, panel.nextEnd].join(" "), "0 0 tell", "given: forgotten")
            // Whole days by default, as before.
            compare(panel.gapUnit, 2)
        }

        // Self-care or chore, short or long, the tight day (TODO 15g, docs/tasks.md):
        // the care pill sits in row 1, faint while unsaid; a task done once says it as its own
        // field, one that comes back for today's turn; with two lengths the length pill says
        // which holds today and its menu chooses; the date's editor says what a tight day does
        // to a turn, for a task that comes back only. No row is added.
        function test_chore_or_self_care_and_two_lengths() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            const pill = root.find(panel, "taskMeaning")
            verify(pill !== null && pill.visible && pill.faint, "faint while unsaid")
            compare(pill.word, "Chore or self-care")
            // Done once: its own field, saved.
            mock.calls = []
            panel.setMeaning("chore")
            const saved = mock.calls.filter(c => c.what === "saveTask")
            compare(saved.length, 1, JSON.stringify(mock.calls))
            compare(saved[0].edit.meaning, "chore")
            compare(pill.word, "task-meaning-chore")
            // Comes back, with two lengths: today's turn.
            panel.detail = Object.assign({}, panel.detail, { meaning_now: "", long_now: false, edit: Object.assign({}, panel.detail.edit, { repeat: "weekly", estimate: 20, estimate_long: 45 }) })
            wait(10)
            mock.calls = []
            panel.setMeaning("care")
            compare(JSON.stringify(mock.calls.filter(c => c.what === "setTaskTurn")), JSON.stringify([{ what: "setTaskTurn", uid: "t1", turn: "meaning", value: "care" }]))
            compare(pill.word, "task-meaning-care")
            const length = root.find(panel, "taskLength")
            compare(length.word, "task-length-short")
            const menu = panel.menu("length")
            menu.popup(length, 0, length.height)
            const long = Array.from(menu.contentData).find(o => o.objectName === "taskLengthLong")
            verify(long !== undefined, "short or long for today, in its menu")
            tryVerify(() => long.visible, 2000, "shown while the menu is open")
            menu.close()
            mock.calls = []
            panel.setLength("long")
            compare(JSON.stringify(mock.calls.map(c => [c.turn, c.value])), JSON.stringify([["length", "long"]]))
            compare(length.word, "task-length-long")
            // The tight day, in the date's editor, for a task that comes back.
            const editor = panel.menu("when")
            editor.ask(root.find(panel, "taskWhen"))
            wait(20)
            const tight = root.find(editor.contentItem, "taskTight")
            verify(tight !== null && tight.visible, "with the repeat")
            compare(tight.currentIndex, 0, "unsaid: it waits")
            mock.calls = []
            tight.currentIndex = 1
            tight.activated(1)
            const said = mock.calls.filter(c => c.what === "saveTask")
            compare(said.length, 1, JSON.stringify(mock.calls))
            compare(said[0].edit.tight, "skips")
            // Chores-routines R3: the third choice, its turn adds up to the next time.
            compare(tight.count, 3)
            mock.calls = []
            tight.currentIndex = 2
            tight.activated(2)
            compare(mock.calls.filter(c => c.what === "saveTask")[0].edit.tight, "adds")
            editor.close()
            // Done once: no tight day.
            panel.detail = Object.assign({}, panel.detail, { edit: Object.assign({}, panel.detail.edit, { repeat: "" }) })
            wait(10)
            verify(!tight.visible)
        }

        // How it comes back (TODO 15y): a number and a unit in the date's editor, in place of
        // its list of four; how the next turn is counted beside it, for a task that comes back;
        // 0, it does not come back. The date's pill says it in words.
        function test_the_repeat_is_a_number_a_unit_and_a_rhythm() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            const editor = panel.menu("when")
            editor.ask(root.find(panel, "taskWhen"))
            wait(20)
            const every = root.find(editor.contentItem, "taskRepeatEvery")
            const unit = root.find(editor.contentItem, "taskRepeatUnit")
            const rhythm = root.find(editor.contentItem, "taskRhythm")
            verify(every !== null && unit !== null && rhythm !== null)
            compare(every.value, 0, "does not come back")
            verify(!rhythm.visible, "no rhythm for a task done once")
            mock.calls = []
            every.value = 14
            every.valueModified()
            const saved = () => mock.calls.filter(c => c.what === "saveTask").map(c => c.edit)
            compare(saved().map(e => e.repeat + " " + e.every).pop(), "daily 14", JSON.stringify(mock.calls))
            tryVerify(() => rhythm.visible, 2000, "comes back: its rhythm offered")
            mock.calls = []
            rhythm.currentIndex = 1
            rhythm.activated(1)
            compare(saved().pop().rhythm, "since-done")
            compare(root.find(panel, "taskWhen").word, "repeat-since-done", "said in words on its pill")
            // A delay that follows the season (the amendment of 23 December 2026): ticked, its winter value.
            const season = root.find(editor.contentItem, "taskSeason")
            tryVerify(() => season.visible, 2000, "by a delay: the season offered")
            mock.calls = []
            root.find(season, "taskSeasonOn").clicked()
            compare(saved().pop().every_winter, 28, "twice the summer one to begin with")
            tryVerify(() => root.find(season, "taskSeasonWinter").visible)
            // Which number is winter's, said in the box (review 22 R22-19).
            compare(root.find(season, "taskSeasonWinter").displayText, "task-rhythm-winter-days:" + root.find(season, "taskSeasonWinter").value)
            mock.calls = []
            unit.currentIndex = 1
            unit.activated(1)
            compare(saved().pop().repeat, "weekly")
            mock.calls = []
            every.value = 0
            every.valueModified()
            compare(saved().pop().repeat, "", "0: it no longer comes back")
            // A task that no longer comes back: no « quand je veux » in its window (chores-routines R6).
            tryVerify(() => unit.model.length === 4, 1000, "four units on a plain task")
            // « quand je veux »: a template (TODO 15z), its number hidden, its pill saying so.
            mock.calls = []
            unit.currentIndex = 4
            unit.activated(4)
            compare(saved().pop().rhythm, "when-wanted")
            verify(!every.visible, "no number for a template")
            compare(root.find(panel, "taskWhen").word, "repeat-when-wanted")
            editor.close()
            // The one-line entry's chip says it the same way (`capture::Comes`).
            compare(panel.chipWords({ kind: "repeat", text: "tous les 3 jours", value: "daily 3 since-done" }), "repeat-since-done")
            verify(panel.chipWords({ kind: "repeat", text: "chaque mardi", value: "weekly 1 fixed 2026-10-06" }).indexOf("repeat-every-weekly · ") === 0)
        }

        // Not negotiable (docs/tasks.md, "Not negotiable"): said in the editor of its date (the
        // light cards), never a switch on every card; off unless said; toggled, saved; its line
        // says what it holds, or, set on a task without a date asked, that it needs one; a list
        // that keeps no such mark (Google Tasks) greys it. Set, « Not today » leaves Put off….
        function test_not_negotiable_on_a_task() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            verify(root.find(panel, "taskNonNegotiable") === null, "not on the card")
            const editor = panel.menu("when")
            editor.ask(root.find(panel, "taskWhen"))
            wait(20)
            const firm = root.find(editor.contentItem, "taskNonNegotiable")
            verify(firm !== null && firm.visible && firm.enabled && !firm.checked, "off unless said")
            const help = root.find(editor.contentItem, "taskNonNegotiableHelp")
            verify(help !== null && help.visible)
            compare(help.text, "task-non-negotiable-help")
            mock.calls = []
            firm.toggle()
            firm.toggled()
            const saved = mock.calls.filter(c => c.what === "saveTask")
            compare(saved.length, 1, JSON.stringify(mock.calls))
            compare(saved[0].uid + " " + saved[0].edit.non_negotiable, "t1 true")
            // Set, the task without a date asked: its line says it needs one.
            panel.detail = Object.assign({}, panel.detail, { edit: Object.assign({}, panel.detail.edit, { non_negotiable: true, due: "" }) })
            wait(10)
            verify(firm.checked)
            compare(help.text, "task-non-negotiable-no-date")
            const menu = panel.menu("putOff")
            verify(!root.find(menu.contentItem, "taskNotToday").visible, "no « Not today » for a task that is not negotiable")
            // With a date asked: what it holds.
            panel.detail = Object.assign({}, panel.detail, { edit: Object.assign({}, panel.detail.edit, { due: "2096-11-10T08:10" }) })
            wait(10)
            compare(help.text, "task-non-negotiable-help")
            // A list on Google Tasks: greyed, as its other fields.
            panel.detail = Object.assign({}, panel.detail, { limited: ["non_negotiable"] })
            wait(10)
            verify(!firm.enabled)
            editor.close()
        }

        // A task's supplies (docs/supplies.md): shown on its card when it plans some, a line
        // changed or added saved at once; a task with none of them shows no section until
        // « + Detail » ▸ Supplies it uses.
        function test_a_task_s_supplies_in_its_form() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t11" })
            wait(50)
            const panel = host.taskPanel
            verify(panel !== null && panel.uid === "t11")
            const section = root.find(panel, "taskSupplies")
            verify(section !== null && section.visible, "it plans some: shown")
            verify(!root.find(panel, "taskSuppliesUsed").visible, "open: nothing used yet")
            mock.calls = []
            const quantity = root.find(section, "supplyQuantity:1")
            quantity.text = "2"
            quantity.editingFinished()
            // The rows made again from the saved fields: the old ones gone first.
            wait(20)
            let saved = mock.calls.filter(c => c.what === "saveTask")
            compare(saved.length, 1, JSON.stringify(mock.calls))
            compare(JSON.stringify(saved[0].edit.supplies), JSON.stringify([{ id: "stamps", quantity: 1 }, { id: "envelopes", quantity: 2 }]))
            // Pressed as by hand (it lies below the card's fold, where a click at its place lands elsewhere).
            root.find(root.find(panel, "taskSupplies"), "supplyRemove:0").clicked()
            saved = mock.calls.filter(c => c.what === "saveTask")
            compare(JSON.stringify(saved[saved.length - 1].edit.supplies), JSON.stringify([{ id: "envelopes", quantity: 2 }]))
            // A task read with no supplies at all (nothing kept): no section, none offered.
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            verify(!root.find(host.taskPanel, "taskSupplies").visible)
            verify(!host.taskPanel.offers("supplies"), "nothing kept: not offered")
        }

        // Shared supplies B4: « Ce qu'il faut » on a task's card: a task that gathers shows its
        // working list, a box a line, what is missing at its right and what each person has under
        // it; a tick says « I got the rest »; its own needs typed below. At 412 points, nothing
        // wider than the card.
        function test_a_task_that_gathers_shows_its_working_list() {
            const host = makeHost()
            host.width = 412
            host.show({ kind: "step", owner: "t40" })
            wait(50)
            const panel = host.taskPanel
            const section = root.find(panel, "taskNeeds")
            verify(section !== null && section.visible, "it gathers: shown")
            const count = root.find(panel, "taskNeedsCount")
            compare(count.text, mock.textArgs("needs-to-buy", JSON.stringify({ n: 1 })))
            const butter = root.find(panel, "taskNeedTick:0")
            verify(!butter.checked && root.find(panel, "taskNeedTick:1").checked)
            verify(butter.mapToItem(panel, butter.width, 0).x <= panel.width + 0.5, "inside the card at 412 points: " + butter.mapToItem(panel, butter.width, 0).x + " of " + panel.width)
            mock.calls = []
            butter.toggle()
            butter.toggled()
            compare(mock.calls.filter(c => c.what === "tickNeed"), [{ what: "tickNeed", uid: "t40", name: "Beurre doux\tg", on: true }])
            compare(root.find(panel, "needLine:0").text, "Sacs-poubelle")
            mock.calls = []
            const add = root.find(section, "needAdd")
            add.text = "2 l eau"
            add.accepted()
            wait(20)
            const saved = mock.calls.filter(c => c.what === "saveTask")
            compare(saved.length, 1, JSON.stringify(mock.calls))
            compare(JSON.stringify(saved[0].edit.supplies_needed), JSON.stringify(["Sacs-poubelle", "2 l eau"]))
            // A task that needs nothing and gathers nothing: no section, « Ce qu'il faut » in « + ».
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            verify(!root.find(host.taskPanel, "taskNeeds").visible)
            verify(host.taskPanel.offers("needs"))
            host.width = 520
        }

        // « À payer » (docs/tasks.md): shown on a task that asks some, else offered in « + »; a sum
        // typed in one go, its means at its right; words with no sum stay in their field and
        // nothing is saved. At 412 points, nothing wider than the card.
        function test_what_there_is_to_pay_on_a_task() {
            const host = makeHost()
            host.width = 412
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            verify(!root.find(panel, "taskPays").visible)
            verify(panel.offers("pay"))
            panel.addDetail("pay")
            wait(20)
            const section = root.find(panel, "taskPays")
            verify(section.visible)
            const add = root.find(section, "payAdd")
            const saves = () => mock.calls.filter(c => c.what === "saveTask")
            mock.calls = []
            add.text = "the bus"
            add.accepted()
            compare(saves().length, 0)
            compare(add.text, "the bus", "kept in its field")
            verify(root.find(section, "payUnread").visible)
            add.text = "2,10 bus"
            add.accepted()
            wait(20)
            compare(add.text, "")
            verify(!root.find(section, "payUnread").visible)
            compare(saves().length, 1)
            const bus = { amount: 2.1, about: false, means: "", words: "bus", currency: "EUR" }
            compare(JSON.stringify(saves()[0].edit.to_pay), JSON.stringify([bus]))
            const means = root.find(section, "payMeans:0")
            verify(means.mapToItem(panel, means.width, 0).x <= panel.width + 0.5, "inside the card at 412 points")
            means.activated(1)
            wait(20)
            compare(saves()[1].edit.to_pay[0].means, "cash")
            // Its words changed: still in cash; left as it is: nothing saved.
            const line = root.find(section, "payLine:0")
            line.editingFinished()
            compare(saves().length, 2, "nothing changed")
            line.text = "3 bus"
            line.editingFinished()
            wait(20)
            compare(JSON.stringify(saves()[2].edit.to_pay), JSON.stringify([Object.assign({}, bus, { amount: 3, means: "cash" })]))
            const again = root.find(section, "payLine:0")
            again.text = ""
            again.editingFinished()
            wait(20)
            compare(saves()[3].edit.to_pay.length, 0, "emptied, it goes")
            host.width = 520
        }

        // A task done keeps its section "Supplies used": a line put right days later.
        function test_a_task_done_keeps_what_it_used() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t12" })
            wait(50)
            const panel = host.taskPanel
            const section = root.find(panel, "taskSuppliesUsed")
            verify(section !== null && section.visible)
            mock.calls = []
            const quantity = root.find(section, "supplyQuantity:0")
            quantity.text = "2"
            quantity.editingFinished()
            const said = mock.calls.filter(c => c.what === "setSuppliesUsed")
            compare(said.length, 1, JSON.stringify(mock.calls))
            compare(said[0].uid, "t12")
            compare(JSON.stringify(said[0].uses), JSON.stringify([{ id: "stamps", quantity: 2 }, { id: "envelopes", quantity: 1 }]))
        }

        // A call tied to an office with hours, unticked: its panel says it does not follow
        // them, and "Follow them" ticks it, as a press (review of 20 November 2026, 3).
        function test_follow_them() {
            mock.followed = false
            const host = makeHost()
            host.show({ kind: "step", owner: "t10" })
            wait(50)
            const panel = host.taskPanel
            verify(panel !== null && panel.uid === "t10")
            const said = root.find(panel, "taskOfficeNotFollowed")
            const follow = root.find(panel, "taskOfficeFollow")
            verify(said !== null && said.visible && follow !== null && follow.visible)
            mock.calls = []
            mock.followed = true
            mouseClick(follow)
            wait(20)
            const saved = mock.calls.filter(c => c.what === "saveTask")
            compare(saved.length, 1, JSON.stringify(mock.calls))
            compare(saved[0].edit.office_hours, true)
            verify(!root.find(panel, "taskOfficeNotFollowed").visible && !root.find(panel, "taskOfficeFollow").visible, "read again: it follows them")
            mock.followed = false
        }

        // The task's card: its title written in place (a tap) is saved before the card goes to
        // another task (review of 590eb18, later 9); a new task's line makes the task when it is
        // given, and goes on as its card.
        function test_the_task_s_card() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            verify(panel !== null, "TaskPanel loaded")
            compare(panel.uid, "t1")
            const title = root.find(panel, "taskTitle")
            verify(!title.visible, "read: the title, not a field")
            panel.editTitle()
            wait(20)
            verify(title.visible)
            title.forceActiveFocus()
            title.text = "Write the long letter"
            host.show({ kind: "step", owner: "t2" })
            wait(20)
            const saved = mock.calls.filter(c => c.what === "saveTask")
            compare(saved.length, 1, JSON.stringify(mock.calls))
            compare(saved[0].uid + " " + saved[0].edit.title, "t1 Write the long letter")
            compare(panel.uid, "t2")
            verify(!panel.titleEditing, "another task: read")
            // A new task, from the host: made as its line is given.
            mock.calls = []
            compare(host.startNewTask(null), "")
            verify(host.ref.making)
            wait(20)
            title.text = "Book the room"
            title.accepted()
            compare(mock.calls.filter(c => c.what === "saveTask" && c.uid === "").length, 1, JSON.stringify(mock.calls))
            compare(host.ref.owner, "t9")
            verify(!host.ref.making)
        }

        // Start on a task's card (15 December 2026: on a phone, Start showed nothing, no
        // timer and no error): the card asks Sioul to start at once, with the length
        // chosen, and says on itself what went wrong; started, it says nothing (the
        // focus panel shows the time running).
        function test_start_on_a_task_s_card_answers_there() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            mock.calls = []
            mock.focusAnswer = "The timer did not start: the disk is full."
            panel.focusRequested("t1", 25)
            const started = mock.calls.filter(c => c.what === "focusStart")
            compare(started.length, 1, JSON.stringify(mock.calls))
            compare(started[0].uid + " " + started[0].minutes, "t1 25")
            const said = root.find(panel, "taskError")
            verify(said !== null && said.visible, "why it did not start, on the card")
            compare(said.text, "The timer did not start: the disk is full.")
            mock.focusAnswer = ""
            panel.focusRequested("t1", 2)
            compare(mock.calls.filter(c => c.what === "focusStart").length, 2)
            compare(said.text, "")
            verify(!said.visible, "started: nothing to say on the card")
            // A line still to read (a change not saved) stays when Start succeeds.
            said.text = "The change could not be saved."
            panel.focusRequested("t1", 15)
            compare(said.text, "The change could not be saved.")
            mock.focusAnswer = ""
            said.text = ""
        }

        // Start shows the task's timer (15 December 2026: on a phone the timer ran in its
        // notification, and nothing in the app said so; Start was pressed again and again).
        // Started, the button says « En cours · 12 min »; pressed again, it stops the timer as
        // the notification's Stop does (`focusStop`), and says Start again. Its width stays.
        function test_start_shows_the_running_timer_and_stops_it() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            const start = root.find(panel, "taskStart")
            verify(start !== null && start.visible)
            compare(start.text, "task-start")
            compare(start.Accessible.name, "task-start")
            const width = start.width
            mock.calls = []
            panel.focusRequested("t1", 25)
            compare(mock.calls.filter(c => c.what === "focusStart").length, 1)
            compare(start.text, "Running · 12 min")
            compare(start.icon.name, "media-playback-stop")
            compare(start.Accessible.name, "task-timer-running-stop:12 min")
            compare(start.width, width, "the button keeps its width")
            // Pressed again: the timer stops, no menu, and Start comes back.
            const begun = panel.timer.start
            start.clicked()
            const stopped = mock.calls.filter(c => c.what === "focusStop")
            compare(stopped.length, 1, JSON.stringify(mock.calls))
            compare(stopped[0].done, false, "stopped, not marked done")
            compare(start.text, "task-start")
            compare(start.icon.name, "chronometer-start")
            compare(start.width, width)
            // 16z: once stopped, one optional line on what was done in that round; Enter writes it
            // on the round, then it goes; nothing typed, nothing written.
            const did = root.find(panel, "taskRoundDid")
            verify(did !== null && did.visible, "what was done, offered after the Stop")
            compare(did.placeholderText, "task-round-did")
            did.text = "the first page"
            did.accepted()
            // On the round that Stop ended, by its start (review 6, R6-5).
            compare(JSON.stringify(mock.calls.filter(c => c.what === "sayRound")), JSON.stringify([{ what: "sayRound", uid: "t1", start: begun, did: "the first page" }]))
            verify(!did.visible, "said: the line goes")
            panel.focusRequested("t1", 25)
            start.clicked()
            verify(did.visible)
            // The Stop undone (its timer runs again): the line is withdrawn, never written on another round.
            did.text = "late words"
            panel.focusRequested("t1", 25)
            verify(!did.visible, "withdrawn while the timer runs")
            compare(did.text, "")
            start.clicked()
            verify(did.visible)
            did.accepted()
            compare(mock.calls.filter(c => c.what === "sayRound").length, 1, "nothing typed: nothing written")
            verify(!did.visible)
        }

        // Trips: a shop's task says another shop where it may be done, taken off by a press, and how
        // one goes there; at home, no other place is offered.
        function test_another_place_and_the_way() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t15" })
            wait(50)
            const panel = host.taskPanel
            verify(root.find(panel, "taskAnotherPlace").visible)
            const last = () => {
                const saved = mock.calls.filter(c => c.what === "saveTask")
                return saved.length > 0 ? saved[saved.length - 1].edit : null
            }
            mock.calls = []
            const way = root.find(panel, "taskWay")
            compare(way.currentIndex, 0, "as usual while unsaid")
            way.activated(3)
            wait(20)
            compare(last().way, "car")
            panel.change("other_places", [{ contact: "sioul:contact/other", address: "", words: "Other Shop" }])
            wait(20)
            compare(last().other_places.length, 1)
            const other = root.find(panel, "taskOtherPlace")
            verify(other !== null && other.visible)
            other.clicked()
            wait(20)
            compare(last().other_places.length, 0)
            host.show({ kind: "step", owner: "t14" })
            wait(50)
            verify(!root.find(host.taskPanel, "taskAnotherPlace").visible)
        }

        // Places §3 and conditions §3: a task with a place shows its pill (its short name) and «
        // Où et quand » with its ticks, « sec encore » only while dry is ticked, the plan's line
        // once; « Facturation » apart, shown only when said; a task with no place shows neither.
        // The editor's « @ » lists a card's two addresses; a pick writes the pointer and its words.
        function test_where_and_when() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t14" })
            wait(50)
            const panel = host.taskPanel
            const pill = root.find(panel, "taskPlace")
            verify(pill !== null && pill.visible)
            compare(pill.word, "Home")
            verify(root.find(panel, "taskDaylight").checked && root.find(panel, "taskDry").checked)
            const after = root.find(panel, "taskDryAfter")
            verify(after !== null && after.visible)
            compare(after.value, 2)
            compare(after.displayText, "task-dry-after-hours:2", "its unit from the words (review 20, R20-9.6)")
            compare(root.find(panel, "taskPlaceSaid").text, "No dry or daylight slot before its date: laid on 24 December, at the least bad time.")
            verify(!root.find(panel, "taskBillingDetail").active, "« Facturation » only when said")
            mock.calls = []
            mouseClick(root.find(panel, "taskDry"))
            wait(20)
            const saved = mock.calls.filter(c => c.what === "saveTask")
            verify(saved.length > 0 && saved[saved.length - 1].edit.dry === false, JSON.stringify(mock.calls))
            // The shared editor: « @ » and a card's two addresses, one picked.
            mouseClick(pill)
            wait(20)
            const field = root.within(panel, "eventPlaceEditor", "eventPlace")
            verify(field !== null && field.visible)
            field.text = "@Exa"
            field.textEdited()
            wait(400)
            const editor = root.all(panel, c => c.objectName === "eventPlaceEditor")[0]
            const choices = root.all(editor.contentItem, c => c.objectName === "eventPlaceSuggestion" && c.visible)
            compare(choices.length, 3, "the card's two addresses, then the search")
            verify(choices[2].modelData.search === true)
            mock.calls = []
            mouseClick(choices[1])
            wait(20)
            const picked = mock.calls.filter(c => c.what === "saveTask")
            compare(picked.length, 1, "the place and its words in one save (review 20, R20-1)")
            const last = picked[picked.length - 1].edit
            compare(last.place.contact, "sioul:contact/b1")
            compare(last.place.address, "stall")
            compare(last.location, "Market square")
            // A task with no place: no pill, no « Où et quand ».
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            verify(!root.find(host.taskPanel, "taskPlace").visible)
            verify(!root.find(host.taskPanel, "taskOfficeDetail").active)
        }

        // A shop's name typed in a place's field, without « @ »: the cards holding a place whose
        // name it starts come first, then the addresses, each once; the last row looks for what
        // is typed among shops, nothing sent while typing, one search on its press with the
        // home's town; the place picked there becomes the task's place as its card.
        function test_a_known_shop_comes_first_and_the_last_row_searches_once() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t14" })
            wait(50)
            const panel = host.taskPanel
            mouseClick(root.find(panel, "taskPlace"))
            wait(20)
            const field = root.within(panel, "eventPlaceEditor", "eventPlace")
            verify(field !== null && field.visible)
            mock.calls = []
            field.text = "Example"
            field.textEdited()
            tryVerify(() => mock.calls.some(c => c.what === "suggestAddresses" && c.typed === "Example"), 2000)
            const editor = root.all(panel, c => c.objectName === "eventPlaceEditor")[0]
            const rows = () => root.all(editor.contentItem, c => c.objectName === "eventPlaceSuggestion" && c.visible)
            tryVerify(() => rows().length === 5, 2000)
            compare(rows().map(r => r.modelData.label), ["Example bakery · shop · 3 High Street", "Example bakery · stall · Market square", "Rue Blanche", "3 Rue des Exemples 99999 Exempleville", "place-search-typed:Example"], "the cards first, then the addresses each once, the search last")
            compare(rows()[0].icon.name, "contact-new")
            const last = rows()[4]
            verify(last.modelData.search === true)
            compare(last.icon.name, "edit-find")
            compare(mock.calls.filter(c => c.what === "searchPlaces").length, 0, "nothing sent while typing")
            mouseClick(last)
            const dialog = root.all(editor.contentItem, c => c.objectName === "placeSearch")[0]
            verify(dialog !== undefined && dialog.visible, "the search opened")
            tryVerify(() => mock.calls.some(c => c.what === "searchPlaces"), 2000)
            wait(50)
            const asked = mock.calls.filter(c => c.what === "searchPlaces")
            compare(asked.length, 1, "one search, on the press")
            compare(asked[0].asked.what, "Example")
            compare(asked[0].asked.where, "Exampletown")
            compare(mock.calls.filter(c => c.what === "saveTask").length, 0, "what was typed is no place")
            const shop = { name: "Example bakery", address: "5 Station Road\n99999 Exampletown", hours: "", now: "", known: "", reference: "N7", lat: 45.6, lon: 4.6 }
            mock.placeSearchSaid(JSON.stringify({ kind: "found", press: dialog.press, found: [shop], failed: [] }))
            compare(dialog.step, "answered")
            dialog.take(shop)
            compare(mock.calls.filter(c => c.what === "makePlaceCard").length, 1)
            mock.placeSearchSaid(JSON.stringify({ kind: "made", press: dialog.press, place: { contact: "sioul:contact/new-shop", address: "" }, words: "Example bakery, 5 Station Road, 99999 Exampletown", uid: "new-shop", key: "/book/new-shop.vcf" }))
            wait(20)
            verify(!dialog.visible)
            const saved = mock.calls.filter(c => c.what === "saveTask")
            compare(saved.length, 1, "the place and its words in one save")
            compare(saved[0].edit.place.contact, "sioul:contact/new-shop")
            compare(saved[0].edit.location, "Example bakery, 5 Station Road, 99999 Exampletown")
        }

        // A task with a place shows its address and « Itinéraire » under its pills, through
        // the shared Directions.qml: its card's point when it has one; on a computer the page
        // (never a geo: link), the address encoded once; a task with no place shows neither.
        function test_a_task_s_place_gives_its_way_there() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t15" })
            wait(50)
            const panel = host.taskPanel
            verify(root.find(panel, "taskPlaceLine").visible)
            compare(root.find(panel, "taskPlaceAddress").text, "3 Market Lane, 99999 Exampletown")
            const went = []
            panel.way.opener = url => { went.push(url); return true }
            root.find(panel, "taskDirections").clicked()
            compare(went, [panel.way.uris({ lat: 45.5, lon: 4.5 }, "3 Market Lane, 99999 Exampletown", Qt.platform.os === "android" ? "android" : Qt.platform.os)[Qt.platform.os === "android" ? "geo" : "page"]], "its card's point")
            compare(panel.way.uris({ lat: 45.5, lon: 4.5 }, "x", "linux").page, "https://www.openstreetmap.org/directions?route=%3B45.5%2C4.5")
            compare(panel.way.uris(null, "3 Market Lane, Exampletown", "windows").page, "https://www.openstreetmap.org/directions?to=3%20Market%20Lane%2C%20Exampletown", "the address encoded once")
            compare(panel.way.open({ lat: 45.5, lon: 4.5 }, "3 Market Lane", "linux"), "https://www.openstreetmap.org/directions?route=%3B45.5%2C4.5", "a computer opens the page, never a geo: link")
            compare(panel.way.open({ lat: 45.5, lon: 4.5 }, "3 Market Lane", "android"), "geo:45.5,4.5?q=3%20Market%20Lane", "a phone's app for geo: links")
            panel.way.opener = url => { went.push(url); return false }
            compare(panel.way.open(null, "3 Market Lane", "android"), "https://www.openstreetmap.org/directions?to=3%20Market%20Lane", "no app took it: the page")
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            verify(!root.find(host.taskPanel, "taskPlaceLine").visible, "no place, no line")
        }

        // 16z: what was done in each round shows beside the round, under its own heading; a task
        // whose rounds say nothing shows no such section.
        function test_the_rounds_say_what_was_done() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t13" })
            wait(50)
            const panel = host.taskPanel
            const section = root.find(panel, "taskRounds")
            verify(section !== null && section.visible)
            const lines = root.all(panel, c => c.objectName === "taskRound").filter((l, i, a) => a.indexOf(l) === i)
            compare(lines.map(l => l.text), ["Tuesday: 25 minutes · the second part", "Monday: 40 minutes · the plan"])
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            verify(!root.find(host.taskPanel, "taskRounds").visible, "no round says anything: no section")
        }

        // On a phone, in French, the bar keeps its three buttons with their words: Start says
        // the time alone while it runs when « En pause · 12 min » would not fit, and keeps its width.
        function test_start_s_timer_fits_a_phone() {
            mock.french = true
            const host = phoneHost()
            try {
                host.show({ kind: "step", owner: "t1" })
                wait(50)
                const panel = host.taskPanel
                const bar = root.find(panel, "taskTopBar")
                const start = root.find(bar, "taskStart")
                const width = start.width
                const now = Math.floor(Date.now() / 1000)
                mock.focusSession = JSON.stringify({ task: "t1", title: "", start: now - 40 * 60, planned: 0, paused_at: now - 10 * 60, paused: 5 * 60, stopped: false })
                verify(start.text === "En pause · 25 min" || start.text === "‖ 25 min", start.text)
                compare(start.width, width, "the button keeps its width")
                for (const name of ["taskStart", "taskDone", "taskPutOff"]) {
                    const button = root.find(bar, name)
                    verify(button.mapToItem(host, button.width, 0).x <= host.width + 0.5, name + " within the phone's width")
                }
            } finally {
                mock.focusSession = ""
                mock.french = false
                leavePhone()
            }
        }

        // A change made elsewhere (the notification's Pause, another device) shows on the card
        // without a press: Sioul says it through `focusSession`. Another task's timer leaves
        // Start as it is, and a press then opens the menu to start this one.
        function test_start_follows_the_timer_changed_elsewhere() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            const start = root.find(panel, "taskStart")
            const now = Math.floor(Date.now() / 1000)
            mock.focusSession = JSON.stringify({ task: "t1", title: "", start: now - 40 * 60, planned: 0, paused_at: now - 10 * 60, paused: 5 * 60, stopped: false })
            compare(start.text, "Paused · 25 min")
            compare(start.Accessible.name, "task-timer-paused-stop:25 min")
            mock.focusSession = JSON.stringify({ task: "t1", title: "", start: now - 3 * 60, planned: 0, paused_at: null, paused: 0, stopped: false })
            compare(start.text, "Running · 3 min")
            mock.focusSession = ""
            compare(start.text, "task-start")
            // Another task's timer: Start, and a press opens the menu (no Stop).
            mock.focusSession = JSON.stringify({ task: "t2", title: "", start: now - 60, planned: 0, paused_at: null, paused: 0, stopped: false })
            compare(start.text, "task-start")
            mock.calls = []
            start.clicked()
            compare(mock.calls.filter(c => c.what === "focusStop").length, 0)
            const menu = panel.menu("start")
            verify(menu !== null && (menu.opened || menu.visible), "the menu to start this one")
            menu.close()
        }

        // While the task goes on in the background its Start says until when, and a press takes it
        // back in hand; without a time, or once it asked, « Go back to it »; another task's, Start.
        function test_start_says_what_waits_in_the_background() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const start = root.find(host.taskPanel, "taskStart")
            const back = Math.floor(new Date(2026, 9, 8, 14, 10).getTime() / 1000)
            const held = (task, at, asks) => JSON.stringify({ task: "", title: "", start: 0, planned: 0, paused_at: null, paused: 0, stopped: "", background: [{ task: task, title: "", line: "", asks: asks, back_at: at }] })
            mock.focusSession = held("t1", back, false)
            compare(start.text, "task-timer-waiting:14:10")
            compare(start.Accessible.name, "task-timer-waiting-back:14:10")
            mock.calls = []
            start.clicked()
            compare(mock.calls.filter(c => c.what === "focusBack").map(c => c.uid), ["t1"])
            mock.focusSession = held("t1", 0, false)
            compare(start.text, "background-back")
            mock.focusSession = held("t1", back, true)
            compare(start.text, "background-back")
            mock.focusSession = held("t2", back, false)
            compare(start.text, "task-start")
            mock.focusSession = ""
        }

        // Another program's alarm on a task: a grey chip beside its own reminders, a small bell on
        // its date's pill; ✕ takes it off the card at once and out of the file with the save.
        function test_another_program_s_alarm_is_a_grey_chip() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            const when = root.find(panel, "taskWhen")
            compare(when.endIcon, "", "nothing more than the usual: no bell")
            panel.detail = Object.assign({}, panel.detail, { edit: Object.assign({}, panel.detail.edit, { due: "2026-10-14" }), alarms: [{ label: "Wed 14 Oct 08:00", at: 1791964800 }] })
            compare(when.endIcon, "notification-active")
            mock.calls = []
            panel.takeAlarmOff(1791964800)
            compare(panel.detail.alarms.length, 0)
            compare(panel.detail.edit.alarms_off, [1791964800], "said to the save")
            compare(when.endIcon, "")
        }

        // Time spent without the timer (TODO 16l): Start's menu ends with « Noter du temps… »
        // under a line; it opens time spent's side card over the task's (side cards, step 5),
        // on this task, the half hour just gone; no timer starts.
        function test_time_noted_without_the_timer_from_start_s_menu() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            const menu = panel.menu("start")
            menu.popup(root.find(panel, "taskStart"), 0, 0)
            wait(20)
            const items = root.all(menu.contentItem, i => i.objectName === "taskNoteTime")
            compare(items.length, 1, "offered once")
            compare(items[0].text, "task-note-time")
            mock.calls = []
            shell.opened = []
            items[0].triggered()
            menu.close()
            const opened = shell.opened.filter(o => o.kind === "card")
            compare(opened.length, 1, JSON.stringify(shell.opened))
            compare([opened[0].ref.kind, opened[0].ref.making, opened[0].ref.fill.task, opened[0].ref.fill.minutes], ["time", true, "t1", 30], "on this task, the half hour just gone")
            verify(opened[0].fromCard, "over the task's card: Back comes to it")
            compare(mock.calls.filter(c => c.what === "focusStart").length, 0, "no timer started")
        }

        // A task made from a mail (Add ▸ A task, 12 December 2026): its card asks its ties as
        // the task gets its UID, before the task is written, and finds none. The reading that
        // holds it comes without a word from the Tasks page's list (a kept filter hid every
        // task, so that list did not change: no tasksChanged); Sioul says the ties were read
        // then (`tiesRead`), and the card shows the mail it was made from.
        function test_a_task_made_from_a_mail_shows_the_mail_in_its_card() {
            const host = makeHost()
            compare(host.startNewTask({ uri: mock.offer, kind: "mail", key: "/mail/offer.eml", title: "Two small changes", start: 0 }), "")
            wait(20)
            const panel = host.taskPanel
            const title = root.find(panel, "taskTitle")
            title.text = "Answer the offer"
            title.accepted()
            compare(host.ref.owner, "t9")
            // Each once: the card's ties are the frame's, made by a Loader, which lists what it made
            // among its children too.
            const rows = () => root.all(panel, c => c.objectName === "relatedRow" && c.visible && c.modelData.uri === mock.offer).filter((r, i, all) => all.indexOf(r) === i)
            wait(20)
            compare(rows().length, 0, "asked before the task is read: nothing yet")
            // Read, and said by the ties alone.
            mock.madeRead = true
            mock.tiesRead()
            tryVerify(() => rows().length === 1, 2000, "the mail it was made from")
            compare(rows()[0].modelData.how, "Made from")
            verify(rows()[0].enabled, "it opens")
        }

        // The same for every kind Add… makes from a mail (`sioul_core::adding`): the list of
        // ties on each card (RelatedList.qml: a task's, an event's, a contact's, a note's, a
        // message's, a call's; the chain of ties for the others) asks again when Sioul says
        // the ties were read, and shows the mail.
        function test_every_kind_made_from_a_mail_shows_the_mail_in_its_card() {
            const lists = mock.madeFromMail.map(uri => createTemporaryObject(relatedComponent, root, { uri: uri }))
            for (const list of lists)
                compare(list.items.length, 0, list.uri + ": nothing before it is read")
            mock.madeRead = true
            mock.tiesRead()
            for (const list of lists) {
                tryVerify(() => list.items.some(r => r.uri === mock.offer), 2000, list.uri + " shows the mail")
                verify(list.visible, list.uri)
            }
        }

        // A new task (the light cards, 15 December 2026): one line, then its pills, its list and
        // what it is for first, preset; another list presets it again until it is set by hand;
        // the pills work before anything is saved; the menu of what it is for says why it is
        // preset. A blank profile (no list, no hours): nothing preset, the line works.
        function test_a_new_task_s_list_and_domain_come_first() {
            const host = makeHost()
            mock.calls = []
            compare(host.startNewTask(null), "")
            wait(20)
            const panel = host.taskPanel
            const title = root.find(panel, "taskTitle")
            const list = root.find(panel, "taskList")
            const area = root.find(panel, "taskArea")
            verify(title.visible && list.visible && area.visible)
            verify(title.mapToItem(panel, 0, 0).y < list.mapToItem(panel, 0, 0).y, "the line first, its pills under it")
            compare(list.word, "Work tasks")
            compare(panel.areaOn(), ["work"], "work, preset")
            verify(!area.faint, "preset: said plainly, not faint")
            const areaMenu = panel.menu("area")
            areaMenu.open()
            tryVerify(() => areaMenu.visible)
            const said = root.all(areaMenu.contentItem, c => c.text === "task-new-area-said" && c.visible && c.triggered !== undefined).filter((c, i, every) => every.indexOf(c) === i)
            areaMenu.close()
            compare(said.length, 1, "its menu says why")
            // Another list: preset again from it.
            panel.chooseList("dav/home")
            wait(20)
            compare(panel.detail.edit.area, "admin+leisure")
            // Set by hand, before anything is saved: kept when the list changes.
            panel.setArea("leisure", false)
            compare(panel.detail.edit.area, "admin")
            verify(panel.areaByHand, "set by hand: no longer preset")
            panel.chooseList("dav/work")
            wait(20)
            compare(panel.detail.edit.area, "admin", "a list chosen after keeps what was set by hand")
            compare(mock.calls.filter(c => c.what === "saveTask").length, 0, "nothing written before the line")
            // Made with them.
            title.text = "Book the room"
            title.accepted()
            const made = mock.calls.filter(c => c.what === "saveTask" && c.uid === "")
            compare(made.length, 1)
            compare(made[0].edit.area, "admin")
            // A blank profile: no list yet, no hours set.
            mock.blankProfile = true
            compare(host.startNewTask(null), "")
            wait(20)
            compare(panel.areaOn(), [], "nothing preset")
            verify(!root.find(panel, "taskList").visible, "no list to choose: no pill")
            panel.setArea("work", true)
            compare(panel.detail.edit.area, "work", "a pill works on a blank profile too")
            mock.blankProfile = false
            // Review 24 R24-11: « Ménage » is a box of its own, kept when another is ticked.
            panel.setArea("work", false)
            panel.setArea("household", true)
            compare(panel.areaOn(), ["household"])
            panel.setArea("admin", true)
            compare(panel.detail.edit.area, "admin+household", "« Démarches » added, « Ménage » kept")
            const menu = panel.menu("area")
            menu.open()
            tryVerify(() => menu.visible)
            const boxes = root.all(menu.contentItem, c => typeof c.objectName === "string" && c.objectName.indexOf("taskArea:") === 0).map(c => c.objectName).filter((n, i, every) => every.indexOf(n) === i)
            menu.close()
            compare(boxes, ["taskArea:work", "taskArea:admin", "taskArea:household", "taskArea:leisure"], "four domains offered")
        }

        // A change written apart (the test report of 30 November 2026): while it is written, the card
        // says so and takes no second order; one that failed says why, with Try again.
        function test_a_task_s_card_says_its_change_is_saving() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            const done = root.all(panel, c => c.text === "task-done" && c.visible && c.clicked !== undefined)[0]
            verify(done && done.enabled)
            mock.taskSaves = JSON.stringify({ t1: { saving: true, problem: "", failed: "", to: "completed" } })
            wait(20)
            verify(!done.enabled, "no second order while the first is written")
            verify(root.all(panel, c => c.text === "task-saving" && c.visible).length === 1, "Saving…, said")
            mock.taskSaves = JSON.stringify({ t1: { saving: false, problem: "The server did not answer.", failed: "save", to: "" } })
            wait(20)
            verify(done.enabled)
            verify(root.all(panel, c => c.text === mock.textWith("task-save-failed", "problem", "The server did not answer.") && c.visible).length === 1, "what failed, said")
            mock.calls = []
            root.all(panel, c => c.text === "task-save-try-again" && c.visible)[0].clicked()
            compare(mock.calls.filter(c => c.what === "retryTaskSave").map(c => c.uid).join(" "), "t1")
            mock.taskSaves = ""
        }

        // Regression (12 December 2026): a box ticked in a task's notes showed only once
        // every store was read again and the plan made again. Its box changes within the
        // frame, nothing waited for: the card's own copy of the notes as the tick leaves
        // them; the tick goes to its writer with its mark and its words; no "Saving…"
        // moves the card's lines while it is written; not written, it is said as a
        // tick's, and the task read again from its file puts the box back.
        function test_a_tick_in_the_notes_shows_within_one_frame() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t3" })
            wait(50)
            const panel = host.taskPanel
            const notes = root.all(panel, c => c.drawn !== undefined && c.tickable === true && c.visible)[0]
            verify(notes !== undefined, "its notes drawn, to tick")
            verify(notes.drawn.indexOf("[ ] Health card") >= 0, notes.drawn)
            mock.calls = []
            notes.follow("sioul-check:1")
            // No wait, no event handled since: the same frame.
            verify(notes.drawn.indexOf("[x] Health card") >= 0, "ticked at once: " + notes.drawn)
            const ticked = mock.calls.filter(c => c.what === "tickItem")
            compare(ticked.length, 1, JSON.stringify(mock.calls))
            compare([ticked[0].kind, ticked[0].key, ticked[0].line, ticked[0].state, ticked[0].words].join("|"), "task|t3|1|done|Health card")
            compare(mock.calls.filter(c => c.what === "checkItem").length, 0, "never the window's thread's writer")
            mock.taskSaves = JSON.stringify({ t3: { saving: true, settling: false, problem: "", failed: "", to: "", quiet: true } })
            wait(20)
            compare(root.all(panel, c => c.text === "task-saving" && c.visible).length, 0, "nothing said: the box shows it")
            verify(notes.drawn.indexOf("[x] Health card") >= 0, "kept while it is written")
            // Its cards told while its line is still busy: the card keeps the tick, read once the line ends.
            mock.itemsChanged("calendars", JSON.stringify(["t3"]))
            verify(notes.drawn.indexOf("[x] Health card") >= 0, "not read over while it is written")
            mock.taskSaves = JSON.stringify({ t3: { saving: false, settling: false, problem: "Refused.", failed: "check", to: "", quiet: false } })
            wait(20)
            compare(root.all(panel, c => c.text === mock.textWith("task-save-failed-check", "problem", "Refused.") && c.visible).length, 1, "said as a tick's")
            verify(notes.drawn.indexOf("[ ] Health card") >= 0, "the box back as its file says: " + notes.drawn)
            mock.taskSaves = ""
        }

        // Live refresh (13 December 2026): a task changed by another program (an agent through
        // `sioul mcp`, a sync) while its card is open is read again when its items' word names it,
        // whatever the Tasks page's JSON says (a filter hiding every task leaves `tasks` unchanged);
        // another task's word, or another kind's, leaves it; `[]` (too many to name) reads it.
        // A cooking's « Avant » line (model §7.3.1, review 99 R99-12): its tie in words, a press
        // choosing another of today's or tomorrow's meals, « Retirer »; a task tied to nothing
        // offers it in « + Detail », and shows no line until chosen.
        function test_a_cooking_s_line_ties_and_unties_its_meal() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t50" })
            wait(50)
            const panel = host.taskPanel
            const link = findChild(panel, "taskMealLink")
            verify(link !== null && link.visible, "the line of a task tied to a meal")
            compare(link.text, "meal-tie-line:Dinner, today")
            const menu = findChild(panel, "taskMealMenu")
            link.activated()
            tryCompare(menu, "opened", true)
            const chosen = []
            for (let i = 0; i < menu.count; i++) {
                const item = menu.itemAt(i)
                if (item && item.objectName === "taskMealChoice")
                    chosen.push(item)
            }
            compare(chosen.length, 2)
            verify(chosen[0].checked && !chosen[1].checked, "the tie it has, ticked")
            chosen[1].triggered()
            compare(mock.calls.filter(c => c.what === "setTaskMeal"), [{ what: "setTaskMeal", uid: "t50", key: "meal@1", on: "2099-01-06" }])
            menu.close()
            mock.calls = []
            findChild(panel, "taskMealRemove").triggered()
            compare(mock.calls.filter(c => c.what === "setTaskMeal"), [{ what: "setTaskMeal", uid: "t50", key: "", on: "" }])
            // Tied to nothing: no line until « + Detail » chooses it.
            host.show({ kind: "step", owner: "t51" })
            wait(50)
            verify(!findChild(panel, "taskMealLink").visible, "no line for a task tied to nothing")
            verify(panel.offers("meal"), "offered in + Detail")
            panel.addDetail("meal")
            tryCompare(findChild(panel, "taskMealLink"), "visible", true)
            compare(findChild(panel, "taskMealLink").text, "task-detail-meal…")
        }

        function test_an_open_task_reads_again_when_its_item_is_named() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t2" })
            wait(50)
            const panel = host.taskPanel
            compare(panel.detail.edit.title, "Call the office")
            mock.retitled = "Call the office back"
            mock.itemsChanged("calendars", JSON.stringify(["/c/other.ics", "t9"]))
            compare(panel.detail.edit.title, "Call the office", "another task's word: not read")
            mock.itemsChanged("contacts", JSON.stringify(["t2"]))
            compare(panel.detail.edit.title, "Call the office", "another kind's word: not read")
            mock.itemsChanged("calendars", JSON.stringify(["/c/t2.ics", "t2"]))
            compare(panel.detail.edit.title, "Call the office back", "its own word: read again")
            mock.retitled = "Call the office on Monday"
            mock.itemsChanged("calendars", "[]")
            compare(panel.detail.edit.title, "Call the office on Monday", "every item of the kind: read again")
            mock.retitled = ""
        }

        // A card made wide (its edge dragged, CardEdge.qml) keeps its notes at a line that
        // reads, about 75 characters, the card itself as wide as it was made.
        function test_the_notes_keep_a_readable_measure_in_a_wide_card() {
            const host = createTemporaryObject(hostComponent, root, { width: 1600, height: 760 })
            waitForRendering(host)
            host.show({ kind: "step", owner: "t3" })
            wait(50)
            const notes = root.all(host.taskPanel, c => c.drawn !== undefined && c.tickable === true && c.visible)[0]
            verify(notes !== undefined)
            verify(notes.measure > 200, "about 75 characters: " + notes.measure)
            // The notes' column takes the measure of its text (its layout's widest child); the
            // card around it keeps the width it was made.
            verify(notes.parent.width > notes.measure, "the card wider than the measure: " + notes.parent.width)
            const text = root.all(notes, c => c.textFormat === TextEdit.RichText)[0]
            verify(text !== undefined)
            verify(text.width <= notes.measure + 0.5, text.width + " within " + notes.measure)
        }

        // The row's circle reads as "mark done" (its tip, screen readers); a tick shows at once
        // while it is written, and a second click then sends nothing.
        function test_a_row_s_tick_shows_at_once_and_is_not_sent_twice() {
            const task = { uid: "tick", title: "Post the letter", status: "needs-action", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "", done_on: "", read_only: false, has_steps: false }
            const row = createTemporaryObject(taskRowComponent, root, { task: task, width: 600 })
            const circle = root.find(row, "taskRowCircle")
            compare(circle.Accessible.name, "task-mark-done")
            let ticks = 0
            row.tick.connect(() => ticks++)
            mouseClick(circle)
            compare(ticks, 1)
            mock.taskSaves = JSON.stringify({ tick: { saving: true, problem: "", failed: "", to: "completed" } })
            wait(20)
            verify(row.done, "shown done at once")
            compare(circle.Accessible.name, "task-mark-open")
            verify(!circle.enabled)
            mouseClick(circle)
            compare(ticks, 1, "a second click while it is written sends nothing")
            verify(root.find(row, "taskRowSaving").visible)
            mock.taskSaves = JSON.stringify({ tick: { saving: false, problem: "Refused.", failed: "done", to: "" } })
            wait(20)
            verify(!row.done, "not written: as the task is")
            compare(root.find(row, "taskRowSaving").text, mock.textWith("task-save-failed-done", "problem", "Refused."))
            mock.calls = []
            root.find(row, "taskRowRetry").clicked()
            compare(mock.calls.filter(c => c.what === "retryTaskSave").length, 1)
            mock.taskSaves = ""
        }

        // A box of a task's notes being written (a quiet line) changes nothing on its row: no
        // "Saving…" moves the list, its circle stays as it is and can be pressed; not written,
        // the row says it as a tick's.
        function test_a_row_says_nothing_while_its_notes_tick_is_written() {
            const task = { uid: "quiet", title: "Pack for the trip", status: "needs-action", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "", done_on: "", read_only: false, has_steps: false }
            const row = createTemporaryObject(taskRowComponent, root, { task: task, width: 600 })
            const circle = root.find(row, "taskRowCircle")
            mock.taskSaves = JSON.stringify({ quiet: { saving: true, settling: false, problem: "", failed: "", to: "", quiet: true } })
            wait(20)
            verify(!row.saving, "nothing said for it")
            compare(root.find(row, "taskRowSaving"), null, "no line made")
            verify(circle.enabled && !row.done)
            mock.taskSaves = JSON.stringify({ quiet: { saving: false, settling: false, problem: "Refused.", failed: "check", to: "", quiet: false } })
            wait(20)
            compare(root.find(row, "taskRowSaving").text, mock.textWith("task-save-failed-check", "problem", "Refused."))
            mock.taskSaves = ""
        }

        // The Menu key and Shift+F10 open the row's menu, by the row; F10 alone does nothing.
        function test_a_row_s_menu_key_opens_its_menu() {
            const task = { uid: "menu", title: "Water the plants", status: "needs-action", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "", done_on: "", read_only: false, has_steps: false }
            const row = createTemporaryObject(taskRowComponent, root, { task: task, width: 600 })
            const asked = []
            row.menu.connect(t => asked.push(t.uid))
            row.forceActiveFocus()
            keyClick(Qt.Key_Menu)
            keyClick(Qt.Key_F10, Qt.ShiftModifier)
            keyClick(Qt.Key_F10)
            compare(asked, ["menu", "menu"])
        }

        // Enter, either key, opens the row; Ctrl+Enter ticks it, as its circle does, and nothing where
        // the circle can't be pressed or stands for the selection.
        function test_a_row_s_enter_opens_and_ctrl_enter_ticks() {
            const task = { uid: "keys", title: "Water the plants", status: "needs-action", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "", done_on: "", read_only: false, has_steps: false }
            const row = createTemporaryObject(taskRowComponent, root, { task: task, width: 600, pickable: true })
            const opened = [], ticked = []
            row.open.connect(uid => opened.push(uid))
            row.tick.connect(uid => ticked.push(uid))
            row.forceActiveFocus()
            keyClick(Qt.Key_Return)
            keyClick(Qt.Key_Enter)
            compare([opened.length, ticked.length], [2, 0])
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            keyClick(Qt.Key_Enter, Qt.ControlModifier)
            compare([opened.length, ticked], [2, ["keys", "keys"]])
            row.task = Object.assign({}, task, { read_only: true })
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            row.task = task
            row.selecting = true
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            compare([opened.length, ticked.length], [2, 2])
        }

        // A new task's preset domain reads plainly, never faded (review F7); nothing preset
        // (a blank profile), its pill is faint, as every pill with nothing said.
        function test_a_blank_form_s_boxes_are_not_faded() {
            const host = makeHost()
            compare(host.startNewTask(null), "")
            wait(20)
            verify(!root.find(host.taskPanel, "taskArea").faint, "preset: plain")
            mock.blankProfile = true
            compare(host.startNewTask(null), "")
            wait(20)
            verify(root.find(host.taskPanel, "taskArea").faint, "nothing said: faint")
            mock.blankProfile = false
        }

        // A client's project says work: a new task from it, in the evening, into a personal
        // list, presets nothing over it, keeps nothing written of its own when the list
        // changes, and its domain's menu says why (review F8).
        function test_a_project_s_domain_wins_over_the_preset() {
            const host = makeHost()
            compare(host.startNewTask({ uri: "sioul:project/client", key: "", start: 0 }), "")
            wait(20)
            const panel = host.taskPanel
            compare(panel.detail.edit.area, "", "nothing written of its own")
            compare(panel.areaOn(), ["work"], "its project's work shown")
            const areaMenu = panel.menu("area")
            areaMenu.open()
            tryVerify(() => areaMenu.visible)
            const said = root.all(areaMenu.contentItem, c => c.text === "task-new-area-said-tags" && c.visible && c.triggered !== undefined).filter((c, i, every) => every.indexOf(c) === i)
            areaMenu.close()
            compare(said.length, 1)
            panel.chooseList("dav/home")
            wait(20)
            compare(panel.detail.edit.area, "", "another list presets nothing over the project")
        }

        // A new task whose making failed (its list gone meanwhile, review F4): Back to the form
        // gives its form again, its title and fields kept, a list to choose; Leave it closes it
        // (review m2).
        function test_a_task_not_made_goes_back_to_its_form() {
            const host = makeHost()
            compare(host.startNewTask(null), "")
            wait(20)
            const panel = host.taskPanel
            const title = root.find(panel, "taskTitle")
            title.text = "Book the room"
            title.accepted()
            compare(host.ref.owner, "t9")
            mock.calls = []
            mock.taskSaves = JSON.stringify({ t9: { saving: false, settling: false, problem: "task-list-gone", failed: "make", to: "" } })
            wait(20)
            const again = root.find(panel, "taskMakeAgain")
            verify(again.visible, "Back to the form")
            again.clicked()
            mock.taskSaves = ""
            wait(20)
            verify(host.ref.making, "its form again")
            compare(title.text, "Book the room")
            compare(mock.calls.filter(c => c.what === "setAsideTaskSave").map(c => c.uid).join(" "), "t9")
            verify(root.find(panel, "taskList").enabled, "a list to choose")
            // Made again, failed again: Leave it closes the form.
            title.accepted()
            mock.taskSaves = JSON.stringify({ t9: { saving: false, settling: false, problem: "task-list-gone", failed: "make", to: "" } })
            wait(20)
            root.find(panel, "taskSaveLeave").clicked()
            mock.taskSaves = ""
            wait(20)
            verify(!host.open, "closed")
        }

        // Written, its plan not read yet (settling): the row keeps the tick, takes no second
        // click and says nothing more; the card keeps its form and takes no second order (review F1).
        function test_what_was_written_stays_shown_until_its_plan_is_read() {
            const task = { uid: "kept", title: "Post the letter", status: "needs-action", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "", done_on: "", read_only: false, has_steps: false }
            const row = createTemporaryObject(taskRowComponent, root, { task: task, width: 600 })
            mock.taskSaves = JSON.stringify({ kept: { saving: false, settling: true, problem: "", failed: "", to: "completed" } })
            wait(20)
            verify(row.done, "shown done")
            verify(!root.find(row, "taskRowCircle").enabled, "no second click")
            verify(!root.find(row, "taskRowSaving"), "nothing more said")
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            const done = root.all(panel, c => c.text === "task-done" && c.visible && c.clicked !== undefined)[0]
            mock.taskSaves = JSON.stringify({ t1: { saving: false, settling: true, problem: "", failed: "", to: "" } })
            wait(20)
            verify(!done.enabled, "no second order while its plan is made")
            mock.taskSaves = ""
            wait(20)
            verify(done.enabled)
        }

        // An appointment under « Libère » (creation design §3; docs/tasks.md, "One time of a
        // repeating event"): « Avant un rendez-vous » is no line of « + » any more; the block's
        // field, its way « Libère », finds the appointments too, answered later (never on the
        // window's thread), a repeating event's rows naming its times, each its agenda; a row
        // ties that time. Under « Attend » no appointment is looked for.
        function test_the_frees_field_finds_the_times_to_come() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t4" })
            wait(50)
            const panel = host.taskPanel
            verify(panel.detailLines.indexOf("appointment") < 0, "no line of its own in « + »")
            verify(panel.offers("frees"))
            panel.addDetail("waits")
            wait(50)
            const field = root.find(panel, "taskWaitsField")
            verify(field !== null && field.visible, "offered")
            mock.appointmentsAsked = 0
            field.text = "morning"
            field.textEdited()
            wait(50)
            compare(mock.appointmentsAsked, 0, "under « Attend », tasks alone")
            verify(field.matches.every(m => !m.event))
            field.clear()
            panel.freeing = true
            // Typed key by key: one search once the typing pauses, never one per key (review 8 R8-7).
            for (const words of ["m", "mo", "mor", "morning"]) {
                field.text = words
                field.textEdited()
            }
            compare(field.matches.filter(m => m.event).length, 0, "nothing waited for on the window's thread")
            compare(mock.appointmentsAsked, 0, "not yet: the typing goes on")
            tryCompare(mock, "appointmentsAsked", 1)
            wait(300)
            compare(mock.appointmentsAsked, 1, "one search for the four keys")
            compare(mock.lastSearchKind, "occurrence", "by the times to come")
            const popup = root.all(field, c => c.opened !== undefined && c.contentItem !== undefined)[0]
            verify(popup.visible, "the rows show")
            const list = popup.contentItem.children[0]
            compare(list.count, 4, "three appointments, then « Créer »")
            const rows = list.contentItem.children.filter(c => c.text !== undefined).sort((a, b) => a.y - b.y)
            compare(rows[0].text, "Morning routine  ·  Tue 10 Nov 11:00  ·  Cloud", "its time and its agenda")
            compare(rows[2].text, "Morning routine at the desk  ·  Tue 1 Sep 12:00  ·  Here")
            compare(rows[3].objectName, "taskWaitsCreate")
            mock.calls = []
            rows[1].clicked()
            // An order of the event writes, off the window's thread (review 8 R8-10).
            compare(mock.calls.filter(c => c.what === "attachToEvent").length, 0, "nothing tied on the window's thread")
            const tied = mock.calls.filter(c => c.what === "change:before")
            compare(tied.length, 1, JSON.stringify(mock.calls))
            compare([tied[0].key, tied[0].rid, tied[0].task, tied[0].tie].join(" "), "/c/series.ics 20261112T100000Z " + panel.uid + " true", "that time")
            panel.freeing = false
        }

        // TaskPanel.qml:1385, from 22 December: a new reading (`tiesRead`) looked again through
        // ids the panel cannot reach (`appointmentOf`, gone; `stepOf` and `waitsFor`, inside
        // Loaders): a ReferenceError at each reading and nothing looked for again. Each field
        // looks again itself, the appointments too; no list opens that was not open.
        function test_a_new_reading_looks_again_in_each_field() {
            failOnWarning(/ReferenceError|TypeError/)
            const host = makeHost()
            host.show({ kind: "step", owner: "t4" })
            wait(50)
            const panel = host.taskPanel
            panel.addDetail("frees")
            wait(50)
            const field = root.find(panel, "taskWaitsField")
            verify(field !== null && field.visible)
            mock.appointmentsAsked = 0
            field.text = "morning"
            field.textEdited()
            tryCompare(mock, "appointmentsAsked", 1)
            const popup = root.all(field, c => c.opened !== undefined && c.contentItem !== undefined)[0]
            tryVerify(() => popup.opened, 1000, "the person's keys open the list")
            popup.close()
            tryVerify(() => !popup.visible)
            const searched = mock.tasksSearched
            mock.tiesRead()
            tryCompare(mock, "appointmentsAsked", 2)
            verify(mock.tasksSearched > searched, "the tasks looked for again")
            wait(100)
            compare(field.matches.filter(m => m.event).length, 3, "the appointments found again")
            verify(!popup.visible, "no list opened that was not")
            // Its list open: it follows the new reading, still open.
            field.textEdited()
            tryVerify(() => popup.opened)
            tryCompare(mock, "appointmentsAsked", 3)
            mock.tiesRead()
            tryCompare(mock, "appointmentsAsked", 4)
            verify(popup.opened)
            field.clear()
            popup.close()
            panel.freeing = false
            // A step of another task: its own field looks again too, nothing opened.
            panel.askStepOf()
            wait(50)
            const stepOf = root.find(panel, "taskStepOf")
            verify(stepOf !== null, "the field shown")
            stepOf.text = "bank"
            const before = mock.tasksSearched
            mock.tiesRead()
            compare(mock.tasksSearched, before + 1, "looked for again")
        }

        // A task's date asked takes an hour, in the editor of its date pill: none by default,
        // "No hour" its way back, its day kept; an hour of no day is not offered (docs/tasks.md,
        // "A date asked and its hour").
        function test_a_date_asked_takes_an_hour() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t5" })
            wait(50)
            const panel = host.taskPanel
            compare(root.find(panel, "taskWhen").word, "task-pill-due:" + panel.dayWords("2096-11-10"), "its pill says the date asked")
            const editor = panel.menu("when")
            editor.ask(root.find(panel, "taskWhen"))
            wait(50)
            const hour = root.find(editor.contentItem, "taskDueHour")
            const word = root.find(editor.contentItem, "taskNoHourLabel")
            const back = root.find(editor.contentItem, "taskNoHour")
            verify(hour.visible && hour.enabled, "beside the date")
            verify(word.visible && !back.visible, "no hour: said")
            compare(panel.detail.edit.due, "2096-11-10")
            mock.calls = []
            root.typeInto(hour, "14:30")
            const saved = () => mock.calls.filter(c => c.what === "saveTask").pop()
            compare(saved().edit.due, "2096-11-10T14:30", "its day and its hour")
            wait(20)
            verify(back.visible && !word.visible, "an hour: the way back offered")
            back.clicked()
            compare(saved().edit.due, "2096-11-10", "its day alone")
            wait(20)
            verify(word.visible && !back.visible)
            compare(hour.text.replace(/[: _]/g, ""), "", "no hour left in the field")
            // Emptied by hand: its day alone too.
            root.typeInto(hour, "09:15")
            compare(saved().edit.due, "2096-11-10T09:15")
            hour.forceActiveFocus()
            hour.selectAll()
            cards.keyClick(Qt.Key_Delete)
            compare(saved().edit.due, "2096-11-10", "emptied")
            editor.close()
        }

        // The date asked and its hour on one line where the window has room, however narrow the
        // card (16 December 2026); kept inside the window. With no date, its field shows its form,
        // never a date of its own.
        function test_the_date_and_its_hour_share_a_line() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t5" })
            wait(50)
            const panel = host.taskPanel
            const editor = panel.menu("when")
            editor.ask(root.find(panel, "taskWhen"))
            wait(50)
            const hour = root.find(editor.contentItem, "taskDueHour")
            const back = root.find(editor.contentItem, "taskNoHourLabel")
            const day = root.all(editor.contentItem, c => c.objectName === "dateText")[0]
            const top = item => item.mapToItem(editor.contentItem, 0, 0).y
            verify(editor.width > panel.width - 2 * panel.pad || editor.width >= editor.dayLine, "as wide as its line: " + editor.width)
            compare(top(hour), top(day), "the hour beside the day")
            compare(top(back), top(day), "and its word")
            const right = editor.contentItem.mapToItem(null, editor.contentItem.width, 0).x
            verify(right <= panel.Window.width + 0.5, "inside the window: " + right)
            editor.close()
            // No date asked: an empty field, its form as a hint.
            host.show({ kind: "step", owner: "t3" })
            wait(50)
            const empty = panel.menu("when")
            empty.ask(root.find(panel, "taskWhen"))
            wait(50)
            const fields = root.all(empty.contentItem, c => c.objectName === "dateText")
            verify(fields.length >= 2)
            for (const field of fields) {
                compare(field.text.replace(/[-_ ]/g, ""), "", "no date of its own")
                compare(field.placeholderText, "date-format-hint")
            }
            empty.close()
        }

        // A date before the start: said by the card as its other errors, the hour typed still there.
        function test_a_date_asked_before_its_start_is_said() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t5" })
            wait(50)
            const panel = host.taskPanel
            const editor = panel.menu("when")
            editor.ask(root.find(panel, "taskWhen"))
            wait(50)
            const hour = root.find(editor.contentItem, "taskDueHour")
            mock.refuseDates = true
            root.typeInto(hour, "08:00")
            mock.refuseDates = false
            verify(root.all(panel, c => c.text === "task-due-before-start" && c.visible).length > 0, "said")
            compare(panel.detail.edit.due, "2096-11-10", "not kept")
            compare(hour.text, "08:00", "as typed")
            editor.close()
        }

        // A list that keeps no hour and no tie (Google Tasks): neither offered.
        function test_google_tasks_offers_no_hour_nor_tie() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t6" })
            wait(50)
            const panel = host.taskPanel
            const editor = panel.menu("when")
            editor.ask(root.find(panel, "taskWhen"))
            wait(50)
            verify(!root.find(editor.contentItem, "taskDueHour").visible, "no hour")
            verify(!root.find(editor.contentItem, "taskNoHourLabel").visible)
            verify(!panel.offers("appointment"), "no tie")
            verify(!root.find(panel, "taskLength").enabled, "its length is greyed, as the list keeps none")
            editor.close()
        }

        // Tied to one time, passed: the line in the past, one button to the next, never by itself.
        // On a new task, an appointment found under « Libère » is held with the time chosen
        // (review 7 S2, review 8 R8-12): never tied to its next time instead.
        // A new task not made (its list gone) comes back with its fields and the ties « Lier à… »
        // held, « Liens » counting them again (review 8 R8-8).
        function test_a_new_task_made_again_keeps_its_held_ties() {
            const host = makeHost()
            compare(host.startNewTask(null), "")
            wait(30)
            const panel = host.taskPanel
            panel.holdTie({ uri: "sioul:note/plan.md", title: "Plan", kind: "note" })
            root.find(panel, "taskTitle").text = "Pack"
            panel.make()
            panel.makeAgain()
            wait(30)
            verify(host.taskPanel.making, "its line again")
            compare(host.taskPanel.heldTies.map(t => t.uri), ["sioul:note/plan.md"])
            verify(host.taskPanel.detail.edit.ties === undefined, "never among its fields")
        }

        function test_a_held_appointment_keeps_the_time_chosen() {
            const host = makeHost()
            compare(host.startNewTask(null), "")
            wait(30)
            const panel = host.taskPanel
            panel.tieAppointment({ uri: "sioul:event/series", rid: "20261112T100000Z", key: "/c/series.ics", title: "Morning routine", when: "Thu 12 Nov" })
            const held = (panel.detail.edit.links || []).filter(l => l.rel === panel.appointmentRel)
            compare(held.map(l => l.uri), ["sioul:event/series#20261112T100000Z"])
            compare(mock.calls.filter(c => c.what === "attachToEvent" || c.what === "change:before").length, 0, "held until it is made")
        }

        // A task made, not read yet (fresh): an appointment chosen is tied by the event writes'
        // order at once, never held in its links, whose save would write the `#<rid>` raw (review 9 R9-5).
        function test_a_fresh_task_ties_its_appointment_at_once() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            panel.detail = Object.assign({}, panel.detail, { card: null })
            wait(20)
            verify(panel.fresh && !panel.making)
            mock.calls = []
            panel.tieAppointment({ uri: "sioul:event/series", rid: "20261112T100000Z", key: "/c/series.ics", title: "Morning routine", when: "Thu 12 Nov" })
            compare(((panel.detail.edit.links || []).filter(l => l.rel === panel.appointmentRel)).length, 0, "nothing held")
            const tied = mock.calls.filter(c => c.what === "change:before")
            compare(tied.length, 1, JSON.stringify(mock.calls))
        }

        function test_a_time_passed_offers_the_next_one() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t7" })
            wait(50)
            const panel = host.taskPanel
            compare(root.find(panel, "taskAppointment").text, "Was before: Morning routine, Tue 3 Nov 11:00")
            const next = root.find(panel, "taskNextOne")
            verify(next.visible, "offered")
            compare(next.text, "Next one: Thu 12 Nov")
            mock.calls = []
            next.clicked()
            const tied = mock.calls.filter(c => c.what === "change:before")
            compare(tied.length, 1, "moved by the button alone")
            compare([tied[0].rid, tied[0].task].join(" "), "20261112T100000Z t7")
        }

        // Coming, or a one-off's line: no button.
        function test_a_time_to_come_offers_no_next_one() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t8" })
            wait(50)
            const panel = host.taskPanel
            compare(root.find(panel, "taskAppointment").text, "Before: Morning routine, Tue 10 Nov 11:00")
            verify(!root.find(panel, "taskNextOne").visible)
        }

        // A composed task's details (§7.2): its appointment at the top with when to leave, its
        // steps in order, the checklist under them; Edit turns the steps into drag handles.
        function test_a_composed_task_s_details() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t3" })
            wait(50)
            const panel = host.taskPanel
            const place = name => { const item = root.find(panel, name); return item ? item.mapToItem(panel, 0, 0).y : -1 }
            // Each once: a Loader's item is both its child and its item.
            const steps = root.all(panel, c => c.objectName === "taskStep" && c.visible).filter((c, i, every) => every.indexOf(c) === i)
            compare(steps.length, 2)
            const leave = root.find(panel, "taskAppointmentLeave")
            verify(leave.visible && leave.text === "Leave at 13:10 · Bus 24", "when to leave")
            const notes = root.all(panel, c => c.markdown !== undefined && c.visible)[0]
            verify(notes, "its notes")
            const at = item => item.mapToItem(panel, 0, 0).y
            verify(place("taskAppointment") < at(steps[0]), "the appointment above the steps")
            verify(at(notes) < at(steps[0]), "the description first (the light cards), its steps after it")
            const fact = root.all(panel, c => c.text === "task-field-before" && c.visible)[0]
            verify(fact && at(steps[1]) < at(fact), "then its details")
            const said = root.all(panel, c => c.text === "Asked for Thursday 29 October" && c.visible)[0]
            verify(said && place("taskAppointment") < at(said), "at the top, above what it says of itself")
            verify(!root.find(panel, "taskRowHandle"), "no handle drawn: a mouse drags the row itself")
            // Its open steps gone through step by step (docs/tasks.md, "Step by step"): nothing written, no timer.
            shell.played = null
            const play = root.find(panel, "taskStepByStep")
            verify(play && play.visible, "offered on a task with steps")
            compare(play.text, "task-step-by-step")
            mouseClick(play)
            verify(shell.played !== null)
            compare(shell.played.step.map(s => [s.title, s.minutes, s.open]), [["Brush teeth", 0, "sioul:task/s1"], ["Check the bag", 0, "sioul:task/s2"]])
        }

        // A task spread by the waits between its steps (tasks-model §9.1): the wait under the step
        // whose end starts it, its two sizes under « Steps »; nothing more on a task without one.
        function test_a_spread_task_says_its_waits() {
            const waits = panel => root.all(panel, c => c.objectName === "taskStepWait" && c.visible).map(c => c.text).filter((t, i, every) => every.indexOf(t) === i)
            const plain = makeHost()
            plain.show({ kind: "step", owner: "t3" })
            wait(50)
            compare(waits(plain.taskPanel), [])
            verify(!root.find(plain.taskPanel, "taskSpread").visible)
            verify(!root.find(plain.taskPanel, "taskStartSaid").visible)
            mock.spread = true
            try {
                const host = makeHost()
                host.show({ kind: "step", owner: "t3" })
                wait(50)
                compare(waits(host.taskPanel), ["then 30 min, at most 1 h"])
                compare(root.find(host.taskPanel, "taskSpread").text, "45 min of work over 2 h")
                verify(root.find(host.taskPanel, "taskStartSaid").text.endsWith("Started at 15:00, all of it fits."))
                const steps = root.all(host.taskPanel, c => c.objectName === "taskStep" && c.visible).filter((c, i, every) => every.indexOf(c) === i)
                const said = root.find(host.taskPanel, "taskStepWait")
                verify(said.mapToItem(steps[1], 0, said.height).y <= 0, "above the next step, never over it")
            } finally {
                mock.spread = false
            }
        }

        // A date asked's card (the unified agenda, part 4): a letter's, read from
        // its scan, its mark filled within seven days; Edit opens its own dates'
        // form while it has neither task nor event, saved by `letterDates`; with
        // its task, Edit opens the task's card. A task's date opens its task.
        // An invoice is its own record: no Edit, its reason; Paid by its writer.
        function test_a_date_asked_s_card() {
            const host = makeHost()
            compare(host.cardOf({ kind: "dated", datedKind: "task", owner: "t1", srcKey: "t1" }), "task", "a task's date opens its task")
            compare(host.cardOf({ kind: "dated", datedKind: "letter", srcKey: "caf-1" }), "dated")
            verify(host.show({ kind: "dated", datedKind: "letter", srcKey: "caf-1" }))
            wait(20)
            const card = host.datedCard
            verify(card !== null)
            compare(card.title, "CAF")
            verify(root.find(card, "datedMark").color !== "transparent", "filled within seven days")
            verify(root.find(card, "cardEdit").visible)
            root.find(card, "cardEdit").clicked()
            wait(20)
            const form = root.all(card, c => c.letterId !== undefined)[0]
            verify(form !== undefined && form.opened, "its own dates' form")
            const deadline = root.all(form.contentItem, c => c.objectName === "letterDeadline")[0]
            compare(deadline.text, "2096-10-30")
            deadline.text = "2096-11-03"
            root.all(form.footer, c => c.objectName === "letterDatesSave")[0].clicked()
            const asked = mock.calls.filter(c => c.what === "letterDates")
            compare(asked.length, 1, JSON.stringify(mock.calls))
            compare(asked[0].id + " " + asked[0].edit.deadline, "caf-1 2096-11-03")
            verify(shell.agendaAsked > 0, "the agenda's marks follow")
            // With its task: Edit opens the task's card.
            mock.letterTask = "t7"
            card.read()
            root.find(card, "cardEdit").clicked()
            compare(host.kind, "task")
            compare(host.ref.owner, "t7")
            // An invoice: no Edit, its reason in its place; Paid by its own writer.
            host.show({ kind: "dated", datedKind: "invoice", srcKey: "2026-002" })
            wait(20)
            verify(!root.find(host.datedCard, "cardEdit").visible)
            compare(root.find(host.datedCard, "cardWhy").text, "dated-invoice-record")
            verify(root.find(host.datedCard, "datedMark").color === Qt.rgba(0, 0, 0, 0) || String(root.find(host.datedCard, "datedMark").color) === "#00000000", "never filled")
        }

        // A date asked's card is read off the window's thread (`ask("dated-card")`): nothing of
        // it shows before its answer, another thing's answer never shows. Its acts are made by
        // the forms' thread (`datedAct`): the answer comes later; a second press while one is
        // asked makes nothing; a problem is said on the card while it shows that thing, in the
        // status line once it shows another; written, the card reads again and the agenda's
        // marks follow; Done closes the card; on a phone, a card put away while an act is asked
        // leaves its answer to its host, which says it.
        function test_a_date_asked_s_card_reads_and_acts_off_the_window_s_thread() {
            const host = makeHost()
            mock.holdDated = true
            verify(host.show({ kind: "dated", datedKind: "letter", srcKey: "caf-1" }))
            wait(20)
            const card = host.datedCard
            verify(card.shown === null && card.title === "", "nothing before its answer")
            compare(mock.datedHeld.length, 1)
            mock.answerDated()
            compare(card.title, "CAF", "its answer shown")
            mock.holdDated = false
            // Its task: asked once, its problem said on the card.
            const task = root.find(card, "datedLetterTask")
            task.clicked()
            task.clicked()
            compare(mock.datedActs.length, 1, "one while it is asked")
            compare(mock.datedActs[0].act, "letter-task")
            compare(mock.datedActs[0].args.id, "caf-1")
            mock.thingWritten("another", JSON.stringify({ kind: "dated", act: "letter-task", key: "caf-1", problem: "x" }))
            compare(card.problem, "", "another asker's answer")
            mock.thingWritten(mock.datedActs[0].token, JSON.stringify({ kind: "dated", act: "letter-task", key: "caf-1", problem: "letters-no-date" }))
            compare(card.problem, "letters-no-date", "said on its card")
            // Into the agenda: written, read again, the agenda's marks follow.
            root.find(card, "datedLetterEvent").clicked()
            compare(mock.datedActs[1].act, "letter-event")
            const asks = mock.datedAsks
            const agenda = shell.agendaAsked
            mock.thingWritten(mock.datedActs[1].token, JSON.stringify({ kind: "dated", act: "letter-event", key: "caf-1", problem: "" }))
            verify(mock.datedAsks > asks && shell.agendaAsked > agenda && card.problem === "", "read again, the agenda follows")
            // Paid, asked; the card moves to another thing before the answer: said in the status line.
            host.show({ kind: "dated", datedKind: "invoice", srcKey: "2026-002" })
            wait(20)
            root.find(host.datedCard, "datedPaid").clicked()
            compare(mock.datedActs[2].act, "invoice-paid")
            compare(JSON.stringify(mock.datedActs[2].args), JSON.stringify({ number: "2026-002", paid: true }))
            host.show({ kind: "dated", datedKind: "paper", srcKey: "pa-1" })
            wait(20)
            compare(host.datedCard.title, "Library card")
            mock.thingWritten(mock.datedActs[2].token, JSON.stringify({ kind: "dated", act: "invoice-paid", key: "2026-002", problem: "invoice-gone" }))
            compare(host.datedCard.problem, "", "never said on the paper")
            compare(mock.status, "invoice-gone", "said in the status line")
            // Done: the card closes once it is answered, never before.
            host.show({ kind: "dated", datedKind: "letter", srcKey: "caf-1" })
            wait(20)
            root.find(host.datedCard, "datedLetterDone").clicked()
            compare(mock.datedActs[3].act, "letter-done")
            verify(host.open, "open while it is asked")
            mock.thingWritten(mock.datedActs[3].token, JSON.stringify({ kind: "dated", act: "letter-done", key: "caf-1", problem: "" }))
            verify(!host.open, "closed once done")
        }

        // On a phone, a date asked's card closed while its act is asked is made again at its next
        // opening: the answer of the card put away is said by its host (`CardHost.leftActs`),
        // its problem in the status line, else the agenda's marks follow (review 81 R81-N3).
        function test_a_date_asked_s_card_put_away_while_asked_leaves_its_answer_to_its_host() {
            shell.compact = true
            const host = makeHost()
            verify(host.show({ kind: "dated", datedKind: "paper", srcKey: "pa-1" }))
            wait(20)
            const renew = root.find(host.datedCard, "datedRenewal")
            verify(renew !== null)
            mock.status = ""
            host.datedCard.act("plan-renewal", { id: "pa-1" })
            host.datedCard.act("refilled", { id: "pa-1" })
            compare(mock.datedActs.length, 2)
            host.close()
            tryVerify(() => host.datedCard === null, 2000, "put away")
            mock.thingWritten(mock.datedActs[0].token, JSON.stringify({ kind: "dated", act: "plan-renewal", key: "pa-1", problem: "papers-no-end" }))
            compare(mock.status, "papers-no-end", "its problem said by its host")
            const agenda = shell.agendaAsked
            mock.thingWritten(mock.datedActs[1].token, JSON.stringify({ kind: "dated", act: "refilled", key: "pa-1", problem: "" }))
            verify(shell.agendaAsked > agenda, "written: the agenda's marks follow")
            compare(Object.keys(host.leftActs).length, 0, "each said once")
            // An office's hours' act left by its section (OpeningHours.qml): its error said too.
            host.actsLeft(["hours-call-back x"])
            mock.thingWritten("hours-call-back x", JSON.stringify({ kind: "hours", act: "call-back", key: "x", error: "task-no-list-yet" }))
            compare(mock.status, "task-no-list-yet", "an act's error said by the host")
        }

        // A paper's « Make a person of “…” » is made by the forms' thread (`personAct`) and said on
        // its own answer (review 63 R63-10, review 69 R69-4 and R69-7): the button waits, another
        // asker's answer does nothing, its problem is said on the card while it shows that paper;
        // once the card moved to another paper, its problem goes to the status line and the other
        // paper's button is free; made, the card reads again and the agenda's marks follow.
        function test_a_paper_s_person_is_made_off_the_window_s_thread() {
            const host = makeHost()
            mock.personActs = []
            mock.status = ""
            verify(host.show({ kind: "dated", datedKind: "paper", srcKey: "pa-1" }))
            wait(20)
            const card = host.datedCard
            const make = root.find(card, "datedMakePerson")
            verify(make.visible && make.enabled)
            make.clicked()
            compare(mock.personActs.length, 1)
            compare(mock.personActs[0].act, "make-person-of")
            compare(mock.personActs[0].args.name, "Noé Exemple")
            verify(!make.enabled, "one per press")
            make.clicked()
            compare(mock.personActs.length, 1)
            mock.thingWritten("another", JSON.stringify({ kind: "person", id: "", act: "make-person-of", problem: "person-no-name" }))
            verify(!make.enabled && card.problem === "", "another asker's answer")
            mock.thingWritten(mock.personActs[0].token, JSON.stringify({ kind: "person", id: "", act: "make-person-of", problem: "person-name-taken" }))
            compare(card.problem, "person-name-taken", "said on its card")
            verify(make.enabled)
            // Asked again, then the card moves to another paper before the answer.
            make.clicked()
            compare(mock.personActs.length, 2)
            host.show({ kind: "dated", datedKind: "paper", srcKey: "pa-2" })
            wait(20)
            compare(host.datedCard, card, "the same card, another paper")
            compare(card.title, "School card")
            verify(make.enabled, "the other paper's button is free")
            mock.thingWritten(mock.personActs[1].token, JSON.stringify({ kind: "person", id: "", act: "make-person-of", problem: "person-name-taken" }))
            compare(card.problem, "", "never said on the other paper")
            compare(mock.status, "person-name-taken", "said in the status line")
            // The other paper's own: made, read again, the agenda's marks follow.
            make.clicked()
            compare(mock.personActs[2].args.name, "Kim Exemple")
            const asked = shell.agendaAsked
            mock.thingWritten(mock.personActs[2].token, JSON.stringify({ kind: "person", id: "p-kim", act: "make-person-of", problem: "" }))
            verify(shell.agendaAsked > asked, "written: the agenda follows")
            verify(make.enabled && card.problem === "")
        }

        // A call's card: opened by its address; its head says what it was and when;
        // its first section the call, each label with its value standing out; its
        // second its ties (the person's card, the task it made), each opening; no
        // Edit, its reason in its place; one no longer kept says so.
        function test_a_call_s_card() {
            const host = makeHost()
            compare(host.cardOf({ kind: "call", srcKey: "sioul:call/phone-1:1793000000000-in" }), "call")
            compare(host.cardOf({ kind: "call" }), "", "no address, no card")
            verify(host.show({ kind: "call", srcKey: "sioul:call/phone-1:1793000000000-in" }))
            const card = root.all(host, c => c.objectName === "callCard")[0]
            tryVerify(() => card !== undefined && card.there)
            compare(card.title, "Missed call from Noa Linden")
            verify(!root.find(card, "cardEdit").visible, "a call is what its phone says it was")
            const fields = root.all(root.find(card, "callFields"), c => (c instanceof Label || c instanceof TextEdit) && c.text !== "" && c.text !== "call-card-section-call").map(c => c.text)
            compare(fields.slice(0, 4).join("|"), "With|Noa Linden|call-card-number|01 99 00 12 34")
            // Each value selected and copied; the number as written or international (CopyText.qml).
            const values = root.all(root.find(card, "callFields"), c => c.objectName === "callValue")
            compare(values.map(v => v.kind).slice(0, 2), ["plain", "phone"])
            verify(values.every(v => v.readOnly && v.selectByMouse))
            verify(fields.indexOf("Pocket") > 0)
            const ties = root.find(card, "callTies")
            tryVerify(() => ties.visible && root.all(ties, c => c.text === "Call back Noa Linden").length > 0)
            // Gone: said.
            host.show({ kind: "call", srcKey: "sioul:call/phone-1:1-in" })
            tryVerify(() => !card.there && root.find(card, "callGone").visible)
            compare(root.find(card, "callGone").text, "Each phone keeps its calls a month: this one is no longer here.")
        }

        // A text's card (docs/texts.md, "A text is an object"): opened by its address;
        // its head says whose text it is and when it was written; its first section
        // the text, each label with its value standing out, the number copied as a
        // number, its words selectable, its media said, deleted on the phone said;
        // its second its ties (the task made from it), each opening; Add ▾ and Link
        // to… from it; no Edit, its reason in its place; its conversation one press
        // away, at that text; one no longer shown says so.
        function test_a_text_s_card_data() {
            return [{ tag: "computer", compact: false, width: 900 }, { tag: "phone", compact: true, width: 412 }]
        }
        function test_a_text_s_card(data) {
            shell.compact = data.compact
            const host = makeHost()
            host.width = data.width
            const address = "sioul:text/0123456789abcdef0123456789abcdef"
            compare(host.cardOf({ kind: "text", srcKey: address }), "text")
            compare(host.cardOf({ kind: "text" }), "", "no address, no card")
            verify(host.show({ kind: "text", srcKey: address }))
            const card = root.all(host, c => c.objectName === "textCard")[0]
            tryVerify(() => card !== undefined && card.there)
            compare(card.title, "A text from Noa Linden")
            verify(!root.find(card, "cardEdit").visible, "a text is what its phone says it was")
            const fields = root.all(root.find(card, "textFields"), c => (c instanceof Label || c instanceof TextEdit) && c.text !== "" && c.text !== "text-card-section-text").map(c => c.text)
            compare(fields.slice(0, 4).join("|"), "From|Noa Linden|text-card-number|01 99 00 12 34")
            const values = root.all(root.find(card, "textFields"), c => c.objectName === "textValue")
            compare(values.map(v => v.kind).slice(0, 2), ["plain", "phone"])
            verify(values.every(v => v.readOnly && v.selectByMouse))
            const words = root.find(card, "textWords")
            verify(words.visible && words.readOnly && words.selectByMouse)
            compare(words.text, "The parcel waits at the shop until Friday.")
            verify(fields.indexOf("A picture (220 KB)") > 0, "its media said")
            verify(root.find(card, "textDeleted").visible)
            const ties = root.find(card, "textTies")
            tryVerify(() => ties.visible && root.all(ties, c => c.text === "Fetch the parcel").length > 0)
            verify(!root.find(card, "textNoTies").visible)
            // Something new from it, a tie to what exists: the card's own buttons, from the text.
            const actions = root.find(card, "textActions")
            verify(actions.visible)
            compare(actions.source.uri, address)
            compare(actions.source.kind, "text")
            verify(root.find(actions, "thingAdd").enabled)
            // Nothing passes the card's edge, at a computer's width or a phone's.
            verify(card.width <= data.width + 1)
            // Its conversation, at that text.
            root.find(card, "textOpenConversation").clicked()
            const opened = shell.opened.filter(o => o.kind === "texts")
            compare(opened.length, 1)
            compare(opened[0].id, "+33199001234")
            compare(opened[0].text, address)
            // Gone: said.
            host.show({ kind: "text", srcKey: "sioul:text/ffffffffffffffffffffffffffffffff" })
            const again = root.all(host, c => c.objectName === "textCard")[0]
            tryVerify(() => !again.there && root.find(again, "textGone").visible)
            compare(root.find(again, "textGone").text, "text-card-gone")
            shell.compact = false
        }

        // A meeting's card (part F's agenda half): when to leave and its next
        // step, Before and Bring, a tick by its task's own writer; Answer… while
        // its invitation is in your mail.
        // Part E's legs on an appointment's card: Getting there and Coming back in time
        // order, a doubt said, the steps after it and another task tied to it; "Add a ride
        // or a walk…" opens the journey's editor in place (`saveJourney`); a leg's own
        // card says what it is to its appointment, and × unties it.
        function test_an_appointment_s_legs() {
            mock.withLegs = true
            const dentist = mock.events["/c/dentist.ics"]
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            const card = host.eventCard
            // Each once: a Loader lists what it made among its children twice.
            const legs = root.all(card, c => c.objectName === "eventCardLeg" && c.visible).filter((l, i, all) => all.indexOf(l) === i)
            compare(legs.map(l => l.text).join(" | "), "08:30 – 08:55  legs-unconfirmed:Bus 24 | 10:10 – 10:30  Walk home")
            const once = list => list.filter((l, i, all) => all.indexOf(l) === i)
            compare(once(root.all(card, c => c.text === "·  Book the next one" && c.visible)).length, 1, "the step after, under Coming back")
            // No « Also tied » line: every task tied to it is a task before it (`also` was always empty).
            compare(once(root.all(card, c => /^appointment-also-tied/.test(String(c.text)) && c.visible)).length, 0)
            const adding = shown => {
                const menu = root.all(shown, c => typeof c.now === "function" && c.item && c.item.objectName === "eventMoreMenu")[0]
                if (!menu)
                    root.find(shown, "eventAddDetail").clicked()
                const made = root.all(shown, c => c.objectName === "eventMoreMenu")[0]
                wait(20)
                return root.all(made.contentItem, c => c.objectName === "eventCardAddLeg")[0]
            }
            const add = adding(card)
            verify(add.offered)
            compare(add.text, "event-add-journey", "a journey, an event of its own (16u)")
            add.triggered()
            wait(20)
            // Journeys J2: the editor in place, no modal form; a way chosen makes the journey at once.
            const editor = root.all(card, c => c.objectName === "journeyEditor")[0]
            verify(editor !== undefined && editor.opened, "the journey's editor, in place")
            verify(root.all(card, c => typeof c.makeLeg === "function" && c.visible).length === 0, "no leg form opened")
            mock.calls = []
            root.find(editor.contentItem, "journeyLength15").clicked()
            root.find(editor.contentItem, "journeyWay:bike").clicked()
            const made = mock.calls.filter(c => c.what === "saveJourney")
            compare(made.length, 1, "one press, one save: " + JSON.stringify(mock.calls))
            compare([made[0].key, made[0].journey.side, made[0].journey.way, made[0].journey.both].join(" "), "/c/dentist.ics before bike true")
            compare(made[0].journey.end.slice(11), root.find(editor.contentItem, "journeyArrive").text)
            verify(!editor.opened, "closed once made")
            // A bus: one way alone, unless « Aller et retour » is ticked by hand.
            add.triggered()
            wait(20)
            mock.calls = []
            root.find(editor.contentItem, "journeyWay:bus").clicked()
            compare(mock.calls.filter(c => c.what === "saveJourney")[0].journey.both, false)
            // Review 21, R21-12: « Aller et retour » half-ticked until said; ticked, a bus makes both.
            add.triggered()
            wait(20)
            const box = root.find(editor.contentItem, "journeyBoth")
            compare(box.checkState, Qt.PartiallyChecked, "the way decides until the person says")
            mouseClick(box)
            compare(box.checkState, Qt.Checked)
            mock.calls = []
            root.find(editor.contentItem, "journeyWay:bus").clicked()
            compare(mock.calls.filter(c => c.what === "saveJourney")[0].journey.both, true, "a bus and its return")
            // A journey across midnight: its arrival the next day.
            add.triggered()
            wait(20)
            root.find(editor.contentItem, "journeyLeave").text = "23:55"
            root.find(editor.contentItem, "journeyArrive").text = "00:15"
            mock.calls = []
            root.find(editor.contentItem, "journeyWay:car").clicked()
            const night = mock.calls.filter(c => c.what === "saveJourney")[0].journey
            compare(night.end.slice(11), "00:15")
            compare(night.end.slice(0, 10), editor.nextDay(night.start.slice(0, 10)), "the next day: " + JSON.stringify(night))
            // The leg's own card.
            host.show({ kind: "leg", srcKey: "/c/bus.ics", srcStart: 3999997800 })
            wait(20)
            const of = root.find(host.eventCard, "eventCardLegOf")
            verify(of.visible)
            verify(root.all(of, c => c.text === "Before Dentist (09:00) · moves with it").length >= 1)
            verify(!adding(host.eventCard).offered, "a leg takes no leg")
            root.find(host.eventCard, "eventCardUntieLeg").clicked()
            compare(mock.calls.filter(c => c.what === "untieLeg").map(c => c.key).join(" "), "/c/bus.ics")
            // Nor an appointment cancelled or declined, nor a block opened as an event (review of ab7daa4, later 15).
            for (const changed of [{ cancelled: true }, { declined: true }, { task: "t1" }]) {
                mock.events["/c/dentist.ics"] = Object.assign({}, dentist, changed)
                host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
                wait(20)
                verify(!adding(host.eventCard).offered, JSON.stringify(changed))
            }
            mock.events["/c/dentist.ics"] = dentist
            mock.withLegs = false
        }

        // Journeys J2: a journey's card shows its way as a pill beside its time, and its menu
        // writes another (one of six, exclusive); « + » ▸ « Trajet pour… » on an event with no
        // journey of its own lists the events around it and ties this one to the one chosen;
        // never on a journey, nor on an event that has journeys.
        function test_a_journey_s_way_and_journey_for() {
            const host = makeHost()
            host.show({ kind: "leg", srcKey: "/c/bus.ics", srcStart: 3999997800 })
            wait(20)
            const pill = root.all(host.eventCard, c => c.objectName === "eventWayPill")[0]
            verify(pill !== undefined && pill.visible, "the way's pill on a journey")
            compare(pill.word, "journey-way-bus")
            verify(!pill.faint)
            mock.calls = []
            pill.clicked()
            wait(20)
            const menu = host.eventCard.wayMenu
            verify(menu !== null && menu.visible && menu.objectName === "eventWayMenu", "its six ways")
            compare(root.all(menu.contentItem, c => typeof c.objectName === "string" && c.objectName.startsWith("eventWay:")).filter((c, i, a) => a.indexOf(c) === i).length, 6)
            verify(root.find(menu.contentItem, "eventWay:bus").checked, "the way said, ticked")
            root.find(menu.contentItem, "eventWay:train").triggered()
            compare(JSON.stringify(mock.calls.filter(c => c.what === "setJourneyWay")), JSON.stringify([{ what: "setJourneyWay", key: "/c/bus.ics", way: "train" }]))
            compare(pill.word, "journey-way-train", "shown at once")
            const offered = shown => {
                root.find(shown, "eventAddDetail").clicked()
                wait(20)
                const made = root.all(shown, c => c.objectName === "eventMoreMenu")[0]
                return root.all(made.contentItem, c => c.objectName === "eventCardJourneyFor")[0]
            }
            verify(!offered(host.eventCard).offered, "a journey is no journey's journey")
            // An appointment with no journey of its own.
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            verify(root.all(host.eventCard, c => c.objectName === "eventWayPill" && c.visible).length === 0, "no way on an event that is no journey")
            const item = offered(host.eventCard)
            verify(item.offered)
            compare(item.text, "journey-for")
            mock.calls = []
            item.triggered()
            wait(20)
            const targets = host.eventCard.journeyForMenu
            verify(targets !== null && targets.visible && targets.objectName === "eventJourneyForMenu")
            verify(!root.find(targets.contentItem, "eventJourneyForNone").visible)
            const lunch = root.find(targets.contentItem, "eventJourneyFor:/c/lunch.ics")
            compare(lunch.text, "12:00 – 13:00  Lunch")
            lunch.triggered()
            compare(JSON.stringify(mock.calls.filter(c => c.what === "tieJourney")), JSON.stringify([{ what: "tieJourney", key: "/c/dentist.ics", target: "/c/lunch.ics" }]))
            // An event with journeys of its own takes none for another.
            mock.withLegs = true
            const fresh = makeHost()
            fresh.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            verify(!offered(fresh.eventCard).offered, "it has journeys")
            mock.withLegs = false
        }

        // Journeys J5: « Qui conduit » on a journey by car; someone else's answer said in a word,
        // « L'inviter… » when they cannot see it, the stuck line of a journey with a guest; a drive
        // asked of the person answered from the card; nothing of it on a bus.
        function test_who_drives_a_journey() {
            const host = makeHost()
            host.show({ kind: "leg", srcKey: "/c/car.ics", srcStart: 3999997800 })
            wait(20)
            const row = root.all(host.eventCard, c => c.objectName === "eventDriver")[0]
            verify(row !== undefined && row.visible)
            compare(row.title, "journey-driver")
            compare(row.people.map(p => p.address).join(), "sam@example.org")
            const state = root.all(host.eventCard, c => c.objectName === "eventDriverState")[0]
            verify(state.visible)
            verify(root.all(state, c => c.text === "journey-driver-asked:Sam").length >= 1)
            const invite = root.all(host.eventCard, c => c.objectName === "eventDriverInvite")[0]
            verify(invite.visible, "they cannot see it: invited by the person's press")
            verify(root.all(host.eventCard, c => c.objectName === "eventJourneyStuck" && c.visible).length >= 1, "the stuck line said")
            mock.calls = []
            row.changed([])
            compare(JSON.stringify(mock.calls.filter(c => c.what === "setJourneyDriver")), JSON.stringify([{ what: "setJourneyDriver", key: "/c/car.ics", name: "", address: "" }]), "the person drives")
            host.show({ kind: "leg", srcKey: "/c/ride.ics", srcStart: 3999997800 })
            wait(20)
            const asked = root.all(host.eventCard, c => c.objectName === "eventDriveAsked")[0]
            verify(asked.visible)
            mock.calls = []
            root.all(host.eventCard, c => c.objectName === "eventDriveYes")[0].clicked()
            compare(JSON.stringify(mock.calls.filter(c => c.what === "answerDrive")), JSON.stringify([{ what: "answerDrive", key: "/c/ride.ics", yes: true }]))
            host.show({ kind: "leg", srcKey: "/c/bus.ics", srcStart: 3999997800 })
            wait(20)
            verify(root.all(host.eventCard, c => c.objectName === "eventDriver" && c.visible).length === 0, "a bus has no driver to say")
        }

        // The way back (review of ab7daa4, M1): what an appointment over set aside by itself is
        // listed on its card, each with Bring back, which asks for it by its own UID.
        function test_what_an_appointment_set_aside_comes_back() {
            mock.withAside = true
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            const back = root.all(host.eventCard, c => c.objectName === "eventCardBringBack" && c.visible)
            verify(back.length >= 1, "Bring back offered")
            verify(root.all(host.eventCard, c => c.text === "Send the prescription" && c.visible).length >= 1)
            back[0].clicked()
            compare(mock.calls.filter(c => c.what === "bringBack").map(c => c.uid).join(" "), "early")
        }

        // The way back that needs no card (review of 4d7bab4, later 8): a task set aside by an
        // appointment over, listed with the done tasks, says so and brings itself back; a task
        // done, or one you only read, offers nothing.
        function test_a_task_set_aside_comes_back_from_the_done_tasks() {
            const task = { uid: "early", title: "Find the card", status: "cancelled", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "", done_on: "", read_only: false, has_steps: false, set_aside: "Set aside Thursday 29 October, its appointment over" }
            const row = createTemporaryObject(taskRowComponent, root, { task: task, width: 600 })
            const back = root.find(row, "taskRowBringBack")
            verify(back.visible, "Bring back offered")
            verify(root.all(row, c => c.text === task.set_aside && c.visible).length >= 1, "said so")
            const before = mock.calls.length
            back.clicked()
            compare(mock.calls.slice(before).filter(c => c.what === "bringBack").map(c => c.uid).join(" "), "early")
            // Review 98 R98-4: rows given their list's acts ask through them, all of them through
            // the same one, never one of their own; its answer said even once the row is gone.
            const asks = []
            const listActs = { act: (name, args, door, then) => asks.push({ what: name + " " + args.uid, then: then }) }
            const one = createTemporaryObject(taskRowComponent, root, { task: task, width: 600, actsOff: listActs })
            const two = createTemporaryObject(taskRowComponent, root, { task: Object.assign({}, task, { uid: "later" }), width: 600, actsOff: listActs })
            const asked = mock.calls.length
            root.find(one, "taskRowBringBack").clicked()
            root.find(two, "taskRowBringBack").clicked()
            compare(asks.map(a => a.what), ["bring-back early", "bring-back later"], "through the list's one")
            compare(mock.calls.length, asked, "no door of its own")
            one.destroy()
            wait(20)
            mock.status = ""
            asks[0].then({ error: "Not brought back." })
            compare(mock.status, "Not brought back.", "said after its row went")
            mock.status = ""
            const done = createTemporaryObject(taskRowComponent, root, { task: Object.assign({}, task, { status: "completed", set_aside: "", done_on: "Done Thursday 29 October" }), width: 600 })
            verify(!root.find(done, "taskRowBringBack"), "done: nothing to bring back, nothing made")
            const read = createTemporaryObject(taskRowComponent, root, { task: Object.assign({}, task, { read_only: true }), width: 600 })
            verify(!root.find(read, "taskRowBringBack").visible, "read only: nothing")
        }

        // A task's row is never wider than a phone (LB, item 3): its words, a long
        // title and a long line of details, are cut or wrapped within its width.
        function test_a_task_row_fits_a_phone() {
            const long = "Prepare the documents for the housing office, the receipts of the year and the forms they asked for"
            const task = { uid: "wide", title: long, status: "needs-action", due: "Due Friday 6 November, before the office closes", estimate: "About 2 h 30", steps: "3 steps of 5", waits: "Waits for the bank's statement", stopped: "", list: "local/tasks", done_on: "", read_only: false, has_steps: false }
            // A long title of one word after another (the demo's French one), the steps' rows too.
            const french = Object.assign({}, task, { title: "Rédiger un devis pour la Coopérative des Ateliers du Rhône et l’envoyer avant vendredi" })
            for (const shown of [task, french]) {
                for (const compact of [true, false]) {
                    const row = createTemporaryObject(taskRowComponent, root, { task: shown, width: 396, compact: compact })
                    verify(row.implicitWidth <= 396 && row.contentItem.implicitWidth <= 396, (compact ? "compact: " : "wide: ") + row.implicitWidth + " " + row.contentItem.implicitWidth)
                    // No row inside it wider than the screen either: the grabber's WIDE check.
                    const wide = root.all(row, c => String(c).indexOf("RowLayout") >= 0 && c.visible && c.implicitWidth > 396)
                    compare(wide.length, 0, "a row inside, at " + wide.map(c => Math.round(c.implicitWidth)).join(", "))
                }
            }
        }

        // The card's appointment line wraps within a phone's width, never widens the card.
        function test_the_appointment_line_fits_a_phone() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t3" })
            wait(50)
            const line = root.find(host.taskPanel, "taskAppointment")
            verify(line && line.visible, "the appointment's line")
            line.text = "Its appointment: Dr Varga: check-up and the forms for the housing office, on Tuesday 10 November at 14:00"
            wait(20)
            verify(line.parent.implicitWidth <= 396, "its row: " + Math.round(line.parent.implicitWidth))
        }

        // The fold (composed tasks §7.2): a task with steps is one row in List and Board, its line
        // its appointment's time and its next step, never a count; its arrow opens its steps; the
        // Gantt's bar has its own; a view that does not fold makes no arrow.
        function test_a_task_with_steps_folds_into_one_row() {
            const task = { uid: "prep", title: "Going to the doctor", status: "needs-action", due: "", estimate: "", steps: "2 of 3 steps left", waits: "", stopped: "", list: "", done_on: "", read_only: false, has_steps: true, folded: true, fold_line: "Mon 5 Jan 14:00 · next: Brush teeth" }
            const row = createTemporaryObject(taskRowComponent, root, { task: task, width: 600, folds: true })
            const folded = []
            row.fold.connect((uid, open) => folded.push(uid + " " + open))
            const arrow = root.find(row, "taskRowFold")
            verify(arrow && arrow.visible, "its arrow")
            compare(arrow.text, "▸")
            verify(root.all(row, c => c.text === task.fold_line && c.visible).length >= 1, "its line")
            verify(root.all(row, c => typeof c.text === "string" && c.text.indexOf("steps left") >= 0 && c.visible).length === 0, "no count")
            arrow.clicked()
            compare(folded.join(","), "prep true")
            const plain = createTemporaryObject(taskRowComponent, root, { task: task, width: 600 })
            verify(!root.find(plain, "taskRowFold"), "a view that does not fold: no arrow")
            const bars = createTemporaryObject(timelineComponent, root, { width: 800, height: 300, timeline: { days: [{ date: "2099-01-05", day: "5", weekday: "Mon", month: "January 2099", rest: false }], rows: [{ uid: "prep", key: "", title: "Going to the doctor", depth: 0, start: 0, length: 1, due: null, tight: false, column: "ready", has_steps: true, folded: true, color: null, detail: "" }], note: "" } })
            const opened = []
            bars.fold.connect((uid, open) => opened.push(uid + " " + open))
            wait(20)
            const barArrow = root.find(bars, "timelineFold")
            verify(barArrow, "the bar's arrow")
            barArrow.clicked()
            compare(opened.join(","), "prep true")
        }

        // In the full list (batch edits, 8 November 2026): Ctrl with a click picks the row,
        // Shift every row from the last one picked, neither opens it; a plain click opens it;
        // a view that picks nothing opens it whatever the keys.
        function test_a_task_row_is_picked_with_ctrl_or_shift() {
            const task = { uid: "form", title: "Fill the form", status: "needs-action", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "", done_on: "", read_only: false, has_steps: false }
            const row = createTemporaryObject(taskRowComponent, root, { task: task, width: 600, pickable: true })
            const said = []
            row.pick.connect((uid, range) => said.push("pick " + uid + " " + range))
            row.open.connect(uid => said.push("open " + uid))
            waitForRendering(row)
            mouseClick(row, 300, 10, Qt.LeftButton, Qt.ControlModifier)
            mouseClick(row, 300, 10, Qt.LeftButton, Qt.ShiftModifier)
            mouseClick(row, 300, 10)
            compare(said.join(","), "pick form false,pick form true,open form")
            const plain = createTemporaryObject(taskRowComponent, root, { task: task, width: 600 })
            const opened = []
            plain.open.connect(uid => opened.push(uid))
            plain.pick.connect(uid => opened.push("picked"))
            waitForRendering(plain)
            mouseClick(plain, 300, 10, Qt.LeftButton, Qt.ControlModifier)
            compare(opened.join(","), "form")
        }

        // Select on in the full list (10 November 2026): a box before the row in place of
        // its circle, a plain click or a tap on the row or on the box picks it, never opens
        // it; the box follows the selection; a row that picks nothing has no box.
        function test_a_task_row_is_picked_by_its_box_while_selecting() {
            const task = { uid: "form", title: "Fill the form", status: "needs-action", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "", done_on: "", read_only: false, has_steps: false }
            const row = createTemporaryObject(taskRowComponent, root, { task: task, width: 600, pickable: true, selecting: true })
            const said = []
            row.pick.connect((uid, range) => said.push("pick " + uid + " " + range))
            row.open.connect(uid => said.push("open " + uid))
            waitForRendering(row)
            const box = root.find(row, "taskRowPick")
            verify(box && box.visible, "its box")
            compare(box.checked, false)
            compare(box.Accessible.name, "Fill the form", "named by its task")
            verify(root.all(row, c => c.Accessible.name === "task-mark-done" && c.visible).length === 0, "no circle beside the box")
            mouseClick(row, 300, 10)
            mouseClick(box)
            compare(said.join(","), "pick form false,pick form false")
            compare(box.checked, false, "the box asks; the list picks")
            row.picked = true
            compare(box.checked, true, "ticked while picked")
            row.selecting = false
            waitForRendering(row)
            verify(!root.find(row, "taskRowPick") || !root.find(row, "taskRowPick").visible, "Select off: no box")
            mouseClick(row, 300, 10)
            compare(said[said.length - 1], "open form", "Select off: a click opens it")
            const plain = createTemporaryObject(taskRowComponent, root, { task: task, width: 600, selecting: true })
            waitForRendering(plain)
            verify(!root.find(plain, "taskRowPick"), "a view that picks nothing: no box")
        }

        // The tasks tied to this time of a repeating event, listed on its card and opened by a tap.
        function test_an_event_s_card_lists_what_comes_before_this_time() {
            const host = makeHost()
            mock.withToDo = true
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            const rows = root.all(host.eventCard, c => c.objectName === "eventCardToDoBefore" && c.visible)
            mock.withToDo = false
            // Each once: those tied to this time first, then its preparation's steps.
            compare(rows.filter((l, i, all) => all.indexOf(l) === i).map(l => l.text), ["Bring the slides", "Find the card"])
            verify(root.all(host.eventCard, c => c.text === "appointment-to-do-before" && c.visible).length > 0, "under its heading")
        }

        function test_an_appointment_s_part_f() {
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            const card = host.eventCard
            compare(root.find(card, "eventCardLeave").text, "Leave at 08:45 · Next: Find the card")
            const bring = root.all(card, c => c.objectName === "eventCardBring")
            compare(bring.length, 1)
            bring[0].toggle()
            bring[0].toggled()
            const ticked = mock.calls.filter(c => c.what === "tickItem")
            compare(ticked.length, 1, JSON.stringify(mock.calls))
            compare([ticked[0].kind, ticked[0].key, ticked[0].line, ticked[0].state, ticked[0].words].join(" "), "task prep 3 done Carte Vitale")
            verify(bring[0].checked, "the box shows the tick at once, nothing read again")
            compare(root.find(card, "eventCardAccept"), null, "no invitation in the mail: nothing made")
            // A meeting with others whose invitation is in the mail: Answer… shows, and sends
            // your answer to that message (review of part 4, later 12).
            host.show({ kind: "event", srcKey: "/c/board.ics", srcStart: 4000172800 })
            wait(20)
            verify(root.find(host.eventCard, "eventCardAccept").visible && root.find(host.eventCard, "eventCardDecline").visible, "its invitation in the mail")
            root.find(host.eventCard, "eventCardAccept").clicked()
            const answered = mock.calls.filter(c => c.what === "answerInvitation")
            compare(answered.length, 1, JSON.stringify(mock.calls))
            compare([answered[0].key, answered[0].answer].join(" "), "/mail/board.eml accepted")
            // Answered: what it is, and the three again.
            root.find(host.eventCard, "eventCardAnswer").clicked()
            wait(20)
            root.find(host.eventCard, "eventCardMore").clicked()
            wait(20)
            // Its invitation (the unified mailbox's part 2): the message, through the window's
            // one opener, by the event's UID as the mail's index knows it, the card's file a hint.
            const its = root.all(root.all(host.eventCard, c => c.objectName === "eventCardMenu")[0].contentItem, c => c.objectName === "eventCardInvitation")[0]
            verify(its.visible, "its invitation to open")
            shell.opened = []
            its.triggered()
            compare(JSON.stringify(shell.opened), JSON.stringify([{ kind: "openMail", ref: { invitation: "board", organizer: "chair@example.org", file: "/mail/board.eml" } }]))
        }

        // The objects a card keeps alive (Later 9 of the review of 3a2fbd4): the
        // host with an appointment's card open, then a meal's, within the counts
        // measured on 28 October 2026 and a tenth more.
        // Every card closes by its ✕ at its top right (CardClose.qml), with no Close
        // with words left at its foot; a card with no action of its own (a call's)
        // has no foot, its body down to the card's bottom; on a computer and a phone.
        function test_every_card_closes_by_its_cross_at_its_top_right() {
            for (const compact of [false, true]) {
                shell.compact = compact
                try {
                    const host = makeHost()
                    host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
                    wait(20)
                    compare(CardCheck.problems(host.eventCard, { windowBack: compact }), [], "an appointment's card, compact " + compact)
                    host.show({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
                    wait(20)
                    compare(CardCheck.problems(host.needCard, { windowBack: compact }), [], "a meal's card, compact " + compact)
                    host.show({ kind: "dated", datedKind: "letter", srcKey: "caf-1" })
                    wait(20)
                    compare(CardCheck.problems(host.datedCard, { windowBack: compact }), [], "a date asked's card, compact " + compact)
                    host.show({ kind: "call", srcKey: "sioul:call/phone-1:1793000000000-in" })
                    const call = root.all(host, c => c.objectName === "callCard")[0]
                    tryVerify(() => call !== undefined && call.there)
                    wait(20)
                    compare(root.find(call, "cardActions").height, 0, "a call's card has no actions of its own")
                    // Its body reaches the links toolbar, fixed at its bottom (the light cards).
                    const toolbar = root.find(call, "cardToolbar")
                    verify(toolbar.visible, "the links toolbar")
                    compare(CardCheck.problems(call, { body: root.find(call, "cardBody"), slack: 40 + toolbar.height, windowBack: compact }), [], "a call's card, compact " + compact)
                    host.show({ kind: "step", owner: "t1" })
                    wait(50)
                    compare(CardCheck.problems(host.taskPanel, { windowBack: compact }), [], "a task's card, compact " + compact)
                    // Its notes written in place: its « ‹ » at the top still.
                    host.taskPanel.editing = true
                    wait(20)
                    compare(CardCheck.problems(host.taskPanel, { windowBack: compact }), [], "a task's notes written, compact " + compact)
                    host.taskPanel.editing = false
                    // Opened from another card (review 38 R38-7): « ‹ Dentist » on a computer, none beside
                    // the window's « ‹ » on a phone, where the window's goes back to the card it came from.
                    host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
                    tryVerify(() => host.eventCard !== null && host.eventCard.there && host.ref.title === "Dentist")
                    host.follow({ kind: "step", owner: "t1" })
                    wait(50)
                    compare(host.taskPanel.backTitle !== "", true, "opened from the appointment")
                    compare(root.find(host.taskPanel, "barBack").visible, !compact, "its own « ‹ » on a computer alone")
                    compare(CardCheck.problems(host.taskPanel, { windowBack: compact }), [], "a task opened from a card, compact " + compact)
                    host.show({ kind: "step", owner: "t1" })
                    wait(50)
                    // The cards' one frame (event card, step 1): no « ‹ Tâches », its type's mark and ✕ last.
                    verify(!root.find(host.taskPanel, "barBack").visible, "no « ‹ » when opened from the page")
                    verify(root.find(host.taskPanel, "cardType").visible, "the type's mark")
                    root.find(host.taskPanel, "cardClose").clicked()
                    verify(!host.open, "✕ closes the card")
                } finally {
                    shell.compact = false
                }
            }
        }

        // The light cards' budget (15 December 2026), on a
        // phone of 412 by 891 points: what each card costs in room and in steps.
        function phoneHost() {
            shell.compact = true
            testTheme.compact = true
            const host = createTemporaryObject(hostComponent, root, { width: 412, height: 891 })
            waitForRendering(host)
            return host
        }

        function leavePhone() {
            shell.compact = false
            testTheme.compact = false
        }

        // The fields that take typing, shown on the card itself (not its menus).
        function fields(item) {
            return root.all(item, c => c.visible === true && c.cursorPosition !== undefined && c.readOnly === false && typeof c.forceActiveFocus === "function" && c.selectByMouse !== undefined)
        }

        // A new task: one field to fill, in view above a phone's keyboard (about 300 points).
        function test_a_new_task_is_one_field_above_the_keyboard() {
            const host = phoneHost()
            try {
                compare(host.startNewTask(null), "")
                wait(30)
                const panel = host.taskPanel
                const typed = cards.fields(panel)
                compare(typed.length, 1, "one field: " + typed.map(f => f.objectName).join(", "))
                compare(typed[0].objectName, "taskTitle")
                const bottom = typed[0].mapToItem(host, 0, typed[0].height).y
                verify(bottom < host.height - 300, "the line ends at " + bottom + ", above the keyboard")
                verify(root.find(panel, "taskPills").visible, "its pills under it")
                // The links' bar from the first second (creation design §2): « Lier à… » holds,
                // « Ajouter » waits for a title, « Supprimer » greyed.
                const bar = root.find(panel, "thingActions")
                verify(bar.visible && bar.holding, "the links' bar while it is made")
                verify(bar.button("link").enabled && !bar.button("add").enabled && bar.button("delete").greyed)
            } finally {
                leavePhone()
            }
        }

        // A new task's ties chosen before its title (« Lier à… », creation design §2): held on
        // the card, counted by « Liens », written with the task in its one write (`ties` beside
        // its fields); none held, none sent; a new line starts with none.
        function test_a_tie_chosen_before_the_title_is_made_with_the_task() {
            const host = makeHost()
            compare(host.startNewTask(null), "")
            wait(30)
            const panel = host.taskPanel
            const bar = root.find(panel, "thingActions")
            verify(bar.visible && bar.holding)
            compare(bar.button("ties").shown, 0)
            panel.holdTie({ uri: "sioul:project/garden", title: "Garden", kind: "project" })
            panel.holdTie({ uri: "sioul:note/plan.md", title: "Plan", kind: "note" })
            panel.holdTie({ uri: "sioul:project/garden", title: "Garden", kind: "project" })
            compare(bar.button("ties").shown, 2, "« Liens » counts what is held, each once")
            mock.calls = []
            root.find(panel, "taskTitle").text = "Order the seeds"
            panel.make()
            const made = mock.calls.filter(c => c.what === "saveTask")
            compare(made.length, 1)
            compare(JSON.stringify(made[0].edit.ties), JSON.stringify(["sioul:project/garden", "sioul:note/plan.md"]))
            verify(!bar.holding, "made: a card like any other")
            compare(host.startNewTask(null), "")
            wait(30)
            compare(panel.heldTies.length, 0, "a new line holds nothing")
            mock.calls = []
            root.find(panel, "taskTitle").text = "Water the beds"
            panel.make()
            verify(mock.calls.filter(c => c.what === "saveTask")[0].edit.ties === undefined, "none held: none sent")
        }

        // « Étape d'une autre tâche » on a new task (creation design §2): the bigger task held as
        // its parent until it is made, × lets it go; written with the task.
        function test_a_new_task_takes_its_bigger_task() {
            const host = makeHost()
            compare(host.startNewTask(null), "")
            wait(30)
            const panel = host.taskPanel
            verify(panel.offers("stepOf"), "offered on a new task")
            panel.holdStepOf("t1", "Write to the bank")
            verify(!panel.offers("stepOf"))
            compare(root.find(panel, "taskStepOfLink").text, "task-step-of:Write to the bank")
            verify(root.find(panel, "taskMakeOwn").visible, "× on a new task too")
            mock.calls = []
            root.find(panel, "taskTitle").text = "Find the letter"
            panel.make()
            compare(mock.calls.filter(c => c.what === "saveTask")[0].edit.parent, "t1")
        }

        // A card read: the top bar with its three buttons and their words, the title and the
        // links toolbar in sight at every scroll position; the description has at least 630
        // points at opening; the sixtieth box can be reached; the time spent follows the title
        // and hides once the card scrolls; a tick never moves the scroll.
        function test_a_card_read_keeps_its_bars_and_title_in_sight() {
            const host = phoneHost()
            try {
                host.show({ kind: "step", owner: "t60" })
                wait(50)
                const panel = host.taskPanel
                const bar = root.find(panel, "taskTopBar")
                const titleBlock = root.find(panel, "taskTitleBlock")
                const toolbar = root.find(panel, "thingActions")
                const flick = root.find(panel, "taskScroll")
                verify(toolbar.visible, "the links toolbar")
                for (const name of ["taskStart", "taskDone", "taskPutOff"]) {
                    const button = root.find(bar, name)
                    verify(button.visible, name)
                    compare(button.display, AbstractButton.TextBesideIcon, name + " keeps its words")
                    verify(button.mapToItem(host, button.width, 0).x <= host.width + 0.5, name + " within the phone's width")
                }
                verify(toolbar.iconsOnly, "a phone: icons alone in the toolbar")
                compare(panel.spentShown, "12 min spent", "the time spent after the title")
                // The description, from its top to the toolbar: at least 630 points at opening.
                const notes = root.find(panel, "taskNotes")
                const room = toolbar.mapToItem(host, 0, 0).y - notes.mapToItem(host, 0, 0).y
                verify(room >= 630, "the description has " + room + " points at opening")
                // Self-care or chore unsaid: no pill on a phone, where it wrapped its row (15g).
                verify(!root.find(panel, "taskMeaning").visible, "no care pill while unsaid on a phone")
                const max = flick.contentHeight - flick.height
                verify(max > 0, "sixty boxes: it scrolls")
                for (const at of [0, max / 3, max / 2, max]) {
                    flick.contentY = at
                    // Laid again once drawn: the title takes its scrolled height in the next frame.
                    waitForRendering(host)
                    const top = bar.mapToItem(host, 0, 0).y
                    verify(top >= -0.5 && top < 10, "the top bar at the top: " + top)
                    const t = titleBlock.mapToItem(host, 0, 0).y
                    verify(t >= bar.height - 0.5 && t + titleBlock.height <= flick.mapToItem(host, 0, 0).y + 0.5, "the title under the bar, over the scroll: " + t + " + " + titleBlock.height + " over " + flick.mapToItem(host, 0, 0).y + " at " + at)
                    verify(toolbar.mapToItem(host, 0, toolbar.height).y <= host.height + 0.5, "the toolbar within the card at " + at)
                    verify(toolbar.visible)
                }
                verify(panel.scrolled && panel.spentShown === "", "scrolled: the time spent hidden")
                // The sixtieth box reached: the description's end in the scrolled view.
                const end = notes.mapToItem(flick, 0, notes.height).y
                verify(end <= flick.height + 0.5, "the last box at " + end + " in a view of " + flick.height)
                // A tick keeps the scroll where it is.
                const read = root.all(notes, c => c.drawn !== undefined && c.tickable === true)[0]
                const before = flick.contentY
                read.follow("sioul-check:59")
                wait(20)
                compare(flick.contentY, before, "a tick never moves the scroll")
                flick.contentY = 0
                wait(10)
                compare(panel.spentShown, "12 min spent", "back at the top: said again")
            } finally {
                leavePhone()
            }
        }

        // Regression (16b, 22 December 2026: a new task's notes showed three lines, neither
        // growing with the text nor scrolling): the field grows with each line typed, and the
        // card scrolls so that the line being typed stays in sight, at a computer's size and at
        // a phone's with its keyboard up.
        function test_a_new_task_s_notes_grow_and_follow_the_typing_data() {
            return [{ tag: "computer", phone: false, height: 560 }, { tag: "phone, keyboard up", phone: true, height: 520 }]
        }
        function test_a_new_task_s_notes_grow_and_follow_the_typing(data) {
            const host = data.phone ? phoneHost() : makeHost()
            try {
                host.height = data.height
                compare(host.startNewTask(null), "")
                wait(30)
                const panel = host.taskPanel
                const title = root.find(panel, "taskTitle")
                title.forceActiveFocus()
                for (const ch of "Pack")
                    keyClick(ch)
                panel.addDetail("notes")
                wait(30)
                const field = root.find(panel, "cardNotesField")
                const flick = root.find(panel, "taskScroll")
                verify(field !== null && field.visible && field.activeFocus, "the notes' field, the cursor in it")
                const first = field.height
                for (let i = 0; i < 24; i++) {
                    keyClick(Qt.Key_A)
                    keyClick(Qt.Key_Return)
                }
                keyClick(Qt.Key_B)
                wait(60)
                compare(field.text.split("\n").length, 25)
                verify(field.height >= field.contentHeight, "the field as tall as its text: " + field.height + " for " + field.contentHeight)
                verify(field.height > first * 4, "it grew: " + first + " → " + field.height)
                // The line typed last in sight in the card's scrolling area.
                const cursor = field.mapToItem(flick, field.cursorRectangle.x, field.cursorRectangle.y)
                verify(cursor.y >= 0 && cursor.y + field.cursorRectangle.height <= flick.height + 0.5, "the cursor at " + cursor.y + " in a view of " + flick.height)
                verify(flick.contentY > 0, "the card scrolled with it")
                // And the card scrolls back to its top.
                flick.contentY = 0
                verify(flick.contentHeight > flick.height, "the card can scroll to the notes' end")
            } finally {
                leavePhone()
            }
        }

        // An ordinary task read on a phone: no scroll, three buttons with their words in the top
        // bar, the links toolbar; the title alone when nothing was spent.
        function test_an_ordinary_task_read_on_a_phone() {
            const host = phoneHost()
            try {
                host.show({ kind: "step", owner: "t62" })
                wait(50)
                const panel = host.taskPanel
                const flick = root.find(panel, "taskScroll")
                verify(flick.contentHeight <= flick.height + 1, "no scroll: " + flick.contentHeight + " in " + flick.height)
                compare(panel.spentShown, "", "nothing spent: no label")
                compare(root.find(panel, "taskTitleRead").textFormat, Text.PlainText)
                verify(root.find(panel, "thingActions").visible)
                verify(!root.find(panel, "taskList").visible, "one list only: no list pill")
                verify(root.find(panel, "taskCategory").faint, "no category: faint")
                compare(root.find(panel, "taskCategory").word, "Category")
                // On a phone the window's « ‹ » closes it: no ✕ of its own (card-unity, one way back).
                compare(CardCheck.problems(panel, { windowBack: true }), [], "one way back")
            } finally {
                leavePhone()
            }
        }

        // Put off… (the light cards; item J; TODO 15j): its four lines say what they do, for a
        // task done once and one that comes back; Not now asks for later today, Not today for
        // tomorrow, Give up for "cancelled" (said with Undo by the core).
        function test_put_off_says_what_each_line_does() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t62" })
            wait(50)
            let panel = host.taskPanel
            let menu = panel.menu("putOff")
            const means = name => root.find(menu.contentItem, name).means
            compare([means("taskNotNow"), means("taskNotToday"), means("taskDoAt"), means("taskGiveUp")], ["task-not-now-said", "task-not-today-said", "task-do-at-said", "task-give-up-said-once"])
            mock.calls = []
            root.find(menu.contentItem, "taskNotNow").triggered()
            root.find(menu.contentItem, "taskNotToday").triggered()
            root.find(menu.contentItem, "taskGiveUp").triggered()
            compare(mock.calls.map(c => c.what + " " + c.uid + (c.status ? " " + c.status : "")), ["notNow t62", "notToday t62", "setTaskStatus t62 cancelled"])
            const plainMore = panel.menu("more")
            verify(root.find(plainMore.contentItem, "taskMakeRoutine").offered && !root.find(plainMore.contentItem, "taskMakePlain").offered, "a plain task: « En faire une routine »")
            verify(!root.find(plainMore.contentItem, "taskPlayAuto").offered, "« Enchaîner les étapes » is a routine's alone")
            // A routine (chores-routines R6): its last line stops it, to be resumed; minutes spent on
            // its turn, its second line reads « Assez pour aujourd'hui » and what its undone turn does.
            host.show({ kind: "step", owner: "t61" })
            wait(50)
            panel = host.taskPanel
            menu = panel.menu("putOff")
            compare(root.find(menu.contentItem, "taskGiveUp").word, "task-stop-routine")
            compare(root.find(panel, "cardTypeIcon").iconName, "view-refresh", "a routine's mark")
            // ⋮: a routine made a plain task again; a plain task made a routine (chores-routines R6).
            const more = panel.menu("more")
            verify(root.find(more.contentItem, "taskMakePlain").offered && !root.find(more.contentItem, "taskMakeRoutine").offered)
            // Review 24 R24-17: « Enchaîner les étapes » in a routine's ⋮, written as the card's own change.
            const auto = root.find(more.contentItem, "taskPlayAuto")
            verify(auto.offered, "in a routine's ⋮")
            const changedBefore = panel.edit.play_auto === true
            auto.toggle()
            auto.triggered()
            compare(panel.edit.play_auto, !changedBefore)
            compare(means("taskGiveUp"), "task-stop-routine-said")
            compare(panel.spentShown, "8 min today")
            compare(root.find(menu.contentItem, "taskNotToday").word, "task-enough-today", "eight minutes spent on its turn")
            compare(means("taskNotToday"), "task-enough-waits")
            compare(root.find(panel, "taskWhen").word, "repeat-every-daily", "the repeat in the date's place, in words (TODO 15y)")
            // Review 23 R23-11: a routine whose grey label says its usual length, nothing worked on
            // a turn, reads « Pas aujourd'hui », and its press asks Sioul, never ends a turn done here.
            host.show({ kind: "step", owner: "t64" })
            wait(50)
            panel = host.taskPanel
            menu = panel.menu("putOff")
            compare(root.find(menu.contentItem, "taskNotToday").word, "task-not-today", "nothing worked: « Pas aujourd'hui »")
            compare(means("taskNotToday"), "task-not-today-skips")
            mock.calls = []
            root.find(menu.contentItem, "taskNotToday").triggered()
            compare(mock.calls.map(c => c.what + " " + c.uid), ["notToday t64"], "no turn written as done")
            // R7: its checklist and no step: ▶ plays its items one at a time.
            menu.close()
            const play = root.find(panel, "taskChecklistPlay")
            verify(play.visible, "▶ for a checklist")
            play.clicked()
            compare(shell.played.id, "task:t64")
            // A task with steps: Give up says it takes its open steps along (review 5).
            host.show({ kind: "step", owner: "t3" })
            wait(50)
            panel = host.taskPanel
            menu = panel.menu("putOff")
            compare(means("taskGiveUp"), "task-give-up-said-steps")
        }

        // Chores-routines §4.4 and §5.3: a routine done today shows « Refaire » alone in its bar,
        // which opens one more turn today ("again"); a turn open shows Start, Done and Put off.
        function test_a_routine_done_today_is_done_again() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t63" })
            wait(50)
            let panel = host.taskPanel
            const again = root.find(panel, "routineAgain")
            verify(again.visible, "« Refaire »")
            compare(again.text, "routine-again")
            verify(!root.find(panel, "taskStart").visible && !root.find(panel, "taskDone").visible && !root.find(panel, "taskPutOff").visible, "nothing else asked")
            mock.calls = []
            again.clicked()
            compare(mock.calls.map(c => c.what + " " + c.uid + " " + c.turn), ["setTaskTurn t63 again"])
            host.show({ kind: "step", owner: "t61" })
            wait(50)
            panel = host.taskPanel
            verify(!root.find(panel, "routineAgain").visible && root.find(panel, "taskDone").visible && root.find(panel, "taskPutOff").visible, "a turn open today")
        }

        // Its first three ties, then "and 2 others", which opens the chain; Links counts five.
        function test_a_task_s_first_three_ties() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t61" })
            wait(50)
            const panel = host.taskPanel
            const ties = root.find(panel, "taskTies")
            compare(root.all(ties, c => c.objectName === "relatedRow" && c.visible).length, 3)
            const more = root.find(ties, "relatedSeeAll")
            compare(more.text, "task-links-more")
            compare(root.find(panel, "thingActions").links, 5, "Links counts them all")
            host.show({ kind: "step", owner: "t62" })
            wait(50)
            verify(!root.find(host.taskPanel, "taskTies").visible, "no ties: nothing")
            compare(root.find(host.taskPanel, "thingActions").links, 0)
        }

        // « + Detail »: a line chosen shows its detail on the card, ready; what the task already
        // has is not offered again; its five scales are one detail.
        function test_plus_detail_adds_a_detail_where_it_is() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t62" })
            wait(50)
            const panel = host.taskPanel
            verify(!root.find(panel, "taskCostsDetail").visible, "nothing said: not on the card")
            verify(panel.offers("costs"))
            panel.addDetail("costs")
            wait(20)
            verify(root.find(panel, "taskCostsDetail").visible, "shown once chosen")
            verify(panel.costTiles !== null, "the five scales inside it")
            verify(!panel.offers("costs"), "not offered twice")
            // A length typed: « Another length… ».
            mock.calls = []
            panel.change("estimate", 35)
            compare(mock.calls.filter(c => c.what === "saveTask")[0].edit.estimate, 35)
            // Its category, typed or chosen.
            panel.setCategory("Home", 0)
            compare(mock.calls.filter(c => c.what === "saveTask").pop().edit.categories, ["Home"])
            // Several (review 11): a pill each; the one tapped changes; « No category » takes them
            // all away, said with Undo by the backend.
            panel.detail = Object.assign({}, panel.detail, { edit: Object.assign({}, panel.detail.edit, { categories: ["Home", "Garden"] }) })
            wait(10)
            compare([root.find(panel, "taskCategory").word, root.find(panel, "taskCategory:1").word].join(" "), "Home Garden")
            panel.setCategory("Yard", 1)
            compare(mock.calls.filter(c => c.what === "saveTask").pop().edit.categories, ["Home", "Yard"])
            panel.setCategory("", 0)
            const none = mock.calls.filter(c => c.what === "saveTask").pop()
            compare([JSON.stringify(none.edit.categories), none.edit.categories_undo].join(" "), "[] true")
        }

        // The plan's pace (« À ce rythme, le plan finit après… ») is no row of the card's own (no
        // notice rows on cards, the real profile's review of 24 December 2026): the date's pill in
        // warm, which says it to a screen reader, the sentence in its editor, where the date is changed.
        function test_a_date_the_plan_cannot_keep_is_said_in_its_editor() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t5" })
            tryVerify(() => host.taskPanel !== null && host.taskPanel.card !== null)
            const panel = host.taskPanel
            const said = "At this pace the plan ends after 12 November. Doing it earlier, shorter or by someone else would keep the date."
            panel.detail = Object.assign({}, panel.detail, { card: Object.assign({}, panel.detail.card, { tight: said }) })
            wait(20)
            compare(root.all(panel, k => k.visible === true && k.text === said).length, 0, "no sentence on the card")
            const pill = root.find(panel, "taskWhen")
            verify(pill.tinted, "the date's pill in warm")
            compare(pill.Accessible.description, said)
            const editor = panel.menu("when")
            editor.ask(pill)
            tryVerify(() => editor.opened)
            const line = root.find(editor.contentItem, "taskWhenTight")
            verify(line !== null && line.visible, "said in the date's editor")
            compare(line.text, said)
            verify(!root.find(editor.contentItem, "taskWhenNoTime").visible, "today gives it a time: nothing said")
            // Why today gives it no time: the same place, the pill left as it is.
            const full = "No time for it today: its hours are already taken."
            panel.detail = Object.assign({}, panel.detail, { card: Object.assign({}, panel.detail.card, { tight: "", no_time: full }) })
            wait(20)
            const why = root.find(editor.contentItem, "taskWhenNoTime")
            verify(why.visible && !line.visible, "said in the date's editor")
            compare(why.text, full)
            verify(!pill.tinted, "no warm pill for it")
            compare(pill.Accessible.description, full)
            editor.close()
        }

        // The task's and the event's cards on the cards' one geometry (card-unity, cardunity.js), at a
        // phone's 412 points and a computer's 1280: the bar from the top, the title and the body
        // `cardPadding` from each side, the links' bar edge to edge at the very bottom.
        function test_the_task_and_the_event_hold_the_one_geometry_data() {
            return [{ tag: "phone", width: 412 }, { tag: "computer", width: 1280 }]
        }
        function test_the_task_and_the_event_hold_the_one_geometry(data) {
            const phone = data.width < 600
            shell.compact = phone
            testTheme.compact = phone
            try {
                const host = createTemporaryObject(hostComponent, root, { width: data.width, height: 760 })
                waitForRendering(host)
                host.show({ kind: "step", owner: "t1" })
                tryVerify(() => host.taskPanel !== null && host.taskPanel.card !== null && root.find(host.taskPanel, "thingActions") !== null)
                const panel = host.taskPanel
                waitForRendering(host)
                // On the cards' one frame since card-unity step 8, measured by all of design §4.1.
                verify(panel instanceof CardFrame, "the task stands on CardFrame")
                const task = CardUnity.problems(panel, { bar: panel.barItem, line: panel.lineItem, title: panel.titleItem, body: panel.bodyItem, toolbar: panel.toolbarItem, close: panel.barItem.closeItem, scroll: panel.scrollItem, within: true }, testTheme)
                compare([panel.barItem.objectName, panel.lineItem.objectName, root.find(panel, "taskTitleBlock").parent === panel.titleItem, root.find(panel, "taskPills").parent === panel.bodyItem], ["taskTopBar", "taskBarLine", true, true], "the task's parts named as its tests know them, in the frame's places")
                compare(CardUnity.verdict("task, " + data.width, task, false), "")
                // One width for every kind (the real profile's review: 572 for a task, 519 for an event).
                const width = host.naturalWidth
                compare(width, panel.naturalWidth, "the task's own")
                verify(host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 }))
                compare(host.naturalWidth, width, "an event's card as wide as a task's")
                const card = host.eventCard
                tryVerify(() => card !== null && card.toolbarItem !== null)
                waitForRendering(host)
                const event = CardUnity.problems(card, { bar: card.barItem, line: card.lineItem, title: card.titleItem, body: card.bodyItem, toolbar: card.toolbarItem, close: card.barItem.closeItem, scroll: card.scrollItem, within: true }, testTheme)
                compare(CardUnity.verdict("event, " + data.width, event, false), "")
                // The shared pills (card-unity step 6): the same domain's pill on both, rows of pills
                // touching on both, a pill's words cut at the same room.
                verify(root.find(panel, "taskArea") instanceof AreaPill && root.find(card, "eventArea") instanceof AreaPill, "one domain's pill")
                verify(root.find(panel, "taskMeaning") === null || root.find(panel, "taskMeaning") instanceof MeaningPill, "one pill for self-care or chore")
                compare([root.find(panel, "taskPills").spacing, root.find(card, "eventPills").spacing], [0, 0], "rows of pills touching")
                // One part for both cards' pills (CardPills.qml): their rows, their order, the phone's one flow.
                verify(root.find(panel, "taskPills") instanceof CardPills && root.find(card, "eventPills") instanceof CardPills, "one part for the pills")
                compare(root.find(card, "eventArea").wordsWidth, root.find(panel, "taskArea").wordsWidth, "a pill's words cut alike")
                // On a phone the pills' groups flow as one, no group on a row of its own (the real
                // profile's review: about 40 points lost per card); on a computer, each its row.
                compare([root.find(panel, "taskWhen").parent.objectName, root.find(card, "eventWhen").parent.objectName], phone ? ["taskPillsFiled", "eventPillsFiled"] : ["taskPillsTime", "eventPillsTime"])
                // A meal's card on the frame too, its type's mark on its bar (the real profile's review).
                host.show({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
                tryVerify(() => host.needCard !== null && host.needCard.visible)
                const need = host.needCard
                waitForRendering(host)
                const meal = CardUnity.problems(need, { bar: need.barItem, line: need.lineItem, title: need.titleItem, body: need.bodyItem, close: need.barItem.closeItem, scroll: need.scrollItem, within: true, linesUnder: !need.light }, testTheme)
                compare(CardUnity.verdict("meal, " + data.width, meal, false), "")
                verify(root.find(need, "cardType").visible, "its type's mark")
                // « Your usual meals and naps… » opens their settings: an action, a rounded button,
                // never words to tap (the owner's rule of 22 December 2026).
                verify(root.find(need, "needCardUsual") instanceof Button, "an action: a button")
                compare(root.find(need, "cardTypeWord").text, mock.text("card-kind-meal"))
            } finally {
                testTheme.compact = false
                shell.compact = false
            }
        }

        function test_the_cards_stay_within_their_budget() {
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            const event = root.count(host)
            host.show({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
            wait(20)
            const both = root.count(host)
            // A phone's host with a meal's card, the task's card kept behind it.
            shell.compact = true
            let phone = 0
            try {
                const small = makeHost()
                small.show({ kind: "step", owner: "t1" })
                wait(50)
                small.show({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
                wait(20)
                phone = root.count(small)
            } finally {
                shell.compact = false
            }
            console.warn("sioul-objects: host with an event's card " + event + ", with a meal's too " + both + "; a phone's with a meal's and the task's kept " + phone)
            verify(event <= Math.ceil(budget.event * 1.1), "event: " + event)
            verify(both <= Math.ceil(budget.both * 1.1), "both: " + both)
            verify(phone <= Math.ceil(budget.phoneWithTask * 1.1), "phone: " + phone)
        }
    }

    QtObject {
        id: budget

        // Measured on the stand-ins above, 28 October 2026; the appointment's card
        // with part 4's Leave at, Before (one step), Bring (one group) and Answer…
        // (its menu made at its first press): 96 before them. Measured again on 5
        // November 2026 with its status, Map and Directions (its place: Rue Blanche),
        // the map itself made only once pressed: 118 before them. Measured again on
        // 6 November 2026 with its participants and Invite…, and a meal's Every day
        // and Had it: 151 and 178 before them. Again on 6 December 2026, each fold's
        // caret drawn as an icon (Caret.qml, an item more than its letter was): 179; and
        // "Add new ▾" drawn as its icon, words and caret (ThingActions.qml): 181. Again
        // on 10 December 2026 with the categories' icons and the line of what did not
        // reach its server (made only when there is one): 182; with the second round of
        // looks and the cards' names and keyboard focus (the first accessibility pass):
        // 184, and 227 with a meal's card too. The cards' one frame (16 December 2026): the
        // bar's type mark (its row, icon and word) and its spacer: 190 measured.
        // On the task card's anatomy (the event card, 18 December 2026): its two rows of pills,
        // seven or eight items each, « À faire avant » with its boxes and the notes' block: 278,
        // and 305 with a meal's card too; its editors and menus made at their first press.
        // 253 until 22 December 2026; « À faire avant » (creation design §4) adds its field's
        // and its ×'s loaders, made only where they act. 23 December 2026, « Ce qu'il faut »
        // (shared supplies B4): its loader, made only on an event that needs something, and its
        // line in « + »: 282 measured (event 257, both 282). Measured again the same day: the
        // event 282, both 309 at that commit (the note's two figures were one step behind). With
        // the side card's loader in the host and a rotation's turn made only on a turn (custody
        // phase 1): event 284, both 311. The message, the task and the note on the cards' one frame
        // (card-unity steps 8 to 10, 24 December 2026): each frame's place for a kind's own title,
        // its foot and its ties' loader, made on every card: event 305, both 345.
        readonly property int event: 305
        readonly property int both: 345
        readonly property int phoneWithTask: 677
    }
}
