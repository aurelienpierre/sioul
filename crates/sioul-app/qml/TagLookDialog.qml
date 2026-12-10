// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A tag's look in a card of its own (docs/looks.md): the one editing block
// (TagLookEditor.qml) under a head that names the tag, closed by its ✕.
// Opened from each type's own settings: Mail ⚙ ▸ Topics, Tasks ⚙ and
// Agenda ⚙ ▸ Categories.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

SafeDialog {
    id: card

    required property var sioul
    required property var theme
    property string kind: ""
    property string name: ""
    property string key: card.name
    property bool renamable: false

    signal renameAsked(string name)

    // Opened for one tag.
    function edit(kind, name, key, renamable) {
        card.kind = kind
        card.name = name
        card.key = key === undefined || key === "" ? name : key
        card.renamable = !!renamable
        card.open()
    }

    objectName: "tagLookDialog"
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(520, (parent ? card.roomWidth : 520) - 2 * card.theme.gap)

    header: DialogHead {
        sioul: card.sioul
        theme: card.theme
        title: card.theme.plain(card.sioul.textWith("look-title", "name", card.name))
        onCloseAsked: card.close()
    }

    contentItem: TagLookEditor {
        sioul: card.sioul
        theme: card.theme
        kind: card.kind
        name: card.name
        key: card.key
        renamable: card.renamable
        onRenameAsked: newName => card.renameAsked(newName)
    }
}
