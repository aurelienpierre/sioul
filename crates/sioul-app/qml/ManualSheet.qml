// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The manual in the window (docs/manual.md): one section of the guide at a
// time, the one of the « ? » pressed (ManualButton.qml), offline. On a phone
// a sheet from the bottom, as wide as the window and at most 85 % of its
// height; on a computer beside what it explains, against the window's right
// edge, the page still in use under it. First what this place alone says
// (`notes`), then the guide's section, its links followed here (« ‹ » goes
// back), and the page on the website, which has the pictures. One field at
// its foot searches the whole guide; pressed empty, it gives its contents.
// Escape, ✕ and a phone's Back close it, and the focus goes back to its « ? ».

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafePopup {
    id: sheet

    // Sioul's backend, given by the « ? » that opens the sheet.
    property var sioul: null
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The « ? » that opened it: the focus goes back to it.
    property Item asker: null
    // The place's own notes and heading, while they show.
    property string about: ""
    property var notes: []
    // The section shown (`manualSection`), null for none.
    property var shown: null
    // The sections left by a link, the last one last: {address, about, notes}.
    property var before: []
    // What the search or the contents give, null when neither shows.
    property var rows: null
    readonly property bool fromBelow: sheet.theme.compact
    readonly property real below: sheet.fromBelow && sheet.safeArea ? sheet.safeArea.bottom : 0
    // Opened over a dialog or a card that holds the window: it holds it too, else a press in it closes the dialog.
    property bool overDialog: false

    // Opened by a « ? »: its notes, then its section.
    function openFor(button) {
        sheet.sioul = button.sioul
        sheet.asker = button
        sheet.before = []
        sheet.show(button.place, button.about, button.shownNotes)
        sheet.open()
    }

    // A section by its address, from the palette or with F1 where no « ? » shows; "" for the contents.
    function openAt(sioul, address) {
        sheet.sioul = sioul
        sheet.asker = null
        sheet.before = []
        sheet.show(address, "", [])
        if (address === "")
            sheet.find("")
        sheet.open()
    }

    function show(address, about, notes) {
        const said = address !== "" && typeof sheet.sioul.manualSection === "function" ? sheet.sioul.manualSection(address) : ""
        sheet.shown = said ? JSON.parse(said) : null
        sheet.about = about
        sheet.notes = notes
        sheet.rows = null
        search.text = ""
        const flick = scroll.contentItem as Flickable
        if (flick !== null)
            flick.contentY = 0
    }

    // A link to another section: followed here, « ‹ » back.
    function follow(address) {
        sheet.before = sheet.before.concat([{ address: sheet.shown ? sheet.shown.address : "", about: sheet.about, notes: sheet.notes }])
        sheet.show(address, "", [])
    }

    function back() {
        const last = sheet.before[sheet.before.length - 1]
        sheet.before = sheet.before.slice(0, -1)
        sheet.show(last.address, last.about, last.notes)
        if (last.address === "" && last.notes.length === 0)
            sheet.find("")
    }

    function find(words) {
        sheet.rows = typeof sheet.sioul.manualFind === "function" ? JSON.parse(sheet.sioul.manualFind(words) || "[]") : []
    }

    // The search left: what it hid shows again.
    function leaveSearch() {
        search.text = ""
        if (sheet.shown !== null || sheet.notes.length > 0)
            sheet.rows = null
    }

    objectName: "manualSheet"
    parent: Overlay.overlay
    modal: sheet.fromBelow || sheet.overDialog
    dim: sheet.fromBelow
    focus: true
    closePolicy: sheet.modal ? Popup.CloseOnEscape | Popup.CloseOnPressOutside : Popup.CloseOnEscape
    leftMargin: sheet.fromBelow ? 0 : sheet.safeGap
    rightMargin: sheet.fromBelow ? 0 : sheet.safeGap
    bottomMargin: sheet.fromBelow ? 0 : sheet.safeGap
    padding: 12
    bottomPadding: 12 + sheet.below
    width: sheet.fromBelow ? (sheet.parent ? sheet.parent.width : 412) : Math.min(400, sheet.roomWidth - 2 * sheet.safeGap)
    height: sheet.fromBelow ? Math.min(sheet.wanted, (sheet.parent ? sheet.parent.height : 891) * 0.85) : sheet.roomHeight - 2 * sheet.safeGap
    // As tall as what it shows (a phone); searching, as tall as it may be, so that it never jumps.
    readonly property real wanted: sheet.rows !== null ? 100000 : headLine.implicitHeight + lines.implicitHeight + (search.visible ? search.implicitHeight + body.spacing : 0) + body.spacing + sheet.topPadding + sheet.bottomPadding
    x: sheet.parent ? sheet.parent.width - sheet.width - (sheet.fromBelow ? 0 : sheet.rightMargin) : 0
    y: sheet.parent && sheet.fromBelow ? sheet.parent.height - sheet.height : sheet.topMargin
    onOpened: scroll.forceActiveFocus()
    onClosed: {
        const to = sheet.asker
        sheet.asker = null
        if (to !== null && to.visible)
            to.forceActiveFocus(Qt.PopupFocusReason)
    }

    background: Rectangle {
        color: sheet.theme.surface
        radius: sheet.fromBelow ? 12 : sheet.theme.radius
        border.color: sheet.theme.line
    }

    contentItem: ColumnLayout {
        id: body

        spacing: 8

        RowLayout {
            id: headLine

            Layout.fillWidth: true
            spacing: 6

            ToolButton {
                objectName: "manualBack"
                visible: sheet.before.length > 0
                flat: true
                text: "‹"
                font.pixelSize: 20
                implicitWidth: sheet.theme.touch ? 44 : 32
                implicitHeight: sheet.theme.touch ? 44 : 32
                Accessible.name: sheet.sioul ? sheet.sioul.text("ui-back") : ""
                onClicked: sheet.back()
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0

                Label {
                    Layout.fillWidth: true
                    text: !sheet.sioul ? "" : sheet.shown !== null && sheet.notes.length === 0 ? sheet.shown.page : sheet.sioul.text("manual-title")
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    elide: Text.ElideRight
                    color: sheet.theme.muted
                }
                Label {
                    objectName: "manualTitle"
                    Layout.fillWidth: true
                    text: sheet.about !== "" && sheet.notes.length > 0 ? sheet.about : sheet.shown !== null ? sheet.shown.title : sheet.about !== "" ? sheet.about : sheet.sioul ? sheet.sioul.text("manual-contents") : ""
                    textFormat: Text.PlainText
                    font.pixelSize: 18
                    font.weight: Font.DemiBold
                    wrapMode: Text.Wrap
                    color: sheet.theme.text
                    Accessible.role: Accessible.Heading
                    Accessible.name: text
                }
            }
            CardClose {
                objectName: "manualClose"
                Layout.alignment: Qt.AlignTop
                sioul: sheet.sioul || ({ text: id => "" })
                theme: sheet.theme
                onClicked: sheet.close()
            }
        }

        ScrollView {
            id: scroll

            objectName: "manualScroll"
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: availableWidth
            clip: true

            ColumnLayout {
                id: lines

                width: scroll.availableWidth
                spacing: sheet.theme.rowGap

                // What the search found, or the contents: a section a line, its page above.
                Repeater {
                    model: sheet.rows !== null ? sheet.rows : []

                    delegate: ColumnLayout {
                        id: row

                        required property var modelData
                        required property int index

                        Layout.fillWidth: true
                        spacing: 2

                        Label {
                            visible: row.index === 0 || sheet.rows[row.index - 1].page !== row.modelData.page
                            Layout.fillWidth: true
                            Layout.topMargin: row.index === 0 ? 0 : 8
                            text: row.modelData.page
                            textFormat: Text.PlainText
                            font.pixelSize: 13
                            wrapMode: Text.Wrap
                            color: sheet.theme.muted
                        }
                        Link {
                            objectName: "manualFound"
                            Layout.fillWidth: true
                            theme: sheet.theme
                            text: row.modelData.title
                            onActivated: sheet.follow(row.modelData.address)
                        }
                    }
                }
                Label {
                    objectName: "manualNothing"
                    visible: sheet.rows !== null && sheet.rows.length === 0
                    Layout.fillWidth: true
                    text: visible && sheet.sioul ? sheet.sioul.text("manual-none") : ""
                    wrapMode: Text.Wrap
                    color: sheet.theme.muted
                }

                // What this place alone says: each control by its name, then its sentence.
                Repeater {
                    model: sheet.rows === null ? sheet.notes : []

                    delegate: ColumnLayout {
                        id: note

                        required property var modelData

                        objectName: "manualNote"
                        Layout.fillWidth: true
                        spacing: 2

                        Label {
                            visible: (note.modelData.title || "") !== ""
                            Layout.fillWidth: true
                            text: note.modelData.title || ""
                            textFormat: Text.PlainText
                            font.weight: Font.DemiBold
                            wrapMode: Text.Wrap
                            color: sheet.theme.text
                        }
                        TextEdit {
                            Layout.fillWidth: true
                            text: note.modelData.text
                            textFormat: TextEdit.PlainText
                            readOnly: true
                            selectByMouse: !sheet.theme.touch
                            wrapMode: TextEdit.Wrap
                            font.family: sheet.theme.windowFamily || Qt.application.font.family
                            font.pixelSize: 15
                            color: sheet.theme.text
                            selectionColor: sheet.theme.selection
                            selectedTextColor: sheet.theme.text
                            Accessible.role: Accessible.StaticText
                            Accessible.name: text
                        }
                    }
                }

                // The guide's section, under its own heading when notes came first.
                Rectangle {
                    visible: sheet.rows === null && sheet.shown !== null && sheet.notes.length > 0
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    implicitHeight: 1
                    color: sheet.theme.line
                }
                Label {
                    visible: sheet.rows === null && sheet.shown !== null && sheet.notes.length > 0
                    Layout.fillWidth: true
                    text: sheet.shown !== null ? sheet.shown.title : ""
                    textFormat: Text.PlainText
                    font.weight: Font.DemiBold
                    wrapMode: Text.Wrap
                    color: sheet.theme.accent
                    Accessible.role: Accessible.Heading
                    Accessible.name: text
                }
                TextEdit {
                    id: guide

                    objectName: "manualText"
                    visible: sheet.rows === null && sheet.shown !== null && sheet.shown.html !== ""
                    Layout.fillWidth: true
                    // rich on purpose: the guide's own Markdown, built into Sioul, made HTML in Rust (manual.rs, compose::markdown_html): no picture, nothing loads.
                    text: sheet.shown !== null ? sheet.theme.spaced(sheet.shown.html.replace(/<a href=/g, '<a style="color:' + sheet.theme.accent + '" href=')) : ""
                    textFormat: TextEdit.RichText
                    readOnly: true
                    selectByMouse: !sheet.theme.touch
                    wrapMode: TextEdit.Wrap
                    font.family: sheet.theme.windowFamily || Qt.application.font.family
                    font.pixelSize: 15
                    color: sheet.theme.text
                    selectionColor: sheet.theme.selection
                    selectedTextColor: sheet.theme.text
                    onLinkActivated: link => link.indexOf("manual:") === 0 ? sheet.follow(link.slice(7)) : Qt.openUrlExternally(link)

                    HoverHandler {
                        cursorShape: guide.hoveredLink !== "" ? Qt.PointingHandCursor : Qt.IBeamCursor
                    }
                }
                // The sections under it.
                Repeater {
                    model: sheet.rows === null && sheet.shown !== null ? sheet.shown.links : []

                    delegate: Link {
                        required property var modelData

                        objectName: "manualUnder"
                        Layout.fillWidth: true
                        theme: sheet.theme
                        text: modelData.title
                        onActivated: sheet.follow(modelData.address)
                    }
                }
                Link {
                    objectName: "manualSite"
                    visible: sheet.rows === null && sheet.shown !== null
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    theme: sheet.theme
                    text: sheet.sioul ? sheet.sioul.text("manual-site") + " ↗" : ""
                    onActivated: Qt.openUrlExternally(sheet.shown.web)
                }
            }
        }

        TextField {
            id: search

            objectName: "manualSearch"
            // Before the window opens (StoreGateWindow.qml), no guide to look in.
            visible: !!sheet.sioul && typeof sheet.sioul.manualFind === "function"
            Layout.fillWidth: true
            placeholderText: sheet.sioul ? sheet.sioul.text("manual-search") : ""
            Accessible.name: placeholderText
            onActiveFocusChanged: {
                if (search.activeFocus && search.text === "" && sheet.rows === null)
                    sheet.find("")
            }
            onTextEdited: sheet.find(search.text)
            Keys.onEscapePressed: event => {
                if (sheet.rows !== null && (sheet.shown !== null || sheet.notes.length > 0)) {
                    sheet.leaveSearch()
                    scroll.forceActiveFocus()
                } else {
                    sheet.close()
                }
                event.accepted = true
            }
        }
    }
}
