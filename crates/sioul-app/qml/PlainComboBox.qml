// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A ComboBox whose list shows its choices as they are written. Basic's own
// list draws each choice on a button, and a button reads "&" as the mark of
// its shortcut key: "R&D" showed "RD", "Tom & Jerry" lost its "&" (the review
// of 5 October 2026). Each "&" is doubled for the list alone ("&&" is one);
// the closed box is a text field, which shows the text as it is. Every
// ComboBox of the window is one of these; one that brings its own delegate
// doubles the "&" itself (TaskPanel's list of task lists). Drawn as a field,
// not as a button: the theme's `field` and its firmer `edge`, as every text
// field (qml/style/StyleTextField.qml), and at a field's height: 32 points
// drawn, 44 to the finger on a touch screen (30 December 2026).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

ComboBox {
    id: box

    // Where each choice is kept, choice by choice, when the choices are
    // calendars, lists or address books (28 November 2026): {here, words}
    // (Rust's `vdir::Kept`), null for a choice that is none. An icon before
    // each choice and before the one shown, on this device only or on a
    // server, its words for screen readers and in a tip (PlaceMark.qml).
    property var whereKept: []
    readonly property var shownPlace: box.currentIndex >= 0 && box.currentIndex < box.whereKept.length ? box.whereKept[box.currentIndex] : null

    // Given other choices, Qt shows the first one, whatever `currentIndex` is bound to, when the
    // binding was read before the choices: a box that stays while its row is read again
    // (KeptRows.qml) would show a choice its form does not hold. The binding is read once more;
    // without one, the first choice stays shown.
    property bool choicesNew: false
    onModelChanged: {
        box.choicesNew = true
        box.choicesNew = false
    }
    readonly property Binding bound: Binding {
        target: box
        property: "currentIndex"
        value: box.currentIndex
        when: box.choicesNew
        restoreMode: Binding.RestoreBindingOrValue
    }

    // Its list kept inside the window's safe area, never under the system's
    // bars, 6 points within it as Basic's own (review of 4c77d0c, L9).
    readonly property var safeArea: box.Overlay.overlay ? box.Overlay.overlay.SafeArea.margins : null

    readonly property var shownIn: box.Window.window
    readonly property bool touchScreen: !!box.shownIn && !!box.shownIn.theme && box.shownIn.theme.touch === true
    topInset: box.touchScreen ? 6 : 0
    bottomInset: box.touchScreen ? 6 : 0
    // What is written in it, and an editable one's own ground, inside its drawing.
    topPadding: box.topInset
    bottomPadding: box.bottomInset
    // The one height of what stands on a row (Theme.qml's `rowHeight`).
    implicitHeight: (box.shownIn && box.shownIn.theme && box.shownIn.theme.rowHeight ? box.shownIn.theme.rowHeight(line.height, 0) : Math.max(32, Math.ceil(line.height) + 8)) + topInset + bottomInset

    FontMetrics {
        id: line

        font: box.font
    }

    popup.topMargin: 6 + (box.safeArea ? box.safeArea.top : 0)
    popup.bottomMargin: 6 + (box.safeArea ? box.safeArea.bottom : 0)
    popup.leftMargin: box.safeArea ? box.safeArea.left : 0
    popup.rightMargin: box.safeArea ? box.safeArea.right : 0
    // The one shown: its place's icon before its text, its words after its name for a screen reader.
    // `whereKept` is read first: a box whose choices carry no place never binds its
    // padding to `currentIndex`, which relaid it while its model changed and left
    // its text on the first choice (TimeField's minutes, tst_takes, 30 November 2026).
    leftPadding: box.padding + (box.whereKept.length > 0 && box.shownPlace ? 22 : 0) + (box.mirrored && box.indicator && box.indicator.visible ? box.indicator.width + box.spacing : 0)
    Accessible.description: box.shownPlace ? box.shownPlace.words : ""

    PlaceMark {
        x: box.padding + 2
        anchors.verticalCenter: box.verticalCenter
        kept: box.shownPlace
    }

    // Basic's background, as a field: the palette's base (the theme's `field`,
    // SioulWindow.qml) and the window's theme's `edge`, its `focusEdge` with the
    // focus; pressed, Basic's mid tone.
    background: Rectangle {
        // The window's theme (SioulWindow.qml); a window of Qt's own has none: its palette's border then.
        readonly property var shownIn: box.Window.window
        readonly property var theme: shownIn ? shownIn.theme : undefined

        implicitWidth: 140
        implicitHeight: 32
        visible: !box.flat || box.down
        color: box.down ? box.palette.mid : box.palette.base
        // With the focus, 2 points of the theme's `focusEdge`, as a text field.
        border.color: box.activeFocus ? (theme ? theme.focusEdge : box.palette.highlight) : theme ? theme.edge : box.palette.mid
        border.width: box.activeFocus ? 2 : 1
    }

    // Basic's delegate, but for the "&" doubled.
    delegate: ItemDelegate {
        id: choice

        required property var model
        required property int index

        width: ListView.view.width
        // Theme's `plain` too, written out (a word joiner after each "<"): a
        // button guesses HTML from a "<", and the choices may be words from outside.
        text: String(choice.model[box.textRole] ?? "").replace(/&/g, "&&").replace(/</g, "<\u2060")
        palette.text: box.palette.text
        palette.highlightedText: box.palette.highlightedText
        font.weight: box.currentIndex === choice.index ? Font.DemiBold : Font.Normal
        highlighted: box.highlightedIndex === choice.index
        hoverEnabled: box.hoverEnabled
        // Where it is kept (`whereKept`), before it: this device only, or a server.
        // (Not named after a role: a choice's own `kept`, an address book's words, would stand in for it.)
        readonly property var placeOf: choice.index < box.whereKept.length ? box.whereKept[choice.index] : null
        icon.name: choice.placeOf ? (choice.placeOf.here ? "drive-harddisk" : "folder-cloud") : ""
        icon.color: box.palette.text
        Accessible.description: choice.placeOf ? (choice.placeOf.words || "") : ""
    }
}
