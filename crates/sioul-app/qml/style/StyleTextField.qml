// SPDX-License-Identifier: LGPL-3.0-only OR GPL-2.0-only OR GPL-3.0-only
// Copyright (C) 2017 The Qt Company Ltd.: Qt's Basic TextField.qml, which this file changes, under the licences Qt gives it.
// Copyright © 2026 Aurélien Pierre

// Every TextField of Sioul's windows: cpp/style.cpp gives this file wherever
// Qt would load the Basic style's own TextField.qml (docs/qt-quick.md, "Sioul's
// overrides of the Basic style"). Basic's field as Qt 6.9 to 6.11 write it,
// with nothing newer than 6.9, but for its border and its menu. The border is
// the theme's firmer `edge` at rest; with the focus, 2 points of its
// `focusEdge`, the accent's hue at 3:1 or more against the border at rest and
// the fill. The fill is the palette's `base`, which SioulWindow.qml gives the
// theme's `field`. Cut, Copy, Paste and Select all come on a right click or a
// long press (FieldMenu.qml, by the window's theme): made at the first
// request, then kept; a window without Sioul's theme has none. Every size is Basic's.

import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T

T.TextField {
    id: control

    // The window's theme (SioulWindow.qml); a window of Qt's own has none: the palette's colours then.
    readonly property var shownIn: control.Window.window
    readonly property var sioulTheme: control.shownIn ? control.shownIn.theme : undefined

    implicitWidth: implicitBackgroundWidth + leftInset + rightInset
                   || Math.max(contentWidth, placeholder.implicitWidth) + leftPadding + rightPadding
    // The one height of what stands on a row (Theme.qml's `rowHeight`).
    implicitHeight: (control.sioulTheme && control.sioulTheme.rowHeight ? control.sioulTheme.rowHeight(line.height, 0) : Math.max(32, Math.ceil(line.height) + 8)) + topInset + bottomInset

    // A field as tall as its words and a little air (16 December 2026: "the text
    // entries have quite a lot of internal padding and appear way too big"): 32 points drawn,
    // under a button's 40. On a touch screen the field stays 44 points to the finger: its
    // drawing keeps 32 and the rest is room around it (`topInset`, `bottomInset`), never padding.
    readonly property bool touchScreen: control.sioulTheme !== undefined && control.sioulTheme.touch === true
    topInset: control.touchScreen ? 6 : 0
    bottomInset: control.touchScreen ? 6 : 0
    padding: 4
    topPadding: control.topInset + 4
    bottomPadding: control.bottomInset + 4
    leftPadding: 8
    rightPadding: 8

    color: control.palette.text
    selectionColor: control.palette.highlight
    selectedTextColor: control.palette.highlightedText
    placeholderTextColor: control.palette.placeholderText
    // Named by its placeholder where the page gives it no name of its own: Qt gives the placeholder
    // as the description alone, and a screen reader said "text" and nothing else (accessibility
    // pass 1, December 2026). A page's own `Accessible.name` replaces it.
    Accessible.name: control.placeholderText
    verticalAlignment: TextInput.AlignVCenter

    FontMetrics {
        id: line

        font: control.font
    }

    // Connected only where the menu exists: a request heard and left without a menu
    // would take the click from what is under the field (Qt 6.10).
    Connections {
        target: control.sioulTheme && control.sioulTheme.fieldMenu ? control.T.ContextMenu : null

        function onRequested() {
            control.makeMenu()
        }
    }
    function makeMenu() {
        if (control.T.ContextMenu.menu === null)
            control.T.ContextMenu.menu = control.sioulTheme.fieldMenuFor(control)
    }
    // The same menu at a long press on a field nobody types in yet, here or on what covers it
    // (SuppliesTable.qml): Android asks for it only on a field that has the keyboard already.
    function showMenu(x, y) {
        if (!control.sioulTheme || !control.sioulTheme.fieldMenu)
            return
        control.makeMenu()
        control.T.ContextMenu.menu.popup(control, x, y)
    }
    TapHandler {
        id: firstHold

        // Whether the field had the keyboard as the finger came: Android then asks for the menu itself.
        property bool typedIn: false

        enabled: control.touchScreen && !control.readOnly
        acceptedDevices: PointerDevice.TouchScreen | PointerDevice.Stylus
        onPressedChanged: {
            if (firstHold.pressed)
                firstHold.typedIn = control.activeFocus
        }
        onLongPressed: {
            const menu = control.T.ContextMenu.menu
            if (firstHold.typedIn || (menu !== null && menu.visible))
                return
            const at = firstHold.point.position
            control.forceActiveFocus(Qt.MouseFocusReason)
            // A word the system selected at the same press stays selected.
            if (control.selectedText === "")
                control.cursorPosition = control.positionAt(at.x - control.leftPadding, at.y - control.topPadding)
            control.showMenu(at.x, at.y)
        }
    }

    PlaceholderText {
        id: placeholder

        x: control.leftPadding
        y: control.topPadding
        width: control.width - (control.leftPadding + control.rightPadding)
        height: control.height - (control.topPadding + control.bottomPadding)

        text: control.placeholderText
        font: control.font
        color: control.placeholderTextColor
        verticalAlignment: control.verticalAlignment
        visible: !control.length && !control.preeditText && (!control.activeFocus || control.horizontalAlignment !== Qt.AlignHCenter)
        elide: Text.ElideRight
        renderType: control.renderType
    }

    background: Rectangle {
        readonly property color edge: control.sioulTheme ? control.sioulTheme.edge : control.palette.mid
        readonly property color focusEdge: control.sioulTheme ? control.sioulTheme.focusEdge : control.palette.highlight
        // High contrast, as the system asks it (Qt 6.10's style hints; never with an older Qt).
        readonly property var hints: Qt.styleHints
        readonly property bool highContrast: hints.accessibility ? hints.accessibility.contrastPreference === Qt.HighContrast : false

        implicitWidth: 200
        implicitHeight: 32
        border.width: control.activeFocus ? 2 : 1
        color: control.palette.base
        border.color: {
            if (control.activeFocus)
                return focusEdge
            else if (!highContrast)
                return control.enabled ? edge : Color.blend(edge, control.palette.base, 0.6)
            else
                return Color.blend(control.palette.text, control.palette.base,
                                   control.enabled ? 0.0 : 0.5)
        }
    }
}
