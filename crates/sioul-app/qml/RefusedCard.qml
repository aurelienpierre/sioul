// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One item that did not reach its server (docs/client.md, "What did not
// reach its server"; 10 December 2026), opened from its line in the log
// (RefusedLog.qml) and from the item's own card ("Not on its server yet ·
// Why"): a headed card (the owner's rule 3) that says what happened (the
// item, where it lives, what Sioul tried, the server's answer in plain
// words, its status in small print, when and how often), the likely cause,
// and the ways out that apply, each in one sentence (`refused::view`). A way
// taken is said on the status line, with Undo where one exists; one refused
// is said here and the card stays open. Nothing is ever deleted on a server.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: card

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The line shown (`refusedEntry`): {key, title, what, place, tried, cause, cause_line,
    // small, when, wait, held, held_line, ways: [{way, label, about}], into, open}.
    property var entry: ({})
    // What went wrong with a way out, said in the card.
    property string problem: ""
    readonly property var ways: card.entry.ways || []
    readonly property var into: card.entry.into || []

    // A way out taken: the log reads its lines again.
    signal acted

    // Opened for one line, by its key, read afresh.
    function show(key) {
        card.showEntry(JSON.parse(card.sioul.refusedEntry(key) || "{}"))
    }

    // Opened for one line as given (the item's card read it already).
    function showEntry(entry) {
        card.entry = entry || ({})
        card.problem = ""
        intoChoice.currentIndex = card.into.length > 0 ? 0 : -1
        card.open()
    }

    function host() {
        return card.parent ? card.parent.Window.window : null
    }
    // The window, for "Open it" (main.qml's `openThing`); none in a page's tests.
    function opener() {
        const shown = card.host()
        return shown && typeof shown.openThing === "function" ? shown : null
    }

    function take(way) {
        if (way === "open") {
            const window = card.opener()
            if (window && card.entry.open) {
                card.close()
                window.openThing(card.entry.open)
            }
            return
        }
        const arg = way === "move" && intoChoice.currentIndex >= 0 ? card.into[intoChoice.currentIndex].id : ""
        card.problem = card.sioul.refusedAct(card.entry.key || "", way, arg)
        if (card.problem === "") {
            card.close()
            card.acted()
        }
    }

    objectName: "refusedCard"
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(560, (parent ? card.roomWidth : 560) - 2 * card.theme.gap)
    title: card.theme.plain(card.sioul.textWith("refused-card-title", "title", card.entry.title || ""))

    header: DialogHead {
        sioul: card.sioul
        theme: card.theme
        title: card.title
        closes: false
    }

    contentItem: ScrollView {
        id: scroll

        implicitHeight: Math.min(column.implicitHeight, (card.parent ? card.roomHeight : 700) - 160)
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            id: column

            width: scroll.availableWidth
            spacing: card.theme.rowGap

            CopyText {
                objectName: "refusedProblem"
                sioul: card.sioul
                theme: card.theme
                activeFocusOnTab: false
                copyButton: false
                visible: card.problem !== ""
                Layout.fillWidth: true
                text: card.problem
                wrapMode: TextEdit.Wrap
                color: card.theme.warm
            }

            // What happened: the item, where it lives, what was tried, the answer, when.
            Section {
                Layout.fillWidth: true
                theme: card.theme
                title: card.sioul.text("refused-card-happened")

                CopyText {
                    objectName: "refusedWhere"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: (card.entry.what || "") + "  ·  " + (card.entry.place || "")
                    wrapMode: TextEdit.Wrap
                    color: card.theme.text
                }
                CopyText {
                    objectName: "refusedTried"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: card.entry.tried || ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.text
                }
                CopyText {
                    objectName: "refusedWhen"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: card.entry.when || ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.text
                }
                CopyText {
                    objectName: "refusedWait"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: card.entry.wait || ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.muted
                }
                CopyText {
                    objectName: "refusedHeld"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: card.entry.held_line || ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.muted
                }
                // The request and the server's status (and its own words): small print, selectable.
                TextEdit {
                    objectName: "refusedSmall"
                    Layout.fillWidth: true
                    readOnly: true
                    selectByMouse: true
                    wrapMode: TextEdit.WrapAtWordBoundaryOrAnywhere
                    textFormat: TextEdit.PlainText
                    text: card.entry.small || ""
                    font.family: card.theme.mono
                    font.pixelSize: 11
                    color: card.theme.muted
                }
            }

            // The likely cause, read from the status and what was tried.
            Section {
                Layout.fillWidth: true
                theme: card.theme
                title: card.sioul.text("refused-card-cause")

                CopyText {
                    objectName: "refusedCause"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: card.entry.cause_line || ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.text
                }
            }

            // The ways out that apply, each with its sentence.
            Section {
                Layout.fillWidth: true
                theme: card.theme
                title: card.sioul.text("refused-card-ways")

                Repeater {
                    model: card.ways

                    delegate: ColumnLayout {
                        id: way

                        required property var modelData

                        Layout.fillWidth: true
                        spacing: 2

                        Button {
                            objectName: "refusedWay:" + way.modelData.way
                            text: card.theme.plain(way.modelData.label)
                            enabled: way.modelData.way !== "move" || intoChoice.currentIndex >= 0
                            onClicked: card.take(way.modelData.way)
                        }
                        CopyText {
                            objectName: "refusedAbout:" + way.modelData.way
                            sioul: card.sioul
                            theme: card.theme
                            activeFocusOnTab: false
                            copyButton: false
                            Layout.fillWidth: true
                            text: way.modelData.about
                            wrapMode: TextEdit.Wrap
                            color: card.theme.muted
                        }
                    }
                }
                // Move: into which calendar or list, the usual chooser.
                RowLayout {
                    visible: card.into.length > 0
                    Layout.fillWidth: true
                    spacing: card.theme.gap

                    Label {
                        text: card.sioul.text("refused-move-into")
                        color: card.theme.text
                    }
                    PlainComboBox {
                        id: intoChoice

                        objectName: "refusedInto"
                        Layout.fillWidth: true
                        model: card.into.map(i => card.theme.plain(i.label))
                        Accessible.name: card.sioul.text("refused-move-into")
                    }
                }
            }
        }
    }

    footer: DialogFoot {
        objectName: "refusedFoot"
        sioul: card.sioul
        theme: card.theme
        cancelText: card.sioul.text("ui-close")
        onRejected: card.close()
    }
}
