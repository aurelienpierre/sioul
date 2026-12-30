// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// An address field that completes from the contacts: what is typed after the
// last comma is looked up by name and address; Up and Down go through the
// suggestions, Enter or Tab takes one, Escape leaves them.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

TextField {
    id: field

    required property var sioul
    required property var theme
    property var suggestions: []
    // One more line offered first, which is no address (a task's « Les invités de l'événement »):
    // taken, it says so (`leadPicked`) and leaves the field empty; "" for none.
    property string lead: ""

    // A suggestion was taken: the text changed without typing.
    signal picked
    signal leadPicked

    function choose(index) {
        if (field.lead !== "" && index === 0 && field.suggestions[0] === field.lead) {
            field.text = ""
            suggestionsPopup.close()
            field.leadPicked()
            return
        }
        const parts = field.text.split(/[,;]/)
        parts[parts.length - 1] = (parts.length > 1 ? " " : "") + field.suggestions[index]
        field.text = parts.join(",") + ", "
        suggestionsPopup.close()
        field.picked()
    }

    onTextEdited: {
        field.suggestions = (field.lead !== "" ? [field.lead] : []).concat(JSON.parse(field.sioul.completions(field.text) || "[]"))
        if (field.suggestions.length > 0 && field.activeFocus) {
            list.currentIndex = 0
            suggestionsPopup.open()
        } else {
            suggestionsPopup.close()
        }
    }
    onActiveFocusChanged: if (!activeFocus) suggestionsPopup.close()
    Keys.onDownPressed: event => {
        if (suggestionsPopup.opened)
            list.incrementCurrentIndex()
        else
            event.accepted = false
    }
    Keys.onUpPressed: event => {
        if (suggestionsPopup.opened)
            list.decrementCurrentIndex()
        else
            event.accepted = false
    }
    // Enter, on either side of the keyboard, and Tab take the suggestion.
    function takeSuggestion(event) {
        if (suggestionsPopup.opened && list.currentIndex >= 0)
            field.choose(list.currentIndex)
        else
            event.accepted = false
    }
    Keys.onReturnPressed: event => field.takeSuggestion(event)
    Keys.onEnterPressed: event => field.takeSuggestion(event)
    Keys.onTabPressed: event => field.takeSuggestion(event)
    // This Escape is the field's, before the card's or the page's beside it.
    Keys.onShortcutOverride: event => {
        if (event.key === Qt.Key_Escape && suggestionsPopup.opened)
            event.accepted = true
    }
    Keys.onEscapePressed: event => {
        if (suggestionsPopup.opened)
            suggestionsPopup.close()
        else
            event.accepted = false
    }

    Popup {
        id: suggestionsPopup

        y: field.height
        width: field.width
        padding: 2
        // The field keeps the keyboard.
        focus: false
        closePolicy: Popup.CloseOnPressOutsideParent

        background: Rectangle {
            color: field.theme.surface
            border.color: field.theme.line
            radius: field.theme.radius
        }

        ListView {
            id: list

            implicitHeight: contentHeight
            width: parent.width
            model: field.suggestions
            interactive: false

            delegate: ItemDelegate {
                id: suggestion

                required property string modelData
                required property int index

                width: list.width
                // A contact's name may come from a sender's: plain text in a list line.
                text: field.theme.plain(suggestion.modelData)
                highlighted: list.currentIndex === suggestion.index
                onClicked: field.choose(suggestion.index)
            }
        }
    }
}
