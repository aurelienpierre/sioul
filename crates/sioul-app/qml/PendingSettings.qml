// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a page of settings asked and has not read back yet (review 10
// R10-4). A change is written by the settings' writer, off the window's
// thread (backend.rs, `change_setting`); its row shows the value asked at
// once, never the old one, until the page's rows are read again after the
// write (`arrived`). A refused change goes at once: the row shows what the
// files hold. The page reads its rows again only for a key it asked (R10-14),
// and says only its own keys' problems. Lives in the page, never in a static:
// each page its own.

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

    function holds(key) {
        return Object.prototype.hasOwnProperty.call(pending.values, key)
    }

    // A change asked from the page: shown at once.
    function asked(key, value) {
        pending.values = Object.assign({}, pending.values, { [key]: value })
        pending.counts = Object.assign({}, pending.counts, { [key]: (pending.counts[key] || 0) + 1 })
        pending.written = pending.written.filter(k => k !== key)
    }

    // A change asked but refused at once, or refused once written: the files' value shown again.
    function forget(key) {
        if (!pending.holds(key))
            return
        const left = Object.assign({}, pending.values)
        delete left[key]
        pending.values = left
        const counted = Object.assign({}, pending.counts)
        delete counted[key]
        pending.counts = counted
        pending.written = pending.written.filter(k => k !== key)
    }

    // `settingWritten` heard: whether it is this page's to read again (a key it asked, written).
    // Refused, it is forgotten at once and the page says its problem.
    function heard(key, problem) {
        if (!pending.holds(key))
            return false
        if (problem !== "") {
            pending.forget(key)
            return false
        }
        const left = Math.max(0, (pending.counts[key] || 1) - 1)
        pending.counts = Object.assign({}, pending.counts, { [key]: left })
        // Another change of it still on its way: shown as asked until that one is written too.
        if (left > 0)
            return false
        if (pending.written.indexOf(key) < 0)
            pending.written = pending.written.concat([key])
        return true
    }

    // The page's rows read again: what was written is in them now.
    function arrived() {
        if (pending.written.length === 0)
            return
        const left = Object.assign({}, pending.values)
        const counted = Object.assign({}, pending.counts)
        for (const key of pending.written) {
            delete left[key]
            delete counted[key]
        }
        pending.values = left
        pending.counts = counted
        pending.written = []
    }
}
