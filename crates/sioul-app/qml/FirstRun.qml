// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Autre jour… » of a routine just added (docs/tasks.md, "The first run's
// day"): the day of its first run, chosen by the person. Sioul then never
// moves it (`runs::first_chosen`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: form

    objectName: "firstRun"
    required property var sioul
    required property var theme
    property string uid: ""
    property string day: ""
    // Read again each time it opens and is confirmed: the form is kept from one day to the next.
    property string today: ""
    readonly property bool ready: dayField.isDay(form.day) && form.day >= form.today

    // Today, in the zone Sioul is set to.
    function now() {
        const now = Date.now()
        const shift = typeof form.sioul.zoneOffset === "function" ? form.sioul.zoneOffset(now / 1000) : -new Date(now).getTimezoneOffset() * 60000
        return new Date(now + shift).toISOString().slice(0, 10)
    }

    function show(uid, title, day) {
        form.today = form.now()
        form.uid = uid
        form.title = form.sioul.textWith("routine-first-title", "title", title)
        form.day = day
        dayField.date = day
        form.open()
    }

    function confirm() {
        form.today = form.now()
        if (!form.ready)
            return
        form.sioul.setTaskTurn(form.uid, "first", form.day)
        form.close()
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(400, (parent ? form.roomWidth : 400) - 2 * form.theme.gap)

    header: DialogHead {
        sioul: form.sioul
        theme: form.theme
        title: form.title
        closes: false
    }

    contentItem: ColumnLayout {
        DateField {
            id: dayField

            objectName: "firstRunDay"
            Layout.fillWidth: true
            theme: form.theme
            sioul: form.sioul
            locale: Qt.locale(form.sioul.text("qt-locale"))
            pickLabel: form.sioul.text("routine-tab-first-pick")
            onEdited: form.day = dayField.date
        }
    }

    footer: DialogFoot {
        sioul: form.sioul
        theme: form.theme
        mainText: form.sioul.text("routine-first-confirm")
        mainEnabled: form.ready
        onAccepted: form.confirm()
        onRejected: form.close()
    }
}
