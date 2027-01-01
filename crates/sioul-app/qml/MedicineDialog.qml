// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A medicine, new or changed, from the Health page: its name (its brand, or
// your word for it), its generic name (INN) and strength, optional, for a
// doctor or a pharmacist; its dose, when
// it is taken (at set times each day, its takes as rows, each its time and
// its own amount when it differs, and whether it goes with a meal:
// TakesEditor.qml; every few days; every few
// hours), until when, the prescription it comes with, paused for now; taken
// out after one question. When the page says the medicines' other settings
// are kept (`extras`): how often a dose not marked is reminded again (every
// 15 or 30 minutes, once only, or as the others), whether a prescription is
// needed to buy it (shown as it is read: unsaid, a medicine with a
// prescription needs one), and, without one, how many days of stock to keep
// ahead; one line while those settings have not joined the other devices. Made the first time it opens (HealthPage.qml).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: form

    required property var sioul
    required property var theme
    // The prescriptions it can come with, {id, title}, as they were when it
    // opened: not bound to the page's view, which a minute's change would
    // give again and the list's choice with it.
    property var prescriptions: []
    // The settings' meals a take can be tied to, as they were when it opened; null: no tie offered.
    property var meals: null
    // The medicines' other settings are kept ({waiting}: not yet on the other devices); null:
    // none of them shown, nothing of them saved.
    property var extras: null
    // « Rappeler encore »: every 15 minutes, every 30, once only (0), as the others (null).
    readonly property var repeats: [15, 30, 0, null]
    // « Ordonnance nécessaire pour l’acheter », as read; said by the person (before, or in this
    // form): unsaid, it follows the prescription chosen, and nothing of it is saved.
    property bool needsRead: false
    property bool needsSaid: false
    property bool needsTouched: false
    property bool needsOwn: false
    readonly property bool needs: form.needsTouched ? form.needsOwn : form.needsSaid ? form.needsRead : link.currentIndex > 0
    property string medicineId: ""
    property string problem: ""
    // The form as it was filled when it opened (`said`), for a medicine that exists: sent with it,
    // so that only what was changed here is written over what another device wrote meanwhile
    // (`health::apply_medicine`); null for a new one.
    property var loaded: null
    // The last Save wrote the medicine and not its other settings: the next one sends them whole.
    property bool owed: false
    // A medicine every few hours: its start as it came, and whether its first time was typed since.
    property string start: ""
    property bool startTyped: false
    // That first time as the form opened on it.
    property string startShown: ""
    // Whether it had been typed when its clock's panel opened: Esc there gives that back too.
    property bool typedBefore: false
    // A medicine every few days whose take is tied to a meal: the tie, {meal, when, minutes, said}; null none.
    property var tie: null
    readonly property var everies: ["day", "days", "hours"]
    readonly property var dateLocale: Qt.locale(form.sioul.text("qt-locale"))

    // Saved or taken out: the page reads its medicines again.
    signal saved

    // `medicine` as the page lists it, null for a new one; the prescriptions it can come with;
    // what else the page knows, when it does ({meals}: the settings' meals; {extras}: the
    // medicines' other settings are kept).
    function edit(medicine, prescriptions, more) {
        form.prescriptions = prescriptions
        form.meals = more && Array.isArray(more.meals) ? more.meals : null
        form.extras = more && more.extras ? more.extras : null
        repeat.currentIndex = Math.max(0, form.repeats.indexOf(medicine && medicine.repeat !== undefined ? medicine.repeat : null))
        form.needsRead = medicine ? medicine.needs_prescription === true : false
        form.needsSaid = medicine ? medicine.needs_prescription_said === true : false
        form.needsTouched = false
        needsBox.checked = Qt.binding(() => form.needs)
        ahead.value = medicine ? medicine.ahead_days || 0 : 0
        form.medicineId = medicine ? medicine.id : ""
        form.problem = ""
        medicineName.text = medicine ? medicine.name : ""
        generic.text = medicine ? medicine.generic || "" : ""
        strength.text = medicine ? medicine.strength || "" : ""
        since.date = medicine && medicine.since ? medicine.since : ""
        // Its usual amount: the one most takes have, each other take saying its own.
        medicineDose.text = medicine ? (medicine.usual !== undefined ? medicine.usual : medicine.dose) || "" : ""
        const schedule = medicine ? medicine.schedule : { every: "day", times: ["08:00"] }
        every.currentIndex = Math.max(0, form.everies.indexOf(schedule.every))
        takes.load(medicine && schedule.every === "day" ? medicine.takes : [], medicine ? medicine.ties_lost || [] : [])
        everyDays.value = schedule.every === "days" ? schedule.days : 2
        everyHours.value = schedule.every === "hours" ? schedule.hours : 6
        dayTime.text = schedule.every === "days" ? schedule.time : "08:00"
        // Today on this device's clock: toISOString would give the day in UTC, yesterday after midnight.
        from.date = schedule.every === "days" ? schedule.from : Qt.formatDate(new Date(), "yyyy-MM-dd")
        const start = schedule.every === "hours" ? new Date(schedule.from * 1000) : new Date()
        form.startShown = start.toTimeString().slice(0, 5)
        hourFrom.text = form.startShown
        form.start = schedule.every === "hours" ? Qt.formatDateTime(start, "yyyy-MM-ddTHH:mm:ss") : ""
        form.startTyped = false
        form.typedBefore = false
        form.tie = schedule.every === "days" && medicine.tie ? medicine.tie : null
        until.date = medicine && medicine.until ? medicine.until : ""
        link.currentIndex = medicine && medicine.prescription ? Math.max(0, form.prescriptions.findIndex(p => p.id === medicine.prescription) + 1) : 0
        paused.checked = medicine ? medicine.paused === true : false
        form.owed = false
        form.loaded = medicine ? form.said() : null
        form.open()
        medicineName.forceActiveFocus()
    }

    // The takes' ties as the schedule chosen has them: each take's, every day; the one tie shown,
    // every few days; none every few hours, nor from the takes' rows while they are hidden.
    function takesSaid(kind) {
        if (kind === "day")
            return takes.takes()
        if (kind === "days" && form.tie !== null)
            return [{ time: dayTime.said(), amount: "", meal: form.tie.meal, when: form.tie.when, minutes: form.tie.minutes }]
        const time = kind === "days" ? dayTime.said() : "00:00"
        return form.meals !== null || form.tie !== null ? [{ time: time, amount: "", meal: "", when: "", minutes: 0 }] : []
    }

    // What the form says now (`health::MedicineEdit`, `health::extras_edit`).
    function said() {
        const kind = form.everies[every.currentIndex]
        const today = Qt.formatDate(new Date(), "yyyy-MM-dd")
        const edit = {
            name: medicineName.text,
            generic: generic.text,
            strength: strength.text,
            since: since.date,
            dose: medicineDose.text,
            every: kind,
            takes: form.takesSaid(kind),
            days: everyDays.value,
            hours: everyHours.value,
            time: dayTime.said(),
            // Its first time not typed: its start as it came, and Sioul sets the rhythm. Typed,
            // even the same: that time today.
            from: kind !== "hours" ? from.date : form.start !== "" && !form.startTyped ? form.start : today + "T" + hourFrom.said(),
            typed: kind === "hours" && form.startTyped,
            until: until.date,
            prescription: link.currentIndex > 0 ? form.prescriptions[link.currentIndex - 1].id : "",
            paused: paused.checked
        }
        // The other settings, only where they are kept; whether it needs a prescription, only
        // as the person's own word.
        if (form.extras !== null) {
            edit.repeat = form.repeats[repeat.currentIndex]
            edit.ahead_days = ahead.value
            if (form.needsTouched || form.needsSaid)
                edit.needs_prescription = needsBox.checked
        }
        return edit
    }

    function save() {
        // Two takes tied the same way to one meal: said under the takes, nothing saved.
        if (every.currentIndex === 0 && takes.refused !== "") {
            form.problem = takes.refused
            return
        }
        // Its first hour emptied: no hour to begin from, and the earlier one is never kept in silence.
        if (form.everies[every.currentIndex] === "hours" && !/[0-9]/.test(hourFrom.text)) {
            form.problem = form.sioul.text("dose-time-wrong")
            return
        }
        const edit = form.said()
        // Ties whose take is gone leave with this save, as the form says.
        if (every.currentIndex === 0 && takes.lost.length > 0)
            edit.drop_lost = true
        if (form.loaded !== null)
            edit.loaded = form.loaded
        if (form.owed)
            edit.owed = true
        const answer = JSON.parse(form.sioul.saveMedicine(form.medicineId, JSON.stringify(edit)))
        if (answer.error) {
            form.problem = answer.error
            // Written, but for its other settings: this medicine from now on, never made again.
            if (answer.id) {
                form.medicineId = answer.id
                form.loaded = form.said()
                form.owed = true
                form.saved()
            }
            return
        }
        form.close()
        form.saved()
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(520, (parent ? form.roomWidth : 520) - 2 * form.theme.gap)
    title: form.medicineId === "" ? form.sioul.text("health-add-medicine") : form.sioul.text("health-medicine")

    // Many takes, a small window: the form scrolls, its buttons stay.
    contentItem: ScrollView {
        id: scroll

        implicitHeight: Math.min(grid.implicitHeight, (form.parent ? form.parent.height : 700) - 160)
        contentWidth: availableWidth
        clip: true

        GridLayout {
            id: grid

            width: scroll.availableWidth
            // On a phone, each label above its field: the takes keep the width.
            columns: form.width < 480 ? 1 : 2
            columnSpacing: 10
            rowSpacing: 8

            // Long labels wrap, in a column no wider than this: the fields keep the width.
            Label {
                Layout.maximumWidth: 170
                text: form.sioul.text("health-field-brand")
                wrapMode: Text.Wrap
                color: form.theme.muted
            }
            TextField {
                id: medicineName

                Layout.fillWidth: true
                placeholderText: form.sioul.text("health-field-brand-hint")
            }
            // For a doctor or a pharmacist: what is in it, whatever the brand.
            Label {
                Layout.maximumWidth: 170
                text: form.sioul.text("health-field-generic")
                wrapMode: Text.Wrap
                color: form.theme.muted
            }
            TextField {
                id: generic

                Layout.fillWidth: true
                placeholderText: form.sioul.text("health-field-generic-hint")
            }
            Label {
                Layout.maximumWidth: 170
                text: form.sioul.text("health-field-strength")
                wrapMode: Text.Wrap
                color: form.theme.muted
            }
            TextField {
                id: strength

                Layout.fillWidth: true
                placeholderText: form.sioul.text("health-field-strength-hint")
            }
            Label {
                text: form.sioul.text("health-field-dose")
                color: form.theme.muted
            }
            TextField {
                id: medicineDose

                Layout.fillWidth: true
                placeholderText: form.sioul.text("health-field-dose-hint")
            }
            Label {
                text: form.sioul.text("health-field-when")
                color: form.theme.muted
            }
            PlainComboBox {
                id: every

                Layout.fillWidth: true
                model: form.everies.map(e => form.sioul.text("health-every-" + e + "-choice"))
            }
            Label {
                visible: every.currentIndex === 0
                Layout.alignment: Qt.AlignTop
                Layout.topMargin: 10
                text: form.sioul.text("health-field-takes")
                color: form.theme.muted
            }
            TakesEditor {
                id: takes

                visible: every.currentIndex === 0
                Layout.fillWidth: true
                sioul: form.sioul
                theme: form.theme
                usual: medicineDose.text.trim()
                meals: form.meals
                // The refusal said in the form's last line goes once the takes are put right.
                onRefusedChanged: {
                    if (takes.refused === "")
                        form.problem = ""
                }
            }
            Label {
                visible: every.currentIndex === 1
                text: form.sioul.text("health-field-every-days")
                color: form.theme.muted
            }
            RowLayout {
                visible: every.currentIndex === 1
                spacing: 6

                SpinBox {
                    id: everyDays

                    from: 1
                    to: 90
                    editable: true
                }
                Label {
                    text: form.sioul.text(form.tie !== null ? "take-meal-else" : "health-field-at")
                    color: form.theme.muted
                }
                ClockField {
                    id: dayTime

                    theme: form.theme
                    sioul: form.sioul
                    exact: true
                    Accessible.name: form.sioul.text("health-field-at")
                }
            }
            // Its take tied to a meal: said; its time is then the fallback, as in the takes' rows.
            Item {
                visible: grid.columns > 1 && dayTie.visible
                Layout.preferredHeight: 1
            }
            Label {
                id: dayTie

                objectName: "medicineDaysTie"
                visible: every.currentIndex === 1 && form.tie !== null
                Layout.fillWidth: true
                text: form.tie !== null ? form.tie.said : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: form.theme.muted
            }
            Label {
                visible: every.currentIndex === 1
                text: form.sioul.text("health-field-from")
                color: form.theme.muted
            }
            DateField {
                id: from

                visible: every.currentIndex === 1
                theme: form.theme
                sioul: form.sioul
                locale: form.dateLocale
            }
            Label {
                visible: every.currentIndex === 2
                text: form.sioul.text("health-field-every-hours")
                color: form.theme.muted
            }
            RowLayout {
                visible: every.currentIndex === 2
                spacing: 6

                SpinBox {
                    id: everyHours

                    from: 1
                    to: 48
                    editable: true
                }
                Label {
                    text: form.sioul.text("health-field-from-time")
                    color: form.theme.muted
                }
                ClockField {
                    id: hourFrom

                    objectName: "medicineHourFrom"
                    theme: form.theme
                    sioul: form.sioul
                    exact: true
                    Accessible.name: form.sioul.text("health-field-from-time")
                    // A phone's keyboard may take the hour out and write the same one again by itself:
                    // typed, it goes through other texts on its way.
                    onTextEdited: {
                        if (/[0-9]/.test(hourFrom.text) && hourFrom.text !== form.startShown)
                            form.startTyped = true
                    }
                    onPanelOpenChanged: {
                        if (hourFrom.panelOpen)
                            form.typedBefore = form.startTyped
                    }
                    onGivenBack: form.startTyped = form.typedBefore
                }
            }

            // A dose reminded and not marked is reminded again: how often, for this medicine.
            Label {
                visible: repeat.visible
                Layout.maximumWidth: 170
                text: form.sioul.text("dose-repeat-setting")
                wrapMode: Text.Wrap
                color: form.theme.muted
            }
            PlainComboBox {
                id: repeat

                objectName: "medicineRepeat"
                visible: form.extras !== null
                Layout.fillWidth: true
                model: [form.sioul.textWith("dose-repeat-every", "minutes", "15"), form.sioul.textWith("dose-repeat-every", "minutes", "30"), form.sioul.text("dose-repeat-once"), form.sioul.text("dose-repeat-as-others")]
                Accessible.name: form.sioul.text("dose-repeat-setting")
            }
            Label {
                text: form.sioul.text("health-field-until")
                color: form.theme.muted
            }
            DateField {
                id: until

                theme: form.theme
                sioul: form.sioul
                locale: form.dateLocale
            }
            // When it was first taken, if you know: how long, said to a professional.
            Label {
                Layout.maximumWidth: 170
                text: form.sioul.text("health-field-since")
                wrapMode: Text.Wrap
                color: form.theme.muted
            }
            DateField {
                id: since

                theme: form.theme
                sioul: form.sioul
                locale: form.dateLocale
            }
            Label {
                text: form.sioul.text("health-field-prescription")
                color: form.theme.muted
            }
            PlainComboBox {
                id: link

                Layout.fillWidth: true
                model: [form.sioul.text("health-no-prescription")].concat(form.prescriptions.map(p => form.theme.plain(p.title)))
            }
            // Whether a pharmacy asks for a prescription: when it does not, it is bought at any
            // time, and some days of it are kept ahead.
            Item {
                visible: grid.columns > 1 && needsBox.visible
                Layout.preferredHeight: 1
            }
            WrapCheckBox {
                id: needsBox

                objectName: "medicineNeedsPrescription"
                visible: form.extras !== null
                Layout.fillWidth: true
                text: form.sioul.text("medicine-needs-prescription")
                onToggled: {
                    form.needsOwn = needsBox.checked
                    form.needsTouched = true
                }
            }
            Label {
                visible: aheadRow.visible
                Layout.maximumWidth: 170
                text: form.sioul.text("medicine-ahead")
                wrapMode: Text.Wrap
                color: form.theme.muted
            }
            RowLayout {
                id: aheadRow

                visible: form.extras !== null && !needsBox.checked
                spacing: 6

                SpinBox {
                    id: ahead

                    objectName: "medicineAhead"
                    from: 0
                    to: 365
                    editable: true
                    Accessible.name: form.sioul.text("medicine-ahead")
                }
                Label {
                    text: form.sioul.text("medicine-ahead-days")
                    color: form.theme.muted
                }
            }
            Item {
                visible: grid.columns > 1
                Layout.preferredHeight: 1
            }
            WrapCheckBox {
                id: paused

                Layout.fillWidth: true
                visible: form.medicineId !== ""
                text: form.sioul.text("health-pause")
            }
            // These settings wait until every device of the sharing reads them: said, in one line.
            Label {
                objectName: "medicineExtrasWaiting"
                visible: form.extras !== null && form.extras.waiting === true
                Layout.columnSpan: grid.columns
                Layout.fillWidth: true
                text: form.sioul.text("medicine-extras-waiting")
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: form.theme.muted
            }
            Label {
                visible: form.problem !== ""
                Layout.columnSpan: grid.columns
                Layout.fillWidth: true
                text: form.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: form.theme.warm
            }
        }
    }

    // The buttons inside an Item: a DialogButtonBox as the footer itself closes
    // the dialog on "Save" even when saving fails, and what went wrong is never read.
    footer: Item {
        implicitWidth: buttons.implicitWidth
        implicitHeight: buttons.implicitHeight

        DialogButtonBox {
            id: buttons

            anchors.fill: parent

            Button {
                text: form.sioul.text("ui-save")
                highlighted: true
                DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
            }
            Button {
                text: form.sioul.text("ui-cancel")
                DialogButtonBox.buttonRole: DialogButtonBox.RejectRole
            }
            Button {
                visible: form.medicineId !== ""
                flat: true
                text: form.sioul.text("health-remove")
                DialogButtonBox.buttonRole: DialogButtonBox.ActionRole
                onClicked: removeAsk.now().ask(medicineName.text, form.sioul.text("health-remove-medicine-ask"), form.sioul.text("health-remove"))
            }
            onAccepted: form.save()
            onRejected: form.close()
        }
    }

    // Taken out, once asked (out of the layout: Later is hidden).
    Later {
        id: removeAsk

        sourceComponent: Component {
            ConfirmDialog {
                sioul: form.sioul
                theme: form.theme
                onConfirmed: {
                    const problem = form.sioul.removeHealth(form.medicineId)
                    if (problem !== "")
                        form.sioul.status = problem
                    form.close()
                    form.saved()
                }
            }
        }
    }
}
