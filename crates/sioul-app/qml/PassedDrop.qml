// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The filter « Date passée » of « La journée » (docs/days.md): the open tasks
// asked before today shown with the rest, hidden, or alone (Tasks' full views
// have it among « Plus de critères… », TasksPage.qml). Never "late", never counted: a date asked is the date it was.

import QtQuick

FilterDrop {
    id: drop

    // "", "hidden" or "only" (`viewdisplay::Display::passed`).
    property string passed: ""

    signal asked(string passed)

    kind: "passed"
    multi: false
    name: drop.sioul.text("view-filter-passed")
    options: [{ id: "", text: drop.sioul.text("view-filter-passed-shown") }, { id: "hidden", text: drop.sioul.text("view-filter-passed-hidden") }, { id: "only", text: drop.sioul.text("view-filter-passed-only") }]
    usual: [""]
    chosen: [drop.passed]
    onPicked: ids => drop.asked(ids[0])
}
