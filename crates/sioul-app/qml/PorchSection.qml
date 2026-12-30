// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One section of the Porch (docs/porch.md, "Sections"), every one alike: a
// one-line heading in the rulebook's look (Section.qml's: 17 px, DemiBold,
// the accent, a heading to screen readers), space above it, the fold's arrow
// before its words and a "?" right after them that says the section's help
// once (on a computer as a tooltip, pressed or on a phone in a popup with
// what changes it); the whole line folds it, its folding remembered on this
// device. Its rows under it (NoticeRow.qml), on one surface with its thin
// border, read as one group (the redesign of « now », choice 23). A section
// with nothing to show is not there at all: no "nothing here".

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import "style"

ColumnLayout {
    id: section

    required property var sioul
    required property var theme
    // What its folding is remembered by: "people", "project:<id>", "phone".
    required property string key
    required property string title
    // What it holds and how things land there, said once.
    property string help: ""
    // Folded until unfolded by hand (Filed, less important, set aside).
    property bool foldedByDefault: false
    // Its rows shown: none, and it is not there.
    property int count: 0
    // A phone: the "?" opens its popup, a tooltip never shows there.
    property bool compact: false
    // Its rows.
    default property alias rows: body.data

    // Unfolded or folded against its usual, on this device (`viewFlag`).
    readonly property string flag: (section.foldedByDefault ? "porch-unfolded." : "porch-folded.") + section.key
    property bool turned: section.sioul.viewFlag(section.flag)
    readonly property bool folded: section.foldedByDefault !== section.turned

    // The "?" pressed: the page shows the help and what changes it.
    signal helpAsked

    function toggle() {
        section.turned = !section.turned
        section.sioul.setViewFlag(section.flag, section.turned)
    }

    // Unfolded, for the window's pictures.
    function unfold() {
        if (section.folded)
            section.toggle()
    }

    visible: section.count > 0
    Layout.fillWidth: true
    spacing: 0

    RowLayout {
        objectName: "sectionHeading"
        Layout.fillWidth: true
        // Space does the most: above a heading, far more than under it.
        Layout.topMargin: 24
        Layout.bottomMargin: 6
        spacing: 2

        // The arrow and the title fold and unfold it (a click, Space); the arrow says which.
        // A row of Sioul's (StyleItemDelegate.qml): Up and Down reach it from
        // the rows around, as the window's own rows.
        StyleItemDelegate {
            id: header

            objectName: "sectionHeader"
            startsGroup: true
            // As wide as its words, the "?" right after them; never wider than the line: it
            // fills up to its words' width and leaves the rest to the line's end. Never a size
            // read from the section: that looped the section's layout (« Detected recursive
            // rearrange » at every section of the Porch, 22 December 2026).
            Layout.fillWidth: true
            Layout.maximumWidth: header.implicitWidth
            leftPadding: 4
            rightPadding: 8
            topPadding: 4
            bottomPadding: 4
            onClicked: section.toggle()
            Accessible.name: section.title
            Accessible.description: section.folded ? section.sioul.text("ui-section-folded") : section.sioul.text("ui-section-unfolded")

            background: Rectangle {
                color: header.hovered ? section.theme.surface : "transparent"
                radius: section.theme.radius
                border.color: header.visualFocus ? section.theme.focus : "transparent"
                border.width: 2
            }
            contentItem: RowLayout {
                spacing: 6

                Caret {
                    text: section.folded ? "▸" : "▾"
                    color: section.theme.accent
                    font.pixelSize: 17
                }
                Label {
                    objectName: "sectionTitle"
                    Layout.fillWidth: true
                    text: section.title
                    textFormat: Text.PlainText
                    font.pixelSize: 17
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                    color: section.theme.accent
                    // A heading: a screen reader goes from section to section (WCAG 1.3.1, 2.4.6).
                    Accessible.role: Accessible.Heading
                    Accessible.name: section.title
                }
            }
        }
        ToolButton {
            id: help

            objectName: "sectionHelp"
            visible: section.help !== ""
            text: "?"
            Accessible.name: section.sioul.text("ui-section-help")
            Accessible.description: section.help
            ToolTip.visible: hovered && !section.compact
            ToolTip.text: section.theme.plain(section.help)
            ToolTip.delay: 300
            onClicked: section.helpAsked()
        }
        // The rest of the line folds it too.
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            TapHandler {
                onTapped: section.toggle()
            }
        }
    }
    // Its rows on one surface, a thin border around them.
    Rectangle {
        objectName: "sectionSurface"
        visible: !section.folded
        Layout.fillWidth: true
        implicitHeight: body.implicitHeight + 2
        color: section.theme.surface
        radius: section.theme.radius
        border.color: section.theme.line
        border.width: 1

        ColumnLayout {
            id: body

            x: 1
            y: 1
            width: parent.width - 2
            spacing: 0
        }
    }
}
