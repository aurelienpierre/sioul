// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Something new, tied to the thing it is made from. One menu for every
// card, built from the one list of the kinds Sioul ties (`sioul.thingKinds`,
// `links::object_kinds`), as "Link to…" is: of those, the kinds the window
// can make from this thing (`makes`), nothing else and no special entry. A
// message makes no message here: Reply does that.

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
    // Every kind Sioul ties, in its order.
    readonly property var kinds: typeof addMenu.sioul.thingKinds === "function" ? JSON.parse(addMenu.sioul.thingKinds() || "[]") : []
    // Those offered from this thing.
    readonly property var offered: addMenu.kinds.filter(kind => addMenu.makes(kind))

    // Whether the window can make something new of `kind` from that thing
    // (main.qml's `addLinked`): a task, an event, a note, a message, the
    // sender of a message into the contacts. Any other kind is not made
    // from a thing: it stays out of this menu, and in "Link to…".
    function makes(kind) {
        if (addMenu.source === null)
            return false
        if (kind === "task")
            return addMenu.from !== "task"
        if (kind === "event")
            return true
        if (kind === "note")
            return addMenu.from !== "note"
        if (kind === "mail")
            return addMenu.from !== "mail"
        if (kind === "contact")
            return addMenu.from === "mail" && !!addMenu.source.address && !addMenu.source.known
        return false
    }

    title: addMenu.sioul.text("ui-add-new")

    Instantiator {
        model: addMenu.offered

        delegate: MenuItem {
            required property string modelData

            objectName: "add:" + modelData
            text: addMenu.sioul.text("add-" + modelData)
            icon.name: addMenu.kindIcons[modelData] || "list-add"
            onTriggered: addMenu.window.addLinked(modelData, addMenu.source)
        }

        onObjectAdded: (index, object) => addMenu.insertItem(index, object)
        onObjectRemoved: (index, object) => addMenu.removeItem(object)
    }
}
