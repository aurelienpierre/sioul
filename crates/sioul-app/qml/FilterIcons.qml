// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The icon of each filter and of the sort, the same for the same thing on
// every page (docs/qt-quick.md, rules 2 and 20: "a filter's drop-down carries
// an icon before its words"). One table, walked by the tests
// (tst_viewhead.qml): a page names a filter by its key, never by an icon.
// A QML type, not a JavaScript file: the window's module holds QML files only
// (build.rs), and each part that needs the table makes one (`FilterIcons { id: icons }`).

import QtQml

QtObject {
    readonly property var filterIcons: ({
            "search": "system-search",
            // The states of a type: tasks, projects, events, invoices, texts.
            "state": "task-complete",
            // Mail's one plain list: All, Unread, Sent, Junk.
            "mail": "mail-message",
            "areas": "sioul-areas",
            "category": "tag",
            "project": "folder-symbolic",
            // The sources: where a type's objects are kept.
            "addresses": "mail-folder-inbox",
            "agendas": "view-calendar",
            "lists": "view-list-details",
            "books": "address-book-new",
            "accounts": "view-bank",
            "columns": "view-list-details",
            // A filter of the type's own.
            "person": "user-identity",
            "group": "system-users",
            "client": "user-properties",
            "type": "text-x-generic",
            "year": "view-calendar-day",
            // The dates asked that are behind (Tasks).
            "passed": "view-calendar-day",
            // "More criteria…", and "Filters" where the line folds.
            "more": "view-filter",
            "sort": "view-sort"
        })

    // The icon of a filter by its key; "" for a key the table lacks.
    function of(key) {
        return filterIcons[key] || ""
    }
}
