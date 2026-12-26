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
    font.family: root.theme.windowFamily ? root.theme.windowFamily : Qt.application.font.family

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

    // The keyboard's focus, kept in sight and never lost (docs/qt-quick.md, "The keyboard's
    // focus"; accessibility pass 1, December 2026). The item that takes it is scrolled into
    // view in whatever scrolls around it (a page, a card, a list). When the item that holds it
    // is hidden or goes (a card or a pane closed by Escape, a page left), the focus goes back
    // to the last item that held it and still shows, rather than staying on nothing a screen
    // reader can say.
    property var focusTrail: []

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

    // The item with the focus scrolled into view in each Flickable around it (a ScrollView's,
    // a ListView), a few points of room around it; nothing moves when it shows already.
    function revealFocus() {
        const item = root.activeFocusItem
        if (item === null || !root.focusShows(item))
            return
        const room = 8
        for (let flick = item.parent; flick !== null; flick = flick.parent) {
            if (typeof flick.contentY !== "number" || typeof flick.flick !== "function" || flick.contentItem === undefined || flick.contentItem === null)
                continue
            if (flick.contentHeight <= flick.height || item.height > flick.height)
                continue
            const at = item.mapToItem(flick.contentItem, 0, 0)
            const top = flick.contentY
            const bottom = top + flick.height
            let to = top
            if (at.y < top)
                to = at.y - room
            else if (at.y + item.height > bottom)
                to = at.y + item.height - flick.height + room
            if (to !== top) {
                const first = flick.originY
                const last = flick.originY + flick.contentHeight - flick.height
                flick.contentY = Math.max(first, Math.min(last, to))
            }
        }
    }
}
