// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The « ? » of a place (docs/manual.md): at the right end of its heading, it
// opens the manual's sheet at the guide's section about it (`place`, an
// address: "hours#the-hours"), and at what the window once printed under each
// control there (`notes`: [{title, text}], sentences of the catalogs). Not
// there at all when it has neither. F1 presses the one nearest the focus
// (SioulWindow.qml).
//
//     ManualButton {
//         sioul: page.sioul
//         theme: page.theme
//         about: heading.text
//         place: "tasks#in-short"
//     }

import QtQuick
import QtQuick.Controls.Basic

ToolButton {
    id: ask

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The guide's section, by its address; "" for none.
    property string place: ""
    // What it explains, by its heading: the sheet's title over the notes, and what a screen reader hears.
    property string about: ""
    // What is said of this place alone: [{title, text}], plain words.
    property var notes: []
    readonly property bool explains: ask.place !== "" || ask.shownNotes.length > 0
    // The notes that say something.
    readonly property var shownNotes: (ask.notes || []).filter(note => note && note.text)

    // Its window, whichever it is.
    function host() {
        return ask.Window.window
    }
    // The sheet opened, in the window it is in.
    function open() {
        const shownIn = ask.host()
        if (shownIn !== null && typeof shownIn.openManual === "function")
            shownIn.openManual(ask)
    }

    objectName: "manualButton"
    visible: ask.explains
    text: "?"
    font.weight: Font.DemiBold
    // A finger's room on a touch screen, as a card's ✕.
    implicitWidth: ask.theme.touch ? 44 : 32
    implicitHeight: ask.theme.touch ? 44 : 32
    leftPadding: 0
    rightPadding: 0
    Accessible.name: ask.about !== "" ? ask.sioul.text("manual-title") + ": " + ask.about : ask.sioul.text("manual-title")
    // Beside a sentence, with no heading to name: a screen reader hears what it says.
    Accessible.description: ask.about === "" && ask.shownNotes.length > 0 ? ask.shownNotes[0].text : ""
    ToolTip.visible: ask.hovered
    ToolTip.text: ask.sioul.text("manual-title")
    ToolTip.delay: 400
    onClicked: ask.open()
}
