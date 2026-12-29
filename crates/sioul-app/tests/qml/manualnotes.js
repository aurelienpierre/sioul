// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What the « ? » under an item explain (ManualButton.qml): the texts the window
// does not print, which their sheet says (docs/manual.md), for the tests that
// check them:
//     import "manualnotes.js" as ManualNotes
//     verify(ManualNotes.says(panel, "the text"))
.pragma library

function all(item, found) {
    found = found || []
    if (!item)
        return found
    if (item.objectName === "manualButton" && item.visible)
        item.shownNotes.forEach(note => found.push(note.text))
    const children = item.children || []
    for (let i = 0; i < children.length; ++i)
        all(children[i], found)
    if (item.contentItem && item.contentItem !== item && children.indexOf(item.contentItem) < 0)
        all(item.contentItem, found)
    return found
}

function says(item, text) {
    return all(item).indexOf(text) >= 0
}
