// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A popup drawn over the whole window (Overlay.overlay), kept inside its
// safe area: never under Android's navigation buttons or its status bar,
// nor a notch, whichever side they are on (a phone held sideways has its
// buttons beside), the usual small gap within it (review of 4c77d0c, L9).
// The overlay covers the system bars too; Qt pushes a popup inside its
// margins and shrinks it when it is taller or wider (QQuickPopupPositioner),
// so a long form keeps its buttons in view and scrolls. Every dialog over
// the window is one of these, or a SafeDialog: a check in Rust holds it
// (tests/safe_area.rs).

import QtQuick
import QtQuick.Controls.Basic

Popup {
    id: safe

    // The window's safe area, as the overlay knows it (Qt 6.9 and later).
    readonly property var safeArea: safe.parent ? safe.parent.SafeArea.margins : null
    // Kept between the dialog and the window's edges, inside that area.
    property real safeGap: 8
    // The window less its safe area: what a dialog's own width and height
    // are kept within (Qt pushes a popup inside its margins, but shrinks only
    // a size it did not set).
    readonly property real roomWidth: safe.parent ? safe.parent.width - (safe.safeArea ? safe.safeArea.left + safe.safeArea.right : 0) : 800
    readonly property real roomHeight: safe.parent ? safe.parent.height - (safe.safeArea ? safe.safeArea.top + safe.safeArea.bottom : 0) : 800

    // It takes the keyboard's focus when it opens, so that Escape, and a phone's
    // Back (Qt's popups close on Android's Back key only while they hold the
    // focus), close it rather than reaching the page under it: without it,
    // Back with a page's ⚙ open sent Sioul to the home screen (24 November
    // 2026). A popup beside a field being typed into (a date's, a time's on a
    // computer) says `focus: false`, and the window's Back takes it (main.qml).
    focus: true
    // What held the focus in it lets it go as it closes: kept, a field would raise a phone's
    // keyboard the next time it opens (docs/qt-quick.md, "The focus and a phone's keyboard").
    // Back to its content where that declares `focus` for its keys, as at the first opening.
    property bool contentHolds: false
    Component.onCompleted: safe.contentHolds = safe.contentItem !== null && safe.contentItem.focus
    onClosed: {
        if (safe.contentHolds) {
            safe.contentItem.focus = true
        } else if (safe.background) {
            safe.background.focus = true
            safe.background.focus = false
        }
    }

    topMargin: (safe.safeArea ? safe.safeArea.top : 0) + safe.safeGap
    bottomMargin: (safe.safeArea ? safe.safeArea.bottom : 0) + safe.safeGap
    leftMargin: (safe.safeArea ? safe.safeArea.left : 0) + safe.safeGap
    rightMargin: (safe.safeArea ? safe.safeArea.right : 0) + safe.safeGap
}
