// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Back to: … » over the page, on a computer, once a link led here (LinkTrail.qml): where it
// goes said in words, the card's own previous card first. A phone has its bar's arrow and its
// system's Back (main.qml).

import QtQuick
import QtQuick.Controls.Basic

Item {
    id: bar

    required property var sioul
    required property var theme
    // The main window (main.qml): `compact`, `cardHost`, `pageNames`, `linkBack`.
    required property var window
    required property LinkTrail trail
    // What Back leads to: a card's title, a thing's, else its page's name.
    readonly property string where: {
        const before = bar.window.cardHost.previous
        if (before)
            return before.title || ""
        return bar.trail.title !== "" || !bar.trail.any ? bar.trail.title : bar.sioul.text(bar.window.pageNames[bar.trail.page] || "ui-porch")
    }

    visible: !bar.window.compact && bar.trail.any
    implicitHeight: back.implicitHeight + 4

    BackButton {
        id: back

        objectName: "linkBack"
        x: 4
        y: 2
        width: Math.min(implicitWidth, bar.width - 8)
        sioul: bar.sioul
        theme: bar.theme
        words: bar.where !== "" ? bar.sioul.textWith("link-back-to", "title", bar.where) : bar.sioul.text("ui-back")
        onClicked: bar.window.linkBack()
    }
}
