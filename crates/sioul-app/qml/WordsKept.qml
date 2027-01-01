// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a form's text entry keeps while it is typed in (FormField.qml, FormArea.qml): its form may
// read its data again meanwhile (another device's change, the minute's tick, another field saved),
// and a plain `text:` binding would then put the words read back over those being typed, move the
// caret to the end and cut the word a phone's keyboard is composing. Here the words read wait for
// the typing to end, and are shown then.

import QtQuick

QtObject {
    id: kept

    // The text entry.
    required property var entry
    // The words its form holds, in a list of one: a list is new at each reading, so that words
    // refused, which change nothing in the form, are put back too.
    property var given: []
    // It is typed in, and its form has not been told yet.
    property bool typing: false
    // Its form read its data again meanwhile.
    property bool waiting: false
    // The words are being written here, by no one's typing.
    property bool showing: false

    function show(): void {
        kept.waiting = false
        if (!Array.isArray(kept.given) || kept.given.length === 0)
            return
        const words = kept.given[0] === null || kept.given[0] === undefined ? "" : String(kept.given[0])
        if (kept.entry.text === words)
            return
        kept.showing = true
        kept.entry.text = words
        kept.showing = false
    }
    // Enter, or the keyboard gone elsewhere: the form's own handler runs first.
    function ended(): void {
        if (kept.typing)
            Qt.callLater(kept.settle)
    }
    function settle(): void {
        kept.typing = false
        if (kept.waiting)
            kept.show()
    }

    onGivenChanged: {
        if (kept.typing)
            kept.waiting = true
        else
            kept.show()
    }
}
