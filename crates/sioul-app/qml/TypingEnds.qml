// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Words typed belong to the thing they were typed for (docs/qt-quick.md, "Words typed stay with
// their thing"). What shows one thing after another (a card, a pane, a page) calls `end()` before
// it shows another one, while every field and every pop-up still acts on the first:
//
//     TypingEnds { id: typing; of: pane }
//     function open(other) { typing.end(); pane.key = other }
//
// A tap on a row, a link, a key or a notification changes what is shown without taking the
// keyboard out of the field typed in, and a pop-up that is not modal stays open meanwhile: both
// would then write to the thing that came. `end` commits the word a phone's keyboard still
// composes, takes the keyboard out of `of` (each field's `editingFinished` writes it), and closes
// every pop-up of `of` (each writes as it closes, or gives up what it asked). A dialog that kept
// the key of its own thing as it opened, and holds words, says `keepsItsThing: true`: it stays.
// A pop-up made by `createObject` is found once it is in its item's `data` (`card.data.push(…)`).
//
// Every card has it from CardFrame.qml (`endTyping`), called by CardHost.qml for each of them.

import QtQuick
import QtQuick.Controls.Basic

QtObject {
    id: ends

    // What shows one thing after another.
    required property Item of
    // What holds `away`: another item where `of` lays its children out, which would give it a row.
    property Item home: ends.of
    // Where the keyboard goes: an item of no size.
    readonly property Item away: Item {
        parent: ends.home
    }

    function isPopup(thing): bool {
        return thing !== null && thing !== undefined && thing.closePolicy !== undefined && typeof thing.close === "function"
    }

    // The pop-ups under `item`, whatever holds them (a Later, a row, another pop-up), the innermost first.
    function popupsOf(item, out) {
        const held = thing => {
            if (!ends.isPopup(thing) || thing.keepsItsThing === true || out.indexOf(thing) >= 0)
                return
            if (thing.contentItem)
                ends.popupsOf(thing.contentItem, out)
            out.push(thing)
        }
        const things = item.resources || []
        for (let i = 0; i < things.length; ++i)
            held(things[i])
        // A combo box's list, which it makes itself.
        if (item.displayText !== undefined)
            held(item.popup)
        // What a Loader made is its child when it is an item.
        if (item.sourceComponent !== undefined)
            held(item.item)
        const kids = item.children || []
        for (let i = 0; i < kids.length; ++i)
            ends.popupsOf(kids[i], out)
        return out
    }

    // Whether the window's keyboard is in `of`, or in one of `popups`.
    function holdsFocus(popups): bool {
        for (let item = ends.of.Window.activeFocusItem; item !== null && item !== undefined; item = item.parent) {
            if (item === ends.of || popups.some(popup => popup.contentItem === item))
                return true
        }
        return false
    }

    function end(): void {
        Qt.inputMethod.commit()
        // Nothing over the window: no pop-up to look for.
        const overlay = ends.of.Overlay.overlay
        const over = overlay !== null && overlay !== undefined && Array.from(overlay.children).some(one => one.visible)
        const popups = over ? ends.popupsOf(ends.of, []).filter(popup => popup.visible) : []
        if (ends.holdsFocus(popups))
            ends.away.forceActiveFocus()
        for (const popup of popups)
            popup.close()
    }
}
