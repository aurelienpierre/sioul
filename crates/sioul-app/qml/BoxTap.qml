// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A tap anywhere on an item of a checklist ticks its box, not only on the
// box itself (TODO 16af, the owner's word: « It should react to the whole
// line of the item »; a box is a small target on a phone). Put in a read-only
// rich text whose boxes are `sioul-check:<line>` links (Description.qml for a
// task's or an event's notes, NotesPage.qml for a note): a single tap on an
// item's words, on any of its wrapped lines, finds the box at the start of
// its paragraph and says it (`box`). A tap on a link, the box included, is
// the text's own (`linkActivated`): a link inside an item still opens. A
// double tap stays the words' own, and the long press keeps its menu.
// Phones, tablets and computers alike.

import QtQuick

TapHandler {
    id: tap

    // A box found for a tap on its item's line, away from the box and from any link.
    signal box(string link)

    // A single tap: a double tap's first tap ticks nothing.
    onSingleTapped: eventPoint => {
        const link = tap.boxAt(eventPoint.position.x, eventPoint.position.y)
        if (link !== "")
            tap.box(link)
    }

    // The box (`sioul-check:<line>`) of the item whose words are at (x, y) in the text,
    // "" when none: a tap on a link, on a paragraph that is no item of a checklist, or
    // under the last line.
    function boxAt(x, y) {
        const words = tap.parent as TextEdit
        if (!words || words.linkAt(x, y) !== "")
            return ""
        const at = words.positionAt(x, y)
        const line = words.positionToRectangle(at)
        if (y < line.y || y > line.y + line.height)
            return ""
        // Back to the start of its paragraph, or of its table's cell: an item and its wrapped
        // lines are one (rich text says a paragraph's end U+2029, a table's frame U+FDD0/U+FDD1).
        let start = at
        for (let steps = 0; start > 0 && steps < 4000; steps++) {
            const before = words.getText(start - 1, start)
            if (["\n", "\u2029", "\ufdd0", "\ufdd1"].indexOf(before) >= 0)
                break
            start--
        }
        // Its box: the first thing of its first line, or, drawn as a table's row (the notes of
        // a task or an event: description::task_tables), in the cell before it, on that line.
        const first = words.positionToRectangle(start)
        const middle = first.y + first.height / 2
        for (let across = first.x + 2; across >= 0; across -= 3) {
            const link = words.linkAt(across, middle)
            if (/^sioul-check:\d+$/.test(link))
                return link
        }
        return ""
    }
}
