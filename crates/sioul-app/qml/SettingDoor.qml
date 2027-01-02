// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A setting opened by its key, wherever it lives now: from a link
// (`settings:<key>`), a notice (`sioul:settings/<key>`) or a page
// (main.qml's `showParameters`). A setting that one page reads lives behind
// that page's ⚙ (the core's `settings::page_of`, asked as `settingPage`):
// the page is shown, its ⚙ opened at the setting; Bitwarden's are the
// Accounts page's card. Every other one is in Settings, at its tab
// (ParametersPage.qml's `showSetting`, which also knows the older keys).
// The rules are a page of their own since 5 December 2026 (RulesPage.qml):
// "rules", and any key under it, opens that page, wherever the link was
// written before (Settings ▸ Rules). The window's pages are made the first
// time they are shown: each is asked for once its page number is set.

import QtQuick

QtObject {
    id: door

    // The window (main.qml): `page`, and the pages by name.
    required property var window
    // Sioul's backend (backend.rs): where a setting lives (`settingPage`).
    required property var sioul

    // The pages whose ⚙ holds settings of their own, as `settings::PAGES`
    // names them: the window's page number and its name there. Bitwarden's
    // are Accounts' card, at the top of Your accounts.
    // The last eight hold what no link by key leads to (`settings::MORE_PAGES`):
    // the palette opens them there (`go`).
    readonly property var pages: ({
        "notes": [6, "notesPage"],
        "sites": [3, "sitesPage"],
        "bitwarden": [11, "accountsPage"],
        "agenda": [4, "agendaPage"],
        "tasks": [1, "tasksPage"],
        "money": [9, "budgetsPage"],
        "texts": [14, "textsPage"],
        "porch": [0, "porchPage"],
        "mail": [2, "mailPage"],
        "contacts": [5, "contactsPage"],
        "letters": [15, "lettersPage"],
        "papers": [13, "papersPage"],
        "supplies": [17, "suppliesPage"],
        "clients": [20, "clientsPage"],
        "bookmarks": [18, "bookmarksPage"],
        "accounts": [11, "accountsPage"]
    })

    // Whether this device has the page: a device with telephony (a phone, a tablet
    // with a SIM) has no Texts page, as main.qml's `openTexts` says.
    function here(view) {
        return view !== "texts" || door.sioul.telephony !== true
    }

    function open(key) {
        if (key === "rules" || key.startsWith("rules.")) {
            // "rules.mail": Mail's section opened and in view (Mail ▸ ⚙ ▸ Filters' link);
            // "rules.project:<id>": Mail's section, the project's name searched for (a project's
            // mail card); "rules.rule:<id>": that rule's card open (the card's "Edit in Rules");
            // "rules.section:<id>": that section in view (What reaches you's "These as rules").
            const project = key.startsWith("rules.project:") ? key.slice("rules.project:".length) : ""
            const rule = key.startsWith("rules.rule:") ? key.slice("rules.rule:".length) : ""
            const section = key.startsWith("rules.section:") ? key.slice("rules.section:".length) : ""
            door.window.showRules(section !== "" ? section : key === "rules.mail" || project !== "" ? "message" : "", "", project, rule)
            return
        }
        // Found off the window's thread: the last answer for this key at once, else it comes
        // by `answered` and the door opens then.
        const view = door.sioul.settingPage(key)
        if (view === "") {
            door.waiting = key
            return
        }
        door.waiting = ""
        door.go(key, view)
    }

    // A key asked whose page was not known yet ("" for none).
    property string waiting: ""

    readonly property var heard: Connections {
        target: door.sioul

        function onAnswered(key, answer) {
            if (door.waiting === "" || key !== "setting-page " + door.waiting || answer === "")
                return
            const asked = door.waiting
            door.waiting = ""
            door.go(asked, answer)
        }
    }

    // The setting's page shown, its ⚙ open at it; "settings" (or a page this device has not): Settings.
    function go(key, view) {
        const place = door.here(view) ? door.pages[view] : undefined
        if (place === undefined) {
            door.window.linkLeaves("")
            door.window.page = 12
            if (door.window.parametersPage)
                door.window.parametersPage.showSetting(key)
            return
        }
        door.window.linkLeaves("")
        door.window.page = place[0]
        const page = door.window[place[1]]
        // A page without a ⚙ of its own on this device (Android's Sites page): the page alone.
        if (page && typeof page.openSettings === "function")
            page.openSettings(true, key === view ? "" : key)
    }
}
