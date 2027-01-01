// SPDX-License-Identifier: LGPL-3.0-only OR GPL-2.0-only OR GPL-3.0-only
// Copyright (C) 2017 The Qt Company Ltd.: Qt's Basic ToolTip.qml, which this file changes, under the licences Qt gives it.
// Copyright © 2026 Aurélien Pierre

// Every ToolTip of Sioul's windows, the attached one (`ToolTip.visible: …`) too: cpp/style.cpp
// gives this file wherever Qt would load the Basic style's own ToolTip.qml (docs/qt-quick.md,
// "Sioul's overrides of the Basic style"). Basic's tip as Qt 6.9 to 6.11 write it, but on a touch
// screen (`Theme.touch`). A finger has no pointer to take away: a tap leaves the button under it
// « hovered », a menu that closes gives its button the focus back, and the tip that a pointer or
// the focus asked for then stayed, over a button that the next tap did not reach. There, a tip
// shows only where its page gives it a near end (`timeout`): what a long press says, for three
// seconds.

import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T

T.ToolTip {
    id: control

    // The window's theme (SioulWindow.qml); a window of Qt's own has none.
    readonly property var shownIn: control.parent ? control.parent.Window.window : null
    readonly property var sioulTheme: control.shownIn ? control.shownIn.theme : undefined
    readonly property bool touchScreen: control.sioulTheme !== undefined && control.sioulTheme !== null && control.sioulTheme.touch === true
    // Asked for by a pointer or the focus alone, on a touch screen: never seen, closed at once. Qt
    // ends such a tip after ten seconds or more, or never, by its version.
    readonly property bool unwanted: control.touchScreen && (control.timeout <= 0 || control.timeout > 5000)

    function closeUnwanted(): void {
        if (control.unwanted)
            control.close()
    }

    onAboutToShow: {
        if (control.unwanted)
            Qt.callLater(control.closeUnwanted)
    }
    onUnwantedChanged: {
        if (control.unwanted && control.visible)
            Qt.callLater(control.closeUnwanted)
    }

    opacity: control.unwanted ? 0 : 1

    x: parent ? (parent.width - implicitWidth) / 2 : 0
    y: -implicitHeight - 3

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    margins: 6
    padding: 6

    closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutsideParent | T.Popup.CloseOnReleaseOutsideParent

    contentItem: Text {
        text: control.text
        font: control.font
        wrapMode: Text.Wrap
        color: control.palette.toolTipText
    }

    background: Rectangle {
        border.color: control.palette.dark
        color: control.palette.toolTipBase
    }
}
