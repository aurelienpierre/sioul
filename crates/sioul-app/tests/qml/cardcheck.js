// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The card's ✕ and its foot (docs/qt-quick.md, rule 16), checked the same way
// on every object's card by the tests that open one: one ✕ shown
// (CardClose.qml), at the card's top right, or, on a card with a top bar (a
// task's), its one « ‹ » at the top left instead; no Close with words left
// anywhere on it; and, given the card's body, that body reaching the card's
// bottom, where a row of Close took a whole line before (a phone's message
// lost it to its text, 9 December 2026).
//
//     import "cardcheck.js" as CardCheck
//     compare(CardCheck.problems(card, { body: scroll }), [])
//
// `card` is the item the card is drawn in (a dialog's: `dialog.contentItem.parent`).
.pragma library

// Every object under `item` that `test` takes: children, data, a Loader's item.
function all(item, test, out) {
    out = out || []
    if (!item)
        return out
    const kids = (item.children || []).concat(item.data || [])
    const seen = []
    for (let i = 0; i < kids.length; ++i) {
        const kid = kids[i]
        if (!kid || seen.indexOf(kid) >= 0)
            continue
        seen.push(kid)
        if (test(kid))
            out.push(kid)
        if (kid.children !== undefined || kid.data !== undefined)
            all(kid, test, out)
        if (kid.item !== undefined && kid.item !== null && typeof kid.item === "object" && kid.status !== undefined) {
            if (test(kid.item))
                out.push(kid.item)
            all(kid.item, test, out)
        }
    }
    return out
}

// A button: something that can be clicked.
function button(kid) {
    return kid !== null && typeof kid.clicked === "function" && kid.text !== undefined
}

// The ✕ of a card (CardClose.qml): the window-close icon alone, named "Close".
function cross(kid, closeWord) {
    return button(kid) && kid.icon !== undefined && kid.icon !== null && kid.icon.name === "window-close" && kid.text === closeWord
}

// What is wrong with a card, in words; [] when nothing is. Options: `closeWord`
// (the mock's word for Close, "ui-close" by default), `windowBack` (a phone's card
// in the window's card place, which the window's « ‹ » closes: no ✕ then), `body` (the item that
// must reach the card's bottom: none given, not checked), `slack` (the pixels
// a padding, a margin or a scroll bar may leave, 40 by default).
function problems(card, options) {
    const opts = options || {}
    const word = opts.closeWord || "ui-close"
    const slack = opts.slack !== undefined ? opts.slack : 40
    const out = []
    const crosses = all(card, k => k.visible === true && cross(k, word))
    // A card with a top bar (a task's, the light cards of 15 December 2026) goes back by
    // its « ‹ » at the top left, in the ✕'s stead: one, at the card's top.
    const backs = all(card, k => k.visible === true && k.objectName === "barBack" && button(k))
    if (opts.windowBack) {
        // A phone's card in the window's card place: the window's bar holds « ‹ », which
        // closes it; a ✕ beside it would be a second way back (the real profile's review).
        if (crosses.length > 0)
            out.push(crosses.length + " ✕ shown beside the window's « ‹ »")
        // Nor its own « ‹ » (« ‹ Doctor », « ‹ Tâches »): any second way back (review 38 R38-7).
        if (backs.length > 0)
            out.push(backs.length + " « ‹ » of the card's own shown beside the window's « ‹ »")
    } else if (crosses.length === 0 && backs.length === 1) {
        const at = backs[0].mapToItem(card, 0, 0)
        if (at.x > slack)
            out.push("the ‹ is " + Math.round(at.x) + " px from the card's left edge")
        if (at.y > Math.min(120, card.height / 4))
            out.push("the ‹ is " + Math.round(at.y) + " px under the card's top")
    } else if (crosses.length !== 1) {
        out.push(crosses.length + " ✕ shown, not one")
    }
    for (const x of crosses) {
        const at = x.mapToItem(card, 0, 0)
        const right = card.width - (at.x + x.width)
        if (right > slack)
            out.push("the ✕ is " + Math.round(right) + " px from the card's right edge")
        if (at.y > Math.min(120, card.height / 4))
            out.push("the ✕ is " + Math.round(at.y) + " px under the card's top")
    }
    const worded = all(card, k => k.visible === true && button(k) && k.text === word && !cross(k, word))
    if (worded.length > 0)
        out.push(worded.length + " Close with words still shown")
    if (opts.body) {
        const bottom = opts.body.mapToItem(card, 0, opts.body.height).y
        if (card.height - bottom > slack)
            out.push("the body stops " + Math.round(card.height - bottom) + " px above the card's bottom")
    }
    return out
}
