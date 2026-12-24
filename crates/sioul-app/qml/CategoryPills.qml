// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A thing's categories, the one set of pills every card shows for them (card-unity step 6, 24
// December 2026: the task's and the event's, written twice before, each with its own picker): a
// pill per category in its look (docs/looks.md), a faint « Catégorie » while it has none; a pill
// pressed opens the one category picker under it (CategoryPicker.qml), typed or chosen among those
// in use. It writes nothing: the card keeps its own write (`categoryChosen`). A Repeater, so that
// its pills stand in the card's row of pills and flow with the others; they are named after the
// card's name for them ("taskCategory", "taskCategory:1"), the picker's parts after `prefix`.
//
//     CategoryPills {
//         sioul: card.sioul
//         theme: card.theme
//         name: "eventCategory"
//         prefix: "event"
//         said: card.event.categories
//         inUse: card.categories
//         onCategoryChosen: (name, at) => card.setCategory(name, at)
//     }

pragma ComponentBehavior: Bound

import QtQuick

Repeater {
    id: pills

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml), with the tags' looks.
    required property var theme
    // The card's name for its pills: the first is `name`, the next `name:1`…
    property string name: "category"
    // The picker's parts' names begin with it ("task", "event": the tests reach them by name).
    property string prefix: "task"
    // Its categories, by name; none: one faint pill.
    property var said: []
    // Shown on this card (an event's task card shows none).
    property bool shown: true
    // Said here: its pills pressed open the picker.
    property bool canEdit: true
    // The categories in use, offered in the picker.
    property var inUse: []
    // The room for a pill's words, and the picker's width.
    property real wordsWidth: 200
    property real pickerWidth: 320
    // The picker, made at its first press.
    readonly property Later editor: Later {
        sourceComponent: Component {
            CategoryPicker {
                prefix: pills.prefix
                sioul: pills.sioul
                theme: pills.theme
                width: pills.pickerWidth
                categories: pills.inUse
                offerNone: (pills.said || []).length > 0
                onChosen: (name, at) => pills.categoryChosen(name, at)
            }
        }
    }

    // A category chosen ("" takes them away) for the pill `at`.
    signal categoryChosen(string name, int at)

    model: !pills.shown ? [] : (pills.said || []).length > 0 ? pills.said : [""]

    delegate: Pill {
        id: categoryPill

        required property var modelData
        required property int index
        // Its look (docs/looks.md): its own icon and colour, else the filter's icon.
        readonly property var look: categoryPill.modelData === "" ? null : pills.theme.tagLook("category", categoryPill.modelData)

        objectName: categoryPill.index === 0 ? pills.name : pills.name + ":" + categoryPill.index
        theme: pills.theme
        wordsWidth: pills.wordsWidth
        enabled: pills.canEdit
        word: categoryPill.modelData === "" ? pills.sioul.text("task-pill-category-empty") : categoryPill.modelData
        faint: categoryPill.modelData === ""
        iconName: "tag"
        tagIcon: categoryPill.look !== null ? categoryPill.look.icon : ""
        iconOwnColours: categoryPill.look !== null && !!categoryPill.look.coloured
        tint: categoryPill.look !== null && categoryPill.look.colour !== "" ? pills.theme.tagColour(categoryPill.look.colour) : "transparent"
        Accessible.name: pills.sioul.textWith("task-pill-category", "name", categoryPill.word)
        chosen: pills.editor.item !== null && pills.editor.item.visible && pills.editor.item.at === categoryPill.index
        onClicked: pills.editor.now().ask(categoryPill, categoryPill.index)
    }
}
