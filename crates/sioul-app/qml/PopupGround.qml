// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The one ground of what opens over a page (a Popup, a SafePopup): the cards' surface, a
// line around it, the window's corners. Set as `background`; a sheet along a whole side of
// the window, or over all of it, keeps a ground of its own (tests/shared_parts.rs lists them).
//
//     background: PopupGround {
//         theme: filter.theme
//     }

import QtQuick

Rectangle {
    id: ground

    required property var theme

    color: ground.theme.surface
    radius: ground.theme.radius
    border.color: ground.theme.line
}
