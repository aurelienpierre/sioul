// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Every menu of Sioul: as wide as its widest line, so that no label is cut;
// never narrower than a menu usually is, never wider than the window. Kept
// inside the window, never taller than it: a longer list scrolls (the wheel,
// a drag, the keys), its bar showing there is more.

import QtQuick
import QtQuick.Controls.Basic

Menu {
    id: menu

    // A menu drawn as a window of its own can run past the screen, where it
    // cannot scroll: drawn in the window, it is fitted to it.
    popupType: Popup.Item
    // Inside the window's safe area (its system bars, a notch, whichever side
    // they are on), 8 points within it (review of 4c77d0c, L9).
    readonly property var safeArea: {
        const overlay = menu.parent ? menu.parent.Overlay.overlay : null
        return overlay ? overlay.SafeArea.margins : null
    }
    topMargin: 8 + (menu.safeArea ? menu.safeArea.top : 0)
    bottomMargin: 8 + (menu.safeArea ? menu.safeArea.bottom : 0)
    leftMargin: 8 + (menu.safeArea ? menu.safeArea.left : 0)
    rightMargin: 8 + (menu.safeArea ? menu.safeArea.right : 0)
    width: {
        let widest = 0
        for (let i = 0; i < menu.count; ++i) {
            const item = menu.itemAt(i)
            if (item)
                widest = Math.max(widest, item.implicitWidth)
        }
        const window = menu.parent ? menu.parent.Window.window : null
        const room = window ? window.width - 24 : Number.MAX_VALUE
        // Room for the scroll bar when the list is longer than the window.
        return Math.min(Math.max(200, widest + menu.leftPadding + menu.rightPadding + (list.interactive ? 12 : 0)), room)
    }

    // Sioul's window, with its own properties (not only a window's).
    function sioulWindow(): var {
        return menu.parent ? menu.parent.Window.window : null
    }

    // Opened by a long press (main.qml's menuAt): where the finger is.
    onAboutToShow: {
        const window = menu.sioulWindow()
        if (window && window.menuAt) {
            const at = menu.parent.mapFromItem(null, window.menuAt.x, window.menuAt.y)
            menu.x = at.x
            menu.y = at.y
            window.menuAt = null
        }
    }

    // A key pressed while the menu's list has the focus, before the menu sees it (NewMenu.qml's
    // → and Enter): the handler sets `accepted` to keep it. A menu never draws a list of its own:
    // two lists on the one `contentModel` take its lines from each other, and the lines hide,
    // move under the pointer and take no click (16a, 22 December 2026).
    signal keyPressed(var event)

    contentItem: ListView {
        id: list

        implicitHeight: list.contentHeight
        model: menu.contentModel
        interactive: list.contentHeight + menu.topPadding + menu.bottomPadding > menu.height + 1
        clip: true
        currentIndex: menu.currentIndex
        boundsBehavior: Flickable.StopAtBounds
        Keys.onPressed: event => menu.keyPressed(event)

        ScrollBar.vertical: ScrollBar {
            policy: list.interactive ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
        }
    }
}
