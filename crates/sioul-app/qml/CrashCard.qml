// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// On the Porch, once: Sioul stopped last time, and where its report is
// (crash.rs; docs/crash-log.md). The report's place can be selected and
// copied; Copy puts the whole report on the clipboard, for a bug report;
// Open shows it in the system's text viewer. The ✕ puts the card away: it
// is not named again. Calm: no red, no count, nothing to do.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Panel {
    id: card

    // Sioul's backend (backend.rs): its words, the report, the clipboard.
    required property var sioul
    // The report, as `crashReport` gives it: {path, url, text}; null when none is named.
    property var report: null
    // Copy said done, until the card goes.
    property bool copied: false

    function reload() {
        card.report = typeof card.sioul.crashReport === "function" ? JSON.parse(card.sioul.crashReport() || "null") : null
    }

    function seen() {
        card.sioul.crashReportSeen()
        card.reload()
    }

    objectName: "crashCard"
    visible: card.report !== null
    Component.onCompleted: card.reload()

    ColumnLayout {
        anchors.fill: parent
        spacing: 6

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            // The sentence, its report's place in it: selectable, so that it can be copied too.
            TextEdit {
                objectName: "crashSaid"
                Layout.fillWidth: true
                text: card.report === null ? "" : card.sioul.textWith("crash-said", "path", card.report.path)
                textFormat: TextEdit.PlainText
                wrapMode: TextEdit.WrapAtWordBoundaryOrAnywhere
                readOnly: true
                selectByMouse: true
                // The window's font (« Police »), which a TextEdit does not inherit.
                font.family: card.theme.windowFamily || Qt.application.font.family
                font.weight: Font.DemiBold
                color: card.theme.text
                selectedTextColor: card.theme.accentText
                selectionColor: card.theme.accent
                Accessible.role: Accessible.StaticText
                Accessible.name: card.theme.plain(text)
            }
            CardClose {
                Layout.alignment: Qt.AlignTop
                sioul: card.sioul
                theme: card.theme
                onClicked: card.seen()
            }
        }
        Label {
            Layout.fillWidth: true
            text: card.sioul.text("crash-holds")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: card.theme.muted
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Button {
                objectName: "crashCopy"
                text: card.sioul.text("crash-copy")
                onClicked: card.copied = card.report !== null && card.sioul.copyText(card.report.text)
            }
            Button {
                objectName: "crashOpen"
                text: card.sioul.text("ui-open")
                onClicked: {
                    if (card.report !== null)
                        Qt.openUrlExternally(card.report.url)
                }
            }
            Label {
                objectName: "crashCopied"
                visible: card.copied
                Layout.fillWidth: true
                text: card.sioul.text("crash-copied")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: card.theme.muted
            }
        }
    }
}
