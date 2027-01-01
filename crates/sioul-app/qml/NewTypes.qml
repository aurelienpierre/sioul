// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What can be made new, from anywhere: the one list « Nouveau » (NewMenu.qml)
// and the palette (CommandPalette.qml) offer. A type made in more than one way holds
// its ways.

import QtQuick

QtObject {
    id: newTypes

    // The optional features as the backend says them (`sioul.features`, docs/features.md).
    property string features: ""

    // Every type that this device can make, its ways too: a way that is hidden (`hiddenKinds`: a
    // phone's bookmark from a file) is left out, and a type left with one way is that way's own line.
    readonly property var types: newTypes.every.map(t => {
        const ways = (t.ways || []).filter(w => newTypes.hiddenKinds.indexOf(w.kind) < 0)
        if (!t.ways || ways.length === t.ways.length)
            return t
        return Object.assign({ kind: t.kind, words: t.words, icon: t.icon }, ways.length > 1 ? { ways: ways } : {})
    })
    // Every type there is, in one order, each with its words and its icon (named `icon`,
    // as the test of the bundled icons reads them: crates/sioul-app/tests/icons.rs),
    // and its ways where it has several.
    readonly property var every: [
        { kind: "mail", words: "new-mail", icon: "mail-message-new" },
        { kind: "task", words: "new-task", icon: "view-task" },
        // A routine is a data object too (chores-routines §5.2): the tab « Routines », its offer open.
        { kind: "routine", words: "new-routine", icon: "view-refresh" },
        { kind: "event", words: "new-event", icon: "view-calendar-day" },
        // A card typed, or a place's card made from the map (places design §4, « Chercher un lieu… »).
        { kind: "contact", words: "new-contact", icon: "contact-new", ways: [
            { kind: "contact-card", words: "new-contact-card", icon: "document-edit" },
            { kind: "contact-place", words: "new-contact-place", icon: "mark-location" }
        ] },
        // The person or the body you work for: a name is enough, no contact card is needed.
        { kind: "client", words: "new-client", icon: "address-book-new" },
        { kind: "note", words: "new-note", icon: "view-pim-notes", ways: [
            { kind: "note-written", words: "new-note-written", icon: "document-edit" },
            { kind: "memo", words: "new-note-memo", icon: "media-record" },
            // A line on today's page (« La journée », bullet journal 15o).
            { kind: "day-line", words: "new-note-day", icon: "view-calendar-day" }
        ] },
        { kind: "bookmark", words: "new-bookmark", icon: "bookmark-new", ways: [
            { kind: "bookmark-web", words: "new-bookmark-web", icon: "insert-link" },
            { kind: "bookmark-file", words: "new-bookmark-file", icon: "document-new" }
        ] },
        { kind: "movement", words: "new-movement", icon: "view-financial-account-add" },
        { kind: "budget", words: "new-budget", icon: "wallet-open" },
        { kind: "invoice", words: "new-invoice", icon: "view-financial-account-cash" },
        { kind: "paper", words: "new-paper", icon: "document-new" },
        { kind: "letter", words: "new-letter", icon: "mail-read", ways: [
            { kind: "letter-write", words: "letters-add-write", icon: "document-edit" },
            { kind: "letter-received", words: "new-letter-received", icon: "document-scan" },
            // A PDF form to fill, its copy saved beside it (docs/pdf-forms.md): mostly sent with a letter.
            { kind: "form", words: "new-form", icon: "document-sign" }
        ] },
        { kind: "supply", words: "new-supply", icon: "sioul-supplies" },
        { kind: "time", words: "new-time", icon: "chronometer-start" },
        // The projects' own icon (Theme.kindIcons), never the new folder's.
        { kind: "project", words: "new-project", icon: "folder-documents" }
    ]

    // The kinds of an optional feature that is off (`sioul.features`, docs/features.md) are left
    // out; nothing else ever is (it fails open).
    readonly property var hiddenKinds: {
        try {
            const hidden = JSON.parse(newTypes.features || "{}").hidden
            return hidden && Array.isArray(hidden.kinds) ? hidden.kinds : []
        } catch (e) {
            return []
        }
    }
    // The types offered now.
    readonly property var offered: newTypes.types.filter(t => newTypes.hiddenKinds.indexOf(t.kind) < 0)

    function typeOf(kind) {
        return newTypes.types.find(t => t.kind === kind) || null
    }
}
