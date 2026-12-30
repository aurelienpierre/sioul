// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Something new, of any type, from anywhere (docs/qt-quick.md, rule 14, « Nouveau »):
// one entry for each type of data, never an act (« Où j'en suis » lives in the
// card « Maintenant ») nor an automation (a rule is added on the Rules page; the
// owner's rule of 22 December 2026); a type made in more than one way (a note:
// written or a voice memo; a bookmark: to the web or to a file; a paper letter:
// to write, received, or a PDF form to fill, which goes with a letter) opens a
// submenu with its ways. Every entry has its icon and one indent, with ways or not. The type of the page
// where you are comes first, above a filet, its ways shown directly, the
// first line ready under Enter; it is not repeated below. One button and one
// key (Ctrl+N) for all; each opens where that type lives, a rule its new card
// over the page where you are (RuleEditor.qml). No page has a "new" button
// of its own.
//
// Keys, none a letter (BÉPO): ↑ ↓, Home, End; → or Enter opens a submenu,
// its first way ready; ← closes it; Escape closes the menu. On a phone
// (`compact`) a submenu has no room beside the menu: an entry with ways
// unfolds in place, its ways indented under it; a press again folds it.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

SioulMenu {
    id: newMenu

    required property var sioul
    required property var window

    // The types of the page where you are, the first one first (Budgets: the tab's, then its two others).
    property var hoisted: []
    // Laid out as on a phone: the ways unfold in place.
    property bool compact: false
    // On a phone, the entry unfolded ("" none).
    property string unfolded: ""

    // Submenus beside the menu on a computer, whatever the platform says of its pointer
    // (→ opens one, ← closes it); on a phone none is made (`build`).
    cascade: !newMenu.compact

    // Every type, in one order, each with its words and its icon (named `icon`,
    // as the test of the bundled icons reads them: crates/sioul-app/tests/icons.rs),
    // and its ways where it has several.
    readonly property var types: [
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
            const hidden = JSON.parse(newMenu.sioul.features || "{}").hidden
            return hidden && Array.isArray(hidden.kinds) ? hidden.kinds : []
        } catch (e) {
            return []
        }
    }
    // The types offered now.
    readonly property var offered: newMenu.types.filter(t => newMenu.hiddenKinds.indexOf(t.kind) < 0)

    // Every line's indent before its icon, with ways or not, so that the icons and the
    // words of the whole menu stand in one column (a report of 22 December 2026: the list
    // looked dented where an entry with ways had no icon and Qt's own padding).
    readonly property int lineIndent: 12

    // The menu laid out for a page: its types (`hoisted`), a phone or not.
    function prepare(hoisted, compact) {
        newMenu.hoisted = (hoisted || []).filter(k => newMenu.offered.some(t => t.kind === k))
        newMenu.compact = compact === true
        newMenu.unfolded = ""
        newMenu.build()
    }

    // Every type, before a page asks for its own first.
    Component.onCompleted: newMenu.build()

    function typeOf(kind) {
        return newMenu.types.find(t => t.kind === kind) || null
    }

    // A menu's line, whatever its kind; null past its last.
    function lineAt(menu, index) {
        return menu.itemAt(index)
    }

    // The lines, made again: the page's types and their ways, a filet, every other type.
    // Each made with the menu as its owner: one made without would be the JavaScript
    // engine's, and collected while the menu still shows it.
    function build() {
        while (newMenu.count > 0) {
            const sub = newMenu.lineAt(newMenu, 0) ? newMenu.lineAt(newMenu, 0).subMenu : null
            if (sub) {
                // A submenu's line is the menu's own: the submenu goes, and its line with it.
                newMenu.removeMenu(sub)
                sub.destroy()
            } else {
                const item = newMenu.takeItem(0)
                if (item)
                    item.destroy()
            }
        }
        for (const kind of newMenu.hoisted) {
            const type = newMenu.typeOf(kind)
            for (const way of type.ways || [type])
                newMenu.addItem(lineComponent.createObject(newMenu.contentItem, { kind: way.kind, words: way.words, iconName: way.icon, place: "hoisted" }))
        }
        if (newMenu.hoisted.length > 0)
            newMenu.addItem(filetComponent.createObject(newMenu.contentItem))
        for (const type of newMenu.offered) {
            if (newMenu.hoisted.indexOf(type.kind) >= 0)
                continue
            if (!type.ways) {
                newMenu.addItem(lineComponent.createObject(newMenu.contentItem, { kind: type.kind, words: type.words, iconName: type.icon, place: "entry" }))
            } else if (newMenu.compact) {
                newMenu.addItem(foldComponent.createObject(newMenu.contentItem, { kind: type.kind, words: type.words, iconName: type.icon }))
                if (newMenu.unfolded === type.kind)
                    for (const way of type.ways)
                        newMenu.addItem(lineComponent.createObject(newMenu.contentItem, { kind: way.kind, words: way.words, iconName: way.icon, place: "way", indent: 24 }))
            } else {
                const sub = subComponent.createObject(newMenu, { kind: type.kind, objectName: "newSub:" + type.kind, title: newMenu.sioul.text(type.words) }) as SioulMenu
                for (const way of type.ways)
                    sub.addItem(lineComponent.createObject(sub.contentItem, { kind: way.kind, words: way.words, iconName: way.icon, place: "way" }))
                newMenu.addMenu(sub)
                // The line Qt makes for the submenu: its type's icon and the menu's one indent.
                const entry = newMenu.lineAt(newMenu, newMenu.count - 1)
                if (entry && entry.subMenu === sub) {
                    entry.icon.name = type.icon
                    entry.leftPadding = newMenu.lineIndent
                }
            }
        }
    }

    // On a phone: an entry with ways unfolded in place, or folded again; one at a time.
    function fold(kind) {
        newMenu.unfolded = newMenu.unfolded === kind ? "" : kind
        newMenu.build()
        for (let i = 0; i < newMenu.count; ++i)
            if (newMenu.lineAt(newMenu, i).objectName === "newFold:" + kind)
                newMenu.currentIndex = i
    }

    // The entry with the focus: its submenu opened beside it, its first way ready; true when it has one.
    function openSub() {
        const item = newMenu.lineAt(newMenu, newMenu.currentIndex)
        if (!item || !item.subMenu)
            return false
        item.subMenu.popup(item, item.width, 0)
        item.subMenu.currentIndex = 0
        item.subMenu.contentItem.forceActiveFocus(Qt.TabFocusReason)
        return true
    }

    function focusCurrent() {
        newMenu.contentItem.forceActiveFocus(Qt.TabFocusReason)
    }

    // → or Enter on an entry with ways opens its submenu (Qt's Menu leaves → to the platform),
    // through SioulMenu's one list: a list of its own here would share the lines with it (16a).
    onKeyPressed: event => {
        if (event.key === Qt.Key_Right) {
            event.accepted = newMenu.openSub()
        } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            // An entry with ways opens them; any other line is made, as a click makes it.
            if (!newMenu.openSub()) {
                const item = newMenu.lineAt(newMenu, newMenu.currentIndex)
                if (item && item.enabled)
                    item.triggered()
                if (item && item.objectName.indexOf("newFold:") !== 0)
                    newMenu.close()
            }
            event.accepted = true
        }
    }

    // The first line ready under Enter (Ctrl+N then Enter makes the page's own).
    onOpened: {
        newMenu.currentIndex = 0
        newMenu.contentItem.forceActiveFocus(Qt.TabFocusReason)
    }

    Component {
        id: lineComponent

        MenuItem {
            id: line

            property string kind: ""
            property string words: ""
            property string iconName: ""
            // "hoisted": the page's own; "entry": a type of one way; "way": in a submenu or unfolded.
            property string place: "entry"
            property int indent: 0

            objectName: "new:" + line.kind
            text: newMenu.sioul.text(line.words)
            icon.name: line.iconName
            leftPadding: newMenu.lineIndent + line.indent
            onTriggered: newMenu.window.newThing(line.kind)
        }
    }

    Component {
        id: filetComponent

        MenuSeparator {
            objectName: "newFilet"
        }
    }

    // A type with ways, on a computer: its submenu, opened under the pointer, by → or Enter.
    Component {
        id: subComponent

        SioulMenu {
            id: sub

            property string kind: ""

            // ← closes it, and its entry has the focus again (Qt's Menu leaves it to the platform).
            onKeyPressed: event => {
                if (event.key === Qt.Key_Left) {
                    sub.close()
                    newMenu.focusCurrent()
                    event.accepted = true
                } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                    const item = newMenu.lineAt(sub, sub.currentIndex)
                    if (item && item.enabled)
                        item.triggered()
                    sub.close()
                    newMenu.close()
                    event.accepted = true
                }
            }
            onOpened: sub.contentItem.forceActiveFocus(Qt.TabFocusReason)
        }
    }

    // A type with ways, on a phone: a line that unfolds them in place, its mark ▸ or ▾.
    Component {
        id: foldComponent

        MenuItem {
            id: entry

            property string kind: ""
            property string words: ""
            property string iconName: ""

            objectName: "newFold:" + entry.kind
            text: newMenu.sioul.text(entry.words) + (newMenu.unfolded === entry.kind ? "  ▾" : "  ▸")
            icon.name: entry.iconName
            leftPadding: newMenu.lineIndent
            Accessible.name: newMenu.sioul.text(entry.words)
            // The menu stays open: the press unfolds or folds, nothing is made.
            onTriggered: Qt.callLater(() => {
                newMenu.fold(entry.kind)
                newMenu.open()
            })
        }
    }
}
