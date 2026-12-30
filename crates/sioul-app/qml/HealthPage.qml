// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Health: its day as a list, ‹ › a day at a time (docs/health.md, "The
// page"): its meals, naps, night and doses in time order, each a tap away
// from what can change it, that day only: a quarter of an hour later,
// another time, other times, not that day, taken out; and one can be added
// for that day alone. The same day in time, among the rest, is the agenda's
// Day, and its week the agenda's Week (the unified agenda, part 5): Week here
// opens it, for one release. Today's doses say whether they are marked taken,
// and the doubt when another device may know: never "not taken". The
// medicines and the prescriptions are the page's content, after the day:
// under its list, or in a column of their own on a wide window
// (MedicinesSection.qml); their forms open from there. What is set once
// (where the errands go, the pause to move, the limit on chats) is behind the
// ⚙, with how often a dose not marked is reminded again; the usual meals, naps and night are in Settings ▸ Hours, and the page
// reads its days again when they change there (backend.rs, `save_needs`).
// Nothing counts what was not done.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window
    // Health switched off (Settings ▸ Features, docs/features.md): the page stays for the day's
    // meals, naps and night, the frame's; its medicines, prescriptions and doses leave (the
    // owner's decision 2 of 22 December 2026). It fails open: only a part listed is hidden.
    readonly property bool medicinesShown: {
        try {
            const hidden = JSON.parse(page.sioul.features || "{}").hidden
            return !(hidden && Array.isArray(hidden.parts) && hidden.parts.indexOf("medicines") >= 0)
        } catch (e) {
            return true
        }
    }

    // The page's view (`health::page`): the week of the day shown, its days' lists, and what only today says.
    property var shown: ({ week: { monday: "", today: "", days: [] }, missed: [], shared_note: "", reminded_there: "", unreadable: "", later: 15, any: true, medicines: [], prescriptions: [] })
    // The medicines, the prescriptions and the week's days, taken from the view
    // only when they change: the view comes again each minute, and their rows
    // stay as they are.
    property var medicines: []
    property var prescriptions: []
    property var weekDays: []
    // The day asked for ("2026-10-07"); the day shown is the view's, once it has it.
    property string wanted: page.iso(new Date())
    property var day: null
    // Shown from today: the page follows the days as they turn.
    property bool followsToday: true
    // A row under the pointer, or chosen ("date|key"): lit.
    property string hovered: ""
    property string chosen: ""
    // A row to bring into view, asked from the agenda (its key).
    property string reveal: ""
    signal revealed
    // A block's menu open (the window's pictures take it).
    property bool menuOpen: false
    // What a doctor or a pharmacist is shown, open over the window (ShowMedicines.qml).
    property bool professionalOpen: false
    // The record of sleep, open over the window (SleepNoted.qml).
    property bool sleepOpen: false
    // Back closes it first.
    readonly property bool canGoBack: page.professionalOpen || page.sleepOpen
    function back() {
        if (page.professionalOpen)
            professional.close()
        else if (page.sleepOpen)
            sleepNoted.close()
    }

    // « Sommeil noté… »: the record's diary (`doctor`: as shown to a doctor).
    function showSleepNoted(doctor) {
        sleepNoted.now().show(doctor === true)
    }
    // A phone, or a window as narrow: the header on two lines.
    readonly property bool narrow: page.width < 760
    // A window wide enough for a third column: the medicines and prescriptions
    // beside the day (and the week); else under the day's list.
    readonly property bool wide: page.width >= 1400
    readonly property int sideWidth: Math.round(Math.max(340, Math.min(440, page.width * 0.24)))
    readonly property var locale: Qt.locale(page.sioul.text("qt-locale"))
    readonly property bool onToday: page.day !== null && page.day.today

    function iso(d) {
        const pad = n => n < 10 ? "0" + n : String(n)
        return d.getFullYear() + "-" + pad(d.getMonth() + 1) + "-" + pad(d.getDate())
    }

    // The week: the agenda's Week, where it is drawn in time among the rest (for one
    // release, then the link goes); the day: this page (the window's pictures too).
    function showWeek() {
        page.window.showAgendaWeek()
    }

    function showDay() {
        page.window.page = 10
    }

    // The page's ⚙, made the first time (the window's pictures).
    function settingsPanel() {
        return settings.now()
    }

    function closeSettings() {
        settings.close()
    }

    // The medicines and the prescriptions brought into view: under the day's
    // list, scrolled to; in their own column, already there (the window's pictures).
    signal medicinesWanted

    function showMedicines() {
        page.medicinesWanted()
    }

    // A meal, a nap, the night or a dose of `date` (its key: "meal:1",
    // "sleep", a dose's), from the agenda: that day shown, its row lit and
    // brought into view once the day is there.
    function openRow(date, key) {
        page.goTo(date)
        page.chosen = date + "|" + key
        page.reveal = key
        page.revealOn = date
        page.pick()
    }

    // The day a row waits for (`openRow`): revealed when the view has it.
    property string revealOn: ""

    // A block of the day shown: its menu, or its form ("move", "times"); what is open; all closed.
    function showMenu(key) {
        const item = page.day ? page.day.items.find(i => i.key === key) : null
        if (item)
            needMenu.now().show(page.day, item, null)
    }

    function showChange(key, mode) {
        const item = page.day ? page.day.items.find(i => i.key === key) : null
        if (item)
            dayForm.now().edit(mode, page.day, item)
    }

    function openPopup() {
        const opened = form => form.item && form.item.opened
        if (opened(medicineForm))
            return medicineForm.item
        if (opened(prescriptionForm))
            return prescriptionForm.item
        return page.menuOpen ? needMenu.item : dayForm.item
    }

    function closePopups() {
        needMenu.close()
        dayForm.close()
        medicineForm.close()
        prescriptionForm.close()
    }

    // A medicine or a prescription, new (null) or changed: its form, made the
    // first time. The prescriptions it can come with as they are now: the
    // view coming again each minute leaves an open form alone.
    function editMedicine(medicine) {
        medicineForm.now().edit(medicine, page.prescriptions, { meals: page.shown.meals, extras: page.shown.medicine_extras })
    }

    function editPrescription(prescription) {
        prescriptionForm.now().edit(prescription, page.shown.meals)
    }

    // A prescription's medicines (its id), or all those taken now (""),
    // read-only over the whole window, for a doctor or a pharmacist.
    // Read off the window's thread (`actOff` "health-professional").
    function showProfessional(id) {
        page.actsOff.act("health-professional", { prescription: id }, () => page.sioul.healthForProfessional(id), view => {
            if (view.problem)
                page.sioul.status = view.problem
            else
                professional.now().show(JSON.stringify(view))
        })
    }
    readonly property ActsOff actsOff: ActsOff {
        sioul: page.sioul
    }

    // The view, for the window's pictures; closed.
    function professionalView() {
        return professional.now()
    }

    function closeProfessional() {
        professional.close()
    }

    // Fetched at the pharmacy today: the next visit is counted from today. Written by the
    // forms' thread, never the window's (`datedAct("refilled")`, `dated::act`): each asked and
    // not yet answered kept by its token, its prescription, a press while its own is asked
    // making nothing more; on the answer, its problem said in the status line, the week made again.
    property var fetchedPending: ({})
    function fetched(id) {
        if (Object.keys(page.fetchedPending).some(token => page.fetchedPending[token] === id))
            return
        const token = "refilled " + id + " " + Date.now()
        const pending = Object.assign({}, page.fetchedPending)
        pending[token] = id
        page.fetchedPending = pending
        page.sioul.datedAct(token, "refilled", JSON.stringify({ id: id }))
    }
    function fetchedHeard(token, answer) {
        if (!Object.prototype.hasOwnProperty.call(page.fetchedPending, token))
            return
        const pending = Object.assign({}, page.fetchedPending)
        delete pending[token]
        page.fetchedPending = pending
        page.said(JSON.parse(answer || "{}").problem || "")
        page.reload()
    }

    // « Lire une boîte »: the scan (CodeScan.qml), the camera on a phone. What it read is asked of
    // the forms' thread (`supplyAct("code-read")` with `health`: looked for among the medicines'
    // supplies alone). The supply that has the code: its card, which offers « Ajouter cette
    // boîte ». A medicine's code no supply has: « Cette boîte est : », asked once, then the
    // supply tied or made (`supplyAct("box-new")`) and its card. Any other code: one line said.
    // Nothing is added to a stock here: the card's own press does.
    property var boxAsked: ({})
    property int boxes: 0
    function readBox() {
        boxScan.now().begin()
    }
    function boxAct(act, args, more) {
        page.boxes += 1
        const token = "health-box " + Date.now() + " " + page.boxes
        const asked = Object.assign({}, page.boxAsked)
        asked[token] = Object.assign({ act: act }, more || {})
        page.boxAsked = asked
        page.sioul.supplyAct(token, act, JSON.stringify(args))
    }
    function boxRead(codes) {
        page.boxAct("code-read", { id: "", codes: codes, health: true }, { codes: codes })
    }
    function boxHeard(token, text) {
        if (!Object.prototype.hasOwnProperty.call(page.boxAsked, token))
            return
        const was = page.boxAsked[token]
        const asked = Object.assign({}, page.boxAsked)
        delete asked[token]
        page.boxAsked = asked
        const answer = JSON.parse(text || "{}")
        if ((answer.problem || "") !== "") {
            page.said(answer.problem)
            return
        }
        const read = answer.read || was.read || null
        // The supply tied or made for it: its card, with what the box said.
        if (was.act === "box-new") {
            if ((answer.id || "") !== "")
                page.window.openCard({ kind: "supply", itemId: answer.id, title: answer.title || "", code: { read: read, lookUp: false } })
            return
        }
        if (read === null || read.nothing)
            page.said(page.sioul.text("supplies-code-none"))
        else if (read.product)
            page.window.openCard({ kind: "supply", itemId: read.product.id, title: read.product.title, code: { read: read, lookUp: false } })
        else if (Array.isArray(read.which))
            boxWhich.now().ask(was.codes, read)
        else
            page.said(page.sioul.text("health-read-box-other"))
    }
    // « Cette boîte est : » answered: one of Health's medicines (its id), or another, named.
    function boxIs(codes, read, medicine, name) {
        page.boxAct("box-new", { id: "", codes: codes, medicine: medicine, name: name }, { read: read })
    }

    // The week of the day asked for, made again off the window's thread (`healthView`).
    function reload() {
        page.sioul.showHealthWeek(page.wanted)
    }

    // A dose writer's answer, said in the status line when it says something
    // went wrong (a dose of a day to come, a record that could not be written).
    function said(problem) {
        if (problem !== "")
            page.sioul.status = problem
    }

    function takeView() {
        if (page.sioul.healthView === "")
            return
        page.shown = JSON.parse(page.sioul.healthView)
        const medicines = page.shown.medicines || []
        const prescriptions = page.shown.prescriptions || []
        if (JSON.stringify(medicines) !== JSON.stringify(page.medicines))
            page.medicines = medicines
        if (JSON.stringify(prescriptions) !== JSON.stringify(page.prescriptions))
            page.prescriptions = prescriptions
        const days = page.shown.week.days || []
        if (JSON.stringify(days) !== JSON.stringify(page.weekDays))
            page.weekDays = days
        page.pick()
    }

    // The day asked for, once the view has its week; until then the one shown
    // stays. The same as before, it stays as it is: its timeline and its rows
    // are not made again each minute for nothing.
    function pick() {
        const days = page.weekDays
        const found = days.find(d => d.date === page.wanted)
        if (found) {
            if (JSON.stringify(found) !== JSON.stringify(page.day))
                page.day = found
        } else if (page.day === null && days.length > 0) {
            page.day = days.find(d => d.today) || days[0]
        }
        // A row asked for from the agenda, once its day is the one shown: brought into view.
        if (page.revealOn !== "" && page.day !== null && page.day.date === page.revealOn) {
            page.revealOn = ""
            Qt.callLater(page.revealed)
        }
    }

    // Let go after a while unseen (PageKeeper.qml): never while what a doctor is shown or the
    // record of sleep is open over the window, nor while a prescription's « fetched » waits for
    // its answer; made again at the day it showed (today's follows today) and its place in the
    // day's list, held in the keeper's memory (never written).
    readonly property bool keepMade: page.professionalOpen || page.sleepOpen || Object.keys(page.fetchedPending).length > 0 || Object.keys(page.boxAsked).length > 0
    function keptState() {
        return { day: page.followsToday ? "" : page.wanted, list: dayScroll.place() }
    }
    function restoreState(state) {
        if (!state)
            return
        if (state.day)
            page.goTo(state.day)
        dayScroll.restore(state.list)
    }
    // The place in the day's list, given back as above (in memory only).
    KeptScroll {
        id: dayScroll

        sioul: page.sioul
        writes: false
        view: listLoader.item as Item
    }

    function goTo(date) {
        page.wanted = date
        page.followsToday = date === page.window.today
        page.chosen = ""
        page.pick()
        page.reload()
    }

    // Past days are as they were: a week back at most.
    function earliest() {
        const d = new Date()
        d.setHours(12, 0, 0, 0)
        d.setDate(d.getDate() - 7)
        return d
    }

    // A day earlier or later.
    function move(steps) {
        const d = new Date(page.wanted + "T12:00:00")
        d.setDate(d.getDate() + steps)
        const first = page.earliest()
        page.goTo(page.iso(d < first ? first : d))
    }

    readonly property bool earlierAllowed: new Date(page.wanted + "T12:00:00") > page.earliest()

    function title() {
        return page.day ? page.day.title : ""
    }

    // A day's block changed, that day only (`health::change_need`): the page and the plan follow.
    function change(date, key, action, more) {
        const problem = page.sioul.changeNeed(JSON.stringify(Object.assign({ date: date, key: key, action: action }, more || {})))
        if (problem !== "")
            page.sioul.status = problem
    }

    // What can change a block that day: under `under` (its ⋯), else where the
    // pointer or the finger is (window.menuAt). Nothing for a past one, nor a
    // dose; a night not over is never past, whatever its day (after midnight,
    // the one begun the evening before: the core changes it as any to come).
    function openMenu(day, item, under) {
        if (item.kind === "dose" || item.past || (day.past && item.kind !== "sleep"))
            return
        needMenu.now().show(day, item, under || null, false)
    }

    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onHealthViewChanged() {
            page.takeView()
        }
        function onThingWritten(token, answer) {
            page.fetchedHeard(token, answer)
            page.boxHeard(token, answer)
        }

        // A dose marked, a medicine, a day or a watch's reading changed on another device: shown at once.
        function onSharedIn(stores) {
            if (page.visible && (stores.indexOf("state/health-state.toml") >= 0 || stores.indexOf("state/health-doses.toml") >= 0 || stores.indexOf("data/health.toml") >= 0 || stores.indexOf("data/health-days.toml") >= 0 || stores.indexOf("data/sleep/") >= 0 || stores.indexOf("data/readings/") >= 0))
                page.reload()
        }
    }

    // Another day when the clock turns past midnight, if the page showed today.
    function follow() {
        if (page.followsToday && page.wanted !== page.window.today)
            page.goTo(page.window.today)
        else
            page.reload()
    }

    onVisibleChanged: {
        if (page.visible)
            page.follow()
    }
    Component.onCompleted: {
        page.takeView()
        page.reload()
    }

    // Doses pass their time, and what is known of them from your other devices
    // ages: made again at each minute's turn of the window's clock while open,
    // and at once when the app comes back.
    Connections {
        target: page.window

        function onNowChanged() {
            if (page.visible)
                page.follow()
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: 8

        // ‹ The day › … Week (the agenda's); the settings. On a phone, on two lines.
        RowLayout {
            Layout.fillWidth: true
            spacing: 2

            ToolButton {
                text: "‹"
                font.pixelSize: 20
                enabled: page.earlierAllowed
                Accessible.name: page.sioul.text("agenda-earlier")
                onClicked: page.move(-1)
            }
            // As wide whatever the day: the arrows stay where they are.
            Label {
                Layout.fillWidth: page.narrow
                Layout.preferredWidth: page.narrow ? -1 : 300
                horizontalAlignment: Text.AlignHCenter
                text: page.title()
                textFormat: Text.PlainText
                font.pixelSize: 19
                elide: Text.ElideRight
                color: page.theme.text
            }
            ToolButton {
                text: "›"
                font.pixelSize: 20
                Accessible.name: page.sioul.text("agenda-later")
                onClicked: page.move(1)
            }
            Item {
                visible: !page.narrow
                Layout.fillWidth: true
            }
            // Back to today, from another day: nothing else moves when it shows.
            Button {
                visible: !page.narrow && !page.onToday
                flat: true
                text: page.sioul.text("agenda-today")
                onClicked: page.goTo(page.window.today)
            }
            WeekLink {
                visible: !page.narrow
            }
            ManualButton {
                visible: !page.narrow
                sioul: page.sioul
                theme: page.theme
                about: page.sioul.text("ui-health")
                place: "health#in-short"
            }
            SettingsGear {
                visible: !page.narrow
            }
        }
        RowLayout {
            visible: page.narrow
            Layout.fillWidth: true
            spacing: 4

            WeekLink {}
            Button {
                visible: !page.onToday
                flat: true
                text: page.sioul.text("agenda-today")
                onClicked: page.goTo(page.window.today)
            }
            Item {
                Layout.fillWidth: true
            }
            SettingsGear {}
        }

        // The health file could not be read here: said above the day and the
        // week alike, on every day, never read as no medicines (review of 36002ea, can-wait 12).
        Label {
            objectName: "health-unreadable"
            visible: (page.shown.unreadable || "") !== ""
            Layout.fillWidth: true
            text: page.shown.unreadable || ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: page.theme.warm
        }

        // Doses due while Sioul ran on none of your computers: a question on the
        // past, answered once; never a reminder to take one now. Made only then.
        // With Health switched off, not asked: its doses are no longer reminded (the question's
        // own logic is untouched; implementer 14's left-over, review 16 R16-6).
        Loader {
            objectName: "healthMissed"
            active: page.medicinesShown && page.shown.missed.length > 0
            visible: active
            Layout.fillWidth: true
            sourceComponent: missedComponent
        }

        // The day's list; on a wide window, the medicines and the prescriptions beside it.
        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: page.theme.gap

            // Made a moment after the first screen, without holding the window.
            Loader {
                id: listLoader

                Layout.fillWidth: true
                Layout.fillHeight: true
                asynchronous: true
                sourceComponent: dayListComponent
            }

            // Wide: their own column, its width kept from the start (nothing
            // moves when it comes). Made after the first screen, without holding the window.
            Loader {
                objectName: "health-medicines-side"
                visible: page.wide && page.medicinesShown
                active: page.wide && page.medicinesShown
                asynchronous: true
                Layout.preferredWidth: page.sideWidth
                Layout.fillHeight: true

                sourceComponent: Component {
                    ScrollView {
                        id: side

                        contentWidth: availableWidth
                        clip: true

                        // A medicine or a prescription added, changed or taken out: the column keeps
                        // its place (ListPlace.qml).
                        ListPlace {
                            id: sidePlace

                            view: side
                            rows: [[], []]
                            source: [page.medicines, page.prescriptions]
                        }

                        Medicines {
                            width: side.availableWidth
                            medicines: sidePlace.rows[0]
                            prescriptions: sidePlace.rows[1]
                        }
                    }
                }
            }
        }
    }

    // The week, drawn in time among the rest: the agenda's (for one release, then it goes).
    component WeekLink: Button {
        objectName: "healthWeekLink"
        flat: true
        text: page.sioul.text("health-week-in-agenda")
        onClicked: page.showWeek()
    }

    // The page's settings: what is set once (SettingsButton's look).
    component SettingsGear: ToolButton {
        icon.name: "settings-configure"
        icon.color: page.theme.text
        display: AbstractButton.IconOnly
        Accessible.name: page.sioul.text("ui-settings")
        ToolTip.visible: hovered
        ToolTip.text: page.sioul.text("ui-settings")
        ToolTip.delay: 300
        onClicked: settings.now().open()
    }

    // The medicines and the prescriptions, as the page lists them; their forms are the page's.
    component Medicines: MedicinesSection {
        sioul: page.sioul
        theme: page.theme
        medicines: page.medicines
        prescriptions: page.prescriptions
        onOpenMedicine: medicine => page.editMedicine(medicine)
        onOpenPrescription: prescription => page.editPrescription(prescription)
        // A program never, its folder instead (main.qml, `openFile`), as Papers opens it.
        onOpenPaper: file => page.window.openFile(page.theme.fileUrl(file))
        onFetched: id => page.fetched(id)
        onShowProfessional: id => page.showProfessional(id)
        onOpenSupply: id => page.window.openCard({ kind: "supply", itemId: id })
        onReadBox: page.readBox()
    }

    // The day's list: its whole-day events and errands, then its meals, naps,
    // night and doses in time order, each with what changes it; then one to add.
    Component {
        id: dayListComponent

        ScrollView {
            id: scroll

            // The day as its rows were last given: a meal, a nap or a dose added, moved or taken,
            // the list keeps its place (ListPlace.qml); another day starts at its top.
            readonly property var day: dayPlace.rows
            readonly property bool editable: scroll.day !== null && !scroll.day.past

            // A row brought into view, chosen in the timeline.
            function showRow(key) {
                const index = scroll.day ? scroll.day.items.findIndex(i => i.key === key) : -1
                const row = index >= 0 ? rows.itemAt(index) : null
                const flick = scroll.contentItem as Flickable
                if (!row || !flick)
                    return
                const top = row.y + listColumn.y
                dayPlace.leave()
                if (top < flick.contentY || top + row.height > flick.contentY + flick.height)
                    flick.contentY = Math.max(0, Math.min(top - 8, flick.contentHeight - flick.height))
            }

            Connections {
                target: page

                function onRevealed() {
                    scroll.showRow(page.reveal)
                }

                function onMedicinesWanted() {
                    const flick = scroll.contentItem as Flickable
                    dayPlace.leave()
                    if (flick && medicinesHere.visible)
                        flick.contentY = Math.max(0, Math.min(medicinesHere.y + listColumn.y - 8, flick.contentHeight - flick.height))
                }
            }

            contentWidth: availableWidth
            clip: true

            ListPlace {
                id: dayPlace

                view: scroll
                rows: null
                source: page.day
                scope: page.day ? page.day.date : ""
            }

            ColumnLayout {
                id: listColumn

                width: scroll.availableWidth
                spacing: 2

                // The widest time, measured in the rows' own type: the names line up.
                Label {
                    id: timeWidth

                    visible: false
                    // As the rows write it, spaces around the dash: measured narrower, the end time
                    // ran under each name (the real profile's review of 24 December 2026).
                    text: "00:00 – 00:00"
                    font.features: { "tnum": 1 }
                }

                // Whole-day events; a refill or a renewal from that day on.
                Repeater {
                    model: scroll.day ? scroll.day.lines : []

                    delegate: Label {
                        required property string modelData

                        Layout.fillWidth: true
                        Layout.bottomMargin: 4
                        text: modelData
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: 13
                        color: page.theme.muted
                    }
                }
                // Nothing set for the day; nothing set at all yet, with the first-run door to their
                // one place, Settings ▸ Hours (gone once one is set).
                Label {
                    visible: scroll.day !== null && scroll.day.items.length === 0
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    text: page.sioul.text(page.shown.any ? "health-day-nothing" : "health-day-empty")
                    wrapMode: Text.Wrap
                    color: page.theme.muted
                }
                Button {
                    objectName: "healthNeedsSet"
                    visible: scroll.day !== null && scroll.day.items.length === 0 && !page.shown.any
                    flat: true
                    icon.name: "go-next"
                    icon.color: page.theme.text
                    text: page.sioul.text("health-day-empty-set")
                    onClicked: page.sioul.reminderOpened("needs", "", "")
                }

                Repeater {
                    id: rows

                    model: scroll.day ? scroll.day.items.filter(item => page.medicinesShown || item.kind !== "dose") : []

                    delegate: Rectangle {
                        id: row

                        required property var modelData
                        // By its own day: today's list after midnight holds two nights, both "sleep".
                        readonly property string ident: (row.modelData.date || scroll.day.date) + "|" + row.modelData.key
                        readonly property string placeKey: row.ident
                        readonly property bool lit: page.hovered === row.ident || page.chosen === row.ident
                        readonly property bool isDose: row.modelData.kind === "dose"
                        // A meal, a nap or the night not over yet, on a day not past; the night not
                        // over on any day (after midnight, the one begun the evening before).
                        readonly property bool editable: !row.isDose && !row.modelData.past && (scroll.editable || row.modelData.kind === "sleep")
                        readonly property color ink: row.modelData.off || (row.modelData.past && row.modelData.taken === "") ? page.theme.muted : page.theme.text

                        Layout.fillWidth: true
                        implicitHeight: line.implicitHeight + 10
                        radius: 4
                        color: row.lit ? page.theme.hover : "transparent"

                        HoverHandler {
                            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                            onHoveredChanged: {
                                if (hovered)
                                    page.hovered = row.ident
                                else if (page.hovered === row.ident)
                                    page.hovered = ""
                            }
                        }
                        // Chosen, its block lit; a meal, a nap or the night: its card, where you are.
                        TapHandler {
                            onTapped: {
                                page.chosen = row.ident
                                const kind = row.modelData.kind === "sleep" ? "night" : row.modelData.kind
                                if (kind !== "dose")
                                    page.window.openCard({ kind: kind, srcDate: row.modelData.date || scroll.day.date, srcKey: row.modelData.key, title: row.modelData.name })
                            }
                        }
                        TapHandler {
                            acceptedButtons: Qt.RightButton
                            // A touch has no buttons: on a touch screen, the long press below.
                            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                            onTapped: eventPoint => {
                                page.window.menuAt = eventPoint.scenePosition
                                page.openMenu(scroll.day, row.modelData, null)
                            }
                        }
                        TapHandler {
                            id: rowHold

                            acceptedDevices: PointerDevice.TouchScreen
                            onLongPressed: {
                                page.window.menuAt = rowHold.point.scenePosition
                                page.openMenu(scroll.day, row.modelData, null)
                            }
                        }

                        // The first line: its time, its name, what changes it; under the
                        // name, how that day has it, and the doubt on a dose when there is one.
                        ColumnLayout {
                            id: line

                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.leftMargin: 6
                            anchors.rightMargin: 2
                            spacing: 0

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10

                                // Kept from–to (getting it ready, winding down included); a dose, its time.
                                Label {
                                    Layout.preferredWidth: timeWidth.implicitWidth + 2
                                    text: row.isDose ? row.modelData.from : row.modelData.from + " – " + row.modelData.to
                                    textFormat: Text.PlainText
                                    font.features: { "tnum": 1 }
                                    color: row.ink
                                }
                                // What is left of the line, however long the name: never wider than the screen.
                                Label {
                                    Layout.fillWidth: true
                                    Layout.preferredWidth: 1
                                    text: row.modelData.name + (row.modelData.dose !== "" ? "  ·  " + row.modelData.dose : "")
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    color: row.ink
                                }
                                // Taken: when, said plainly, as words (BareButton.qml); one click takes it back.
                                BareButton {
                                    visible: row.isDose && scroll.day.today && row.modelData.taken !== ""
                                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                                    text: page.theme.plain(page.sioul.textWith("health-taken-at", "time", row.modelData.taken))
                                    icon.name: "task-complete"
                                    icon.color: page.theme.text
                                    onClicked: doseButton.press()
                                }
                                // Not taken yet: the button to say it. More than half an hour
                                // late, when it was taken is asked (DoseTaken.qml).
                                Button {
                                    id: doseButton

                                    // Taken, or taken back; asked when, or which of two answers.
                                    function press() {
                                        // Answers that differ on your devices: you choose.
                                        if (row.modelData.choose) {
                                            page.said(page.sioul.doseChoose(row.modelData.key, true))
                                            page.reload()
                                            return
                                        }
                                        if (row.modelData.taken === "" && row.modelData.late) {
                                            page.window.askDose(row.modelData.key)
                                            return
                                        }
                                        page.said(page.sioul.setDoseTaken(row.modelData.key, row.modelData.taken === ""))
                                        page.reload()
                                    }

                                    visible: row.isDose && scroll.day.today && row.modelData.taken === ""
                                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                                    text: page.theme.plain(page.sioul.text(row.modelData.late && !row.modelData.choose ? "health-taken-when" : "health-taken"))
                                    onClicked: doseButton.press()
                                }
                                Button {
                                    visible: row.isDose && scroll.day.today && row.modelData.choose === true
                                    flat: true
                                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                                    text: page.sioul.text("health-not-taken")
                                    onClicked: {
                                        page.said(page.sioul.doseChoose(row.modelData.key, false))
                                        page.reload()
                                    }
                                }
                                // The quickest change, at hand: a quarter of an hour later; put back when taken out.
                                Button {
                                    objectName: "needRowLater"
                                    visible: row.editable
                                    flat: true
                                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                                    text: page.theme.plain(row.modelData.off ? page.sioul.text("need-put-back") : page.sioul.textWith("need-later-n", "minutes", String(page.shown.later)))
                                    onClicked: page.change(row.modelData.date || scroll.day.date, row.modelData.key, row.modelData.off ? "on" : "later")
                                }
                                ToolButton {
                                    id: more

                                    objectName: "needRowMore"
                                    visible: row.editable && !row.modelData.off
                                    icon.name: "overflow-menu"
                                    icon.color: page.theme.text
                                    Accessible.name: page.sioul.textWith("need-menu", "name", row.modelData.name)
                                    ToolTip.visible: hovered
                                    ToolTip.text: page.theme.plain(Accessible.name)
                                    ToolTip.delay: 400
                                    onClicked: page.openMenu(scroll.day, row.modelData, more)
                                }
                            }
                            Label {
                                visible: text !== ""
                                Layout.fillWidth: true
                                Layout.leftMargin: timeWidth.implicitWidth + 12
                                Layout.preferredWidth: 1
                                text: [row.modelData.detail, row.modelData.note].filter(t => t !== "").join("  ·  ")
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                font.pixelSize: 12
                                color: page.theme.muted
                            }
                            // Not marked here, and not known whether it was taken on another device: said,
                            // never guessed; "This device is off" for each device it names.
                            DoubtLine {
                                Layout.fillWidth: true
                                Layout.leftMargin: timeWidth.implicitWidth + 12
                                Layout.preferredWidth: 1
                                sioul: page.sioul
                                theme: page.theme
                                doubt: row.modelData.doubt
                                offs: row.modelData.doubt_off || []
                                onSaidOff: page.reload()
                            }
                        }
                    }
                }

                // One for this day only: a meal or a rest.
                Button {
                    visible: scroll.editable
                    Layout.topMargin: 4
                    flat: true
                    icon.name: "list-add"
                    icon.color: page.theme.text
                    text: page.sioul.text("need-add")
                    onClicked: dayForm.now().edit("add", scroll.day, null)
                }
                // The record of sleep, once it holds a line: a flat link, nothing else on the page.
                Button {
                    objectName: "healthSleepNoted"
                    visible: page.shown.sleep_noted === true
                    flat: true
                    text: page.sioul.text("sleep-noted-link")
                    onClicked: page.showSleepNoted()
                }
                // Your watch's readings, once one came, on today: plain numbers in one line, no grade, no colour.
                Label {
                    objectName: "healthWatch"
                    visible: scroll.day !== null && scroll.day.today && (page.shown.watch || "") !== ""
                    Layout.fillWidth: true
                    text: page.shown.watch || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: page.theme.muted
                }

                // How the day went, in the words said then; today in the evening, "Close the day" (DayReviewLine.qml, docs/reviews.md).
                DayReviewLine {
                    Layout.fillWidth: true
                    Layout.topMargin: 6
                    sioul: page.sioul
                    theme: page.theme
                    window: page.window
                    date: scroll.day !== null ? scroll.day.date : ""
                }

                // Today: what is not known of the doses marked elsewhere; where reminders come.
                Label {
                    readonly property string said: [page.shown.shared_note, page.shown.reminded_there].filter(t => t !== "").join(" ")

                    visible: scroll.day !== null && scroll.day.today && said !== ""
                    Layout.fillWidth: true
                    Layout.topMargin: 6
                    text: said
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: page.shown.shared_note !== "" ? page.theme.warm : page.theme.muted
                }

                // The medicines and the prescriptions, after the day (their own
                // column on a wide window); below the first screen of a phone.
                Loader {
                    id: medicinesHere

                    objectName: "health-medicines-below"
                    active: !page.wide && page.medicinesShown
                    visible: active
                    Layout.fillWidth: true
                    Layout.topMargin: 14
                    asynchronous: true
                    sourceComponent: Component {
                        Medicines {}
                    }
                }
                Item {
                    Layout.preferredHeight: page.theme.gap
                }
            }
        }
    }

    // Doses neither marked nor reminded: due while Sioul ran nowhere, or while it
    // ran but their reminder could not be shown. Did you take them?
    Component {
        id: missedComponent

        Panel {
            theme: page.theme

            ColumnLayout {
                anchors.fill: parent
                spacing: 6

                Repeater {
                    model: page.shown.missed

                    delegate: ColumnLayout {
                        id: missed

                        required property var modelData
                        required property int index

                        Layout.fillWidth: true
                        spacing: 2

                        // The question, above the first dose of its kind: Sioul closed,
                        // or its reminder not shown (health.rs, `missed_rows`).
                        Label {
                            visible: missed.index === 0 || page.shown.missed[missed.index - 1].question !== missed.modelData.question
                            Layout.fillWidth: true
                            Layout.topMargin: missed.index === 0 ? 0 : 6
                            Layout.bottomMargin: 4
                            text: missed.modelData.question
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font.weight: Font.DemiBold
                            color: page.theme.text
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 12

                            Label {
                                Layout.preferredWidth: 90
                                text: missed.modelData.time
                                textFormat: Text.PlainText
                                font.features: { "tnum": 1 }
                                color: page.theme.text
                            }
                            Label {
                                Layout.fillWidth: true
                                text: missed.modelData.name + (missed.modelData.dose !== "" ? "  ·  " + missed.modelData.dose : "")
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: page.theme.text
                            }
                            // When it was taken, asked (DoseTaken.qml).
                            Button {
                                text: page.sioul.text("health-taken-when")
                                onClicked: page.window.askDose(missed.modelData.key)
                            }
                            Button {
                                flat: true
                                text: page.sioul.text("health-not-taken")
                                onClicked: {
                                    page.sioul.doseNotTaken(missed.modelData.key)
                                    page.reload()
                                }
                            }
                        }
                        // Whether it was taken on another device is not known here: said, never
                        // guessed; "This device is off" for each device it names.
                        DoubtLine {
                            Layout.fillWidth: true
                            sioul: page.sioul
                            theme: page.theme
                            doubt: missed.modelData.doubt
                            offs: missed.modelData.doubt_off || []
                            onSaidOff: page.reload()
                        }
                    }
                }
            }
        }
    }

    // What can change a block, that day only.
    Later {
        id: needMenu

        sourceComponent: Component {
            NeedMenu {
                id: menu

                sioul: page.sioul
                theme: page.theme
                later: page.shown.later
                // Kept under the row's own day: the night's evening (after midnight, today's list
                // holds the night begun the evening before).
                onActed: action => page.change(menu.item.date || menu.day.date, menu.item.key, action)
                onFormAsked: mode => dayForm.now().edit(mode, menu.day, menu.item)
                onCookAsked: cookForm.now().ask(menu.item.date || menu.day.date, menu.item.key, menu.item.name)
                onOpened: page.menuOpen = true
                onClosed: page.menuOpen = false
            }
        }
    }

    // « Cuisiner… » from a meal's menu: a cooking tied « Avant » it (docs/tasks.md).
    Later {
        id: cookForm

        sourceComponent: Component {
            CookForm {
                sioul: page.sioul
                theme: page.theme
            }
        }
    }

    // A day's block moved, its times changed, or one added for that day.
    Later {
        id: dayForm

        sourceComponent: Component {
            NeedDayForm {
                sioul: page.sioul
                theme: page.theme
            }
        }
    }

    // A medicine, a prescription: new, changed, taken out. The page's own, so
    // that a form open stays open when their list moves to another column.
    Later {
        id: medicineForm

        sourceComponent: Component {
            MedicineDialog {
                sioul: page.sioul
                theme: page.theme
                onSaved: page.reload()
            }
        }
    }
    Later {
        id: prescriptionForm

        sourceComponent: Component {
            PrescriptionDialog {
                sioul: page.sioul
                theme: page.theme
                onSaved: page.reload()
            }
        }
    }

    // « Lire une boîte »: the scan's card, then « Cette boîte est : » for a code no supply has.
    Later {
        id: boxScan

        sourceComponent: Component {
            CodeScan {
                sioul: page.sioul
                theme: page.theme
                onRead: codes => page.boxRead(codes)
            }
        }
    }
    Later {
        id: boxWhich

        sourceComponent: Component {
            SafeDialog {
                id: which

                // The codes read and what they said (its `which`: Health's medicines, [{id, name}]).
                property var codes: []
                property var read: null

                // The medicine chosen (its id), or another one, named by hand.
                property string picked: ""
                property bool other: false

                function ask(codes, read) {
                    which.codes = codes
                    which.read = read
                    which.picked = ""
                    which.other = false
                    otherName.text = ""
                    which.open()
                }
                function chosen() {
                    if (which.other ? otherName.text.trim() === "" : which.picked === "")
                        return
                    which.close()
                    page.boxIs(which.codes, which.read, which.other ? "" : which.picked, which.other ? otherName.text.trim() : "")
                }

                objectName: "healthBoxWhich"
                parent: Overlay.overlay
                anchors.centerIn: parent
                modal: true
                width: Math.min(460, (parent ? which.roomWidth : 460) - 2 * page.theme.gap)
                title: page.sioul.text("supplies-box-which")

                header: DialogHead {
                    sioul: page.sioul
                    theme: page.theme
                    title: which.title
                    closes: false
                }

                contentItem: ScrollView {
                    id: whichScroll

                    implicitHeight: Math.min(whichColumn.implicitHeight, (which.parent ? which.roomHeight : 700) - 160)
                    contentWidth: availableWidth
                    clip: true

                    ColumnLayout {
                        id: whichColumn

                        width: whichScroll.availableWidth
                        spacing: 2

                        // What the box said: its expiry, its lot.
                        Label {
                            visible: text !== ""
                            Layout.fillWidth: true
                            Layout.bottomMargin: 6
                            text: which.read ? which.read.line || "" : ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: page.theme.muted
                        }
                        Repeater {
                            model: which.read ? which.read.which || [] : []

                            delegate: RadioButton {
                                required property var modelData

                                objectName: "healthBoxIs:" + modelData.id
                                Layout.fillWidth: true
                                text: page.theme.plain(modelData.name)
                                checked: !which.other && which.picked === modelData.id
                                onClicked: {
                                    which.other = false
                                    which.picked = modelData.id
                                }
                            }
                        }
                        // Another medicine: its name, typed.
                        RadioButton {
                            objectName: "healthBoxOther"
                            Layout.fillWidth: true
                            text: page.sioul.text("supplies-box-other")
                            checked: which.other
                            onClicked: {
                                which.other = true
                                otherName.forceActiveFocus()
                            }
                        }
                        TextField {
                            id: otherName

                            objectName: "healthBoxOtherName"
                            visible: which.other
                            Layout.fillWidth: true
                            placeholderText: page.sioul.text("supplies-box-other-name")
                            Accessible.name: page.sioul.text("supplies-box-other-name")
                            onAccepted: which.chosen()
                        }
                    }
                }

                footer: DialogFoot {
                    sioul: page.sioul
                    theme: page.theme
                    mainText: page.sioul.text("ui-ok")
                    mainEnabled: which.other ? otherName.text.trim() !== "" : which.picked !== ""
                    onAccepted: which.chosen()
                    onRejected: which.close()
                }
            }
        }
    }

    // The record of sleep (SleepNoted.qml), made the first time.
    Later {
        id: sleepNoted

        sourceComponent: Component {
            SleepNoted {
                sioul: page.sioul
                theme: page.theme
                onOpened: page.sleepOpen = true
                onClosed: page.sleepOpen = false
            }
        }
    }

    // What a doctor or a pharmacist is shown, made the first time.
    Later {
        id: professional

        sourceComponent: Component {
            ShowMedicines {
                sioul: page.sioul
                theme: page.theme
                onOpened: page.professionalOpen = true
                onClosed: page.professionalOpen = false
            }
        }
    }

    // What is set once: behind the ⚙.
    Later {
        id: settings

        sourceComponent: Component {
            HealthSettings {
                sioul: page.sioul
                theme: page.theme
                readingsAny: (page.shown.watch || "") !== ""
                onChanged: page.reload()
            }
        }
    }
}
