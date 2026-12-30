// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Health page's list after midnight (HealthPage.qml; docs/health.md,
// "Tonight"): today's list holds the night going on, kept under the evening
// before, and this evening's own; each row's changes are sent under its own
// day, never the day shown: its "15 min later", its menu (the alarm's switch)
// and its form. The medicines' column: a medicine's stock in its line, a
// press opening its supply's card; a take tied to a meal in words; « Lire une
// boîte » opening the scan, the box's card, or « Cette boîte est : »; a
// medicine's and a prescription's form given the settings' meals, a take's
// tie saved with it. On a
// stand-in for Sioul that keeps what it is asked. Made-up days far ahead and
// invented medicines. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 520
    height: 900

    Theme {
        id: testTheme
    }

    // The night going on (begun the evening before, its own day the 1st), lunch and this evening's night.
    function night(date, note) {
        return { key: "sleep", date: date, kind: "sleep", name: "Night", dose: "", from: "23:00", to: "07:30", at: "00:00", detail: "winding down, bed at 00:00", note: note, changed: false, added: false, quiet: false, off: false, past: false, minutes: 0, before: 60, after: 0, taken: "", late: false, doubt: "", doubt_off: [], choose: false, alarm: "07:30", alarm_skipped: false, alarm_open: true, waking: "07:30", rings: true }
    }

    QtObject {
        id: mock

        property var calls: []
        property string status: ""
        property string healthView: ""
        // The optional features (`sioul.features`): "" reads as every one on.
        property string features: ""
        signal sharedIn(var stores)
        signal modeChanged
        signal thingWritten(string token, string answer)

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        property int weeks: 0
        function showHealthWeek(day) {
            mock.weeks += 1
        }
        // A prescription fetched (`datedAct("refilled")`), answered late by a test; the old door counted.
        property var dated: []
        function datedAct(token, act, json) {
            mock.dated = mock.dated.concat([{ token: token, act: act, args: JSON.parse(json) }])
        }
        property int doors: 0
        function refilled(id) {
            mock.doors += 1
            return ""
        }
        function dayReviewLine(date) { return "null" }
        function textCounted(key, n) { return key + " " + n }
        // A medicine's and a prescription's form saved: what was sent, kept.
        property var saved: []
        function saveMedicine(id, json) {
            mock.saved = mock.saved.concat([{ what: "medicine", id: id, edit: JSON.parse(json) }])
            return "{}"
        }
        function savePrescription(id, json) {
            mock.saved = mock.saved.concat([{ what: "prescription", id: id, edit: JSON.parse(json) }])
            return "{}"
        }
        function papers() { return JSON.stringify({ families: [] }) }
        // A box read (`supplyAct("code-read")`), a supply tied or made (`"box-new"`): kept, answered by the test.
        property var acts: []
        function supplyAct(token, act, json) {
            mock.acts = mock.acts.concat([{ token: token, act: act, args: JSON.parse(json) }])
        }
        function changeNeed(edit) {
            mock.calls.push(JSON.parse(edit))
            return ""
        }
    }

    QtObject {
        id: shell

        property string today: "2096-10-02"
        property point menuAt: Qt.point(10, 10)
        property var opened: []
        property string page: "health"

        function openCard(ref) {
            shell.opened.push(ref)
        }
        function askDose(key) {}
        function showAgendaWeek(date) {}
    }

    Component {
        id: pageComponent

        HealthPage {
            width: root.width
            height: root.height
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    // Every object under `item` that `test` takes, once each, its popups' and loaders' own searched.
    function found(item, test) {
        const out = root.all(item, test, [])
        return out.filter((c, i) => out.indexOf(c) === i)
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
            if (kid.contentItem !== undefined && kid.contentItem !== null && kid.contentItem !== kid && seen.indexOf(kid.contentItem) < 0)
                root.all(kid.contentItem, test, out)
            if (kid.item !== undefined && kid.item !== null && typeof kid.item === "object" && kid.status !== undefined) {
                if (test(kid.item))
                    out.push(kid.item)
                root.all(kid.item, test, out)
            }
        }
        return out
    }

    TestCase {
        name: "HealthPage"
        when: windowShown

        function makePage() {
            mock.calls = []
            const page = createTemporaryObject(pageComponent, root)
            page.wanted = "2096-10-02"
            const lunch = { key: "meal:1", date: "2096-10-02", kind: "meal", name: "Lunch", dose: "", from: "12:10", to: "13:00", at: "12:30", detail: "", note: "", changed: false, added: false, quiet: false, off: false, past: false, minutes: 30, before: 20, after: 0, taken: "", late: false, doubt: "", doubt_off: [], choose: false, alarm: "", alarm_skipped: false, alarm_open: false, waking: "", rings: false }
            const today = { date: "2096-10-02", title: "Today, Tuesday 2 October", weekday: "Tue", number: 2, today: true, past: false, items: [root.night("2096-10-01", "going on"), lunch, root.night("2096-10-02", "this evening")], lines: [] }
            mock.healthView = JSON.stringify({ any: true, unreadable: "", week: { monday: "2096-10-01", today: "2096-10-02", days: [today] }, missed: [], shared_note: "", reminded_there: "", later: 15, medicines: [], prescriptions: [] })
            page.takeView()
            tryVerify(() => root.found(page, c => c.objectName === "needRowLater" && c.visible).length === 3, 3000, "the list made")
            // The list's place is put back once the window has laid its rows out (ListPlace.qml): a
            // press aimed at a row comes after that, as a person's does.
            wait(50)
            return page
        }

        // A prescription fetched today is written by the forms' thread (`datedAct("refilled")`,
        // `dated::act`): nothing on the window's thread, a second press while it is asked makes
        // nothing more, the week is made again on its answer alone, its problem said in the
        // status line; another asker's answer is not the page's.
        function test_a_prescription_fetched_waits_for_its_answer_once() {
            const page = makePage()
            mock.dated = []
            mock.doors = 0
            mock.status = ""
            const weeks = mock.weeks
            verify(!page.keepMade, "nothing asked: the page may be let go (PageKeeper.qml)")
            page.fetched("rx-1")
            verify(page.keepMade, "an act waiting for its answer keeps the page")
            page.fetched("rx-1")
            compare(mock.dated.length, 1, "one while it is asked")
            compare([mock.dated[0].act, mock.dated[0].args.id], ["refilled", "rx-1"])
            page.fetched("rx-2")
            compare(mock.dated.length, 2, "another prescription is its own")
            compare(mock.weeks, weeks, "nothing made again before its answer")
            mock.thingWritten("another", JSON.stringify({ kind: "dated", act: "refilled", key: "rx-1", problem: "elsewhere" }))
            compare(mock.status, "", "another asker's answer")
            mock.thingWritten(mock.dated[0].token, JSON.stringify({ kind: "dated", act: "refilled", key: "rx-1", problem: "health-unwritten" }))
            compare(mock.status, "health-unwritten", "its problem said")
            compare(mock.weeks, weeks + 1, "the week made again")
            mock.status = ""
            mock.thingWritten(mock.dated[1].token, JSON.stringify({ kind: "dated", act: "refilled", key: "rx-2", problem: "" }))
            compare(mock.status, "", "done: nothing said")
            compare(mock.weeks, weeks + 2)
            verify(!page.keepMade, "every answer come")
            page.fetched("rx-1")
            compare(mock.dated.length, 3, "asked again once answered")
            compare(mock.doors, 0, "nothing on the window's thread")
        }

        // Let go after a while unseen (PageKeeper.qml): made again at the day it showed; today's
        // follows today, nothing to give.
        function test_the_day_shown_comes_back() {
            const page = makePage()
            compare(page.keptState().day, "", "today: no day given, today followed")
            page.goTo("2096-10-01")
            const state = page.keptState()
            compare(state.day, "2096-10-01")
            const again = makePage()
            again.restoreState(state)
            compare([again.wanted, again.followsToday], ["2096-10-01", false], "the day it showed")
            // Asked another day then: that one.
            again.goTo("2096-10-03")
            compare(again.wanted, "2096-10-03")
        }

        // Health switched off (docs/features.md, the owner's decision 2 of 22 December 2026): the
        // page stays with the day's meals and nights; a dose's row and the medicines' column leave;
        // on again, they come back.
        function test_health_off_keeps_the_frame_and_hides_the_medicines() {
            mock.features = JSON.stringify({ hidden: { places: [], kinds: [], views: [], sections: [], parts: ["medicines"] } })
            mock.calls = []
            const page = createTemporaryObject(pageComponent, root)
            page.wanted = "2096-10-02"
            const dose = { key: "dose:iron", date: "2096-10-02", kind: "dose", name: "Iron", dose: "1 tablet", from: "08:00", to: "08:00", at: "08:00", detail: "", note: "", changed: false, added: false, quiet: false, off: false, past: false, minutes: 0, before: 0, after: 0, taken: "", late: false, doubt: "", doubt_off: [], choose: false, alarm: "", alarm_skipped: false, alarm_open: false, waking: "", rings: false }
            const today = { date: "2096-10-02", title: "Today", weekday: "Tue", number: 2, today: true, past: false, items: [root.night("2096-10-01", "going on"), dose, root.night("2096-10-02", "this evening")], lines: [] }
            const missed = [{ key: "dose:iron@1", question: "Taken?", time: "08:00", name: "Iron", dose: "1 tablet", doubt: "" }]
            mock.healthView = JSON.stringify({ any: true, unreadable: "", week: { monday: "2096-10-01", today: "2096-10-02", days: [today] }, missed: missed, shared_note: "", reminded_there: "", later: 15, medicines: [], prescriptions: [] })
            page.takeView()
            verify(!page.medicinesShown)
            compare(root.found(page, c => c.objectName === "healthMissed" && c.active).length, 0, "the missed doses' question not asked")
            tryVerify(() => root.found(page, c => c.objectName === "needRowLater" && c.visible).length === 2, 3000, "the two nights, the frame's")
            compare(root.found(page, c => (c.objectName === "health-medicines-side" || c.objectName === "health-medicines-below") && c.active).length, 0, "no medicines' column")
            mock.features = ""
            verify(page.medicinesShown, "on again")
            tryVerify(() => root.found(page, c => c.objectName === "healthMissed" && c.active).length === 1, 3000, "on again: asked")
        }

        // The page with two medicines: one followed by a supply, its takes tied to meals; one plain.
        function makeMedicines(width) {
            const page = makePage()
            page.width = width
            const view = JSON.parse(mock.healthView)
            view.medicines = [
                { id: "thyro", name: "Thyrolan", precise: "", amount: "1 tablet", paused: false, quiet: false, when: "30 min before breakfast  ·  with dinner", ends: "", stock: { supply: "thyrolan-75", words: "42 tablets, 42 doses, until 14 February" } },
                { id: "ferro", name: "Ferrolin", precise: "", amount: "", paused: false, quiet: false, when: "08:00", ends: "" }
            ]
            mock.healthView = JSON.stringify(view)
            page.takeView()
            tryVerify(() => root.found(page, c => c.objectName === "medicineStock").length === 2, 3000, "the medicines listed")
            return page
        }

        // A medicine followed by a supply says its stock in its line, in the supply's words; a
        // press on those words opens the supply's card. A take tied to a meal is said in words.
        // A medicine with no supply has no such line. On a phone and in a wide window's column,
        // nothing past the page's edge.
        function test_a_medicine_s_line_says_its_stock_and_opens_its_card() {
            for (const width of [412, 1500]) {
                shell.opened = []
                const page = makeMedicines(width)
                compare(root.found(page, c => (c.objectName === "health-medicines-side" || c.objectName === "health-medicines-below") && c.active).map(c => c.objectName).join(" "), width > 1400 ? "health-medicines-side" : "health-medicines-below")
                const stocks = root.found(page, c => c.objectName === "medicineStock" && c.visible)
                compare(stocks.map(c => c.text).join(" | "), "42 tablets, 42 doses, until 14 February", "the one that has a supply, at " + width)
                compare(root.found(page, c => c.visible && c.text === "30 min before breakfast  ·  with dinner").length, 1, "its takes with their meals, in words")
                verify(stocks[0].mapToItem(page, stocks[0].width, 0).x <= width + 0.5, "within the page at " + width)
                stocks[0].activated()
                compare(JSON.stringify(shell.opened), JSON.stringify([{ kind: "supply", itemId: "thyrolan-75" }]))
                page.destroy()
            }
        }

        // « Lire une boîte », beside « Ajouter un médicament »: the scan. A box of a supply Sioul
        // has: its card opens with what the box said, nothing added by itself. A medicine's code
        // no supply has: « Cette boîte est : », once; a medicine chosen, or another named, the
        // supply is tied or made and its card opens. Any other code: one line. The page is kept
        // while an answer is awaited.
        function test_read_a_box_opens_the_scan() {
            for (const width of [412, 1500]) {
                mock.acts = []
                mock.status = ""
                shell.opened = []
                const page = makeMedicines(width)
                const button = root.found(page, c => c.objectName === "medicinesReadBox" && c.visible)
                compare(button.length, 1)
                compare(button[0].text, "health-read-box")
                verify(button[0].mapToItem(page, button[0].width, 0).x <= width + 0.5, "within the page at " + width)
                button[0].clicked()
                const scan = root.found(page, c => c.chosenCode !== undefined && c.codes !== undefined)[0]
                verify(scan !== undefined && scan.opened, "the scan's card open")
                const code = { text: "0103400930000120", raw: "", symbology: "]d2", format: "DataMatrix", gs1: true }
                const reading = { kind: "gs1", gtin: "3400930000120", expiry: "2028-06-30", best_before: false, batch: "CD34", serial: "99887766554433", count: null, kilograms: null, link: "", text: "" }
                scan.read([code], false)
                scan.close()
                compare([mock.acts[0].act, mock.acts[0].args.id, mock.acts[0].args.health, mock.acts[0].args.codes[0].format], ["code-read", "", true, "DataMatrix"])
                verify(page.keepMade, "an answer awaited keeps the page")
                // A supply has this code: its card, with what the box said.
                mock.thingWritten(mock.acts[0].token, JSON.stringify({ kind: "supply", act: "code-read", id: "", problem: "", read: { reading: reading, line: "use by 30 June 2028", product: { id: "thyrolan-75", title: "Thyrolan 75" }, count: "", can_look_up: false, nothing: false } }))
                verify(!page.keepMade)
                compare([shell.opened.length, shell.opened[0].kind, shell.opened[0].itemId, shell.opened[0].code.read.reading.serial, shell.opened[0].code.lookUp], [1, "supply", "thyrolan-75", "99887766554433", false])
                compare(mock.acts.length, 1, "nothing added, nothing made")
                // No supply has it: asked once which medicine it is.
                page.boxRead([code])
                const unknown = { reading: reading, line: "use by 30 June 2028", product: null, count: "", can_look_up: false, nothing: false, which: [{ id: "thyro", name: "Thyrolan" }, { id: "ferro", name: "Ferrolin" }] }
                mock.thingWritten(mock.acts[1].token, JSON.stringify({ kind: "supply", act: "code-read", id: "", problem: "", read: unknown }))
                const which = root.found(page, c => c.objectName === "healthBoxWhich")[0]
                tryVerify(() => which.opened, 2000, "« Cette boîte est : »")
                compare(which.title, "supplies-box-which")
                const choices = root.found(which.contentItem, c => String(c.objectName).indexOf("healthBoxIs:") === 0)
                compare(choices.map(c => c.text).join(" "), "Thyrolan Ferrolin")
                const ok = root.found(which.footer, c => c.objectName === "dialogMain")[0]
                verify(!ok.enabled, "nothing chosen yet")
                choices[1].clicked()
                verify(ok.enabled)
                ok.clicked()
                verify(!which.opened)
                compare([mock.acts[2].act, mock.acts[2].args.medicine, mock.acts[2].args.name, mock.acts[2].args.codes[0].format], ["box-new", "ferro", "", "DataMatrix"])
                mock.thingWritten(mock.acts[2].token, JSON.stringify({ kind: "supply", act: "box-new", id: "ferrolin-80", title: "Ferrolin", problem: "" }))
                compare([shell.opened.length, shell.opened[1].itemId, shell.opened[1].title, shell.opened[1].code.read.reading.batch], [2, "ferrolin-80", "Ferrolin", "CD34"])
                // Another medicine, named by hand.
                page.boxRead([code])
                mock.thingWritten(mock.acts[3].token, JSON.stringify({ kind: "supply", act: "code-read", id: "", problem: "", read: unknown }))
                tryVerify(() => which.opened, 2000)
                verify(!ok.enabled, "asked anew: nothing chosen")
                root.found(which.contentItem, c => c.objectName === "healthBoxOther")[0].clicked()
                verify(!ok.enabled, "another medicine needs its name")
                root.found(which.contentItem, c => c.objectName === "healthBoxOtherName")[0].text = " Zincoral "
                ok.clicked()
                compare([mock.acts[4].act, mock.acts[4].args.medicine, mock.acts[4].args.name], ["box-new", "", "Zincoral"])
                mock.thingWritten(mock.acts[4].token, JSON.stringify({ kind: "supply", act: "box-new", id: "", problem: "supplies-refused" }))
                compare([mock.status, shell.opened.length], ["supplies-refused", 2], "refused: said, no card")
                // A code that is no medicine's; an image with nothing in it.
                mock.status = ""
                page.boxRead([code])
                mock.thingWritten(mock.acts[5].token, JSON.stringify({ kind: "supply", act: "code-read", id: "", problem: "", read: { reading: Object.assign({}, reading, { gtin: "4006381333931" }), line: "EAN", product: null, count: "", can_look_up: true, nothing: false } }))
                compare(mock.status, "health-read-box-other")
                page.boxRead([code])
                mock.thingWritten(mock.acts[6].token, JSON.stringify({ kind: "supply", act: "code-read", id: "", problem: "", read: { nothing: true } }))
                compare([mock.status, shell.opened.length, mock.acts.length], ["supplies-code-none", 2, 7])
                page.destroy()
            }
        }

        // A medicine as its form reads it: every day, two takes, the second tied to lunch.
        function tiedMedicine() {
            return { id: "thyro", name: "Thyrolan", generic: "", strength: "", since: "", usual: "1 tablet", dose: "1 tablet", schedule: { every: "day", times: ["08:00", "12:30"] }, takes: [{ time: "08:00", amount: "" }, { time: "12:30", amount: "", meal: "1", when: "with", minutes: 0 }], ties_lost: ["07:30"], until: "", prescription: "", paused: false, precise: "", amount: "1 tablet", quiet: false, when: "08:00  ·  with lunch", ends: "" }
        }
        // The page's view with that medicine, its prescription, and the settings' meals when `meals` is given.
        function tiedView(page, meals) {
            const view = JSON.parse(mock.healthView)
            view.medicines = [tiedMedicine()]
            view.prescriptions = [{ id: "rx-1", title: "Thyroid", prescriber: "", until: "", note: "", paper: "", next: [], covers: "", lines: [], medicines: [tiedMedicine()] }]
            if (meals)
                view.meals = meals
            mock.healthView = JSON.stringify(view)
            page.takeView()
            tryCompare(page, "medicines", view.medicines)
        }

        // A medicine's form and a prescription's are given the settings' meals as the page's view
        // has them: each take shows its tie, and the tie is saved with the take. Two takes tied
        // the same way to one meal: nothing saved, said in the form. A view without the meals:
        // the forms as they were, the takes saved as {time, amount}.
        function test_a_form_ties_a_take_to_a_meal_and_saves_it() {
            const meals = [{ id: "0", name: "Breakfast", at: "07:30", end: "08:00" }, { id: "1", name: "Lunch", at: "12:30", end: "13:15" }]
            const editorOf = form => root.found(form.contentItem, c => c.takes !== undefined && c.usualTime !== undefined)[0]
            const whens = form => root.found(form.contentItem, c => c.objectName === "takeWhen")
            mock.saved = []
            const page = makePage()
            page.width = 412
            tiedView(page, meals)
            page.editMedicine(page.medicines[0])
            const form = root.found(page, c => c.medicineId !== undefined && c.everies !== undefined)[0]
            tryVerify(() => form.opened, 2000)
            const editor = editorOf(form)
            compare(editor.meals, meals, "the settings' meals, as the page's view has them")
            compare(editor.lost, ["07:30"])
            tryVerify(() => whens(form).length === 2 && whens(form)[1].visible, 2000)
            compare(whens(form).map(c => c.currentIndex), [0, 2])
            // The first take, before breakfast: saved with its tie and its time.
            whens(form)[0].activated(1)
            form.save()
            compare(mock.saved.length, 1)
            compare([mock.saved[0].what, mock.saved[0].id], ["medicine", "thyro"])
            compare(mock.saved[0].edit.takes, [{ time: "07:00", amount: "", meal: "0", when: "before", minutes: 30 }, { time: "12:30", amount: "", meal: "1", when: "with", minutes: 0 }])
            // Two takes with lunch: refused, nothing saved, the form still open.
            page.editMedicine(page.medicines[0])
            whens(form)[0].activated(2)
            root.found(form.contentItem, c => c.objectName === "takeMeal")[0].activated(1)
            form.save()
            compare([mock.saved.length, form.opened, form.problem], [1, true, "take-meal-twice:Lunch"])
            whens(form)[0].activated(0)
            compare(form.problem, "", "put right: no longer said")
            form.close()
            // The prescription's form: its medicines' takes through the same editor.
            page.editPrescription(page.prescriptions[0])
            const rx = root.found(page, c => c.prescriptionId !== undefined && c.addMedicine !== undefined)[0]
            tryVerify(() => rx.opened && whens(rx).length === 2, 2000)
            compare(editorOf(rx).meals, meals)
            compare(whens(rx).map(c => c.currentIndex), [0, 2])
            whens(rx)[0].activated(2)
            root.found(rx.contentItem, c => c.objectName === "takeMeal")[0].activated(1)
            rx.save()
            compare([mock.saved.length, rx.opened, rx.problem], [1, true, "take-meal-twice:Lunch"], "refused there too")
            whens(rx)[0].activated(3)
            rx.save()
            compare(mock.saved.length, 2)
            compare(mock.saved[1].edit.medicines[0].takes, [{ time: "13:15", amount: "", meal: "1", when: "after", minutes: 0 }, { time: "12:30", amount: "", meal: "1", when: "with", minutes: 0 }])
            page.destroy()
            // A view that does not say the meals: no choice, and takes as they were sent before.
            const old = makePage()
            tiedView(old, null)
            const plain = Object.assign(tiedMedicine(), { takes: [{ time: "08:00", amount: "" }, { time: "12:30", amount: "" }] })
            old.editMedicine(plain)
            const oldForm = root.found(old, c => c.medicineId !== undefined && c.everies !== undefined)[0]
            tryVerify(() => oldForm.opened, 2000)
            compare(editorOf(oldForm).meals, null)
            compare(whens(oldForm).filter(c => c.visible).length, 0)
            oldForm.save()
            compare(mock.saved[2].edit.takes, [{ time: "08:00", amount: "" }, { time: "12:30", amount: "" }])
            compare(Object.keys(mock.saved[2].edit).sort().join(" "), "days dose every from generic hours name paused prescription since strength takes time until", "nothing more sent than before")
            old.destroy()
        }

        // Each row's "15 min later" is sent under its own day: the night going on under the evening before.
        function test_a_row_s_change_is_kept_under_its_own_day() {
            const page = makePage()
            const later = root.found(page, c => c.objectName === "needRowLater" && c.visible)
            mouseClick(later[0])
            mouseClick(later[2])
            compare(mock.calls.map(c => [c.date, c.key, c.action].join(" ")).join(" | "), "2096-10-01 sleep later | 2096-10-02 sleep later")
        }

        // A row's time column holds its whole « 23:00 – 07:30 »: the name after it, never over its end
        // (the real profile's review of 24 December 2026: the end time under each name).
        function test_a_row_s_time_stands_clear_of_its_name() {
            const page = makePage()
            const times = root.found(page, c => c.visible && c.text === "23:00 – 07:30")
            verify(times.length > 0, "the night's time")
            const time = times[0]
            verify(time.contentWidth <= time.width + 0.5, "its words within its column: " + time.contentWidth + " in " + time.width)
            const name = root.found(time.parent, c => c.visible && c.text === "Night")[0]
            verify(name !== undefined && name.mapToItem(time.parent, 0, 0).x >= time.mapToItem(time.parent, time.contentWidth, 0).x, "the name after it")
        }

        // Its menu: the alarm's switch of the night going on, sent under the evening before.
        function test_a_row_s_menu_is_kept_under_its_own_day() {
            const page = makePage()
            const more = root.found(page, c => c.objectName === "needRowMore" && c.visible)
            compare(more.length, 3)
            mouseClick(more[0])
            tryVerify(() => page.menuOpen, 2000, "the night's menu open")
            const menu = root.found(page, c => c.acted !== undefined && c.formAsked !== undefined)[0]
            const switches = () => root.found(menu.contentItem, c => c.objectName === "needAlarm" && c.visible)
            compare(switches().length, 1, "the switch in the night's menu")
            const alarm = switches()
            verify(alarm[0].checked, "it rings")
            alarm[0].triggered()
            compare(mock.calls.map(c => [c.date, c.key, c.action].join(" ")).join(" | "), "2096-10-01 sleep no-alarm")
        }

        // Its form ("Change its times…"): saved under the night's own day too.
        function test_a_row_s_form_is_kept_under_its_own_day() {
            const page = makePage()
            page.showChange("sleep", "times")
            const form = root.found(page, c => c.keptKey !== undefined && c.ownDate !== undefined)
            compare(form.length, 1)
            compare(form[0].keptKey, "need:2096-10-01|sleep|times")
            form[0].save()
            compare(mock.calls.map(c => [c.date, c.key, c.action].join(" ")).join(" | "), "2096-10-01 sleep times")
        }
    }
}
