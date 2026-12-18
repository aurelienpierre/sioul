// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A thing's one category, typed or chosen among those in use (event card,
// part 8; TODO 15e), opened under its pill: what is typed filters them, each
// drawn with its look (docs/looks.md), « Créer « … » » makes a new one, « Sans
// catégorie » takes it away. The same picker for a task and an event, later
// every type with one category.
//
//     CategoryPicker {
//         sioul: card.sioul
//         theme: card.theme
//         categories: card.inUse
//         offerNone: card.hasOne
//         onChosen: (name, at) => card.setCategory(name, at)
//     }
//     picker.ask(pill, index)

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Popup {
    id: picker

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml), with the tags' looks.
    required property var theme
    // The categories in use, by name.
    property var categories: []
    // « Sans catégorie » offered: the thing has one.
    property bool offerNone: false
    // The pill it was opened from: the category it changes.
    property int at: 0
    // Its parts' names begin with it (the tests reach them by name).
    property string prefix: "task"
    // What is typed, trimmed.
    readonly property string typed: field.text.trim()
    // The categories in use that hold what is typed, eight at most.
    readonly property var found: picker.categories.filter(c => picker.typed === "" || c.toLowerCase().indexOf(picker.typed.toLowerCase()) >= 0).slice(0, 8)

    // A category chosen ("" for none) for the pill `at`.
    signal chosen(string name, int at)

    function ask(pill, index) {
        picker.at = index || 0
        picker.parent = pill
        picker.y = pill.height
        field.text = ""
        picker.open()
        field.forceActiveFocus()
    }

    function choose(name) {
        picker.chosen(name, picker.at)
        picker.close()
    }

    objectName: picker.prefix + "CategoryEditor"
    padding: 6
    margins: 8
    background: Rectangle {
        color: picker.theme.surface
        radius: picker.theme.radius
        border.color: picker.theme.edge
    }

    ColumnLayout {
        width: parent.width
        spacing: 2

        TextField {
            id: field

            objectName: picker.prefix + "CategoryField"
            Layout.fillWidth: true
            placeholderText: picker.sioul.text("task-category-type")
            Accessible.name: picker.sioul.text("task-category-type")
            onAccepted: picker.choose(picker.found.length > 0 && picker.found[0].toLowerCase() === picker.typed.toLowerCase() ? picker.found[0] : field.text)
            Keys.onEscapePressed: picker.close()
        }
        Repeater {
            model: picker.found

            delegate: ItemDelegate {
                id: line

                required property string modelData

                objectName: picker.prefix + "CategoryLine"
                Layout.fillWidth: true
                text: picker.theme.plain(line.modelData).replace(/&/g, "&&")
                Accessible.name: line.modelData
                onClicked: picker.choose(line.modelData)

                // Drawn with its look, as every list shows it.
                contentItem: Item {
                    implicitHeight: chip.implicitHeight
                    implicitWidth: chip.implicitWidth

                    TagChip {
                        id: chip

                        anchors.verticalCenter: parent.verticalCenter
                        theme: picker.theme
                        kind: "category"
                        name: line.modelData
                        framed: false
                        pixelSize: 14
                    }
                }
            }
        }
        ItemDelegate {
            objectName: picker.prefix + "CategoryCreate"
            visible: picker.typed !== "" && !picker.categories.some(c => c.toLowerCase() === picker.typed.toLowerCase())
            Layout.fillWidth: true
            text: picker.theme.plain(picker.sioul.textWith("task-category-create", "name", picker.typed)).replace(/&/g, "&&")
            onClicked: picker.choose(field.text)
        }
        ItemDelegate {
            objectName: picker.prefix + "CategoryNone"
            visible: picker.offerNone
            Layout.fillWidth: true
            text: picker.sioul.text("task-category-none")
            onClicked: picker.choose("")
        }
    }
}
