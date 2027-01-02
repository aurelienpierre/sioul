// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// An hour typed on a phone (ClockField.qml with Theme.touch), with the edits its keyboard makes: the
// hour selected taken out first, then each digit, or the whole word taken back and written again. No
// digit is lost; an hour half typed is never told as one, nor the earlier one lost; the forms that
// hold an hour or a date take it, and refuse in words what is none. Made up: no real person.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 800

    Theme {
        id: touchTheme

        touch: true
        compact: true
    }

    QtObject {
        id: mock

        property var calls: []
        property string problem: ""
        property var sleepRows: []
        property string status: ""

        signal answered(string key, string answer)
        signal sharedIn(string stores)

        function text(key) { return key === "qt-locale" ? "en_GB" : key }
        function textWith(key, name, value) { return key + ":" + value }
        function textArgs(key, args) { return key }
        function textCounted(key, n) { return n + " " + key }
        function keep(what) { mock.calls = mock.calls.concat([what]) }
        function doseInfo(key) { return JSON.stringify({ name: "Demo", dose: "1", due: "08:00", now: "13:00", hours: 0, taken: "", taken_at: "" }) }
        function doseTakenAt(key, time) { mock.keep(time); return mock.problem }
        function saveJourney(key, json) { mock.keep(JSON.parse(json)); return "" }
        function letterDates(id, json) { mock.keep(JSON.parse(json)); return mock.problem }
        function saveReserve(id, json) { mock.keep(JSON.parse(json)); return "" }
        function sleepNotedAct(json) { mock.keep(JSON.parse(json)) }
        function saveEvent(key, edit, calendar) { mock.keep(JSON.parse(edit)); return "" }
        function calendars() { return JSON.stringify([{ id: "local/personal", name: "Personal", color: null }]) }
        function reminderChoices(current) { return "[]" }
        function ownReminderChoices(current, leave) { return JSON.stringify({ chips: [], offers: [] }) }
        function forYouFalls(start, end, clock) { return "" }
        function zoneName() { return "Europe/Paris" }
        function clockLine(start, end, clock) { return "" }
        function needsToday() { return JSON.stringify([{ key: "meal:0", name: "Lunch", from: "12:00", to: "12:30", skipped: false }]) }
        function stopped() { return "null" }
        function moveNeed(key, minutes, time) { mock.keep([minutes, time]); return "" }
        function changeNeed(json) { mock.keep(JSON.parse(json)); return JSON.parse(json).from === "" ? "need-times-wrong" : "" }
        function ask(kind, json) { return "" }
        function askSaid(kind, json) { return "" }
    }

    // What takes the keyboard from a field.
    TextField {
        id: away
    }

    Component {
        id: fieldComponent

        ClockField {
            property string held: ""

            y: 60
            given: [held]
            theme: touchTheme
            sioul: mock
        }
    }
    DoseTaken {
        id: dose

        sioul: mock
        theme: touchTheme
    }
    JourneyEditor {
        id: journey

        sioul: mock
        theme: touchTheme
    }
    LetterDatesForm {
        id: letter

        sioul: mock
        theme: touchTheme
    }
    ReserveDialog {
        id: reserve

        sioul: mock
        theme: touchTheme
    }
    SleepNoted {
        id: sleep

        sioul: mock
        theme: touchTheme
    }

    Interruption {
        id: stopped

        sioul: mock
        theme: touchTheme
    }
    NeedDayForm {
        id: need

        sioul: mock
        theme: touchTheme
    }
    EventWhenEditor {
        id: when

        property var told: []

        sioul: mock
        theme: touchTheme
        event: ({ uid: "demo", start: 0, end: 0, all_day: false })
        form: null
        onTimesChanged: times => when.told = when.told.concat([times])
    }
    EventDialog {
        id: eventForm

        sioul: mock
        theme: touchTheme
    }

    TestCase {
        name: "TouchHours"
        when: windowShown

        function init() {
            mock.calls = []
            mock.problem = ""
            mock.status = ""
            touchTheme.touch = true
        }
        function cleanup() {
            when.close()
            eventForm.close()
        }

        function walk(item, test, found) {
            if (!item)
                return found
            if (test(item))
                found.push(item)
            for (const child of item.children || [])
                walk(child, test, found)
            return found
        }
        function named(top, name) {
            return walk(top, c => c.objectName === name, [])[0]
        }

        // Typed over what it holds, as a phone's keyboard does: each edit told by Qt itself.
        // `again`: the word written again whole at each digit.
        function over(text, typed, again) {
            if (text.activeFocus)
                text.selectAll()
            text.forceActiveFocus()
            tryVerify(() => text.selectedText === text.text, 1000, "taken whole")
            text.remove(0, text.length)
            for (let i = 0; i < typed.length; ++i) {
                if (again)
                    text.remove(Math.max(0, text.cursorPosition - i), text.cursorPosition)
                text.insert(text.cursorPosition, again ? typed.slice(0, i + 1) : typed[i])
            }
        }

        function test_an_hour_typed_over_data() {
            const rows = []
            for (const again of [false, true])
                for (const [typed, is] of [["1430", "14:30"], ["14:30", "14:30"], ["14h30", "14:30"], ["930", "09:30"], ["9:30", "09:30"], ["13h45", "13:45"], ["1345", "13:45"], ["2014", "20:14"]])
                    rows.push({ tag: typed + (again ? ", written again" : ""), typed: typed, again: again, is: is })
            return rows
        }
        function test_an_hour_typed_over(row) {
            const field = createTemporaryObject(fieldComponent, root, { held: "08:05" })
            const told = []
            field.editingFinished.connect(() => told.push(field.clock))
            mouseClick(field, 15, field.height / 2)
            tryCompare(field, "selectedText", "08:05", 1000, "the tap takes the hour whole")
            over(field, row.typed, row.again)
            compare(field.text, row.typed, "never rewritten while one types")
            away.forceActiveFocus()
            compare(field.text, row.is)
            compare(told, [row.is], "told once, whole")
        }

        // What is no hour is told as none, and stays as typed with why, whatever its form reads again
        // meanwhile; emptied, or its form closed, the one the form holds is shown again.
        function test_no_hour_stays_with_why_data() {
            return [{ tag: "emptied", typed: "" }, { tag: "one digit after a colon", typed: "9:5" }, { tag: "past the day", typed: "2590" }, { tag: "digits too many", typed: "14301" }, { tag: "one minute digit", typed: "20:4" }, { tag: "no minutes", typed: "20:" }, { tag: "an hour alone", typed: "20" }, { tag: "three digits of four", typed: "143" }]
        }
        function test_no_hour_stays_with_why(row) {
            const field = createTemporaryObject(fieldComponent, root, { held: "08:05" })
            const told = []
            field.editingFinished.connect(() => told.push(field.clock))
            over(field, row.typed, false)
            away.forceActiveFocus()
            verify(told.every(hour => hour === ""), told.join(" "))
            if (row.typed === "") {
                tryCompare(field, "text", "08:05")
                compare([mock.status, field.wrong], ["", ""])
                return
            }
            const why = "health-take-unreadable:" + row.typed
            tryCompare(field, "wrong", why)
            compare([field.text, mock.status], [row.typed, why])
            // Read again, unchanged or not: what was typed is not read over.
            for (const held of ["08:06", "08:05"]) {
                field.held = held
                wait(20)
                compare([field.text, field.wrong], [row.typed, why])
            }
            over(field, "0930", false)
            compare([field.wrong, mock.status], ["", ""], "typed over: said nowhere")
            away.forceActiveFocus()
            compare([field.text, field.wrong, told.pop()], ["09:30", "", "09:30"])
            // Left wrong, then its form closed: the hour it holds at the next opening.
            over(field, row.typed, false)
            away.forceActiveFocus()
            tryCompare(field, "wrong", why)
            field.visible = false
            tryCompare(field, "text", "08:05")
            compare([field.wrong, mock.status], ["", ""], "its reason goes with it")
            // Closed before its reason was ever shown: said as it goes.
            field.visible = true
            over(field, row.typed, false)
            away.forceActiveFocus()
            field.visible = false
            tryCompare(field, "text", "08:05")
            compare([field.wrong, mock.status], ["", why])
            // Another sentence of the status line is never taken out.
            mock.status = "other"
            field.visible = true
            over(field, "1000", false)
            compare(mock.status, "other")
        }

        // Enter says it too, the keyboard still there.
        function test_enter_says_why() {
            const field = createTemporaryObject(fieldComponent, root, { held: "08:05" })
            over(field, "2077", false)
            keyClick(Qt.Key_Return)
            tryCompare(field, "wrong", "health-take-unreadable:2077")
            compare(field.text, "2077")
        }

        // « 24:00 » where its form takes no midnight is said, never erased.
        function test_a_midnight_not_taken_is_said() {
            const field = createTemporaryObject(fieldComponent, root, { held: "22:00", end: true, midnight: false })
            over(field, "2400", false)
            away.forceActiveFocus()
            tryCompare(field, "wrong", "health-take-unreadable:2400")
            compare(field.text, "2400")
        }

        // A form that acts on each edit: told of an hour once its four digits are there, and of an
        // emptied field as it is left, never on the way.
        function test_an_hour_on_its_way_is_not_whole() {
            const field = createTemporaryObject(fieldComponent, root, { held: "08:05" })
            const told = []
            field.textEdited.connect(() => {
                if (field.whole() !== "")
                    told.push(field.whole())
                else if (field.text === "" && !field.untold)
                    told.push("emptied")
            })
            over(field, "1430", false)
            compare(told, ["14:30"])
            over(field, "", false)
            compare(told, ["14:30"], "nothing yet")
            away.forceActiveFocus()
            compare(told, ["14:30", "emptied"])
        }

        function test_a_dose_s_hour() {
            dose.ask("demo@1")
            tryVerify(() => dose.opened, 2000)
            const when = walk(dose.contentItem, c => c instanceof ClockField, [])[0]
            compare(when.text, "13:00")
            over(when, "0930", false)
            dose.taken()
            compare(mock.calls, ["09:30"], "asked even while the field has the keyboard")
            // Refused by Sioul, in words: the question stays. What is half typed goes as typed, never
            // completed, the field left or not.
            mock.problem = "dose-time-wrong"
            for (const typed of ["2590", "20:4", "20:", "143"]) {
                for (const leave of [false, true]) {
                    dose.ask("demo@1")
                    tryVerify(() => dose.opened, 2000)
                    over(when, typed, false)
                    if (leave)
                        when.focus = false
                    dose.taken()
                    compare(mock.calls.pop(), typed)
                    compare(dose.problem, "dose-time-wrong")
                    verify(dose.opened)
                }
            }
            dose.close()
        }

        function test_a_journey_s_hours() {
            journey.ask(away, "/c/demo.ics", 1800000000, 1800003600)
            const leave = named(journey.contentItem, "journeyLeave")
            const arrive = named(journey.contentItem, "journeyArrive")
            over(leave, "1210", false)
            over(arrive, "9:5", false)
            journey.choose("bus")
            compare(mock.calls, [], "no hour: nothing made")
            compare(journey.problem, "dated-letter-bad-time")
            over(arrive, "1240", true)
            journey.choose("bus")
            compare([mock.calls[0].start.slice(11), mock.calls[0].end.slice(11)], ["12:10", "12:40"])
        }

        function test_a_letter_s_dates() {
            letter.edit("demo", { deadline: "2026-11-30", appointment: "", time: "" })
            tryVerify(() => letter.opened, 2000)
            over(named(named(letter.contentItem, "letterDeadline"), "dateText"), "15/01/2027", false)
            over(named(named(letter.contentItem, "letterAppointment"), "dateText"), "20270105", false)
            over(named(letter.contentItem, "letterTime"), "1430", false)
            letter.save()
            const was = { deadline: "2026-11-30", appointment: "", time: "" }
            compare(mock.calls, [{ deadline: "2027-01-15", appointment: "2027-01-05", time: "14:30", was: was }])
            // No hour: none, not the colon alone.
            mock.calls = []
            letter.edit("demo", { deadline: "2026-11-30", appointment: "", time: "" })
            letter.save()
            compare(mock.calls, [{ deadline: "2026-11-30", appointment: "", time: "", was: was }])
        }

        function test_a_reserve_s_date() {
            reserve.edit({ id: "demo", title: "Demo", balance: 10, as_of: "2026-11-30", floor: 0, delay_days: 0 })
            tryVerify(() => reserve.opened, 2000)
            const day = named(reserve.contentItem.contentItem, "reserveAsOf")
            over(named(day, "dateText"), "2027011", false)
            reserve.save()
            compare(mock.calls, [], "no day: nothing saved")
            verify(reserve.problem.indexOf("supplies-day-unreadable") === 0, reserve.problem)
            over(named(day, "dateText"), "20270115", true)
            reserve.save()
            compare(mock.calls[0].as_of, "2027-01-15")
        }

        // A night's hour that does not read is never written as none.
        function test_a_night_s_hour() {
            sleep.show()
            tryVerify(() => sleep.opened, 2000)
            sleep.editing = { id: "2026-12-21-night", kind: "night", down: "23:10", up: "07:05", title: "Night", words: "" }
            tryVerify(() => sleep.lineCard.opened, 2000)
            const up = named(sleep.lineCard.contentItem, "sleepNotedUp")
            const down = named(sleep.lineCard.contentItem, "sleepNotedDown")
            over(up, "2590", false)
            down.forceActiveFocus()
            compare(mock.calls, [], "nothing written")
            const why = named(sleep.lineCard.contentItem, "clockWrong")
            tryVerify(() => why.visible)
            compare([up.text, why.text], ["2590", "health-take-unreadable:2590"])
            over(up, "0730", true)
            down.forceActiveFocus()
            compare(mock.calls.length, 1, "once")
            compare([mock.calls[0].field, mock.calls[0].value], ["up", "07:30"])
            sleep.close()
        }

        // A need stopped, moved to an hour half typed: refused, never moved « later » nor to a guess.
        function test_a_need_moved_to_an_hour() {
            for (const typed of ["20:4", "20:", ""]) {
                stopped.ask("meal:0")
                tryVerify(() => stopped.opened, 2000)
                const at = walk(stopped.contentItem, c => c instanceof ClockField, [])[0]
                over(at, typed, false)
                stopped.moveAt()
                compare(mock.calls, [], typed)
                compare(stopped.problem, typed === "" ? "dose-time-wrong" : "health-take-unreadable:" + typed)
                over(at, "1345", false)
                stopped.moveAt()
                compare(mock.calls, [[0, "13:45"]])
                mock.calls = []
                stopped.close()
            }
        }

        // The same two forms on a computer, by keys: « 204 » is refused, never 02:04.
        function test_on_a_computer_too() {
            touchTheme.touch = false
            const keys = (field, typed) => {
                field.forceActiveFocus()
                field.selectAll()
                for (const key of typed)
                    keyClick(key)
                keyClick(Qt.Key_Return)
            }
            stopped.ask("meal:0")
            tryVerify(() => stopped.opened, 2000)
            const at = walk(stopped.contentItem, c => c instanceof ClockField, [])[0]
            keys(at, "204")
            compare(mock.calls, [])
            verify(stopped.opened && stopped.problem !== "")
            keys(at, "2045")
            compare(mock.calls, [[0, "20:45"]])
            stopped.close()
            mock.calls = []
            need.edit("times", { date: "2026-12-21", title: "Monday", today: false }, { key: "meal:0", kind: "meal", name: "Lunch", at: "12:00", from: "12:00", to: "12:30", before: 0, after: 0 })
            tryVerify(() => need.opened, 2000)
            const hours = walk(need.contentItem, c => c instanceof ClockField && c.visible, [])
            for (const hour of hours) {
                keys(hour, "204")
                compare(mock.calls, [])
                verify(need.opened && need.problem !== "")
                need.problem = ""
                hour.text = "12:30"
            }
            need.close()
            touchTheme.touch = true
        }

        function test_a_day_s_need_s_hours() {
            need.edit("times", { date: "2026-12-21", title: "Monday", today: false }, { key: "meal:0", kind: "meal", name: "Lunch", at: "12:00", from: "12:00", to: "12:30", before: 0, after: 0 })
            tryVerify(() => need.opened, 2000)
            const hours = walk(need.contentItem, c => c instanceof ClockField && c.visible, [])
            over(hours[0], "20:4", false)
            need.save()
            compare(mock.calls, [], "no hour, never 20:04")
            compare(need.problem, "health-take-unreadable:20:4")
            verify(need.opened)
            over(hours[0], "1145", false)
            need.save()
            compare(mock.calls.pop().from, "11:45")
        }

        // An event's hours on its card: the end follows the start once it is whole; half typed as the
        // card's editor closes, nothing is written and it is said.
        function test_an_event_s_hours() {
            const from = new Date(2026, 11, 21, 10, 0).getTime() / 1000
            when.event = { uid: "demo", start: from, end: from + 3600, all_day: false }
            for (const [typed, start, end] of [["13:45", "13:45", "14:45"], ["1345", "13:45", "14:45"], ["20:4", "", ""], ["20:", "", ""], ["143", "", ""]]) {
                when.told = []
                mock.status = ""
                when.ask(away)
                tryVerify(() => when.opened, 2000)
                const hour = named(when.contentItem, "eventStartTime")
                compare(hour.text, "10:00")
                over(hour, typed, false)
                when.close()
                tryVerify(() => !when.visible, 2000)
                wait(0)
                compare(when.told.map(t => t.start.slice(11) + "-" + t.end.slice(11)), start === "" ? [] : [start + "-" + end], typed)
                compare(mock.status, start === "" ? "health-take-unreadable:" + typed : "")
            }
        }

        // An end typed beside a start that does not read, or before it, stays as typed once the start
        // is corrected; the length it gives is then the event's.
        function test_an_end_typed_stays_data() {
            return [{ tag: "on a phone", touch: true }, { tag: "on a computer", touch: false }]
        }
        function test_an_end_typed_stays(row) {
            touchTheme.touch = row.touch
            const from = new Date(2026, 11, 21, 10, 0).getTime() / 1000
            when.event = { uid: "demo", start: from, end: from + 3600, all_day: false }
            when.told = []
            when.ask(away)
            tryVerify(() => when.opened, 2000)
            const start = named(when.contentItem, "eventStartTime"), end = named(when.contentItem, "eventEndTime")
            const type = (field, typed) => {
                if (row.touch)
                    return over(field, typed, false)
                field.forceActiveFocus()
                field.selectAll()
                for (const digit of typed)
                    keyClick(digit)
            }
            type(start, "2077")
            type(end, "1830")
            compare(end.text, row.touch ? "1830" : "18:30")
            type(start, "1715")
            end.forceActiveFocus()
            compare([start.text, end.text], ["17:15", "18:30"], "the end typed")
            // From here on the end follows its start, as long as it said.
            type(start, "1615")
            compare(end.text, "17:30")
            // An end typed before the start: the start brought before it, the end stays.
            type(end, "0900")
            type(start, "0800")
            end.forceActiveFocus()
            compare([start.text, end.text], ["08:00", "09:00"])
            when.close()
            tryVerify(() => !when.visible, 2000)
            compare(when.told.map(t => t.start.slice(11) + "-" + t.end.slice(11)), ["08:00-09:00"])
        }

        // An end before its start, or at it: why it is not taken, in words, on the card and in the form;
        // never another end in its place.
        function test_an_end_before_its_start_is_said() {
            const from = new Date(2026, 11, 21, 10, 0).getTime() / 1000
            when.event = { uid: "demo", start: from, end: from + 3600, all_day: false }
            for (const typed of ["0900", "1000"]) {
                when.told = []
                mock.status = ""
                when.ask(away)
                tryVerify(() => when.opened, 2000)
                over(named(when.contentItem, "eventEndTime"), typed, false)
                when.close()
                tryVerify(() => !when.visible, 2000)
                wait(0)
                compare([when.told.length, mock.status], [0, "event-end-before-start"], typed)
                mock.calls = []
                eventForm.edit("", "2026-12-21", 10)
                tryVerify(() => eventForm.opened, 2000)
                eventForm.fill("Demo", "10:00", "11:00", "")
                over(named(eventForm.contentItem, "eventEndTime"), typed, false)
                eventForm.save()
                compare([mock.calls.length, eventForm.problem], [0, "event-end-before-start"], typed)
                over(named(eventForm.contentItem, "eventEndTime"), "1030", false)
                eventForm.save()
                compare(mock.calls.length, 1)
            }
        }

        function test_an_event_s_form() {
            eventForm.edit("", "2026-12-21", 10)
            tryVerify(() => eventForm.opened, 2000)
            eventForm.fill("Demo", "10:00", "11:00", "")
            over(named(eventForm.contentItem, "eventEndTime"), "20:4", false)
            eventForm.save()
            compare(mock.calls, [], "nothing saved")
            compare(eventForm.problem, "health-take-unreadable:20:4")
            over(named(eventForm.contentItem, "eventEndTime"), "2045", false)
            eventForm.save()
            compare([mock.calls[0].start.slice(11), mock.calls[0].end.slice(11)], ["10:00", "20:45"])
        }
    }
}
