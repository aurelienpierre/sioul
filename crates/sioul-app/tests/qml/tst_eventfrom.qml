// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The address a meeting's invitation goes from, chosen in its editor
// (EventDialog.qml, 10 December 2026), on a stand-in for Sioul: shown only
// where Sioul's own mail tells the guests (a calendar whose `senders` the
// backend fills, `organized::from_choices`), once a guest is invited and
// when more than one address may send it; it starts on the calendar's own
// choice, and the one chosen goes with the save (`from`). A calendar whose
// server tells the guests, or a meeting already made, offers none. At a
// computer's width and a phone's, nothing past the editor's edge. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    height: 900

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property var saved: null
        // Made up: no real calendar, no real address.
        property var offered: [
            { id: "local/family", name: "Family · on this device only", color: null, senders: ["me@mail.example", "me@work.example", "hello@work.example"], from: "me@work.example" },
            { id: "cloud/personal", name: "Personal · cloud.example", color: null, senders: [], from: "" },
            { id: "local/alone", name: "Alone · on this device only", color: null, senders: ["me@mail.example"], from: "me@mail.example" }
        ]

        function text(key) {
            return key
        }
        function zoneName() {
            return "Europe/Paris"
        }
        // The line of a time for you its hours fall in (`for_you::falls_line`): none here.
        function forYouFalls(start, end, clock) { return "" }
        function clockLine(start, end, clock) {
            return ""
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function calendars() {
            return JSON.stringify(mock.offered)
        }
        function eventForm(key) {
            if (key !== "/calendars/local/family/planning.ics")
                return ""
            // A meeting already organized: its organizer stays.
            return JSON.stringify({
                edit: { title: "Planning", location: "", notes: "", start: "2096-10-01T09:00", end: "2096-10-01T10:00", all_day: false, repeat: "", margins: { before: 0, after: 0 }, demands: {}, remind: "" },
                calendar: "local/family",
                calendar_name: "Family · on this device only",
                here_only: "",
                stays: "",
                read_only: false,
                organized: true,
                guests: [{ address: "anne@example.org", name: "" }]
            })
        }
        function ownReminderChoices(current, leave) { return JSON.stringify({ chips: JSON.parse(current).map(o => ({ label: o.when + ":" + o.how, own: o })), offers: [{ label: "own-offer", own: { when: "before", minutes: 15, how: "tell" } }] }) }
        function reminderChoices(current) {
            return "[]"
        }
        function saveEvent(key, edit, calendar) {
            mock.saved = { key: key, edit: JSON.parse(edit), calendar: calendar }
            return ""
        }
    }

    EventDialog {
        id: dialog

        sioul: mock
        theme: testTheme
    }

    TestCase {
        name: "EventFrom"
        when: windowShown

        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i) {
                const found = find(kids[i], name)
                if (found)
                    return found
            }
            if (item.contentItem && item.contentItem !== item) {
                const inside = find(item.contentItem, name)
                if (inside)
                    return inside
            }
            return null
        }

        function fromBox() {
            return find(dialog.contentItem, "event-from")
        }

        function calendarBox() {
            return find(dialog.contentItem, "event-calendar")
        }

        function init() {
            mock.saved = null
            dialog.close()
            root.width = 1000
        }

        // Within the editor: its right edge never past the editor's.
        function inside(item) {
            const right = item.mapToItem(dialog.contentItem, item.width, 0).x
            return right <= dialog.contentItem.width + 1
        }

        function chooses(width) {
            root.width = width
            dialog.edit("", "2096-10-01")
            tryCompare(dialog, "opened", true)
            dialog.fill("Planning", "09:00", "10:00", "")
            const box = fromBox()
            verify(box !== null, "the From field is there")
            verify(!box.visible, "no guest yet: nothing to send, no From")
            compare(dialog.form().from, "", "and nothing chosen")
            verify(dialog.addGuest("anne@example.org"))
            tryVerify(() => box.visible, 1000, "a guest invited where Sioul's own mail tells them: From shows")
            compare(box.currentIndex, 1, "it starts on the calendar's own choice")
            compare(dialog.form().from, "me@work.example")
            verify(inside(box), "within the editor at " + width + " points")
            box.currentIndex = 2
            box.activated(2)
            compare(dialog.form().from, "hello@work.example", "the address chosen")
            dialog.save()
            verify(mock.saved !== null, "saved")
            compare(mock.saved.edit.from, "hello@work.example", "the chosen address goes with the save")
            compare(mock.saved.edit.guests.length, 1)
        }

        function test_from_is_chosen_at_a_computer_s_width() {
            chooses(1000)
        }

        function test_from_is_chosen_at_a_phone_s_width() {
            chooses(412)
        }

        // A calendar whose server tells the guests: no From, nothing sent with
        // the save; one with a single address: no choice to make, that one sent.
        function test_no_from_where_the_server_tells_or_one_address_alone() {
            dialog.edit("", "2096-10-01")
            tryCompare(dialog, "opened", true)
            dialog.fill("Planning", "09:00", "10:00", "")
            verify(dialog.addGuest("anne@example.org"))
            calendarBox().currentIndex = 1
            calendarBox().activated(1)
            verify(!fromBox().visible, "its server tells them")
            compare(dialog.form().from, "")
            calendarBox().currentIndex = 2
            calendarBox().activated(2)
            verify(!fromBox().visible, "one address: nothing to choose")
            compare(dialog.form().from, "me@mail.example")
            calendarBox().currentIndex = 0
            calendarBox().activated(0)
            tryVerify(() => fromBox().visible, 1000, "back where Sioul's own mail tells them")
            compare(dialog.form().from, "me@work.example", "the calendar's own choice again")
        }

        // A meeting already organized keeps its organizer: no From.
        function test_a_meeting_made_keeps_its_organizer() {
            dialog.edit("/calendars/local/family/planning.ics", "")
            tryCompare(dialog, "opened", true)
            verify(dialog.organized)
            verify(!fromBox().visible)
            compare(dialog.form().from, "")
        }
    }
}
