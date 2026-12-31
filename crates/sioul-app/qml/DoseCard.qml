// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A dose's card, where you are (14 December 2026): one press on a dose opens
// it, in the agenda's Day, Week and What comes, Tasks ▸ The day and a phone's
// lists. Several medicines due at one minute share one mark, and the card
// holds each. Each dose as Health's list says it: today's from the Health
// job's one read (`doseCards`), another day's plainly from the health file
// (`doseDay(date)`). Its medicine and amount, the time due, whether it is
// marked taken and when, the meal it goes with ("with lunch"), when it was
// first reminded while it is open ("Reminded at 08:00."), how many its stock
// holds, the doubt when another device may know (never "not
// taken"), the answers that differ to choose between; and its medicine in
// full (generic name and strength, its times, until when). "Taken" marks it
// in one press through Health's own path (`setDoseTaken`; past its half hour
// the time it was taken is asked first, DoseTaken.qml), and the same button,
// "Undo" then, takes the mark back the same way, as Health's "Taken at"
// does. "Open in Health" shows its day there. A day to come says why it
// waits for its day; today's doses wait for the reading before offering
// anything, so that a dose taken never looks open. Health things have no
// address: no "Tied to it", no Add, no Link.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

CardFrame {
    id: card

    typeKind: "dose"
    typeWord: card.sioul.text("agenda-dose")

    required property var window
    // Its day ("2026-12-14"), the doses' keys at that minute ("<medicine>@<Unix
    // seconds>"), and its time on the clock ("08:00"), said while the reading comes.
    property string date: ""
    property var keys: []
    property string at: ""
    // Another day's doses, read plainly (`doseDay`); today's are the Health job's (`doseCards`).
    property var other: null
    readonly property bool isToday: card.date !== "" && card.date === card.window.today
    readonly property var day: card.isToday ? card.parsed(card.sioul.doseCards) : card.other
    // Today, until the job has read today (at the opening, after midnight): nothing offered.
    readonly property bool reading: card.isToday && (card.day === null || card.day.date !== card.date)
    readonly property var rows: card.reading || card.day === null ? [] : (card.day.rows || []).filter(row => card.keys.indexOf(row.key) >= 0)
    readonly property bool there: card.rows.length > 0
    readonly property bool several: card.rows.length > 1
    readonly property bool toCome: card.day !== null && !card.reading && card.date > card.window.today
    // A press waits for Sioul's answer, by its dose's key: a second press meanwhile writes
    // nothing. The button stays enabled, so that the keyboard's focus never leaves it.
    property string pending: ""
    // The keys shown, changed only when the doses at that minute change: each reading
    // (a minute, a press) changes the sections' words, never the sections, and the
    // keyboard's focus stays on the button pressed.
    property var shown: []

    function parsed(text) {
        if (!text)
            return null
        try {
            return JSON.parse(text)
        } catch (broken) {
            return null
        }
    }

    // Another day: read now. Today: the Health job asked to read, the card follows its answer.
    function read() {
        if (card.date === "")
            return
        if (card.isToday) {
            card.other = null
            card.sioul.refreshHealth()
        } else {
            const read = card.parsed(card.sioul.doseDay(card.date))
            card.other = read && read.rows ? read : null
        }
    }

    // A dose's row as read now, by its key; null when it is no longer there.
    function rowOf(key) {
        return card.rows.find(row => row.key === key) || null
    }

    // Its name for the host's head (Back's "‹ Thyrolan"), once read.
    onRowsChanged: {
        const keys = card.rows.map(row => row.key)
        if (JSON.stringify(keys) !== JSON.stringify(card.shown))
            card.shown = keys
        if (card.rows.length === 1)
            card.host.named("", card.rows[0].name)
    }
    onDateChanged: Qt.callLater(card.read)
    onKeysChanged: Qt.callLater(card.read)
    Component.onCompleted: card.read()

    Connections {
        target: card.sioul

        // A new reading: a press answered (or not) is shown as it now is.
        function onDoseCardsChanged() {
            card.pending = ""
        }
        // A medicine changed (here, from Health, on another device): another day read again.
        function onHealthViewChanged() {
            if (card.visible && !card.isToday)
                card.read()
        }
    }
    // Each minute while open: a dose comes due, passes its half hour, is marked on another device.
    Connections {
        target: card.window

        function onNowChanged() {
            if (card.visible && card.isToday)
                card.sioul.refreshHealth()
        }
    }
    // A press with no new reading after it (nothing changed): its button back after a while.
    Timer {
        interval: 3000
        running: card.pending !== ""
        onTriggered: card.pending = ""
    }

    // Taken, or the mark taken back, as Health's list does it: answers that
    // differ settled by "Taken"; past its half hour, the time asked first.
    function press(row) {
        if (card.pending === row.key)
            return
        if (row.choose) {
            card.answered(row.key, card.sioul.doseChoose(row.key, true))
            return
        }
        if (row.taken === "" && row.late) {
            card.window.askDose(row.key)
            return
        }
        card.answered(row.key, card.sioul.setDoseTaken(row.key, row.taken === ""))
    }

    function notTaken(row) {
        if (card.pending !== row.key)
            card.answered(row.key, card.sioul.doseChoose(row.key, false))
    }

    // What the writer said, in the status line as Health says it; read again either way.
    function answered(key, problem) {
        if (problem !== "") {
            card.sioul.status = problem
            card.pending = ""
        } else {
            card.pending = key
        }
        card.sioul.refreshHealth()
    }

    // Its day in Health, the dose lit there.
    function openHealth() {
        card.window.openHealthDay(card.date, card.rows.length > 0 ? card.rows[0].key : (card.keys[0] || ""))
    }

    iconName: "love"
    // The health file not read here (nothing kept of it either): no dose to name, never "gone".
    readonly property bool unread: card.day !== null && !card.reading && (card.day.unreadable || "") !== "" && !card.there

    title: card.reading || card.unread ? card.sioul.textWith("agenda-dose-at", "time", card.at) : !card.there ? card.sioul.text("card-gone") : card.several ? card.sioul.textWith("dose-card-doses-at", "time", card.rows[0].from) : card.rows[0].name
    when: !card.there ? "" : card.several ? card.day.title : card.day.title + " · " + card.rows[0].from
    editable: false
    why: card.reading ? card.sioul.text("dose-reading") : card.toCome && card.there ? card.sioul.text("dose-day-to-come") : ""

    // The health file not read here: said as Health's page says it, before anything else.
    Label {
        objectName: "doseUnreadable"
        visible: text !== ""
        Layout.fillWidth: true
        text: card.day !== null && !card.reading ? card.day.unreadable || "" : ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: card.theme.warm
    }

    Repeater {
        model: card.shown

        delegate: Section {
            id: dose

            required property string modelData
            readonly property var row: card.rowOf(dose.modelData) || ({ key: dose.modelData, name: "", dose: "", from: "", taken: "", late: false, doubt: "", doubt_off: [], choose: false, precise: "", schedule: "", ends: "", paused: false })
            readonly property bool taken: dose.row.taken !== ""
            // Today's alone are marked; never one of a day gone by or to come.
            readonly property bool markable: card.isToday && !card.reading
            readonly property string takeWords: card.sioul.text(dose.taken ? "ui-undo" : dose.row.late && !dose.row.choose ? "health-taken-when" : "health-taken")

            objectName: "doseSection"
            Layout.fillWidth: true
            theme: card.theme
            title: card.several ? dose.row.name : card.sioul.text("agenda-dose")

            // Its amount.
            CopyText {
                objectName: "doseAmount"
                visible: dose.row.dose !== ""
                Layout.fillWidth: true
                sioul: card.sioul
                theme: card.theme
                kind: "amount"
                text: dose.row.dose
                wrapMode: TextEdit.Wrap
            }
            // The meal it is tied to, in Health's words: « avec le déjeuner », « Déjeuner pas aujourd’hui ».
            Label {
                objectName: "doseMeal"
                visible: text !== ""
                Layout.fillWidth: true
                text: dose.row.meal || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: card.theme.text
            }
            // Reminded and not answered yet: when the first reminder came. Never « manqué ».
            Label {
                objectName: "doseRemindedAt"
                visible: !dose.taken && (dose.row.reminded_at || "") !== ""
                Layout.fillWidth: true
                text: visible ? card.sioul.textWith("dose-repeat-first", "first", dose.row.reminded_at) : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.features: { "tnum": 1 }
                color: card.theme.muted
            }
            // What its stock holds, when a supply follows its medicine. No colour.
            Label {
                objectName: "doseLeft"
                visible: (dose.row.left || "") !== "" || dose.row.recount === true
                Layout.fillWidth: true
                text: !visible ? "" : dose.row.recount === true ? card.sioul.text("dose-card-recount") : card.sioul.textWith("dose-card-left", "left", dose.row.left)
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: card.theme.muted
            }
            // Taken: when, as Health says it.
            Label {
                objectName: "doseTakenAt"
                visible: dose.taken
                Layout.fillWidth: true
                text: card.sioul.textWith("health-taken-at", "time", dose.row.taken)
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: card.theme.text
            }
            // Not marked here, and not known whether it was taken on another device: said, never
            // guessed; the answers that differ, both; "This device is off" for each device it names.
            DoubtLine {
                Layout.fillWidth: true
                sioul: card.sioul
                theme: card.theme
                doubt: dose.row.doubt
                offs: dose.row.doubt_off || []
                onSaidOff: card.sioul.refreshHealth()
            }
            Flow {
                visible: dose.markable && dose.row.name !== ""
                Layout.fillWidth: true
                spacing: 6

                // Taken in one press; once taken, the same button takes the mark back
                // (the keyboard's focus stays on it). Past its half hour: when, asked.
                Button {
                    objectName: "doseTake"
                    highlighted: !dose.taken
                    text: card.theme.plain(dose.takeWords)
                    Accessible.name: dose.taken ? card.sioul.textWith("dose-card-undo", "name", dose.row.name) : dose.takeWords + ", " + dose.row.name
                    onClicked: card.press(dose.row)
                }
                // Answers that differ on your devices: not taken, chosen.
                Button {
                    objectName: "doseNotTaken"
                    visible: dose.row.choose === true
                    flat: true
                    text: card.sioul.text("health-not-taken")
                    Accessible.name: card.sioul.text("health-not-taken") + ", " + dose.row.name
                    onClicked: card.notTaken(dose.row)
                }
            }
            // The medicine in full: its generic name and strength, its times, until when, paused.
            Label {
                visible: (dose.row.precise || dose.row.schedule || dose.row.ends || "") !== "" || dose.row.paused === true
                Layout.fillWidth: true
                Layout.topMargin: 4
                text: card.sioul.text("health-medicine")
                textFormat: Text.PlainText
                font.pixelSize: 12
                color: card.theme.muted
            }
            CopyText {
                objectName: "dosePrecise"
                visible: (dose.row.precise || "") !== ""
                Layout.fillWidth: true
                sioul: card.sioul
                theme: card.theme
                text: dose.row.precise || ""
                wrapMode: TextEdit.Wrap
            }
            CopyText {
                objectName: "doseSchedule"
                visible: (dose.row.schedule || "") !== ""
                Layout.fillWidth: true
                sioul: card.sioul
                theme: card.theme
                text: dose.row.schedule || ""
                wrapMode: TextEdit.Wrap
            }
            CopyText {
                objectName: "doseEnds"
                visible: (dose.row.ends || "") !== "" || dose.row.paused === true
                Layout.fillWidth: true
                sioul: card.sioul
                theme: card.theme
                text: [dose.row.ends || "", dose.row.paused === true ? card.sioul.text("health-paused") : ""].filter(words => words !== "").join(", ")
                wrapMode: TextEdit.Wrap
            }
        }
    }

    // Its day in Health, where its medicine and its prescription are changed.
    Link {
        objectName: "doseOpenHealth"
        Layout.fillWidth: true
        theme: card.theme
        text: card.sioul.text("dose-card-open-health")
        onActivated: card.openHealth()
    }
}
