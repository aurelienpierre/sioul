// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The window's commands, declared once: each has its name in the code, its
// words, its icon, its keys, what it does and whether it can be done now. The
// window's keys are made from this list, and the palette (CommandPalette.qml) offers
// it, with each key beside its words. A key that belongs to a list, a card or
// a field is theirs, not here (docs/qt-quick.md, "The keyboard's focus").
//
// Nothing here acts while a popup is open: Qt holds a window's shortcuts back
// then.

pragma ComponentBehavior: Bound

import QtQuick
import QtQml

Item {
    id: commands

    // The window: what it does itself (`showNewMenu`, `togglePlaces`, `toggleNow`, `toggleFullScreen`, `quitSioul`, `openPalette`).
    required property var host
    required property var sioul
    // Where the keys go (WindowKeys.qml).
    required property var go
    property bool android: Qt.platform.os === "android"

    // `offered: false`: the palette has it in another way (the places, the tabs) or is it.
    readonly property var all: {
        const list = [
            { id: "palette", keys: ["Ctrl+K"], offered: false, run: () => commands.host.openPalette("") },
            { id: "new", words: "ui-new", icon: "list-add", keys: ["Ctrl+N"], run: () => commands.host.showNewMenu() },
            { id: "undo", words: "ui-undo", icon: "edit-undo", keys: ["Ctrl+Z"], can: () => commands.sioul.undoLine !== "", run: () => commands.sioul.undo() },
            { id: "refresh", words: "ui-refresh-short", icon: "view-refresh", keys: ["F5"], run: () => commands.sioul.syncNow() },
            { id: "search", keys: ["Ctrl+F"], offered: false, run: () => commands.search() },
            // The chain of ties of the thing open (Ctrl+L forwards a message in the Reader).
            { id: "ties", words: "command-ties", icon: "insert-link", keys: ["Ctrl+G"], can: () => commands.host.thingShown !== null && (commands.host.thingShown.uri || "") !== "", run: () => commands.host.openChain(commands.host.thingShown.uri) },
            { id: "place.above", keys: ["Ctrl+PgUp"], offered: false, run: () => commands.go.step(-1) },
            { id: "place.below", keys: ["Ctrl+PgDown"], offered: false, run: () => commands.go.step(1) },
            { id: "tab.next", keys: ["Ctrl+Tab"], offered: false, run: () => commands.go.tab(1) },
            { id: "tab.before", keys: ["Ctrl+Shift+Tab"], offered: false, run: () => commands.go.tab(-1) },
            { id: "region.next", words: "command-region-next", icon: "go-next", keys: ["F6"], run: () => commands.go.region(1) },
            { id: "region.before", words: "command-region-before", icon: "go-previous", keys: ["Shift+F6"], run: () => commands.go.region(-1) },
            { id: "now", words: "command-now", icon: "chronometer", keys: ["F8"], run: () => commands.host.toggleNow() },
            // The keyboard's Pause key, where the keyboard has one: « C'est trop », layout-free.
            { id: "too-much", words: "pause-button", icon: "sioul-too-much", keys: ["Pause"], run: () => commands.sioul.pauseNow() },
            { id: "names", words: "command-names", icon: "sidebar-expand-left", keys: ["F9"], run: () => commands.host.togglePlaces(true) }
        ]
        for (let n = 0; n < 10; ++n)
            list.push({ id: "place." + n, keys: ["Ctrl+" + n], offered: false, run: () => commands.go.digit(n) })
        // A desktop's window: full screen, or back; and quitting for good, closing the window
        // hiding it in the tray while one holds Sioul.
        if (!commands.android) {
            list.push({ id: "full-screen", words: "command-full-screen", icon: "window-maximize", keys: ["F11"], run: () => commands.host.toggleFullScreen() })
            list.push({ id: "quit", words: "command-quit", icon: "window-close", keys: ["Ctrl+Q"], run: () => commands.host.quitSioul() })
        }
        return list
    }

    function find(id: string): var {
        return commands.all.find(command => command.id === id) || null
    }
    function can(id: string): bool {
        const command = commands.find(id)
        return command !== null && (command.can === undefined || command.can())
    }
    function run(id: string) {
        if (commands.can(id))
            commands.find(id).run()
    }
    // The first key of a command, as it is written on a keyboard; "" for none.
    function keyOf(id: string): string {
        const command = commands.find(id)
        return command !== null && command.keys.length > 0 ? commands.said(command.keys[0]) : ""
    }
    // A key's name in the person's words ("Ctrl+Maj+Tab").
    function said(sequence: string): string {
        const words = { "Shift": "key-shift", "Alt": "key-alt", "PgUp": "key-page-up", "PgDown": "key-page-down" }
        return sequence.split("+").map(part => words[part] !== undefined ? commands.sioul.text(words[part]) : part).join("+")
    }

    // Ctrl+F: the page's search; on a page without one, the palette, which searches everything.
    function search() {
        if (!commands.go.search())
            commands.host.openPalette("")
    }

    Instantiator {
        model: commands.all

        delegate: Shortcut {
            required property var modelData

            sequences: modelData.keys
            enabled: commands.can(modelData.id)
            onActivated: commands.run(modelData.id)
        }
    }
}
