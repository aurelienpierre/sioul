// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Correct… » on a letter read from a scan (docs/porch.md, "Paper letters"): who sent it, their
// address, its subject, what it is, its dates, its amount and its reference, each as its record
// holds it. Whom it is for is only shown, with the card's « For… » to choose the persons. Save writes the fields changed alone, and the person has then said
// them; « Everything is right » says every field shown that is not empty. « Read again » puts what its kept text says
// now in the fields nobody confirmed and nobody typed in here; nothing is written before Save. Read
// and written off the window's thread (`actOff` "letter-record", `letters::record_act`). Beside a
// field: « to check » where its value is a guess or an agent's, nothing otherwise.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: form

    // It keeps the key of its thing from its opening: it stays as the page under it is read again.
    readonly property bool keepsItsThing: true

    required property var sioul
    required property var theme
    property string letterId: ""
    property string problem: ""
    // What « Read again » found, in a sentence.
    property string note: ""
    // The letter as `letters::record_act` opened it: {file, gone, task, event, sent, kinds, whom: {persons, for}, fields: {<id>: {was, shown, check}}}.
    property var record: ({ fields: {}, kinds: [] })
    // The values it opened with, by field (FormField.qml, `given`).
    property var first: ({})
    // The values last put in the fields, by field: as opened, then as read again.
    property var values: ({})
    // The fields whose value is a guess or an agent's.
    property var checks: ({})
    // Which opening these values are of: what was typed in the one before is over.
    property int opening: 0
    // An answer is waited for: no second press.
    property bool busy: false
    readonly property var fields: ["sender", "sender_address", "subject", "kind", "dated", "amount", "deadline", "appointment", "reference"]

    // The words that set the deadline last read again, {date, words}: saved with that day.
    property var why: ({})
    // Whom it is for, {persons, for}; and whether there are persons to choose from.
    property var whom: ({})
    property bool choosable: false

    signal saved
    // « For… » pressed: the persons' menu, with the letter's own ticked.
    signal whomWanted(var letter)
    // The letter is gone, or its list does not read: said where the form was asked.
    signal refused(string why)

    readonly property ActsOff actsOff: ActsOff {
        sioul: form.sioul
    }

    function ask(args, then) {
        form.busy = true
        form.actsOff.act("letter-record", args, () => "{}", answer => {
            form.busy = false
            then(answer)
        })
    }

    function edit(id) {
        if (form.busy)
            return
        form.ask({ verb: "open", id: id }, answer => {
            if ((answer.problem || "") !== "" || !answer.fields) {
                form.refused(answer.problem || "")
                return
            }
            form.letterId = id
            form.problem = ""
            form.note = ""
            form.record = answer
            form.why = {}
            form.whom = answer.whom || {}
            const values = {}
            const checks = {}
            for (const field of form.fields) {
                values[field] = answer.fields[field].shown
                checks[field] = answer.fields[field].check === true
            }
            form.first = values
            form.values = values
            form.checks = checks
            form.opening += 1
            for (const field of form.fields)
                form.put(field, values[field])
            form.open()
            formScroll.contentItem.contentY = 0
            // On a phone, the keyboard comes with the field touched, not over the form as it opens.
            if (form.theme.touch !== true)
                senderField.forceActiveFocus(Qt.TabFocusReason)
        })
    }

    function put(field, value) {
        const words = { sender: senderField, sender_address: addressField, subject: subjectField, amount: amountField, reference: referenceField }[field]
        if (words !== undefined)
            words.text = value
        else if (field === "kind")
            kindBox.currentIndex = Math.max(0, form.record.kinds.findIndex(k => k.id === value))
        else if (field === "dated")
            datedField.date = value
        else if (field === "deadline")
            deadlineField.date = value
        else if (field === "appointment") {
            appointmentField.date = value.split("T")[0]
            timeField.text = value.split("T")[1] || ""
        }
    }

    // What a field holds now, as its record writes it.
    function now(field) {
        switch (field) {
        case "sender":
            return senderField.text
        case "sender_address":
            return addressField.text
        case "subject":
            return subjectField.text
        case "kind":
            return kindBox.currentIndex >= 0 && kindBox.currentIndex < form.record.kinds.length ? form.record.kinds[kindBox.currentIndex].id : ""
        case "dated":
            return datedField.date
        case "amount":
            return amountField.text
        case "deadline":
            return deadlineField.date
        case "appointment":
            return appointmentField.date + (/[0-9]/.test(timeField.text) ? "T" + timeField.said() : "")
        case "reference":
            return referenceField.text
        }
        return ""
    }

    // Chosen with « For… » while the form is open: whom it is for now, and what went wrong.
    function readWhom(problem) {
        if (!form.opened)
            return
        form.problem = problem || ""
        const opening = form.opening
        form.actsOff.act("letter-record", { verb: "whom", id: form.letterId }, () => "{}", answer => {
            if (answer.persons !== undefined && opening === form.opening)
                form.whom = answer
        })
    }

    // « to check » beside a field, until its value is another.
    function toCheck(field, now) {
        return form.checks[field] === true && now === form.values[field]
    }
    function nameOf(key, field, now) {
        return form.toCheck(field, now) ? form.sioul.text(key) + ", " + form.sioul.text("letter-record-check") : form.sioul.text(key)
    }

    function readAgain() {
        if (form.busy)
            return
        form.problem = ""
        form.ask({ verb: "read", id: form.letterId }, answer => {
            form.note = answer.problem || ""
            const found = answer.fields || {}
            const values = Object.assign({}, form.values)
            const checks = Object.assign({}, form.checks)
            const put = []
            for (const field of form.fields) {
                // Typed in here: the person's, never read over.
                if (found[field] === undefined || form.now(field) !== form.values[field])
                    continue
                if (found[field].shown !== form.values[field])
                    put.push(field)
                if (field === "deadline")
                    form.why = answer.why || {}
                values[field] = found[field].shown
                checks[field] = found[field].check === true
            }
            form.values = values
            form.checks = checks
            for (const field of put)
                form.put(field, values[field])
            if (form.note === "")
                form.note = form.sioul.text(put.length > 0 ? "letter-record-read" : "letter-record-nothing")
        })
    }

    // `all`: every field shown is right, those changed here as they are now.
    function save(all) {
        if (form.busy)
            return
        Qt.inputMethod.commit()
        form.problem = ""
        // A field emptied here counts as changed, one that « Read again » had filled too.
        const puts = form.fields.map(field => {
            const now = form.now(field)
            return { field: field, was: form.record.fields[field].was, shown: now.trim() === "" && form.values[field] !== "" ? form.values[field] : form.record.fields[field].shown, now: now }
        })
        form.ask({ verb: "save", id: form.letterId, all: all, puts: puts, why: form.why }, answer => {
            if ((answer.problem || "") !== "") {
                form.problem = answer.problem
                return
            }
            form.close()
            form.saved()
        })
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(520, (parent ? form.roomWidth : 520) - 2 * form.theme.gap)
    title: form.sioul.text("letter-record-title")

    // A field's name, and « to check » in words where its value is a guess.
    component Head: RowLayout {
        id: head

        property string words: ""
        property string field: ""
        property string now: ""

        Layout.fillWidth: true
        Layout.topMargin: 4
        spacing: 8

        Label {
            Layout.fillWidth: true
            text: form.sioul.text(head.words)
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: form.theme.text
        }
        Label {
            objectName: "letterCheck-" + head.field
            visible: form.toCheck(head.field, head.now)
            text: form.sioul.text("letter-record-check")
            textFormat: Text.PlainText
            font.pixelSize: 12
            color: form.theme.muted
        }
    }

    header: DialogHead {
        sioul: form.sioul
        theme: form.theme
        title: form.title
        closes: false
    }

    contentItem: ScrollView {
        id: formScroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: formScroll.availableWidth
            spacing: 4

            Flow {
                Layout.fillWidth: true
                spacing: form.theme.labelGap

                Button {
                    objectName: "letterRecordScan"
                    visible: form.record.gone !== true
                    flat: true
                    text: form.sioul.text("letters-scan")
                    onClicked: Qt.openUrlExternally(typeof form.sioul.openableUrl === "function" ? form.sioul.openableUrl(form.record.file) : form.theme.fileUrl(form.record.file))
                }
                Button {
                    objectName: "letterRecordAgain"
                    flat: true
                    enabled: !form.busy
                    text: form.sioul.text("letter-record-again")
                    onClicked: form.readAgain()
                }
            }
            Label {
                objectName: "letterRecordNote"
                visible: form.note !== ""
                Layout.fillWidth: true
                text: form.note
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: form.theme.muted
            }

            Head { words: form.record.sent === true ? "letter-record-recipient" : "letter-record-sender"; field: "sender"; now: senderField.text }
            FormField {
                id: senderField

                objectName: "letterRecordSender"
                Layout.fillWidth: true
                given: [form.first.sender]
                whose: form.opening
                Accessible.name: form.nameOf(form.record.sent === true ? "letter-record-recipient" : "letter-record-sender", "sender", text)
            }
            Head { words: "letter-record-sender-address"; field: "sender_address"; now: addressField.text }
            FormArea {
                id: addressField

                objectName: "letterRecordAddress"
                Layout.fillWidth: true
                wrapMode: TextArea.Wrap
                given: [form.first.sender_address]
                whose: form.opening
                Accessible.name: form.nameOf("letter-record-sender-address", "sender_address", text)
            }
            Head { words: "letter-record-subject"; field: "subject"; now: subjectField.text }
            FormField {
                id: subjectField

                objectName: "letterRecordSubject"
                Layout.fillWidth: true
                given: [form.first.subject]
                whose: form.opening
                Accessible.name: form.nameOf("letter-record-subject", "subject", text)
            }
            Head { words: "letter-record-kind"; field: "kind"; now: form.now("kind") }
            PlainComboBox {
                id: kindBox

                objectName: "letterRecordKind"
                Layout.fillWidth: true
                model: form.record.kinds.map(k => form.theme.plain(k.label))
                Accessible.name: form.nameOf("letter-record-kind", "kind", form.now("kind"))
            }
            Head { words: "letter-record-dated"; field: "dated"; now: datedField.date }
            DateField {
                id: datedField

                objectName: "letterRecordDated"
                name: form.nameOf("letter-record-dated", "dated", date)
                theme: form.theme
                sioul: form.sioul
                locale: Qt.locale(form.sioul.text("qt-locale"))
                pickLabel: form.sioul.text("event-pick-day")
            }
            Head { words: "letter-record-amount"; field: "amount"; now: amountField.text }
            FormField {
                id: amountField

                objectName: "letterRecordAmount"
                Layout.fillWidth: true
                Layout.maximumWidth: 200
                inputMethodHints: Qt.ImhFormattedNumbersOnly
                given: [form.first.amount]
                whose: form.opening
                Accessible.name: form.nameOf("letter-record-amount", "amount", text)
            }
            Head { words: "dated-letter-deadline"; field: "deadline"; now: deadlineField.date }
            DateField {
                id: deadlineField

                objectName: "letterRecordDeadline"
                name: form.nameOf("dated-letter-deadline", "deadline", date)
                theme: form.theme
                sioul: form.sioul
                locale: Qt.locale(form.sioul.text("qt-locale"))
                pickLabel: form.sioul.text("event-pick-day")
            }
            Label {
                objectName: "letterRecordTask"
                visible: form.record.task === true
                Layout.fillWidth: true
                text: form.sioul.text("letter-record-task")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: form.theme.muted
            }
            Head { words: "dated-letter-appointment"; field: "appointment"; now: form.now("appointment") }
            Flow {
                Layout.fillWidth: true
                spacing: 8

                DateField {
                    id: appointmentField

                    objectName: "letterRecordAppointment"
                    name: form.nameOf("dated-letter-appointment", "appointment", form.now("appointment"))
                    theme: form.theme
                    sioul: form.sioul
                    locale: Qt.locale(form.sioul.text("qt-locale"))
                    pickLabel: form.sioul.text("event-pick-day")
                    hourField: timeField
                }
                ClockField {
                    id: timeField

                    objectName: "letterRecordTime"
                    theme: form.theme
                    sioul: form.sioul
                    exact: true
                    Accessible.name: form.sioul.text("dated-letter-time")
                }
            }
            Label {
                objectName: "letterRecordEvent"
                visible: form.record.event === true
                Layout.fillWidth: true
                text: form.sioul.text("letter-record-event")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: form.theme.muted
            }
            Head { words: "letter-record-reference"; field: "reference"; now: referenceField.text }
            FormField {
                id: referenceField

                objectName: "letterRecordReference"
                Layout.fillWidth: true
                given: [form.first.reference]
                whose: form.opening
                Accessible.name: form.nameOf("letter-record-reference", "reference", text)
            }
            // Whom it is for: shown, and chosen among the persons, saved at once as on the card.
            Label {
                visible: whomWords.visible || whomButton.visible
                Layout.fillWidth: true
                Layout.topMargin: 4
                text: form.sioul.text("letter-record-addressee")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: form.theme.text
            }
            Flow {
                Layout.fillWidth: true
                spacing: 8

                Label {
                    id: whomWords

                    objectName: "letterRecordWhom"
                    visible: text !== ""
                    width: Math.min(implicitWidth, parent.width)
                    topPadding: whomButton.visible ? (whomButton.height - contentHeight) / 2 : 0
                    text: form.whom.for || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: form.theme.text
                }
                Button {
                    id: whomButton

                    objectName: "letterRecordFor"
                    visible: form.choosable
                    flat: true
                    text: form.sioul.text("letters-for")
                    onClicked: form.whomWanted({ id: form.letterId, persons: form.whom.persons || [] })
                }
            }
        }
    }
    // Saved by its own button: what does not read, or changed elsewhere, keeps the form open, said.
    footer: DialogFoot {
        sioul: form.sioul
        theme: form.theme
        problem: form.problem
        mainName: "letterRecordSave"
        mainText: form.sioul.text("ui-save")
        mainEnabled: !form.busy
        onAccepted: form.save(false)
        onRejected: form.close()

        Button {
            objectName: "letterRecordRight"
            enabled: !form.busy
            text: form.sioul.text("letter-record-right")
            onClicked: form.save(true)
        }
    }
}
