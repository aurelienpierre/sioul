// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Lier à… » beside a form's « Enregistrer » (creation design §2, picture 04;
// step 8): the types kept in a form (a project, a paper, a supply, a budget,
// a movement, a contract, a bookmark, a contact) tie what they are saved with,
// as a card's toolbar ties what is open. A press opens the chooser (LinkPicker,
// choose only); what is chosen is held here (`ties`, addresses), its count on
// the button, and written with the thing once saved (`work::tie_made`, the
// form's `ties`); a form cancelled ties nothing. One flat button, no row: an
// action, rounded as every action (Theme's button styles).
//
//     TieHold {
//         id: tieHold
//         sioul: form.sioul
//         theme: form.theme
//         kind: "paper"
//         thingId: form.paperId
//     }
//     … edit.ties = tieHold.ties; tieHold.clear() as the form opens.

import QtQuick
import QtQuick.Controls.Basic

Button {
    id: hold

    required property var sioul
    required property var theme
    // What is held: addresses, once each.
    property var ties: []
    // The thing's type and id when it exists already ("" for a new one): never offered to itself.
    property string kind: ""
    property string thingId: ""
    readonly property string own: hold.thingId !== "" && typeof hold.sioul.uriOf === "function" ? hold.sioul.uriOf(hold.kind, hold.thingId) : ""
    // The chooser, made at the first press: a form that never asks it holds no picker.
    property var picker: null

    function clear() {
        hold.ties = []
    }

    // One thing chosen: held once.
    function take(item) {
        if (!item || !item.uri || item.uri === hold.own || hold.ties.indexOf(item.uri) >= 0)
            return
        hold.ties = hold.ties.concat([item.uri])
    }

    objectName: "formLinkTo"
    // On a phone its icon and its count alone, its words said to a screen reader: the form's
    // buttons stay on one line at 412 points.
    display: hold.theme.compact === true ? AbstractButton.IconOnly : AbstractButton.TextBesideIcon
    text: hold.sioul.text("ui-link-existing") + (hold.ties.length > 0 ? "  " + hold.ties.length : "")
    icon.name: "insert-link"
    icon.color: hold.theme.text
    Accessible.name: hold.sioul.text("ui-link-existing") + (hold.ties.length > 0 ? " (" + hold.ties.length + ")" : "")
    onClicked: {
        if (hold.picker === null)
            hold.picker = chooser.createObject(hold)
        hold.picker.show({ uri: hold.own }, "")
    }

    Component {
        id: chooser

        LinkPicker {
            objectName: "formTiePicker"
            sioul: hold.sioul
            theme: hold.theme
            chooseOnly: true
            onChosen: item => hold.take(item)
        }
    }
}
