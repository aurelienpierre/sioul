// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The title of every card (event card, part 2, place 4): one size on every
// card, whole at the top and two lines at most once the body scrolls
// (`scrolled`), struck when the thing is cancelled; its words selected and
// copied as every value of a card (CopyText.qml). A card that writes its
// title in place (`writable`) is told by a tap (`writeAsked`). A short line
// after its last word, in grey (`extra`: the time spent on a task), never
// copied with it. Others' words: the title stays plain text.

import QtQuick

CopyText {
    id: title

    // The title, as it is.
    property string words: ""
    // A grey line after its last word; "" for none.
    property string extra: ""
    property bool struck: false
    // The body scrolled: two lines at most.
    property bool scrolled: false
    // A tap writes it in place.
    property bool writable: false
    // Its height as shown: whole, or two lines once scrolled.
    readonly property real shownHeight: title.scrolled ? Math.min(title.implicitHeight, title.twoLines) : title.implicitHeight
    readonly property real twoLines: 2 * lines.lineSpacing + title.topPadding + title.bottomPadding

    signal writeAsked

    // Rich on purpose with a grey line only: the title escaped.
    function written() {
        return title.extra === "" ? title.words : title.theme.escaped(title.words) + "&nbsp;&nbsp;<span style=\"color:" + title.theme.muted + "\"><small>" + title.theme.escaped(title.extra).replace(/ /g, "&nbsp;") + "</small></span>"
    }

    objectName: "cardTitle"
    // The plain title is what Copy takes, never the grey line.
    value: title.words
    text: title.written()
    textFormat: title.extra === "" ? TextEdit.PlainText : TextEdit.RichText
    // Going from rich to plain, Qt puts the HTML it made of the title in its place ("<!DOCTYPE
    // HTML…"): the words are given again once the format has changed.
    onTextFormatChanged: title.text = Qt.binding(title.written)
    font.pixelSize: 19
    font.weight: Font.DemiBold
    font.strikeout: title.struck
    wrapMode: TextEdit.Wrap
    clip: title.scrolled
    height: title.shownHeight
    // The card's heading for a screen reader, which goes from heading to heading.
    Accessible.role: Accessible.Heading
    Accessible.name: title.words + (title.extra !== "" ? ", " + title.extra : "")

    FontMetrics {
        id: lines

        font: title.font
    }
    TapHandler {
        enabled: title.writable
        acceptedButtons: Qt.LeftButton
        onTapped: title.writeAsked()
    }
}
