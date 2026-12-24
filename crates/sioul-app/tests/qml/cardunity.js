// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One geometry for every object's card (card-unity, 24 December 2026), measured the same way
// by every test that opens a card: the task's and the event's (tst_cards.qml), the side card's
// (tst_thingcard.qml), the message's in the Mail page (tst_mailopen.qml), the note's in the
// Notes page (tst_notespage.qml), the frame's own (tst_cardunity.qml). The numbers are the
// theme's names (Theme.qml): `cardPadding`, `cardBar`, `cardBarInset`, `cardFoot`.
//
//     import "cardunity.js" as CardUnity
//     compare(CardUnity.problems(card, { bar: …, title: …, body: …, toolbar: … }, theme), [])
//
// `card` is the item the card is drawn in, from its top-left corner: its ground, its line on the
// left. Each part, when given, is measured from it:
// - `bar`: the row of the bar's buttons, from the card's top, `cardBar` high (higher only with
//   `barWraps`, a light card's actions that wrap on purpose), its sides `cardPadding −
//   cardBarInset` from the card's edges (the buttons' own padding);
// - `close`: its ✕, when shown, ending `cardPadding − cardBarInset` from the right edge;
// - `line`: the line under the bar, edge to edge, its top at the bar's bottom (review 38 R38-3);
// - `title`: `cardPadding` from each side; with `line` given, its top `cardTitleGap` under the
//   line's bottom;
// - `body`: the scrolling column, `cardPadding` from each side; with `title` given, its top
//   `cardTitleGap + cardPadding / 2` under the title's bottom (review 39 R39-6); with `scroll`
//   given (the scrolling area: a Flickable, or a ScrollView), its end `cardPadding / 2` above the
//   area's end, scrolled to the bottom: the room above the links' bar (`linesUnder`: a card
//   whose lines stand under its title, its body's top not measured from the title);
// - `within`: nothing shown ends past the card's right edge (what a part clips is its own);
// - `toolbar`: the links' bar, edge to edge, `cardFoot` high, at the card's very bottom.
// A problem reads « toolbar x = 10, not 0 ».
.pragma library

function near(a, b) {
    return Math.abs(a - b) < 0.6
}

// A scrolling area's Flickable: itself, or a ScrollView's content.
function flickOf(scroll) {
    return scroll.contentItem && scroll.contentItem.contentHeight !== undefined && scroll.contentY === undefined ? scroll.contentItem : scroll
}

// What is wrong with a card's geometry, in words; [] when nothing is.
function problems(card, parts, theme) {
    const out = []
    const pad = theme.cardPadding
    const width = card.width
    const height = card.height
    function place(item) {
        return item.mapToItem(card, 0, 0)
    }
    function say(part, what, was, wanted) {
        out.push(part + " " + what + " = " + Math.round(was * 10) / 10 + ", not " + Math.round(wanted * 10) / 10)
    }
    function sides(part, item, inset) {
        const at = place(item)
        if (!near(at.x, inset))
            say(part, "x", at.x, inset)
        if (!near(at.x + item.width, width - inset))
            say(part, "right", at.x + item.width, width - inset)
        return at
    }
    if (parts.bar) {
        const at = sides("bar", parts.bar, pad - theme.cardBarInset)
        if (!near(at.y, 0))
            say("bar", "y", at.y, 0)
        if (parts.barWraps ? parts.bar.height < theme.cardBar - 0.5 : !near(parts.bar.height, theme.cardBar))
            say("bar", "height", parts.bar.height, theme.cardBar)
    }
    if (parts.close && parts.close.visible) {
        const right = place(parts.close).x + parts.close.width
        if (!near(right, width - (pad - theme.cardBarInset)))
            say("close", "right", right, width - (pad - theme.cardBarInset))
    }
    // The heights: the line right under the bar, the title `cardTitleGap` under the line.
    if (parts.line) {
        const at = sides("line", parts.line, 0)
        if (parts.bar && !near(at.y, place(parts.bar).y + parts.bar.height))
            say("line", "y", at.y, place(parts.bar).y + parts.bar.height)
        if (!near(parts.line.height, 1))
            say("line", "height", parts.line.height, 1)
        if (parts.title && !near(place(parts.title).y, at.y + parts.line.height + theme.cardTitleGap))
            say("title", "y", place(parts.title).y, at.y + parts.line.height + theme.cardTitleGap)
    }
    if (parts.title)
        sides("title", parts.title, pad)
    if (parts.body) {
        const at = sides("body", parts.body, pad)
        // A card whose lines stand under its title in the head (`linesUnder`) starts its body under them.
        if (parts.title && parts.title.visible && !parts.linesUnder) {
            const under = place(parts.title).y + parts.title.height + theme.cardTitleGap + pad / 2
            if (parts.scroll ? !near(at.y + flickOf(parts.scroll).contentY, under) : !near(at.y, under))
                say("body", "y", at.y, under)
        }
        if (parts.scroll) {
            // Its end in the scrolling area's content: `pad / 2` above the content's end.
            const flick = flickOf(parts.scroll)
            const end = parts.body.mapToItem(flick.contentItem, 0, parts.body.height).y
            const room = flick.contentHeight - end
            if (!near(room, pad / 2))
                say("body", "end", room, pad / 2)
        }
    }
    if (parts.within) {
        const edge = width + 1
        function walk(item) {
            if (!item || item.visible === false)
                return
            if (item !== card && item.width > 0 && item.height > 0) {
                const right = place(item).x + item.width
                if (right > edge)
                    out.push("past the right edge: " + String(item).split("(")[0] + (item.objectName ? " " + item.objectName : "") + " ends at " + Math.round(right))
            }
            if (item.clip && item !== card)
                return
            for (const kid of item.children || [])
                walk(kid)
        }
        walk(card)
    }
    if (parts.toolbar) {
        const at = sides("toolbar", parts.toolbar, 0)
        if (!near(parts.toolbar.height, theme.cardFoot))
            say("toolbar", "height", parts.toolbar.height, theme.cardFoot)
        if (!near(at.y + parts.toolbar.height, height))
            say("toolbar", "bottom", at.y + parts.toolbar.height, height)
    }
    return out
}

// The card's measure against what is known of it: a card listed as still wrong (`known`) must
// show a problem, so that the list empties as each card moves onto the one frame (a card fixed
// and still listed is said); any other card none. "" when it holds, else what to say.
function verdict(name, found, known) {
    if (known)
        return found.length > 0 ? "" : name + ": measured right, but listed as still wrong: take it off the list"
    return found.length === 0 ? "" : name + ": " + found.join("; ")
}
