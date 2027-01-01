// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// How someone reaches you (« Comment Camille vous joint »; docs/attention.md),
// from a contact's card, a message's sender or a call's line on the Porch:
// their list and why ("Safe, as the category Friends says"), the list chosen
// for them, Always through, what each channel does with them at each time,
// in sentences, and their calls of the month (docs/porch.md). Blocked and
// Always through exclude each other: choosing one takes them off the other,
// and the sheet says so. No times of their own: a person has a list and
// Always through, the rest is the lists' (What reaches you ▸ By person).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: sheet

    required property var sioul
    required property var theme
    // A card's file or UID, or "" for a sender known by their addresses alone.
    property string key: ""
    // A sender's addresses, a JSON array; "" for a card.
    property string addresses: ""
    // reaches.rs's `person`: {title, name, who, said, choice, choices, own, always, always_help, lines, times, note, calls_title, calls, texts_title, texts}.
    property var shown: ({ title: "", name: "", who: "", said: "", choice: "", choices: [], own: [], always: false, always_help: "", lines: [], note: "", calls_title: "", calls: [], texts_title: "", texts: [] })

    // The sheet of someone: a card ("" addresses), or a sender's addresses ("" key).
    function ask(key, addresses) {
        sheet.key = key || ""
        sheet.addresses = addresses || ""
        sheet.allCalls = false
        sheet.reload()
        sheet.open()
    }

    function reload() {
        sheet.shown = JSON.parse(sheet.sioul.personSheet(sheet.key, sheet.addresses) || "null") || sheet.shown
    }

    function change(verb, value) {
        const answer = JSON.parse(sheet.sioul.personSheetChange(sheet.key, sheet.addresses, verb, value) || "null")
        if (answer && answer.sheet)
            sheet.shown = answer.sheet
        sheet.changed()
    }

    // Their list or Always through changed: the page that opened the sheet reads them again.
    signal changed

    // Blocked from here, then "Undo" on the status line (ten seconds): the
    // sheet, still open, reads their list again at each Undo (`personPutBack`),
    // never at another status line, which would take its own line away.
    Connections {
        target: sheet.sioul
        ignoreUnknownSignals: true

        function onPersonPutBack() {
            if (sheet.opened)
                sheet.reload()
        }
    }
    // texts: their conversation asked for (main.qml opens the Texts page).
    signal textsAsked(string id)
    // A call of theirs to open on its card (CallCard.qml), by its address.
    signal callAsked(string address)
    // Their calls shown first, the others one choice away ("Their other calls of the month").
    readonly property int callsFirst: 3
    property bool allCalls: false

    // A call of theirs ({text, address}): its sentence, which opens its card by a click, Enter or Space.
    component SheetCall: ItemDelegate {
        id: callLine

        required property var modelData

        objectName: "sheetCall"
        Layout.fillWidth: true
        leftPadding: 0
        rightPadding: 0
        topPadding: 2
        bottomPadding: 2
        text: callLine.modelData.text
        Accessible.name: callLine.modelData.text
        contentItem: Label {
            text: callLine.modelData.text
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            lineHeight: 1.2
            color: sheet.theme.text
        }
        onClicked: {
            sheet.callAsked(callLine.modelData.address)
            sheet.close()
        }
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(520, (parent ? sheet.roomWidth : 520) - 2 * sheet.theme.gap)
    height: Math.min(implicitHeight, (parent ? sheet.roomHeight : 640) - 2 * sheet.theme.gap)
    title: sheet.theme.plain(sheet.shown.title)
    objectName: "personSheet"

    // Its title, and the card's ✕ at the top right: no foot of Close alone.
    header: DialogHead {
        sioul: sheet.sioul
        theme: sheet.theme
        title: sheet.title
        onCloseAsked: sheet.close()
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 8

            CopyText {
                sioul: sheet.sioul
                theme: sheet.theme
                activeFocusOnTab: false
                copyButton: false
                Layout.fillWidth: true
                text: sheet.shown.said
                wrapMode: TextEdit.Wrap
                color: sheet.theme.text
            }
            // Their list: as their categories say, or one of the four.
            GridLayout {
                Layout.fillWidth: true
                columns: sheet.width < 380 ? 1 : 2
                columnSpacing: 8
                rowSpacing: 2

                Label {
                    text: sheet.sioul.text("person-standing")
                    color: sheet.theme.muted
                }
                PlainComboBox {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    model: (sheet.shown.choices || []).map(c => sheet.theme.plain(c.label))
                    currentIndex: Math.max(0, (sheet.shown.choices || []).findIndex(c => c.value === sheet.shown.choice))
                    Accessible.name: sheet.sioul.text("person-standing")
                    onActivated: index => sheet.change("list", sheet.shown.choices[index].value)
                }
            }
            Repeater {
                model: sheet.shown.own || []

                delegate: CopyText {
                    required property string modelData

                    sioul: sheet.sioul
                    theme: sheet.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: modelData
                    wrapMode: TextEdit.Wrap
                    font.pixelSize: 13
                    color: sheet.theme.muted
                }
            }
            // Always through: on or off; blocked, turning it on unblocks them, said.
            WrapCheckBox {
                id: always

                Layout.fillWidth: true
                Layout.topMargin: 4
                text: sheet.sioul.text("attention-sheet-always")
                checked: sheet.shown.always === true
                onToggled: {
                    sheet.change("always", always.checked ? "on" : "off")
                    always.checked = Qt.binding(() => sheet.shown.always === true)
                }
            }
            CopyText {
                sioul: sheet.sioul
                theme: sheet.theme
                activeFocusOnTab: false
                copyButton: false
                Layout.fillWidth: true
                text: sheet.shown.always_help
                wrapMode: TextEdit.Wrap
                font.pixelSize: 13
                color: sheet.theme.muted
            }
            // What each channel does with them, at each time.
            Label {
                Layout.fillWidth: true
                Layout.topMargin: 6
                text: sheet.sioul.text("attention-sheet-channels")
                font.weight: Font.DemiBold
                wrapMode: Text.Wrap
                color: sheet.theme.accent
            }
            Repeater {
                model: sheet.shown.lines || []

                delegate: Label {
                    required property string modelData

                    Layout.fillWidth: true
                    text: modelData
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    lineHeight: 1.2
                    color: sheet.theme.text
                }
            }
            // Their own times (decision 16): for their calls and texts, a cell each, As their list unless set.
            CopyText {
                sioul: sheet.sioul
                theme: sheet.theme
                activeFocusOnTab: false
                copyButton: false
                Layout.fillWidth: true
                Layout.topMargin: 6
                text: sheet.shown.times ? sheet.shown.times.title : ""
                font.weight: Font.DemiBold
                wrapMode: TextEdit.Wrap
                color: sheet.theme.accent
                Accessible.role: Accessible.Heading
            }
            CopyText {
                sioul: sheet.sioul
                theme: sheet.theme
                activeFocusOnTab: false
                copyButton: false
                Layout.fillWidth: true
                text: sheet.shown.times ? (sheet.shown.times.shown ? sheet.shown.times.help : sheet.shown.times.note) : ""
                wrapMode: TextEdit.Wrap
                font.pixelSize: 13
                color: sheet.theme.muted
            }
            GridLayout {
                objectName: "own-times"
                visible: sheet.shown.times !== undefined && sheet.shown.times.shown === true
                Layout.fillWidth: true
                columns: sheet.width < 380 ? 1 : 2
                columnSpacing: 8
                rowSpacing: 2

                KeptRows {
                    id: cellRows

                    keyOf: cell => cell.column
                    list: sheet.shown.times ? (sheet.shown.times.cells || []) : []

                    delegate: RowLayout {
                        id: cell

                        required property int rowKey
                        readonly property var modelData: cellRows.entry(cell.rowKey)

                        Layout.fillWidth: true
                        spacing: 6

                        Label {
                            Layout.preferredWidth: 110
                            Layout.minimumWidth: 0
                            text: cell.modelData.label
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: sheet.theme.muted
                        }
                        PlainComboBox {
                            objectName: "own-" + cell.modelData.column
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            model: cell.modelData.choices.map(c => sheet.theme.plain(c.label))
                            currentIndex: Math.max(0, cell.modelData.choices.findIndex(c => c.value === cell.modelData.level))
                            Accessible.name: sheet.theme.plain(cell.modelData.label)
                            onActivated: index => sheet.change("times", JSON.stringify({ column: cell.modelData.column, level: cell.modelData.choices[index].value }))
                        }
                    }
                }
            }
            CopyText {
                sioul: sheet.sioul
                theme: sheet.theme
                activeFocusOnTab: false
                copyButton: false
                visible: sheet.shown.note !== ""
                Layout.fillWidth: true
                text: sheet.shown.note
                wrapMode: TextEdit.Wrap
                color: sheet.theme.accent
            }
            // Their calls of the month, from every phone that shares its own,
            // each way, answered, missed, rang or declined, newest first
            // (calls.rs's `history`); no count, and no block at all when
            // there was none. The newest few first, the others one choice
            // away (the interface's rule 2); each opens the call's card, by a click or
            // the keyboard.
            CopyText {
                sioul: sheet.sioul
                theme: sheet.theme
                activeFocusOnTab: false
                copyButton: false
                visible: (sheet.shown.calls || []).length > 0
                Layout.fillWidth: true
                Layout.topMargin: 6
                text: sheet.shown.calls_title || ""
                font.weight: Font.DemiBold
                wrapMode: TextEdit.Wrap
                color: sheet.theme.accent
            }
            Repeater {
                model: (sheet.shown.calls || []).slice(0, sheet.callsFirst)

                delegate: SheetCall {}
            }
            Button {
                objectName: "sheetCallsMore"
                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                visible: (sheet.shown.calls || []).length > sheet.callsFirst && !sheet.allCalls
                flat: true
                text: sheet.sioul.text("calls-sheet-more")
                onClicked: sheet.allCalls = true
            }
            Repeater {
                model: sheet.allCalls ? (sheet.shown.calls || []).slice(sheet.callsFirst) : []

                delegate: SheetCall {}
            }
            // texts: their conversation, read and written on the Texts page.
            Button {
                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                visible: (sheet.shown.texts_id || "") !== ""
                flat: true
                text: sheet.sioul.text("texts-sheet-open")
                onClicked: {
                    sheet.textsAsked(sheet.shown.texts_id)
                    sheet.close()
                }
            }
            // Their messages of the week, from the phones that share them (phonemsgs.rs's `history`).
            CopyText {
                sioul: sheet.sioul
                theme: sheet.theme
                activeFocusOnTab: false
                copyButton: false
                visible: (sheet.shown.texts || []).length > 0
                Layout.fillWidth: true
                Layout.topMargin: 6
                text: sheet.shown.texts_title || ""
                font.weight: Font.DemiBold
                wrapMode: TextEdit.Wrap
                color: sheet.theme.accent
            }
            Repeater {
                model: sheet.shown.texts || []

                delegate: Label {
                    required property string modelData

                    Layout.fillWidth: true
                    text: modelData
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    lineHeight: 1.2
                    color: sheet.theme.text
                }
            }
        }
    }
}
