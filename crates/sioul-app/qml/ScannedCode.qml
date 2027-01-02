// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A product's code typed in a field by a hand scanner, which types its digits
// wherever the caret is, then Enter: told from the words the field held, so that
// those stay as they were and the code goes where codes go (SuppliesTable.qml,
// BoxesRead.qml).

import QtQuick

QtObject {
    id: codes

    // The longest a hand scanner takes from one digit to the next, in ms; a hand takes more.
    readonly property int pace: 80

    // What is being typed in a field, {before, run, end, times}: the digits typed one after another
    // (`run`), when each came (`times`; those pasted at once, never: no scanner does), up to the caret (`end`), and what the field held before the
    // first (`before`); null when the last letter is no digit. `typing`: the same before this letter, typed from `was` to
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
        const times = Array.from(added).map(() => added.length === 1 ? Date.now() : NaN)
        if (typing !== null && typing.end === from)
            return { before: typing.before, run: typing.run + added, end: caret, times: typing.times.concat(times) }
        return { before: was, run: added, end: caret, times: times }
    }
    // What is typed in a field without a stop, letters or digits, {before, start, end}: from where
    // to where, and what the field held before the first of them, the words they took the place of
    // (selected) with it. `began`: the same before this letter.
    function since(began, was, now, caret) {
        let from = 0
        while (from < caret && now[from] === was[from])
            ++from
        from = Math.min(from, Math.max(0, caret - Math.max(1, now.length - was.length)))
        if (began !== null && began.end === from && was.endsWith(now.slice(caret)))
            return { before: began.before, start: began.start, end: caret }
        return { before: was, start: from, end: caret }
    }
    // A product's code that came in one piece, pasted or given by a keyboard that reads codes: no
    // pace tells it from a number the field is for. "" for none.
    function inOnePiece(typing) {
        return typing !== null && typing.times.every(t => isNaN(t)) && codes.isCode(typing.run) ? typing.run : ""
    }
    // Whether the last `n` digits came as a hand scanner types them.
    function scanned(typing, n) {
        return typing.times[typing.times.length - 1] - typing.times[typing.times.length - n] <= (n - 1) * codes.pace
    }
    // The code typed last (`typing`), with digits typed by hand just before it or not; "" for none.
    // One a supply has (`owned(code)`) first; else one that came as a scanner types it, never a
    // number a hand typed (an order's may end as a code does); `ownedOnly`: none but the first.
    function last(typing, ownedOnly, owned) {
        if (typing === null)
            return ""
        const found = [typing.run].concat([13, 14, 12].filter(n => n < typing.run.length).map(n => typing.run.slice(-n))).filter(c => codes.isCode(c))
        return found.find(owned) || (ownedOnly ? "" : found.find(c => codes.scanned(typing, c.length)) || "")
    }
    // The same where boxes are read (BoxesRead.qml), whose codes are mostly new: one of 8 digits
    // too (a small box's), when it came as a scanner types it.
    function box(typing, owned) {
        const known = codes.last(typing, false, owned)
        if (known !== "" || typing === null || typing.run.length < 8)
            return known
        const eight = typing.run.slice(-8)
        return codes.checks(eight) && (owned(eight) || codes.scanned(typing, 8)) ? eight : ""
    }
    // What a Data Matrix or a GS1 barcode says, typed at the end of a field by a scanner: its
    // product's code first ("01"), then its lot or a date; {before, text}, null for none. The words
    // before it may hold a "01" too: each is tried with its check digit, one followed by a lot,
    // a date or a serial number before one followed by anything else.
    function gs1(text) {
        const whole = String(text || "")
        for (const next of [/^(10|11|15|17|21)\S/, /^(?!0[012])\d\d\S/]) {
            for (let at = whole.indexOf("01"); at >= 0; at = whole.indexOf("01", at + 1)) {
                const said = whole.slice(at + 2)
                if (!/^\d{14}\S+$/.test(said) || !next.test(said.slice(14)) || !codes.checks(said.slice(0, 14)))
                    continue
                const sign = /\][A-Za-z]\d$/.exec(whole.slice(0, at))
                const from = sign === null ? at : sign.index
                return { before: whole.slice(0, from), text: whole.slice(from) }
            }
        }
        return null
    }
    // A code typed, as a reader gives those of a picture ({text, format…}). `typed`: what follows
    // a lot number in a Data Matrix is told by a sign that a field does not keep, so it is to check.
    function given(text) {
        const whole = codes.gs1(text)
        const matrix = whole !== null && whole.before === ""
        return { text: text, raw: matrix ? "" : text, symbology: "", format: matrix ? "DataMatrix" : "", gs1: false, typed: true }
    }

    // Whether words typed are a product's code: 12 to 14 digits whose last is their check
    // digit (GTIN), never a count.
    function isCode(text) {
        const digits = String(text || "").replace(/\s/g, "")
        return /^\d{12,14}$/.test(digits) && codes.checks(digits)
    }
    // Whether a code is a French medicine's (`barcodes::is_medicine`).
    function isMedicine(code) {
        return /^0?3400\d{9}$/.test(code)
    }
    // Whether its last digit is the check digit of the others.
    function checks(digits) {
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
