// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A product's code typed in a field by a hand scanner, which types its digits
// wherever the caret is, then Enter: told from the words the field held, so that
// those stay as they were and the code goes where codes go (SuppliesTable.qml,
// BoxesRead.qml).

import QtQuick

QtObject {
    id: codes

    // What is being typed in a field, {before, run, end}: the digits typed one after another
    // (`run`), up to the caret (`end`), and what the field held before the first (`before`); null
    // when the last letter is no digit. `typing`: the same before this letter, typed from `was` to
    // `now`, the caret at `caret`.
    function after(typing, was, now, caret) {
        let from = 0
        while (from < caret && now[from] === was[from])
            ++from
        // A digit like the one after it: it is the one before the caret.
        from = Math.min(from, Math.max(0, caret - Math.max(1, now.length - was.length)))
        const added = now.slice(from, caret)
        if (!/^\d+$/.test(added) || !was.endsWith(now.slice(caret)))
            return null
        if (typing !== null && typing.end === from)
            return { before: typing.before, run: typing.run + added, end: caret }
        return { before: was, run: added, end: caret }
    }
    // The code typed last (`typing`), with digits typed by hand just before it or not; "" for none.
    // One a supply has (`owned(code)`) first; `ownedOnly`: none but those.
    function last(typing, ownedOnly, owned) {
        if (typing === null)
            return ""
        const found = [typing.run].concat([13, 14, 12].filter(n => n < typing.run.length).map(n => typing.run.slice(-n))).filter(c => codes.isCode(c))
        return found.find(owned) || (ownedOnly ? "" : found[0] || "")
    }

    // Whether words typed are a product's code: 12 to 14 digits whose last is their check
    // digit (GTIN), never a count.
    function isCode(text) {
        const digits = String(text || "").replace(/\s/g, "")
        if (!/^\d{12,14}$/.test(digits))
            return false
        let sum = 0
        for (let i = digits.length - 2, weight = 3; i >= 0; i--, weight = 4 - weight)
            sum += Number(digits[i]) * weight
        return (10 - sum % 10) % 10 === Number(digits[digits.length - 1])
    }

    // The same product's code, an EAN-13 and its GTIN-14 with a 0 before it alike.
    function same(a, b) {
        const bare = t => String(t || "").replace(/\s/g, "").replace(/^0+/, "")
        return bare(a) !== "" && bare(a) === bare(b)
    }
}
