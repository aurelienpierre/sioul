// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Prévoir… » (docs/tasks.md, "One run planned"): one run of a routine, with
// what it is for and the evening by which all of it is done, both optional,
// and one button. No hour is asked: Sioul says when to begin, counted back
// through the steps and their waits, and what becomes of the usual run
// (`runPreview`, no file read). For a routine, for one offered, which is added
// with it, and for a run planned already, which is changed or taken back.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: form

    objectName: "planRun"
    required property var sioul
    required property var theme
    // The routine's UID, or the offered one's id.
    property string uid: ""
    property string named: ""
    property bool offered: false
    // A run is planned already: it is changed.
    property bool planned: false
    // "none", "today", "tomorrow" or "day".
    property string limit: "none"
    // The day of « Un jour ».
    property string day: ""
    // The offered one is added with its run: its row says « ajoutée ».
    signal taken(string id)

    readonly property string today: form.dayAfter(0)
    readonly property string by: form.limit === "today" ? form.today : form.limit === "tomorrow" ? form.dayAfter(1) : form.limit === "day" ? form.day : ""
    // A whole day, today or later; or no limit.
    readonly property bool ready: form.limit !== "day" || (/^[0-9]{4}-[0-9]{2}-[0-9]{2}$/.test(form.day) && dayField.settled() && form.day >= form.today)
    readonly property var said: form.visible && form.ready && typeof form.sioul.runPreview === "function" ? JSON.parse(form.sioul.runPreview(form.uid, form.by) || "{}") : ({})

    // The day `n` days from today, in the zone Sioul is set to.
    function dayAfter(n) {
        const now = Date.now()
        const shift = typeof form.sioul.zoneOffset === "function" ? form.sioul.zoneOffset(now / 1000) : -new Date(now).getTimezoneOffset() * 60000
        return new Date(now + shift + n * 86400000).toISOString().slice(0, 10)
    }

    // `run`: {note, by} of the run planned already, null for none.
    function show(uid, title, run, offered) {
        form.uid = uid
        form.named = title
        form.offered = offered === true
        form.planned = run !== null && run !== undefined
        noteField.text = form.planned ? run.note || "" : ""
        const by = form.planned ? run.by || "" : ""
        form.day = by
        form.limit = by === "" ? "none" : by === form.dayAfter(0) ? "today" : by === form.dayAfter(1) ? "tomorrow" : "day"
        form.open()
        if (!form.theme.touch)
            noteField.forceActiveFocus()
    }

    function confirm() {
        if (!form.ready)
            return
        const run = { note: noteField.text.trim(), by: form.by || null }
        if (form.offered) {
            form.sioul.takeRoutine(form.uid, JSON.stringify({ run: run }))
            form.taken(form.uid)
        } else {
            form.sioul.setTaskTurn(form.uid, "plan", JSON.stringify(run))
        }
        form.close()
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(480, (parent ? form.roomWidth : 480) - 2 * form.theme.gap)
    title: form.sioul.textWith("run-plan-title", "title", form.named)

    header: DialogHead {
        sioul: form.sioul
        theme: form.theme
        title: form.title
        closes: false
    }

    // One choice of the limit: a finger's height on a touch screen.
    component Limit: RadioButton {
        required property string which

        objectName: "planRunBy_" + which
        checked: form.limit === which
        implicitHeight: form.theme.touch ? 48 : Math.max(implicitContentHeight + topPadding + bottomPadding, implicitIndicatorHeight + topPadding + bottomPadding)
        onClicked: {
            form.limit = which
            if (which === "day" && form.day === "")
                form.day = form.dayAfter(2)
        }
    }

    contentItem: ScrollView {
        id: formScroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: formScroll.availableWidth
            spacing: 4

            Label {
                text: form.sioul.text("run-note")
                color: form.theme.text
            }
            TextField {
                id: noteField

                objectName: "planRunNote"
                Layout.fillWidth: true
                Layout.minimumHeight: form.theme.touch ? 48 : 0
                maximumLength: 120
                placeholderText: form.sioul.text("run-note-hint")
                Accessible.name: form.sioul.text("run-note")
                Accessible.description: form.sioul.text("run-note-hint")
                onAccepted: form.confirm()
            }
            Label {
                id: limitLabel

                topPadding: 8
                text: form.sioul.text("run-by-label")
                color: form.theme.text
            }
            ButtonGroup {
                id: limits
            }
            Flow {
                objectName: "planRunLimits"
                Layout.fillWidth: true
                spacing: 4
                Accessible.role: Accessible.Grouping
                Accessible.name: limitLabel.text

                Limit {
                    which: "none"
                    text: form.sioul.text("run-by-none")
                    ButtonGroup.group: limits
                }
                Limit {
                    which: "today"
                    text: form.sioul.text("run-by-this-evening")
                    ButtonGroup.group: limits
                }
                Limit {
                    which: "tomorrow"
                    text: form.sioul.text("run-by-tomorrow-evening")
                    ButtonGroup.group: limits
                }
                Limit {
                    which: "day"
                    text: form.sioul.text("run-by-a-day")
                    ButtonGroup.group: limits
                }
            }
            DateField {
                id: dayField

                objectName: "planRunDay"
                visible: form.limit === "day"
                Layout.fillWidth: true
                theme: form.theme
                sioul: form.sioul
                locale: Qt.locale(form.sioul.text("qt-locale"))
                pickLabel: form.sioul.text("run-by-pick")
                date: form.day
                onEdited: form.day = dayField.date
            }
            // When to begin, or the earliest end when that evening is out of reach.
            Label {
                objectName: "planRunLimit"
                visible: text !== ""
                Layout.fillWidth: true
                topPadding: 8
                text: form.said.limit || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: form.theme.text
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }
            // What becomes of the usual run.
            Label {
                objectName: "planRunPlace"
                visible: text !== ""
                Layout.fillWidth: true
                topPadding: 4
                text: form.said.place || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: form.theme.muted
            }
        }
    }

    footer: DialogFoot {
        sioul: form.sioul
        theme: form.theme
        mainText: form.sioul.text("run-confirm")
        mainEnabled: form.ready
        onAccepted: form.confirm()
        onRejected: form.close()

        Button {
            objectName: "planRunOff"
            visible: form.planned
            implicitHeight: form.theme.touch ? 48 : implicitContentHeight + topPadding + bottomPadding
            text: form.sioul.text("run-unplan")
            onClicked: {
                form.sioul.setTaskTurn(form.uid, "unplan", "")
                form.close()
            }
        }
    }
}
