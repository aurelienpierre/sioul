// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The window's commands, declared once: each has its name in the code, its
// words, its icon, its usual key, what it does and whether it can be done now.
// The window's keys are made from this list; the palette (CommandPalette.qml)
// offers it, with each key beside its words; Settings ▸ Keys (KeysTab.qml)
// changes the keys, but those of the places (`fixed`), which are digits. A key that belongs to a list, a card or
// a field is theirs, not here (docs/qt-quick.md, "The keyboard's focus").
//
// Nothing here acts while a popup is open: Qt holds a window's shortcuts back
// then.

pragma ComponentBehavior: Bound

import QtQml
import QtQuick

Item {
    id: commands

    // The window: what it does itself (`showNewMenu`, `togglePlaces`, `toggleNow`, `toggleFullScreen`, `quitSioul`, `openPalette`).
    required property var host
    required property var sioul
    // Where the keys go (WindowKeys.qml).
    required property var go
    property bool android: Qt.platform.os === "android"

    // `offered: false`: the palette has it in another way (the places, the tabs) or is it.
    // An id is written in the configuration when its key is changed (`keys.<id>`): never renamed.
    readonly property var all: {
        const list = [
            { id: "palette", words: "command-palette", usual: "Ctrl+K", offered: false, run: () => commands.host.openPalette("") },
            { id: "new", words: "ui-new", icon: "list-add", usual: "Ctrl+N", run: () => commands.host.showNewMenu() },
            { id: "undo", words: "ui-undo", icon: "edit-undo", usual: "Ctrl+Z", can: () => commands.sioul.undoLine !== "", run: () => commands.sioul.undo() },
            { id: "refresh", words: "ui-refresh-short", icon: "view-refresh", usual: "F5", run: () => commands.sioul.syncNow() },
            { id: "search", words: "palette-search-page", usual: "Ctrl+F", offered: false, run: () => commands.search() },
            // The chain of ties of the thing open (Ctrl+L forwards a message in the Reader).
            { id: "ties", words: "command-ties", icon: "insert-link", usual: "Ctrl+G", can: () => commands.host.thingShown !== null && (commands.host.thingShown.uri || "") !== "", run: () => commands.host.openChain(commands.host.thingShown.uri) },
            { id: "place-above", words: "command-place-above", usual: "Ctrl+PgUp", offered: false, run: () => commands.go.step(-1) },
            { id: "place-below", words: "command-place-below", usual: "Ctrl+PgDown", offered: false, run: () => commands.go.step(1) },
            { id: "tab-next", words: "command-tab-next", usual: "Ctrl+Tab", offered: false, run: () => commands.go.tab(1) },
            { id: "tab-before", words: "command-tab-before", usual: "Ctrl+Shift+Tab", offered: false, run: () => commands.go.tab(-1) },
            { id: "region-next", words: "command-region-next", icon: "go-next", usual: "F6", run: () => commands.go.region(1) },
            { id: "region-before", words: "command-region-before", icon: "go-previous", usual: "Shift+F6", run: () => commands.go.region(-1) },
            { id: "now", words: "command-now", icon: "chronometer", usual: "F8", run: () => commands.host.toggleNow() },
            // The keyboard's Pause key, where the keyboard has one: « C'est trop », layout-free.
            { id: "too-much", words: "pause-button", icon: "sioul-too-much", usual: "Pause", run: () => commands.sioul.pauseNow() },
            { id: "names", words: "command-names", icon: "sidebar-expand-left", usual: "F9", run: () => commands.host.togglePlaces(true) }
        ]
        for (let n = 0; n < 10; ++n)
            list.push({ id: "place-" + n, usual: "Ctrl+" + n, fixed: true, offered: false, run: () => commands.go.digit(n) })
        // A desktop's window: full screen, or back; and quitting for good, closing the window
        // hiding it in the tray while one holds Sioul.
        if (!commands.android) {
            list.push({ id: "full-screen", words: "command-full-screen", icon: "window-maximize", usual: "F11", run: () => commands.host.toggleFullScreen() })
            list.push({ id: "quit", words: "command-quit", icon: "window-close", usual: "Ctrl+Q", run: () => commands.host.quitSioul() })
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
    // ---- The keys: each command's usual one, or the one the person gave it (Settings ▸ Keys).

    // The commands changed (`shortcuts::changed`, said with the reading's settings): id → key, "none" for no key.
    readonly property var changed: {
        try {
            return JSON.parse(commands.sioul.reading || "{}").keys || {}
        } catch (e) {
            return {}
        }
    }
    // Every command's key, "" for none. No key does two things: one given to a command leaves the
    // command that had it, and comes back to it by itself when it is given back.
    readonly property var held: {
        const keys = {}
        const taken = {}
        const give = (id, key) => {
            keys[id] = key === "none" || taken[key] ? "" : key
            taken[key] = true
        }
        for (const command of commands.all)
            if (command.fixed === true)
                give(command.id, command.usual)
        for (const command of commands.all)
            if (command.fixed !== true && commands.changed[command.id] !== undefined)
                give(command.id, commands.changed[command.id])
        for (const command of commands.all)
            if (keys[command.id] === undefined)
                give(command.id, command.usual)
        return keys
    }
    // The key of a command, as it is written on a keyboard; "" for none.
    function keyOf(id: string): string {
        return commands.said(commands.held[id] || "")
    }
    // The command that has this key, "" for none.
    function holder(sequence: string): string {
        const command = commands.all.find(c => commands.held[c.id] === sequence)
        return command ? command.id : ""
    }
    // A key's name in the person's words ("Ctrl+Maj+Tab").
    function said(sequence: string): string {
        const words = { "Shift": "key-shift", "Alt": "key-alt", "PgUp": "key-page-up", "PgDown": "key-page-down" }
        return sequence.split("+").map(part => words[part] !== undefined ? commands.sioul.text(words[part]) : part).join("+")
    }

    // The keys a text, a page or the system has a use for already: no command takes them.
    readonly property var kept: ["Ctrl+A", "Ctrl+B", "Ctrl+I", "Ctrl+C", "Ctrl+V", "Ctrl+X", "Ctrl+Y", "Ctrl+Z", "Ctrl+Shift+Z", "Ctrl+Shift+V", "Ctrl+E", "Ctrl+L", "Ctrl+P", "Ctrl+R", "Ctrl+Shift+R", "Ctrl+S", "F1", "Shift+F10", "Alt+F4"]
    // Why `sequence` cannot be the key of `id`, as a message's name; "" when it can.
    function refusal(id: string, sequence: string): string {
        if (sequence === "")
            return "keys-refused-form"
        const command = commands.find(id)
        if (command !== null && command.usual === sequence)
            return ""
        const other = commands.find(commands.holder(sequence))
        if (commands.kept.indexOf(sequence) >= 0 || (other !== null && other.fixed === true))
            return "keys-refused-kept"
        return ""
    }
    // The key pressed, as Qt writes it, or "" when no command may have it (the core's `shortcuts::checked`).
    function pressed(event: var): string {
        const key = event.key
        const name = (key >= Qt.Key_A && key <= Qt.Key_Z) || (key >= Qt.Key_0 && key <= Qt.Key_9) ? String.fromCharCode(key)
            : key >= Qt.Key_F1 && key <= Qt.Key_F24 ? "F" + (key - Qt.Key_F1 + 1)
            : key === Qt.Key_Pause ? "Pause" : key === Qt.Key_PageUp ? "PgUp" : key === Qt.Key_PageDown ? "PgDown" : key === Qt.Key_Tab || key === Qt.Key_Backtab ? "Tab" : ""
        const ctrl = (event.modifiers & Qt.ControlModifier) !== 0
        const alt = (event.modifiers & Qt.AltModifier) !== 0
        const meta = (event.modifiers & Qt.MetaModifier) !== 0
        const alone = name === "Pause" || /^F[0-9]+$/.test(name)
        const needsCtrl = name === "PgUp" || name === "PgDown" || name === "Tab"
        if (name === "" || (needsCtrl && !ctrl) || (!alone && !ctrl && !alt && !meta))
            return ""
        return (ctrl ? "Ctrl+" : "") + (alt ? "Alt+" : "") + ((event.modifiers & Qt.ShiftModifier) !== 0 ? "Shift+" : "") + (meta ? "Meta+" : "") + name
    }

    // A key nothing took (BackFrame.qml): Ctrl with a key of the digit row, whatever it writes. True when it was one.
    function byPlace(event: var): bool {
        if ((event.modifiers & ~Qt.KeypadModifier) !== Qt.ControlModifier)
            return false
        const n = commands.go.digitAt(event.nativeScanCode, Qt.platform.os)
        if (n < 0)
            return false
        commands.go.digit(n)
        return true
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

            sequence: commands.held[modelData.id] || ""
            enabled: sequence !== "" && commands.can(modelData.id)
            autoRepeat: modelData.id !== "refresh"
            onActivated: commands.run(modelData.id)
        }
    }
}
