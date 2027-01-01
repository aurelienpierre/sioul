// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a medicine's form and a prescription's say when they save
// (MedicineDialog.qml, PrescriptionDialog.qml; docs/health.md): the form as it
// was filled beside what it says now, so that only what was changed is
// written; the start of a medicine every few hours as it came; a tie to a meal
// shown and kept every few days, and none left where the schedule takes none;
// a Save whose other settings were not written goes on with the medicine it
// made, never makes it twice. Made up. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 700
    height: 900

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property var asked: []
        property var answers: []

        function took(id, edit) {
            mock.asked.push({ id: id, edit: JSON.parse(edit) })
            return JSON.stringify(mock.answers.length > 0 ? mock.answers.shift() : { id: id === "" ? "new" : id })
        }
        function saveMedicine(id, edit) { return mock.took(id, edit) }
        function savePrescription(id, edit) { return mock.took(id, edit) }
        function papers() { return JSON.stringify({ store: true, problem: "", families: [] }) }
        function text(key) { return key === "qt-locale" ? "en_GB" : key }
        function textWith(key, name, value) { return key + ": " + value }
        function textCounted(key, n) { return key + " " + n }
        function textArgs(key, args) { return key + " " + args }
    }

    MedicineDialog {
        id: medicine

        sioul: mock
        theme: testTheme
    }
    PrescriptionDialog {
        id: prescription

        sioul: mock
        theme: testTheme
    }
    SignalSpy { id: medicineSaved; target: medicine; signalName: "saved" }

    TestCase {
        name: "MedicineForm"
        when: windowShown

        readonly property var meals: [{ id: "0", name: "Breakfast", at: "07:30", end: "08:00" }]

        function init() {
            mock.asked = []
            mock.answers = []
            medicineSaved.clear()
        }
        function cleanup() {
            medicine.close()
            prescription.close()
        }

        function last() { return mock.asked[mock.asked.length - 1] }

        // Every item under `item` that `match` accepts, depth first.
        function found(item, match) {
            let out = []
            for (let i = 0; i < item.children.length; ++i) {
                if (match(item.children[i]))
                    out.push(item.children[i])
                out = out.concat(found(item.children[i], match))
            }
            return out
        }

        // The list « every day, every few days, every few hours ».
        function schedule(index) {
            const box = found(medicine.contentItem, i => i instanceof ComboBox && i.count === 3)[0]
            verify(box, "the schedules' list")
            box.currentIndex = index
        }

        function test_a_form_only_opened_says_what_it_was_given() {
            const day = { id: "iron", name: "Iron", usual: "1 tablet", dose: "1 tablet", schedule: { every: "day", times: ["07:30", "20:00"] }, takes: [{ time: "07:30", amount: "", meal: "0", when: "before", minutes: 30 }, { time: "20:00", amount: "2 tablets" }] }
            medicine.edit(day, [], { meals: meals, extras: { waiting: false } })
            medicine.save()
            const edit = Object.assign({}, last().edit)
            const loaded = edit.loaded
            delete edit.loaded
            compare(JSON.stringify(edit), JSON.stringify(loaded), "nothing changed, nothing to write")
            compare(edit.drop_lost, undefined)
            compare(edit.takes[0].meal, "0")
        }

        function test_a_new_medicine_has_nothing_loaded() {
            medicine.edit(null, [], { meals: meals })
            medicine.save()
            compare(last().id, "")
            compare(last().edit.loaded, undefined)
        }

        function test_every_few_hours_keeps_its_start() {
            // Three days ago, with seconds of its own.
            const start = new Date(2026, 9, 3, 6, 10, 20)
            medicine.edit({ id: "syrup", name: "Syrup", schedule: { every: "hours", hours: 8, from: start.getTime() / 1000 } }, [], { meals: meals })
            medicine.save()
            compare(last().edit.from, "2026-10-03T06:10:20")
            compare(last().edit.loaded.from, "2026-10-03T06:10:20")
        }

        // Its first time typed, even the same: that time today.
        function test_a_first_time_typed_again_counts() {
            const start = new Date(2026, 9, 3, 8, 0, 0)
            medicine.edit({ id: "syrup", name: "Syrup", schedule: { every: "hours", hours: 8, from: start.getTime() / 1000 } }, [], { meals: meals })
            const field = findChild(medicine.contentItem, "medicineHourFrom")
            field.forceActiveFocus()
            field.selectAll()
            for (const digit of "0800")
                keyClick(digit)
            compare(field.clock, "08:00")
            const today = Qt.formatDate(new Date(), "yyyy-MM-dd")
            medicine.save()
            compare(last().edit.from, today + "T08:00")
            compare(last().edit.loaded.from, "2026-10-03T08:00:00")
        }

        // Its first hour emptied: said, and nothing sent; « 9:30 » is sent whole.
        function test_a_first_time_emptied_is_asked() {
            const start = new Date(2026, 9, 3, 8, 0, 0)
            medicine.edit({ id: "syrup", name: "Syrup", schedule: { every: "hours", hours: 8, from: start.getTime() / 1000 } }, [], { meals: meals })
            const field = findChild(medicine.contentItem, "medicineHourFrom")
            field.forceActiveFocus()
            field.selectAll()
            keyClick(Qt.Key_Delete)
            medicine.save()
            compare(mock.asked, [])
            compare(medicine.problem, "dose-time-wrong")
            verify(medicine.opened || medicine.visible)
            for (const key of "9:30")
                keyClick(key)
            medicine.save()
            compare(last().edit.from, Qt.formatDate(new Date(), "yyyy-MM-dd") + "T09:30")
            compare(last().edit.typed, true)
            // Every few days: the hidden first hour asks nothing.
            mock.asked = []
            medicine.edit({ id: "syrup", name: "Syrup", schedule: { every: "hours", hours: 8, from: start.getTime() / 1000 } }, [], { meals: meals })
            field.clear()
            schedule(1)
            medicine.save()
            compare(mock.asked.length, 1)
        }

        // The hour taken out and the same one written again at once, as a phone's keyboard does by
        // itself: nothing typed, the start as it came.
        function test_a_first_time_written_again_by_the_keyboard_is_not_typed() {
            const start = new Date(2026, 9, 3, 8, 0, 0)
            medicine.edit({ id: "syrup", name: "Syrup", schedule: { every: "hours", hours: 36, from: start.getTime() / 1000 } }, [], { meals: meals })
            const field = findChild(medicine.contentItem, "medicineHourFrom")
            field.clear()
            field.textEdited()
            field.insert(0, "08:00")
            field.textEdited()
            medicine.save()
            compare(last().edit.from, "2026-10-03T08:00:00")
            compare(last().edit.typed, false)
        }

        // An hour tried in the clock's panel and given up with Esc: nothing typed, its start as it came.
        function test_a_first_time_tried_and_given_up_is_not_typed() {
            const start = new Date(2026, 9, 3, 22, 0, 0)
            medicine.edit({ id: "syrup", name: "Syrup", schedule: { every: "hours", hours: 8, from: start.getTime() / 1000 } }, [], { meals: meals })
            const field = findChild(medicine.contentItem, "medicineHourFrom")
            field.openPanel()
            tryVerify(() => field.panelOpen)
            field.pickHour(23)
            compare(field.clock, "23:00")
            field.cancelPanel()
            compare(field.clock, "22:00")
            medicine.save()
            compare(last().edit.from, "2026-10-03T22:00:00")
            compare(last().edit.typed, false)
            // Another hour, then the first one again, then given up: not typed either.
            medicine.edit({ id: "syrup", name: "Syrup", schedule: { every: "hours", hours: 8, from: start.getTime() / 1000 } }, [], { meals: meals })
            field.openPanel()
            tryVerify(() => field.panelOpen)
            field.pickHour(23)
            field.pickHour(22)
            field.cancelPanel()
            medicine.save()
            compare(last().edit.from, "2026-10-03T22:00:00")
            compare(last().edit.typed, false)
            // Typed first, then a panel given up: typed still, even beside a new interval.
            medicine.edit({ id: "syrup", name: "Syrup", schedule: { every: "hours", hours: 8, from: start.getTime() / 1000 } }, [], { meals: meals })
            field.pickHour(21)
            field.openPanel()
            tryVerify(() => field.panelOpen)
            field.pickHour(23)
            field.cancelPanel()
            medicine.save()
            compare(last().edit.from, Qt.formatDate(new Date(), "yyyy-MM-dd") + "T21:00")
            compare(last().edit.typed, true)
            compare(last().edit.loaded.typed, false)
        }

        function test_every_few_days_shows_and_keeps_its_meal() {
            const patch = { id: "patch", name: "Patch", schedule: { every: "days", days: 3, time: "07:00", from: "2026-10-01" }, tie: { meal: "0", when: "before", minutes: 30, said: "30 min before Breakfast" } }
            medicine.edit(patch, [], { meals: meals })
            const line = findChild(medicine.contentItem, "medicineDaysTie")
            verify(line.visible)
            compare(line.text, "30 min before Breakfast")
            medicine.save()
            compare(last().edit.takes, [{ time: "07:00", amount: "", meal: "0", when: "before", minutes: 30 }])
            // Every few hours follows its last take: no meal left on it.
            medicine.edit(patch, [], { meals: meals })
            schedule(2)
            verify(!line.visible)
            medicine.save()
            compare(last().edit.takes.length, 1)
            compare(last().edit.takes[0].meal, "")
            compare(last().edit.loaded.takes[0].meal, "0")
        }

        function test_a_tie_of_the_hidden_rows_is_not_sent() {
            medicine.edit({ id: "iron", name: "Iron", schedule: { every: "day", times: ["07:30"] }, takes: [{ time: "07:30", amount: "", meal: "0", when: "before", minutes: 30 }] }, [], { meals: meals })
            schedule(1)
            medicine.save()
            verify(last().edit.takes.every(t => t.meal === ""))
        }

        function test_ties_whose_take_is_gone_leave_with_the_save() {
            medicine.edit({ id: "iron", name: "Iron", schedule: { every: "day", times: ["08:00"] }, takes: [{ time: "08:00", amount: "" }], ties_lost: ["07:30"] }, [], { meals: meals })
            medicine.save()
            compare(last().edit.drop_lost, true)
        }

        function test_a_medicine_made_without_its_settings_is_not_made_twice() {
            mock.answers = [{ id: "made", error: "settings not written" }]
            medicine.edit(null, [], { meals: meals, extras: { waiting: false } })
            medicine.save()
            verify(medicine.opened, "still open, the problem said")
            compare(medicine.problem, "settings not written")
            compare(medicineSaved.count, 1)
            medicine.save()
            compare(last().id, "made")
            compare(last().edit.owed, true)
            verify(last().edit.loaded)
            tryCompare(medicine, "opened", false)
        }

        function test_a_medicine_not_written_stays_new() {
            mock.answers = [{ error: "does not read" }]
            medicine.edit(null, [], { meals: meals })
            medicine.save()
            medicine.save()
            compare(last().id, "")
            compare(last().edit.owed, undefined)
        }

        function test_a_prescription_says_what_it_was_given_and_is_not_made_twice() {
            prescription.edit({ id: "thyroid", title: "Thyroid", medicines: [{ id: "iron", name: "Iron", schedule: { every: "day", times: ["08:00"] }, takes: [{ time: "08:00", amount: "" }], ties_lost: ["07:30"] }] })
            prescription.save()
            compare(last().edit.loaded.medicines[0].id, "iron")
            compare(last().edit.medicines[0].drop_lost, true)
            compare(last().edit.loaded.medicines[0].drop_lost, undefined)

            mock.answers = [{ id: "made", error: "settings not written", made: [{ id: "a", name: "Same" }, { id: "b", name: "Same" }] }]
            prescription.edit(null)
            prescription.addMedicine()
            prescription.addMedicine()
            const names = found(prescription.contentItem, i => i instanceof TextField && i.placeholderText === "health-field-brand")
            compare(names.length, 2)
            for (const field of names) {
                field.text = "Same"
                field.textEdited()
            }
            prescription.save()
            verify(prescription.opened)
            prescription.save()
            compare(last().id, "made")
            compare(last().edit.medicines.map(m => m.id), ["a", "b"])
            compare(last().edit.owed, true)
        }
    }
}
