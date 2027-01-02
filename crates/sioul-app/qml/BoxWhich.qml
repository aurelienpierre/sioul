// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Cette boîte est : »: a medicine's code no supply has, asked once which of
// Health's medicines it is, or another one, named by hand. The Health page's
// « Lire une boîte » and the Stocks page's « Lire un code » both open it; what
// is chosen goes back to the page (`supplyAct("box-new")`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: which

    required property var sioul
    required property var theme

    // The medicine this box is: its id, or "" and the name typed.
    signal chosenAs(var codes, var read, string medicine, string name)

    // The codes read and what they said (its `which`: Health's medicines, [{id, name}]).
    property var codes: []
    property var read: null
    // That box in the official list (`listed`: {name, line, credit}): its name "" when it is not there.
    readonly property var listed: which.read ? which.read.listed || null : null

    // The medicine chosen (its id), or another one, named by hand.
    property string picked: ""
    property bool other: false

    function ask(codes, read) {
        which.codes = codes
        which.read = read
        which.picked = ""
        which.other = false
        // The official list's name, to keep or to change; the person's choice stays to be made.
        otherName.text = which.listed !== null ? which.listed.name || "" : ""
        which.open()
    }
    function chosen() {
        if (which.other ? otherName.text.trim() === "" : which.picked === "")
            return
        which.close()
        which.chosenAs(which.codes, which.read, which.other ? "" : which.picked, which.other ? otherName.text.trim() : "")
    }

    objectName: "healthBoxWhich"
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(460, (parent ? which.roomWidth : 460) - 2 * which.theme.gap)
    title: which.sioul.text("supplies-box-which")

    header: DialogHead {
        sioul: which.sioul
        theme: which.theme
        title: which.title
        closes: false
    }

    contentItem: ScrollView {
        id: whichScroll

        implicitHeight: Math.min(whichColumn.implicitHeight, (which.parent ? which.roomHeight : 700) - 160)
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            id: whichColumn

            width: whichScroll.availableWidth
            spacing: 2

            // What the box said: its expiry, its lot.
            Label {
                visible: text !== ""
                Layout.fillWidth: true
                Layout.bottomMargin: 6
                text: which.read ? which.read.line || "" : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: which.theme.muted
            }
            // What the official list calls it, and where that comes from.
            Label {
                objectName: "healthBoxListed"
                visible: text !== ""
                Layout.fillWidth: true
                text: which.listed !== null ? which.listed.line || "" : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: which.theme.text
            }
            Label {
                objectName: "healthBoxCredit"
                visible: text !== ""
                Layout.fillWidth: true
                Layout.bottomMargin: 6
                text: which.listed !== null ? which.listed.credit || "" : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: which.theme.muted
            }
            Repeater {
                model: which.read ? which.read.which || [] : []

                delegate: RadioButton {
                    required property var modelData

                    objectName: "healthBoxIs:" + modelData.id
                    Layout.fillWidth: true
                    text: which.theme.plain(modelData.name)
                    checked: !which.other && which.picked === modelData.id
                    onClicked: {
                        which.other = false
                        which.picked = modelData.id
                    }
                }
            }
            // Another medicine: its name, typed.
            RadioButton {
                objectName: "healthBoxOther"
                Layout.fillWidth: true
                text: which.sioul.text("supplies-box-other")
                checked: which.other
                onClicked: {
                    which.other = true
                    otherName.forceActiveFocus()
                }
            }
            TextField {
                id: otherName

                objectName: "healthBoxOtherName"
                visible: which.other
                Layout.fillWidth: true
                placeholderText: which.sioul.text("supplies-box-other-name")
                Accessible.name: which.sioul.text("supplies-box-other-name")
                onAccepted: which.chosen()
            }
        }
    }

    footer: DialogFoot {
        sioul: which.sioul
        theme: which.theme
        mainText: which.sioul.text("ui-ok")
        mainEnabled: which.other ? otherName.text.trim() !== "" : which.picked !== ""
        onAccepted: which.chosen()
        onRejected: which.close()
    }
}
