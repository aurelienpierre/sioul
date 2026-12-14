// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Every object's card where you are (CardHost.qml, EventCard.qml,
// NeedCard.qml; the unified agenda, part 3), on a stand-in for Sioul that
// records what each card asks: which card a reference opens (a dose opens
// none here: its day in Health); an appointment's card read from its file,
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
            "/c/lesson.ics": { id: "event:c/lesson.ics", key: "/c/lesson.ics", uid: "lesson", start: 4000020000, end: 4000023600, all_day: false, summary: "Lesson", when: "Monday · 14:33 – 15:33", before: 0, after: 0, location: "", calendar: "Lessons", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "", marked_busy: false, busy_writable: true, busy_why: "", whose: "Kim's agenda", another_persons: true },
            "/c/dentist.ics": { id: "event:c/dentist.ics", key: "/c/dentist.ics", uid: "dentist", start: 4000000000, end: 4000003600, all_day: false, summary: "Dentist", when: "Monday · 09:00 – 10:00", before: 15, after: 0, location: "Rue Blanche", calendar: "Personal", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "", marked_busy: true, busy_writable: true },
            "/c/board.ics": { id: "event:c/board.ics", key: "/c/board.ics", uid: "board", start: 4000172800, end: 4000176400, all_day: false, summary: "Board", when: "Wednesday · 09:00 – 10:00", before: 0, after: 0, location: "", calendar: "Personal", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: true, task: "", list: "", notes: "", organizer: "chair@example.org", attendees: [], why: "", marked_busy: true, busy_writable: false },
            "/c/lea/swim.ics": { id: "event:c/lea/swim.ics", key: "/c/lea/swim.ics", uid: "swim", start: 4000010000, end: 4000013600, all_day: false, summary: "Swimming", when: "Monday · 11:46 – 12:46", before: 0, after: 0, location: "Pool", calendar: "Léa", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "",
                child: { kind: "activity", kinds: [{ id: "activity", label: "holder-kind-activity" }, { id: "dentist", label: "holder-kind-dentist" }], state: "nobody", line: "holder-line-nobody", back: "", other: "Sam", proposal: "other", why: "holder-why-custody", busy: "holder-busy", writable: true } },
            // A meeting with others, to be confirmed, at a place with its point (the event card, 5 November 2026).
            "/c/review.ics": { id: "event:c/review.ics", key: "/c/review.ics", uid: "review", start: 4000260000, end: 4000263600, all_day: false, summary: "Review", when: "Thursday · 09:00 – 10:00", before: 0, after: 0, location: "Rue Blanche", calendar: "Work", color: null, recurring: false, cancelled: false, tentative: true, read_only: false, with_others: true, task: "", list: "", notes: "", organizer: "Chair", attendees: [], why: "", status: "tentative", own_answer: "needs-action", geo: "48.880000;2.330000",
                people: [{ name: "Chair", address: "chair@example.org", answer: "", organizer: true, optional: false, contact: "", you: false }, { name: "Anne Exemple", address: "anne@example.org", answer: "accepted", organizer: false, optional: false, contact: "/contacts/anne.vcf", you: false }, { name: "bob@example.net", address: "bob@example.net", answer: "needs-action", organizer: false, optional: true, contact: "", you: false }] },
            // A weekly meeting you organize: its status and its times deleted say first who hears of it.
            "/c/planning.ics": { id: "event:c/planning.ics", key: "/c/planning.ics", uid: "planning", start: 4000346400, end: 4000350000, all_day: false, summary: "Planning", when: "Friday · 10:00 – 11:00", before: 0, after: 0, location: "", calendar: "Work", color: null, recurring: true, cancelled: false, tentative: false, read_only: false, with_others: true, organized: true, task: "", list: "", notes: "", organizer: "You", attendees: [], why: "", status: "confirmed", people: [] },
            "/c/holidays.ics": { id: "event:c/holidays.ics", key: "/c/holidays.ics", uid: "holidays", start: 4000086400, end: 4000090000, all_day: false, summary: "Town fair", when: "Tuesday · 09:00 – 10:00", before: 0, after: 0, location: "", calendar: "Holidays", color: null, recurring: false, cancelled: false, tentative: false, read_only: true, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "This calendar can only be read." },
            // An appointment of yours with notes to read and write in its card (14 December 2026).
            "/c/vet.ics": { id: "event:c/vet.ics", key: "/c/vet.ics", uid: "vet", start: 4000430000, end: 4000433600, all_day: false, summary: "Vet", when: "Saturday · 09:00 – 10:00", before: 0, after: 0, location: "Rue Basse", calendar: "Personal", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "Bring:\n- [ ] The booklet\n- [ ] The cage", organizer: "", attendees: [], why: "" }
        })

        function text(key) { return key }
        // The event card's place, status and suggestions (5 November 2026): what was asked, recorded.
        property var kept: ({})
        property var saidOnce: []
        signal placesChanged
        signal addressesSuggested(string typed, string suggested)
        function setEventStatus(key, status) { mock.calls.push({ what: "setEventStatus", key: key, status: status }); return "" }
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
        function locatePlace(location) { mock.calls.push({ what: "locatePlace", location: location }); return "" }
        function geoHandler() { return false }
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
        function clockLine(start, end, clock) { return "" }
        function textWith(key, name, value) { return mock.french && key === "wake-this-nap" ? "Réveil à la fin de cette sieste, à " + value : key + ":" + value }
        // The French sentence of a nap's alarm, the longest of the card's foot.
        property bool french: false
        function textArgs(key, args) { return key }
        // An event's time by its start (0: its next), as `agenda::event_card` reads it.
        function eventCard(key, start) {
            // One changed time of a series (its RECURRENCE-ID), and an event of a calendar free as a whole (review B7).
            if (key === "/c/choir.ics")
                return JSON.stringify({ id: "event:c/choir.ics", key: key, uid: "choir", start: 4000400000, end: 4000403600, all_day: false, summary: "Choir", when: "Friday", before: 0, after: 0, location: "", calendar: "Personal", color: null, recurring: true, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "", marked_busy: true, busy_writable: true, busy_why: "", rid: "20961005T090000Z" })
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
        // Busy or free from the card (`pim::set_event_busy`): what was asked, recorded.
        function setEventBusy(key, busy, rid) {
            mock.calls.push({ what: "setEventBusy", key: key, busy: busy, rid: rid })
            return ""
        }
        // As `remind::choices` gives them: "As usual" with its words for a free event beside.
        function reminderChoices(current) { return JSON.stringify([{ value: "", label: "event-remind-usual", free: "event-remind-usual-free" }, { value: "none", label: "event-remind-none" }]) }
        function eventPairing(key) { return "null" }
        function related(uri) {
            // A thing made from a mail: the mail, once a reading holds the thing.
            if (mock.madeFromMail.indexOf(uri) >= 0)
                return JSON.stringify(mock.madeRead ? [{ uri: mock.offer, kind: "mail", title: "Two small changes", detail: "Ana Exemple", how: uri === "sioul:task/t9" ? "Made from" : "Linked", when: "", found: true, key: "/mail/offer.eml" }] : [])
            // A call's ties: the card of whom it was with, the task it made.
            if (uri.startsWith("sioul:call/"))
                return JSON.stringify([{ uri: "sioul:contact/noa", kind: "contact", title: "Noa Linden", detail: "", how: "contact", found: true, key: "/books/noa.vcf" }, { uri: "sioul:task/sioul-call-1", kind: "task", title: "Call back Noa Linden", detail: "Tasks", how: "made", found: true, key: "/tasks/call.ics" }])
            return "[]"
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
        // An event's notes written from its card (`pim::set_event_notes`): recorded; refused when asked.
        property string refuseNotes: ""
        function setEventNotes(key, notes) {
            mock.calls.push({ what: "setEventNotes", key: key, notes: notes })
            return mock.refuseNotes
        }
        function eventToTaskLosses(key) { return "" }
        // Part F's view of an appointment: the dentist's, when to leave and its next step.
        function appointmentView(key, start) {
            // A leg's own card: what it is to its appointment (part E).
            if (key === "/c/bus.ics")
                return JSON.stringify({ uid: "bus", key: key, title: "Bus 24", line: "", before: [], more: 0, bring: [], getting_there: [], coming_back: [], steps_after: [], also: [], leg_of: { uid: "dentist", key: "/c/dentist.ics", title: "Dentist", start: 4000000000, side: "before", unconfirmed: true, line: "Before Dentist (09:00) · moves with it" } })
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
        function saveLeg(key, edit, side, timetable, step) {
            mock.calls.push({ what: "saveLeg", key: key, edit: JSON.parse(edit), side: side, timetable: timetable, step: step })
            return ""
        }
        // The steps a leg may be the time of (part 7): offered once every device keeps such a leg.
        property bool stepsOffered: false
        function legSteps(key) {
            const steps = [{ uid: "s1", title: "Take the bus" }]
            return JSON.stringify(mock.stepsOffered ? { offered: true, steps: steps, why: "" } : { offered: false, steps: [], why: "leg-step-not-yet" })
        }
        function untieLeg(key) {
            mock.calls.push({ what: "untieLeg", key: key })
            return ""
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
            return JSON.stringify({ there: false })
        }
        property string letterTask: ""
        function letterDates(id, edit) {
            mock.calls.push({ what: "letterDates", id: id, edit: JSON.parse(edit) })
            return ""
        }
        function setInvoicePaid(number, paid) {
            mock.calls.push({ what: "setInvoicePaid", number: number, paid: paid })
            return ""
        }

        // Two tasks, as `task(uid)` reads them; a task made from the form is "t9".
        function taskDetail(uid, title) {
            return { card: { title: title, status: "needs-action", read_only: false, due: "", estimate: 30, has_steps: false, spent: 0, stopped: "", tight: false, unblocks: [], waits: [], done_on: "" }, edit: { title: title, notes: "", area: "", billable: false, categories: [], demands: {}, due: "", energy: "", estimate: 30, felt: {}, kind: "", margins: { before: 0, after: 0 }, office_hours: "", office_times: [], parent: "", projects: [], repeat: "", start: "" }, steps: [], steps_total: "", waits_for: [], frees: [], sessions: [], related: [], area_tags: "", level: "", felt_on: "", ratio_line: "", pin: null, pin_minutes: 0, list: "Tasks", lists: [], parent_title: "", appointment: null, budget: null, limited: null, proposed: null, source: null, keeps_ties: false }
        }
        // A task's title as another program left it since the card opened (live refresh, `items_changed`).
        property string retitled: ""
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
            if (uid === "t3") {
                // A composed task (§7.2): its appointment, two steps, a list to tick in its notes.
                const detail = mock.taskDetail(uid, titles[uid])
                detail.card.has_steps = true
                detail.edit.notes = "Bring:\n- [ ] Health card"
                detail.edit.margins = { before: 10, after: 0 }
                detail.card.due = "Asked for Thursday 29 October"
                const step = (id, title) => ({ uid: id, title: title, status: "needs-action", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "", done_on: "", read_only: false, has_steps: false })
                detail.steps = [step("s1", "Brush teeth"), step("s2", "Check the bag")]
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
        // The form's dates refused, as `work::save` says it.
        property bool refuseDates: false
        // Task t10 follows its office's hours (ticked "Needs an open office").
        property bool followed: false
        function saveTask(uid, edit, list) {
            mock.calls.push({ what: "saveTask", uid: uid, edit: JSON.parse(edit) })
            if (mock.refuseDates)
                return JSON.stringify({ error: "task-due-before-start" })
            return JSON.stringify(uid === "" ? { uid: "t9" } : {})
        }
        // Written apart (`taskwrites`): recorded as the saves were.
        function saveTaskApart(uid, edit) {
            mock.calls.push({ what: "saveTask", uid: uid, edit: JSON.parse(edit) })
        }
        function makeTask(edit, list) {
            mock.calls.push({ what: "saveTask", uid: "", edit: JSON.parse(edit) })
            return JSON.stringify({ uid: "t9" })
        }
        function retryTaskSave(uid) { mock.calls.push({ what: "retryTaskSave", uid: uid }) }
        function setAsideTaskSave(uid) { mock.calls.push({ what: "setAsideTaskSave", uid: uid }) }
        function taskDatesRefusal(start, due) { return mock.refuseDates ? "task-due-before-start" : "" }
        // The writes under way or failed, by UID (`taskSaves`): "" when none.
        property string taskSaves: ""
        function searchTasks(text) { return "[]" }
        function setSuppliesUsed(uid, uses) {
            mock.calls.push({ what: "setSuppliesUsed", uid: uid, uses: JSON.parse(uses) })
            return ""
        }
        function descriptionHtml(markdown, tickable) { return "<p>" + markdown + "</p>" }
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
        function attachToEvent(uid, key, rid) {
            mock.calls.push({ what: "attachToEvent", uid: uid, key: key, rid: rid })
            return ""
        }
        function textCounted(key, n) { return key }
        function focusStart(uid, minutes) {}
    }

    // The window, as the cards see it.
    QtObject {
        id: shell

        property bool compact: false
        property var opened: []
        readonly property var sioulLocale: Qt.locale("en_GB")
        property int agendaAsked: 0
        function openThing(item, fromCard) { shell.opened.push(item) }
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

    // A field of the page, outside any card: its own Ctrl+Enter (a reply's Send) stays its own.
    TextField {
        id: outsideField

        x: 600
        y: 10
        width: 200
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
            mock.calls = []
            mock.status = ""
            mock.refuseNotes = ""
            mock.past = false
            mock.ahead = false
            mock.rings = false
            mock.french = false
            mock.saidOnce = []
            mock.kept = {}
            shell.opened = []
            keeper.forms = {}
        }

        function makeHost() {
            const host = createTemporaryObject(hostComponent, root, { width: 520, height: 760 })
            waitForRendering(host)
            return host
        }

        // Each reference opens its kind's card; a dose none here (its day in Health, where its medicine is named).
        function test_a_reference_opens_its_kind_s_card() {
            const host = makeHost()
            compare(host.cardOf({ kind: "event" }), "event")
            compare(host.cardOf({ kind: "block", owner: "" }), "event", "a block of a task not known here: its event")
            compare(host.cardOf({ kind: "block", owner: "t1" }), "task", "a block opens its task")
            compare(host.cardOf({ kind: "step", owner: "t1" }), "task")
            compare(host.cardOf({ kind: "done", owner: "t1" }), "task")
            compare(host.cardOf({ kind: "meal" }), "need")
            compare(host.cardOf({ kind: "night" }), "need")
            compare(host.cardOf({ kind: "dose" }), "")
            verify(!host.show({ kind: "dose", srcKey: "lumiel@1" }), "no dose card")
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
            verify(root.find(card, "cardEditSwitch").visible, "Edit offered: the card itself, an event of yours alone")
            verify(!root.find(card, "cardWhy").visible)
            compare(card.stateLine, "agenda-kept", "the time kept before it, said")
            // Edit turns the card to editing; its form opens from there, read by its own key.
            mouseClick(root.find(card, "cardEditSwitch"))
            verify(card.editing)
            const more = root.find(card, "cardNotesMore")
            verify(more !== null && more.visible, "the time, the place and the rest, one press away")
            more.clicked()
            verify(!card.editing, "back to reading as its form opens")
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
            verify(!root.find(host.eventCard, "cardEdit").visible)
            const why = root.find(host.eventCard, "cardWhy")
            verify(why.visible)
            compare(why.text, "This calendar can only be read.")
            verify(!root.find(host.eventCard, "eventCardDelete").visible)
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
            const row = root.find(host.eventCard, "eventCategories")
            verify(row !== null && row.visible, "its categories shown")
            const chips = root.all(row, c => c.objectName === "tagChip")
            compare(chips.map(c => c.name), ["Health", "Errands"])
            compare(chips[0].iconName, "love", "the look given: its icon")
            compare(chips[1].iconName, "", "no look: its name alone")
            verify(root.all(chips[0], c => c.objectName === "tagIcon")[0].visible)
            // No categories: nothing made.
            host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            wait(20)
            const none = root.find(host.eventCard, "eventCategories")
            verify(none === null || !none.visible)
            testTheme.tagLooks = ({})
        }

        // A meeting you organize: its status offered, who hears of it said first, set on Save
        // alone; a time of it deleted asks which, then says who hears of it, then goes.
        function test_a_meeting_you_organize_says_first_who_hears_of_it() {
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/planning.ics", srcStart: 4000346400 })
            wait(20)
            const card = host.eventCard
            verify(root.find(card, "eventCardStatus").visible, "yours to change, through its door")
            mock.calls = []
            card.setStatus("cancelled")
            wait(20)
            compare(mock.calls.filter(c => c.what === "setEventStatus").length, 0, "asked first")
            const asked = root.all(card, c => typeof c.now === "function" && c.item && c.item.objectName === "eventCardStatusTells")[0].item
            verify(asked.opened)
            asked.confirmed()
            asked.close()
            compare(JSON.stringify(mock.calls.filter(c => c.what === "setEventStatus")), JSON.stringify([{ what: "setEventStatus", key: "/c/planning.ics", status: "cancelled" }]))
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
            verify(!root.find(host.eventCard, "eventCardInviteLine").visible, "nothing to say")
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
            verify(!root.find(host.eventCard, "eventCardInviteLine").visible, "sent: nothing more")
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
            const status = root.find(host.eventCard, "eventCardStatus")
            verify(status !== null && status.visible, "chosen here: it is yours")
            compare(status.text, "event-status-confirmed  ▾")
            status.clicked()
            wait(20)
            const later = root.all(status, c => typeof c.now === "function")[0]
            const menu = later.item
            verify(menu !== null && menu.opened)
            const tentative = root.all(menu.contentItem, c => c.objectName === "eventCardStatus-tentative")[0]
            tentative.triggered()
            const set = mock.calls.filter(c => c.what === "setEventStatus")
            compare(JSON.stringify(set), JSON.stringify([{ what: "setEventStatus", key: "/c/dentist.ics", status: "tentative" }]))
            menu.close()
            // A meeting with others: said, never chosen; your answer; its people.
            host.show({ kind: "event", srcKey: "/c/review.ics", srcStart: 4000260000 })
            wait(20)
            const card = host.eventCard
            verify(!root.find(card, "eventCardStatus").visible, "its organizer's to change")
            const words = root.all(card, c => typeof c.text === "string" && c.visible).map(c => c.text)
            verify(words.indexOf("event-status-tentative") >= 0, JSON.stringify(words))
            verify(words.indexOf("event-you-needs-action") >= 0)
            const people = root.all(card, c => c.objectName === "eventCardPerson").map(c => c.text)
            compare(people, ["Chair  ·  event-organizer-role", "Anne Exemple  ·  answer-accepted", "bob@example.net  ·  event-optional  ·  answer-needs-action"])
            const anne = root.all(card, c => c.objectName === "eventCardPerson")[1]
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
            compare(root.find(host.eventCard, "cardWhen").kind, "date")
            const place = root.find(host.eventCard, "eventCardLocation")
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
            const people = root.all(host.eventCard, c => c.objectName === "eventCardPerson")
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
            const map = root.find(card, "eventCardMap")
            verify(map.visible)
            map.clicked()
            compare(card.mapState, "asking")
            compare(JSON.stringify(mock.calls.filter(c => c.what === "locatePlace")), JSON.stringify([{ what: "locatePlace", location: "Rue Blanche" }]))
            compare(root.find(card, "eventCardMapSaid").text, "map-said map-finding", "said the first time")
            verify(!root.find(card, "eventCardMapView").active, "nothing drawn before it is known")
            mock.kept = { "Rue Blanche": { lat: 48.88, lon: 2.33 } }
            mock.placesChanged()
            compare(card.mapState, "found")
            verify(root.find(card, "eventCardMapView").active, "drawn")
            // The way there, by system.
            const point = { lat: 48.88, lon: 2.33 }
            compare(JSON.stringify(card.directionsOf(point, "Rue Blanche", "linux")), JSON.stringify({ geo: "geo:48.88,2.33?q=Rue%20Blanche", page: "https://www.openstreetmap.org/directions?to=48.88,2.33" }))
            compare(card.directionsOf(point, "Rue Blanche", "osx").page, "https://maps.apple.com/?daddr=48.88,2.33")
            compare(JSON.stringify(card.directionsOf(null, "Rue Blanche", "windows")), JSON.stringify({ geo: "geo:0,0?q=Rue%20Blanche", page: "https://www.openstreetmap.org/directions?to=Rue%20Blanche" }))
            compare(card.directionsOf(null, "Rue Blanche", "android").geo, "geo:0,0?q=Rue%20Blanche")
            // Its own GEO: no question asked, and said once only.
            mock.calls = []
            host.show({ kind: "event", srcKey: "/c/review.ics", srcStart: 4000260000 })
            wait(20)
            root.find(host.eventCard, "eventCardMap").clicked()
            compare(host.eventCard.mapState, "found")
            compare(mock.calls.filter(c => c.what === "locatePlace").length, 0)
            compare(root.find(host.eventCard, "eventCardMapSaid").text, "", "said once only")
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
            verify(root.find(host.needCard, "cardBack").visible, "‹ Dentist, on a computer")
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
            // A day gone by: as it was, said so; no Edit, no action.
            mock.past = true
            card.read()
            verify(!root.find(card, "cardEdit").visible)
            verify(root.find(card, "cardWhy").visible)
            compare(root.find(card, "cardWhy").text, "need-past")
            verify(!root.find(card, "needCardLater").visible)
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
            const busy = root.find(host.eventCard, "eventCardBusy")
            verify(busy !== null && busy.visible && busy.enabled && busy.checked, "busy, as a time is unless said free")
            busy.toggle()
            busy.toggled()
            const asked = mock.calls.filter(c => c.what === "setEventBusy")
            compare(asked.length, 1, JSON.stringify(mock.calls))
            compare(asked[0].key + " " + asked[0].busy, "/c/dentist.ics false")
            // One changed time: its RECURRENCE-ID goes with it, so that only that time changes (review B7).
            verify(host.show({ kind: "event", srcKey: "/c/choir.ics", srcStart: 4000400000 }))
            wait(20)
            mock.calls = []
            const choir = root.find(host.eventCard, "eventCardBusy")
            choir.toggle()
            choir.toggled()
            compare(mock.calls.filter(c => c.what === "setEventBusy")[0].rid, "20961005T090000Z")
            // A calendar free as a whole: greyed, saying why.
            verify(host.show({ kind: "event", srcKey: "/c/market.ics", srcStart: 4000500000 }))
            wait(20)
            const free = root.find(host.eventCard, "eventCardBusy")
            verify(free.visible && !free.enabled, "greyed")
            host.show({ kind: "event", srcKey: "/c/board.ics", srcStart: 4000172800 })
            wait(20)
            const theirs = root.find(host.eventCard, "eventCardBusy")
            verify(theirs.visible && !theirs.enabled, "a meeting with others: shown, not written")
        }

        // "As usual" says what it gives for an event that leaves you free (none), in
        // the card and in the form, while Busy is off; busy again, the usual words.
        function test_as_usual_says_none_for_a_free_event() {
            mock.remindKey = "/c/dentist.ics"
            mock.remindFree = true
            const host = makeHost()
            verify(host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 }))
            wait(20)
            const remind = root.find(host.eventCard, "eventCardRemind")
            verify(remind !== null && remind.visible)
            compare(remind.model[0].label, "event-remind-usual-free", "free: none as usual, said")
            mock.remindFree = false
            host.eventCard.readReminder()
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
            verify(card.from.indexOf("Kim's agenda") >= 0, card.from)
            const help = root.all(card, c => c.text === "busy-help")
            verify(help.length === 0 || help.every(l => !l.visible), "no word of your busy rules")
            verify(host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 }))
            wait(20)
            verify(root.all(host.eventCard, c => c.text === "busy-help" && c.visible).length === 1, "said for yours")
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

        // Busy while I work on it, on a task's panel: saved at once with the task's form.
        function test_busy_on_a_task() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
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

        // A task's supplies (docs/supplies.md): its form's section, a line changed or added
        // saved with the form; a task with none of them, and nothing kept, shows no section.
        function test_a_task_s_supplies_in_its_form() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t11" })
            wait(50)
            const panel = host.taskPanel
            verify(panel !== null && panel.uid === "t11")
            verify(!root.find(panel, "taskSupplies").visible, "its details first: the form's section waits for Edit")
            panel.editing = true
            wait(20)
            const section = root.find(panel, "taskSupplies")
            verify(section !== null && section.visible)
            verify(!root.find(panel, "taskSuppliesUsed").visible, "open: nothing used yet")
            mock.calls = []
            const quantity = root.find(section, "supplyQuantity:1")
            quantity.text = "2"
            quantity.editingFinished()
            // The rows made again from the saved form: the old ones gone first.
            wait(20)
            let saved = mock.calls.filter(c => c.what === "saveTask")
            compare(saved.length, 1, JSON.stringify(mock.calls))
            compare(JSON.stringify(saved[0].edit.supplies), JSON.stringify([{ id: "stamps", quantity: 1 }, { id: "envelopes", quantity: 2 }]))
            // Pressed as by hand (it lies below the panel's fold, where a click at its place lands elsewhere).
            root.find(root.find(panel, "taskSupplies"), "supplyRemove:0").clicked()
            saved = mock.calls.filter(c => c.what === "saveTask")
            compare(JSON.stringify(saved[saved.length - 1].edit.supplies), JSON.stringify([{ id: "envelopes", quantity: 2 }]))
            // A task read with no supplies at all (nothing kept): no section.
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            host.taskPanel.editing = true
            wait(20)
            verify(!root.find(host.taskPanel, "taskSupplies").visible)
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

        function test_the_task_s_card() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            const panel = host.taskPanel
            verify(panel !== null, "TaskPanel loaded")
            compare(panel.uid, "t1")
            panel.editing = true
            wait(20)
            const title = root.find(panel, "taskTitle")
            verify(title !== null && title.visible)
            title.forceActiveFocus()
            title.text = "Write the long letter"
            host.show({ kind: "step", owner: "t2" })
            wait(20)
            const saved = mock.calls.filter(c => c.what === "saveTask")
            compare(saved.length, 1, JSON.stringify(mock.calls))
            compare(saved[0].uid + " " + saved[0].edit.title, "t1 Write the long letter")
            compare(panel.uid, "t2")
            // A new task, from the host: made as its title is given.
            mock.calls = []
            compare(host.startNewTask(null), "")
            verify(host.ref.making)
            wait(20)
            title.text = "Book the room"
            title.editingFinished()
            compare(mock.calls.filter(c => c.what === "saveTask" && c.uid === "").length, 1, JSON.stringify(mock.calls))
            compare(host.ref.owner, "t9")
            verify(!host.ref.making)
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
            title.editingFinished()
            compare(host.ref.owner, "t9")
            const rows = () => root.all(panel, c => c.objectName === "relatedRow" && c.visible && c.modelData.uri === mock.offer)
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

        // A new task's form (the test report of 30 November 2026): its list and what it is for first,
        // above its title; what it is for preset, ticked plainly, and said why; another list
        // presets it again until it is set by hand; the boxes work before anything is saved.
        // A blank profile (no list, no hours): nothing preset, nothing said, the form works.
        function test_a_new_task_s_list_and_domain_come_first() {
            const host = makeHost()
            mock.calls = []
            compare(host.startNewTask(null), "")
            wait(20)
            const panel = host.taskPanel
            const place = root.find(panel, "taskPlace")
            const title = root.find(panel, "taskTitle")
            verify(place.visible && place.mapToItem(panel, 0, 0).y < title.mapToItem(panel, 0, 0).y, "above the title")
            compare(root.find(panel, "taskList").currentText, "Work tasks")
            verify(root.find(panel, "taskArea:work").checked && !root.find(panel, "taskArea:admin").checked, "work, preset")
            compare(root.find(panel, "taskArea:work").opacity, 1, "ticked plainly, not faded")
            verify(root.find(panel, "taskAreaPreset").visible, "said why")
            // Another list: preset again from it.
            panel.chooseList("dav/home")
            wait(20)
            compare(panel.detail.edit.area, "admin+leisure")
            // Set by hand, before anything is saved: kept when the list changes.
            const leisure = root.find(panel, "taskArea:leisure")
            verify(leisure.enabled, "a box works before the first save")
            mouseClick(leisure)
            compare(panel.detail.edit.area, "admin")
            verify(!root.find(panel, "taskAreaPreset").visible, "set by hand: no longer said preset")
            panel.chooseList("dav/work")
            wait(20)
            compare(panel.detail.edit.area, "admin", "a list chosen after keeps what was set by hand")
            compare(mock.calls.filter(c => c.what === "saveTask").length, 0, "nothing written before the title")
            // Made with them.
            title.text = "Book the room"
            title.editingFinished()
            const made = mock.calls.filter(c => c.what === "saveTask" && c.uid === "")
            compare(made.length, 1)
            compare(made[0].edit.area, "admin")
            // A blank profile: no list yet, no hours set.
            mock.blankProfile = true
            compare(host.startNewTask(null), "")
            wait(20)
            verify(!root.find(panel, "taskArea:work").checked && !root.find(panel, "taskArea:admin").checked && !root.find(panel, "taskArea:leisure").checked, "nothing preset")
            verify(!root.find(panel, "taskAreaPreset").visible, "nothing said")
            mouseClick(root.find(panel, "taskArea:work"))
            compare(panel.detail.edit.area, "work", "a box works on a blank profile too")
            mock.blankProfile = false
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
            verify(host.taskPanel.width > notes.measure, "the card wider than the measure: " + host.taskPanel.width + " against " + notes.measure)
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

        // A blank profile's new task: its boxes plain, never faded (review F7).
        function test_a_blank_form_s_boxes_are_not_faded() {
            const host = makeHost()
            mock.blankProfile = true
            compare(host.startNewTask(null), "")
            wait(20)
            for (const area of ["work", "admin", "leisure"])
                compare(root.find(host.taskPanel, "taskArea:" + area).opacity, 1, area)
            mock.blankProfile = false
        }

        // A client's project says work: a new task from it, in the evening, into a personal
        // list, presets nothing over it, keeps nothing written of its own when the list
        // changes, and says why (review F8).
        function test_a_project_s_domain_wins_over_the_preset() {
            const host = makeHost()
            compare(host.startNewTask({ uri: "sioul:project/client", key: "", start: 0 }), "")
            wait(20)
            const panel = host.taskPanel
            compare(panel.detail.edit.area, "", "nothing written of its own")
            verify(root.find(panel, "taskArea:work").checked, "its project's work shown")
            compare(root.find(panel, "taskAreaPreset").text, "task-new-area-said-tags")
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
            title.editingFinished()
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
            title.editingFinished()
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

        // The task form's field (docs/tasks.md, "One time of a repeating event"): the shape that
        // failed, a repeating event's rows naming its times, each its agenda; a row ties that time.
        function test_the_form_s_field_offers_the_times_to_come() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t4" })
            wait(50)
            const panel = host.taskPanel
            panel.editing = true
            wait(50)
            const field = root.find(panel, "taskAttach")
            verify(field !== null && field.visible, "offered")
            field.text = "morning"
            field.textEdited()
            wait(100)
            compare(mock.lastSearchKind, "occurrence", "by the times to come")
            const popup = root.all(field, c => c.active !== undefined && c.sourceComponent !== undefined)[0].item
            verify(popup.visible, "the rows show")
            const list = popup.contentItem.children[0]
            compare(list.count, 3)
            const rows = list.contentItem.children.filter(c => c.text !== undefined).sort((a, b) => a.y - b.y)
            compare(rows[0].text, "Morning routine  ·  Tue 10 Nov 11:00  ·  Cloud", "its time and its agenda")
            compare(rows[2].text, "Morning routine at the desk  ·  Tue 1 Sep 12:00  ·  Here")
            mock.calls = []
            rows[1].clicked()
            const tied = mock.calls.filter(c => c.what === "attachToEvent")
            compare(tied.length, 1, JSON.stringify(mock.calls))
            compare(tied[0].key + " " + tied[0].rid, "/c/series.ics 20261112T100000Z", "that time")
            panel.editing = false
        }

        // A task's date asked takes an hour: none by default, "No hour" its way back, its day
        // kept; an hour of no day is not offered (docs/tasks.md, "A date asked and its hour").
        function test_a_date_asked_takes_an_hour() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t5" })
            wait(50)
            const panel = host.taskPanel
            panel.editing = true
            panel.moreShown = true
            wait(50)
            const hour = root.find(panel, "taskDueHour")
            const word = root.find(panel, "taskNoHourLabel")
            const back = root.find(panel, "taskNoHour")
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
            panel.editing = false
        }

        // A date before the start: said by the form as its other errors, the hour typed still there.
        function test_a_date_asked_before_its_start_is_said() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t5" })
            wait(50)
            const panel = host.taskPanel
            panel.editing = true
            panel.moreShown = true
            wait(50)
            const hour = root.find(panel, "taskDueHour")
            mock.refuseDates = true
            root.typeInto(hour, "08:00")
            mock.refuseDates = false
            verify(root.all(panel, c => c.text === "task-due-before-start" && c.visible).length > 0, "said")
            compare(panel.detail.edit.due, "2096-11-10", "not kept")
            compare(hour.text, "08:00", "as typed")
            panel.editing = false
        }

        // A list that keeps no hour and no tie (Google Tasks): neither offered.
        function test_google_tasks_offers_no_hour_nor_tie() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t6" })
            wait(50)
            const panel = host.taskPanel
            panel.editing = true
            panel.moreShown = true
            wait(50)
            verify(!root.find(panel, "taskDueHour").visible, "no hour")
            verify(!root.find(panel, "taskNoHourLabel").visible)
            verify(!root.find(panel, "taskAttach").visible, "no tie")
            panel.editing = false
        }

        // Tied to one time, passed: the line in the past, one button to the next, never by itself.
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
            const tied = mock.calls.filter(c => c.what === "attachToEvent")
            compare(tied.length, 1, "moved by the button alone")
            compare(tied[0].rid, "20261112T100000Z")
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
            const steps = root.all(panel, c => c.objectName === "taskStep" && c.visible)
            compare(steps.length, 2)
            const leave = root.find(panel, "taskAppointmentLeave")
            verify(leave.visible && leave.text === "Leave at 13:10 · Bus 24", "when to leave")
            const notes = root.all(panel, c => c.markdown !== undefined && c.visible)[0]
            verify(notes, "its notes")
            const at = item => item.mapToItem(panel, 0, 0).y
            verify(place("taskAppointment") < at(steps[0]), "the appointment above the steps")
            verify(at(steps[1]) < at(notes), "the checklist under the steps")
            const fact = root.all(panel, c => c.text === "task-field-before" && c.visible)[0]
            verify(fact && at(notes) < at(fact), "right under them, before its details")
            const said = root.all(panel, c => c.text === "Asked for Thursday 29 October" && c.visible)[0]
            verify(said && place("taskAppointment") < at(said), "at the top, above what it says of itself")
            verify(!root.find(panel, "taskRowHandle"), "no handle outside Edit")
            panel.editing = true
            wait(20)
            compare(root.all(panel, c => c.objectName === "taskRowHandle" && c.visible).filter((c, i, all) => all.indexOf(c) === i).length, 2, "Edit: a handle on each step")
            panel.editing = false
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

        // A meeting's card (part F's agenda half): when to leave and its next
        // step, Before and Bring, a tick by its task's own writer; Answer… while
        // its invitation is in your mail.
        // Part E's legs on an appointment's card: Getting there and Coming back in time
        // order, a doubt said, the steps after it and another task tied to it; "Add a ride
        // or a walk…" opens the event form as a leg, saved through `saveLeg`; a leg's own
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
            compare(once(root.all(card, c => c.text === "appointment-also-tied:The papers" && c.visible)).length, 1)
            const add = root.find(card, "eventCardAddLeg")
            verify(add.visible)
            add.clicked()
            wait(20)
            const dialog = root.all(card, c => typeof c.now === "function").map(l => l.item).find(d => d && typeof d.makeLeg === "function" && d.legOf !== "")
            verify(dialog !== undefined, "the form, as a leg")
            compare([dialog.legOf, dialog.legSide].join(" "), "/c/dentist.ics before")
            // A leg happens once, with its appointment: no repeat, no calendar to choose (review of ab7daa4, later 7).
            dialog.moreShown = true
            verify(!root.find(dialog.contentItem, "eventRepeat").visible && !root.find(dialog.contentItem, "event-calendar-row").visible)
            root.find(dialog.contentItem, "eventTitle").text = "Bus 24"
            root.find(dialog.contentItem, "legTimetable").toggle()
            root.find(dialog.contentItem, "legTimetable").toggled()
            // Not every device keeps a leg that is a step's time yet: no step offered, why said (part 7).
            verify(!root.find(dialog.contentItem, "legStep").visible, "no step offered")
            compare(root.find(dialog.contentItem, "legStepWhy").text, "leg-step-not-yet")
            // Its times after the appointment's end: after it, as its times say.
            const two = n => (n < 10 ? "0" : "") + n
            const local = s => { const d = new Date(s * 1000); return d.getFullYear() + "-" + two(d.getMonth() + 1) + "-" + two(d.getDate()) + "T" + two(d.getHours()) + ":" + two(d.getMinutes()) }
            dialog.applyForm({ start: local(4000003600 + 600), end: local(4000003600 + 1800) })
            compare(dialog.legSide, "after")
            verify(dialog.legLine.indexOf("leg-after") === 0, dialog.legLine)
            // Said outright: "To get there" puts it back before the appointment, "To come back"
            // after it, the same length; the button of the side its times say shows as chosen.
            const there = root.find(dialog.contentItem, "legSide-before")
            const back = root.find(dialog.contentItem, "legSide-after")
            verify(there.visible && back.visible && back.highlighted && !there.highlighted)
            there.clicked()
            compare(dialog.legSide, "before")
            // Times are kept to the minute: within one of twenty minutes ending five before it starts.
            verify(Math.abs(dialog.legStart() - (4000000000 - 25 * 60)) < 60, "twenty minutes, ending five minutes before it starts: " + dialog.legStart())
            verify(there.highlighted && !back.highlighted)
            back.clicked()
            compare(dialog.legSide, "after")
            verify(Math.abs(dialog.legStart() - (4000003600 + 5 * 60)) < 60 && dialog.legStart() >= 4000003600, "starting five minutes after it ends: " + dialog.legStart())
            verify(dialog.legLine.indexOf("leg-after") === 0, dialog.legLine)
            dialog.save()
            const saved = mock.calls.filter(c => c.what === "saveLeg")
            compare(saved.length, 1, JSON.stringify(mock.calls))
            compare([saved[0].key, saved[0].edit.title, saved[0].side, saved[0].timetable, saved[0].step].join(" "), "/c/dentist.ics Bus 24 after true ")
            // Every device keeps it: the leg may be a step's time, chosen in its form.
            mock.stepsOffered = true
            dialog.makeLeg("/c/dentist.ics", "Dentist", 4000000000, 4000003600, "2096-10-02", "08:30", "08:55")
            const combo = root.find(dialog.contentItem, "legStep")
            verify(combo.visible, "its step offered")
            compare(combo.count, 2, "none, or the step")
            combo.activated(1)
            compare(dialog.legStep, "s1")
            root.find(dialog.contentItem, "eventTitle").text = "Bus 24"
            dialog.save()
            compare(mock.calls.filter(c => c.what === "saveLeg").map(c => c.step).join(","), ",s1")
            mock.stepsOffered = false
            // The leg's own card.
            host.show({ kind: "leg", srcKey: "/c/bus.ics", srcStart: 3999997800 })
            wait(20)
            const of = root.find(host.eventCard, "eventCardLegOf")
            verify(of.visible)
            verify(root.all(of, c => c.text === "Before Dentist (09:00) · moves with it").length >= 1)
            verify(!root.find(host.eventCard, "eventCardAddLeg").visible, "a leg takes no leg")
            root.find(host.eventCard, "eventCardUntieLeg").clicked()
            compare(mock.calls.filter(c => c.what === "untieLeg").map(c => c.key).join(" "), "/c/bus.ics")
            // Nor an appointment cancelled or declined, nor a block opened as an event (review of ab7daa4, later 15).
            for (const changed of [{ cancelled: true }, { declined: true }, { task: "t1" }]) {
                mock.events["/c/dentist.ics"] = Object.assign({}, dentist, changed)
                host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 })
                wait(20)
                verify(!root.find(host.eventCard, "eventCardAddLeg").visible, JSON.stringify(changed))
            }
            mock.events["/c/dentist.ics"] = dentist
            mock.withLegs = false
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
            compare(rows.length, 1)
            compare(rows[0].text, "·  Bring the slides")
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
            verify(!root.find(card, "eventCardAnswer").visible, "no invitation in the mail")
            compare(root.find(card, "eventCardInvitation"), null, "no invitation to open: not made")
            // A meeting with others whose invitation is in the mail: Answer… shows, and sends
            // your answer to that message (review of part 4, later 12).
            host.show({ kind: "event", srcKey: "/c/board.ics", srcStart: 4000172800 })
            wait(20)
            const answer = root.find(host.eventCard, "eventCardAnswer")
            verify(answer.visible, "its invitation in the mail")
            answer.clicked()
            wait(20)
            const later = root.all(answer, c => typeof c.now === "function")
            compare(later.length, 1)
            const menu = later[0].item
            verify(menu !== null && menu.count === 3, "accept, maybe, decline")
            menu.itemAt(0).triggered()
            const answered = mock.calls.filter(c => c.what === "answerInvitation")
            compare(answered.length, 1, JSON.stringify(mock.calls))
            compare([answered[0].key, answered[0].answer].join(" "), "/mail/board.eml accepted")
            menu.close()
            // Its invitation (the unified mailbox's part 2): the message, through the window's
            // one opener, by the event's UID as the mail's index knows it, the card's file a hint.
            const its = root.find(host.eventCard, "eventCardInvitation")
            verify(its.visible, "its invitation to open")
            shell.opened = []
            its.clicked()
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
                    compare(CardCheck.problems(host.eventCard), [], "an appointment's card, compact " + compact)
                    host.show({ kind: "meal", srcDate: "2096-10-01", srcKey: "meal:1" })
                    wait(20)
                    compare(CardCheck.problems(host.needCard), [], "a meal's card, compact " + compact)
                    host.show({ kind: "dated", datedKind: "letter", srcKey: "caf-1" })
                    wait(20)
                    compare(CardCheck.problems(host.datedCard), [], "a date asked's card, compact " + compact)
                    host.show({ kind: "call", srcKey: "sioul:call/phone-1:1793000000000-in" })
                    const call = root.all(host, c => c.objectName === "callCard")[0]
                    tryVerify(() => call !== undefined && call.there)
                    wait(20)
                    compare(root.find(call, "cardActions").height, 0, "a call's card has no foot")
                    compare(CardCheck.problems(call, { body: root.find(call, "cardBody") }), [], "a call's card, compact " + compact)
                    host.show({ kind: "step", owner: "t1" })
                    wait(50)
                    compare(CardCheck.problems(host.taskPanel), [], "a task's card, compact " + compact)
                    // Its form: the ✕ beside where it goes, at the top still.
                    host.taskPanel.editing = true
                    wait(20)
                    compare(CardCheck.problems(host.taskPanel), [], "a task's form, compact " + compact)
                    // Its ✕ closes it, as its Close did.
                    CardCheck.all(host.taskPanel, c => c.visible === true && CardCheck.cross(c, "ui-close"))[0].clicked()
                    verify(!host.open, "the ✕ closes the card")
                } finally {
                    shell.compact = false
                }
            }
        }

        // A task's head scrolls with its body, and notes kept where they show take it up out of
        // the view as the form opens: scrolled back to it, as a person would, before the switch
        // is pressed again.
        function scrollToHead(item) {
            for (let at = item.parent; at; at = at.parent) {
                if (at.contentY !== undefined && at.contentHeight !== undefined) {
                    at.contentY = 0
                    break
                }
            }
            wait(20)
        }

        // Read and edited in place (14 December 2026: "Tasks and events need a way to switch
        // between display and edit modes without closing the card, since they contain
        // Markdown"): a task's card, on a phone's 412 points and a computer's 900. Edit, a toggle
        // whose words stay, turns the same card into its form, said pressed to a screen reader;
        // its notes are written where they were read, the field made only then and inside the
        // card; back to reading saves what was typed, its Undo asked (`notes_undo`), and reads it
        // as typed; the card stays open on the same task all along; back and forth with nothing
        // typed saves nothing.
        function test_a_task_s_card_is_read_and_edited_in_place() {
            for (const width of [412, 900]) {
                shell.compact = width < 480
                try {
                    const host = createTemporaryObject(hostComponent, root, { width: width, height: 760 })
                    waitForRendering(host)
                    host.show({ kind: "step", owner: "t3" })
                    wait(50)
                    const panel = host.taskPanel
                    const toggle = root.find(panel, "cardEditSwitch")
                    verify(toggle !== null && toggle.visible, "Edit offered at " + width)
                    compare(toggle.text, "ui-edit")
                    verify(toggle.checkable && !toggle.checked)
                    verify(toggle.Accessible.checkable && !toggle.Accessible.checked, "a toggle, not pressed")
                    compare(toggle.Accessible.description, "card-edit-reading")
                    const head = toggle.mapToItem(panel, 0, 0)
                    verify(head.x >= 0 && head.x + toggle.width <= panel.width + 0.5, "the switch inside the card at " + width + ": " + head.x + " + " + toggle.width + " of " + panel.width)
                    const notes = root.find(panel, "taskNotes")
                    verify(notes !== null && notes.reading.visible, "its notes read")
                    verify(notes.field === null, "no field made while read")
                    mouseClick(toggle)
                    verify(panel.editing, "edited at " + width)
                    verify(toggle.checked && toggle.Accessible.checked, "said pressed")
                    compare(toggle.text, "ui-edit", "its words stay")
                    compare(toggle.Accessible.description, "card-edit-editing")
                    verify(host.open && panel.uid === "t3", "the same card, open")
                    verify(notes.field !== null && notes.field.visible && !notes.reading.visible, "written where they were read")
                    compare(notes.field.text, "Bring:\n- [ ] Health card", "the text as written")
                    const field = notes.field.mapToItem(panel, 0, 0)
                    verify(field.x >= 0 && field.x + notes.field.width <= panel.width + 0.5, "the field inside the card at " + width)
                    verify(root.find(panel, "taskAddChecklist").visible, "a list to tick, beside it")
                    verify(!root.find(panel, "cardNotesMore").visible, "a task's form is the card itself")
                    // Typed, then back to reading: saved once, its Undo asked, read as typed.
                    mock.calls = []
                    notes.field.text = "Bring:\n- [ ] Health card\n- [ ] **The letter**"
                    scrollToHead(toggle)
                    mouseClick(toggle)
                    verify(!panel.editing, "read again at " + width + ": " + JSON.stringify({ visible: toggle.visible, enabled: toggle.enabled, checked: toggle.checked, calls: mock.calls.map(c => c.what) }))
                    const saved = mock.calls.filter(c => c.what === "saveTask")
                    compare(saved.length, 1, JSON.stringify(mock.calls))
                    compare([saved[0].uid, saved[0].edit.notes, saved[0].edit.notes_undo].join("|"), "t3|Bring:\n- [ ] Health card\n- [ ] **The letter**|true")
                    verify(notes.reading.visible && notes.reading.drawn.indexOf("The letter") >= 0, notes.reading.drawn)
                    verify(host.open && panel.uid === "t3", "never closed")
                    // Back and forth, nothing typed: nothing saved.
                    mock.calls = []
                    scrollToHead(toggle)
                    mouseClick(toggle)
                    scrollToHead(toggle)
                    mouseClick(toggle)
                    verify(!panel.editing)
                    compare(mock.calls.filter(c => c.what === "saveTask").length, 0, JSON.stringify(mock.calls))
                } finally {
                    shell.compact = false
                }
            }
        }

        // The place kept: the notes stay where they show as the card turns into its form, what
        // the form adds above them (where it goes, what it is for, its title as a field, a step
        // to add) scrolling the card by as much; and back.
        function test_switching_keeps_the_notes_where_they_show() {
            const host = createTemporaryObject(hostComponent, root, { width: 520, height: 760 })
            waitForRendering(host)
            host.show({ kind: "step", owner: "t3" })
            wait(50)
            const panel = host.taskPanel
            const notes = root.find(panel, "taskNotes")
            const before = notes.mapToItem(host, 0, 0).y
            verify(before > 0 && before < host.height, "the notes in view: " + before)
            mouseClick(root.find(panel, "cardEditSwitch"))
            verify(panel.editing)
            wait(50)
            const editing = notes.mapToItem(host, 0, 0).y
            verify(Math.abs(editing - before) <= 2, "where they were: " + before + ", now " + editing)
            // Back by Escape's way (a phone's Back): the notes kept in place took the card's head, and
            // its switch, up out of the view.
            host.stepBack()
            verify(!panel.editing)
            wait(50)
            const read = notes.mapToItem(host, 0, 0).y
            verify(Math.abs(read - before) <= 2, "and back: " + before + ", now " + read)
        }

        // Keys: Ctrl+Enter switches while the keyboard is in the card, the notes taking it
        // (cursor at their end) as editing begins and the switch as it ends; never while a field
        // outside the card types. Escape goes back to reading, what was typed saved, the card
        // still open; the next Escape closes it. A new task's form is no card being edited.
        function test_keys_switch_a_card_and_escape_reads_it_again() {
            const host = makeHost()
            host.show({ kind: "step", owner: "t3" })
            wait(50)
            const panel = host.taskPanel
            const toggle = root.find(panel, "cardEditSwitch")
            const notes = root.find(panel, "taskNotes")
            outsideField.forceActiveFocus()
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            verify(!panel.editing, "a field of the page keeps its Ctrl+Enter")
            toggle.forceActiveFocus()
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            verify(panel.editing, "Ctrl+Enter edits")
            verify(notes.field !== null && notes.field.activeFocus, "the notes take the keyboard")
            compare(notes.field.cursorPosition, notes.field.length, "at their end")
            notes.field.insert(notes.field.length, "\n- [ ] Keys")
            mock.calls = []
            keyClick(Qt.Key_Enter, Qt.ControlModifier)
            verify(!panel.editing, "Ctrl+Enter, the keypad's too, reads it again")
            compare(mock.calls.filter(c => c.what === "saveTask" && c.edit.notes === "Bring:\n- [ ] Health card\n- [ ] Keys").length, 1, JSON.stringify(mock.calls))
            verify(toggle.activeFocus, "the switch takes the keyboard")
            // Escape (the window's, through the host): reading again, saved, the card open.
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            verify(panel.editing && host.editing)
            notes.field.insert(notes.field.length, "\n- [ ] Escape")
            mock.calls = []
            host.stepBack()
            verify(!panel.editing && !host.editing, "Escape reads it again")
            verify(host.open, "the card stays")
            compare(mock.calls.filter(c => c.what === "saveTask" && c.edit.notes.indexOf("Escape") > 0).length, 1, JSON.stringify(mock.calls))
            host.stepBack()
            verify(!host.open, "the next Escape closes it")
            compare(host.startNewTask(null), "")
            wait(20)
            verify(!host.editing, "a new task's form is no card being edited")
            host.close()
        }

        // An appointment of yours is read and edited in its card too, on a phone's 412 points and a
        // computer's 900: its notes, folded while read, written where they are read; saved by their
        // own writer as the card goes back to reading (`setEventNotes`, with Undo), and read as
        // typed; refused, it stays edited, the text kept and the reason said; its time, its place
        // and the rest in its form, one press away. Escape reads it again, saved. A meeting with
        // others keeps its form's Edit (what is yours of it); a calendar you only read, its reason.
        function test_an_appointment_s_notes_are_read_and_edited_in_place() {
            for (const width of [412, 900]) {
                shell.compact = width < 480
                try {
                    const host = createTemporaryObject(hostComponent, root, { width: width, height: 760 })
                    waitForRendering(host)
                    host.show({ kind: "event", srcKey: "/c/vet.ics", srcStart: 4000430000 })
                    wait(20)
                    const card = host.eventCard
                    const toggle = root.find(card, "cardEditSwitch")
                    verify(toggle !== null && toggle.visible, "Edit offered at " + width)
                    verify(root.find(card, "cardEdit") === null, "one Edit in the head")
                    const head = toggle.mapToItem(card, 0, 0)
                    verify(head.x >= 0 && head.x + toggle.width <= card.width + 0.5, "the switch inside the card at " + width)
                    const notes = root.find(card, "eventNotes")
                    verify(!notes.visible, "folded under More while read")
                    mouseClick(toggle)
                    verify(card.editing && host.editing, "edited at " + width)
                    verify(notes.visible && notes.field !== null && notes.field.visible, "unfolded, to be written")
                    compare(notes.field.text, "Bring:\n- [ ] The booklet\n- [ ] The cage")
                    const field = notes.field.mapToItem(card, 0, 0)
                    verify(field.x >= 0 && field.x + notes.field.width <= card.width + 0.5, "the field inside the card at " + width)
                    const more = root.find(card, "cardNotesMore")
                    compare(more.text, "event-edit-all")
                    const moreAt = more.mapToItem(card, 0, 0)
                    verify(more.visible && moreAt.x >= 0 && moreAt.x + more.width <= card.width + 0.5, "its form's press inside the card at " + width)
                    // Refused (its calendar made read only meanwhile): still edited, the text kept, said.
                    notes.field.text = "Bring the booklet."
                    mock.refuseNotes = "agenda-read-only"
                    mouseClick(toggle)
                    verify(card.editing, "not saved: still edited")
                    compare(notes.field.text, "Bring the booklet.")
                    compare(mock.status, "agenda-read-only")
                    // Saved: read again, as typed, where it was written.
                    mock.refuseNotes = ""
                    mock.calls = []
                    mouseClick(toggle)
                    verify(!card.editing && !host.editing, "read again")
                    const written = mock.calls.filter(c => c.what === "setEventNotes")
                    compare(written.length, 1, JSON.stringify(mock.calls))
                    compare(written[0].key + "|" + written[0].notes, "/c/vet.ics|Bring the booklet.")
                    verify(notes.visible && notes.reading.visible, "read where it was written")
                    compare(notes.reading.markdown, "Bring the booklet.")
                    verify(host.open, "never closed")
                    // Escape: read again, saved, the card open.
                    mouseClick(toggle)
                    notes.field.text = "Bring the booklet and the lead."
                    mock.calls = []
                    host.stepBack()
                    verify(!card.editing && host.open)
                    compare(mock.calls.filter(c => c.what === "setEventNotes").length, 1, JSON.stringify(mock.calls))
                } finally {
                    shell.compact = false
                    mock.refuseNotes = ""
                }
            }
            // A meeting with others: its notes are its organizer's; Edit opens what is yours of it.
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/board.ics", srcStart: 4000172800 })
            wait(20)
            const edit = root.find(host.eventCard, "cardEdit")
            verify(edit !== null && edit.visible, "its form's Edit")
            verify(!edit.checkable && edit.Accessible.description === "", "a plain button")
            verify(root.find(host.eventCard, "cardEditSwitch") === null)
            host.show({ kind: "event", srcKey: "/c/holidays.ics", srcStart: 4000086400 })
            wait(20)
            verify(!root.find(host.eventCard, "cardEdit").visible, "a calendar you only read: its reason instead")
        }

        // Left while edited (another card, closed): what was typed is saved first, never lost.
        function test_what_was_typed_is_saved_as_the_card_is_left() {
            const host = makeHost()
            host.show({ kind: "event", srcKey: "/c/vet.ics", srcStart: 4000430000 })
            wait(20)
            mouseClick(root.find(host.eventCard, "cardEditSwitch"))
            const notes = root.find(host.eventCard, "eventNotes")
            notes.field.text = "Bring the cage."
            mock.calls = []
            host.show({ kind: "step", owner: "t1" })
            wait(50)
            compare(mock.calls.filter(c => c.what === "setEventNotes" && c.notes === "Bring the cage.").length, 1, JSON.stringify(mock.calls))
            const panel = host.taskPanel
            mouseClick(root.find(panel, "cardEditSwitch"))
            root.find(panel, "taskNotes").field.text = "Call before noon."
            mock.calls = []
            host.close()
            compare(mock.calls.filter(c => c.what === "saveTask" && c.uid === "t1" && c.edit.notes === "Call before noon.").length, 1, JSON.stringify(mock.calls))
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
        // 184, and 227 with a meal's card too.
        readonly property int event: 170
        readonly property int both: 210
        readonly property int phoneWithTask: 677
    }
}
