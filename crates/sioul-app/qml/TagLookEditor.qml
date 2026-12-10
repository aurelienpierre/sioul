// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A tag's look, edited (docs/looks.md): the one block every type's settings
// open (Mail ⚙ ▸ Topics, Tasks ⚙ and Agenda ⚙ ▸ Categories). The tag as it
// shows; its name, where the type lets it be renamed here; its icon (a
// search over Breeze's whole set, the results as a grid, "No icon"); its
// colour, off by default, then the theme's accessible palette and any other
// colour. Each choice is written at once, to the shared settings
// (`sioul.setTagLook`), and every device shows it.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Controls.impl
import QtQuick.Layouts

ColumnLayout {
    id: editor

    required property var sioul
    required property var theme
    // Its type's tags ("topic", "category", "note", "bookmark"), the name shown, and the
    // key its look is kept under (a topic's id; the name for others).
    property string kind: ""
    property string name: ""
    property string key: editor.name
    // Its name may be changed here: `renameAsked` says the new one, the caller renames.
    property bool renamable: false
    property string problem: ""
    // The icons found for the words typed (`sioul.iconSearch`): [{name, folder, coloured}].
    property var found: []
    // The colour switched on before one is chosen: the palette shows.
    property bool colourAsked: false

    signal renameAsked(string name)

    readonly property var look: editor.theme.tagLook(editor.kind, editor.key)
    readonly property string icon: editor.look !== null ? editor.look.icon : ""
    readonly property string colour: editor.look !== null ? editor.look.colour : ""

    // Written at once; what went wrong said under the block.
    function write(icon, colour) {
        editor.problem = editor.sioul.setTagLook(editor.kind, editor.key, icon, colour)
    }

    function search() {
        editor.found = query.text.trim() === "" ? [] : JSON.parse(editor.sioul.iconSearch(query.text) || "[]")
    }

    // The contrast of a colour against the page, light or dark (WCAG's ratio).
    function contrast(a, b) {
        const lum = c => {
            const ch = [c.r, c.g, c.b].map(v => v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4))
            return 0.2126 * ch[0] + 0.7152 * ch[1] + 0.0722 * ch[2]
        }
        const x = lum(Qt.color(a)), y = lum(Qt.color(b))
        return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
    }

    spacing: 8

    TagChip {
        objectName: "lookPreview"
        theme: editor.theme
        kind: editor.kind
        name: editor.name
        key: editor.key
    }

    // Its name.
    RowLayout {
        visible: editor.renamable
        Layout.fillWidth: true
        spacing: 6

        TextField {
            id: nameField

            objectName: "lookName"
            Layout.fillWidth: true
            text: editor.name
            Accessible.name: editor.sioul.text("look-name")
            onAccepted: editor.renameAsked(nameField.text)
        }
        Button {
            text: editor.sioul.text("look-rename")
            enabled: nameField.text.trim() !== "" && nameField.text !== editor.name
            onClicked: editor.renameAsked(nameField.text)
        }
    }

    // Its icon: the one chosen, "No icon", the search and its grid.
    Label {
        text: editor.sioul.text("look-icon")
        font.bold: true
    }
    RowLayout {
        spacing: 8

        IconImage {
            visible: editor.icon !== ""
            source: editor.icon !== "" ? "qrc:/tags/" + editor.icon + ".svg" : ""
            sourceSize: Qt.size(24, 24)
            color: editor.look !== null && editor.look.coloured ? "transparent" : editor.theme.text
        }
        Label {
            text: editor.icon !== "" ? editor.icon : editor.sioul.text("look-no-icon-chosen")
            textFormat: Text.PlainText
            color: editor.theme.muted
        }
        Button {
            objectName: "lookNoIcon"
            visible: editor.icon !== ""
            flat: true
            text: editor.sioul.text("look-no-icon")
            onClicked: editor.write("", editor.colour)
        }
    }
    TextField {
        id: query

        objectName: "lookSearch"
        Layout.fillWidth: true
        placeholderText: editor.sioul.text("look-search")
        Accessible.name: editor.sioul.text("look-search")
        onTextEdited: searching.restart()
    }
    Timer {
        id: searching

        interval: 150
        onTriggered: editor.search()
    }
    Label {
        visible: query.text.trim() !== "" && editor.found.length === 0
        text: editor.sioul.text("look-none-found")
        color: editor.theme.muted
    }
    GridView {
        id: grid

        objectName: "lookGrid"
        visible: editor.found.length > 0
        Layout.fillWidth: true
        Layout.preferredHeight: Math.min(4, Math.ceil(editor.found.length / Math.max(1, Math.floor(width / cellWidth)))) * cellHeight
        clip: true
        cellWidth: editor.theme.touch ? 48 : 40
        cellHeight: grid.cellWidth
        model: editor.found
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}

        delegate: ToolButton {
            id: cell

            required property var modelData

            objectName: "lookIcon:" + modelData.name
            width: grid.cellWidth
            height: grid.cellHeight
            checkable: false
            highlighted: cell.modelData.name === editor.icon
            text: editor.theme.plain(cell.modelData.name)
            display: AbstractButton.IconOnly
            icon.source: "qrc:/tags/" + cell.modelData.name + ".svg"
            icon.color: cell.modelData.coloured ? "transparent" : editor.theme.text
            icon.width: 22
            icon.height: 22
            Accessible.name: cell.modelData.name
            ToolTip.visible: cell.hovered
            ToolTip.text: editor.theme.plain(cell.modelData.name)
            ToolTip.delay: 300
            onClicked: editor.write(cell.modelData.name, editor.colour)
        }
    }

    // Its colour: off by default (the text's colour); on, the palette, then any colour.
    Switch {
        id: colourSwitch

        objectName: "lookColour"
        text: editor.sioul.text("look-colour")
        checked: editor.colour !== "" || editor.colourAsked
        onToggled: {
            editor.colourAsked = colourSwitch.checked
            if (!colourSwitch.checked && editor.colour !== "")
                editor.write(editor.icon, "")
        }
    }
    Flow {
        visible: colourSwitch.checked
        Layout.fillWidth: true
        spacing: 6

        Repeater {
            model: editor.theme.tagPalette

            delegate: Button {
                id: swatch

                required property string modelData
                required property int index

                objectName: "lookSwatch:" + index
                implicitWidth: editor.theme.touch ? 44 : 30
                implicitHeight: swatch.implicitWidth
                checkable: false
                Accessible.name: editor.sioul.textWith("look-swatch", "number", String(swatch.index + 1))
                background: Rectangle {
                    radius: width / 2
                    color: editor.theme.tagColour(swatch.modelData)
                    border.width: editor.colour === swatch.modelData ? 3 : 1
                    border.color: editor.colour === swatch.modelData ? editor.theme.focusEdge : editor.theme.line
                }
                onClicked: editor.write(editor.icon, swatch.modelData)
            }
        }
    }
    RowLayout {
        visible: colourSwitch.checked
        Layout.fillWidth: true
        spacing: 6

        TextField {
            id: custom

            objectName: "lookCustom"
            Layout.fillWidth: true
            placeholderText: "#3daee9"
            text: editor.colour !== "" && editor.theme.tagPalette.indexOf(editor.colour) < 0 ? editor.colour : ""
            Accessible.name: editor.sioul.text("look-custom")
            validator: RegularExpressionValidator {
                regularExpression: /#?[0-9a-fA-F]{0,6}/
            }
            onAccepted: editor.write(editor.icon, (custom.text.startsWith("#") ? "" : "#") + custom.text)
        }
        Button {
            text: editor.sioul.text("look-custom")
            enabled: /^#?[0-9a-fA-F]{6}$/.test(custom.text)
            onClicked: editor.write(editor.icon, (custom.text.startsWith("#") ? "" : "#") + custom.text)
        }
    }
    // A colour of your own that reads poorly on this page, said (the palette's are checked).
    Label {
        visible: editor.colour !== "" && editor.theme.tagPalette.indexOf(editor.colour) < 0 && editor.contrast(editor.colour, editor.theme.background) < 3
        Layout.fillWidth: true
        text: editor.sioul.text("look-hard-to-read")
        wrapMode: Text.Wrap
        color: editor.theme.warm
    }
    Label {
        visible: editor.problem !== ""
        Layout.fillWidth: true
        text: editor.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: editor.theme.warm
    }
}
