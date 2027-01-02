// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a form's text entry keeps while it is typed in (FormField.qml, FormArea.qml): its form may
// read its data again meanwhile (another device's change, the minute's tick, another field saved),
// and a plain `text:` binding would then put the words read back over those being typed, move the
// caret to the end and cut the word a phone's keyboard is composing. Here the words read wait for
// the typing to end, and are shown then.
// `whose` says whose words they are, where the same field shows one thing after another: words
// still typed as it changes are another thing's, never shown nor saved in the one that came (what
// shows the things ends the typing first: TypingEnds.qml).

import QtQuick

QtObject {
    id: kept

    // The text entry.
    required property var entry
    // The words its form holds, in a list of one: a list is new at each reading, so that words
    // refused, which change nothing in the form, are put back too.
    property var given: []
    // Whose words they are.
    property var whose: undefined
    // It is typed in, and its form has not been told yet.
    property bool typing: false
    // Its end was said: what was typed is its form's to keep.
    property bool ending: false
    // Its form read its data again meanwhile.
    property bool waiting: false
    // Its form could not take what was typed, and says why: it stays as typed, never read over, until
    // it is typed in again.
    property bool refused: false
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
        if (kept.typing) {
            kept.ending = true
            Qt.callLater(kept.settle)
        }
    }
    function settle(): void {
        // Typed in again since (Enter keeps the keyboard there): not over yet.
        if (!kept.ending || kept.refused)
            return
        kept.typing = false
        kept.ending = false
        if (kept.waiting)
            kept.show()
    }
    // Given up (Escape): what its form holds again.
    function giveUp(): void {
        kept.typing = false
        kept.ending = false
        kept.refused = false
        kept.show()
    }
    function typed(): void {
        kept.refused = false
        kept.typing = true
        kept.ending = false
    }

    onGivenChanged: {
        if (kept.typing || kept.refused)
            kept.waiting = true
        else
            kept.show()
    }
    onWhoseChanged: kept.giveUp()
}
