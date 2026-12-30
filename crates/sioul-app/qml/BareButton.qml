// SPDX-License-Identifier: LGPL-3.0-only OR GPL-2.0-only OR GPL-3.0-only
// Copyright (C) 2017 The Qt Company Ltd.: Qt's Basic Button.qml, which this file changes, under the licences Qt gives it.
// Copyright © 2026 Aurélien Pierre

// A button drawn as its words or its icon alone, for what is not an action of
// the page: a row of a list or a panel (Mail's addresses among their
// folders), a line of a menu made of buttons, a button inside a field (a
// password's eye), a state that answers a press (a dose taken). A fold line
// is Fold.qml, made of one. Sioul's buttons that hold words keep an outline
// (qml/style/StyleButton.qml); these do not. Basic's flat button, as Qt 6.9
// to 6.11 write it: no ground at rest, a light one under the pointer, Basic's
// mid tone while pressed, and a ring in the highlight while the keyboard's
// focus is on it. Chosen (`checked` or `highlighted`: the topic shown, a
// line of a menu), it takes the window's one look for what is selected: the
// accent's frame, a light tint of it, bold words, and a ✓ before them among
// other lines that can be chosen. A colour icon keeps its own colours. The
// same properties and sizes as a Button.

import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T

T.Button {
    id: control

    // The window's theme (SioulWindow.qml); a window of Qt's own has none: its palette then.
    readonly property var shownIn: control.Window.window
    readonly property var sioulTheme: control.shownIn ? control.shownIn.theme : undefined
    readonly property bool selected: control.checked || control.highlighted
    // One line chosen among several, said by the page (`autoExclusive`, or a ButtonGroup): a ✓ before its words.
    readonly property bool choice: control.autoExclusive || (control.checkable && control.T.ButtonGroup.group !== null)
    readonly property bool ownColours: control.sioulTheme !== undefined && control.sioulTheme.ownColours(control.icon.name)
    // A caret written at the start or the end of the words (▾ ▸ ▴ ◂, ▼ ▶ ▲ ◀), when the
    // button has no icon of its own: drawn as Sioul's bundled arrow beside the rest of the
    // words, never from a font (Windows 7 drew a box: a report of 5 December 2026;
    // Caret.qml). `text` stays as written, for tests and screen readers. {name, rest, after}; null none.
    readonly property var caret: {
        if (control.icon.name !== "" || control.icon.source.toString() !== "")
            return null
        const icons = { "▾": "go-down", "▼": "go-down", "▸": "go-next", "▶": "go-next", "▴": "go-up", "▲": "go-up", "◂": "go-previous", "◀": "go-previous" }
        const before = /^\s*([▾▼▸▶▴▲◂◀])\s*([\s\S]*)$/.exec(control.text)
        if (before)
            return { name: icons[before[1]], rest: before[2], after: false }
        const after = /^([\s\S]*?)\s*([▾▼▸▶▴▲◂◀])\s*$/.exec(control.text)
        return after ? { name: icons[after[2]], rest: after[1], after: true } : null
    }
    readonly property int caretSide: Math.max(10, Math.round((control.font.pixelSize > 0 ? control.font.pixelSize : 14) * 0.9))
    readonly property font boldFont: Qt.font(control.font.pixelSize > 0
        ? { family: control.font.family, pixelSize: control.font.pixelSize, italic: control.font.italic, capitalization: control.font.capitalization, weight: Font.DemiBold }
        : { family: control.font.family, pointSize: control.font.pointSize, italic: control.font.italic, capitalization: control.font.capitalization, weight: Font.DemiBold })
    readonly property color ink: !control.enabled ? (control.sioulTheme ? control.sioulTheme.muted : control.palette.placeholderText)
        : control.visualFocus && !control.down && !control.selected ? control.palette.highlight : control.palette.windowText

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 6
    horizontalPadding: padding + 2
    spacing: 6
    flat: true

    // 16 beside words, as a button's (StyleButton.qml, 30 December 2026).
    icon.width: control.text !== "" && control.display !== T.AbstractButton.IconOnly ? 16 : 24
    icon.height: control.text !== "" && control.display !== T.AbstractButton.IconOnly ? 16 : 24
    icon.color: control.ink

    contentItem: IconLabel {
        spacing: control.spacing
        mirrored: control.caret !== null && control.caret.after ? !control.mirrored : control.mirrored
        display: control.caret !== null && control.caret.rest === "" ? T.AbstractButton.IconOnly : control.display

        icon.name: control.caret !== null ? control.caret.name : control.icon.name
        icon.source: control.icon.source
        icon.width: control.caret !== null ? control.caretSide : control.icon.width
        icon.height: control.caret !== null ? control.caretSide : control.icon.height
        icon.cache: control.icon.cache
        icon.color: control.caret !== null ? control.ink : control.ownColours ? "transparent" : control.enabled && !control.selected ? control.icon.color : control.ink
        text: control.selected && control.choice ? "✓  " + (control.caret !== null ? control.caret.rest : control.text) : (control.caret !== null ? control.caret.rest : control.text)
        font: control.selected ? control.boldFont : control.font
        color: control.ink
    }

    background: Rectangle {
        readonly property var theme: control.sioulTheme

        implicitWidth: 100
        implicitHeight: 40
        // Rounded for an action, square for a filter (Theme.qml's `corners`).
        radius: theme ? theme.corners(control) : 0
        visible: control.selected || control.down || control.visualFocus || (control.hovered && control.enabled)
        color: control.down ? control.palette.mid
            : control.selected ? (theme ? theme.chosenTint : Color.blend(control.palette.window, control.palette.dark, 0.16))
            : control.hovered ? (theme ? theme.hover : control.palette.light) : "transparent"
        border.color: control.visualFocus ? control.palette.highlight : theme ? theme.accent : control.palette.dark
        border.width: control.visualFocus || control.selected ? 2 : 0
    }
}
