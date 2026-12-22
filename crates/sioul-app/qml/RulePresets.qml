// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The presets a new rule can start from (docs/rules.md, "Presets"), in the
// fold at the foot of a new rule's first step (RuleEditor.qml), grouped by the
// type of what happens, in the names and order of the Rules page's sections,
// a quiet line above each group's first: on a computer a table,
// one row per preset and four columns, its name, what happens, what it does,
// and ★ when one of your rules already does exactly what it says; a click on
// a column's head sorts by it, a second click the other way round. The
// keyboard browses it without a letter (BÉPO): Tab to the heads and the
// rows, Up and Down, Home and End, Enter on a head sorts, on a row picks.
// On a phone, a drop-down of their names under the same groups, ★ first where it applies. Picking
// one says `picked(id)`: the card is filled from the preset, every field
// left to change before saving. Each preset is a read-only template here.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: presets

    objectName: "rulePresets"

    required property var sioul
    required property var theme
    // [{id, name, when, then, sentence, star, type, group, groupOrder}], as `rulesStartsFound` gives them.
    property var presets: []
    // A phone's width: the drop-down.
    property bool narrow: false
    // The column sorted by, and which way.
    property string sortKey: "name"
    property bool sortUp: true
    readonly property var columns: [{ id: "name", text: "rules-presets-col-name" }, { id: "when", text: "rules-col-when" }, { id: "then", text: "rules-col-then" }, { id: "star", text: "rules-presets-col-star" }]
    // The presets by group, then in the order chosen; ties by name, then by id.
    readonly property var sorted: {
        const key = presets.sortKey
        const way = presets.sortUp ? 1 : -1
        const text = (a, b) => String(a).localeCompare(String(b))
        const by = (a, b) => key === "star" ? (a.star === b.star ? 0 : a.star ? -1 : 1) : text(a[key], b[key])
        const group = p => typeof p.groupOrder === "number" ? p.groupOrder : 1e9
        return (presets.presets || []).slice().sort((a, b) => group(a) - group(b) || way * by(a, b) || text(a.name, b.name) || text(a.id, b.id))
    }
    // More than one group: each named above its first preset.
    readonly property bool grouped: presets.sorted.some(p => p.group !== presets.sorted[0].group)
    // The group's name above the preset at `index` when it is its group's first, else "".
    function groupAbove(index) {
        const p = presets.sorted[index]
        return presets.grouped && p && (index === 0 || presets.sorted[index - 1].group !== p.group) ? p.group || "" : ""
    }

    signal picked(string id)

    // A column's head pressed: sorted by it, or the other way round.
    function sortBy(id) {
        if (presets.sortKey === id)
            presets.sortUp = !presets.sortUp
        else {
            presets.sortKey = id
            presets.sortUp = true
        }
    }

    // A column's share of the width on a computer: the name and the two parts wide, the mark as
    // narrow as its head allows, whole with its ▲ or ▼.
    function widthOf(id) {
        const star = Math.max(44, Math.ceil(headFont.advanceWidth(presets.sioul.text("rules-presets-col-star") + "  ▲") * 1.1) + 12)
        const rest = Math.max(120, presets.width - star - 3 * presets.theme.labelGap)
        return id === "star" ? star : id === "name" ? Math.floor(rest * 0.3) : Math.floor(rest * 0.35)
    }

    spacing: presets.theme.labelGap

    // The heads' words, measured in the font a head's Label has.
    Label {
        id: headProbe

        visible: false
        Layout.preferredWidth: 0
        Layout.preferredHeight: 0
    }
    FontMetrics {
        id: headFont

        font: headProbe.font
    }

    Label {
        Layout.fillWidth: true
        text: presets.sioul.text("rules-start-preset")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 13
        color: presets.theme.muted
    }

    // A phone: the presets' names in a drop-down.
    RuleCombo {
        objectName: "rulePresetsChoice"
        visible: presets.narrow
        Layout.fillWidth: true
        sioul: presets.sioul
        theme: presets.theme
        things: presets.sorted.map(p => ({ id: p.id, name: (p.star ? "★ " : "") + p.name, available: true, section: presets.grouped ? p.group || "" : "" }))
        chosen: ""
        placeholder: presets.sioul.text("rules-presets-choose")
        Accessible.name: presets.sioul.text("rules-presets-choose")
        onPicked: id => presets.picked(id)
    }

    // A computer: the columns' heads, each sorting by its column.
    RowLayout {
        objectName: "rulePresetsHead"
        visible: !presets.narrow
        Layout.fillWidth: true
        spacing: presets.theme.labelGap

        Repeater {
            model: presets.columns

            delegate: Button {
                id: head

                required property var modelData

                objectName: "rulePresetsSort:" + head.modelData.id
                // A filter: square corners (Theme.qml's `corners`); heard as a button.
                property bool chooses: true
                Layout.preferredWidth: presets.widthOf(head.modelData.id)
                flat: true
                leftPadding: 2
                rightPadding: 2
                font.weight: presets.sortKey === head.modelData.id ? Font.DemiBold : Font.Normal
                text: presets.sioul.text(head.modelData.text) + (presets.sortKey === head.modelData.id ? (presets.sortUp ? "  ▲" : "  ▼") : "")
                Accessible.name: presets.sioul.text(head.modelData.text) + ", " + presets.sioul.text("rules-sort-by")
                // The sort's arrow drawn from Sioul's arrows (Caret.qml), never a font.
                contentItem: RowLayout {
                    spacing: 6

                    Label {
                        Layout.fillWidth: true
                        text: presets.sioul.text(head.modelData.text)
                        textFormat: Text.PlainText
                        font: head.font
                        elide: Text.ElideRight
                        color: presets.theme.muted
                    }
                    Caret {
                        visible: presets.sortKey === head.modelData.id
                        text: presets.sortUp ? "▲" : "▼"
                        font: head.font
                        color: presets.theme.muted
                    }
                }
                onClicked: presets.sortBy(head.modelData.id)
                Keys.onReturnPressed: presets.sortBy(head.modelData.id)
                Keys.onEnterPressed: presets.sortBy(head.modelData.id)
            }
        }
    }

    // A computer: one row per preset; Enter or a click picks it.
    FocusScope {
        id: table

        objectName: "rulePresetsTable"
        visible: !presets.narrow
        Layout.fillWidth: true
        implicitHeight: rowsColumn.implicitHeight
        activeFocusOnTab: true
        Accessible.role: Accessible.Table
        Accessible.name: presets.sioul.text("rules-presets-table")

        property int current: 0

        function move(by) {
            table.current = Math.max(0, Math.min(presets.sorted.length - 1, table.current + by))
        }

        Keys.onUpPressed: table.move(-1)
        Keys.onDownPressed: table.move(1)
        Keys.onPressed: event => {
            if (event.key === Qt.Key_Home) {
                table.move(-presets.sorted.length)
                event.accepted = true
            } else if (event.key === Qt.Key_End) {
                table.move(presets.sorted.length)
                event.accepted = true
            } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                if (presets.sorted[table.current])
                    presets.picked(presets.sorted[table.current].id)
                event.accepted = true
            }
        }

        ColumnLayout {
            id: rowsColumn

            width: table.width
            spacing: 0

            Repeater {
                model: presets.sorted

                delegate: ColumnLayout {
                    id: entry

                    required property var modelData
                    required property int index

                    Layout.fillWidth: true
                    spacing: 0

                    // The group's quiet line above its first preset: read, never chosen.
                    Label {
                        objectName: "rulePresetsGroup"
                        visible: text !== ""
                        Layout.fillWidth: true
                        Layout.topMargin: entry.index === 0 ? 0 : presets.theme.labelGap
                        text: presets.groupAbove(entry.index)
                        textFormat: Text.PlainText
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                        font.capitalization: Font.AllUppercase
                        color: presets.theme.muted
                        Accessible.role: Accessible.Heading
                    }
                    Rectangle {
                        id: line

                        readonly property var modelData: entry.modelData
                        readonly property int index: entry.index
                        readonly property bool isCurrent: table.current === line.index

                        objectName: "rulePreset:" + line.modelData.id
                        Layout.fillWidth: true
                        implicitHeight: cells.implicitHeight + 2 * presets.theme.labelGap
                        radius: presets.theme.radius
                        color: line.isCurrent && table.activeFocus ? presets.theme.chosenTint : hover.hovered ? presets.theme.hover : "transparent"
                        border.width: line.isCurrent && table.activeFocus ? 1 : 0
                        border.color: presets.theme.focusEdge
                        Accessible.role: Accessible.Row
                        Accessible.name: line.modelData.sentence + (line.modelData.star ? ". " + presets.sioul.text("rules-presets-star") : "")

                        HoverHandler {
                            id: hover

                            cursorShape: Qt.PointingHandCursor
                        }
                        TapHandler {
                            onTapped: {
                                table.current = line.index
                                presets.picked(line.modelData.id)
                            }
                        }
                        Rectangle {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            height: 1
                            color: presets.theme.line
                        }

                        RowLayout {
                            id: cells

                            x: 0
                            y: presets.theme.labelGap
                            width: line.width
                            spacing: presets.theme.labelGap

                            Label {
                                objectName: "rulePresetName"
                                Layout.preferredWidth: presets.widthOf("name")
                                Layout.alignment: Qt.AlignTop
                                text: line.modelData.name
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                font.weight: Font.DemiBold
                                color: presets.theme.text
                            }
                            Label {
                                Layout.preferredWidth: presets.widthOf("when")
                                Layout.alignment: Qt.AlignTop
                                text: line.modelData.when
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: presets.theme.text
                            }
                            Label {
                                Layout.preferredWidth: presets.widthOf("then")
                                Layout.alignment: Qt.AlignTop
                                text: line.modelData.then
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: presets.theme.text
                            }
                            Label {
                                objectName: "rulePresetStar"
                                Layout.preferredWidth: presets.widthOf("star")
                                Layout.alignment: Qt.AlignTop
                                horizontalAlignment: Text.AlignHCenter
                                text: line.modelData.star ? "★" : ""
                                textFormat: Text.PlainText
                                color: presets.theme.accent
                                ToolTip.visible: starHover.hovered && text !== ""
                                ToolTip.text: presets.sioul.text("rules-presets-star")
                                ToolTip.delay: 300

                                HoverHandler {
                                    id: starHover
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
