// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One day's meal, nap or night, for that day only (docs/health.md): moved
// to another time, its times changed (from, to; a meal's minutes to get it
// ready, a nap's to come back, the night's bedtime), or one added for that
// day alone, a meal or a rest, named as you like. The usual ones stay as
// they are, in the page's settings. Nothing about food is asked.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: form

    // It keeps the key of its thing from its opening: it stays as the card under it goes on (TypingEnds.qml).
    readonly property bool keepsItsThing: true

    required property var sioul
    required property var theme
    // "move", "times" or "add".
    property string mode: "times"
    // The day (`health::DayView`) and its row (`DayItem`); none for "add".
    property var day: null
    property var item: null
    // "meal" or "nap": the kind of the one added.
    property string kind: "meal"
    property string problem: ""
    readonly property bool night: form.item !== null && form.item.kind === "sleep"
    // One time alone: « Move to », or the night's bedtime or waking said afterwards (health in the plan).
    readonly property bool oneTime: form.mode === "move" || form.mode === "down" || form.mode === "up"
    readonly property string fromWords: form.mode === "move" ? "need-move-to" : form.mode === "down" ? "need-form-down" : form.mode === "up" ? "need-form-up" : "need-form-from"
    readonly property string shownKind: form.mode === "add" ? form.kind : form.item ? form.item.kind : "meal"

    // Saved: the page reads its days again.
    signal saved

    // What you typed, kept when the form closes without Save and given back at
    // its next opening for the same day, block and form, until you save or
    // cancel (the unified agenda, part 3): the card host's, {forms: {…}}.
    property var keeper: null
    property string loadedForm: ""
    property bool closedBySave: false
    property bool cancelled: false
    property string keptLine: ""
    // The day its change is kept under: the row's own (the night's evening: after midnight, today's
    // list holds the night begun the evening before), else the day shown.
    readonly property string ownDate: form.item && form.item.date ? form.item.date : form.day ? form.day.date : ""
    readonly property string keptKey: form.day && form.item && form.mode !== "add" ? "need:" + form.ownDate + "|" + form.item.key + "|" + form.mode : ""

    function typed() {
        return { from: from.text, to: to.text, bed: bed.text, before: before.value, after: after.value }
    }

    // The fields typed, those that differ from what was read (`loadedForm`):
    // its times (from, to, bedtime) one group, one typed and the three kept;
    // given back over the day as it is read then, so that a block moved since
    // stays where it went, but for times you typed (review of 590eb18, M2).
    function typedFields() {
        const now = form.typed()
        const loaded = JSON.parse(form.loadedForm || "{}")
        const typed = {}
        for (const name in now) {
            if (now[name] !== loaded[name])
                typed[name] = now[name]
        }
        if (typed.from !== undefined || typed.to !== undefined || typed.bed !== undefined) {
            typed.from = now.from
            typed.to = now.to
            typed.bed = now.bed
        }
        return typed
    }

    function keep() {
        if (!form.keeper || form.keptKey === "" || form.loadedForm === "" || form.closedBySave || form.cancelled)
            return
        const typed = form.typedFields()
        if (Object.keys(typed).length === 0) {
            form.forget()
            return
        }
        const forms = Object.assign({}, form.keeper.forms)
        forms[form.keptKey] = { form: typed, at: Qt.formatTime(new Date(), "HH:mm") }
        form.keeper.forms = forms
    }

    function forget() {
        if (!form.keeper || !form.keeper.forms[form.keptKey])
            return
        const forms = Object.assign({}, form.keeper.forms)
        delete forms[form.keptKey]
        form.keeper.forms = forms
    }

    onClosed: form.keep()

    function edit(mode, day, item) {
        form.mode = mode
        form.day = day
        form.item = item
        form.kind = "meal"
        form.problem = ""
        // One added: from the next quarter of an hour today, else noon; for half an hour.
        let start = 12 * 60
        if (!item && day.today) {
            const now = new Date()
            start = Math.min(23 * 60, Math.ceil((now.getHours() * 60 + now.getMinutes() + 1) / 15) * 15)
        }
        const hm = minutes => {
            const pad = n => n < 10 ? "0" + n : String(n)
            return pad(Math.floor(minutes / 60) % 24) + ":" + pad(minutes % 60)
        }
        // The night's bedtime and waking said afterwards: as the night is now, bed then its end.
        from.text = item ? (mode === "down" ? item.at : mode === "up" ? item.to : item.from) : hm(start)
        to.text = item ? item.to : hm(start + 30)
        bed.text = item && item.kind === "sleep" ? item.at : ""
        name.text = ""
        before.value = item ? item.before : 10
        after.value = item ? item.after : 10
        // What was typed here before, closed without Save: given back, said so.
        form.loadedForm = JSON.stringify(form.typed())
        const kept = form.keeper && form.keptKey !== "" ? form.keeper.forms[form.keptKey] : null
        if (kept) {
            if (kept.form.from !== undefined) {
                from.text = kept.form.from
                to.text = kept.form.to
                bed.text = kept.form.bed
            }
            if (kept.form.before !== undefined)
                before.value = kept.form.before
            if (kept.form.after !== undefined)
                after.value = kept.form.after
        }
        form.keptLine = kept ? form.sioul.textWith("card-typed-back", "time", kept.at) : ""
        form.closedBySave = false
        form.cancelled = false
        form.open()
        if (mode === "add")
            name.forceActiveFocus()
        else
            from.forceActiveFocus()
    }

    // "8:05" as typed, "08:05" as kept; "" when it reads as no time, half typed ("20:4") too.
    function clock(entry) {
        const typed = entry.said().replace(/\s/g, "")
        return /^\d{1,2}:\d\d$/.test(typed) ? entry.readClock(typed) : ""
    }

    function save() {
        // Each hour asked reads, or is refused here: the day is written off the window's thread, this
        // form closed by then.
        const wrong = [from].concat(form.mode === "times" && form.night ? [bed] : [], form.oneTime ? [] : [to]).find(entry => form.clock(entry) === "")
        if (wrong) {
            form.problem = wrong.refusal() || form.sioul.text("dose-time-wrong")
            return
        }
        const edit = {
            date: form.mode === "add" ? form.day.date : form.ownDate,
            key: form.item ? form.item.key : "",
            action: form.mode,
            from: form.clock(from),
            to: form.clock(to),
            bed: form.clock(bed),
            before: before.value,
            after: after.value,
            kind: form.kind,
            name: name.text
        }
        form.problem = form.sioul.changeNeed(JSON.stringify(edit))
        if (form.problem !== "")
            return
        form.closedBySave = true
        form.forget()
        form.close()
        form.saved()
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(440, (parent ? form.roomWidth : 440) - 2 * form.theme.gap)
    title: form.theme.plain(form.mode === "add" ? (form.day ? form.sioul.textWith("need-add-title", "day", form.day.title) : "") : form.item && form.day ? form.item.name + "  ·  " + form.day.title : "")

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

        GridLayout {
            width: formScroll.availableWidth
            columns: 2
            columnSpacing: 10
            rowSpacing: 8

            Label {
                objectName: "needKept"
                visible: form.keptLine !== ""
                Layout.columnSpan: 2
                Layout.fillWidth: true
                text: form.keptLine
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: form.theme.muted
            }

            // One added: a meal or a rest, and its name.
            Row {
                visible: form.mode === "add"
                Layout.columnSpan: 2
                spacing: 6

                Repeater {
                    model: ["meal", "nap"]

                    delegate: Button {
                        id: kindButton

                        required property string modelData

                        text: form.sioul.text("need-kind-" + kindButton.modelData)
                        checkable: true
                        checked: form.kind === kindButton.modelData
                        flat: form.kind !== kindButton.modelData
                        onClicked: {
                            form.kind = kindButton.modelData
                            kindButton.checked = Qt.binding(() => form.kind === kindButton.modelData)
                        }
                    }
                }
            }
            Label {
                visible: form.mode === "add"
                text: form.sioul.text("health-field-name")
                color: form.theme.muted
            }
            TextField {
                id: name

                visible: form.mode === "add"
                Layout.fillWidth: true
                placeholderText: form.sioul.text(form.kind === "nap" ? "need-added-nap" : "need-added-meal")
                Accessible.name: form.sioul.text("health-field-name")
            }

            // From, as the row says it: getting it ready, winding down included.
            Label {
                text: form.sioul.text(form.fromWords)
                color: form.theme.muted
            }
            ClockField {
                id: from

                theme: form.theme
                sioul: form.sioul
                exact: true
                inputMethodHints: Qt.ImhTime
                Accessible.name: form.sioul.text(form.fromWords)
                onAccepted: form.save()
            }
            // The night: bedtime between winding down and waking.
            Label {
                visible: form.mode === "times" && form.night
                text: form.sioul.text("needs-bed")
                color: form.theme.muted
            }
            ClockField {
                id: bed

                visible: form.mode === "times" && form.night
                theme: form.theme
                sioul: form.sioul
                exact: true
                inputMethodHints: Qt.ImhTime
                Accessible.name: form.sioul.text("needs-bed")
            }
            Label {
                visible: !form.oneTime
                text: form.sioul.text(form.night ? "needs-wake" : "need-form-to")
                color: form.theme.muted
            }
            ClockField {
                id: to
                // An end: Up stops at 23:55 (ClockField's `end`).
                end: form.item === null || form.item.kind !== "sleep"

                visible: !form.oneTime
                theme: form.theme
                sioul: form.sioul
                exact: true
                inputMethodHints: Qt.ImhTime
                Accessible.name: form.sioul.text(form.night ? "needs-wake" : "need-form-to")
                onAccepted: form.save()
            }
            // A meal's minutes to get it ready, a nap's to come back: kept free with it.
            Label {
                visible: !form.oneTime && form.shownKind === "meal"
                text: form.sioul.text("needs-prep")
                color: form.theme.muted
            }
            SpinBox {
                id: before

                objectName: "needBefore"
                visible: !form.oneTime && form.shownKind === "meal"
                from: 0
                to: 180
                stepSize: 5
                editable: true
                Accessible.name: form.sioul.text("needs-prep")
            }
            Label {
                visible: !form.oneTime && form.shownKind === "nap"
                text: form.sioul.text("needs-after")
                color: form.theme.muted
            }
            SpinBox {
                id: after

                visible: !form.oneTime && form.shownKind === "nap"
                from: 0
                to: 180
                stepSize: 5
                editable: true
                Accessible.name: form.sioul.text("needs-after")
            }
            Label {
                Layout.columnSpan: 2
                Layout.fillWidth: true
                text: form.sioul.text("need-form-help")
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: form.theme.muted
            }
            Label {
                visible: form.problem !== ""
                Layout.columnSpan: 2
                Layout.fillWidth: true
                text: form.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: form.theme.warm
            }
        }
    }

    // The one foot (DialogFoot.qml): "Save" never closes the dialog by itself,
    // so that what went wrong when saving fails is read.
    footer: DialogFoot {
        sioul: form.sioul
        theme: form.theme
        mainText: form.sioul.text("ui-save")
        onAccepted: form.save()
        // Cancel: what was typed goes, as it never was.
        onRejected: {
            form.cancelled = true
            form.forget()
            form.close()
        }
    }
}
