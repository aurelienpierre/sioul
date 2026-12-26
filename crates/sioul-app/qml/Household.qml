// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The household at the head of the Contacts page (« Proches »;
// docs/persons.md): one row of chips, you first, then the others in their
// order, children's other parents after a thin space, "Add a person" at the
// end. A chip opens the person's page; right click, or a long press on a
// touch screen, opens its menu. The row wraps rather than running past the
// screen's edge. One "?" says what a person is, once.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: household

    required property var sioul
    required property var theme
    // persons::household: {persons: [{id, name, relation, line}], others: [...], relations: [{id, label}]}.
    property var shown: ({ persons: [], others: [], relations: [] })
    // The person whose page is open, to mark their chip.
    property string chosen: ""
    property bool helpShown: false
    // The last removal said, with its Undo for ten seconds: {line, undo}; "" none.
    property string removedLine: ""
    property string removedUndo: ""

    signal openPerson(string id)
    signal addPerson
    signal renamePerson(string id)
    // "This is not a person" or "Remove…" said from a chip's menu: their page, if open, closes.
    signal notAPerson(string id)

    // "Remove…", from a chip's menu: what points at them said first (RemovePersonDialog.qml).
    function askRemove(id) {
        if (id !== "" && id !== "me")
            removeDialog.ask(id)
    }

    // Sioul's window, with its own properties (not only a window's): where a long press opens a menu.
    function sioulWindow(): var {
        return household.Window.window
    }

    // Read off the window's thread (`ask("household")`: the persons' store and the settings),
    // shown when its answer comes; asked again on each change of the persons (review 62 R62-7).
    readonly property Asked householdAsk: Asked {
        sioul: household.sioul
        kind: "household"
        onArrived: text => household.shown = JSON.parse(text || "null") || ({ persons: [], others: [], relations: [] })
    }
    function reload() {
        household.householdAsk.again()
    }

    spacing: 4
    Component.onCompleted: household.reload()

    // A person made, changed or gone, here or on another device (a field written on a card, an
    // act of a person's page, « This is not a person » below: each says it once): shown at once.
    Connections {
        target: household.sioul
        ignoreUnknownSignals: true

        function onPersonsChanged() {
            household.reload()
        }
        function onThingWritten(token, answer) {
            household.undoHeard(token, answer)
        }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 6

        Label {
            Layout.fillWidth: true
            text: household.sioul.text("persons-household")
            font.pixelSize: 13
            font.weight: Font.DemiBold
            color: household.theme.muted
        }
        ToolButton {
            objectName: "householdHelp"
            text: "?"
            checkable: true
            checked: household.helpShown
            Accessible.name: household.sioul.text("persons-household")
            ToolTip.visible: hovered && !household.helpShown
            ToolTip.text: household.theme.plain(household.sioul.text("persons-household-help"))
            ToolTip.delay: 300
            onClicked: household.helpShown = !household.helpShown
        }
    }
    Label {
        visible: household.helpShown
        Layout.fillWidth: true
        text: household.sioul.text("persons-household-help")
        wrapMode: Text.Wrap
        font.pixelSize: 13
        color: household.theme.muted
    }
    // Someone removed: said, with Undo for ten seconds.
    RowLayout {
        objectName: "householdRemoved"
        visible: household.removedLine !== ""
        Layout.fillWidth: true
        spacing: 6

        Label {
            Layout.fillWidth: true
            text: household.removedLine
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: household.theme.text
        }
        Button {
            objectName: "householdUndo"
            visible: household.removedUndo !== ""
            flat: true
            text: household.sioul.text("person-undo")
            // Put back by the forms' thread (`personAct("undo-remove")`, review 63 R63-10); what
            // went wrong said on its answer, in place of the line.
            onClicked: {
                household.undoing = "household-undo " + household.removedUndo
                household.sioul.personAct(household.undoing, "undo-remove", JSON.stringify({ undo: household.removedUndo }))
                household.removedUndo = ""
                household.removedLine = ""
            }
        }
    }
    property string undoing: ""
    function undoHeard(token, text) {
        if (token === "" || token !== household.undoing)
            return
        household.undoing = ""
        household.removedLine = JSON.parse(text || "{}").problem || ""
        removedFor.restart()
        household.reload()
    }
    Timer {
        id: removedFor

        interval: 10000
        onTriggered: {
            household.removedLine = ""
            household.removedUndo = ""
        }
    }
    Flow {
        objectName: "householdChips"
        Layout.fillWidth: true
        spacing: 6

        Repeater {
            model: household.shown.persons.concat(household.shown.others.length > 0 ? [{ id: "", gap: true }] : []).concat(household.shown.others)

            delegate: Item {
                id: slot

                required property var modelData

                implicitWidth: slot.modelData.gap ? 6 : chip.implicitWidth
                implicitHeight: chip.implicitHeight

                Button {
                    id: chip

                    visible: !slot.modelData.gap
                    objectName: "householdChip:" + (slot.modelData.name || "")
                    // As wide as its name: the style's buttons are 100 pixels at least.
                    implicitWidth: Math.min(implicitContentWidth + leftPadding + rightPadding, 220)
                    // The one open: a firmer border and its name in bold, never the style's filled button.
                    readonly property bool chosen: household.chosen === slot.modelData.id

                    flat: true
                    text: household.theme.plain(slot.modelData.name || "")
                    font.pixelSize: 13
                    font.weight: chip.chosen ? Font.DemiBold : Font.Normal
                    ToolTip.visible: hovered && (slot.modelData.line || "") !== ""
                    ToolTip.text: household.theme.plain(slot.modelData.line || "")
                    ToolTip.delay: 500
                    background: Rectangle {
                        radius: height / 2
                        color: chip.chosen || chip.hovered ? household.theme.surface : "transparent"
                        border.color: chip.visualFocus ? household.theme.focus : chip.chosen ? household.theme.accent : household.theme.line
                    }
                    onClicked: household.openPerson(slot.modelData.id)
                    // On a touch screen, the menu comes at a long press.
                    onPressAndHold: {
                        const window = household.sioulWindow()
                        if (window && window.menuAt !== undefined)
                            window.menuAt = chip.mapToItem(null, chip.pressX, chip.pressY)
                        menu.target = slot.modelData
                        menu.popup()
                    }
                    TapHandler {
                        acceptedButtons: Qt.RightButton
                        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                        onTapped: {
                            menu.target = slot.modelData
                            menu.popup()
                        }
                    }
                }
            }
        }
        Button {
            objectName: "householdAdd"
            implicitWidth: implicitContentWidth + leftPadding + rightPadding
            flat: true
            text: household.sioul.text("persons-add")
            icon.name: "list-add"
            icon.color: household.theme.text
            font.pixelSize: 13
            onClicked: household.addPerson()
        }
    }

    SioulMenu {
        id: menu

        property var target: null

        MenuItem {
            text: household.sioul.text("person-open")
            onTriggered: household.openPerson(menu.target.id)
        }
        MenuItem {
            // The same form for everyone, you included: names, relation, phones, e-mail addresses, places.
            objectName: "householdEdit"
            enabled: menu.target !== null
            text: household.sioul.text("ui-edit")
            onTriggered: household.renamePerson(menu.target.id)
        }
        MenuItem {
            objectName: "householdRemove"
            enabled: menu.target !== null && menu.target.id !== "me"
            text: household.sioul.text("person-remove")
            onTriggered: household.askRemove(menu.target.id)
        }
        MenuItem {
            enabled: menu.target !== null && menu.target.id !== "me"
            text: household.sioul.text("person-not-a-person")
            // Made by the forms' thread (`personAct`), the household read again once it says the
            // persons changed.
            onTriggered: {
                household.sioul.personAct("", "not-a-person", JSON.stringify({ id: menu.target.id }))
                household.notAPerson(menu.target.id)
            }
        }
    }

    RemovePersonDialog {
        id: removeDialog

        sioul: household.sioul
        theme: household.theme
        onRemoved: (id, line, undo) => {
            household.removedLine = line
            household.removedUndo = undo
            removedFor.restart()
            household.reload()
            household.notAPerson(id)
        }
        // Failed after its dialog closed or moved on: said on the line, as Undo's problem is;
        // while another removal's Undo shows, in the status line, that Undo kept (review 72 R72-N4).
        onFailed: (id, problem) => {
            if (household.removedUndo !== "") {
                household.sioul.status = problem
                return
            }
            household.removedLine = problem
            removedFor.restart()
        }
    }
}
