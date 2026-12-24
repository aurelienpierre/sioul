// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A card's pills in one order, the one part every pilled card shares (card-unity §3.3, the
// task's and the event's): what is said before them (a new task's chips and templates, `lead`),
// then a row of what files the thing, then a row of its time, `pillGap` between pills and the
// rows touching; on a phone the time's pills join the first row's flow, no row of their own
// (about 40 points a card: the real profile's review of 24 December 2026). A time's pill stands
// where `timePlace` says:
//
//     CardPills {
//         theme: card.theme
//         kind: "event"           // eventPills, eventPillsFiled, eventPillsTime
//         Pill { … }              // what files it
//         timeParts: [ Pill { parent: pills.timePlace } ]
//     }
//
// Each pill keeps its own write; this part writes nothing.

import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: pills

    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The kind's word for its rows' names, as its tests know them: « task » gives taskPills,
    // taskPillsFiled and taskPillsTime.
    property string kind: ""
    // What is said before the rows (a new task's chips and templates), each a row of its own.
    property alias lead: leadColumn.data
    // What files the thing, its first row.
    default property alias filedParts: filedRow.data
    // Its time's pills, its second row on a computer (each binds `parent: pills.timePlace`).
    property alias timeParts: timeRow.data
    // The rows, for a kind that reads them.
    readonly property Item filed: filedRow
    readonly property Item time: timeRow
    // Where a time's pill stands: its own row on a computer, the first row's flow on a phone.
    readonly property Item timePlace: pills.theme.compact ? filedRow : timeRow

    objectName: pills.kind + "Pills"
    Layout.fillWidth: true
    // Rows touching: a pill keeps its own air.
    spacing: 0

    ColumnLayout {
        id: leadColumn

        visible: leadColumn.children.length > 0
        Layout.fillWidth: true
        spacing: 0
    }
    Flow {
        id: filedRow

        objectName: pills.kind + "PillsFiled"
        Layout.fillWidth: true
        spacing: pills.theme.pillGap
    }
    Flow {
        id: timeRow

        objectName: pills.kind + "PillsTime"
        Layout.fillWidth: true
        spacing: pills.theme.pillGap
    }
}
