// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a page of settings asked and has not read back yet (review 10
// R10-4). A change is written by the settings' writer, off the window's
// thread (backend.rs, `change_setting`); its row shows the value asked at
// once, never the old one, until the page's rows are read again after the
// write (`arrived`). The page reads its rows again only for a key it asked
// (R10-14), and says only its own keys' problems. Lives in the page, never in
// a static: each page its own. Every host of settings' rows has one (Settings,
// a page's ⚙, Accounts, the vault's card, What reaches you's lists) or is
// given its page's (`pending` of WordsTab, ReachesTab, DevicesTab): no control
// flicks back.
//
// A key written is let go when rows read after it hold the value asked
// (review 11 R11-6: rows read before the write may still arrive after it), or
// at the second reading after it, whatever that holds (a list rebased over
// another device's change holds more than was asked; a value normalised or
// refused in part holds something else). A reading that keeps a key for the
// second one makes `arrived` return true: the host then asks that reading at
// once (review 12 R12-5), said even when unchanged (Asked.qml `againSaid`),
// never waiting for an unrelated one, so that the row shows what holds and its
// next change is set over that. A refusal while another change of the key
// is on its way keeps the later change shown (R11-7); the last refused, the
// files' value shows again. A sub-key (an attention row's cell, "key.row") is
// found in its row's list of cells (R11-8).

import QtQuick

QtObject {
    id: pending

    // Key → the value asked, shown by the rows (SettingRow.qml's `pending`) until read back.
    property var values: ({})
    // Keys written, whose rows are being read again: let go once they come.
    property var written: []
    // Key → how many of its changes are still on their way (asked twice before the first
    // is written: shown as asked until the last is written).
    property var counts: ({})
    // Written key → readings come since its write that did not hold the value asked.
    property var seen: ({})

    // Whether a change asked is still on its way to the files (its `settingWritten` not heard):
    // its host is kept made meanwhile (PageKeeper.qml), so that a refusal is said.
    function onItsWay() {
        return Object.keys(pending.counts).some(key => (pending.counts[key] || 0) > 0)
    }

    function holds(key) {
        return Object.prototype.hasOwnProperty.call(pending.values, key)
    }

    // Two values alike, whatever the order of an object's keys.
    function same(a, b) {
        if (a === b)
            return true
        if (a === null || b === null || a === undefined || b === undefined || typeof a !== "object" || typeof b !== "object")
            return false
        if (Array.isArray(a) !== Array.isArray(b))
            return false
        const ka = Object.keys(a)
        const kb = Object.keys(b)
        if (ka.length !== kb.length)
            return false
        return ka.every(k => Object.prototype.hasOwnProperty.call(b, k) && pending.same(a[k], b[k]))
    }

    // What `rows` say of `key`: "" not among them, "same" holding the value asked, "other".
    function found(rows, key) {
        const asked = pending.values[key]
        const exact = rows.find(row => row.key === key)
        if (exact !== undefined)
            return pending.same(exact.value, asked) ? "same" : "other"
        // A cell of a row of radios: "row:choice" among the row's cells.
        const parent = rows.find(row => key.startsWith(row.key + ".") && Array.isArray(row.value))
        if (parent !== undefined)
            return parent.value.indexOf(key.slice(parent.key.length + 1) + ":" + asked) >= 0 ? "same" : "other"
        return ""
    }

    // A change asked from the page: shown at once.
    function asked(key, value) {
        pending.values = Object.assign({}, pending.values, { [key]: value })
        pending.counts = Object.assign({}, pending.counts, { [key]: (pending.counts[key] || 0) + 1 })
        pending.written = pending.written.filter(k => k !== key)
    }

    // A change asked but refused at once: the files' value shown again, unless another change of
    // it is still on its way.
    function forget(key) {
        if (!pending.holds(key))
            return
        const left = Math.max(0, (pending.counts[key] || 1) - 1)
        if (left > 0) {
            pending.counts = Object.assign({}, pending.counts, { [key]: left })
            return
        }
        pending.drop(key)
    }

    function drop(key) {
        const values = Object.assign({}, pending.values)
        delete values[key]
        pending.values = values
        const counted = Object.assign({}, pending.counts)
        delete counted[key]
        pending.counts = counted
        const seen = Object.assign({}, pending.seen)
        delete seen[key]
        pending.seen = seen
        pending.written = pending.written.filter(k => k !== key)
    }

    // `settingWritten` heard: whether the page should read its rows again. Written, once its last
    // change is: read again, the value kept until rows read after it come. Refused: read again
    // too (the files may hold another change of it, written meanwhile), the later change still on
    // its way kept shown, else the files' value.
    function heard(key, problem) {
        if (!pending.holds(key))
            return false
        if (problem !== "") {
            pending.forget(key)
            return true
        }
        const left = Math.max(0, (pending.counts[key] || 1) - 1)
        pending.counts = Object.assign({}, pending.counts, { [key]: left })
        // Another change of it still on its way: shown as asked until that one is written too.
        if (left > 0)
            return false
        if (pending.written.indexOf(key) < 0)
            pending.written = pending.written.concat([key])
        pending.seen = Object.assign({}, pending.seen, { [key]: 0 })
        return true
    }

    // The page's rows read again: what was written is in them now, unless they were read before
    // its write. `rows`: the rows that came. `partial`: the page reads its rows in parts
    // (Accounts' shared rows, each address's own): a key not among these waits for its part;
    // otherwise a key no row shows is let go. Returns whether a key was kept for a second
    // reading: the host asks it at once (`againSaid`).
    function arrived(rows, partial) {
        if (pending.written.length === 0)
            return false
        let more = false
        const all = rows || []
        const still = []
        const values = Object.assign({}, pending.values)
        const counted = Object.assign({}, pending.counts)
        const seen = Object.assign({}, pending.seen)
        for (const key of pending.written) {
            const state = pending.found(all, key)
            if (state === "" && partial === true) {
                still.push(key)
                continue
            }
            // Read before its write, maybe: kept for the next reading, asked after the write.
            if (state === "other" && (seen[key] || 0) < 1) {
                seen[key] = (seen[key] || 0) + 1
                still.push(key)
                more = true
                continue
            }
            delete values[key]
            delete counted[key]
            delete seen[key]
        }
        pending.values = values
        pending.counts = counted
        pending.seen = seen
        pending.written = still
        return more
    }
}
