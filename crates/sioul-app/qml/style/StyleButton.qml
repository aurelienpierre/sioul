// SPDX-License-Identifier: LGPL-3.0-only OR GPL-2.0-only OR GPL-3.0-only
// Copyright (C) 2017 The Qt Company Ltd.: Qt's Basic Button.qml, which this file changes, under the licences Qt gives it.
// Copyright © 2026 Aurélien Pierre

// Every Button of Sioul's windows: cpp/style.cpp gives this file wherever Qt
// would load the Basic style's own Button.qml (docs/qt-quick.md, "Sioul's
// overrides of the Basic style" and "The look of each kind of thing").
// Basic's button as Qt 6.9 and 6.10 write it, which Qt 6.11 loads too (no
// type, property or signal newer than 6.9: the icon tinted by `icon.color`,
// not 6.11's `IconLabel.defaultIconColor`; the system's high contrast read
// only where Qt has it), but for how it looks. Four looks, whatever the page
// sets `flat` to:
// - the main action (`highlighted`, not `checked`): filled with the accent;
// - selected (`checked`, whatever `highlighted` says): the accent's frame, a
//   light tint of it, bold words, and a ✓ before them when the page says it is
//   one choice among several (`autoExclusive`, or a ButtonGroup); its width is
//   the selected one's at all times, so that nothing moves as the choice changes;
// - any other button with words, or a lone arrow to go back and forth (◂ ▸):
//   outlined in the theme's `edge` on the page's own surface, never filled (a
//   fill is what a field has);
// - an icon alone, a cross or a sign alone: bare, a light ground under the
//   pointer, a ring with the keyboard's focus (BareButton.qml for rows, fold
//   lines and menus).
// Disabled, it shows it: muted words, a fainter outline, no fill. A colour
// icon (Theme.qml's `ownColours`) keeps its own colours; a symbolic one is
// tinted as the words, and in the words' colour whatever the page asks on the
// selected tint and the accent's fill. Slimmer than Basic's since 30 December
// 2026 ("action buttons … are all bulky (too much inner padding)"): 32 points
// drawn, as a field, its icon 16 beside words, as wide as its words and 8 points
// each side; on a touch screen 44 to the finger, the drawing still 32, the rest
// room around it (`topInset`, `bottomInset`), as a field's.

import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T

T.Button {
    id: control

    // The window's theme (SioulWindow.qml); a window of Qt's own has none: its palette then.
    readonly property var shownIn: control.Window.window
    readonly property var sioulTheme: control.shownIn ? control.shownIn.theme : undefined
    // Words on it, outlined: a letter or a digit (× and ÷ are signs, not letters), or a
    // lone arrow to go back and forth (◂ ▸ ‹ › « »), which is a button too, not a bullet.
    // A cross, a sign or any other symbol alone is an icon, bare.
    readonly property bool hasWords: control.display !== T.AbstractButton.IconOnly
        && (/[0-9A-Za-zÀ-ÖØ-öø-ɏͰ-ϿЀ-ӿ]/.test(control.text) || /^\s*[◂▸◀▶‹›«»]\s*$/.test(control.text))
    // The main action; a page that also checks it means a state: it is drawn selected.
    readonly property bool mainAction: control.highlighted && !control.checked && control.enabled
    readonly property bool selected: control.checked
    // One choice among several, said by the page (`autoExclusive`, or a ButtonGroup): a ✓
    // before its words when selected. A toggle on its own (Filters, Select) has none.
    readonly property bool choice: control.autoExclusive || (control.checkable && control.T.ButtonGroup.group !== null)
    // Its icon in its own colours: a colour icon would become a solid shape under a tint.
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
    // Its words selected: bold, in the family and size the page gave.
    readonly property font boldFont: Qt.font(control.font.pixelSize > 0
        ? { family: control.font.family, pixelSize: control.font.pixelSize, italic: control.font.italic, capitalization: control.font.capitalization, weight: Font.DemiBold }
        : { family: control.font.family, pointSize: control.font.pointSize, italic: control.font.italic, capitalization: control.font.capitalization, weight: Font.DemiBold })
    // The words' colour, the icon's when it is tinted.
    readonly property color ink: !control.enabled ? (control.sioulTheme ? control.sioulTheme.muted : control.palette.placeholderText)
        : control.mainAction ? control.palette.brightText
        : control.visualFocus && !control.down && !control.selected ? control.palette.highlight : control.palette.windowText

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    // The one height of what stands on a row (Theme.qml's `rowHeight`); words that wrap are as high as
    // they are, and a page's own wider padding (PauseCover.qml) adds its air.
    implicitHeight: (control.sioulTheme && control.sioulTheme.rowHeight ? control.sioulTheme.rowHeight(line.height, control.implicitContentHeight) : Math.max(32, Math.ceil(control.implicitContentHeight) + 8)) + Math.max(0, 2 * control.verticalPadding - 8) + topInset + bottomInset

    // `Theme.touch`, as StyleTextField.qml reads it.
    readonly property bool touchScreen: control.sioulTheme !== undefined && control.sioulTheme.touch === true
    topInset: control.touchScreen ? 6 : 0
    bottomInset: control.touchScreen ? 6 : 0
    padding: 4
    // Inside the drawing, as a field's: the room around it is the finger's.
    topPadding: control.topInset + control.verticalPadding
    bottomPadding: control.bottomInset + control.verticalPadding
    horizontalPadding: padding + 4
    spacing: 6

    FontMetrics {
        id: line

        font: control.font
    }

    icon.width: control.hasWords ? 16 : 24
    icon.height: control.hasWords ? 16 : 24
    icon.color: control.ink

    contentItem: Item {
        // As wide as it is selected, bold and with its ✓, at all times (a checkable button):
        // a choice made does not move the row it sits in.
        implicitWidth: Math.max(label.implicitWidth, control.checkable || control.checked ? Math.ceil(widest.advanceWidth) + (control.icon.name !== "" || control.icon.source.toString() !== "" ? control.icon.width + control.spacing : 0) : 0)
        implicitHeight: label.implicitHeight

        TextMetrics {
            id: widest

            font: control.boldFont
            // Measured only for a button that can be selected.
            text: control.checkable || control.checked ? (control.choice ? "✓  " : "") + control.text : ""
        }

        IconLabel {
            id: label

            anchors.fill: parent
            spacing: control.spacing
            mirrored: control.caret !== null && control.caret.after ? !control.mirrored : control.mirrored
            display: control.caret !== null && control.caret.rest === "" ? T.AbstractButton.IconOnly : control.display

            icon.name: control.caret !== null ? control.caret.name : control.icon.name
            icon.source: control.icon.source
            icon.width: control.caret !== null ? control.caretSide : control.icon.width
            icon.height: control.caret !== null ? control.caretSide : control.icon.height
            icon.cache: control.icon.cache
            // A colour icon in its own colours, whatever the page asks; a symbolic one as asked,
            // but in the words' colour on the selected tint and the accent's fill, and when disabled.
            icon.color: control.caret !== null ? control.ink : control.ownColours ? "transparent" : control.enabled && !control.selected && !control.mainAction ? control.icon.color : control.ink
            text: control.selected && control.choice && control.hasWords ? "✓  " + (control.caret !== null ? control.caret.rest : control.text) : (control.caret !== null ? control.caret.rest : control.text)
            font: control.selected ? control.boldFont : control.font
            color: control.ink
        }
    }

    background: Rectangle {
        readonly property var theme: control.sioulTheme
        readonly property color edge: theme ? theme.edge : control.palette.mid
        readonly property color accent: theme ? theme.accent : control.palette.dark
        // The selected one's tint: a light step of the accent on the page.
        readonly property color tint: theme ? theme.chosenTint : Color.blend(control.palette.window, control.palette.dark, 0.16)
        // High contrast, as the system asks it (Qt 6.10's style hints; never with an older Qt).
        readonly property var hints: Qt.styleHints
        readonly property bool highContrast: hints.accessibility ? hints.accessibility.contrastPreference === Qt.HighContrast : false
        // Nothing drawn at rest: an icon or an arrow alone.
        readonly property bool bare: !control.mainAction && !control.selected && !control.hasWords

        // An icon alone is square; a short word ("OK") keeps a pointer's room.
        implicitWidth: control.hasWords ? 48 : control.touchScreen ? 44 : 32
        implicitHeight: 32
        // Rounded for an action, square for a filter (Theme.qml's `corners`, by the control's own `chooses`).
        radius: theme ? theme.corners(control) : 0
        visible: !bare || control.down || control.visualFocus || highContrast || (control.hovered && control.enabled)
        color: control.mainAction ? Color.blend(control.palette.dark, control.palette.mid, control.down ? 0.5 : 0.0)
            : control.down ? control.palette.mid
            : control.selected ? tint
            : control.hovered && control.enabled ? (theme ? theme.hover : control.palette.light)
            : "transparent"
        border.color: control.visualFocus ? control.palette.highlight
            : control.selected ? (control.enabled ? accent : Color.blend(accent, control.palette.window, 0.6))
            : control.mainAction ? "transparent"
            : bare ? control.palette.windowText
            : control.enabled ? edge : Color.blend(edge, control.palette.window, 0.6)
        border.width: control.visualFocus || control.selected ? 2 : control.mainAction ? 0 : !bare || highContrast ? 1 : 0
    }
}
