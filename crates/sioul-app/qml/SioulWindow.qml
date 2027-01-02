// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A window of Sioul: the theme's colours given to Qt's controls, the same in
// every window (the main one, writing, focus, portals). What you type in has
// a fill of its own, the theme's `field` (Qt's `base`: text fields, boxes to
// tick, spin boxes); its border and a flat button's outline, the theme's
// `edge`, are drawn by Sioul's overrides of the Basic style, which read the
// window's `theme` (qml/style/, cpp/style.cpp).

import QtQuick
import QtQuick.Controls.Basic

ApplicationWindow {
    id: root

    // The window's colours, sizes and fonts (Theme.qml). Its colours are given to Qt's
    // controls in the window.
    required property var theme

    color: root.theme.background
    font.pixelSize: 15
    // The font Settings ▸ Display ▸ « Police » names, else the system's: every control of the
    // window, its popups and its dialogs take it from here (Theme.qml `windowFamily`).
    font.family: root.theme.windowFamily ? root.theme.windowFamily : Application.font.family

    palette.window: root.theme.background
    palette.windowText: root.theme.text
    palette.base: root.theme.field
    palette.alternateBase: root.theme.background
    palette.text: root.theme.text
    palette.button: root.theme.button
    palette.buttonText: root.theme.text
    // Checked and highlighted buttons: light text on the accent.
    palette.brightText: root.theme.accentText
    palette.dark: root.theme.accent
    palette.mid: root.theme.pressed
    // A hovered menu entry draws windowText on it, a hovered list entry highlightedText.
    palette.light: root.theme.hover
    palette.midlight: root.theme.line
    palette.shadow: root.theme.line
    palette.highlight: root.theme.selection
    palette.highlightedText: root.theme.text
    palette.placeholderText: root.theme.muted
    palette.toolTipBase: root.theme.surface
    palette.toolTipText: root.theme.text
    palette.link: root.theme.accent
    palette.linkVisited: root.theme.accent

    // The manual (docs/manual.md): a « ? » opens its sheet over this window, made at the first ask.
    readonly property alias manualSheet: manualLoader.item

    function manualMade(): var {
        manualLoader.active = true
        return manualLoader.item
    }

    // Asked by a « ? » (ManualButton.qml): the same one again closes it.
    function openManual(button) {
        const sheet = root.manualMade()
        if (sheet.opened && sheet.asker === button) {
            sheet.close()
            return
        }
        // Over a dialog that holds the window, the sheet holds it too (ManualSheet.qml).
        sheet.overDialog = root.modalHolds(button)
        sheet.openFor(button)
    }

    // The guide at one of its sections, or at its contents (address ""), no « ? » pressed.
    function openManualAt(sioul, address) {
        const sheet = root.manualMade()
        sheet.overDialog = false
        sheet.openAt(sioul, address)
    }

    // Whether an item is in a popup rather than in the window's own content.
    function modalHolds(item): bool {
        for (let at = item; at !== null; at = at.parent)
            if (at === root.contentItem)
                return false
        return true
    }

    // F1: the « ? » nearest what holds the focus, by what holds it, else what the window says.
    function manualHere(): bool {
        const first = (item, left) => {
            if (item === null || !item.visible || left <= 0)
                return null
            if (item.objectName === "manualButton")
                return item
            for (let i = 0; i < item.children.length; i++) {
                const found = first(item.children[i], left - 1)
                if (found !== null)
                    return found
            }
            return null
        }
        let below = null
        for (let at = root.activeFocusItem; at !== null; at = at.parent) {
            const found = at !== below ? first(at, 24) : null
            if (found !== null) {
                found.open()
                return true
            }
            below = at
        }
        const shown = first(root.contentItem, 40)
        if (shown !== null)
            shown.open()
        return shown !== null
    }

    // Asked with F1 where no « ? » shows: the main window opens the guide's contents.
    signal manualWanted

    Shortcut {
        sequences: [StandardKey.HelpContents]
        onActivated: {
            if (!root.manualHere())
                root.manualWanted()
        }
    }

    Loader {
        id: manualLoader

        active: false
        sourceComponent: Component {
            ManualSheet {
                theme: root.theme
            }
        }
    }

    // The keyboard's focus, kept in sight and never lost (docs/qt-quick.md, "The keyboard's
    // focus"; accessibility pass 1, December 2026). The item that takes it is scrolled into
    // view in whatever scrolls around it (a page, a card, a list). When the item that holds it
    // is hidden or goes (a card or a pane closed by Escape, a page left), the focus goes back
    // to the last item that held it and still shows, rather than staying on nothing a screen
    // reader can say.
    property var focusTrail: []

    // What covers the window's bottom (a phone's keyboard, its safe area): once it came up, the
    // pages are shorter, and the field being typed in is scrolled into view again. Put away,
    // nothing moves: the page may have been scrolled away from that field, to read.
    readonly property real coveredBelow: root.Overlay.overlay ? root.Overlay.overlay.SafeArea.margins.bottom : 0
    property real coveredBefore: 0
    onCoveredBelowChanged: {
        if (root.coveredBelow > root.coveredBefore)
            revealAgain.restart()
        root.coveredBefore = root.coveredBelow
    }
    // More than a phone's own buttons ever cover: its keyboard is up.
    readonly property bool keyboardUp: root.coveredBelow > 100
    // The phone turned with its keyboard up: less room, though the keyboard is lower.
    property real heightBefore: 0
    onHeightChanged: {
        if (root.height < root.heightBefore && root.keyboardUp)
            revealAgain.restart()
        root.heightBefore = root.height
    }
    Timer {
        id: revealAgain

        // The pages laid out first.
        interval: 50
        onTriggered: root.revealFocus()
    }

    onActiveFocusItemChanged: {
        const item = root.activeFocusItem
        if (item !== null && item !== root.contentItem && root.focusShows(item)) {
            root.focusTrail = root.focusTrail.filter(i => i !== item).concat([item]).slice(-16)
            Qt.callLater(root.revealFocus)
        } else {
            Qt.callLater(root.mendFocus)
        }
    }

    Connections {
        target: root.activeFocusItem
        ignoreUnknownSignals: true

        function onVisibleChanged() {
            Qt.callLater(root.mendFocus)
        }
    }

    // Whether an item can be seen where it is: shown (with every parent), of some size, in this window.
    function focusShows(item) {
        try {
            return item !== null && item.visible && item.width > 0 && item.height > 0 && item.Window.window === root
        } catch (gone) {
            return false
        }
    }

    // The focus on nothing that shows: back to the last item that held it and still shows.
    function mendFocus() {
        const now = root.activeFocusItem
        if (!root.active || (now !== null && now !== root.contentItem && root.focusShows(now)))
            return
        const trail = root.focusTrail.slice()
        while (trail.length > 0) {
            const item = trail.pop()
            if (item !== now && root.focusShows(item)) {
                root.focusTrail = trail.concat([item])
                item.forceActiveFocus(Qt.ShortcutFocusReason)
                return
            }
        }
        root.focusTrail = []
    }

    // The main button (`highlighted`) of the form `item` is typed in: the one that shows, below it, in
    // the nearest item around it that holds one, inside `top`; null for none. A dialog's buttons are
    // in its foot, outside what scrolls (SafeDialog.qml).
    function mainButtonOf(item, top) {
        let left = 2000
        const first = at => {
            for (let i = 0; i < at.children.length && left > 0; i++) {
                const child = at.children[i]
                left--
                if (!child.visible)
                    continue
                if (child instanceof Button && child.highlighted && child.height > 0 && child.mapToItem(item, 0, 0).y >= item.height)
                    return child
                const found = first(child)
                if (found !== null)
                    return found
            }
            return null
        }
        for (let at = item.parent; at !== null && left > 0; at = at.parent) {
            const found = first(at)
            if (found !== null || at === top)
                return found
        }
        return null
    }

    // The item with the focus scrolled into view in each Flickable around it (a ScrollView's,
    // a ListView), a few points of room around it; nothing moves when it shows already. Of a
    // text taller than the room, the line being typed, with a phone's keyboard up alone: else
    // a long text being read would go back to its caret each time the window is come back to.
    function revealFocus() {
        const item = root.activeFocusItem
        if (item === null || !root.focusShows(item))
            return
        const room = 8
        for (let flick = item.parent; flick !== null; flick = flick.parent) {
            if (typeof flick.contentY !== "number" || typeof flick.flick !== "function" || flick.contentItem === undefined || flick.contentItem === null)
                continue
            const tall = item.height > flick.height
            if (flick.contentHeight <= flick.height || (tall && (!root.keyboardUp || item.cursorRectangle === undefined || item.readOnly === true)))
                continue
            const part = tall ? item.cursorRectangle : Qt.rect(0, 0, item.width, item.height)
            const at = item.mapToItem(flick.contentItem, 0, part.y)
            const top = flick.contentY
            const bottom = top + flick.height
            let to = top
            if (at.y < top)
                to = at.y - room
            else if (at.y + part.height > bottom)
                to = at.y + part.height - flick.height + room
            // With a phone's keyboard up, its form's main button too, where both have room.
            const button = root.keyboardUp && !tall ? root.mainButtonOf(item, flick.contentItem) : null
            if (button !== null) {
                const foot = button.mapToItem(flick.contentItem, 0, button.height).y + room
                if (foot > to + flick.height && foot - flick.height <= at.y)
                    to = foot - flick.height
            }
            if (to !== top) {
                const first = flick.originY
                const last = flick.originY + flick.contentHeight - flick.height
                flick.contentY = Math.max(first, Math.min(last, to))
            }
        }
    }
}
