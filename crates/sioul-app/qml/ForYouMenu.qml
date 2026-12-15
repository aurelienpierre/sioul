// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A time for you's band's menu (docs/areas.md, "Time for you"; the agenda's
// Day and Week): moved that day, put back at its usual time once changed,
// taken out of that day, and its usual time in Settings ▸ Hours. One tap,
// nothing asked and nothing said after but the line with Undo (KT21); never
// "skip" or "cancel". It changes nothing itself: `acted(action)`,
// `moveAsked()` and `usualAsked()` say what was chosen, and the page that
// opened it writes that day's change (`forYouDay`).

import QtQuick
import QtQuick.Controls.Basic

SioulMenu {
    id: menu

    required property var sioul
    required property var theme
    // The band's row (WeekPlanning's `rowOf`), and whether its day is today.
    property var row: null
    property bool today: false
    readonly property bool changed: menu.row !== null && menu.row.certainty === "that-day"

    signal acted(string action)
    signal moveAsked
    signal usualAsked
    // Its words open what the person gave them (a note, a project…): `openAsked(address)`.
    signal openAsked(string address)

    function show(row, today) {
        menu.row = row
        menu.today = today === true
        menu.popup()
    }

    MenuItem {
        objectName: "forYouOpen"
        visible: menu.row !== null && (menu.row.address || "") !== ""
        height: visible ? implicitHeight : 0
        text: menu.theme.plain(menu.row === null ? "" : menu.sioul.textWith("for-you-open", "words", menu.row.line || menu.sioul.text("capacity-gain-slot")))
        onTriggered: menu.openAsked(menu.row.address)
    }
    MenuItem {
        objectName: "forYouMove"
        text: menu.sioul.text(menu.today ? "for-you-move" : "for-you-move-day")
        onTriggered: menu.moveAsked()
    }
    MenuItem {
        objectName: "forYouBack"
        visible: menu.changed
        height: visible ? implicitHeight : 0
        text: menu.sioul.text("need-put-back")
        onTriggered: menu.acted("back")
    }
    MenuItem {
        objectName: "forYouOff"
        text: menu.sioul.text(menu.today ? "need-remove-today" : "need-remove-day")
        onTriggered: menu.acted("off")
    }
    MenuSeparator {}
    MenuItem {
        objectName: "forYouUsual"
        text: menu.sioul.text("for-you-usual")
        onTriggered: menu.usualAsked()
    }
}
