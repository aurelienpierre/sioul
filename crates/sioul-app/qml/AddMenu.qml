// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Something new, tied to the thing it is made from. One menu for every
// card, built from the one table of what Add… makes from what
// (`sioul.addOffers`, sioul_core::adding): every kind a person makes, each
// made from what the thing open gives for it (a message's sender as a
// contact, its attachment as a paper, a contact to write to), its words
// naming that when the table says so; any other pair starts from the
// title and the tie. A message makes no message here: Reply does that.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

SioulMenu {
    id: addMenu

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The main window (main.qml), which opens what is asked of it. What is made opens
    // there, ready to fill.
    required property var window
    // The window's icons for each kind (Theme.qml's `kindIcons`); none if not given.
    property var kindIcons: ({})
    // What the new thing is tied to: {uri, kind, key, title, start, name, address}.
    property var source: null
    // The kind of thing it is made from ("mail", "event", "task"…), "" for none.
    readonly property string from: addMenu.source ? addMenu.source.kind : ""
    // What is offered from this thing, in the table's order: {kind, uses, words}.
    readonly property var entries: addMenu.source !== null && typeof addMenu.sioul.addOffers === "function" ? JSON.parse(addMenu.sioul.addOffers(JSON.stringify(addMenu.source)) || "[]") : []
    // The kinds offered, in that order.
    readonly property var offered: addMenu.entries.map(e => e.kind)
    // Icons of what is no kind of thing Sioul ties (NewMenu.qml's).
    readonly property var ownIcons: ({ time: "chronometer-start", rule: "run-build" })

    title: addMenu.sioul.text("ui-add-new")

    Instantiator {
        model: addMenu.entries

        delegate: MenuItem {
            required property var modelData

            objectName: "add:" + modelData.kind
            text: modelData.words
            icon.name: addMenu.kindIcons[modelData.kind] || addMenu.ownIcons[modelData.kind] || "list-add"
            onTriggered: addMenu.window.addLinked(modelData.kind, addMenu.source)
        }

        onObjectAdded: (index, object) => addMenu.insertItem(index, object)
        onObjectRemoved: (index, object) => addMenu.removeItem(object)
    }
}
